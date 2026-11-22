//! The live 3D preview (docs/creator-kit.md, "The preview"): what the open
//! thing is made of, drawn with the game's own models and motions read from
//! the install (and a user's imported model), rendered off-screen and pasted
//! into the step page. A drag turns it, the wheel zooms, Play and the scrub
//! bar run the animation. The game's renderer draws it: the models go
//! through the room's own part spawner, posed on the CPU each frame as the
//! journal's models are. [rewrite design: the original has no such view]
use super::Kit;
use crate::test_room::{FogMaterial, spawn_model};
use bevy::camera::visibility::RenderLayers;
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::NoIndirectDrawing;
use data::model_inspection::InspectionModel;
use data::motion::SelectedMotion;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use visual::overlay::Ui2dFrame;

/// Free of the game's (3..8 camp, overlay, blur; 30 journal; 31 board).
const LAYER: usize = 12;
/// The off-screen picture's size before the page asks for its own (it
/// then follows the picture's size in window pixels, up to `MOST`).
pub const TARGET: [u32; 2] = [1000, 760];
/// The largest picture rendered: past this the picture is scaled up, which
/// keeps a maximized 4K window's preview from costing four times as much.
const MOST: [u32; 2] = [1600, 1200];
/// Frames a second while it moves (playing, turning, an effect): the 3D
/// views' rate (Settings), the display's by default.
static RATE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x4270_0000); // 60.0

pub fn set_rate(fps: f32) {
    RATE.store(
        fps.clamp(20., 360.).to_bits(),
        std::sync::atomic::Ordering::Relaxed,
    );
}

fn rate() -> f32 {
    f32::from_bits(RATE.load(std::sync::atomic::Ordering::Relaxed))
}

/// Set when a page draws the preview this frame, with the size it is drawn
/// at in window pixels: the next frame renders it only then, at that size.
static SHOWN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static SHOWN_SIZE: [std::sync::atomic::AtomicU32; 2] = [
    std::sync::atomic::AtomicU32::new(TARGET[0]),
    std::sync::atomic::AtomicU32::new(TARGET[1]),
];

/// The page drew the preview's picture in `r` (design pixels, `px` window
/// pixels each).
pub fn shown_at(r: super::Rect, px: f32) {
    use std::sync::atomic::Ordering::Relaxed;
    SHOWN.store(true, Relaxed);
    let size = |v: f32, most: u32| ((v * px).round().max(16.) as u32).min(most);
    SHOWN_SIZE[0].store(size(r[2], MOST[0]), Relaxed);
    SHOWN_SIZE[1].store(size(r[3], MOST[1]), Relaxed);
}

/// Whether the preview moves on its own now (it is shown and playing, or
/// an effect plays): the window keeps drawing for it.
pub fn moving(k: &Kit) -> bool {
    k.preview.visible && (k.preview.playing && k.preview.ticks > 0. || k.preview.effect)
}

/// What the preview is asked to show.
#[derive(Clone, Debug, PartialEq, Default)]
#[allow(clippy::large_enum_variant)]
pub enum Want {
    #[default]
    Nothing,
    /// A model of the game (`obj/NAME.mdlx`), with a motion of a set (the
    /// set's path, the motion's number) and a weapon in its hand.
    Model {
        model: String,
        motion: Option<(String, u16)>,
        weapon: Option<String>,
        /// The weapon is the user's own model.
        imported_weapon: Option<Imported>,
        /// The body plays a user's animation in place of the motion.
        clip: Option<ClipWant>,
        /// A spell effect file (`magic/NAME.mag`) playing at the model,
        /// over and over.
        effect: Option<String>,
        /// A user's skinned model drawn on the model's skeleton in place
        /// of the model.
        look: Option<LookWant>,
        /// The move's own mix of animations (`data::motion_mix`), played
        /// in place of the motion.
        mix: Option<Vec<data::motion_mix::Layer>>,
    },
    /// A user's model file alone.
    Imported(Imported),
}

/// A user's animation: its file, the clip's name (none: the first) and
/// joints put on bones by hand.
#[derive(Clone, Debug, PartialEq)]
pub struct ClipWant {
    pub file: PathBuf,
    pub name: Option<String>,
    pub map: Vec<(String, usize)>,
}

/// A user's look: its file and joints put on bones by hand.
#[derive(Clone, Debug, PartialEq)]
pub struct LookWant {
    pub file: PathBuf,
    pub bones: Vec<(String, usize)>,
}

/// A user's model and how it is placed.
#[derive(Clone, Debug, PartialEq)]
pub struct Imported {
    pub file: PathBuf,
    pub scale: f32,
    /// Degrees about x, y, z, and an offset in game units.
    pub rotate: [f32; 3],
    pub offset: [f32; 3],
}

impl Imported {
    pub fn placement(&self) -> crate::imported_model::Placement {
        crate::imported_model::Placement {
            scale: self.scale,
            rotate: self.rotate,
            offset: self.offset,
        }
    }
}

/// An effect file the move builder placed: where and when it plays.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedFx {
    /// Its clip, for keeping its running elements from frame to frame.
    pub key: u64,
    pub file: String,
    /// One element by its place (none: all).
    pub element: Option<u16>,
    pub start: f32,
    pub end: f32,
    /// Model space, with the caster's facing (+z forward).
    pub at: Vec3,
    pub scale: f32,
    /// It follows its anchor while it plays (else it stays where it
    /// started).
    pub follow: bool,
}

/// Where the move builder's target dummy stands (model space, facing the
/// caster).
pub const DUMMY_AT: Vec3 = Vec3::new(0., 0., 170.);

/// What the page shows of the preview.
#[derive(Default)]
pub struct View {
    pub want: Want,
    /// The pasted picture, once made.
    pub sheet: Option<usize>,
    pub status: String,
    pub playing: bool,
    /// The animation's tick and length (60 a second).
    pub tick: f32,
    pub ticks: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    /// The marked frames (an attack's hits), drawn on the scrub bar.
    pub marks: Vec<[f32; 2]>,
    /// The last mouse point of a drag on the picture.
    pub drag: Option<[f32; 2]>,
    /// When the subject is next looked at.
    pub check_at: f32,
    /// An asset picked in the Explorer, shown outside the step pages.
    pub picked: Option<Want>,
    /// The off-screen picture's size.
    pub size: [u32; 2],
    /// A page drew it last frame.
    pub visible: bool,
    /// An effect is playing at the model.
    pub effect: bool,
    /// The camera or the subject changed: render the next frame.
    pub dirty: bool,
    /// [Move builder] The stage: the target dummy stands in front and the
    /// camera frames both.
    pub stage: bool,
    /// The camera's eye and target at the last picture (model space).
    pub cam: Option<(Vec3, Vec3)>,
    /// The subject's bones at the shown tick (model space), the bone that
    /// holds the Keyblade and the blade's tip.
    pub bones: Vec<Vec3>,
    pub hand_bone: Option<usize>,
    pub tip: Option<Vec3>,
    /// Effects the move builder placed.
    pub placed: Vec<PlacedFx>,
    /// Where the subject stands at the shown tick (a move's pushes).
    pub offset: Vec3,
    /// [Move builder] The move's camera at the shown tick: how far it
    /// looks at the dummy, and its shake (side, up).
    pub camera: (f32, [f32; 2]),
    /// Where W A S D moved the camera's centre (model space).
    pub pan: Vec3,
    /// Play speed (1, 0.5, 0.25), and whether the clock stops at the end
    /// instead of looping.
    pub rate: f32,
    pub hold_end: bool,
}

impl View {
    pub fn new() -> Self {
        Self {
            playing: true,
            size: TARGET,
            dirty: true,
            yaw: 0.5,
            pitch: 0.15,
            zoom: 1.,
            rate: 1.,
            ..Default::default()
        }
    }
}

struct Loaded {
    model: Option<InspectionModel>,
    motion: Option<(SelectedMotion, f32, f32)>,
    weapon: Option<(InspectionModel, usize)>,
    /// The weapon's vertices in the hand joint's space as its own motion
    /// holds it at the motion's start (an imported body animation carries
    /// it so in the game, `data::creations` `held_weapon`).
    weapon_held: Option<Vec<Vec3>>,
    imported: Option<(creator::import::Imported, Imported)>,
    imported_weapon: Option<(creator::import::Imported, Imported)>,
    /// A user's look on the model's skeleton.
    look: Option<(creator::import::Imported, creator::look::Bind)>,
    /// A user's animation on the model's skeleton: each frame's matrices.
    clip: Option<Vec<Vec<[[f32; 4]; 4]>>>,
    /// A spell effect's container and the shared effect pictures.
    effect: Option<(
        Arc<data::object_effect::Pax>,
        Option<data::object_effect::Dpd>,
    )>,
}

struct Shown {
    root: Entity,
    weapon_root: Option<Entity>,
    loaded: Loaded,
    centre: Vec3,
    radius: f32,
    /// The weapon's farthest point from the hand, in the hand joint's
    /// space (the blade's tip).
    tip: Option<Vec3>,
}

/// A placed effect's running elements under their own placed parent.
struct FxSlot {
    fx: crate::world_map::effects::Effects,
    parent: Entity,
    /// The tick it was stepped to.
    at: f32,
}

/// What the effect reader answers: the file and its container with the
/// shared pictures.
type FxAnswer = (
    String,
    Option<(
        Arc<data::object_effect::Pax>,
        Option<data::object_effect::Dpd>,
    )>,
);

/// The dummy's model and its standing pose.
type DummyAnswer = Result<(InspectionModel, Vec<Vec3>), String>;

#[derive(Component)]
pub struct PreviewCamera;
#[derive(Component)]
pub struct PreviewRoot;
#[derive(Component)]
pub struct PreviewWeapon;
/// A part of the posed model: its ordinal.
#[derive(Component)]
pub struct PreviewPart(usize);
/// A part of a user's look: its ordinal.
#[derive(Component)]
pub struct PreviewLook(usize);

/// What the loader answers: the subject and what was read for it.
type Answer = (Want, Result<Loaded, String>);

/// The loader thread's queue and the shown model.
#[derive(Resource, Default)]
pub struct Preview {
    jobs: Option<Sender<Want>>,
    done: Option<std::sync::Mutex<Receiver<Answer>>>,
    asked: Want,
    shown: Option<Shown>,
    camera: Option<Entity>,
    target: Handle<Image>,
    /// The size last asked for and since when (the picture is remade once
    /// it holds still), when the last picture was rendered, the tick it
    /// showed, and how long to keep rendering every frame after a change
    /// (textures arriving).
    asked_size: ([u32; 2], f32),
    rendered_at: f32,
    posed_tick: Option<f32>,
    settle_until: f32,
    /// The effect playing, and what it was started from (to start again).
    fx: Option<crate::world_map::effects::Effects>,
    fx_pax: Option<Arc<data::object_effect::Pax>>,
    /// [Move builder] The target dummy (its root), and its reading; the
    /// stage's floor.
    dummy: Option<Entity>,
    floor: Option<Entity>,
    dummy_job: Option<std::sync::Mutex<Receiver<DummyAnswer>>>,
    /// The placed effects' reader, what it read, and their running slots.
    fx_jobs: Option<Sender<String>>,
    fx_done: Option<std::sync::Mutex<Receiver<FxAnswer>>>,
    paxes: std::collections::HashMap<String, FxRead>,
    slots: std::collections::HashMap<u64, FxSlot>,
    /// The shared effect pictures (`effect/texcommon.dpd`).
    common: Option<Arc<data::object_effect::Dpd>>,
}

/// A placed effect file: being read, read (with its shared pictures, taken
/// by the first slot that starts), or not readable.
enum FxRead {
    Asked,
    Read(Arc<data::object_effect::Pax>),
    Missing,
}

/// The effect reader: binds the install once, reads each file asked.
fn fx_worker(jobs: Receiver<String>, out: Sender<FxAnswer>) {
    let game = creator::game::Game::find().ok();
    while let Ok(file) = jobs.recv() {
        let found = game.as_ref().and_then(|g| {
            g.with_library(|lib| {
                let pax = data::object_effect::read_file_pax(lib, &file)?;
                Some((
                    Arc::new(pax),
                    data::object_effect::read_dpd_file(lib, "effect/texcommon.dpd").ok(),
                ))
            })
            .flatten()
        });
        if out.send((file, found)).is_err() {
            return;
        }
    }
}

/// The Shadow standing as its first motion starts.
fn read_dummy() -> DummyAnswer {
    let game = creator::game::Game::find()?;
    let model = read_model(&game, "obj/M_EX020.mdlx")?;
    let positions = match read_motion(&game, "obj/M_EX020.mset", 0) {
        Ok((m, start, _)) => {
            model
                .skinning
                .sample_evaluated(&m.motion, start)
                .ok()
                .map(|(pose, _)| {
                    pose.position_bits
                        .iter()
                        .map(|p| Vec3::from_array(p.map(f32::from_bits)))
                        .collect()
                })
        }
        Err(_) => None,
    };
    let positions = positions
        .or_else(|| {
            model.poses.first().map(|pose| {
                pose.position_bits
                    .iter()
                    .map(|p| Vec3::from_array(p.map(f32::from_bits)))
                    .collect()
            })
        })
        .ok_or("the Shadow has no pose")?;
    Ok((model, positions))
}

/// A model file of the game, decoded with its own textures.
pub(super) fn read_model(
    game: &creator::game::Game,
    path: &str,
) -> Result<InspectionModel, String> {
    let archive = game.read(path).map_err(|e| format!("{path}: {e}"))?;
    let table = data::bar::read_bar(&archive).map_err(|e| e.to_string())?;
    let slice = |kind: u16| {
        let e = table
            .entries
            .iter()
            .find(|e| e.entry_type == kind && e.size > 0)?;
        let at = e.offset as usize;
        Some((archive.get(at..at + e.size as usize)?, at))
    };
    let (payload, _) = slice(4).ok_or_else(|| format!("{path} has no model"))?;
    let bank = slice(7).map(|(b, at)| (b, at, 0));
    let mut model = data::model_inspection::model_from_payload(payload, bank, &[])
        .map_err(|e| format!("{path}: {e}"))?;
    model.merge_parts_by_texture();
    Ok(model)
}

/// Motion `id` of the set at `path`, with its first tick and its length.
pub(super) fn read_motion(
    game: &creator::game::Game,
    path: &str,
    id: u16,
) -> Result<(SelectedMotion, f32, f32), String> {
    let set = game.read(path).map_err(|e| format!("{path}: {e}"))?;
    let table = data::bar::read_bar(&set).map_err(|e| e.to_string())?;
    let present = |slot: usize| {
        table
            .entries
            .get(slot)
            .is_some_and(|e| e.offset > 0 && e.size > 0)
    };
    let slot = data::motion::motion_set_index(present, id, true, true)
        .ok_or_else(|| format!("{path} has no motion {id}"))?;
    let e = &table.entries[slot];
    let anb = set
        .get(e.offset as usize..e.offset as usize + e.size as usize)
        .ok_or("the motion runs past its set")?;
    let selected = data::motion::read_anb(anb, slot).map_err(|e| e.to_string())?;
    let (start, end, fps, _) = selected.motion.frame_window().map_err(|e| e.to_string())?;
    let fps = if (1. ..=240.).contains(&fps) {
        fps
    } else {
        60.
    };
    let ticks = |frames: f32| frames * 60. / fps;
    Ok((selected, ticks(start), ticks((end - start).max(1.))))
}

/// The weapon joint of the player object named `model`: the SKLT entry's
/// primary bone of its character, as the room picks it, else objentry's.
fn weapon_joint(game: &creator::game::Game, model: &str) -> usize {
    let objects = game
        .read("00objentry.bin")
        .ok()
        .and_then(|b| data::objentry::read(&b).ok())
        .unwrap_or_default();
    let object = objects.iter().find(|o| o.model_name == model.as_bytes());
    let sklt = game.read("03system.bin").ok().and_then(|system| {
        let table = data::bar::read_bar(&system).ok()?;
        let e = table.entries.iter().find(|e| &e.name_bytes == b"sklt")?;
        let bytes = system.get(e.offset as usize..e.offset as usize + e.size as usize)?;
        let character = u32::from(object?.character);
        data::sklt::read(bytes)
            .ok()?
            .iter()
            .find(|s| s.character_id == character)
            .and_then(|s| usize::try_from(s.primary_bone).ok())
    });
    if let Some(bone) = sklt {
        return bone;
    }
    game.read("00objentry.bin")
        .ok()
        .and_then(|b| data::objentry::read(&b).ok())
        .and_then(|objects| {
            objects
                .iter()
                .find(|o| o.model_name == model.as_bytes())
                .map(|o| usize::from(o.weapon_joint))
        })
        .unwrap_or(0)
}

fn load(game: &creator::game::Game, want: &Want) -> Result<Loaded, String> {
    let blender = crate::creator_app::blender_path();
    let mut loaded = Loaded {
        model: None,
        motion: None,
        weapon: None,
        weapon_held: None,
        look: None,
        imported: None,
        imported_weapon: None,
        clip: None,
        effect: None,
    };
    match want {
        Want::Nothing => {}
        Want::Imported(i) => {
            let m = creator::import::read_file(&i.file, blender.as_deref())?;
            loaded.imported = Some((m, i.clone()));
        }
        Want::Model {
            model,
            motion,
            weapon,
            imported_weapon,
            clip,
            effect,
            look,
            mix,
        } => {
            if let Some(file) = effect {
                let found = game.with_library(|lib| {
                    (
                        data::object_effect::read_file_pax(lib, file),
                        data::object_effect::read_dpd_file(lib, "effect/texcommon.dpd").ok(),
                    )
                });
                match found {
                    Some((Some(pax), dpd)) => loaded.effect = Some((Arc::new(pax), dpd)),
                    _ => return Err(format!("{file}: the effect could not be read")),
                }
            }
            loaded.model = Some(read_model(game, &format!("obj/{model}.mdlx"))?);
            if let Some((set, id)) = motion {
                loaded.motion = Some(read_motion(game, set, *id)?);
            }
            if let (Some(l), Some(m)) = (look, &loaded.model) {
                let user = creator::import::read_file(&l.file, blender.as_deref())?;
                let rest: Vec<[f32; 16]> = m
                    .skinning
                    .bind_pose(data::model_pose::PoseProfile::Legacy)
                    .map_err(|e| e.to_string())?
                    .matrix_bits
                    .iter()
                    .map(|b| b.map(f32::from_bits))
                    .collect();
                let bind = creator::look::bind(&user, &rest, &l.bones);
                loaded.look = Some((user, bind));
            }
            if let (Some(c), Some(m)) = (clip, &loaded.model) {
                loaded.clip = Some(read_clip(c, &m.skinning, blender.as_deref())?);
            }
            // A mix of animations: sampled as the game will play it.
            if let (Some(layers), Some(m)) = (mix.as_ref().filter(|l| !l.is_empty()), &loaded.model)
            {
                let own = format!("obj/{model}.mset");
                let mut sources = Vec::new();
                for l in layers {
                    let set = game
                        .read(l.set.as_deref().unwrap_or(&own))
                        .map_err(|e| e.to_string())?;
                    sources.push(
                        data::motion_mix::Source::read(&set, l.number)
                            .map_err(|e| e.to_string())?,
                    );
                }
                let pairs: Vec<(data::motion_mix::Layer, &data::motion_mix::Source)> =
                    layers.iter().cloned().zip(sources.iter()).collect();
                let frames =
                    data::motion_mix::mix(&m.skinning, &pairs).map_err(|e| e.to_string())?;
                loaded.clip = Some(
                    frames
                        .iter()
                        .map(|f| {
                            f.iter()
                                .map(|m| {
                                    std::array::from_fn(|c| std::array::from_fn(|r| m[c * 4 + r]))
                                })
                                .collect()
                        })
                        .collect(),
                );
            }
            let joint = weapon_joint(game, model);
            if let Some(i) = imported_weapon {
                let m = creator::import::read_file(&i.file, blender.as_deref())?;
                loaded.imported_weapon = Some((m, i.clone()));
                loaded.weapon = None;
                if let Some(w) = weapon {
                    // (The game's weapon stays loaded for its joint only.)
                    let _ = w;
                }
                loaded.weapon = loaded
                    .weapon
                    .take()
                    .or(Some((InspectionModel::empty(), joint)));
            } else if let Some(w) = weapon {
                let held = read_model(game, &format!("obj/{w}.mdlx"))?;
                if (clip.is_some() || mix.as_ref().is_some_and(|l| !l.is_empty()))
                    && let Some((_, id)) = motion
                    && let Ok((m, ..)) = read_motion(game, &format!("obj/{w}.mset"), *id)
                    && let Ok((start, ..)) = m.motion.frame_window()
                    && let Ok((pose, _)) = held.skinning.sample_evaluated(&m.motion, start)
                {
                    loaded.weapon_held = Some(
                        pose.position_bits
                            .iter()
                            .map(|p| Vec3::from_array(p.map(f32::from_bits)))
                            .collect(),
                    );
                }
                loaded.weapon = Some((held, joint));
            }
        }
    }
    Ok(loaded)
}

/// The loader: binds the install once, then reads what is asked, the
/// newest only.
fn worker(jobs: Receiver<Want>, out: Sender<Answer>) {
    let game = creator::game::Game::find();
    while let Ok(mut want) = jobs.recv() {
        while let Ok(newer) = jobs.try_recv() {
            want = newer;
        }
        let result = match &game {
            Ok(game) => load(game, &want),
            Err(why) => Err(why.clone()),
        };
        if out.send((want, result)).is_err() {
            return;
        }
    }
}

/// A user's animation on a model's skeleton, frame by frame, as the game
/// will play it (data::clip_import).
fn read_clip(
    c: &ClipWant,
    skin: &data::model_pose::Skinning,
    blender: Option<&std::path::Path>,
) -> Result<Vec<Vec<[[f32; 4]; 4]>>, String> {
    let m = creator::import::read_file(&c.file, blender)?;
    let index = match &c.name {
        Some(name) => m.clips.iter().position(|x| &x.name == name).unwrap_or(0),
        None => 0,
    };
    let mut clip = creator::import::clip(&m, index)?;
    clip.map = c.map.clone();
    let parents: Vec<i32> = skin.bones.iter().map(|b| b.header_i32[1]).collect();
    let rest: Vec<[f32; 16]> = skin
        .bind_pose(data::model_pose::PoseProfile::Legacy)
        .map_err(|e| e.to_string())?
        .matrix_bits
        .iter()
        .map(|m| m.map(f32::from_bits))
        .collect();
    let frames =
        data::clip_import::on_skeleton(&clip, &parents, &rest).map_err(|e| e.to_string())?;
    Ok(frames
        .into_iter()
        .map(|f| {
            f.into_iter()
                .map(|m| std::array::from_fn(|c| std::array::from_fn(|r| m[c * 4 + r])))
                .collect()
        })
        .collect())
}

/// The positions of a game model's vertices at `tick` of its motion (its
/// bind pose without one), and the bone matrices.
fn pose(l: &Loaded, tick: f32) -> Option<(Vec<Vec3>, Vec<Mat4>)> {
    let model = l.model.as_ref()?;
    if let Some(frames) = &l.clip {
        let frame = frames.get((tick as usize).min(frames.len().checked_sub(1)?))?;
        let positions = model.skinning.positions_with(frame).ok()?;
        return Some((
            positions.into_iter().map(Vec3::from_array).collect(),
            frame.iter().map(Mat4::from_cols_array_2d).collect(),
        ));
    }
    let (positions, matrices) = match &l.motion {
        Some((m, start, _)) => {
            let (pose, evaluated) = model
                .skinning
                .sample_evaluated(&m.motion, start + tick)
                .ok()?;
            let root = Vec3::new(
                evaluated.root_translation[0],
                0.,
                evaluated.root_translation[2],
            );
            (
                pose.position_bits
                    .iter()
                    .map(|p| Vec3::from_array(p.map(f32::from_bits)) - root)
                    .collect(),
                pose.matrix_bits
                    .iter()
                    .map(|m| {
                        let mut m = Mat4::from_cols_array(&m.map(f32::from_bits));
                        m.w_axis -= root.extend(0.);
                        m
                    })
                    .collect(),
            )
        }
        None => {
            let pose = model.poses.first()?;
            (
                pose.position_bits
                    .iter()
                    .map(|p| Vec3::from_array(p.map(f32::from_bits)))
                    .collect(),
                pose.matrix_bits
                    .iter()
                    .map(|m| Mat4::from_cols_array(&m.map(f32::from_bits)))
                    .collect(),
            )
        }
    };
    Some((positions, matrices))
}

/// A user's model as meshes under `parent`, placed by its settings.
fn spawn_imported(
    commands: &mut Commands,
    (m, place): &(creator::import::Imported, Imported),
    parent: Entity,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
) {
    crate::imported_model::spawn(
        commands,
        m,
        &place.placement(),
        parent,
        Some(RenderLayers::layer(LAYER)),
        meshes,
        materials,
        images,
    );
}

/// An imported model's placement as the game uses it.
pub fn imported_transform(place: &Imported) -> Transform {
    place.placement().transform()
}

/// One frame of the preview: the camera and its target once, the newest
/// load taken and shown, the pose and the camera's turn.
#[allow(clippy::too_many_arguments)]
pub fn system(
    mut k: ResMut<Kit>,
    mut p: ResMut<Preview>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut frame: ResMut<Ui2dFrame>,
    mut cameras: Query<(&mut Camera, &mut Transform), With<PreviewCamera>>,
    parts: Query<(&PreviewPart, &Mesh3d)>,
    looks: Query<(&PreviewLook, &Mesh3d)>,
    mut weapons: Query<&mut Transform, (With<PreviewWeapon>, Without<PreviewCamera>)>,
    mut fx_materials: ResMut<Assets<visual::effect_draw::EffectMaterial>>,
    mut fx_seen: Query<&mut Visibility, With<visual::effect_mesh::EffectMesh>>,
    fx_fresh: Query<Entity, (With<visual::effect_mesh::EffectMesh>, Without<RenderLayers>)>,
) {
    let k = &mut *k;
    if p.jobs.is_none() {
        let (jobs, inbox) = channel();
        let (answers, done) = channel();
        let _ = std::thread::Builder::new()
            .name("kh2 mod studio preview".into())
            .spawn(move || worker(inbox, answers));
        p.jobs = Some(jobs);
        p.done = Some(std::sync::Mutex::new(done));
    }
    if p.camera.is_none() {
        let target = images.add(visual::room::render_target(
            TARGET[0],
            TARGET[1],
            TextureFormat::Rgba8UnormSrgb,
        ));
        let camera = commands
            .spawn((
                Camera3d::default(),
                bevy::light::cluster::ClusterConfig::None,
                Camera {
                    order: -3,
                    is_active: false,
                    clear_color: ClearColorConfig::Custom(Color::srgb_u8(0x1b, 0x1b, 0x1d)),
                    ..default()
                },
                bevy::camera::RenderTarget::Image(target.clone().into()),
                Projection::Perspective(PerspectiveProjection {
                    fov: 30f32.to_radians(),
                    near: 1.,
                    far: 100_000.,
                    ..default()
                }),
                Transform::from_xyz(0., 100., 400.).looking_at(Vec3::new(0., 80., 0.), Vec3::Y),
                Msaa::Off,
                Tonemapping::None,
                DebandDither::Disabled,
                NoIndirectDrawing,
                RenderLayers::layer(LAYER),
                PreviewCamera,
            ))
            .id();
        p.camera = Some(camera);
        p.target = target.clone();
        k.preview.sheet = Some(frame.add_image(target, TARGET, true));
        k.preview.size = TARGET;
    }
    // Drawn last frame, and at what size: the picture is remade at that
    // size once it holds still a moment (not every frame of a drag).
    k.preview.visible = SHOWN.swap(false, std::sync::atomic::Ordering::Relaxed);
    let wanted = SHOWN_SIZE
        .each_ref()
        .map(|v| v.load(std::sync::atomic::Ordering::Relaxed));
    if k.preview.visible && wanted != k.preview.size {
        if p.asked_size.0 != wanted {
            p.asked_size = (wanted, k.now);
        } else if k.now - p.asked_size.1 > 0.15
            && let Some(mut image) = images.get_mut(&p.target)
        {
            image.resize(bevy::render::render_resource::Extent3d {
                width: wanted[0],
                height: wanted[1],
                depth_or_array_layers: 1,
            });
            if let Some(slot) = k.preview.sheet {
                frame.rebind(
                    slot,
                    visual::overlay::Sheet {
                        image: p.target.clone(),
                        size: wanted,
                        texel_scale: 1.,
                        srgb_source: true,
                    },
                );
            }
            k.preview.size = wanted;
            k.preview.dirty = true;
        }
    }
    // A new subject: asked of the loader.
    if k.preview.want != p.asked {
        p.asked = k.preview.want.clone();
        if let Some(shown) = p.shown.take() {
            commands.entity(shown.root).despawn();
        }
        p.fx = None;
        p.fx_pax = None;
        p.posed_tick = None;
        p.settle_until = k.now + 1.;
        k.preview.dirty = true;
        k.preview.tick = 0.;
        k.preview.ticks = 0.;
        k.preview.status = match p.asked {
            Want::Nothing => String::new(),
            _ => "Reading the model...".into(),
        };
        if p.asked != Want::Nothing
            && let Some(jobs) = &p.jobs
        {
            let _ = jobs.send(p.asked.clone());
        }
    }
    // The loader's answer to the newest question.
    let answer = p
        .done
        .as_ref()
        .and_then(|d| d.lock().ok().and_then(|r| r.try_iter().last()));
    if let Some((want, result)) = answer
        && want == p.asked
    {
        match result {
            Ok(mut loaded) => {
                k.preview.status.clear();
                k.preview.ticks = match &loaded.clip {
                    Some(frames) => frames.len() as f32,
                    None => loaded.motion.as_ref().map_or(0., |m| m.2),
                };
                if let Some((pax, dpd)) = loaded.effect.take() {
                    p.fx = Some(crate::world_map::effects::Effects::new(dpd));
                    p.fx_pax = Some(pax);
                }
                let shown = show(
                    loaded,
                    &mut commands,
                    &mut meshes,
                    &mut materials,
                    &mut images,
                );
                p.shown = Some(shown);
                p.posed_tick = None;
                p.settle_until = k.now + 1.;
                k.preview.dirty = true;
            }
            Err(why) => k.preview.status = format!("Cannot show it: {why}"),
        }
    }
    k.preview.effect = p.fx.is_some();
    let showing = p.shown.is_some() && k.place == super::Place::Studio && k.preview.visible;
    let mut view_eye: Option<(Vec3, Vec3)> = None;
    if let Some(camera) = p.camera
        && let Ok((mut cam, mut t)) = cameras.get_mut(camera)
    {
        // Rendered only while a page shows it, and then only when
        // something changed, at `RATE` while it moves.
        let moving = k.preview.playing && k.preview.ticks > 0. || p.fx.is_some();
        let due = k.now - p.rendered_at >= 1. / rate() - 0.002;
        let render = showing && (k.preview.dirty || k.now < p.settle_until || (moving && due));
        if render {
            p.rendered_at = k.now;
            k.preview.dirty = false;
        }
        if cam.is_active != render {
            cam.is_active = render;
        }
        if let Some(s) = &p.shown {
            let v = &k.preview;
            // Far enough that the model fits across a narrow picture too
            // (the field of view is vertical).
            let aspect = v.size[0] as f32 / v.size[1].max(1) as f32;
            let base = TARGET[0] as f32 / TARGET[1] as f32;
            // The stage frames the caster and the dummy in front of him.
            let (centre, radius) = if v.stage {
                (Vec3::new(0., 76., DUMMY_AT.z * 0.42), 126.)
            } else {
                (s.centre, s.radius)
            };
            let centre = centre + v.pan;
            let distance = radius * 4.6 / v.zoom.max(0.1) * (base / aspect).max(1.);
            let mut eye = centre
                + distance
                    * Vec3::new(
                        v.yaw.sin() * v.pitch.cos(),
                        v.pitch.sin(),
                        v.yaw.cos() * v.pitch.cos(),
                    );
            let mut centre = centre;
            // The move's camera: turned to the dummy, shaken across.
            if v.stage {
                let (turn, shake) = v.camera;
                if turn > 0. {
                    centre = centre.lerp(DUMMY_AT + Vec3::Y * 60., turn);
                }
                if shake != [0.; 2] {
                    let forward = (centre - eye).normalize_or(Vec3::Z);
                    let side = forward.cross(Vec3::Y).normalize_or(Vec3::X);
                    let by = side * shake[0] + Vec3::Y * shake[1];
                    eye += by;
                    centre += by;
                }
            }
            let placed = Transform::from_translation(eye).looking_at(centre, Vec3::Y);
            if *t != placed {
                *t = placed;
                k.preview.dirty = true;
            }
            view_eye = Some((eye, centre));
            k.preview.cam = Some((eye, centre));
        }
    }
    let p = &mut *p;
    // [Ability Builder] The stage's floor: the test room's arena.
    if k.preview.stage && p.floor.is_none() {
        use crate::test_room::AddFogged;
        let layer = RenderLayers::layer(LAYER);
        // The test room's own arena, as its config builds it.
        let root = commands
            .spawn((Transform::default(), Visibility::Hidden, layer.clone()))
            .id();
        let (_, arena) = visual::room::arena(4500., 800., 300.);
        let (w, h, rgba) = arena.texture;
        let texture = visual::room::rgba_image(w, h, rgba, &mut images);
        let material = materials.add_fogged(StandardMaterial {
            base_color: Color::WHITE,
            base_color_texture: Some(texture),
            unlit: true,
            cull_mode: None,
            ..default()
        });
        commands.spawn((
            Mesh3d(meshes.add(visual::room::mesh(arena.positions, arena.uvs, arena.colors))),
            MeshMaterial3d(material),
            Transform::default(),
            Visibility::Inherited,
            ChildOf(root),
            layer.clone(),
        ));
        p.floor = Some(root);
        // The stage is seen from Sora's side, the dummy ahead of him.
        k.preview.yaw = 1.05;
        k.preview.pitch = 0.2;
        k.preview.zoom = 1.;
        k.preview.dirty = true;
    }
    if let Some(f) = p.floor {
        commands.entity(f).insert(if k.preview.stage {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    // [Move builder] The target dummy, read once and shown on the stage.
    if k.preview.stage && p.dummy.is_none() && p.dummy_job.is_none() {
        let (tx, rx) = channel();
        let _ = std::thread::Builder::new()
            .name("kh2 mod studio dummy".into())
            .spawn(move || {
                let _ = tx.send(read_dummy());
            });
        p.dummy_job = Some(std::sync::Mutex::new(rx));
    }
    let dummy = p
        .dummy_job
        .as_ref()
        .and_then(|j| j.lock().ok().and_then(|r| r.try_recv().ok()));
    if let Some(answer) = dummy {
        let layer = RenderLayers::layer(LAYER);
        let root = commands
            .spawn((
                Transform::from_translation(DUMMY_AT)
                    .with_rotation(Quat::from_rotation_y(std::f32::consts::PI)),
                Visibility::Hidden,
                layer.clone(),
            ))
            .id();
        if let Ok((model, positions)) = answer {
            for (_, entity) in spawn_model(
                &mut commands,
                &model,
                &positions,
                root,
                &mut meshes,
                &mut materials,
                &mut images,
            ) {
                if let Some(entity) = entity {
                    commands.entity(entity).insert(layer.clone());
                }
            }
        }
        p.dummy = Some(root);
        k.preview.dirty = true;
    }
    if let Some(d) = p.dummy {
        let want = if k.preview.stage {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        commands.entity(d).insert(want);
    }
    // [Move builder] Placed effects: each runs from its clip's start at
    // its place while the playhead is inside it (stepped again from the
    // start when the playhead goes back).
    if p.fx_jobs.is_none() {
        let (jobs, inbox) = channel();
        let (answers, done) = channel();
        let _ = std::thread::Builder::new()
            .name("kh2 mod studio effects".into())
            .spawn(move || fx_worker(inbox, answers));
        p.fx_jobs = Some(jobs);
        p.fx_done = Some(std::sync::Mutex::new(done));
    }
    let read: Vec<FxAnswer> = p
        .fx_done
        .as_ref()
        .and_then(|d| d.lock().ok().map(|r| r.try_iter().collect()))
        .unwrap_or_default();
    for (file, found) in read {
        let entry = match found {
            Some((pax, dpd)) => {
                if p.common.is_none() {
                    p.common = dpd.map(Arc::new);
                }
                FxRead::Read(pax)
            }
            None => FxRead::Missing,
        };
        p.paxes.insert(file, entry);
        k.preview.dirty = true;
    }
    let tick = k.preview.tick;
    let placed = if showing {
        k.preview.placed.clone()
    } else {
        Vec::new()
    };
    let live: Vec<u64> = placed
        .iter()
        .filter(|f| tick >= f.start && tick <= f.end)
        .map(|f| f.key)
        .collect();
    p.slots.retain(|key, slot| {
        let keep = live.contains(key);
        if !keep {
            commands.entity(slot.parent).despawn();
        }
        keep
    });
    let shared = p.common.clone();
    for f in &placed {
        let pax = match p.paxes.get(&f.file) {
            Some(FxRead::Read(pax)) => pax.clone(),
            Some(_) => continue,
            None => {
                if let Some(jobs) = &p.fx_jobs {
                    let _ = jobs.send(f.file.clone());
                }
                p.paxes.insert(f.file.clone(), FxRead::Asked);
                continue;
            }
        };
        if !live.contains(&f.key) {
            continue;
        }
        let transform = Transform::from_translation(f.at).with_scale(Vec3::splat(f.scale));
        // Back before where it was stepped to: started again.
        if p.slots.get(&f.key).is_some_and(|s| s.at > tick)
            && let Some(old) = p.slots.remove(&f.key)
        {
            commands.entity(old.parent).despawn();
        }
        let created = !p.slots.contains_key(&f.key);
        let slot = p.slots.entry(f.key).or_insert_with(|| {
            use crate::world_map::effects::{Effects, Start, Step};
            let parent = commands
                .spawn((transform, Visibility::Visible, RenderLayers::layer(LAYER)))
                .id();
            let mut fx = Effects::with_common(shared.clone());
            let mut out = Step::default();
            let indices: Vec<usize> = match f.element {
                Some(n) => vec![usize::from(n)],
                None => (0..pax.elements.len()).collect(),
            };
            for index in indices {
                fx.start(
                    index as u64,
                    &pax,
                    Start::Map { index },
                    |_, _| None,
                    &mut out,
                );
            }
            FxSlot {
                fx,
                parent,
                at: f.start,
            }
        });
        // It follows its anchor while it plays (or starts where its anchor
        // is at its first frame and stays there), as the game's runner
        // places it; a still picture follows changes to its place.
        if created || !k.preview.playing || f.follow {
            commands.entity(slot.parent).insert(transform);
        }
        if let Some((eye, at)) = view_eye {
            use crate::world_map::effects::{Step, view};
            let inverse = transform.compute_affine().inverse();
            let engine = |v: Vec3| [v.x, -v.y, -v.z];
            let v = view(
                engine(inverse.transform_point3(eye)),
                engine(inverse.transform_point3(at)),
            );
            let mut out = Step::default();
            // Whole ticks since it was last stepped (a jump ahead is
            // caught up, at most four seconds of it).
            let steps = ((tick - slot.at).floor() as i32).clamp(0, 240);
            for _ in 0..steps {
                slot.fx.step(&v, &mut out);
            }
            slot.at += steps as f32;
            // A still picture shows the effect as stepped to.
            if steps > 0 || created {
                k.preview.dirty = true;
            }
        }
        crate::world_map::effects::present(
            &mut commands,
            &mut slot.fx,
            Some(slot.parent),
            &mut meshes,
            &mut fx_materials,
            &mut images,
            &mut fx_seen,
        );
    }
    // The effect: started on every element at once, again when all end.
    if let (Some(fx), Some(pax), Some(s), true) =
        (p.fx.as_mut(), p.fx_pax.clone(), p.shown.as_ref(), showing)
    {
        use crate::world_map::effects::{Start, Step, present, view};
        let mut out = Step::default();
        if fx.running() == 0 {
            for index in 0..pax.elements.len() {
                fx.start(
                    index as u64,
                    &pax,
                    Start::Map { index },
                    |_, _| None,
                    &mut out,
                );
            }
        }
        if let Some((eye, at)) = view_eye {
            // The effect player works in engine space (y down, z back).
            let engine = |v: Vec3| [v.x, -v.y, -v.z];
            fx.step(&view(engine(eye), engine(at)), &mut out);
        }
        present(
            &mut commands,
            fx,
            Some(s.root),
            &mut meshes,
            &mut fx_materials,
            &mut images,
            &mut fx_seen,
        );
    }
    // Every effect mesh made here (the look's and the placed ones) is the
    // preview camera's.
    for e in &fx_fresh {
        // (`try_insert`: an effect mesh the effect pool let go of this
        // frame is gone by the time the command runs.)
        commands.entity(e).try_insert(RenderLayers::layer(LAYER));
        // (Seen from the next picture on.)
        k.preview.dirty = true;
    }
    if p.shown.is_none() {
        return;
    }
    // The clock.
    if k.preview.playing && k.preview.ticks > 0. {
        let next = k.preview.tick + k.dt * 60. * k.preview.rate;
        if k.preview.hold_end && next >= k.preview.ticks {
            k.preview.tick = k.preview.ticks;
            k.preview.playing = false;
        } else {
            k.preview.tick = next % k.preview.ticks;
        }
    }
    // Posed (on the CPU) only for a picture about to be rendered.
    let render = p
        .camera
        .and_then(|c| cameras.get(c).ok())
        .is_some_and(|(cam, _)| cam.is_active);
    if !render || p.posed_tick == Some(k.preview.tick) {
        return;
    }
    p.posed_tick = Some(k.preview.tick);
    let Some(shown) = p.shown.as_ref() else {
        return;
    };
    if let Some(root) = p.shown.as_ref().map(|s| s.root) {
        commands
            .entity(root)
            .insert(Transform::from_translation(k.preview.offset));
    }
    if let Some((positions, matrices)) = pose(&shown.loaded, k.preview.tick) {
        let offset = k.preview.offset;
        k.preview.bones = matrices
            .iter()
            .map(|m| m.w_axis.truncate() + offset)
            .collect();
        k.preview.hand_bone = shown.loaded.weapon.as_ref().map(|w| w.1);
        k.preview.tip = shown
            .loaded
            .weapon
            .as_ref()
            .and_then(|w| matrices.get(w.1))
            .zip(shown.tip)
            .map(|(hand, tip)| hand.transform_point3(tip) + offset);
        if let Some((user, bind)) = &shown.loaded.look {
            let bones: Vec<[f32; 16]> = matrices.iter().map(Mat4::to_cols_array).collect();
            let posed = creator::look::pose(user, bind, &bones);
            for (part, mesh) in &looks {
                if let (Some(positions), Some(mut m)) = (posed.get(part.0), meshes.get_mut(&mesh.0))
                    && let Some(bevy::mesh::VertexAttributeValues::Float32x3(held)) =
                        m.attribute_mut(Mesh::ATTRIBUTE_POSITION)
                    && held.len() == positions.len()
                {
                    held.copy_from_slice(positions);
                }
            }
        } else if let Some(model) = &shown.loaded.model {
            for (part, mesh) in &parts {
                if let Some(p) = model.parts.get(part.0) {
                    visual::room::set_positions(
                        &mut meshes,
                        &mesh.0,
                        p.indices.iter().map(|&i| {
                            positions
                                .get(i as usize)
                                .copied()
                                .unwrap_or_default()
                                .to_array()
                        }),
                    );
                }
            }
        }
        if let (Some(root), Some((_, joint))) = (shown.weapon_root, &shown.loaded.weapon)
            && let (Some(hand), Ok(mut t)) = (matrices.get(*joint), weapons.get_mut(root))
        {
            *t = Transform::from_matrix(*hand);
        }
    }
}

fn show(
    loaded: Loaded,
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
) -> Shown {
    let layer = RenderLayers::layer(LAYER);
    let root = commands
        .spawn((
            Transform::default(),
            Visibility::Visible,
            layer.clone(),
            PreviewRoot,
        ))
        .id();
    let mut centre = Vec3::ZERO;
    let mut radius = 100.;
    let mut weapon_root = None;
    let mut tip = None;
    if let Some(model) = &loaded.model {
        let posed = pose(&loaded, 0.);
        let positions = posed.as_ref().map(|p| p.0.clone()).unwrap_or_default();
        if let Some((user, bind)) = &loaded.look {
            // The user's look in place of the model, posed by its bones.
            let bones: Vec<[f32; 16]> = posed
                .as_ref()
                .map(|p| p.1.iter().map(Mat4::to_cols_array).collect())
                .unwrap_or_default();
            let parts = creator::look::pose(user, bind, &bones);
            let holder = crate::imported_model::spawn_posable(
                commands,
                user,
                &parts,
                root,
                Some(layer.clone()),
                meshes,
                materials,
                images,
            );
            for (ordinal, e) in holder.into_iter().enumerate() {
                commands.entity(e).insert(PreviewLook(ordinal));
            }
            let all: Vec<Vec3> = parts
                .iter()
                .flatten()
                .map(|p| Vec3::from_array(*p))
                .collect();
            (centre, radius) = sphere(&all);
        } else {
            for (ordinal, entity) in
                spawn_model(commands, model, &positions, root, meshes, materials, images)
            {
                if let Some(entity) = entity {
                    commands
                        .entity(entity)
                        .insert((PreviewPart(ordinal), layer.clone()));
                }
            }
            (centre, radius) = sphere(&positions);
        }
        if let Some((weapon, _)) = &loaded.weapon {
            let hand = commands
                .spawn((
                    Transform::default(),
                    Visibility::Inherited,
                    ChildOf(root),
                    layer.clone(),
                    PreviewWeapon,
                ))
                .id();
            weapon_root = Some(hand);
            if let Some(user) = &loaded.imported_weapon {
                spawn_imported(commands, user, hand, meshes, materials, images);
            } else if let Some(pose) = weapon.poses.first() {
                // The weapon's bind pose places it by its own root joint; in
                // that joint's space the hand joint's matrix carries it, as
                // the room places it (`room_spawn`, `weapon_root`). Under
                // an imported animation it is held as its motion starts.
                let weapon_root = pose
                    .matrix_bits
                    .first()
                    .map_or(Mat4::IDENTITY, |m| {
                        Mat4::from_cols_array(&m.map(f32::from_bits))
                    })
                    .inverse();
                let positions: Vec<Vec3> = match &loaded.weapon_held {
                    Some(held) => held.clone(),
                    None => pose
                        .position_bits
                        .iter()
                        .map(|p| {
                            weapon_root.transform_point3(Vec3::from_array(p.map(f32::from_bits)))
                        })
                        .collect(),
                };
                tip = positions
                    .iter()
                    .copied()
                    .max_by(|a, b| a.length_squared().total_cmp(&b.length_squared()));
                for (_, entity) in spawn_model(
                    commands, weapon, &positions, hand, meshes, materials, images,
                ) {
                    if let Some(entity) = entity {
                        commands.entity(entity).insert(layer.clone());
                    }
                }
            }
        }
    } else if let Some(user) = &loaded.imported {
        spawn_imported(commands, user, root, meshes, materials, images);
        let t = imported_transform(&user.1);
        let (lo, hi) = user.0.bounds();
        let corners = [Vec3::from_array(lo), Vec3::from_array(hi)];
        let points: Vec<Vec3> = corners.iter().map(|c| t.transform_point(*c)).collect();
        (centre, radius) = sphere(&points);
    }
    Shown {
        root,
        weapon_root,
        loaded,
        centre,
        radius: radius.max(10.),
        tip,
    }
}

/// The middle of `points` and the distance to the farthest.
fn sphere(points: &[Vec3]) -> (Vec3, f32) {
    if points.is_empty() {
        return (Vec3::ZERO, 100.);
    }
    let (lo, hi) = points.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(lo, hi), p| (lo.min(*p), hi.max(*p)),
    );
    let centre = (lo + hi) / 2.;
    (centre, (hi - lo).length() / 2.)
}
