//! `kh2fm wm`: the world map (field area wm00, world 15) from the selected
//! installation. The area loads like any other (map, ARD spawns, map
//! objects); the world symbols and Gummi ships take their looks from the
//! story state (worldmap::Symbol / worldmap::Gumi, the symbol slots' map
//! objects and draw groups), and the cursor (worldmap::Player, `WM_CURSOR`)
//! flies with the stick under worldmap::ObjCamera.
//!
//! Near an open world's symbol the cursor gets the landing reaction and the
//! info panel (dk::WM_LANDING_INFO); the reaction button opens the landing
//! menu (dk::WM_LANDING) under worldmap::CloseUpCamera, and a decided world
//! point ends the program with its target (the jump, FUN_1403946d0).
//!
//! The queued world events play on arrival: messages, the event camera,
//! the objects' refresh and the character scenes (worldmap::ObjWidget),
//! which hide the map while they show.
//!
//! The map's effects run per draw group and the world symbols hold their
//! effects by world state.
//!
//! A decided world point opens the field there (`--field`).
//!
//! The cursor's deck (kind 10) offers the dash, or the warp while R1 holds
//! a lock on a world (worldmap::LockOnCamera); its engine effects follow
//! the floor, the total play time shows until the first menu, and the map
//! fades in from black and out to it on a landing (jump mode 1).
pub mod effects;
mod scene;
mod ui;

use crate::area::{self, AreaSource, LoadedArea};
use crate::test_room::{
    BgChunk, BobPart, RoomPart, spawn_bobs_with, spawn_model, spawn_model_shaded, spawn_room,
    spawn_skinned_model_shaded,
};
use ::area::world_state;
use bevy::{
    app::AppExit,
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    prelude::*,
    render::view::{
        NoIndirectDrawing,
        screenshot::{Screenshot, ScreenshotCaptured},
    },
};
use collision::{Body, Query as Move};
use data::{
    bar,
    model_inspection::{self, InspectionModel, ModelItem, ModelOptions},
    model_inspection_textures::{TextureMode, UvProfile},
    model_pose::PoseProfile,
    motion::{self, InterpolatedMotion},
    object_collision, object_effect,
    path_lookup::Library,
    probe_source::ProbeSource,
};
use player::actor_physics::{self, ObjParams, Sampler};
use std::{collections::HashMap, fs::OpenOptions, path::PathBuf, sync::Arc};
use visual::area_fog::{AddFogged, FogMaterial};
use visual::field_command_menu::{self, CommandMenu, Font, Item, Reaction};
use visual::overlay::Ui2dFrame;
use visual::world_map_menu::{self, Info, Menu, RouteInfo, TotalInfo};
use visual::{controller, input, lock_on};
use world_map::{
    camera::{self as wm_camera, LockOnCamera, ObjCamera, Pose},
    cursor::{self, Candidate, WarpPath},
    events, gummi,
    landing::{self, Landing, Outcome},
    objects::{self, Switch},
    widgets,
};

mod cursor_lock;
use cursor_lock::{
    BACK_HELD, SELECTOR_BIT, STICK_FLICKS, cursor_push, execute, lock_tick, project,
};
mod gummi_run;
use gummi_run::gummi_tick;
mod launch;
pub use launch::{WorldMapOptions, main, prepare};
mod loading;
use loading::{
    Loaded, MotionMap, ObjectRead, RangeMap, TriggerMap, blend, map_body, read_model, read_object,
};
mod made;
pub use made::game_symbols;
use made::present_made;
mod map_events;
use map_events::event_tick;
mod other_ships;
mod present;
use present::{
    PosedBones, bone_matrix, fire_triggers, journal_model_present, motion_time, present,
    present_widgets, refresh_clock, widget_faces,
};
mod setup;
mod story_aid;
use setup::{apply_draw_groups, apply_world_state, setup, setup_ui};
mod world_landing;
use world_landing::{
    FieldHandoff, LandingAhead, landing_ahead, landing_image, landing_tick, reenter_map,
    start_field, start_flight,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const TICK_HZ: f64 = 60.;
/// The cursor's motions: idle and the fast one worldmap::ActionShip picks
/// above the mean of the walk and run speeds (FUN_140563880), ActionDash's
/// and ActionWarp's.
const CURSOR_IDLE: u16 = cursor::MOTION_IDLE;
const CURSOR_FAST: u16 = cursor::MOTION_FAST;
/// Op 0x110's motion (FUN_1403c86a0).
const CURSOR_RIDE: u16 = 0x9c;
/// The symbols' motions (FUN_140390510).
const SYMBOL_CLOSED: u16 = 0x97;
const SYMBOL_OPEN: u16 = 0xa1;
/// The story range the program sets by default: Sora's first Twilight Town
/// visit, as the field tests use [test-room choice].
const DEFAULT_STORY: (u32, u32) = (0x800, 0x895);
/// Unattended runs: a fixed input script and the ticks captured.
const AUTOPLAY_CAPTURES: [u64; 14] = [
    40, 130, 190, 270, 333, 360, 430, 560, 700, 790, 815, 860, 960, 1000,
];
const AUTOPLAY_END: u64 = 1060;
/// A chained run's landing gives up this long after the last arrival scene.
const LAND_GIVE_UP: u64 = 3000;
/// The map's first tick waits until the window's frames have settled: the
/// first frames upload the meshes and textures and build the render
/// pipelines (two stalls of 200-400 ms on the measured PC), and a tick run
/// across them would spend the fade-in inside one frame. It goes once
/// `SETTLED_FRAMES` frames in a row took under `SETTLED_MS`, or at the
/// latest after `WARM_UP_FRAMES`.
const WARM_UP_FRAMES: u32 = 90;
const SETTLED_FRAMES: u32 = 2;
const SETTLED_MS: f64 = 34.;
/// Settled frames are not enough while render pipelines still compile: they
/// compile off the frame, and a mesh without its pipeline is not drawn, so
/// the island and the sky could come in after the fade (seconds late on a
/// loaded PC). The first tick also waits for them, the loading screen held
/// (its heart shows after a second), but no longer than this.
const PIPELINE_WAIT_MAX: std::time::Duration = std::time::Duration::from_secs(5);
/// The arrival's fade in (FUN_1401561b0, n = 15) and a margin.
const FADE_IN_TICKS: u64 = 30;
/// The map camera's near plane.
const MAP_NEAR: f32 = 5.;

/// What a world map object is (FUN_140393f50 by objentry sub-kind).
#[derive(Clone, Copy)]
enum Kind {
    Cursor,
    Symbol(objects::SymbolEntry),
    Gumi(u8),
    /// Another player's ship (host API 1.7), by slot. [rewrite design]
    Other(u8),
}

struct Actor {
    /// The frame triggers' sounds this motion started (ctrl+0x16c).
    live_sounds: Vec<u32>,
    kind: Kind,
    /// None for the objects whose archive holds no model.
    model: Option<Arc<InspectionModel>>,
    /// Motions by the exe's motion number (FUN_1403c6dc0) and their frame
    /// triggers.
    motions: MotionMap,
    triggers: TriggerMap,
    /// The motions' range triggers (start frame, end frame or -1, kind).
    ranges: RangeMap,
    /// The push shapes (object-collision kind 1 in the table's default
    /// groups, obj+0xa00: FUN_1403b6310 → FUN_14040a9e0) and the objentry
    /// weight (+0x50, FUN_1403b5e00).
    push: Vec<object_collision::Entry>,
    weight: f32,
    /// Engine coordinates (Y down) and engine yaw.
    position: [f32; 3],
    yaw: f32,
    motion: u16,
    /// Ticks since the motion started.
    time: f32,
    drawn: bool,
    tint: [f32; 4],
    /// The model's object-collision shapes (BAR type 23).
    shapes: Vec<object_collision::Entry>,
    /// A symbol that offers its reaction (state ≥ 2, record flag bit 1
    /// clear: FUN_140390510's flag 0x40 is off).
    reacts: bool,
    /// The object's own effects (its `.a.us` PAX, BAR type 18).
    pax: Option<Arc<object_effect::Pax>>,
    /// The effects a symbol holds (+0xd58, +0xd60, +0xd70) and the
    /// new-episode one (+0xd68), as effect handles.
    held: [Option<u64>; 3],
    episode_effect: Option<u64>,
    /// Mesh parts hidden by frame triggers 26 / 27 (bit per part) and the
    /// motion controller's last tick with its motion (FUN_14040e960).
    hidden_parts: u64,
    clock: Option<(u16, f32)>,
    /// The world record (state, flags) a symbol last applied (+0xd38), or
    /// the slot state a ship last applied (+0xd40).
    applied: (u8, u8),
    /// The blend of the last motion change (FUN_1403c86a0's third
    /// argument, in ticks; 2 or less switches at once).
    blend: f32,
}

/// worldmap::Player's action (FUN_1403b4da0 with the table 0x140750950).
enum Action {
    /// 0x2f ActionShip.
    Ship,
    /// 0x3b ActionDash.
    Dash,
    /// 0x3a ActionWarp and its path (+0xe08).
    Warp(WarpPath),
}

#[derive(Component)]
struct ActorRoot(usize);
#[derive(Component)]
struct ActorPart {
    actor: usize,
    part: usize,
}
#[derive(Component)]
struct MapCamera;
/// The map (room, map objects and world map objects), hidden while
/// widgets show (FUN_1401625f0).
#[derive(Component)]
struct MapRoot;
/// A widget model (an index into `WorldMap::widget_models`) and its parts.
#[derive(Component)]
struct WidgetRoot(usize);
#[derive(Component)]
struct WidgetPart {
    model: usize,
    part: usize,
}

/// An object model a script puts in a widget slot.
struct WidgetModel {
    slot: usize,
    object: u32,
    model: Arc<InspectionModel>,
    /// One TEXA worker per play of its texture set.
    faces: Vec<WidgetFace>,
}

/// FUN_1401c0310's worker: the group it plays, since when, and the image shown.
#[derive(Clone, Copy, Default)]
struct WidgetFace {
    group: Option<usize>,
    start: u64,
    shown: Option<u16>,
}

#[derive(Resource)]
struct WorldMap {
    actors: Vec<Actor>,
    cursor: usize,
    /// obj+0x20 (FUN_1403b7ad0's velocity, X and Z) and the physics
    /// sampler (FUN_1403b89a0).
    velocity: [f32; 2],
    sampler: Sampler,
    params: ObjParams,
    camera: ObjCamera,
    pose: Pose,
    /// The World That Never Was symbol while ObjCamera uses it.
    eh_symbol: Option<[f32; 3]>,
    collision: Option<collision::World>,
    body: Body,
    /// The map's draw groups (DAT_140abcbd8) after the dark set, symbols
    /// and slots, and the map objects the slots and ships hide.
    bg_mask: u64,
    hidden_bobs: Vec<bool>,
    tick: u64,
    /// Frames drawn, the frames in a row that came in time, and whether
    /// the ticks run (see [`WARM_UP_FRAMES`]).
    frames: u32,
    settled: u32,
    started: bool,
    /// The frame of the last tick (one tick per frame while fading in).
    tick_frame: u32,
    stick: [f32; 3],
    /// The right stick (x right, y down) and the raw bits of the last tick,
    /// for the lock switch's flicks (FUN_14039b760(0) +8 & 0xf0000).
    right: [f32; 3],
    last_raw: u64,
    autoplay: Option<PathBuf>,
    /// Unattended runs decide the landing menu instead of cancelling it.
    autoplay_decide: bool,
    /// [Test aid] A chained story run's way to its next world.
    story: story_aid::StoryAid,
    /// Where the landing's field comes from (`--field`).
    field: Option<FieldHandoff>,
    /// The loaded save the Gummi result writes its record into.
    gummi_save: Option<save::data::SaveData>,
    /// The hand-over file the save came from (`--load-image`): read again as
    /// the part enters, for the clock (a part decoded ahead from a save
    /// point's menu took the file as it stood when the menu opened).
    load_image_path: Option<PathBuf>,
    /// `07localset.bin`: per world, program id → area (FUN_14039fbc0).
    program_areas: Vec<Vec<(u16, u16)>>,
    captures_taken: usize,
    capture_pending: bool,
    log: Vec<serde_json::Value>,
    /// Raw PADDATA bits of this tick and the pad record (FUN_14039c4c0).
    raw: u64,
    pad: controller::Pad,
    /// The symbol actor whose reaction the cursor has (FUN_140407de0) and
    /// the 'cmd' id its shape names.
    reaction: Option<usize>,
    reaction_cmd: Option<u16>,
    landing: Option<(Landing, Menu, usize)>,
    info: Option<Info>,
    /// dk::WM_GLANDING_INFO on the reacting (or chosen) Gummi route.
    route_info: Option<RouteInfo>,
    /// The made world whose route the Gummi menu, the flight or its result
    /// is for (`made::place_routes`); none for the game's own routes.
    made_route: Option<u8>,
    /// The Gummi menu's top screen after a route's Proceed (route 1..=9).
    gummi: Option<(visual::gummi_menu::GummiMenu, u8)>,
    /// [Test aid] The result panel after mission select, with the numbers of
    /// `KH2RW_GUMMI_RESULT` (no flight is built).
    gummi_result: Option<(visual::gummi_result::ResultPanel, u8)>,
    /// The after-clear menu (0x35) after the result panel, or the game-over
    /// one (0x34) after a destroyed ship, for its route, level and EX.
    gummi_list: Option<(visual::gummi_list::ListMenu, u8, u8, bool)>,
    /// A flight chosen in mission select (route, level, EX): the world map
    /// ends and the flight part starts (`gummi_flight`).
    flight: Option<(u8, u8, bool)>,
    /// The plans ship select left in the flight's slots (FUN_1402437f0),
    /// handed to the flight as `--plan`; none flies its default ship.
    ship_plans: Option<[i16; 3]>,
    /// A saved ship chosen on ship select's first page (0..18), handed to
    /// the flight as `--custom`.
    ship_custom: Option<usize>,
    /// The Gummi menu's World Map, answered Yes (route 1..=9): the world map
    /// ends and opens again at the route's entrance (`reenter_map`).
    reenter: Option<u8>,
    /// `--gummi-result <route>:<level>:<ex>:<score>:<medals>:<destroyed>:<rank>:<rank up>:<failed>`:
    /// a flight's numbers, for the result panel as the map opens again (or,
    /// failed, the game-over list; 2, 3 and 4 are the pause menu's Retry,
    /// Gummi Menu and World Map).
    gummi_return: Option<[u32; 9]>,
    /// `--gummi-found <bit>,...`: the treasures that flight found, for the
    /// save write (FUN_1402080f0).
    gummi_found: Vec<u32>,
    /// The result's prize hand-out (FUN_140239580's end) and its item
    /// window.
    gummi_handout: gummi_run::Handout,
    /// This map's options as a flight or the Gummi menu hands them back
    /// (`WorldMapOptions::handed_back`).
    launch: WorldMapOptions,
    /// The landing's target once a world point is decided.
    jump: Option<world_state::Target>,
    /// 03system 'cmd': each command's execute id (FUN_1403b68b0).
    commands: HashMap<u16, u16>,
    /// Sound requests of this tick (FUN_1401de0c0 ids: se000 1 cursor,
    /// 2 decide, 3 open, 4 cancel, 5 error).
    sounds: Vec<u32>,
    /// The sounds a motion change fades.
    sound_fades: Vec<u32>,
    /// The world events still to play (FUN_14038dc60) and the one playing
    /// with its event camera (camera slot 2) and message window.
    event_queue: std::collections::VecDeque<u32>,
    event: Option<events::EventPlayer>,
    event_camera: Option<wm_camera::EventCamera>,
    window: Option<visual::dialogue::TalkWindow>,
    fade: visual::fade::Fade,
    /// The world state the objects show after the queued events' scripts
    /// (op 0x105 / 0x113 refresh to it), the tables and the eh flag.
    after_world: Option<world_state::WorldState>,
    tables: Option<world_state::WorldTables>,
    eh_flag: bool,
    /// Unattended runs start their script once the events are over.
    event_ticks: u64,
    /// The character scene (the event object's widget slots and the
    /// shared view), the events' archives and the widget models.
    scene: widgets::Scene,
    archives: HashMap<u32, scene::EventArchive>,
    widget_models: Vec<WidgetModel>,
    /// Op 0x108 requests of this tick: (event, archive entry).
    voices: Vec<(u32, u32)>,
    /// The map's own effects (its PAX), the object effect starts and stops
    /// of this tick, the next effect handle and the sounds to stop.
    map_pax: Option<Arc<object_effect::Pax>>,
    fx_requests: Vec<FxRequest>,
    next_fx: u64,
    sound_stops: Vec<u32>,
    /// Map effect sounds muted or sounding again (a hidden map).
    sound_mutes: Vec<(u32, bool)>,
    /// The worlds that list an unlocked episode still marked new, and
    /// whether the arrival's events task has ended (FUN_14038de20).
    new_worlds: Vec<u8>,
    events_ended: bool,
    /// Op 0x110: the cursor rides Hollow Bastion's symbol.
    riding: bool,
    /// worldmap::Player's action, its dash speed (PRTY +0x24) and the
    /// manual lock's range (SSTM +0x4c).
    action: Action,
    dash_speed: f32,
    lock_range: f32,
    /// The held target (lock manager state 2) and worldmap::LockOnCamera
    /// (camera slot 1).
    lock: Option<Candidate>,
    lock_camera: Option<LockOnCamera>,
    /// The cursor's effect holders: +0xe60 the dash's, +0xe68 / +0xe70 the
    /// floor's (FUN_140394900), as effect handles.
    cursor_fx: [Option<u64>; 3],
    /// The floor material under the cursor (obj+0x780).
    floor: u8,
    /// 03system 'cmd' texts and flags (+8, +0xc) by command id (the
    /// reaction's label and FUN_14015d670's flag bit 3).
    command_texts: HashMap<u16, (u32, u32)>,
    /// The cursor's deck on the field command menu (dk::COMMAND_DRAW on
    /// the world map's 'comw' layout) and the lock-on reticle (the field
    /// 2D 'fiel' sheet).
    command: Option<CommandMenu>,
    reticle: lock_on::Reticle,
    reticle_draw: Option<visual::gauge::Draw>,
    /// dk::WM_TOTAL_INFO and the play time it shows (save +0x2444, ticks).
    total: Option<TotalInfo>,
    play_time: u32,
    /// A decided landing waits for its fade to black (FUN_140156520 mode 1,
    /// FUN_1401563f0) before the jump.
    leaving: Option<world_state::Target>,
    /// The programs a code mod named for the landing it asked for (host API
    /// 1.21 `travel_program`).
    leaving_by: Option<[i16; 3]>,
    /// FUN_1403a92c0's map-attribute contact: the last wall polygon taken
    /// (+0x37c, 0xffff none), the ticks it stays latched (+0x37d) and the
    /// knock-slide the contact gave (obj+0xd24).
    wall: (u16, f32),
    knock: Option<actor_physics::Knock>,
    /// The cursor was pushed last tick (for the log).
    pushed: bool,
    /// The camp or journal holds the screen (the map is not stepped), the
    /// landing grid asked for the journal, and the input devices last used
    /// (keyboard, pad glyph) for the menus' prompts.
    camp_up: bool,
    journal_request: bool,
    devices: (bool, Option<u8>),
    /// Each world's play time (save +0x244c + 4 × world, ticks): the
    /// world map's own (15) counts while it runs (FUN_1401574e0).
    world_times: [u32; 19],
}

/// The camp (pause) menu and the journal the world map hosts, from the
/// field configuration (`--field`).
#[derive(Resource, Default)]
struct CampHost(Option<crate::test_room::world_map_camp::WorldMapCamp>);

/// An object effect start or stop for the effects tick.
enum FxRequest {
    /// An object's element (FUN_1403b6670 → FUN_1402c6b30); a bound one
    /// (flag bit 0) keeps to its bone.
    Object {
        handle: u64,
        actor: usize,
        id: u16,
    },
    Stop(u64),
    /// FUN_1403f1f00 / FUN_1403f1ef0: the element ends as its program does.
    Release(u64),
    /// The object's motion changed (FUN_1403c7300).
    ReleaseMotion(usize),
}

impl WorldMap {
    /// FUN_1403f1f30 → FUN_1403b6670 on the cursor: a bound element keeps
    /// to it as it flies.
    fn start_cursor_effect(&mut self, id: u16) -> u64 {
        self.start_effect(self.cursor, id)
    }

    fn start_effect(&mut self, actor: usize, id: u16) -> u64 {
        self.next_fx += 1;
        let handle = self.next_fx;
        self.fx_requests
            .push(FxRequest::Object { handle, actor, id });
        handle
    }
}

/// The sound output, the system bank and the world map's field BGM.
#[derive(Resource)]
struct AudioRes {
    output: Option<audio::Output>,
    banks: visual::sound::Banks,
    music: Option<visual::sound::MusicSlot>,
    bgm_started: bool,
    /// The events' voices by (event, archive entry).
    voices: HashMap<(u32, u32), audio::Clip>,
}

const BGM_KEY: u32 = 0xb6_0000;
/// One voice plays at a time (thunk_FUN_1401df2f0 stops the last).
const VOICE_KEY: u32 = 0xb7_0000;

/// The 2D assets and the sheets they were uploaded to.
#[derive(Resource)]
struct UiRes {
    ui: ui::Ui,
    images: Vec<usize>,
    /// The Gummi menu layout's images and the flight sprites'.
    gummi_images: Vec<usize>,
    gummi_sprite_images: Vec<usize>,
    gummi_list_images: Vec<usize>,
    pictures: Vec<usize>,
    font: usize,
    icon: usize,
    /// The message window art, the event font and a white texel (fades).
    window: Option<usize>,
    event_font: Option<usize>,
    white: usize,
    /// The command layout's and the field 2D sheet's slots.
    command: Option<usize>,
    fiel: Option<usize>,
}

struct Startup {
    room: visual::room::LoadedRoom,
    area: LoadedArea,
    /// FUN_1403a5a80 for the map.
    glow: bool,
}

#[derive(Resource)]
struct StartupRes(Option<Startup>);

/// The map objects and their motions, kept for the presentation.
#[derive(Resource)]
struct BobState(visual::scenery::LoadedBobs);

/// The game's field of view is horizontal on a 640x480 screen (as the
/// follow camera's, FollowCamera::vertical_fov).
fn horizontal_to_vertical(fov: f32) -> f32 {
    let focal = 320. / (fov * 0.5).tan();
    2. * (240. / focal).atan()
}

fn read_stick(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    pads: Query<(&Gamepad, Option<&Name>)>,
    controls: Option<Res<input::Controls>>,
    mut wm: ResMut<WorldMap>,
) {
    if wm.autoplay.is_some() {
        return;
    }
    let default = input::Controls::default();
    let controls = controls.as_deref().unwrap_or(&default);
    let (data, keyboard, glyph) = input::read_devices(&keys, &mouse, 0., &pads, controls);
    wm.devices = (keyboard, glyph);
    wm.stick = controller::analog(data.left);
    wm.right = controller::analog(data.right);
    wm.raw = controller::raw(&data);
}

/// Scripted input for unattended runs: the landing menu at the start
/// (open, a grid step, the episode list and back, then cancel or decide),
/// then a flight north, east and south-west, back toward the start; then
/// R1 locks on, the back button warps, R1 releases and the back button
/// dashes north.
fn autoplay_input(tick: u64, decide: bool, route: bool) -> ([f32; 3], u16) {
    use controller::button;
    let press = |at: u64, b: u16| if tick == at || tick == at + 1 { b } else { 0 };
    // `KH2RW_WM_AUTOPLAY_LAND=1` [test aid]: open the landing menu and take
    // its first row or point (with `KH2RW_CHAIN=1` the field then starts).
    if visual::env::is_set("KH2RW_WM_AUTOPLAY_LAND") {
        return (
            [0.; 3],
            press(60, button::TRIANGLE) | press(240, button::CROSS),
        );
    }
    // In the grid, Triangle opens the journal and the back button closes
    // it again; a Gummi route's menu has no journal, so the back button
    // would close the menu before the decide.
    let journal = if route {
        0
    } else {
        press(320, button::TRIANGLE) | press(340, button::CIRCLE)
    };
    let buttons = press(60, button::TRIANGLE)
        | press(150, button::RIGHT)
        | press(210, button::R1)
        | press(290, button::L1)
        | journal
        | press(
            370,
            if decide {
                button::CROSS
            } else {
                button::CIRCLE
            },
        );
    let stick = match tick {
        440..560 => [0., -1., 1.],
        560..680 => [1., 0., 1.],
        680..760 => [-0.7, 0.7, 1.],
        760..775 => [-0.7, 0.7, 1.],
        900..945 => [0., -1., 1.],
        _ => [0., 0., 0.],
    };
    // After the flight (the menu is closed by then).
    // Then START opens the camp, the cursor moves and START closes it.
    let late = press(780, button::R1)
        | press(800, button::CIRCLE)
        | press(880, button::R1)
        | press(900, button::CIRCLE)
        | press(965, button::START)
        | press(985, button::DOWN)
        | press(1010, button::START);
    (stick, if tick >= 440 { late } else { buttons })
}

fn wrap_angle(a: f32) -> f32 {
    ::area::wrap(a)
}

/// A shape's world centre (FUN_1403c9c00) on an actor.
fn shape_at(a: &Actor, s: &object_collision::Entry) -> [f32; 3] {
    landing::shape_centre(
        a.position,
        a.yaw,
        s.position.map(|v| v as f32),
        s.position_height as f32,
    )
}

/// FUN_140407de0 for the world map: the symbols and Gummi route objects
/// whose kind-5 sphere meets the cursor's kind-1 sphere offer their
/// command; the nearest wins (equal priority 100, score = distance).
fn find_reaction(wm: &WorldMap) -> Option<(usize, u16)> {
    let cursor = &wm.actors[wm.cursor];
    let probe = cursor.shapes.iter().find(|s| s.kind == 1 && s.shape == 3)?;
    let at = shape_at(cursor, probe);
    let mut best: Option<(f32, usize, u16)> = None;
    for (i, a) in wm.actors.iter().enumerate() {
        // A symbol offers landing (exec 0x9f) unless its flag 0x40 is on;
        // a route object its route (exec 0x206) while drawn.
        let exec = match a.kind {
            Kind::Symbol(_) if a.reacts => landing::LAND_EXEC,
            Kind::Gumi(_) if a.drawn => landing::ROUTE_EXEC,
            _ => continue,
        };
        // The shape's argument names a 'cmd' entry (FUN_140394fc0).
        for s in a.shapes.iter().filter(|s| {
            s.kind == object_collision::REACTION
                && s.shape == 3
                && wm.commands.get(&(s.argument as u16)) == Some(&exec)
        }) {
            let c = shape_at(a, s);
            if landing::spheres_touch(c, s.radius as f32, at, probe.radius as f32) {
                let d = c
                    .iter()
                    .zip(at)
                    .map(|(p, q)| (p - q) * (p - q))
                    .sum::<f32>()
                    .sqrt();
                if best.is_none_or(|(bd, _, _)| d < bd) {
                    best = Some((d, i, s.argument as u16));
                }
            }
        }
    }
    best.map(|(_, i, c)| (i, c))
}

/// The symbol's world (Symbol actors only).
fn actor_world(a: &Actor) -> Option<u8> {
    match a.kind {
        Kind::Symbol(e) => Some(e.world),
        _ => None,
    }
}

/// The route object's route (FUN_1403973f0: its spawn argument 1).
fn actor_route(a: &Actor) -> Option<u8> {
    match a.kind {
        Kind::Gumi(r) => Some(r),
        _ => None,
    }
}

/// FUN_140396e50 → FUN_140396b80: the close-up of the landing's symbol for
/// the menu mode, from its kind-7 shape, at the current camera's
/// projection distance [I: 320 / tan(fov / 2), the 640-wide screen of the
/// follow camera's conversion].
fn close_up(a: &Actor, mode: u8, now: Pose) -> Pose {
    let offset = wm_camera::CLOSE_UP[match mode {
        landing::ROWS => 0,
        landing::EPISODES => 2,
        _ => 1,
    }];
    let (centre, radius, height) = match a.shapes.iter().find(|s| s.kind == 7) {
        Some(s) => (shape_at(a, s), s.radius as f32, s.height as f32),
        None => (a.position, 0., 0.),
    };
    let focal = 320. / (now.fov * 0.5).tan();
    let mut pose = wm_camera::close_up(centre, radius, height, offset, focal);
    if matches!(a.kind, Kind::Symbol(e) if e.object == 0x456) {
        pose.fov = wm_camera::CLOSE_UP_FOV_EH;
    }
    pose
}

/// One 60 Hz tick: the cursor (worldmap::Player with worldmap::ActionShip),
/// the landing, the objects' motion clocks and the camera.
fn tick(mut wm: ResMut<WorldMap>, ui: Res<UiRes>) {
    if !wm.started {
        return;
    }
    // While the map fades in, one tick per drawn frame: a late frame (the
    // last uploads) holds the fade rather than spending it unseen.
    if wm.tick < FADE_IN_TICKS && wm.frames == wm.tick_frame {
        return;
    }
    wm.tick_frame = wm.frames;
    wm.tick += 1;
    if wm.autoplay.is_some() {
        let (stick, buttons) = if wm.event.is_some() || !wm.event_queue.is_empty() {
            // During world events the script is held: messages advance
            // every 90 ticks.
            let t = wm.tick;
            let advance = if t % 90 < 2 {
                controller::button::CROSS
            } else {
                0
            };
            ([0.; 3], advance)
        } else if story_aid::on(&wm) {
            ([0.; 3], story_aid::input(&mut wm))
        } else {
            let route = wm.landing.as_ref().is_some_and(|(l, ..)| l.route.is_some());
            let (mut stick, buttons) =
                autoplay_input(wm.tick - wm.event_ticks, wm.autoplay_decide, route);
            // [Tour aid] KH2RW_WM_FLY=<x>,<y>: after the menu, fly this way
            // instead of the scripted flight.
            if let Some((x, y)) = visual::env::var("KH2RW_WM_FLY").and_then(|v| {
                let (x, y) = v.split_once(',')?;
                Some((x.trim().parse::<f32>().ok()?, y.trim().parse::<f32>().ok()?))
            }) && wm.tick - wm.event_ticks >= 440
            {
                stick = [x, y, x.hypot(y).min(1.)];
            }
            (stick, buttons)
        };
        if wm.event.is_some() || !wm.event_queue.is_empty() {
            wm.event_ticks = wm.tick;
        }
        wm.stick = stick;
        wm.raw = controller::raw(&controller::PadData {
            buttons,
            ..Default::default()
        });
    }
    // The world map reads the pad in field mode 1; the menu in mode 3
    // (FUN_14039b580). While a jump waits for its fade the input is locked
    // (FUN_1403b2340 with DAT_142a10500 set).
    let raw = if wm.leaving.is_some() { 0 } else { wm.raw };
    if wm.leaving.is_some() {
        wm.stick = [0.; 3];
        wm.right = [0.; 3];
    }
    if wm.gummi.is_some() {
        wm.pad.update_raw(raw, controller::MODE_GUMMI_MENU, 1.);
    } else if wm.landing.is_some() {
        wm.pad.update_raw(raw, landing::pad::MODE, 1.);
    } else {
        wm.pad.update_raw(raw, controller::MODE_FIELD, 1.);
    }
    let flicks = raw & !wm.last_raw & STICK_FLICKS;
    wm.last_raw = raw;
    // The camp or journal holds the map: the field is not stepped (the pad
    // above still follows the buttons, so none reads as new afterwards).
    if wm.camp_up {
        return;
    }
    let fading = wm.fade.state != visual::fade::State::Idle;
    wm.fade.update(1.);
    if fading && wm.fade.state == visual::fade::State::Idle && wm.tick < FADE_IN_TICKS {
        crate::load_timer::trace("wm faded in");
    }
    // A code mod takes the map to a field another player went to (host API
    // 1.6 `travel`), as a landing does, when no menu or event holds it.
    // [rewrite design: the original has no mods]
    if wm.leaving.is_none()
        && wm.landing.is_none()
        && wm.gummi.is_none()
        && wm.event.is_none()
        && let Some(code_mods::session::Travel::Area {
            world,
            area,
            entrance,
            programs,
        }) = code_mods::session::take_travel(|t| {
            matches!(t, code_mods::session::Travel::Area { .. })
        })
    {
        let tick = wm.tick;
        wm.log
            .push(serde_json::json!({"event":"mod_travel","tick":tick,
            "world":world,"area":area,"entrance":entrance,"programs":programs}));
        wm.leaving_by = (programs != code_mods::session::OWN_PROGRAMS).then_some(programs);
        wm.fade.fade_out(15, false);
        wm.leaving = Some(world_state::Target {
            world,
            area,
            entrance,
            spawn: None,
        });
    }
    // FUN_1401563f0: the jump goes once the fade is opaque.
    if wm.leaving.is_some() && wm.fade.state == visual::fade::State::Held {
        wm.jump = wm.leaving.take();
    }
    // FUN_1401574e0: the total play time counts every frame (to 999:59:59).
    wm.play_time = (wm.play_time + 1).min(0xcdf_e5c4);
    wm.world_times[WORLD_MAP_WORLD] = (wm.world_times[WORLD_MAP_WORLD] + 1).min(0xcdf_e5c4);
    let eventing = wm.landing.is_none() && event_tick(&mut wm, &ui);
    let held = eventing || landing_tick(&mut wm, &ui) || wm.riding || wm.leaving.is_some();
    let ci = wm.cursor;
    // The lock manager (FUN_1403dcd70; the cursor takes no automatic
    // target), then the deck's row (FUN_1403947a0) and its command, taken by
    // its selector's button (FUN_1403b1590 → FUN_140394fc0).
    lock_tick(&mut wm, !held, flicks);
    let (command, _) = cursor::command(wm.lock.is_some());
    if !held && wm.pad.pressed & SELECTOR_BIT != 0 {
        // FUN_1403b21d0 → FUN_1403ba070: the cursor takes the row only in
        // a free window of its motion, so a dash or a warp cannot be
        // started again until the cursor is a ship.
        let flags = wm.command_texts.get(&command).map_or(0, |&(_, f)| f);
        let ranges = active_ranges(&wm.actors[ci]);
        if cursor::takes_command(flags, &ranges) {
            execute(&mut wm, command);
        } else {
            let tick = wm.tick;
            wm.log
                .push(serde_json::json!({"event":"command_refused","tick":tick,
                "command":command,"ranges":ranges}));
        }
    }
    // FUN_1403a8fa0's move request (+0x10): the stick direction (up = away
    // from the camera, which looks along +Z) at the walk speed below
    // magnitude 0.8 and the run speed from it; with the stick at rest the
    // facing at no speed.
    let [x, y, magnitude] = if held { [0.; 3] } else { wm.stick };
    let len = x.hypot(y);
    let yaw = wm.actors[ci].yaw;
    let direction = if len > 0. {
        [x / len, -y / len]
    } else {
        [yaw.sin(), yaw.cos()]
    };
    let speed = if magnitude <= 0. {
        0.
    } else if magnitude < actor_physics::RUN_MAGNITUDE {
        wm.params.walk
    } else {
        wm.params.run
    };
    // FUN_1403b4780: the facing turns at +0x134 per tick toward the move.
    if speed > 0. && !matches!(wm.action, Action::Warp(_)) {
        let target = direction[0].atan2(direction[1]);
        let delta = wrap_angle(target - yaw);
        let turn = wm.params.turn;
        wm.actors[ci].yaw = wrap_angle(yaw + delta.clamp(-turn, turn));
    }
    let start = wm.actors[ci].position;
    let mut warped = None;
    // FUN_1403b9090 → FUN_14040ad70: the cursor's push shape against every
    // drawn object's (the symbols and the Gummi route ships, weight 0, so
    // the cursor gives all of it back): a displacement on top of its own
    // this tick, before the map's collision.
    let push = cursor_push(&wm, start);
    if push != [0.; 3] && !wm.pushed {
        let tick = wm.tick;
        wm.log
            .push(serde_json::json!({"event":"push","tick":tick,"at":start,"push":push}));
    }
    wm.pushed = push != [0.; 3];
    match &mut wm.action {
        Action::Ship | Action::Dash => {
            // ActionShip: FUN_140563840 → FUN_1403b7ad0 with the PRTY
            // record's +0x28 inertia and +0x2c drag; ActionDash: FUN_1405639e0
            // asks for the dash speed (+0x24) and FUN_1405639b0 steers with
            // 0.95 / 0.95. FUN_1403b89a0 runs them every second frame below
            // its speed limit.
            let (speed, inertia, drag) = if matches!(wm.action, Action::Dash) {
                (wm.dash_speed, cursor::DASH_STEER, cursor::DASH_STEER)
            } else {
                (speed, wm.params.word10, wm.params.word11)
            };
            if wm.sampler.due(speed) {
                let velocity = actor_physics::steer(wm.velocity, direction, speed, inertia, drag);
                wm.velocity = velocity;
                let dt = actor_physics::PHYSICS_STEP;
                wm.sampler.store([velocity[0] * dt, 0., velocity[1] * dt]);
            }
        }
        // ActionWarp: FUN_1405638f0 runs the path (FUN_140397820 →
        // FUN_1403b64d0 places the cursor) and the ship takes over once it
        // is spent; FUN_1405638e0 moves nothing.
        Action::Warp(path) => {
            warped = Some((path.step(), path.done()));
        }
    }
    let mut d = if warped.is_some() {
        [0.; 3]
    } else {
        wm.sampler.displacement()
    };
    d[0] += push[0];
    d[2] += push[2];
    // FUN_1403d4570: a knock-slide adds its own displacement.
    if let Some(k) = wm.knock.as_mut() {
        match k.step() {
            Some(s) if warped.is_none() => {
                d[0] += s[0];
                d[2] += s[2];
            }
            Some(_) => {}
            None => wm.knock = None,
        }
    }
    let solved = wm.collision.as_ref().map(|c| {
        collision::solve(
            c,
            &wm.body,
            &Move {
                start,
                displacement: d,
                airborne: true,
                extra_snap: 0.,
            },
        )
    });
    // The floor under the cursor (obj+0x780, the polygon's material).
    if let (Some(c), Some(s)) = (wm.collision.as_ref(), solved.as_ref()) {
        wm.floor = collision::floor_info(c, s).ground;
    }
    // FUN_1403a92c0: a wall with attribute bit 11 (+0x732 from the solve's
    // contact) stops the cursor and knocks it back along the wall's normal
    // at strength 1000 (vtable +0x130 → FUN_140394cc0 → FUN_1403d4960) once
    // per new polygon; the map's element of category bit 0 would play
    // there (FUN_1402c6730(map, 1)), and wm00 has none. The contact stays
    // latched 30 ticks after the cursor leaves the wall.
    let touch = solved.as_ref().and_then(|s| s.touch_11);
    match touch {
        None => {
            if 0. < wm.wall.1 {
                wm.wall.1 -= 1.;
                if wm.wall.1 <= 0. {
                    wm.wall.0 = 0xffff;
                }
            }
        }
        Some((poly, _)) => {
            if poly != wm.wall.0 {
                wm.wall.0 = poly;
                wm.velocity = [0.; 2];
                let normal = wm.collision.as_ref().and_then(|c| c.polygon_normal(poly));
                if let Some(n) = normal {
                    wm.knock = actor_physics::Knock::new(n, 1000., 0.);
                }
                let tick = wm.tick;
                wm.log.push(serde_json::json!({"event":"wall","tick":tick,
                    "polygon":poly,"normal":normal}));
            }
            wm.wall.1 = 30.;
        }
    }
    match warped {
        Some((at, done)) => {
            wm.actors[ci].position = at;
            if done {
                // ActionWarp's exit (FUN_140563940) clears obj+0x120 bit 1:
                // the ship shows again and pushes from the next tick.
                wm.action = Action::Ship;
                wm.actors[ci].drawn = true;
                let tick = wm.tick;
                wm.log
                    .push(serde_json::json!({"event":"warp_end","tick":tick,"at":at}));
            }
        }
        None => {
            let moved = match solved {
                Some(s) if d[0] != 0. || d[2] != 0. => s.position,
                _ => [start[0] + d[0], start[1], start[2] + d[2]],
            };
            // The cursor holds its height (ActionShip moves it in the plane).
            wm.actors[ci].position = [moved[0], start[1], moved[2]];
        }
    }
    // The motions: ActionShip's FUN_140563880 picks idle or fast with an
    // 8-tick blend (FUN_1403c6dc0); ActionDash leaves for the ship when its
    // motion has ended and the back button is up (FUN_1405639e0, mgr+0xc
    // bit 0), its exit (FUN_140563a30) blending to idle and releasing its
    // effect (FUN_140395670). Riding a symbol (op 0x110) keeps the
    // scripted motion.
    if matches!(wm.action, Action::Dash) && {
        let a = &wm.actors[ci];
        cursor::dash_over(
            a.time,
            (a.blend - a.time).max(0.),
            loop_ticks(a),
            wm.pad.held & BACK_HELD != 0,
        )
    } {
        wm.action = Action::Ship;
        set_motion(&mut wm.actors[ci], CURSOR_IDLE, cursor::BLEND);
        if let Some(h) = wm.cursor_fx[0] {
            wm.fx_requests.push(FxRequest::Release(h));
        }
        let tick = wm.tick;
        wm.log
            .push(serde_json::json!({"event":"dash_end","tick":tick}));
    }
    let wanted = cursor::ship_motion(speed, wm.params.walk, wm.params.run);
    if !wm.riding && matches!(wm.action, Action::Ship) && wm.actors[ci].motion != wanted {
        set_motion(&mut wm.actors[ci], wanted, cursor::BLEND);
    }
    // FUN_140394900: the floor's engine effect (element 5 on material 1,
    // 6 on material 2); the other is released.
    let want = cursor::engine_effect(wm.floor);
    for (slot, element) in [(0, 5), (1, 6)] {
        if want == Some((slot, element)) {
            if wm.cursor_fx[1 + slot].is_none() {
                let h = wm.start_cursor_effect(element);
                wm.cursor_fx[1 + slot] = Some(h);
            }
        } else if let Some(h) = wm.cursor_fx[1 + slot].take() {
            wm.fx_requests.push(FxRequest::Release(h));
        }
    }
    for a in &mut wm.actors {
        a.time += actor_physics::DT;
    }
    fire_triggers(&mut wm);
    let cursor = wm.actors[ci].position;
    // Camera slot 2 (the close-up or the event camera) wins over slot 1
    // (worldmap::LockOnCamera), which wins over ObjCamera.
    if let Some(c) = wm.event_camera.as_mut() {
        wm.pose = c.update();
    } else if wm.landing.is_none() {
        let now = wm.pose;
        match (wm.lock, wm.lock_camera.as_mut()) {
            (Some(target), Some(c)) => {
                wm.pose = c.update(cursor, target.centre, now);
                wm.camera.suspend();
            }
            _ => {
                let eh = wm.eh_symbol;
                wm.pose = wm.camera.update(cursor, eh, now);
            }
        }
    }
    // The deck's row and the reaction above it (FUN_14015df90 /
    // FUN_14015d670); the menu hides while the landing menu, an event or a
    // jump holds the cursor [I].
    let WorldMap {
        command: deck,
        lock,
        reaction_cmd,
        command_texts,
        ..
    } = &mut *wm;
    if let (Some(menu), Some((_, sheet))) = (deck.as_mut(), ui.ui.command.as_ref()) {
        let (_, message) = cursor::command(lock.is_some());
        menu.items = vec![Item {
            label: ui.ui.message(message),
            icon: 0,
            colour: 0,
        }];
        // The symbols' and routes' reactions are offered in display mode 0
        // (FUN_140407de0 with no angle gate).
        menu.reaction = reaction_cmd.and_then(|c| {
            command_texts.get(&c).map(|&(text, flags)| Reaction {
                command: c,
                label: ui.ui.message(text),
                mode: 0,
                flag3: flags & 8 != 0,
                restart: false,
            })
        });
        menu.update(&sheet.sequence);
    }
    // The reticle on the held target's centre (FUN_1403dd770: group 0x1b,
    // a manual lock on pool 0).
    if let Some((_, fiel)) = ui.ui.field.as_ref() {
        let held = wm.lock.map(|c| {
            (
                lock_on::Held {
                    key: c.object as u64,
                    manual: true,
                    primary_pool: true,
                    ..lock_on::Held::default()
                },
                c.centre,
            )
        });
        let pose = wm.pose;
        let draw = wm
            .reticle
            .step(&fiel.sequence, held, &|at| project(&pose, at), 0);
        wm.reticle_draw = draw;
    }
    // dk::WM_TOTAL_INFO's tick (FUN_14038e8c0) with FUN_140157390's hours
    // and minutes.
    let seconds = wm.play_time / 60;
    let seq = &ui.ui.layout.layout.sequences[world_map_menu::SEQUENCE];
    if let Some(t) = wm.total.as_mut() {
        t.update(seq, seconds / 3600, seconds % 3600 / 60);
        if t.done() {
            wm.total = None;
        }
    }
    let t = wm.tick;
    if t.is_multiple_of(60) {
        let velocity = wm.velocity;
        let reaction = wm.reaction.and_then(|r| actor_world(&wm.actors[r]));
        let motion = wm.actors[ci].motion;
        let action = match wm.action {
            Action::Ship => "ship",
            Action::Dash => "dash",
            Action::Warp(_) => "warp",
        };
        let (floor, lock) = (wm.floor, wm.lock.map(|c| c.object));
        wm.log.push(serde_json::json!({"event":"cursor","tick":t,
            "position":cursor,"motion":motion,"velocity":velocity,"reaction":reaction,
            "action":action,"floor":floor,"lock":lock}));
    }
}

/// The lock manager's sounds (FUN_1401dd170 7 and 8).
const SE_LOCK: u32 = 7;
const SE_UNLOCK: u32 = 8;

/// FUN_1403c86a0: the motion restarts with `blend` ticks of crossfade.
fn set_motion(a: &mut Actor, motion: u16, blend: f32) {
    a.motion = motion;
    a.time = 0.;
    a.blend = blend;
}

/// The motion vtable's +0x30 (FUN_1401da670): the loop start in ticks,
/// (return − start) · 60 / fps, which FUN_1403c7e70 compares the clock
/// with.
fn loop_ticks(a: &Actor) -> f32 {
    let Some(m) = a.motions.get(&a.motion) else {
        return 0.;
    };
    let (start, _, fps, ret) = m.frame_window().unwrap_or((0., 1., 30., 0.));
    (ret - start) * 60. / fps.max(1.)
}

/// The range kinds the actor's motion clock is in (FUN_14040e740:
/// start ≤ frame and frame < end, an end of -1 open).
fn active_ranges(a: &Actor) -> Vec<u8> {
    let (Some(m), Some(list)) = (a.motions.get(&a.motion), a.ranges.get(&a.motion)) else {
        return Vec::new();
    };
    let frame = motion_time(m, a.time);
    list.iter()
        .filter(|&&(start, end, _)| {
            f32::from(start) <= frame && (end < 0 || frame < f32::from(end))
        })
        .map(|&(_, _, kind)| kind)
        .collect()
}

/// The world map's game world (DAT_140717008 while it runs).
const WORLD_MAP_WORLD: usize = 15;

/// The camp chain for one tick (the camp task FUN_14031d3c0): the landing
/// grid's journal request, then START opening the camp while the map is
/// free (FUN_1401572b0 waits for no load and an idle fade).
fn camp_tick(
    mut wm: ResMut<WorldMap>,
    mut host: ResMut<CampHost>,
    mut frame: ResMut<Ui2dFrame>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(camp) = host.0.as_mut() else {
        return;
    };
    if !wm.started {
        return;
    }
    let mut sounds = Vec::new();
    if std::mem::take(&mut wm.journal_request) {
        sounds.extend(camp.open_journal());
    }
    let can_open = wm.landing.is_none()
        && wm.event.is_none()
        && wm.event_queue.is_empty()
        && wm.leaving.is_none()
        && !wm.riding
        && wm.fade.state == visual::fade::State::Idle;
    let raw = if wm.leaving.is_some() { 0 } else { wm.raw };
    let (stick, devices, play_time) = (wm.stick, wm.devices, wm.play_time);
    sounds.extend(camp.tick(
        raw,
        stick,
        devices,
        can_open,
        play_time,
        &mut frame,
        &mut images,
    ));
    wm.camp_up = camp.menu_up();
    wm.sounds.extend(sounds);
    let log = std::mem::take(&mut camp.log);
    wm.log.extend(log);
}

/// Plays this tick's sound requests and starts the field BGM once decoded.
fn play_audio(mut wm: ResMut<WorldMap>, mut audio: ResMut<AudioRes>) {
    let audio = &mut *audio;
    let tick = wm.tick;
    for id in std::mem::take(&mut wm.sounds) {
        let resolved = audio.banks.request(id).ok().flatten();
        wm.log
            .push(serde_json::json!({"event":"sound","tick":tick,"id":id,
            "layers":resolved.as_ref().map(|r| r.layers.len())}));
        if let (Some(output), Some(r)) = (audio.output.as_ref(), resolved)
            && let Ok(mut mixer) = output.mixer.lock()
        {
            for layer in r.layers {
                mixer.play(layer, id, r.volume, 1.);
            }
        }
    }
    // FUN_1401df740: 10 units are 10 / 240 of a second [I: count 41, in ms].
    for id in std::mem::take(&mut wm.sound_fades) {
        if let Some(output) = audio.output.as_ref()
            && let Ok(mut mixer) = output.mixer.lock()
        {
            mixer.fade(id, 0., 10. / 240., audio::FadeEnd::Stop);
        }
        let tick = wm.tick;
        wm.log
            .push(serde_json::json!({"event":"sound_fade","tick":tick,"id":id}));
    }
    // A hidden map element's sound is muted (FUN_1401df020) until it shows.
    for (id, muted) in std::mem::take(&mut wm.sound_mutes) {
        if let Some(output) = audio.output.as_ref()
            && let Ok(mut mixer) = output.mixer.lock()
        {
            mixer.mute(id, muted);
        }
    }
    // Map effect sounds stop with their draw group.
    for id in std::mem::take(&mut wm.sound_stops) {
        if let Some(output) = audio.output.as_ref()
            && let Ok(mut mixer) = output.mixer.lock()
        {
            mixer.stop(id);
        }
    }
    // Op 0x108: the last voice stops and this one plays at volume 0x3fff.
    for (event, entry) in std::mem::take(&mut wm.voices) {
        let clip = audio.voices.get(&(event, entry)).cloned();
        wm.log.push(
            serde_json::json!({"event":"voice","tick":tick,"event_id":event,
            "entry":entry,"found":clip.is_some()}),
        );
        if let (Some(output), Some(clip)) = (audio.output.as_ref(), clip)
            && let Ok(mut mixer) = output.mixer.lock()
        {
            mixer.stop(VOICE_KEY);
            mixer.play(clip, VOICE_KEY, 0x3fff as f32 / 16383., 1.);
        }
    }
    if audio.bgm_started {
        return;
    }
    let decoded = audio
        .music
        .as_ref()
        .and_then(|slot| slot.lock().ok().and_then(|mut m| m.take()));
    match decoded {
        Some(Ok(m)) => {
            if let Some(output) = audio.output.as_ref()
                && let Ok(mut mixer) = output.mixer.lock()
            {
                mixer.play(m.clip.clone(), BGM_KEY, m.volume, 1.);
            }
            audio.bgm_started = true;
            wm.log
                .push(serde_json::json!({"event":"bgm_start","tick":tick,"stats":m.stats}));
        }
        Some(Err(e)) => {
            audio.bgm_started = true;
            wm.log
                .push(serde_json::json!({"event":"bgm_failed","tick":tick,"error":e}));
        }
        None => {}
    }
}

/// This frame's 2D draws: the lock-on reticle (priority 4000), the
/// cursor's deck, the info panels, the total play time and the landing
/// menu, the message window and the fade.
fn draw_ui(
    mut wm: ResMut<WorldMap>,
    ui: Res<UiRes>,
    mut frame: ResMut<Ui2dFrame>,
    mut camp: ResMut<CampHost>,
    mut images: ResMut<Assets<Image>>,
) {
    let layout = &ui.ui.layout.layout;
    let seq = &layout.sequences[world_map_menu::SEQUENCE];
    let font = Font {
        widths: &ui.ui.font.widths,
        pad: 1,
    };
    // The after-clear menu over its own black backdrop.
    if let (Some((list, ..)), Some(menu)) = (&wm.gummi_list, ui.ui.gummi_lists.as_ref()) {
        for (sheet, quads) in list.draw(&menu.layout.sequences, &font) {
            let slot = match sheet {
                world_map_menu::Sheet::Image(k) => ui.gummi_list_images.get(k).copied(),
                world_map_menu::Sheet::Font => Some(ui.font),
                world_map_menu::Sheet::Icon => Some(ui.icon),
                world_map_menu::Sheet::Picture(_) => None,
                world_map_menu::Sheet::White => Some(ui.white),
            };
            if let Some(s) = slot {
                frame.draws.push((s, quads));
            }
        }
        return;
    }
    // The result panel over black, where the flight's scene would be.
    if let (Some((panel, _)), Some(menu)) = (&wm.gummi_result, ui.ui.gummi_sprites.as_ref()) {
        frame.draws.push((
            ui.white,
            vec![data::sprite_sequence::Quad {
                corners: [[-200., -10.], [712., -10.], [-200., 426.], [712., 426.]],
                uv: [0, 0, 1, 1],
                colors: [[0., 0., 0., 1.]; 4],
                blend: 0,
            }],
        ));
        let seqs = &menu.layout.sequences;
        let notice = wm.gummi_handout.window.draw(seqs, &font);
        let list = wm
            .gummi_handout
            .list
            .iter()
            .flat_map(|l| l.draw(seqs, &font))
            .collect::<Vec<_>>();
        for (sheet, quads) in panel
            .draw(seqs, &font)
            .into_iter()
            .chain(notice)
            .chain(list)
        {
            let slot = match sheet {
                world_map_menu::Sheet::Image(k) => ui.gummi_sprite_images.get(k).copied(),
                world_map_menu::Sheet::Font => Some(ui.font),
                world_map_menu::Sheet::Icon => Some(ui.icon),
                world_map_menu::Sheet::Picture(_) => None,
                world_map_menu::Sheet::White => Some(ui.white),
            };
            if let Some(s) = slot {
                frame.draws.push((s, quads));
            }
        }
        // States 6 and 7: an unlock notice on `advice.lad`, its picture as
        // image 0 (a new one takes the last one's slot).
        let h = &mut wm.gummi_handout;
        if let Some(p) = h.notice_picture.take() {
            let slot = frame.add_sheet(&mut images, p.rgba, p.size, p.scale);
            if let Some(old) = h.notice_slot {
                let sheet = frame.sheets.pop().expect("the sheet just added");
                let previous = frame.sheets[old].image.id();
                frame.rebind(old, sheet);
                images.remove(previous);
            } else {
                h.notice_slot = Some(slot);
            }
        }
        if let (true, Some((_, data))) = (h.notice.is_open(), ui.ui.gummi.as_ref()) {
            for (sheet, quads) in h.notice.draw(&data.advice_layout, &font) {
                let slot = match sheet {
                    world_map_menu::Sheet::Image(0) => h.notice_slot,
                    world_map_menu::Sheet::Font => Some(ui.font),
                    world_map_menu::Sheet::Icon => Some(ui.icon),
                    _ => None,
                };
                if let Some(s) = slot {
                    frame.draws.push((s, quads));
                }
            }
        }
        return;
    }
    // The Gummi menu over black, where its 3D room would be.
    if let (Some((top, _)), Some((menu, _))) = (&wm.gummi, ui.ui.gummi.as_ref()) {
        frame.draws.push((
            ui.white,
            vec![data::sprite_sequence::Quad {
                corners: [[-200., -10.], [712., -10.], [-200., 426.], [712., 426.]],
                uv: [0, 0, 1, 1],
                colors: [[0., 0., 0., 1.]; 4],
                blend: 0,
            }],
        ));
        for (sheet, quads) in top.draw(&menu.layout, &font) {
            let slot = match sheet {
                world_map_menu::Sheet::Image(k) => ui.gummi_images.get(k).copied(),
                world_map_menu::Sheet::Font => Some(ui.font),
                world_map_menu::Sheet::Icon => Some(ui.icon),
                world_map_menu::Sheet::Picture(_) => None,
                world_map_menu::Sheet::White => Some(ui.white),
            };
            if let Some(s) = slot {
                frame.draws.push((s, quads));
            }
        }
        // The menu mode replaces the map (FUN_140394690).
        return;
    }
    if let (Some(visual::gauge::Draw::Quads { quads, .. }), Some(sheet)) =
        (wm.reticle_draw.as_ref(), ui.fiel)
    {
        frame.draws.push((sheet, quads.clone()));
    }
    // The deck hides while the landing menu, an event or a jump holds the
    // cursor [I].
    let shown = wm.landing.is_none()
        && wm.event.is_none()
        && wm.event_queue.is_empty()
        && wm.leaving.is_none();
    if shown
        && let (Some(menu), Some((_, sheet)), Some(slot)) =
            (wm.command.as_mut(), ui.ui.command.as_ref(), ui.command)
    {
        for d in menu.draw(&sheet.sequence, &font, slot, ui.font, ui.icon) {
            if let visual::gauge::Draw::Quads { quads, sheet, .. } = d {
                frame.draws.push((sheet, quads));
            }
        }
    }
    let mut items = Vec::new();
    if let Some((state, menu, _)) = &wm.landing {
        items.extend(menu.draw(layout, state, &font));
    }
    if let Some(info) = &wm.info {
        items.extend(info.draw(seq, &font));
    }
    if let Some(info) = &wm.route_info {
        items.extend(info.draw(seq, &font));
    }
    if let Some(total) = &wm.total {
        items.extend(total.draw(seq, &font));
    }
    for (sheet, quads) in items.drain(..) {
        let slot = match sheet {
            world_map_menu::Sheet::Image(k) => ui.images.get(k).copied(),
            world_map_menu::Sheet::Picture(k) => ui.pictures.get(k).copied(),
            world_map_menu::Sheet::Font => Some(ui.font),
            world_map_menu::Sheet::Icon => Some(ui.icon),
            world_map_menu::Sheet::White => Some(ui.white),
        };
        if let Some(s) = slot {
            frame.draws.push((s, quads));
        }
    }
    if let (Some(w), Some(window), Some(evt)) = (&wm.window, ui.window, ui.event_font) {
        for d in w.draw(window, evt) {
            if let visual::gauge::Draw::Quads { quads, sheet, .. } = d {
                frame.draws.push((sheet, quads));
            }
        }
    }
    // The camp, its curtain and the journal over the map.
    if let Some(c) = camp.0.as_mut() {
        c.draw(&mut frame);
    }
    // dk::Fade on top (black blends, white adds).
    if wm.fade.state != visual::fade::State::Idle {
        let ([r, g, b, a], additive) = wm.fade.colour();
        let (l, rr) = (-200., 712.);
        frame.draws.push((
            ui.white,
            vec![data::sprite_sequence::Quad {
                corners: [[l, -10.], [rr, -10.], [l, 426.], [rr, 426.]],
                uv: [0, 0, 1, 1],
                colors: [[r, g, b, a]; 4],
                blend: additive as i32,
            }],
        ));
    }
}

/// One tick of the effects: the map's elements follow the draw groups
/// (FUN_1402c7010 per group switched on, in bit then table order;
/// FUN_1402c65a0 per group switched off), the objects' starts and stops
/// apply, and every instance steps against the camera.
fn effects_tick(
    mut wm: ResMut<WorldMap>,
    mut fx: ResMut<effects::Effects>,
    posed: Res<PosedBones>,
    mut last: Local<Option<u64>>,
) {
    if *last == Some(wm.tick) {
        return;
    }
    *last = Some(wm.tick);
    let mut step = effects::Step::default();
    // The event's first widget hides the map's elements and its last brings
    // them back (FUN_14038ee70 -> FUN_1401625f0, FUN_14038f1f0 /
    // FUN_14038f150 -> FUN_140162460).
    let shown = wm.scene.shown();
    if shown != fx.map_hidden {
        fx.map_hidden = shown;
        let n = fx.hide_map(shown, &mut step);
        step.log
            .push(serde_json::json!({"event":"map_fx_hidden","hidden":shown,"elements":n}));
    }
    let (mask, before) = (wm.bg_mask, fx.map_mask);
    if let Some(pax) = wm.map_pax.clone() {
        for bit in 0..64u8 {
            let (now, was) = (mask >> bit & 1 != 0, before >> bit & 1 != 0);
            if now && !was {
                for (index, element) in pax.elements.iter().enumerate() {
                    if element.group == bit {
                        wm.next_fx += 1;
                        let handle = wm.next_fx;
                        fx.start(
                            handle,
                            &pax,
                            effects::Start::Map { index },
                            |_, _| None,
                            &mut step,
                        );
                    }
                }
            } else if was && !now {
                fx.stop_group(bit, &mut step);
            }
        }
    }
    fx.map_mask = mask;
    for request in std::mem::take(&mut wm.fx_requests) {
        match request {
            FxRequest::Stop(handle) => fx.stop(handle, &mut step),
            FxRequest::Release(handle) => fx.release(handle),
            FxRequest::ReleaseMotion(actor) => fx.release_motion(actor),
            FxRequest::Object { handle, actor, id } => {
                let a = &wm.actors[actor];
                // [Tour aid] KH2RW_WM_FX_SKIP=<pax>:<element>,... (or `all`)
                // leaves those object elements out, to tell them apart in
                // captures.
                if let Some(skip) = visual::env::var("KH2RW_WM_FX_SKIP")
                    && let Some(p) = a.pax.as_ref()
                    && (skip == "all"
                        || skip
                            .split(',')
                            .any(|k| k.trim() == format!("{}:{id}", p.name)))
                {
                    continue;
                }
                let Some(pax) = a.pax.clone() else {
                    step.log.push(serde_json::json!({"event":"effect_no_pax",
                        "actor":actor,"element":id}));
                    continue;
                };
                let actors = &wm.actors;
                fx.start(
                    handle,
                    &pax,
                    effects::Start::Object { actor, id },
                    |i, code| bone_matrix(actors.get(i)?, posed.0.get(&i), code),
                    &mut step,
                );
            }
        }
    }
    let actors = &wm.actors;
    fx.follow(|i, code| bone_matrix(actors.get(i)?, posed.0.get(&i), code));
    let view = effects::view(wm.pose.eye, wm.pose.target);
    fx.step(&view, &mut step);
    let tick = wm.tick;
    wm.sounds.extend(step.sounds);
    wm.sound_stops.extend(step.stops);
    wm.sound_mutes.extend(step.mutes);
    for mut v in step.log {
        if let Some(o) = v.as_object_mut() {
            o.insert("tick".into(), tick.into());
        }
        wm.log.push(v);
    }
    if tick.is_multiple_of(120) && fx.running() > 0 {
        let (running, vertices) = (fx.running(), fx.vertices());
        wm.log
            .push(serde_json::json!({"event":"effects_state","tick":tick,
            "running":running,"vertices":vertices,"parts":fx.parts()}));
    }
}

/// The effect meshes, under the map so that they hide with it.
fn present_effects(
    mut commands: Commands,
    mut fx: ResMut<effects::Effects>,
    maps: Query<Entity, With<MapRoot>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<visual::effect_draw::EffectMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut seen: Query<&mut Visibility, With<visual::effect_mesh::EffectMesh>>,
) {
    effects::present(
        &mut commands,
        &mut fx,
        maps.single().ok(),
        &mut meshes,
        &mut materials,
        &mut images,
        &mut seen,
    );
}

/// The frames before the map's first tick: the first one's time and the
/// last one's.
#[derive(Default)]
struct WarmUp {
    first: Option<std::time::Instant>,
    last: Option<std::time::Instant>,
}

// Bevy systems take each resource as a parameter.
#[allow(clippy::too_many_arguments)]
fn finish(
    mut commands: Commands,
    mut wm: ResMut<WorldMap>,
    mut exit: MessageWriter<AppExit>,
    mut closed: MessageReader<bevy::window::WindowCloseRequested>,
    keys: Res<ButtonInput<KeyCode>>,
    camp: Res<CampHost>,
    mut warm_up: Local<WarmUp>,
    mut ahead: Local<LandingAhead>,
    mut handed_over: Local<bool>,
) {
    wm.frames = wm.frames.saturating_add(1);
    landing_ahead(&wm, camp.0.as_ref(), &mut ahead);
    if !wm.started {
        let now = std::time::Instant::now();
        let quick = warm_up
            .last
            .is_some_and(|l| (now - l).as_secs_f64() * 1e3 < SETTLED_MS);
        warm_up.last = Some(now);
        wm.settled = if quick { wm.settled + 1 } else { 0 };
        let waited = now - *warm_up.first.get_or_insert(now) >= PIPELINE_WAIT_MAX;
        let compiling = visual::pipelines::waiting() > 0 && !waited;
        crate::loading_screen::hold(compiling);
        if !compiling && (wm.settled >= SETTLED_FRAMES || wm.frames >= WARM_UP_FRAMES) {
            wm.started = true;
            let frames = wm.frames;
            wm.log
                .push(serde_json::json!({"event":"first_tick","frame":frames,
                    "after_ms":warm_up.first.map_or(0, |f| f.elapsed().as_millis() as u64)}));
            crate::load_timer::trace("wm first tick");
        }
    }
    // (A test faster than real time takes none.)
    if audio::test_pace::on() {
        wm.captures_taken = AUTOPLAY_CAPTURES.len();
    }
    if let Some(dir) = wm.autoplay.clone()
        && !wm.capture_pending
        && let Some(&at) = AUTOPLAY_CAPTURES.get(wm.captures_taken)
        && wm.tick >= at
    {
        wm.capture_pending = true;
        let index = wm.captures_taken;
        let path = dir.join(format!("world-map-{index:02}.png"));
        let tick = wm.tick;
        commands.spawn(Screenshot::primary_window()).observe(
            move |captured: On<ScreenshotCaptured>, mut wm: ResMut<WorldMap>| {
                if let Ok(image) = captured.image.clone().try_into_dynamic()
                    && let Ok(mut file) =
                        OpenOptions::new().write(true).create_new(true).open(&path)
                {
                    let _ = image.write_to(&mut file, image::ImageFormat::Png);
                }
                wm.capture_pending = false;
                wm.captures_taken += 1;
                wm.log
                    .push(serde_json::json!({"event":"capture","index":index,"tick":tick}));
            },
        );
    }
    // The jump (FUN_1403946d0 → FUN_140152990): the world map ends and,
    // given a field config to start from, the field opens at the target.
    // [Test aid] A chained run's landing (`KH2RW_WM_AUTOPLAY_LAND` with
    // `KH2RW_CHAIN=1`) ends the map at its jump, however long the arrival
    // scenes played first, not at the tour's fixed end.
    let land = wm.autoplay.is_some()
        && crate::save_files::chain_test()
        && visual::env::is_set("KH2RW_WM_AUTOPLAY_LAND");
    let jumped = (wm.jump.is_some() || wm.flight.is_some()) && land
        || (wm.jump.is_some() || wm.flight.is_some()) && wm.autoplay.is_none()
        || wm.reenter.is_some() && (wm.autoplay.is_none() || crate::save_files::chain_test());
    let done = jumped
        || land && wm.tick - wm.event_ticks >= LAND_GIVE_UP
        || !land
            && wm.autoplay.is_some()
            && wm.tick >= AUTOPLAY_END
            && wm.captures_taken >= AUTOPLAY_CAPTURES.len();
    // Once: the host fades the map out over the next frames while the
    // next part already decodes from the hand-over image, so writing it
    // again each frame emptied it under the reader ("a save is 69568
    // bytes, this one 0" on a Disney Castle landing).
    if (closed.read().count() > 0 || keys.just_pressed(KeyCode::Escape) || done)
        && !std::mem::replace(&mut *handed_over, true)
    {
        for line in wm.log.drain(..) {
            println!("{line}");
        }
        if let Some((route, level, ex)) = wm.flight.filter(|_| wm.autoplay.is_none() || land) {
            println!("{}", start_flight(&wm, camp.0.as_ref(), route, level, ex));
        }
        if let Some(route) = wm
            .reenter
            .filter(|_| wm.autoplay.is_none() || crate::save_files::chain_test())
        {
            println!("{}", reenter_map(&wm, camp.0.as_ref(), route));
        }
        if let Some(t) = wm.jump {
            println!(
                "{}",
                serde_json::json!({"event":"jump","world":t.world,"area":t.area,"entrance":t.entrance})
            );
            if let Some(h) = &wm.field {
                let image = landing_image(&wm, h, t, camp.0.as_ref());
                println!(
                    "{}",
                    start_field(h, (t, wm.leaving_by), wm.autoplay.is_some(), &image)
                );
            }
        }
        exit.write(AppExit::Success);
    }
}
