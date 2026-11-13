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
use bevy::prelude::Vec3;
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

/// A world's two-letter code.
pub fn world_code(world: u8) -> Option<&'static str> {
    progress::WORLDS.get(world as usize).copied()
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
    NAMES.get(world as usize).copied().unwrap_or("?")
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
    pub command: u16,
    pub signal: i32,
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

/// FUN_1403a4bd0's reading of an entry's jump: kinds 1, 2 and 4, and kind 3,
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
        _ => None,
    }
}

/// FUN_14039fbc0(0x7a, 2): where FUN_1403a46e0's redirect lands.
fn redirect_target(program_areas: &[Vec<(u16, u16)>]) -> Option<SignalJump> {
    let t = world_state::resolve_program(program_areas, 2, 0x7a)?;
    Some(SignalJump::Field {
        world: t.world,
        area: t.area,
        entrance: t.entrance,
        programs: [0x7a; 3],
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
    pub kind: usize,
    /// The NPC slot once spawned.
    pub npc: Option<usize>,
    /// Ticks since Sora left every zone of its point.
    pub away: u32,
}

impl AreaSource {
    /// Opens the indexes and sets story flags `first..=last` of the world in
    /// ascending order (FUN_14039afc0 each), which fixes every area's
    /// programs for that point of the story.
    pub fn open(source: Arc<ProbeSource>, story: &[(u32, u32)]) -> Result<Self> {
        let mut library = Library::open(&source)?;
        let progress_bytes = library.read("00progress.bin")?;
        let table = bar::read_bar(&progress_bytes)?;
        let scripts = progress::WORLDS
            .iter()
            .map(|code| {
                let mut name = [0u8; 4];
                name[..2].copy_from_slice(code.as_bytes());
                table
                    .entries
                    .iter()
                    .find(|e| e.name_bytes == name)
                    .and_then(|e| {
                        progress_bytes
                            .get(e.offset as usize..e.offset as usize + e.size as usize)
                            .map(<[u8]>::to_vec)
                    })
            })
            .collect();
        let mut progress = Progress::new(scripts);
        if let Some(e) = table.entries.iter().find(|e| e.name_bytes[..3] == *b"dsa")
            && let Some(b) =
                progress_bytes.get(e.offset as usize..e.offset as usize + e.size as usize)
        {
            progress.set_dsa(b);
        }
        // 00battle.bin 'btlv': what the story adds to each world's enemy level.
        if let Some(rows) = library.read("00battle.bin").ok().and_then(|b| {
            let table = data::bar::read_bar(&b).ok()?;
            let e = table.entries.iter().find(|e| e.name_bytes == *b"btlv")?;
            let bytes = b.get(e.offset as usize..e.offset as usize + e.size as usize)?;
            progress::read_battle_rows(bytes)
        }) {
            progress.set_battle_rows(rows);
        }
        // The world map tables (FUN_14039acd0, FUN_1403f1470, FUN_1403f2250):
        // with them a flag set also runs the link table and marks world
        // events, and a new game first runs world event 0 (FUN_1403df060).
        if let (Ok(landing), Ok(points)) = (
            library.read("70landing.bar"),
            library.read("00worldpoint.bin"),
        ) && let Ok(tables) = WorldTables::read(&progress_bytes, &landing, &points)
        {
            progress.set_world_tables(Arc::new(tables));
            progress.start_world_events();
        }
        // The sandbox sets no story flag (crate::sandbox).
        let story = if crate::sandbox::on() { &[] } else { story };
        for &(first, last) in story {
            for flag in first..=last {
                if !progress.test(flag) {
                    progress.set(flag);
                }
            }
        }
        // Every area is reachable: no story-blocked destination.
        progress.unblock_all();
        if crate::sandbox::on() {
            progress.open_sandbox();
        }
        let objects = objentry::read(&library.read("00objentry.bin")?)?;
        let object_index = objects
            .iter()
            .enumerate()
            .map(|(i, o)| (o.object_id, i))
            .collect();
        // place.bin: per world (type-2 entry named by the world code) a
        // table of {u16 message, u16 offset}, one record per area; the text
        // is a sys.bar message.
        let mut place_names = HashMap::new();
        let mut unknown_place = Vec::new();
        if let Ok(place) = library.read("msg/us/place.bin")
            && let Ok(table) = bar::read_bar(&place)
            && let Some(sys) = library.find("msg/us/sys.bar")
        {
            let mut keys = Vec::new();
            let mut ids = Vec::new();
            for (world, code) in progress::WORLDS.iter().enumerate() {
                let Some(rows) = table
                    .entries
                    .iter()
                    .find(|e| e.entry_type == 2 && e.name_bytes[..2] == *code.as_bytes())
                    .and_then(|e| {
                        place.get(e.offset as usize..e.offset as usize + e.size as usize)
                    })
                else {
                    continue;
                };
                for (area, r) in rows.as_chunks::<4>().0.iter().enumerate() {
                    keys.push((world as u8, area as u8));
                    ids.push(u16::from_le_bytes([r[0], r[1]]) as u32);
                }
            }
            ids.push(0x82b8);
            if let Ok(texts) =
                hud::load_messages_optional(&source, sys.index, sys.ordinal, sys.name_hash, &ids)
            {
                for (&key, t) in keys.iter().zip(&texts) {
                    if let Some(t) = t {
                        place_names.insert(key, t.clone());
                    }
                }
                unknown_place = texts.last().cloned().flatten().unwrap_or_default();
            }
        }
        let rooms = progress::WORLDS
            .iter()
            .map(|code| {
                (0..progress::AREAS_PER_WORLD as u8)
                    .filter(|n| library.find(&format!("map/{code}{n:02}.map")).is_some())
                    .collect()
            })
            .collect();
        let arif = library
            .read("03system.bin")
            .ok()
            .and_then(|sys| {
                let table = bar::read_bar(&sys).ok()?;
                let e = table.entries.iter().find(|e| e.name_bytes == *b"arif")?;
                sys.get(e.offset as usize..e.offset as usize + e.size as usize)
                    .map(<[u8]>::to_vec)
            })
            .unwrap_or_default();
        let members = library
            .read("03system.bin")
            .ok()
            .and_then(|sys| {
                let table = bar::read_bar(&sys).ok()?;
                let e = table.entries.iter().find(|e| e.name_bytes == *b"memt")?;
                let bytes = sys.get(e.offset as usize..e.offset as usize + e.size as usize)?;
                MemberTable::read(bytes).ok()
            })
            .unwrap_or_default();
        let commands = library
            .read("03system.bin")
            .ok()
            .and_then(|sys| {
                let table = bar::read_bar(&sys).ok()?;
                let e = table.entries.iter().find(|e| e.name_bytes == *b"cmd\0")?;
                let bytes = sys.get(e.offset as usize..e.offset as usize + e.size as usize)?;
                data::command_table::read(bytes).ok()
            })
            .into_iter()
            .flatten()
            .map(|c| (c.id, (c.execute, c.argument)))
            .collect();
        let program_areas = library
            .read("07localset.bin")
            .ok()
            .and_then(|b| data::world_map::read_program_areas(&b).ok())
            .unwrap_or_default();
        let treasures = library
            .read("03system.bin")
            .ok()
            .and_then(|b| {
                let table = data::bar::read_bar(&b).ok()?;
                let e = table.entries.iter().find(|e| e.name_bytes == *b"trsr")?;
                let bytes = b.get(e.offset as usize..e.offset as usize + e.size as usize)?;
                data::journal_table::read_treasures(bytes).ok()
            })
            .unwrap_or_default();
        let pieces = library
            .read("15jigsaw.bin")
            .ok()
            .and_then(|b| data::journal_table::read_pieces(&b).ok())
            .unwrap_or_default();
        Ok(Self {
            source,
            library,
            progress,
            commands,
            program_areas,
            members,
            treasures,
            pieces,
            arif,
            last_pair: None,
            place_names,
            rooms,
            unknown_place,
            reasons: HashMap::new(),
            objects,
            object_index,
            kinds: Vec::new(),
            kind_index: HashMap::new(),
            kind_programs: Vec::new(),
            kind_base: 0,
            rng: ScriptRandom::default(),
            language: "us",
        })
    }

    /// A copy that loads the next area off the main thread: its own open
    /// indexes and the same story, random and music state. `adopt` takes
    /// the copy's state back once its load is done.
    pub fn fork(&self) -> Result<Self> {
        Ok(Self {
            source: Arc::clone(&self.source),
            library: Library::open(&self.source)?,
            progress: self.progress.clone(),
            objects: self.objects.clone(),
            object_index: self.object_index.clone(),
            kinds: Vec::new(),
            kind_index: self.kind_index.clone(),
            kind_programs: self.kind_programs.clone(),
            treasures: self.treasures.clone(),
            pieces: self.pieces.clone(),
            kind_base: self.kind_base + self.kinds.len(),
            rng: self.rng,
            place_names: HashMap::new(),
            rooms: Vec::new(),
            arif: self.arif.clone(),
            last_pair: self.last_pair,
            unknown_place: Vec::new(),
            reasons: HashMap::new(),
            language: self.language,
            commands: self.commands.clone(),
            program_areas: self.program_areas.clone(),
            members: self.members.clone(),
        })
    }

    /// Takes back a fork's state after it loaded an area: the townsperson
    /// models it added, the script random state and the music pair.
    pub fn adopt(&mut self, fork: Self) {
        debug_assert_eq!(fork.kind_base, self.kind_base + self.kinds.len());
        self.kinds.extend(fork.kinds);
        self.kind_index = fork.kind_index;
        self.kind_programs = fork.kind_programs;
        self.rng = fork.rng;
        self.last_pair = fork.last_pair;
    }

    /// FUN_140152be0 (programs from the save table) then the area loader.
    /// `request` overrides the save table's programs where it is not −1
    /// (FUN_140152be0).
    pub fn load(
        &mut self,
        world: u8,
        area: u8,
        entrance: u8,
        request: [i16; 3],
    ) -> Result<(LoadedRoom, LoadedArea)> {
        let code = progress::WORLDS
            .get(world as usize)
            .ok_or("world index outside the world table")?;
        let name = format!("{code}{area:02}");
        let mut timer = crate::load_timer::LoadTimer::new();
        let map = self.library.read(&format!("map/{name}.map"))?;
        let ard_bytes = self
            .library
            .read(&format!("ard/{}/{name}.ard", self.language))?;
        let ard_bar = bar::read_bar(&ard_bytes)?;
        timer.mark("area: map and ard read");
        let entry = |kind: u16, name: u32| -> Option<&[u8]> {
            ard_bar
                .entries
                .iter()
                .find(|e| e.entry_type == kind && u32::from_le_bytes(e.name_bytes) == name)
                .and_then(|e| ard_bytes.get(e.offset as usize..e.offset as usize + e.size as usize))
        };
        let mut programs = self.progress.programs(world, area);
        for (p, r) in programs.iter_mut().zip(request) {
            if r != -1 {
                *p = r;
            }
        }
        let location = Location {
            world,
            area,
            entrance,
            programs,
        };
        let scripts = ["map", "btl", "evt"].map(|n| entry(13, tag(n)));
        let types: HashMap<u32, u8> = self
            .objects
            .iter()
            .map(|o| (o.object_id, o.object_type))
            .collect();
        // The story point's map program; when it places no player at this
        // entrance (an area its story state has not opened) the area's other
        // map programs are tried in file order so every area can be entered.
        let mut candidates = vec![location.programs[0]];
        if let Some(group) = scripts[0]
            && let Ok(ids) = ard::program_ids(group)
        {
            candidates.extend(ids.into_iter().filter(|&i| i != location.programs[0]));
        }
        let mut chosen = None;
        for (n, &candidate) in candidates.iter().enumerate() {
            let mut location = Location {
                world,
                area,
                entrance,
                programs: location.programs,
            };
            location.programs[0] = candidate;
            let mut game = Flags(&self.progress);
            let Ok(setup) = script::run(&location, scripts, &mut self.rng, &mut game) else {
                continue;
            };
            let mut state = Area::new(world, area, entrance, setup, |n| {
                entry(12, n).and_then(|d| ard::spawn_set(d).ok())
            });
            let spawns = state.activate(|id| types.get(&id).copied()).to_vec();
            if Area::player_spawn(&spawns).is_some() || n + 1 == candidates.len() {
                chosen = Some((state, spawns, location));
                break;
            }
        }
        let (mut state, mut spawns, mut location) = chosen.ok_or("area scripts did not run")?;
        // The sandbox: an area the finished story leaves without enemies
        // takes the latest battle program the story gave it that has some
        // (crate::sandbox).
        let enemy = |object: u32| types.get(&object).is_some_and(|&t| t == 4 || t == 21);
        let has_enemies = |a: &Area| {
            a.objects
                .iter()
                .any(|o| o.point.entities.iter().any(|e| enemy(e.object)))
        };
        if crate::sandbox::on() && request[1] == -1 && !has_enemies(&state) {
            for battle in self.progress.sandbox_battles(world, area) {
                if battle == location.programs[1] {
                    continue;
                }
                let mut programs = location.programs;
                programs[1] = battle;
                let tried = Location {
                    world,
                    area,
                    entrance,
                    programs,
                };
                let mut game = Flags(&self.progress);
                let Ok(setup) = script::run(&tried, scripts, &mut self.rng, &mut game) else {
                    continue;
                };
                let mut next = Area::new(world, area, entrance, setup, |n| {
                    entry(12, n).and_then(|d| ard::spawn_set(d).ok())
                });
                if has_enemies(&next) {
                    spawns = next.activate(|id| types.get(&id).copied()).to_vec();
                    (state, location) = (next, tried);
                    break;
                }
            }
        }
        timer.mark("area: area scripts");
        let programs = location.programs;
        // The map's remaster images: its textures' (and its effects').
        let replacements = self
            .library
            .read_map_replacements(&format!("map/{name}.map"))
            .unwrap_or_default();
        // The room and its map objects decode on a thread of their own while
        // the townspeople and music load (neither reads the other).
        let (room, bobs, npcs, deferred, scripts, lines, music) = std::thread::scope(|s| {
            let scenery = s.spawn(|| {
                let room = load_room_archive(&map, None, &replacements).map_err(|e| e.to_string());
                let bobs = visual::scenery::load(&map, &replacements).unwrap_or_else(|e| {
                    eprintln!("{name}: map objects not loaded: {e}");
                    visual::scenery::LoadedBobs {
                        models: Vec::new(),
                        placements: Vec::new(),
                    }
                });
                (room, bobs)
            });
            let (npcs, deferred, scripts, lines) =
                self.townspeople(code, area, &state, &spawns, &types);
            timer.mark("area: townspeople");
            let music = self.music_change(world, area, state.setup.bgm);
            timer.mark("area: music");
            let (room, bobs) = scenery.join().expect("room thread");
            (room, bobs, npcs, deferred, scripts, lines, music)
        });
        let room = room?;
        timer.mark("area: room and map objects (alongside the townspeople)");
        let collision = map_collision(&map, state.setup.bg_mask)?;
        let crowds = self.crowds(&spawns, &collision);
        timer.mark("area: crowds");
        let pax = map_pax(&map, &replacements).map(Arc::new);
        let occluders = map_occluders(&map).map(Arc::new);
        timer.mark("area: collision and map effects");
        let save_points = self.save_points(&spawns);
        let save_entrances = self.save_entrances(&spawns);
        let world_points = self.world_points(&spawns);
        let chests = self.chests(world, area, &spawns);
        let pieces = self.pieces(world, area, &spawns);
        let gates = self.gates(code, &spawns, &state.setup.events);
        // Every placement of the active points: a town's shopkeepers pop in by
        // zone (spawn type 2), which `activate` passes over.
        let placed: Vec<_> = state
            .objects
            .iter()
            .filter(|o| !o.deferred)
            .flat_map(|o| o.point.entities.iter())
            .cloned()
            .collect();
        let shops = self.shops(&placed);
        let shop_points = placed
            .iter()
            .filter(|e| {
                self.object_index
                    .get(&e.object)
                    .is_some_and(|&i| self.objects[i].object_type == 0x14)
            })
            .map(|e| {
                let [x, y, z] = e.position;
                (
                    e.object as u16,
                    Vec3::new(x, -y, -z),
                    std::f32::consts::PI - e.rotation[1],
                )
            })
            .collect();
        let members = self.members(world, area, &state.setup.party_set);
        let save_point_pax = if save_points.is_empty() {
            None
        } else {
            data::object_effect::read_file_pax(&mut self.library, "obj/SAVE_POINT.a.us")
                .map(Arc::new)
        };
        let world_point_pax = if world_points.iter().any(|&w| w) {
            data::object_effect::read_file_pax(&mut self.library, "obj/WORLD_POINT.a.us")
                .map(Arc::new)
        } else {
            None
        };
        let player = Area::player_spawn(&spawns)
            .map(|s| {
                let [x, y, z] = s.entity.position;
                // Engine yaw Y faces (sin Y, 0, cos Y); in the scene (x, −y,
                // −z) that is (sin Y, −cos Y) = (sin φ, cos φ), φ = π − Y.
                (Vec3::new(x, -y, -z), std::f32::consts::PI - s.yaw)
            })
            // A course minigame (FUN_1403fc530's escape and ride) places Sora
            // itself; its program has no player spawn.
            .or_else(|| {
                state
                    .setup
                    .missions
                    .iter()
                    .any(|(id, _)| minigame::start_for_mission(*id).is_some())
                    .then_some((Vec3::ZERO, 0.))
            })
            .ok_or_else(|| format!("{name} has no player spawn for entrance {entrance}"))?;
        Ok((
            room,
            LoadedArea {
                world,
                area,
                programs,
                collision: Some(collision),
                crowds,
                state,
                spawns,
                music,
                bobs,
                npcs,
                chests,
                pieces,
                deferred,
                scripts,
                lines,
                player,
                pax,
                occluders,
                save_points,
                save_entrances,
                world_points,
                gates,
                shops,
                shop_points,
                members,
                save_point_pax,
                world_point_pax,
            },
        ))
    }

    /// The spawns of the `SAVE_POINT` object with the REACTION entry of its
    /// model archive (`obj/SAVE_POINT.mdlx` holds only a collision table:
    /// one kind-5 sphere, argument 0x37, centre 50 up, radius and height 50).
    fn is_save_point(&self, id: u32) -> bool {
        self.object_index.get(&id).is_some_and(|&i| {
            let o = &self.objects[i];
            o.object_type == 7
                && (o.model_name.starts_with(b"SAVE_POINT")
                    || o.model_name.starts_with(b"WORLD_POINT"))
        })
    }

    fn world_points(&self, spawns: &[Spawn]) -> Vec<bool> {
        spawns
            .iter()
            .filter(|s| self.is_save_point(s.entity.object))
            .map(|s| {
                self.object_index
                    .get(&s.entity.object)
                    .is_some_and(|&i| self.objects[i].model_name.starts_with(b"WORLD_POINT"))
            })
            .collect()
    }

    /// The spawns of type-10 objects, each on its `trsr` row (world, area,
    /// entity arg1; FUN_140402200). A kind is read once per area.
    fn chests(&mut self, world: u8, area: u8, spawns: &[Spawn]) -> Vec<crate::chests::Chest> {
        use crate::chests::{Chest, ChestKind, ChestState};
        let mut kinds: HashMap<u32, Arc<ChestKind>> = HashMap::new();
        let mut out = Vec::new();
        for s in spawns {
            let id = s.entity.object;
            let Some(&oi) = self.object_index.get(&id) else {
                continue;
            };
            if self.objects[oi].object_type != 10 {
                continue;
            }
            let kind = match kinds.get(&id) {
                Some(k) => k.clone(),
                None => {
                    let object = self.objects[oi].clone();
                    match ChestKind::load(&self.source, &mut self.library, &object) {
                        Ok(k) => {
                            let k = Arc::new(k);
                            kinds.insert(id, k.clone());
                            k
                        }
                        Err(e) => {
                            eprintln!("Chest {id} not loaded: {e}");
                            continue;
                        }
                    }
                }
            };
            let row = crate::chests::row(&self.treasures, world, area, s.entity.arg1 as u8);
            let [x, y, z] = s.entity.position;
            out.push(Chest {
                kind,
                object: id,
                position: Vec3::new(x, -y, -z),
                yaw: s.yaw,
                item: row.map(|r| r.item),
                bit: row.map_or(0, |r| r.opened),
                state: ChestState::Unread,
            });
        }
        out
    }

    /// The spawns of type-0x18 objects (FUN_1403df930 → FUN_14041b010), each
    /// on its `15jigsaw.bin` row (world, area, entity arg1; FUN_14041b1a0).
    fn pieces(&mut self, world: u8, area: u8, spawns: &[Spawn]) -> Vec<crate::pieces::FieldPiece> {
        use crate::pieces::{FieldPiece, OBJECT_TYPE, PieceKind, PieceState};
        let mut kinds: HashMap<u32, Arc<PieceKind>> = HashMap::new();
        let mut out = Vec::new();
        for s in spawns {
            let id = s.entity.object;
            let Some(&oi) = self.object_index.get(&id) else {
                continue;
            };
            if self.objects[oi].object_type != OBJECT_TYPE {
                continue;
            }
            let kind = match kinds.get(&id) {
                Some(k) => k.clone(),
                None => {
                    let object = self.objects[oi].clone();
                    match PieceKind::load(&self.source, &mut self.library, &object) {
                        Ok(k) => {
                            let k = Arc::new(k);
                            kinds.insert(id, k.clone());
                            k
                        }
                        Err(e) => {
                            eprintln!("Puzzle piece {id} not loaded: {e}");
                            continue;
                        }
                    }
                }
            };
            let record =
                crate::pieces::record(&self.pieces, world, area, s.entity.arg1 as u8).copied();
            let [x, y, z] = s.entity.position;
            out.push(FieldPiece {
                kind,
                object: id,
                position: Vec3::new(x, -y, -z),
                yaw: s.yaw,
                record,
                state: PieceState::Unread,
            });
        }
        out
    }

    /// The spawns of crowd objects (FUN_1403df930 case 0x16 → FUN_1404129d0,
    /// sub types 2 and 3), each adding its members to its objentry's one
    /// pool (FUN_14041f7c0). [I] The members' generator starts from the
    /// engine's default seed here; the game's is wherever play left it.
    fn crowds(&mut self, spawns: &[Spawn], map: &collision::World) -> Vec<crate::crowds::Crowd> {
        use enemy::crowd;
        crate::crowds::forget();
        let floor = crate::crowds::MapFloor(map);
        let mut rng = enemy::world::Lcg::default();
        let mut out: Vec<crate::crowds::Crowd> = Vec::new();
        for s in spawns {
            let id = s.entity.object;
            let Some(&oi) = self.object_index.get(&id) else {
                continue;
            };
            let o = &self.objects[oi];
            if o.object_type != crowd::OBJECT_TYPE
                || !matches!(o.sub_type, crowd::SUB_M_EX660 | crowd::SUB_M_EX760)
            {
                continue;
            }
            let k = match out.iter().position(|c| c.object == id) {
                Some(k) => k,
                None => {
                    let object = o.clone();
                    let dpd = crate::crowds::crowd_dpd(&mut self.library, &object);
                    out.push(crate::crowds::Crowd::new(id, object.sub_type, dpd));
                    out.len() - 1
                }
            };
            out[k].add_spawn(
                &mut rng,
                s.entity.position,
                [s.entity.arg1 as i32, s.entity.arg2 as i32],
                &floor,
            );
        }
        out
    }

    fn save_entrances(&self, spawns: &[Spawn]) -> Vec<u8> {
        spawns
            .iter()
            .filter(|s| self.is_save_point(s.entity.object))
            .map(|s| s.entity.arg1 as u8)
            .collect()
    }

    fn save_points(&mut self, spawns: &[Spawn]) -> Vec<(Vec3, data::object_collision::Entry)> {
        let points: Vec<Vec3> = spawns
            .iter()
            .filter(|s| self.is_save_point(s.entity.object))
            .map(|s| {
                let [x, y, z] = s.entity.position;
                Vec3::new(x, -y, -z)
            })
            .collect();
        if points.is_empty() {
            return Vec::new();
        }
        let shape = self
            .library
            .read("obj/SAVE_POINT.mdlx")
            .ok()
            .and_then(|b| {
                let table = data::bar::read_bar(&b).ok()?;
                let e = table.entries.iter().find(|e| e.entry_type == 23)?;
                let bytes = b.get(e.offset as usize..e.offset as usize + e.size as usize)?;
                data::object_collision::read(bytes).ok()
            })
            .and_then(|c| {
                c.into_iter()
                    .find(|e| e.kind == data::object_collision::REACTION)
            });
        match shape {
            Some(e) => points.into_iter().map(|p| (p, e)).collect(),
            None => Vec::new(),
        }
    }

    /// The type-8 objects whose reaction raises a signal the area answers
    /// with a jump: FUN_140407de0 offers the shape's command (0x83 names the
    /// placement's own, entity +0x2c); FUN_1403a8b10's execute 0x1e runs the
    /// placement's talk script (FUN_140400cd0, whose libretto op 3 raises the
    /// signal) and execute 0x7f raises the command's argument.
    fn gates(&mut self, code: &str, spawns: &[Spawn], events: &[EventEntry]) -> Vec<Gate> {
        let mut out = Vec::new();
        for s in spawns {
            let Some(&i) = self.object_index.get(&s.entity.object) else {
                continue;
            };
            let o = &self.objects[i];
            if o.object_type != 8 {
                continue;
            }
            let name = String::from_utf8_lossy(&o.model_name)
                .trim_end_matches('\0')
                .to_owned();
            let shapes = self
                .library
                .read(&format!("obj/{name}.mdlx"))
                .ok()
                .and_then(|b| {
                    let table = bar::read_bar(&b).ok()?;
                    let e = table.entries.iter().find(|e| e.entry_type == 23)?;
                    let bytes = b.get(e.offset as usize..e.offset as usize + e.size as usize)?;
                    data::object_collision::read(bytes).ok()
                })
                .unwrap_or_default();
            for shape in shapes
                .into_iter()
                .filter(|e| e.kind == data::object_collision::REACTION)
            {
                let command = match shape.argument as u16 {
                    0x83 => s.entity.reaction,
                    c => c,
                };
                let signal = match self.commands.get(&command).copied() {
                    Some((0x1e | 0x1f, _)) => self.talk_signal(code, s.entity.talk),
                    Some((0x7f, argument)) => Some(i32::from(argument)),
                    _ => None,
                };
                let Some(signal) = signal else { continue };
                // Reaction commands on F_TR010 and F_EX000 raise a world
                // screen's signal (FUN_1403aabe0 → FUN_1402e4570, table
                // 0x1405ba140): the screen answers, not an event entry.
                let menu = visual::world_menu::for_signal(signal).is_some();
                if menu || self.signal_jump(events, signal).is_some() {
                    let [x, y, z] = s.entity.position;
                    out.push(Gate {
                        position: Vec3::new(x, -y, -z),
                        shape,
                        command,
                        signal,
                    });
                }
            }
        }
        out
    }

    /// The shopkeepers (type 15) and SHOP_POINTs (0x14): their REACTION shape's
    /// command raises one of FUN_1403aabe0's shop signals. These don't go to
    /// `signal_jump`: the signal goes no further than the shop.
    fn shops(&mut self, placed: &[ard::Entity]) -> Vec<Gate> {
        let mut out = Vec::new();
        for entity in placed {
            let Some(&i) = self.object_index.get(&entity.object) else {
                continue;
            };
            let o = &self.objects[i];
            if !matches!(o.object_type, 15 | 0x14) {
                continue;
            }
            let name = String::from_utf8_lossy(&o.model_name)
                .trim_end_matches('\0')
                .to_owned();
            let shapes = self
                .library
                .read(&format!("obj/{name}.mdlx"))
                .ok()
                .and_then(|b| {
                    let table = bar::read_bar(&b).ok()?;
                    let e = table.entries.iter().find(|e| e.entry_type == 23)?;
                    let bytes = b.get(e.offset as usize..e.offset as usize + e.size as usize)?;
                    data::object_collision::read(bytes).ok()
                })
                .unwrap_or_default();
            for shape in shapes
                .into_iter()
                .filter(|e| e.kind == data::object_collision::REACTION)
            {
                let command = match shape.argument as u16 {
                    0x83 => entity.reaction,
                    c => c,
                };
                let Some((0x7f, argument)) = self.commands.get(&command).copied() else {
                    continue;
                };
                let signal = i32::from(argument);
                if matches!(signal, 0x13 | 0x66..=0x75 | 0x83..=0x85 | 0x8a) {
                    let [x, y, z] = entity.position;
                    out.push(Gate {
                        position: Vec3::new(x, -y, -z),
                        shape,
                        command,
                        signal,
                    });
                }
            }
        }
        out
    }

    /// Who the party is here: FUN_1403e2eb0's objects for the place, indexed
    /// by the world's member bytes after the area's ARD op 0x0f
    /// (FUN_1403e31f0). The bytes live in the save, world by world; with no
    /// op in this area's programs and no save at hand they take preset 1
    /// (Donald and Goofy) [I].
    pub fn members(&self, world: u8, area: u8, party_set: &[u32]) -> Members {
        let variant = self.command_variant(world, area);
        let objects = self
            .members
            .objects(world, variant, |flag| self.progress.test(flag));
        let mut record = member_table::NEW_RECORD;
        let presets: Vec<u32> = if party_set.is_empty() {
            self.members.presets.get(1).copied().into_iter().collect()
        } else {
            party_set
                .iter()
                .filter_map(|&p| self.members.presets.get(p as usize).copied())
                .collect()
        };
        for &preset in &presets {
            record = member_table::apply_preset(record, preset);
        }
        let object = |byte: u8| objects.get((byte & 0x1f) as usize).copied().unwrap_or(0);
        Members {
            objects: objects.to_vec(),
            record: (!party_set.is_empty()).then_some(record),
            presets,
            player: object(record[0]),
            friends: record[1..]
                .iter()
                .filter(|b| *b & 0x1f != member_table::NO_MEMBER)
                .map(|&b| object(b))
                .filter(|&o| o != 0)
                .collect(),
        }
    }

    /// A member preset of `memt`'s tail (sub-op 4's value).
    pub fn member_preset(&self, index: usize) -> Option<u32> {
        self.members.presets.get(index).copied()
    }

    /// An object's model name.
    pub fn model_name(&self, object: u32) -> Option<String> {
        let &i = self.object_index.get(&object)?;
        Some(
            String::from_utf8_lossy(&self.objects[i].model_name)
                .trim_end_matches('\0')
                .to_owned(),
        )
    }

    /// The signal a talk script raises (libretto op 3), if any.
    fn talk_signal(&mut self, code: &str, talk: u16) -> Option<i32> {
        if talk == 0 {
            return None;
        }
        let bytes = self.library.read(&format!("libretto-{code}.bar")).ok()?;
        let table = bar::read_bar(&bytes).ok()?;
        let e = table.entries.iter().find(|e| e.entry_type == 2)?;
        let entry = bytes.get(e.offset as usize..e.offset as usize + e.size as usize)?;
        let count = i32::from_le_bytes(entry.get(4..8)?.try_into().ok()?).max(0) as usize;
        (0..count).find_map(|r| {
            let rec = entry.get(8 + r * 8..16 + r * 8)?;
            if u16::from_le_bytes([rec[0], rec[1]]) != talk {
                return None;
            }
            let at = u32::from_le_bytes(rec[4..8].try_into().ok()?) as usize;
            dialogue::read_script(entry.get(at..)?)
                .into_iter()
                .find_map(|op| match op {
                    Op::Signal(n) => Some(n as i32),
                    _ => None,
                })
        })
    }

    pub fn signal_jump(&self, events: &[EventEntry], signal: i32) -> Option<SignalJump> {
        self.redirect(self.world_map_place(signal_jump(events, &self.program_areas, signal)))
    }

    /// FUN_14039fbc0(program, world): the place a battle program belongs
    /// to, entered at `entrance` (a Coliseum cup's Yes, FUN_14030a3b0).
    pub fn program_jump(&self, world: u8, program: u16, entrance: u8) -> Option<SignalJump> {
        let t = world_state::resolve_program(&self.program_areas, world, program)?;
        Some(SignalJump::Field {
            world: t.world,
            area: t.area,
            entrance,
            programs: [program as i16; 3],
        })
    }

    /// FUN_1403a46e0's kind 4: with 0x8cd clear and 0x3834 or 0x1c1c set,
    /// program 0x40 of world 0x12 in place of the world map, unless 0x1071
    /// is set, 0x1072 clear and one of 0x140f, 0x1822, 0x200b set, which
    /// picks world 4 with area and entrance 0xff. [U] That target's meaning
    /// isn't traced, so the world map stays for it.
    fn world_map_place(&self, jump: Option<SignalJump>) -> Option<SignalJump> {
        let Some(SignalJump::WorldMap(_)) = jump else {
            return jump;
        };
        let p = &self.progress;
        let hollow = p.test(0x1071)
            && !p.test(0x1072)
            && (p.test(0x140f) || p.test(0x1822) || p.test(0x200b));
        if hollow || p.test(0x8cd) || !(p.test(0x3834) || p.test(0x1c1c)) {
            return jump;
        }
        let t = world_state::resolve_program(&self.program_areas, 0x12, 0x40)?;
        Some(SignalJump::Field {
            world: t.world,
            area: t.area,
            entrance: t.entrance,
            programs: [0x40; 3],
        })
    }

    pub fn entry_jump(&self, entry: &EventEntry) -> Option<SignalJump> {
        self.redirect(self.world_map_place(entry_jump(entry, &self.program_areas)))
    }

    /// FUN_1403a46e0: once flags 0x86e to 0x871 are all set and 0x872 isn't,
    /// a jump to a place (kinds 1 to 3) lands on program 0x7a of world 2
    /// instead.
    pub fn redirect(&self, jump: Option<SignalJump>) -> Option<SignalJump> {
        let p = &self.progress;
        match jump {
            Some(SignalJump::Field { .. })
                if !p.test(0x872) && (0x86e..=0x871).all(|f| p.test(f)) =>
            {
                redirect_target(&self.program_areas).or(jump)
            }
            _ => jump,
        }
    }

    /// FUN_1403f61a0: the entry's flag, if unset, with its script; the menu
    /// flag; the entry is used up.
    pub fn fire_entry(&mut self, events: &mut [EventEntry], index: usize) -> Fired {
        let entry = &mut events[index];
        entry.signal = -1;
        let flag = entry.flag.filter(|&f| f >= 0);
        if let Some(f) = flag
            && !self.progress.test(f as u32)
        {
            self.progress.set(f as u32);
        }
        if let Some(f) = entry.e0c.filter(|&f| f >= 0) {
            self.progress.set_menu_flag(f as u32);
        }
        // FUN_1403a1a60: each gift is the event-gift row (kind 1) of its id.
        let gifts = entry
            .gifts
            .iter()
            .filter_map(|&id| {
                self.treasures
                    .iter()
                    .find(|t| t.kind == 1 && u32::from(t.id) == id)
                    .copied()
            })
            .collect();
        Fired {
            event: entry.event,
            flag,
            gifts,
        }
    }

    /// FUN_1403a5920: the room's command-layout digit, arif row byte +0x34
    /// (0 outside the table).
    pub fn command_variant(&self, world: u8, area: u8) -> u8 {
        command_variant(&self.arif, world, area)
    }

    /// FUN_1403a5a80: the room's glow, arif row flag bit 4.
    pub fn glow(&self, world: u8, area: u8) -> bool {
        glow_flag(&self.arif, world, area)
    }

    /// FUN_1403a5ad0: arif row flag bit 1, which moves the room's player
    /// camera to the second table row (follow_camera::area_row).
    pub fn camera_row_flag(&self, world: u8, area: u8) -> bool {
        arif_row(&self.arif, world, area).is_some_and(|row| row[0] >> 1 & 1 != 0)
    }

    /// FUN_140153ee0's file for a room: `<world><n>command.2dd`, or the
    /// world-independent `zz0command.2dd` when the Config's command menu
    /// is the default one (FUN_1402e5380: save config bit 6).
    pub fn command_layout(&self, world: u8, area: u8, language: &str, default: bool) -> String {
        command_layout(
            progress::WORLDS
                .get(world as usize)
                .copied()
                .unwrap_or("zz"),
            self.command_variant(world, area),
            language,
            default,
        )
    }

    /// The installed copy of `name`, and the source to read it from.
    pub fn find(&self, name: &str) -> Option<(data::path_lookup::Found, &ProbeSource)> {
        Some((self.library.find(name)?, &self.source))
    }

    /// The BGM pair of a room: the ARD override, else the arif row's pair
    /// for the world's set index (FUN_1403a5960; bgm-input §A4).
    fn bgm_pair(&self, world: u8, area: u8, ard: Option<[u16; 2]>) -> [u16; 2] {
        if let Some(p) = ard {
            return p;
        }
        let word = |o: usize| {
            self.arif
                .get(o..o + 2)
                .map(|b| u16::from_le_bytes([b[0], b[1]]))
        };
        let (count, off) = (word(8 + world as usize * 4), word(10 + world as usize * 4));
        let (Some(count), Some(off)) = (count, off) else {
            return [0, 0];
        };
        if area as u16 >= count {
            return [0, 0];
        }
        let set = self.progress.arif_set[world as usize].max(0) as usize;
        let at = off as usize + area as usize * 0x40 + 0x10 + set.min(7) * 4;
        match (word(at), word(at + 2)) {
            (Some(f), Some(b)) => [f, b],
            _ => [0, 0],
        }
    }

    fn music_change(&mut self, world: u8, area: u8, ard: Option<[u16; 2]>) -> MusicChange {
        let pair = self.bgm_pair(world, area, ard);
        let mut change = MusicChange::default();
        for k in 0..2 {
            let before = self.last_pair.map(|p| p[k]);
            if before == Some(pair[k]) {
                continue;
            }
            change.slots[k] = Some(if pair[k] == 0 {
                None
            } else {
                self.library
                    .read(&format!("bgm/music{:03}.win32.scd", pair[k]))
                    .ok()
            });
        }
        self.last_pair = Some(pair);
        change.pair = pair;
        change
    }

    /// The place name of an area (place.bin of its world).
    pub fn place_name(&self, world: u8, area: u8) -> Option<&Vec<u8>> {
        self.place_names.get(&(world, area))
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

    /// FUN_1403f0560: destinations currently story-blocked ('dsa').
    pub fn blocked_destinations(&self) -> Vec<(u8, u8)> {
        self.progress.blocked_destinations()
    }

    /// FUN_1403f0470 → FUN_1403ad9a0: the disable-reason message of a
    /// blocked destination; a word with no message falls back to sys 0xadc.
    pub fn blocked_text(&mut self, world: u8, area: u8) -> Option<Vec<u8>> {
        let word = self.progress.blocked(world, area)?;
        if let Some(t) = self.reasons.get(&word) {
            return Some(t.clone());
        }
        let sys = self.library.find("msg/us/sys.bar")?;
        let texts = hud::load_messages_optional(
            &self.source,
            sys.index,
            sys.ordinal,
            sys.name_hash,
            &[word as u32, 0xadc],
        )
        .ok()?;
        let text = texts.into_iter().flatten().next()?;
        self.reasons.insert(word, text.clone());
        Some(text)
    }

    /// The text language directory the area's files are read from.
    pub fn language(&self) -> &'static str {
        self.language
    }

    /// The (index, ordinal, hash) of an installed file for the HUD loaders.
    pub fn locate(&self, name: &str) -> Option<(String, usize, [u8; 16])> {
        self.library
            .find(name)
            .map(|f| (f.index.to_owned(), f.ordinal, f.name_hash))
    }

    /// Loads the townsperson kinds of `spawns` not loaded yet, on several
    /// threads (each with its own library), and registers them in the order
    /// they are first met. Returns the load errors by object id.
    fn load_kinds<'a>(&mut self, spawns: impl Iterator<Item = &'a Spawn>) -> HashMap<u32, String> {
        let mut missing: Vec<u32> = Vec::new();
        for s in spawns {
            let id = s.entity.object;
            if let Some(&oi) = self.object_index.get(&id)
                && self.objects[oi].object_type == 15
                && !self.kind_index.contains_key(&id)
                && !missing.contains(&id)
            {
                missing.push(id);
            }
        }
        let (source, objects, object_index) = (&self.source, &self.objects, &self.object_index);
        let loaded: Vec<std::result::Result<NpcKind, String>> = std::thread::scope(|scope| {
            let threads: Vec<_> = missing
                .iter()
                .map(|id| {
                    let object = &objects[object_index[id]];
                    scope.spawn(move || {
                        let mut library = Library::open(source).map_err(|e| e.to_string())?;
                        NpcKind::load(source, &mut library, object).map_err(|e| e.to_string())
                    })
                })
                .collect();
            threads
                .into_iter()
                .map(|t| t.join().expect("townsperson thread"))
                .collect()
        });
        let mut failed = HashMap::new();
        for (id, kind) in missing.into_iter().zip(loaded) {
            match kind {
                Ok(kind) => {
                    self.kind_programs.push(kind.program);
                    self.kinds.push(kind);
                    self.kind_index
                        .insert(id, self.kind_base + self.kinds.len() - 1);
                }
                Err(e) => {
                    failed.insert(id, e);
                }
            }
        }
        failed
    }

    #[allow(clippy::type_complexity)]
    fn townspeople(
        &mut self,
        code: &str,
        area: u8,
        state: &Area,
        spawns: &[Spawn],
        types: &HashMap<u32, u8>,
    ) -> (
        Vec<FieldNpc>,
        Vec<Deferred>,
        HashMap<u16, Vec<Op>>,
        HashMap<u32, Vec<u8>>,
    ) {
        let zone = state.zone_spawns(|id| types.get(&id).copied());
        let failed = self.load_kinds(spawns.iter().chain(&zone));
        // A townsperson whose kind did not load is left out (reported once
        // per spawn, as before).
        let kind_of = |this: &Self, s: &Spawn| -> Option<usize> {
            let &oi = this.object_index.get(&s.entity.object)?;
            if this.objects[oi].object_type != 15 {
                return None;
            }
            let kind = this.kind_index.get(&s.entity.object).copied();
            if kind.is_none()
                && let Some(e) = failed.get(&s.entity.object)
            {
                eprintln!("NPC {} not loaded: {e}", s.entity.object);
            }
            kind
        };
        let mut random = Lcg(0x4b1d_0000 ^ (area as u32) << 8 ^ 0x2545);
        let mut npcs = Vec::new();
        for (i, s) in spawns.iter().enumerate() {
            let Some(kind) = kind_of(self, s) else {
                continue;
            };
            npcs.push(build_npc(
                state,
                kind,
                s,
                i,
                self.kind_programs[kind],
                &mut random,
            ));
        }
        let mut deferred = Vec::new();
        for s in zone {
            let Some(kind) = kind_of(self, &s) else {
                continue;
            };
            deferred.push(Deferred {
                spawn: s,
                kind,
                npc: None,
                away: 0,
            });
        }
        // Talk scripts: libretto-<world>.bar type-2 entry (kh2_first #474 for
        // tt): {u32 3, i32 count, count × {u16 talk, u16 kind, u32 offset}}.
        let mut scripts = HashMap::new();
        if let Ok(bytes) = self.library.read(&format!("libretto-{code}.bar"))
            && let Ok(table) = bar::read_bar(&bytes)
            && let Some(e) = table.entries.iter().find(|e| e.entry_type == 2)
            && let Some(entry) = bytes.get(e.offset as usize..e.offset as usize + e.size as usize)
            && entry.len() >= 8
        {
            let count = i32::from_le_bytes(entry[4..8].try_into().unwrap()).max(0) as usize;
            for r in 0..count {
                let Some(rec) = entry.get(8 + r * 8..16 + r * 8) else {
                    break;
                };
                let id = u16::from_le_bytes([rec[0], rec[1]]);
                let off = u32::from_le_bytes(rec[4..8].try_into().unwrap()) as usize;
                let wanted = npcs.iter().any(|n| n.talk == id)
                    || deferred.iter().any(|d| d.spawn.entity.talk == id);
                if wanted && let Some(script) = entry.get(off..) {
                    scripts.insert(id, dialogue::read_script(script));
                }
            }
        }
        let mut ids: Vec<u32> = scripts
            .values()
            .flatten()
            .filter_map(|op| match op {
                Op::Message(id) => Some(*id),
                _ => None,
            })
            .collect();
        ids.sort_unstable();
        ids.dedup();
        let mut lines = HashMap::new();
        if let (false, Some((index, ordinal, hash))) = (
            ids.is_empty(),
            self.locate(&format!("msg/{}/{code}.bar", self.language)),
        ) && let Ok(texts) =
            hud::load_messages_optional(&self.source, &index, ordinal, hash, &ids)
        {
            for (id, text) in ids.iter().zip(texts) {
                if let Some(t) = text {
                    lines.insert(*id, t);
                }
            }
        }
        (npcs, deferred, scripts, lines)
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
fn map_pax(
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

pub struct MapWorld {
    world: collision::World,
    /// Floor normal from the previous tick (obj+0x768 is −normal), (0, −1,
    /// 0) engine-side without a floor.
    floor_normal: std::sync::Mutex<[f32; 3]>,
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
    riding: std::sync::Mutex<Option<(u64, usize)>>,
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
            floor_normal: std::sync::Mutex::new(FLOOR_NONE.0),
            floor_ground: std::sync::atomic::AtomicU8::new(FLOOR_NONE.1),
            colliders: std::sync::Mutex::new(Vec::new()),
            ride_log: Box::default(),
            last_floor: std::sync::atomic::AtomicU32::new(u32::MAX),
        }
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
        let mut list = self.colliders.lock().expect("colliders");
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
        let mut list = self.colliders.lock().expect("colliders");
        for c in list.iter_mut().filter(|c| c.owner == owner) {
            c.lets_riders_off = lets_off;
        }
    }

    /// FUN_1403bab20's side of the ridden `owner`: it lets riders step off
    /// its meshes' edges. An owner with no meshes left lets them off.
    pub fn lets_riders_off(&self, owner: u64) -> bool {
        self.colliders
            .lock()
            .expect("colliders")
            .iter()
            .find(|c| c.owner == owner)
            .is_none_or(|c| c.lets_riders_off)
    }

    /// FUN_140409de0: the meshes of objects `keep` refuses leave the solve.
    pub fn retain_colliders(&self, keep: impl Fn(u64) -> bool) {
        self.colliders
            .lock()
            .expect("colliders")
            .retain(|c| keep(c.owner));
    }

    /// FUN_14040a380: each mesh of `owner` takes the engine matrix its bone
    /// code gives (`place`, None leaves it where it was).
    pub fn place_colliders(&self, owner: u64, place: impl Fn(i32) -> Option<[f32; 16]>) {
        let mut list = self.colliders.lock().expect("colliders");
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
        let mut list = self.colliders.lock().expect("colliders");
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

    /// `obj_clear_occ` (FUN_14042c500): the object no longer has meshes.
    pub fn clear_colliders(&self, owner: u64) {
        self.retain_colliders(|o| o != owner);
    }

    /// For each of `owner`'s meshes, the share of its polygons that face up
    /// (a walkable floor) as it stands now.
    pub fn collider_floors(&self, owner: u64) -> Vec<f32> {
        let list = self.colliders.lock().expect("colliders");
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

    /// [Tour aid] The centre of `owner`'s largest floor polygon (one that
    /// faces up) as its meshes stand now, scene side: where a tour drops a
    /// body to ride it.
    pub fn collider_floor_point(&self, owner: u64) -> Option<[f32; 3]> {
        let list = self.colliders.lock().expect("colliders");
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
        *self.ride_log.riding.lock().expect("riding")
    }
    pub fn set_riding(&self, riding: Option<(u64, usize)>) {
        *self.ride_log.riding.lock().expect("riding") = riding;
    }

    /// An object's collider id, if it has meshes.
    pub fn collider_id(&self, owner: u64) -> Option<u32> {
        self.colliders
            .lock()
            .expect("colliders")
            .iter()
            .find(|c| c.owner == owner)
            .map(|c| c.id)
    }

    /// FUN_14040a0a0 for Sora: when his last move left him on an object's
    /// mesh, where that mesh's last placement carries a point at `at`
    /// (scene) and by how much it turns his heading (scene yaw).
    pub fn ride(&self, at: Vec3) -> Option<(Vec3, f32)> {
        let riding = (*self.ride_log.riding.lock().expect("riding"))?;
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
        let normal = *self.floor_normal.lock().expect("floor normal");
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
        let list = self.colliders.lock().expect("colliders");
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
        let normal = std::mem::replace(
            &mut *self.floor_normal.lock().expect("floor normal"),
            state.0,
        );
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
        let list = self.colliders.lock().expect("colliders");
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
        let normal = *self.floor_normal.lock().expect("floor normal");
        let m = self.body_move_riding(&SORA_BODY, at, [0.; 3], false, normal, None, ([0.; 3], 0.));
        self.set_riding(m.floor_mesh);
        m.position
    }
}

impl MapWorld {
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
            let n = *self.floor_normal.lock().expect("floor normal");
            d = collision::project_on_floor(d, [-n[0], -n[1], -n[2]]);
        }
        // FUN_1403b9090 sets CB+0x84 to DAT_14074b064 while obj+0x9d8 holds
        // a ridden object, else 0.
        let ridden = *self.ride_log.riding.lock().expect("riding");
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
        *self.ride_log.solve.lock().expect("ride solve") = ridden.map(|_| RideSolve {
            start,
            end: engine(s.position),
            moved,
            lets_off,
            refused,
            no_floor: s.no_floor,
        });
        *self.ride_log.riding.lock().expect("riding") = riding;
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
        *self.floor_normal.lock().expect("floor normal") = floor.normal;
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

/// What the area asks the field to do this tick.
pub fn requests(
    area: &mut Area,
    probe: &PlayerProbe,
    blocked: impl Fn(u8, u8) -> bool,
) -> Vec<Request> {
    area.tick(probe, false, blocked)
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

#[cfg(test)]
mod signal_tests {
    use super::*;

    fn entry(signal: i32, spawn_id: i32, jump: [i16; 6]) -> EventEntry {
        EventEntry {
            signal,
            spawn_id,
            jump: Some(jump),
            ..Default::default()
        }
    }

    #[test]
    fn a_signal_finds_its_jump() {
        let mut areas = vec![Vec::new(); 5];
        areas[4] = vec![(0x78, 26)];
        let events = [
            entry(11, -1, [1, 9, 0, 6, 0, 1]),
            entry(15, -1, [4, 4, 0, 0, 0, -1]),
            entry(161, -1, [2, 4, 0, 3, 0x78, 1]),
            entry(60, -1, [1, 17, 0, 50, 0, 1]),
            entry(60, -1, [1, 17, 5, 55, 0, 1]),
            entry(60, 0, [1, 17, 8, 50, 0, 1]),
            entry(61, 25, [1, 17, 8, 50, 0, 1]),
            entry(62, -1, [1, 17, 0, 50, 0, 1]),
            entry(62, -1, [1, 17, 5, 55, 0, 1]),
        ];
        let field = |world, area, entrance, programs| SignalJump::Field {
            world,
            area,
            entrance,
            programs,
        };
        assert_eq!(
            signal_jump(&events, &areas, 11),
            Some(field(9, 0, 6, [-1; 3]))
        );
        assert_eq!(
            signal_jump(&events, &areas, 15),
            Some(SignalJump::WorldMap(4))
        );
        assert_eq!(
            signal_jump(&events, &areas, 161),
            Some(field(4, 26, 3, [0x78; 3]))
        );
        // The entry for no spawn wins over those for any.
        assert_eq!(
            signal_jump(&events, &areas, 60),
            Some(field(17, 8, 50, [-1; 3]))
        );
        // Of those for any, the last.
        assert_eq!(
            signal_jump(&events, &areas, 62),
            Some(field(17, 5, 55, [-1; 3]))
        );
        // An entry tied to another spawn does not answer.
        assert_eq!(signal_jump(&events, &areas, 61), None);
        assert_eq!(signal_jump(&events, &areas, 9), None);
    }

    #[test]
    fn the_redirect_lands_on_program_0x7a() {
        let mut areas = vec![Vec::new(); 3];
        areas[2] = vec![(0x40, 3), (0x7a, 9)];
        assert_eq!(
            redirect_target(&areas),
            Some(SignalJump::Field {
                world: 2,
                area: 9,
                entrance: 0,
                programs: [0x7a; 3],
            })
        );
        assert_eq!(redirect_target(&areas[..2]), None);
    }
}

#[cfg(test)]
mod command_layout_tests {
    use super::*;

    #[test]
    fn the_layout_follows_the_arif_digit() {
        // Two worlds: world 0 with one area, world 1 with two (the second
        // area's digit 5).
        let mut arif = vec![1, 0, 0, 0, 2, 0, 0, 0];
        arif.extend([1, 0, 16, 0, 2, 0, 80, 0]);
        arif.resize(16 + 3 * 0x40, 0);
        arif[80 + 0x40 + 0x34] = 5;
        assert_eq!(command_variant(&arif, 1, 1), 5);
        assert_eq!(command_variant(&arif, 1, 0), 0);
        // Outside the table: 0.
        assert_eq!(command_variant(&arif, 1, 2), 0);
        assert_eq!(command_variant(&arif, 7, 0), 0);
        // The flag word's bit 4 turns the room's glow on.
        arif[80 + 0x40] = 0x10;
        assert!(glow_flag(&arif, 1, 1));
        assert!(!glow_flag(&arif, 1, 0));
        assert!(!glow_flag(&arif, 7, 0));
        assert_eq!(
            command_layout("tt", 5, "us", false),
            "field2d/us/tt5command.2dd"
        );
        assert_eq!(
            command_layout("tt", 5, "fr", true),
            "field2d/fr/zz0command.2dd"
        );
    }

    #[test]
    fn the_rooms_set_their_near_plane_far_plane_and_sky_scale() {
        // Twilight Town: 4 everywhere but tt04, tt05 and tt14.
        assert_eq!(near_plane(2, 8), 4.);
        assert_eq!(near_plane(2, 4), 8.);
        assert_eq!(near_plane(2, 14), 8.);
        // 3001 leaves the floor unset: the camera's own near plane.
        assert_eq!(near_plane(3, 1), CAMERA_NEAR);
        assert_eq!(near_plane(4, 1), 20.);
        assert_eq!(near_plane(18, 10), 8.);
        assert_eq!(near_plane(18, 17), 16.);
        assert_eq!(far_plane(4, 1), 200_000.);
        assert_eq!(far_plane(2, 8), FAR_PLANE);
        assert_eq!(sky_scale(2, 14), 0.01);
        assert_eq!(sky_scale(2, 8), 1.);
    }
}

#[cfg(test)]
mod ride_tests {
    use super::*;
    use data::room_collision::{CollisionMesh, Node, Polygon, RoomCollision};

    /// A generated 2000-square floor at y = 0 (engine frame, Y down).
    fn floor() -> collision::World {
        let v = |x: f32, z: f32| [x, 0., z, 1.].map(f32::to_bits);
        let c = RoomCollision {
            version: 1,
            depth: 0,
            kind: 0,
            table_spans: [[0; 2]; 8],
            nodes: vec![Node {
                children: [-1; 8],
                bounds: [-2000, -2000, -2000, 2000, 2000, 2000],
                mesh_range: [0, 1],
            }],
            meshes: vec![CollisionMesh {
                bounds: [-1000, -10, -1000, 1000, 10, 1000],
                polygon_range: [0, 1],
                visibility: 0,
                group: 0,
                padding: 0,
            }],
            polygons: vec![Polygon {
                ground: 3,
                floor_level: 0,
                vertices: [0, 1, 2, 3],
                plane: 0,
                bounding_box: -1,
                attribute: 0,
            }],
            vertex_bits: vec![
                v(-1000., -1000.),
                v(1000., -1000.),
                v(1000., 1000.),
                v(-1000., 1000.),
            ],
            plane_bits: vec![[0., -1., 0., 0.].map(f32::to_bits)],
            bounding_boxes: vec![],
            attributes: vec![0x11],
        };
        collision::World::new(&c, !0).unwrap()
    }

    /// A translation in the engine's row-vector form.
    fn moved(x: f32, y: f32, z: f32) -> [f32; 16] {
        [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., x, y, z, 1.]
    }

    const BODY: Body = Body {
        radius: 90.,
        height: 90.,
        offset: 115.,
        mode: 1,
        class: 0,
    };

    #[test]
    fn a_body_on_an_object_mesh_names_it_and_rides_its_move() {
        // The map's floor at scene y = 0; object 9's mesh, a copy raised to
        // scene y = 200.
        let map = MapWorld::new(floor());
        map.add_colliders(9, false, vec![(0, floor())]);
        map.place_colliders(9, |_| Some(moved(0., -200., 0.)));
        // FUN_1403b9090 -> FUN_140409e70: a grounded move that ends on the
        // mesh names it (CB+0x78).
        let m = map.body_move_riding(
            &BODY,
            [0., 200., 0.],
            [5., 0., 0.],
            false,
            [0., -1., 0.],
            None,
            ([0.; 3], 0.),
        );
        assert_eq!(m.floor_mesh, Some((9, 0)));
        assert!((m.position[1] - 200.).abs() < 1e-3, "{m:?}");
        // The map's own floor names none.
        let m = map.body_move_riding(
            &BODY,
            [0., 0., 0.],
            [5., 0., 0.],
            false,
            [0., -1., 0.],
            None,
            ([0.; 3], 0.),
        );
        assert!(!m.no_floor && m.floor_mesh.is_none(), "{m:?}");
        // FUN_14040a0a0: the mesh moves 10 along x; a rider is carried by
        // the change, with no turn, and held to the edges until the owner
        // lets it off.
        map.place_colliders(9, |_| Some(moved(10., -200., 0.)));
        let (carry, turn, lets_off) = map.ride_on((9, 0), [5., 200., 0.]).expect("placed");
        assert!(
            (carry[0] - 10.).abs() < 1e-3 && carry[1].abs() < 1e-3,
            "{carry:?}"
        );
        assert!(turn.abs() < 1e-6 && !lets_off);
        map.set_lets_riders_off(9, true);
        assert!(map.ride_on((9, 0), [5., 200., 0.]).unwrap().2);
        assert_eq!(map.ride_on((9, 1), [5., 200., 0.]), None);
        // The carry joins the move after the floor projection, with the
        // CB+0x84 snap.
        let m = map.body_move_riding(
            &BODY,
            [5., 200., 0.],
            [0.; 3],
            false,
            [0., -1., 0.],
            None,
            (carry, enemy::env::RIDE_SNAP),
        );
        assert!((m.position[0] - 15.).abs() < 1e-3, "{m:?}");
        assert_eq!(m.floor_mesh, Some((9, 0)));
    }

    const PLAYER_BODY: player::Body = player::Body {
        radius: 90.,
        height: 90.,
        step: 30.,
    };

    /// Sora (or a member) steps onto object 9's mesh, raised to scene
    /// y = 200, through the player solver; the solver then names it.
    fn standing_on_the_mesh(at: [f32; 3]) -> MapWorld {
        use player::World as _;
        let map = MapWorld::new(floor());
        map.add_colliders(9, false, vec![(0, floor())]);
        map.place_colliders(9, |_| Some(moved(0., -200., 0.)));
        let body = PLAYER_BODY;
        let m = map.collide(at, [1., 0., 0.], false, &body);
        assert!(m.on_floor && (m.position[1] - 200.).abs() < 1e-3, "{m:?}");
        assert_eq!(map.riding(), Some((9, 0)));
        map
    }

    #[test]
    fn a_rising_mesh_carries_a_standing_rider_up() {
        use player::World as _;
        let map = standing_on_the_mesh([0., 200., 0.]);
        // The mesh rises 20 (scene): FUN_14040a0a0's carry is straight up,
        // and FUN_1403b9090 adds it after the floor projection, so a rider
        // with no move of its own goes up with it.
        map.place_colliders(9, |_| Some(moved(0., -220., 0.)));
        let (carry, _) = map.ride(Vec3::new(1., 200., 0.)).expect("riding");
        assert!(
            carry.x.abs() < 1e-3 && (carry.y - 20.).abs() < 1e-3,
            "{carry:?}"
        );
        let body = PLAYER_BODY;
        let m = map.collide_riding(
            [1., 200., 0.],
            [0.; 3],
            carry.to_array(),
            false,
            false,
            &body,
        );
        assert!(m.on_floor && (m.position[1] - 220.).abs() < 1e-3, "{m:?}");
        assert_eq!(map.riding(), Some((9, 0)));
    }

    #[test]
    fn a_rider_is_held_at_the_mesh_edge_unless_its_owner_lets_it_off() {
        use player::World as _;
        let body = PLAYER_BODY;
        // FUN_1403bab20: the owner has neither range 0x26 nor the type-13
        // bit, so the move toward the edge at x = 1000, probed 18 further
        // (0.2 x 90), finds no floor and only the (zero) ride is kept.
        let map = standing_on_the_mesh([960., 200., 0.]);
        let m = map.collide_riding(
            [961., 200., 0.],
            [40., 0., 0.],
            [0.; 3],
            false,
            false,
            &body,
        );
        assert!(m.on_floor && (m.position[0] - 961.).abs() < 1e-3, "{m:?}");
        assert_eq!(map.riding(), Some((9, 0)));
        // A short step that keeps the probe on the mesh is not refused.
        let m = map.collide_riding(
            [961., 200., 0.],
            [10., 0., 0.],
            [0.; 3],
            false,
            false,
            &body,
        );
        assert!((m.position[0] - 971.).abs() < 1e-3, "{m:?}");
        // An owner that lets riders off: the same move walks off the edge.
        let map = standing_on_the_mesh([960., 200., 0.]);
        map.set_lets_riders_off(9, true);
        let m = map.collide_riding(
            [961., 200., 0.],
            [40., 0., 0.],
            [0.; 3],
            false,
            false,
            &body,
        );
        assert!(!m.on_floor && m.position[0] > 1000., "{m:?}");
        assert!(!player::World::last_edge_refused(&map));
        // The body's own refusal (range 0x1d, a knock-slide) holds it at an
        // edge whatever it stands on: here the owner lets riders off.
        let m = map.collide_riding([961., 200., 0.], [40., 0., 0.], [0.; 3], false, true, &body);
        assert!(m.on_floor && (m.position[0] - 961.).abs() < 1e-3, "{m:?}");
        assert!(player::World::last_edge_refused(&map));
    }

    #[test]
    fn a_body_that_refuses_edges_stops_at_the_map_edge_too() {
        use player::World as _;
        // No object at all: the map's 2000-square floor ends at x = 1000.
        let map = MapWorld::new(floor());
        let body = PLAYER_BODY;
        let start = [961., 0., 0.];
        let walk = map.collide_riding(start, [40., 0., 0.], [0.; 3], false, false, &body);
        assert!(!walk.on_floor, "{walk:?}");
        let held = map.collide_riding(start, [40., 0., 0.], [0.; 3], false, true, &body);
        assert!(
            held.on_floor && (held.position[0] - 961.).abs() < 1e-3,
            "{held:?}"
        );
        assert!(map.last_edge_refused());
    }
}
