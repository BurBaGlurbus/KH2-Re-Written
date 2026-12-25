//! The Gummi Ship flight, as far as it is built: the stage map and the
//! stage moving along its rail with the flight camera, from the start to
//! the goal (`gummi::rail`); the ship flying in the field plane on the
//! stick with its dodge, bank and roll, and its basic gun's shots
//! (`gummi::ship`); the stage's scripted enemies, their shots and prizes,
//! the HUD, the pause menu, the opening's advice notice and the goal
//! sequence. At the goal the flight hands its result back to the world map,
//! which runs the result (its notices, prizes and Treasure List), the save
//! write and the after-clear menu.
//!
//! The ship's body is built from its plan's blocks (`body`, the Highwind
//! blueprint's [I]). [Not built] Its guns and parts with models of their
//! own. Its rules fly a ship with one G_BL500 gun block (entry 0x1ed), the
//! gun they fire.
//!
//! The battle mode loads `gumibattle/gm<route><level>.gbx` (FUN_1401f6f70)
//! and the stage map it names (FUN_1401e7d10), an ordinary map BAR drawn by
//! the field's room renderer.
mod advice;
mod body;
mod fx;
mod hud;
mod pause;
mod treasure;

use crate::test_room::spawn_room;
use bevy::{
    app::AppExit,
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    prelude::*,
    render::view::{
        NoIndirectDrawing,
        screenshot::{Screenshot, ScreenshotCaptured},
    },
};
use data::{path_lookup::Library, probe_source::ProbeSource};
use gummi::rail::{Camera, Field, Point, Rail};
use gummi::ship::{Gun, MissileParam, Pad, PlayerParam, Ship, Shot};
use std::{fs::OpenOptions, path::PathBuf};
use visual::area_fog::FogMaterial;
use visual::{controller, input};

/// The flight's 60 Hz tick (the frame time is 1.0 at this rate).
const TICK_HZ: f64 = 60.;
const NEAR: f32 = 5.;
/// The stage's sky (SK0) spans 5,000,000 each way.
const FAR: f32 = 12_000_000.;

/// The flight's sound (FUN_140212540): its banks `gumibattle/se/se997`
/// (the ship's and the stage's own sounds), `se998` (the enemies', 3:172)
/// and `se020`, each registered under the number in its header
/// (FUN_1401e0d70) in the bank table DAT_1407282f0; a request
/// `bank * 1000 + id` (FUN_1401de150) plays from them.
#[derive(Resource)]
struct FlightAudio {
    output: Option<audio::Output>,
    banks: visual::sound::Banks,
    /// The party's voice bank (FUN_140212380:
    /// `voice/us/gumibattle/gumi.win32.scd`, the `jp` folder for languages 0
    /// and 7) and the number it registers under. FUN_140212420 plays a line
    /// from it by its place in the bank, apart from the flight's banks.
    voice: Option<(visual::sound::Banks, u16)>,
    /// The route's stream, decoding; taken when it starts; and its volume
    /// once it plays.
    music: Option<visual::sound::MusicSlot>,
    music_volume: Option<f32>,
}

/// FUN_140212380's bank for the English voice.
const VOICE_BANK: &str = "voice/us/gumibattle/gumi.win32.scd";

/// The mixer key of the flight's stream.
const MUSIC_KEY: u32 = 8_500_001;
/// FUN_140212060's streams (the table at 0x14072d470, indexed by the route
/// 0..=8, FUN_140151b20, held to 0..=9). Its tenth row is an empty name.
const ROUTE_MUSIC: [&str; 9] = [
    "GM1_Asteroid",
    "GM1_Asteroid",
    "GM2_Highway",
    "GM2_Highway",
    "GM3_Cloud",
    "GM3_Cloud",
    "GM4_Floating",
    "GM4_Floating",
    "GM5_Senkan",
];
/// FUN_140212020(x) fades the stream over x * 100 (DAT_140623be4) of the
/// engine's units, taken as milliseconds as for the title (T076): the goal's
/// 180 (DAT_140623bec, FUN_140210730 state 0) and the destroyed ship's 6
/// (DAT_140623b9c, FUN_140211160 state 1).
const GOAL_MUSIC_FADE: f32 = 18.;
const FAIL_MUSIC_FADE: f32 = 0.6;
/// The keys of the opening's first sound and of the route's sound.
const OPENING_SOUND_KEY: u32 = 8_500_002;
const ROUTE_SOUND_KEY: u32 = 8_500_003;
/// FUN_140212460: the route's sound, se020 (bank 20) number route 1..9
/// (the table at 0x14072d4f0, while FUN_140151b20() < 9). FUN_140212450
/// fades it over 0x1e0 of FUN_1401de500's units (240 a second,
/// FUN_1402124d0) at the goal and on the ship's destruction.
const ROUTE_SOUND_BANK: u32 = 20_000;
const ROUTE_SOUND_FADE: f32 = 2.;

/// What `fx` does with the opening's effect this tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpeningEffect {
    Start,
    Release,
    Free,
}

/// The mixer key the flight's sounds play under.
const SOUND_KEY: u32 = 8_500_000;
/// FUN_1401dd510: 25 sounds at most at once (DAT_140ad93c4 < 0x19); a
/// request past them is dropped.
const SOUND_VOICES: usize = 25;
/// The ship's search shots (kinds 0x40..0x43, gb::PLAYER_SHOT): their
/// maker FUN_140221970 plays FUN_1401f62d0's 0xf369d, se997 #21, for each.
const SHOT_SOUND: u32 = 0xf369d;
/// A bomb (FUN_140218630): FUN_1401f6290's 0xf36a0, se997 #24, at its
/// muzzle.
const BOMB_SOUND: u32 = 0xf36a0;
/// A missile's launch (FUN_140219210 -> FUN_1401f62c0).
const MISSILE_SOUND: u32 = 0xf369f;
/// The enemies' guns' shots by record (kinds 0x21..0x25, FUN_1401f0c50):
/// FUN_14021e660 -> FUN_1401f6250 #201, FUN_14021f410 -> FUN_1401f6230
/// #204, FUN_140220060 (gb::ENEMY_BOMB) -> FUN_1401f6200 #203,
/// FUN_140220690 -> FUN_1401f6240 #205, FUN_140221120 (gb::ENEMY_HOMING)
/// -> FUN_1401f6220 #206.
const ENEMY_SHOT_SOUNDS: [u32; 5] = [997_201, 997_204, 997_203, 997_205, 997_206];

/// The flight's banks, read from the source (`gumibattle/se/`).
fn flight_audio(library: &mut Library, route: u8) -> FlightAudio {
    let mut banks = visual::sound::Banks::default();
    let mut loaded = Vec::new();
    // [I] se020 is loaded only while FUN_140151b20() < 9 (not traced):
    // always here.
    // se000 (bank 0) holds the pause menu's system sounds.
    for name in [
        "gumibattle/se/se997",
        "gumibattle/se/se998",
        "gumibattle/se/se020",
        "se/se000",
    ] {
        match library.read(&format!("{name}.win32.scd")) {
            Ok(bytes) => match banks.insert(bytes) {
                Ok(n) => loaded.push(n),
                Err(e) => eprintln!("Gummi sound bank {name}: {e}"),
            },
            Err(e) => eprintln!("Gummi sound bank {name}: {e}"),
        }
    }
    let voice = library
        .read(VOICE_BANK)
        .map_err(|e| e.to_string())
        .and_then(|bytes| {
            let mut bank = visual::sound::Banks::default();
            let n = bank.insert(bytes).map_err(|e| e.to_string())?;
            Ok((bank, n))
        })
        .map_err(|e| eprintln!("Gummi voice bank: {e}"))
        .ok();
    let output = match audio::Output::open() {
        Ok(o) => Some(o),
        Err(e) => {
            eprintln!("Sound output unavailable: {e}");
            None
        }
    };
    eprintln!(
        "Gummi sound: banks {loaded:?}, voice {:?}, output {}",
        voice.as_ref().map(|v| v.1),
        if output.is_some() { "open" } else { "none" }
    );
    let name = ROUTE_MUSIC[usize::from(route.clamp(1, 9) - 1)];
    let music = library
        .read(&format!("vagstream/{name}.win32.scd"))
        .map(visual::sound::decode_music_in_background)
        .map_err(|e| eprintln!("Gummi music {name}: {e}"))
        .ok();
    FlightAudio {
        output,
        banks,
        voice,
        music,
        music_volume: None,
    }
}

/// The running flight.
#[derive(Resource)]
struct Flight {
    route: u8,
    level: u8,
    ex: bool,
    rail: Rail,
    camera: Camera,
    /// The field the ship moves in, and its turn (FUN_1401e8ed0).
    field: Field,
    /// The stage's progress along its rail (stage +0x14).
    progress: f32,
    /// The latest camera, in the engine's space.
    view: Option<gummi::rail::View>,
    /// The latest rail frame (the matrix the ship and its shots are in).
    frame: Option<gummi::rail::Frame>,
    ship: Ship,
    param: PlayerParam,
    /// The ship's gun blocks ([`GunBlock`]).
    guns: Vec<GunBlock>,
    /// Missile records 0..4, the enemies' guns'.
    enemy_missiles: Vec<Option<MissileParam>>,
    /// Shots the enemies' guns fired, and those in flight (stage space).
    enemy_shots: u32,
    enemy_flying: Vec<Shot>,
    /// The last shot number given, and the guns' flashes this tick (kind,
    /// muzzle) for the effects.
    shot_serial: u32,
    flashes: Vec<(u8, [f32; 3])>,
    /// Where the ship's shots hit this tick (world), for their sparks
    /// (FUN_1402233f0).
    spark_hits: Vec<[f32; 3]>,
    /// The scripts' random generator (DAT_1407535c0).
    rng: enemy::world::Lcg,
    /// Sound requests (`bank * 1000 + id`) of this tick, played after it.
    sounds: Vec<u32>,
    /// A line of the voice bank to play after this tick (FUN_140212420).
    voice_line: Option<u32>,
    /// The result's destroyed count (+6, FUN_140209920): the destroys
    /// FUN_140214350 rewards and the scripts' own 3:114 calls.
    rewards: u32,
    /// The prizes in flight (FUN_14020d560 / FUN_14020e260), their
    /// generator, those still to be made (stage place, kind), the medals
    /// collected (the result's +0x12) and the blocks' pick-up reach (the
    /// HP's +0x48).
    prizes: Vec<gummi::prize::Prize>,
    prize_rng: gummi::prize::Lcg,
    prize_spawns: Vec<([f32; 3], gummi::prize::Kind)>,
    medals: u32,
    /// The treasures enemies carry, those in flight and those found.
    treasures: treasure::Treasures,
    /// The medal value (`gummi::medal`): its rises and the hits' losses.
    medal: gummi::medal::Medals,
    /// The score (`gummi::score`).
    score: gummi::score::Score,
    /// The rank (`Rank`, FUN_140207400).
    rank: Rank,
    reach: f32,
    /// The ship's heal boost, prize share, regen and revive from its
    /// ability blocks (FUN_1401fb8b0).
    abilities: gummi::ship::AbilityNumbers,
    /// The revive's effect (element 5) for the next `fx` tick.
    ship_revive_effect: bool,
    /// The rail frame of the tick before (the rail's +0x5c), for 3:119 /
    /// 3:123; `None` before the first tick.
    last_matrix: Option<gummi::rail::Matrix>,
    /// Each scripted enemy's motion and the tick it began (for the joints
    /// its weapons sit on).
    motion_clock: std::collections::HashMap<usize, (i32, u64)>,
    shots: Vec<Shot>,
    /// The bomb guns' shots in flight (rail space), and their blasts
    /// started this tick (kind, world place) for the effects.
    bombs: Vec<gummi::ship::Bomb>,
    bomb_blasts: Vec<(u8, [f32; 3])>,
    /// The missile guns' shots in flight (rail space), and their hits this
    /// tick (kind, the enemy only hurt, world place) for the effects.
    missiles: Vec<gummi::ship::Missile>,
    missile_hits: Vec<(u8, bool, [f32; 3])>,
    /// The lock-on (FUN_140219470): on with a missile gun (DAT_140af8014),
    /// its target (DAT_140af8070, the flight's enemy index) and the ticks
    /// before it may take another (DAT_140af8078).
    lock_on: bool,
    lock: Option<usize>,
    lock_wait: f32,
    /// The target's place on the screen (layout units, from the top left).
    lock_screen: Option<[f32; 2]>,
    /// The ship's +0x140c bit 9 (FUN_1401fd040: FUN_1401fb580 after the
    /// fire button): a gun block still has a fire request. While it is set
    /// the lock-on keeps a living target.
    firing: bool,
    /// The game's shared random number (DAT_140783ca0).
    lcg: u32,
    shots_fired: u32,
    /// The stage script: zones, generators, enemies.
    script: gummi::enemy::Script,
    /// `enemyparam.bin`: object id -> (HP, scale).
    enemy_param: std::collections::HashMap<i32, (i32, f32)>,
    /// The whole `enemyparam.bin` records by object (obj+0x448).
    enemy_records: std::collections::HashMap<i32, [u8; 64]>,
    /// The enemies' object scripts whose every call is built
    /// (`gummi::script::BUILT`), by object id.
    programs: std::collections::HashMap<i32, std::sync::Arc<Vec<u8>>>,
    /// The enemies running one (enemy index, its script).
    scripted: Vec<(usize, gummi::script::Scripted)>,
    /// The objects that take their group's path (FUN_1401e7000).
    path_takers: std::collections::HashSet<i32>,
    pad: controller::Pad,
    /// This frame's raw buttons and left stick from the devices.
    raw: u64,
    stick: [f32; 3],
    tick: u64,
    finished: bool,
    /// The clear sequence (gb::GOAL_EVENT) once the goal is reached; the
    /// goal effect's start and this tick's place ahead along the rail, for
    /// `fx`.
    goal: Option<gummi::goal::GoalEvent>,
    goal_effect_start: bool,
    goal_effect: Option<f32>,
    /// Hits on the ship whose effect (element 1) the next `fx` tick starts
    /// (FUN_1401fd1e0 on the hit's flag 1).
    ship_hit_effects: u32,
    /// The destruction's effect (element 2) for the next `fx` tick.
    ship_destroy_effect: bool,
    /// A fade of the stream to start this tick, in seconds.
    music_fade: Option<f32>,
    /// The stream may start (the opening's fade out); it waits for its
    /// decode.
    music_go: bool,
    /// Sounds to start under their own key, and fades of those keys
    /// (seconds), for this tick.
    keyed_sounds: Vec<(u32, u32)>,
    key_fades: Vec<(u32, f32)>,
    /// The opening (FUN_14020ff40) and its camera; the tick the flight
    /// started playing once it is done.
    opening: gummi::goal::Opening,
    approach: Option<gummi::rail::Approach>,
    pub(crate) playing_since: Option<u64>,
    /// The mission window (gb::MENU_RESULT's opening view) is up: from the
    /// opening's state 2 until its launch or skip.
    pub(crate) window: bool,
    /// The saved record of this route and level (FUN_140209710), which the
    /// mission window shows; none without a handed-over save.
    pub(crate) saved: Option<gummi::Mission>,
    /// The Treasure List is up (the window's +0x169), and this tick's pad
    /// presses as the window reads them.
    pub(crate) treasure_open: bool,
    pub(crate) treasure_pressed: u64,
    /// The opening's effect (element 0x32) to start, release or free this
    /// tick, for `fx`.
    opening_effect: Option<OpeningEffect>,
    /// The goal's task (FUN_140231aa0) and the screen fader both it and
    /// the clear sequence start, with this tick's cover opacity.
    goal_task: Option<gummi::goal::GoalTask>,
    fader: Option<gummi::goal::Fader>,
    fade: f32,
    /// The stage's own fader (the second set, DAT_140af7408, which gb::FADEC
    /// cues start: FUN_14020f4f0 / FUN_14020f190 in, FUN_14020f580 /
    /// FUN_14020f220 out, with param 3 clear), its colour and this tick's
    /// opacity.
    stage_fader: Option<(gummi::goal::Fader, [f32; 3])>,
    stage_fade: f32,
    /// The view-turn alert's bits (DAT_140aee5fc: 0x10 the opposite turn,
    /// 0x20 the next, 0x40 the one before) set by this tick's gb::ALERT cues,
    /// for the HUD (FUN_1401f56d0).
    alert: u8,
    /// The ship destroyed: the sequence up to the game-over list
    /// (`gummi::goal::Failure`), the camera's orbit, and the list's turn
    /// (the flight hands back to the world map for it).
    failure: Option<gummi::goal::Failure>,
    orbit: Option<gummi::rail::Orbit>,
    failed: bool,
    /// The pause menu is up (`pause`): the flight holds; its frames so far.
    paused: bool,
    pause_frames: u64,
    /// The pause menu's settings (DAT_1409ba860 bits 0..2 and the
    /// vibration).
    settings: visual::gummi_pause::Settings,
    /// The opening's advice notice, and the advice ids seen this flight
    /// (handed back as `--gummi-advice`).
    advice: Option<advice::Notice>,
    advice_seen: Vec<u32>,
    /// The stream's level to set this tick (of its full volume).
    music_level: Option<f32>,
    /// The pause menu's Retry, Gummi Menu or World Map: the flight ends and
    /// hands it back.
    quit: Option<visual::gummi_pause::Choice>,
    /// The world map's own options, handed back with the result when the
    /// flight ends.
    back: Option<crate::world_map::WorldMapOptions>,
    /// The blueprint plan flown (`--plan`), handed back so the world map's
    /// Retry flies the same ship.
    plan: Option<i16>,
    /// The saved ship flown (`--custom`), handed back the same way.
    custom: Option<usize>,
    autoplay: Option<PathBuf>,
    captures: Vec<u64>,
    captures_taken: usize,
    capture_pending: bool,
    log: Vec<serde_json::Value>,
}

#[derive(Resource)]
struct StartupRes(Option<visual::room::LoadedRoom>);

#[derive(Component)]
struct FlightCamera;

/// The flight's rank (DAT_140af4204, 0 at the start, FUN_1402076f0)
/// against its rank.bin row (DAT_140af4258: the route's and level's,
/// FUN_140207950). FUN_140207400 runs each frame: it starts once the ship
/// plays (state 2), stops at the goal (state 3) and meanwhile, unless the
/// saved record is a level-1 one not yet cleared (FUN_140209980), takes at
/// most one step up a frame (`gummi::rules::rank_step`); each step shows
/// the HUD's MENU_RANK (FUN_1402333b0) and the first sets the result's
/// rank-up (+0x1c, FUN_1402099a0).
#[derive(Default)]
struct Rank {
    row: Option<data::gummi_table::RankRow>,
    skip: bool,
    /// DAT_140af4260: 0 waiting for the ship, 1 ranking, 2 at the goal.
    state: u8,
    value: u8,
    /// Result +0x1c.
    up: bool,
    /// The steps so far, and whether the last was taken before `up` was
    /// set (MENU_RANK's +0x30), for the HUD.
    steps: u32,
    first_step: bool,
}

/// The rank-up sound (FUN_140232fa0: 0xf36d3).
const RANK_SOUND: u32 = 997_075;

/// FUN_140207400 for one frame.
fn update_rank(f: &mut Flight) {
    use gummi::ship::State;
    match f.rank.state {
        0 if f.ship.state == State::Playing => f.rank.state = 1,
        1 if f.ship.state == State::Goal => f.rank.state = 2,
        1 => {
            let Some(row) = f.rank.row.as_ref() else {
                return;
            };
            if f.rank.skip {
                return;
            }
            let value = gummi::rules::rank_value(
                row.kind,
                f.medal.value,
                destroyed_count(f).min(u32::from(u16::MAX)) as u16,
                f.score.value,
            );
            let thresholds = row.thresholds;
            if gummi::rules::rank_step(&mut f.rank.value, f.level, value, &thresholds) {
                f.rank.steps += 1;
                f.rank.first_step = !f.rank.up;
                f.rank.up = true;
                f.sounds.push(RANK_SOUND);
                let tick = f.tick;
                f.log
                    .push(serde_json::json!({"event":"gummi_rank","tick":tick,
                    "rank":f.rank.value,"value":value,"kind":row.kind}));
            }
        }
        // State 2 once (DAT_140af4264): the prizes the run earned go on the
        // found list.
        2 if !f.treasures.goal_done => {
            let first = f.saved.is_none_or(|m| m.level == 1 && !m.cleared);
            let added = f.treasures.goal(first, u32::from(f.rank.value));
            let tick = f.tick;
            f.log
                .push(serde_json::json!({"event":"gummi_goal_prizes","tick":tick,
                "first":first,"rank":f.rank.value,"added":added,
                "found":f.treasures.found}));
        }
        _ => {}
    }
}

/// G_BL500's attack (decogumiparam, entry 0x1ed, s16 +6), for the stand-in
/// gun of a ship without a single or spread gun.
const BASIC_GUN_DAMAGE: i32 = 35;

/// One gun block of the ship (gb::GUN made by FUN_140203330): its part's
/// place on the ship, its direction in the part's space, its missile
/// record, its damage (the part's decogumiparam attack, +6) and its burst.
struct GunBlock {
    place: [f32; 3],
    direction: [f32; 3],
    missile: Option<MissileParam>,
    damage: i32,
    gun: Gun,
    /// The shots' kind (0x40..0x43 search shots, FUN_140203330's; 0x49..
    /// 0x4b bombs), which picks their look.
    kind: u8,
    /// The most a bomb tips at random (degrees, FUN_1401f2610).
    spread: f32,
}

impl GunBlock {
    fn bomb(&self) -> bool {
        matches!(self.kind, 0x49..=0x4b)
    }

    fn missile_gun(&self) -> bool {
        matches!(self.kind, 0x47 | 0x48)
    }
}

/// The ship's gun blocks: each single, spread or bomb gun part's
/// (`gummi::ship::gun_blocks`). [I] A ship with none of those (only the
/// missile guns, whose blocks are not built) keeps one record-5 gun at its
/// middle, as the flight had before.
fn gun_blocks(
    guns: &[(u16, [f32; 3])],
    missiles: Option<&[u8]>,
    deco: &[gummi::blueprint::Deco],
) -> Vec<GunBlock> {
    let block = |place, direction, spec: &gummi::ship::GunSpec, damage| GunBlock {
        place,
        direction,
        missile: missiles.and_then(|b| MissileParam::read(b, spec.missile)),
        damage,
        gun: Gun::burst(spec.burst.0, spec.burst.1),
        kind: spec.kind,
        spread: spec.spread,
    };
    let mut out = Vec::new();
    // FUN_1402031d0's waits before each missile block's first shot.
    let mut stagger = [0f32; 2];
    for &(object, place) in guns {
        let Some(spec) = gummi::ship::gun_blocks(object) else {
            continue;
        };
        let damage = deco
            .iter()
            .find(|d| d.kind == i32::from(object))
            .map_or(BASIC_GUN_DAMAGE, |d| i32::from(d.stats[1]));
        for (&direction, offset) in spec.directions.iter().zip(&spec.offsets) {
            let at = std::array::from_fn(|k| place[k] + offset[k]);
            let mut b = block(at, direction, &spec, damage);
            if spec.missile() {
                let n = usize::from(spec.kind == 0x48);
                b.gun.reload = stagger[n];
                b.gun.reload_left = stagger[n];
                stagger[n] += gummi::ship::missile_stagger(spec.kind);
            }
            out.push(b);
        }
    }
    if out.is_empty() {
        let spec = gummi::ship::gun_blocks(0x1ed).expect("the single gun");
        out.push(block([0.; 3], [0., 0., -1.], &spec, BASIC_GUN_DAMAGE));
    }
    out
}

/// [I] The reach of a shot on an enemy, times its `enemyparam` scale: the
/// exe tests the shot against the enemy model's collision shapes
/// (FUN_1401e5b60), which are not read here.
const HIT_REACH: f32 = 100.;
/// The basic gun's missile record (FUN_1401f0290(·, 5)).
const BASIC_GUN_MISSILE: i32 = 5;

/// An engine point in the rail frame's space (rows: basis, then position).
fn in_frame(m: &gummi::rail::Matrix, p: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|k| p[0] * m[0][k] + p[1] * m[1][k] + p[2] * m[2][k] + m[3][k])
}

/// A stage point in the rail frame's own space ([I] the frame's basis
/// rows taken as orthonormal).
fn from_frame(m: &gummi::rail::Matrix, p: [f32; 3]) -> [f32; 3] {
    let q = [p[0] - m[3][0], p[1] - m[3][1], p[2] - m[3][2]];
    std::array::from_fn(|k| q[0] * m[k][0] + q[1] * m[k][1] + q[2] * m[k][2])
}

/// The devices' buttons and left stick (the unattended script's instead,
/// in `tick`).
fn read_input(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    pads: Query<(&Gamepad, Option<&Name>)>,
    controls: Option<Res<input::Controls>>,
    mut flight: ResMut<Flight>,
) {
    if flight.autoplay.is_some() {
        return;
    }
    let default = input::Controls::default();
    let controls = controls.as_deref().unwrap_or(&default);
    let (data, _, _) = input::read_devices(&keys, &mouse, 0., &pads, controls);
    flight.stick = controller::analog(data.left);
    flight.raw = controller::raw(&data);
}

/// [Test] The unattended run's script at tick `t`: the stick right, then up
/// and left, the decide button tapped every 20 ticks from 120, a dodge at
/// 400.
fn autoplay_input(t: u64) -> ([f32; 3], u64) {
    const DECIDE: u64 = 0x100_0000;
    const BACK: u64 = 0x200_0000;
    let stick = match t {
        60..=239 => [1., 0., 1.],
        240..=419 => [-0.7, -0.7, 1.],
        _ => [0.; 3],
    };
    let mut raw = 0;
    if t >= 120 && t.is_multiple_of(20) {
        raw |= DECIDE;
    }
    if t == 400 {
        raw |= BACK;
    }
    // [Tour aid] KH2RW_GUMMI_STICK=<from>-<to>:<x>:<y>,...: the stick held
    // over those ticks of play; KH2RW_GUMMI_DODGE=<tick>,...: the dodge
    // pressed then.
    let mut stick = stick;
    if let Some(v) = visual::env::var("KH2RW_GUMMI_STICK") {
        for part in v.split(',') {
            let f: Vec<&str> = part.split(':').collect();
            if let [span, x, y] = f[..]
                && let Some((a, b)) = span.split_once('-')
                && let (Ok(a), Ok(b), Ok(x), Ok(y)) = (
                    a.trim().parse::<u64>(),
                    b.trim().parse::<u64>(),
                    x.trim().parse::<f32>(),
                    y.trim().parse::<f32>(),
                )
                && (a..=b).contains(&t)
            {
                stick = [x, y, x.hypot(y).min(1.)];
            }
        }
    }
    if visual::env::var("KH2RW_GUMMI_DODGE").is_some_and(|v| {
        v.split(',')
            .any(|k| k.trim().parse::<u64>().ok() == Some(t))
    }) {
        raw |= BACK;
    }
    (stick, raw)
}

/// The engine's space (Y down) as the scene's.
fn to_scene(p: [f32; 3]) -> Vec3 {
    Vec3::new(p[0], -p[1], -p[2])
}

fn horizontal_to_vertical(fov: f32) -> f32 {
    let focal = 320. / (fov * 0.5).tan();
    2. * (240. / focal).atan()
}

fn setup(
    mut commands: Commands,
    mut startup: ResMut<StartupRes>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(room) = startup.0.take() else { return };
    let world = commands
        .spawn((Transform::default(), Visibility::default()))
        .id();
    spawn_room(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &room,
        world,
        false,
        u64::MAX,
    );
    commands.spawn((
        Projection::Perspective(PerspectiveProjection {
            fov: horizontal_to_vertical(gummi::rail::FOV),
            near: NEAR,
            far: FAR,
            ..default()
        }),
        Transform::default(),
        Msaa::Off,
        Tonemapping::None,
        DebandDither::Disabled,
        NoIndirectDrawing,
        visual::effect_draw::scene_compositing(),
        // The map's glow is off for the flight [U: not traced].
        visual::glow::camera(false, None),
        FlightCamera,
    ));
}

/// One run of the opening (FUN_14020ff40) and what its steps ask. The stage
/// and the ship wait for it. [I] Its skip (bit 4 of FUN_14039b780(0),
/// Decide) is read as the flight pad's decide press. The launch, or its
/// skip, picks a party voice line (FUN_140217c60) with the shared generator.
/// [I] The game places the line at the ship (FUN_1401e6ba0); like the
/// flight's other sounds it plays here without a place.
fn opening(f: &mut Flight, skip: bool) {
    use gummi::goal::{self, OpeningStep};
    let Some(step) = f.opening.tick(1., skip) else {
        return;
    };
    let fade = goal::OPENING_SOUND_FADE / 60.;
    match step {
        OpeningStep::Start => {
            let rng = &mut f.prize_rng;
            f.approach = Some(gummi::rail::Approach::new(|| rng.draw()));
            f.opening_effect = Some(OpeningEffect::Start);
            f.keyed_sounds
                .push((goal::OPENING_SOUND, OPENING_SOUND_KEY));
        }
        OpeningStep::Window | OpeningStep::NoticeClosed => f.window = true,
        OpeningStep::Notice => {}
        OpeningStep::Launch => {
            f.window = false;
            f.key_fades.push((OPENING_SOUND_KEY, fade));
            f.sounds.push(goal::LAUNCH_SOUND);
            f.voice_line = Some(goal::party_voice(f.prize_rng.draw()));
            f.opening_effect = Some(OpeningEffect::Release);
        }
        OpeningStep::Skipped => {
            f.window = false;
            f.voice_line = Some(goal::party_voice(f.prize_rng.draw()));
        }
        OpeningStep::FadeOut => {
            f.fader = Some(goal::Fader::white_out(goal::OPENING_FADE_OUT));
            f.key_fades.push((OPENING_SOUND_KEY, fade));
            if (1..=9).contains(&f.route) {
                f.keyed_sounds
                    .push((ROUTE_SOUND_BANK + u32::from(f.route), ROUTE_SOUND_KEY));
            }
            f.music_go = true;
        }
        OpeningStep::Play => {
            f.approach = None;
            f.opening_effect = Some(OpeningEffect::Free);
            f.fader = Some(goal::Fader::white_in(goal::OPENING_FADE_IN));
            f.playing_since = Some(f.tick);
        }
    }
    advice::step(f, step);
    let (tick, state) = (f.tick, f.opening.state);
    f.log
        .push(serde_json::json!({"event":"gummi_opening","tick":tick,
        "step":format!("{step:?}"),"state":state,"skip":skip}));
}

/// The stage and its camera for one 60 Hz tick (FUN_1401e8a30, then
/// FUN_1401e2c40), the ship (FUN_1401fd1e0) and its gun (FUN_1401fd040,
/// FUN_1401f0f00) and shots (FUN_1402228b0).
fn tick(mut flight: ResMut<Flight>, models: Res<EnemyModels>) {
    if flight.finished {
        return;
    }
    let f = &mut *flight;
    f.alert = 0;
    // The pause menu (`pause::tick`) reads the pad; the flight holds.
    if f.paused {
        f.pad.update_raw(f.raw, controller::MODE_GUMMI, 1.);
        return;
    }
    f.tick += 1;
    // Past the rail's last point the stage stops (its state 5); the clear
    // sequence goes on at the last frame.
    let Some(frame) = f.rail.at(f.progress).or_else(|| f.goal.and(f.frame)) else {
        f.finished = true;
        return;
    };
    // FUN_1401e94a0: the field takes a change asked for last frame and
    // turns toward its mode, before the camera reads it.
    f.field.update();
    let mut view = f.camera.update(&f.rail, &frame, &f.field, 1.);
    if let Some(orbit) = f.orbit.as_mut() {
        orbit.apply(&frame, &mut view, 1.);
    }
    if let Some(approach) = f.approach.as_mut() {
        approach.apply(&frame, &mut view, 1.);
    }
    f.view = Some(view);
    f.frame = Some(frame);
    // The unattended input runs from the flight's start.
    if f.autoplay.is_some() {
        (f.stick, f.raw) = match f.playing_since {
            Some(t) => autoplay_input(f.tick - t),
            None => ([0.; 3], 0),
        };
    }
    f.pad.update_raw(f.raw, controller::MODE_GUMMI, 1.);
    let pad = Pad {
        stick: f.stick,
        held: f.pad.held,
        pressed: f.pad.pressed,
    };
    advice::tick(f);
    if !f.opening.done() {
        if f.tick.is_multiple_of(60) {
            let (tick, approach) = (f.tick, f.approach);
            f.log
                .push(serde_json::json!({"event":"gummi_opening_view","tick":tick,
                "eye":view.eye,"look":view.look,"approach":format!("{approach:?}")}));
        }
        // [Tour aid] KH2RW_GUMMI_SKIP=<tick>: Decide pressed then.
        let tour_skip = visual::env::var("KH2RW_GUMMI_SKIP")
            .and_then(|v| v.trim().parse::<u64>().ok())
            == Some(f.tick);
        f.opening.held = f.treasure_open;
        // [Tour aid] Unattended, Decide closes the advice notice as soon as
        // the opening takes it.
        let notice_skip = f.autoplay.is_some() && f.opening.state == 3;
        opening(
            f,
            tour_skip || notice_skip || pad.pressed & gummi::ship::button::FIRE != 0,
        );
        if let Some(fader) = f.fader.as_mut() {
            f.fade = fader.tick(1.);
        }
        return;
    }
    if f.ship.state == gummi::ship::State::Init {
        f.ship.start();
    }
    // FUN_1401e2110: Start while the ship plays (+0x5d8 == 2) pauses.
    // [Tour aid] KH2RW_GUMMI_PAUSE=<tick>: Start pressed then.
    let tour_pause = visual::env::var("KH2RW_GUMMI_PAUSE")
        .and_then(|v| v.trim().parse::<u64>().ok())
        == Some(f.tick);
    if f.ship.state == gummi::ship::State::Playing
        && f.goal.is_none()
        && f.failure.is_none()
        && (tour_pause || pad.pressed & pause::PAUSE_BUTTON != 0)
    {
        f.paused = true;
        f.pause_frames = 0;
        f.music_level = Some(pause::MUSIC_LOW);
        let tick = f.tick;
        f.log
            .push(serde_json::json!({"event":"gummi_pause_open","tick":tick}));
        return;
    }
    if f.ship.state == gummi::ship::State::Playing {
        let mut pressed = pad.pressed;
        // [Tour aid] KH2RW_GUMMI_VIEW=<tick>:<bits>,...: the field's
        // buttons (0x8000, 0x10000, 0x20000) pressed then.
        if let Some(keys) = visual::env::var("KH2RW_GUMMI_VIEW") {
            for (t, bits) in keys.split(',').filter_map(|k| k.split_once(':')) {
                let bits = bits.trim().trim_start_matches("0x");
                if t.trim().parse::<u64>().ok() == Some(f.tick)
                    && let Ok(b) = u64::from_str_radix(bits, 16)
                {
                    pressed |= b;
                }
            }
        }
        if view_change(f, pad.held, pressed) {
            let (tick, mode, request) = (f.tick, f.field.mode, f.field.request);
            f.sounds.push(VIEW_SOUND);
            f.log
                .push(serde_json::json!({"event":"gummi_view_change","tick":tick,
                "mode":mode,"request":request}));
        }
    }
    f.ship.tick(&f.param, &pad, f.field.mode, 1.);
    if f.ship.regen_tick(&f.param, &f.abilities, 1.) {
        let (tick, hp) = (f.tick, f.ship.hp.map(|h| h.hp));
        f.log
            .push(serde_json::json!({"event":"gummi_ship_regen","tick":tick,"hp":hp}));
    }
    // FUN_1401fd040: the fire button asks every gun block to fire; with
    // Rapid Fire's Full Auto (DAT_1409ba860 bit 0) the guns read the held
    // buttons (pad word 0) instead of the new presses (word 2).
    let fire = if f.settings.rapid {
        pad.held
    } else {
        pad.pressed
    };
    if f.ship.state == gummi::ship::State::Playing && fire & gummi::ship::button::FIRE != 0 {
        for g in &mut f.guns {
            g.gun.trigger();
        }
    }
    // FUN_1401fb580 on the ship's parts: a gun part (kind 1) with a block
    // whose +0x9c bit 0 (the fire request) is set. [Not built] Part kind
    // 0xd's own test (its vtable +0x40).
    f.firing = f.guns.iter().any(|g| g.gun.request);
    let ship = ship_local(f);
    let field = f.field;
    // The enemies a search shot may take, in the rail frame's space:
    // FUN_1401e7030's test [I] read as not destroyed and not gone; their
    // distance to the ship is FUN_140213fc0's +0x468.
    let targets: Vec<(usize, [f32; 3])> = f
        .script
        .enemies
        .iter()
        .enumerate()
        .filter(|(_, e)| !e.destroyed() && !e.gone)
        .map(|(i, e)| (i, from_frame(&frame.matrix, e.position)))
        .collect();
    for g in &mut f.guns {
        let fired = g.gun.tick(1.);
        // FUN_1401f1b20 with block flag 0x100 (FUN_140202bd0 sets it on
        // a main ship's blocks): the muzzle is the part's place, the
        // direction the block's own turned by the field and reversed
        // (FUN_1401e9200, FUN_14013fcc0 by -1). [I] The ship's bank and
        // roll are left out, as for the body's place.
        let muzzle: [f32; 3] = std::array::from_fn(|k| ship[k] + g.place[k]);
        let d = field.to_rail(g.direction);
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-6);
        let d = d.map(|v| -v / len);
        let Some(m) = g.missile else {
            continue;
        };
        if g.bomb() {
            // FUN_1401f1110 -> FUN_1401f0c50 -> FUN_140218630.
            for _ in 0..fired {
                let way = if g.spread > 0. {
                    gummi::ship::spread(d, g.spread, &mut f.lcg)
                } else {
                    d
                };
                let mut b = gummi::ship::Bomb::new(muzzle, way, &m, g.damage, g.kind);
                f.shot_serial += 1;
                b.serial = f.shot_serial;
                f.bombs.push(b);
                f.shots_fired += 1;
                f.sounds.push(BOMB_SOUND);
            }
            continue;
        }
        if g.missile_gun() {
            // FUN_1401f0c50 -> FUN_140219210.
            for _ in 0..fired {
                let mut missile =
                    gummi::ship::Missile::new(muzzle, d, &m, g.damage, g.kind, &mut f.lcg);
                f.shot_serial += 1;
                missile.serial = f.shot_serial;
                f.missiles.push(missile);
                f.shots_fired += 1;
                f.sounds.push(MISSILE_SOUND);
            }
            continue;
        }
        for _ in 0..fired {
            let mut shot = Shot::new(muzzle, d, &m, g.damage);
            shot.kind = g.kind;
            // FUN_140231db0: the nearest enemy to the ship whose way from
            // the muzzle lies within 5 degrees of the shot.
            shot.target = targets
                .iter()
                .filter(|(_, at)| {
                    let to: [f32; 3] = std::array::from_fn(|k| at[k] - muzzle[k]);
                    let l = (to[0] * to[0] + to[1] * to[1] + to[2] * to[2]).sqrt();
                    l > 1e-6
                        && ((to[0] * d[0] + to[1] * d[1] + to[2] * d[2]) / l)
                            .clamp(-1., 1.)
                            .acos()
                            < gummi::ship::SEARCH_CONE
                })
                .map(|(i, at)| {
                    let to: [f32; 3] = std::array::from_fn(|k| at[k] - ship[k]);
                    (*i, to[0] * to[0] + to[1] * to[1] + to[2] * to[2])
                })
                .filter(|(_, d2)| *d2 < 100_000f32.powi(2)) // DAT_1405b6108
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| i);
            shot.homing = gummi::ship::SEARCH_TURN_DEGREES.to_radians();
            f.shots.push(shot);
            f.shots_fired += 1;
            f.sounds.push(SHOT_SOUND);
        }
    }
    // FUN_1402228b0: the shot moves, then turns toward its target while
    // the target lives.
    {
        let enemies = &f.script.enemies;
        f.shots.retain_mut(|s| {
            let alive = s.tick(1.);
            if let Some(t) = s.target {
                match enemies.get(t).filter(|e| !e.destroyed() && !e.gone) {
                    Some(e) => s.steer(from_frame(&frame.matrix, e.position), 1.),
                    None => s.target = None,
                }
            }
            alive
        });
    }
    // FUN_1401ee780: the stage script at the stage's distance (stage
    // +0x18).
    let param = &f.enemy_param;
    let takers = &f.path_takers;
    let events = f.script.tick(
        frame.distance,
        // FUN_140151ae0: DAT_140716c04, the mission's level that mission
        // select stores (FUN_14024e9e0 -> FUN_140151b50(row + 1)).
        f.level,
        |object| param.get(&object).copied(),
        |object| takers.contains(&object),
        // [I] FUN_1401eae80's rail placement is read as the current rail
        // frame.
        |p| in_frame(&frame.matrix, p),
        1.,
    );
    for e in events {
        let tick = f.tick;
        let entry = match e {
            gummi::enemy::Event::Zone { index, group } => {
                serde_json::json!({"event":"gummi_zone","tick":tick,"index":index,"group":group,
                    "distance":frame.distance})
            }
            gummi::enemy::Event::Cue(c) => stage_cue(f, c),
            gummi::enemy::Event::Spawn {
                enemy,
                group,
                object,
                position,
                hp,
            } => {
                if let Some(program) = f.programs.get(&object).cloned() {
                    start_script(f, enemy, &program, &frame);
                }
                serde_json::json!({"event":"gummi_spawn","tick":tick,"group":group,
                "object":object,"position":position,"hp":hp,"enemy":enemy})
            }
        };
        f.log.push(entry);
    }
    run_scripts(f, &frame, &models);
    update_prizes(f, &frame);
    treasure::update(f);
    f.last_matrix = Some(frame.matrix);
    // The enemy shots (FUN_14023d8d0) and their hits on the ship
    // (FUN_14021ee20 -> FUN_1401ff340).
    let ship_at = ship_place(f, &frame);
    let anchor = frame.position;
    let mut struck = Vec::new();
    let tick = f.tick;
    {
        let Flight {
            enemy_flying,
            ship,
            param,
            ..
        } = &mut *f;
        enemy_flying.retain_mut(|s| {
            if !s.tick_enemy(1., anchor) {
                return false;
            }
            let d: f32 = (0..3).map(|k| (s.position[k] - ship_at[k]).powi(2)).sum();
            if d.sqrt() <= HIT_REACH {
                if ship.hit(param, s.damage) {
                    struck.push(s.damage);
                }
                return false;
            }
            true
        });
        // [Tour aid] KH2RW_GUMMI_DESTROY=<tick>: a hit of the ship's whole HP
        // then.
        if visual::env::var("KH2RW_GUMMI_DESTROY").and_then(|v| v.trim().parse::<u64>().ok())
            == Some(tick)
            && let Some(max) = ship.hp.map(|h| h.max)
            && ship.hit(param, max)
        {
            struck.push(max);
        }
    }
    for damage in struck {
        // The ship's next update sees the hit's flag 1 and takes medal
        // value off (FUN_140207db0).
        f.medal.hit(f.level);
        f.score.ship_hit();
        f.ship_hit_effects += 1;
        let tick = f.tick;
        let hp = f.ship.hp.map(|h| (h.hp, h.max, h.kind, h.low()));
        f.log.push(
            serde_json::json!({"event":"gummi_ship_hit","tick":tick,"damage":damage,
            "hits":f.ship.hits_taken,"damage_total":f.ship.damage_taken,"hp":hp,
            "medal_value":f.medal.value}),
        );
    }
    update_rank(f);
    // The ship destroyed (flag 0x10, FUN_14020fdc0(6); FUN_1401fe240 state
    // 4): battle phase 10 (FUN_1401e1ba0) instead of the goal's, the HUD
    // closes (`hud`), the camera holds and orbits, the screen fades out and
    // the game-over list (mode 0x34) follows in the world map.
    // FUN_1401fe240 also starts the destruction's effect (element 2 on the
    // ship's matrix, `fx`). [Not built] The parts' break (FUN_1401fa630) and
    // the sound 0x1e0's change. With the revive ability unused the ship
    // goes to state 5 instead (FUN_1401fe240): hidden, back with the
    // ability's share of its HP at 120 ticks (effect 5), playing at 240;
    // the flight goes on. [Not built] The destruction's effect freed at 30.
    // Case 5 counts from the frame after the destruction.
    match f.ship.revive_tick(&f.abilities, 1.) {
        gummi::ship::ReviveStep::Back => {
            let (tick, hp) = (f.tick, f.ship.hp.map(|h| h.hp));
            f.log
                .push(serde_json::json!({"event":"gummi_ship_back","tick":tick,"hp":hp}));
            f.ship_revive_effect = true;
        }
        gummi::ship::ReviveStep::Playing => {
            let tick = f.tick;
            f.log
                .push(serde_json::json!({"event":"gummi_ship_revived","tick":tick}));
        }
        gummi::ship::ReviveStep::Waiting => {}
    }
    if f.ship.state == gummi::ship::State::Dead
        && f.failure.is_none()
        && f.ship.try_revive(&f.abilities)
    {
        let tick = f.tick;
        f.log
            .push(serde_json::json!({"event":"gummi_ship_revive","tick":tick}));
        f.ship_destroy_effect = true;
    }
    if f.ship.state == gummi::ship::State::Dead && f.failure.is_none() {
        let tick = f.tick;
        f.log
            .push(serde_json::json!({"event":"gummi_ship_destroyed","tick":tick}));
        f.failure = Some(gummi::goal::Failure::default());
        f.camera.held = true;
        f.ship_destroy_effect = true;
    }
    if let Some(mut failure) = f.failure {
        let step = failure.tick(1.);
        f.failure = Some(failure);
        if let Some(step) = step {
            use gummi::goal::FailStep;
            match step {
                FailStep::Orbit => {
                    let rng = &mut f.prize_rng;
                    f.orbit = Some(gummi::rail::Orbit::new(|| rng.draw()));
                }
                FailStep::FadeOut => {
                    f.fader = Some(gummi::goal::Fader::white_out(gummi::goal::FAIL_HOLD));
                    f.music_fade = Some(FAIL_MUSIC_FADE);
                    f.key_fades.push((ROUTE_SOUND_KEY, ROUTE_SOUND_FADE));
                }
                FailStep::Menu => {
                    f.failed = true;
                    f.finished = true;
                }
            }
            let tick = f.tick;
            f.log
                .push(serde_json::json!({"event":"gummi_fail_step","tick":tick,
                "step":format!("{step:?}"),"orbit":f.orbit.map(|o| [o.yaw_rate, o.pitch_rate])}));
        }
    }
    if f.tick.is_multiple_of(30) {
        let tick = f.tick;
        let on_paths: Vec<_> = f
            .scripted
            .iter()
            .filter_map(|(k, _)| {
                let e = &f.script.enemies[*k];
                e.follower.map(|_| serde_json::json!([k, e.position]))
            })
            .collect();
        if !on_paths.is_empty() {
            f.log
                .push(serde_json::json!({"event":"gummi_path_enemies","tick":tick,
                "enemies":on_paths}));
        }
    }
    // The shots against the enemies (stage space); a shot that strikes one
    // is spent [I].
    let mut hits = Vec::new();
    if f.lock_on {
        lock_on(f, &frame);
    }
    {
        // FUN_14023d160 for each missile: one touching the lock-on's target
        // hurts it (FUN_14021a000; no other enemy, and none with no
        // target) and is spent [I: the exe lets it live on for record
        // +0x20 ticks, harmless]; then FUN_140219c90 steers, moves and
        // ages it. [I] The field's place (FUN_1401e9830) is the rail
        // frame's origin.
        let target = f.lock.and_then(|i| {
            f.script
                .enemies
                .get(i)
                .map(|e| (i, from_frame(&frame.matrix, e.position)))
        });
        let forward = f.field.to_rail([0., 0., 1.]);
        let up = f.field.to_rail([0., 1., 0.]);
        let Flight {
            missiles,
            missile_hits,
            script,
            ..
        } = &mut *f;
        missiles.retain_mut(|m| {
            if let Some((i, _)) = target {
                let at = in_frame(&frame.matrix, m.position);
                if let Some(destroyed) = script.shot_at(i, at, m.touch, m.damage) {
                    hits.push((i, destroyed));
                    // FUN_14021a290 plays nothing for a kill (result 1).
                    if !destroyed {
                        missile_hits.push((m.kind, true, at));
                    }
                    return false;
                }
            }
            m.tick(target.map(|t| t.1), [0.; 3], forward, up, 1.)
        });
    }
    {
        let Flight {
            shots,
            script,
            tick,
            spark_hits,
            bombs,
            bomb_blasts,
            log,
            ..
        } = &mut *f;
        shots.retain(|s| {
            let at = in_frame(&frame.matrix, s.position);
            match script.shot(at, HIT_REACH, s.damage) {
                Some(h) => {
                    hits.push(h);
                    spark_hits.push(at);
                    false
                }
                None => true,
            }
        });
        // FUN_14023d160 for each bomb: a flying one touching an enemy
        // starts its blast (and its effect, FUN_140218d90); a blasting one
        // hurts every enemy in reach (FUN_140218900, FUN_140214190: the
        // attack times the tick and the ship's factor); then it moves and
        // ages (FUN_14023d010). [I] The map collision (FUN_140171160 type
        // 0xf) is not tested.
        for b in bombs.iter_mut() {
            let at = in_frame(&frame.matrix, b.position);
            match b.state {
                gummi::ship::BombState::Flying => {
                    if script.touches(at, b.touch) {
                        b.explode();
                        bomb_blasts.push((b.kind, at));
                    }
                }
                gummi::ship::BombState::Blast => {
                    hits.extend(script.blast(at, b.blast, b.damage));
                }
                _ => {}
            }
            b.tick(1.);
        }
        bombs.retain(|b| b.state != gummi::ship::BombState::Done);
        for (kind, at) in bomb_blasts.iter() {
            log.push(serde_json::json!({"event":"gummi_bomb_blast","tick":*tick,
                "kind":kind,"at":at}));
        }
        // [Tour aid] KH2RW_GUMMI_TREASURE_SHOT=<ticks>: every so many ticks
        // a shot of 1e6 damage at each enemy carrying a treasure, so an
        // unattended flight drops them.
        if visual::env::var("KH2RW_GUMMI_TREASURE_SHOT")
            .and_then(|v| v.trim().parse::<u64>().ok())
            .is_some_and(|n| n > 0 && tick.is_multiple_of(n))
        {
            let carriers: Vec<[f32; 3]> = script
                .enemies
                .iter()
                .filter(|e| !e.destroyed() && !e.gone)
                .filter(|e| gummi::treasure::carried(&e.params) != 0)
                .map(|e| e.position)
                .collect();
            hits.extend(
                carriers
                    .into_iter()
                    .filter_map(|at| script.shot(at, 1., 1_000_000)),
            );
        }
    }
    for (enemy, destroyed) in hits {
        let tick = f.tick;
        // FUN_140214350 (killed): unless obj+0x470 bit 9, the destroy;
        // unless bit 11, the reward (the result's count, the ship's share,
        // FUN_1402144f0's body) and a carried treasure (obj+0x21c) the save
        // lacks, or else the prizes (FUN_140214570).
        if destroyed {
            let flags = f
                .scripted
                .iter()
                .find(|(i, _)| *i == enemy)
                .map_or(0, |(_, s)| s.state.flags_470);
            if flags & 0x200 == 0 && flags & 0x800 == 0 {
                f.rewards += 1;
                let object = f.script.enemies[enemy].object;
                score_destroyed(f, object);
                if !treasure::drop(f, enemy)
                    && let Some(r) = f.enemy_records.get(&object)
                {
                    let (kind0, kind2) = (r[0xd], r[0xe]);
                    f.log.push(serde_json::json!({"event":"gummi_enemy_prizes",
                        "tick":tick,"enemy":enemy,"kind0":kind0,"kind2":kind2,
                        "on":"destroy"}));
                    queue_prizes(f, enemy, kind0, kind2);
                }
            }
        } else {
            // FUN_140214190 -> FUN_140233a10: a hit that leaves it standing.
            f.score.enemy_hit(f.medal.value);
        }
        let e = f.script.enemies[enemy];
        f.log.push(
            serde_json::json!({"event":"gummi_hit","tick":tick,"enemy":enemy,
            "object":e.object,"hp":e.hp,"destroyed":destroyed,
            "destroyed_total":f.script.destroyed,"destroyed_count":destroyed_count(f),
            "score":f.score.value}),
        );
    }
    if f.tick.is_multiple_of(20) {
        let s = &f.ship;
        let world = in_frame(&frame.matrix, s.offset);
        // [Check] The rail's travel against its frame's z axis.
        let ahead = f.rail.at(f.progress + 2.).map(|n| {
            let d: [f32; 3] = std::array::from_fn(|k| n.position[k] - frame.position[k]);
            d[0] * frame.matrix[2][0] + d[1] * frame.matrix[2][1] + d[2] * frame.matrix[2][2]
        });
        let entry = serde_json::json!({"event":"gummi_ship","tick":f.tick,"offset":s.offset,
            "speed":s.speed,"bank":s.bank,"roll":s.roll,"dodging":s.dodging,
            "invincible":s.invincible,"world":world,"shots":f.shots.len(),
            "fired":f.shots_fired,"shot_z":f.shots.last().map(|s| s.position[2]),
            "travel_along_z":ahead});
        f.log.push(entry);
    }
    // FUN_1401e8c80 -> battle phase 0xe: FUN_1402104b0 guards the ship and
    // the clear sequence runs (`gummi::goal`) until the result screen.
    if f.goal.is_none() && f.failure.is_none() && f.rail.at_goal(f.progress) {
        let (tick, progress) = (f.tick, f.progress);
        f.log
            .push(serde_json::json!({"event":"gummi_goal","tick":tick,"progress":progress}));
        f.ship.guard_for_goal();
        f.goal = Some(gummi::goal::GoalEvent::default());
    }
    if let Some(mut goal) = f.goal {
        for step in goal.tick(1.) {
            use gummi::goal::Step;
            let tick = f.tick;
            match step {
                Step::Start => {
                    f.goal_effect_start = true;
                    f.sounds.push(gummi::goal::SOUND);
                    f.music_fade = Some(GOAL_MUSIC_FADE);
                    f.key_fades.push((ROUTE_SOUND_KEY, ROUTE_SOUND_FADE));
                }
                Step::Carry { ahead } => {
                    f.goal_effect = Some(ahead);
                    continue;
                }
                // FUN_1401ffc00 also stops the score (FUN_140207ac0); the
                // goal's task starts unless one runs.
                Step::ShipGoal => {
                    f.ship.reach_goal();
                    f.score.stopped = true;
                    if f.goal_task.is_none() {
                        f.goal_task = Some(gummi::goal::GoalTask::default());
                    }
                }
                Step::FadeOut => {
                    f.fader = Some(gummi::goal::Fader::white_out(gummi::goal::FADE_TICKS));
                }
                Step::Result => f.finished = true,
            }
            f.log
                .push(serde_json::json!({"event":"gummi_goal_step","tick":tick,
                "step":format!("{step:?}"),"ship":format!("{:?}",f.ship.state),
                "offset":f.ship.offset,"score":f.score.value,"medal_value":f.medal.value,
                "medal_best":f.medal.best}));
        }
        f.goal = Some(goal);
    }
    goal_task(f);
    if let Some(fader) = f.fader.as_mut() {
        f.fade = fader.tick(1.);
    }
    if let Some((fader, _)) = f.stage_fader.as_mut() {
        f.stage_fade = fader.tick(1.);
    }
    if f.finished {
        return;
    }
    // The stage plays (state 2): one unit a frame.
    f.progress += 1.;
    if f.tick.is_multiple_of(600) {
        let (tick, progress, eye) = (f.tick, f.progress, f.view.map(|v| v.eye));
        f.log.push(
            serde_json::json!({"event":"gummi_rail","tick":tick,"progress":progress,"eye":eye}),
        );
    }
}

fn present(flight: Res<Flight>, mut cameras: Query<&mut Transform, With<FlightCamera>>) {
    let (Some(view), Ok(mut transform)) = (flight.view, cameras.single_mut()) else {
        return;
    };
    *transform = Transform::from_translation(to_scene(view.eye))
        .looking_at(to_scene(view.look), to_scene(view.up));
}

/// [Test] Frames of the pause before a capture due during it is taken.
const PAUSE_CAPTURE_WAIT: u64 = 40;

fn finish(
    mut commands: Commands,
    mut flight: ResMut<Flight>,
    mut time: ResMut<Time<Virtual>>,
    mut exit: MessageWriter<AppExit>,
    mut closed: MessageReader<bevy::window::WindowCloseRequested>,
) {
    // (A test faster than real time takes none.)
    if audio::test_pace::on() {
        flight.captures_taken = flight.captures.len();
    }
    if let Some(dir) = flight.autoplay.clone()
        && !flight.capture_pending
        && let Some(&at) = flight.captures.get(flight.captures_taken)
        && flight.tick >= at
        // A capture due while paused waits for the menu to settle.
        && (!flight.paused || flight.pause_frames >= PAUSE_CAPTURE_WAIT)
    {
        flight.capture_pending = true;
        time.pause();
        let index = flight.captures_taken;
        let path = dir.join(format!("gummi-{index:02}.png"));
        let tick = flight.tick;
        commands.spawn(Screenshot::primary_window()).observe(
            move |captured: On<ScreenshotCaptured>,
                  mut flight: ResMut<Flight>,
                  mut time: ResMut<Time<Virtual>>| {
                let image = captured
                    .image
                    .clone()
                    .try_into_dynamic()
                    .expect("flight capture");
                let mut file = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&path)
                    .expect("new private capture");
                image
                    .write_to(&mut file, image::ImageFormat::Png)
                    .expect("capture encode");
                flight.capture_pending = false;
                flight.captures_taken += 1;
                flight
                    .log
                    .push(serde_json::json!({"event":"capture","index":index,"tick":tick}));
                time.unpause();
            },
        );
    }
    let window_closed = closed.read().count() > 0;
    // A finished flight ends once no capture is being written (captures
    // asked for after its end are skipped).
    if !(window_closed || (flight.finished && !flight.capture_pending)) {
        return;
    }
    for line in flight.log.drain(..) {
        println!("{line}");
    }
    // The result string carries the score, the best medal value and the
    // script's destroyed count.
    // A destroyed ship hands back the place for its game-over list (the
    // last field, 1).
    // (A chain test's unattended flight hands back too, as a person's.)
    if !window_closed
        && (flight.autoplay.is_none() || crate::save_files::chain_test())
        && let Some(back) = &flight.back
    {
        let mut wm = back.clone();
        wm.gummi_result = Some([
            u32::from(flight.route),
            u32::from(flight.level),
            u32::from(flight.ex),
            // (Never below 0; the map reads them as such.)
            u32::try_from(flight.score.value).unwrap_or(0),
            u32::try_from(flight.medal.best).unwrap_or(0),
            destroyed_count(&flight),
            u32::from(flight.rank.value),
            u32::from(flight.rank.up),
            u32::from(result_end(&flight)),
        ]);
        // FUN_1401e2080 wrote the pause menu's choices into the save's
        // settings word; they go back with the result.
        wm.gummi_settings = Some(flight.settings.bits());
        // The chosen ship, for Retry (FUN_1401e1630 flies the plan in the
        // save's ship slot again; the rewrite's world map is a new part).
        wm.gummi_plan = flight.plan;
        wm.gummi_custom = flight.custom;
        wm.gummi_advice = flight.advice_seen.clone();
        wm.gummi_found = flight.treasures.found.clone();
        crate::save_files::start_part(crate::host::Request::WorldMap(wm));
    }
    exit.write(AppExit::Success);
}

/// The result's last field: 0 cleared, 1 the ship destroyed (the
/// game-over list), or the pause menu's 2 Retry, 3 Gummi Menu, 4 World Map.
fn result_end(f: &Flight) -> u8 {
    use visual::gummi_pause::Choice;
    match f.quit {
        Some(Choice::Retry) => 2,
        Some(Choice::GummiMenu) => 3,
        Some(Choice::WorldMap) => 4,
        _ => u8::from(f.failed),
    }
}

/// Decodes a flight for the host (`crate::host`): `kh2fm gummi <Steam-root>
/// <manifest> --route <1..9> --level <1..3> [--ex] [--wm <arg>]...
/// [--autoplay <new-capture-dir> [--captures t1,t2,...]]`.
/// What starts a flight.
#[derive(Clone, Debug, PartialEq)]
pub struct GummiOptions {
    /// The selected source: Steam root and manifest.
    pub root: PathBuf,
    pub manifest: PathBuf,
    /// `--route <1..9>`, `--level <1..3>`, `--ex`.
    pub route: u8,
    pub level: u8,
    pub ex: bool,
    /// The chosen ship (DAT_140aef488..): `--plan <id>` (a planinfo plan) or
    /// `--custom <k>` (a saved ship in the handed save). With neither,
    /// `--ship <n>` takes `gumimenu/planset.bin` entry n.
    pub ship: usize,
    pub plan: Option<i16>,
    pub custom: Option<usize>,
    /// The world map to hand the result back to (`--wm <arg>`... on a
    /// command line: its options), with the save it handed over.
    pub back: Option<crate::world_map::WorldMapOptions>,
    pub autoplay: Option<PathBuf>,
    /// `--captures t1,t2,...`: the unattended run's capture ticks.
    pub captures: Option<Vec<u64>>,
}

impl GummiOptions {
    /// Route 1, level 1 of this source, with nothing else set.
    pub fn new(root: PathBuf, manifest: PathBuf) -> Self {
        Self {
            root,
            manifest,
            route: 1,
            level: 1,
            ex: false,
            ship: 0,
            plan: None,
            custom: None,
            back: None,
            autoplay: None,
            captures: None,
        }
    }

    /// `gummi`'s command line: `<Steam-root> <manifest>` and options.
    pub fn from_args(args: &[PathBuf]) -> Result<Self, String> {
        let [root, manifest, flags @ ..] = args else {
            return Err("usage: kh2fm gummi <Steam-root> <manifest> --route <1..9> --level <1..3> [--ex] [--wm <arg>]... [--autoplay <new-capture-dir> [--captures t1,t2,...]]".into());
        };
        let mut o = Self::new(root.clone(), manifest.clone());
        o.add_flags(flags)?;
        Ok(o)
    }

    /// The options after the two paths. `--wm` arguments add to the world
    /// map handed back.
    pub fn add_flags(&mut self, flags: &[PathBuf]) -> Result<(), String> {
        self.read_flags(flags).map_err(|e| e.to_string())
    }

    fn read_flags(&mut self, flags: &[PathBuf]) -> Result<(), Box<dyn std::error::Error>> {
        let mut back = Vec::new();
        let mut options = flags.iter();
        while let Some(option) = options.next() {
            let mut value = || -> Result<String, Box<dyn std::error::Error>> {
                Ok(options
                    .next()
                    .and_then(|v| v.to_str())
                    .ok_or("option value absent")?
                    .to_owned())
            };
            match option.to_str() {
                Some("--route") => self.route = value()?.parse()?,
                Some("--level") => self.level = value()?.parse()?,
                Some("--ex") => self.ex = true,
                Some("--ship") => self.ship = value()?.parse()?,
                Some("--plan") => self.plan = Some(value()?.parse::<i16>()?),
                Some("--custom") => self.custom = Some(value()?.parse::<usize>()?),
                Some("--wm") => back.push(PathBuf::from(value()?)),
                Some("--autoplay") => self.autoplay = Some(PathBuf::from(value()?)),
                Some("--captures") => {
                    self.captures = Some(
                        value()?
                            .split(',')
                            .map(|v| v.trim().parse::<u64>())
                            .collect::<Result<_, _>>()?,
                    );
                }
                _ => return Err("unknown gummi option".into()),
            }
        }
        if !back.is_empty() {
            match &mut self.back {
                Some(wm) => wm.add_flags(&back)?,
                None => {
                    let mut wm = crate::world_map::WorldMapOptions::new(
                        self.root.clone(),
                        self.manifest.clone(),
                    );
                    wm.add_flags(&back)?;
                    self.back = Some(wm);
                }
            }
        }
        Ok(())
    }

    /// Unattended (captures, or a world map that was): the window stays
    /// behind the owner's.
    pub fn unattended(&self) -> bool {
        self.autoplay.is_some() || self.back.as_ref().is_some_and(|w| w.unattended())
    }
}

pub fn prepare(options: GummiOptions) -> Result<crate::host::Part, Box<dyn std::error::Error>> {
    let GummiOptions {
        root,
        manifest,
        route,
        level,
        ex,
        ship: ship_plan,
        plan: flown_plan,
        custom: custom_ship,
        back,
        autoplay,
        captures,
    } = options;
    let captures = captures.unwrap_or_else(|| vec![60, 600, 1800, 3600, 6000]);
    let args = [root, manifest];
    if !(1..=9).contains(&route) || !(1..=3).contains(&level) {
        return Err("--route is 1..9 and --level 1..3".into());
    }
    let source = ProbeSource::bind_session(&args[0], &args[1])?;
    if let Some(dir) = &autoplay {
        source.output_path(&dir.join("gummi-00.png"))?;
        if !dir.is_dir() || std::fs::read_dir(dir)?.next().is_some() {
            return Err("autoplay capture directory must exist and be empty".into());
        }
    }
    source.verify_session()?;
    let mut library = Library::open(&source)?;
    // The stage file's route is 0-based ("gm00a" is route 1, level 1).
    let path = data::gummi_stage::path(route - 1, level);
    let stage = data::gummi_stage::read(&library.read(&path)?)?;
    let map = library.read(&stage.map)?;
    let replacements = library
        .read_map_replacements(&stage.map)
        .unwrap_or_default();
    let room = visual::room::load_room_archive(&map, None, &replacements)?;
    // The models' bounds (engine space), for the run log.
    let bounds: Vec<_> = room
        .rooms
        .iter()
        .map(|r| {
            let mut lo = [f32::MAX; 3];
            let mut hi = [f32::MIN; 3];
            for v in r.model.chunks.iter().flat_map(|c| &c.vertices) {
                for k in 0..3 {
                    lo[k] = lo[k].min(f32::from_bits(v.position_bits[k]));
                    hi[k] = hi[k].max(f32::from_bits(v.position_bits[k]));
                }
            }
            serde_json::json!([String::from_utf8_lossy(&r.name), lo, hi])
        })
        .collect();
    let rail = Rail {
        points: stage
            .rail
            .iter()
            .map(|p| Point {
                position: p.position,
                rotation: p.rotation,
                distance: p.distance,
            })
            .collect(),
    };
    eprintln!(
        "Gummi flight {path}: map {}, {} rail points. [Not built] enemies and HUD.",
        stage.map,
        rail.points.len()
    );
    let start = serde_json::json!({"event":"gummi_flight","stage":path,"map":stage.map,
        "rail":rail.points.len(),"route":route,"level":level,"ex":ex,"bounds":bounds,
        "rail_first":rail.points.first().map(|p| p.position),"rail_last":rail.points.last().map(|p| p.position)});
    // FUN_1401fbd60 / FUN_1401fbd10(0) and FUN_1401f0590.
    let param = PlayerParam::read(&library.read("gumibattle/playerparam.bin")?, 0)
        .ok_or("playerparam.bin has no record 0")?;
    // The stage script's zones and spawn groups (FUN_1401efb50) and the
    // enemies' records (FUN_1401f27b0).
    let mut script = gummi::enemy::Script::new(
        stage
            .zones()
            .iter()
            .map(|z| gummi::enemy::Zone {
                group: z.group,
                distance: z.distance,
                chained: z.chained != 0,
            })
            .collect(),
        stage
            .spawn_groups()
            .iter()
            .map(|g| gummi::enemy::Group {
                zone: g.zone,
                delay: g.delay,
                position: g.position,
                rail_relative: g.rail_relative != 0,
                wave_pause: g.wave_pause,
                waves: g.waves,
                difficulty: g.difficulty,
                held: g.held != 0,
                formation: g.formation,
                interval: g.interval,
                path: g.path,
                slots: g.slots,
                params: g.params,
            })
            .collect(),
    );
    // Script tables 3 to 6: the zones' cues.
    for (k, table) in [
        (3, gummi::enemy::CueTable::Camera),
        (4, gummi::enemy::CueTable::Alert),
        (5, gummi::enemy::CueTable::Fade),
        (6, gummi::enemy::CueTable::Ex),
    ] {
        script
            .cues
            .extend(stage.cues(k).iter().map(|c| gummi::enemy::Cue {
                table,
                zone: c.zone,
                kind: c.kind,
                sub: c.sub,
                levels: c.levels,
                value: c.value,
            }));
    }
    // Script table 2 (FUN_1401efb50's gb::PATH list).
    let paths = stage.paths();
    script.path_ids = paths.iter().map(|p| p.id).collect();
    script.paths = paths
        .into_iter()
        .map(|p| gummi::path::Path {
            flags: p.flags,
            offset: p.offset,
            points: p.points,
            ups: p.ups,
        })
        .collect();
    let path_takers = path_takers(&mut library);
    let params = library
        .read("gumibattle/enemyparam.bin")
        .ok()
        .and_then(|b| data::gummi_table::read_enemyparam(&b))
        .unwrap_or_default();
    let enemy_param: std::collections::HashMap<i32, (i32, f32)> =
        params.iter().map(|e| (e.object, (e.hp, e.scale))).collect();
    let enemy_records: std::collections::HashMap<i32, [u8; 64]> =
        params.iter().map(|e| (e.object, e.raw)).collect();
    eprintln!(
        "Gummi script: {} zones, {} spawn groups ({} on the rail), {} enemy records",
        stage.zones().len(),
        stage.spawn_groups().len(),
        stage
            .spawn_groups()
            .iter()
            .filter(|g| g.rail_relative != 0)
            .count(),
        enemy_param.len()
    );
    let programs = enemy_programs(&mut library, &stage);
    // The spawn slots whose enemy carries a treasure (obj+0x21c).
    let carriers: Vec<(usize, usize, u32)> = stage
        .spawn_groups()
        .iter()
        .enumerate()
        .flat_map(|(g, group)| {
            group
                .params
                .iter()
                .enumerate()
                .map(move |(k, p)| (g, k, gummi::treasure::carried(p)))
        })
        .filter(|c| c.2 != 0)
        .collect();
    eprintln!("Gummi treasures carried (group, slot, place): {carriers:?}");
    // The save the world map handed over (its `load_image`).
    let save_image = back
        .as_ref()
        .and_then(|wm| wm.load_image.as_ref())
        .and_then(|p| crate::test_room::game_save::read_image(p).ok());
    // The flown ship's blueprint (DAT_140aef488): a saved ship
    // (`--custom <k>`, save +0x55a0 + 0x160 + 0x710 k) or a planinfo plan
    // (`--plan <id>`); with neither, the planset entry below and the
    // Highwind's body (`body::load`) as before.
    let flown_bytes: Option<Vec<u8>> = match custom_ship {
        Some(k) => save_image
            .as_ref()
            .and_then(|s| gummi::menu::ship::custom(s.bytes(), k))
            .filter(|p| !p.is_empty())
            .map(|p| p.0.to_vec()),
        None => flown_plan.and_then(|id| {
            let info = library.read("gumimenu/us/planinfo.bar").ok()?;
            let info = gummi::blueprint::PlanInfo::read(&info)?;
            info.plan(id).map(|p| p.0.to_vec())
        }),
    };
    if custom_ship.is_some() && flown_bytes.is_none() {
        eprintln!(
            "Gummi ship: saved ship {custom_ship:?} not in the handed save; the default flies"
        );
    }
    // FUN_1401fb8b0 -> FUN_14052e5d0: the ship's HP from its blueprint.
    let ship_hp = (|| -> Option<i32> {
        let plans = library.read("gumimenu/planset.bin").ok()?;
        let table = data::bar::read_bar(&plans).ok()?;
        let e = table.entries.get(ship_plan)?;
        let plan = match &flown_bytes {
            Some(b) => b.as_slice(),
            None => plans.get(e.offset as usize..e.offset as usize + e.size as usize)?,
        };
        let blocks = library.read("gumimenu/gumiblockdata.bin").ok()?;
        let deco = library.read("gumibattle/decogumiparam.bin").ok()?;
        data::gummi_table::blueprint_hp(plan, &blocks, &deco)
    })();
    eprintln!(
        "Gummi ship: planset entry {ship_plan}, plan {flown_plan:?}, saved ship {custom_ship:?}, HP {ship_hp:?}"
    );
    // FUN_1401fb8b0: the ship's attack (+0x10: the blocks' decogumiparam +8,
    // FUN_14052f960) and its ability blocks' abilityparam sums, of which
    // +0x12 is the pick-up reach (FUN_140225ce0, into the HP's +0x48).
    let ship_numbers = (|| -> Option<(i32, [i32; 11], gummi::ship::AbilityNumbers)> {
        let plans = library.read("gumimenu/planset.bin").ok()?;
        let table = data::bar::read_bar(&plans).ok()?;
        let e = table.entries.get(ship_plan)?;
        let plan = match &flown_bytes {
            Some(b) => b.as_slice(),
            None => plans.get(e.offset as usize..e.offset as usize + e.size as usize)?,
        };
        let blocks =
            gummi::blueprint::read_blocks(&library.read("gumimenu/gumiblockdata.bin").ok()?)?;
        let deco =
            gummi::blueprint::read_deco(&library.read("gumibattle/decogumiparam.bin").ok()?)?;
        let abilities =
            gummi::blueprint::read_abilities(&library.read("gumibattle/abilityparam.bin").ok()?)?;
        let plan = gummi::blueprint::Plan(plan);
        Some((
            plan.stats(&blocks, &deco)[4],
            plan.ability_sums(&blocks, &abilities),
            gummi::ship::AbilityNumbers::from_records(&plan.ability_records(&blocks, &abilities)),
        ))
    })();
    eprintln!("Gummi ship: attack and ability sums {ship_numbers:?}");
    let (ship_attack, ship_abilities, ship_ability_numbers) =
        ship_numbers.unwrap_or((0, [0; 11], Default::default()));
    let ship_reach = ship_numbers.map(|(_, sums, _)| sums[5]);
    eprintln!("Gummi ship: pick-up reach {ship_reach:?}");
    // FUN_140207950: the rank.bin row of this route and level (EX flights
    // take the same row).
    let rank_row = library
        .read("gumibattle/rank.bin")
        .ok()
        .and_then(|b| data::gummi_table::read_rank(&b))
        .and_then(|rows| {
            rows.into_iter()
                .find(|r| r.route == route - 1 && r.level == level)
        })
        .map(|mut r| {
            // [Tour aid] KH2RW_GUMMI_RANK_SHARE=<f>: the thresholds times f,
            // so an unattended flight reaches the ranks.
            if let Some(f) = visual::env::var("KH2RW_GUMMI_RANK_SHARE")
                .and_then(|v| v.trim().parse::<f32>().ok())
            {
                r.thresholds = r.thresholds.map(|t| (t as f32 * f) as i32);
            }
            r
        });
    // FUN_140209980 on the saved record (FUN_1402c76f0): its +0x19 is 1 and
    // +0x1d (cleared) is 0. The save is the one the world map handed over.
    let saved = save_image.as_ref().map(|save| {
        gummi::record::route_missions(save.bytes(), route)[usize::from(ex)][usize::from(level - 1)]
    });
    let rank_skip = saved.is_some_and(|m| m.level == 1 && !m.cleared);
    // DAT_1409ba860: the pause menu's choices kept in the save.
    let settings = visual::gummi_pause::Settings::from_bits(
        save_image
            .as_ref()
            .map_or(0, |s| gummi::record::settings(s.bytes())),
        false,
    );
    // FUN_140208240's table: the treasures enemies may carry.
    let treasures = library
        .read("gumibattle/treasure.bin")
        .ok()
        .and_then(|b| data::gummi_table::read_treasure(&b))
        .map(|table| {
            treasure::Treasures::new(
                &table,
                (route, level, ex),
                save_image.as_ref().map(|s| s.bytes()),
            )
        })
        .unwrap_or_default();
    eprintln!(
        "Gummi rank: row {:?}, skipped {rank_skip}",
        rank_row.as_ref().map(|r| (r.kind, r.thresholds))
    );
    eprintln!(
        "Gummi treasures placed (place, bit, saved): {:?}",
        treasures.placed()
    );
    let mut scripted_ids: Vec<_> = programs.keys().copied().collect();
    scripted_ids.sort_unstable();
    eprintln!("Gummi enemy scripts run for objects {scripted_ids:?} (every call built)");
    // The scripted enemies' models, posed in their sets' first motion.
    let enemy_models = enemy_models(&source, &mut library, &programs);
    eprintln!(
        "Gummi enemy models (object, skinned, motion slots): {:?}",
        {
            let mut ids: Vec<_> = enemy_models
                .iter()
                .map(|(k, m)| {
                    let mut slots: Vec<_> = m.bone_motions.keys().copied().collect();
                    slots.sort_unstable();
                    (*k, m.rigid.is_some() && !m.bone_motions.is_empty(), slots)
                })
                .collect();
            ids.sort_unstable();
            ids
        }
    );
    let ship_body = body::load(&mut library, flown_bytes.as_deref());
    let missile_bytes = library.read("gumibattle/missileparam.bin").ok();
    let missile = missile_bytes
        .as_deref()
        .and_then(|b| MissileParam::read(b, BASIC_GUN_MISSILE));
    let deco = library
        .read("gumibattle/decogumiparam.bin")
        .ok()
        .and_then(|b| gummi::blueprint::read_deco(&b))
        .unwrap_or_default();
    let mut guns = gun_blocks(
        ship_body.as_ref().map_or(&[][..], |b| &b.guns[..]),
        missile_bytes.as_deref(),
        &deco,
    );
    // FUN_140214190: a shot's damage times FUN_1401ffb20's factor for its
    // record's kind, truncated; taken once here since the ship's numbers
    // do not change in flight.
    for g in &mut guns {
        if let Some(m) = g.missile {
            let factor = gummi::ship::damage_factor(ship_attack, &ship_abilities, m.kind);
            g.damage = (factor * g.damage as f32) as i32;
        }
    }
    // FUN_140219c80: a missile gun turns the lock-on on.
    let lock_on = guns.iter().any(|g| g.missile_gun());
    eprintln!(
        "Gummi ship guns: {:?}",
        guns.iter()
            .map(|g| (g.place, g.direction, g.missile.map(|m| m.id), g.damage))
            .collect::<Vec<_>>()
    );
    // The enemies' guns' records (FUN_1401f0340: kinds 0x21..0x25).
    let enemy_missiles: Vec<Option<MissileParam>> = (0..5)
        .map(|id| {
            missile_bytes
                .as_deref()
                .and_then(|b| MissileParam::read(b, id))
        })
        .collect();
    eprintln!(
        "Gummi ship: playerparam max speed {}, hit invincible {}, regen time {}, missile 5 {:?}",
        param.max_speed,
        param.hit_invincible,
        param.regen_time,
        missile.map(|m| (m.speed, m.life)),
    );
    let audio_banks = flight_audio(&mut library, route);
    let (flight_fx, effects) = fx::load(&mut library);
    let flight_hud = hud::load(
        &source,
        &mut library,
        route,
        level,
        ex,
        save_image.as_ref().map(|s| s.bytes()),
    );
    let advice = advice::load(
        &mut library,
        save_image.as_ref().map(|s| s.bytes()),
        gummi::advice::Flight {
            route,
            level,
            first: saved.is_none_or(|m| m.level == 1 && !m.cleared),
        },
    );
    let notice_picked = advice.is_some();
    eprintln!(
        "Gummi advice notice: {:?}",
        advice.as_ref().map(|n| (n.record.id, n.record.page))
    );
    let flight_pause = pause::load(
        &source,
        &mut library,
        save_image.as_ref().map(|s| s.bytes()),
        advice.as_ref().map(|n| n.record.id),
    );
    let autoplaying = autoplay.is_some();
    Ok(crate::host::Part::new(
        "Kingdom Hearts II Re:Written (Gummi flight; rewrite)",
        move |app| {
            app.insert_resource(audio_banks)
                .insert_resource(flight_fx)
                .insert_resource(flight_hud)
                .insert_resource(flight_pause)
                .insert_resource(effects)
                .insert_resource(EnemyModels(enemy_models))
                .insert_resource(DrawnEnemies::default());
            if let Some(b) = ship_body {
                app.insert_resource(b);
            }
            app.insert_resource(Flight {
                route,
                level,
                ex,
                rail,
                camera: Camera::default(),
                field: Field::default(),
                // FUN_1401e7fd0 (phase 3) runs the stage's update once in
                // state 2, so the stage waits through the opening one unit
                // along (its camera trails from there).
                progress: 1.,
                view: None,
                frame: None,
                ship: Ship {
                    hp: ship_hp.map(gummi::ship::Hp::new),
                    y_reverse: settings.y_reverse,
                    ..Ship::default()
                },
                param,
                guns,
                enemy_missiles,
                enemy_shots: 0,
                enemy_flying: Vec::new(),
                shot_serial: 0,
                flashes: Vec::new(),
                spark_hits: Vec::new(),
                rng: enemy::world::Lcg::default(),
                sounds: Vec::new(),
                voice_line: None,
                rewards: 0,
                prizes: Vec::new(),
                prize_rng: gummi::prize::Lcg::default(),
                prize_spawns: Vec::new(),
                medals: 0,
                treasures,
                medal: gummi::medal::Medals::default(),
                score: gummi::score::Score::default(),
                rank: Rank {
                    row: rank_row,
                    skip: rank_skip,
                    ..Rank::default()
                },
                reach: ship_reach.unwrap_or(0) as f32,
                abilities: ship_ability_numbers,
                ship_revive_effect: false,
                last_matrix: None,
                motion_clock: std::collections::HashMap::new(),
                shots: Vec::new(),
                bombs: Vec::new(),
                bomb_blasts: Vec::new(),
                missiles: Vec::new(),
                missile_hits: Vec::new(),
                lock_on,
                lock: None,
                lock_wait: 0.,
                lock_screen: None,
                firing: false,
                lcg: 0,
                shots_fired: 0,
                script,
                enemy_param,
                enemy_records,
                programs,
                scripted: Vec::new(),
                path_takers,
                pad: controller::Pad::default(),
                raw: 0,
                stick: [0.; 3],
                tick: 0,
                finished: false,
                goal: None,
                goal_effect_start: false,
                goal_effect: None,
                ship_hit_effects: 0,
                ship_destroy_effect: false,
                music_fade: None,
                music_go: false,
                keyed_sounds: Vec::new(),
                key_fades: Vec::new(),
                opening: gummi::goal::Opening {
                    notice: notice_picked,
                    ..Default::default()
                },
                approach: None,
                playing_since: None,
                window: false,
                saved,
                treasure_open: false,
                treasure_pressed: 0,
                opening_effect: None,
                goal_task: None,
                fader: None,
                fade: 0.,
                stage_fader: None,
                stage_fade: 0.,
                alert: 0,
                failure: None,
                orbit: None,
                failed: false,
                paused: false,
                pause_frames: 0,
                settings,
                advice,
                advice_seen: Vec::new(),
                music_level: None,
                quit: None,
                back,
                plan: flown_plan,
                custom: custom_ship,
                autoplay,
                captures,
                captures_taken: 0,
                capture_pending: false,
                log: vec![start],
            })
            .insert_resource(StartupRes(Some(room)))
            .insert_resource(Time::<Fixed>::from_hz(TICK_HZ))
            .insert_resource(ClearColor(Color::BLACK))
            .insert_resource(visual::frame_limit::FrameLimit::new(
                visual::frame_limit::ORIGINAL_FPS,
            ))
            .add_systems(Startup, setup)
            .add_systems(
                FixedUpdate,
                (
                    tick,
                    pause::tick,
                    (fx::tick, hud::tick, hud::window_tick)
                        .chain()
                        .run_if(|f: Res<Flight>| !f.paused),
                    play_sounds,
                )
                    .chain(),
            )
            // (After a mod's text box took what is its own.)
            .add_systems(PreUpdate, read_input.after(crate::mods::text_box::take))
            .add_systems(
                Update,
                (
                    present,
                    draw_enemies,
                    body::draw,
                    body::turn_parts,
                    fx::present,
                    hud::draw,
                    hud::window_draw,
                    advice::draw,
                    pause::draw,
                    draw_fade,
                    finish,
                )
                    .chain(),
            );
            // The 2D layer (nothing yet) over the 3D scene, not clearing it.
            visual::overlay::configure_camera(app.world_mut(), 1, true);
            if autoplaying {
                app.add_systems(Startup, |mut time: ResMut<Time<Virtual>>| time.pause());
                app.add_systems(Update, unpause_after_warmup);
            }
        },
    ))
}

/// The screen fader's cover (FUN_14020f630): a white layer over the whole
/// flight at the fader's opacity.
fn draw_fade(
    flight: Res<Flight>,
    frame: Option<ResMut<visual::overlay::Ui2dFrame>>,
    mut images: ResMut<Assets<Image>>,
    mut white: Local<Option<usize>>,
) {
    let stage = flight
        .stage_fader
        .filter(|_| flight.stage_fade > 0.)
        .map(|(_, c)| c);
    let main = flight.fader.is_some() && flight.fade > 0.;
    let (true, Some(mut frame)) = (main || stage.is_some(), frame) else {
        return;
    };
    let w = *white.get_or_insert_with(|| frame.add_sheet(&mut images, vec![255; 4], [1, 1], 1.));
    // [I] The stage's set is drawn under the first set's cover.
    if let Some(c) = stage {
        frame.fill(w, [c[0], c[1], c[2], flight.stage_fade.clamp(0., 1.)]);
    }
    if main {
        frame.fill(w, [1., 1., 1., flight.fade.clamp(0., 1.)]);
    }
}

/// The goal's task (FUN_140231c20): the screen fades out to white over 10
/// ticks; then the enemies' shots in flight (FUN_1401f6050) and every enemy
/// (FUN_140212ee0(0), destroyed at once, not counted) go, and the screen
/// fades back in over 60 ticks.
fn goal_task(f: &mut Flight) {
    use gummi::goal::{Fader, TaskStep};
    let Some(task) = f.goal_task.as_mut() else {
        return;
    };
    let Some(step) = task.tick(1.) else {
        return;
    };
    let mut removed = 0;
    let shots = f.enemy_flying.len();
    match step {
        TaskStep::FlashOut => f.fader = Some(Fader::white_out(gummi::goal::FLASH_OUT_TICKS)),
        TaskStep::Clear => {
            f.enemy_flying.clear();
            for e in &mut f.script.enemies {
                if !e.destroyed() && !e.gone {
                    e.gone = true;
                    removed += 1;
                }
            }
            f.scripted.clear();
            f.fader = Some(Fader::white_in(gummi::goal::FLASH_IN_TICKS));
        }
        TaskStep::End => {}
    }
    let tick = f.tick;
    f.log
        .push(serde_json::json!({"event":"gummi_goal_task","tick":tick,
        "step":format!("{step:?}"),"enemies_removed":removed,"shots_removed":shots}));
}

/// Unattended runs hold the clock for the first frames so the first
/// capture isn't a blank one.
fn unpause_after_warmup(
    mut frames: Local<u32>,
    flight: Res<Flight>,
    mut time: ResMut<Time<Virtual>>,
) {
    *frames += 1;
    if *frames == 30 && !flight.capture_pending {
        time.unpause();
    }
}

/// Runs this program with its arguments; `interactive` = started from the
/// launcher menu.
pub fn main(args: Vec<PathBuf>, _interactive: bool) -> std::process::ExitCode {
    crate::host::run_program("gummi", args)
}

/// The object scripts (model archive `obj/<model>.mdlx`, type 3) of the
/// stage's enemies whose every call `gummi::script::BUILT` carries out.
fn enemy_programs(
    library: &mut Library,
    stage: &data::gummi_stage::Stage,
) -> std::collections::HashMap<i32, std::sync::Arc<Vec<u8>>> {
    let mut out = std::collections::HashMap::new();
    // The flight's own object entries (FUN_1401e2370 loads them first),
    // in 00objentry's format.
    let Ok(objects) = library
        .read("50gumientry.bin")
        .map_err(|e| e.to_string())
        .and_then(|b| data::objentry::read(&b).map_err(|e| e.to_string()))
    else {
        return out;
    };
    let mut ids: Vec<i32> = stage
        .spawn_groups()
        .iter()
        .flat_map(|g| g.slots.iter().filter(|s| s.1 > 0).map(|s| s.0))
        .collect();
    ids.sort_unstable();
    ids.dedup();
    // Why the others are not run, for the console.
    let mut no_program = Vec::new();
    let mut missing: std::collections::BTreeMap<(u16, u16), u32> = Default::default();
    // Each object still short of calls, with the calls it lacks.
    let mut short: Vec<(i32, std::collections::BTreeSet<(u16, u16)>)> = Vec::new();
    for id in ids {
        let Some(entry) = objects.iter().find(|o| o.object_id as i32 == id) else {
            no_program.push((id, "objentry"));
            continue;
        };
        let name = String::from_utf8_lossy(&entry.model_name).into_owned();
        let Ok(archive) = library.read(&format!("obj/{name}.mdlx")) else {
            no_program.push((id, "archive"));
            continue;
        };
        let Ok(table) = data::bar::read_bar(&archive) else {
            no_program.push((id, "bar"));
            continue;
        };
        let Some(payload) = table
            .entries
            .iter()
            .find(|e| e.entry_type == 3 && e.offset >= 0 && e.size != 0)
            .and_then(|e| archive.get(e.offset as usize..e.offset as usize + e.size as usize))
        else {
            no_program.push((id, "no type 3"));
            continue;
        };
        let Ok(code) = data::bdscript::Program::read(payload).and_then(|p| p.direct_graph()) else {
            no_program.push((id, "program"));
            continue;
        };
        // Which triggers reach the reward and prize calls (3:114 / 3:135).
        if let Ok(p) = data::bdscript::Program::read(payload) {
            let mut reach = Vec::new();
            for t in &p.triggers {
                let mut one = data::bdscript::Program::read(payload).ok();
                if let Some(q) = one.as_mut() {
                    q.triggers = vec![t.clone()];
                    if let Ok(code) = q.direct_graph() {
                        let calls: Vec<u16> = code
                            .iter()
                            .filter_map(|i| i.trap())
                            .filter(|c| c.0 == 3 && matches!(c.1, 114 | 135))
                            .map(|c| c.1)
                            .collect();
                        reach.push((t.id, calls));
                    }
                }
            }
            eprintln!("Gummi script {id}: triggers and their 3:114 / 3:135 calls {reach:?}");
        }
        let mut lacks = std::collections::BTreeSet::new();
        for call in code.iter().filter_map(|i| i.trap()) {
            if !gummi::script::BUILT
                .iter()
                .any(|b| b.0 == call.0 && b.1 == call.1)
            {
                lacks.insert(call);
                *missing.entry(call).or_default() += 1;
            }
        }
        if lacks.is_empty() {
            out.insert(id, std::sync::Arc::new(payload.to_vec()));
        } else {
            short.push((id, lacks));
        }
    }
    eprintln!(
        "Gummi enemy scripts: no readable program for {no_program:?}; calls not built: {missing:?}"
    );
    short.sort_by_key(|(id, lacks)| (lacks.len(), *id));
    eprintln!("Gummi enemy scripts short of calls (object: calls): {short:?}");
    out
}

/// The ship's place in the rail's own space: its field offset turned by
/// the field.
fn ship_local(f: &Flight) -> [f32; 3] {
    f.field.to_rail(f.ship.offset)
}

/// FUN_1401abdc0 through the flight's view: `p`'s place on the screen in
/// layout units (512 by 416 from the top left, the exe's screen less
/// DAT_1405b59f0/f4, as the reticle is placed with it); `None` behind the
/// eye. The view's horizontal field of view spans 512 units, its vertical
/// one 416.
fn screen(view: &gummi::rail::View, p: [f32; 3]) -> Option<[f32; 2]> {
    let eye = to_scene(view.eye);
    let forward = (to_scene(view.look) - eye).normalize_or_zero();
    let right = forward.cross(to_scene(view.up)).normalize_or_zero();
    let up = right.cross(forward);
    let v = to_scene(p) - eye;
    let z = v.dot(forward);
    if z <= 0. {
        return None;
    }
    let t = (view.fov * 0.5).tan();
    let vertical = (horizontal_to_vertical(view.fov) * 0.5).tan();
    Some([
        256. + v.dot(right) / z * 256. / t,
        208. - v.dot(up) / z * 208. / vertical,
    ])
}

/// FUN_140219470's lock-on for a ship with a missile gun. Every
/// [`gummi::ship::LOCK_WAIT`] ticks it may take the enemy nearest the ship
/// on the screen (FUN_140219900: living, within
/// [`gummi::ship::LOCK_REACH`] of the ship, within
/// [`gummi::ship::LOCK_SCREEN_SQ`]), unless the ship is firing (its +0x140c
/// bit 9) and its target still lives (FUN_1401e6fd0); it lets its target
/// go once that dies, leaves the reach or the screen.
///
/// Both places on the screen are the 3D view's projection (2048 at the
/// middle, one unit a layout unit) less DAT_1405b59f0/f4 (28672, 29440),
/// so their difference is in layout units. The reticle takes the target's
/// place less those numbers as it is ([`RETICLE_OFFSET`]).
///
/// [I] FUN_1401e7b10's test of the enemy's lock shape is taken as passed,
/// and the target's place is its middle: FUN_1401e6e90 takes its first
/// type-3 collision shape's point when it has one, and those are not read.
fn lock_on(f: &mut Flight, frame: &gummi::rail::Frame) {
    use gummi::ship::{LOCK_REACH, LOCK_SCREEN_SQ, LOCK_WAIT};
    let Some(view) = f.view else {
        return;
    };
    let ship = ship_place(f, frame);
    let living = |e: &gummi::enemy::Enemy| !e.destroyed() && !e.gone;
    let near = |e: &gummi::enemy::Enemy| {
        let d: f32 = (0..3).map(|k| (e.position[k] - ship[k]).powi(2)).sum();
        living(e) && d.sqrt() <= LOCK_REACH
    };
    f.lock_wait = (f.lock_wait - 1.).max(0.);
    let kept = f.firing
        && f.lock
            .and_then(|i| f.script.enemies.get(i))
            .is_some_and(living);
    if !kept && f.lock_wait <= 0. {
        let pick = screen(&view, ship).and_then(|s| {
            f.script
                .enemies
                .iter()
                .enumerate()
                .filter(|(_, e)| near(e))
                .filter_map(|(i, e)| {
                    let p = screen(&view, e.position)?;
                    Some((i, (p[0] - s[0]).powi(2) + (p[1] - s[1]).powi(2)))
                })
                .filter(|(_, d)| *d < LOCK_SCREEN_SQ)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| i)
        });
        if pick != f.lock {
            f.lock = pick;
            f.lock_wait = LOCK_WAIT;
            let tick = f.tick;
            f.log
                .push(serde_json::json!({"event":"gummi_lock","tick":tick,"enemy":pick}));
        }
    }
    f.lock_screen = f
        .lock
        .and_then(|i| f.script.enemies.get(i))
        .filter(|e| near(e))
        .and_then(|e| screen(&view, e.position));
    if f.lock_screen.is_none() {
        f.lock = None;
    }
}

/// FUN_140219470 hands the reticle the target's projected place less
/// DAT_1405b59f0/f4 (28672, 29440), the PS2's numbers in sixteenths of a
/// pixel. The PC's projection is in whole units about 2048, as
/// FUN_1401f3e10 shows by taking 1792 and 1840 (DAT_1405b1cf8/fc) off the
/// same projection for its sprites. So, from a layout place, the reticle
/// sits this far up and left of the target, off the screen.
pub(crate) const RETICLE_OFFSET: [f32; 2] = [1792. - 28672., 1840. - 29440.];

/// The ship's place in stage space.
fn ship_place(f: &Flight, frame: &gummi::rail::Frame) -> [f32; 3] {
    in_frame(&frame.matrix, ship_local(f))
}

/// The field view change sound (FUN_140212650(0xf36d5)).
const VIEW_SOUND: u32 = 0xf36d5;

/// FUN_1401fe860's field buttons (FUN_1401fefc0 the same), on a playing
/// ship that is not under the goal's guard (flag 0x200000) while no
/// scripted turn runs. Logical 0x8000 asks for the next mode and 0x10000
/// for the one before (swapped by the pause menu's Camera setting,
/// DAT_1409ba860 bit 2); one pressed while the other is held asks for the
/// opposite mode, or, mid-turn, the next one the last change's way; 0x20000
/// asks for the opposite. Each plays the change sound. True when one ran.
/// A zone cue's run (FUN_1401ee780's lists), with its log entry.
fn stage_cue(f: &mut Flight, c: gummi::enemy::Cue) -> serde_json::Value {
    use gummi::enemy::CueTable;
    let tick = f.tick;
    let mut entry = serde_json::json!({"event":"gummi_cue","tick":tick,
        "table":format!("{:?}",c.table),"zone":c.zone,"kind":c.kind,"sub":c.sub});
    match c.table {
        // gb::CAMERAC (FUN_1401ee3f0): nothing while the ship is destroyed
        // (FUN_1401ffdd0: +0x5d8 == 4).
        CueTable::Camera => {
            if f.ship.state != gummi::ship::State::Dead {
                f.field.scripted_turn(c.kind, c.sub);
            }
            entry["mode"] = serde_json::json!(f.field.mode);
            entry["request"] = serde_json::json!(f.field.request);
        }
        // gb::ALERT (FUN_1401f4370 / 4320 / 43c0 / 4410): the bit of the
        // turn from the field's mode to the cue's.
        CueTable::Alert => {
            if let Some(target) = Field::cue_mode(c.kind) {
                f.alert |= match f.field.turn_to(target) {
                    1 => 0x20,
                    2 => 0x10,
                    3 => 0x40,
                    _ => 0,
                };
            }
            entry["alert"] = serde_json::json!(f.alert);
        }
        // gb::FADEC: kind 0 fades in, 1 out; sub 0 white, 1 black; over
        // the float in +8.
        CueTable::Fade => {
            let length = f32::from_bits(c.value);
            let colour = if c.sub == 1 { [0.; 3] } else { [1.; 3] };
            let fader = match c.kind {
                0 => Some(gummi::goal::Fader::white_in(length)),
                1 => Some(gummi::goal::Fader::white_out(length)),
                _ => None,
            };
            if let Some(fader) = fader {
                f.stage_fader = Some((fader, colour));
            }
            entry["length"] = serde_json::json!(length);
        }
        // gb::EX: a party voice line (FUN_140217c20 -> FUN_140212420) and a
        // sound (FUN_140212650).
        CueTable::Ex => {
            if c.kind != 0 {
                f.voice_line = Some(u32::from(c.kind));
            }
            if (c.value as i32) > 0 {
                f.sounds.push(c.value);
            }
            entry["sound"] = serde_json::json!(c.value);
        }
    }
    entry
}

fn view_change(f: &mut Flight, held: u64, pressed: u64) -> bool {
    const NEXT: u64 = 0x8000;
    const BEFORE: u64 = 0x1_0000;
    const OPPOSITE: u64 = 0x2_0000;
    if f.field.scripted() || f.ship.goal_guard {
        return false;
    }
    let field = &mut f.field;
    let both =
        (pressed & NEXT != 0 && held & BEFORE != 0) || (pressed & BEFORE != 0 && held & NEXT != 0);
    let swap = f.settings.camera_reverse;
    if both {
        if !field.turning() {
            field.opposite();
        } else if field.reversed() {
            field.previous();
        } else {
            field.next();
        }
    } else if pressed & NEXT != 0 {
        if swap {
            field.previous();
        } else {
            field.next();
        }
    } else if pressed & BEFORE != 0 {
        if swap {
            field.next();
        } else {
            field.previous();
        }
    } else if pressed & OPPOSITE != 0 {
        field.opposite();
    } else {
        return false;
    }
    true
}

fn script_events(f: &mut Flight, enemy: usize, events: Vec<gummi::script::Event>) {
    let tick = f.tick;
    for e in events {
        let entry = match e {
            gummi::script::Event::Weapon { kind } => {
                serde_json::json!({"event":"gummi_weapon","tick":tick,"enemy":enemy,"kind":kind})
            }
            gummi::script::Event::Fire { weapons } => {
                serde_json::json!({"event":"gummi_enemy_fire","tick":tick,"enemy":enemy,
                    "weapons":weapons})
            }
            gummi::script::Event::ShipKnock { direction } => {
                let knocked = f.ship.knock(&f.param, [direction[0], direction[1]]);
                serde_json::json!({"event":"gummi_ship_knock","tick":tick,"enemy":enemy,
                    "direction":direction,"knocked":knocked})
            }
            gummi::script::Event::Reward => {
                f.rewards += 1;
                let object = f.script.enemies[enemy].object;
                score_destroyed(f, object);
                serde_json::json!({"event":"gummi_enemy_reward","tick":tick,"enemy":enemy,
                    "destroyed_count":destroyed_count(f)})
            }
            gummi::script::Event::Prizes { kind0, kind2 } => {
                queue_prizes(f, enemy, kind0, kind2);
                serde_json::json!({"event":"gummi_enemy_prizes","tick":tick,"enemy":enemy,
                    "kind0":kind0,"kind2":kind2})
            }
            gummi::script::Event::Treasure {
                carried,
                kind0,
                kind2,
            } => {
                let dropped = treasure::drop(f, enemy);
                if !dropped {
                    queue_prizes(f, enemy, kind0, kind2);
                }
                serde_json::json!({"event":"gummi_enemy_treasure","tick":tick,"enemy":enemy,
                    "carried":carried,"dropped":dropped,"kind0":kind0,"kind2":kind2})
            }
            gummi::script::Event::Sound { id, position } => {
                if let Ok(id) = u32::try_from(id) {
                    f.sounds.push(id);
                }
                serde_json::json!({"event":"gummi_enemy_sound","tick":tick,"enemy":enemy,
                    "id":id,"position":position})
            }
            // [Not built] The flight's map has no draw groups yet: logged.
            gummi::script::Event::MapGroupOff { group } => {
                serde_json::json!({"event":"gummi_map_group_off","tick":tick,"enemy":enemy,
                    "group":group})
            }
            gummi::script::Event::Leave => {
                let e = &f.script.enemies[enemy];
                serde_json::json!({"event":"gummi_enemy_leave","tick":tick,"enemy":enemy,
                    "position":e.position})
            }
        };
        f.log.push(entry);
    }
}

/// OBJ_INIT for a new enemy with a built script.
fn start_script(f: &mut Flight, enemy: usize, program: &[u8], frame: &gummi::rail::Frame) {
    let ship = ship_place(f, frame);
    let on_rail = |p| in_frame(&frame.matrix, p);
    let to_rail = |p| from_frame(&frame.matrix, p);
    let before = f.last_matrix.unwrap_or(frame.matrix);
    let on_rail_before = |p| in_frame(&before, p);
    let record = f
        .enemy_records
        .get(&f.script.enemies[enemy].object)
        .copied();
    let s = &mut f.script;
    let mut view = gummi::script::Frame {
        enemy: &mut s.enemies[enemy],
        ship,
        frame_time: 1.,
        paths: &s.paths,
        on_rail: &on_rail,
        to_rail: &to_rail,
        on_rail_before: &on_rail_before,
        rng: &mut f.rng,
        motion_frame: 0.,
        motion_length: None,
        record,
    };
    let Some((scripted, events)) = gummi::script::Scripted::start(program, &mut view) else {
        return;
    };
    let tick = f.tick;
    let s = &scripted.state;
    f.log.push(
        serde_json::json!({"event":"gummi_script_start","tick":tick,"enemy":enemy,
        "object":f.script.enemies[enemy].object,"motion":s.motion,"weapons":s.weapons.len(),
        "fault":scripted.fault.map(|e| format!("{e:?}"))}),
    );
    script_events(f, enemy, events);
    f.scripted.push((enemy, scripted));
}

/// OBJ_MAIN of every scripted enemy still there.
fn run_scripts(f: &mut Flight, frame: &gummi::rail::Frame, models: &EnemyModels) {
    let ship = ship_place(f, frame);
    let mut scripted = std::mem::take(&mut f.scripted);
    scripted.retain(|(enemy, _)| {
        let e = &f.script.enemies[*enemy];
        !e.destroyed() && !e.gone
    });
    for (enemy, s) in &mut scripted {
        let tick = f.tick;
        let clock = f
            .motion_clock
            .entry(*enemy)
            .or_insert((s.state.motion, tick));
        if clock.0 != s.state.motion {
            *clock = (s.state.motion, tick);
        }
        let on_rail = |p| in_frame(&frame.matrix, p);
        let to_rail = |p| from_frame(&frame.matrix, p);
        let before = f.last_matrix.unwrap_or(frame.matrix);
        let on_rail_before = |p| in_frame(&before, p);
        // An object on the rail's frame (3:45) keeps its place in that
        // frame (FUN_1401e7580; FUN_1401e6ba0 turns it back for a reader):
        // as the rail moves on, so does it.
        if s.on_rail() {
            let e = &mut f.script.enemies[*enemy];
            e.position = on_rail(from_frame(&before, e.position));
            if tick.is_multiple_of(120) {
                let (object, local) = (e.object, to_rail(e.position));
                f.log
                    .push(serde_json::json!({"event":"gummi_on_rail","tick":tick,
                    "enemy":*enemy,"object":object,"rail_place":local}));
            }
        }
        // The motion player's time: frames since the motion began (one a
        // tick, as drawn), and the motion's length from the model's set.
        let motion_frame = tick.saturating_sub(f.motion_clock[enemy].1) as f32;
        let motion_length = models
            .0
            .get(&f.script.enemies[*enemy].object)
            .and_then(|m| m.bone_motions.get(&s.state.motion))
            .map(|a| a.frames.len().max(a.bone_frames.len()) as f32);
        let record = f
            .enemy_records
            .get(&f.script.enemies[*enemy].object)
            .copied();
        let script = &mut f.script;
        let mut view = gummi::script::Frame {
            enemy: &mut script.enemies[*enemy],
            ship,
            frame_time: 1.,
            paths: &script.paths,
            on_rail: &on_rail,
            to_rail: &to_rail,
            on_rail_before: &on_rail_before,
            rng: &mut f.rng,
            motion_frame,
            motion_length,
            record,
        };
        let had_fault = s.fault.is_some();
        let events = s.tick(&mut view);
        script_events(f, *enemy, events);
        if !had_fault && let Some(fault) = s.fault {
            let object = f.script.enemies[*enemy].object;
            f.log
                .push(serde_json::json!({"event":"gummi_script_fault","tick":tick,
                "enemy":*enemy,"object":object,"fault":format!("{fault:?}")}));
        }
        // The enemy's guns (gb::GUN), their shots (gb::ENEMY_SHOT).
        let volleys = s.guns(1.);
        let e = &f.script.enemies[*enemy];
        for v in &volleys {
            let (Some(m), Some(w)) = (
                v.record
                    .and_then(|r| f.enemy_missiles.get(r as usize).copied().flatten()),
                s.state.weapons.get(v.weapon),
            ) else {
                continue;
            };
            // A weapon on a joint (3:6) leaves from that joint of the
            // motion shown (FUN_1401f1b20 -> FUN_1401e64e0).
            let joint = w.joint.and_then(|(j, _)| {
                let model = models.0.get(&e.object)?;
                let anim = model.bone_motions.get(&s.state.motion)?;
                let since = f.motion_clock.get(enemy).map_or(f.tick, |c| c.1);
                let bones = &anim.bone_frames[motion_tick(anim, f.tick.saturating_sub(since))];
                bones.get(usize::try_from(j).ok()?).copied()
            });
            let aimed = match joint {
                Some(bone) => joint_aim(e, s.state.facing, &bone, w, v.turn),
                None => gun_aim(e.position, s.state.facing, w, v.turn),
            };
            if let Some((muzzle, dir)) = aimed {
                // The shot's maker plays its kind's sound as it makes it.
                if let Some(&id) = v
                    .record
                    .and_then(|r| ENEMY_SHOT_SOUNDS.get(usize::try_from(r).ok()?))
                {
                    f.sounds.push(id);
                }
                // Records 0..4 are kinds 0x21..0x25 (FUN_1401f0c50).
                let kind = v
                    .record
                    .and_then(|r| u8::try_from(r).ok())
                    .map_or(0x21, |r| 0x21 + r.min(4));
                f.shot_serial += 1;
                // The gun's flash (FUN_1401f1110: category 0x2_0000_0000
                // and the kind's bit), at the muzzle.
                f.flashes.push((kind, muzzle));
                f.enemy_flying.push(Shot {
                    position: muzzle,
                    direction: dir,
                    speed: v.speed,
                    accel: m.accel,
                    life: m.life,
                    damage: m.damage,
                    kind,
                    serial: f.shot_serial,
                    look: gummi::ship::enemy_look(kind),
                    turn: 0.,
                    hold: gummi::ship::enemy_holds(kind),
                    released: false,
                    fade: 0.,
                    target: None,
                    homing: 0.,
                });
            }
        }
        if !volleys.is_empty() {
            let tick = f.tick;
            f.enemy_shots += volleys.len() as u32;
            let shots: Vec<_> = volleys
                .iter()
                .map(|v| {
                    let m = v
                        .record
                        .and_then(|r| f.enemy_missiles.get(r as usize).copied().flatten());
                    let joint = s.state.weapons.get(v.weapon).and_then(|w| w.joint);
                    serde_json::json!({"weapon":v.weapon,"record":v.record,"speed":v.speed,
                        "turn":v.turn,"life":m.map(|m| m.life),"damage":m.map(|m| m.damage),
                        "joint":joint})
                })
                .collect();
            f.log
                .push(serde_json::json!({"event":"gummi_enemy_shots","tick":tick,
                "enemy":*enemy,"shots":shots,"total":f.enemy_shots}));
        }
        if let Some(fault) = s.fault.take() {
            let tick = f.tick;
            f.log
                .push(serde_json::json!({"event":"gummi_script_fault","tick":tick,
                "enemy":*enemy,"fault":format!("{fault:?}")}));
        }
    }
    scripted.retain(|(_, s)| s.running());
    f.scripted = scripted;
}

/// FUN_1401e7000: the objects whose `50gumientry.bin` type (entry +4) is 3,
/// 4, 8 or 13 take their spawn group's path.
fn path_takers(library: &mut Library) -> std::collections::HashSet<i32> {
    library
        .read("50gumientry.bin")
        .ok()
        .and_then(|b| data::objentry::read(&b).ok())
        .unwrap_or_default()
        .iter()
        .filter(|o| matches!(o.object_type, 3 | 4 | 8 | 13))
        .map(|o| o.object_id as i32)
        .collect()
}

/// FUN_1401f1b20 for an enemy's weapon, in stage space: the muzzle and the
/// shot's direction. [I] The object's matrix (obj+0x68) is taken as its
/// facing (obj+0x28) for the model's -Z, with +Y up: G_EX200's guns sit at
/// (0, 0, -50) pointing (0, 0, -1), and an enemy that turns to the ship
/// (3:10) shoots at it. A spread turns the direction about the up axis.
fn gun_aim(
    at: [f32; 3],
    facing: [f32; 3],
    w: &gummi::script::Weapon,
    turn: f32,
) -> Option<([f32; 3], [f32; 3])> {
    let len = (facing[0] * facing[0] + facing[1] * facing[1] + facing[2] * facing[2]).sqrt();
    if len == 0. {
        return None;
    }
    let back = facing.map(|c| -c / len);
    let up = [0., 1., 0.];
    let side = [
        up[1] * back[2] - up[2] * back[1],
        up[2] * back[0] - up[0] * back[2],
        up[0] * back[1] - up[1] * back[0],
    ];
    let world = |v: [f32; 4]| -> [f32; 3] {
        std::array::from_fn(|k| side[k] * v[0] + up[k] * v[1] + back[k] * v[2])
    };
    let muzzle = world(w.offset);
    let d = world(w.direction);
    let (s, c) = turn.sin_cos();
    let d = [d[0] * c + d[2] * s, d[1], -d[0] * s + d[2] * c];
    let n = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2])
        .sqrt()
        .max(f32::MIN_POSITIVE);
    Some((std::array::from_fn(|k| at[k] + muzzle[k]), d.map(|c| c / n)))
}

/// An enemy's model placement in the scene: at its place, its model's +Z
/// along its facing, scaled by its enemyparam scale ([I], as drawn).
fn enemy_transform(e: &gummi::enemy::Enemy, facing: [f32; 3]) -> Transform {
    let d = to_scene(facing);
    let rotation = if d.length_squared() > 1e-6 {
        Transform::default()
            .looking_to(-d.normalize(), Vec3::Y)
            .rotation
    } else {
        Quat::IDENTITY
    };
    Transform::from_translation(to_scene(e.position))
        .with_rotation(rotation)
        .with_scale(Vec3::splat(e.scale.max(0.01)))
}

/// FUN_1401f1b20 for a weapon on a joint: the joint's matrix this tick
/// (model space, root removed) carries the weapon's offset and direction.
/// [I] The offset and direction, in the exe's model frame, are turned into
/// the scene's as the model's vertices are (y and z negated); the result is
/// turned back into stage space the same way.
fn joint_aim(
    e: &gummi::enemy::Enemy,
    facing: [f32; 3],
    bone: &Mat4,
    w: &gummi::script::Weapon,
    turn: f32,
) -> Option<([f32; 3], [f32; 3])> {
    let place = enemy_transform(e, facing).to_matrix() * *bone;
    let o = Vec3::new(w.offset[0], -w.offset[1], -w.offset[2]);
    let d = Vec3::new(w.direction[0], -w.direction[1], -w.direction[2]);
    let muzzle = place.transform_point3(o);
    let dir = place.transform_vector3(d);
    let dir = Quat::from_rotation_y(turn) * dir;
    let dir = dir.try_normalize()?;
    let back = |v: Vec3| [v.x, -v.y, -v.z];
    Some((back(muzzle), back(dir)))
}

/// One enemy object's model, posed in its set's first motion, and the
/// set's motions by slot.
struct EnemyModel {
    posed: crate::test_room::skateboard_room::PosedModel,
    /// A model whose every vertex follows one bone: each vertex's bone and
    /// place in it, and the motions as each tick's bone matrices
    /// (`npcs::build_anim_bones`), skinned on the GPU so its joints track.
    rigid: Option<Vec<(u16, [f32; 3])>>,
    bone_motions: std::collections::HashMap<i32, std::sync::Arc<crate::npcs::Anim>>,
}

/// The enemies' models by object id (`50gumientry.bin`'s model and
/// motion set; `obj/<model>.mdlx`).
#[derive(Resource)]
struct EnemyModels(std::collections::HashMap<i32, std::sync::Arc<EnemyModel>>);

/// A drawn enemy: its holder, its parts' entities, and the motion it shows
/// with the flight tick it started at.
struct Drawn {
    holder: Entity,
    motion: i32,
    since: u64,
}

/// The drawn enemies by enemy index.
#[derive(Resource, Default)]
struct DrawnEnemies(std::collections::HashMap<usize, Drawn>);

/// The motion slots an enemy's set is read for (the scripts' motion ids,
/// 3:35, are taken as slots [I]).
const MOTION_SLOTS: usize = 512;

/// The models of the objects whose scripts run (the enemies that move and
/// leave; the standing ones are not drawn yet), with their sets' motions.
fn enemy_models(
    source: &ProbeSource,
    library: &mut Library,
    programs: &std::collections::HashMap<i32, std::sync::Arc<Vec<u8>>>,
) -> std::collections::HashMap<i32, std::sync::Arc<EnemyModel>> {
    let mut out = std::collections::HashMap::new();
    let Some(objects) = library
        .read("50gumientry.bin")
        .ok()
        .and_then(|b| data::objentry::read(&b).ok())
    else {
        return out;
    };
    let name = |b: &[u8]| {
        String::from_utf8_lossy(b)
            .trim_end_matches('\0')
            .to_string()
    };
    for &id in programs.keys() {
        let Some(o) = objects.iter().find(|o| o.object_id as i32 == id) else {
            continue;
        };
        let (model, set) = (name(&o.model_name), name(&o.animation_name));
        let Some(posed) = (0..8).find_map(|slot| {
            crate::test_room::skateboard_room::posed_model(source, &model, &set, slot)
        }) else {
            continue;
        };
        let mut bone_motions = std::collections::HashMap::new();
        let rigid = posed.model.skinning.rigid();
        let set_name = set.trim_end_matches(".mset");
        if let Some(found) = library.find(&format!("obj/{set_name}.mset")) {
            let slots: Vec<usize> = (0..MOTION_SLOTS).collect();
            if let Ok(all) = data::motion::read_slots_each(
                source,
                found.index,
                found.ordinal,
                found.name_hash,
                &slots,
            ) {
                for (slot, m) in all.into_iter().enumerate() {
                    let Some(m) = m else { continue };
                    let m = std::sync::Arc::new(m);
                    if rigid.is_some()
                        && let Ok(anim) = crate::npcs::build_anim_bones(&posed.model, &m, None)
                        && !anim.bone_frames.is_empty()
                    {
                        bone_motions.insert(slot as i32, std::sync::Arc::new(anim));
                    }
                }
            }
        }
        out.insert(
            id,
            std::sync::Arc::new(EnemyModel {
                posed,
                rigid,
                bone_motions,
            }),
        );
    }
    out
}

/// The tick of a motion `ticks` after it started: past its end it wraps to
/// its return frame (`loop_start`).
fn motion_tick(anim: &crate::npcs::Anim, ticks: u64) -> usize {
    let len = anim.frames.len().max(anim.bone_frames.len()).max(1) as u64;
    if ticks < len {
        return ticks as usize;
    }
    let start = u64::from(anim.loop_start).min(len - 1);
    let span = (len - start).max(1);
    (start + (ticks - start) % span) as usize
}

/// Draws the scripted enemies that are there: made when one appears, moved
/// to its place and turned to its facing each frame (enemyparam's scale),
/// playing the motion its script asked for (3:35, obj+0xd0), removed once
/// destroyed or gone. [I] The model's front is taken as its +Z in the scene
/// (the exe's -Z, where G_EX200's guns point).
#[allow(clippy::too_many_arguments)]
fn draw_enemies(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut images: ResMut<Assets<Image>>,
    flight: Res<Flight>,
    models: Res<EnemyModels>,
    mut drawn: ResMut<DrawnEnemies>,
    mut holders: Query<&mut Transform>,
    mut skins: Query<&mut visual::skin::SkinPose>,
) {
    let live: std::collections::HashMap<usize, ([f32; 3], i32)> = flight
        .scripted
        .iter()
        .map(|(k, s)| (*k, (s.state.facing, s.state.motion)))
        .collect();
    drawn.0.retain(|k, d| {
        let keep = live.contains_key(k)
            && flight
                .script
                .enemies
                .get(*k)
                .is_some_and(|e| !e.destroyed() && !e.gone);
        if !keep {
            commands.entity(d.holder).despawn();
        }
        keep
    });
    for (&k, &(facing, motion)) in &live {
        let Some(e) = flight.script.enemies.get(k) else {
            continue;
        };
        if e.destroyed() || e.gone {
            continue;
        }
        let Some(model) = models.0.get(&e.object) else {
            continue;
        };
        let transform = enemy_transform(e, facing);
        if let std::collections::hash_map::Entry::Vacant(slot) = drawn.0.entry(k) {
            let holder = commands.spawn((transform, Visibility::default())).id();
            // Skinned when the model's vertices each follow one bone and its
            // motions were built as bones; else posed vertices.
            let first = model
                .bone_motions
                .get(&motion)
                .or_else(|| model.bone_motions.values().next())
                .and_then(|a| a.bone_frames.first());
            match (&model.rigid, first) {
                (Some(rigid), Some(bones)) => {
                    commands
                        .entity(holder)
                        .insert(visual::skin::SkinPose::new(bones.clone()));
                    crate::test_room::spawn_skinned_unshadowed(
                        &mut commands,
                        &model.posed.model,
                        rigid,
                        holder,
                        &mut meshes,
                        &mut materials,
                        &mut images,
                    );
                }
                _ => {
                    crate::test_room::spawn_model(
                        &mut commands,
                        &model.posed.model,
                        &model.posed.pose,
                        holder,
                        &mut meshes,
                        &mut materials,
                        &mut images,
                    );
                }
            }
            slot.insert(Drawn {
                holder,
                motion: -1,
                since: flight.tick,
            });
        }
        let Some(d) = drawn.0.get_mut(&k) else {
            continue;
        };
        if let Ok(mut t) = holders.get_mut(d.holder) {
            *t = transform;
        }
        if d.motion != motion {
            d.motion = motion;
            d.since = flight.tick;
        }
        // A skinned model: this tick's bone matrices to its pose.
        if let Ok(mut skin) = skins.get_mut(d.holder) {
            if let Some(anim) = model.bone_motions.get(&motion) {
                let bones =
                    &anim.bone_frames[motion_tick(anim, flight.tick.saturating_sub(d.since))];
                if skin.matrices.len() == bones.len() && skin.matrices != *bones {
                    skin.matrices.copy_from_slice(bones);
                }
            }
            continue;
        }
        // A model not skinned keeps its first pose: rewriting its parts'
        // vertices per tick needs the de-duplicated corner order of
        // `visual::room::part_mesh` (T848 wrote the corners in part order,
        // which scrambled the shape). All the scripted enemies are skinned.
    }
}

/// FUN_1401de150 for this tick's requests: each starts its sound from the
/// flight's banks (unplaced [I]: the voice's place and the camera pan of
/// FUN_1401deb50 are not built), 25 at most at once.
fn play_sounds(mut flight: ResMut<Flight>, mut sound: ResMut<FlightAudio>) {
    let f = &mut *flight;
    let tick = f.tick;
    let FlightAudio {
        output,
        banks,
        voice,
        music,
        music_volume,
    } = &mut *sound;
    if let Some(line) = f.voice_line.take() {
        let request = voice
            .as_mut()
            .and_then(|(bank, n)| bank.request(u32::from(*n) * 1000 + line).ok().flatten());
        let mut played = false;
        if let (Some(request), Some(out)) = (request.as_ref(), output.as_ref())
            && let Ok(mut mixer) = out.mixer.lock()
        {
            for clip in request.layers.clone() {
                mixer.play(clip, SOUND_KEY, request.volume, 1.);
            }
            played = true;
        }
        f.log.push(
            serde_json::json!({"event":"gummi_voice","tick":tick,"line":line,
            "found":request.is_some(),"played":played}),
        );
    }
    // The stream starts at the opening's fade out (FUN_140212060:
    // FUN_140537420(name, 0x3fff)) once it is decoded, unless the flight is
    // already ending.
    if let Some(slot) = music.as_ref().filter(|_| f.music_go)
        && let Some(decoded) = slot.lock().ok().and_then(|mut r| r.take())
    {
        *music = None;
        let ending = f.goal.is_some() || f.failure.is_some();
        let mut played = false;
        if let (Ok(m), Some(out), false) = (&decoded, output.as_ref(), ending)
            && let Ok(mut mixer) = out.mixer.lock()
        {
            let level = if f.paused { pause::MUSIC_LOW } else { 1. };
            mixer.play(m.clip.clone(), MUSIC_KEY, m.volume * level, 1.);
            *music_volume = Some(m.volume);
            played = true;
        }
        f.log
            .push(serde_json::json!({"event":"gummi_music","tick":tick,
            "decoded":decoded.is_ok(),"played":played}));
    }
    // FUN_1405374a0: the stream's level, at once.
    if let Some(level) = f.music_level.take()
        && f.music_fade.is_none()
        && let (Some(volume), Some(out)) = (*music_volume, output.as_ref())
        && let Ok(mut mixer) = out.mixer.lock()
    {
        mixer.fade(MUSIC_KEY, volume * level, 0., audio::FadeEnd::Hold);
        f.log
            .push(serde_json::json!({"event":"gummi_music_level","tick":tick,
            "level":level}));
    }
    if let Some(seconds) = f.music_fade.take() {
        if let Some(out) = output.as_ref()
            && let Ok(mut mixer) = out.mixer.lock()
        {
            mixer.fade(MUSIC_KEY, 0., seconds, audio::FadeEnd::Stop);
        }
        f.log
            .push(serde_json::json!({"event":"gummi_music_fade","tick":tick,
            "seconds":seconds}));
    }
    for (key, seconds) in std::mem::take(&mut f.key_fades) {
        if let Some(out) = output.as_ref()
            && let Ok(mut mixer) = out.mixer.lock()
        {
            mixer.fade(key, 0., seconds, audio::FadeEnd::Stop);
        }
    }
    for (id, key) in std::mem::take(&mut f.keyed_sounds) {
        let request = banks.request(id).ok().flatten();
        let mut played = false;
        if let (Some(request), Some(out)) = (request.as_ref(), output.as_ref())
            && let Ok(mut mixer) = out.mixer.lock()
        {
            for clip in request.layers.clone() {
                mixer.play(clip, key, request.volume, 1.);
            }
            played = true;
        }
        f.log.push(
            serde_json::json!({"event":"gummi_sound","tick":tick,"id":id,
            "key":key,"found":request.is_some(),"played":played}),
        );
    }
    if f.sounds.is_empty() {
        return;
    }
    for id in std::mem::take(&mut f.sounds) {
        let request = banks.request(id).ok().flatten();
        let mut played = false;
        if let (Some(request), Some(out)) = (request.as_ref(), output.as_ref())
            && let Ok(mut mixer) = out.mixer.lock()
            && mixer.voices() < SOUND_VOICES
        {
            for clip in request.layers.clone() {
                mixer.play(clip, SOUND_KEY, request.volume, 1.);
            }
            played = true;
        }
        f.log.push(
            serde_json::json!({"event":"gummi_sound","tick":tick,"id":id,
            "found":request.is_some(),"played":played}),
        );
    }
}

/// The result's destroyed count (+6): each kill FUN_140214350 rewards
/// (obj+0x470 bits 9 and 11 clear), and each 3:114 a script calls
/// (FUN_1402144f0 -> FUN_140209920).
/// FUN_140233920 for a destroyed enemy's object: its `enemyparam.bin` +8
/// points.
fn score_destroyed(f: &mut Flight, object: i32) {
    if let Some(r) = f.enemy_records.get(&object) {
        let points = u32::from_le_bytes([r[8], r[9], r[10], r[11]]);
        f.score.destroyed(points, f.medal.value);
    }
}

fn destroyed_count(f: &Flight) -> u32 {
    f.rewards
}

/// The most prizes in flight at once: the pool keeps 16 back (FUN_14020d560
/// needs more than 16 free) of its 0x110 (FUN_14020dea0).
const PRIZES_AT_ONCE: usize = 256;
/// The prizes' pick-up sounds (FUN_14020e260 case 4): a medal se997 #71
/// (0xf36cf), a heal #72 (0xf36d0).
const MEDAL_SOUND: u32 = 997_071;
const HEAL_SOUND: u32 = 997_072;

/// FUN_140214570's prizes from an enemy: `kind0` medals and `kind2` heals
/// at its place, made at the next prize update, after the ship's share
/// (FUN_140225e20 / FUN_140226080) and the low-HP heals
/// ([`gummi::ship::AbilityNumbers::prizes`]).
fn queue_prizes(f: &mut Flight, enemy: usize, kind0: u8, kind2: u8) {
    let Some(e) = f.script.enemies.get(enemy) else {
        return;
    };
    let at = e.position;
    let low = f.ship.hp.is_some_and(|h| h.low());
    let (kind0, kind2) = f.abilities.prizes(kind0, kind2, f.level, low);
    for _ in 0..kind0 {
        f.prize_spawns.push((at, gummi::prize::Kind::Medal));
    }
    for _ in 0..kind2 {
        f.prize_spawns.push((at, gummi::prize::Kind::Heal));
    }
}

/// FUN_14020d760: the prizes made this frame, then each one's frame
/// (FUN_14020e260) in the view's frame (here the rail's, where the ship's
/// offset lives); a medal adds to the result's medals (+0x12,
/// FUN_140209940), a heal gives the ship HP (FUN_1401ffc60: the heal
/// boost's factor times playerparam +0x64).
fn update_prizes(f: &mut Flight, frame: &gummi::rail::Frame) {
    let tick = f.tick;
    for (at, kind) in std::mem::take(&mut f.prize_spawns) {
        if f.prizes.len() >= PRIZES_AT_ONCE {
            break;
        }
        let local = from_frame(&frame.matrix, at);
        f.prizes
            .push(gummi::prize::Prize::new(&mut f.prize_rng, kind, local));
    }
    if f.prizes.is_empty() {
        return;
    }
    let eye = f.view.map_or([0.; 3], |v| from_frame(&frame.matrix, v.eye));
    let ship = gummi::prize::Ship {
        at: ship_local(f),
        eye,
        reach: f.reach,
    };
    let mut collected = Vec::new();
    let Flight {
        prizes, prize_rng, ..
    } = &mut *f;
    prizes.retain_mut(|p| match p.tick(prize_rng, &ship, 1.) {
        gummi::prize::Step::Alive => true,
        gummi::prize::Step::Collected(kind) => {
            collected.push(kind);
            false
        }
        gummi::prize::Step::Gone => false,
    });
    for kind in collected {
        match kind {
            // FUN_14020e260 case 4: the value (FUN_140207c30), the result's
            // count (FUN_140209940), the pick-up sound.
            gummi::prize::Kind::Medal => {
                if let Some(rise) = f.medal.collect() {
                    f.sounds.push(rise);
                }
                f.score.medal(f.medal.value);
                f.medals += 1;
                f.sounds.push(MEDAL_SOUND);
            }
            gummi::prize::Kind::Heal => {
                let amount = f.abilities.heal(&f.param);
                if let Some(hp) = f.ship.hp.as_mut() {
                    hp.heal(amount);
                }
                f.sounds.push(HEAL_SOUND);
            }
        }
        let hp = f.ship.hp.map(|h| h.hp);
        f.log.push(
            serde_json::json!({"event":"gummi_prize_collected","tick":tick,
            "kind":format!("{kind:?}"),"medals":f.medals,"medal_value":f.medal.value,
            "hp":hp}),
        );
    }
}
