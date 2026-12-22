//! A user's own model (a mod's `.glb`, read by `creator::import`) drawn by
//! the rewrite: one mesh per part with its picture, placed by the mod's
//! scale, turn and offset. Mythril Studio's preview and the room's Keyblade
//! both draw it this way. [rewrite design: the original reads only its own
//! model format; the rewrite draws a mod's glTF directly rather than
//! writing that format]
use crate::test_room::{AddFogged, FogMaterial};
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;

/// Where a user's model sits: scaled, turned about x, y, z (degrees), then
/// moved (game units), in its parent's space (a hand joint's for a weapon).
#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
    pub scale: f32,
    pub rotate: [f32; 3],
    pub offset: [f32; 3],
}

impl Default for Placement {
    fn default() -> Self {
        Self {
            scale: 100.,
            rotate: [0.; 3],
            offset: [0.; 3],
        }
    }
}

impl Placement {
    pub fn transform(&self) -> Transform {
        let [x, y, z] = self.rotate.map(f32::to_radians);
        Transform {
            translation: Vec3::from_array(self.offset),
            rotation: Quat::from_euler(EulerRot::XYZ, x, y, z),
            scale: Vec3::splat(self.scale),
        }
    }

    /// The placement a recipe's `model` block names.
    pub fn of(model: &serde_json::Value) -> Self {
        let three = |key: &str| -> [f32; 3] {
            let a = model.get(key).and_then(serde_json::Value::as_array);
            std::array::from_fn(|i| {
                a.and_then(|a| a.get(i))
                    .and_then(serde_json::Value::as_f64)
                    .unwrap_or(0.) as f32
            })
        };
        Self {
            scale: model
                .get("scale")
                .and_then(serde_json::Value::as_f64)
                .unwrap_or(100.) as f32,
            rotate: three("rotate"),
            offset: three("offset"),
        }
    }
}

/// Marks what `spawn` made.
#[derive(Component)]
pub struct ImportedPart;

/// The model's meshes under a holder entity under `parent`; the holder.
/// `layer` puts them on a camera's layer (the Studio's preview).
#[allow(clippy::too_many_arguments)]
pub fn spawn(
    commands: &mut Commands,
    model: &creator::import::Imported,
    place: &Placement,
    parent: Entity,
    layer: Option<RenderLayers>,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
) -> Entity {
    let textures = pictures(model, images);
    let holder = commands
        .spawn((
            place.transform(),
            Visibility::Inherited,
            ChildOf(parent),
            ImportedPart,
        ))
        .id();
    if let Some(layer) = &layer {
        commands.entity(holder).insert(layer.clone());
    }
    let mut made = Vec::new();
    for part in &model.parts {
        let mut mesh = Mesh::new(
            bevy::mesh::PrimitiveTopology::TriangleList,
            bevy::asset::RenderAssetUsages::RENDER_WORLD,
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, part.positions.clone());
        if part.normals.len() == part.positions.len() {
            mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, part.normals.clone());
        }
        if part.uvs.len() == part.positions.len() {
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, part.uvs.clone());
        }
        mesh.insert_indices(bevy::mesh::Indices::U32(part.indices.clone()));
        let c = part.colour;
        // (A sky's part is drawn without fog: `Part::no_fog`.)
        let add: fn(&mut Assets<FogMaterial>, StandardMaterial) -> Handle<FogMaterial> =
            if part.no_fog {
                AddFogged::add_plain
            } else {
                AddFogged::add_fogged
            };
        let material = add(
            materials,
            StandardMaterial {
                base_color: Color::srgba(c[0], c[1], c[2], c[3]),
                base_color_texture: part.image.and_then(|i| textures.get(i).cloned().flatten()),
                // A picture's see-through texels are cut out (as glTF's MASK).
                alpha_mode: if part.image.is_some() {
                    AlphaMode::Mask(0.5)
                } else {
                    AlphaMode::Opaque
                },
                unlit: true,
                // A part drawn from its front only (`Part::one_sided`) has its
                // back faces culled.
                cull_mode: part
                    .one_sided
                    .then_some(bevy::render::render_resource::Face::Back),
                double_sided: !part.one_sided,
                ..default()
            },
        );
        made.push((part.image, material.clone()));
        let e = commands
            .spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(material),
                Transform::default(),
                ChildOf(holder),
                ImportedPart,
            ))
            .id();
        if let Some(layer) = &layer {
            commands.entity(e).insert(layer.clone());
        }
    }
    if let Some(moving) = MovingPictures::of(model, &textures, &made) {
        commands.entity(holder).insert(moving);
    }
    holder
}

/// A user's look (`creator::look`): one mesh per part at `posed` (game
/// units, each part's vertices), kept on the CPU too so each frame's pose
/// can be written into it, under `parent`. The parts' entities, in order.
#[allow(clippy::too_many_arguments)]
pub fn spawn_posable(
    commands: &mut Commands,
    model: &creator::import::Imported,
    posed: &[Vec<[f32; 3]>],
    parent: Entity,
    layer: Option<RenderLayers>,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
) -> Vec<Entity> {
    let textures = pictures(model, images);
    let mut out = Vec::new();
    let mut made = Vec::new();
    for (part, positions) in model.parts.iter().zip(posed) {
        let mut mesh = Mesh::new(
            bevy::mesh::PrimitiveTopology::TriangleList,
            bevy::asset::RenderAssetUsages::default(),
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions.clone());
        if part.uvs.len() == part.positions.len() {
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, part.uvs.clone());
        }
        mesh.insert_indices(bevy::mesh::Indices::U32(part.indices.clone()));
        let c = part.colour;
        // (A sky's part is drawn without fog: `Part::no_fog`.)
        let add: fn(&mut Assets<FogMaterial>, StandardMaterial) -> Handle<FogMaterial> =
            if part.no_fog {
                AddFogged::add_plain
            } else {
                AddFogged::add_fogged
            };
        let material = add(
            materials,
            StandardMaterial {
                base_color: Color::srgba(c[0], c[1], c[2], c[3]),
                base_color_texture: part.image.and_then(|i| textures.get(i).cloned().flatten()),
                // A picture's see-through texels are cut out (as glTF's MASK).
                alpha_mode: if part.image.is_some() {
                    AlphaMode::Mask(0.5)
                } else {
                    AlphaMode::Opaque
                },
                unlit: true,
                // A part drawn from its front only (`Part::one_sided`) has its
                // back faces culled.
                cull_mode: part
                    .one_sided
                    .then_some(bevy::render::render_resource::Face::Back),
                double_sided: !part.one_sided,
                ..default()
            },
        );
        made.push((part.image, material.clone()));
        let e = commands
            .spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(material),
                Transform::default(),
                ChildOf(parent),
                ImportedPart,
                // Posed every frame: its bounds are not its first pose's.
                bevy::camera::visibility::NoFrustumCulling,
            ))
            .id();
        if let Some(layer) = &layer {
            commands.entity(e).insert(layer.clone());
        }
        out.push(e);
    }
    // The moving pictures go with the first part (its parent's faces ask).
    if let (Some(first), Some(moving)) = (out.first(), MovingPictures::of(model, &textures, &made))
    {
        commands.entity(*first).insert(moving);
    }
    out
}

/// The model's pictures as textures; an animated one
/// (`Imported::texture_footers`) kept on the CPU too, so its patches can be
/// painted into it, and repeating when it scrolls.
fn pictures(
    model: &creator::import::Imported,
    images: &mut Assets<Image>,
) -> Vec<Option<Handle<Image>>> {
    model
        .images
        .iter()
        .enumerate()
        .map(|(i, bytes)| {
            let picture = image::load_from_memory(bytes).ok()?.into_rgba8();
            let (w, h) = picture.dimensions();
            let footer = model
                .texture_footers
                .iter()
                .find(|(p, _)| *p == i)
                .map(|f| &f.1);
            if footer.is_none() {
                return Some(visual::room::static_rgba_image(
                    w,
                    h,
                    picture.into_raw(),
                    images,
                ));
            }
            let mut image = Image::new(
                bevy::render::render_resource::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                bevy::render::render_resource::TextureDimension::D2,
                picture.into_raw(),
                bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
                bevy::asset::RenderAssetUsages::default(),
            );
            // A scrolled picture repeats.
            image.sampler = if footer.is_some_and(|f| !f.scrolls.is_empty()) {
                visual::room::map_sampler([true, true])
            } else {
                bevy::image::ImageSampler::nearest()
            };
            Some(images.add(image))
        })
        .collect()
}

/// A user's model's moving pictures (`creator::texture_animation`): each
/// animated picture's patches, played as the game's faces are
/// (`face_animation`: the idle animation, or what the parent's
/// `FaceAsks` ask for), and its UV scrolls. [rewrite design]
#[derive(Component)]
pub struct MovingPictures {
    pictures: Vec<Moving>,
    random: u64,
    seconds: f32,
}

struct Moving {
    image: Option<Handle<Image>>,
    /// The picture's own pixels and size.
    own: Vec<u8>,
    width: u32,
    nodes: Vec<(
        data::model_texture_play::Patch,
        crate::test_room::face_animation::Node,
    )>,
    shown: Vec<Option<u16>>,
    /// UV a second.
    scroll: [f32; 2],
    materials: Vec<Handle<FogMaterial>>,
}

impl MovingPictures {
    fn of(
        model: &creator::import::Imported,
        textures: &[Option<Handle<Image>>],
        made: &[(Option<usize>, Handle<FogMaterial>)],
    ) -> Option<Self> {
        let mut pictures = Vec::new();
        for (picture, footer) in &model.texture_footers {
            let Some((width, height, own)) = model
                .images
                .get(*picture)
                .and_then(|b| data::texture_footer::decode(b))
            else {
                continue;
            };
            let speed = footer.scrolls.iter().fold([0f32; 2], |a, s| {
                let [u, v] = s.pixels_a_second();
                [a[0] + u, a[1] + v]
            });
            let nodes: Vec<_> = footer
                .patches
                .iter()
                .filter(|p| p.x + p.width <= width && p.y + p.height <= height)
                .map(|p| (p.clone(), crate::test_room::face_animation::Node::idle()))
                .collect();
            pictures.push(Moving {
                image: textures.get(*picture).cloned().flatten(),
                own,
                width,
                shown: vec![None; nodes.len()],
                nodes,
                scroll: [speed[0] / width as f32, speed[1] / height as f32],
                materials: made
                    .iter()
                    .filter(|(p, _)| *p == Some(*picture))
                    .map(|(_, m)| m.clone())
                    .collect(),
            });
        }
        (!pictures.is_empty()).then(|| Self {
            pictures,
            random: 0x9e37_79b9_7f4a_7c15 ^ model.images.len() as u64,
            seconds: 0.,
        })
    }
}

/// Plays every user's model's moving pictures (one tick a 60th of a
/// second).
pub fn animate(
    time: Res<Time>,
    mut moving: Query<(&mut MovingPictures, &ChildOf)>,
    asks: Query<&crate::test_room::face_animation::FaceAsks>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let ticks = (time.delta_secs() * 60.).min(8.);
    for (mut m, parent) in &mut moving {
        let m = &mut *m;
        m.seconds += time.delta_secs();
        let asked = asks
            .get(parent.parent())
            .map(|a| a.0.as_slice())
            .unwrap_or(&[]);
        for p in &mut m.pictures {
            for (patch, node) in &mut p.nodes {
                node.step(patch, asked, ticks, &mut m.random);
            }
            let state: Vec<Option<u16>> = p.nodes.iter().map(|(_, n)| n.image()).collect();
            if state != p.shown
                && let Some(mut image) = p.image.as_ref().and_then(|h| images.get_mut(h))
                && let Some(data) = image.data.as_mut()
                && data.len() == p.own.len()
            {
                // The own pixels, each shown patch image over them.
                data.copy_from_slice(&p.own);
                for ((patch, _), shown) in p.nodes.iter().zip(&state) {
                    let Some(pixels) = shown.and_then(|i| patch.images.get(i as usize)) else {
                        continue;
                    };
                    let line = (patch.width * 4) as usize;
                    for row in 0..patch.height {
                        let to = (((patch.y + row) * p.width + patch.x) * 4) as usize;
                        let from = row as usize * line;
                        if let (Some(dst), Some(src)) =
                            (data.get_mut(to..to + line), pixels.get(from..from + line))
                        {
                            dst.copy_from_slice(src);
                        }
                    }
                }
                if visual::env::is_set("KH2RW_FACE_LOG") {
                    eprintln!(
                        "{}",
                        serde_json::json!({"event":"imported_picture",
                        "seconds":m.seconds,"images":state})
                    );
                }
                p.shown = state;
            }
            if p.scroll != [0., 0.] {
                let offset = Vec2::new(
                    (p.scroll[0] * m.seconds).rem_euclid(1.),
                    (p.scroll[1] * m.seconds).rem_euclid(1.),
                );
                let transform = bevy::math::Affine2::from_translation(offset);
                for material in &p.materials {
                    if let Some(mut mat) = materials.get_mut(material) {
                        mat.base.uv_transform = transform;
                    }
                }
            }
        }
    }
}
