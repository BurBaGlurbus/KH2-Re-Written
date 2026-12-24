//! Spawning the scene: the startup resource, Sora's body, models and their
//! texture cache, map chunks, and the room's `setup` system.

use super::camp_load::HudSource;
use super::clip_poses::ClipPoses;
use super::field_npcs::{NpcRoot, SnapshotCamera, Talk, spawn_field_npcs};
use super::menu_models::{MenuFriendView, MenuModel, MenuPose, spawn_menu_slot};
use super::room_area::{
    AreaRes, ArenaFloor, RoomPart, TexaWorker, TexaWorkers, UvScroll, spawn_bobs,
};
use super::room_effects::EffectMesh;
use super::room_enemy::EnemyRoot;
use super::room_simulate::{FLOOR_MIN_NORMAL_Y, PARTY_COLLIDE, PARTY_STAND};
use super::room_state::{CollisionOverlay, Game, Hud, MenuState, SoraRoot, WeaponRoot};
use super::screen_compose::{Afterimage, Compose};
use super::{
    BgChunk, EnemyPart, NpcPart, SceneRoot, SoraPart, SpellVolume, WeaponPart, chest, hud_compare,
    journal_model, menu_friend, party_room, piece, room_planes, shop_room,
};
use bevy::asset::RenderAssetUsages;
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::ecs::system::SystemParam;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::render::view::NoIndirectDrawing;
use data::model_inspection;
use player::follow_camera::{CameraInput, FollowCamera};
use player::{Action, follow_camera};
use std::collections::HashMap;
use std::sync::Arc;
use visual::area_fog::{AddFogged, FogMaterial};
use visual::enemy_gauge::EnemyGauge;
use visual::field_command_menu::{CommandMenu, Item};
use visual::gauge::{Gauge, GaugeStats};
use visual::overlay::Ui2dFrame;
use visual::room::{LoadedRoom, mesh, rgba_image};

#[derive(Resource)]
pub struct Startup {
    pub room: Option<LoadedRoom>,
    pub arena_mesh: Option<visual::room::ArenaMesh>,
    pub actor: Option<model_inspection::InspectionModel>,
    pub weapon: Option<model_inspection::InspectionModel>,
    pub hud: Option<HudSource>,
    pub enemy_model: Option<model_inspection::InspectionModel>,
    pub effect_atlas: Option<visual::effects::Atlas>,
    pub npc_model: Option<model_inspection::InspectionModel>,
    pub menu_friends: Vec<Option<menu_friend::MenuFriend>>,
}

/// Each joint's matrix, the first `count`.
pub fn world_matrices(joints: &[data::motion_eval::World], count: usize) -> Vec<Mat4> {
    joints
        .iter()
        .take(count)
        .map(|w| Mat4::from_cols_array_2d(&w.matrix()))
        .collect()
}

/// Spawns Sora's body parts under `root` at `idle`'s first frame: skinned
/// on the GPU (visual::skin) when every vertex follows one bone and the
/// clip gives a matrix per bone, else posed at `pose`. Returns whether it is
/// skinned, and each part's vertex list.
#[allow(clippy::too_many_arguments)]
pub fn spawn_sora_body(
    commands: &mut Commands,
    actor: &model_inspection::InspectionModel,
    idle: &ClipPoses,
    pose: &[Vec3],
    root: Entity,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
) -> (bool, Vec<Vec<u32>>) {
    let rigid = actor.skinning.rigid().filter(|_| visual::skin::enabled());
    let bones = idle.frame_bones(0);
    let spawned = match rigid {
        Some(rigid) if bones.len() == actor.skinning.bones.len() => {
            commands
                .entity(root)
                .insert(visual::skin::SkinPose::new(bones));
            Some(spawn_skinned_model(
                commands, actor, &rigid, root, meshes, materials, images,
            ))
        }
        _ => None,
    };
    let skinned = spawned.is_some();
    let spawned = spawned.unwrap_or_else(|| {
        commands.entity(root).remove::<visual::skin::SkinPose>();
        spawn_model(commands, actor, pose, root, meshes, materials, images)
    });
    let mut part_indices = Vec::new();
    for (ordinal, entity) in spawned {
        part_indices.push(actor.parts[ordinal].indices.clone());
        if let Some(entity) = entity {
            commands.entity(entity).insert(SoraPart(ordinal));
        }
    }
    (skinned, part_indices)
}

/// A model's vertices as (bone, coordinates in its space): `Skinning::rigid`.
pub type RigidVertices = Vec<(u16, [f32; 3])>;

/// Spawns a Keyblade's parts under its hand: skinned on the GPU from the
/// hand's `SkinPose` when the model has one bone per vertex and `bones` (its
/// first pose) fits its skeleton, else posed on the CPU at `pose`. Returns
/// its vertices as (bone, coordinates) when it is skinned, and each spawned
/// part's (ordinal, entity).
#[allow(clippy::too_many_arguments)]
pub fn spawn_weapon(
    commands: &mut Commands,
    weapon: &model_inspection::InspectionModel,
    pose: &[Vec3],
    bones: Option<Vec<Mat4>>,
    hand: Entity,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
) -> (Option<RigidVertices>, Vec<(usize, Option<Entity>)>) {
    let rigid = weapon.skinning.rigid().filter(|_| visual::skin::enabled());
    if let (Some(rigid), Some(bones)) = (rigid, bones)
        && bones.len() == weapon.skinning.bones.len()
    {
        commands
            .entity(hand)
            .insert(visual::skin::SkinPose::new(bones));
        let parts =
            spawn_skinned_unshadowed(commands, weapon, &rigid, hand, meshes, materials, images);
        return (Some(rigid), parts);
    }
    commands.entity(hand).remove::<visual::skin::SkinPose>();
    (
        None,
        spawn_model(commands, weapon, pose, hand, meshes, materials, images),
    )
}

/// A weapon model's bind pose as bone matrices in its root joint's space
/// (`weapon_root` inverted), as the CPU path places its vertices without a
/// motion of its own.
pub fn weapon_bind_bones(weapon: &model_inspection::InspectionModel) -> Option<Vec<Mat4>> {
    let pose = weapon.poses.first()?;
    let root = Mat4::from_cols_array(&pose.matrix_bits.first()?.map(f32::from_bits)).inverse();
    Some(
        pose.matrix_bits
            .iter()
            .map(|m| root * Mat4::from_cols_array(&m.map(f32::from_bits)))
            .collect(),
    )
}

/// Spawns one textured mesh per model part under `parent`, in part order.
/// Model textures uploaded once per (texture set, image) and shared by every
/// part and every spawn of the model. `Weak` keeps a dropped set's address
/// from being taken for a new set's.
pub type ModelTextureCache = Vec<(
    std::sync::Weak<data::model_inspection_textures::InspectionTextures>,
    usize,
    Handle<Image>,
)>;

pub static MODEL_TEXTURES: std::sync::Mutex<ModelTextureCache> = std::sync::Mutex::new(Vec::new());

/// The GPU texture of `set`'s image `image` (uploaded on first use).
pub fn model_texture(
    set: &Arc<data::model_inspection_textures::InspectionTextures>,
    image: usize,
    images: &mut Assets<Image>,
) -> Handle<Image> {
    let mut cache = MODEL_TEXTURES.lock().expect("model texture cache");
    cache.retain(|(set, ..)| set.strong_count() > 0);
    if let Some((.., handle)) = cache
        .iter()
        .find(|(s, i, _)| *i == image && s.upgrade().is_some_and(|s| Arc::ptr_eq(&s, set)))
    {
        return handle.clone();
    }
    // The PC samples a character's texture with its model sampler
    // (program 11: D3D12 ANISOTROPIC, MaxAnisotropy 4) through the
    // picture's mip chain where the remaster file has one.
    let levels = &set.images[image].levels;
    let pixels: Vec<&[u8]> = levels.iter().map(|l| l.pixels_rgba.as_slice()).collect();
    let handle = visual::room::mipped_region_image(
        levels[0].width,
        levels[0].height,
        &pixels,
        [false; 2],
        images,
    );
    cache.push((Arc::downgrade(set), image, handle.clone()));
    handle
}

pub fn spawn_model(
    commands: &mut Commands,
    model: &model_inspection::InspectionModel,
    pose: &[Vec3],
    parent: Entity,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
) -> Vec<(usize, Option<Entity>)> {
    spawn_parts(
        commands,
        model,
        Parts::Posed(pose),
        parent,
        meshes,
        materials,
        images,
        None,
    )
}

/// `spawn_model` with each corner's own vertex colour (0x80 = 1.0, as the
/// map's chunks take theirs) and each part's blending from its mesh
/// group's header word 0 (`alpha`), the parts of one texture sharing a
/// material only when they blend alike.
#[allow(clippy::too_many_arguments)]
pub fn spawn_model_shaded(
    commands: &mut Commands,
    model: &model_inspection::InspectionModel,
    pose: &[Vec3],
    parent: Entity,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
    alpha: &dyn Fn(u32) -> AlphaMode,
) -> Vec<(usize, Option<Entity>)> {
    let every = |w| Some(alpha(w));
    spawn_parts(
        commands,
        model,
        Parts::Posed(pose),
        parent,
        meshes,
        materials,
        images,
        Some(&every),
    )
}

/// `spawn_skinned_model` with `spawn_model_shaded`'s vertex colours and
/// per-part blending.
#[allow(clippy::too_many_arguments)]
pub fn spawn_skinned_model_shaded(
    commands: &mut Commands,
    model: &model_inspection::InspectionModel,
    rigid: &[(u16, [f32; 3])],
    parent: Entity,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
    alpha: &dyn Fn(u32) -> AlphaMode,
) -> Vec<(usize, Option<Entity>)> {
    let every = |w| Some(alpha(w));
    spawn_parts(
        commands,
        model,
        Parts::Skinned(rigid),
        parent,
        meshes,
        materials,
        images,
        Some(&every),
    )
}

/// A model skinned on the GPU (visual::skin): every vertex as (bone,
/// coordinates in its space), `Skinning::rigid`'s list. The caller puts a
/// `SkinPose` on `parent`.
pub fn spawn_skinned_model(
    commands: &mut Commands,
    model: &model_inspection::InspectionModel,
    rigid: &[(u16, [f32; 3])],
    parent: Entity,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
) -> Vec<(usize, Option<Entity>)> {
    // The field draws its shadow model under it (visual::actor_shadow) and
    // lights it with the area's light under its feet (visual::actor_light).
    if let Some(shadow) = &model.skinning.shadow {
        commands.entity(parent).insert((
            visual::actor_shadow::ShadowCaster::new(shadow.clone()),
            visual::actor_light::LitActor::default(),
        ));
    }
    spawn_parts(
        commands,
        model,
        Parts::Skinned(rigid),
        parent,
        meshes,
        materials,
        images,
        None,
    )
}

/// `spawn_skinned_model` without the model's shadow caster, for models the
/// CPU path spawns with `spawn_model` (weapons, summons), which has none.
pub fn spawn_skinned_unshadowed(
    commands: &mut Commands,
    model: &model_inspection::InspectionModel,
    rigid: &[(u16, [f32; 3])],
    parent: Entity,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
) -> Vec<(usize, Option<Entity>)> {
    spawn_parts(
        commands,
        model,
        Parts::Skinned(rigid),
        parent,
        meshes,
        materials,
        images,
        None,
    )
}

/// How a model's part meshes hold their vertices.
pub(super) enum Parts<'a> {
    /// Posed in model space, rewritten as the pose changes.
    Posed(&'a [Vec3]),
    /// In their bones' space, skinned on the GPU.
    Skinned(&'a [(u16, [f32; 3])]),
}

/// A part material's texture and, when shaded, its blending.
pub(super) type MaterialKey = (Option<AssetId<Image>>, Option<String>);

#[allow(clippy::too_many_arguments)]
pub(super) fn spawn_parts(
    commands: &mut Commands,
    model: &model_inspection::InspectionModel,
    vertices: Parts,
    parent: Entity,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
    shade: Option<&dyn Fn(u32) -> Option<AlphaMode>>,
) -> Vec<(usize, Option<Entity>)> {
    let mut spawned = Vec::new();
    // Parts with the same texture (and, shaded, the same blending) share a
    // material: writes to a model's materials (fades, tints) go to all its
    // parts alike.
    let mut shared: HashMap<MaterialKey, Handle<FogMaterial>> = HashMap::new();
    // The pages with texture animation (`face_animation`).
    let mut faces = super::face_animation::Spawning::default();
    for (ordinal, part) in model.parts.iter().enumerate() {
        // A shade that answers None leaves the part out of this pass.
        let alpha = match shade {
            Some(f) => match f(part.attributes) {
                Some(a) => Some(a),
                None => {
                    spawned.push((ordinal, None));
                    continue;
                }
            },
            None => None,
        };
        if part.indices.is_empty() {
            spawned.push((ordinal, None));
            continue;
        }
        let mut uvs = vec![[0., 0.]; part.indices.len()];
        let mut texture = None;
        if let Some(set) = &model.textures {
            let route = &model.texture_routes[0].parts[ordinal];
            uvs = route
                .expanded_uv_bits
                .iter()
                .map(|uv| uv.map(f32::from_bits))
                .collect();
            let binding = set
                .bind_hd_or_original(route.environment_ordinal)
                .expect("admitted model binding");
            if let Some(image) = binding.image_index {
                let handle = model_texture(set, image, images);
                // A far level's tile repeats its image (GS REPEAT).
                if uvs.iter().flatten().any(|c| !(0. ..=1.).contains(c))
                    && let Some(mut image) = images.get_mut(&handle)
                {
                    image.sampler = visual::room::map_sampler([true; 2]);
                }
                texture = Some(handle);
            }
        }
        let material = shared
            .entry((
                texture.as_ref().map(Handle::id),
                alpha.map(|a| format!("{a:?}")),
            ))
            .or_insert_with(|| {
                materials.add_fogged(StandardMaterial {
                    base_color: Color::WHITE,
                    base_color_texture: texture,
                    unlit: true,
                    // Unshaded (a character, weapon or summon): its one-sided
                    // triangles culled and the opaque pass's alpha test
                    // (`visual::actor_alpha`).
                    cull_mode: match alpha {
                        Some(_) => None,
                        None => visual::actor_alpha::CULL,
                    },
                    alpha_mode: alpha.unwrap_or(visual::actor_alpha::REST),
                    ..default()
                })
            })
            .clone();
        // The model's own vertex colours (0x80 = 1.0): the PC's model shader
        // multiplies the texel by them (VS 015, `vc`). Characters carry none;
        // many field objects, some bosses and weapons carry baked shading.
        // Drawn without the shaded pass's blending, a part keeps its alpha.
        let colours = if part.corner_colours.len() == part.indices.len() {
            part.corner_colours
                .iter()
                .map(|c| {
                    let v = c.map(|v| f32::from(v) / 128.);
                    match shade {
                        Some(_) => v,
                        None => [v[0], v[1], v[2], 1.],
                    }
                })
                .collect()
        } else {
            vec![[1.; 4]; part.indices.len()]
        };
        let mesh = match &vertices {
            Parts::Posed(pose) => {
                let positions = part
                    .indices
                    .iter()
                    .map(|&i| pose[i as usize].to_array())
                    .collect();
                visual::room::part_mesh(&part.indices, positions, uvs, colours)
            }
            Parts::Skinned(rigid) => visual::skin::part_mesh(&part.indices, rigid, uvs, colours),
        };
        // FUN_1401bb350: a model's opaque triangles with a vertex alpha over
        // 0x80 write the glow stencil as the map's do (`visual::glow`).
        let mesh = if matches!(alpha, Some(AlphaMode::Opaque | AlphaMode::Mask(_))) {
            let classes: Option<Vec<[f32; 2]>> = match mesh.attribute(Mesh::ATTRIBUTE_COLOR) {
                Some(bevy::mesh::VertexAttributeValues::Float32x4(c)) => Some(
                    c.iter()
                        .map(|v| [if v[3] > 1. { 1. } else { 0. }, 0.])
                        .collect(),
                ),
                _ => None,
            };
            match classes {
                Some(c) if c.iter().any(|v| v[0] > 0.) => {
                    mesh.with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, c)
                }
                _ => mesh,
            }
        } else {
            mesh
        };
        let mesh = meshes.add(mesh);
        let mut entity = commands.spawn((
            ChildOf(parent),
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::default(),
        ));
        if let Parts::Skinned(_) = &vertices {
            entity.insert(visual::skin::SkinnedPart(parent));
        }
        // A character's part with word 0 bit 0 draws again in the blended
        // pass (FUN_1401d0320, `visual::actor_alpha`).
        if shade.is_none() && part.attributes & 1 != 0 {
            let id = entity.id();
            let mut pass = commands.spawn((
                ChildOf(id),
                Mesh3d(mesh),
                Transform::default(),
                Visibility::Inherited,
                visual::actor_alpha::AlphaPass,
            ));
            if let Parts::Skinned(_) = &vertices {
                pass.insert(visual::skin::SkinnedPart(parent));
            }
            entity = commands.entity(id);
        }
        if let Some(set) = &model.textures {
            let environment = model.texture_routes[0].parts[ordinal].environment_ordinal;
            faces.part(set, environment, entity.id(), &material);
        }
        spawned.push((ordinal, Some(entity.id())));
    }
    if let Some(set) = &model.textures {
        faces.finish(commands, set, parent);
    }
    spawned
}

/// Spawns a room's map models and its collision overlay under `parent`,
/// tagged so an area change can remove them.
#[allow(clippy::too_many_arguments)]
/// One mesh of a room: the map chunks merged into it, in chunk order.
pub(super) type TriangleList = (Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<[f32; 4]>);

/// A triangle list's class 0 triangles, then its class 1 (a vertex alpha over
/// 0x80), each in its own order.
pub(super) fn by_class(
    positions: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
) -> TriangleList {
    let class = |k: usize| colors[k * 3..k * 3 + 3].iter().any(|c| c[3] > 1.);
    let count = colors.len() / 3;
    let order: Vec<usize> = (0..count)
        .filter(|&k| !class(k))
        .chain((0..count).filter(|&k| class(k)))
        .flat_map(|k| k * 3..k * 3 + 3)
        .collect();
    (
        order.iter().map(|&i| positions[i]).collect(),
        order.iter().map(|&i| uvs[i]).collect(),
        order.iter().map(|&i| colors[i]).collect(),
    )
}

pub struct MergedChunk {
    /// Texture slot, blend, background group and UV scroll record (0: none).
    pub key: (Option<usize>, u8, u8, u32),
    /// An alpha chunk's place in the transparent sort.
    pub sort: Option<f32>,
    pub bit: u8,
    /// Drawn from its front only (a rewrite map's `map_write::ONE_SIDED`).
    pub one_sided: bool,
    pub positions: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub colors: Vec<[f32; 4]>,
    pub material: Handle<FogMaterial>,
    pub scroll: Option<UvScroll>,
}

#[allow(clippy::too_many_arguments)]
pub fn spawn_room(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
    room: &LoadedRoom,
    parent: Entity,
    show_collision: bool,
    bg_mask: u64,
) {
    let mut texa_workers = Vec::new();
    // Record collision first so blended floor panels can be checked
    // against the walkable surface when the map meshes are registered.
    let mut shadow_receivers = visual::actor_shadow::ShadowReceivers::default();
    for triangle in &room.collision_triangles {
        if triangle.surface_flags & PARTY_STAND != 0 {
            shadow_receivers.add_floor(triangle.corners);
        }
    }
    // The area's type-14 record: screen clear colour and fog (draw-01 §8.1).
    visual::area_fog::set_current(room.environment.map(|e| e.fog));
    // Its light table and COL_ floor light the characters (FUN_140170c10).
    // Then its point lights (type 27), on by the map's groups
    // (FUN_140171b60 with the load's mask).
    let point_lights = room
        .point_lights
        .as_deref()
        .map(|b| visual::actor_light::read_point_lights(b, bg_mask))
        .unwrap_or_default();
    if !point_lights.is_empty() {
        let on = point_lights.iter().filter(|l| l.on).count();
        eprintln!("point lights: {} ({on} on)", point_lights.len());
    }
    commands.insert_resource(
        visual::actor_light::AreaLight::new(
            room.environment.map_or([[0x80; 4]; 16], |e| e.lights),
            room.light_floor.as_ref(),
        )
        .with_points(point_lights),
    );
    if let Some(e) = &room.environment {
        commands.insert_resource(ClearColor(Color::srgb_u8(
            e.clear[0], e.clear[1], e.clear[2],
        )));
    }
    for (part_index, part) in room.rooms.iter().enumerate() {
        // Each environment's CLAMP region is baked into a cropped copy with
        // the exe's address modes and linear filter (draw-01 §4.6).
        let regions: Vec<visual::room::EnvRegion> = part
            .textures
            .iter()
            .map(|t| {
                part.regions.get(&t.environment_ordinal).copied().unwrap_or(
                    visual::room::EnvRegion::new(0, 0, [0; 4], [t.width, t.height]),
                )
            })
            .collect();
        // The HD remaster image of the region where the environment has one
        // (already cropped); an environment with a TEXA animation keeps the
        // original, whose texels the animation's sprites overwrite.
        let handles: Vec<_> = part
            .textures
            .iter()
            .zip(&regions)
            .enumerate()
            .map(|(i, (t, r))| {
                // Already on the GPU: put there while Sora was next door
                // (`area::read_ahead::upload_ahead`).
                if let Some(Some(handle)) = part.uploaded.get(i) {
                    return handle.clone();
                }
                let animated = part.texa.iter().any(|x| x.env == t.environment_ordinal);
                let hd = part
                    .hd
                    .get(i)
                    .and_then(Option::as_ref)
                    .filter(|_| !animated);
                // Opt-in (`texture_limit::compressed_maps`): the image as
                // its file's BC3 blocks, on the same sampler.
                if !animated && let Some(b) = part.hd_bc3.get(i).and_then(Option::as_ref) {
                    return visual::room::bc3_region_image(b, r.wrap, images);
                }
                // The HD image keeps its mip chain on the exe's
                // anisotropic map sampler (`visual::room::map_sampler`).
                // (Borrowed: the levels are copied once, into the upload.)
                if let Some(hd) = hd {
                    let mut levels = vec![hd.pixels_rgba.as_slice()];
                    levels.extend(part.hd_mips.get(i).into_iter().flatten().map(Vec::as_slice));
                    return visual::room::mipped_region_image(
                        hd.width, hd.height, &levels, r.wrap, images,
                    );
                }
                let (w, h, px) = r.crop_rgba(t);
                visual::room::region_image(w, h, px, r.wrap, animated, images)
            })
            .collect();
        // A rewrite map's picture drawn texel by texel (a chunk that shows
        // it has `map_write::SHARP`): the nearest texel, not smoothed.
        for (i, t) in part.textures.iter().enumerate() {
            let sharp = part.model.chunks.iter().any(|c| {
                c.texture_index == t.environment_ordinal as i16
                    && (c.header_words[1] >> 16) as u16 & data::map_write::SHARP != 0
            });
            if sharp && let Some(mut image) = images.get_mut(&handles[i]) {
                image.sampler = visual::room::sharp_sampler(regions[i].wrap);
            }
        }
        for t in &part.texa {
            if let Some(i) = part
                .textures
                .iter()
                .position(|x| x.environment_ordinal == t.env)
            {
                texa_workers.push(TexaWorker {
                    image: handles[i].clone(),
                    texa: t.clone(),
                    origin: [regions[i].crop[0], regions[i].crop[1]],
                    player: visual::room::TexaPlayer::default(),
                    shown: None,
                });
            }
        }
        // The alpha pass in the exe's batch order (draw-01 §3.3), by a fixed
        // place in the transparent sort (`SortOrder`).
        let order = {
            let descriptors: Vec<_> = part
                .model
                .chunks
                .iter()
                .map(|c| {
                    let [_, w1, w2, w3] = c.header_words;
                    (
                        w1 as u16,
                        (w1 >> 16) as u16,
                        w2 as u16,
                        (w2 >> 16) as i16,
                        w3 as u16,
                    )
                })
                .collect();
            visual::room::draw_order(
                &descriptors,
                &part.chunk_bits,
                visual::room::isolated_textures(descriptors.len(), part.model.header_words),
            )
        };
        // The sky's phases come before the map's, and both before the objects'
        // alpha, which reach about 7e5 in distance.
        let sort_base = if part.name.starts_with(b"SK") {
            -8.0e6
        } else {
            -4.0e6
        };
        // Opaque chunks drawn with the same texture and UV scroll record share
        // one material, so the renderer can batch them and a scroll rewrites
        // one material a tick, not one per chunk.
        let mut shared: HashMap<(Option<usize>, u32, bool), Handle<FogMaterial>> = HashMap::new();
        // Rooms hold thousands of small chunks, each a draw of its own (and
        // an entity to extract every frame). Chunks that also share a
        // background group become one mesh: opaque ones anywhere in the
        // list (depth decides), alpha ones only with their neighbour in the
        // batch order, so the blending order stands.
        let mut merged: Vec<MergedChunk> = Vec::new();
        let mut opaque: HashMap<(Option<usize>, u8, u32, bool), usize> = HashMap::new();
        let mut last_alpha = None;
        let mut in_order: Vec<usize> = (0..part.model.chunks.len()).collect();
        in_order.sort_by_key(|&c| order[c]);
        for chunk_index in in_order {
            let chunk = &part.model.chunks[chunk_index];
            if chunk.indices.is_empty() {
                continue;
            }
            let bit = part
                .chunk_bits
                .get(chunk_index)
                .copied()
                .unwrap_or(visual::room::NO_GROUP);
            let vertex = |i: &u32| &chunk.vertices[*i as usize];
            let positions: Vec<[f32; 3]> = chunk
                .indices
                .iter()
                .map(|i| vertex(i).position_bits.map(f32::from_bits))
                .collect();
            let texture_slot = part
                .textures
                .iter()
                .position(|t| t.environment_ordinal as i16 == chunk.texture_index);
            let (scale, offset) = texture_slot.map_or(([1.; 2], [0.; 2]), |i| {
                (regions[i].scale, regions[i].offset)
            });
            let uvs: Vec<[f32; 2]> = chunk
                .indices
                .iter()
                .map(|i| {
                    let uv = vertex(i).uv_bits.map(f32::from_bits);
                    [uv[0] * scale[0] + offset[0], uv[1] * scale[1] + offset[1]]
                })
                .collect();
            let colors: Vec<[f32; 4]> = chunk
                .indices
                .iter()
                .map(|i| vertex(i).color_bits.map(f32::from_bits))
                .collect();
            let texture = texture_slot.map(|i| handles[i].clone());
            // UVSC: fc bits 1..5 hold the record index + 1; repeat modes only.
            let scroll_id = (chunk.header_words[3] >> 1) & 0x1f;
            let scroll = (scroll_id != 0)
                .then(|| part.uv_scroll.iter().find(|r| r.0 + 1 == scroll_id))
                .flatten()
                .zip(texture_slot);
            // Sky layer 0 is never fogged (draw-01 §4.5).
            let sky0 = part.name == *b"SK0";
            // A rewrite map's chunk drawn from its front only (the game's
            // own are drawn from both sides).
            let one_sided = (chunk.header_words[1] >> 16) as u16 & data::map_write::ONE_SIDED != 0;
            let blend = if chunk.transparency_flag == 0 {
                0
            } else if chunk.header_words[3] & 0x40 != 0 {
                1
            } else if chunk.header_words[3] & 0x80 != 0 {
                3
            } else {
                2
            };
            let base = StandardMaterial {
                base_color: if texture.is_some() {
                    Color::WHITE
                } else {
                    Color::srgb(1., 0., 1.)
                },
                base_color_texture: texture,
                unlit: true,
                cull_mode: one_sided.then_some(bevy::render::render_resource::Face::Back),
                // GS TEST: opaque pass keeps alpha > 31.5/255
                // (AREF 0x10); the alpha pass blends, additive when
                // the descriptor's fc bit 6 is set, subtractive when
                // only bit 7 is (FUN_1401cf5e0, draw-01 §3-4; Multiply
                // stands for it: `area_fog`).
                alpha_mode: match blend {
                    0 => AlphaMode::Mask(31.5 / 255.),
                    1 => AlphaMode::Add,
                    3 => AlphaMode::Multiply,
                    _ => AlphaMode::Blend,
                },
                ..default()
            };
            let mut add = |base| {
                if sky0 {
                    materials.add_plain(base)
                } else {
                    materials.add_fogged(base)
                }
            };
            let record_id = if scroll.is_some() { scroll_id } else { 0 };
            let key = (texture_slot, blend, bit, record_id);
            let into = if blend == 0 {
                opaque
                    .get(&(texture_slot, bit, record_id, one_sided))
                    .copied()
            } else {
                last_alpha.filter(|&last: &usize| {
                    merged[last].key == key && merged[last].one_sided == one_sided
                })
            };
            if let Some(i) = into {
                let m = &mut merged[i];
                m.positions.extend(positions);
                m.uvs.extend(uvs);
                m.colors.extend(colors);
                continue;
            }
            // (An alpha run's material holds its place in the order.)
            let material = if blend == 0 {
                shared
                    .entry((texture_slot, record_id, one_sided))
                    .or_insert_with(|| add(base))
                    .clone()
            } else {
                add(base)
            };
            let scroll = scroll.map(|(record, slot)| {
                let r = &regions[slot];
                UvScroll {
                    material: material.clone(),
                    speed: [record.1, record.2],
                    ratio: [
                        if r.wrap[0] { r.scroll_ratio[0] } else { 0. },
                        if r.wrap[1] { r.scroll_ratio[1] } else { 0. },
                    ],
                    scale: r.scale,
                    counts: None,
                }
            });
            if blend == 0 {
                opaque.insert((texture_slot, bit, record_id, one_sided), merged.len());
            } else {
                last_alpha = Some(merged.len());
            }
            merged.push(MergedChunk {
                key,
                sort: (blend != 0)
                    .then(|| sort_base + (part_index * 65536) as f32 + order[chunk_index] as f32),
                bit,
                one_sided,
                positions,
                uvs,
                colors,
                material,
                scroll,
            });
        }
        for m in merged {
            let (texture, blend, group, scroll) = m.key;
            let floor_extension = blend == 2
                && scroll == 0
                && texture.is_some()
                && opaque.contains_key(&(texture, group, scroll, m.one_sided));
            let receives = ((blend == 0 || floor_extension) && part.name[..2] != *b"SK")
                .then(|| m.positions.clone());
            let mut entity = commands.spawn((
                ChildOf(parent),
                RoomPart,
                BgChunk(m.bit),
                if visual::room::chunk_visible(m.bit, bg_mask) {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                },
                Mesh3d(meshes.add({
                    let classes = (m.key.1 == 0).then(|| {
                        let alphas: Vec<f32> = m.colors.iter().map(|c| c[3]).collect();
                        visual::glow::triangle_classes(&alphas)
                    });
                    // A batch draws its class 0 triangles before its class 1
                    // (FUN_1401b9b30).
                    let (positions, uvs, colors) = if m.key.1 != 0 {
                        by_class(m.positions, m.uvs, m.colors)
                    } else {
                        (m.positions, m.uvs, m.colors)
                    };
                    let drawn = visual::room::static_mesh(positions, uvs, colors);
                    // The opaque pass's glow stencil (FUN_1401ba2c0).
                    match classes {
                        Some(c) => drawn.with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, c),
                        None => drawn,
                    }
                })),
                MeshMaterial3d(m.material),
                Transform::default(),
            ));
            if let Some(scroll) = m.scroll {
                entity.insert(scroll);
            }
            if let Some(place) = m.sort {
                entity.insert(visual::mesh_upload::SortOrder(place));
            }
            if part.name[..2] == *b"SK" {
                entity.insert(room_planes::SkyChunk);
            }
            if let Some(positions) = receives {
                if floor_extension {
                    shadow_receivers.add_blended_floor(entity.id(), &positions);
                } else {
                    shadow_receivers.add_chunk(entity.id(), &positions);
                }
            }
        }
    }
    commands.insert_resource(shadow_receivers);
    // Collision overlay (F1): walkable floors green, walls red.
    let mut positions = Vec::new();
    let mut colors = Vec::new();
    for triangle in &room.collision_triangles {
        let t = &triangle.corners;
        let normal = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
        let stand = triangle.surface_flags & PARTY_STAND != 0;
        let collide = triangle.surface_flags & PARTY_COLLIDE != 0;
        let color = if normal.y.abs() >= FLOOR_MIN_NORMAL_Y && stand {
            [0.1, 1., 0.2, 0.35]
        } else if collide {
            [1., 0.15, 0.1, 0.35]
        } else {
            // Not used by the player controller.
            [0.2, 0.4, 1., 0.15]
        };
        for v in t {
            positions.push((*v + Vec3::Y * 2.).to_array());
            colors.push(color);
        }
    }
    if !texa_workers.is_empty() {
        eprintln!("{} TEXA texture animation(s) running", texa_workers.len());
    }
    commands.insert_resource(TexaWorkers {
        list: texa_workers,
        last_tick: u64::MAX,
    });
    let corners = positions.len();
    commands.spawn((
        CollisionOverlay,
        RoomPart,
        ChildOf(parent),
        Mesh3d(meshes.add(visual::room::static_mesh(
            positions,
            vec![[0., 0.]; corners],
            colors,
        ))),
        MeshMaterial3d(materials.add_fogged(StandardMaterial {
            base_color: Color::WHITE,
            unlit: true,
            cull_mode: None,
            alpha_mode: AlphaMode::Blend,
            ..default()
        })),
        Transform::default(),
        if show_collision {
            Visibility::Visible
        } else {
            Visibility::Hidden
        },
    ));
}

/// `setup`'s system parameters.
#[derive(SystemParam)]
pub struct SetupParams<'w, 's> {
    commands: Commands<'w, 's>,
    startup: ResMut<'w, Startup>,
    game: ResMut<'w, Game>,
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<FogMaterial>>,
    plain_materials: ResMut<'w, Assets<StandardMaterial>>,
    images: ResMut<'w, Assets<Image>>,
    talk: Option<ResMut<'w, Talk>>,
    frame: ResMut<'w, Ui2dFrame>,
    windows: Query<'w, 's, &'static Window>,
    area: Option<Res<'w, AreaRes>>,
    layout_materials: ResMut<'w, Assets<visual::overlay::LayoutMaterial>>,
}

pub fn setup(params: SetupParams) {
    let SetupParams {
        mut commands,
        mut startup,
        mut game,
        mut meshes,
        mut materials,
        mut plain_materials,
        mut images,
        talk,
        mut frame,
        windows,
        area,
        mut layout_materials,
    } = params;
    let room = startup.room.take().expect("room retained for setup");
    let mut compose = Compose {
        scene: Handle::default(),
        scene_sheet: 0,
        snapshot_sheet: None,
        hud_sheet: None,
        iris_sheet: None,
        white_sheet: None,
        stable_frames: 0,
    };
    let enemy_model = startup.enemy_model.take();
    if let Some(HudSource {
        sheets,
        friend_faces,
        field,
        mut iris,
        stats: (hp, mp),
        menu,
    }) = startup.hud.take()
    {
        // Test-room choices for values the opening room does not define:
        // full HP/MP from PLRP, normal drive mode with three full bars.
        let stats = GaugeStats {
            hp,
            max_hp: hp,
            mp,
            max_mp: mp,
            drive_mode: 1,
            drive: 0,
            drive_level: 3,
            drive_max: 3,
            mp_charge: None,
            form_bars: 0,
            form_time: 0.,
            form_max_time: 0.,
        };
        // The sheets' own scale until the first frame sizes it to the window
        // (`resize_hud`).
        let scale = [sheets[0].texel_scale as f32; 2];
        let [width, height] = visual::hud_canvas::canvas_size(scale);
        let mut image = Image::new(
            Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            vec![0; (width * height * 4) as usize],
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD,
        );
        image.sampler = ImageSampler::linear();
        visual::hud_canvas::prepare_target(&mut image);
        let image = images.add(image);
        // The 16:9 HUD canvas over the whole window, composed in gamma space
        // after the scene.
        compose.hud_sheet = Some(frame.add_image(image.clone(), [width, height], true));
        // (Afterwards only the iris's sequence is read: its picture lives
        // on the GPU.)
        if let Some(i) = iris.as_mut() {
            compose.iris_sheet = Some(frame.add_sheet(
                &mut images,
                std::mem::take(&mut i.texture_rgba),
                i.texture_size,
                i.texel_scale as f32,
            ));
            compose.white_sheet = Some(frame.add_sheet(&mut images, vec![255; 16], [2, 2], 1.));
        }
        let mut slots = visual::hud_slots::HudSlots::default();
        commands.insert_resource(Hud {
            panels: Default::default(),
            treasure: Default::default(),
            exp_popups: Default::default(),
            next_exp: visual::field_counter::Counter::new(visual::field_counter::Kind::NextExp),
            munny_window: visual::field_counter::Counter::new(visual::field_counter::Kind::Munny),
            info_bar: Default::default(),
            radar: None,
            radar_key: None,
            radar_loading: None,
            limit_hud: None,
            widgets_hidden: false,
            mission_gauges: None,
            mission_counts: None,
            mission_timer: None,
            mission_watch: None,
            mission_banner: None,
            cycle_prompt: None,
            menu_skin: None,
            object_skin: None,
            gauge: Gauge::new(
                &sheets.iter().map(|s| &s.sequence).collect::<Vec<_>>(),
                &stats,
            ),
            friends: [None, None, None],
            friend_players: [None; 3],
            seat_faces: [None; 4],
            friend_faces,
            enemy_gauge: EnemyGauge::new(&sheets[0].sequence, &mut slots),
            scan: Default::default(),
            slots,
            field,
            reticle: Default::default(),
            reticle_draw: None,
            reaction_marker: Default::default(),
            limit_reticle: None,
            sheets,
            iris,
            menu: menu.map(|(sheet, font, icons, labels)| {
                // Test-room choices for the opening state: Magic and Drive
                // have no entries yet (colour 5), Items is usable.
                let items = labels
                    .into_iter()
                    .zip([(1, 0), (2, 5), (3, 0), (4, 5)])
                    .map(|(label, (icon, colour))| Item {
                        label,
                        icon,
                        colour,
                    })
                    .collect();
                let mut menu = CommandMenu::new(&sheet.sequence, items);
                // The Magic row opens submenu 1 (command-01 section 0.6).
                menu.opens = vec![None, Some(1), Some(2), None];
                MenuState {
                    menu,
                    sheet,
                    font,
                    icons,
                    layout: None,
                    language: "us".into(),
                }
            }),
            stats,
            image,
            scale,
            updated: true,
            forget: false,
            compare: hud_compare::HudCompare::from_env(scale[0]),
        });
    }
    // Scene data stays in source coordinates under one root. The exe maps
    // them to the screen without a mirror (model +X on screen right,
    // camp-03 §1.4), as the rotation from_world does.
    let world = commands
        .spawn((
            Transform::default(),
            Visibility::default(),
            visual::smoothing::SmoothRoot,
        ))
        .id();
    if let Some(arena) = startup.arena_mesh.take() {
        let (w, h, rgba) = arena.texture;
        let texture = rgba_image(w, h, rgba, &mut images);
        commands.spawn((
            ChildOf(world),
            ArenaFloor,
            Mesh3d(meshes.add(mesh(arena.positions, arena.uvs, arena.colors))),
            MeshMaterial3d(materials.add_fogged(StandardMaterial {
                base_color: Color::WHITE,
                base_color_texture: Some(texture),
                unlit: true,
                cull_mode: None,
                ..default()
            })),
            Transform::default(),
        ));
    }
    spawn_room(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &room,
        world,
        game.unattended.show_collision,
        area.as_ref().map_or(!0, |a| a.current.state.setup.bg_mask),
    );
    if let Some(a) = &area {
        spawn_bobs(
            &mut commands,
            &mut meshes,
            &mut materials,
            &mut images,
            &a.current,
            world,
            a.current.state.setup.bg_mask,
        );
        chest::spawn(
            &mut commands,
            &mut meshes,
            &mut materials,
            &mut images,
            &a.current,
            world,
        );
        piece::spawn(
            &mut commands,
            &mut meshes,
            &mut materials,
            &mut images,
            &a.current,
            world,
        );
        spawn_field_npcs(
            &mut commands,
            &mut meshes,
            &mut materials,
            &mut images,
            &a.source,
            &a.current,
            world,
            0,
        );
    }
    // A pool of spell-volume placeholders (the most volumes live at once).
    let unit = meshes.add(Sphere::new(1.).mesh().ico(3).unwrap());
    for i in 0..16 {
        commands.spawn((
            SpellVolume(i),
            ChildOf(world),
            Mesh3d(unit.clone()),
            MeshMaterial3d(plain_materials.add(StandardMaterial {
                base_color: Color::srgba(1., 1., 1., 0.3),
                unlit: true,
                alpha_mode: AlphaMode::Blend,
                cull_mode: None,
                ..default()
            })),
            Transform::default(),
            Visibility::Hidden,
        ));
    }
    commands.insert_resource(SceneRoot(world));
    let mut actor = startup.actor.take().expect("actor retained for setup");
    let weapon = startup.weapon.take().expect("weapon retained for setup");
    let pose = game.clip_poses[game.poses[&(Action::Idle, false)]].frame(0);
    let root = commands
        .spawn((
            SoraRoot,
            ChildOf(world),
            Transform::from_translation(Vec3::from_array(game.sora.player.position)),
            Visibility::default(),
        ))
        .id();
    let idle = &game.clip_poses[game.poses[&(Action::Idle, false)]];
    let (skinned, part_indices) = spawn_sora_body(
        &mut commands,
        &actor,
        idle,
        &pose,
        root,
        &mut meshes,
        &mut materials,
        &mut images,
    );
    game.body_display.sora_skinned = skinned;
    // Tz::MenuObj's member 0: Sora's walk (motion 0x8b = slot 6) rendered
    // off-screen on layer 3 and pasted into the camp (camp-03 spec). Menu
    // space: (mx, my, mz + 100) seen from (0, 50, 800) toward (0, 0, -55),
    // i.e. the game's view turned 180° about X (no mirror).
    let walk = game.poses[&(Action::Walk, false)];
    let walk_pose: Vec<Vec3> = {
        let c = &game.clip_poses[walk];
        c.frame(0).iter().map(|p| *p + c.root[0]).collect()
    };
    // Skinned on the GPU like Sora's body: the same frame as bone matrices.
    let walk_bones: Option<Vec<Mat4>> = skinned.then(|| {
        let c = &game.clip_poses[walk];
        let lift = Mat4::from_translation(c.root[0]);
        c.frame_bones(0).into_iter().map(|b| lift * b).collect()
    });
    let walk_menu_pose = match &walk_bones {
        Some(b) => MenuPose::Bones(b),
        None => MenuPose::Vertices(&walk_pose),
    };
    // Each slot renders alone into its own target (camp-03 §5.1: RT1 is
    // cleared and drawn per member): Sora on MENU_LAYER, the members on
    // the layers after it.
    let sheet = spawn_menu_slot(
        &mut commands,
        0,
        &actor,
        walk_menu_pose,
        &mut meshes,
        &mut materials,
        &mut images,
        &mut frame,
    );
    let friends = std::mem::take(&mut startup.menu_friends)
        .into_iter()
        .enumerate()
        .map(|(i, friend)| {
            let f = friend?;
            let model = f.model.model();
            let sheet = spawn_menu_slot(
                &mut commands,
                i + 1,
                model,
                f.walk.frames.at(0),
                &mut meshes,
                &mut materials,
                &mut images,
                &mut frame,
            );
            Some(MenuFriendView {
                body: f.body,
                sheet,
                indices: model.parts.iter().map(|p| p.indices.clone()).collect(),
                frames: f.walk.frames,
                length: f.walk.length,
            })
        })
        .collect();
    commands.insert_resource(journal_model::JournalModelSlot::default());
    commands.insert_resource(shop_room::ShopPoints::default());
    let menu_indices: Vec<Vec<u32>> = actor.parts.iter().map(|p| p.indices.clone()).collect();
    let mut menu_model = MenuModel {
        sheet,
        clip: walk,
        body: 0,
        skinned,
        vertices: menu_friend::vertex_count(&menu_indices),
        indices: menu_indices,
        friends,
        last_time: None,
        steps: 0,
    };
    let skinning = std::mem::take(&mut actor.skinning);
    commands.insert_resource(SoraRig { skinning });
    let hand = commands
        .spawn((
            WeaponRoot,
            ChildOf(root),
            Transform::from_matrix(game.clip_poses[game.poses[&(Action::Idle, false)]].weapon[0]),
            Visibility::default(),
        ))
        .id();
    // The weapon's bind pose places it by its own root joint; express it in
    // that joint's space so the actor's weapon joint replaces it.
    let weapon_root = Mat4::from_cols_array(&weapon.poses[0].matrix_bits[0].map(f32::from_bits));
    let weapon_pose: Vec<Vec3> = weapon.poses[0]
        .position_bits
        .iter()
        .map(|p| {
            weapon_root
                .inverse()
                .transform_point3(Vec3::from_array(p.map(f32::from_bits)))
        })
        .collect();
    // With the weapon's own motion, its posed vertices are already in the
    // hand joint's space; otherwise fall back to the bind pose above.
    let battle_idle = &game.clip_poses[game.poses[&(Action::Idle, true)]];
    let weapon_bones = battle_idle
        .weapon_bones(0, 0)
        .or_else(|| weapon_bind_bones(&weapon));
    let weapon_pose = battle_idle.weapon_frame(0, 0).unwrap_or(weapon_pose);
    let mut weapon_indices = Vec::new();
    let (weapon_skinned, weapon_parts) = spawn_weapon(
        &mut commands,
        &weapon,
        &weapon_pose,
        weapon_bones,
        hand,
        &mut meshes,
        &mut materials,
        &mut images,
    );
    game.body_display.weapon_skinned = weapon_skinned.is_some();
    game.body_display.weapon_rigid = weapon_skinned.unwrap_or_default();
    for (ordinal, entity) in weapon_parts {
        weapon_indices.push(weapon.parts[ordinal].indices.clone());
        if let Some(entity) = entity {
            commands.entity(entity).insert(WeaponPart(ordinal));
        }
    }
    game.body_display.weapon_indices = weapon_indices;
    if let (Some(model), Some(rt)) = (&enemy_model, game.enemy.as_mut()) {
        let e = &rt.enemy;
        let pose = &rt.clips.0[&e.motion].frames[0];
        let root = commands
            .spawn((
                EnemyRoot,
                ChildOf(world),
                Transform::from_translation(Vec3::from_array(e.position))
                    .with_rotation(Quat::from_rotation_y(e.yaw)),
                Visibility::default(),
            ))
            .id();
        let mut indices = Vec::new();
        for (ordinal, entity) in spawn_model(
            &mut commands,
            model,
            pose,
            root,
            &mut meshes,
            &mut materials,
            &mut images,
        ) {
            indices.push(model.parts[ordinal].indices.clone());
            if let Some(entity) = entity {
                commands.entity(entity).insert(EnemyPart(ordinal));
            }
        }
        rt.indices = indices;
    }
    // Donald and Goofy: one root per member with a mesh per model part. A
    // loaded save's reorder (`follow_party_table` in `apply_game`) is still
    // to come to the meshes (`renumber`): they take the numbers it moves.
    for (k, member) in game.party.iter().enumerate() {
        let i = party_room::mesh_number(&game, k);
        let kind = &member.kind;
        let Some(idle) = kind.motions.get(&0) else {
            continue;
        };
        let root = commands
            .spawn((
                party_room::PartyRoot(i),
                ChildOf(world),
                Transform::from_translation(Vec3::from_array(member.follower.position)),
                Visibility::default(),
            ))
            .id();
        party_room::spawn_body(
            &mut commands,
            kind,
            idle,
            root,
            i,
            &mut meshes,
            &mut materials,
            &mut images,
        );
        party_room::spawn_weapon(
            &mut commands,
            kind,
            idle,
            root,
            i,
            &mut meshes,
            &mut materials,
            &mut images,
        );
    }
    // Which bodies are skinned on the GPU (visual::skin), for the logs.
    let skinned: Vec<_> = game
        .party
        .iter()
        .map(|m| serde_json::json!([m.kind.name, party_room::skinned(&m.kind)]))
        .collect();
    let sora_skinned = game.body_display.sora_skinned;
    game.event(serde_json::json!({"event":"gpu_skin","sora":sora_skinned,"party":skinned}));
    if let (Some(model), Some(mut talk)) = (startup.npc_model.take(), talk) {
        let root = commands
            .spawn((
                NpcRoot,
                ChildOf(world),
                Transform::from_translation(talk.position)
                    .with_rotation(Quat::from_rotation_y(talk.yaw)),
                Visibility::default(),
            ))
            .id();
        let mut indices = Vec::new();
        for (ordinal, entity) in spawn_model(
            &mut commands,
            &model,
            &talk.frames[0],
            root,
            &mut meshes,
            &mut materials,
            &mut images,
        ) {
            indices.push(model.parts[ordinal].indices.clone());
            if let Some(entity) = entity {
                commands.entity(entity).insert(NpcPart(ordinal));
            }
        }
        talk.indices = indices;
        // The cross-dissolve: a second camera renders the old view into an
        // image, drawn under the HUD while it fades.
        let snapshot = images.add(visual::room::render_target(
            1280,
            720,
            TextureFormat::Rgba8UnormSrgb,
        ));
        commands.spawn((
            Camera3d::default(),
            // (Unlit, like the main camera: no lights to cluster.)
            bevy::light::cluster::ClusterConfig::None,
            Camera {
                order: -1,
                is_active: false,
                ..default()
            },
            bevy::camera::RenderTarget::Image(snapshot.clone().into()),
            Transform::default(),
            Msaa::Off,
            Tonemapping::None,
            DebandDither::Disabled,
            NoIndirectDrawing,
            visual::effect_draw::scene_compositing(),
            SnapshotCamera,
        ));
        compose.snapshot_sheet = Some(frame.add_image(snapshot, [1280, 720], true));
    }
    game.body_display.part_indices = part_indices;
    game.display = pose;
    // Base Sora's model and Keyblade, respawned on a revert; the camp's Sora
    // is this body until the field's changes (`menu_friend::sync`).
    if let Some(d) = game.drive.as_mut() {
        let actor = Arc::new(actor);
        menu_model.body = Arc::as_ptr(&actor) as usize;
        d.models.insert(0, (actor, weapon, None));
    }
    commands.insert_resource(menu_model);
    // Effect quads: one mesh per blend (GS ALPHA 0x44 blend, 0x48 add).
    if let Some(atlas) = startup.effect_atlas.take() {
        let image = rgba_image(atlas.size[0], atlas.size[1], atlas.rgba, &mut images);
        if let Some(mut i) = images.get_mut(&image) {
            i.sampler = ImageSampler::linear();
        }
        for additive in [false, true] {
            commands.spawn((
                EffectMesh { additive },
                ChildOf(world),
                Mesh3d(meshes.add(mesh(vec![[0.; 3]; 3], vec![[0.; 2]; 3], vec![[0.; 4]; 3]))),
                MeshMaterial3d(materials.add_fogged(StandardMaterial {
                    base_color: Color::WHITE,
                    base_color_texture: Some(image.clone()),
                    unlit: true,
                    cull_mode: None,
                    alpha_mode: if additive {
                        AlphaMode::Add
                    } else {
                        AlphaMode::Blend
                    },
                    ..default()
                })),
                Transform::default(),
            ));
        }
    }
    // The 3D scene renders into an image the 2D pass composes first, so
    // every 2D layer blends in gamma space as the exe's framebuffer does.
    // (`resize_scene` sizes it to the view each frame after.)
    let size = windows
        .single()
        .ok()
        .and_then(visual::overlay::view_size)
        .unwrap_or([1280, 720]);
    compose.scene = images.add(visual::room::render_target(
        size[0],
        size[1],
        TextureFormat::Rgba8UnormSrgb,
    ));
    compose.scene_sheet = frame.add_image(compose.scene.clone(), size, true);
    commands.spawn((
        visual::smoothing::Smoothed,
        Camera {
            order: -2,
            ..default()
        },
        bevy::camera::RenderTarget::Image(compose.scene.clone().into()),
        Projection::Perspective(PerspectiveProjection {
            fov: FollowCamera::new(follow_camera::OUTDOOR, &CameraInput::default()).vertical_fov(),
            near: 5.,
            far: 200_000.,
            ..default()
        }),
        Transform::default(),
        Msaa::Off,
        Tonemapping::None,
        DebandDither::Disabled,
        NoIndirectDrawing,
        // Blends in the PC's gamma space (the effects, T229).
        visual::effect_draw::scene_compositing(),
        visual::glow::camera(false, None),
        // A limit camera event's SeqFocus (`room_camera::camera_control`).
        visual::focus::Focus::default(),
    ));
    // The Drive change's afterimage (drivefx-02 §3): a feedback pass over
    // the scene, idle until a change turns it on.
    let blur = crate::cutscene::blur::Blur::spawn(
        &mut commands,
        &mut meshes,
        &mut layout_materials,
        &mut images,
        &mut frame,
        &compose.scene,
        size,
        Vec::new(),
        [1., 1.],
    );
    commands.insert_resource(Afterimage {
        blur,
        on: false,
        zoom: [1., 1.],
        step: None,
    });
    commands.insert_resource(compose);
}

/// Sora's skinning (the game-over and menu poses are evaluated on it).
#[derive(Resource)]
pub struct SoraRig {
    pub skinning: data::model_pose::Skinning,
}
