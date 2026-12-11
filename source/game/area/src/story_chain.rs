//! [Rewrite] The story as the installed data lays it out: a walk from New
//! Game's start (tt01, programs 52, `main::story`) through the area entries,
//! with the game's own flag store (`Progress`, FUN_14039afc0) and area script
//! interpreter (`script::run`, FUN_1403a2170).
//!
//! At each place the arrival raises signal 0 (FUN_140152cd0): the entry it
//! picks (FUN_1403f60d0) fires (FUN_1403f61a0: its flag with its script, its
//! menu flag), its event is noted and its jump is followed (FUN_1403a4bd0,
//! with FUN_1403a46e0's redirects). An entry with no jump gives the field
//! back and raises 0x4c (FUN_1403ac000).
//!
//! When nothing fires on arrival the walk stands in for the player, in this
//! order: an entry of this place waiting on another signal (a talk choice, a
//! mission's end, a window's close: the walk raises it), another area of the
//! world whose arrival fires (the player walks there), an entry of another
//! area waiting on a signal, then the world map with no guess: a flagged
//! entry still waiting in the world being left, a world whose default
//! landing (FUN_1403e4190) or another of its areas fires on arrival, or a
//! world with an entry waiting on a signal, and then a Coliseum cup its
//! screen offers (won at once). Only when none of that fires
//! does it guess: the world's first unset flag after which an arrival fires
//! (a script's own write), then a world whose first unset flag opens one.
//! Leaving for the map raises WORLD_EXIT first. Worlds go unvisited first,
//! and once The World That Never Was is open, Twilight Town and eh last.
//! After the ending the walk goes on from the clear save (FUN_14039ac40's
//! flags and place) and guesses nothing; when it is stuck there the
//! player levels the Drive forms and summons to the top (the last Paradox
//! cups). Those choices are the walk's,
//! lowest flag first; the game's order comes from the player. The walk is a
//! development aid (the census example, the F3 Story chain page), not a
//! game rule.
use crate::progress::{self, Progress};
use crate::script::{self, AreaSetup, EventEntry, Location, ScriptRandom};
use crate::world_state::{self, WorldTables};
use data::journal_table::Treasure;
use std::collections::{HashMap, HashSet};

/// New Game's first place: tt01, entrance 0, programs 52 (DAT_14074d238).
pub const START: (u8, u8, u8, i16) = (2, 1, 0, 52);

/// TT's START_1. Its script sets SCENARIO_1_OPEN (0x815) and every world's
/// INIT flag, and each INIT script writes its world's first area programs
/// (Space Paranoids' INIT 0x442d puts the Pit Cell, tr01, on map program 2,
/// the one that places the energy core's Investigate, command 264 -> signal
/// 9). A save the installed game wrote during the prologue holds START_1,
/// SCENARIO_1_OPEN and all the INIT flags, with tr01's programs [2, 0, 1].
/// [I: where the executable sets it after New Game's blank image
/// (FUN_1401523a0) is not traced; no flag script, area op 0x19, entry or
/// link record names it except 0x815's, so the new game takes it here.]
pub const START_FLAG: u32 = 0x800;

/// The story state a new game has before its first area: START_1 with its
/// scripts ([`START_FLAG`]).
pub fn new_game_flags(progress: &mut Progress) {
    if !progress.test(START_FLAG) {
        progress.set(START_FLAG);
    }
}

/// eh's START (0x4800): its script opens Twilight Town's last part.
const FINAL_WORLD_OPEN: u32 = 0x4800;
/// The worlds of the story's last chain: Twilight Town and eh.
const FINAL_CHAIN: [u8; 2] = [2, 18];

/// The areas a world can have in the program table.
const AREAS: u8 = progress::AREAS_PER_WORLD as u8;

/// An area's three script groups (ARD type-13 entries "map", "btl", "evt").
pub type AreaScripts = [Option<Vec<u8>>; 3];

/// Where the walk reads areas from and places program jumps.
pub trait Source {
    /// The area's script groups; None when the world has no such area.
    fn scripts(&mut self, world: u8, area: u8) -> Option<&AreaScripts>;
    /// 07localset's `{program, area}` table per world.
    fn program_areas(&self) -> &[Vec<(u16, u16)>];
    /// 03system's `trsr` rows: the chests and the event gifts. Without them
    /// the walk gains no item, and the Torn Pages and Atlantica stay shut.
    fn treasures(&self) -> &[Treasure] {
        &[]
    }
    /// A file of the install (`msn/us/<name>.bar`, `00battle.bin`): the
    /// walk reads the missions' bonus levels through it. None: no bonus.
    fn file(&mut self, _name: &str) -> Option<Vec<u8>> {
        None
    }
}

/// A mission's bonus level: its record (BAR type 2) +0x0d, which
/// `trap_mission_dead_boss` (FUN_1404334d0) grants through FUN_1403edca0.
pub fn mission_bonus(bar_bytes: &[u8]) -> Option<u8> {
    let table = data::bar::read_bar(bar_bytes).ok()?;
    let e = table.entries.iter().find(|e| e.entry_type == 2)?;
    bar_bytes.get(e.offset as usize + 0xd).copied()
}

/// What bonus `id` gives Sora: his rows (character 1) of 00battle `bons`
/// (FUN_1403edf90): the Drive bars (+4) and the items of its two ability
/// slots (+8, +0xa), which FUN_1403edf90 hands to FUN_1403c3f00 like any
/// item: the magic elements Atlantica counts come this way.
pub fn bonus_gains(battle: &[u8], id: u8) -> (u8, Vec<u16>) {
    let Some(bons) = data::bar::read_bar(battle).ok().and_then(|t| {
        let e = t.entries.iter().find(|e| e.name_bytes == *b"bons")?;
        battle.get(e.offset as usize..e.offset as usize + e.size as usize)
    }) else {
        return (0, Vec::new());
    };
    let rows = data::battle_tables::bonus_rows(bons, id).unwrap_or_default();
    let sora = rows.iter().filter(|r| r.character == 1);
    (
        sora.clone().map(|r| r.drive).sum(),
        sora.flat_map(|r| r.abilities).filter(|&a| a != 0).collect(),
    )
}

/// The Drive gauge stops at nine bars (FUN_1403edf90).
const DRIVE_BARS_MAX: u8 = 9;

/// A won mission's bonus level, once: Sora's Drive maximum grows by its
/// rows (save+0x352a), and FUN_1403edca0 runs FUN_14039a9c0 (Atlantica).
/// [walk: a mission counts as won when the walk raises its MISSION_COMPLETE
/// or MISSION_DEADBOSS.]
fn take_bonus(
    source: &mut impl Source,
    progress: &mut Progress,
    bonuses: &mut HashSet<u8>,
    battle: &mut Option<Option<Vec<u8>>>,
    missions: &[(u32, String)],
) {
    for (_, name) in missions {
        let Some(id) = source
            .file(&format!("msn/us/{name}.bar"))
            .and_then(|b| mission_bonus(&b))
            .filter(|&id| id != 0)
        else {
            continue;
        };
        if !bonuses.insert(id) {
            continue;
        }
        let battle = battle.get_or_insert_with(|| source.file("00battle.bin"));
        let (bars, items) = battle
            .as_deref()
            .map_or((0, Vec::new()), |b| bonus_gains(b, id));
        let h = &mut progress.holdings;
        h.drive_max = h.drive_max.saturating_add(bars).min(DRIVE_BARS_MAX);
        for item in items.into_iter().filter(|i| CHECKED_ITEMS.contains(i)) {
            progress.gain_item(item);
        }
        progress.check_atlantica();
    }
}

/// The items the flag checks read (`Progress::set`'s tail): Atlantica's
/// 0x17 and 0x57 (FUN_14039a9c0) and the Torn Page 0x20 (FUN_14039aa80).
const CHECKED_ITEMS: [u16; 3] = [0x17, 0x20, 0x57];

/// The checked items a hop gives: an event gift row (`trsr` kind 1) the
/// fired entry names (FUN_1403a1a60), and every chest row (kind 0) of a
/// world the walk has been to once its flag is set (0: always) [walk: the
/// player opens it then]. Each row once.
fn take_treasures(
    progress: &mut Progress,
    treasures: &[Treasure],
    taken: &mut HashSet<u16>,
    gifts: &[u32],
    worlds_seen: &[u8],
) {
    for t in treasures {
        if !CHECKED_ITEMS.contains(&t.item) || taken.contains(&t.id) {
            continue;
        }
        let now = match t.kind {
            1 => gifts.contains(&u32::from(t.id)),
            0 => {
                worlds_seen.contains(&t.game_world)
                    && (t.flag == 0 || progress.test(u32::from(t.flag)))
            }
            _ => false,
        };
        if now {
            taken.insert(t.id);
            progress.gain_item(t.item);
        }
    }
}

/// How the walk reached an entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reach {
    /// The arrival's signal 0, or 0x4c after an event that gave the field back.
    Arrival(i32),
    /// The player walked to this area of the world.
    Walk,
    /// The walk raised the entry's signal (`signal`, `arg`).
    Raised(i32, i32),
    /// The walk set this flag first (no entry sets it on the way the walk
    /// took), then walked here.
    ScriptFlag(u32),
    /// The world map, to this world's landing.
    WorldMap,
    /// The world map after the walk set this flag, which opened the landing.
    LandingFlag(u32),
}

/// One fired entry.
#[derive(Clone, Debug)]
pub struct Hop {
    pub world: u8,
    pub area: u8,
    pub entrance: u8,
    /// The programs a load of the place asks for (−1: the table's).
    pub request: [i16; 3],
    /// The programs the area ran with.
    pub programs: [i16; 3],
    pub reach: Reach,
    pub flag: Option<i16>,
    /// The type-22 event name and mode.
    pub event: Option<(u32, i16)>,
    pub jump: Option<[i16; 6]>,
    /// Missions the area's programs start (op 0x15).
    pub missions: Vec<(u32, String)>,
}

impl Hop {
    /// The event's name ("101", "110a").
    pub fn event_name(&self) -> Option<String> {
        self.event.map(|(n, _)| {
            let b = n.to_le_bytes();
            let end = b.iter().position(|&c| c == 0).unwrap_or(4);
            String::from_utf8_lossy(&b[..end]).into_owned()
        })
    }
}

/// The walk's result.
#[derive(Clone, Debug, Default)]
pub struct Walk {
    pub hops: Vec<Hop>,
    /// Why it stopped ("nothing fires ...", "hop limit", ...).
    pub stop: String,
    /// The hops before the ending; the rest are played from the clear
    /// save's place with the clear's flags (`after_ending`).
    pub ending: Option<usize>,
}

/// The clear FUN_14039ac40 writes when the ending's screen opens: flags
/// 0x4848 and 0x4849, and the place "before the last battle", eh18
/// entrance 99, where a clear save starts.
const CLEAR_FLAGS: [u32; 2] = [0x4848, 0x4849];
const CLEAR_PLACE: (u8, u8, u8) = (0x12, 0x12, 99);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Place {
    world: u8,
    area: u8,
    entrance: u8,
    request: [i16; 3],
}

/// An entry is spent once fired at a place and program set. When nothing
/// else fires, one spent before the story last moved on (an entry flag set
/// for the first time) can fire again, as the player can take it again
/// (Merlin's book: the fourth chapter opens after the third, from the same
/// hb13 programs).
#[derive(Default)]
struct Spent {
    at: HashMap<(u8, u8, [i16; 3], usize), usize>,
    /// The story's step: the count of entry flags set for the first time
    /// (a flag two entries clear in turn, MISTERY_B_END and _LOSE, counts
    /// once).
    now: usize,
    ever: HashSet<u32>,
    /// Set when nothing unspent fires: an entry spent before `now` may fire.
    again: bool,
}

impl Spent {
    fn contains(&self, key: &(u8, u8, [i16; 3], usize)) -> bool {
        match self.at.get(key) {
            Some(&at) => !self.again || at == self.now,
            None => false,
        }
    }

    fn insert(&mut self, key: (u8, u8, [i16; 3], usize)) {
        self.at.insert(key, self.now);
    }
}

struct Flags<'a>(&'a Progress);
impl script::Game for Flags<'_> {
    fn flag_set(&self, flag: u32) -> bool {
        self.0.test(flag)
    }
}

/// FUN_140152be0's programs (the table's, `request` over it where not −1)
/// and the area scripts' run.
pub fn setup(
    source: &mut impl Source,
    progress: &Progress,
    world: u8,
    area: u8,
    entrance: u8,
    request: [i16; 3],
) -> Option<(AreaSetup, [i16; 3])> {
    let mut programs = progress.programs(world, area);
    for (p, r) in programs.iter_mut().zip(request) {
        if r != -1 {
            *p = r;
        }
    }
    let scripts = source.scripts(world, area)?;
    let refs = [0, 1, 2].map(|i| scripts[i].as_deref());
    let location = Location {
        world,
        area,
        entrance,
        programs,
    };
    let setup = script::run(
        &location,
        refs,
        &mut ScriptRandom::default(),
        &mut Flags(progress),
    )
    .ok()?;
    Some((setup, programs))
}

/// An entry still worth firing: its flag is unset, or it plays an event
/// and has no flag.
fn live(progress: &Progress, e: &EventEntry) -> bool {
    e.signal >= 0
        && (e.flag.is_some_and(|f| f >= 0 && !progress.test(f as u32))
            || e.event.is_some() && e.flag.is_none_or(|f| f < 0))
}

/// Entries waiting on a signal, lowest flag first; flagless ones (a job
/// board's rows, a minigame's choices) after every flagged one, and a
/// mission's failure (MISSION_FAILED) last: the player wins Day 4's first
/// Struggle match (406_END_L) before the walk tries losing it.
fn rank(e: &EventEntry) -> i32 {
    let failed = if e.signal == MISSION_FAILED {
        0x20000
    } else {
        0
    };
    failed
        + match e.flag {
            Some(f) if f >= 0 => i32::from(f),
            _ => 0x10000 + e.signal,
        }
}

/// MISSION_FAILED, the signal a lost mission raises.
const MISSION_FAILED: i32 = 8;

/// The Drive forms' and the summons' top level.
const TOP_LEVEL: u8 = 7;

/// Olympus Coliseum.
const COLISEUM: u8 = 6;

/// The Coliseum's cups, as the cup screens list them (`he_co`, then the
/// Paradox cups of `he_co2`; 0x1405bb040..0x1405bb230, the same tables as
/// `visual::world_menu::HE_CO`): the menu flag a cup's row needs and the
/// battle program its Yes jumps to (FUN_14030a3b0; entrance 1 for the
/// first round). The menu flags come from the world events (the first
/// three), the cups won and the Drive and summon levels (FUN_1403e66c0).
const CUPS: [(u32, u16); 8] = [
    (0x61, 0xbd),
    (0x69, 0xbe),
    (0x63, 0xbf),
    (0x64, 0xc0),
    (0x65, 0xc1),
    (0x6a, 0xc2),
    (0x67, 0xc3),
    (0x68, 0xc4),
];

/// The first cup the screen offers whose battle program has a flagged
/// entry left (its MISSION_COMPLETE: the cup's clear), as the walk raises it
/// in the arena. [walk: every round won in one go; the cup's record (the
/// rounds reached) is not kept.]
fn cup(source: &mut impl Source, progress: &Progress, spent: &Spent) -> Option<Pick> {
    CUPS.iter().find_map(|&(need, program)| {
        if !progress.world.menu_flag(need) {
            return None;
        }
        let t = world_state::resolve_program(source.program_areas(), COLISEUM, program)?;
        let to = Place {
            world: COLISEUM,
            area: t.area,
            entrance: 1,
            request: [program as i16; 3],
        };
        waiting(source, progress, spent, to, std::iter::once(to.area))
            .filter(|p| p.setup.events[p.index].flag.is_some_and(|f| f >= 0))
    })
}

/// The candidate entry the walk would fire next.
struct Pick {
    place: Place,
    setup: AreaSetup,
    programs: [i16; 3],
    index: usize,
    reach: Reach,
}

/// The arrival entry of `place` when it would fire.
fn arrival(
    source: &mut impl Source,
    progress: &Progress,
    spent: &Spent,
    place: Place,
) -> Option<(AreaSetup, [i16; 3], usize)> {
    let (s, p) = setup(
        source,
        progress,
        place.world,
        place.area,
        place.entrance,
        place.request,
    )?;
    let i = script::find_entry(&s.events, 0, 0)?;
    (!spent.contains(&(place.world, place.area, p, i)) && live(progress, &s.events[i]))
        .then_some((s, p, i))
}

/// The world's default landing (FUN_1403e4190) as a place.
fn landing(
    source: &impl Source,
    progress: &Progress,
    tables: &WorldTables,
    world: u8,
) -> Option<Place> {
    let t = progress.default_landing(tables, world);
    let (area, request) = match t.spawn {
        Some(p) if t.area == 0xff => {
            let r = world_state::resolve_program(source.program_areas(), world, p)?;
            (r.area, [p as i16; 3])
        }
        _ if t.area == 0xff => return None,
        _ => (t.area, [-1; 3]),
    };
    Some(Place {
        world,
        area,
        entrance: t.entrance,
        request,
    })
}

/// A waiting entry (signal above 0) of `areas` of the place's world.
/// WORLD_EXIT is not one: only leaving for the map raises it (`world_exit`).
fn waiting(
    source: &mut impl Source,
    progress: &Progress,
    spent: &Spent,
    place: Place,
    areas: impl Iterator<Item = u8>,
) -> Option<Pick> {
    let mut best: Option<(i32, Pick)> = None;
    for area in areas {
        let request = if area == place.area {
            place.request
        } else {
            [-1; 3]
        };
        let Some((s, p)) = setup(source, progress, place.world, area, 0, request) else {
            continue;
        };
        let pick = s
            .events
            .iter()
            .enumerate()
            .filter(|(i, e)| {
                e.signal > 0
                    && e.signal != WORLD_EXIT
                    && e.flag.is_none_or(|f| f < 0 || !progress.test(f as u32))
                    && (e.flag.is_some_and(|f| f >= 0) || e.jump.is_some() || e.event.is_some())
                    && !spent.contains(&(place.world, area, p, *i))
            })
            .min_by_key(|(_, e)| rank(e))
            .map(|(i, e)| (i, rank(e), e.signal, e.spawn_id));
        // The last of a mission's own results ends it instead: Port Royal's
        // six medallion areas each raise 0x11 (ca09_ms_ht ...), and the one
        // collected last raises MISSION_COMPLETE (mission_success), which
        // its program also waits on.
        let complete = pick.and_then(|(_, _, signal, _)| {
            s.events.iter().enumerate().find(|(i, e)| {
                e.signal == MISSION_COMPLETE
                    && signal != MISSION_COMPLETE
                    && e.flag.is_some_and(|f| f >= 0 && !progress.test(f as u32))
                    && !spent.contains(&(place.world, area, p, *i))
            })
        });
        let pick = match (pick, complete) {
            (Some((_, _, signal, _)), Some((i, e)))
                if last_of_signal(source, progress, spent, place.world, area, signal) =>
            {
                Some((i, rank(e), e.signal, e.spawn_id))
            }
            _ => pick,
        };
        if let Some((index, r, signal, arg)) = pick
            && best.as_ref().is_none_or(|b| r < b.0)
        {
            best = Some((
                r,
                Pick {
                    place: Place {
                        world: place.world,
                        area,
                        entrance: 0,
                        request,
                    },
                    setup: s,
                    programs: p,
                    index,
                    reach: Reach::Raised(signal, arg),
                },
            ));
        }
    }
    best.map(|b| b.1)
}

/// MISSION_COMPLETE: a won mission's signal.
const MISSION_COMPLETE: i32 = 7;
/// MISSION_DEADBOSS: a mission won by its boss's defeat.
const MISSION_DEADBOSS: i32 = 0x10;

/// No other area of the world still waits on `signal` with an unset flag.
fn last_of_signal(
    source: &mut impl Source,
    progress: &Progress,
    spent: &Spent,
    world: u8,
    area: u8,
    signal: i32,
) -> bool {
    !(0..AREAS).filter(|&a| a != area).any(|a| {
        setup(source, progress, world, a, 0, [-1; 3]).is_some_and(|(s, p)| {
            s.events.iter().enumerate().any(|(i, e)| {
                e.signal == signal
                    && e.flag.is_some_and(|f| f >= 0 && !progress.test(f as u32))
                    && !spent.contains(&(world, a, p, i))
            })
        })
    })
}

/// Walks from New Game. `until`: stop before firing hop number `until`
/// (0-based) and return the story state the field would have on arriving
/// there; None walks to the end. `max_hops` bounds the walk.
pub fn walk(
    source: &mut impl Source,
    mut progress: Progress,
    tables: &WorldTables,
    max_hops: usize,
    until: Option<usize>,
) -> (Walk, Progress) {
    let (w0, a0, e0, p0) = START;
    let mut place = Place {
        world: w0,
        area: a0,
        entrance: e0,
        request: [p0; 3],
    };
    new_game_flags(&mut progress);
    progress.programs[usize::from(w0) * progress::AREAS_PER_WORLD + usize::from(a0)] = [p0; 3];
    let mut spent = Spent::default();
    let mut taken: HashSet<u16> = HashSet::new();
    let mut bonuses: HashSet<u8> = HashSet::new();
    let mut battle: Option<Option<Vec<u8>>> = None;
    let mut worlds_seen: Vec<u8> = vec![w0];
    let mut walk = Walk {
        hops: Vec::new(),
        stop: "hop limit".into(),
        ending: None,
    };
    // After the ending the walk goes on from the clear save, guessing no
    // flag: what is left is what the player can still do (cups, Final Mix
    // fights, replays).
    let mut after_ending = false;
    let mut levelled = false;
    // The signal the place raises next: 0 on arrival, 0x4c after an event
    // with no jump, −1 for the world map.
    let mut pending = 0i32;
    while walk.hops.len() < max_hops {
        let Some((setup0, programs0)) = setup(
            source,
            &progress,
            place.world,
            place.area,
            place.entrance,
            place.request,
        ) else {
            walk.stop = format!(
                "world {} area {} has no area scripts",
                place.world, place.area
            );
            break;
        };
        // Load-time writes, op 0x19 (FUN_1403a24c0).
        for f in setup0.set_flags.clone() {
            if !progress.test(f) {
                progress.set(f);
            }
        }
        let signal = std::mem::replace(&mut pending, 0);
        let map = signal == -1;
        let mut pick = (!map)
            .then(|| script::find_entry(&setup0.events, signal, 0))
            .flatten()
            .filter(|&i| {
                !spent.contains(&(place.world, place.area, programs0, i))
                    && live(&progress, &setup0.events[i])
            })
            .map(|index| Pick {
                place,
                setup: setup0.clone(),
                programs: programs0,
                index,
                reach: Reach::Arrival(signal),
            });
        if pick.is_none() && !map {
            pick = waiting(
                source,
                &progress,
                &spent,
                place,
                std::iter::once(place.area),
            );
        }
        if pick.is_none() && !map {
            pick = (0..AREAS).filter(|&a| a != place.area).find_map(|area| {
                let to = Place {
                    world: place.world,
                    area,
                    entrance: 0,
                    request: [-1; 3],
                };
                arrival(source, &progress, &spent, to).map(|(setup, programs, index)| Pick {
                    place: to,
                    setup,
                    programs,
                    index,
                    reach: Reach::Walk,
                })
            });
        }
        if pick.is_none() && !map {
            pick = waiting(
                source,
                &progress,
                &spent,
                place,
                (0..AREAS).filter(|&a| a != place.area),
            );
        }
        let mut order: Vec<u8> = (1..progress::WORLDS.len() as u8)
            .filter(|&x| x != world_state::WORLD_MAP)
            .collect();
        // Once The World That Never Was is open (eh START, which the four
        // second visits open through `link`), Twilight Town and eh go last:
        // their chain runs to the ending, and the walk takes every other
        // world's story first (the Pride Lands' and Space Paranoids' second
        // visits, Hollow Bastion's last part need not come before it).
        let final_open = progress.test(FINAL_WORLD_OPEN);
        order.sort_by_key(|x| {
            (
                worlds_seen.contains(x),
                final_open && FINAL_CHAIN.contains(x),
                *x,
            )
        });
        if pick.is_none() {
            // Off to the world map from here (a save point, or the kind-4
            // jump that left `pending` at -1): a world whose landing, or
            // another of its areas, fires as the story stands. The player
            // finds what the story offers before the walk guesses a flag
            // (DC 108 sends him back to Merlin in hb13 before 109).
            let mut trial = progress.clone();
            world_exit(&setup0.events, &mut trial);
            trial.play_queued_world_events();
            // First a flagged entry still waiting in the world being left (a
            // talk the story opens for a while: Hollow Bastion's 601 between
            // its 507 and 516).
            let left = (place.world != world_state::WORLD_MAP)
                .then(|| landing(source, &trial, tables, place.world))
                .flatten()
                .and_then(|to| waiting(source, &trial, &spent, to, 0..AREAS))
                .filter(|p| p.setup.events[p.index].flag.is_some_and(|f| f >= 0));
            let found = left.or_else(|| {
                order.iter().find_map(|&world| {
                    let to = landing(source, &trial, tables, world)?;
                    if let Some((setup, programs, index)) = arrival(source, &trial, &spent, to) {
                        return Some(Pick {
                            place: to,
                            setup,
                            programs,
                            index,
                            reach: Reach::WorldMap,
                        });
                    }
                    (0..AREAS).filter(|&a| a != to.area).find_map(|area| {
                        let at = Place {
                            world,
                            area,
                            entrance: 0,
                            request: [-1; 3],
                        };
                        arrival(source, &trial, &spent, at).map(|(setup, programs, index)| Pick {
                            place: at,
                            setup,
                            programs,
                            index,
                            reach: Reach::WorldMap,
                        })
                    })
                })
            });
            // Then a world with an entry waiting on a signal (a talk, a
            // mission's end): Port Royal's medallions end its second visit
            // only once all are in.
            let found = found.or_else(|| {
                order.iter().find_map(|&world| {
                    let to = landing(source, &trial, tables, world)?;
                    waiting(source, &trial, &spent, to, 0..AREAS)
                })
            });
            if found.is_some() {
                progress = trial;
                pick = found;
            }
        }
        // Then a Coliseum cup its menu offers and the player has not won.
        if pick.is_none() {
            let mut trial = progress.clone();
            if place.world != COLISEUM {
                world_exit(&setup0.events, &mut trial);
                trial.play_queued_world_events();
            }
            let found = cup(source, &trial, &spent);
            if found.is_some() {
                progress = trial;
                pick = found;
            }
        }
        if pick.is_none() && !map && !after_ending {
            let world = u32::from(place.world);
            let range = progress
                .story_ranges()
                .into_iter()
                .find(|&(a, _)| a >> 10 == world);
            'flags: for flag in range.map_or(0..=0, |(a, b)| a..=b) {
                if range.is_none() || progress.test(flag) {
                    continue;
                }
                let mut trial = progress.clone();
                trial.set(flag);
                for area in 0..AREAS {
                    let to = Place {
                        world: place.world,
                        area,
                        entrance: 0,
                        request: [-1; 3],
                    };
                    if let Some((setup, programs, index)) = arrival(source, &trial, &spent, to) {
                        progress = trial;
                        pick = Some(Pick {
                            place: to,
                            setup,
                            programs,
                            index,
                            reach: Reach::ScriptFlag(flag),
                        });
                        break 'flags;
                    }
                }
            }
        }
        if pick.is_none() {
            world_exit(&setup0.events, &mut progress);
            progress.play_queued_world_events();
            if pick.is_none() && !after_ending {
                'worlds: for &world in &order {
                    let Some((first, last)) = progress
                        .story_ranges()
                        .into_iter()
                        .find(|&(a, _)| a >> 10 == u32::from(world))
                    else {
                        continue;
                    };
                    for flag in first..=last {
                        if progress.test(flag) {
                            continue;
                        }
                        let mut trial = progress.clone();
                        trial.set(flag);
                        let Some(to) = landing(source, &trial, tables, world) else {
                            continue;
                        };
                        if let Some((setup, programs, index)) = arrival(source, &trial, &spent, to)
                        {
                            progress = trial;
                            pick = Some(Pick {
                                place: to,
                                setup,
                                programs,
                                index,
                                reach: Reach::LandingFlag(flag),
                            });
                            break 'worlds;
                        }
                    }
                }
            }
        }
        let Some(pick) = pick else {
            // After the ending, once nothing else is left: the player raises
            // the Drive forms and the summons to their top level, 7, and
            // FUN_1403e66c0 opens the last Paradox cups. [walk: the levels
            // are the player's; the walk takes them all at once, here.]
            if after_ending && !levelled {
                levelled = true;
                progress.holdings.form_levels = [TOP_LEVEL; 5];
                progress.holdings.summon_level = TOP_LEVEL;
                progress.check_levels();
                pending = signal;
                continue;
            }
            if !spent.again {
                // Nothing new: once more, taking again what the story has
                // moved past since (Merlin's book for the next chapter).
                spent.again = true;
                pending = signal;
                continue;
            }
            walk.stop = format!(
                "nothing fires from world {} area {} (programs {:?})",
                place.world, place.area, programs0
            );
            break;
        };
        spent.again = false;
        let e = pick.setup.events[pick.index].clone();
        let hop = Hop {
            world: pick.place.world,
            area: pick.place.area,
            entrance: pick.place.entrance,
            request: pick.place.request,
            programs: pick.programs,
            reach: pick.reach,
            flag: e.flag,
            event: e.event,
            jump: e.jump,
            missions: pick.setup.missions.clone(),
        };
        if until == Some(walk.hops.len()) {
            walk.hops.push(hop);
            walk.stop = "until".into();
            return (walk, progress);
        }
        if !worlds_seen.contains(&hop.world) {
            worlds_seen.push(hop.world);
        }
        place = pick.place;
        spent.insert((place.world, place.area, pick.programs, pick.index));
        // FUN_1403f61a0.
        if let Some(f) = e.flag.filter(|&f| f >= 0)
            && !progress.test(f as u32)
        {
            progress.set(f as u32);
            if spent.ever.insert(f as u32) {
                spent.now += 1;
            }
        }
        if let Some(f) = e.e0c.filter(|&f| f >= 0) {
            progress.set_menu_flag(f as u32);
        }
        take_treasures(
            &mut progress,
            source.treasures(),
            &mut taken,
            &e.gifts,
            &worlds_seen,
        );
        if matches!(e.signal, MISSION_COMPLETE | MISSION_DEADBOSS) {
            take_bonus(
                source,
                &mut progress,
                &mut bonuses,
                &mut battle,
                &pick.setup.missions,
            );
        }
        walk.hops.push(hop);
        let wonders = progress.wonders_redirect();
        match e.jump {
            None => pending = crate::story_chain::EVENT_END,
            Some(j) if matches!(j[0], 1..=3) && wonders => {
                let (world, program) = progress::WONDERS_PROGRAM;
                let Some(t) = world_state::resolve_program(source.program_areas(), world, program)
                else {
                    walk.stop = "the wonders' program is not in 07localset".into();
                    break;
                };
                place = Place {
                    world,
                    area: t.area,
                    entrance: 0,
                    request: [program as i16; 3],
                };
            }
            // The door's own target is not known here: the place again.
            Some(j) if j[0] == 3 => {}
            Some(j) if j[0] == 1 => {
                place = Place {
                    world: j[1] as u8,
                    area: j[2] as u8,
                    entrance: j[3] as u8,
                    request: [-1; 3],
                };
            }
            Some(j) if j[0] == 2 => {
                let Some(t) =
                    world_state::resolve_program(source.program_areas(), j[1] as u8, j[4] as u16)
                else {
                    walk.stop = format!("program {} of world {} is not in 07localset", j[4], j[1]);
                    break;
                };
                place = Place {
                    world: t.world,
                    area: t.area,
                    entrance: j[3] as u8,
                    request: [j[4]; 3],
                };
            }
            Some(j) if j[0] == 4 => match progress.world_map_redirect() {
                None => pending = -1,
                Some(progress::MapRedirect::HollowBastion) => {
                    place = Place {
                        world: 4,
                        area: 0,
                        entrance: 0,
                        request: [-1; 3],
                    };
                }
                Some(progress::MapRedirect::Program { world, program }) => {
                    let Some(t) =
                        world_state::resolve_program(source.program_areas(), world, program)
                    else {
                        walk.stop = "the map redirect's program is not in 07localset".into();
                        break;
                    };
                    place = Place {
                        world,
                        area: t.area,
                        entrance: 0,
                        request: [program as i16; 3],
                    };
                }
            },
            Some(j) if matches!(j[0], 5 | 6) && !after_ending => {
                walk.ending = Some(walk.hops.len());
                after_ending = true;
                for f in CLEAR_FLAGS {
                    progress.set(f);
                }
                let (world, area, entrance) = CLEAR_PLACE;
                place = Place {
                    world,
                    area,
                    entrance,
                    request: [-1; 3],
                };
            }
            Some(j) if matches!(j[0], 5 | 6) => {
                walk.stop = "the ending, again".into();
                break;
            }
            Some(j) => {
                walk.stop = format!("jump kind {}", j[0]);
                break;
            }
        }
    }
    (walk, progress)
}

/// The event signal FUN_1403ac000 raises when an event that held the field
/// ends.
pub const EVENT_END: i32 = 0x4c;

/// WORLD_EXIT: FUN_140154e20 raises it (FUN_1403aabe0(0x21, 0)) before every
/// world-map request.
pub const WORLD_EXIT: i32 = 0x21;

/// FUN_140154e20 → FUN_1403aabe0(0x21, 0): leaving for the world map, from a
/// save point's menu (FUN_140151000) or an entry's kind-4 jump
/// (FUN_1403a46e0), first raises WORLD_EXIT to the area's entries. The
/// entry it picks writes its flag and menu flag (FUN_1403f61a0); the story's
/// answers have no event and no jump (EH_OUT, 125_OUT, MINNIE_CANCEL). The
/// flag set, if any.
///
/// [I] An answering entry's event or jump would be left out: FUN_140152990's
/// map request follows the raise at once.
pub fn world_exit(events: &[EventEntry], progress: &mut Progress) -> Option<i16> {
    let e = &events[script::find_entry(events, WORLD_EXIT, 0)?];
    let flag = e.flag.filter(|&f| f >= 0);
    if let Some(f) = flag
        && !progress.test(f as u32)
    {
        progress.set(f as u32);
    }
    if let Some(f) = e.e0c.filter(|&f| f >= 0) {
        progress.set_menu_flag(f as u32);
    }
    flag
}
