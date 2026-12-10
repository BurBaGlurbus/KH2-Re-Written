//! 100 Acre Wood's Balloon Bounce in the room (issue #172): `Ti::MGJump`
//! (po08, `minigame/po_08.bar`). When the area's mission starts the game
//! (`minigame_room`), Sora becomes the bouncer (`ACTION_PO_JUMP_PLAYER`,
//! physics mode 0x1e) on the trampoline; the reaction slot offers Bounce
//! (565) at the timed moment; the wave schedule (MSQ2) starts the area's
//! spawn groups, whose balloons (objentries 0x664..0x667) fly as their MGIF
//! rows say; a bounce off a balloon pops it into prizes and points. The
//! camera is the game's (FUN_140546c80).
//!
//! The data are the install's: the type-0x2a entries of `po_08.bar` in file
//! order (#0 MCF2, #1 + 2·arg MGIF, #2 + 2·arg MSQ2, #9..#11 MPZ8) and the
//! area's ARD spawn sets. Not in yet: Tigger and Roo (they hop in their own
//! lanes and never touch Sora or the trampoline), the trampoline's drawing
//! ("tram" texture), and the prizes' flight (their points are counted).
use super::room_area::{AreaRes, RoomPart, RoomWorld, SceneRoot, from_world, to_world};
use super::room_spawn::spawn_model;
use super::room_state::{CameraRig, Game};
use super::{
    boss, carpet_room, drive_room, enemy_gallery, minigame_room, party_room, skateboard_room,
};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use minigame::course::{
    data::Node,
    data::{Tiaf, read_tiaf},
    math::transform_point,
    path::{NodeCache, node_local, node_tangent},
};
use minigame::pooh::objects::balloon_bounce::{
    self as bb, Balloon, BalloonRow, BounceWorld, JumpTuning, Msq2Group, Player, PlayerInput,
};
use minigame::pooh::objects::blustery_rescue::{
    self as br, RescueNear, RescueObjTuning, RescuePlayer,
};
use minigame::pooh::objects::common::{Command, ObjEvent, Who};
use minigame::pooh::{
    self,
    formats::{Mcf2, MissionRecord, RescueTuning, SliderTuning},
    games::{BlusteryRescue, HunnySlider, RescueInput, SliderInput},
    mission::Mission,
};
use player::reaction_command as rc;
use std::collections::HashMap;
use std::sync::Arc;
use visual::area_fog::{AddFogged, FogMaterial};
use visual::controller;

/// Reaction owner key of the game's offers.
pub const OWNER: u32 = 0xffff_0600;

/// What the games share with the reaction search, the field's movement and
/// the prize sprites. It goes with the room's resources, so it starts empty
/// each time the room does.
#[derive(Resource, Default)]
pub struct PoohLink {
    /// A game drives Sora.
    active: bool,
    /// The game's offer on the manager's record 1 this tick, and its taking.
    offer: Option<u16>,
    taken: bool,
    /// Balloon Bounce's flying prizes: (kind, game-space place, age, alpha
    /// with 0x80 full), for the prize sprites (drive_fx.rs,
    /// `obj/PRIZE_PO.mdlx`).
    prizes: Vec<PrizeDraw>,
}

/// A prize to draw: kind, game-space place, age, alpha (0x80 full).
pub type PrizeDraw = (u8, [f32; 3], u32, u8);

impl PoohLink {
    /// Balloon Bounce's flying prizes this tick.
    pub fn prizes(&self) -> &[PrizeDraw] {
        &self.prizes
    }

    /// The game drives Sora: the field's own movement leaves the pad alone.
    pub fn active(&self) -> bool {
        self.active
    }

    /// The game's offer on the manager's record 1 this tick.
    pub fn offer(&self) -> Option<(u16, rc::Target)> {
        self.offer.map(|c| {
            (
                c,
                rc::Target {
                    owner: OWNER,
                    ..Default::default()
                },
            )
        })
    }

    /// The offered command was taken.
    pub fn taken(&mut self) {
        self.taken = true;
    }
}

/// The voice keys the games' objects use on `Game::enemy_voice_slots`
/// (beside the battle actors' ids).
const VOICE_KEY: u64 = 0x7007_0000_0000;

/// Ask the voice banks of these objects' archives to be read
/// (enemy_assets.rs), by their objentry model names.
fn want_voices(source: &data::probe_source::ProbeSource, objects: &[u32]) {
    let Ok(mut library) = data::path_lookup::Library::open(source) else {
        return;
    };
    let Some(entries) = library
        .read("00objentry.bin")
        .ok()
        .and_then(|b| data::objentry::read(&b).ok())
    else {
        return;
    };
    for &object in objects {
        if let Some(o) = entries.iter().find(|o| o.object_id == object) {
            let model = String::from_utf8_lossy(&o.model_name)
                .trim_end_matches('\0')
                .to_string();
            super::enemy_assets::want(object, model);
        }
    }
}

/// Class vt+0xa0 -> FUN_1403dad90 -> FUN_1403ce580: line `line` of the
/// object's voice bank asked of its YS::VOICE_EE at `priority`; the room's
/// voice slots play it (FUN_1403ce260). `index` tells apart objects of one
/// kind.
fn say(game: &mut Game, object: u32, index: u64, line: u16, priority: i32) {
    let bank = game.sound_requests.enemy_voice_banks.get(&object).copied();
    let key = VOICE_KEY | u64::from(object) << 8 | index;
    let taken = bank.is_some_and(|b| {
        game.sound_requests
            .enemy_voice_slots
            .entry(key)
            .or_default()
            .request(u32::from(b) * 1000 + u32::from(line), priority)
    });
    let tick = game.tick;
    game.event(
        serde_json::json!({"event":"pooh_voice","tick":tick,"object":object,
        "line":line,"priority":priority,"bank":bank,"taken":taken}),
    );
}

/// `KH2RW_POOH_TOUR=1` (unattended): every offered Bounce is taken, and the
/// stick sways left and right (in Balloon Bounce it leans toward the
/// nearest balloon instead). [Tour setup.]
fn tour() -> bool {
    visual::env::is_set("KH2RW_POOH_TOUR")
}

struct Game8 {
    world: BounceWorld,
    player: Player,
    groups: Vec<Msq2Group>,
    /// The MGIF entry (header and 32-byte rows) and the area's ARD.
    mgif: Vec<u8>,
    ard: Vec<u8>,
    score: i32,
    /// The mission's timer, counters and script rules (the record of the
    /// area's mission BAR, `minigame::pooh::mission`).
    mission: Option<Mission>,
    /// Tigger (0x6a2) and Roo (0x6a3) hopping beside Sora
    /// (ACTION_PO_JUMP_TIGGER / _ROO), from the area's spawn sets.
    hoppers: Vec<bb::HopperState>,
    /// Each hopper's motion and the tick it started.
    hopper_motion: Vec<(u16, u64)>,
    /// Pooh's spawn (PO08_N_PO010).
    pooh_at: Option<[f32; 3]>,
    /// The `tram` picture (po_08 type 10 #0): width, height, RGBA.
    tram: Option<(u32, u32, Vec<u8>)>,
    /// The prizes popped balloons threw (FUN_140562c50): each with its
    /// balloon's place, age and radius (FUN_1404290d0).
    prizes: Vec<(minigame::pooh::objects::common::Prize, [f32; 3], f32, f32)>,
    /// The taken prizes flying in to Sora (FUN_140428af0).
    flights: Vec<minigame::pooh::objects::common::PrizeFlight>,
    over: bool,
}

#[derive(Resource, Default)]
pub struct Pooh {
    game: Option<Game8>,
    slide: Option<Slide>,
    rescue: Option<Rescue>,
    /// The minigame start this resource was built for.
    built_for: Option<u64>,
    /// Sora wears the game's player body (set here, taken off at the end).
    wearing: bool,
    models: HashMap<u32, Option<Arc<skateboard_room::PosedModel>>>,
    /// The animated objects' models and motions, read on first use.
    anim_models: HashMap<u32, Option<AnimModel>>,
    /// The game tick last seen (the animations' clock).
    clock: u64,
    /// The trampoline sheet's mesh and material once spawned.
    sheet: Option<(Handle<Mesh>, Entity)>,
}

/// The trampoline sheet (FUN_140546ab0 -> FUN_1402e1110).
#[derive(Component)]
pub struct SheetPart;

/// FUN_1402e1b40's row profile: exp(-0.0169 i^2) for i = |row - 10|.
fn sheet_profile(i: usize) -> f32 {
    (-0.0169 * (i * i) as f32).exp()
}

/// FUN_1402e1110: the rope (41 nodes, metres, FUN_1402e0cf0's depth 6 m)
/// drawn as a 21 x 41 grid: column c follows node c (its height times the
/// row profile), row r at depth (r - 10) * 6 / 20; scaled by 100
/// (DAT_1405b9520) and placed at (0, -300, 0) turned pi (FUN_140546ab0),
/// as `world_y` puts Sora on it. Each vertex is lit by its normal against
/// (0, -1, 0) times -128, clamped 0..128 (128 = full); u runs 0..1 to the
/// middle column and back, times 0.66015625 plus 0.041015625; v = r / 20.
fn sheet_mesh(nodes: &[[f32; 3]]) -> Mesh {
    use bevy::render::mesh::{Indices, PrimitiveTopology};
    const ROWS: usize = 21;
    let cols = nodes.len();
    let local = |r: usize, c: usize| {
        let n = nodes[c];
        let i = r.abs_diff(10);
        Vec3::new(n[0], n[1] * sheet_profile(i), (r as f32 - 10.) * 6. / 20.)
    };
    let mut normals = vec![Vec3::ZERO; ROWS * cols];
    for r in 0..ROWS - 1 {
        for c in 0..cols - 1 {
            let (a, b, d) = (local(r, c), local(r, c + 1), local(r + 1, c));
            let n = (d - a).cross(b - a).normalize_or_zero();
            for k in [r * cols + c, r * cols + c + 1, (r + 1) * cols + c] {
                normals[k] += n;
            }
        }
    }
    let mut positions = Vec::with_capacity(ROWS * cols);
    let mut uvs = Vec::with_capacity(ROWS * cols);
    let mut colours = Vec::with_capacity(ROWS * cols);
    let half = (cols - 1) / 2;
    for r in 0..ROWS {
        for c in 0..cols {
            let p = local(r, c);
            let game = [p.x * 100., p.y * -100. - bb::BASE, p.z * -100.];
            positions.push(from_world(game).to_array());
            let up = normals[r * cols + c].normalize_or_zero().y.abs();
            let shade = (up * 128.).clamp(0., 128.) / 128.;
            colours.push([shade, shade, shade, 1.]);
            let u = if c <= half {
                c as f32 / half as f32
            } else {
                1. - (c - half) as f32 / half as f32
            };
            uvs.push([u * 0.660_156_25 + 0.041_015_625, r as f32 / 20.]);
        }
    }
    let mut indices = Vec::new();
    for r in 0..ROWS - 1 {
        for c in 0..cols - 1 {
            let a = (r * cols + c) as u32;
            let b = a + 1;
            let d = a + cols as u32;
            let e = d + 1;
            indices.extend([a, b, d, b, e, d]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, Default::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
        .with_inserted_indices(Indices::U32(indices))
}

/// An object drawn with its motions: the model and each motion slot's
/// per-tick vertex frames (`npcs::Anim`). The 100 Acre Wood objects keep
/// their motions at their own ids (Tigger's hops 3..5, the slide Pooh's
/// leans 0x9a / 0x9b sit in those slots).
struct AnimModel {
    model: data::model_inspection::InspectionModel,
    set: (String, usize, [u8; 16]),
    anims: HashMap<u16, Option<Arc<crate::npcs::Anim>>>,
}

impl AnimModel {
    fn load(source: &data::probe_source::ProbeSource, object: u32) -> Option<Self> {
        let mut library = data::path_lookup::Library::open(source).ok()?;
        let objects = data::objentry::read(&library.read("00objentry.bin").ok()?).ok()?;
        let o = objects.iter().find(|o| o.object_id == object)?;
        let name = |b: &[u8]| {
            String::from_utf8_lossy(b)
                .trim_end_matches('\0')
                .to_string()
        };
        let found = library.find(&format!("obj/{}.mdlx", name(&o.model_name)))?;
        let mut models = data::model_inspection::read_model_at(
            source,
            found.index,
            found.ordinal,
            found.name_hash,
        )
        .ok()?;
        if models.is_empty() {
            return None;
        }
        let mut model = models.remove(0);
        model.merge_parts_by_texture();
        let set_name = name(&o.animation_name);
        let set_name = set_name.trim_end_matches(".mset");
        let set = library.find(&format!("obj/{set_name}.mset"))?;
        Some(AnimModel {
            model,
            set: (set.index.to_owned(), set.ordinal, set.name_hash),
            anims: HashMap::new(),
        })
    }

    /// The motion at slot `id`, read once.
    fn anim(
        &mut self,
        source: &data::probe_source::ProbeSource,
        id: u16,
    ) -> Option<Arc<crate::npcs::Anim>> {
        let (index, ordinal, hash) = (&self.set.0, self.set.1, self.set.2);
        let model = &self.model;
        self.anims
            .entry(id)
            .or_insert_with(|| {
                let m =
                    data::motion::read_slots_each(source, index, ordinal, hash, &[usize::from(id)])
                        .ok()?
                        .into_iter()
                        .next()
                        .flatten()?;
                crate::npcs::build_anim(model, &Arc::new(m), None)
                    .ok()
                    .map(Arc::new)
            })
            .clone()
    }
}

/// The frame of an animation `t` ticks after it started: it holds the
/// last frame or wraps to its loop start.
fn anim_frame(a: &crate::npcs::Anim, t: u32) -> usize {
    let len = a.length();
    if t < len {
        return t as usize;
    }
    let start = a.loop_start.min(len - 1);
    (start + (t - start) % (len - start).max(1)) as usize
}

/// A drawn animated object (its key in this tick's list) and one of its
/// parts.
#[derive(Component)]
pub struct AnimHolder(u64, u32);
#[derive(Component)]
pub struct AnimPart(u64, usize);

/// A drawn object: its index in the drawn list and its object entry.
#[derive(Component)]
pub struct BalloonPart(usize, u32);

/// The mission BAR's record (type 2): the timer, the counters and the
/// script rules of `game` in the start's mode (not begun).
fn mission_of(
    library: &mut data::path_lookup::Library,
    name: Option<&str>,
    game: pooh::Game,
    variant: u8,
) -> Option<Mission> {
    let mode = match variant {
        0 => pooh::Mode::First,
        1 => pooh::Mode::Story,
        _ => pooh::Mode::Free,
    };
    let bytes = library.read(&format!("msn/us/{}.bar", name?)).ok()?;
    let (_, rec) = minigame::data_entries(&bytes)
        .ok()?
        .into_iter()
        .find(|(t, _)| *t == 2)?;
    let rec = MissionRecord::read(rec).ok()?;
    Some(Mission::new(game, mode, &rec))
}

/// Hunny Slider (`Ti::MGHachimitsu`, po07): the slide along the course's
/// records, Sora placed on each record's path node with his lateral offset.
struct Slide {
    game: HunnySlider,
    tiaf: Tiaf,
    cache: NodeCache,
    /// Sora's lateral offset in the course frame (+0xe98).
    lateral: f32,
    /// The record whose background groups are on.
    groups_for: Option<usize>,
    /// The walls' distances along the frame's x this frame (left, right).
    walls: (f32, f32),
    /// The lean motion playing on Sora (FUN_14054bf10), and Pooh's and the
    /// sled's with the tick each started.
    lean: Option<u16>,
    pooh_motion: (u16, u64),
    sled_motion: (u16, u64),
    /// The course-4 drop ran (+0x208), and the motion Pooh follows with.
    dropped: bool,
    pooh_then: Option<u16>,
    /// Where Pooh (0x65e) and the sled (0x661) are drawn, game space, and
    /// Pooh's turn while he hangs from Sora's hand (scene).
    pooh: Option<[f32; 3]>,
    pooh_turn: Option<Quat>,
    sled: Option<[f32; 3]>,
    /// The honey drops (PO07_PRIZE_L/M/S): (object, place, pod kind).
    drops: Vec<(u32, [f32; 3], u8)>,
    /// The hazards (subtype 0x15 PO07_F_PO040): place, struck (+0x100).
    hazards: Vec<([f32; 3], bool)>,
    /// The gopher (MGHachimitsuGopher, MGHachimitsu +0x200) and whether
    /// Sora holds it (player +0x200).
    gopher: Option<[f32; 3]>,
    gopher_held: bool,
    /// The gopher knocked out of the hold, in its flight (FUN_140561600).
    gopher_knock: Option<minigame::pooh::objects::hunny_slider::GopherKnock>,
    /// The tick the knock started its motion 0x97 (FUN_140561600).
    gopher_knocked_at: u64,
    /// Pooh off the sled after a hit (FUN_14055d090), until saved.
    pooh_off: Option<minigame::pooh::objects::hunny_slider::PoohOff>,
    /// Pooh's place across the frame while he rides (FUN_14054cf60).
    pooh_lateral: f32,
    /// Pooh's chatter (FUN_14055e1d0) and the draws it makes.
    pooh_chatter: Option<minigame::pooh::objects::common::Chatter>,
    rng: minigame::pooh::objects::common::Rand,
    /// Sora's stun after a hit (+0xea0 = MCF2 +0x1c).
    stun: f32,
    /// The course frame's x axis last frame (the tour steers by it).
    frame_x: [f32; 3],
    offer: Option<u16>,
    over: bool,
}

/// FUN_140544690's wall rays reach ±600 from the course centre
/// (DAT_140601810 / 820); Pooh is kept 70 apart (40 + 30, FUN_14054cf60).
const SLIDE_WALL: f32 = 600.;
const SLIDE_POOH_GAP: f32 = 70.;
/// The games' player objects (the area's b_40 sets).
const PLAYER_PO06: u32 = 0x35b;
const PLAYER_PO07: u32 = 0x35c;
const PLAYER_PO08: u32 = 0x35d;
/// Balloon Bounce's Tigger and Roo (MGJumpPooh's class on objentries
/// 0x6a2 / 0x6a3).
const BOUNCE_TIGGER: u32 = 0x6a2;
const BOUNCE_POOH: u32 = 0x663;
const BOUNCE_ROO: u32 = 0x6a3;
/// Hunny Slider's honey drops (S/M/L), hazards and gopher.
const SLIDE_DROP_S: u32 = 2054;
const SLIDE_DROP_M: u32 = 2055;
const SLIDE_DROP_L: u32 = 2056;
const SLIDE_HAZARD: u32 = 0x660;
const SLIDE_GOPHER: u32 = 0x65f;
/// The object a spawned gopher carries (FUN_140552e10).
const SLIDE_GOPHER_CARRIED: u32 = 0x662;
/// The objects' collision records (mdlx BAR type 23): a hazard hits when
/// Sora's HIT sphere (PO07_PLAYER shape 2, radius 40) meets its attack
/// sphere (PO07_F_PO040 shape 6, radius 45; FUN_140544ec0 tests only those
/// within 1000); Save is offered within Pooh's reaction shape (PO07_N_PO010
/// shape 5, 200) and Grab within the gopher's (PO07_N_PO090 shape 5, 400).
/// A drop is taken within the course's MCF2 +0xc, or +0x10 while Pooh
/// rides (FUN_14054bd00); this stands in without a record.
const SLIDE_DROP_REACH: f32 = 120.;
const SLIDE_HAZARD_REACH: f32 = 40. + 45.;
const SLIDE_SAVE_REACH: f32 = 200.;
const SLIDE_GRAB_REACH: f32 = 400.;
/// MGHachimitsuPo, drawn beside Sora, and the sled under him.
const SLIDE_POOH: u32 = 0x65e;
const SLIDE_SLED: u32 = 0x661;

/// A Blustery Rescue (`Ti::MGOarashi`, po06): the camera scrolls along the
/// po_06 path (FUN_1405422b0), Sora moves in the scroll plane in
/// ACTION_PO_OARASHI's walk, takes Pooh's hand (Grab 496) and reaches Piglet
/// (Rescue 497); the tornado spots offer Wee / Giant Tornado (578 / 579).
struct Rescue {
    game: BlusteryRescue,
    path: Node,
    path_len: i32,
    tuning: RescueObjTuning,
    player: RescuePlayer,
    /// Game-space positions.
    sora: [f32; 3],
    pooh: [f32; 3],
    /// Pooh's turn while he holds Sora's hand (scene).
    pooh_turn: Option<Quat>,
    holding: bool,
    piglet: Option<[f32; 3]>,
    /// MGOarashiPiglet's drift (FUN_14055a050), set up from his MGIF row
    /// (FUN_14055aa30).
    piglet_drift: Option<br::Piglet>,
    rng: minigame::pooh::objects::common::Rand,
    /// Pooh's and Piglet's chatter (FUN_14055e1d0) and their waits (MCF2
    /// +0x100 / +0x104).
    pooh_chatter: Option<minigame::pooh::objects::common::Chatter>,
    piglet_chatter: Option<minigame::pooh::objects::common::Chatter>,
    chatter_wait: (f32, f32),
    /// [Tour setup] A Wee Tornado ran (`KH2RW_POOH_TOUR_WEE`).
    wee_done: bool,
    /// The props' hits and prizes (FUN_14055a520 / FUN_140559b60): MCF2
    /// fields, each prop's hits and whether Sora's attack touched it last
    /// frame, each object's HIT sphere (collision kind 2: radius, offset)
    /// and ATTACK sphere (kind 6, with which it breaks other props).
    prop_tuning: Option<br::PropTuning>,
    prop_hits: Vec<br::PropHits>,
    prop_touch: Vec<bool>,
    prop_sphere: HashMap<u32, (f32, [f32; 3])>,
    prop_attack: HashMap<u32, (f32, [f32; 3])>,
    /// The props' prizes in flight, and those flying in to Sora.
    ring_prizes: Vec<(minigame::pooh::objects::common::Prize, [f32; 3], f32, f32)>,
    thrown_prizes: Vec<br::ThrownPrize>,
    ring_flights: Vec<minigame::pooh::objects::common::PrizeFlight>,
    straight_flights: Vec<br::StraightFlight>,
    rescued: bool,
    /// (giant, position) of each tornado spot.
    spots: Vec<(bool, [f32; 3])>,
    /// The blown props and the balloon: (object entry, position).
    props: Vec<(u32, [f32; 3])>,
    /// MGOarashiGimObj's drift for each spot (first) and prop, from its MGIF
    /// row (FUN_140559b60); None without a row.
    spot_drift: Vec<Option<br::BlownProp>>,
    prop_drift: Vec<Option<br::BlownProp>>,
    /// FUN_140552e10's spawn table: whether each spot and prop is made yet
    /// (it is neither drawn nor offered before), the frames its spawn still
    /// waits, and its MGIF row's wait (+0x10, seconds) in frames.
    spot_seen: Vec<bool>,
    prop_seen: Vec<bool>,
    spot_wait: Vec<Option<f32>>,
    prop_wait: Vec<Option<f32>>,
    spot_delay: Vec<f32>,
    prop_delay: Vec<f32>,
    /// The Wee spot's pull: range, strength, near distance, gain (MCF2
    /// +0xc0 / +0xbc / +0xc4 / +0xc8).
    wee_pull: (f32, f32, f32, f32),
    /// The camera point last frame (the scroll moves Sora with it), and its
    /// move this frame.
    last: Option<[f32; 3]>,
    last_move: [f32; 3],
    over: bool,
}

/// MGOarashiPo, MGOarashiPiglet and the Wee / Giant tornado spots.
const RESCUE_POOH: u32 = 0x61d;
const RESCUE_PIGLET: u32 = 0x61e;
const RESCUE_WEE: u32 = 0x7ef;
const RESCUE_GIANT: u32 = 0x7f0;
/// The blown props (FUN_14055aa30's 0x65b / 0x65d / others) and the
/// balloon 0x65c.
const RESCUE_PROPS: [u32; 4] = [0x65a, 0x65b, 0x65c, 0x65d];
/// DAT_1406016e0: added to the path point for the eye (FUN_1405422b0).
const RESCUE_EYE: [f32; 3] = [0., 0., 150.];
/// The reaction shapes (mdlx BAR type 23 shape 5) of Pooh (PO06_N_PO010),
/// Piglet (PO06_N_PO030) and the Wee / Giant spots (PO06_F_PO010 / 020) are
/// all radius 200.
const RESCUE_REACH: f32 = 200.;

/// FUN_1403a8fa0: the speed a stick share asks of the worn body (its PRTY
/// walk and run speeds, in the kit's params): none without the stick, the
/// run speed from 0.8 on, else the walk speed. The engine calls the
/// action's velocity slot with a step (DAT_1405b18ec) and divides the
/// result back by it (FUN_1403b89a0), so this is the move per frame.
fn request(game: &Game, share: f32) -> f32 {
    let p = &game.params;
    if share <= 0. {
        0.
    } else if share >= 0.8 {
        p.run_speed.max(p.walk_speed)
    } else {
        p.walk_speed
    }
}
/// FUN_14055f800: Pooh taking the hand is attached to Sora at bone 0x43
/// (FUN_1403d9fe0), at no offset (FUN_14055ed70 / FUN_14055c5e0 zero his
/// local place and turn him by DAT_1406057a0 = (-pi/2, -pi/2, 0)).
const RESCUE_HAND_BONE: usize = 0x43;
/// DAT_1406057a0: Pooh's own turn under the hand (x, y, z).
const POOH_HAND_TURN: [f32; 3] = [
    -std::f32::consts::FRAC_PI_2,
    -std::f32::consts::FRAC_PI_2,
    0.,
];

/// Pooh's turn in the scene while he hangs from Sora's bone 0x43: the
/// bone's turn, then his own (`POOH_HAND_TURN`, x first). Models share the
/// scene's axes, so the game's flip cancels out. [I] The order of the
/// local turn's axes.
fn pooh_hand_turn(game: &Game) -> Option<Quat> {
    let bone = super::drive_fx::sora_bone_matrix(game, RESCUE_HAND_BONE)?;
    let (_, turn, _) = bone.to_scale_rotation_translation();
    let [x, y, z] = POOH_HAND_TURN;
    Some(turn * Quat::from_euler(EulerRot::ZYX, z, y, x)).filter(|q| q.is_finite())
}
/// The same attach point for the slide's Pooh (FUN_14055cd00).
const POOH_HAND_BONE: usize = RESCUE_HAND_BONE;
/// [I] Pooh's place beside Sora without a posed bone 0x43.
const RESCUE_HAND: [f32; 3] = [-60., 40., 0.];
/// [Tour setup] How near the camera's point Piglet must be before the tour
/// goes for him.
const RESCUE_TOUR_NEAR: f32 = 1500.;

fn load_rescue(
    source: &data::probe_source::ProbeSource,
    variant: u8,
    mission: Option<&str>,
    objects: &[::area::SpawnObject],
) -> Option<Rescue> {
    let mut library = data::path_lookup::Library::open(source).ok()?;
    let bytes = library.read("minigame/po_06.bar").ok()?;
    let entries = minigame::data_entries(&bytes).ok()?;
    let t42: Vec<&[u8]> = entries
        .iter()
        .filter(|(t, _)| *t == 0x2a)
        .map(|(_, b)| *b)
        .collect();
    let mcf2 = Mcf2::read(t42.first()?).ok()?;
    let tuning = RescueObjTuning::from_record(mcf2.records.first()?)?;
    let scroll = RescueTuning::from_mcf2(&mcf2)?;
    let path = read_tiaf(t42.get(1)?).ok()?.nodes.into_iter().next()?;
    let path_len = path.keys.len() as i32;
    // [I] Sora starts at the scroll's first point on the plane (the
    // minigame's PO06_PLAYER spawn sits at the origin).
    let first = node_local(&path, 0.);
    let start = [first[3][0], first[3][1], 0.];
    let mission = mission_of(&mut library, mission, pooh::Game::BlusteryRescue, variant)?;
    let mut game = BlusteryRescue::new(mission, scroll);
    game.begin(pooh::mission::ScoreRecord::default());
    let mgif = t42
        .get(2 + usize::from(variant))
        .map(|b| b.to_vec())
        .unwrap_or_default();
    let mut pooh = None;
    let mut piglet = None;
    let mut piglet_drift = None;
    let mut spots = Vec::new();
    let mut props = Vec::new();
    let mut spot_drift = Vec::new();
    let mut prop_drift = Vec::new();
    let mut spot_delay = Vec::new();
    let mut prop_delay = Vec::new();
    for o in objects {
        for e in &o.point.entities {
            let p = [e.position[0], e.position[1], 0.];
            match e.object {
                RESCUE_POOH => pooh = pooh.or(Some(p)),
                RESCUE_PIGLET => {
                    piglet = piglet.or(Some(p));
                    let index = o.point.entities.iter().position(|x| std::ptr::eq(x, e));
                    let row = index.and_then(|i| mgif_row(&mgif, o.set.to_le_bytes(), i));
                    if piglet_drift.is_none()
                        && let Some(row) = row
                    {
                        piglet_drift = Some(piglet_from_row(row, p, e.rotation[1], &mcf2));
                    }
                }
                RESCUE_WEE | RESCUE_GIANT => {
                    spots.push((e.object == RESCUE_GIANT, p));
                    spot_drift.push(prop_drift_of(&mgif, o, e, p, &mcf2));
                    spot_delay.push(row_delay(&mgif, o, e));
                }
                x if RESCUE_PROPS.contains(&x) => {
                    props.push((x, p));
                    prop_drift.push(prop_drift_of(&mgif, o, e, p, &mcf2));
                    prop_delay.push(row_delay(&mgif, o, e));
                }
                _ => {}
            }
        }
    }
    Some(Rescue {
        game,
        path,
        path_len,
        tuning,
        player: RescuePlayer::default(),
        sora: start,
        pooh: pooh.unwrap_or(start),
        pooh_turn: None,
        holding: false,
        piglet,
        piglet_drift,
        rng: minigame::pooh::objects::common::Rand::new(1),
        pooh_chatter: None,
        piglet_chatter: None,
        wee_done: false,
        prop_tuning: mcf2
            .records
            .first()
            .and_then(|r| br::PropTuning::from_record(r)),
        prop_hits: vec![br::PropHits::default(); prop_drift.len()],
        prop_touch: vec![false; prop_drift.len()],
        prop_sphere: prop_spheres(&mut library, data::object_collision::HIT),
        prop_attack: prop_spheres(&mut library, data::object_collision::ATTACK),
        ring_prizes: Vec::new(),
        thrown_prizes: Vec::new(),
        ring_flights: Vec::new(),
        straight_flights: Vec::new(),
        chatter_wait: (
            mcf2.f32(0, 0x100).unwrap_or(0.),
            mcf2.f32(0, 0x104).unwrap_or(0.),
        ),
        rescued: false,
        spots,
        props,
        wee_pull: (
            mcf2.f32(0, 0xc0).unwrap_or(0.),
            mcf2.f32(0, 0xbc).unwrap_or(0.),
            mcf2.f32(0, 0xc4).unwrap_or(0.),
            mcf2.f32(0, 0xc8).unwrap_or(0.),
        ),
        spot_seen: vec![false; spot_drift.len()],
        prop_seen: vec![false; prop_drift.len()],
        spot_wait: vec![None; spot_drift.len()],
        prop_wait: vec![None; prop_drift.len()],
        spot_delay,
        prop_delay,
        spot_drift,
        prop_drift,
        last: None,
        last_move: [0.; 3],
        over: false,
    })
}

/// FUN_14055aa30 for Piglet: the drift heading from the row's +6 (in
/// pi/16 steps; 0x7fff takes the ARD yaw) as (cos, -sin), the speed from
/// +8, the wobble from his offset to the spawn point (0 at the start) and
/// its rate by the row's wind kind +0xe: MCF2 +0xf0 / +0xf4 / +0xf8 times
/// pi/180 (kinds 1, 3, 5) or -pi/180 (kinds 2, 4, 6).
fn piglet_from_row(row: &[u8], pos: [f32; 3], yaw: f32, mcf2: &Mcf2) -> br::Piglet {
    let h = |o: usize| i16::from_le_bytes([row[o], row[o + 1]]);
    let a = if h(6) == 0x7fff {
        yaw
    } else {
        f32::from(h(6)) * std::f32::consts::PI * 0.0625
    };
    let deg = std::f32::consts::PI / 180.;
    let rate = match h(0xe) {
        k @ 1..=6 => {
            let off = [0xf0, 0xf4, 0xf8][(k as usize - 1) / 2];
            let v = mcf2.f32(0, off).unwrap_or(0.);
            if k % 2 == 1 { v * deg } else { -v * deg }
        }
        _ => 0.,
    };
    br::Piglet {
        seen: false,
        dir: [a.cos(), -a.sin(), 0.],
        speed: f32::from(h(8)),
        wobble: [0.; 3],
        phase: 0.,
        radius: 0.,
        rate,
        pos,
    }
}

/// The props' spheres of one collision kind (their tables' first entry of
/// it: radius and offset, game space). Every prop shape is in group 0, on
/// by default.
fn prop_spheres(
    library: &mut data::path_lookup::Library,
    kind: u8,
) -> HashMap<u32, (f32, [f32; 3])> {
    let mut out = HashMap::new();
    let Some(objects) = library
        .read("00objentry.bin")
        .ok()
        .and_then(|b| data::objentry::read(&b).ok())
    else {
        return out;
    };
    for id in RESCUE_PROPS {
        let Some(o) = objects.iter().find(|o| o.object_id == id) else {
            continue;
        };
        let name = String::from_utf8_lossy(&o.model_name)
            .trim_end_matches('\0')
            .to_string();
        let Ok(bytes) = library.read(&format!("obj/{name}.mdlx")) else {
            continue;
        };
        let hit = super::character_kit::collision_entry(&bytes)
            .and_then(|t| data::object_collision::read(t).ok())
            .and_then(|e| e.into_iter().find(|e| e.kind == kind));
        if let Some(e) = hit {
            out.insert(
                id,
                (
                    f32::from(e.radius),
                    [
                        f32::from(e.position[0]),
                        f32::from(e.position[1]),
                        f32::from(e.position[2]),
                    ],
                ),
            );
        }
    }
    out
}

/// FUN_140552e10: an MGIF row's spawn wait (+0x10, seconds) in frames
/// (DAT_140623bd4 = 60 per second); none without a row.
fn row_delay(mgif: &[u8], o: &::area::SpawnObject, e: &data::ard::Entity) -> f32 {
    o.point
        .entities
        .iter()
        .position(|x| std::ptr::eq(x, e))
        .and_then(|i| mgif_row(mgif, o.set.to_le_bytes(), i))
        .map_or(0., |row| {
            f32::from(i16::from_le_bytes([row[0x10], row[0x11]])) * 60.
        })
}

/// FUN_140552e10's spawn step for one table entry: once `due` (the
/// game's slot 5 says so) it is made at once, or after its row's wait
/// when that is 1 s or more (the wait runs only in MG +0x4c states 0 and 2
/// [U: the state in play is not traced; the wait always runs]). Returns
/// whether it exists.
fn spawn_step(
    seen: &mut bool,
    wait: &mut Option<f32>,
    delay: f32,
    due: impl FnOnce() -> bool,
) -> bool {
    if *seen {
        return true;
    }
    match wait {
        Some(w) => {
            *w -= 1.;
            if *w <= 0. {
                *seen = true;
            }
        }
        None if due() => {
            if delay >= 60. {
                *wait = Some(delay);
            } else {
                *seen = true;
            }
        }
        None => {}
    }
    *seen
}

/// A model's half size on each axis (the largest |coordinate| of its
/// posed vertices), standing in for the bounds its model object gives
/// (FUN_1405533e0 -> the model's vt+0x18) [I].
fn half_size(m: &skateboard_room::PosedModel) -> [f32; 3] {
    let mut h = [0f32; 3];
    for v in &m.pose {
        for (k, c) in v.to_array().into_iter().enumerate() {
            h[k] = h[k].max(c.abs());
        }
    }
    h
}

/// A spot's or prop's drift from its MGIF row (FUN_14055aa30: the same
/// heading, speed and wobble as Piglet's, and the bob from the row's +0x1c
/// amplitude and +0x1a period).
fn prop_drift_of(
    mgif: &[u8],
    o: &::area::SpawnObject,
    e: &data::ard::Entity,
    p: [f32; 3],
    mcf2: &Mcf2,
) -> Option<br::BlownProp> {
    let i = o.point.entities.iter().position(|x| std::ptr::eq(x, e))?;
    let row = mgif_row(mgif, o.set.to_le_bytes(), i)?;
    let g = piglet_from_row(row, p, e.rotation[1], mcf2);
    let h = |k: usize| i16::from_le_bytes([row[k], row[k + 1]]);
    Some(br::BlownProp {
        dir: g.dir,
        speed: g.speed,
        wobble: [0.; 3],
        phase: g.phase,
        radius: g.radius,
        rate: g.rate,
        bob_amp: f32::from(h(0x1c)),
        bob_period: f32::from(h(0x1a)),
        bob_t: 0.,
        bob: 0.,
        pos: p,
        weight: h(0x18),
        knock: None,
    })
}

fn load_slide(
    source: &data::probe_source::ProbeSource,
    variant: u8,
    mission: Option<&str>,
    objects: &[::area::SpawnObject],
) -> Option<Slide> {
    let mut library = data::path_lookup::Library::open(source).ok()?;
    let bytes = library.read("minigame/po_07.bar").ok()?;
    let entries = minigame::data_entries(&bytes).ok()?;
    let t42: Vec<&[u8]> = entries
        .iter()
        .filter(|(t, _)| *t == 0x2a)
        .map(|(_, b)| *b)
        .collect();
    let mcf2 = Mcf2::read(t42.first()?).ok()?;
    let tuning: Vec<SliderTuning> = (0..mcf2.records.len())
        .filter_map(|r| SliderTuning::from_mcf2(&mcf2, r))
        .collect();
    let courses = pooh::formats::read_mpop(t42.get(1)?).ok()?;
    let tiaf = read_tiaf(t42.get(2)?).ok()?;
    // The slide needs its mission: the course clear is the mission's signal.
    let mission = mission_of(&mut library, mission, pooh::Game::HunnySlider, variant)?;
    // The area's objects: the honey drops, the hazards and the gopher.
    let mut drops = Vec::new();
    let mut hazards = Vec::new();
    let mut gopher = None;
    for o in objects {
        for e in &o.point.entities {
            match e.object {
                SLIDE_DROP_L | SLIDE_DROP_M | SLIDE_DROP_S => {
                    let kind = (e.object - SLIDE_DROP_S) as u8;
                    // [I] pod kind by size: L 0, M 1, S 2 (points 10, 5, 1).
                    drops.push((e.object, e.position, 2 - kind));
                }
                SLIDE_HAZARD => hazards.push((e.position, false)),
                SLIDE_GOPHER => gopher = gopher.or(Some(e.position)),
                _ => {}
            }
        }
    }
    // FUN_140553560(k): the pods placed of each kind.
    let mut placed = [0; 3];
    for d in &drops {
        placed[usize::from(d.2)] += 1;
    }
    let mut game = HunnySlider::new(mission, courses, tuning, 0, placed);
    game.begin(pooh::mission::ScoreRecord::default());
    let cache = NodeCache::new(&tiaf);
    Some(Slide {
        game,
        tiaf,
        cache,
        lateral: 0.,
        groups_for: None,
        walls: (0., 0.),
        lean: None,
        pooh_motion: (0, 0),
        sled_motion: (0, 0),
        dropped: false,
        pooh_then: None,
        pooh: None,
        pooh_turn: None,
        sled: None,
        drops,
        hazards,
        gopher,
        gopher_held: false,
        gopher_knock: None,
        gopher_knocked_at: 0,
        pooh_off: None,
        pooh_lateral: 0.,
        pooh_chatter: None,
        rng: minigame::pooh::objects::common::Rand::new(1),
        stun: 0.,
        frame_x: [1., 0., 0.],
        offer: None,
        over: false,
    })
}

fn load(
    source: &data::probe_source::ProbeSource,
    variant: u8,
    world: u8,
    area: u8,
    mission: Option<&str>,
) -> Option<Game8> {
    let mut library = data::path_lookup::Library::open(source).ok()?;
    let bytes = library.read("minigame/po_08.bar").ok()?;
    let entries = minigame::data_entries(&bytes).ok()?;
    let t42: Vec<&[u8]> = entries
        .iter()
        .filter(|(t, _)| *t == 0x2a)
        .map(|(_, b)| *b)
        .collect();
    let arg = usize::from(variant);
    // The trampoline's texture (FUN_14055d3c0 / FUN_14055d570 bind it).
    let tram = entries
        .iter()
        .find(|(t, _)| *t == 10)
        .and_then(|(_, b)| data::tim2::read(b, 0).ok())
        .map(|p| (p.width, p.height, p.rgba));
    let tuning = JumpTuning::from_record(t42.first()?.get(0x10..)?)?;
    let mgif = t42.get(1 + 2 * arg)?.to_vec();
    let groups = bb::read_msq2(t42.get(2 + 2 * arg)?)?;
    let prizes = [
        bb::read_mpz8(t42.get(9)?)?,
        bb::read_mpz8(t42.get(10)?)?,
        bb::read_mpz8(t42.get(11)?)?,
    ];
    let code = crate::area::world_code(world)?;
    let ard = library.read(&format!("ard/us/{code}{area:02}.ard")).ok()?;
    let player = Player::enter([0., 0., 0.], &tuning);
    let mut mission = mission_of(&mut library, mission, pooh::Game::BalloonBounce, variant);
    if let Some(m) = mission.as_mut() {
        m.begin(pooh::mission::ScoreRecord::default(), &mut Vec::new());
    }
    Some(Game8 {
        world: BounceWorld::new(tuning, prizes, u32::from(variant), 1),
        player,
        groups,
        mgif,
        ard,
        score: 0,
        mission,
        hoppers: Vec::new(),
        hopper_motion: Vec::new(),
        pooh_at: None,
        tram,
        prizes: Vec::new(),
        flights: Vec::new(),
        over: false,
    })
}

/// FUN_140558300: the MGIF row of a spawn group's entity (the group name's
/// two digits and the entity's index in the group).
fn mgif_row(mgif: &[u8], name: [u8; 4], index: usize) -> Option<&[u8]> {
    let n = u32::from_le_bytes(mgif.get(8..12)?.try_into().ok()?) as usize;
    (0..n).find_map(|i| {
        let r = mgif.get(16 + 32 * i..48 + 32 * i)?;
        let idx = u16::from_le_bytes([r[4], r[5]]) as usize;
        (r[2] == name[2] && r[3] == name[3] && idx == index).then_some(r)
    })
}

/// FUN_1405537c0 → FUN_1403a5230: the named spawn sets' balloons.
fn spawn(game: &mut Game8, names: &[[u8; 4]]) -> usize {
    let Ok(table) = data::bar::read_bar(&game.ard) else {
        return 0;
    };
    let mut made = 0;
    for name in names {
        let Some(e) = table
            .entries
            .iter()
            .find(|e| e.entry_type == 12 && e.name_bytes == *name)
        else {
            continue;
        };
        let Some(bytes) = usize::try_from(e.offset)
            .ok()
            .and_then(|o| game.ard.get(o..o + e.size as usize))
        else {
            continue;
        };
        let Ok(set) = data::ard::spawn_set(bytes) else {
            continue;
        };
        for p in &set.points {
            for (i, ent) in p.entities.iter().enumerate() {
                let Some(kind) = bb::balloon_kind(ent.object) else {
                    continue;
                };
                let Some(row) = mgif_row(&game.mgif, *name, i).and_then(BalloonRow::from_mgif)
                else {
                    continue;
                };
                let b = Balloon::new(
                    kind,
                    row,
                    ent.position,
                    ent.rotation[1],
                    None,
                    None,
                    &game.world.tuning,
                );
                game.world.balloons.push(b);
                made += 1;
            }
        }
    }
    made
}

pub fn tick(
    mut pooh: ResMut<Pooh>,
    mut link: ResMut<PoohLink>,
    minigames: Res<minigame_room::MinigameLink>,
    mut game: ResMut<Game>,
    area: Option<ResMut<AreaRes>>,
    gallery: Res<enemy_gallery::EnemyGallery>,
    mut rig: ResMut<CameraRig>,
) {
    let tick = game.tick;
    pooh.clock = tick;
    let start = minigames.current().filter(|(s, _)| {
        matches!(
            s.game,
            minigame::Game::Jump | minigame::Game::Hachimitsu | minigame::Game::Oarashi
        )
    });
    let Some((start, started)) = start else {
        if std::mem::take(&mut pooh.wearing) {
            drive_room::set_outfit(&mut game, None);
        }
        link.prizes.clear();
        pooh.game = None;
        pooh.slide = None;
        pooh.rescue = None;
        pooh.built_for = None;
        link.active = false;
        link.offer = None;
        return;
    };
    let Some(mut area) = area else { return };
    // The game's player object (b_40's PO06/07/08_PLAYER, objentries
    // 0x35b / 0x35c / 0x35d) is Sora's body while it runs: its model and
    // its motions (the bounce, the slide, the walk in the wind).
    if pooh.built_for != Some(started) {
        // The objects' voice banks (their archives' voice/ records).
        want_voices(
            &gallery.source,
            match start.game {
                minigame::Game::Oarashi => &[RESCUE_POOH, RESCUE_PIGLET],
                minigame::Game::Hachimitsu => &[SLIDE_POOH, SLIDE_GOPHER],
                _ => &[BOUNCE_POOH, BOUNCE_TIGGER, BOUNCE_ROO],
            },
        );
        let body = match start.game {
            minigame::Game::Oarashi => PLAYER_PO06,
            minigame::Game::Hachimitsu => PLAYER_PO07,
            _ => PLAYER_PO08,
        };
        drive_room::set_outfit(&mut game, Some(body));
        pooh.wearing = true;
        // The body's own move set (objentry +0x4e): the kit plays by its
        // PRTY record when it is set (FUN_14040a480), as the exe's MG
        // player object does.
        let moveset = data::path_lookup::Library::open(&gallery.source)
            .ok()
            .and_then(|mut l| l.read("00objentry.bin").ok())
            .and_then(|b| data::objentry::read(&b).ok())
            .and_then(|o| {
                o.iter()
                    .find(|e| e.object_id == body)
                    .map(|e| e.neo_moveset)
            });
        game.event(
            serde_json::json!({"event":"pooh_body","tick":tick,"object":body,
            "moveset":moveset}),
        );
        // The world's party row places the members (FUN_1403e3680): the
        // 100 Acre Wood's is Sora alone, so Donald and Goofy stay out. The
        // room's first area does not pass the area change that does this.
        party_room::follow_party_table(&mut game, area.current.world);
    }
    if start.game == minigame::Game::Oarashi {
        rescue_tick(
            &mut pooh,
            &mut link,
            &mut game,
            &area,
            &gallery,
            &mut rig,
            (start, started),
        );
        return;
    }
    if start.game == minigame::Game::Hachimitsu {
        slide_tick(
            &mut pooh,
            &mut link,
            &mut game,
            &mut area,
            &gallery,
            &mut rig,
            (start, started),
        );
        return;
    }
    if pooh.built_for != Some(started) {
        pooh.built_for = Some(started);
        let name = area
            .current
            .state
            .setup
            .missions
            .first()
            .map(|(_, n)| n.clone());
        pooh.game = load(
            &gallery.source,
            start.variant,
            area.current.world,
            area.current.area,
            name.as_deref(),
        );
        if let Some(g) = pooh.game.as_mut() {
            for o in &area.current.state.objects {
                for e in &o.point.entities {
                    if e.object == BOUNCE_POOH {
                        g.pooh_at = Some(e.position);
                    }
                    let who = match e.object {
                        BOUNCE_TIGGER => bb::Hopper::Tigger,
                        BOUNCE_ROO => bb::Hopper::Roo,
                        _ => continue,
                    };
                    if g.hoppers.iter().any(|h| h.who == who) {
                        continue;
                    }
                    let h =
                        bb::HopperState::enter(who, e.position, &g.world.tuning, &mut g.world.rng);
                    g.hoppers.push(h);
                    g.hopper_motion.push((bb::HOP_FALL, tick));
                }
            }
        }
        game.event(
            serde_json::json!({"event":"balloon_bounce_start","tick":tick,"hoppers":pooh.game.as_ref().map(|g| g.hoppers.len()),
            "variant":start.variant,"loaded":pooh.game.is_some(),
            "mission":pooh.game.as_ref().is_some_and(|g| g.mission.is_some())}),
        );
    }
    let Some(g) = pooh.game.as_mut() else { return };
    if g.over {
        link.active = false;
        link.offer = None;
        return;
    }
    link.active = true;
    let [x, y, magnitude] = controller::analog(game.input_queues.pad_data.left);
    let stick = if tour() {
        // [Tour setup] The balloon nearest Sora across the play plane.
        let [px, py, _] = g.player.pos;
        let near = g.world.balloons.iter().min_by(|a, b| {
            let d = |q: &[f32; 3]| (q[0] - px).hypot(q[1] - py);
            d(&a.pos).total_cmp(&d(&b.pos))
        });
        match near {
            Some(b) => [((b.pos[0] - px) / 50.).clamp(-1., 1.), 0.],
            None => [((tick as f32) * 0.02).sin(), 0.],
        }
    } else {
        let v = Vec2::new(x, -y).normalize_or_zero() * magnitude;
        [v.x, v.y]
    };
    let bounce = std::mem::take(&mut link.taken);
    let input = PlayerInput { stick, bounce };
    let mut events = g.player.step(&input, &mut g.world);
    // Tigger and Roo (slot 7, FUN_140555490 / FUN_1405552d0) hop beside
    // Sora; their motions are not played [I: no motion player state is
    // handed in].
    let sora_at = g.player.pos;
    for (k, h) in g.hoppers.iter_mut().enumerate() {
        let (motion, since) = g.hopper_motion.get(k).copied().unwrap_or((0, tick));
        let now = bb::MotionNow {
            motion,
            time: (tick - since) as f32,
            busy: false,
        };
        for e in h.step(
            now,
            sora_at,
            &g.world.tramp,
            &g.world.tuning,
            &mut g.world.rng,
        ) {
            if let ObjEvent::Motion { motion, .. } | ObjEvent::QueueMotion { motion, .. } = e
                && let Some(m) = g.hopper_motion.get_mut(k)
            {
                *m = (motion, tick);
            }
            if let ObjEvent::Voice { line, priority, .. } = e {
                let object = if h.who == bb::Hopper::Tigger {
                    BOUNCE_TIGGER
                } else {
                    BOUNCE_ROO
                };
                say(&mut game, object, k as u64, line, priority);
            }
        }
    }
    // The wave schedule (MGJump's task, FUN_1405468b0).
    let names = g
        .world
        .mg
        .seq
        .step(&g.groups, g.world.mg.combo, &g.world.tuning);
    if !names.is_empty() {
        let made = spawn(g, &names);
        let shown: Vec<String> = names
            .iter()
            .map(|n| String::from_utf8_lossy(n).into_owned())
            .collect();
        game.event(serde_json::json!({"event":"balloon_wave","tick":tick,
            "groups":shown,"balloons":made}));
    }
    events.extend(g.world.step_objects());
    let mut offer = None;
    let mut removed = Vec::new();
    let mut mission_events = Vec::new();
    if let Some(m) = g.mission.as_mut() {
        m.tick(1, &mut mission_events);
    }
    for e in events {
        match e {
            ObjEvent::Offer(c) => {
                offer = Some(c as u16);
                if tour() && c == Command::Bounce {
                    link.taken = true;
                }
            }
            ObjEvent::Motion {
                who: Who::Player,
                motion,
                blend,
            } => {
                let gm = &mut *game;
                let played = gm.sora.player.capture_motion(motion, blend, &gm.clips);
                if !played {
                    game.event(
                        serde_json::json!({"event":"balloon_bounce_motion","tick":tick,
                        "motion":motion,"played":false}),
                    );
                }
            }
            ObjEvent::Voice {
                who: Who::Pooh,
                line,
                priority,
            } => say(&mut game, BOUNCE_POOH, 0, line, priority),
            ObjEvent::Score { counter, delta } => {
                g.score += delta;
                if let Some(m) = g.mission.as_mut() {
                    m.add(counter, delta, &mut mission_events);
                }
                game.event(
                    serde_json::json!({"event":"balloon_bounce_score","tick":tick,
                    "counter":counter,"delta":delta,"score":g.score}),
                );
            }
            ObjEvent::Signal(s) => game.world_signals.mission_signals.push((s, 0)),
            ObjEvent::Combo(c) => g.world.mg.combo = c,
            ObjEvent::Remove(Who::Object(n)) => removed.push(n),
            ObjEvent::Prizes(p) => {
                game.event(
                    serde_json::json!({"event":"balloon_bounce_prizes","tick":tick,
                    "count":p.len()}),
                );
                g.prizes
                    .extend(p.into_iter().map(|prize| (prize, prize.pos, 0., 0.)));
            }
            _ => {}
        }
    }
    // The thrown prizes fly (FUN_1404290d0). Once one may be taken the
    // player's test is asked (FUN_140429610: he must be in the object list
    // and free of +0x120 & 0x10080000, the prize's +0x28 bit 0 is set at
    // its birth); MGJumpPlayer's vt+0x198 (FUN_14054dc30) answers yes, so
    // every prize is taken as soon as it may be, wherever Sora is. Taken,
    // it scores at once through MGJump's vt+0x48 (FUN_140547ce0: [10, 5, 1]
    // by kind on counter 0, FREE only), plays its sound and flies in.
    use minigame::pooh::objects::common::{
        PRIZE_FLIGHT, PRIZE_SOUND, PRIZE_TARGET_LIFT, PrizeFlight, PrizeStep,
    };
    let target = {
        let p = g.player.pos;
        [p[0], p[1] - PRIZE_TARGET_LIFT, p[2]]
    };
    let mut taken = Vec::new();
    let mut flights = std::mem::take(&mut g.flights);
    g.prizes.retain_mut(|(prize, centre, age, radius)| {
        match prize.step(*centre, age, radius, |_| true) {
            PrizeStep::Flying => true,
            PrizeStep::Taken => {
                taken.push((prize.kind, prize.pos));
                flights.push(PrizeFlight::new(
                    prize,
                    *centre,
                    *radius,
                    target,
                    PRIZE_FLIGHT,
                ));
                false
            }
            // [U] MGJump's slot 7 (FUN_140547260) keeps a prize inside its
            // rectangle (+0x7eb0..+0x7ec0, not traced); every prize is
            // taken before this here, so it goes.
            PrizeStep::Expired => false,
        }
    });
    flights.retain_mut(|f| f.step(target));
    g.flights = flights;
    for (kind, at) in taken {
        if let Some(m) = g.mission.as_mut()
            && m.mode == pooh::Mode::Free
            && let Some(&p) = pooh::PRIZE_POINTS.get(usize::from(kind))
        {
            m.add(0, p, &mut mission_events);
        }
        game.sound_requests.sound_at.push((
            PRIZE_SOUND,
            "balloon_bounce_prize",
            from_world(at).to_array(),
        ));
        game.event(
            serde_json::json!({"event":"balloon_bounce_prize_taken","tick":tick,"kind":kind}),
        );
    }
    {
        // The prize's alpha byte (+0x16) is 0xff from its birth
        // (FUN_140412d40) and the fly-in's 255 * left / total; 0xff is the
        // drawer's 0x80 [I: the prize drawer's use of +0x16 is not read].
        link.prizes = g
            .prizes
            .iter()
            .map(|(p, _, age, _)| (p.kind, p.pos, *age as u32, 0x80))
            .chain(
                g.flights
                    .iter()
                    .map(|f| (f.kind, f.pos, 0, (u16::from(f.alpha) * 0x80 / 0xff) as u8)),
            )
            .collect();
    }
    // The mission's script rules: clear or fail ends the game.
    if let Some(m) = g.mission.as_mut() {
        m.drain(&mut mission_events);
    }
    for e in mission_events {
        match e {
            pooh::Event::MissionComplete | pooh::Event::MissionFailed => {
                g.over = true;
                game.event(serde_json::json!({"event":"balloon_bounce_end","tick":tick,
                    "outcome":format!("{e:?}"),"score":g.score}));
            }
            pooh::Event::Counter { number, value } => {
                game.event(
                    serde_json::json!({"event":"balloon_bounce_counter","tick":tick,
                    "counter":number,"value":value}),
                );
            }
            // FUN_1403fa230's 0x7b (the counter full) and the timer's 0x4a
            // go to the area's mission script too, as the slider's do: its
            // trigger 10 ends the mission on them.
            pooh::Event::Signal { signal, arg } => {
                game.world_signals.mission_signals.push((signal, arg))
            }
            _ => {}
        }
    }
    removed.sort_unstable();
    removed.dedup();
    for n in removed.into_iter().rev() {
        if n < g.world.balloons.len() {
            g.world.balloons.remove(n);
        }
    }
    link.offer = offer;
    game.sora.player.position = from_world(g.player.pos).to_array();
    // The game's camera (FUN_140546c80): ctor fov 0.27925 [I: a half
    // angle], 1900 back.
    let (eye, look) = bb::camera(g.player.pos, g.world.mg.ramp, &g.world.tuning);
    rig.extra_view = Some(boss::OverlayView {
        eye: from_world(eye),
        target: from_world(look),
        roll: 0.,
        fov: 2. * 0.279_25,
        collision: false,
        spheres: false,
    });
}

/// Hunny Slider: the slide moves on its MCF2 speed along the MPOP records;
/// each frame the course's TIAF nodes are evaluated at the slide position
/// (FUN_140558410), the record's course node sub 1 is the camera
/// (FUN_140543e00) and sub 2 the frame Sora's lateral offset is placed in
/// (FUN_140543ca0 -> FUN_140544be0).
fn slide_tick(
    pooh: &mut Pooh,
    link: &mut PoohLink,
    game: &mut Game,
    area: &mut AreaRes,
    gallery: &enemy_gallery::EnemyGallery,
    rig: &mut CameraRig,
    // The minigame start and the tick it began.
    (start, started): (minigame::Start, u64),
) {
    let tick = game.tick;
    if pooh.built_for != Some(started) {
        pooh.built_for = Some(started);
        let name = area
            .current
            .state
            .setup
            .missions
            .first()
            .map(|(_, n)| n.clone());
        pooh.slide = load_slide(
            &gallery.source,
            start.variant,
            name.as_deref(),
            &area.current.state.objects,
        );
        game.event(serde_json::json!({"event":"hunny_slider_start","tick":tick,
            "variant":start.variant,"loaded":pooh.slide.is_some(),
            "reach":pooh.slide.as_ref().map(|s| s.game.tuning.iter()
                .map(|t| [t.take_reach, t.take_reach_with_pooh, t.prize_flight]).collect::<Vec<_>>())}));
    }
    let Some(s) = pooh.slide.as_mut() else { return };
    if s.over {
        link.active = false;
        return;
    }
    link.active = true;
    let [x, y, magnitude] = controller::analog(game.input_queues.pad_data.left);
    let side = if tour() {
        // [Tour setup] Sway, but steer away from a hazard close ahead
        // (across last frame's course x axis).
        let here = s.sled.unwrap_or([0.; 3]);
        let x = s.frame_x;
        let near = s
            .hazards
            .iter()
            .filter(|h| !h.1)
            .map(|h| [h.0[0] - here[0], h.0[1] - here[1], h.0[2] - here[2]])
            .filter(|d| (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() < 900.)
            .map(|d| d[0] * x[0] + d[1] * x[1] + d[2] * x[2])
            .find(|across| across.abs() < 250.);
        // Pooh off the sled and landed: go back for him.
        let pooh = s
            .pooh_off
            .filter(|p| p.can_save())
            .map(|p| p.lateral - s.lateral);
        match (near, pooh) {
            (Some(across), _) => -across.signum(),
            (None, Some(d)) if d.abs() > 20. => d.signum(),
            _ => ((tick as f32) * 0.03).sin(),
        }
    } else {
        (Vec2::new(x, -y).normalize_or_zero() * magnitude).x
    };
    let course_before = s.game.index;
    // FUN_1405462b0: the record's background group on, groups 0..15 off
    // (FUN_140162a00 / FUN_1401629b0) at the start and on each record.
    if s.groups_for != Some(course_before) {
        s.groups_for = Some(course_before);
        if let Some(light) = s.game.courses.get(course_before).map(|c| c.light) {
            course_groups(area, game, light);
            game.event(
                serde_json::json!({"event":"hunny_slider_groups","tick":tick,
                "record":course_before,"group":light,"bg_mask":format!("{:#x}", area.bg_mask)}),
            );
        }
    }
    // Last frame's place of Sora (the sled) and Pooh.
    let sora_at = s.sled.unwrap_or([0.; 3]);
    let d3 = |a: [f32; 3], b: [f32; 3]| {
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    };
    // FUN_140544ec0 / FUN_14054c8c0: a hazard hits Sora (not stunned); a
    // held gopher takes it instead (FUN_140561600 [U]: the gopher is let go
    // here), else counter 0 -1 (MS201, in the slider), the hit motion
    // 0x0e on Sora and the sled, and Pooh, if he rides, is knocked off
    // toward the middle (FUN_14055d090 with Sora's place across, +0xe98).
    let mut sora_hit = false;
    // Pooh's lines this frame (FUN_14055d090 / FUN_14055cd00 / the chatter).
    let mut slide_voices: Vec<(u16, i32)> = Vec::new();
    if s.stun > 0. {
        s.stun -= 1.;
    } else {
        for h in s.hazards.iter_mut().filter(|h| !h.1) {
            if d3(h.0, sora_at) < SLIDE_HAZARD_REACH {
                h.1 = true;
                if std::mem::take(&mut s.gopher_held) {
                    // FUN_140561600: it leaves the hold and flies off from
                    // Sora's place, its line picked at random (FUN_14019be90(2)).
                    if let Some(t) = s
                        .game
                        .courses
                        .get(s.game.index)
                        .and_then(|c| s.game.tuning.get(usize::from(c.course).checked_sub(1)?))
                    {
                        let pick = s.rng.index(2);
                        s.gopher_knock =
                            Some(minigame::pooh::objects::hunny_slider::GopherKnock::knock(
                                s.lateral, pick, t,
                            ));
                    }
                    s.gopher_knocked_at = tick;
                    // The frames of the motion the knock plays, for the log.
                    let frames =
                        AnimModel::load(&gallery.source, SLIDE_GOPHER).and_then(|mut m| {
                            m.anim(
                                &gallery.source,
                                minigame::pooh::objects::hunny_slider::GOPHER_KNOCKED,
                            )
                            .map(|a| a.length())
                        });
                    game.event(
                        serde_json::json!({"event":"hunny_slider_gopher_lost","tick":tick,
                        "knock":s.gopher_knock.map(|g| [g.start, g.vx, g.vy]),
                        "motion_frames":frames}),
                    );
                } else {
                    sora_hit = true;
                }
                break;
            }
        }
    }
    let tuning = s.game.courses.get(s.game.index).and_then(|c| {
        s.game
            .tuning
            .get(usize::from(c.course).checked_sub(1)?)
            .copied()
    });
    if sora_hit {
        s.stun = tuning.map_or(90., |t| t.hit_stun);
        if s.pooh_off.is_none()
            && let Some(t) = tuning.as_ref()
        {
            let lateral = s.pooh_lateral;
            s.pooh_off = Some(minigame::pooh::objects::hunny_slider::PoohOff::knock(
                lateral, s.lateral, t,
            ));
            s.pooh_motion = (minigame::pooh::objects::hunny_slider::POOH_KNOCKED, tick);
            // FUN_14055d090: his line, then the off-the-sled chatter.
            if let Some((line, p)) = minigame::pooh::objects::common::pick_voice(
                &mut s.rng,
                &minigame::pooh::objects::hunny_slider::POOH_KNOCKED_VOICE,
                1.,
            ) {
                slide_voices.push((line as u16, p as i32));
            }
            s.pooh_chatter = Some(minigame::pooh::objects::common::Chatter::new(
                &minigame::pooh::objects::hunny_slider::POOH_OFF_CHATTER,
                t.chatter_min,
                t.chatter_max,
                &mut s.rng,
            ));
        }
        s.sled_motion = (minigame::pooh::objects::hunny_slider::HIT, tick);
        let gm = &mut *game;
        gm.sora.player.capture_motion(0x0e, 8., &gm.clips);
        s.lean = None;
        game.event(serde_json::json!({"event":"hunny_slider_hit","tick":tick}));
    }
    // FUN_14055c5e0: a hazard reaching Pooh on the ground pushes him
    // (+0x30 a frame for +0x34 frames). [I] His reach is Sora's (the HIT
    // and attack spheres) and the hazard is spent as Sora's is.
    if let (Some(off), Some(t), Some(at)) = (s.pooh_off.as_mut(), tuning.as_ref(), s.pooh)
        && !off.airborne
    {
        for h in s.hazards.iter_mut().filter(|h| !h.1) {
            if d3(h.0, at) < SLIDE_HAZARD_REACH && off.hit(t) {
                h.1 = true;
                game.event(serde_json::json!({"event":"hunny_slider_pooh_pushed","tick":tick}));
                break;
            }
        }
    }
    // The pods Sora reaches (FUN_140545b40 counts and scores them). The
    // prize system asks MGHachimitsuPlayer's vt+0x198 (FUN_14054bd00): none
    // while his motion is the hit (0x0e); else within the course's +0xc
    // of his place, +0x10 while Pooh rides (player +0xe88 is Pooh). From
    // course byte 7 past 250 (+0xea5, FUN_140545660) it tests the 8 points
    // at +0xf40 instead, which stay at the origin (`origin_pickup`).
    let reach = tuning.map_or(SLIDE_DROP_REACH, |t| {
        if s.pooh_off.is_none() {
            t.take_reach_with_pooh
        } else {
            t.take_reach
        }
    });
    let can_take =
        game.sora.player.motion_id(&game.clips) != minigame::pooh::objects::hunny_slider::HIT;
    let from = match s.game.courses.get(s.game.index) {
        Some(c) if minigame::pooh::objects::hunny_slider::origin_pickup(c.course, s.game.pos) => {
            [0.; 3]
        }
        _ => sora_at,
    };
    let mut prizes = Vec::new();
    s.drops.retain(|d| {
        let take = can_take && d3(d.1, from) <= reach;
        if take {
            prizes.push(d.2);
        }
        !take
    });
    // FUN_14054ca90's offers: Grab (498) on the gopher not held and in
    // reach, else Save (461) on Pooh off the sled and in reach.
    let gopher_near = !s.gopher_held
        && s.gopher_knock.is_none()
        && s.gopher.is_some_and(|g| d3(g, sora_at) < SLIDE_GRAB_REACH);
    let pooh_near = s.pooh_off.is_some_and(|p| p.can_save())
        && s.pooh.is_some_and(|p| d3(p, sora_at) < SLIDE_SAVE_REACH);
    let offer = if gopher_near {
        Some(Command::GrabGopher as u16)
    } else if pooh_near {
        Some(Command::Save as u16)
    } else {
        None
    };
    let taken = std::mem::take(&mut link.taken) || (tour() && offer.is_some());
    if let (Some(c), true) = (offer, taken) {
        game.event(serde_json::json!({"event":"hunny_slider_command","tick":tick,"command":c}));
        if c == Command::GrabGopher as u16 {
            s.gopher_held = true;
            s.gopher = None;
        } else {
            // Save (FUN_14055cd00): Pooh back at Sora's bone 0x43 in motion
            // 0, his line (0x14, or 0x15 with story flag 0x2437 [the flag is
            // not read]), and the riding chatter again. [I] The Save path
            // asking for the line is not traced.
            s.pooh_off = None;
            s.pooh_motion = (0, tick);
            slide_voices.push(minigame::pooh::objects::hunny_slider::pooh_saved_voice(
                false,
            ));
            if let Some(t) = tuning.as_ref() {
                s.pooh_chatter = Some(minigame::pooh::objects::common::Chatter::new(
                    &minigame::pooh::objects::hunny_slider::POOH_RIDE_CHATTER,
                    t.chatter_min,
                    t.chatter_max,
                    &mut s.rng,
                ));
            }
        }
    }
    s.offer = offer;
    link.offer = offer;
    let mut events = s.game.step(&SliderInput {
        frames: 1,
        sora_hit,
        pooh_hit: false,
        prizes,
    });
    s.game.mission.drain(&mut events);
    for e in events {
        match e {
            pooh::Event::MissionComplete | pooh::Event::MissionFailed => {
                s.over = true;
                game.event(serde_json::json!({"event":"hunny_slider_end","tick":tick,
                    "outcome":format!("{e:?}"),"course":s.game.index,"pos":s.game.pos}));
            }
            pooh::Event::Course(i) => {
                game.event(
                    serde_json::json!({"event":"hunny_slider_course","tick":tick,
                    "record":i,"course":s.game.courses.get(i).map(|c| c.course)}),
                );
            }
            pooh::Event::Segment { kind, arg, frames } => {
                game.event(
                    serde_json::json!({"event":"hunny_slider_segment","tick":tick,
                    "kind":kind,"arg":arg,"frames":frames}),
                );
            }
            pooh::Event::Signal { signal, arg } => {
                game.world_signals.mission_signals.push((signal, arg))
            }
            _ => {}
        }
    }
    if s.game.index != course_before {
        s.lateral = 0.;
    }
    // FUN_140543ca0 -> FUN_14054d5b0: once, on course 4 past 671
    // (DAT_1406017d8), Sora and the sled play the drop 0xad, Pooh 0xad and
    // then 0xfe.
    if !s.dropped
        && s.game
            .courses
            .get(s.game.index)
            .is_some_and(|c| c.course == 4)
        && 671. <= s.game.pos
    {
        s.dropped = true;
        let drop = minigame::pooh::objects::hunny_slider::DROP;
        let gm = &mut *game;
        gm.sora.player.capture_motion(drop, 8., &gm.clips);
        s.sled_motion = (drop, tick);
        s.pooh_motion = (drop, tick);
        s.pooh_then = Some(0xfe);
        game.event(serde_json::json!({"event":"hunny_slider_drop","tick":tick}));
    }
    let Some(course) = s.game.courses.get(s.game.index).map(|c| c.course) else {
        return;
    };
    s.cache.evaluate(&s.tiaf, s.game.pos);
    let mut play_lean = None;
    let mut pooh_landed = None;
    let mut gopher_gone = None;
    let mut hand_nan = false;
    if let Some(frame) = s.cache.world(&s.tiaf, course, 2) {
        let hit = |a: [f32; 3], b: [f32; 3]| match &game.world {
            RoomWorld::Map(w) => w
                .line_hit(from_world(a).to_array(), from_world(b).to_array())
                .map(to_world),
            _ => None,
        };
        // FUN_140544be0: the point in the frame, then onto the floor by the
        // ray from local y -100 to +100 (DAT_140601250 / DAT_1406017e0).
        let floor = |lateral: f32| {
            let p = transform_point(&frame, [lateral, 0., 0.]);
            hit(
                transform_point(&frame, [lateral, -100., 0.]),
                transform_point(&frame, [lateral, 100., 0.]),
            )
            .unwrap_or(p)
        };
        // FUN_140544690: the walls are where rays from local (0, -80, 0) to
        // (±600, -80, 0) meet the map (DAT_140601800 / 810 / 820), as
        // distances along the frame's x; a missed ray gives 0. [I] The
        // exe casts them in the frame turned to the floor's normal; this
        // uses the course frame as it is.
        let x = [frame[0][0], frame[0][1], frame[0][2]];
        s.frame_x = x;
        let along = |p: [f32; 3]| {
            let o = transform_point(&frame, [0., -80., 0.]);
            (p[0] - o[0]) * x[0] + (p[1] - o[1]) * x[1] + (p[2] - o[2]) * x[2]
        };
        let wall = |side: f32| {
            hit(
                transform_point(&frame, [0., -80., 0.]),
                transform_point(&frame, [side * SLIDE_WALL, -80., 0.]),
            )
            .map_or(0., along)
        };
        let (left, right) = (wall(-1.), wall(1.));
        // FUN_1405457f0 / FUN_140544be0: 30 inside the walls, or the middle
        // when they are closer than that. Sora's sideways speed is the
        // engine's own movement (mode 3; FUN_14054c8c0 adds his x speed):
        // the body's request for the stick's share, signed by the stick.
        let (lo, hi) = (left + 30., right - 30.);
        let before = s.lateral;
        let speed = side.signum() * request(game, side.abs());
        s.lateral = if lo <= hi {
            (s.lateral + speed).clamp(lo, hi)
        } else {
            (left + right) * 0.5
        };
        // FUN_14054bf10 (player slot 4): the lean for this frame's sideways
        // speed on Sora (the sled's and Pooh's own are not played), blend 8.
        let (lean, pooh_lean) = minigame::pooh::objects::hunny_slider::lean(s.lateral - before);
        let dropping =
            s.dropped && tick.saturating_sub(s.pooh_motion.1) < 60 && s.pooh_then.is_some();
        if s.lean != Some(lean) && !dropping {
            s.lean = Some(lean);
            play_lean = Some(lean);
            // The sled plays Sora's lean, Pooh his own (blend 8).
            s.sled_motion = (lean, tick);
            s.pooh_motion = (pooh_lean, tick);
        }
        // FUN_14054cf60: Pooh kept 70 apart, on the side with room.
        let pooh_lateral = if s.lateral + SLIDE_POOH_GAP <= hi.max(lo) {
            s.lateral + SLIDE_POOH_GAP
        } else {
            s.lateral - SLIDE_POOH_GAP
        };
        s.walls = (left, right);
        // Off the sled, Pooh keeps his own place across the course frame
        // (FUN_14055cdc0 reads it back each frame), and FUN_14054cf60 keeps
        // him and Sora inside the walls and apart.
        if let (Some(off), Some(t)) = (s.pooh_off.as_mut(), tuning.as_ref()) {
            let was = off.airborne;
            off.step(t);
            if was && !off.airborne {
                pooh_landed = Some((off.lateral, s.lateral));
            }
            s.lateral = off.place(s.lateral, lo, hi);
        }
        let here = floor(s.lateral);
        game.sora.player.position = from_world(here).to_array();
        // FUN_1403b6420 with the frame's z column, as the ride's pose.
        game.sora.player.yaw = frame[2][0].atan2(frame[2][2]);
        // Riding, Pooh is attached to Sora at bone 0x43 (FUN_14054ca90 ->
        // FUN_14055cd00 -> FUN_1403d9fe0); his place across is that point's
        // along the frame's x. [I] Without a posed bone he sits 70 beside.
        let hand = match super::drive_fx::sora_bone_finite(game, POOH_HAND_BONE) {
            Ok(p) => p,
            Err(_) => {
                hand_nan = true;
                None
            }
        };
        s.pooh_turn = hand.and_then(|_| pooh_hand_turn(game));
        match hand.map(|p| to_world(p.to_array())) {
            Some(p) => {
                s.pooh_lateral = along(p);
                s.pooh = Some(p);
            }
            None => {
                s.pooh_lateral = pooh_lateral;
                s.pooh = Some(floor(pooh_lateral));
            }
        }
        // The knocked gopher flies in the course frame from where it was
        // (FUN_140560f90: its offset across, its height up) and goes when
        // it lands (FUN_140561490), playing its motion 0x97 (drawn with
        // the animated objects).
        if let Some(g) = s.gopher_knock.as_mut() {
            if g.step() {
                let p = floor(g.start + g.offset);
                let y = [frame[1][0], frame[1][1], frame[1][2]];
                s.gopher = Some([
                    p[0] - y[0] * g.height,
                    p[1] - y[1] * g.height,
                    p[2] - y[2] * g.height,
                ]);
            } else {
                gopher_gone = Some(g.offset);
                s.gopher_knock = None;
                s.gopher = None;
            }
        }
        // Pooh off the sled is drawn at his place, his arc's height above
        // the floor (FUN_14055cfa0: -height in game y, along the frame's y).
        if let Some(off) = s.pooh_off.as_ref() {
            s.pooh_turn = None;
            let p = floor(off.lateral);
            let y = [frame[1][0], frame[1][1], frame[1][2]];
            s.pooh = Some([
                p[0] - y[0] * off.height,
                p[1] - y[1] * off.height,
                p[2] - y[2] * off.height,
            ]);
        }
        s.sled = Some(here);
    }
    // FUN_14055c450: Pooh chatters from his start; FUN_14055e040 runs it.
    if s.pooh_chatter.is_none()
        && let Some(t) = tuning.as_ref()
    {
        s.pooh_chatter = Some(minigame::pooh::objects::common::Chatter::new(
            &minigame::pooh::objects::hunny_slider::POOH_RIDE_CHATTER,
            t.chatter_min,
            t.chatter_max,
            &mut s.rng,
        ));
    }
    if let Some(c) = s.pooh_chatter.as_mut()
        && let Some((line, p)) = c.step(&mut s.rng)
    {
        slide_voices.push((line as u16, p as i32));
    }
    for (line, p) in slide_voices {
        say(game, SLIDE_POOH, 0, line, p);
    }
    if hand_nan {
        game.event(serde_json::json!({"event":"hunny_slider_hand_nan","tick":tick}));
    }
    if let Some(offset) = gopher_gone {
        game.event(
            serde_json::json!({"event":"hunny_slider_gopher_landed","tick":tick,
            "offset":offset}),
        );
    }
    if let Some((lateral, sora)) = pooh_landed {
        game.event(
            serde_json::json!({"event":"hunny_slider_pooh_landed","tick":tick,
            "lateral":lateral,"sora":sora}),
        );
    }
    if let Some(lean) = play_lean {
        let gm = &mut *game;
        gm.sora.player.capture_motion(lean, 8., &gm.clips);
    }
    if let Some(camera) = s.cache.world(&s.tiaf, course, 1) {
        // MGHachimitsu +0x68 = 60 degrees (FUN_140543f70), set with
        // FUN_14019dde0 as the escape's camera.
        rig.extra_view = Some(minigame_room::view(&camera, minigame_room::vertical(60.)));
        if tick.is_multiple_of(60) {
            game.event(serde_json::json!({"event":"hunny_slider_pose","tick":tick,
                "record":s.game.index,"pos":s.game.pos,"sora":s.sled,"walls":s.walls,"walk":game.params.walk_speed,"run":game.params.run_speed,
                "lateral":s.lateral,"pooh":s.pooh,"pooh_lateral":s.pooh_lateral,
                "hand":super::drive_fx::sora_bone(game, POOH_HAND_BONE).map(|p| p.to_array()),
                "eye":[camera[3][0],camera[3][1],camera[3][2]],
                "look":[camera[2][0],camera[2][1],camera[2][2]]}));
        }
    }
}

/// FUN_1405462b0's group loop: background group `on` shown (and its
/// collision on), every other group of 0..15 hidden. The groups' map
/// effects are not started or cleared here.
fn course_groups(area: &mut AreaRes, game: &mut Game, on: u8) {
    for bit in 0..16u8 {
        let state = bit == on;
        if state {
            area.bg_mask |= 1 << bit;
        } else {
            area.bg_mask &= !(1u64 << bit);
        }
        if let RoomWorld::Map(w) = &mut game.world {
            w.set_group(bit, state);
        }
    }
}

fn dist2(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// A Blustery Rescue's frame: the scroll (FUN_1405422b0), the camera
/// (FUN_1405422c0), Sora's walk (ACTION_PO_OARASHI), the offers
/// (FUN_14054ae70) and the used commands (FUN_14054a1e0).
fn rescue_tick(
    pooh: &mut Pooh,
    link: &mut PoohLink,
    game: &mut Game,
    area: &AreaRes,
    gallery: &enemy_gallery::EnemyGallery,
    rig: &mut CameraRig,
    // The minigame start and the tick it began.
    (start, started): (minigame::Start, u64),
) {
    let tick = game.tick;
    if pooh.built_for != Some(started) {
        pooh.built_for = Some(started);
        let name = area
            .current
            .state
            .setup
            .missions
            .first()
            .map(|(_, n)| n.clone());
        pooh.rescue = load_rescue(
            &gallery.source,
            start.variant,
            name.as_deref(),
            &area.current.state.objects,
        );
        game.event(
            serde_json::json!({"event":"blustery_rescue_start","tick":tick,
            "variant":start.variant,"loaded":pooh.rescue.is_some(),
            "pooh":pooh.rescue.as_ref().map(|r| r.pooh),
            "piglet":pooh.rescue.as_ref().and_then(|r| r.piglet),
            "spots":pooh.rescue.as_ref().map(|r| r.spots.len()),
            "waits":pooh.rescue.as_ref().map(|r| r.spot_delay.iter().chain(&r.prop_delay)
                .filter(|d| **d > 0.).count()),
            "props":pooh.rescue.as_ref().map(|r| r.props.len())}),
        );
    }
    let pooh = &mut *pooh;
    let half: HashMap<u32, [f32; 3]> = pooh
        .models
        .iter()
        .filter(|(k, _)| RESCUE_PROPS.contains(*k) || [RESCUE_WEE, RESCUE_GIANT].contains(*k))
        .filter_map(|(k, m)| m.as_ref().map(|m| (*k, half_size(m))))
        .collect();
    let Some(r) = pooh.rescue.as_mut() else {
        return;
    };
    if r.over {
        link.active = false;
        link.offer = None;
        return;
    }
    link.active = true;
    // FUN_14055e350: Pooh chatters from his start; FUN_14055e040 runs the
    // chatters (Piglet's once he is seen).
    if r.pooh_chatter.is_none() {
        let (lo, hi) = r.chatter_wait;
        r.pooh_chatter = Some(minigame::pooh::objects::common::Chatter::new(
            &br::POOH_IDLE,
            lo,
            hi,
            &mut r.rng,
        ));
    }
    let mut lines = Vec::new();
    if let Some(c) = r.pooh_chatter.as_mut()
        && let Some(l) = c.step(&mut r.rng)
    {
        lines.push((RESCUE_POOH, l));
    }
    if let Some(c) = r.piglet_chatter.as_mut()
        && !r.rescued
        && let Some(l) = c.step(&mut r.rng)
    {
        lines.push((RESCUE_PIGLET, l));
    }
    for (object, (line, p)) in lines {
        say(game, object, 0, line as u16, p as i32);
    }
    // The camera point this frame (FUN_140558710 at the scroll position).
    let mut camera = node_local(&r.path, r.game.scroll.pos);
    let point = [camera[3][0], camera[3][1], 0.];
    // The scroll carries Sora (and the held Pooh) with the screen [I].
    if let Some(last) = r.last {
        r.last_move = [point[0] - last[0], point[1] - last[1], 0.];
        for i in 0..2 {
            r.sora[i] += point[i] - last[i];
        }
    }
    r.last = Some(point);
    // The stick: toward the current goal on the tour, else the pad.
    // [Tour setup] Pooh first; then the camera's point until Piglet is in
    // view, then Piglet.
    // [Tour setup] With `KH2RW_POOH_TOUR_WEE=1`, once holding Pooh the
    // tour first goes for a Wee spot that is made, until a tornado runs.
    let wee_goal = (visual::env::is_set("KH2RW_POOH_TOUR_WEE") && r.holding && !r.wee_done)
        .then(|| {
            r.spots
                .iter()
                .zip(&r.spot_seen)
                .filter(|((giant, p), seen)| {
                    !giant && **seen && (p[0] - point[0]).hypot(p[1] - point[1]) < RESCUE_TOUR_NEAR
                })
                .map(|((_, p), _)| *p)
                .min_by(|a, b| dist2(*a, r.sora).total_cmp(&dist2(*b, r.sora)))
        })
        .flatten();
    if r.player.mode == br::MODE_WEE {
        r.wee_done = true;
    }
    // [Tour setup] With `KH2RW_POOH_TOUR_HIT=1`, holding Pooh the tour goes
    // for the nearest made honey pot not hit yet.
    let pot_goal = (visual::env::is_set("KH2RW_POOH_TOUR_HIT") && r.holding)
        .then(|| {
            r.props
                .iter()
                .enumerate()
                .filter(|(k, (o, p))| {
                    *o == br::PROP_POT
                        && r.prop_seen[*k]
                        && !r.prop_hits[*k].done
                        && r.prop_hits[*k].hits == 0
                        && (p[0] - point[0]).hypot(p[1] - point[1]) < RESCUE_TOUR_NEAR
                })
                .map(|(_, (_, p))| *p)
                .min_by(|a, b| dist2(*a, r.sora).total_cmp(&dist2(*b, r.sora)))
        })
        .flatten();
    let goal = if !r.holding {
        Some(r.pooh)
    } else if wee_goal.is_some() {
        wee_goal
    } else {
        r.piglet
            .filter(|p| (p[0] - point[0]).hypot(p[1] - point[1]) < RESCUE_TOUR_NEAR)
            .or(pot_goal)
            .or(Some(point))
    };
    // The stick's direction in the scroll plane (game y down) and share.
    let (dir, share) = if tour() {
        goal.map_or(([0.; 2], 0.), |g| {
            let d = [g[0] - r.sora[0], g[1] - r.sora[1]];
            let l = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1.);
            ([d[0] / l, d[1] / l], 1.)
        })
    } else {
        let [x, y, magnitude] = controller::analog(game.input_queues.pad_data.left);
        let v = Vec2::new(x, -y).normalize_or_zero();
        ([v.x, -v.y], magnitude.min(1.))
    };
    let speed = request(game, share);
    let wish = [dir[0] * speed, dir[1] * speed, 0.];
    // MGOarashi's slot 8 (FUN_1405427e0) makes the wish (stick x, stick y,
    // 0) in the scroll plane, and ACTION_PO_OARASHI's walk (FUN_140543480)
    // blends all of it: Sora floats up and down on the stick, at the
    // body's request (FUN_1403a8fa0).
    let (step, mode_events) = r.player.step(wish, &r.tuning);
    r.sora[0] += step[0];
    r.sora[1] += step[1];
    for e in mode_events {
        if let ObjEvent::PhysicsMode(m) = e {
            game.event(serde_json::json!({"event":"blustery_rescue_mode","tick":tick,"mode":m}));
        }
    }
    r.pooh_turn = None;
    if r.holding {
        r.pooh_turn = pooh_hand_turn(game);
        r.pooh = super::drive_fx::sora_bone(game, RESCUE_HAND_BONE)
            .map(|p| to_world(p.to_array()))
            .unwrap_or([r.sora[0] + RESCUE_HAND[0], r.sora[1] + RESCUE_HAND[1], 0.]);
    }
    // Piglet drifts over the screen once he is seen (FUN_14055a050). His
    // place on screen is FUN_140543c00's -1..1 [I: the view's 4:3
    // aspect], the scroll is the camera's move this frame (FUN_140543370).
    if let Some(d) = r.piglet_drift.as_mut()
        && !r.rescued
    {
        let mut cam = node_local(&r.path, r.game.scroll.pos);
        for i in 0..3 {
            cam[3][i] += RESCUE_EYE[i];
        }
        let rel = [
            d.pos[0] - cam[3][0],
            d.pos[1] - cam[3][1],
            d.pos[2] - cam[3][2],
        ];
        let along = |k: usize| rel[0] * cam[k][0] + rel[1] * cam[k][1] + rel[2] * cam[k][2];
        let depth = along(2).max(1.);
        let tv = (minigame_room::vertical(40.) * 0.5).tan();
        let screen = [along(0) / (depth * tv * 4. / 3.), along(1) / (depth * tv)];
        let scroll = r.last_move;
        let was = d.seen;
        let events = d.step(screen, scroll, &mut r.rng);
        r.piglet = Some(d.pos);
        // FUN_14055a050: seen, Piglet says a line and chatters after.
        for e in events {
            if let ObjEvent::Voice { line, priority, .. } = e {
                say(game, RESCUE_PIGLET, 0, line, priority);
            }
        }
        if !was && d.seen {
            let (lo, hi) = r.chatter_wait;
            r.piglet_chatter = Some(minigame::pooh::objects::common::Chatter::new(
                &br::PIGLET_SEEN,
                lo,
                hi,
                &mut r.rng,
            ));
        }
    }
    // The spots and the blown props are made by the spawn table
    // (FUN_140552e10) when MGOarashi's slot 5 (FUN_140543450) says so: the
    // game has begun (+0x54) and the object's bounds, turned by its yaw and
    // placed at its point (FUN_140549850), are inside the view
    // (FUN_140185f90: not all eight corners beyond one clip plane).
    // [I] The view is the camera's with a 4:3 aspect and no far plane; the
    // bounds are the posed model's (yaw not applied, half sizes on each
    // axis); entries linked to another (+0x30, made after it sets 0x20)
    // are not read. Once made they drift and bob (FUN_140559b60).
    let view = node_local(&r.path, r.game.scroll.pos);
    let eye = [
        view[3][0] + RESCUE_EYE[0],
        view[3][1] + RESCUE_EYE[1],
        view[3][2] + RESCUE_EYE[2],
    ];
    let tv = (minigame_room::vertical(40.) * 0.5).tan();
    let in_view = |p: [f32; 3], h: [f32; 3]| {
        let mut all = 0x3fu8;
        for c in 0..8 {
            let q = [
                p[0] + if c & 1 == 0 { -h[0] } else { h[0] },
                p[1] + if c & 2 == 0 { -h[1] } else { h[1] },
                p[2] + if c & 4 == 0 { -h[2] } else { h[2] },
            ];
            let rel = [q[0] - eye[0], q[1] - eye[1], q[2] - eye[2]];
            let along = |k: usize| rel[0] * view[k][0] + rel[1] * view[k][1] + rel[2] * view[k][2];
            let (x, y, w) = (along(0) / (tv * 4. / 3.), along(1) / tv, along(2));
            let mut code = 0u8;
            if x > w {
                code |= 1;
            }
            if x < -w {
                code |= 2;
            }
            if y > w {
                code |= 4;
            }
            if y < -w {
                code |= 8;
            }
            if w < 1. {
                code |= 0x20;
            }
            all &= code;
        }
        all == 0
    };
    let scroll_x = r.last_move[0];
    for (k, d) in r.spot_drift.iter_mut().enumerate() {
        let (giant, at) = r.spots[k];
        let h = half
            .get(&if giant { RESCUE_GIANT } else { RESCUE_WEE })
            .copied()
            .unwrap_or_default();
        let made = spawn_step(
            &mut r.spot_seen[k],
            &mut r.spot_wait[k],
            r.spot_delay[k],
            || in_view(at, h),
        );
        if made && let Some(d) = d.as_mut() {
            d.step(scroll_x);
            r.spots[k].1 = d.pos;
        }
    }
    // FUN_140543380 -> FUN_14055bdb0: while Sora is in the Wee tornado
    // (FUN_14054b390 == 2, mode 0x37) each prop is pulled toward the Wee
    // spot nearest Sora (MGOarashi +0x148): within the spot's range +0xd80,
    // dir * +0xd84 * clamp((distance - +0xd88) * +0xd8c, -1, 1), on the
    // scroll plane. The spot's fields are MCF2 +0xc0 / +0xbc / +0xc4 / +0xc8
    // (FUN_14055aa30).
    let wee = (r.player.mode == br::MODE_WEE)
        .then(|| {
            r.spots
                .iter()
                .zip(&r.spot_seen)
                .filter(|((giant, _), seen)| !giant && **seen)
                .map(|((_, p), _)| *p)
                .min_by(|a, b| dist2(*a, r.sora).total_cmp(&dist2(*b, r.sora)))
        })
        .flatten();
    let pull = r.wee_pull;
    let mut pulled = 0;
    let mut knock_ends = Vec::new();
    for (k, d) in r.prop_drift.iter_mut().enumerate() {
        let (object, at) = r.props[k];
        let h = half.get(&object).copied().unwrap_or_default();
        let made = spawn_step(
            &mut r.prop_seen[k],
            &mut r.prop_wait[k],
            r.prop_delay[k],
            || in_view(at, h),
        );
        if made && let Some(d) = d.as_mut() {
            let sliding = d.knock.is_some_and(|k| k.sliding());
            d.step(scroll_x);
            if sliding && !d.knock.is_some_and(|k| k.sliding()) {
                knock_ends.push((k, d.pos));
            }
            if let Some(spot) = wee {
                let v = [spot[0] - d.pos[0], spot[1] - d.pos[1]];
                let dist = (v[0] * v[0] + v[1] * v[1]).sqrt();
                let (range, strength, near, gain) = pull;
                if dist > 0. && (range == 0. || dist < range) {
                    let f = ((dist - near) * gain).clamp(-1., 1.);
                    d.pos[0] += v[0] / dist * strength * f;
                    d.pos[1] += v[1] / dist * strength * f;
                    pulled += 1;
                }
            }
            r.props[k].1 = d.pos;
        }
    }
    for (k, at) in knock_ends {
        game.event(
            serde_json::json!({"event":"blustery_rescue_prop_knock_end","tick":tick,
            "index":k,"at":at}),
        );
    }
    if pulled > 0 && tick.is_multiple_of(10) {
        game.event(
            serde_json::json!({"event":"blustery_rescue_wee_pull","tick":tick,
            "props":pulled,"pull":[pull.0,pull.1,pull.2,pull.3]}),
        );
    }
    // Sora's attack on the props (FUN_14055a520 through the collision
    // system): PO06_PLAYER's attack spheres (collision kind 6) sit on bone
    // 0x43, where Pooh is held: group 3 (80), group 1 (150), group 2 (400).
    // [I] Which state turns which group on is not traced (no motion of the
    // body's kit names them): here 80 while Sora holds Pooh, 150 in the Wee
    // tornado, 400 in the Giant, none otherwise. A hit counts when the
    // spheres first touch [I: FUN_1404111c0's once-per-attack rule is not
    // read]. Each hit pushes the prop (FUN_1403d4960, `br::PropKnock`).
    let mut prize_points = Vec::new();
    if let Some(t) = r.prop_tuning {
        let mode = r.player.mode;
        let attack = match mode {
            br::MODE_WEE => Some(150.),
            br::MODE_GIANT => Some(400.),
            _ if r.holding => Some(80.),
            _ => None,
        };
        let hand = r.pooh;
        let mut rings = Vec::new();
        let mut thrown = Vec::new();
        for k in 0..r.props.len() {
            let (object, at) = r.props[k];
            if !r.prop_seen[k] || r.prop_hits[k].done {
                r.prop_touch[k] = false;
                continue;
            }
            let (radius, off) = r.prop_sphere.get(&object).copied().unwrap_or((0., [0.; 3]));
            let centre = [at[0] + off[0], at[1] + off[1], at[2] + off[2]];
            let touch = attack.is_some_and(|a| dist2(centre, hand) < a + radius);
            if touch && !r.prop_touch[k] {
                let knock = br::PropKnock::new(object, at, r.sora, &t);
                if let Some(d) = r.prop_drift[k].as_mut() {
                    d.knock = knock;
                }
                game.event(
                    serde_json::json!({"event":"blustery_rescue_prop_knock","tick":tick,
                    "index":k,"at":at,"knock":knock.map(|k| [k.dir[0], k.dir[1], k.speed])}),
                );
                for out in r.prop_hits[k].hit(object, r.holding, mode, at, &t) {
                    let what = match &out {
                        br::PropHit::Knocked => "knocked",
                        br::PropHit::Broken => "broken",
                        br::PropHit::Ring(_) => "ring",
                    };
                    game.event(
                        serde_json::json!({"event":"blustery_rescue_prop_hit","tick":tick,
                        "object":object,"index":k,"hits":r.prop_hits[k].hits,"outcome":what}),
                    );
                    if let br::PropHit::Ring(p) = out {
                        rings.extend(p.into_iter().map(|p| (p, at, 0., 0.)));
                    }
                }
            }
            r.prop_touch[k] = touch;
            // FUN_140559b60: each timer that runs out throws a burst from
            // the prop (FUN_14055baf0: its place, z = 0).
            for _ in 0..r.prop_hits[k].step() {
                thrown.extend(br::ThrownPrize::burst([at[0], at[1], 0.], &t));
            }
        }
        // The props on each other (FUN_14055a520's other branch): a prop's
        // ATTACK sphere (0x65a's and 0x65b's; the pot and the balloon have
        // none) on another's HIT sphere breaks the victim when neither
        // slides and the attacker is not the lighter; the victim is pushed
        // away from it. The spots (+0xdd0 0 / 1) take no part. [I] The
        // order the collision system hands the pairs over is not read: here
        // by attacker, then victim, in table order, so of two equal props
        // the first breaks the second, which is then sliding.
        let centre_of = |spheres: &HashMap<u32, (f32, [f32; 3])>, object: u32, at: [f32; 3]| {
            let (radius, off) = spheres.get(&object).copied()?;
            Some((radius, [at[0] + off[0], at[1] + off[1], at[2] + off[2]]))
        };
        for a in 0..r.props.len() {
            let (attacker, a_at) = r.props[a];
            if !r.prop_seen[a] || r.prop_hits[a].done {
                continue;
            }
            let Some((a_radius, a_centre)) = centre_of(&r.prop_attack, attacker, a_at) else {
                continue;
            };
            for v in 0..r.props.len() {
                let (victim, v_at) = r.props[v];
                if v == a || !r.prop_seen[v] || r.prop_hits[v].done {
                    continue;
                }
                let Some((v_radius, v_centre)) = centre_of(&r.prop_sphere, victim, v_at) else {
                    continue;
                };
                if a_radius + v_radius <= dist2(a_centre, v_centre) {
                    continue;
                }
                let (Some(ad), Some(vd)) = (r.prop_drift[a].as_ref(), r.prop_drift[v].as_ref())
                else {
                    continue;
                };
                let sliding =
                    ad.knock.is_some_and(|k| k.sliding()) || vd.knock.is_some_and(|k| k.sliding());
                if !br::prop_breaks_prop(vd.weight, ad.weight, sliding) {
                    continue;
                }
                let weights = [vd.weight, ad.weight];
                let knock = br::PropKnock::bumped(victim, v_at, a_at, &t);
                if let Some(d) = r.prop_drift[v].as_mut() {
                    d.knock = Some(knock);
                }
                r.prop_hits[v].done = true;
                game.event(
                    serde_json::json!({"event":"blustery_rescue_prop_bump","tick":tick,
                    "index":v,"object":victim,"by":a,"by_object":attacker,
                    "weights":weights,"knock":[knock.dir[0],knock.dir[1],knock.speed]}),
                );
            }
        }
        r.ring_prizes.extend(rings);
        r.thrown_prizes.extend(thrown);
        // The prizes fly and drift with the scroll (MGOarashi +0x130). Once
        // they may be taken MGOarashiPlayer's vt+0x198 (FUN_14054a3e0) asks:
        // within MCF2 +0x1c of Sora holding Pooh, +0x20 not. Taken, a prize
        // scores 10 / 5 / 1 by kind on counter 0 (MGOarashi's vt+0x48,
        // FUN_140543730), plays its sound and flies in over MCF2 +0x24
        // frames (FUN_14042a6c0 at the start). Expired, it stays while it is
        // in the view (slot 7, FUN_140542aa0).
        use minigame::pooh::objects::common::{
            PRIZE_SOUND, PRIZE_TARGET_LIFT, PrizeFlight, PrizeStep,
        };
        let scroll = r.last_move;
        let sora = r.sora;
        let reach = if r.holding { t.reach_holding } else { t.reach };
        let near = |p: [f32; 3]| dist2(p, sora) <= reach;
        let target = [sora[0], sora[1] - PRIZE_TARGET_LIFT, sora[2]];
        let mut taken = Vec::new();
        let mut ring_flights = std::mem::take(&mut r.ring_flights);
        let mut straight = std::mem::take(&mut r.straight_flights);
        r.ring_prizes.retain_mut(|(prize, centre, age, radius)| {
            for i in 0..3 {
                centre[i] += scroll[i];
            }
            match prize.step(*centre, age, radius, near) {
                PrizeStep::Flying => true,
                PrizeStep::Taken => {
                    taken.push((prize.kind, prize.pos));
                    ring_flights.push(PrizeFlight::new(prize, *centre, *radius, target, t.flight));
                    false
                }
                PrizeStep::Expired => in_view(prize.pos, [0.; 3]),
            }
        });
        r.thrown_prizes.retain_mut(|p| match p.step(scroll, near) {
            PrizeStep::Flying => true,
            PrizeStep::Taken => {
                taken.push((p.kind, p.pos));
                straight.push(br::StraightFlight::new(p.kind, p.pos, target, t.flight));
                false
            }
            PrizeStep::Expired => in_view(p.pos, [0.; 3]),
        });
        ring_flights.retain_mut(|f| f.step(target));
        straight.retain_mut(|f| f.step(target));
        r.ring_flights = ring_flights;
        r.straight_flights = straight;
        for (kind, at) in taken {
            if let Some(&p) = pooh::PRIZE_POINTS.get(usize::from(kind)) {
                prize_points.push(p);
            }
            game.sound_requests.sound_at.push((
                PRIZE_SOUND,
                "blustery_rescue_prize",
                from_world(at).to_array(),
            ));
            game.event(
                serde_json::json!({"event":"blustery_rescue_prize_taken","tick":tick,"kind":kind}),
            );
        }
        {
            let scale = |a: u8| (u16::from(a) * 0x80 / 0xff) as u8;
            link.prizes = r
                .ring_prizes
                .iter()
                .map(|(p, _, age, _)| (p.kind, p.pos, *age as u32, 0x80))
                .chain(
                    r.thrown_prizes
                        .iter()
                        .map(|p| (p.kind, p.pos, p.age as u32, 0x80)),
                )
                .chain(
                    r.ring_flights
                        .iter()
                        .map(|f| (f.kind, f.pos, 0, scale(f.alpha))),
                )
                .chain(
                    r.straight_flights
                        .iter()
                        .map(|f| (f.kind, f.pos, 0, scale(f.alpha))),
                )
                .collect();
        }
    }
    // The offers (FUN_14054ae70).
    let near_spot = |giant: bool| {
        r.spots
            .iter()
            .zip(&r.spot_seen)
            .filter(|((g, _), seen)| *g == giant && **seen)
            .map(|((_, p), _)| dist2(*p, r.sora))
            .fold(None, |a: Option<f32>, d| Some(a.map_or(d, |a| a.min(d))))
            .map(|d| (d, RESCUE_REACH))
    };
    let near = RescueNear {
        piglet: r
            .piglet
            .filter(|_| !r.rescued)
            .map(|p| (dist2(p, r.sora), RESCUE_REACH)),
        pooh: Some((dist2(r.pooh, r.sora), RESCUE_REACH)),
        holding: r.holding,
        wee: near_spot(false),
        giant: near_spot(true),
    };
    let offers = r.player.offers(&near);
    // Rescue and Grab come first; the tornadoes after.
    let offer = offers.first().copied();
    let mut message = None;
    let taken = std::mem::take(&mut link.taken)
        || (tour() && matches!(offer, Some(Command::GrabPooh | Command::Rescue)))
        // [Tour setup] `KH2RW_POOH_TOUR_WEE=1` also takes the Wee Tornado.
        || (tour()
            && visual::env::is_set("KH2RW_POOH_TOUR_WEE")
            && offer == Some(Command::WeeTornado));
    if let (Some(cmd), true) = (offer, taken) {
        game.event(
            serde_json::json!({"event":"blustery_rescue_command","tick":tick,
            "command":cmd as u16}),
        );
        for e in r.player.on_command(cmd, &r.tuning, false) {
            match e {
                ObjEvent::Voice {
                    who,
                    line,
                    priority,
                } => {
                    let object = if who == Who::Piglet {
                        RESCUE_PIGLET
                    } else {
                        RESCUE_POOH
                    };
                    say(game, object, 0, line, priority);
                }
                ObjEvent::Signal(_) => message = Some(0x1f1),
                ObjEvent::Effect { id, .. } => game.event(
                    serde_json::json!({"event":"blustery_rescue_effect","tick":tick,"id":id}),
                ),
                _ => {}
            }
        }
        match cmd {
            Command::GrabPooh => {
                r.holding = true;
                message = Some(0x1f0);
                // FUN_14055f800 registers his chatter anew.
                let (lo, hi) = r.chatter_wait;
                r.pooh_chatter = Some(minigame::pooh::objects::common::Chatter::new(
                    &br::POOH_IDLE,
                    lo,
                    hi,
                    &mut r.rng,
                ));
            }
            Command::Rescue => r.rescued = true,
            _ => {}
        }
    }
    link.offer = offer.map(|c| c as u16);
    let ahead_at = r.game.scroll.look_ahead();
    let mut events = r.game.step(&RescueInput {
        frames: 1,
        message,
        here: node_tangent(&r.path, r.game.scroll.pos)[1],
        ahead: node_tangent(&r.path, ahead_at)[1],
        path_len: r.path_len,
        ..RescueInput::default()
    });
    for p in prize_points {
        r.game.mission.add(0, p, &mut events);
    }
    r.game.mission.drain(&mut events);
    for e in events {
        match e {
            pooh::Event::MissionComplete | pooh::Event::MissionFailed => {
                r.over = true;
                game.event(
                    serde_json::json!({"event":"blustery_rescue_end","tick":tick,
                    "outcome":format!("{e:?}"),"scroll":r.game.scroll.pos}),
                );
            }
            pooh::Event::Signal { signal, arg } => {
                game.world_signals.mission_signals.push((signal, arg))
            }
            _ => {}
        }
    }
    game.sora.player.position = from_world(r.sora).to_array();
    // FUN_1405422c0: the path matrix with the eye offset; FOV +0x80
    // (40 degrees) through FUN_14019dde0 as the other games' cameras.
    for i in 0..3 {
        camera[3][i] += RESCUE_EYE[i];
    }
    rig.extra_view = Some(minigame_room::view(&camera, minigame_room::vertical(40.)));
    if tick.is_multiple_of(120) {
        game.event(
            serde_json::json!({"event":"blustery_rescue_pose","tick":tick,
            "scroll":r.game.scroll.pos,"speed":r.game.scroll.speed,"sora":r.sora,"walk":game.params.walk_speed,"run":game.params.run_speed,
            "pooh":r.pooh,"holding":r.holding,"eye":[camera[3][0],camera[3][1],camera[3][2]],
            "hand":super::drive_fx::sora_bone(game, RESCUE_HAND_BONE).map(|p| p.to_array()),
            "hit_hand":super::drive_fx::sora_hit_bone(game, RESCUE_HAND_BONE).map(|p| p.to_array())}),
        );
    }
}

/// `present`'s system parameters.
#[derive(SystemParam)]
pub struct PresentParams<'w, 's> {
    commands: Commands<'w, 's>,
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<FogMaterial>>,
    images: ResMut<'w, Assets<Image>>,
    pooh: ResMut<'w, Pooh>,
    gallery: Res<'w, enemy_gallery::EnemyGallery>,
    root: Option<Res<'w, SceneRoot>>,
    parts:
        Query<'w, 's, (Entity, &'static BalloonPart, &'static mut Transform), Without<AnimHolder>>,
    holders:
        Query<'w, 's, (Entity, &'static AnimHolder, &'static mut Transform), Without<BalloonPart>>,
    anim_parts: Query<'w, 's, (&'static AnimPart, &'static Mesh3d)>,
}

/// Draws the balloons where the game has them.
pub fn present(params: PresentParams) {
    let PresentParams {
        mut commands,
        mut meshes,
        mut materials,
        mut images,
        mut pooh,
        gallery,
        root,
        mut parts,
        mut holders,
        anim_parts,
    } = params;
    let Some(root) = root else { return };
    // (object entry, game-space position) of each drawn object.
    let mut balloons: Vec<(u32, [f32; 3])> = pooh
        .game
        .as_ref()
        .map(|g| {
            g.world
                .balloons
                .iter()
                .map(|b| {
                    (
                        [0x666, 0x665, 0x664, 0x667][usize::from(b.kind).min(3)],
                        b.pos,
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    // (key, object, game-space position, motion, ticks since it started)
    // of each animated object.
    let mut animated: Vec<(u64, u32, [f32; 3], u16, u32)> = Vec::new();
    let now = pooh.clock;
    // FUN_14054d5b0: Pooh follows his drop (0xad) with 0xfe when it ends.
    {
        let pooh = &mut *pooh;
        if let Some(s) = pooh.slide.as_mut()
            && let Some(next) = s.pooh_then
            && let Some(Some(am)) = pooh.anim_models.get_mut(&SLIDE_POOH)
            && let Some(a) = am.anim(&gallery.source, s.pooh_motion.0)
            && now.saturating_sub(s.pooh_motion.1) >= u64::from(a.length())
        {
            s.pooh_motion = (next, now);
            s.pooh_then = None;
        }
    }
    if let Some(g) = pooh.game.as_ref() {
        for (k, h) in g.hoppers.iter().enumerate() {
            let object = if h.who == bb::Hopper::Tigger {
                BOUNCE_TIGGER
            } else {
                BOUNCE_ROO
            };
            let (m, since) = g.hopper_motion.get(k).copied().unwrap_or((0, now));
            animated.push((k as u64, object, h.pos, m, now.saturating_sub(since) as u32));
        }
        // [I] Pooh (MGJumpPooh 0x663) stands at his spawn in motion 0: his
        // own bounces (FUN_140555920's launch) are not run.
        if let Some(p) = g.pooh_at {
            animated.push((5, BOUNCE_POOH, p, 0, now as u32));
        }
    }
    // Nothing in the gopher's class (MGHachimitsuGopher's table) sets a
    // motion before the knock: the object step (FUN_1403d3730,
    // FUN_1403b4460) plays the one it was made with, [I] motion 0 as for
    // every object made, and so for the object it carries. A model
    // without that motion is drawn still.
    let standing = pooh.slide.as_ref().is_some_and(|s| s.gopher.is_some());
    let gopher_still = [SLIDE_GOPHER, SLIDE_GOPHER_CARRIED].map(|object| {
        !standing
            || pooh
                .anim_models
                .entry(object)
                .or_insert_with(|| AnimModel::load(&gallery.source, object))
                .as_mut()
                .and_then(|am| am.anim(&gallery.source, 0))
                .is_none()
    });
    if let Some(s) = pooh.slide.as_ref() {
        if let Some(p) = s.pooh {
            let (m, since) = s.pooh_motion;
            animated.push((10, SLIDE_POOH, p, m, now.saturating_sub(since) as u32));
        }
        if let Some(p) = s.sled {
            let (m, since) = s.sled_motion;
            animated.push((11, SLIDE_SLED, p, m, now.saturating_sub(since) as u32));
        }
        // FUN_140561600 starts the knocked gopher's motion 0x97; until then
        // it plays its first motion (`gopher_still` above).
        match (s.gopher, s.gopher_knock.is_some()) {
            (Some(p), true) => animated.push((
                12,
                SLIDE_GOPHER,
                p,
                minigame::pooh::objects::hunny_slider::GOPHER_KNOCKED,
                now.saturating_sub(s.gopher_knocked_at) as u32,
            )),
            // FUN_140552e10 gives each gopher it spawns a 0x662 attached
            // at its origin (FUN_1403d9fe0, bone 0x4000) as the object it
            // carries (+0xd80, FUN_140561850); the knock destroys it.
            (Some(p), false) => {
                for (key, object, still) in [
                    (12, SLIDE_GOPHER, gopher_still[0]),
                    (13, SLIDE_GOPHER_CARRIED, gopher_still[1]),
                ] {
                    if still {
                        balloons.push((object, p));
                    } else {
                        animated.push((key, object, p, 0, now as u32));
                    }
                }
            }
            (None, _) => {}
        }
        for h in &s.hazards {
            balloons.push((SLIDE_HAZARD, h.0));
        }
        // Only the drops near Sora are drawn (there are hundreds).
        let here = s.sled.unwrap_or([0.; 3]);
        for d in &s.drops {
            let far =
                (d.1[0] - here[0]).abs() + (d.1[1] - here[1]).abs() + (d.1[2] - here[2]).abs();
            if far < 6000. {
                balloons.push((d.0, d.1));
            }
        }
    }
    if let Some(r) = pooh.rescue.as_ref() {
        balloons.push((RESCUE_POOH, r.pooh));
        balloons.extend(r.piglet.map(|p| (RESCUE_PIGLET, p)));
        for (&(giant, p), _) in r.spots.iter().zip(&r.spot_seen).filter(|(_, s)| **s) {
            balloons.push((if giant { RESCUE_GIANT } else { RESCUE_WEE }, p));
        }
        balloons.extend(
            r.props
                .iter()
                .zip(r.prop_seen.iter().zip(&r.prop_hits))
                .zip(&r.prop_drift)
                .filter(|((_, (s, h)), d)| {
                    // A broken prop goes once its slide is over (FUN_140559b60).
                    **s && (!h.done
                        || d.as_ref()
                            .and_then(|d| d.knock)
                            .is_some_and(|k| k.sliding()))
                })
                .map(|((p, _), _)| *p),
        );
    }
    // Pooh hanging from Sora's hand turns with it (DAT_1406057a0).
    let rescue_turn = pooh.rescue.as_ref().and_then(|r| r.pooh_turn);
    let slide_turn = pooh.slide.as_ref().and_then(|s| s.pooh_turn);
    let turn_of = |object: u32| {
        match object {
            RESCUE_POOH => rescue_turn,
            SLIDE_POOH => slide_turn,
            _ => None,
        }
        .unwrap_or(Quat::IDENTITY)
    };
    let mut drawn = vec![false; balloons.len()];
    for (entity, part, mut transform) in &mut parts {
        match balloons.get(part.0) {
            Some(&(object, pos)) if object == part.1 => {
                transform.translation = from_world(pos);
                transform.rotation = turn_of(object);
                drawn[part.0] = true;
            }
            _ => commands.entity(entity).despawn(),
        }
    }
    for (i, &(object, pos)) in balloons.iter().enumerate() {
        if drawn[i] {
            continue;
        }
        let Some(model) = pooh
            .models
            .entry(object)
            .or_insert_with(|| carpet_room::object_model(&gallery.source, object).map(Arc::new))
            .clone()
        else {
            continue;
        };
        let holder = commands
            .spawn((
                RoomPart,
                BalloonPart(i, object),
                ChildOf(root.0),
                Transform::from_translation(from_world(pos)).with_rotation(turn_of(object)),
                Visibility::default(),
            ))
            .id();
        for (_, entity) in spawn_model(
            &mut commands,
            &model.model,
            &model.pose,
            holder,
            &mut meshes,
            &mut materials,
            &mut images,
        ) {
            if let Some(entity) = entity {
                commands.entity(entity).insert(RoomPart);
            }
        }
    }

    // The trampoline sheet, rebuilt from the rope every tick.
    let pooh = &mut *pooh;
    match pooh.game.as_ref() {
        Some(g) => {
            let mesh = sheet_mesh(&g.world.tramp.pos);
            match &pooh.sheet {
                Some((handle, _)) => {
                    let _ = meshes.insert(handle, mesh);
                }
                None => {
                    let texture = g.tram.as_ref().map(|(w, h, px)| {
                        visual::room::static_rgba_image(*w, *h, px.clone(), &mut images)
                    });
                    let material = materials.add_fogged(StandardMaterial {
                        base_color: Color::WHITE,
                        base_color_texture: texture,
                        unlit: true,
                        cull_mode: None,
                        alpha_mode: AlphaMode::Opaque,
                        ..default()
                    });
                    let handle = meshes.add(mesh);
                    let entity = commands
                        .spawn((
                            RoomPart,
                            SheetPart,
                            ChildOf(root.0),
                            Mesh3d(handle.clone()),
                            MeshMaterial3d(material),
                            Transform::default(),
                        ))
                        .id();
                    pooh.sheet = Some((handle, entity));
                }
            }
        }
        None => {
            if let Some((_, entity)) = pooh.sheet.take() {
                commands.entity(entity).despawn();
            }
        }
    }
    // The animated objects: each part's mesh is rebuilt from its motion's
    // frame every tick.
    let mut alive = Vec::new();
    for &(key, object, pos, motion, t) in &animated {
        let Some(am) = pooh
            .anim_models
            .entry(object)
            .or_insert_with(|| AnimModel::load(&gallery.source, object))
            .as_mut()
        else {
            continue;
        };
        let Some(anim) = am
            .anim(&gallery.source, motion)
            .or_else(|| am.anim(&gallery.source, 0))
        else {
            continue;
        };
        let frame = &anim.frames[anim_frame(&anim, t).min(anim.frames.len() - 1)];
        alive.push((key, object));
        if let Some((_, _, mut tr)) = holders
            .iter_mut()
            .find(|(_, h, _)| h.0 == key && h.1 == object)
        {
            tr.translation = from_world(pos);
            tr.rotation = turn_of(object);
            for (part, mesh) in &anim_parts {
                if part.0 != key {
                    continue;
                }
                let Some(p) = am.model.parts.get(part.1) else {
                    continue;
                };
                let uvs = am
                    .model
                    .texture_routes
                    .first()
                    .and_then(|r| r.parts.get(part.1))
                    .map(|r| {
                        r.expanded_uv_bits
                            .iter()
                            .map(|uv| uv.map(f32::from_bits))
                            .collect()
                    })
                    .unwrap_or_else(|| vec![[0., 0.]; p.indices.len()]);
                let positions = p
                    .indices
                    .iter()
                    .map(|&i| {
                        frame
                            .get(i as usize)
                            .copied()
                            .unwrap_or_default()
                            .to_array()
                    })
                    .collect();
                // The vertex colours `spawn_model` gave the part.
                let colours = if p.corner_colours.len() == p.indices.len() {
                    p.corner_colours
                        .iter()
                        .map(|c| [c[0], c[1], c[2]].map(|v| f32::from(v) / 128.))
                        .map(|[r, g, b]| [r, g, b, 1.])
                        .collect()
                } else {
                    vec![[1.; 4]; p.indices.len()]
                };
                let _ = meshes.insert(
                    &mesh.0,
                    visual::room::part_mesh(&p.indices, positions, uvs, colours),
                );
            }
            continue;
        }
        let holder = commands
            .spawn((
                RoomPart,
                AnimHolder(key, object),
                ChildOf(root.0),
                Transform::from_translation(from_world(pos)).with_rotation(turn_of(object)),
                Visibility::default(),
            ))
            .id();
        for (ordinal, entity) in spawn_model(
            &mut commands,
            &am.model,
            frame,
            holder,
            &mut meshes,
            &mut materials,
            &mut images,
        ) {
            if let Some(entity) = entity {
                commands
                    .entity(entity)
                    .insert((RoomPart, AnimPart(key, ordinal)));
            }
        }
    }
    for (entity, h, _) in &holders {
        if !alive.contains(&(h.0, h.1)) {
            commands.entity(entity).despawn();
        }
    }
}
