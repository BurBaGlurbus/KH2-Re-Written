//! The camp's party members other than Sora (Tz::MenuObj slots 1 to 3,
//! camp-03): the party slot's MENU_FRIEND object from table `0x1405babf0`
//! ({PLAYER 0x236, MENU_FRIEND_1 0x319, MENU_FRIEND_2 0x31a, MENU_FRIEND_3
//! 0x3ee}), posed on motion 0x8b variant 2 (variants 3, 1, 0 when that slot
//! is empty; `FUN_1403e6230`) and walked in place one tick per camp frame
//! like Sora's (`FUN_1403001b0`).
//!
//! The MENU_FRIEND entries are placeholders (objentry flag 1, model
//! `MENU_FRIEND_n`): `FUN_1403dfeb0` resolves 0x319, 0x31a and 0x3ee through
//! `FUN_1403c3320(slot)` to the object of the world party row's member in
//! that slot (`FUN_1403e2e50`), the object the field shows for it, and its
//! own motion set. Member 0 (0x236) resolves to the current player object
//! (`DAT_142a24fa0`, else `FUN_140405190(form)`), so Sora's Drive form or
//! outfit: `sync_sora` follows the field's body.
use super::menu_models::{
    MenuFrames, MenuFriendView, MenuModel, MenuPose, MenuSlot, spawn_menu_parts, spawn_menu_slot,
};
use super::party_room;
use super::room_state::Game;
use bevy::prelude::*;
use data::path_lookup::Library;
use data::probe_source::ProbeSource;
use data::{model_inspection, motion, objentry};
use player::Action;
use std::sync::Arc;
use visual::area_fog::FogMaterial;
use visual::overlay::Ui2dFrame;
use visual::pause_menu;

/// The camp walk's motion id (`FUN_1402feb20(…, 0x8b, 2, …)`).
const MOTION: u16 = 0x8b;

/// The model a camp member shows: the field member's own body, or (the
/// reserve, who has none in the field) its object's model read for the camp.
pub enum Body {
    Field(Arc<party_room::PartyKind>),
    Own(model_inspection::InspectionModel),
}

impl Body {
    pub fn model(&self) -> &model_inspection::InspectionModel {
        match self {
            Body::Field(kind) => &kind.model,
            Body::Own(model) => model,
        }
    }
}

/// A model's camp walk: the pose at each tick 0..=length, root motion kept
/// (camp-03 §7), and the motion's length in ticks (the walk runs 1..=length).
pub struct Walk {
    pub frames: MenuFrames,
    pub length: f32,
}

pub struct MenuFriend {
    pub model: Body,
    /// The object's model name: the camp reloads when the slot's body is
    /// another.
    pub body: String,
    pub walk: Walk,
}

/// The object `id`'s model and motion set names.
fn names(objects: &[objentry::ObjectEntry], id: u32) -> Result<(String, String), String> {
    let entry = objects
        .iter()
        .find(|o| o.object_id == id)
        .ok_or_else(|| format!("objentry {id:#x} absent"))?;
    Ok((
        String::from_utf8_lossy(&entry.model_name).into_owned(),
        String::from_utf8_lossy(&entry.animation_name).into_owned(),
    ))
}

/// The motion set of the object whose model is `model` (a field member's
/// body names its object by its model).
pub fn set_of(objects: &[objentry::ObjectEntry], model: &str) -> Option<String> {
    objects
        .iter()
        .find(|o| o.model_name == model.as_bytes())
        .map(|o| String::from_utf8_lossy(&o.animation_name).into_owned())
}

/// `model` walking on motion 0x8b of `obj/<set>`.
pub fn walk(
    source: &ProbeSource,
    library: &mut Library,
    model: &model_inspection::InspectionModel,
    set: &str,
) -> Result<Walk, Box<dyn std::error::Error>> {
    let found = library
        .find(&format!("obj/{set}"))
        .ok_or_else(|| format!("obj/{set} is not installed"))?;
    // Field, no weapon: the chooser's order 2, 3, 1, 0 is FUN_1403e6230's
    // variant 2 followed by 3, 2, 1, 0.
    let selection = motion::MotionSetSelection {
        index: found.index.to_string(),
        ordinal: found.ordinal,
        name_hash: found.name_hash,
        battle: false,
        has_weapon: false,
    };
    let selected = motion::read_motion_ids_optional(source, &selection, &[MOTION])?
        .pop()
        .flatten()
        .ok_or_else(|| format!("obj/{set} has no motion {MOTION:#x}"))?;
    let (start, end, fps, _) = selected.motion.frame_window()?;
    if !(1. ..=60.).contains(&fps) || !(0. ..end).contains(&start) {
        return Err(format!("obj/{set} motion {MOTION:#x} frame window {start}..{end}").into());
    }
    // The keys run at 60 a second (one per tick, as the party's clips).
    let length = ((end - start) * 60. / fps).round();
    let key0 = (start * 60. / fps).round();
    // Skinned on the GPU, each tick keeps the matrices the vertices would
    // have been skinned with.
    let frames = if model.skinning.rigid().is_some() && visual::skin::enabled() {
        MenuFrames::Bones(
            (0..=length as usize)
                .map(|k| {
                    let (matrices, _) = model
                        .skinning
                        .evaluated_matrices(&selected.motion, key0 + k as f32)?;
                    Ok(matrices.iter().map(Mat4::from_cols_array_2d).collect())
                })
                .collect::<Result<_, std::io::Error>>()?,
        )
    } else {
        MenuFrames::Vertices(
            (0..=length as usize)
                .map(|k| {
                    let (pose, _) = model
                        .skinning
                        .sample_evaluated(&selected.motion, key0 + k as f32)?;
                    Ok(pose
                        .position_bits
                        .iter()
                        .map(|p| Vec3::from_array(p.map(f32::from_bits)))
                        .collect())
                })
                .collect::<Result<_, std::io::Error>>()?,
        )
    };
    Ok(Walk { frames, length })
}

/// The object `id`'s own model on its camp walk (the reserve's slot).
fn load_object(
    source: &ProbeSource,
    library: &mut Library,
    objects: &[objentry::ObjectEntry],
    id: u32,
) -> Result<MenuFriend, Box<dyn std::error::Error>> {
    let (name, set) = names(objects, id)?;
    let found = library
        .find(&format!("obj/{name}.mdlx"))
        .ok_or_else(|| format!("obj/{name}.mdlx is not installed"))?;
    let mut models =
        model_inspection::read_model_at(source, found.index, found.ordinal, found.name_hash)?;
    if models.is_empty() {
        return Err(format!("obj/{name}.mdlx has no mesh").into());
    }
    let model = models.remove(0);
    let walk = walk(source, library, &model, &set)?;
    Ok(MenuFriend {
        model: Body::Own(model),
        body: name,
        walk,
    })
}

/// A load in progress: the member slot, whose body, and the thread.
pub type Loading = (
    usize,
    String,
    std::thread::JoinHandle<Result<MenuFriend, String>>,
);

/// What a camp slot should show: the field member's body, or the reserve's
/// object.
enum Wanted {
    Field(Arc<party_room::PartyKind>),
    Object(u16),
}

/// What a camp slot's parts and target are made with.
#[derive(bevy::ecs::system::SystemParam)]
pub struct MenuSpawn<'w> {
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<FogMaterial>>,
    images: ResMut<'w, Assets<Image>>,
    frame: ResMut<'w, Ui2dFrame>,
}

/// The camp's members follow the field and the reserve: FUN_14036b760 loads
/// each slot's object, and a card shows no model until it's there. Members
/// 1 and 2 are the field's two, member 3 the reserve. Sora's slot follows
/// his body in the field (`sync_sora`).
pub fn sync(
    mut commands: Commands,
    game: Res<Game>,
    model: Option<ResMut<MenuModel>>,
    roots: Query<(Entity, &MenuSlot)>,
    mut spawn: MenuSpawn,
    mut loading: Local<Option<Loading>>,
) {
    let Some(mut model) = model else { return };
    sync_sora(&mut commands, &game, &mut model, &roots, &mut spawn);
    let Some(src) = game.party_state.party_reload.clone() else {
        return;
    };
    if loading.as_ref().is_some_and(|l| l.2.is_finished())
        && let Some((member, body, thread)) = loading.take()
    {
        match thread.join() {
            Ok(Ok(f)) => show(&mut commands, &mut model, &roots, &mut spawn, member, f),
            Ok(Err(e)) => {
                eprintln!("camp model of member {member} ({body}): {e}");
                // Tried once: its card keeps what it showed, or no model.
                REFUSED
                    .lock()
                    .expect("refused camp models")
                    .push((member, body));
            }
            Err(_) => {}
        }
    }
    if loading.is_some() {
        return;
    }
    let want = game
        .party
        .iter()
        .take(2)
        .enumerate()
        .map(|(i, m)| (i + 1, Wanted::Field(m.kind.clone())))
        .chain(
            game.party_state
                .reserve
                .as_ref()
                .filter(|r| r.object != 0)
                .map(|r| (3, Wanted::Object(r.object))),
        );
    for (member, wanted) in want {
        let body = match &wanted {
            Wanted::Field(kind) => kind.name.to_owned(),
            Wanted::Object(o) => match names(&src.objects, u32::from(*o)) {
                Ok((name, _)) => name,
                Err(_) => continue,
            },
        };
        let held = model
            .friends
            .get(member - 1)
            .and_then(|f| f.as_ref())
            .map(|f| f.body.as_str());
        let refused = REFUSED
            .lock()
            .expect("refused camp models")
            .iter()
            .any(|(m, b)| *m == member && *b == body);
        if held == Some(body.as_str()) || refused {
            continue;
        }
        let src = src.clone();
        let name = body.clone();
        let thread = std::thread::spawn(move || {
            let mut library = Library::open(&src.source).map_err(|e| e.to_string())?;
            match wanted {
                Wanted::Field(kind) => {
                    let set = set_of(&src.objects, kind.name)
                        .ok_or_else(|| format!("no object with model {}", kind.name))?;
                    let walk = walk(&src.source, &mut library, &kind.model, &set)
                        .map_err(|e| e.to_string())?;
                    Ok(MenuFriend {
                        model: Body::Field(kind),
                        body: name,
                        walk,
                    })
                }
                Wanted::Object(o) => {
                    load_object(&src.source, &mut library, &src.objects, u32::from(o))
                        .map_err(|e| e.to_string())
                }
            }
        });
        *loading = Some((member, body, thread));
        return;
    }
}

/// Puts `f` in member `member`'s slot: its parts replace the old ones under
/// the slot's layer, or a new slot (layer, camera, target) is made.
fn show(
    commands: &mut Commands,
    model: &mut MenuModel,
    roots: &Query<(Entity, &MenuSlot)>,
    spawn: &mut MenuSpawn,
    member: usize,
    f: MenuFriend,
) {
    let slot = member - 1;
    if model.friends.len() <= slot {
        model.friends.resize_with(slot + 1, || None);
    }
    let body = f.model.model();
    let sheet = if let Some(Some(old)) = model.friends.get(slot) {
        for (e, r) in roots {
            if r.0 == member {
                commands.entity(e).despawn();
            }
        }
        spawn_menu_parts(
            commands,
            member,
            body,
            f.walk.frames.at(0),
            &mut spawn.meshes,
            &mut spawn.materials,
            &mut spawn.images,
        );
        old.sheet
    } else {
        spawn_menu_slot(
            commands,
            member,
            body,
            f.walk.frames.at(0),
            &mut spawn.meshes,
            &mut spawn.materials,
            &mut spawn.images,
            &mut spawn.frame,
        )
    };
    model.friends[slot] = Some(MenuFriendView {
        body: f.body,
        sheet,
        indices: body.parts.iter().map(|p| p.indices.clone()).collect(),
        frames: f.walk.frames,
        length: f.walk.length,
    });
}

/// Member 0 is the current player object (FUN_1403dfeb0's 0x236): after the
/// field's body changes (a Drive form, a revert, an outfit, a new Keyblade's
/// kit: `drive_room::present` rebuilds it from the kit's model), the camp's
/// Sora is rebuilt from the same model on the kit's walk.
fn sync_sora(
    commands: &mut Commands,
    game: &Game,
    model: &mut MenuModel,
    roots: &Query<(Entity, &MenuSlot)>,
    spawn: &mut MenuSpawn,
) {
    let Some(d) = game.drive.as_ref() else { return };
    // (The field's own rebuild waits for its present.)
    if d.respawn.is_some() {
        return;
    }
    let Some((actor, ..)) = d.models.get(&d.shown) else {
        return;
    };
    let body = Arc::as_ptr(actor) as usize;
    if model.body == body {
        return;
    }
    let Some(&walk) = game.poses.get(&(Action::Walk, false)) else {
        return;
    };
    let c = &game.clip_poses[walk];
    for (e, r) in roots {
        if r.0 == 0 {
            commands.entity(e).despawn();
        }
    }
    let rigid = actor.skinning.rigid().filter(|_| visual::skin::enabled());
    let lift = Mat4::from_translation(c.root[0]);
    let bones: Vec<Mat4> = c.frame_bones(0).into_iter().map(|b| lift * b).collect();
    let skinned = rigid.is_some() && bones.len() == actor.skinning.bones.len();
    let vertices: Vec<Vec3>;
    let pose = if skinned {
        MenuPose::Bones(&bones)
    } else {
        vertices = c.frame(0).iter().map(|p| *p + c.root[0]).collect();
        MenuPose::Vertices(&vertices)
    };
    spawn_menu_parts(
        commands,
        0,
        actor,
        pose,
        &mut spawn.meshes,
        &mut spawn.materials,
        &mut spawn.images,
    );
    eprintln!(
        "camp Sora rebuilt on the field's body (kit {}, {} parts)",
        d.shown,
        actor.parts.len()
    );
    model.body = body;
    model.skinned = skinned;
    model.clip = walk;
    model.indices = actor.parts.iter().map(|p| p.indices.clone()).collect();
    model.vertices = vertex_count(&model.indices);
}

/// The vertices a model's part lists reach (a pose must hold this many).
pub fn vertex_count(indices: &[Vec<u32>]) -> usize {
    indices
        .iter()
        .flatten()
        .max()
        .map_or(0, |&i| i as usize + 1)
}

/// The members with no camp motion: they aren't asked again.
static REFUSED: std::sync::Mutex<Vec<(usize, String)>> = std::sync::Mutex::new(Vec::new());

/// The walk time after `steps` camp updates (FUN_1403001b0: 1..=length,
/// 0 before the first update).
pub fn time(steps: u32, length: f32) -> usize {
    match (steps, length as u32) {
        (0, _) | (_, 0) => 0,
        (n, len) => ((n - 1) % len + 1) as usize,
    }
}

/// Camp updates between two readings of Sora's walk time (which wraps at
/// `pause_menu::MODEL_LENGTH`); the presenter may skip camp updates.
pub fn steps_between(last: Option<f32>, now: f32) -> u32 {
    match last {
        None => now as u32,
        Some(last) => {
            let len = pause_menu::MODEL_LENGTH;
            ((now - last).rem_euclid(len)) as u32
        }
    }
}
