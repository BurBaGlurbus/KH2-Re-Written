//! Code mods in the field (docs/modding/code-mods-design.md, "The tick"):
//! each fixed tick the field's state is put in a snapshot and handed to the
//! running code mods (`crate::mods::code`); what they ask is applied here.
//! Input locks and blocks before Sora moves, his position after; the
//! camera, his pose and the mods' HUD each drawn frame.

use super::camp_menu::CampRes;
use super::debug_menu::DebugMenu;
use super::enemy_gallery::EnemyGallery;
use super::room_area::{AreaRes, SceneRoot};
use super::room_sound::Audio;
use super::room_spawn::{SoraRig, spawn_model, spawn_skinned_unshadowed};
use super::room_state::{CameraOnly, Game, SoraRoot};
use super::{game_over, mission_choice, tutorial_pause};
use crate::launcher::paint::{Face, Paint};
use crate::mods::code;
use crate::mods::preload_panel::Piece;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::ecs::system::SystemParam;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use code_mods::frame::{
    self as f, CameraOverride, HudDraw, MeshDraw, MeshOp, Requests, SoundOp, TextureOp, block,
    event, field,
};
use code_mods::{Collision, Snapshot};
use player::Action;
use std::collections::HashMap;
use std::sync::Arc;
use visual::area_fog::{AddFogged, FogMaterial};
use visual::overlay::{HEIGHT, LayoutMaterial, Ui2dFrame, WIDE_WIDTH};

mod asset_models;
pub use asset_models::model_textures;

/// World letters by number, for an area's short name.
const WORLDS: [&str; 19] = [
    "zz", "es", "tt", "di", "hb", "bb", "he", "al", "mu", "po", "lk", "lm", "dc", "wi", "nm", "wm",
    "ca", "tr", "eh",
];

/// The test room's own Shadow's enemy id (the area's enemies count from 0).
pub(crate) const OWN_SHADOW: u32 = 0xFFFF_0000;

/// A mod's voices in the mixer: this base, the slot and the voice.
const VOICE_BASE: u32 = 0xC0DE_0000;

/// A HUD vertex in the 2D layer: position (centred layout units), texture
/// position (0..1), colour.
type Corner = ([f32; 2], [f32; 2], [f32; 4]);
/// Draws sharing a texture, blend and layer (`f::hud_layer`), in order.
type Run = (Handle<Image>, u8, Vec<Corner>, u8);
/// The layout's centre x (`visual::overlay`'s CENTRE_X).
const LAYOUT_CENTRE_X: f32 = 256.;
/// The mods' HUD lies over the whole 2D layer; its draws under the game's
/// HUD (`hud_layer` 1) lie between the layer's first draw (the scene's
/// picture, z 0) and its second (z 0.01: `visual::overlay`), and the ones
/// over everything (2) over the menus too.
const MOD_HUD_Z: f32 = 500.;
const MOD_HUD_UNDER_Z: f32 = 0.001;
const MOD_HUD_TOP_Z: f32 = 700.;
/// Sora's bind pose and bone parents, for the bone count they were made for.
type Rest = (usize, Arc<Vec<[f32; 16]>>, Arc<Vec<i32>>);

/// A code mod's attack instance key (`attack_sphere`): this bit, the mod's
/// slot (bits 40..47) and its own key (bits 8..40), with 2 in bits 5..7 so
/// the hit comes from Sora's own object (`enemy_battle_hits::container_of`)
/// and never meets another volume's key. [rewrite design]
pub(crate) const MOD_ATTACK_KEY: u64 = 1 << 55;

fn attack_key(slot: usize, key: u32) -> u64 {
    MOD_ATTACK_KEY | (slot as u64 & 0x7f) << 40 | (key as u64) << 8 | 2 << 5
}

/// The most game models code mods may have read in one session.
const MODEL_NAMES: usize = 64;

/// A game model a code mod shows: read once on a worker thread, posed in
/// its bind pose, with its bounds (None: the game has no such model).
type ModelRead = Option<Arc<ReadModel>>;

struct ReadModel {
    posed: Arc<super::skateboard_room::PosedModel>,
    bounds: [f32; 6],
    /// Every vertex as (bone, place in its space) when each follows one
    /// bone (GPU skinning), and the bind pose's bone matrices.
    rigid: Option<Vec<(u16, [f32; 3])>>,
    bind: Vec<Mat4>,
}

/// One of a game model's motions a mod plays (`model_play`) or poses Sora
/// in (`model_motion_bones`): its bone matrices for each tick (its root's
/// move taken out, as the field's townspeople are), and the tick a loop
/// goes back to.
type MotionRead = Option<Arc<f::MotionFrames>>;

/// The most motions code mods may have read in one session, and the most
/// ticks of one kept.
const MOTIONS: usize = 64;
const MOTION_TICKS: u32 = 60 * 60;

/// The game models code mods use (`model_show`, `model_bounds`).
#[derive(Default)]
struct ModModels {
    reads: HashMap<String, Arc<std::sync::OnceLock<ModelRead>>>,
    /// What the snapshot tells the mods, and how many reads it counts.
    info: Arc<HashMap<String, Option<[f32; 6]>>>,
    counted: usize,
    /// The motions read for `model_play` and `model_motion_bones`, by
    /// model and motion name (`f::motion_name`), and what the snapshot
    /// tells of them.
    motions: HashMap<(String, String), Arc<std::sync::OnceLock<MotionRead>>>,
    motion_info: Arc<HashMap<(String, String), MotionRead>>,
    motions_counted: usize,
    /// This tick's draws, by slot.
    draws: Vec<(usize, f::ModelDraw)>,
    /// The drawn models: by slot, name, which of that name, and whether
    /// it is skinned (a `model_play` draw).
    holders: HashMap<(usize, String, usize, bool), Entity>,
    /// Host API 1.14 (`model_asset`): the mods' own models by the name
    /// their draws carry, each with its mod's slot; the glTF ones as read
    /// (the game's format reads into `reads`); and the names let go, whose
    /// drawn copies are to be taken out.
    assets: HashMap<String, (usize, f::ModelAsset)>,
    gltf: HashMap<String, Arc<std::sync::OnceLock<Option<Arc<asset_models::GltfRead>>>>>,
    gone: Vec<String>,
    /// Host API 1.19 (`model_asset_clip`): the glTF models' own clips, each
    /// its length in ticks, for the snapshot, and how many reads it counts;
    /// and each posed copy's part meshes with what they last showed.
    clip_info: Arc<HashMap<String, Vec<u32>>>,
    clips_counted: usize,
    posed: HashMap<Entity, (Vec<Entity>, (u32, u32))>,
    /// The models whose shadow (`model_shadows`) the log has told of.
    shadow_said: std::collections::HashSet<String>,
}

/// Sora's battle voice lines for the mods (`sound_voice`), made again only
/// when the field's voice bank changes.
fn sora_voices(
    kept: &mut Option<Arc<f::SoraVoices>>,
    voices: Option<&super::drive_room::Voices>,
) -> Option<Arc<f::SoraVoices>> {
    let Some(v) = voices else {
        *kept = None;
        return None;
    };
    let (bank, rows) = v.rows_of(1);
    if kept
        .as_ref()
        .is_none_or(|k| k.bank != bank || k.rows != rows)
    {
        *kept = Some(Arc::new(f::SoraVoices { bank, rows }));
    }
    kept.clone()
}

/// `obj/<name>.mdlx` from the game's files, in its bind pose.
fn read_model(source: &data::probe_source::ProbeSource, name: &str) -> ModelRead {
    let library = data::path_lookup::Library::open(source).ok()?;
    let found = library.find(&format!("obj/{name}.mdlx"))?;
    let mut models =
        data::model_inspection::read_model_at(source, found.index, found.ordinal, found.name_hash)
            .ok()?;
    if models.is_empty() {
        return None;
    }
    let mut model = models.remove(0);
    model.merge_parts_by_texture();
    posed(model)
}

/// A read model in its bind pose, with its bounds.
fn posed(model: data::model_inspection::InspectionModel) -> ModelRead {
    let bind_pose = model
        .skinning
        .bind_pose(data::model_pose::PoseProfile::Legacy)
        .ok()?;
    let pose: Vec<Vec3> = bind_pose
        .position_bits
        .iter()
        .map(|p| Vec3::from_array(p.map(f32::from_bits)))
        .collect();
    let bind = bind_pose
        .matrix_bits
        .iter()
        .map(|m| Mat4::from_cols_array(&m.map(f32::from_bits)))
        .collect();
    let rigid = model.skinning.rigid();
    let (lo, hi) = pose.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| {
        (lo.min(*p), hi.max(*p))
    });
    if pose.is_empty() || !lo.is_finite() || !hi.is_finite() {
        return None;
    }
    Some(Arc::new(ReadModel {
        posed: Arc::new(super::skateboard_room::PosedModel { model, pose }),
        bounds: [lo.x, lo.y, lo.z, hi.x, hi.y, hi.z],
        rigid,
        bind,
    }))
}

/// Motion `motion` (`f::motion_name`) of the model `obj/<name>.mdlx`: a
/// slot of `obj/<name>.mset`, or an event motion
/// `anm/us/<folder>/<name in lower case>/<file>.anb` (the event scripts'
/// `anm_<folder>/<file>`, `cutscene::load::motion_path`): its bone
/// matrices for each tick (as the field's townspeople's,
/// `field_npcs::load_npc`).
fn read_motion(source: &data::probe_source::ProbeSource, name: &str, motion: &str) -> MotionRead {
    let model = read_model(source, name)?;
    let mut library = data::path_lookup::Library::open(source).ok()?;
    let sel = match motion.parse::<usize>() {
        Ok(slot) => {
            let found = library.find(&format!("obj/{name}.mset"))?;
            data::motion::read_slots(source, found.index, found.ordinal, found.name_hash, &[slot])
                .ok()?
                .into_iter()
                .next()?
        }
        Err(_) => {
            let (dir, file) = motion.split_once('/')?;
            let path = format!("anm/us/{dir}/{}/{file}.anb", name.to_ascii_lowercase());
            let anb = library.read(&path).ok()?;
            let mut sel = data::motion::read_anb(&anb, 0).ok()?;
            sel.triggers = data::motion_trigger::inspect_anb(&anb).unwrap_or_default();
            sel
        }
    };
    motion_frames(&model, &sel)
}

/// A motion on a read model: its bone matrices for each tick, its root's
/// own move taken out.
fn motion_frames(model: &ReadModel, sel: &data::motion::SelectedMotion) -> MotionRead {
    let (clip, key_start) = super::clip_poses::clip_for(sel).ok()?;
    let mut frames = Vec::new();
    for offset in 0..=clip.end.min(MOTION_TICKS) {
        let (pose, evaluated) = model
            .posed
            .model
            .skinning
            .sample_evaluated(&sel.motion, (key_start + offset) as f32)
            .ok()?;
        let r = Vec3::from_array(evaluated.root_translation).extend(0.);
        frames.push(
            pose.matrix_bits
                .iter()
                .map(|m| {
                    let mut m = Mat4::from_cols_array(&m.map(f32::from_bits));
                    m.w_axis -= r;
                    m.to_cols_array()
                })
                .collect(),
        );
    }
    Some(Arc::new(f::MotionFrames {
        loop_start: (clip.loop_start as usize).min(frames.len().saturating_sub(1)),
        frames,
    }))
}

/// `bgm/music<track>` of the game's files, decoded on a worker thread as
/// the field's own music is (`music_play_game`, host API 1.14).
fn read_game_music(
    source: &Arc<data::probe_source::ProbeSource>,
    track: u16,
) -> Arc<std::sync::OnceLock<Option<visual::sound::Music>>> {
    let cell = Arc::new(std::sync::OnceLock::new());
    let (source, done) = (source.clone(), cell.clone());
    let spawned = std::thread::Builder::new()
        .name(format!("mod music {track}"))
        .spawn(move || {
            let path = format!("bgm/music{track:03}.win32.scd");
            let read = data::path_lookup::Library::open(&source)
                .ok()
                .and_then(|mut library| library.read(&path).ok())
                .and_then(|bytes| visual::sound::decode_music(bytes).ok());
            if read.is_none() {
                eprintln!("Code mods: {path} is not a music track in the game's files.");
            }
            let _ = done.set(read);
        });
    if spawned.is_err() {
        let _ = cell.set(None);
    }
    cell
}

impl ModModels {
    /// Starts reading `name` once.
    fn want(&mut self, source: &Arc<data::probe_source::ProbeSource>, name: &str) {
        // (A mod's own model is read when the mod loads it, `add_asset`.)
        let game_names = self.reads.len().saturating_sub(self.assets.len());
        if f::is_asset_model(name) || self.reads.contains_key(name) || game_names >= MODEL_NAMES {
            return;
        }
        let cell = Arc::new(std::sync::OnceLock::new());
        self.reads.insert(name.to_owned(), cell.clone());
        let (source, owned) = (source.clone(), name.to_owned());
        let spawned = std::thread::Builder::new()
            .name(format!("mod model {name}"))
            .spawn(move || {
                let read = read_model(&source, &owned);
                match &read {
                    Some(m) => eprintln!(
                        "Code mods: model obj/{owned}.mdlx read ({} vertices, bounds {:?}).",
                        m.posed.pose.len(),
                        m.bounds
                    ),
                    None => {
                        eprintln!("Code mods: obj/{owned}.mdlx is not a model in the game's files.")
                    }
                }
                let _ = cell.set(read);
            });
        if spawned.is_err()
            && let Some(cell) = self.reads.get(name)
        {
            let _ = cell.set(None);
        }
    }

    /// Starts reading motion `motion` of `name` once.
    fn want_motion(
        &mut self,
        source: &Arc<data::probe_source::ProbeSource>,
        name: &str,
        motion: &str,
    ) {
        if f::is_asset_model(name) {
            return self.want_asset_motion(name, motion);
        }
        let key = (name.to_owned(), motion.to_owned());
        if self.motions.contains_key(&key) || self.motions.len() >= MOTIONS {
            return;
        }
        let cell = Arc::new(std::sync::OnceLock::new());
        self.motions.insert(key.clone(), cell.clone());
        let (source, owned, motion) = (source.clone(), name.to_owned(), motion.to_owned());
        let spawned = std::thread::Builder::new()
            .name(format!("mod motion {name} {motion}"))
            .spawn(move || {
                let read = read_motion(&source, &owned, &motion);
                match &read {
                    Some(m) => eprintln!(
                        "Code mods: motion {motion} of {owned} read ({} ticks).",
                        m.frames.len()
                    ),
                    None => eprintln!("Code mods: {owned} has no motion {motion}."),
                }
                let _ = cell.set(read);
            });
        if spawned.is_err()
            && let Some(cell) = self.motions.get(&key)
        {
            let _ = cell.set(None);
        }
    }

    /// The snapshot's motion list, rebuilt when a read has ended.
    fn motion_info(&mut self) -> Arc<HashMap<(String, String), MotionRead>> {
        let done = self.motions.values().filter(|c| c.get().is_some()).count();
        if done != self.motions_counted {
            self.motions_counted = done;
            self.motion_info = Arc::new(
                self.motions
                    .iter()
                    .filter_map(|(k, c)| Some((k.clone(), c.get()?.clone())))
                    .collect(),
            );
        }
        self.motion_info.clone()
    }

    /// The snapshot's model list, rebuilt when a read has ended.
    fn info(&mut self) -> Arc<HashMap<String, Option<[f32; 6]>>> {
        let done = self.reads.values().filter(|c| c.get().is_some()).count()
            + self.gltf.values().filter(|c| c.get().is_some()).count();
        if done != self.counted {
            self.counted = done;
            let game = self
                .reads
                .iter()
                .filter_map(|(n, c)| Some((n.clone(), c.get()?.as_ref().map(|r| r.bounds))));
            let gltf = self
                .gltf
                .iter()
                .filter_map(|(n, c)| Some((n.clone(), c.get()?.as_ref().map(|r| r.bounds))));
            self.info = Arc::new(game.chain(gltf).collect());
        }
        self.info.clone()
    }

    /// The snapshot's list of the glTF models' clips, rebuilt when a read
    /// has ended.
    fn clips(&mut self) -> Arc<HashMap<String, Vec<u32>>> {
        let done = self.gltf.values().filter(|c| c.get().is_some()).count();
        if done != self.clips_counted {
            self.clips_counted = done;
            self.clip_info = Arc::new(
                self.gltf
                    .iter()
                    .filter_map(|(n, c)| Some((n.clone(), c.get()?.as_ref()?.clip_ticks())))
                    .collect(),
            );
        }
        self.clip_info.clone()
    }
}

/// What the code mods asked, merged, and what the field keeps between
/// ticks to make the next snapshot.
/// The mods' changes to the shops' goods (`shop_stock`): shop, item, added.
type ShopChanges = Vec<(i16, u16, bool)>;

#[derive(Resource, Default)]
pub struct ModHooks {
    /// Sora's voice lines as last given to the mods (`sound_voice`).
    voices: Option<Arc<f::SoraVoices>>,
    keys: u128,
    pad: u32,
    actions: u32,
    /// The area the collision was made for (None: not made yet; the test
    /// room's own arena has no area).
    area: Option<Option<(u8, u8)>>,
    collision: Arc<Collision>,
    hp: Option<i32>,
    position: Option<[f32; 3]>,
    /// Each script enemy's act names as first read (host API 1.18).
    enemy_acts: HashMap<u32, Arc<Vec<String>>>,
    /// Each enemy's HP and whether it lived last tick (what the hit and
    /// defeat events compare against).
    pub(super) enemies: HashMap<u32, (i32, bool)>,
    running: bool,
    /// A menu is over the field (the mods' HUD is not drawn).
    pub(super) menu: bool,
    rest: Option<Rest>,
    /// Applied after Sora's move.
    move_to: Option<[f32; 3]>,
    yaw: Option<f32>,
    /// Held each frame until changed.
    camera: Option<CameraOverride>,
    pose: Option<Arc<Vec<[f32; 16]>>>,
    hud: Vec<(usize, Vec<HudDraw>)>,
    /// Taken by the frame's presentation.
    textures: Vec<(usize, TextureOp)>,
    sounds: Vec<(usize, SoundOp)>,
    /// Gone off since the last frame: their textures and voices go.
    dropped: Vec<usize>,
    /// For how many ticks each slot that went off has been `dropped`.
    went_off: HashMap<usize, u32>,
    slots: usize,
    models: ModModels,
    /// The mods' own meshes: made and deleted (taken by the frame's
    /// presentation), and this tick's draws.
    meshes: Vec<(usize, MeshOp)>,
    mesh_draws: Vec<(usize, MeshDraw)>,
    /// Mouse motion gathered by the frames since the last tick.
    mouse: [f32; 2],
    /// The pointer on the HUD canvas as last seen, and the wheel's turn
    /// since the last tick (lines).
    pointer: Option<[f32; 2]>,
    wheel: f32,
    /// A mod holds the mouse (`mouse_capture`), and whether the window
    /// does now.
    capture: bool,
    captured: bool,
    /// The mods' changes to the game's progress this tick (`save` group),
    /// with the slot that asked.
    save_ops: Vec<(usize, f::SaveOp)>,
    /// The game's enemies mods may bring in (`spawn` group): catalog entry
    /// and model name, made once per catalog; and how many mods brought.
    kinds: Option<(usize, Vec<usize>, Arc<Vec<String>>)>,
    spawned: u16,
    /// Host API 1.13 (`mod_state`): what the last tick saw, Sora's
    /// equipment as last given, and the mods' changes to enemies and
    /// their system effects, with the slot that asked.
    seen: super::mod_state::Seen,
    /// Host API 1.17: what the last tick saw of munny, EXP, the party,
    /// doors, summons, limits, abilities and the mission, and the shops'
    /// goods as last worked out (with the tick and the mods' changes they
    /// were worked out with).
    progress_seen: super::mod_progress::Seen,
    shops: Option<(u64, ShopChanges, Arc<Vec<f::Shop>>)>,
    equipment: Arc<[Vec<u16>; 4]>,
    /// The second deck's commands the mods were last shown (host API
    /// 1.16).
    deck: Arc<Vec<f::DeckCommand>>,
    pub(super) enemy_ops: Vec<(usize, f::EnemyOp)>,
    pub(super) effects: Vec<(usize, u16, [f32; 3])>,
    /// Host API 1.14 (`game_music_hold`): a mod holds the field's music
    /// silent (its fade, in ticks), and the fade its giving back takes.
    pub(super) music_hold: Option<u16>,
    pub(super) music_release: u16,
    /// Host API 1.14 (`music_play_game`): the game's tracks being read for
    /// the mods, each with its mod's slot, gain and fade.
    music_reads: Vec<GameMusic>,
    /// Host API 1.14 (`model_texture`): each texture a mod put on a model
    /// it shows (slot, model name, place, texture), and the mods' textures
    /// as the presentation holds them.
    model_textures: Vec<(usize, String, u32, u32)>,
    texture_handles: HashMap<(usize, u32), Handle<Image>>,
    /// The mods ran last tick (when they stop, their sound stops), and
    /// how many times they had been started again (`code::restarts`: a
    /// reload ends the sound of the mods from before it).
    ran: bool,
    silence: bool,
    restarts: u32,
    /// Host API 1.14 (`hud_game_text`): the game's font as the camp menu
    /// loaded it, by the place of its width table (a language change
    /// loads another): the widths and the measure made of them.
    game_font: Option<(usize, Arc<Vec<u8>>, f::GameText)>,
    /// Host API 1.14: the menu last told to the mods (`MENU`), the saves
    /// made as last seen (`SAVE_MADE`), and the people's names of the room
    /// (`npc_name`).
    menu_shown: i32,
    saves: u32,
    npc_names: Vec<Arc<str>>,
}

/// With this many orbs in the room a mod's `prize_drop` adds no more.
const MOD_PRIZES_LIVE: usize = 256;

/// The game's own font's line height and cell at size 18, as
/// `field_command_menu` draws it.
const GAME_FONT_CELL: [f32; 2] = [18., 24.];

/// A text of a mod's in the game's own font: its bytes and its width at
/// `size`.
fn game_text(widths: &[u8], size: f32, text: &str) -> (Vec<u8>, f32) {
    let bytes = super::second_deck::mod_text(text);
    let font = visual::field_command_menu::Font { widths, pad: 1 };
    let width = visual::field_command_menu::text_width(&bytes, &font, size);
    (bytes, width)
}

/// The game's font and icon sheets for the mods' HUD (`hud_game_text`,
/// `hud_icon`): each sheet's image, size in texels and texel scale, and
/// the font's widths.
struct GameSheets {
    font: (Handle<Image>, [u32; 2], f32),
    icons: (Handle<Image>, [u32; 2], f32),
    widths: Arc<Vec<u8>>,
}

/// `corners` (triangles, in the 2D layer's space) cut to the rectangle
/// `[left, bottom, right, top]`: each triangle's part inside it, as
/// triangles.
fn clip_corners(corners: &[Corner], rect: [f32; 4]) -> Vec<Corner> {
    let [left, bottom, right, top] = rect;
    let mut out = Vec::with_capacity(corners.len());
    let (triangles, _) = corners.as_chunks::<3>();
    for tri in triangles {
        let inside = tri
            .iter()
            .all(|c| c.0[0] >= left && c.0[0] <= right && c.0[1] >= bottom && c.0[1] <= top);
        if inside {
            out.extend_from_slice(tri);
            continue;
        }
        // Sutherland-Hodgman against the four edges.
        let mut piece: Vec<Corner> = tri.to_vec();
        for (axis, limit, keep_above) in [
            (0, left, true),
            (0, right, false),
            (1, bottom, true),
            (1, top, false),
        ] {
            let within = |c: &Corner| {
                if keep_above {
                    c.0[axis] >= limit
                } else {
                    c.0[axis] <= limit
                }
            };
            let mut next = Vec::with_capacity(piece.len() + 2);
            for i in 0..piece.len() {
                let (a, b) = (piece[i], piece[(i + 1) % piece.len()]);
                let (ain, bin) = (within(&a), within(&b));
                if ain {
                    next.push(a);
                }
                if ain != bin {
                    let t = (limit - a.0[axis]) / (b.0[axis] - a.0[axis]);
                    let mix = |p: f32, q: f32| p + (q - p) * t;
                    next.push((
                        [mix(a.0[0], b.0[0]), mix(a.0[1], b.0[1])],
                        [mix(a.1[0], b.1[0]), mix(a.1[1], b.1[1])],
                        std::array::from_fn(|k| mix(a.2[k], b.2[k])),
                    ));
                }
            }
            piece = next;
            if piece.len() < 3 {
                break;
            }
        }
        // The piece as a fan.
        for i in 1..piece.len().saturating_sub(1) {
            out.extend([piece[0], piece[i], piece[i + 1]]);
        }
    }
    out
}

/// One of the game's music tracks a mod asked to play as its own music:
/// the slot, the gain and fade it asked, and the track as read (None: the
/// game has no such track).
type GameMusic = (
    usize,
    f32,
    u16,
    Arc<std::sync::OnceLock<Option<visual::sound::Music>>>,
);

/// The mixer key of a mod's music (`music_play`): one voice a mod.
const MUSIC_VOICE: u32 = 0xC0DF_0000;

/// The fade the field's music comes back over when a mod that held it
/// stops without saying (ticks).
const MUSIC_RELEASE: u16 = 30;

/// Spawn serials of the enemies code mods bring in (above an area's own,
/// below the crowds' 0xc000, KHC's halves' 0xd000, the party's drawn
/// enemies' 0xe000 and a script summoner's 0xf000). They had shared 0xe000
/// with the drawn enemies (T1381), which are never armed, so no mod's enemy
/// got its AI. (T1383)
pub(super) const MOD_SPAWN_SERIAL: u16 = 0xb000;
/// The most enemies mods may have in the room at once.
const MOD_SPAWN_LIVE: usize = 24;

/// The catalog's entries a mod may bring in: fighters the game can make
/// (`area_enemies::fighter`'s test), one per model name.
fn spawn_kinds(gallery: &EnemyGallery) -> (Vec<usize>, Vec<String>) {
    let mut entries = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for (i, e) in gallery.catalog.entries.iter().enumerate() {
        if super::enemy_battle::supported(e)
            && e.object_id != super::enemy_battle::SEPHIROTH
            && e.model_available
            && (e.motions_available || e.animation_name.is_empty())
            && !e.model_name.is_empty()
            && !names.contains(&e.model_name)
        {
            entries.push(i);
            names.push(e.model_name.clone());
        }
    }
    (entries, names)
}

/// The conditions `camp_menu::field_running` checks.
#[derive(SystemParam)]
pub struct FieldMenus<'w> {
    camp: Option<Res<'w, CampRes>>,
    debug: Res<'w, DebugMenu>,
    game_over: Option<Res<'w, game_over::GameOverRes>>,
    tutorial: Option<Res<'w, tutorial_pause::TutorialPause>>,
    mission: Option<Res<'w, mission_choice::MissionChoice>>,
    settings: Option<Res<'w, crate::game_settings::GameSettings>>,
}

impl FieldMenus<'_> {
    /// The menu up over the field, for the mods' `MENU` event
    /// (`f::event::menu`, host API 1.14).
    fn which(&self, game: &Game) -> i32 {
        use f::event::menu;
        if self.settings.as_ref().is_some_and(|g| g.up()) {
            return menu::SETTINGS;
        }
        if let Some(c) = self.camp.as_ref() {
            if c.files.as_ref().is_some_and(|f| f.ui.is_some()) {
                return menu::FILES;
            }
            if c.shop.is_some() {
                return menu::SHOP;
            }
            if c.world_menu.is_some() {
                return menu::WORLD;
            }
            if c.journal.is_some() || c.curtain.is_some() {
                return menu::JOURNAL;
            }
            if c.open.is_some() {
                return menu::CAMP;
            }
        }
        if self.debug.open {
            return menu::DEBUG;
        }
        if self.up(game) {
            menu::OTHER
        } else {
            menu::NONE
        }
    }

    fn up(&self, game: &Game) -> bool {
        // A duel's slowed field (host API 1.11) skips steps: no menu is up.
        // Nor under a mod's own slow motion or stop (`field_speed`, 1.16) or a
        // mission's (a boss's last blow).
        let rules = &game.battle_rules;
        let slowed = rules.game_speed * game.mod_ui.acts.speed() < 1.;
        !((rules.field_step || game.versus || slowed)
            && (game.versus
                || self.camp.as_ref().is_none_or(|c| !c.menu_up())
                    && self.tutorial.as_ref().is_none_or(|p| !p.up())
                    && self.mission.as_ref().is_none_or(|p| !p.up())
                    && self.settings.as_ref().is_none_or(|g| !g.up())
                    && !self.debug.holds_field(game)
                    && self.game_over.as_ref().is_none_or(|g| g.field_runs())))
    }
}

#[derive(SystemParam)]
pub struct Devices<'w, 's> {
    touches: Option<Res<'w, Touches>>,
    window: Query<'w, 's, &'static Window, With<bevy::window::PrimaryWindow>>,
    keys: Res<'w, ButtonInput<KeyCode>>,
    /// The keyboard and the pads while a mod's text box takes them
    /// (`text_capture`).
    text_box: Option<Res<'w, crate::mods::text_box::TextBox>>,
    mouse: Res<'w, ButtonInput<MouseButton>>,
    pads: Query<'w, 's, (Entity, &'static Gamepad)>,
    typed: MessageReader<'w, 's, bevy::input::keyboard::KeyboardInput>,
    rumble: MessageWriter<'w, bevy::input::gamepad::GamepadRumbleRequest>,
    /// The player's bindings and the pads as the game's own input reads
    /// them (`action_state`, host API 1.20).
    controls: Option<Res<'w, visual::input::Controls>>,
    named_pads: Query<'w, 's, (&'static Gamepad, Option<&'static Name>)>,
}

/// The game's own actions held now and the sticks (`action_state`,
/// `action_sticks`, host API 1.20): the pad the game makes of the
/// player's devices through their bindings, so a key, a mouse button and
/// a pad button that mean Jump all read as Jump.
fn read_actions(d: &Devices) -> (u32, [f32; 4]) {
    use f::action as a;
    use visual::controller::{self, button as b};
    let Some(controls) = d.controls.as_deref() else {
        return (0, [0.; 4]);
    };
    let (data, _, _) = visual::input::read_devices(&d.keys, &d.mouse, 0., &d.named_pads, controls);
    let table = [
        (controller::DECIDE_BUTTON, a::CONFIRM),
        (controller::BACK_BUTTON, a::CANCEL),
        (b::SQUARE, a::GUARD),
        (b::TRIANGLE, a::REACTION),
        (b::R1, a::LOCK_ON),
        (b::L1, a::SHORTCUTS),
        (b::L2, a::L2),
        (b::R2, a::R2),
        (b::UP, a::UP),
        (b::DOWN, a::DOWN),
        (b::LEFT, a::LEFT),
        (b::RIGHT, a::RIGHT),
        (b::START, a::PAUSE),
        (b::SELECT, a::VIEW),
        (b::L3, a::L3),
        (b::R3, a::R3),
    ];
    let held = table
        .iter()
        .filter(|(button, _)| data.buttons & button != 0)
        .fold(0, |m, (_, bit)| m | bit);
    // (The pad's y grows down; forward and up are positive for the mods.)
    let (l, r) = (
        controller::analog(data.left),
        controller::analog(data.right),
    );
    (held, [l[0], -l[1], r[0], -r[1]])
}

/// The wall clock for the mods (`clock_now`, host API 1.20). The PC's
/// offset from UTC is read again every ten seconds (a clock change, a
/// summer time's start).
fn clock(tick: u64) -> f::Clock {
    if tick.is_multiple_of(600) {
        code::say_local_offset();
    }
    f::Clock::now()
}

fn key_codes() -> [(KeyCode, u8); 90] {
    use KeyCode::*;
    let letters = [
        KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO,
        KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ,
    ];
    let digits = [
        Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9,
    ];
    let fkeys = [F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12];
    let rest = [
        ArrowUp,
        ArrowDown,
        ArrowLeft,
        ArrowRight,
        Space,
        Enter,
        Escape,
        Tab,
        Backspace,
        ShiftLeft,
        ShiftRight,
        ControlLeft,
        ControlRight,
        AltLeft,
        AltRight,
        Insert,
        Delete,
        Home,
        End,
        PageUp,
        PageDown,
        Minus,
        Equal,
        BracketLeft,
        BracketRight,
        Semicolon,
        Quote,
        Comma,
        Period,
        Slash,
        Backslash,
        Backquote,
        Numpad0,
        Numpad1,
        Numpad2,
        Numpad3,
        Numpad4,
        Numpad5,
        Numpad6,
        Numpad7,
        Numpad8,
        Numpad9,
    ];
    let mut out = [(KeyA, 0u8); 90];
    for (i, k) in letters
        .into_iter()
        .chain(digits)
        .chain(fkeys)
        .chain(rest)
        .enumerate()
    {
        out[i] = (k, i as u8 + 1);
    }
    out
}

/// The keys and mouse buttons down. `kept`: the keys the debug menu's
/// window has for its search line, which are no mod's shortcut. (Not while a
/// mod's text box has the keyboard: that window reads none of it then.)
fn read_keys(d: &Devices, kept: impl Fn(KeyCode) -> bool) -> u128 {
    let mut down = 0u128;
    let taken = d.text_box.as_deref().and_then(|t| t.keyboard());
    let keys = taken.unwrap_or(&d.keys);
    for (k, i) in key_codes() {
        if keys.pressed(k) && (taken.is_some() || !kept(k)) {
            down |= 1 << i;
        }
    }
    for (b, i) in [
        (MouseButton::Left, 91),
        (MouseButton::Right, 92),
        (MouseButton::Middle, 93),
    ] {
        if d.mouse.pressed(b) {
            down |= 1 << i;
        }
    }
    down
}

fn read_pad(d: &Devices) -> f::Pad {
    read_pads(d).into_iter().next().unwrap_or_default()
}

/// Every pad connected, in the order `pad_state` numbers them (0 is the
/// one the `pad_*` functions read).
fn read_pads(d: &Devices) -> Vec<f::Pad> {
    let taken = |e| d.text_box.as_deref().and_then(|t| t.pad(e));
    d.pads
        .iter()
        .map(|(e, pad)| pad_state(taken(e).unwrap_or(pad)))
        .collect()
}

/// The fingers on the screen (`touch_state`, host API 1.14), on the HUD's
/// canvas: those down, then those that went up this tick.
fn read_touches(d: &Devices) -> Vec<f::Touch> {
    let (Some(touches), Ok(window)) = (d.touches.as_ref(), d.window.single()) else {
        return Vec::new();
    };
    let at = |p: Vec2| canvas_point(p.x, p.y, window.width(), window.height());
    let down = touches.iter().map(|t| f::Touch {
        id: t.id() as u32,
        phase: if touches.just_pressed(t.id()) { 1 } else { 2 },
        at: at(t.position()),
    });
    let up = touches.iter_just_released().map(|t| f::Touch {
        id: t.id() as u32,
        phase: 3,
        at: at(t.position()),
    });
    down.chain(up).take(16).collect()
}

/// What was typed since the last tick (`text_typed`): the characters of
/// the keys pressed, with no control characters, at most 64.
fn read_typed(d: &mut Devices) -> String {
    d.typed
        .read()
        .filter(|e| e.state.is_pressed())
        .filter_map(|e| e.text.as_ref())
        .flat_map(|t| t.chars())
        .filter(|c| !c.is_control())
        .take(64)
        .collect()
}

/// The mods' rumbles (`pad_rumble`): each pad's motors for the ticks asked.
fn send_rumble(d: &mut Devices, rumble: &[f::Rumble]) {
    for r in rumble {
        let Some((gamepad, _)) = d.pads.iter().nth(usize::from(r.pad)) else {
            continue;
        };
        d.rumble
            .write(bevy::input::gamepad::GamepadRumbleRequest::Add {
                gamepad,
                duration: std::time::Duration::from_secs_f32(f32::from(r.ticks) / 60.),
                intensity: bevy::input::gamepad::GamepadRumbleIntensity {
                    strong_motor: r.strong,
                    weak_motor: r.weak,
                },
            });
    }
}

fn pad_state(pad: &Gamepad) -> f::Pad {
    use GamepadButton::*;
    let buttons = [
        South,
        East,
        West,
        North,
        LeftTrigger,
        RightTrigger,
        LeftTrigger2,
        RightTrigger2,
        Select,
        Start,
        LeftThumb,
        RightThumb,
        DPadUp,
        DPadDown,
        DPadLeft,
        DPadRight,
    ];
    let down = buttons
        .iter()
        .enumerate()
        .filter(|(_, b)| pad.pressed(**b))
        .fold(0u32, |m, (i, _)| m | 1 << i);
    let axis = |a| pad.get(a).unwrap_or(0.);
    f::Pad {
        connected: true,
        down,
        pressed: 0,
        released: 0,
        axes: [
            axis(GamepadAxis::LeftStickX),
            axis(GamepadAxis::LeftStickY),
            axis(GamepadAxis::RightStickX),
            axis(GamepadAxis::RightStickY),
            pad.get(GamepadButton::LeftTrigger2).unwrap_or(0.),
            pad.get(GamepadButton::RightTrigger2).unwrap_or(0.),
        ],
    }
}

fn action_of(a: Action) -> (i32, i32) {
    match a {
        Action::Idle => (0, -1),
        Action::Walk | Action::LoweredWalk => (1, -1),
        Action::Run | Action::LoweredRun => (2, -1),
        Action::Jump => (3, -1),
        Action::Fall => (4, -1),
        Action::Land => (5, -1),
        Action::Attack(i) => (6, i as i32),
        Action::AirAttack(i) => (7, i as i32),
        Action::Cast(i) => (8, i as i32),
        Action::AirCast(i) => (9, i as i32),
        Action::Hurt(i) => (10, i as i32),
        Action::StanceSwitch => (11, -1),
        Action::Guard => (12, -1),
        Action::GuardRecoil => (13, -1),
        Action::WallRecoil => (14, -1),
        Action::Item => (15, -1),
        Action::Drive => (16, -1),
        Action::DriveIn => (17, -1),
        Action::HighJump => (18, -1),
        Action::Growth(m) => (19, m as i32),
        Action::Scripted(m) => (20, m as i32),
    }
}

fn cols(m: Mat4) -> [f32; 16] {
    m.to_cols_array()
}

/// The field's tick for code mods: the snapshot, every mod's tick, and what
/// must apply before Sora moves (control, blocked buttons, HP and MP).
#[allow(clippy::too_many_arguments)]
pub fn tick(
    mut hooks: ResMut<ModHooks>,
    mut game: ResMut<Game>,
    devices: Devices,
    menus: FieldMenus,
    area: Option<Res<AreaRes>>,
    mut gallery: ResMut<EnemyGallery>,
    minigames: Option<Res<super::minigame_room::Minigames>>,
    camp: Option<Res<CampRes>>,
    camera: Query<(&Transform, &Projection), CameraOnly>,
    root: Query<&Transform, With<SoraRoot>>,
    rig: Option<Res<SoraRig>>,
    frame: Res<Ui2dFrame>,
    mut outside: ResMut<OutsideMods>,
    targeting: Option<Res<super::enemy_target::Targeting>>,
    talk: Option<Res<super::field_npcs::Talk>>,
) {
    let mut devices = devices;
    if code::with(|_| ()).is_none() {
        // (No mod to tell: what the field noted for them is let go.)
        game.party_state.mod_events.clear();
        code::set_takes_text(false);
        if std::mem::take(&mut hooks.ran) {
            // The mods stopped: the field's music is given back and their
            // own sound ends.
            hooks.music_hold = None;
            hooks.music_release = MUSIC_RELEASE;
            hooks.music_reads.clear();
            hooks.model_textures.clear();
            hooks.silence = true;
            // What they held of Sora and the battle is let go (1.16).
            super::mod_acts::stopped(&mut game);
            super::mod_progress::stopped(&mut game);
            game.mod_ui.room.clear();
            super::mod_fx::stop(&mut game, None);
            crate::mods::video::drop_mods(None);
        }
        return;
    }
    hooks.ran = true;
    game.mod_ui.begin();
    if hooks.restarts != code::restarts() {
        hooks.restarts = code::restarts();
        hooks.went_off.clear();
        hooks.music_reads.clear();
        hooks.silence = true;
    }
    let h = &mut *hooks;
    let mut events = Vec::new();
    // Input, with presses and releases from tick to tick.
    let down = read_keys(&devices, |k| menus.debug.types(k));
    let keys = f::Keys {
        down,
        pressed: down & !h.keys,
        released: h.keys & !down,
    };
    h.keys = down;
    let mut pad = read_pad(&devices);
    pad.pressed = pad.down & !h.pad;
    pad.released = h.pad & !pad.down;
    h.pad = pad.down;
    let (held, sticks) = read_actions(&devices);
    let actions = f::Actions {
        held,
        pressed: held & !h.actions,
        released: h.actions & !held,
        sticks,
    };
    h.actions = held;
    // A mod's key option in the camp menu waiting for a press.
    crate::mods::code::feed_key_capture(keys.pressed, pad.pressed);
    // The field's state.
    let loading = area.as_ref().is_some_and(|a| a.transition.is_some());
    let menu = menus.up(&game);
    let running = !menu && !loading;
    // A talk window or an event holding the field (host API 1.13): the
    // field still runs under it.
    let scene = super::mod_state::scene(&game);
    let state = (if running { field::RUNNING } else { 0 })
        | (if menu { field::MENU } else { 0 })
        | (if loading { field::LOADING } else { 0 })
        | (if scene != 0 { field::EVENT } else { 0 });
    h.menu = menu;
    // A menu came up or went away, and a save was made (host API 1.14).
    let which = menus.which(&game);
    if which != h.menu_shown {
        events.push(f::Event {
            kind: f::event::MENU,
            a: which,
            b: h.menu_shown,
            ..Default::default()
        });
        h.menu_shown = which;
    }
    let saves = game.menu_asks.files_saved;
    if saves > h.saves {
        events.push(f::Event {
            kind: f::event::SAVE_MADE,
            a: saves as i32,
            ..Default::default()
        });
    }
    h.saves = saves;
    if running != h.running {
        h.running = running;
        events.push(f::Event {
            kind: event::FIELD,
            a: running as i32,
            ..Default::default()
        });
    }
    // The area, and its collision once per area.
    let area_view = area.as_ref().map(|a| {
        let (w, n) = (a.current.world, a.current.area);
        f::Area {
            world: w,
            area: n,
            // (A made world's room by the world's own name: `sky_port05`.)
            name: if data::worlds::of_game(w) {
                format!("{}{:02}", WORLDS.get(w as usize).unwrap_or(&"xx"), n)
            } else {
                data::worlds::room_name(w, n)
            },
        }
    });
    let key = area_view.as_ref().map(|a| (a.world, a.area));
    let mut area_changed = false;
    if h.area != Some(key) && !loading {
        h.area = Some(key);
        area_changed = true;
        let triangles = game
            .world
            .mod_triangles()
            .into_iter()
            .map(|t| t.map(|v| v.to_array()))
            .collect();
        h.collision = Arc::new(Collision::new(triangles));
        if let Some((w, n)) = key {
            events.push(f::Event {
                kind: event::AREA_CHANGED,
                a: w as i32,
                b: n as i32,
                ..Default::default()
            });
        }
    }
    // Sora.
    let p = &game.sora.player;
    let v = &game.sora.vitals;
    let position = p.position;
    let velocity = h.position.map_or([0.; 3], |q| {
        [position[0] - q[0], position[1] - q[1], position[2] - q[2]]
    });
    h.position = Some(position);
    if let Some(rig) = rig.as_ref()
        && h.rest
            .as_ref()
            .is_none_or(|r| r.0 != rig.skinning.bones.len())
    {
        let rest = rig
            .skinning
            .bind_pose(data::model_pose::PoseProfile::Legacy)
            .map(|pose| {
                pose.matrix_bits
                    .iter()
                    .map(|b| b.map(f32::from_bits))
                    .collect()
            })
            .unwrap_or_default();
        let parents = rig.skinning.bones.iter().map(|b| b.header_i32[1]).collect();
        h.rest = Some((rig.skinning.bones.len(), Arc::new(rest), Arc::new(parents)));
    }
    let (action, action_detail) = action_of(p.action);
    let (rest, parents) = h
        .rest
        .as_ref()
        .map(|r| (r.1.clone(), r.2.clone()))
        .unwrap_or_default();
    let player = f::Player {
        position,
        yaw: p.yaw,
        velocity,
        grounded: !p.action.airborne(),
        hp: v.hp,
        max_hp: v.target.max_hp,
        mp: p.mp.cur,
        max_mp: p.mp.max,
        level: v.level as i32,
        action,
        action_detail,
        action_name: format!("{:?}", p.action),
        weapon: game.body_display.weapon_name.clone(),
        root: cols(root.single().map_or(Mat4::IDENTITY, |t| t.to_matrix())),
        bones: Arc::new(
            game.pose_display
                .display_bones
                .iter()
                .map(|m| cols(*m))
                .collect(),
        ),
        rest,
        parents,
    };
    if let Some(before) = h.hp
        && player.hp < before
    {
        events.push(f::Event {
            kind: event::HIT_TAKEN,
            a: before - player.hp,
            b: player.hp,
            ..Default::default()
        });
        if player.hp <= 0 {
            events.push(f::Event {
                kind: event::PLAYER_KO,
                ..Default::default()
            });
        }
    }
    h.hp = Some(player.hp);
    // The room's enemies: the field's own Shadow (the test room's), then
    // the area's.
    let mut enemies = Vec::new();
    let own = game.enemy.as_ref().filter(|rt| rt.enabled).map(|rt| {
        let e = &rt.enemy;
        (
            OWN_SHADOW,
            e.hp,
            e.alive(),
            e.stats.max_hp,
            e.position,
            e.yaw,
            "Shadow".to_owned(),
            (
                e.motion as i32,
                -1,
                e.motion_tick as i32,
                if e.targetable() {
                    f::enemy_flag::TARGETABLE
                } else {
                    0
                },
            ),
        )
    });
    let area_enemies = gallery.actors.iter().filter_map(|a| {
        let b = a.battle.as_ref()?;
        Some((
            a.id as u32,
            b.brain.hp(),
            b.brain.alive(),
            b.brain.pool(0).map_or(-1, |p| p.1),
            b.brain.position(),
            b.brain.yaw(),
            gallery
                .catalog
                .entries
                .get(a.entry)
                .map(|e| e.name.clone())
                .unwrap_or_default(),
            super::mod_state::enemy_state(&b.brain, a.spawn_serial),
        ))
    });
    // Each script enemy's act names, kept once its script has made its
    // table (its first tick; host API 1.18).
    for a in &gallery.actors {
        if let Some(b) = a.battle.as_ref()
            && h.enemy_acts
                .get(&(a.id as u32))
                .is_none_or(|n| n.is_empty())
        {
            let names = b.brain.mod_act_names();
            if !names.is_empty() {
                h.enemy_acts.insert(a.id as u32, Arc::new(names));
            }
        }
    }
    let no_acts = Arc::new(Vec::new());
    for (id, hp, alive, max_hp, position, yaw, name, more) in own.into_iter().chain(area_enemies) {
        if let Some(&(before, was_alive)) = h.enemies.get(&id) {
            if hp < before {
                events.push(f::Event {
                    kind: event::HIT_DEALT,
                    a: before - hp,
                    b: id as i32,
                    ..Default::default()
                });
            }
            if was_alive && !alive {
                events.push(f::Event {
                    kind: event::ENEMY_DEFEATED,
                    b: id as i32,
                    ..Default::default()
                });
            }
        }
        if h.enemies.insert(id, (hp, alive)).is_none() && alive {
            events.push(f::Event {
                kind: event::ENEMY_APPEARED,
                b: id as i32,
                x: position[0],
                y: position[1],
                z: position[2],
                ..Default::default()
            });
        }
        enemies.push(f::Enemy {
            id,
            alive,
            hp,
            max_hp,
            position,
            yaw,
            name,
            motion: more.0,
            act: more.1,
            elapsed: more.2,
            flags: more.3
                | if game.mod_ui.room.frozen(id) {
                    f::enemy_flag::FROZEN
                } else {
                    0
                },
            acts: h.enemy_acts.get(&id).unwrap_or(&no_acts).clone(),
        });
    }
    if h.enemies.len() > enemies.len() * 2 + 64 {
        let live: std::collections::HashSet<u32> = enemies.iter().map(|e| e.id).collect();
        h.enemies.retain(|id, _| live.contains(id));
        h.enemy_acts.retain(|id, _| live.contains(id));
    }
    // Each hit as it landed since the last tick (host API 1.3).
    for hit in crate::mods::code::take_hits() {
        events.push(f::Event {
            kind: event::HIT,
            a: hit.damage,
            b: hit.target,
            c: hit.attacker,
            x: hit.at[0],
            y: hit.at[1],
            z: hit.at[2],
            w: hit.guarded as i32 as f32,
        });
    }
    // What the party did for a mod since the last tick (host API 1.4).
    for (kind, a, b) in std::mem::take(&mut game.party_state.mod_events) {
        events.push(f::Event {
            kind,
            a,
            b,
            ..Default::default()
        });
    }
    // What the game noted for the mods since the last tick (host API 1.17).
    for (kind, a, b) in crate::mods::code::take_notes() {
        events.push(f::Event {
            kind,
            a,
            b,
            ..Default::default()
        });
    }
    // The party for the `party` group (host API 1.4).
    let party = area.as_ref().map(|a| {
        Arc::new(super::party_room::mod_view(
            &game,
            &a.current.members,
            a.current.world,
        ))
    });
    // The mission, the shops and the rest of the progress (host API 1.17).
    let mission = super::mod_progress::mission(&game, area.as_deref());
    super::mod_progress::changes(
        &mut h.progress_seen,
        &game,
        area.as_deref(),
        party.as_deref(),
        mission.as_deref(),
        &mut events,
    );
    let tick_now = game.tick;
    let changes = &game.mod_ui.progress.shop_stock;
    if h.shops
        .as_ref()
        .is_none_or(|s| tick_now.abs_diff(s.0) >= 30 || s.1 != *changes)
    {
        let shops = super::mod_progress::shops(&game, area.as_deref(), camp.as_deref());
        h.shops = Some((tick_now, changes.clone(), Arc::new(shops)));
    }
    let shops = h.shops.as_ref().map(|s| s.2.clone()).unwrap_or_default();
    let progress = area
        .as_deref()
        .map(|a| Arc::new(super::mod_progress::view(&game, a, camp.as_deref())));
    let camera = camera.single().ok().map(|(t, proj)| f::Camera {
        matrix: cols(t.to_matrix()),
        fov: match proj {
            Projection::Perspective(p) => p.fov,
            _ => 0.,
        },
    });
    let widen = frame.widen.max(1.);
    let screen = if minigames.as_ref().is_some_and(|m| m.running()) {
        f::screen::MINIGAME
    } else {
        f::screen::FIELD
    };
    // The game's enemies a mod may bring in (`spawn`, host API 1.3).
    let catalog_len = gallery.catalog.entries.len();
    if h.kinds.as_ref().is_none_or(|k| k.0 != catalog_len) {
        let (entries, names) = spawn_kinds(&gallery);
        h.kinds = Some((catalog_len, entries, Arc::new(names)));
    }
    let enemy_kinds = h.kinds.as_ref().map(|k| k.2.clone()).unwrap_or_default();
    if code::ask_item_names() {
        read_item_names(gallery.source.clone());
    }
    // Sora's numbers and the lock-on's target, and the events their
    // changes make (host API 1.13).
    let stats = super::mod_state::stats(&game);
    let lock = super::mod_state::lock_target(targeting.as_deref(), &game);
    super::mod_state::changes(&mut h.seen, scene, &stats, lock, &mut events);
    // The game's progress for the `save` group (host API 1.3).
    let mut save = Some(f::SaveView {
        munny: game.enemy.as_ref().map(|rt| rt.munny),
        items: Arc::new(
            game.items
                .as_ref()
                .map(|i| i.stock.clone())
                .or_else(|| camp.as_ref().map(|c| c.stock.clone()))
                .unwrap_or_default(),
        ),
        abilities: Arc::new(game.sora_record.ability_slots.clone()),
        drive: {
            let d = &game.sora.player.drive;
            [d.partial, d.level, d.max]
        },
        story: area
            .as_ref()
            .map(|a| Arc::new(a.source.progress().words().to_vec())),
        stats: Some(stats),
        equipment: super::mod_state::equipment(&mut h.equipment, &game),
        ..Default::default()
    });
    if let Some(save) = save.as_mut() {
        super::mod_state::levels(&game, save);
    }
    // The room's people, chests and prizes (host API 1.14).
    let room = area
        .as_deref()
        .map(|a| Arc::new(super::mod_state::room(&game, a, &mut h.npc_names)));
    // The game's own font for the mods, once the camp menu has loaded it.
    if let Some(c) = camp.as_deref() {
        let at = c.source.font.widths.as_ptr() as usize;
        if !c.source.font.widths.is_empty() && h.game_font.as_ref().is_none_or(|f| f.0 != at) {
            let widths = Arc::new(c.source.font.widths.clone());
            let table = widths.clone();
            let measure: Arc<f::FontMeasureFn> = Arc::new(move |size: f32, text: &str| {
                let scale = size / GAME_FONT_CELL[0];
                let height = GAME_FONT_CELL[1] * scale;
                [game_text(&table, size, text).1, height, height - 2.]
            });
            h.game_font = Some((at, widths, f::GameText(measure)));
        }
    }
    // What the room can do for the mods' 1.15 asks.
    let can = super::mod_ui::can(
        &game,
        talk.is_some(),
        game.mod_ui.bar,
        super::mod_ui::scenes_possible(&game, area.is_some(), camp.is_some()),
        running,
        scene,
    );
    let deck = super::mod_acts::deck(&mut h.deck, &game, area.as_deref().map(|a| a.current.world));
    // The room's exits, and its own fog and lights (host API 1.18).
    let exits = Arc::new(
        area.as_deref()
            .map(|a| super::mod_room::exits(&game, a))
            .unwrap_or_default(),
    );
    let can = can
        | if matches!(game.world, super::room_area::RoomWorld::Map(_)) {
            f::can::SOLIDS
        } else {
            0
        };
    let (language, volumes) = code::player_settings();
    let snapshot = Arc::new(Snapshot {
        can,
        exits,
        look: game.mod_ui.room.look(),
        language,
        volumes,
        actions,
        clock: clock(game.tick),
        camp_page: game.mod_ui.camp.open(),
        playing: code::playing(),
        effects: game.mod_ui.fx.view(),
        videos: crate::mods::video::tick(),
        hud_parts: code::hud_parts(),
        clips: h.models.clips(),
        reaction: game
            .reaction
            .shown()
            .filter(|c| c.mode != player::reaction_command::MODE_DIM && running)
            .map(|c| c.command),
        deck: deck.clone(),
        mission,
        shops,
        progress,
        pads: read_pads(&devices),
        lock,
        game_text: h.game_font.as_ref().map(|f| f.2.clone()),
        pad_kind: camp.as_deref().map_or(0, |c| c.glyph.min(3) as u8),
        room,
        touches: read_touches(&devices),
        measure: Some(super::mod_state::measure()),
        typed: read_typed(&mut devices),
        sound_range: game.sound_state.sound_range,
        tick: game.tick,
        field: state,
        screen,
        save,
        party,
        enemy_kinds,
        item_names: code::item_names(),
        keys,
        pad,
        player: Some(player),
        camera,
        area: area_view,
        collision: h.collision.clone(),
        enemies,
        events,
        canvas: [640. - 640. * widen, 0., 640. + 640. * widen, 720.],
        models: h.models.info(),
        motions: h.models.motion_info(),
        voices: sora_voices(&mut h.voices, game.voices.as_ref()),
        mouse: std::mem::take(&mut h.mouse),
        pointer: h.pointer,
        wheel: std::mem::take(&mut h.wheel),
    });
    // Every mod's tick, then their requests merged in list order.
    let mut merged = Requests::default();
    let mut hud = Vec::new();
    let mut slots = 0;
    let mut attacks: Vec<super::screen_compose::ActiveVolume> = Vec::new();
    let mut draws = Vec::new();
    let mut mesh_draws = Vec::new();
    let mut wanted = Vec::new();
    let mut wanted_motions = Vec::new();
    let mut spawns = Vec::new();
    let mut prizes = Vec::new();
    let mut party_ops = Vec::new();
    let mut model_textures = Vec::new();
    let mut release = None;
    let mut prompts_kept = std::collections::HashSet::new();
    let mut video_ops = Vec::new();
    if area_changed {
        game.mod_ui.fx.room_left();
    }
    code::with(|rt| {
        // A prompt stands in the room it was placed in: another room
        // starts with none.
        if area_changed {
            for (_, r) in rt.requests() {
                r.room_left();
            }
        }
        rt.tick(&snapshot);
        slots = rt.slots.len();
        for (slot, r) in rt.requests() {
            // Talk windows, information lines, prompts, enemy-side
            // volumes and cutscenes (host API 1.15, `mod_ui`).
            game.mod_ui.take(slot, r, running);
            prompts_kept.extend(r.prompts.iter().map(|p| (slot, p.key)));
            // Attack spheres of one key are one attack (one hit an enemy).
            for a in &r.attacks {
                let key = attack_key(slot, a.key);
                let atkp = if a.atkp == 0 { f::DEFAULT_ATKP } else { a.atkp };
                let height = if a.height > 0. { a.height } else { a.radius };
                let sphere = (Vec3::from_array(a.centre), a.radius, height);
                match attacks.iter_mut().find(|v| v.0 == key) {
                    Some(v) => v.2.push(sphere),
                    None => attacks.push((key, atkp, vec![sphere])),
                }
            }
            // (Its models cast shadows when it asked: `model_shadows`.)
            draws.extend(r.models.iter().map(|m| {
                let mut m = m.clone();
                m.shadow = r.shadows;
                (slot, m)
            }));
            video_ops.extend(r.videos.drain(..).map(|v| (slot, v)));
            wanted.extend(r.models.iter().map(|m| m.name.clone()));
            wanted.extend(r.model_loads.iter().cloned());
            wanted_motions.extend(
                r.models
                    .iter()
                    .filter_map(|m| Some((m.name.clone(), m.motion?.slot.to_string()))),
            );
            wanted_motions.extend(r.motion_loads.iter().cloned());
            for asset in std::mem::take(&mut r.model_assets) {
                h.models.add_asset(slot, asset);
            }
            for (id, bytes) in std::mem::take(&mut r.fonts) {
                outside.fonts.insert((slot, id), bytes);
            }
            model_textures.extend(
                r.model_textures
                    .iter()
                    .map(|(name, place, texture)| (slot, name.clone(), *place, *texture)),
            );
            if merged.music_hold.is_none() {
                merged.music_hold = r.music_hold;
            }
            if let Some(fade) = r.music_release {
                release = Some(fade);
            }
            mesh_draws.extend(r.mesh_draws.iter().map(|d| (slot, *d)));
            h.meshes
                .extend(std::mem::take(&mut r.meshes).into_iter().map(|m| (slot, m)));
            merged.lock |= r.lock;
            merged.block |= r.block;
            merged.hide_hud |= r.hide_hud;
            merged.hide_weapon |= r.hide_weapon;
            merged.capture_mouse |= r.capture_mouse;
            merged.capture_text |= r.capture_text;
            merged.party_manage |= r.party_manage;
            if merged.deck_party.is_none() {
                merged.deck_party = r.deck_party.clone();
            }
            party_ops.extend(std::mem::take(&mut r.party));
            if r.camera.is_some() {
                merged.camera = r.camera;
            }
            if r.pose.is_some() {
                merged.pose = r.pose.clone();
            }
            merged.position = r.position.or(merged.position);
            merged.yaw = r.yaw.or(merged.yaw);
            merged.hp = r.hp.or(merged.hp);
            merged.mp = r.mp.or(merged.mp);
            hud.push((slot, r.hud.clone()));
            for t in &r.textures {
                outside.know(slot, t);
            }
            h.textures.extend(
                std::mem::take(&mut r.textures)
                    .into_iter()
                    .map(|t| (slot, t)),
            );
            for s in &r.sounds {
                outside.know_sound(slot, s);
                // [Test] The run log's record of a mod's game sounds and
                // stops (an emote's sound heard here, and its end).
                let tick = game.tick;
                match *s {
                    f::SoundOp::Game {
                        sound,
                        voice,
                        gain,
                        pan,
                        ..
                    } => game.event(serde_json::json!({"event":"mod_sound","tick":tick,
                        "slot":slot,"sound":sound,"voice":voice,"gain":gain,"pan":pan})),
                    f::SoundOp::Stop(voice) => game.event(serde_json::json!({
                        "event":"mod_sound_stop","tick":tick,"slot":slot,"voice":voice})),
                    // The mod's music: one of the game's tracks is read
                    // on a worker thread; any other music ask ends a read
                    // under way.
                    f::SoundOp::MusicGame { track, gain, fade } => {
                        h.music_reads.retain(|r| r.0 != slot);
                        h.music_reads.push((
                            slot,
                            gain,
                            fade,
                            read_game_music(&gallery.source, track),
                        ));
                        game.event(serde_json::json!({"event":"mod_music","tick":tick,
                            "slot":slot,"game_track":track,"gain":gain,"fade":fade}));
                    }
                    f::SoundOp::Music { id, gain, fade } => {
                        h.music_reads.retain(|r| r.0 != slot);
                        game.event(serde_json::json!({"event":"mod_music","tick":tick,
                            "slot":slot,"sound":id,"gain":gain,"fade":fade}));
                    }
                    f::SoundOp::MusicStop(fade) => {
                        h.music_reads.retain(|r| r.0 != slot);
                        game.event(serde_json::json!({"event":"mod_music_stop","tick":tick,
                            "slot":slot,"fade":fade}));
                    }
                    _ => {}
                }
            }
            h.sounds
                .extend(std::mem::take(&mut r.sounds).into_iter().map(|s| (slot, s)));
            h.save_ops
                .extend(std::mem::take(&mut r.save).into_iter().map(|s| (slot, s)));
            spawns.extend(std::mem::take(&mut r.spawns).into_iter().map(|s| (slot, s)));
            prizes.extend(std::mem::take(&mut r.prizes).into_iter().map(|p| (slot, p)));
            h.enemy_ops.extend(
                std::mem::take(&mut r.enemy_ops)
                    .into_iter()
                    .map(|op| (slot, op)),
            );
            h.effects.extend(
                std::mem::take(&mut r.effects)
                    .into_iter()
                    .map(|(id, at)| (slot, id, at)),
            );
            merged.rumble.append(&mut r.rumble);
        }
        for (i, s) in rt.slots.iter().enumerate() {
            if !rt.running(i)
                && matches!(s.status, code_mods::Status::Off(_))
                && *h.went_off.entry(i).or_default() < OFF_TICKS
            {
                *h.went_off.entry(i).or_default() += 1;
                h.dropped.push(i);
                // What it had made is not given to a presentation again.
                outside.textures.retain(|(slot, _), _| *slot != i);
                outside.clips.retain(|(slot, _), _| *slot != i);
                outside.fonts.retain(|(slot, _), _| *slot != i);
            }
        }
    });
    game.mod_ui
        .end(|slot, key| prompts_kept.contains(&(slot, key)));
    super::mod_acts::end(&mut game, &deck, running);
    super::mod_progress::end(&mut game);
    game.mod_ui.room.end(running);
    // Effects, a shake and map marks; videos (host API 1.19).
    game.mod_ui.fx.end();
    game.mod_ui.camp.end(&h.dropped);
    if !h.dropped.is_empty() {
        super::mod_fx::stop(&mut game, Some(&h.dropped));
        crate::mods::video::drop_mods(Some(&h.dropped));
    }
    super::mod_fx::apply(&mut game, &gallery.source, running);
    crate::mods::video::ops(Some(&gallery.source), video_ops);
    super::mod_ui::obtained(&mut game);
    h.slots = slots;
    h.hud = hud;
    h.model_textures = model_textures;
    if h.music_hold.is_some() != merged.music_hold.is_some() {
        let tick = game.tick;
        game.event(serde_json::json!({"event":"mod_music_hold","tick":tick,
            "held":merged.music_hold.is_some(),"fade":merged.music_hold.or(release)}));
    }
    h.music_hold = merged.music_hold;
    h.music_release = release.unwrap_or(MUSIC_RELEASE);
    for name in &wanted {
        h.models.want(&gallery.source, name);
    }
    for (name, motion) in &wanted_motions {
        h.models.want_motion(&gallery.source, name, motion);
    }
    // The enemies mods bring in, made as an area's spawn points' are
    // (`area_enemies` gives each its AI once it is made).
    let live = gallery
        .actors
        .iter()
        .filter(|a| a.spawn_serial & 0xf000 == MOD_SPAWN_SERIAL)
        .filter(|a| a.battle.as_ref().is_none_or(|b| b.brain.alive()))
        .count();
    let mut room = MOD_SPAWN_LIVE.saturating_sub(live);
    for (slot, s) in spawns {
        if !running || room == 0 || gallery.actors.len() >= super::enemy_gallery::MAX_ACTORS {
            break;
        }
        let Some(entry) = h.kinds.as_ref().and_then(|(_, entries, names)| {
            names.iter().position(|n| *n == s.kind).map(|i| entries[i])
        }) else {
            continue;
        };
        h.spawned = (h.spawned + 1) & 0x0fff;
        // A practice dummy (host API 1.8) keeps its HP and harms no one.
        let rules = super::enemy_battle::SpawnRules {
            endless_hp: s.dummy,
            harmless: s.dummy,
        };
        gallery.queue_spawn_ruled(
            entry,
            Vec3::from_array(s.position),
            s.yaw,
            MOD_SPAWN_SERIAL | h.spawned,
            rules,
        );
        room -= 1;
        let tick = game.tick;
        game.event(
            serde_json::json!({"event":"mod_spawn","tick":tick,"slot":slot,
            "model":s.kind,"position":s.position,"dummy":s.dummy}),
        );
    }
    // The orbs the mods drop (`prize_drop`, host API 1.14): made as an
    // enemy's are, with the room's own draws.
    if running && let Some(rt) = game.enemy.as_mut() {
        let mut dropped = Vec::new();
        for (slot, (kind, at)) in prizes {
            if rt.orbs.len() >= MOD_PRIZES_LIVE {
                break;
            }
            let r = [
                rt.rng.range(0., 1.),
                rt.rng.range(0., 1.),
                rt.rng.range(0., 1.),
            ];
            rt.orbs.push(player::enemy_prizes::Orb::spawn(kind, at, r));
            dropped.push((slot, kind, at));
        }
        let tick = game.tick;
        for (slot, kind, at) in dropped {
            game.event(
                serde_json::json!({"event":"mod_prize","tick":tick,"slot":slot,
                "kind":kind,"position":at}),
            );
        }
    }
    h.models.draws = draws;
    h.mesh_draws = mesh_draws;
    send_rumble(&mut devices, &merged.rumble);
    if !running {
        h.enemy_ops.clear();
        h.effects.clear();
    }
    // The mods' attacks strike while the field runs (enemy_battle_hits,
    // room_enemy); a key left out this tick ends its attack.
    game.mod_attacks = if running { attacks } else { Vec::new() };
    h.camera = merged.camera;
    h.pose = merged.pose;
    h.capture = merged.capture_mouse && running;
    h.move_to = merged.position.filter(|_| running);
    h.yaw = merged.yaw.filter(|_| running);
    code::set_gate(merged.lock, merged.block);
    code::set_takes_text(merged.capture_text);
    code::set_hidden(merged.hide_hud, merged.hide_weapon);
    code::set_party_managed(merged.party_manage);
    code::set_deck_party(merged.deck_party.filter(|_| running));
    // The mods' party changes, done in order as the party can take them
    // (`party_room::apply_mod_ops`).
    if running {
        game.party_state.mod_ops.extend(party_ops);
    }
    // This tick's presses of blocked buttons do not reach Sora.
    let q = &mut game.input_queues;
    if code::blocked(block::ATTACK) {
        q.attack_queued = false;
    }
    if code::blocked(block::JUMP) {
        q.jump_queued = false;
    }
    if code::blocked(block::GUARD) {
        q.guard_queued = false;
    }
    if code::blocked(block::REACTION) {
        q.rc_queued = false;
    }
    if code::blocked(block::COMMANDS) {
        q.shortcut_queued = 0;
    }
    if let Some(hp) = merged.hp {
        let max = game.sora.vitals.target.max_hp.max(1);
        game.sora.vitals.hp = hp.min(max);
    }
    if let Some(mp) = merged.mp {
        let mp = mp.min(game.sora.player.mp.max);
        game.sora.player.mp.cur = mp;
    }
}

/// [Rewrite] The mods' changes to the game's progress (`save` group, host
/// API 1.3), after their tick, in the order asked: munny, the stock (the
/// room's and the camp's), Sora's ability slots (then his abilities are
/// rebuilt, as the camp does when it closes), the Drive gauge and story
/// flags (a flag set runs its script, as when the game sets it). Each is
/// logged. A save made later keeps them.
pub fn apply_save(
    mut hooks: ResMut<ModHooks>,
    mut game: ResMut<Game>,
    mut camp: Option<ResMut<CampRes>>,
    mut area: Option<ResMut<AreaRes>>,
) {
    if hooks.save_ops.is_empty() {
        return;
    }
    let names: Vec<String> =
        code::with(|rt| rt.slots.iter().map(|s| s.id.clone()).collect()).unwrap_or_default();
    let mut abilities = false;
    for (slot, op) in std::mem::take(&mut hooks.save_ops) {
        match op {
            f::SaveOp::Munny(n) => {
                if let Some(rt) = game.enemy.as_mut() {
                    rt.munny = n;
                }
            }
            f::SaveOp::Item(id, n) => {
                let put = |stock: &mut std::collections::BTreeMap<u16, u8>| {
                    if n == 0 {
                        stock.remove(&id);
                    } else {
                        stock.insert(id, n);
                    }
                };
                if let Some(i) = game.items.as_mut() {
                    put(&mut i.stock);
                }
                if let Some(c) = camp.as_mut() {
                    put(&mut c.stock);
                }
            }
            f::SaveOp::AbilitySlot(i, v) => {
                let i = i as usize;
                let slots = &mut game.sora_record.ability_slots;
                if slots.len() < code_mods::frame::ABILITY_SLOTS {
                    slots.resize(code_mods::frame::ABILITY_SLOTS, 0);
                }
                slots[i] = v;
                if let Some(c) = camp.as_mut() {
                    if c.ability_slots.len() <= i {
                        c.ability_slots.resize(i + 1, 0);
                    }
                    c.ability_slots[i] = v;
                }
                abilities = true;
            }
            f::SaveOp::Drive(level, max) => {
                let d = &mut game.sora.player.drive;
                d.max = max;
                d.level = level.min(max);
            }
            f::SaveOp::DriveFill(part, level) => {
                let d = &mut game.sora.player.drive;
                d.level = level.min(d.max);
                // (The bar's part reads 100 only when the gauge is full.)
                d.partial = if d.level == d.max { 100 } else { part.min(99) };
            }
            f::SaveOp::StoryFlag(flag, on) => {
                if let Some(a) = area.as_mut() {
                    let p = a.source.progress_mut();
                    if on { p.set(flag) } else { p.clear(flag) }
                }
            }
            // As the debug menu's Magic page sets a spell: its element
            // item's count, and the shortcuts follow.
            f::SaveOp::Magic(magic, level) => {
                super::debug_menu::set_spell_tier(&mut game, camp.as_deref_mut(), magic, level);
            }
            f::SaveOp::Equip(kind, at, item) => {
                abilities |= equip(&mut game, camp.as_deref_mut(), kind, at as usize, item);
            }
            // Host API 1.17's: worlds, flags, chests, pieces, the workshop,
            // EXP and levels.
            op => {
                abilities |= super::mod_progress::apply(
                    &mut game,
                    camp.as_deref_mut(),
                    area.as_deref_mut(),
                    op,
                );
            }
        }
        let tick = game.tick;
        let name = names.get(slot).cloned().unwrap_or_default();
        game.event(
            serde_json::json!({"event":"mod_save","tick":tick,"mod":name,
            "change":format!("{op:?}")}),
        );
    }
    if abilities {
        let slots = game.sora_record.ability_slots.clone();
        super::drive_room::rebuild_abilities(&mut game, Some(&slots));
    }
}

/// `equip` (host API 1.16): Sora wears `item` in a slot (kind 0 the
/// Keyblade, 1 an armor slot, 2 an accessory slot; 0: the slot emptied),
/// as the camp's Equip does it (FUN_140354ea0): the item worn goes back to
/// the stock and the new one comes out of it. A Keyblade replaces the
/// weapon in his hand. True when something changed.
fn equip(game: &mut Game, camp: Option<&mut CampRes>, kind: u8, at: usize, item: u16) -> bool {
    // (The stock may have changed since the mod asked.)
    let stock = game
        .items
        .as_ref()
        .map_or(0, |i| i.stock.get(&item).copied().unwrap_or(0));
    let e = &mut game.sora_record.equipment;
    let place = match kind {
        0 => Some(&mut e.weapon),
        1 => e.armor.get_mut(at),
        _ => e.accessories.get_mut(at),
    };
    let Some(place) = place else {
        return false;
    };
    let old = *place;
    if old == item || (item != 0 && stock == 0) {
        return false;
    }
    *place = item;
    let moved = |stock: &mut std::collections::BTreeMap<u16, u8>| {
        if old != 0 {
            let n = stock.entry(old).or_insert(0);
            *n = (*n + 1).min(99);
        }
        if item != 0
            && let Some(n) = stock.get_mut(&item)
        {
            *n = n.saturating_sub(1);
            if *n == 0 {
                stock.remove(&item);
            }
        }
    };
    if let Some(i) = game.items.as_mut() {
        moved(&mut i.stock);
    }
    if let Some(c) = camp {
        moved(&mut c.stock);
        c.equipment = game.sora_record.equipment.clone();
        if kind == 0 {
            c.source.weapon_ability = game
                .sora_record
                .ability_source
                .equipment_abilities
                .get(&item)
                .copied()
                .unwrap_or(0);
        }
    }
    if kind == 0
        && let Some(d) = game.drive.as_mut()
    {
        d.keyblades_changed(item);
    }
    true
}

/// Each frame: the mouse's motion for the next tick, and the window holding
/// the mouse while a mod asks (`mouse_capture`).
pub fn mouse(
    mut hooks: ResMut<ModHooks>,
    motion: Res<bevy::input::mouse::AccumulatedMouseMotion>,
    scroll: Res<bevy::input::mouse::AccumulatedMouseScroll>,
    window: Query<&bevy::window::Window, With<bevy::window::PrimaryWindow>>,
    mut cursor: Query<&mut bevy::window::CursorOptions, With<bevy::window::PrimaryWindow>>,
) {
    let h = &mut *hooks;
    h.mouse[0] += motion.delta.x;
    h.mouse[1] += motion.delta.y;
    h.wheel += match scroll.unit {
        bevy::input::mouse::MouseScrollUnit::Line => scroll.delta.y,
        bevy::input::mouse::MouseScrollUnit::Pixel => scroll.delta.y / 40.,
    };
    h.pointer = window
        .single()
        .ok()
        .filter(|_| !h.captured)
        .and_then(|w| Some((w.cursor_position()?, w.width(), w.height())))
        .map(|(p, w, hgt)| canvas_point(p.x, p.y, w, hgt));
    if h.capture != h.captured
        && let Ok(mut c) = cursor.single_mut()
    {
        c.grab_mode = if h.capture {
            bevy::window::CursorGrabMode::Locked
        } else {
            bevy::window::CursorGrabMode::None
        };
        c.visible = !h.capture;
        h.captured = h.capture;
    }
}

/// A window point (logical pixels) on the HUD canvas: the 16:9 picture in
/// the window's centre is 1280 x 720, and the canvas widens around x 640
/// on a wider window.
fn canvas_point(x: f32, y: f32, width: f32, height: f32) -> [f32; 2] {
    let (pw, ph) = if width * 9. >= height * 16. {
        (height * 16. / 9., height)
    } else {
        (width, width * 9. / 16.)
    };
    let (left, top) = ((width - pw) / 2., (height - ph) / 2.);
    [
        (x - left) / pw.max(1.) * 1280.,
        (y - top) / ph.max(1.) * 720.,
    ]
}

/// How long a mod that went off is `dropped`: what it asked for in its last
/// tick (a looping sound, a texture) may reach a frame after the first drop.
const OFF_TICKS: u32 = 60;

/// [Rewrite] The code mods off the field (host API 1.3): what the outside
/// ticks keep between them. Host-wide (kept across the parts); the field
/// part's `ModHooks` ticks the mods while it runs.
#[derive(Resource, Default)]
pub struct OutsideMods {
    /// For `present_outside`: this tick's HUD lists, every texture change
    /// still waiting for the field, the sounds (clips made, this tick's
    /// plays), and how many mods there are.
    hud: Vec<(usize, Vec<HudDraw>)>,
    /// Every texture the mods have made and not deleted, wherever they
    /// made it (the field's tick tells this too), by slot and id.
    textures: HashMap<(usize, u32), TextureOp>,
    sounds: Vec<(usize, SoundOp)>,
    /// Every clip the mods have made, wherever they made it.
    clips: HashMap<(usize, u32), SoundOp>,
    /// Every font the mods have loaded (`font_asset`, host API 1.14),
    /// wherever they loaded it, by slot and number: its file's bytes.
    fonts: HashMap<(usize, u32), Arc<Vec<u8>>>,
    /// Host API 1.19 (`hud_screens`): the other screens each mod asked to
    /// draw and sound on (`f::hud_screen` bits), by slot.
    screens: HashMap<usize, u32>,
    slots: usize,
    tick: u64,
    keys: u128,
    pad: u32,
    actions: u32,
    mouse: [f32; 2],
    wheel: f32,
    pointer: Option<[f32; 2]>,
}

impl OutsideMods {
    /// A mod's clip made, for the off-field presentation.
    fn know_sound(&mut self, slot: usize, op: &SoundOp) {
        if let SoundOp::Create { id, .. } = op {
            self.clips.insert((slot, *id), op.clone());
        }
    }

    /// A mod's texture change, for the off-field presentation.
    fn know(&mut self, slot: usize, op: &TextureOp) {
        match op {
            TextureOp::Put { id, .. } => {
                self.textures.insert((slot, *id), op.clone());
            }
            TextureOp::Delete(id) => {
                self.textures.remove(&(slot, *id));
            }
        }
    }
}

/// The game's item names (abilities are items) for the mods, on a worker
/// thread: the item table of `03system.bin` and the names in
/// `msg/us/sys.bar`, as the install has them (host API 1.3).
fn read_item_names(source: Arc<data::probe_source::ProbeSource>) {
    let _ = std::thread::Builder::new()
        .name("mod item names".into())
        .spawn(move || {
            let read = || -> Result<Vec<f::ItemName>, String> {
                let mut library = data::path_lookup::Library::open(&source)
                    .map_err(|x| format!("the library: {x}"))?;
                let system = library
                    .read("03system.bin")
                    .map_err(|x| format!("03system.bin: {x}"))?;
                let table = super::room_load::bar_entry(&system, b"item")
                    .map_err(|x| format!("its item table: {x}"))?;
                let items =
                    data::item_table::read(table).map_err(|x| format!("the item table: {x}"))?;
                let sys = library
                    .read("msg/us/sys.bar")
                    .map_err(|x| format!("msg/us/sys.bar: {x}"))?;
                let texts =
                    data::creations::message_texts(&sys).map_err(|x| format!("its texts: {x}"))?;
                Ok(items
                    .iter()
                    .filter_map(|i| {
                        let name = texts.get(&(i.name & 0x7fff))?.trim();
                        (!name.is_empty()).then(|| f::ItemName {
                            id: i.id,
                            kind: i.kind,
                            name: name.to_owned(),
                            icon: i.icon,
                        })
                    })
                    .collect())
            };
            let names = read().unwrap_or_else(|why| {
                eprintln!("Code mods: the item names could not be read ({why}).");
                Vec::new()
            });
            eprintln!("Code mods: {} item names read.", names.len());
            code::set_item_names(names);
        });
}

/// The screen a host part shows (`f::screen`), by its program name.
fn screen_of(view: Option<&crate::host::HostView>) -> u32 {
    let Some(view) = view else {
        return f::screen::UNKNOWN;
    };
    if view.loading {
        return f::screen::LOADING;
    }
    match view.program.as_str() {
        "launcher" => f::screen::LAUNCHER,
        "title" => f::screen::TITLE,
        "wm" => f::screen::WORLD_MAP,
        "event" => f::screen::CUTSCENE,
        "ending" => f::screen::ENDING,
        "gummi" => f::screen::GUMMI_SHIP,
        "room" | "talk" | "play" | "tt" | "eh" => f::screen::FIELD,
        _ => f::screen::UNKNOWN,
    }
}

/// Each frame off the field: the mouse for the next outside tick.
pub fn outside_mouse(
    mut st: ResMut<OutsideMods>,
    motion: Res<bevy::input::mouse::AccumulatedMouseMotion>,
    scroll: Res<bevy::input::mouse::AccumulatedMouseScroll>,
    window: Query<&bevy::window::Window, With<bevy::window::PrimaryWindow>>,
) {
    st.mouse[0] += motion.delta.x;
    st.mouse[1] += motion.delta.y;
    st.wheel += match scroll.unit {
        bevy::input::mouse::MouseScrollUnit::Line => scroll.delta.y,
        bevy::input::mouse::MouseScrollUnit::Pixel => scroll.delta.y / 40.,
    };
    st.pointer = window
        .single()
        .ok()
        .and_then(|w| Some((w.cursor_position()?, w.width(), w.height())))
        .map(|(p, w, h)| canvas_point(p.x, p.y, w, h));
}

/// [Rewrite] The code mods' tick off the field (host API 1.3): on the
/// title screen, the world map, a cutscene or the ending, the Gummi Ship,
/// the launcher and while a part loads, 60 times a second. They have the
/// screen, input, the mouse, settings, the cache, needs and logging; the
/// field's answers are empty (as during `kh2_init`). What they ask of the
/// field is left out, but for the textures, sounds and meshes they make,
/// which wait for it (`Requests::keep_for_field`).
pub fn outside_tick(
    mut st: ResMut<OutsideMods>,
    view: Option<Res<crate::host::HostView>>,
    devices: Devices,
    frame: Option<Res<Ui2dFrame>>,
) {
    let mut devices = devices;
    if code::with(|_| ()).is_none() {
        // No mods running: nothing of theirs stays drawn, and none takes
        // the keyboard.
        st.hud.clear();
        code::set_takes_text(false);
        return;
    }
    let down = read_keys(&devices, |_| false);
    let keys = f::Keys {
        down,
        pressed: down & !st.keys,
        released: st.keys & !down,
    };
    st.keys = down;
    let mut pad = read_pad(&devices);
    pad.pressed = pad.down & !st.pad;
    pad.released = st.pad & !pad.down;
    st.pad = pad.down;
    let (held, sticks) = read_actions(&devices);
    let actions = f::Actions {
        held,
        pressed: held & !st.actions,
        released: st.actions & !held,
        sticks,
    };
    st.actions = held;
    st.tick += 1;
    let widen = frame.map_or(1., |f| f.widen.max(1.));
    let (language, volumes) = code::player_settings();
    let snapshot = Arc::new(Snapshot {
        language,
        volumes,
        actions,
        clock: clock(st.tick),
        playing: code::playing(),
        videos: crate::mods::video::tick(),
        tick: st.tick,
        field: 0,
        screen: screen_of(view.as_deref()),
        keys,
        pad,
        canvas: [640. - 640. * widen, 0., 640. + 640. * widen, 720.],
        mouse: std::mem::take(&mut st.mouse),
        pointer: st.pointer,
        wheel: std::mem::take(&mut st.wheel),
        item_names: code::item_names(),
        pads: read_pads(&devices),
        measure: Some(super::mod_state::measure()),
        typed: read_typed(&mut devices),
        touches: read_touches(&devices),
        ..Default::default()
    });
    let (mut hud, mut textures, mut sounds) = (Vec::new(), Vec::new(), Vec::new());
    let mut fonts = Vec::new();
    let mut released = Vec::new();
    let mut rumble = Vec::new();
    let mut talks_lost = Vec::new();
    let mut video_ops = Vec::new();
    let mut screens = HashMap::new();
    let mut takes_text = false;
    let slots = code::with(|rt| {
        rt.tick_off_field(&snapshot);
        for (slot, r) in rt.requests() {
            takes_text |= r.capture_text;
            video_ops.extend(r.videos.drain(..).map(|v| (slot, v)));
            if r.hud_screens != 0 {
                screens.insert(slot, r.hud_screens);
            }
            // A talk window asked for as the field ended never opened.
            talks_lost.extend(r.talk.take().map(|t| (slot, t.id)));
            r.talk_close = false;
            r.infos.clear();
            rumble.append(&mut r.rumble);
            if r.title_release {
                released.push(slot);
            }
            hud.push((slot, r.hud.clone()));
            textures.extend(r.textures.iter().map(|t| (slot, t.clone())));
            sounds.extend(r.sounds.iter().map(|s| (slot, s.clone())));
            fonts.extend(
                std::mem::take(&mut r.fonts)
                    .into_iter()
                    .map(|(id, bytes)| ((slot, id), bytes)),
            );
            r.keep_for_field();
        }
        rt.slots.len()
    })
    .unwrap_or(0);
    code::set_takes_text(takes_text);
    code::title_after_tick(&released);
    send_rumble(&mut devices, &rumble);
    crate::mods::video::ops(None, video_ops);
    st.screens = screens;
    st.hud = hud;
    st.fonts.extend(fonts);
    for (slot, t) in &textures {
        st.know(*slot, t);
    }
    for (slot, s) in &sounds {
        st.know_sound(*slot, s);
    }
    // Plays wait for the next frame's presentation; a tick that comes
    // before it adds to them.
    st.sounds.extend(sounds);
    if st.sounds.len() > 4096 {
        st.sounds.clear();
    }
    st.slots = slots;
    for (slot, id) in talks_lost {
        code::tell(slot, f::event::TALK_CLOSED, id as i32, -2, 0);
    }
}

/// The outside tick runs while no field part does.
pub fn off_field(hooks: Option<Res<ModHooks>>) -> bool {
    hooks.is_none()
}

/// After Sora's move: a mod's position and facing for him.
pub fn after_move(mut hooks: ResMut<ModHooks>, mut game: ResMut<Game>) {
    if let Some(p) = hooks.move_to.take() {
        game.sora.player.position = p;
    }
    if let Some(y) = hooks.yaw.take() {
        game.sora.player.yaw = y;
    }
}

/// A mod's camera in place of the game's, every frame it holds one.
pub fn camera(
    hooks: Res<ModHooks>,
    mut camera: Query<(&mut Transform, &mut Projection), CameraOnly>,
) {
    let Some(over) = hooks.camera else { return };
    let Ok((mut t, mut proj)) = camera.single_mut() else {
        return;
    };
    let fov = match over {
        CameraOverride::Look { eye, target, fov } => {
            let (eye, target) = (Vec3::from_array(eye), Vec3::from_array(target));
            if eye.distance_squared(target) > 1e-6 {
                *t = Transform::from_translation(eye).looking_at(target, Vec3::Y);
            }
            fov
        }
        CameraOverride::Matrix { matrix, fov } => {
            *t = Transform::from_matrix(Mat4::from_cols_array(&matrix));
            fov
        }
    };
    if let Projection::Perspective(p) = proj.as_mut() {
        p.fov = fov;
    }
}

/// Frames a mod's pose blends in and out over (host API 1.10).
/// [rewrite design: the original has no mods]
pub const POSE_BLEND: f32 = 8.;

/// What [`pose`] keeps between frames: the pose drawn last, and the one a
/// switch into or out of a mod's pose blends from.
#[derive(Default)]
pub struct PoseBlend {
    posed: bool,
    from: Vec<Mat4>,
    frames: f32,
    last: Vec<Mat4>,
}

/// `to` that far (0..1) from `from`, column by column.
pub fn blend_bones(from: &[Mat4], to: &mut [Mat4], weight: f32) {
    for (t, f) in to.iter_mut().zip(from) {
        *t = Mat4::from_cols(
            f.x_axis.lerp(t.x_axis, weight),
            f.y_axis.lerp(t.y_axis, weight),
            f.z_axis.lerp(t.z_axis, weight),
            f.w_axis.lerp(t.w_axis, weight),
        );
    }
}

/// A mod's pose for Sora, over the game's (GPU-skinned bodies), blended
/// in and out over [`POSE_BLEND`] frames (host API 1.10). The pose drawn
/// is also the one the body his seat wears follows (`party_bodies`).
pub fn pose(
    hooks: Res<ModHooks>,
    mut game: ResMut<Game>,
    mut blend: Local<PoseBlend>,
    mut skins: Query<&mut visual::skin::SkinPose, With<SoraRoot>>,
) {
    let Ok(mut skin) = skins.single_mut() else {
        return;
    };
    let posed = hooks
        .pose
        .as_ref()
        .filter(|p| p.len() == skin.matrices.len());
    if posed.is_some() != blend.posed {
        blend.posed = posed.is_some();
        blend.from = std::mem::take(&mut blend.last);
        blend.frames = 0.;
    }
    let blending = blend.frames < POSE_BLEND && blend.from.len() == skin.matrices.len();
    if posed.is_none() && !blending {
        blend.last.clone_from(&skin.matrices);
        return;
    }
    let mut shown: Vec<Mat4> = match posed {
        Some(p) => p.iter().map(Mat4::from_cols_array).collect(),
        None => skin.matrices.clone(),
    };
    if blending {
        blend.frames += 1.;
        blend_bones(&blend.from, &mut shown, blend.frames / POSE_BLEND);
    }
    skin.matrices.clone_from(&shown);
    skin.revision = skin.revision.wrapping_add(1);
    game.pose_display.display_bones.clone_from(&shown);
    blend.last = shown;
}

/// A game model a code mod shows (its children are the model's parts).
#[derive(Component)]
pub struct ModModel;

/// The models the mods showed this tick, where they asked; the rest hidden.
/// Each is made the first frame it is shown after its read ends, under the
/// field's root (the place Sora's position is in).
#[allow(clippy::too_many_arguments)]
pub fn models(
    mut hooks: ResMut<ModHooks>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut images: ResMut<Assets<Image>>,
    root: Option<Res<SceneRoot>>,
    mut holders: Query<(&mut Transform, &mut Visibility), With<ModModel>>,
    mut skins: Query<&mut visual::skin::SkinPose, With<ModModel>>,
    lit: Query<(), (With<ModModel>, With<visual::actor_light::LitActor>)>,
    shadowed: Query<(), (With<ModModel>, With<visual::actor_shadow::ShadowCaster>)>,
    part_meshes: Query<&Mesh3d>,
) {
    // Mods turned off: their own models go.
    for slot in hooks.dropped.clone() {
        hooks.models.drop_assets(slot);
    }
    let m = &mut hooks.models;
    for name in std::mem::take(&mut m.gone) {
        m.holders.retain(|key, e| {
            if key.1 == name {
                commands.entity(*e).despawn();
            }
            key.1 != name
        });
    }
    if m.draws.is_empty() && m.holders.is_empty() {
        return;
    }
    // Holders gone with a room's reload are made again.
    m.holders.retain(|_, e| holders.contains(*e));
    m.posed.retain(|e, _| holders.contains(*e));
    let mut used = std::collections::HashSet::new();
    let mut nth: HashMap<(usize, &str, bool), usize> = HashMap::new();
    for (slot, draw) in &m.draws {
        let name = &draw.name;
        // A mod's own glTF model (`model_asset`, host API 1.14): drawn as
        // made content's models are, in its own colours, one glTF unit
        // 100 of the game's.
        if let Some(cell) = m.gltf.get(name) {
            let Some(Some(read)) = cell.get() else {
                continue;
            };
            // One of its own animations (`model_asset_clip`, host API
            // 1.19): a copy whose vertices are written as the clip plays.
            let pose = draw.clip.and_then(|c| read.posed(c));
            let n = nth
                .entry((*slot, name.as_str(), pose.is_some()))
                .or_default();
            let id = (*slot, name.clone(), *n, pose.is_some());
            *n += 1;
            let transform = Transform::from_matrix(Mat4::from_cols_array(&draw.matrix));
            let entity = match m.holders.get(&id) {
                Some(&e) => {
                    if let Ok((mut t, mut v)) = holders.get_mut(e) {
                        *t = transform;
                        v.set_if_neq(Visibility::Visible);
                    }
                    if let (Some((sign, posed)), Some((parts, shown))) = (pose, m.posed.get_mut(&e))
                        && *shown != sign
                    {
                        let mut written = true;
                        for (part, verts) in parts.iter().zip(posed) {
                            match part_meshes
                                .get(*part)
                                .ok()
                                .and_then(|p| meshes.get_mut(&p.0))
                            {
                                Some(mut mesh) => {
                                    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, verts);
                                }
                                // (Made this frame: written from the next.)
                                None => written = false,
                            }
                        }
                        if written {
                            *shown = sign;
                        }
                    }
                    e
                }
                None => {
                    let Some(root) = root.as_ref() else { continue };
                    let holder = commands
                        .spawn((ModModel, ChildOf(root.0), transform, Visibility::Visible))
                        .id();
                    if let Some((sign, posed)) = pose {
                        let parts = crate::imported_model::spawn_posable(
                            &mut commands,
                            &read.model,
                            &posed,
                            holder,
                            None,
                            &mut meshes,
                            &mut materials,
                            &mut images,
                        );
                        m.posed.insert(holder, (parts, sign));
                        m.holders.insert(id, holder);
                        used.insert(holder);
                        continue;
                    }
                    crate::imported_model::spawn(
                        &mut commands,
                        &read.model,
                        &crate::imported_model::Placement {
                            scale: asset_models::GLTF_SCALE,
                            rotate: [0.; 3],
                            offset: [0.; 3],
                        },
                        holder,
                        None,
                        &mut meshes,
                        &mut materials,
                        &mut images,
                    );
                    m.holders.insert(id, holder);
                    holder
                }
            };
            used.insert(entity);
            continue;
        }
        let Some(Some(read)) = m.reads.get(name).and_then(|c| c.get()) else {
            continue;
        };
        // A played motion is skinned on the GPU; without GPU skinning (or
        // for a model whose vertices follow several bones) it stands in
        // its bind pose.
        let rigid = read.rigid.as_ref().filter(|_| visual::skin::enabled());
        let skinned = (draw.motion.is_some() || draw.bones.is_some()) && rigid.is_some();
        let n = nth.entry((*slot, name.as_str(), skinned)).or_default();
        let id = (*slot, name.clone(), *n, skinned);
        *n += 1;
        let transform = Transform::from_matrix(Mat4::from_cols_array(&draw.matrix));
        let entity = match m.holders.get(&id) {
            Some(&e) => {
                if let Ok((mut t, mut v)) = holders.get_mut(e) {
                    *t = transform;
                    v.set_if_neq(Visibility::Visible);
                }
                e
            }
            None => {
                let Some(root) = root.as_ref() else { continue };
                let holder = commands
                    .spawn((ModModel, ChildOf(root.0), transform, Visibility::Visible))
                    .id();
                match rigid.filter(|_| skinned) {
                    Some(rigid) => {
                        commands
                            .entity(holder)
                            .insert(visual::skin::SkinPose::new(read.bind.clone()));
                        spawn_skinned_unshadowed(
                            &mut commands,
                            &read.posed.model,
                            rigid,
                            holder,
                            &mut meshes,
                            &mut materials,
                            &mut images,
                        );
                    }
                    None => {
                        spawn_model(
                            &mut commands,
                            &read.posed.model,
                            &read.posed.pose,
                            holder,
                            &mut meshes,
                            &mut materials,
                            &mut images,
                        );
                    }
                }
                m.holders.insert(id, holder);
                holder
            }
        };
        // Its shadow on the ground (`model_shadows`, host API 1.19): the
        // model's own shadow model, as the game's characters cast theirs.
        match (draw.shadow, shadowed.contains(entity)) {
            (true, false) => {
                let shadow = read.posed.model.skinning.shadow.as_ref();
                if m.shadow_said.insert(draw.name.clone()) {
                    eprintln!(
                        "Code mods: model {} {}.",
                        draw.name,
                        if shadow.is_some() {
                            "casts its shadow"
                        } else {
                            "has no shadow model: it casts none"
                        }
                    );
                }
                if let Some(shadow) = shadow {
                    let mut caster = visual::actor_shadow::ShadowCaster::new(shadow.clone());
                    // (A skinned copy's bones come from its pose.)
                    if !skinned {
                        caster.matrices.clone_from(&read.bind);
                    }
                    commands.entity(entity).insert(caster);
                }
            }
            (false, true) => {
                commands
                    .entity(entity)
                    .remove::<visual::actor_shadow::ShadowCaster>();
            }
            _ => {}
        }
        // Lit by the area's light (`model_play` flag 2), as the game's
        // characters are; the others keep their own colours.
        if draw.lit && !lit.contains(entity) {
            commands
                .entity(entity)
                .insert(visual::actor_light::LitActor::default());
        }
        // The mod's own pose (`model_pose`, host API 1.6), when it has the
        // model's bones.
        if let Some(bones) = draw.bones.as_ref().filter(|_| skinned)
            && let Ok(mut skin) = skins.get_mut(entity)
            && skin.matrices.len() == bones.len()
        {
            for (m, b) in skin.matrices.iter_mut().zip(bones.iter()) {
                *m = Mat4::from_cols_array(b);
            }
            skin.revision = skin.revision.wrapping_add(1);
        }
        // This tick's frame of its motion (the bind pose until it is read).
        if let Some(motion) = draw.motion.filter(|_| skinned)
            && let Ok(mut skin) = skins.get_mut(entity)
        {
            let played = m
                .motions
                .get(&(name.clone(), motion.slot.to_string()))
                .and_then(|c| c.get())
                .and_then(|r| r.clone());
            let posed: Vec<Mat4>;
            let frame = match played
                .as_ref()
                .and_then(|p| p.at(motion.time, motion.looped))
            {
                Some(bones) => {
                    posed = bones.iter().map(Mat4::from_cols_array).collect();
                    &posed
                }
                None => &read.bind,
            };
            if skin.matrices.len() == frame.len() && skin.matrices != *frame {
                skin.matrices.clone_from(frame);
                skin.revision = skin.revision.wrapping_add(1);
            }
        }
        used.insert(entity);
    }
    for &e in m.holders.values() {
        if !used.contains(&e)
            && let Ok((_, mut v)) = holders.get_mut(e)
        {
            v.set_if_neq(Visibility::Hidden);
        }
    }
}

/// A code mod's own mesh in the field (`mesh_show`).
#[derive(Component)]
pub struct ModMesh;

/// A mod's mesh as the game holds it: the mesh and its material in the
/// room (fogged as the room's models) and in front of it (unfogged, with a
/// depth bias: a first-person weapon).
struct MadeMesh {
    mesh: Handle<Mesh>,
    room: Handle<FogMaterial>,
    front: Handle<FogMaterial>,
}

/// What the mods' meshes keep between frames.
#[derive(Default)]
pub struct MeshState {
    made: HashMap<(usize, u32), MadeMesh>,
    /// The drawn meshes: by slot, mesh and which draw of that mesh.
    holders: HashMap<(usize, u32, usize), Entity>,
    /// Lit draws (`mesh_show` flag 2): each its own material (the area's
    /// light where it stands), whether that is the front one, and the
    /// eased light colour.
    lit: HashMap<(usize, u32, usize), LitDraw>,
}

/// A lit mesh draw's own material, whether it is the front one, and its
/// eased light colour.
type LitDraw = (Handle<FogMaterial>, bool, Option<[u8; 4]>);

/// How far a mesh drawn "in front" is pulled toward the camera in depth
/// units (StandardMaterial's depth bias): enough that a weapon held at
/// arm's length is never behind a wall Sora stands against.
const FRONT_DEPTH_BIAS: f32 = 4.0e6;

/// The mods' own meshes: made when asked, drawn where this tick's
/// `mesh_show` calls put them, the rest hidden.
#[allow(clippy::too_many_arguments)]
pub fn mod_meshes(
    mut hooks: ResMut<ModHooks>,
    mut state: Local<MeshState>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut images: ResMut<Assets<Image>>,
    root: Option<Res<SceneRoot>>,
    area_light: Option<Res<visual::actor_light::AreaLight>>,
    globals: Query<&GlobalTransform>,
    mut holders: Query<
        (
            &mut Transform,
            &mut Visibility,
            &mut MeshMaterial3d<FogMaterial>,
        ),
        With<ModMesh>,
    >,
) {
    let st = &mut *state;
    let h = &mut *hooks;
    if h.meshes.is_empty() && h.mesh_draws.is_empty() && st.made.is_empty() {
        return;
    }
    let mut gone: Vec<(usize, u32)> = Vec::new();
    // Mods turned off: their meshes go (`present` takes the list later).
    for &slot in &h.dropped {
        gone.extend(st.made.keys().filter(|(s, _)| *s == slot).copied());
    }
    for (slot, op) in std::mem::take(&mut h.meshes) {
        match op {
            MeshOp::Put {
                id,
                vertices,
                indices,
                width,
                height,
                rgba: picture,
            } => {
                let colours: Vec<[f32; 4]> = vertices.iter().map(|v| rgba(v.rgba)).collect();
                // Kept on the CPU too: `mesh_update` writes its vertices.
                let mesh = Mesh::new(
                    PrimitiveTopology::TriangleList,
                    RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
                )
                .with_inserted_attribute(
                    Mesh::ATTRIBUTE_POSITION,
                    vertices.iter().map(|v| v.position).collect::<Vec<_>>(),
                )
                .with_inserted_attribute(
                    Mesh::ATTRIBUTE_NORMAL,
                    vertices.iter().map(|v| v.normal).collect::<Vec<_>>(),
                )
                .with_inserted_attribute(
                    Mesh::ATTRIBUTE_UV_0,
                    vertices.iter().map(|v| v.uv).collect::<Vec<_>>(),
                )
                .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
                .with_inserted_indices(Indices::U32(indices.to_vec()));
                // The picture in gamma space, as the game's own textures.
                let texture = (width > 0).then(|| {
                    images.add(Image::new(
                        Extent3d {
                            width,
                            height,
                            depth_or_array_layers: 1,
                        },
                        TextureDimension::D2,
                        picture.to_vec(),
                        TextureFormat::Rgba8UnormSrgb,
                        RenderAssetUsages::RENDER_WORLD,
                    ))
                });
                let base = |depth_bias: f32| StandardMaterial {
                    base_color: Color::WHITE,
                    base_color_texture: texture.clone(),
                    unlit: true,
                    cull_mode: None,
                    alpha_mode: AlphaMode::Mask(0.5),
                    depth_bias,
                    ..default()
                };
                st.made.insert(
                    (slot, id),
                    MadeMesh {
                        mesh: meshes.add(mesh),
                        room: materials.add_fogged(base(0.)),
                        front: materials.add_plain(base(FRONT_DEPTH_BIAS)),
                    },
                );
            }
            MeshOp::Update { id, vertices } => {
                let Some(mut mesh) = st
                    .made
                    .get(&(slot, id))
                    .and_then(|m| meshes.get_mut(&m.mesh))
                else {
                    continue;
                };
                mesh.insert_attribute(
                    Mesh::ATTRIBUTE_POSITION,
                    vertices.iter().map(|v| v.position).collect::<Vec<_>>(),
                );
                mesh.insert_attribute(
                    Mesh::ATTRIBUTE_NORMAL,
                    vertices.iter().map(|v| v.normal).collect::<Vec<_>>(),
                );
                mesh.insert_attribute(
                    Mesh::ATTRIBUTE_UV_0,
                    vertices.iter().map(|v| v.uv).collect::<Vec<_>>(),
                );
                mesh.insert_attribute(
                    Mesh::ATTRIBUTE_COLOR,
                    vertices
                        .iter()
                        .map(|v| rgba(v.rgba))
                        .collect::<Vec<[f32; 4]>>(),
                );
            }
            MeshOp::Delete(id) => gone.push((slot, id)),
        }
    }
    for key in gone {
        if let Some(m) = st.made.remove(&key) {
            meshes.remove(&m.mesh);
            materials.remove(&m.room);
            materials.remove(&m.front);
        }
        st.lit.retain(|(s, id, _), (handle, ..)| {
            let keep = (*s, *id) != key;
            if !keep {
                materials.remove(&*handle);
            }
            keep
        });
        st.holders.retain(|(s, id, _), e| {
            let keep = (*s, *id) != key;
            if !keep {
                commands.entity(*e).try_despawn();
            }
            keep
        });
    }
    // Holders gone with a room's reload are made again.
    st.holders.retain(|_, e| holders.contains(*e));
    let mut used = std::collections::HashSet::new();
    let mut nth: HashMap<(usize, u32), usize> = HashMap::new();
    for (slot, draw) in &h.mesh_draws {
        let Some(made) = st.made.get(&(*slot, draw.id)) else {
            continue;
        };
        let n = nth.entry((*slot, draw.id)).or_default();
        let key = (*slot, draw.id, *n);
        *n += 1;
        let transform = Transform::from_matrix(Mat4::from_cols_array(&draw.matrix));
        let mut material = if draw.front { &made.front } else { &made.room };
        // A lit draw: its own copy of the material, tinted with the area's
        // light under it (`actor_light`, as the game's characters).
        if draw.lit {
            let entry = st.lit.get(&key).filter(|e| e.1 == draw.front).cloned();
            let (handle, _, colour) = match entry {
                Some(e) => e,
                None => {
                    let copy = materials.get(material).cloned();
                    let handle = copy.map_or_else(|| material.clone(), |m| materials.add(m));
                    (handle, draw.front, None)
                }
            };
            let mut colour = colour;
            if let (Some(area), Some(root)) = (area_light.as_ref(), root.as_ref())
                && let Ok(g) = globals.get(root.0)
            {
                let at = g.transform_point(transform.translation);
                let target = area.colour(area.index_at([at.x, -at.y, -at.z]));
                let c = colour.map_or(target, |c| visual::actor_light::ease(c, target));
                colour = Some(c);
                let tint = Vec4::new(
                    c[0] as f32 / 128.,
                    c[1] as f32 / 128.,
                    c[2] as f32 / 128.,
                    1.,
                );
                if materials
                    .get(&handle)
                    .is_some_and(|m| m.extension.tint != tint)
                    && let Some(mut m) = materials.get_mut(&handle)
                {
                    m.extension.tint = tint;
                }
            }
            st.lit.insert(key, (handle, draw.front, colour));
            material = &st.lit[&key].0;
        }
        let entity = match st.holders.get(&key) {
            Some(&e) => {
                if let Ok((mut t, mut v, mut m)) = holders.get_mut(e) {
                    *t = transform;
                    v.set_if_neq(Visibility::Visible);
                    if m.0 != *material {
                        m.0 = material.clone();
                    }
                }
                e
            }
            None => {
                let Some(root) = root.as_ref() else { continue };
                let e = commands
                    .spawn((
                        ModMesh,
                        ChildOf(root.0),
                        Mesh3d(made.mesh.clone()),
                        MeshMaterial3d(material.clone()),
                        transform,
                        Visibility::Visible,
                    ))
                    .id();
                st.holders.insert(key, e);
                e
            }
        };
        used.insert(entity);
    }
    for &e in st.holders.values() {
        if !used.contains(&e)
            && let Ok((_, mut v, _)) = holders.get_mut(e)
        {
            v.set_if_neq(Visibility::Hidden);
        }
    }
}

#[derive(Component)]
pub struct ModHudMesh;

/// What the HUD presentation keeps: the mods' textures, their meshes and
/// the text painter; the mods' sounds.
#[derive(Default)]
pub struct HudState {
    white: Option<Handle<Image>>,
    textures: HashMap<(usize, u32), Handle<Image>>,
    materials: HashMap<(AssetId<Image>, u8), Handle<LayoutMaterial>>,
    meshes: Vec<(Entity, Handle<Mesh>)>,
    paint: Option<Paint>,
    paint_failed: bool,
    clips: HashMap<(usize, u32), audio::Clip>,
    stream_set: bool,
    panel: crate::mods::preload_panel::PanelState,
    /// The mods' own fonts as the painter has them (`font_asset`, host API
    /// 1.14), by slot and number: the place of the bytes each was read
    /// from and its face in the painter; and how many faces were given.
    fonts: HashMap<(usize, u32), (usize, u16)>,
    font_faces: u16,
    /// Host API 1.19: the mods' voices asked to play and not yet seen
    /// ended (slot, the voice's low 12 bits); the mods' videos on their
    /// textures (size and the picture's number shown); and whether the
    /// mixer has the mods' streamed music.
    voices: Vec<(usize, u16)>,
    videos: HashMap<(usize, u32), ([u32; 2], u64)>,
}

/// One of a mod's own fonts: its slot and number, and its file's bytes.
type ModFont = ((usize, u32), Arc<Vec<u8>>);

/// The mods' fonts this presentation has not got (or has from other
/// bytes: a mod started again in the slot).
fn new_fonts(all: &HashMap<(usize, u32), Arc<Vec<u8>>>, st: &HudState) -> Vec<ModFont> {
    all.iter()
        .filter(|(key, bytes)| {
            st.fonts
                .get(*key)
                .is_none_or(|(at, _)| *at != Arc::as_ptr(*bytes) as usize)
        })
        .map(|(key, bytes)| (*key, bytes.clone()))
        .collect()
}

fn rgba(c: u32) -> [f32; 4] {
    let b = |s: u32| ((c >> s) & 0xff) as f32 / 255.;
    [b(24), b(16), b(8), b(0)]
}

fn image(width: u32, height: u32, rgba: Vec<u8>) -> Image {
    Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        rgba,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// What one presentation of the mods draws and plays: their HUD lists,
/// their texture and sound changes, the mods turned off, whether the HUD is
/// hidden (a menu over the field), how many mods there are, and whether the
/// preload panel is drawn here (the field; the title draws its own).
struct Presented<'a> {
    hud: &'a [(usize, Vec<HudDraw>)],
    textures: Vec<(usize, TextureOp)>,
    sounds: Vec<(usize, SoundOp)>,
    dropped: Vec<usize>,
    hidden: bool,
    slots: usize,
    panel: bool,
    /// Host API 1.14: the mods' fonts to give the painter; the game's
    /// tracks read for the mods' music (slot, clip, gain, fade); and
    /// whether every mod's sound is to end (the mods stopped).
    fonts: Vec<ModFont>,
    game_music: Vec<(usize, audio::Clip, f32, u16)>,
    silence: bool,
    /// The game's font and icons (None off the field).
    game: Option<GameSheets>,
}

/// The 2D layer and the asset stores a presentation draws with.
#[derive(SystemParam)]
pub struct HudDraws<'w, 's> {
    commands: Commands<'w, 's>,
    images: ResMut<'w, Assets<Image>>,
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<LayoutMaterial>>,
    frame: ResMut<'w, Ui2dFrame>,
    shown: Query<'w, 's, &'static mut Visibility, With<ModHudMesh>>,
    time: Res<'w, Time>,
}

/// The player's language and volumes, for the mods' next tick
/// (`language`, `volume_get`).
fn tell_settings(s: &visual::settings::Settings) {
    code::set_player_settings(
        &s.language,
        [
            s.master_volume,
            s.music_volume,
            s.effects_volume,
            s.voice_volume,
        ],
    );
}

/// The mods' HUD (their triangles on the 2D layer, under its menus; their
/// text over those) and their sounds, in the field.
pub fn present(
    mut hooks: ResMut<ModHooks>,
    mut state: Local<HudState>,
    draws: HudDraws,
    mut audio: Option<ResMut<Audio>>,
    outside: Option<Res<OutsideMods>>,
    camp: Option<Res<CampRes>>,
    settings: Option<Res<super::settings_room::SettingsRes>>,
) {
    let h = &mut *hooks;
    if let Some(s) = settings.as_deref() {
        tell_settings(&s.current);
    }
    let game = camp.as_deref().and_then(|c| {
        let sheet = |i: usize| {
            let s = draws.frame.sheets.get(i)?;
            Some((s.image.clone(), s.size, s.texel_scale))
        };
        Some(GameSheets {
            font: sheet(c.font_sheet)?,
            icons: sheet(c.icon_sheet)?,
            widths: h.game_font.as_ref()?.1.clone(),
        })
    });
    // Every texture the mods hold that this presentation has not got: one
    // made off the field, at the mod's start or on a long tick reaches only
    // the store of all of them (`OutsideMods::know`), and a mod's menu drew
    // nothing in the field with it. (T1383)
    let mut textures = std::mem::take(&mut h.textures);
    if let Some(o) = outside.as_deref() {
        for (&(slot, id), op) in &o.textures {
            let coming = textures
                .iter()
                .any(|(s, t)| *s == slot && matches!(t, TextureOp::Put { id: i, .. } if *i == id));
            if !coming && !state.textures.contains_key(&(slot, id)) {
                textures.push((slot, op.clone()));
            }
        }
    }
    // The game's own sounds (`sound_game`) resolve through the field's
    // banks first, as its sound requests do.
    let mut game_sounds = Vec::new();
    if let Some(a) = audio.as_mut() {
        for (slot, op) in &h.sounds {
            if let SoundOp::Game { sound, voice, .. } = op
                && let Ok(Some(r)) = a.banks.request(*sound)
            {
                game_sounds.push(((*slot, *voice), r));
            }
        }
    }
    let mixer = audio
        .as_ref()
        .and_then(|a| a.output.as_ref())
        .map(|o| o.mixer.clone());
    // The game's tracks read for the mods' music, as each read ends (at
    // the game's own level for the track times the gain asked).
    let mut game_music = Vec::new();
    h.music_reads.retain(|(slot, gain, fade, read)| {
        let Some(read) = read.get() else {
            return true;
        };
        if let Some(music) = read {
            let level = super::room_music::BGM_LEVEL * music.volume * gain;
            game_music.push((*slot, music.clip.clone(), level, *fade));
        }
        false
    });
    let changed = !textures.is_empty() || !h.dropped.is_empty();
    let input = Presented {
        hud: &h.hud,
        textures,
        sounds: std::mem::take(&mut h.sounds),
        dropped: std::mem::take(&mut h.dropped),
        hidden: h.menu,
        slots: h.slots,
        panel: true,
        fonts: outside
            .as_deref()
            .map(|o| new_fonts(&o.fonts, &state))
            .unwrap_or_default(),
        game_music,
        silence: std::mem::take(&mut h.silence),
        game,
    };
    present_mods(input, &mut state, draws, mixer, game_sounds);
    // The mods' textures for the models they are put on (`model_texture`).
    if changed || h.texture_handles.len() != state.textures.len() {
        h.texture_handles = state.textures.clone();
    }
}

/// [Rewrite] The mods' HUD and sound off the field (host API 1.3): on the
/// title screen and the world map, over the screen's own drawing, through
/// the same presentation as the field's; hidden while the Game Settings
/// overlay or a load is up. Their sound plays on an output of its own at
/// the settings' effects volume (the game's own sounds by name are the
/// field's). Other screens draw nothing of the mods.
pub fn present_outside(
    mut st: ResMut<OutsideMods>,
    hooks: Option<Res<ModHooks>>,
    mut state: Local<OutsidePresent>,
    draws: HudDraws,
    view: Option<Res<crate::host::HostView>>,
    overlay: Option<Res<crate::game_settings::GameSettings>>,
    settings: Option<Res<super::settings_room::SettingsRes>>,
) {
    let out = &mut *state;
    // The field presents its own; this output's stream must not take the
    // mods' sound from the field's.
    if hooks.is_some() {
        out.output = None;
        out.hud.stream_set = false;
        st.hud.clear();
        st.sounds.clear();
        return;
    }
    if let Some(s) = settings.as_deref() {
        tell_settings(&s.current);
    }
    let screen = screen_of(view.as_deref());
    // A cutscene, the ending and the Gummi Ship draw and sound the mods
    // that asked for them (`hud_screens`, host API 1.19).
    let asked = match screen {
        f::screen::CUTSCENE => f::hud_screen::CUTSCENE,
        f::screen::ENDING => f::hud_screen::ENDING,
        f::screen::GUMMI_SHIP => f::hud_screen::GUMMI_SHIP,
        _ => 0,
    };
    let screens = st.screens.clone();
    let draws_here = matches!(screen, f::screen::TITLE | f::screen::WORLD_MAP)
        || screens.values().any(|m| m & asked != 0);
    let allowed =
        move |slot: usize| asked == 0 || screens.get(&slot).is_some_and(|m| m & asked != 0);
    let hidden = !draws_here || overlay.as_ref().is_some_and(|g| g.up());
    // What the outside tick left: draws, every texture the mods hold
    // (uploaded here when new or changed, by the pixels' place; dropped
    // when deleted), the clips made and this tick's sounds.
    let mut textures: Vec<(usize, TextureOp)> = Vec::new();
    for (&(slot, id), op) in &st.textures {
        if let TextureOp::Put { rgba, .. } = op {
            let at = Arc::as_ptr(rgba) as usize;
            if out.uploaded.insert((slot, id), at) != Some(at) {
                textures.push((slot, op.clone()));
            }
        }
    }
    out.uploaded.retain(|&(slot, id), _| {
        let keep = st.textures.contains_key(&(slot, id));
        if !keep {
            textures.push((slot, TextureOp::Delete(id)));
        }
        keep
    });
    // Clips: each made once on this output; this tick's plays and stops.
    let mut sounds: Vec<(usize, SoundOp)> = st
        .clips
        .iter()
        .filter(|(k, _)| out.clips.insert(**k))
        .map(|(&(slot, _), op)| (slot, op.clone()))
        .collect();
    let waiting = std::mem::take(&mut st.sounds);
    sounds.extend(
        waiting
            .into_iter()
            .filter(|(slot, s)| !matches!(s, SoundOp::Create { .. }) && allowed(*slot)),
    );
    if draws_here && out.output.is_none() && !out.failed && st.slots > 0 {
        match audio::Output::open() {
            Ok(o) => out.output = Some(o),
            Err(e) => {
                eprintln!("Code mods' sound off the field: no output ({e}).");
                out.failed = true;
            }
        }
    }
    let mixer = out
        .output
        .as_ref()
        .filter(|_| draws_here)
        .map(|o| o.mixer.clone());
    if let (Some(m), Some(s)) = (mixer.as_ref(), settings.as_ref())
        && let Ok(mut m) = m.lock()
    {
        let s = &s.current;
        m.set_gains(s.music_gain(), s.effects_gain(), s.voices_gain(), &[]);
    }
    // The last tick's draws stay until the next tick's replace them: the
    // ticks are fixed at 60 a second and frames come at their own rate, so
    // a frame with no tick before it drew nothing and the mods' menus
    // flickered on the title. (T1385)
    let hud: Vec<(usize, Vec<HudDraw>)> = st
        .hud
        .iter()
        .filter(|(slot, _)| allowed(*slot))
        .cloned()
        .collect();
    let input = Presented {
        hud: &hud,
        textures,
        sounds,
        dropped: Vec::new(),
        hidden,
        slots: st.slots,
        panel: false,
        fonts: new_fonts(&st.fonts, &out.hud),
        game_music: Vec::new(),
        silence: std::mem::replace(&mut out.restarts, code::restarts()) != code::restarts(),
        game: None,
    };
    present_mods(input, &mut out.hud, draws, mixer, Vec::new());
}

/// What the off-field presentation keeps: its own HUD state, the
/// textures it has uploaded (by the pixels' place, as the outside tick
/// hands every pending one each tick), and its sound output.
#[derive(Default)]
pub struct OutsidePresent {
    hud: HudState,
    uploaded: HashMap<(usize, u32), usize>,
    /// The clips made on this presentation's mixer list.
    clips: std::collections::HashSet<(usize, u32)>,
    output: Option<audio::Output>,
    failed: bool,
    /// `code::restarts` as last seen.
    restarts: u32,
}

/// A mod's music (`music_play`, host API 1.14): `clip` in place of what
/// the mod played before, on the music bus (the Music volume is its
/// volume), faded in over `fade` ticks.
fn play_music(m: &mut audio::Mixer, slot: usize, mut clip: audio::Clip, gain: f32, fade: u16) {
    let key = MUSIC_VOICE | (slot as u32 & 0xf);
    clip.bus = audio::MUSIC_BUS;
    m.stop(key);
    if fade == 0 {
        m.play(clip, key, gain, 1.);
    } else {
        m.play(clip, key, 0., 1.);
        m.fade(key, gain, f32::from(fade) / 60., audio::FadeEnd::Hold);
    }
}

/// One presentation of the mods' HUD and sound (`present`,
/// `present_outside`).
fn present_mods(
    input: Presented<'_>,
    st: &mut HudState,
    draws: HudDraws,
    mixer: Option<Arc<std::sync::Mutex<audio::Mixer>>>,
    mut game_sounds: Vec<((usize, u32), visual::sound::Request)>,
) {
    let HudDraws {
        mut commands,
        mut images,
        mut meshes,
        mut materials,
        mut frame,
        mut shown,
        time,
    } = draws;
    // HUD meshes gone with a screen's change (the host despawns a part's
    // entities) are made again from the first one missing.
    if let Some(first) = st.meshes.iter().position(|(e, _)| !shown.contains(*e)) {
        for (_, handle) in st.meshes.drain(first..) {
            meshes.remove(&handle);
        }
    }
    // Mods turned off: their textures and sounds go, and what of theirs
    // still plays (their music, a looping voice) ends.
    if let Some(mixer) = mixer.as_ref()
        && (!input.dropped.is_empty() || input.silence)
        && let Ok(mut m) = mixer.lock()
    {
        let off = |slot: u32| input.silence || input.dropped.contains(&(slot as usize));
        for slot in 0..16 {
            if off(slot) {
                m.stop(MUSIC_VOICE | slot);
            }
        }
        m.stop_loops(0.1, |key| {
            key & 0xffff_0000 != VOICE_BASE || !off(key >> 12 & 0xf)
        });
    }
    for slot in input.dropped {
        st.textures.retain(|(s, _), _| *s != slot);
        st.clips.retain(|(s, _), _| *s != slot);
    }
    // The mods' own fonts, given to the painter once each.
    for ((slot, id), bytes) in input.fonts {
        if st.paint.is_none() && !st.paint_failed {
            match Paint::new(&mut images, &mut frame) {
                Ok(p) => st.paint = Some(p),
                Err(e) => {
                    eprintln!("Code mods' text cannot be drawn: {e}");
                    st.paint_failed = true;
                }
            }
        }
        let Some(paint) = st.paint.as_mut() else {
            break;
        };
        let at = Arc::as_ptr(&bytes) as usize;
        match fontdue::Font::from_bytes(bytes.as_slice(), fontdue::FontSettings::default()) {
            Ok(font) => {
                st.font_faces = st.font_faces.wrapping_add(1);
                paint.add_font(Face::Mod(st.font_faces), font);
                st.fonts.insert((slot, id), (at, st.font_faces));
            }
            Err(e) => {
                eprintln!("Code mods: a mod's font cannot be read: {e}");
                // (Kept so it is not tried again each frame; face 0 draws
                // nothing.)
                st.fonts.insert((slot, id), (at, 0));
            }
        }
    }
    for (slot, op) in input.textures {
        match op {
            TextureOp::Put {
                id,
                width,
                height,
                rgba,
            } => {
                let handle = images.add(image(width, height, (*rgba).clone()));
                st.textures.insert((slot, id), handle);
            }
            TextureOp::Delete(id) => {
                st.textures.remove(&(slot, id));
                st.videos.remove(&(slot, id));
            }
        }
    }
    // The mods' videos: each one's newest picture on its texture.
    for p in crate::mods::video::pictures() {
        let key = (p.slot, p.texture);
        let shown = st.videos.get(&key).copied();
        if shown.is_none_or(|(size, _)| size != p.size) || !st.textures.contains_key(&key) {
            // (Kept in the main world: its bytes change as the video plays.)
            let mut picture = image(p.size[0], p.size[1], (*p.bgra).clone());
            picture.texture_descriptor.format = TextureFormat::Bgra8Unorm;
            picture.asset_usage = RenderAssetUsages::default();
            st.textures.insert(key, images.add(picture));
        } else if shown.is_some_and(|(_, serial)| serial != p.serial)
            && let Some(mut picture) = st.textures.get(&key).and_then(|h| images.get_mut(h))
        {
            picture.data = Some((*p.bgra).clone());
        }
        st.videos.insert(key, (p.size, p.serial));
    }
    // Sounds.
    if let Some(mixer) = mixer.as_ref()
        && let Ok(mut m) = mixer.lock()
    {
        for (slot, op) in input.sounds {
            match op {
                SoundOp::Create {
                    id,
                    channels,
                    rate,
                    samples,
                    looped,
                } => {
                    st.clips.insert(
                        (slot, id),
                        audio::Clip {
                            channels,
                            rate,
                            samples,
                            loop_frames: looped,
                            bus: 0,
                        },
                    );
                }
                SoundOp::Play {
                    id,
                    voice,
                    gain,
                    pitch,
                    pan,
                } => {
                    if let Some(clip) = st.clips.get(&(slot, id)) {
                        let key = VOICE_BASE | (slot as u32 & 0xf) << 12 | (voice & 0xfff);
                        let pan = [(1. - pan).min(1.), (1. + pan).min(1.)];
                        m.play_panned(clip.clone(), key, gain, pitch, pan);
                        st.voices.push((slot, (voice & 0xfff) as u16));
                    }
                }
                SoundOp::Game {
                    voice,
                    gain,
                    pitch,
                    pan,
                    ..
                } => {
                    let key = VOICE_BASE | (slot as u32 & 0xf) << 12 | (voice & 0xfff);
                    let pan = [(1. - pan).min(1.), (1. + pan).min(1.)];
                    if let Some(i) = game_sounds.iter().position(|(k, _)| *k == (slot, voice)) {
                        let (_, r) = game_sounds.swap_remove(i);
                        for layer in r.layers {
                            m.play_panned(layer, key, r.volume * gain, pitch, pan);
                        }
                        st.voices.push((slot, (voice & 0xfff) as u16));
                    }
                }
                SoundOp::Stop(voice) => {
                    m.stop(VOICE_BASE | (slot as u32 & 0xf) << 12 | (voice & 0xfff));
                }
                SoundOp::Music { id, gain, fade } => {
                    if let Some(clip) = st.clips.get(&(slot, id)) {
                        play_music(&mut m, slot, clip.clone(), gain, fade);
                    }
                }
                // (Read by the field's tick; played below when read.)
                SoundOp::MusicGame { .. } => {}
                SoundOp::MusicStop(fade) => {
                    let key = MUSIC_VOICE | (slot as u32 & 0xf);
                    if fade == 0 {
                        m.stop(key);
                    } else {
                        m.fade(key, 0., f32::from(fade) / 60., audio::FadeEnd::Stop);
                    }
                }
                SoundOp::MusicPause(on) => m.hold(MUSIC_VOICE | (slot as u32 & 0xf), on),
                SoundOp::Place { voice, gain, pan } => {
                    let key = VOICE_BASE | (slot as u32 & 0xf) << 12 | (voice & 0xfff);
                    m.place(key, gain, [(1. - pan).min(1.), (1. + pan).min(1.)]);
                }
            }
        }
        for (slot, clip, gain, fade) in input.game_music {
            play_music(&mut m, slot, clip, gain, fade);
        }
        // The voices still sounding, for the mods' next tick
        // (`sound_playing`).
        st.voices.sort_unstable();
        st.voices.dedup();
        st.voices.retain(|&(slot, voice)| {
            m.playing(VOICE_BASE | (slot as u32 & 0xf) << 12 | u32::from(voice))
        });
        code::set_playing(&st.voices);
        // The mods' streams, mixed over the room's voices while nothing
        // else (a cutscene's sound) holds the stream.
        if input.slots > 0 && (!st.stream_set || !m.has_stream()) && !m.has_stream() {
            let streams = code::with(|rt| {
                rt.slots
                    .iter()
                    .map(|s| s.stream.clone())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
            let music = streams.clone();
            let mut scratch = Vec::new();
            m.set_stream(Some(Box::new(move |out: &mut [f32]| {
                for s in &streams {
                    if let Ok(mut s) = s.lock() {
                        s.mix_into(out);
                    }
                }
                // The mods' videos sound with their streams.
                crate::mods::video::mix(out, &mut scratch);
            })));
            // Their streamed music (`music_stream`), at the music volume.
            m.set_music_stream(Some(Box::new(move |out: &mut [f32]| {
                for s in &music {
                    if let Ok(mut s) = s.lock() {
                        s.mix_music_into(out);
                    }
                }
            })));
            st.stream_set = true;
        }
    }
    // While a menu is over the field, the mods' HUD is not drawn.
    let hidden = input.hidden;
    // Every draw as (texture, blend, vertices in the 2D layer's space).
    let white = st
        .white
        .get_or_insert_with(|| images.add(image(4, 4, vec![255; 64])))
        .clone();
    let (sx, sy) = (WIDE_WIDTH / 1280., HEIGHT / 720.);
    let mut runs: Vec<Run> = Vec::new();
    let push =
        |runs: &mut Vec<Run>, image: Handle<Image>, blend: u8, v: &[Corner], layer: u8| match runs
            .last_mut()
        {
            Some(r) if r.0 == image && r.1 == blend && r.3 == layer => r.2.extend_from_slice(v),
            _ => runs.push((image, blend, v.to_vec(), layer)),
        };
    let mut glyphs: Vec<(usize, data::sprite_sequence::Quad)> = Vec::new();
    // Code mods still starting: the preload panel, over the mods' HUD.
    let right = 640. + 640. * frame.widen.max(1.);
    let pieces = if input.panel {
        crate::mods::preload_panel::pieces(&mut st.panel, time.elapsed_secs(), right)
    } else {
        Vec::new()
    };
    let panel: Vec<HudDraw> = pieces
        .into_iter()
        .map(|p| match p {
            Piece::Rect([x, y, w, hh], rgba) => {
                let v = |x, y| f::Vertex {
                    x,
                    y,
                    u: 0.5,
                    v: 0.5,
                    rgba,
                };
                let (a, b, c, d) = (v(x, y), v(x + w, y), v(x, y + hh), v(x + w, y + hh));
                HudDraw::Triangles {
                    texture: 0,
                    blend: 0,
                    vertices: vec![a, b, c, b, d, c],
                }
            }
            Piece::Text([x, y], size, rgba, text) => HudDraw::Text {
                x,
                y,
                size,
                rgba,
                align: 0.,
                face: 0,
                font: 0,
                text,
            },
        })
        .collect();
    let lists = input
        .hud
        .iter()
        .map(|(slot, draws)| (slot, draws.as_slice()))
        .chain(std::iter::once((&usize::MAX, panel.as_slice())));
    // Each text's clip, by its run (its glyphs are added after the loop).
    let mut text_clips: HashMap<usize, [f32; 4]> = HashMap::new();
    // A quad of a sheet (texels `uv`, as [u0, v0, u1, v1]) as two
    // triangles: its corners in canvas units, top left first.
    let quad = |at: [[f32; 2]; 4], uv: [f32; 4], colors: [[f32; 4]; 4]| -> [Corner; 6] {
        let corner = |k: usize| -> Corner {
            (
                [(at[k][0] - 640.) * sx, (360. - at[k][1]) * sy],
                [
                    if k.is_multiple_of(2) { uv[0] } else { uv[2] },
                    if k < 2 { uv[1] } else { uv[3] },
                ],
                colors[k],
            )
        };
        [0, 1, 2, 1, 3, 2].map(corner)
    };
    for (slot, draws) in lists {
        // The mod's clip rectangle (`hud_clip`), in the 2D layer's space
        // as [left, bottom, right, top]: its own, and gone with the tick.
        let mut clip: Option<[f32; 4]> = None;
        // Its layer (`hud_layer`): 0 at the tick's start. While a menu is
        // over the field only the draws over everything are made (the
        // preload panel's are the game's own).
        let mut layer = f::hud_layer::OVER;
        for d in draws {
            if let HudDraw::Layer(l) = d {
                layer = *l;
                continue;
            }
            if hidden && layer != f::hud_layer::TOP && *slot != usize::MAX {
                // (A clip set on a hidden layer still holds for later
                // draws: it is the mod's, not the layer's.)
                if !matches!(d, HudDraw::Clip(_)) {
                    continue;
                }
            }
            match d {
                HudDraw::Layer(_) => {}
                HudDraw::Clip(rect) => {
                    clip = rect.map(|[x, y, w, hh]| {
                        [
                            (x - 640.) * sx,
                            (360. - (y + hh)) * sy,
                            (x + w - 640.) * sx,
                            (360. - y) * sy,
                        ]
                    });
                }
                HudDraw::GameText {
                    x,
                    y,
                    size,
                    rgba: c,
                    align,
                    text,
                } => {
                    let Some(game) = input.game.as_ref() else {
                        continue;
                    };
                    let (bytes, width) = game_text(&game.widths, *size, text);
                    let font = visual::field_command_menu::Font {
                        widths: &game.widths,
                        pad: 1,
                    };
                    // The font's texels are at half their brightness: the
                    // game's white is twice a plain one, and so is a mod's.
                    let [r, g, b, a] = rgba(*c);
                    let bright = 255. / 128.;
                    let quads = visual::field_command_menu::text_quads_sized(
                        &bytes,
                        [x - width * align, *y],
                        [r * bright, g * bright, b * bright, a],
                        &font,
                        *size,
                    );
                    let (image, [w, h], scale) = &game.font;
                    let (w, h) = (*w as f32 / scale, *h as f32 / scale);
                    let mut corners = Vec::with_capacity(quads.len() * 6);
                    for q in &quads {
                        let [u0, v0, u1, v1] = q.uv.map(|v| v as f32);
                        corners.extend(quad(q.corners, [u0 / w, v0 / h, u1 / w, v1 / h], q.colors));
                    }
                    if let Some(rect) = clip {
                        corners = clip_corners(&corners, rect);
                    }
                    push(&mut runs, image.clone(), 0, &corners, layer);
                }
                HudDraw::Icon {
                    icon,
                    x,
                    y,
                    size,
                    rgba: c,
                } => {
                    let Some(game) = input.game.as_ref() else {
                        continue;
                    };
                    // The icon sheet's cells: 21 a row, 24 texels square.
                    let (image, [w, h], scale) = &game.icons;
                    let (w, h) = (*w as f32 / scale, *h as f32 / scale);
                    let (u, v) = (f32::from(icon % 21) * 24., f32::from(icon / 21) * 24.);
                    if v + 24. > h {
                        continue;
                    }
                    let at = [
                        [*x, *y],
                        [x + size, *y],
                        [*x, y + size],
                        [x + size, y + size],
                    ];
                    let mut corners = quad(
                        at,
                        [u / w, v / h, (u + 24.) / w, (v + 24.) / h],
                        [rgba(*c); 4],
                    )
                    .to_vec();
                    if let Some(rect) = clip {
                        corners = clip_corners(&corners, rect);
                    }
                    push(&mut runs, image.clone(), 0, &corners, layer);
                }
                HudDraw::Triangles {
                    texture,
                    blend,
                    vertices,
                } => {
                    let image = if *texture == 0 {
                        white.clone()
                    } else {
                        match st.textures.get(&(*slot, *texture)) {
                            Some(t) => t.clone(),
                            None => continue,
                        }
                    };
                    let corners: Vec<Corner> = vertices
                        .iter()
                        .map(|v| {
                            (
                                [(v.x - 640.) * sx, (360. - v.y) * sy],
                                [v.u, v.v],
                                rgba(v.rgba),
                            )
                        })
                        .collect();
                    let corners = match clip {
                        Some(rect) => clip_corners(&corners, rect),
                        None => corners,
                    };
                    push(&mut runs, image, *blend, &corners, layer);
                }
                HudDraw::Text {
                    x,
                    y,
                    size,
                    rgba: c,
                    align,
                    face,
                    font,
                    text,
                } => {
                    // Text through the painter the launcher and settings
                    // use; its glyph quads are taken back out of the 2D
                    // layer's list and drawn here, in the mod's order.
                    if st.paint.is_none() && !st.paint_failed {
                        match Paint::new(&mut images, &mut frame) {
                            Ok(p) => st.paint = Some(p),
                            Err(e) => {
                                eprintln!("Code mods' text cannot be drawn: {e}");
                                st.paint_failed = true;
                            }
                        }
                    }
                    let Some(paint) = st.paint.as_mut() else {
                        continue;
                    };
                    let face = match (font, face) {
                        (0, 1) => Face::Heading,
                        (0, 2) => Face::Plain,
                        (0, 3) => Face::Bold,
                        (0, 4) => Face::Mono,
                        (0, _) => Face::Body,
                        // One of the mod's own fonts (`hud_text_font`).
                        (font, _) => match st.fonts.get(&(*slot, *font)) {
                            Some((_, face)) if *face != 0 => Face::Mod(*face),
                            _ => continue,
                        },
                    };
                    let c = rgba(*c);
                    let start = frame.draws.len();
                    paint.text(&mut frame, face, *size, [*x, *y], *align, text, [c, c], 0.);
                    // An empty run keeps the text's place in the order.
                    runs.push((Handle::default(), 0, Vec::new(), layer));
                    let at = runs.len() - 1;
                    if let Some(rect) = clip {
                        text_clips.insert(at, rect);
                    }
                    for (_, quads) in frame.draws.drain(start..) {
                        glyphs.extend(quads.into_iter().map(|q| (at, q)));
                    }
                }
            }
        }
    }
    // The glyph atlas as it stands after this frame's new glyphs.
    if let Some(paint) = st.paint.as_mut() {
        paint.flush(&mut images, &mut frame);
        if let Some(sheet) = frame.sheets.get(paint.atlas_sheet()) {
            let [w, h] = sheet.size.map(|v| v as f32);
            for (at, q) in glyphs {
                let [u0, v0, u1, v1] = q.uv.map(|v| v as f32);
                let corner = |k: usize| -> Corner {
                    let [x, y] = q.corners[k];
                    (
                        [x - LAYOUT_CENTRE_X, HEIGHT / 2. - y],
                        [
                            if k.is_multiple_of(2) { u0 / w } else { u1 / w },
                            if k < 2 { v0 / h } else { v1 / h },
                        ],
                        q.colors[k],
                    )
                };
                let run = &mut runs[at];
                run.0 = sheet.image.clone();
                let corners = [0, 1, 2, 1, 3, 2].map(corner);
                match text_clips.get(&at) {
                    Some(rect) => run.2.extend(clip_corners(&corners, *rect)),
                    None => run.2.extend(corners),
                }
            }
        }
    }
    runs.retain(|r| !r.2.is_empty());
    for (i, (texture, blend, corners, layer)) in runs.iter().enumerate() {
        let positions: Vec<[f32; 3]> = corners.iter().map(|c| [c.0[0], c.0[1], 0.]).collect();
        let uvs: Vec<[f32; 2]> = corners.iter().map(|c| c.1).collect();
        let colors: Vec<[f32; 4]> = corners.iter().map(|c| c.2).collect();
        let indices: Vec<u32> = (0..corners.len() as u32).collect();
        let mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices));
        let material = st
            .materials
            .entry((texture.id(), *blend))
            .or_insert_with(|| {
                materials.add(LayoutMaterial {
                    texture: texture.clone(),
                    blend: *blend,
                    srgb_source: false,
                })
            })
            .clone();
        // Over the whole 2D layer (its own draws stack upward from z 0),
        // or under it, or over its menus too.
        let z = match *layer {
            f::hud_layer::UNDER => MOD_HUD_UNDER_Z + i.min(800) as f32 * 0.00001,
            f::hud_layer::TOP => MOD_HUD_TOP_Z + i as f32 * 0.001,
            _ => MOD_HUD_Z + i as f32 * 0.001,
        };
        match st.meshes.get(i) {
            Some((entity, handle)) => {
                if let Some(mut m) = meshes.get_mut(handle) {
                    *m = mesh;
                }
                commands.entity(*entity).insert((
                    MeshMaterial2d(material),
                    Transform::from_xyz(0., 0., z),
                    Visibility::Visible,
                ));
            }
            None => {
                let handle = meshes.add(mesh);
                let entity = commands
                    .spawn((
                        ModHudMesh,
                        Mesh2d(handle.clone()),
                        MeshMaterial2d(material),
                        Transform::from_xyz(0., 0., z),
                        Visibility::Visible,
                        RenderLayers::layer(visual::overlay::LAYER),
                    ))
                    .id();
                st.meshes.push((entity, handle));
            }
        }
    }
    for (entity, _) in st.meshes.iter().skip(runs.len()) {
        if let Ok(mut v) = shown.get_mut(*entity) {
            v.set_if_neq(Visibility::Hidden);
        }
    }
    // Materials of textures gone (a mod off, an atlas replaced).
    if st.materials.len() > 256 {
        let live: std::collections::HashSet<AssetId<Image>> =
            runs.iter().map(|r| r.0.id()).collect();
        st.materials.retain(|(id, _), _| live.contains(id));
    }
}

/// The room's systems for code mods (added by `room_systems`).
pub fn add(app: &mut crate::host::PartApp) {
    use super::RoomSet;
    super::other_players::add(app);
    app.init_resource::<ModHooks>()
        .add_systems(
            FixedUpdate,
            (
                tick.after(RoomSet::ReadPad).before(RoomSet::CampTick),
                apply_save.after(tick).before(RoomSet::CampTick),
                super::mod_state::apply
                    .after(tick)
                    .before(RoomSet::CampTick),
                super::mod_room::apply.after(tick).before(RoomSet::CampTick),
                super::mod_travel::travel
                    .after(apply_save)
                    .before(RoomSet::CampTick),
                super::mod_ui::cutscene
                    .after(super::mod_travel::travel)
                    .before(RoomSet::CampTick),
                after_move
                    .after(RoomSet::SoraMove)
                    .before(RoomSet::SummonTick),
                super::room_music::mod_hold.after(tick),
            ),
        )
        .add_systems(
            Update,
            (
                models.in_set(RoomSet::ObjectPresent),
                model_textures.after(models).in_set(RoomSet::ObjectPresent),
                mod_meshes.in_set(RoomSet::ObjectPresent),
                mouse,
                camera.after(RoomSet::AreaUpdate).before(RoomSet::Draw),
                pose.after(RoomSet::Present)
                    .before(super::party_bodies::present)
                    .before(RoomSet::Finish),
                present.after(RoomSet::Finish).before(RoomSet::GameSettings),
            ),
        )
        .add_systems(Last, stop_on_exit.after(crate::host::catch_exit));
}

/// The window closing: each mod's `kh2_stop`. (Not the field handing over to
/// the world map or another world, whose exit `catch_exit` has taken by then.)
fn stop_on_exit(mut exits: MessageReader<AppExit>) {
    if exits.read().next().is_some() {
        code::stop();
    }
}
