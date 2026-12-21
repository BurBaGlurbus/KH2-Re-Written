//! Townspeople: field NPC spawning, their tick and presentation, NPC
//! loading, talks with their camera and the dissolve.

use super::clip_poses::clip_for;
use super::room_area::{AreaRes, RoomPart, SceneRoot};
use super::room_config::{Config, Locator, NpcConfig};
use super::room_input::AUTOPLAY_ADVANCE;
use super::room_load::{bar_entry_typed, read_archive};
use super::room_spawn::{spawn_model, spawn_skinned_unshadowed};
use super::room_state::{CameraOnly, Game, SoraRoot, WeaponRoot};
use super::{npc_motion, reaction_command};
use crate::area::{AreaSource, LoadedArea};
use bevy::prelude::*;
use data::probe_source::ProbeSource;
use data::{model_inspection, motion, object_collision};
use std::collections::HashMap;
use std::path::Path;
use visual::area_fog::FogMaterial;
use visual::hud;
use visual::hud::{Sheet, SystemFont};

/// Component marking a townsperson's root and its mesh parts.
#[derive(Component)]
pub struct FieldNpcRoot(pub usize);

#[derive(Component)]
pub struct FieldNpcPart {
    pub npc: usize,
    pub ordinal: usize,
}

/// Creates the meshes of an area's townspeople under `parent` (tagged
/// `RoomPart` so an area change removes them).
#[allow(clippy::too_many_arguments)]
pub fn spawn_field_npcs(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
    source: &AreaSource,
    area: &LoadedArea,
    parent: Entity,
    from: usize,
) {
    for (i, npc) in area.npcs.iter().enumerate().skip(from) {
        let kind = &source.kinds[npc.kind];
        let root = commands
            .spawn((
                RoomPart,
                FieldNpcRoot(i),
                ChildOf(parent),
                Transform::from_translation(npc.position)
                    .with_rotation(Quat::from_rotation_y(npc.yaw)),
                Visibility::default(),
            ))
            .id();
        // A kind baked as bones is skinned on the GPU from the root's pose.
        let spawned = match npc.frame_pose(&kind.anims) {
            crate::npcs::NpcPose::Bones(bones) => match kind.model.skinning.rigid() {
                Some(rigid) => {
                    commands
                        .entity(root)
                        .insert(visual::skin::SkinPose::new(bones.to_vec()));
                    spawn_skinned_unshadowed(
                        commands,
                        &kind.model,
                        &rigid,
                        root,
                        meshes,
                        materials,
                        images,
                    )
                }
                None => Vec::new(),
            },
            crate::npcs::NpcPose::Vertices(pose) => {
                spawn_model(commands, &kind.model, pose, root, meshes, materials, images)
            }
        };
        for (ordinal, entity) in spawned {
            if let Some(entity) = entity {
                commands
                    .entity(entity)
                    .insert((RoomPart, FieldNpcPart { npc: i, ordinal }));
            }
        }
    }
}

/// The `--npc-tour`'s capture ticks and end.
pub const NPC_TOUR_CAPTURES: [u64; 3] = [25, 45, 90];

pub const NPC_TOUR_END: u64 = 420;

/// One tick of every townsperson, and the choice of whom Talk addresses:
/// the nearest with a script whose reaction sphere holds Sora
/// (FUN_140407de0). Talking NPCs stand still; after a talk they face Sora
/// and wait 60 ticks (rtn after_talk, npc-01 §2.4). The area's talk points
/// (`TalkPoint`: examine points such as F_EX000) are candidates too, by
/// their own REACTION shape.
pub fn field_npc_tick(
    mut game: ResMut<Game>,
    area: Option<ResMut<AreaRes>>,
    talk: Option<ResMut<Talk>>,
    mut tour_poses: Local<HashMap<u16, Vec<Vec3>>>,
    mut sora_push: Local<Vec3>,
    mut talk_point: Local<Option<(u8, u8, usize)>>,
) {
    let (Some(mut area), Some(mut talk)) = (area, talk) else {
        return;
    };
    let AreaRes {
        source,
        current,
        talk_npc,
        was_talking,
        ..
    } = &mut *area;
    // The `--npc-tour`: at tick 30 Sora is put 30 units from the first
    // townsperson with a talk (else the first), so the push shows and the
    // autoplay's Talk finds someone. `KH2RW_NPC_TOUR_TALK` names the talk
    // to go to instead (TT07_MS103's Accessory Shop owner).
    let wanted = std::env::var("KH2RW_NPC_TOUR_TALK")
        .ok()
        .and_then(|v| v.parse::<u16>().ok());
    if game.tours.npc
        && game.tick == 30
        && let Some(n) = current
            .npcs
            .iter()
            .find(|n| {
                n.alive
                    && n.talk != 0
                    && talk_command(&game, n.reaction)
                    && wanted.is_none_or(|w| n.talk == w)
            })
            .or_else(|| current.npcs.iter().find(|n| n.alive))
    {
        game.sora.player.position = [n.position.x + 30., n.position.y, n.position.z];
    }
    // A made room's person sets a story flag as the talk ends
    // (`data::made_story`).
    if *was_talking
        && talk.active.is_none()
        && let Some(i) = *talk_npc
        && let Some(n) = current.npcs.get(i)
        && let Some(flag) = data::made_story::talk_flag(current.world, current.area, n.talk)
        && crate::save_files::raise_made_flag(&flag)
    {
        let tick = game.tick;
        game.event(serde_json::json!({"event":"made_flag","tick":tick,
            "flag":data::made_story::words(&flag),"by":"talk","talk":n.talk}));
    }
    // A code mod hears that a talk ended (host API 1.8, `TALK_ENDED`).
    if *was_talking
        && talk.active.is_none()
        && let Some(i) = *talk_npc
        && let Some(n) = current.npcs.get(i)
    {
        let place = i32::from(current.world) << 8 | i32::from(current.area);
        game.party_state.mod_events.push((
            code_mods::frame::event::TALK_ENDED,
            i32::from(n.talk),
            place,
        ));
    }
    // A code mod hears that a talk began (host API 1.14, `TALK_STARTED`).
    if !*was_talking
        && talk.active.is_some()
        && let Some(i) = *talk_npc
        && let Some(n) = current.npcs.get(i)
    {
        let place = i32::from(current.world) << 8 | i32::from(current.area);
        game.party_state.mod_events.push((
            code_mods::frame::event::TALK_STARTED,
            i32::from(n.talk),
            place,
        ));
    }
    let sora = Vec3::from_array(game.sora.player.position);
    let talking = talk.active.is_some();
    let talks = |command: u16| talk_command(&game, command);
    // (`get`: a room left during a talk has none of its people.)
    if *was_talking
        && !talking
        && let Some(i) = *talk_npc
        && let Some(kind) = current.npcs.get(i).map(|n| n.kind)
    {
        let anims = &source.kinds[kind].anims;
        current.npcs[i].after_talk(anims, sora);
    }
    *was_talking = talking;
    if !talking {
        let mut best: Option<(f32, usize)> = None;
        for (i, n) in current.npcs.iter().enumerate() {
            if !n.alive
                || n.hidden
                || n.talk == 0
                || !talks(n.reaction)
                || !current.scripts.contains_key(&n.talk)
            {
                continue;
            }
            if source.kinds[n.kind].target.is_none() {
                continue;
            }
            let d = (n.position + Vec3::Y * REACTION_SPHERE[2]) - (sora + Vec3::Y * SORA_OBJ[2]);
            let (r, h) = (
                REACTION_SPHERE[0] + SORA_OBJ[0],
                REACTION_SPHERE[1] + SORA_OBJ[1],
            );
            if (d.x * d.x + d.z * d.z) / (r * r) + d.y * d.y / (h * h) < 1. {
                let dist = d.x.hypot(d.z);
                if best.is_none_or(|(b, _)| dist < b) {
                    best = Some((dist, i));
                }
            }
        }
        // A talk point whose REACTION shape holds Sora, nearer than any
        // townsperson.
        let point = current
            .talk_points
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                point_command(&game, p.command) && current.scripts.contains_key(&p.talk)
            })
            .filter_map(|(k, p)| {
                // The shape the command search offers it by: the two must
                // agree, or the point is the talker where no command shows
                // and shows nowhere it can be reached (the Sandlot's
                // notices hang 200 up the walls, their shapes on the
                // ground below).
                let d = p.centre() - (sora + Vec3::Y * SORA_OBJ[2]);
                let (r, h) = (
                    f32::from(p.shape.radius) + SORA_OBJ[0],
                    f32::from(p.shape.height) + SORA_OBJ[1],
                );
                ((d.x * d.x + d.z * d.z) / (r * r) + d.y * d.y / (h * h) < 1.)
                    .then(|| (d.x.hypot(d.z), k))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .filter(|&(d, _)| best.is_none_or(|(b, _)| d < b));
        if let Some((_, k)) = point {
            let p = current.talk_points[k];
            talk.position = p.position;
            talk.yaw = p.yaw;
            talk.home_yaw = p.yaw;
            talk.reaction_shape = Some(p.shape);
            talk.spawn_command = p.command;
            // [U] The object has no TARGET shape for the talk camera
            // (FUN_140175e50): its REACTION shape stands in.
            talk.target = Shape {
                bone: 0,
                offset: Vec3::ZERO,
                pos_h: f32::from(p.shape.position_height),
                radius: f32::from(p.shape.radius),
                height: f32::from(p.shape.height),
            };
            talk.bones = vec![HashMap::new()];
            talk.mark = p.mark.map(|e| Shape {
                bone: e.bone.max(0) as usize,
                offset: Vec3::from_array(e.position.map(f32::from)),
                pos_h: f32::from(e.position_height),
                radius: f32::from(e.radius),
                height: f32::from(e.height),
            });
            let here = (current.world, current.area, k);
            if *talk_point != Some(here) {
                talk.script = current.scripts[&p.talk].clone();
                talk.lines = current.lines.clone();
                *talk_point = Some(here);
                let tick = game.tick;
                game.event(serde_json::json!({"event":"talk_point","tick":tick,
                    "talk":p.talk,"command":p.command,"position":p.position.to_array(),
                    "centre":p.centre().to_array(),"radius":p.shape.radius,
                    "height":p.shape.height}));
            }
            *talk_npc = None;
        } else {
            *talk_point = None;
        }
        match best {
            _ if point.is_some() => {}
            Some((_, i)) => {
                let n = &current.npcs[i];
                let kind = &source.kinds[n.kind];
                let t = kind.target.as_ref().expect("candidate has a target shape");
                talk.position = n.position;
                talk.yaw = n.yaw;
                talk.home_yaw = n.yaw;
                if talk.reaction_shape != kind.reaction || talk.spawn_command != n.reaction {
                    let e = kind.reaction;
                    let tick = game.tick;
                    game.event(
                        serde_json::json!({"event":"talk_reaction_shape","tick":tick,
                        "argument":e.map(|e| e.argument),"group":e.map(|e| e.group),
                        "bone":e.map(|e| e.bone),"position":e.map(|e| e.position),
                        "pos_h":e.map(|e| e.position_height),"radius":e.map(|e| e.radius),
                        "height":e.map(|e| e.height),"spawn_command":n.reaction}),
                    );
                }
                talk.reaction_shape = kind.reaction;
                talk.spawn_command = n.reaction;
                talk.target = Shape {
                    bone: t.bone,
                    offset: t.offset,
                    pos_h: t.pos_h,
                    radius: t.radius,
                    height: t.height,
                };
                // [rewrite design] A made room's person whose model's
                // target shape is too small to frame from (the Moogle's,
                // about 2 units: the game talks to it through its shop, not
                // this camera) is framed from 1.5 m out and 1 m up. (T1383)
                if i64::from(n.talk) >= creator::area::SAYS_TALK && t.radius < 20. {
                    talk.target.radius = 150.;
                    talk.target.height = 100.;
                }
                // The camera shape's bone and the marker's TARGET bone, as
                // posed this tick.
                talk.mark = kind.mark.as_ref().map(|m| Shape {
                    bone: m.bone,
                    offset: m.offset,
                    pos_h: m.pos_h,
                    radius: m.radius,
                    height: m.height,
                });
                talk.bones = vec![
                    n.bone(&kind.anims)
                        .map(|m| (t.bone, m))
                        .into_iter()
                        .chain(kind.mark.as_ref().and_then(|m| {
                            Some((m.bone, n.bone_matrix(&kind.anims, m.bone, t.bone)?))
                        }))
                        .collect(),
                ];
                if *talk_npc != Some(i) {
                    talk.script = current.scripts[&n.talk].clone();
                    talk.lines = current.lines.clone();
                    *talk_npc = Some(i);
                }
            }
            None => {
                talk.position = Vec3::splat(1.0e9);
                *talk_npc = None;
            }
        }
    }
    // Zone pop-in / pop-out (FUN_1403ff000 / FUN_1403fe320 case 5 and
    // FUN_140416270): an spawn-type-2 NPC appears when Sora is inside a
    // kind-1 zone of its spawn point and leaves 5 ticks after he is not.
    let engine_sora = [sora.x, -sora.y, -sora.z];
    let mut random = crate::npcs::Lcg(0x9e37 ^ game.tick as u32);
    let mut events = Vec::new();
    // `func_area_activate_unit` (FUN_1403a4d90 -> FUN_1403ff550): the named
    // sets stop being deferred and their townspeople stand now. [U] Their
    // other entities (enemies, objects) are not made mid-room.
    for name in enemy::world::take_unit_activations() {
        let made = current.state.activate_unit(name, |_| Some((15, 0))).len();
        let mut stood = 0;
        for d in current
            .deferred
            .iter_mut()
            .filter(|d| d.unit == Some(name) && d.npc.is_none())
        {
            let n = crate::area::build_npc(
                &current.state,
                d.kind,
                &d.spawn,
                d.spawn.point,
                source.kinds[d.kind].program,
                &mut random,
            );
            current.npcs.push(n);
            d.npc = Some(current.npcs.len() - 1);
            stood += 1;
        }
        let set = String::from_utf8_lossy(&name.to_le_bytes()).into_owned();
        events.push(serde_json::json!({"event":"area_unit_activated","set":set,
            "entities":made,"townspeople":stood}));
    }
    for d in current.deferred.iter_mut().filter(|d| d.unit.is_none()) {
        let inside = current.state.objects[d.spawn.point].zones.iter().any(|z| {
            let raw = &current.state.objects[d.spawn.point].point.activators[z.activator].raw;
            u16::from_le_bytes([raw[0x2c], raw[0x2d]]) == 1 && z.contains(engine_sora)
        });
        if inside {
            d.away = 0;
            match d.npc {
                None => {
                    let mut n = crate::area::build_npc(
                        &current.state,
                        d.kind,
                        &d.spawn,
                        d.spawn.point,
                        source.kinds[d.kind].program,
                        &mut random,
                    );
                    n.pop_in();
                    events.push(serde_json::json!({"event":"npc_pop_in","serial":n.serial}));
                    current.npcs.push(n);
                    d.npc = Some(current.npcs.len() - 1);
                }
                Some(i) if !current.npcs[i].alive => {
                    current.npcs[i] = crate::area::build_npc(
                        &current.state,
                        d.kind,
                        &d.spawn,
                        d.spawn.point,
                        source.kinds[d.kind].program,
                        &mut random,
                    );
                    current.npcs[i].pop_in();
                    events.push(
                        serde_json::json!({"event":"npc_pop_in","serial":current.npcs[i].serial}),
                    );
                }
                _ => {}
            }
        } else if let Some(i) = d.npc {
            // FUN_140416270: the count runs only while no fade runs (a0c 0)
            // and no talk or event holds the field (FUN_1403abc80); else it
            // starts again.
            if current.npcs[i].fading() || talking {
                d.away = 0;
                continue;
            }
            d.away += 1;
            // The townsperson fades out over ten ticks and is released at
            // zero (`tick_fade`).
            if d.away > 4 && current.npcs[i].alive && current.npcs[i].pop_out() {
                events.push(
                    serde_json::json!({"event":"npc_pop_out","serial":current.npcs[i].serial}),
                );
            }
        }
    }
    if !talking {
        crate::npcs::update_meets(
            &mut current.npcs,
            |k| source.kinds[k].body,
            sora,
            &mut random,
        );
    }
    for (i, n) in current.npcs.iter_mut().enumerate() {
        if !n.alive {
            continue;
        }
        let is_target = talking && *talk_npc == Some(i);
        if is_target && !n.keeps_facing {
            n.yaw = talk.yaw;
        }
        let kind = &source.kinds[n.kind];
        n.tick(&kind.anims, sora, is_target, &mut random);
        n.update_look(kind, sora);
        // The tour's motion log: the clock wrapping shows the loop, and the
        // furthest a vertex moved since the last tick shows any pop.
        if game.tours.npc {
            // (A pose baked as bones is skinned here for the log.)
            let skinned;
            let pose = match n.pose(&kind.anims) {
                crate::npcs::NpcPose::Vertices(v) => v,
                crate::npcs::NpcPose::Bones(b) => {
                    let m: Vec<_> = b.iter().map(Mat4::to_cols_array_2d).collect();
                    skinned = kind
                        .model
                        .skinning
                        .positions_with(&m)
                        .map(|p| p.into_iter().map(Vec3::from_array).collect::<Vec<_>>())
                        .unwrap_or_default();
                    &skinned
                }
            };
            let jump = tour_poses.get(&n.serial).map_or(0., |last| {
                last.iter()
                    .zip(pose)
                    .map(|(a, b)| a.distance(*b))
                    .fold(0., f32::max)
            });
            events.push(serde_json::json!({"event":"npc_motion","tick":game.tick,
                "serial":n.serial,"motion":n.ctl.motion,"clock":n.ctl.clock,
                "blend":n.ctl.blend,"jump":jump,"act":n.act_name(),"look":n.look_weight(),
                "position":n.position.to_array()}));
            tour_poses.insert(n.serial, pose.to_vec());
        }
        if n.tick_fade() {
            events.push(serde_json::json!({"event":"npc_gone","serial":n.serial}));
        }
    }
    // FUN_1403b89a0 / FUN_1403b9090: each one's step and push through the
    // map solve, Sora's and the townspeople's push by FUN_14040ad70.
    events.extend(npc_motion::move_townspeople(
        &mut game,
        &mut current.npcs,
        &source.kinds,
        (*talk_npc).filter(|_| talking),
        &mut sora_push,
    ));
    for e in events {
        game.event(e);
    }
}

/// Creates meshes for townspeople that appeared since the last frame.
pub fn field_npc_spawn_new(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut images: ResMut<Assets<Image>>,
    area: Option<ResMut<AreaRes>>,
    root: Option<Res<SceneRoot>>,
) {
    let (Some(mut area), Some(root)) = (area, root) else {
        return;
    };
    if area.transition.is_some() || area.rendered >= area.current.npcs.len() {
        return;
    }
    spawn_field_npcs(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &area.source,
        &area.current,
        root.0,
        area.rendered,
    );
    area.rendered = area.current.npcs.len();
}

/// A model's vertices as (bone, coordinates), for posed sort centres.
type Rigid = Vec<(u16, [f32; 3])>;

/// A townsperson's root: its place, whether it shows, and its GPU pose.
type NpcRootItems = (
    &'static FieldNpcRoot,
    &'static mut Transform,
    &'static mut Visibility,
    Option<&'static mut visual::skin::SkinPose>,
);

/// Places and poses the townspeople.
#[allow(clippy::too_many_arguments)]
pub fn field_npc_present(
    game: Res<Game>,
    area: Option<Res<AreaRes>>,
    mut roots: Query<NpcRootItems>,
    parts: Query<(Entity, &FieldNpcPart, &Mesh3d, &MeshMaterial3d<FogMaterial>)>,
    added: Query<(), Added<FieldNpcPart>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut shown: Local<Option<u64>>,
    mut rigid: Local<HashMap<usize, Rigid>>,
) {
    let Some(area) = area else { return };
    // Townspeople move and pose once per tick.
    if *shown == Some(game.tick) && added.is_empty() {
        return;
    }
    *shown = Some(game.tick);
    let (kinds, npcs) = (&area.source.kinds, &area.current.npcs);
    for (root, mut t, mut v, skin) in &mut roots {
        if let Some(n) = npcs.get(root.0) {
            t.translation = n.position;
            t.rotation = Quat::from_rotation_y(n.yaw);
            *v = if n.alive && !n.hidden {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
            if let Some(mut skin) = skin
                && n.alive
                && let crate::npcs::NpcPose::Bones(b) = n.pose(&kinds[n.kind].anims)
                && skin.matrices.len() == b.len()
                && skin.matrices != b
            {
                skin.matrices.copy_from_slice(b);
            }
        }
    }
    for (entity, part, handle, material) in &parts {
        let Some(n) = npcs.get(part.npc).filter(|n| n.alive) else {
            continue;
        };
        // The pop-in / pop-out alpha factor (sys+0xa08 → the colour alpha).
        if let Some(mut m) = materials.get_mut(&material.0)
            && (m.base.base_color.alpha() - n.fade).abs() > 1e-4
        {
            m.base.base_color = m.base.base_color.with_alpha(n.fade);
            m.base.alpha_mode = visual::actor_alpha::at(n.fade);
        }
        let kind = &kinds[n.kind];
        let frame = match n.pose(&kind.anims) {
            crate::npcs::NpcPose::Vertices(v) => v,
            // Skinned on the GPU from the root's pose; while it fades it
            // sorts by its posed bounds, as the vertices written below would.
            crate::npcs::NpcPose::Bones(b) => {
                if n.fade < 1. {
                    let rigid = rigid
                        .entry(n.kind)
                        .or_insert_with(|| kind.model.skinning.rigid().unwrap_or_default());
                    visual::mesh_upload::centre(
                        handle.0.id(),
                        entity,
                        visual::skin::posed_centre(
                            &kind.model.parts[part.ordinal].indices,
                            rigid,
                            b,
                        ),
                    );
                }
                continue;
            }
        };
        let positions = kind.model.parts[part.ordinal]
            .indices
            .iter()
            .map(|&i| frame[i as usize].to_array());
        visual::room::set_positions(&mut meshes, &handle.0, positions);
    }
}

/// A collision shape for the talk camera: bone, offset, height offset,
/// radius and height (model space, Y up).
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub bone: usize,
    pub offset: Vec3,
    pub pos_h: f32,
    pub radius: f32,
    pub height: f32,
}

pub struct NpcSource {
    pub model: model_inspection::InspectionModel,
    pub frames: Vec<Vec<Vec3>>,
    pub bones: Vec<HashMap<usize, Mat4>>,
    pub loop_start: u32,
    pub target: Shape,
    pub sheet: Sheet,
    pub font: SystemFont,
    pub lines: HashMap<u32, Vec<u8>>,
    pub colour: u32,
    pub palette: visual::dialogue::Palette,
    pub label: Vec<u8>,
    pub offset: Vec3,
    pub yaw: f32,
    pub script: Vec<visual::dialogue::Op>,
}

/// Sora's OBJ ellipsoid (P_EX100 type 23 entry 1): radius, height and its
/// centre above the root; the towns-person reaction sphere (composed for
/// Axel): centre 200 up, radius 200, height 200 (dialogue-01 §2.2).
pub const SORA_OBJ: [f32; 3] = [35., 55., 85.];

pub const REACTION_SPHERE: [f32; 3] = [200., 200., 200.];

/// cmd 31 "Talk": message 0x81ea.
pub const TALK_LABEL: u32 = 0x81ea;

/// Screen cross-dissolve length (FUN_140163040(8.0, 1): 2 × 8 frames) and
/// the talk camera's field of view (0x14071a290, 60°).
pub const DISSOLVE_FRAMES: u32 = 16;

pub const TALK_FOV: f32 = std::f32::consts::FRAC_PI_3;

/// The party's fade at a talk's start and end (DAT_140623bb4, 10 ticks).
const PARTY_FADE_TICKS: f32 = 10.;

/// The field-talk state: the NPC, the window art and font, the running
/// script and the talk camera (FUN_140401410 / FUN_140400f90).
#[derive(Resource)]
pub struct Talk {
    /// The NPC's REACTION entry and its spawn record's command (+0x2c).
    pub reaction_shape: Option<data::object_collision::Entry>,
    pub spawn_command: u16,
    pub position: Vec3,
    pub yaw: f32,
    pub home_yaw: f32,
    pub tick: u32,
    pub frames: Vec<Vec<Vec3>>,
    pub bones: Vec<HashMap<usize, Mat4>>,
    pub loop_start: u32,
    pub target: Shape,
    /// The TARGET (kind 3) shape the reaction command's marker stands on
    /// (FUN_1403be0f0); None puts the marker at `position`.
    pub mark: Option<Shape>,
    pub indices: Vec<Vec<u32>>,
    pub sheet: Sheet,
    pub font: SystemFont,
    pub lines: HashMap<u32, Vec<u8>>,
    pub colour: u32,
    pub palette: visual::dialogue::Palette,
    /// The Talk label (message 0x81ea), for the slot when the command
    /// table's names lack it.
    pub label: Vec<u8>,
    pub script: Vec<visual::dialogue::Op>,
    /// Script position while talking.
    pub active: Option<usize>,
    pub current: Option<visual::dialogue::TalkWindow>,
    pub closing: Vec<visual::dialogue::TalkWindow>,
    pub wait: f32,
    /// Talk camera eye and target (scene coordinates).
    pub camera: Option<(Vec3, Vec3)>,
    /// Remaining cross-dissolve frames, and a snapshot to take this frame.
    pub dissolve: u32,
    pub snapshot: bool,
    /// The talk ended last tick: the party fades back in now
    /// (FUN_140400f90 yields one frame before it).
    pub fade_in: bool,
    /// A code mod's own talk window (`talk_show`, host API 1.15), with
    /// this room's window art. [rewrite design: the original has no mods]
    pub mod_window: Option<super::mod_ui::ModWindow>,
}

impl Talk {
    /// FUN_1403c9c00's point of one of the target's collision shapes: its
    /// offset through the bone's matrix this tick, raised by the height
    /// offset, placed by the target's position and heading. A shape on the
    /// root (bone code 0x4000, the object's own matrix) or on a bone this
    /// talk does not keep takes the offset on the root, its Y down.
    pub fn shape_centre(&self, s: &Shape) -> Vec3 {
        let local = self
            .bones
            .get((self.tick as usize).min(self.bones.len().saturating_sub(1)))
            .and_then(|b| b.get(&s.bone))
            .map_or(Vec3::new(s.offset.x, -s.offset.y, s.offset.z), |m| {
                m.transform_point3(s.offset)
            });
        self.position + Quat::from_rotation_y(self.yaw) * (local + Vec3::Y * s.pos_h)
    }

    /// Where the reaction command's marker stands over the target
    /// (FUN_140408520 -> FUN_1403bdde0 -> FUN_1403be0f0): its TARGET shape's
    /// centre, else its position.
    pub fn mark_point(&self) -> Vec3 {
        self.mark
            .as_ref()
            .map_or(self.position, |m| self.shape_centre(m))
    }
}

#[derive(Component)]
pub struct NpcRoot;

#[derive(Component)]
pub struct NpcPart(pub usize);

#[derive(Component)]
pub struct SnapshotCamera;

pub fn load_npc(
    source: &ProbeSource,
    base: &Path,
    config: &Config,
    npc: &NpcConfig,
) -> Result<NpcSource, Box<dyn std::error::Error>> {
    let menu = config
        .menu
        .as_ref()
        .ok_or("an NPC needs the menu sources")?;
    let mut models =
        model_inspection::read_selected_models(source, &base.join(&npc.model_selection))?;
    if models.is_empty() {
        return Err("the NPC's archive holds no model".into());
    }
    let mut model = models.remove(0);
    model.merge_parts_by_texture();
    let collision = object_collision::read(bar_entry_typed(
        &read_archive(source, &npc.target_model)?,
        23,
    )?)?;
    let t = collision
        .iter()
        .find(|e| e.kind == object_collision::TARGET && e.bone >= 0)
        .ok_or("no TARGET shape for the talk camera")?;
    let target = match &npc.camera_shape {
        Some(c) => Shape {
            bone: c.bone,
            offset: Vec3::from_array(c.offset),
            pos_h: c.pos_h,
            radius: c.radius,
            height: c.height,
        },
        None => Shape {
            bone: t.bone as usize,
            offset: Vec3::new(
                t.position[0] as f32,
                t.position[1] as f32,
                t.position[2] as f32,
            ),
            pos_h: t.position_height as f32,
            radius: t.radius as f32,
            height: t.height as f32,
        },
    };
    let selected = motion::read_slots(
        source,
        &npc.motion_set.index,
        npc.motion_set.ordinal,
        npc.motion_set.name_hash,
        &[0],
    )?;
    let sel = selected.first().ok_or("NPC idle motion absent")?;
    let (clip, key_start) = clip_for(sel)?;
    let (mut frames, mut bones) = (Vec::new(), Vec::new());
    for offset in 0..=clip.end {
        let (pose, evaluated) = model
            .skinning
            .sample_evaluated(&sel.motion, (key_start + offset) as f32)?;
        let r = Vec3::from_array(evaluated.root_translation);
        frames.push(
            pose.position_bits
                .iter()
                .map(|p| Vec3::from_array(p.map(f32::from_bits)) - r)
                .collect(),
        );
        let mut b = HashMap::new();
        if let Some(m) = pose.matrix_bits.get(target.bone) {
            let mut m = Mat4::from_cols_array(&m.map(f32::from_bits));
            m.w_axis -= r.extend(0.);
            b.insert(target.bone, m);
        }
        bones.push(b);
    }
    fn loc(l: &Locator) -> (&str, usize, [u8; 16]) {
        (l.index.as_str(), l.ordinal, l.name_hash)
    }
    let sheet = hud::load_window_sheet(source, loc(&npc.font_info), loc(&npc.world_messages))?;
    let mut font = hud::load_font(source, loc(&npc.font_image), loc(&npc.font_info), b"evt\0")?;
    // The talk window draws the event font with program 5.
    visual::dialogue::event_font_rgba(&mut font.rgba);
    let texts = hud::load_messages(
        source,
        &npc.messages.index,
        npc.messages.ordinal,
        npc.messages.name_hash,
        &npc.script,
    )?;
    let lines = npc.script.iter().copied().zip(texts).collect();
    let system = read_archive(source, &config.system)?;
    let colour = hud::ftst_colour(&system, visual::dialogue::WINDOW_COLOUR_ID, npc.world)?;
    let palette = hud::ftst_palette(&system, npc.world)?;
    let label = hud::load_messages(
        source,
        &menu.messages.index,
        menu.messages.ordinal,
        menu.messages.name_hash,
        &[TALK_LABEL],
    )?
    .remove(0);
    Ok(NpcSource {
        model,
        frames,
        bones,
        loop_start: clip.loop_start,
        target,
        sheet,
        font,
        lines,
        colour,
        palette,
        label,
        offset: Vec3::from_array(npc.offset),
        yaw: npc.yaw,
        // Composed libretto script: op 1 per message id.
        script: npc
            .script
            .iter()
            .map(|&id| visual::dialogue::Op::Message(id))
            .collect(),
    })
}

/// FUN_140175e50 (flag 1): the target is the shape centre; the eye sits
/// `radius` from it toward the player, raised by `height`.
pub fn talk_camera(talk: &Talk, player: Vec3) -> (Vec3, Vec3) {
    let s = talk.target;
    let centre = talk.shape_centre(&s);
    let toward = ((player - centre) * Vec3::new(1., 0., 1.)).normalize_or(Vec3::Z);
    (centre + toward * s.radius + Vec3::Y * s.height, centre)
}

/// Whether a talk point's command runs its talk script: FUN_1403a8b10's
/// execute 0x1e (F_EX000's "Examine" rows) as well as Talk's 0x1f.
fn point_command(game: &Game, command: u16) -> bool {
    talk_command(game, command)
        || game
            .reaction_commands
            .as_ref()
            .and_then(|c| c.rows.get(&command))
            .is_some_and(|r| r.exec == 0x1e)
}

/// Whether a townsperson's spawn command starts a talk: the dispatcher's
/// case 0x1f (FUN_1403a8b10 → FUN_140401410), "Talk" itself and the
/// commands run as it, such as Day 3's "Take It" (558).
fn talk_command(game: &Game, command: u16) -> bool {
    command == 0x1f
        || game
            .reaction_commands
            .as_ref()
            .and_then(|c| c.rows.get(&command))
            .is_some_and(|r| r.exec == 0x1f)
}

/// One frame of field talk: the NPC's idle, the reaction-command test
/// (FUN_140407de0 / FUN_1404088f0), and while talking the script
/// (FUN_1403ecb60), its windows and Sora turning toward the NPC.
pub fn talk_tick(mut game: ResMut<Game>, talk: Option<ResMut<Talk>>) {
    use visual::dialogue::{Op, TalkWindow};
    let Some(mut talk) = talk else { return };
    let tick = game.tick;
    let autoplay = game.unattended.autoplay.is_some();
    // `simulate` left this tick's Up, Down and Decide queued while Sora was
    // held by the talk: they are the window's alone, taken every tick (also
    // the tick the talk ends, so the press closing it does not swing the
    // Keyblade).
    let choice_presses = if game.talking {
        game.input_queues.take_choice_presses()
    } else {
        [false; 3]
    };
    // Talk taken from the reaction slot this tick (reaction_command.rs: the
    // NPC's sphere, cmd 31, through the command manager's search).
    let rc = game.reaction.pressed_on(reaction_command::TALK).is_some();
    // The townspeople's tour pages on through longer talks, as does a run
    // that names its Talk presses (`KH2RW_TALK_PRESS`, reaction_command.rs).
    let pages = game.tours.npc
        || autoplay && visual::env::is_set("KH2RW_TALK_PRESS")
        || super::story_drive::pages();
    let advance = std::mem::take(&mut game.input_queues.advance_queued)
        || (autoplay && AUTOPLAY_ADVANCE.contains(&tick))
        || (pages && tick > AUTOPLAY_ADVANCE[0] && tick.is_multiple_of(60))
        // [Test] An unattended run reads a code mod's window on.
        || (autoplay && talk.mod_window.is_some() && tick.is_multiple_of(40));
    // The talk motion (0x32) is absent from Axel's set, so he keeps idling.
    talk.tick += 1;
    // FUN_1403c6740: the clock wraps on reaching the motion's length.
    if talk.tick as usize + 1 >= talk.frames.len() {
        talk.tick = talk.loop_start;
    }
    talk.dissolve = talk.dissolve.saturating_sub(1);
    // The party's fade (FUN_1403b77c0 each object tick); one frame after a
    // talk ends it runs back from 0 to 1 (FUN_140400f90).
    let fade = &mut game.party_state.talk_fade;
    if std::mem::take(&mut talk.fade_in) {
        let mut f = enemy::sysobj::Fade::default();
        f.start(0., 1., PARTY_FADE_TICKS);
        *fade = Some(f);
    } else if let Some(f) = fade.as_mut() {
        f.step(1.);
        if f.rate == 0. && f.value >= 1. {
            *fade = None;
        }
    }
    let sora = Vec3::from_array(game.sora.player.position);
    if talk.active.is_none() && rc && !game.versus {
        talk.active = Some(0);
        game.talking = true;
        // Execute 0x1e (an examine point, FUN_1404012c0 -> FUN_140400da0)
        // only turns Sora to the target and runs the script: no camera,
        // dissolve or fade, and the object keeps its heading.
        let examine = game
            .reaction_commands
            .as_ref()
            .and_then(|c| c.rows.get(&talk.spawn_command))
            .is_some_and(|r| r.exec == 0x1e);
        if examine {
            game.event(serde_json::json!({"event":"talk_start","tick":tick,"examine":true}));
        } else {
            // Execute 0x1f (FUN_140401410 -> FUN_140400f90): lock Sora,
            // snap the NPC to face him, cross-dissolve to the talk camera
            // and fade the party out, Sora too (FUN_1403b7810(+0xa08, 1, 0,
            // 10) on FUN_1403d5c50 slots 0..2), so the camera's close-up is
            // of the NPC alone.
            let to_sora = sora - talk.position;
            talk.yaw = to_sora.x.atan2(to_sora.z);
            talk.snapshot = true;
            talk.dissolve = DISSOLVE_FRAMES;
            let cam = talk_camera(&talk, sora);
            talk.camera = Some(cam);
            let mut f = enemy::sysobj::Fade::default();
            f.start(1., 0., PARTY_FADE_TICKS);
            game.party_state.talk_fade = Some(f);
            game.event(serde_json::json!({"event":"talk_start","tick":tick,
                "camera_eye":cam.0.to_array(),"camera_target":cam.1.to_array()}));
        }
    }
    if let Some(mut i) = talk.active {
        // Sora turns toward the target's point (FUN_1403bdde0, the marker's)
        // at his turn rate (FUN_1403b65c0).
        let v = talk.mark_point() - sora;
        let want = v.x.atan2(v.z);
        let step = game.params.turn_speed;
        let delta = (want - game.sora.player.yaw + std::f32::consts::PI)
            .rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        game.sora.player.yaw += delta.clamp(-step, step);
        loop {
            let Some(op) = talk.script.get(i).cloned() else {
                // End: restore facing, camera (with a dissolve), the
                // party's fade and control; an examine had none of them.
                talk.active = None;
                talk.yaw = talk.home_yaw;
                if talk.camera.take().is_some() {
                    talk.snapshot = true;
                    talk.dissolve = DISSOLVE_FRAMES;
                    talk.fade_in = true;
                }
                game.talking = false;
                game.event(serde_json::json!({"event":"talk_end","tick":tick}));
                break;
            };
            match op {
                Op::Message(id) => match talk.current.as_ref().map(|w| w.state) {
                    None => {
                        let text = talk.lines.get(&id).cloned().unwrap_or_default();
                        let window = TalkWindow::new(
                            &talk.sheet.sequence,
                            text,
                            talk.colour,
                            &talk.font.widths,
                        )
                        .with_palette(talk.palette.clone())
                        .with_event_font();
                        game.event(serde_json::json!({"event":"talk_window","tick":tick,
                            "message":id,"size":window.size()}));
                        talk.current = Some(window);
                        break;
                    }
                    Some(3) => {
                        let mut w = talk.current.take().unwrap();
                        w.close();
                        talk.closing.push(w);
                        // The talk window's vt+0x38 (FUN_1403bc170).
                        game.world_signals
                            .mission_signals
                            .push((super::field_tutorial::WINDOW_CLOSED, id as i32));
                        i += 1;
                    }
                    Some(_) => break,
                },
                Op::Wait(frames) => {
                    if talk.wait <= 0. {
                        talk.wait = frames;
                    }
                    talk.wait -= 1.;
                    if talk.wait > 0. {
                        break;
                    }
                    i += 1;
                }
                Op::Stop => i = usize::MAX,
                // FUN_1403ec260's op 3 → FUN_1403aabe0(n, 0): the signal
                // goes to the mission and the area's entries; a world
                // screen's signal opens it instead (the Land of Dragons soldier,
                // Port Royal's helmsman), as a gate's does (FUN_1402e4570).
                Op::Signal(n) => {
                    if visual::world_menu::for_signal(n as i32).is_some() {
                        game.world_signals.world_menu_wanted = Some(n as i32);
                    } else {
                        game.world_signals.mission_signals.push((n as i32, 0));
                    }
                    i += 1;
                }
                Op::Other(..) => i += 1,
            }
            if talk.active.is_some() {
                talk.active = Some(i);
            }
        }
    }
    let mut sounds = Vec::new();
    // A code mod's own window (host API 1.15), up only while no talk of
    // the room's runs: the same presses read it.
    super::mod_ui::talk_step(&mut game, &mut talk, advance, choice_presses, &mut sounds);
    if let Some(w) = talk.current.as_mut() {
        // A page's choice rows (FUN_1403bce30 mode 2) take Up, Down and
        // Decide; the row decided raises its signal (FUN_1403aabe0(s, 0)),
        // as Day 3's "Is strength important?" raises 9 on "You bet it is!".
        // T1182: these used to be read from the queues here, after
        // `simulate` had already emptied them, so a person's presses never
        // reached the rows and the talk softlocked.
        if w.choosing() {
            let [up, down, decide] = choice_presses;
            w.set_choice_input(up, down, decide);
        }
        sounds.extend(w.step(advance));
        if autoplay && w.choosing() {
            // `KH2RW_TALK_CHOICE=<row>` [Test]: the unattended run moves to
            // that row and decides it (else the first row), pressing into
            // the queues for the next tick as the pad does (room_input.rs),
            // so its presses take a person's way through `simulate`.
            // The story drive decides the row that raises its step's
            // signal.
            let row = visual::env::var("KH2RW_TALK_CHOICE")
                .and_then(|v| v.trim().parse::<usize>().ok())
                .or_else(|| super::story_drive::choice_row(&w.page_choices()))
                .unwrap_or(0);
            let at = w.choice_row().unwrap_or(0);
            let q = &mut game.input_queues;
            q.menu_up_queued |= at > row;
            q.menu_down_queued |= at < row;
            q.attack_queued |= at == row && tick.is_multiple_of(30);
        }
        if let Some(signal) = w.take_chosen() {
            game.event(serde_json::json!({"event":"talk_choice","tick":tick,"signal":signal}));
            // The same FUN_1403aabe0 as op 3's: a world screen's signal
            // opens the screen (FUN_1402e4570).
            if visual::world_menu::for_signal(signal).is_some() {
                game.world_signals.world_menu_wanted = Some(signal);
            } else {
                game.world_signals.mission_signals.push((signal, 0));
            }
        }
    }
    for w in &mut talk.closing {
        sounds.extend(w.step(false));
    }
    talk.closing.retain(|w| !w.deleted());
    for s in sounds {
        game.sound_requests.sound_queue.push((s, "talk"));
    }
}

pub fn present_npc(
    talk: Option<Res<Talk>>,
    mut roots: Query<&mut Transform, With<NpcRoot>>,
    parts: Query<(&NpcPart, &Mesh3d)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Some(talk) = talk else { return };
    if let Ok(mut t) = roots.single_mut() {
        t.translation = talk.position;
        t.rotation = Quat::from_rotation_y(talk.yaw);
    }
    let frame = &talk.frames[(talk.tick as usize).min(talk.frames.len() - 1)];
    for (part, handle) in &parts {
        let positions = talk.indices[part.0]
            .iter()
            .map(|&i| frame[i as usize].to_array());
        visual::room::set_positions(&mut meshes, &handle.0, positions);
    }
}

/// FUN_140163040 / FUN_1401635a0: on a camera cut the old frame is
/// snapshotted and drawn over the new view at alpha falling 1 → 0 over 16
/// frames. The snapshot renders the old view with a second camera before
/// `camera_control` moves the main one.
#[allow(clippy::type_complexity)]
pub fn dissolve_present(
    talk: Option<ResMut<Talk>>,
    main: Query<(&Transform, &Projection), CameraOnly>,
    mut snapshot: Query<
        (&mut Camera, &mut Transform, &mut Projection),
        (With<SnapshotCamera>, Without<SoraRoot>, Without<WeaponRoot>),
    >,
) {
    let Some(mut talk) = talk else { return };
    let Ok((mut camera, mut transform, mut projection)) = snapshot.single_mut() else {
        return;
    };
    let mut active = false;
    if std::mem::take(&mut talk.snapshot)
        && let Ok((t, p)) = main.single()
    {
        *transform = *t;
        *projection = p.clone();
        active = true;
    }
    // (Written only when it changes: a written camera is recomputed.)
    if camera.is_active != active {
        camera.is_active = active;
    }
}
