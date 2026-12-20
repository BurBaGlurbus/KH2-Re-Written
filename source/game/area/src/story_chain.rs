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
//! screen offers (won at once). Before the player walks on, leaves the
//! world or ends a mission an object started, he uses the world's objects
//! whose own scripts set a story flag (the Final Mix mushrooms). Only when
//! none of that fires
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
    /// The objects read by an earlier walk, taken for this one; and given
    /// back at its end. By default every walk reads them anew.
    fn take_objects(&mut self) -> Objects {
        Objects::default()
    }
    fn keep_objects(&mut self, _objects: Objects) {}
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

/// A mission script's munny-total flags: its end routine pays the job
/// (trap 1:280, `trap_sheet_add_munny`), then compares the save's munny
/// (trap 1:261 = 0x105, `trap_sheet_munny`, FUN_1404311c0: save+0x2440)
/// with thresholds, each branch setting its flag with trap 0:14, the last
/// (below every threshold) with none. Twilight Town's Day 2 jobs
/// (TT06_WORK_LETTER and its kind): 2000 -> 206_END_work03, 1200 ->
/// work02_03, 800 -> work02_02, 200 -> work02_01, less -> work01.
/// (threshold, flag) pairs, lowest first; empty for a script without
/// them.
pub fn job_total_flags(bytes: &[u8]) -> Vec<(u32, u32)> {
    let Ok(p) = data::bdscript::Program::read(bytes) else {
        return Vec::new();
    };
    let end = (bytes.len().saturating_sub(16) / 2) as u32;
    let mut at = p.code_start;
    let (mut seen_total, mut want_threshold) = (false, false);
    let mut threshold: Option<u32> = None;
    let mut pushed = None;
    let mut out: Vec<(u32, u32)> = Vec::new();
    while at < end {
        let Ok(i) = p.instruction(at) else {
            pushed = None;
            at += 1;
            continue;
        };
        let immediate = (i.opcode & 0x3f == 0).then(|| i.operands[0] | i.operands[1] << 16);
        if i.trap() == Some((1, 0x105)) {
            seen_total = true;
            want_threshold = true;
        } else if want_threshold && immediate.is_some() {
            threshold = immediate;
            want_threshold = false;
        } else if i.trap() == Some((0, 14))
            && seen_total
            && let Some(flag) = pushed
            && !out.iter().any(|&(_, f)| f == flag & 0xffff)
        {
            out.push((threshold.unwrap_or(0), flag & 0xffff));
        } else if i.opcode == 0x0007 && i.operands[0] != 0 {
            // A branch's jump to the routine's end: the next branch tests
            // again, or is the one below every threshold.
            threshold = None;
        }
        pushed = immediate;
        at += i.words;
    }
    if out.len() < 2 {
        return Vec::new();
    }
    out.sort_unstable();
    out
}

/// A won job mission raises the munny past its next threshold and sets
/// that branch's flag. [walk: one threshold per job, lowest first, and the
/// goal (2000, which ends Day 2) with the board's sixth and last job, so
/// every job is done and every flag of the table set; a player's pay
/// depends on how he did each job, and his run sets the flags his own
/// totals reach.]
fn take_job_total(
    source: &mut impl Source,
    progress: &mut Progress,
    jobs: &mut usize,
    missions: &[(u32, String)],
) {
    for (_, name) in missions {
        let Some(bar) = source.file(&format!("msn/us/{name}.bar")) else {
            continue;
        };
        let Ok(table) = data::bar::read_bar(&bar) else {
            continue;
        };
        let flags = table
            .entries
            .iter()
            .filter(|e| e.entry_type == 3)
            .filter_map(|e| bar.get(e.offset as usize..e.offset as usize + e.size as usize))
            .map(job_total_flags)
            .find(|f| !f.is_empty());
        let Some(flags) = flags else { continue };
        // The last threshold (the day's goal) with the board's last job.
        let board = JOB_BOARD.count();
        let k = if *jobs + 1 >= board {
            flags.len() - 1
        } else {
            (*jobs).min(flags.len() - 2)
        };
        let (_, flag) = flags[k];
        *jobs += 1;
        if !progress.test(flag) {
            progress.set(flag);
        }
    }
}

/// A mission script's flags passed in by its start trigger: the trigger
/// pushes literals and calls the routine that keeps them in the mission's
/// work (`pop.to` mode 2), and a later trap 0:14 sets the flag a work word
/// holds. TT04_MS00 keeps STRUGGLE_ON2 (0x8e9) that way and sets it when
/// the replay is won with 10 or more (trap 4:42); TT04_MS01, STRUGGLE_ON3.
/// Each trigger is followed straight on through its calls (branches fall
/// through, traps leave the stack as it is), far enough for that start.
pub fn work_flags(bytes: &[u8]) -> Vec<u32> {
    let Ok(p) = data::bdscript::Program::read(bytes) else {
        return Vec::new();
    };
    let end = (bytes.len().saturating_sub(16) / 2) as u32;
    // The work words a trap 0:14 reads its flag from.
    let mut slots = Vec::new();
    let mut at = p.code_start;
    let mut last: Option<(u16, u32)> = None;
    while at < end {
        let Ok(i) = p.instruction(at) else {
            last = None;
            at += 1;
            continue;
        };
        if i.trap() == Some((0, 14))
            && let Some(slot) = last
            && !slots.contains(&slot)
        {
            slots.push(slot);
        }
        last = (i.opcode & 0x3f == 0x30).then(|| (i.opcode >> 6, i.operands[0]));
        at += i.words;
    }
    // Only the mission's own work (mode 2) is followed.
    slots.retain(|&(mode, _)| mode == 2);
    if slots.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for t in &p.triggers {
        let mut stack: Vec<Option<u32>> = Vec::new();
        let mut locals: HashMap<u32, Option<u32>> = HashMap::new();
        let mut work: HashMap<u32, Option<u32>> = HashMap::new();
        let mut pc = t.address;
        for _ in 0..256 {
            let Ok(i) = p.instruction(pc) else { break };
            let (class, sub) = (i.opcode & 15, i.opcode >> 6);
            let mut next = pc + i.words;
            match class {
                0 => stack.push(match i.opcode & 0x30 {
                    0 => Some(i.operands[0] | i.operands[1] << 16),
                    0x30 if sub == 0 => locals.get(&i.operands[0]).copied().flatten(),
                    0x30 if sub == 2 => work.get(&i.operands[0]).copied().flatten(),
                    _ => None,
                }),
                1 => {
                    let v = stack.pop().flatten();
                    match sub {
                        0 => {
                            locals.insert(i.operands[0], v);
                        }
                        2 => {
                            work.insert(i.operands[0], v);
                        }
                        _ => {}
                    }
                }
                3 | 5 => {
                    stack.pop();
                    stack.push(None);
                }
                6 => {
                    stack.pop();
                    stack.pop();
                    stack.push(None);
                }
                7 => {
                    if sub == 0 {
                        next = i.target.unwrap_or(next);
                    } else {
                        stack.pop();
                    }
                }
                // A call: its frame is new; it pops what the caller pushed.
                8 | 11 => {
                    locals.clear();
                    next = i.target.unwrap_or(next);
                }
                9 => match sub {
                    3 => {
                        stack.pop();
                    }
                    5 => stack.push(stack.last().copied().flatten()),
                    0 | 6..=9 => {}
                    _ => break,
                },
                _ => {}
            }
            pc = next;
        }
        for (_, k) in &slots {
            if let Some(Some(f)) = work.get(k)
                && *f != 0
                && !out.contains(f)
            {
                out.push(*f);
            }
        }
    }
    out
}

/// A played mission sets the flags its start passed into its work (the
/// Struggle replays' next tournament). [walk: the player wins the way that
/// sets them; TT04_MS00 needs 10 or more.]
fn take_work_flags(source: &mut impl Source, progress: &mut Progress, missions: &[(u32, String)]) {
    for (_, name) in missions {
        let Some(bar) = source.file(&format!("msn/us/{name}.bar")) else {
            continue;
        };
        let Ok(table) = data::bar::read_bar(&bar) else {
            continue;
        };
        let flags: Vec<u32> = table
            .entries
            .iter()
            .filter(|e| e.entry_type == 3)
            .filter_map(|e| bar.get(e.offset as usize..e.offset as usize + e.size as usize))
            .flat_map(work_flags)
            .collect();
        for f in flags {
            if !progress.test(f) {
                progress.set(f);
            }
        }
    }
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
/// player opens it then]. Each row once. Returns the chest rows taken.
fn take_treasures(
    progress: &mut Progress,
    treasures: &[Treasure],
    taken: &mut HashSet<u16>,
    gifts: &[u32],
    worlds_seen: &[u8],
) -> Vec<u16> {
    let mut chests = Vec::new();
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
            if t.kind == 0 {
                chests.push(t.id);
            }
        }
    }
    chests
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
    /// The player used an object the area spawns, whose own script sets
    /// this flag (trap 0:14).
    Object(u32),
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
    /// The chest rows (`trsr` kind 0) holding a checked item the walk opens
    /// at this hop [walk: the player opens them then].
    pub chests: Vec<u16>,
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
    /// The other outcomes the walk passed by: an entry of a hop's place
    /// and programs, live with its flag clear when the walk took another
    /// (losing a mission, quitting a minigame, the other answer of a
    /// choice). The walk takes one outcome; these show the rest are open
    /// from the same state.
    pub branches: Vec<Branch>,
    /// With `walk_detours` only: entries of a room of the hop's world, as
    /// the room stands after the hop (its stored programs), live with
    /// their flag clear: what stepping back into that room offers. Each
    /// flag once, at the first hop it is open.
    pub detours: Vec<Branch>,
    /// Flags the walk set whose own script clears them again at once
    /// (EH_LASTBOSS_RESET at the clear), with the hop they were set at:
    /// no state between hops holds them.
    pub pulsed: Vec<(usize, u32)>,
    /// With `walk_detours` only: what the exe's order rule ([`ORDER_RULE`])
    /// sets when its two flags end the other way round (Hollow Bastion's
    /// 418 before Olympus's 201: START2A), with the hop before which the
    /// walk set the second one.
    pub order_flags: Vec<(usize, u32)>,
    /// With `walk_detours` only: the entries of the rule's world live with
    /// their flag clear in that other order (he03 program 11, 201202_END,
    /// which START2A's script writes).
    pub other_order: Vec<Branch>,
    /// Why it stopped ("nothing fires ...", "hop limit", ...).
    pub stop: String,
    /// The hops before the ending; the rest are played from the clear
    /// save's place with the clear's flags (`after_ending`).
    pub ending: Option<usize>,
}

/// An entry the walk could have taken instead of a hop's own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Branch {
    /// The hop it stands beside.
    pub hop: usize,
    pub world: u8,
    pub area: u8,
    pub programs: [i16; 3],
    pub signal: i32,
    pub flag: u32,
}

/// The clear FUN_14039ac40 writes when the ending's screen opens: flags
/// 0x4848 and 0x4849, and the place "before the last battle", eh18
/// entrance 99, where a clear save starts.
const CLEAR_FLAGS: [u32; 2] = [0x4848, 0x4849];
const CLEAR_PLACE: (u8, u8, u8) = (0x12, 0x12, 99);

/// FUN_14039afc0's order rule (`Progress::set`): once 0x102b (Hollow
/// Bastion's 418_END) is set with 0x1822, 0x1809 (START2B) follows when
/// Olympus's 0x1865 (201_END) is already set, else 0x1807 (START2A). As
/// (first, second, the other order's flag, its world).
const ORDER_RULE: (u32, u32, u32, u8) = (0x102b, 0x1865, 0x1807, 6);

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
    // A tutorial quit (0x26) after the same flag's mission exit (0xf): a
    // finished tutorial ends its mission (4:22 raises 15, T1040), and Day
    // 1's tutorials then go back to tt07 and its next scene (105, 107),
    // where a quit jumps straight to the next tutorial.
    let quit = if e.signal == TUTORIAL_QUIT { 1 } else { 0 };
    failed
        + quit
        + match e.flag {
            Some(f) if f >= 0 => i32::from(f),
            _ => 0x10000 + e.signal,
        }
}

/// Twilight Town's job board answers (`visual::world_menu::TT_PT_A/B`,
/// FUN_140313bc0): its jobs' signals.
const JOB_BOARD: std::ops::RangeInclusive<i32> = 0x3c..=0x41;
const TWILIGHT_TOWN: u8 = 2;

/// `rank`, with Twilight Town's job board first among the entries with no
/// flag: the player takes every job the board offers before he talks on
/// (Hayner ends Day 2 once one job is done; the job total's flags need
/// them all). [walk: the order is the player's.]
fn waiting_rank(world: u8, e: &EventEntry) -> i32 {
    if world == TWILIGHT_TOWN && JOB_BOARD.contains(&e.signal) && e.flag.is_none_or(|f| f < 0) {
        0xff00 + e.signal
    } else {
        rank(e)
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

/// A script's flag traps: 0:14 (`trap_progress_set_flag`, FUN_14041db40)
/// and 0:19 (`trap_worldflag_set`, FUN_14041dcc0), each with the value the
/// instruction before it pushes (None: computed). A linear read, as the
/// script's act callbacks are not reached from its triggers.
pub fn script_flag_traps(bytes: &[u8]) -> Vec<(u16, Option<u32>)> {
    let Ok(p) = data::bdscript::Program::read(bytes) else {
        return Vec::new();
    };
    let end = (bytes.len().saturating_sub(16) / 2) as u32;
    let mut at = p.code_start;
    let mut pushed = None;
    let mut out = Vec::new();
    while at < end {
        match p.instruction(at) {
            Ok(i) => {
                if let Some((0, n @ (14 | 19))) = i.trap() {
                    out.push((n, pushed));
                }
                // Class 0 mode 0: push of a 32-bit immediate.
                pushed = (i.opcode & 0x3f == 0).then(|| i.operands[0] | i.operands[1] << 16);
                at += i.words;
            }
            Err(_) => {
                pushed = None;
                at += 1;
            }
        }
    }
    out
}

/// What the walk has read of the objects: 00objentry's models by id, each
/// model's script flags (trap 0:14, a story flag), and each place's by the
/// spawn sets its script registers. A source that walks again and again
/// (the census's flag table) keeps it between walks.
#[derive(Default)]
pub struct Objects {
    models: Option<HashMap<u32, String>>,
    flags: HashMap<String, Vec<u32>>,
    places: HashMap<(u8, u8, Vec<u32>), Vec<u32>>,
}

/// The story flags the objects of a place's active spawns (not the ones
/// registered for later, op 9) set with their own scripts: the place's
/// ARD spawn sets (type 12) by the area script's registrations, each
/// entity's objentry model, and the type-3 scripts of `obj/<model>.mdlx`.
fn place_object_flags(
    source: &mut impl Source,
    objects: &mut Objects,
    world: u8,
    area: u8,
    setup: &AreaSetup,
) -> Vec<u32> {
    let Some(code) = progress::world_code(world) else {
        return Vec::new();
    };
    if objects.models.is_none() {
        let models = source
            .file("00objentry.bin")
            .and_then(|b| data::objentry::read(&b).ok())
            .unwrap_or_default()
            .into_iter()
            .map(|o| {
                let end = o.model_name.iter().position(|&b| b == 0);
                let name = &o.model_name[..end.unwrap_or(o.model_name.len())];
                (o.object_id, String::from_utf8_lossy(name).into_owned())
            })
            .collect();
        objects.models = Some(models);
    }
    let Some(ard) = source.file(&format!("ard/us/{code}{area:02}.ard")) else {
        return Vec::new();
    };
    let Ok(table) = data::bar::read_bar(&ard) else {
        return Vec::new();
    };
    let mut ids: Vec<u32> = Vec::new();
    for r in setup.spawns.iter().filter(|r| !r.deferred) {
        let Some(e) = table
            .entries
            .iter()
            .find(|e| e.entry_type == 12 && u32::from_le_bytes(e.name_bytes) == r.name)
        else {
            continue;
        };
        let Some(set) = ard
            .get(e.offset as usize..e.offset as usize + e.size as usize)
            .and_then(|d| data::ard::spawn_set(d).ok())
        else {
            continue;
        };
        ids.extend(
            set.points
                .iter()
                .flat_map(|p| p.entities.iter().map(|e| e.object)),
        );
    }
    ids.sort_unstable();
    ids.dedup();
    let mut out = Vec::new();
    for id in ids {
        let Some(model) = objects.models.as_ref().and_then(|m| m.get(&id)).cloned() else {
            continue;
        };
        if model.is_empty() {
            continue;
        }
        if !objects.flags.contains_key(&model) {
            let flags = source
                .file(&format!("obj/{model}.mdlx"))
                .and_then(|b| {
                    let t = data::bar::read_bar(&b).ok()?;
                    Some(
                        t.entries
                            .iter()
                            .filter(|e| e.entry_type == 3)
                            .filter_map(|e| {
                                b.get(e.offset as usize..e.offset as usize + e.size as usize)
                            })
                            .flat_map(script_flag_traps)
                            .filter(|&(trap, _)| trap == 14)
                            .filter_map(|(_, v)| v.map(|v| v & 0xffff))
                            .collect::<Vec<u32>>(),
                    )
                })
                .unwrap_or_default();
            objects.flags.insert(model.clone(), flags);
        }
        out.extend(objects.flags[&model].iter().copied());
    }
    out
}

/// `place_object_flags`, kept by the place's spawn registrations.
fn place_flags(
    source: &mut impl Source,
    objects: &mut Objects,
    world: u8,
    area: u8,
    setup: &AreaSetup,
) -> Vec<u32> {
    let spawns: Vec<u32> = setup
        .spawns
        .iter()
        .filter(|r| !r.deferred)
        .map(|r| r.name)
        .collect();
    let key = (world, area, spawns);
    if let Some(flags) = objects.places.get(&key) {
        return flags.clone();
    }
    let flags = place_object_flags(source, objects, world, area, setup);
    objects.places.insert(key, flags.clone());
    flags
}

/// The first of `flags` that is a story flag still clear.
fn clear_story_flag(progress: &Progress, flags: &[u32]) -> Option<u32> {
    let story = progress.story_ranges();
    flags
        .iter()
        .copied()
        .find(|&f| story.iter().any(|&(a, b)| (a..=b).contains(&f)) && !progress.test(f))
}

/// Whether an entry of any program of the area sets `flag`: then the
/// area's own story sets it (Hollow Bastion's rock F_HB070, whose flag its
/// hb21 mission's end sets), and the walk leaves it to that.
fn entry_sets(
    source: &mut impl Source,
    progress: &Progress,
    world: u8,
    area: u8,
    flag: u32,
) -> bool {
    let Some(scripts) = source.scripts(world, area).cloned() else {
        return false;
    };
    for (group, script) in scripts.iter().enumerate() {
        let Some(script) = script else { continue };
        for p in data::ard::program_ids(script).unwrap_or_default() {
            let mut request = [-1; 3];
            request[group] = p;
            if let Some((s, _)) = setup(source, progress, world, area, 0, request)
                && s.events.iter().any(|e| e.flag == Some(flag as i16))
            {
                return true;
            }
        }
    }
    false
}

/// The first place, of this world and then of the others the walk has
/// been to, whose spawned objects set a story flag still clear: (world,
/// area, programs, flag). [walk: the player uses the object once it is
/// there; a flag the script sets only on one of its branches counts too.]
fn object_flag(
    source: &mut impl Source,
    progress: &Progress,
    objects: &mut Objects,
    here: u8,
    worlds_seen: &[u8],
) -> Option<(u8, u8, [i16; 3], u32)> {
    let worlds = std::iter::once(here).chain(worlds_seen.iter().copied().filter(|&w| w != here));
    for world in worlds {
        for area in 0..AREAS {
            let Some((s, programs)) = setup(source, progress, world, area, 0, [-1; 3]) else {
                continue;
            };
            let flags = place_flags(source, objects, world, area, &s);
            if let Some(f) = clear_story_flag(progress, &flags)
                && !entry_sets(source, progress, world, area, f)
            {
                return Some((world, area, programs, f));
            }
        }
    }
    None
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
            .min_by_key(|(_, e)| waiting_rank(place.world, e))
            .map(|(i, e)| (i, waiting_rank(place.world, e), e.signal, e.spawn_id));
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
/// A tutorial quit by the player.
const TUTORIAL_QUIT: i32 = 0x26;
/// The signals a minigame's end menu raises: Retry and Quit.
const MINIGAME_RETRY: i32 = 0x8b;
const MINIGAME_QUIT: i32 = 0x8d;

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
    progress: Progress,
    tables: &WorldTables,
    max_hops: usize,
    until: Option<usize>,
) -> (Walk, Progress) {
    let mut objects = source.take_objects();
    let out = walk_with(
        source,
        &mut objects,
        progress,
        tables,
        max_hops,
        until,
        false,
    );
    source.keep_objects(objects);
    out
}

/// `walk` to the end, also filling `Walk::detours` (slower: every room of
/// the world is read after each hop).
pub fn walk_detours(
    source: &mut impl Source,
    progress: Progress,
    tables: &WorldTables,
    max_hops: usize,
) -> (Walk, Progress) {
    let mut objects = source.take_objects();
    let out = walk_with(source, &mut objects, progress, tables, max_hops, None, true);
    source.keep_objects(objects);
    out
}

/// `Walk::detours` after a hop: each room of `world` as it stands, then,
/// for each entry found, the world once that entry is taken (up to
/// [`DETOUR_DEPTH`] entries in a row). `seen` holds the flags recorded,
/// `expanded` those whose taking was followed: a flag first met too deep
/// to follow is followed when it is met again nearer the walk.
fn scan_detours(
    source: &mut impl Source,
    progress: &Progress,
    world: u8,
    hop: usize,
    (seen, expanded): (&mut HashSet<u32>, &mut HashSet<u32>),
    out: &mut Vec<Branch>,
) {
    // (the state, the rooms to read, how many entries were taken).
    let all = |world| (0..progress::AREAS_PER_WORLD as u8).map(move |a| (world, a, 0, [-1; 3]));
    let mut work: Vec<(Progress, Vec<Room>, usize)> =
        vec![(progress.clone(), all(world).collect(), 0)];
    while let Some((state, rooms, depth)) = work.pop() {
        for room in rooms {
            for (f, jump) in detour_room(source, &state, room, hop, seen, out) {
                if depth + 1 >= DETOUR_DEPTH || !expanded.insert(f) {
                    continue;
                }
                let mut after = state.clone();
                after.set(f);
                // Where that entry's jump takes the player within the
                // world (kind 2, a program: FREE_ON's minigame, po09
                // program 72, whose quit sets FREE_OFF), then every room
                // of the world, the player still in it: a door out and
                // back in (he04's 125_OUT, then 125_In), or another room
                // whose program the entry's flag wrote (a Timeless River
                // window taken first turns wi04 to program 2, 109_END_B).
                let mut next = Vec::new();
                if let Some(j) = jump
                    && j[0] == 2
                    && j[1] == i16::from(world)
                    && let Some(t) =
                        world_state::resolve_program(source.program_areas(), world, j[4] as u16)
                {
                    next.push((world, t.area, j[3] as u8, [j[4]; 3]));
                }
                next.extend(all(world));
                work.push((after, next, depth + 1));
            }
        }
    }
}

/// How many entries in a row a detour may take.
const DETOUR_DEPTH: usize = 3;

/// A room to read: world, area, entrance, requested programs.
type Room = (u8, u8, u8, [i16; 3]);

/// A room's setup for the detours, or None when the area has no scripts.
fn room_entries(
    source: &mut impl Source,
    progress: &Progress,
    world: u8,
    area: u8,
    entrance: u8,
    request: [i16; 3],
) -> Option<(AreaSetup, [i16; 3])> {
    source.scripts(world, area)?;
    setup(source, progress, world, area, entrance, request)
}

/// One room read as a detour: each entry live with its flag clear, each
/// flag recorded once. Returns every such entry's flag and jump.
fn detour_room(
    source: &mut impl Source,
    progress: &Progress,
    (world, area, entrance, request): Room,
    hop: usize,
    seen: &mut HashSet<u32>,
    out: &mut Vec<Branch>,
) -> Vec<(u32, Option<[i16; 6]>)> {
    let Some((s, programs)) = room_entries(source, progress, world, area, entrance, request) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for e in &s.events {
        if let Some(f) = e.flag.filter(|&f| f >= 0)
            && live(progress, e)
        {
            if seen.insert(f as u32) {
                out.push(Branch {
                    hop,
                    world,
                    area,
                    programs,
                    signal: e.signal,
                    flag: f as u32,
                });
            }
            found.push((f as u32, e.jump));
        }
    }
    found
}

fn walk_with(
    source: &mut impl Source,
    objects: &mut Objects,
    mut progress: Progress,
    tables: &WorldTables,
    max_hops: usize,
    until: Option<usize>,
    detours: bool,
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
    let mut jobs = 0usize;
    let mut battle: Option<Option<Vec<u8>>> = None;
    let mut worlds_seen: Vec<u8> = vec![w0];
    let mut detours_seen: HashSet<u32> = HashSet::new();
    let mut detours_expanded: HashSet<u32> = HashSet::new();
    let mut walk = Walk {
        hops: Vec::new(),
        branches: Vec::new(),
        detours: Vec::new(),
        pulsed: Vec::new(),
        order_flags: Vec::new(),
        other_order: Vec::new(),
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
        // An object the player uses: (world, area, programs, its flag).
        let mut object = None;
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
        // The room's arrival (`test_room::chest`): the area is seen, and a
        // Port Royal area sets its ship stage (FUN_1403a5330: ca01_on,
        // ca08_on, ca14_on, ca16_on).
        if !map {
            progress.see_area(place.world, place.area);
            progress.enter_stage_area(place.world, place.area);
        }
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
            // Before the player leaves the world: an object of it whose own
            // script sets a story flag still clear (a Final Mix mushroom,
            // there only for a while: Hollow Bastion's 9 between 507 and
            // 516).
            if place.world != world_state::WORLD_MAP
                && found.as_ref().is_none_or(|p| p.place.world != place.world)
            {
                object = object_flag(source, &progress, objects, place.world, &[]);
            }
            if object.is_none() && found.is_some() {
                progress = trial;
                pick = found;
            }
        }
        // Then a Coliseum cup its menu offers and the player has not won.
        if pick.is_none() && object.is_none() {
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
        // The player walks on to another area of the world, or fires an
        // entry that leaves it (a jump to another world or to the map):
        // first he uses an object of the world (Hollow Bastion's mushroom
        // 9, in hb04 only between 507 and 516).
        if object.is_none()
            && place.world != world_state::WORLD_MAP
            && pick.as_ref().is_some_and(|p| {
                let leaves = p.setup.events[p.index]
                    .jump
                    .is_some_and(|j| j[0] == 4 || (j[0] == 1 && j[1] != i16::from(place.world)));
                p.place.world == place.world && (p.reach == Reach::Walk || leaves)
            })
        {
            object = object_flag(source, &progress, objects, place.world, &[]);
        }
        // A mission's result is raised where an object of the place, whose
        // script sets a story flag still clear, started it (Hollow
        // Bastion's mushroom 13 and its HB02_KINOKO_ROX): the object first.
        if object.is_none()
            && let Some(p) = &pick
            && matches!(p.reach, Reach::Raised(s, _)
                if [MISSION_COMPLETE, MISSION_DEADBOSS, MISSION_FAILED].contains(&s))
        {
            let flags = place_flags(source, objects, p.place.world, p.place.area, &p.setup);
            object = clear_story_flag(&progress, &flags)
                .filter(|&f| !entry_sets(source, &progress, p.place.world, p.place.area, f))
                .map(|f| (p.place.world, p.place.area, p.programs, f));
        }
        // After the ending, an object any world spawns as the story stands
        // whose own script sets a story flag still clear (the Final Mix
        // mushrooms). [walk: the player uses an object once it is there, at
        // the latest when he leaves its world; the search reads every
        // place.]
        if pick.is_none() && object.is_none() && after_ending {
            object = object_flag(source, &progress, objects, place.world, &worlds_seen);
        }
        if let Some((world, area, programs, flag)) = object {
            let hop = Hop {
                world,
                area,
                entrance: 0,
                request: [-1; 3],
                programs,
                reach: Reach::Object(flag),
                flag: Some(flag as i16),
                event: None,
                jump: None,
                missions: Vec::new(),
                chests: Vec::new(),
            };
            if until == Some(walk.hops.len()) {
                walk.hops.push(hop);
                walk.stop = "until".into();
                return (walk, progress);
            }
            if world != place.world {
                world_exit(&setup0.events, &mut progress);
                progress.play_queued_world_events();
            }
            progress.set(flag);
            if spent.ever.insert(flag) {
                spent.now += 1;
            }
            walk.hops.push(hop);
            place = Place {
                world,
                area,
                entrance: 0,
                request: [-1; 3],
            };
            // A kind-4 jump's map still waits.
            pending = if map { -1 } else { EVENT_END };
            continue;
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
        let mut hop = Hop {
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
            chests: Vec::new(),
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
        for (i, other) in pick.setup.events.iter().enumerate() {
            if i != pick.index
                && let Some(f) = other.flag.filter(|&f| f >= 0)
                && live(&progress, other)
                && Some(f) != e.flag
            {
                walk.branches.push(Branch {
                    hop: walk.hops.len(),
                    world: place.world,
                    area: place.area,
                    programs: pick.programs,
                    signal: other.signal,
                    flag: f as u32,
                });
            }
        }
        // The state before the hop, for the order rule's other order.
        let (first, second, _, _) = ORDER_RULE;
        let before = (detours
            && walk.order_flags.is_empty()
            && !progress.test(first)
            && !progress.test(second))
        .then(|| progress.clone());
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
        hop.chests = take_treasures(
            &mut progress,
            source.treasures(),
            &mut taken,
            &e.gifts,
            &worlds_seen,
        );
        if e.signal == MISSION_COMPLETE {
            take_job_total(source, &mut progress, &mut jobs, &pick.setup.missions);
        }
        if matches!(e.signal, MISSION_COMPLETE | MINIGAME_RETRY | MINIGAME_QUIT) {
            take_work_flags(source, &mut progress, &pick.setup.missions);
        }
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
        if detours {
            scan_detours(
                source,
                &progress,
                place.world,
                walk.hops.len() - 1,
                (&mut detours_seen, &mut detours_expanded),
                &mut walk.detours,
            );
            // The walk ended the rule's second flag first: the first one
            // ending here instead gives the other flag.
            let (_, _, other, rule_world) = ORDER_RULE;
            if let Some(mut alt) = before
                && progress.test(second)
                && !progress.test(first)
            {
                alt.set(first);
                if alt.test(other) {
                    let hop = walk.hops.len() - 1;
                    walk.order_flags.push((hop, other));
                    let mut seen = HashSet::new();
                    for area in 0..progress::AREAS_PER_WORLD as u8 {
                        detour_room(
                            source,
                            &alt,
                            (rule_world, area, 0, [-1; 3]),
                            hop,
                            &mut seen,
                            &mut walk.other_order,
                        );
                    }
                }
            }
        }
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
                    if !progress.test(f) {
                        walk.pulsed.push((walk.hops.len() - 1, f));
                    }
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
