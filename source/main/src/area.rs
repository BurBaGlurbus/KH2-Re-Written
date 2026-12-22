//! Field areas for the test room: an area's map, ARD scripts, story
//! programs and spawn points loaded by name from the selected install, as
//! the exe's area loader does (FUN_140152680 → FUN_14039c860 →
//! FUN_1403a2170; map names FUN_140161c50, ARD FUN_1403a2060).
use crate::npcs::{FieldNpc, Lcg, NpcKind};
use ::area::{
    Area, PlayerProbe, Request, Spawn,
    progress::{self, Progress},
    script::{self, EventEntry, Location, ScriptRandom},
    world_state::{self, WorldTables},
};
use bevy::prelude::{Quat, Vec3};
use collision::{Body, Query};
use data::{
    ard::{self, tag},
    bar,
    member_table::{self, MemberTable},
    objentry,
    path_lookup::Library,
    probe_source::ProbeSource,
    room_collision,
};
use std::{collections::HashMap, sync::Arc};
use visual::{
    dialogue::{self, Op},
    hud,
    room::{LoadedRoom, load_room_archive},
};

mod loading;
pub(crate) use loading::story_progress;
mod places;
pub mod read_ahead;
mod story_walk;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// Sora's map body: P_EX100.mdlx BAR type 23 entry 0 (kind 4, r 90, h 90,
/// ph 115), collision class 0 (FUN_1403d5840) [collide-01 §2].
pub const SORA_BODY: Body = Body {
    radius: 90.,
    height: 90.,
    offset: 115.,
    mode: 1,
    class: 0,
};

/// How many worlds the world table has.
pub const WORLD_COUNT: usize = progress::WORLDS.len();

/// A world's two-letter code: the game's, or the file code a made world
/// has in this run (`data::worlds`).
pub fn world_code(world: u8) -> Option<&'static str> {
    progress::world_code(world)
}

/// How many worlds there are now: the game's and the ones mods added.
pub fn world_count() -> usize {
    data::worlds::count()
}

/// Debug-menu names of the worlds in `progress::WORLDS` order (rewrite
/// labels, not game text); the code where none is known.
pub fn world_name(world: u8) -> &'static str {
    const NAMES: [&str; 19] = [
        "zz",
        "es",
        "Twilight Town",
        "Destiny Islands",
        "Hollow Bastion",
        "Beast's Castle",
        "Olympus Coliseum",
        "Agrabah",
        "The Land of Dragons",
        "100 Acre Wood",
        "Pride Lands",
        "Atlantica",
        "Disney Castle",
        "Timeless River",
        "Halloween Town",
        "World Map",
        "Port Royal",
        "Space Paranoids",
        "The World That Never Was",
    ];
    NAMES
        .get(world as usize)
        .copied()
        .or_else(|| data::worlds::shown(world))
        .unwrap_or("?")
}

/// `AreaSource::fork`'s copy before its indexes are open.
pub struct UnopenedFork {
    source: Arc<ProbeSource>,
    make: Box<dyn FnOnce(Library) -> AreaSource + Send>,
}

impl UnopenedFork {
    /// Opens the six indexes (`Library::open`) and makes the fork.
    pub fn open(self) -> Result<AreaSource> {
        let library = Library::open(&self.source)?;
        Ok((self.make)(library))
    }
}

/// The installed files an area needs, opened once per session.
pub struct AreaSource {
    source: Arc<ProbeSource>,
    library: Library,
    progress: Progress,
    /// 00objentry records and their index by object id.
    objects: Vec<objentry::ObjectEntry>,
    object_index: HashMap<u32, usize>,
    /// Loaded townsperson models (kept across area changes) by objentry id.
    pub kinds: Vec<NpcKind>,
    kind_index: HashMap<u32, usize>,
    /// Every kind's AI program by that index (a fork holds no older kinds).
    kind_programs: Vec<crate::npcs::Program>,
    /// Index of `kinds[0]` (nonzero in a fork, whose new kinds follow the
    /// ones its parent already holds).
    kind_base: usize,
    rng: ScriptRandom,
    /// Place names by (world, area) (msg/us/place.bin → sys.bar) and the
    /// "???" shown for places not visited yet (sys 0x82b8).
    place_names: HashMap<(u8, u8), Vec<u8>>,
    /// Per world (index as in `progress::WORLDS`), the areas whose map is
    /// installed.
    rooms: Vec<Vec<u8>>,
    /// 03system 'arif' (per-room table) and the BGM pair last started.
    arif: Vec<u8>,
    last_pair: Option<[u16; 2]>,
    pub unknown_place: Vec<u8>,
    /// Disable-reason texts by 'dsa' message word.
    reasons: HashMap<u16, Vec<u8>>,
    /// The ARD language directory (`*0x1408ec5d0`; "us" in this build).
    language: &'static str,
    /// 03system `cmd`: execute and argument by command.
    commands: HashMap<u16, (u16, i16)>,
    /// 07localset.bin (`data::world_map::read_program_areas`).
    program_areas: Vec<Vec<(u16, u16)>>,
    /// 03system `memt`.
    members: MemberTable,
    /// 03system `trsr`.
    treasures: Vec<data::journal_table::Treasure>,
    /// `15jigsaw.bin` (FUN_1403e7310): where each puzzle piece lies.
    pieces: Vec<data::journal_table::Piece>,
}

/// The object that offers a door between worlds or the like: a type-8 object
/// with a reaction shape (FUN_140407de0) whose command raises a signal.
#[derive(Clone, Copy, Debug)]
pub struct Gate {
    /// Scene position (Y up).
    pub position: Vec3,
    pub shape: data::object_collision::Entry,
    /// The TARGET entry the reaction command's marker stands on
    /// (`object_collision::target_for`); None puts it at `position`.
    pub mark: Option<data::object_collision::Entry>,
    pub command: u16,
    pub signal: i32,
}

/// A type-8 object whose reaction runs its placement's talk script
/// (FUN_1403a8b10 execute 0x1e / 0x1f → FUN_140400cd0) when that script is
/// more than one signal the area jumps on: the examine points (F_EX000),
/// such as the Mansion library's book ("Read The Book", 639), whose message
/// ends in choice rows (0xa, 0xb, 0xc, 0x33). The talk window runs it as a
/// townsperson's.
#[derive(Clone, Copy, Debug)]
pub struct TalkPoint {
    /// Scene position (Y up) and yaw.
    pub position: Vec3,
    pub yaw: f32,
    pub shape: data::object_collision::Entry,
    /// The marker's TARGET entry, as `Gate::mark`.
    pub mark: Option<data::object_collision::Entry>,
    /// The command offered (the spawn record's +0x2c for argument 0x83).
    pub command: u16,
    /// Libretto (talk) id.
    pub talk: u16,
}

impl TalkPoint {
    /// The centre of its REACTION shape, as the command search builds it
    /// (`reaction_command`'s talk shape): the entry's offset turned by the
    /// object's heading, raised by its height offset. A notice on a wall
    /// stands well above the ground its shape lies on.
    pub fn centre(&self) -> Vec3 {
        let e = &self.shape;
        self.position
            + Quat::from_rotation_y(self.yaw)
                * Vec3::new(
                    f32::from(e.position[0]),
                    -f32::from(e.position[1]),
                    f32::from(e.position[2]),
                )
            + Vec3::Y * f32::from(e.position_height)
    }
}

/// Where a signal's area entry sends the game (FUN_1403f60d0 → FUN_1403a46e0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalJump {
    /// Kind 1 by place, kind 2 by program id (FUN_1403a4bd0).
    Field {
        world: u8,
        area: u8,
        entrance: u8,
        programs: [i16; 3],
    },
    /// Kind 4 (FUN_140154e20): the map, beside this world.
    WorldMap(u8),
    /// Kind 5: menu mode 0x0F (FUN_1402e4950(0xf, -1)), the ending screen.
    Ending,
    /// Kind 6: FUN_140154dd0(0), whose task (FUN_140154ee0) fades the screen
    /// out over 15 frames, waits for the fade and ends the game mode.
    EndMode,
}

/// Who the party is in an area: objects, Sora's first (FUN_140405190(0),
/// FUN_1403c32e0).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Members {
    pub player: u16,
    pub friends: Vec<u16>,
    /// `memt`'s result for the place: the object of each member type
    /// (FUN_1403e2eb0, `DAT_142a25300`).
    pub objects: Vec<u16>,
    /// The world's member bytes (save +0x3534 + 4 × world) after the area's
    /// op 0x0f, when it has one, starting from a new row.
    pub record: Option<[u8; 4]>,
    /// The op's presets: FUN_1403e31f0 applies them over the world's own row.
    pub presets: Vec<u32>,
}

/// FUN_1403f60d0(signal, 0): the area's entry for the signal (an entry with no
/// spawn id matches; the last such wins, as the exe's walk leaves it) and
/// FUN_1403a4bd0's reading of its jump. An entry's event (FUN_1403ac350) is
/// not played here.
fn signal_jump(
    events: &[EventEntry],
    program_areas: &[Vec<(u16, u16)>],
    signal: i32,
) -> Option<SignalJump> {
    let entry = events
        .iter()
        .find(|e| e.signal == signal && e.spawn_id == 0)
        .or_else(|| {
            events
                .iter()
                .rev()
                .find(|e| e.signal == signal && e.spawn_id < 0)
        })?;
    entry_jump(entry, program_areas)
}

/// What firing an event entry (FUN_1403f61a0) leaves to its caller.
pub struct Fired {
    pub event: Option<(u32, i16)>,
    pub flag: Option<i16>,
    /// The event gifts' `trsr` rows the entry gives.
    pub gifts: Vec<data::journal_table::Treasure>,
}

/// FUN_1403a4bd0's reading of an entry's jump: kinds 1, 2 and 4, kinds 5
/// and 6 (no place: FUN_1403a46e0 acts on the kind alone), and kind 3,
/// the stored place `DAT_140717028` (a door's target, or the next door that
/// `trap_area_set_next_entrance` wrote: a Coliseum cup's next round).
fn entry_jump(entry: &EventEntry, program_areas: &[Vec<(u16, u16)>]) -> Option<SignalJump> {
    let [kind, world, area, entrance, program, _] = entry.jump?;
    match kind {
        3 => enemy::world::next_place().map(|p| SignalJump::Field {
            world: p.world,
            area: p.area,
            entrance: p.entrance,
            programs: p.programs,
        }),
        1 => Some(SignalJump::Field {
            world: world as u8,
            area: area as u8,
            entrance: entrance as u8,
            programs: [-1; 3],
        }),
        2 => {
            let t = world_state::resolve_program(program_areas, world as u8, program as u16)?;
            Some(SignalJump::Field {
                world: t.world,
                area: t.area,
                entrance: entrance as u8,
                programs: [program; 3],
            })
        }
        4 => Some(SignalJump::WorldMap(world as u8)),
        5 => Some(SignalJump::Ending),
        6 => Some(SignalJump::EndMode),
        _ => None,
    }
}

/// FUN_14039fbc0(0x7a, 2): where FUN_1403a46e0's redirect lands.
fn redirect_target(program_areas: &[Vec<(u16, u16)>]) -> Option<SignalJump> {
    let (world, program) = progress::WONDERS_PROGRAM;
    let t = world_state::resolve_program(program_areas, world, program)?;
    Some(SignalJump::Field {
        world: t.world,
        area: t.area,
        entrance: t.entrance,
        programs: [program as i16; 3],
    })
}

/// One loaded area.
pub struct LoadedArea {
    pub world: u8,
    pub area: u8,
    pub programs: [i16; 3],
    /// Taken by the field when the area becomes current.
    collision: Option<collision::World>,
    pub state: Area,
    /// Entities the scripts created.
    #[allow(dead_code)]
    pub spawns: Vec<Spawn>,
    /// Music changes for this entry.
    pub music: MusicChange,
    /// Map objects (lamps, signs, clock) and their placements.
    pub bobs: visual::scenery::LoadedBobs,
    /// The townspeople of this area (objentry type 15, spawn types 0/1/3,
    /// then zone-spawned ones as Sora enters their zones).
    pub npcs: Vec<FieldNpc>,
    /// The treasure chests of this area's spawns (objentry type 10).
    pub chests: Vec<crate::chests::Chest>,
    /// The crowds of this area's spawns (objentry type 0x16, sub types 2
    /// and 3), their members placed on the map's floor.
    pub crowds: Vec<crate::crowds::Crowd>,
    /// The puzzle pieces of this area's spawns (objentry type 0x18).
    pub pieces: Vec<crate::pieces::FieldPiece>,
    /// Spawn-type-2 townspeople waiting for their zone.
    pub deferred: Vec<Deferred>,
    /// Libretto scripts by talk id and their message texts.
    pub scripts: HashMap<u16, Vec<Op>>,
    pub lines: HashMap<u32, Vec<u8>>,
    /// Player spawn in scene coordinates (Y up) and scene yaw.
    pub player: (Vec3, f32),
    /// The map's own effects (its first BAR entry of type 18, FUN_1401613c0).
    pub pax: Option<Arc<data::object_effect::Pax>>,
    /// The map's occluders (its first BAR entry of type 19, `WA_t`), which
    /// hold its effects still while they are hidden (FUN_140170270).
    pub occluders: Option<Arc<::effect::occlusion::Occluders>>,
    /// The area's save points (spawns of the `SAVE_POINT` object, objentry
    /// type 7): scene position (Y up) and the REACTION entry of its model's
    /// collision table (command 0x37 "Save").
    pub save_points: Vec<(Vec3, data::object_collision::Entry)>,
    /// Each save point's object argument 1 (`obj+0x9f8`): the entrance a save
    /// written there records (FUN_1403a8b10 case 0x37).
    pub save_entrances: Vec<u8>,
    /// Each save point is a WORLD_POINT (0x239), whose menu has the World Map
    /// row, or a SAVE_POINT (0x23a) (FUN_1403a8b10, FUN_1402eb490).
    pub world_points: Vec<bool>,
    pub gates: Vec<Gate>,
    /// Type-8 objects whose reaction runs a talk script (`TalkPoint`).
    pub talk_points: Vec<TalkPoint>,
    /// Objects whose reaction opens a shop (`signal` is its id).
    pub shops: Vec<Gate>,
    /// The SHOP_POINTs among them: objentry id, scene position and yaw.
    pub shop_points: Vec<(u16, Vec3, f32)>,
    pub members: Members,
    /// The save point object's effects (`obj/SAVE_POINT.a.us`) when the
    /// area has save points.
    pub save_point_pax: Option<Arc<data::object_effect::Pax>>,
    /// The same of the WORLD_POINT object.
    pub world_point_pax: Option<Arc<data::object_effect::Pax>>,
}

/// A room's objects for an event (`AreaSource::scene_objects`).
pub struct SceneObjects {
    /// The programs the scripts ran under.
    pub programs: [i16; 3],
    pub chests: Vec<crate::chests::Chest>,
    /// Each save point's scene position and its object's effects.
    pub save_points: Vec<(Vec3, Arc<data::object_effect::Pax>)>,
}

/// What the field and battle music slots must do on entering an area
/// (FUN_140155840): `None` keeps the slot, `Some(None)` silences it,
/// `Some(Some(bytes))` starts the new track.
#[derive(Default)]
pub struct MusicChange {
    pub slots: [Option<Option<Vec<u8>>>; 2],
    /// The area's field and battle track numbers.
    pub pair: [u16; 2],
}

/// A zone-spawned townsperson (spawn type 2).
pub struct Deferred {
    pub spawn: Spawn,
    /// The spawn set it waits for (`func_area_activate_unit`) instead of a
    /// zone: a townsperson of a deferred set.
    pub unit: Option<u32>,
    pub kind: usize,
    /// The NPC slot once spawned.
    pub npc: Option<usize>,
    /// Ticks since Sora left every zone of its point.
    pub away: u32,
}

impl AreaSource {
    /// FUN_1403a1a60: 03system `trsr`'s event-gift row (kind 1) with id `id`.
    pub fn event_gift(&self, id: u32) -> Option<data::journal_table::Treasure> {
        self.treasures
            .iter()
            .find(|t| t.kind == 1 && u32::from(t.id) == id)
            .copied()
    }

    /// 03system `trsr`'s row `id`, a chest's or an event gift's.
    pub fn treasure(&self, id: u16) -> Option<data::journal_table::Treasure> {
        self.treasures.iter().find(|t| t.id == id).copied()
    }

    /// The story state the area programs come from.
    pub fn progress(&self) -> &Progress {
        &self.progress
    }

    pub fn progress_mut(&mut self) -> &mut Progress {
        &mut self.progress
    }

    /// The 00objentry record of an object id.
    pub fn object(&self, id: u32) -> Option<&objentry::ObjectEntry> {
        self.object_index.get(&id).map(|&i| &self.objects[i])
    }

    /// The installed areas of a world, in area order.
    pub fn rooms(&self, world: u8) -> &[u8] {
        self.rooms.get(world as usize).map_or(&[], Vec::as_slice)
    }

    /// The text language directory the area's files are read from.
    pub fn language(&self) -> &'static str {
        self.language
    }
}

impl LoadedArea {
    pub fn take_collision(&mut self) -> collision::World {
        self.collision.take().expect("area collision taken once")
    }
}

/// A townsperson from a spawn entity: its route, behaviour zones and
/// action records come from its spawn point (FUN_1404168c0).
pub fn build_npc(
    state: &Area,
    kind: usize,
    spawn: &Spawn,
    entity_index: usize,
    program: crate::npcs::Program,
    random: &mut Lcg,
) -> FieldNpc {
    let object = &state.objects[spawn.point];
    let mut npc = FieldNpc::spawn(
        kind,
        &spawn.entity,
        entity_index,
        object.point.walk_paths.first(),
        program,
        random,
    );
    let zones = object
        .zones
        .iter()
        .filter(|z| {
            let raw = &object.point.activators[z.activator].raw;
            u16::from_le_bytes([raw[0x2c], raw[0x2d]]) == 0
        })
        .map(|z| crate::npcs::NpcZone {
            id: z.option,
            zone: z.clone(),
        })
        .collect();
    let actions = object
        .point
        .return_params
        .iter()
        .map(crate::npcs::Action::read)
        .collect();
    npc.set_behaviour(zones, actions);
    npc
}

struct Flags<'a>(&'a Progress);
impl script::Game for Flags<'_> {
    fn flag_set(&self, flag: u32) -> bool {
        self.0.test(flag)
    }
}

/// The map BAR's first type-6 COCT as the body collision world
/// (FUN_1401613c0 +0x68 → FUN_1401722f0 with the area's group mask).
/// The map's effect container: the first type-18 entry of the map BAR, with
/// the remaster pages of its textures among the map's replacements.
pub(crate) fn map_pax(
    map: &[u8],
    replacements: &[data::replacement_payload::ReplacementSample],
) -> Option<data::object_effect::Pax> {
    let table = data::bar::read_bar(map).ok()?;
    let e = table
        .entries
        .iter()
        .find(|e| e.entry_type == 18 && e.size > 0)?;
    let bytes = map.get(e.offset as usize..e.offset as usize + e.size as usize)?;
    let mut pax = data::object_effect::read_pax(bytes).ok()?;
    let at = e.offset as usize;
    pax.attach_hd(
        at,
        &data::object_effect::hd_pages_within(replacements, at, bytes.len()),
    );
    Some(pax)
}

/// The map BAR's first type-19 entry (`WA_t`, a COCT of occluder quads;
/// FUN_1401722f0 builds it beside the ground COCT). Most areas have none.
fn map_occluders(map: &[u8]) -> Option<::effect::occlusion::Occluders> {
    let table = bar::read_bar(map).ok()?;
    let e = table
        .entries
        .iter()
        .find(|e| e.entry_type == 19 && e.size > 0)?;
    let bytes = map.get(e.offset as usize..e.offset as usize + e.size as usize)?;
    let coct = room_collision::read(bytes).ok()?;
    Some(::effect::occlusion::Occluders::from_coct(&coct))
}

pub(crate) fn map_collision(map: &[u8], mask: u64) -> Result<collision::World> {
    let table = bar::read_bar(map)?;
    let e = table
        .entries
        .iter()
        .find(|e| e.entry_type == 6 && e.size > 0)
        .ok_or("map has no collision")?;
    let coct = room_collision::read(&map[e.offset as usize..e.offset as usize + e.size as usize])?;
    Ok(collision::World::new(&coct, mask)?)
}

/// The controller's view of the map collision: one body-versus-map move
/// per tick through the exe's solver (FUN_14016fec0 as FUN_1403b9090 calls
/// it). The scene is Y up; the exe is Y down: (x, y, z) ↔ (x, −y, −z).
/// The floor state of a body that has met no floor yet (engine-side
/// normal (0, −1, 0), no material).
pub const FLOOR_NONE: ([f32; 3], u8) = ([0., -1., 0.], 0);

/// A lock of the map world's interior state (it changes through `&self`,
/// as the player's `World` calls it). A panic while one was held leaves the
/// state as it was, so the frames after go on instead of panicking again.
fn held<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A vector the map world changes through `&self` without a lock: each
/// component is an atomic holding its bits (one thread moves through the
/// world at a time, so the three never mix two writes).
struct AtomicVec3([std::sync::atomic::AtomicU32; 3]);

impl AtomicVec3 {
    fn new(v: [f32; 3]) -> Self {
        Self(v.map(|c| std::sync::atomic::AtomicU32::new(c.to_bits())))
    }
    fn get(&self) -> [f32; 3] {
        std::array::from_fn(|i| {
            f32::from_bits(self.0[i].load(std::sync::atomic::Ordering::Relaxed))
        })
    }
    fn set(&self, v: [f32; 3]) {
        for (cell, c) in self.0.iter().zip(v) {
            cell.store(c.to_bits(), std::sync::atomic::Ordering::Relaxed);
        }
    }
    fn replace(&self, v: [f32; 3]) -> [f32; 3] {
        let old = self.get();
        self.set(v);
        old
    }
}

/// What Sora rides (owner and mesh), changed through `&self` without a lock.
#[derive(Default)]
struct AtomicRiding {
    some: std::sync::atomic::AtomicBool,
    owner: std::sync::atomic::AtomicU64,
    mesh: std::sync::atomic::AtomicUsize,
}

impl AtomicRiding {
    fn get(&self) -> Option<(u64, usize)> {
        use std::sync::atomic::Ordering::Relaxed;
        self.some
            .load(Relaxed)
            .then(|| (self.owner.load(Relaxed), self.mesh.load(Relaxed)))
    }
    fn set(&self, riding: Option<(u64, usize)>) {
        use std::sync::atomic::Ordering::Relaxed;
        let (owner, mesh) = riding.unwrap_or_default();
        self.owner.store(owner, Relaxed);
        self.mesh.store(mesh, Relaxed);
        self.some.store(riding.is_some(), Relaxed);
    }
}

pub struct MapWorld {
    world: collision::World,
    /// Floor normal from the previous tick (obj+0x768 is −normal), (0, −1,
    /// 0) engine-side without a floor.
    floor_normal: AtomicVec3,
    /// Material of the floor polygon last hit (poly byte 0, 0 without one):
    /// the footstep sound's material (obj+0x780).
    floor_ground: std::sync::atomic::AtomicU8,
    /// The objects' own collision meshes (obj+0x9c0, FUN_14040a2b0), each
    /// object's in one record.
    colliders: std::sync::Mutex<Vec<ObjectColliders>>,
    /// The player solver's last move as it concerns riding (boxed: the
    /// map world is one variant of the room's world).
    pub ride_log: Box<RideLog>,
    /// Sora's last solve's floor height (CB+0x68, obj+0x738; engine Y), or
    /// None when its floor ray missed (CB+0x74 bit 1); f32 bits, `u32::MAX`
    /// for None.
    last_floor: std::sync::atomic::AtomicU32,
    /// The belt conveyors' vector (`bg_set_belt_conveyor`, FUN_140431930's
    /// DAT_142ae5d68), in each conveyor floor's own frame.
    pub belt: [f32; 3],
    /// The map's UV scrolls' speed (`bg_set_uvscroll_speed`: each of the
    /// bg model's kn::UVScrollWork +0x24, 1 when it loads).
    pub uv_speed: f32,
}

/// One object's collision meshes, placed every tick by its bones
/// (FUN_14040a380).
pub struct ObjectColliders {
    /// The host's key for the object (a battle actor's id).
    pub owner: u64,
    /// Its collider id (`DAT_142ae9de0` at creation): its own body never
    /// meets them (CB+0x80).
    pub id: u32,
    /// Objentry +0x12 bit 6: they push bodies; without it they can only be
    /// stood on (FUN_140163b80 sets +0x10 bit 0).
    pub solid: bool,
    pub meshes: Vec<ObjectMesh>,
    /// FUN_1403bab20's side of the owner, as of its last update: its range
    /// 0x26 (`+0x18c` bit 28) or its type-13 class bit (`+0x6c8` bit 15)
    /// lets an object riding these meshes step off their edges.
    pub lets_riders_off: bool,
}

/// The player solver's last move as riding sees it.
#[derive(Default)]
pub struct RideLog {
    /// What Sora stood on after his last move (obj+0x9d8, FUN_140409e70):
    /// the owner and mesh.
    riding: AtomicRiding,
    /// Its floor came from an object's mesh (CB+0x78), airborne or not.
    pub floor_on_object: std::sync::atomic::AtomicBool,
    /// [Log] The last move made while riding.
    pub solve: std::sync::Mutex<Option<RideSolve>>,
    /// The last move's edge probe found no floor, so only the ride was kept.
    pub edge_refused: std::sync::atomic::AtomicBool,
}

/// [Log] A player-solver move made while riding (FUN_1403b9090 with obj+0x9d8 set).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct RideSolve {
    /// The feet the move started from, scene side.
    pub start: [f32; 3],
    /// Where the solve left them, scene side.
    pub end: [f32; 3],
    /// The move after the floor projection (engine frame), before the
    /// edge refusal.
    pub moved: [f32; 3],
    /// The owner lets riders off its edges.
    pub lets_off: bool,
    /// The edge probe found no floor: only the ride was kept.
    pub refused: bool,
    /// The solve found no floor (CB+0x74 bit 0).
    pub no_floor: bool,
}

/// One body's solve through [`MapWorld::body_move_riding`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyMoved {
    /// The feet, scene side.
    pub position: [f32; 3],
    /// CB+0x74 bit 0.
    pub no_floor: bool,
    /// The floor normal, engine frame.
    pub normal: [f32; 3],
    /// The object mesh (owner, index) the floor came from (CB+0x78).
    pub floor_mesh: Option<(u64, usize)>,
}

pub struct ObjectMesh {
    /// The bone code its matrix follows (FUN_1403b50f0).
    pub bone: i32,
    pub world: collision::World,
    /// +0x10 bit 1: switched off by a script (`obj_disable_occ`).
    pub off: bool,
    /// The matrix before the last placement: a rider moves by the change.
    pub previous: Option<[f32; 16]>,
}

/// The next collider id (`DAT_142ae9de0`).
static NEXT_COLLIDER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);

impl MapWorld {
    /// The map's collision (engine coordinates).
    pub fn collision(&self) -> &collision::World {
        &self.world
    }

    /// The visible collision polygons as scene-coordinate triangles.
    pub fn triangles(&self) -> Vec<[Vec3; 3]> {
        let scene = |v: [f32; 3]| Vec3::from_array(engine(v));
        self.world
            .polygons()
            .into_iter()
            .filter(|p| p.visible)
            .flat_map(|p| {
                let c: Vec<Vec3> = p.corners.iter().map(|&v| scene(v)).collect();
                (1..c.len().saturating_sub(1))
                    .map(|i| [c[0], c[i], c[i + 1]])
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    pub fn new(world: collision::World) -> Self {
        Self {
            world,
            floor_normal: AtomicVec3::new(FLOOR_NONE.0),
            floor_ground: std::sync::atomic::AtomicU8::new(FLOOR_NONE.1),
            colliders: std::sync::Mutex::new(Vec::new()),
            ride_log: Box::default(),
            last_floor: std::sync::atomic::AtomicU32::new(u32::MAX),
            belt: [0.; 3],
            uv_speed: 1.,
        }
    }

    /// FUN_1403b81d0: one tick's move of a body standing at `at` (scene) on a
    /// belt conveyor's floor (scene), None off one or while the belt is
    /// still. [I] The floor is the map's polygon just under the feet; the
    /// game keeps the one its last solve stood on (obj+0x77c).
    pub fn belt_push(&self, at: [f32; 3]) -> Option<[f32; 3]> {
        if self.belt == [0.; 3] {
            return None;
        }
        let [x, y, z] = at;
        let (_, poly) =
            self.world
                .ray([x, -(y + 10.), -z], [x, -(y - 20.), -z], SORA_BODY.class)?;
        let rows = self.world.conveyor_frame(poly)?;
        // FUN_14013f900 with the rows, times the frame time (1).
        let v = self.belt;
        Some(engine(std::array::from_fn(|i| {
            v[0] * rows[0][i] + v[1] * rows[1][i] + v[2] * rows[2][i]
        })))
    }

    /// FUN_14040a2b0: an object's meshes join the solve (replacing any it
    /// had); returns their collider id.
    pub fn add_colliders(
        &self,
        owner: u64,
        solid: bool,
        meshes: Vec<(i32, collision::World)>,
    ) -> u32 {
        let id = NEXT_COLLIDER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let mut list = held(&self.colliders);
        list.retain(|c| c.owner != owner);
        list.push(ObjectColliders {
            owner,
            id,
            solid,
            meshes: meshes
                .into_iter()
                .map(|(bone, world)| ObjectMesh {
                    bone,
                    world,
                    off: false,
                    previous: None,
                })
                .collect(),
            lets_riders_off: false,
        });
        id
    }

    /// The owner's FUN_1403bab20 flags for its riders, kept with its meshes.
    pub fn set_lets_riders_off(&self, owner: u64, lets_off: bool) {
        let mut list = held(&self.colliders);
        for c in list.iter_mut().filter(|c| c.owner == owner) {
            c.lets_riders_off = lets_off;
        }
    }

    /// FUN_1403bab20's side of the ridden `owner`: it lets riders step off
    /// its meshes' edges. An owner with no meshes left lets them off.
    pub fn lets_riders_off(&self, owner: u64) -> bool {
        held(&self.colliders)
            .iter()
            .find(|c| c.owner == owner)
            .is_none_or(|c| c.lets_riders_off)
    }

    /// FUN_140409de0: the meshes of objects `keep` refuses leave the solve.
    pub fn retain_colliders(&self, keep: impl Fn(u64) -> bool) {
        held(&self.colliders).retain(|c| keep(c.owner));
    }

    /// FUN_14040a380: each mesh of `owner` takes the engine matrix its bone
    /// code gives (`place`, None leaves it where it was).
    pub fn place_colliders(&self, owner: u64, place: impl Fn(i32) -> Option<[f32; 16]>) {
        let mut list = held(&self.colliders);
        for c in list.iter_mut().filter(|c| c.owner == owner) {
            for m in &mut c.meshes {
                if let Some(matrix) = place(m.bone) {
                    m.previous = Some(m.world.matrix());
                    m.world.set_matrix(matrix);
                }
            }
        }
    }

    /// `obj_disable_occ` / `obj_enable_occ` (all of an object's meshes,
    /// FUN_140409fc0 / FUN_14040a060) and their `_bone` forms (FUN_140409f60
    /// / FUN_14040a000).
    pub fn switch_colliders(&self, owner: u64, bone: Option<i32>, on: bool) {
        let mut list = held(&self.colliders);
        for c in list.iter_mut().filter(|c| c.owner == owner) {
            for m in c
                .meshes
                .iter_mut()
                .filter(|m| bone.is_none_or(|b| b == m.bone))
            {
                m.off = !on;
            }
        }
    }

    /// Which of `owner`'s meshes are on (a bit each, the first 32) and
    /// whether it lets its riders off; None without meshes. Another player's
    /// game sets its own copy by it (`set_collider_state`). [rewrite design]
    pub fn collider_state(&self, owner: u64) -> Option<(u32, bool)> {
        let list = held(&self.colliders);
        let c = list.iter().find(|c| c.owner == owner)?;
        let on = c
            .meshes
            .iter()
            .take(32)
            .enumerate()
            .fold(0, |bits, (n, m)| bits | u32::from(!m.off) << n);
        Some((on, c.lets_riders_off))
    }

    pub fn set_collider_state(&self, owner: u64, (on, lets_off): (u32, bool)) {
        let mut list = held(&self.colliders);
        for c in list.iter_mut().filter(|c| c.owner == owner) {
            c.lets_riders_off = lets_off;
            for (n, m) in c.meshes.iter_mut().take(32).enumerate() {
                m.off = on >> n & 1 == 0;
            }
        }
    }

    /// `obj_clear_occ` (FUN_14042c500): the object no longer has meshes.
    pub fn clear_colliders(&self, owner: u64) {
        self.retain_colliders(|o| o != owner);
    }

    /// For each of `owner`'s meshes, the share of its polygons that face up
    /// (a walkable floor) as it stands now.
    pub fn collider_floors(&self, owner: u64) -> Vec<f32> {
        let list = held(&self.colliders);
        list.iter()
            .filter(|c| c.owner == owner)
            .flat_map(|c| &c.meshes)
            .map(|m| {
                let n = m.world.polygons().len().max(1);
                let up = (0..n as u16)
                    .filter_map(|i| m.world.polygon_normal(i))
                    .filter(|v| v[1] < -0.5)
                    .count();
                up as f32 / n as f32
            })
            .collect()
    }

    /// Each of `owner`'s meshes' attack polygons (attribute bit 7, the ones
    /// FUN_140171090's class 4 tests).
    pub fn collider_attack_polygons(&self, owner: u64) -> Vec<usize> {
        let list = held(&self.colliders);
        list.iter()
            .filter(|c| c.owner == owner)
            .flat_map(|c| &c.meshes)
            .map(|m| {
                m.world
                    .polygons()
                    .iter()
                    .filter(|p| p.attr & 0x80 != 0)
                    .count()
            })
            .collect()
    }

    /// [Tour aid] The centre of `owner`'s largest floor polygon (one that
    /// faces up) as its meshes stand now, scene side: where a tour drops a
    /// body to ride it.
    pub fn collider_floor_point(&self, owner: u64) -> Option<[f32; 3]> {
        let list = held(&self.colliders);
        let c = list.iter().find(|c| c.owner == owner)?;
        let mut best: Option<(f32, [f32; 3])> = None;
        for m in c.meshes.iter().filter(|m| !m.off) {
            let t = m.world.matrix();
            let world = |v: [f32; 3]| {
                [0, 1, 2].map(|i| v[0] * t[i] + v[1] * t[4 + i] + v[2] * t[8 + i] + t[12 + i])
            };
            for (i, p) in m.world.polygons().iter().enumerate() {
                if !m
                    .world
                    .polygon_normal(i as u16)
                    .is_some_and(|n| n[1] < -0.5)
                {
                    continue;
                }
                let c: Vec<[f32; 3]> = p.corners.iter().map(|&v| world(v)).collect();
                // Twice the polygon's area seen from above.
                let area = (1..c.len().saturating_sub(1))
                    .map(|k| {
                        let (a, b) = (
                            [c[k][0] - c[0][0], c[k][2] - c[0][2]],
                            [c[k + 1][0] - c[0][0], c[k + 1][2] - c[0][2]],
                        );
                        (a[0] * b[1] - a[1] * b[0]).abs()
                    })
                    .sum::<f32>();
                let n = c.len() as f32;
                let centre = [0, 1, 2].map(|k| c.iter().map(|v| v[k]).sum::<f32>() / n);
                if best.is_none_or(|(a, _)| area > a) {
                    best = Some((area, engine(centre)));
                }
            }
        }
        best.map(|(_, p)| p)
    }

    /// What Sora rides, kept across another body's moves through this map
    /// (the party members move through the same solver).
    pub fn riding(&self) -> Option<(u64, usize)> {
        self.ride_log.riding.get()
    }
    pub fn set_riding(&self, riding: Option<(u64, usize)>) {
        self.ride_log.riding.set(riding);
    }

    /// An object's collider id, if it has meshes.
    pub fn collider_id(&self, owner: u64) -> Option<u32> {
        held(&self.colliders)
            .iter()
            .find(|c| c.owner == owner)
            .map(|c| c.id)
    }

    /// FUN_14040a0a0 for Sora: when his last move left him on an object's
    /// mesh, where that mesh's last placement carries a point at `at`
    /// (scene) and by how much it turns his heading (scene yaw).
    pub fn ride(&self, at: Vec3) -> Option<(Vec3, f32)> {
        let riding = self.ride_log.riding.get()?;
        self.ride_on(riding, at.to_array())
            .map(|(d, turn, _)| (Vec3::from_array(d), turn))
    }

    /// FUN_1403b89a0 -> FUN_14040a0a0 for a body that moves through
    /// [`player::World::collide`] (a party member, with the solver's ride
    /// set to its own first): what it stood on after its last move carries
    /// its feet at `at` (scene) through one solve with CB+0x84's snap, and
    /// what it stands on after that becomes the solver's ride. Returns the
    /// feet and the turn (scene yaw); None when it stood on no placed mesh
    /// (the ride is then dropped).
    pub fn ride_body(&self, at: [f32; 3]) -> Option<([f32; 3], f32)> {
        let riding = self.riding()?;
        let Some((carry, turn, _)) = self.ride_on(riding, at) else {
            self.set_riding(None);
            return None;
        };
        let normal = self.floor_normal.get();
        let m = self.body_move_riding(
            &SORA_BODY,
            at,
            [0.; 3],
            false,
            normal,
            None,
            (carry, enemy::env::RIDE_SNAP),
        );
        self.set_riding(m.floor_mesh);
        Some((m.position, turn))
    }

    /// FUN_14040a0a0 for any body standing on `riding` (owner, mesh) at
    /// `at` (scene): the carry (scene), the turn (scene yaw) and whether the
    /// owner lets riders off the edges (FUN_1403bab20).
    pub fn ride_on(&self, riding: (u64, usize), at: [f32; 3]) -> Option<([f32; 3], f32, bool)> {
        let (owner, mesh) = riding;
        let list = held(&self.colliders);
        let c = list.iter().find(|c| c.owner == owner)?;
        let m = c.meshes.get(mesh)?;
        let previous = m.previous?;
        let p = engine(at);
        let carried = m.world.carried(&previous, p);
        let d = engine([carried[0] - p[0], carried[1] - p[1], carried[2] - p[2]]);
        // Engine yaw Y = pi - scene yaw: an engine turn is the opposite one.
        Some((d, -m.world.carried_turn(&previous), c.lets_riders_off))
    }

    /// Puts another body's previous floor normal and material in place of
    /// the kept ones and returns those (a second Sora moves against the same
    /// map between two swaps).
    pub fn swap_floor_state(&self, state: ([f32; 3], u8)) -> ([f32; 3], u8) {
        let normal = self.floor_normal.replace(state.0);
        let ground = self
            .floor_ground
            .swap(state.1, std::sync::atomic::Ordering::Relaxed);
        (normal, ground)
    }

    /// An attack volume's segment against the objects' meshes and the map
    /// (FUN_140171090, class 4; [`MapWorld::attack_line`]) in scene
    /// coordinates: the hit point is scene, the polygon normal stays in the
    /// engine's space (it only turns an effect).
    pub fn attack_hit(&self, from: [f32; 3], to: [f32; 3]) -> Option<collision::AttackHit> {
        self.attack_line(from, to, 4).map(|(hit, _)| hit)
    }

    /// FUN_1401712b0 on the map in scene coordinates: where the segment
    /// first meets a polygon a foot is placed on (attribute bit 9).
    /// How many of the map's polygons a foot is placed on (attribute bit 9),
    /// and how many it has (test log).
    pub fn foot_polygons(&self) -> (usize, usize) {
        let all = self.world.polygons();
        (
            all.iter().filter(|p| p.attr >> 9 & 1 != 0).count(),
            all.len(),
        )
    }

    pub fn foot_hit(&self, from: [f32; 3], to: [f32; 3]) -> Option<[f32; 3]> {
        let flip = |p: [f32; 3]| [p[0], -p[1], -p[2]];
        self.world.foot_ray(flip(from), flip(to)).map(flip)
    }

    /// FUN_1403b9090's solve for another object's body, in scene
    /// coordinates; the floor normal stays in the engine's frame and is
    /// the caller's to keep (obj+0x758). Returns the feet, CB+0x74 bit 0
    /// and the new normal.
    /// `own` is the body's own collider id (CB+0x80): its meshes are left
    /// out of its solve.
    pub fn body_move(
        &self,
        body: &Body,
        start: [f32; 3],
        displacement: [f32; 3],
        airborne: bool,
        normal: [f32; 3],
        own: Option<u32>,
    ) -> ([f32; 3], bool, [f32; 3]) {
        let m = self.body_move_riding(
            body,
            start,
            displacement,
            airborne,
            normal,
            own,
            ([0.; 3], 0.),
        );
        (m.position, m.no_floor, m.normal)
    }

    /// [`MapWorld::body_move`] for a body that may ride: `carry` (scene
    /// displacement, CB+0x84 snap) joins the move after a grounded move is
    /// turned into the floor plane (FUN_1403b9090), and the result names the
    /// object mesh the floor came from.
    #[allow(clippy::too_many_arguments)]
    pub fn body_move_riding(
        &self,
        body: &Body,
        start: [f32; 3],
        displacement: [f32; 3],
        airborne: bool,
        normal: [f32; 3],
        own: Option<u32>,
        carry: ([f32; 3], f32),
    ) -> BodyMoved {
        let mut d = engine(displacement);
        if !airborne {
            d = collision::project_on_floor(d, [-normal[0], -normal[1], -normal[2]]);
        }
        let c = engine(carry.0);
        let d = [d[0] + c[0], d[1] + c[1], d[2] + c[2]];
        self.with_colliders(|colliders, owners| {
            let s = collision::solve_with(
                &self.world,
                colliders,
                own,
                body,
                &Query {
                    start: engine(start),
                    displacement: d,
                    airborne,
                    extra_snap: carry.1,
                },
            );
            let floor = collision::floor_info_with(&self.world, colliders, &s);
            let floor_mesh = s
                .collider
                .filter(|_| s.floor_from_collider && !s.no_floor)
                .and_then(|i| owners.get(i).copied());
            BodyMoved {
                position: engine(s.position),
                no_floor: s.no_floor,
                normal: floor.normal,
                floor_mesh,
            }
        })
    }

    /// The objects' meshes that are switched on (the list at
    /// DAT_140abccc0), with each one's owner and mesh index.
    fn with_colliders<R>(
        &self,
        f: impl FnOnce(&[collision::Collider<'_>], &[(u64, usize)]) -> R,
    ) -> R {
        let list = held(&self.colliders);
        let mut owners = Vec::new();
        let colliders: Vec<collision::Collider<'_>> = list
            .iter()
            .flat_map(|c| {
                c.meshes
                    .iter()
                    .enumerate()
                    .filter(|(_, m)| !m.off)
                    .map(move |(i, m)| (c, i, m))
            })
            .map(|(c, i, m)| {
                owners.push((c.owner, i));
                collision::Collider {
                    id: c.id,
                    world: &m.world,
                    solid: c.solid,
                }
            })
            .collect();
        f(&colliders, &owners)
    }

    /// A script's map-line query (FUN_14040c2b0 -> FUN_140171350) in scene
    /// coordinates: the first crossing of the segment by a polygon of
    /// collision `class`.
    pub fn line(&self, from: [f32; 3], to: [f32; 3], class: u32) -> Option<([f32; 3], u16)> {
        self.world
            .segment(engine(from), engine(to), class)
            .map(|(p, poly)| (engine(p), poly))
    }

    /// A map polygon's unit normal in scene coordinates (FUN_140170ac0).
    pub fn polygon_normal(&self, poly: u16) -> Option<[f32; 3]> {
        self.world.polygon_normal(poly).map(engine)
    }

    /// A map polygon's surface nibble (FUN_140170910).
    pub fn polygon_surface(&self, poly: u16) -> Option<u32> {
        self.world.polygon_surface(poly)
    }

    /// The floor material under Sora as of the last move.
    pub fn floor_ground(&self) -> u8 {
        self.floor_ground.load(std::sync::atomic::Ordering::Relaxed)
    }
}

fn engine(v: [f32; 3]) -> [f32; 3] {
    [v[0], -v[1], -v[2]]
}

impl MapWorld {
    /// The floor straight down from `top` at (x, z) (scene): the map's
    /// floor ray (FUN_140173b30) and the same ray on every object mesh that
    /// is switched on, the highest winning as FUN_14016fec0's mesh probe
    /// (FUN_140163750) does. For the party members' "on the floor" test.
    /// [I] The meshes' rays start 1 higher: a body carried onto a moving
    /// mesh can sit a hair under its surface, which a ray from the feet
    /// would miss (the exe's own floor probe starts the body's offset above
    /// the feet).
    pub fn floor_with_meshes(&self, x: f32, z: f32, top: f32) -> Option<f32> {
        let p0 = [x, -top, -z];
        let p1 = [x, -top + 100_000., -z];
        let map = self.world.ray(p0, p1, SORA_BODY.class).map(|(p, _)| -p[1]);
        let m0 = [x, -top - 1., -z];
        let mesh = self.with_colliders(|colliders, _| {
            colliders
                .iter()
                .filter(|c| !c.world.degenerate())
                .filter_map(|c| c.world.ray(m0, p1, SORA_BODY.class))
                .map(|(p, _)| -p[1])
                .reduce(f32::max)
        });
        match (map, mesh) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        }
    }

    /// FUN_1403b89a0's solve for a party member that has no move and no
    /// ride this tick: one grounded solve of nothing from the feet at `at`
    /// (scene), so that an object's mesh under them is named ridden
    /// (FUN_140409f30 then FUN_140409e70), as the executable's solve every
    /// tick does. Returns the feet.
    pub fn stand_body(&self, at: [f32; 3]) -> [f32; 3] {
        let normal = self.floor_normal.get();
        let m = self.body_move_riding(&SORA_BODY, at, [0.; 3], false, normal, None, ([0.; 3], 0.));
        self.set_riding(m.floor_mesh);
        m.position
    }
}

impl MapWorld {
    /// FUN_1403b9ac0: Sora's body is moved out of the walls around `at`
    /// (scene) before a limit's camera starts. A copy of his collision
    /// record, with no move, has its radius grown by 100 (DAT_140623be4) up
    /// to `reach`; each step's solve (FUN_14016fec0, with the objects'
    /// meshes) starts from the last one's result. The record's mode
    /// (CB+0x70 bits 1-2) is 2, airborne when `airborne`. A grounded sweep
    /// stops at the first step that finds no floor; when that is the first
    /// step, nothing moves (None). Returns the last result (scene).
    pub fn sweep_out(&self, at: [f32; 3], reach: f32, airborne: bool) -> Option<[f32; 3]> {
        const STEP: f32 = 100.;
        let mut body = SORA_BODY;
        body.mode = 2;
        let mut start = engine(at);
        let mut moved = None;
        let mut r = 0f32;
        while r < reach {
            r = (r + STEP).min(reach);
            body.radius = r;
            let s = self.with_colliders(|colliders, _| {
                collision::solve_with(
                    &self.world,
                    colliders,
                    None,
                    &body,
                    &Query {
                        start,
                        displacement: [0.; 3],
                        airborne,
                        extra_snap: 0.,
                    },
                )
            });
            if !airborne && s.no_floor {
                break;
            }
            start = s.position;
            moved = Some(engine(start));
        }
        moved
    }

    /// The first point where the map crosses the segment (scene
    /// coordinates in and out), Sora's collision class.
    pub fn line_hit(&self, from: [f32; 3], to: [f32; 3]) -> Option<[f32; 3]> {
        self.world
            .ray(engine(from), engine(to), SORA_BODY.class)
            .map(|(p, _)| engine(p))
    }

    /// Switches a background group's collision meshes (FUN_140162a00 /
    /// FUN_1401629b0 → FUN_1401715a0 / FUN_140174440).
    pub fn set_group(&mut self, group: u8, on: bool) {
        self.world.set_group(group, on);
    }
}

/// The ledge hang's view of the walk collision (`DAT_140abd448`, the static
/// map; engine space).
impl player::ledge_hang::Ledges for MapWorld {
    fn ledge(
        &self,
        point: [f32; 3],
        bx: [f32; 6],
        facing: [f32; 3],
    ) -> Option<player::ledge_hang::Ledge> {
        self.world
            .ledge(point, bx, facing)
            .map(|l| player::ledge_hang::Ledge {
                point: l.point,
                from: l.from,
                to: l.to,
                polygon: l.polygon,
            })
    }

    fn floor_below(&self) -> Option<f32> {
        let bits = self.last_floor.load(std::sync::atomic::Ordering::Relaxed);
        (bits != u32::MAX).then(|| f32::from_bits(bits))
    }

    /// FUN_1403ba3b0: a still airborne solve (CB+0x70 bit 0) with the feet
    /// at `feet`, the objects' meshes included.
    fn fits(&self, feet: [f32; 3]) -> bool {
        let s = self.with_colliders(|colliders, _| {
            collision::solve_with(
                &self.world,
                colliders,
                None,
                &SORA_BODY,
                &Query {
                    start: feet,
                    displacement: [0.; 3],
                    airborne: true,
                    extra_snap: 0.,
                },
            )
        });
        let d = [0, 1, 2].map(|i| s.position[i] - feet[i]);
        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() < player::ledge_hang::FIT_TOLERANCE
    }

    /// obj+0x6f0: Sora's map body radius.
    fn body_radius(&self) -> f32 {
        SORA_BODY.radius
    }

    fn polygon_live(&self, polygon: u16) -> bool {
        self.world.polygon_live(polygon)
    }
}

impl player::World for MapWorld {
    fn ledges(&self) -> Option<&dyn player::ledge_hang::Ledges> {
        Some(self)
    }

    fn floor(&self, x: f32, z: f32, top: f32) -> Option<f32> {
        // The exe's floor ray (FUN_140173b30) straight down from `top`.
        let p0 = [x, -top, -z];
        let p1 = [x, -top + 100_000., -z];
        self.world.ray(p0, p1, SORA_BODY.class).map(|(p, _)| -p[1])
    }

    fn resolve_walls(&self, position: [f32; 2], radius: f32, low: f32, high: f32) -> [f32; 2] {
        // Sora moves through `collide` alone; this serves the callers with
        // no solver of their own (spell and attack centres, summon spots,
        // bodiless objects) against Sora's collision class [I].
        let [x, z] = self.world.push_walls(
            [position[0], -position[1]],
            radius,
            -high,
            -low,
            SORA_BODY.class,
        );
        [x, -z]
    }

    fn collide(
        &self,
        start: player::Vec3,
        displacement: player::Vec3,
        airborne: bool,
        body: &player::Body,
    ) -> player::Collided {
        self.collide_riding(start, displacement, [0.; 3], airborne, false, body)
    }

    fn last_edge_refused(&self) -> bool {
        self.ride_log
            .edge_refused
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    fn last_floor_on_object(&self) -> bool {
        self.ride_log
            .floor_on_object
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    fn collide_riding(
        &self,
        start: player::Vec3,
        displacement: player::Vec3,
        carry: player::Vec3,
        airborne: bool,
        refuse_edges: bool,
        _body: &player::Body,
    ) -> player::Collided {
        let mut d = engine(displacement);
        if !airborne {
            // FUN_1403b9090: the move (with the push) is turned into the
            // floor plane, keeping its length (n = obj+0x768 = −floor
            // normal).
            let n = self.floor_normal.get();
            d = collision::project_on_floor(d, [-n[0], -n[1], -n[2]]);
        }
        // FUN_1403b9090 sets CB+0x84 to DAT_14074b064 while obj+0x9d8 holds
        // a ridden object, else 0.
        let ridden = self.ride_log.riding.get();
        let snap = if ridden.is_some() {
            enemy::env::RIDE_SNAP
        } else {
            0.
        };
        let c = engine(carry);
        // FUN_1403bab20's rider branch: riding an object that does not let
        // riders off, a grounded move is probed lengthened by 0.2 x the body
        // radius (DAT_14074b060), plus the ride (FUN_1403ba750); with no
        // floor there only the ride is kept. Its other terms are the body's
        // own (`refuse_edges`: range 0x1d, a battle object's knock-slide;
        // objentry type 0xf, which spares the leader).
        let lets_off = ridden.is_none_or(|(owner, _)| self.lets_riders_off(owner));
        let moved = d;
        let mut refused = false;
        if !airborne && (refuse_edges || !lets_off) {
            let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if len > 0. {
                let k = (enemy::sysobj::EDGE_PROBE * SORA_BODY.radius + len) / len;
                let probe = [0, 1, 2].map(|i| d[i] * k + c[i]);
                let off = self.with_colliders(|colliders, _| {
                    collision::solve_with(
                        &self.world,
                        colliders,
                        None,
                        &SORA_BODY,
                        &Query {
                            start: engine(start),
                            displacement: probe,
                            airborne: false,
                            extra_snap: snap,
                        },
                    )
                    .no_floor
                });
                if off {
                    d = [0.; 3];
                    refused = true;
                }
            }
        }
        self.ride_log
            .edge_refused
            .store(refused, std::sync::atomic::Ordering::Relaxed);
        // The ride joins the move after the projection, unturned.
        let d = [0, 1, 2].map(|i| d[i] + c[i]);
        // FUN_14016fec0 with the objects' meshes that are switched on.
        let (s, floor, riding, on_object) = self.with_colliders(|colliders, owners| {
            let s = collision::solve_with(
                &self.world,
                colliders,
                None,
                &SORA_BODY,
                &Query {
                    start: engine(start),
                    displacement: d,
                    airborne,
                    extra_snap: snap,
                },
            );
            let floor = collision::floor_info_with(&self.world, colliders, &s);
            // FUN_140409f30 then FUN_140409e70: a grounded move that ends on
            // an object's mesh rides it next tick.
            let on_object = s
                .collider
                .filter(|_| s.floor_from_collider && !s.no_floor)
                .and_then(|i| owners.get(i).copied());
            let riding = on_object.filter(|_| !airborne);
            (s, floor, riding, on_object.is_some())
        });
        *held(&self.ride_log.solve) = ridden.map(|_| RideSolve {
            start,
            end: engine(s.position),
            moved,
            lets_off,
            refused,
            no_floor: s.no_floor,
        });
        self.ride_log.riding.set(riding);
        self.ride_log
            .floor_on_object
            .store(on_object, std::sync::atomic::Ordering::Relaxed);
        let floor_bits = if s.ray_missed {
            u32::MAX
        } else {
            s.floor_y.to_bits()
        };
        self.last_floor
            .store(floor_bits, std::sync::atomic::Ordering::Relaxed);
        self.floor_normal.set(floor.normal);
        self.floor_ground
            .store(floor.ground, std::sync::atomic::Ordering::Relaxed);
        // Airborne: landing needs a floor while not rising (disp.y ≥ 0 in
        // engine space) [FUN_1403b9090].
        let on_floor = if airborne {
            d[1] >= 0. && !s.no_floor
        } else {
            !s.no_floor
        };
        player::Collided {
            position: engine(s.position),
            on_floor,
        }
    }
}

/// The zone task's view of the player (FUN_1403a4f90): scene → engine.
pub fn probe(position: Vec3, yaw: f32, moving: Option<[f32; 2]>, running: bool) -> PlayerProbe {
    // Scene yaw φ faces (sin φ, cos φ); engine yaw Y = π − φ.
    let engine_yaw = ::area::wrap(std::f32::consts::PI - yaw);
    let (move_direction, move_speed) = match moving {
        Some([x, z]) => ([x, 0., -z], if running { 8 } else { 2 }),
        None => ([0.; 3], 0),
    };
    PlayerProbe {
        position: [position.x, -position.y, -position.z],
        yaw: engine_yaw,
        move_direction,
        move_speed,
        can_move: true,
    }
}

/// What the area asks the field to do this tick. While an event is current
/// the points other than the zone tags stand still (FUN_1403ff000 asks
/// FUN_1403abc80, whose terms are the script status bits 8 and 1, the
/// current event FUN_1403ac220 and DAT_142a10500).
pub fn requests(
    area: &mut Area,
    probe: &PlayerProbe,
    event_running: bool,
    blocked: impl Fn(u8, u8) -> bool,
) -> Vec<Request> {
    area.tick(probe, event_running, blocked)
}

/// Scene direction (x, z) from `from` toward the nearest unfired exit
/// trigger (type-1 point, opt-0 zone) whose destination is not `avoid`.
pub fn exit_target(area: &Area, avoid: Option<u8>, from: [f32; 2]) -> Option<[f32; 2]> {
    let mut best: Option<(f32, [f32; 2])> = None;
    for o in &area.objects {
        if o.point.kind != 1 || o.flags & 1 != 0 || Some(o.point.exit_area()) == avoid {
            continue;
        }
        for z in o.zones.iter().filter(|z| z.option == 0) {
            let d = [z.center[0] - from[0], -z.center[2] - from[1]];
            let l = d[0].hypot(d[1]);
            if l > 0. && best.is_none_or(|(b, _)| l < b) {
                best = Some((l, [d[0] / l, d[1] / l]));
            }
        }
    }
    best.map(|(_, d)| d)
}

/// A room's 0x40-byte row in 03system `arif`: world count at +4, per world a
/// u16 area count and a u16 offset at 8 + 4 * world.
fn arif_row(arif: &[u8], world: u8, area: u8) -> Option<&[u8]> {
    let word = |o: usize| arif.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let worlds = arif
        .get(4..8)
        .map_or(0, |w| u32::from_le_bytes(w.try_into().unwrap()));
    let w = world as usize;
    if world as u32 >= worlds {
        return None;
    }
    match (word(8 + w * 4), word(10 + w * 4)) {
        (Some(count), Some(off)) if (area as u16) < count => {
            let at = off as usize + area as usize * 0x40;
            arif.get(at..at + 0x40)
        }
        _ => None,
    }
}

/// FUN_1403a5920: the row's byte +0x34 (0 outside the table).
pub fn command_variant(arif: &[u8], world: u8, area: u8) -> u8 {
    arif_row(arif, world, area).map_or(0, |row| row[0x34])
}

/// FUN_1403a5a80: the row's flag word (+0), bit 4.
pub fn glow_flag(arif: &[u8], world: u8, area: u8) -> bool {
    arif_row(arif, world, area).is_some_and(|row| row[0] >> 4 & 1 != 0)
}

/// The camera's own near plane (the `param_9` FUN_14019dc50 is given).
pub const CAMERA_NEAR: f32 = 1.;
/// The camera's far plane (`param_10`), unless a room overrides it.
pub const FAR_PLANE: f32 = 4_000_000.;

/// FUN_140157bb0 at map load: the room's near-plane floor `DAT_14071c658`
/// (`None` = -1, unset), keyed by `world * 1000 + area`.
fn room_near(world: u8, area: u8) -> Option<f32> {
    let key = u32::from(world) * 1000 + u32::from(area);
    Some(match key {
        // 0xbb9: only the depth rule DAT_140abb920 = 1, then return.
        3001 => return None,
        2004
        | 2005
        | 2014
        | 3002
        | 4027
        | 8007
        | 9000
        | 12004
        | 14001
        | 18010..=18012
        | 18016
        | 18018
        | 18023
        | 18027
        | 18028 => 8., // DAT_140623bac
        4001 => 20.,                                // DAT_140623bc8
        5000 | 7010 | 18004 | 18006 | 18017 => 16., // DAT_140623bc4
        6003 => 32.,                                // DAT_1405b1a00
        7014 => 23.25,                              // DAT_1405b19fc
        18029 => 12.,                               // DAT_140623bbc
        _ => 4.,                                    // DAT_140623b90
    })
}

/// FUN_14019dc50: the scene's near plane, the camera's own unless the room's
/// floor is greater (Twilight Town: 4, tt04, tt05 and tt14 8).
pub fn near_plane(world: u8, area: u8) -> f32 {
    room_near(world, area).map_or(CAMERA_NEAR, |n| n.max(CAMERA_NEAR))
}

/// FUN_14019dc50: the far plane, `DAT_14071c65c` when it is set and nearer
/// (FUN_140157bb0 sets 200000 only for room 4001).
pub fn far_plane(world: u8, area: u8) -> f32 {
    if u32::from(world) * 1000 + u32::from(area) == 4001 {
        200_000. // DAT_1405b1a04
    } else {
        FAR_PLANE
    }
}

/// FUN_140157bb0: the sky models' scale `DAT_14071c6cc` (sky flag 0x20,
/// FUN_1401a1610 / FUN_1401a0d10 multiply the world matrix by it), 1.0
/// unless the room sets it. The Tower (2014) shrinks its sky a hundredfold.
pub fn sky_scale(world: u8, area: u8) -> f32 {
    match u32::from(world) * 1000 + u32::from(area) {
        2014 => 0.01, // DAT_1406239d8
        8007 => 0.9,  // DAT_1405aaa40
        18018 => 1.2, // DAT_1405b19f8
        _ => 1.,
    }
}

/// `field2d/<language>/<world><n>command.2dd`, or `zz0command.2dd` for the
/// default menu (FUN_140153ee0 / FUN_140154070).
pub fn command_layout(world: &str, variant: u8, language: &str, default: bool) -> String {
    if default {
        format!("field2d/{language}/zz0command.2dd")
    } else {
        format!("field2d/{language}/{world}{variant}command.2dd")
    }
}

mod attack_line;
