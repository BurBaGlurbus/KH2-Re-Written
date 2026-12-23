//! Reads everything one event needs from the bound installation, by the
//! names the event script itself gives.
use data::{
    bar,
    event_script::{self, Command, Load},
    model_inspection::{self, InspectionModel, ModelItem, ModelOptions},
    model_inspection_textures::{TextureMode, UvProfile},
    model_pose::PoseProfile,
    motion::{self, InterpolatedMotion},
    motion_trigger, object_effect, objentry,
    path_lookup::Library,
    pause_definition::{self, Definition},
    probe_source::ProbeSource,
};
use std::collections::{BTreeMap, HashMap};
use visual::hud::{self, SystemFont};
use visual::menu_screen::{self, Menu2ld};
use visual::room::{self, LoadedRoom};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// A motion range that asks for a texture animation: first and last motion
/// tick, and the animation's number.
pub type TextureRange = (i16, i16, u16);

/// Which event to play: `ard/<lang>/<world><area>.ard`, entry `name`.
pub struct EventId {
    pub world: String,
    pub area: u8,
    pub name: String,
    /// The field track playing as the event starts (BGM slot 0): the event's
    /// PlayBgm records fade or replace it. `--event <w>:<a>:<name>@<bgm>`.
    pub field_bgm: Option<i16>,
}

impl EventId {
    /// `<world>:<area>:<name>`, with an optional `@<field track>`.
    pub fn parse(spec: &str) -> Result<Self> {
        let (spec, bgm) = match spec.split_once('@') {
            Some((s, b)) => (s, Some(b.parse::<i16>()?)),
            None => (spec, None),
        };
        let parts: Vec<_> = spec.split(':').collect();
        let [world, area, name] = parts[..] else {
            return Err("--event wants <world>:<area>:<name>[@<bgm>]".into());
        };
        Ok(Self {
            world: world.into(),
            area: area.parse()?,
            name: name.into(),
            field_bgm: bgm.filter(|&b| b > 0),
        })
    }
}

pub struct Actor {
    pub id: i16,
    /// The script's actor name (the motion directory, e.g. "w_ex010").
    pub name: String,
    /// The object entry's model (e.g. W_EX010_10).
    pub model_name: String,
    pub model: InspectionModel,
    /// The look bone (the object collision's first kind-12 entry,
    /// FUN_1403e4f90); None: the actor ignores look-ats (0x36).
    pub look_bone: Option<usize>,
    /// Its map body (SeqBgcol 0x0C, `super::collide::event_body`).
    pub body: Option<collision::Body>,
    /// Made on the event class (`super::root_motion`).
    pub root_motion: bool,
    /// Its second and third map bodies (`super::slope_tilt`).
    pub tilt: Option<[data::object_collision::Entry; 2]>,
    /// Its motion set's motions 5 and 0, for a landing (`super::landing`).
    pub landing: Option<(InterpolatedMotion, Option<InterpolatedMotion>)>,
    /// Its foot table (`foot_table`), for SeqIk (0x1C).
    pub feet: Vec<data::motion_eval::Foot>,
}

/// The foot table of an object (FUN_1403c8070): one entry for each object
/// collision entry of kind 10, then of kind 11, whose group is on
/// (FUN_1403b4f10 -> FUN_1403ba550), naming the parent of the entry's bone
/// as the chain's top (FUN_1401a8670: the bone record's +4) and the entry's
/// height (+0x12) as the distance kept above the ground. A kind-11 entry's
/// cast also reaches below the target.
fn foot_table(
    collision: &[u8],
    entries: &[data::object_collision::Entry],
    bones: &[data::model_skeleton::BoneRecord],
) -> Vec<data::motion_eval::Foot> {
    let groups = data::object_collision::default_groups(collision).unwrap_or(0);
    [(10u8, false), (11, true)]
        .into_iter()
        .flat_map(|(kind, down)| {
            entries
                .iter()
                .filter(move |e| e.kind == kind && e.group < 32 && groups >> e.group & 1 != 0)
                .filter_map(move |e| {
                    let bone = bones.get(usize::try_from(e.bone).ok()?)?;
                    Some(data::motion_eval::Foot {
                        top: usize::try_from(bone.header_i32[1]).ok()?,
                        offset: f32::from(e.height),
                        down,
                    })
                })
        })
        .collect()
}

/// An mdlx's look bone, from its object collision (BAR type 23).
fn look_bone(archive: &[u8]) -> Option<usize> {
    data::object_collision::look_bone(object_collision(archive)?)
        .ok()
        .flatten()
}

/// An mdlx's object collision (BAR type 23).
fn object_collision(archive: &[u8]) -> Option<&[u8]> {
    let table = data::bar::read_bar(archive).ok()?;
    let e = table
        .entries
        .iter()
        .find(|e| e.entry_type == 23 && e.size > 0)?;
    archive.get(e.offset as usize..e.offset as usize + e.size as usize)
}

/// SSTM FallMax (03system `pref` / `sstm`, the record its second word
/// names): an event object's +0x138 (FUN_14040a440).
pub(super) fn sstm_fall_max(library: &mut Library) -> Option<f32> {
    let system = library.read("03system.bin").ok()?;
    let entry = |bytes: &[u8], name: &[u8; 4]| -> Option<(usize, usize)> {
        let table = bar::read_bar(bytes).ok()?;
        let e = table
            .entries
            .iter()
            .find(|e| &e.name_bytes == name && e.size > 0)?;
        Some((e.offset as usize, e.size as usize))
    };
    let (po, ps) = entry(&system, b"pref")?;
    let pref = system.get(po..po + ps)?;
    let (so, ss) = entry(pref, b"sstm")?;
    let sstm = pref.get(so..so + ss)?;
    let at = u32::from_le_bytes(sstm.get(4..8)?.try_into().ok()?) as usize;
    player::actor_physics::Sstm::read(sstm.get(at..)?).map(|s| s.fall_max)
}

/// One motion frame trigger (the type-16 entry of an ANB): fires when the
/// motion time passes `frame` (FUN_14040e960 → FUN_14040dd70).
#[derive(Clone, Debug)]
pub struct FrameTrigger {
    pub frame: f32,
    pub id: u8,
    pub parameters: Vec<i16>,
}

/// What the effect presentation reads: the ReadEffect PAX files and the
/// motion triggers of the event's animations.
pub struct EffectFiles {
    /// ReadEffect PAX files (`event/effect/<name>.pax`) by their Id.
    pub paxes: Vec<(i16, std::sync::Arc<object_effect::Pax>)>,
    /// Frame triggers by (actor id, script animation path).
    pub triggers: HashMap<(i16, String), Vec<FrameTrigger>>,
    /// The crowds the event's SeqMob records make.
    pub crowds: Vec<EventCrowd>,
    /// The map's own effect container (the map BAR's type-18 entry), whose
    /// elements play with their background groups as in the field.
    pub map: Option<std::sync::Arc<object_effect::Pax>>,
    /// The room's save points (`area::SceneObjects`): each one's scene
    /// position and its object's effects, whose element 1 plays there as
    /// in the field (FUN_140418e30).
    pub points: Vec<(bevy::prelude::Vec3, std::sync::Arc<object_effect::Pax>)>,
}

/// A crowd an event places (SeqMob 0x4F, FUN_1402d23b0): the actor's
/// object (objentry type 0x16, sub type 10/11/14 YS::CROWD_EVENT or 15
/// YS::CROWD_N_MU060) is made at the record's place and yaw when its frame
/// comes, and its members are placed then (vt+0xf0). Here the members are
/// placed while the event loads, so the frame they appear costs nothing.
pub struct EventCrowd {
    pub actor: i16,
    /// The crowd's objentry.
    pub object: u32,
    pub frame: i16,
    /// The object's place (the script's y-down space) and its yaw
    /// (radians, the record's degrees through DAT_1405b15b4).
    pub at: [f32; 3],
    pub yaw: f32,
    pub dpd: std::sync::Arc<object_effect::Dpd>,
    pub sprites: std::sync::Arc<::effect::prize::Prize>,
    pub members: Vec<enemy::crowd::Member>,
    /// What each span's SeqMob makes, in span order (the first is `at`,
    /// `yaw` and `members` as loaded): its place, its yaw and the members
    /// it draws fresh cells for (crowd_shots.rs).
    pub placements: Vec<super::crowd_shots::Placement>,
    /// Its first frame was reported.
    pub shown: bool,
    /// The frames it stands (`crowd_shots::spans`), and whether it stood
    /// last frame.
    pub spans: Vec<(f32, f32)>,
    pub standing: bool,
}

pub struct Loaded {
    pub commands: Vec<Command>,
    pub room: LoadedRoom,
    pub actors: Vec<Actor>,
    /// Motions by (actor id, script path), e.g. (0, "anm_tt/ETT61301E").
    pub motions: HashMap<(i16, String), InterpolatedMotion>,
    /// Voice SCDs by name (voice/<lang>/event/<name>.win32.scd).
    pub voices: HashMap<String, Vec<u8>>,
    /// Music SCDs by BGM number (bgm/music<NNN>.win32.scd).
    pub music: HashMap<i16, Vec<u8>>,
    /// Subtitle strings by message id (msg/<lang>/<world>.bar).
    pub messages: HashMap<u16, Vec<u8>>,
    /// Sound banks named by SeData (se/se<NNN>.win32.scd).
    pub banks: Vec<Vec<u8>>,
    /// The pause menu (audio-spec section 5).
    pub pause: PauseSource,
    pub font: SystemFont,
    /// The balloon window art, for an event with 0x2D records.
    pub window: Option<hud::Sheet>,
    /// The font image's `icon` plane (a window text's code 0x09).
    pub icons: Option<SystemFont>,
    /// 03system `ftst` colour 6 of the event's world: WINDOW_TUTORIAL's text
    /// (FUN_1403bb790 → FUN_1403bb2d0).
    pub tutorial_colour: u32,
    /// `ftst` colour 5 of the event's world: WINDOW_BALLOON's text
    /// (FUN_1403bb270 -> FUN_1403bb2d0); None where the world has none.
    pub balloon_colour: Option<u32>,
    /// ReadEffect PAX files and motion triggers for the effect player.
    pub paxes: EffectFiles,
    /// The resident common effect textures (`effect/texcommon.dpd`).
    pub texcommon: Option<object_effect::Dpd>,
    /// The 2D layouts of SeqLayout (0x3D) by name.
    pub layouts: Vec<(String, Menu2ld)>,
    /// The map's collision (every group) and SSTM FallMax, for the actors
    /// SeqBgcol (0x0C) puts in map collision.
    pub map_collision: Option<collision::World>,
    pub fall_max: f32,
    /// Range trigger 0x17 of the event's motions, by (actor id, script
    /// animation path): `(start, end, number)` in motion ticks. While the
    /// motion is in the range, texture animation `number` plays in place
    /// of the idle one (FUN_14040d810 case 0x17 -> FUN_1403cd890).
    pub texture_ranges: HashMap<(i16, String), Vec<TextureRange>>,
    /// The area's ambient bed (its request id), from the world's
    /// 12soundinfo row; its bank is among `banks`.
    pub ambient: Option<u32>,
    pub summary: serde_json::Value,
}

const LANGUAGE: &str = "us";
/// The sys.bar message a window shows when its id is in no loaded message
/// file (FUN_1403ad9a0's second search).
const BALLOON_FALLBACK: u32 = 0xadc;

/// The event's pause menu: `FUN_1403ac5a0` pushes pause definition 4
/// ("Continue" / "Skip Scene", 14mission.bar `slct`) for an event whose
/// `evtp` flags have bit 0; the list is `menu/<lang>/pause.2ld` with the
/// system font.
pub const PAUSE_DEFINITION: u16 = 4;
/// In the Theater (FUN_1403ac5a0): definition 0x24, "Continue" / "Return
/// to Menu".
pub const THEATER_PAUSE_DEFINITION: u16 = 0x24;

pub struct PauseSource {
    pub layout: Menu2ld,
    pub definition: Definition,
    /// The definition's item messages (sys.bar), in item order.
    pub texts: Vec<Vec<u8>>,
    pub font: SystemFont,
}

/// The object's motion set's motions 5 (land) and 0 (FUN_1403b7890 /
/// FUN_1403cb940 play 5 and queue 0), by the set's motion slots
/// (FUN_1403c7c50, an event object out of battle); None when the set has no
/// motion 5.
fn landing_motions(
    source: &ProbeSource,
    library: &Library,
    entry: &objentry::ObjectEntry,
) -> Option<(InterpolatedMotion, Option<InterpolatedMotion>)> {
    let name = String::from_utf8_lossy(&entry.animation_name).into_owned();
    if name.is_empty() {
        return None;
    }
    let name = if name.ends_with(".mset") {
        name
    } else {
        format!("{name}.mset")
    };
    let found = library.find(&format!("obj/{name}"))?;
    let set = data::motion::MotionSetSelection {
        index: found.index.to_owned(),
        ordinal: found.ordinal,
        name_hash: found.name_hash,
        battle: false,
        has_weapon: false,
    };
    let mut read = data::motion::read_motion_ids_optional(source, &set, &[5, 0]).ok()?;
    let after = read.pop().flatten().map(|m| m.motion);
    let land = read.pop().flatten()?.motion;
    Some((land, after))
}

pub(super) fn locator(library: &Library, name: &str) -> Result<(&'static str, usize, [u8; 16])> {
    let found = library
        .find(name)
        .ok_or_else(|| format!("{name} is not in the installed packages"))?;
    Ok((found.index, found.ordinal, found.name_hash))
}

/// The crowds of the event's SeqMob records. FUN_1402d23b0 makes the actor's
/// object only while it has none (FUN_1404ad270 of its handle), so an
/// actor's later records place nothing until a SeqLeave took the object
/// away; then the next one makes a new crowd (crowd_shots.rs). Each
/// objentry's members share one pool (FUN_14041f660: 1000 records, 6000 for
/// the townspeople), which goes with its last crowd (FUN_14041f350 ->
/// FUN_14041f880), so a crowd made again has the whole pool. The
/// townspeople stand on the map's floor (mask 4).
pub(super) fn event_crowds(
    library: &mut Library,
    commands: &[Command],
    actors: &HashMap<i16, objentry::ObjectEntry>,
    map: &[u8],
) -> Vec<EventCrowd> {
    if actors.is_empty() {
        return Vec::new();
    }
    let floor = crate::area::map_collision(map, u64::MAX).ok();
    let mut sources: HashMap<u32, Option<CrowdSource>> = HashMap::new();
    let mut used: HashMap<u32, usize> = HashMap::new();
    let mut rng = enemy::world::Lcg::default();
    // One SeqMob's members (`place_event` on the map's floor).
    let place = |rng: &mut enemy::world::Lcg, sub: u8, c: &Command| {
        let Command::Mob {
            position,
            param,
            area,
            ..
        } = c
        else {
            return Vec::new();
        };
        let count = (*param).max(0) as u32;
        match &floor {
            Some(world) => enemy::crowd::place_event(
                rng,
                sub,
                *position,
                *area,
                count,
                &crate::crowds::MapFloor(world),
            ),
            None => enemy::crowd::place_event(rng, sub, *position, *area, count, &NoFloor),
        }
    };
    let mut out: Vec<EventCrowd> = Vec::new();
    for c in commands {
        let Command::Mob {
            frame,
            actor,
            position,
            yaw,
            ..
        } = c
        else {
            continue;
        };
        let Some(entry) = actors.get(actor) else {
            continue;
        };
        if out.iter().any(|e| e.actor == *actor) {
            continue;
        }
        let source = sources.entry(entry.object_id).or_insert_with(|| {
            let dpd = crate::crowds::crowd_dpd(library, entry)?;
            let sprites = ::effect::prize::Prize::new(&dpd)?;
            Some((dpd, std::sync::Arc::new(sprites)))
        });
        let Some((dpd, sprites)) = source.clone() else {
            eprintln!("crowd {:#x}: no sprites in its archive", entry.object_id);
            continue;
        };
        let mut members = place(&mut rng, entry.sub_type, c);
        let pool = used.entry(entry.object_id).or_default();
        let room = enemy::crowd::event_pool(entry.sub_type).saturating_sub(*pool);
        members.truncate(room);
        *pool += members.len();
        let spans = super::crowd_shots::spans(commands, *actor);
        out.push(EventCrowd {
            actor: *actor,
            object: entry.object_id,
            frame: *frame,
            at: *position,
            yaw: yaw.to_radians(),
            dpd,
            sprites,
            placements: vec![(*position, yaw.to_radians(), members.clone())],
            members,
            shown: false,
            spans,
            standing: false,
        });
    }
    // Each later span's SeqMob makes the crowd again: its vt+0xf0
    // (FUN_1403e5990 / FUN_14041eed0) draws fresh cells from the same
    // generator (FUN_140412bf0's DAT_140783ca0), in a fresh pool.
    for crowd in &mut out {
        let Some(entry) = actors.get(&crowd.actor) else {
            continue;
        };
        for &(start, _) in crowd.spans.iter().skip(1) {
            let Some(c) = commands.iter().find(|c| {
                matches!(c, Command::Mob { frame, actor, .. }
                    if *actor == crowd.actor && f32::from(*frame) == start)
            }) else {
                continue;
            };
            let Command::Mob { position, yaw, .. } = c else {
                continue;
            };
            let mut members = place(&mut rng, entry.sub_type, c);
            members.truncate(enemy::crowd::event_pool(entry.sub_type));
            crowd
                .placements
                .push((*position, yaw.to_radians(), members));
        }
    }
    out
}

/// A crowd objentry's effect and the sprites its members are drawn with.
type CrowdSource = (
    std::sync::Arc<object_effect::Dpd>,
    std::sync::Arc<::effect::prize::Prize>,
);

/// No map collision: members stay where the grid put them.
struct NoFloor;

impl enemy::crowd::Floor for NoFloor {
    fn floor(&self, _: [f32; 3], _: [f32; 3], _: u32) -> Option<[f32; 3]> {
        None
    }
}

/// `anm_<dir>/<file>` for actor `actor` gives `anm/<lang>/<dir>/<actor>/<file>.anb`.
pub fn motion_path(script: &str, actor: &str, prefix: &str) -> Option<String> {
    let rest = script.strip_prefix("anm_")?;
    let (dir, file) = rest.split_once('/')?;
    Some(format!("anm/{prefix}/{dir}/{actor}/{file}.anb"))
}

/// How an event's models are read.
pub(super) fn model_options() -> ModelOptions {
    ModelOptions {
        pose_profiles: vec![PoseProfile::Legacy],
        textures: true,
        texture_modes: vec![TextureMode::OriginalIndexed],
        uv_profiles: vec![UvProfile::Kkdf2IntegerTruncated],
    }
}

/// An event crowd's object: its archive holds its members' effect and no
/// model.
pub(super) fn is_crowd(entry: &objentry::ObjectEntry) -> bool {
    entry.object_type == enemy::crowd::OBJECT_TYPE && enemy::crowd::is_event_crowd(entry.sub_type)
}

/// Actor `id` of an event, made from its object entry: its model, look
/// bone, map bodies, foot table and landing motions.
pub(super) fn read_actor(
    source: &ProbeSource,
    library: &mut Library,
    entry: &objentry::ObjectEntry,
    id: i16,
    name: String,
    options: &ModelOptions,
) -> Result<Actor> {
    let model_name = String::from_utf8_lossy(&entry.model_name).into_owned();
    if is_crowd(entry) {
        return Ok(Actor {
            id,
            name,
            model_name,
            model: InspectionModel::empty(),
            look_bone: None,
            body: None,
            root_motion: false,
            tilt: None,
            feet: Vec::new(),
            landing: None,
        });
    }
    let (index, ordinal, name_hash) = locator(library, &format!("obj/{model_name}.mdlx"))?;
    // An archive with no model in it (Halloween Town's W_NM000, in event
    // 103) is an actor with nothing to draw, as a crowd is: the event plays
    // on without it instead of being refused. [U] Whether the executable
    // draws anything for it is not traced.
    let mut models = match model_inspection::read_models(
        source,
        &[ModelItem {
            index: index.into(),
            ordinal,
            name_hash,
        }],
        options,
    ) {
        Ok(models) => models,
        Err(e) if e.to_string() == "no admitted inspection models" => {
            eprintln!("event actor obj/{model_name}.mdlx has no model; it draws nothing");
            vec![InspectionModel::empty()]
        }
        Err(e) => return Err(format!("obj/{model_name}.mdlx: {e}").into()),
    };
    let archive = library.read(&format!("obj/{model_name}.mdlx")).ok();
    let look = archive.as_deref().and_then(look_bone);
    let collision = archive.as_deref().and_then(object_collision);
    let entries = collision
        .and_then(|b| data::object_collision::read(b).ok())
        .unwrap_or_default();
    let feet = collision
        .map(|b| foot_table(b, &entries, &models[0].skinning.bones))
        .unwrap_or_default();
    let body = super::collide::event_body(&entries, entry.object_type);
    let tilt = super::slope_tilt::entries(&entries, entry.object_type);
    // Only an object with a map body falls and lands.
    let landing = if body.is_some() {
        landing_motions(source, library, entry)
    } else {
        None
    };
    Ok(Actor {
        id,
        name,
        model_name,
        model: models.remove(0),
        look_bone: look,
        body,
        root_motion: !matches!(entry.object_type, 7 | 0x16 | 0x18),
        tilt,
        landing,
        feet,
    })
}

/// The motion at `path` with its frame triggers (the ANB's type-16 entry)
/// and its texture animation ranges (range trigger 0x17).
pub(super) fn read_motion(
    library: &mut Library,
    path: &str,
) -> Result<(InterpolatedMotion, Vec<FrameTrigger>, Vec<TextureRange>)> {
    let anb = library.read(path)?;
    motion_of(path, &anb)
}

/// The motion in the ANB `anb` (named `path` in what is said of it), as
/// `read_motion` reads one from the install.
pub(super) fn motion_of(
    path: &str,
    anb: &[u8],
) -> Result<(InterpolatedMotion, Vec<FrameTrigger>, Vec<TextureRange>)> {
    let (mut list, mut ranges) = (Vec::new(), Vec::new());
    // The ANB's trigger entry (BAR type 16): its frame records.
    match motion_trigger::inspect_anb(anb) {
        Ok(entries) => {
            list = entries
                .iter()
                .flat_map(|e| e.records.frames.iter())
                .map(|f| FrameTrigger {
                    frame: f.frame as f32,
                    id: f.trigger,
                    parameters: f.parameters.clone(),
                })
                .collect();
            ranges = entries
                .iter()
                .flat_map(|e| e.records.ranges.iter())
                .filter(|r| r.trigger == 0x17)
                .filter_map(|r| Some((r.start_frame, r.end_frame, *r.parameters.first()? as u16)))
                .collect();
        }
        Err(e) => eprintln!("{path}: motion triggers unreadable: {e}"),
    }
    Ok((motion::read_anb(anb, 0)?.motion, list, ranges))
}

/// `f(0..n)` in order, spread over a few threads that each read the install
/// through a library of their own.
fn spread<T: Send>(
    source: &ProbeSource,
    n: usize,
    f: impl Fn(&mut Library, usize) -> Result<T> + Sync,
) -> Result<Vec<T>> {
    let threads = n.min(8);
    let parts = visual::par::map_indexed(threads, |t| {
        let mut library = Library::open(source).map_err(|e| e.to_string())?;
        (t..n)
            .step_by(threads)
            .map(|i| Ok((i, f(&mut library, i).map_err(|e| e.to_string())?)))
            .collect::<std::result::Result<Vec<_>, String>>()
    })?;
    let mut all: Vec<(usize, T)> = parts.into_iter().flatten().collect();
    all.sort_by_key(|(i, _)| *i);
    Ok(all.into_iter().map(|(_, v)| v).collect())
}

pub fn load(
    source: &ProbeSource,
    id: &EventId,
    theater: bool,
    save: Option<&save::data::SaveData>,
) -> Result<Loaded> {
    source.verify_session()?;
    let mut library = Library::open(source)?;
    let ard = library.read(&format!("ard/{LANGUAGE}/{}{:02}.ard", id.world, id.area))?;
    let commands = event_script::read(event_script::find_in_ard(&ard, &id.name)?)?;
    let map_name = format!("map/{}{:02}.map", id.world, id.area);
    let map = library.read(&map_name)?;
    let replacements = library.read_map_replacements(&map_name).unwrap_or_default();
    let room = room::load_room_archive(&map, None, &replacements)?;

    let mut actor_names: HashMap<i16, (u16, String)> = HashMap::new();
    let mut motion_requests = Vec::new();
    let mut voice_names = Vec::new();
    let mut music_ids = Vec::new();
    let mut message_ids = Vec::new();
    let mut dialog_ids: Vec<u16> = Vec::new();
    let mut bank_numbers = Vec::new();
    let mut effect_files = Vec::new();
    for command in &commands {
        match command {
            Command::SoundData { bank, .. } => bank_numbers.push(*bank),
            Command::Loads { loads, .. } => {
                for l in loads {
                    match l {
                        Load::Actor {
                            object,
                            actor,
                            name,
                        } => {
                            actor_names.insert(*actor, (*object, name.clone()));
                        }
                        Load::Motion { actor, name, .. } => {
                            motion_requests.push((*actor, name.clone()))
                        }
                        Load::Effect { id, name } => effect_files.push((*id, name.clone())),
                        _ => {}
                    }
                }
            }
            Command::Actor {
                object,
                actor,
                name,
            } => {
                actor_names
                    .entry(*actor)
                    .or_insert_with(|| (*object, name.clone()));
            }
            Command::Animation { actor, name, .. } => motion_requests.push((*actor, name.clone())),
            Command::Voices(v) => voice_names.extend(v.iter().map(|v| v.name.clone())),
            Command::ReadBgm { bgm, .. } | Command::SetBgm { bgm, .. } => music_ids.push(*bgm),
            Command::Subtitle { message, .. } => message_ids.push(*message),
            // SeqDialog's balloons (0x2D): loaded below, each optional.
            Command::Dialog { message, .. } => dialog_ids.push(*message as u16),
            _ => {}
        }
    }

    let options = model_options();
    // The model is the object entry's (e.g. 0x68 is W_EX010_10, Oathkeeper);
    // the script's actor name selects the motion directory.
    let objects = objentry::read(&library.read("00objentry.bin")?)?;
    visual::actor_shadow::register_objects(&objects);
    let mut ids: Vec<_> = actor_names.keys().copied().collect();
    ids.sort_unstable();
    // The world's party objects, for the stand-in objects of the actors.
    let party = world_party(&mut library, &id.world, id.area, &objects, save);
    let mut wanted = Vec::new();
    let mut crowd_actors: HashMap<i16, objentry::ObjectEntry> = HashMap::new();
    for id in ids {
        let (object, name) = actor_names[&id].clone();
        // A stand-in whose object the entry table lacks stays itself.
        let object = party
            .as_ref()
            .map(|party| stand_in(object, party))
            .filter(|&o| objects.iter().any(|e| e.object_id == u32::from(o)))
            .unwrap_or(object);
        let entry = objects
            .iter()
            .find(|o| o.object_id == object as u32)
            .ok_or_else(|| format!("object entry {object:#x} absent"))?;
        if is_crowd(entry) {
            crowd_actors.insert(id, entry.clone());
        }
        wanted.push((entry, id, name));
    }
    // The models and then the motions are independent of each other: read
    // on several threads, kept in their order.
    let actors = spread(source, wanted.len(), |library, i| {
        let (entry, id, name) = &wanted[i];
        read_actor(source, library, entry, *id, name.clone(), &options)
    })?;
    for actor in &actors {
        if let Some((land, after)) = &actor.landing {
            eprintln!(
                "{}",
                serde_json::json!({"event":"event_land_motions","actor":actor.id,
                    "land_window":land.frame_window().ok(),"then_motion_0":after.is_some()})
            );
        }
    }

    let mut motions = HashMap::new();
    let mut triggers: HashMap<(i16, String), Vec<FrameTrigger>> = HashMap::new();
    let mut texture_ranges: HashMap<(i16, String), Vec<TextureRange>> = HashMap::new();
    let mut paths: Vec<(i16, String, String)> = Vec::new();
    let mut asked = std::collections::HashSet::new();
    for (actor, script) in motion_requests {
        if !asked.insert((actor, script.clone())) {
            continue;
        }
        let actor_name = &actor_names
            .get(&actor)
            .ok_or("motion for an undeclared actor")?
            .1;
        let path = motion_path(&script, actor_name, LANGUAGE)
            .ok_or_else(|| format!("motion name {script} has no anm_ prefix"))?;
        paths.push((actor, script, path));
    }
    let read = spread(source, paths.len(), |library, i| {
        read_motion(library, &paths[i].2)
    })?;
    for ((actor, script, _), (motion, list, ranges)) in paths.into_iter().zip(read) {
        if !list.is_empty() {
            triggers.insert((actor, script.clone()), list);
        }
        if !ranges.is_empty() {
            texture_ranges.insert((actor, script.clone()), ranges);
        }
        motions.insert((actor, script), motion);
    }

    // A voice clip the installed packages do not hold (Timeless River's
    // event 119 names wi11901Ape) is left out, as a missing track or
    // subtitle is, instead of refusing the whole event. [U] Whether the
    // executable plays something else for it is not traced.
    let mut voices = HashMap::new();
    for name in voice_names {
        match library.read(&format!("voice/{LANGUAGE}/event/{name}.win32.scd")) {
            Ok(bytes) => {
                voices.insert(name, bytes);
            }
            Err(err) => eprintln!("event voice {name} left out: {err}"),
        }
    }
    let mut music = HashMap::new();
    music_ids.extend(id.field_bgm);
    // A track the installed packages do not hold (Olympus's event 106 names
    // music 163) is left out, as the field's music change leaves it
    // (`places.rs`), instead of refusing the whole event. [U] What the
    // executable plays for it is not traced.
    for id in music_ids {
        if let std::collections::hash_map::Entry::Vacant(e) = music.entry(id) {
            match library.read(&format!("bgm/music{id:03}.win32.scd")) {
                Ok(bytes) => {
                    e.insert(bytes);
                }
                Err(err) => eprintln!("event music {id} left out: {err}"),
            }
        }
    }

    let (mi, mo, mh) = locator(&library, &format!("msg/{LANGUAGE}/{}.bar", id.world))?;
    message_ids.sort_unstable();
    message_ids.dedup();
    let texts = hud::load_messages_optional(
        source,
        mi,
        mo,
        mh,
        &message_ids.iter().map(|&m| m as u32).collect::<Vec<_>>(),
    )?;
    // A subtitle whose text no English archive holds (tt08's event 297 names
    // 0x47d3) is left out, as the Theater's replay leaves it, instead of
    // refusing the whole event. [U] What the executable shows for it is not
    // traced.
    let mut messages: HashMap<u16, Vec<u8>> = HashMap::new();
    for (id, text) in message_ids.iter().copied().zip(texts) {
        match text {
            Some(text) => {
                messages.insert(id, text);
            }
            None => eprintln!("subtitle message {id:#x} not found; left out"),
        }
    }
    // A balloon's text (YS::WINDOW ctor FUN_1403bb0e0 -> FUN_1403ad9a0): the
    // id without bit 15 is searched in three message slots in turn: slot 0
    // (jm.bar, loaded only for the journal), slot 1 sys.bar, slot 2 the
    // world's file (FUN_14039ca10). An id found in none gets sys.bar's
    // message 0xadc, the placeholder text.
    dialog_ids.sort_unstable();
    dialog_ids.dedup();
    if !dialog_ids.is_empty() {
        let mut ids: Vec<u32> = dialog_ids.iter().map(|&m| u32::from(m & 0x7fff)).collect();
        ids.push(BALLOON_FALLBACK);
        let (si, so, sh) = locator(&library, &format!("msg/{LANGUAGE}/sys.bar"))?;
        let sys = hud::load_messages_optional(source, si, so, sh, &ids)?;
        let world = hud::load_messages_optional(source, mi, mo, mh, &ids)?;
        let fallback = sys.last().cloned().flatten();
        for ((id, s), w) in dialog_ids.iter().zip(sys).zip(world) {
            match s.or(w) {
                Some(text) => {
                    messages.insert(*id, text);
                }
                None => {
                    eprintln!(
                        "balloon message {id:#x} not found; sys {BALLOON_FALLBACK:#x} instead"
                    );
                    if let Some(text) = &fallback {
                        messages.insert(*id, text.clone());
                    }
                }
            }
        }
    }
    // se000 holds the pause list's sounds (FUN_1401dd170: bank 2 = se000).
    if !bank_numbers.contains(&0) {
        bank_numbers.push(0);
    }
    let mut banks = Vec::new();
    // The area's ambient bed (FUN_140155380: row +6 bank, +8 number) is
    // started by the field with the area, so it plays under the area's
    // events. Its bank is a long stream bank, read past the 32 MiB default.
    let ambient = ambient_bed(&mut library, &id.world, id.area);
    if let Some(bed) = ambient {
        let bank = (bed / 1000) as i16;
        if !bank_numbers.contains(&bank) {
            match library.read_limited(&format!("se/se{bank:03}.win32.scd"), AMBIENT_BANK_LIMIT) {
                Ok(bytes) => banks.push(bytes),
                Err(e) => eprintln!("Ambient bank se{bank:03} not read: {e}"),
            }
        }
    }
    // An event's own banks can be long stream banks too (Hollow Bastion's
    // event 417): they are read to the same limit as the ambient bed.
    for bank in bank_numbers {
        let path = format!("se/se{bank:03}.win32.scd");
        banks.push(
            library
                .read_limited(&path, AMBIENT_BANK_LIMIT)
                .map_err(|e| format!("{path}: {e}"))?,
        );
    }
    let definition = if theater {
        THEATER_PAUSE_DEFINITION
    } else {
        PAUSE_DEFINITION
    };
    let pause = load_pause(source, &mut library, definition)?;
    // The balloon's window art (YS::WINDOW_BALLOON, FUN_1403bb270): the
    // window SEQD of fontinfo.bar over the world message file's image.
    let window = if commands.iter().any(|c| matches!(c, Command::Dialog { .. })) {
        let info = locator(&library, &format!("msg/{LANGUAGE}/fontinfo.bar"))?;
        match hud::load_window_sheet(source, info, (mi, mo, mh)) {
            Ok(sheet) => Some(sheet),
            Err(e) => {
                eprintln!("balloon window art unavailable: {e}");
                None
            }
        }
    } else {
        None
    };
    // The event plane, and the icons with a message window or a musical's
    // button prompts (events 900..905), from one read of the font archives.
    let musical = id
        .name
        .parse::<u16>()
        .is_ok_and(|n| (900..=905).contains(&n));
    let planes: &[&[u8; 4]] = if window.is_some() || musical {
        &[b"evt\0", b"icon"]
    } else {
        &[b"evt\0"]
    };
    let mut fonts = hud::load_fonts(
        source,
        locator(&library, &format!("msg/{LANGUAGE}/fontimage.bar"))?,
        locator(&library, &format!("msg/{LANGUAGE}/fontinfo.bar"))?,
        planes,
    )
    .into_iter();
    let font = fonts.next().expect("the event plane asked for")?;
    let icons = fonts.next().and_then(Result::ok);
    let mut world_colour = |colour: u32| {
        (0u8..=18)
            .find(|&w| crate::area::world_code(w) == Some(id.world.as_str()))
            .and_then(|w| {
                let system = library.read("03system.bin").ok()?;
                hud::ftst_colour(&system, colour, w as usize).ok()
            })
    };
    let tutorial_colour = world_colour(6).unwrap_or(0x80f0_f0f0);
    let balloon_colour = world_colour(5);

    let mut pax_files = Vec::new();
    for (id, name) in effect_files {
        // A PAX the reader cannot decode leaves its effect out rather than
        // the whole event (eh_event_140 holds a texture outside the PSMT8
        // profile the DPD reader takes).
        match object_effect::read_pax_file(&mut library, &format!("event/effect/{name}.pax")) {
            Ok(pax) => pax_files.push((id, std::sync::Arc::new(pax))),
            Err(e) => eprintln!("event/effect/{name}.pax left out: {e}"),
        }
    }
    let crowds = event_crowds(&mut library, &commands, &crowd_actors, &map);
    let map_collision = match crate::area::map_collision(&map, u64::MAX) {
        Ok(w) => Some(w),
        Err(e) => {
            eprintln!("{map_name}: no map collision for the event actors: {e}");
            None
        }
    };
    // The installed SSTM's FallMax should its record not read.
    let fall_max = sstm_fall_max(&mut library).unwrap_or(16.);
    let paxes = EffectFiles {
        paxes: pax_files,
        triggers,
        crowds,
        map: crate::area::map_pax(&map, &replacements).map(std::sync::Arc::new),
        points: Vec::new(),
    };
    let texcommon = match object_effect::read_dpd_file(&mut library, "effect/texcommon.dpd") {
        Ok(dpd) => Some(dpd),
        Err(e) => {
            eprintln!("effect/texcommon.dpd unavailable: {e}");
            None
        }
    };

    // SeqLayout's files (0x3E preloads and 0x3D names, FUN_1402dae90):
    // `event/layout/<lang>/<name>.2ld`, else the language-less path. One
    // that does not load is left out with a line on stderr.
    let mut layouts = Vec::new();
    for name in event::layouts::files(&commands) {
        let found = event::layouts::paths(&name, LANGUAGE)
            .into_iter()
            .find_map(|p| locator(&library, &p).ok());
        match found.map(|(i, o, h)| menu_screen::load_with_originals(source, i, o, h)) {
            Some(Ok(menu)) => layouts.push((name, menu)),
            Some(Err(e)) => eprintln!("event layout {name} left out: {e}"),
            None => eprintln!("event layout {name} is not installed"),
        }
    }
    let summary = serde_json::json!({
        "event": "event_loaded",
        "layouts": layouts.iter().map(|(n, m)| (n.clone(), m.layout.scenes.len())).collect::<Vec<_>>(),
        "commands": commands.len(),
        "actors": actors.iter().map(|a| (a.id, a.name.clone(), a.model_name.clone(),
            a.model.parts.len(), a.model.skinning.bones.len())).collect::<Vec<_>>(),
        "motions": motions.iter().map(|((a, n), m)| (format!("{a}:{n}"),
            format!("{:?}", m.frame_window().ok()))).collect::<BTreeMap<_, _>>(),
        "voices": voices.len(),
        "music": music.keys().collect::<Vec<_>>(),
        "party": party.as_ref().map(|p| [p.player, p.second, p.third, p.high, p.keyblade, p.weapons[0], p.weapons[1], p.guest_weapon]),
        "texture_ranges": texture_ranges.iter().map(|((a, n), r)| (format!("{a}:{n}"), r.len())).collect::<BTreeMap<_, _>>(),
        "ambient": ambient,
        "messages": message_ids,
        "room_models": room.rooms.len(),
        "effect_paxes": paxes.paxes.iter().map(|(i, p)| (*i, p.name.clone(), p.elements.len())).collect::<Vec<_>>(),
        "texcommon_textures": texcommon.as_ref().map(|d| d.textures.len()),
        "motion_triggers": paxes.triggers.iter().map(|((a, n), t)| (format!("{a}:{n}"), t.iter().map(|t| (t.frame, t.id, t.parameters.clone())).collect::<Vec<_>>())).collect::<BTreeMap<_, _>>(),
    });
    Ok(Loaded {
        commands,
        room,
        actors,
        motions,
        voices,
        music,
        messages,
        banks,
        pause,
        font,
        window,
        icons,
        tutorial_colour,
        balloon_colour,
        paxes,
        texcommon,
        layouts,
        map_collision,
        fall_max,
        texture_ranges,
        ambient,
        summary,
    })
}

/// The object an actor's stand-in object is in this world (the object entry
/// lookup FUN_1403dfeb0): 0x236 and 0x23b (ACTOR_SORA) are the player's
/// object (FUN_140405190); 0x237 and 0x238 the second and third party
/// members' (FUN_1403c32e0); 0x23c the high-detail Sora (FUN_140419290);
/// see `Party`. Any other object, and
/// a stand-in the table has nothing for, stays itself. 0x23d is the
/// player's weapon and 0x23f / 0x240 the two members' (`Party`); 0x2c0 is
/// the weapon of object 0x65 (Hercules). 0x62a and 0x62b are objects 0x40b
/// and 0x40c, swapped when `DAT_142ae7d40` is 0x40b [I: taken as not, its
/// writer is not traced]. 0x319, 0x31a and 0x3ee (FUN_1403c3320) are in no
/// installed event and stay themselves.
pub(super) fn stand_in(object: u16, party: &Party) -> u16 {
    let member = match object {
        0x236 | 0x23b => party.player,
        0x237 => party.second,
        0x238 => party.third,
        0x23c => party.high,
        0x23d => party.keyblade,
        0x23f => party.weapons[0],
        0x240 => party.weapons[1],
        0x2c0 => party.guest_weapon,
        0x62a => 0x40b,
        0x62b => 0x40c,
        _ => 0,
    };
    if member != 0 { member } else { object }
}

/// The world's party for the stand-ins; an object of 0 was not found.
pub(super) struct Party {
    /// The player's object: `memt` member 3 + form in a Drive form
    /// (FUN_140405190 with the save's current form), else the member the
    /// first party byte names.
    player: u16,
    /// The second and third party bytes' members (FUN_1403c32e0).
    second: u16,
    third: u16,
    /// The high-detail Sora: member 11, or 11 + form (FUN_140419290).
    high: u16,
    /// The player's weapon object (stand-in 0x23d): the equipped Keyblade's
    /// place in the player entry's weapon set (+0x4e, FUN_1403ef8b0).
    keyblade: u16,
    /// The second and third members' weapon objects (stand-ins 0x23f and
    /// 0x240: `memt` +0x12 / +0x14, their entries' weapon sets).
    weapons: [u16; 2],
    /// Object 0x65's weapon object (stand-in 0x2c0), from its weapon set.
    guest_weapon: u16,
}

/// The Kingdom Key's item id.
const KINGDOM_KEY: u16 = 0x29;

/// `memt`'s member objects for the event's area (FUN_1403e2eb0): the rows
/// of the world and of the room's variant (arif byte +0x34).
///
/// With the room's hand-over save, the rows are tested against its story
/// flags, the party is the world's four member bytes (save +0x3534), the
/// form is the save's current one and the weapons are the equipped ones.
/// Without one (the Theater, the Cutscenes screen) every flag counts as
/// set, the party is Sora, Donald and Goofy with no form, and the weapons
/// are the Kingdom Key and each member's first [I].
pub(super) fn world_party(
    library: &mut Library,
    world: &str,
    area: u8,
    objects: &[objentry::ObjectEntry],
    save: Option<&save::data::SaveData>,
) -> Option<Party> {
    use data::member_table::NO_MEMBER;
    let world = ::area::progress::world_index(world)?;
    let system = library.read("03system.bin").ok()?;
    let table = bar::read_bar(&system).ok()?;
    let entry = |name: &[u8; 4]| {
        let e = table.entries.iter().find(|e| e.name_bytes == *name)?;
        system.get(e.offset as usize..e.offset as usize + e.size as usize)
    };
    let members = data::member_table::MemberTable::read(entry(b"memt")?).ok()?;
    let variant = entry(b"arif").map_or(0, |arif| crate::area::command_variant(arif, world, area));
    let members = members.objects(world, variant, |flag| {
        save.is_none_or(|s| {
            crate::theater::flag_in(
                s.slice(save::state::FLAGS, save::state::FLAG_WORDS * 4),
                flag,
            )
        })
    });
    // A world the save has no row for reads as the room does it
    // (`game_save::world_party`).
    let bytes = match save {
        Some(s) => {
            let mut table = [[0u8; 4]; 19];
            if let Some(row) = table.get_mut(usize::from(world)) {
                let at = save::state::PARTY_TABLE + usize::from(world) * 4;
                *row = std::array::from_fn(|k| s.u8_at(at + k));
            }
            crate::test_room::game_save::world_party(&table, world)
        }
        None => crate::test_room::game_save::ROOM_PARTY,
    };
    let member = |byte: u8| {
        if byte == NO_MEMBER {
            0
        } else {
            members.get(usize::from(byte & 0x1f)).copied().unwrap_or(0)
        }
    };
    let form = save.map_or(0, |s| usize::from(s.u8_at(save::state::CURRENT_FORM)));
    let formed = |base: usize| {
        (form != 0)
            .then(|| members.get(base + form).copied())
            .flatten()
            .filter(|&o| o != 0)
    };
    let player = formed(3).unwrap_or_else(|| member(bytes[0]));
    let high = formed(11).unwrap_or(members[11]);
    // An empty slot keeps Donald's or Goofy's object [I: what FUN_1403c32e0
    // gives an event for a member the party does not hold is not traced].
    let or_usual = |object: u16, usual: usize| if object != 0 { object } else { members[usual] };
    let (second, third) = (or_usual(member(bytes[1]), 1), or_usual(member(bytes[2]), 2));
    let items = entry(b"item").and_then(|i| data::item_table::read(i).ok());
    // An equipped weapon's object: the item's place (+4) in the weapon set
    // the holder's object entry names.
    let weapon_object = |holder: u16, item: Option<u16>| -> u16 {
        objects
            .iter()
            .find(|o| holder != 0 && o.object_id == u32::from(holder))
            .and_then(|o| {
                let set = data::weapon_entry::set(entry(b"went")?, o.neo_moveset as usize).ok()?;
                let place = item
                    .and_then(|id| items.as_ref()?.iter().find(|i| i.id == id))
                    .map_or(1, |i| i.amount);
                let object = data::weapon_entry::object_id(&set, place)
                    .or_else(|| data::weapon_entry::object_id(&set, 1))?;
                u16::try_from(object).ok()
            })
            .unwrap_or(0)
    };
    let equipped = |record: usize| {
        save.map(|s| save::state::Record::read(s, record).weapon)
            .filter(|&w| w != 0)
    };
    let keyblade = weapon_object(member(bytes[0]), equipped(0).or(Some(KINGDOM_KEY)));
    // Donald's and Goofy's records are 1 and 2; a guest's weapon is its
    // set's first [I].
    let weapons = [(bytes[1], second), (bytes[2], third)].map(|(byte, holder)| {
        let record = matches!(byte, 1 | 2).then_some(usize::from(byte));
        weapon_object(holder, record.and_then(equipped))
    });
    Some(Party {
        player,
        second,
        third,
        high,
        keyblade,
        weapons,
        guest_weapon: weapon_object(0x65, None),
    })
}

/// Largest sound bank an event reads whole, its ambient bed's or its own
/// (as `test_room::room_sound`'s SOUND_BANK_LIMIT).
const AMBIENT_BANK_LIMIT: u32 = 256 * 1024 * 1024;

/// The ambient bed of `area` in `world`: its 12soundinfo row's bank and
/// sound number as a request id (bank * 1000 + number), None without a row
/// or a bed.
fn ambient_bed(library: &mut Library, world: &str, area: u8) -> Option<u32> {
    let code = world.as_bytes().get(..2)?;
    let bytes = library.read("12soundinfo.bar").ok()?;
    let table = bar::read_bar(&bytes).ok()?;
    let entry = table.entries.iter().find(|e| e.name_bytes[..2] == *code)?;
    let start = entry.offset as usize;
    let row = bytes.get(start..start.checked_add(entry.size as usize)?)?;
    visual::footsteps::WorldInfo::read(row)?.ambient(area)
}

/// `pause.2ld`, pause definition 4 with its messages and the system font.
pub(super) fn load_pause(
    source: &ProbeSource,
    library: &mut Library,
    wanted: u16,
) -> Result<PauseSource> {
    let (pi, po, ph) = locator(library, &format!("menu/{LANGUAGE}/pause.2ld"))?;
    let layout = menu_screen::load(source, pi, po, ph)?;
    let missions = library.read("14mission.bar")?;
    let slct = bar::read_bar(&missions)?
        .entries
        .into_iter()
        .find(|e| e.entry_type == 2)
        .ok_or("pause definition table absent")?;
    let definitions = pause_definition::read(
        missions
            .get(slct.offset as usize..slct.offset as usize + slct.size as usize)
            .ok_or("pause definition table exceeds its file")?,
    )?;
    let definition = pause_definition::find(&definitions, wanted)
        .ok_or("event pause definition absent")?
        .clone();
    let (si, so, sh) = locator(library, &format!("msg/{LANGUAGE}/sys.bar"))?;
    let ids: Vec<u32> = definition.items.iter().map(|i| i.message as u32).collect();
    let texts = hud::load_messages(source, si, so, sh, &ids)?;
    let font = hud::load_system_font(
        source,
        locator(library, &format!("msg/{LANGUAGE}/fontimage.bar"))?,
        locator(library, &format!("msg/{LANGUAGE}/fontinfo.bar"))?,
    )?;
    Ok(PauseSource {
        layout,
        definition,
        texts,
        font,
    })
}
