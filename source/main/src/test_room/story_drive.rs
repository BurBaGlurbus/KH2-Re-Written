//! `KH2RW_STORY_DRIVE=1` [Tour aid]: an unattended chain run from New Game
//! plays on by itself. The story walk (`area::story_chain::walk`) knows the
//! next entry the story fires; when the field stands idle the aid does what
//! a player would to reach it, plainest first, and logs each step
//! (`story_drive`) with what kind of stand-in it was:
//!
//! - the next step is in another room: Sora walks into the exit to it
//!   (`exit`), or into the exit toward it when the room is farther off in
//!   the same world (`exit` with `via`, room by room); a room no open way
//!   reaches is warped to (`warp`, scripted);
//! - the next step waits on a signal: Sora walks into each zone of the room
//!   that posts one (`zone`); he takes the reaction command of what raises
//!   it, a townsperson's or an examine point's talk (`talk`) or a gate
//!   (`gate`), with Triangle as a player does; in a mission he locks on
//!   once (`lock`); then the room's counted enemies go down (`defeat`,
//!   scripted); then the signal itself is raised (`raise`, scripted).
//!
//! While one of Twilight Town's jobs runs, the aid switches on the tour aids
//! that play it (`JOB_AIDS`, the recipes of T1390-T1394 and T1425-T1426)
//! and waits [`JOB_WAIT`] before any step of its own.
//!
//! An arrival entry fires by itself, so the aid waits for it. Nothing here
//! changes the game's rules: it stands in for a player's walking and
//! fighting, and the log says which steps were stood in for.

use super::room_area::AreaRes;
use super::room_state::Game;
use ::area::story_chain::{Hop, Reach, Walk};

/// Ticks the field stands idle before the first step, and between steps.
const FIRST: u64 = 300;
const EVERY: u64 = 300;
/// Two of those waits end sooner when nothing can come of them (in the kept
/// logs of two long runs 370 lock-ons were waited for in vain and 2 were
/// answered, and 241 of 438 defeats changed nothing): the lock-on's, unless
/// it is the lock-on itself the step waits for (signal 0x9e), and the
/// defeat's, once the stand-in has gone over the room four times and found
/// no one to put down.
const LOCK_WAIT: u64 = 30;
const LOCK_SIGNAL: i32 = 0x9e;
const EMPTY_WAIT: u64 = 120;
/// How far before an exit's zone Sora stands to walk in.
const BACK: f32 = 150.;

/// How long a job's own aids get before the steps above.
const JOB_WAIT: u64 = 7000;

/// The tour aids that play each job (`+n`: n ticks after the job starts).
const JOB_AIDS: &[(&str, &[(&str, &str)])] = &[
    ("TT06_WORK_LETTER", &[("KH2RW_BOARD_DELIVER", "+600")]),
    (
        "TT06_WORK_BAGGAGE",
        &[
            ("KH2RW_TOUR_CHASE", "F_TT030:90:10::-58,-4064"),
            ("KH2RW_TOUR_TAP_ATTACK", "6"),
        ],
    ),
    (
        "TT06_WORK_PERFORM",
        &[
            ("KH2RW_TOUR_CHASE", "F_TT020:60:10"),
            ("KH2RW_TOUR_TAP_ATTACK", "8"),
        ],
    ),
    (
        "TT07_WORK_POSTER",
        &[
            ("KH2RW_TOUR_RC_SHAPE", "448,449"),
            ("KH2RW_TOUR_RC_ROTATE", "40"),
            ("KH2RW_RC_PRESS", "*"),
        ],
    ),
    ("TT07_WORK_WORM", &[]),
    (
        "TT07_WORK_CLEAN",
        &[
            ("KH2RW_TOUR_CHASE", "F_TT040/F_TT120/F_TT130:60:10"),
            ("KH2RW_TOUR_TAP_ATTACK", "8"),
        ],
    ),
];

/// The job whose aids are on.
static JOB: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// Switches the aids to `job`'s (none: all off); true when `job` has some.
fn job_aids(game: &mut Game, job: Option<&str>, tick: u64) -> bool {
    let aids = job.and_then(|j| JOB_AIDS.iter().find(|(n, _)| *n == j));
    let mut on = JOB.lock().unwrap_or_else(|e| e.into_inner());
    let want = aids.map(|(n, _)| (*n).to_owned());
    if *on != want {
        for (_, list) in JOB_AIDS {
            for (name, _) in *list {
                visual::env::set(name, None);
            }
        }
        if let Some((_, list)) = aids {
            for (name, value) in *list {
                let value = match value.strip_prefix('+') {
                    Some(n) => (tick + n.parse::<u64>().unwrap_or(0)).to_string(),
                    None => (*value).to_owned(),
                };
                visual::env::set(name, Some(&value));
            }
        }
        game.event(serde_json::json!({"event":"story_drive_job","tick":tick,"job":want}));
        *on = want;
    }
    aids.is_some()
}

#[derive(Default)]
struct Drive {
    /// The area load the steps below were taken in.
    load: u32,
    /// The tick that load was first seen.
    since: u64,
    /// The next step's index when the room was entered, and the steps
    /// taken for it.
    hop: Option<usize>,
    tried: Vec<u16>,
    /// The talks and gates among `tried`.
    reactions: Vec<u16>,
    /// The other places round the talk or gate Sora was stood at, nearest
    /// its height last, and the tick he moves to the next.
    stand: Option<Places>,
    /// The periods waited for a window the room opened by itself.
    window_waits: u8,
    /// The periods a running fight was left to the defeat stand-in.
    fight_waits: u8,
    /// The periods the drive played a fight itself, and those among the
    /// last in which no fighter went down.
    play_waits: u8,
    play_idle: u8,
    /// The doors walked into for an entry any door answers.
    doors: u8,
    defeated: bool,
    raised: bool,
    warped: bool,
    flagged: bool,
    stuck: bool,
    locked: bool,
    /// The tick the wait after a lock-on or a defeat may end early.
    lock_until: Option<u64>,
    empty_until: Option<u64>,
    /// When a mission's end was first seen.
    end_seen: Option<u64>,
    /// When a talk was first seen running.
    talk_seen: Option<u64>,
}

static WALK: std::sync::OnceLock<Option<Walk>> = std::sync::OnceLock::new();

/// The story walk from New Game. It takes seconds and is the same all run
/// long, so it is made once; the world map's landing aid asks for it too.
pub fn walk(source: &crate::area::AreaSource) -> Option<&'static Walk> {
    WALK.get_or_init(|| source.story_walk(None).map(|(w, _)| w))
        .as_ref()
}
static STATE: std::sync::Mutex<Option<Drive>> = std::sync::Mutex::new(None);
/// Set while the drive has the room's counted enemies go down.
static DEFEAT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Set when the command the drive asked for was refused because of the
/// battle flag (`reaction_command`): enemies are about, and a player would
/// fight before he talks or opens the gate.
static IN_BATTLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Set once a command is taken (`reaction_command`): Sora stays where he is.
static TOOK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A reaction command was taken.
pub fn took() {
    if enabled() {
        TOOK.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// How long Sora stands at one place by a talk or gate before the next
/// (the offer follows him within a tick, the press comes every 10), and
/// how many places: together inside the two periods a command is asked for.
const SIDE: u64 = 30;
const SIDES: usize = 18;

/// The command the drive asked for was refused in battle.
pub fn refused_in_battle() {
    if enabled() {
        IN_BATTLE.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

pub fn enabled() -> bool {
    visual::env::is_set("KH2RW_STORY_DRIVE") && super::story_events::enabled()
}

/// Whether the drive has the counted enemies go down (read by
/// `area_enemies`'s `KH2RW_TOUR_DEFEAT` path).
pub fn defeating() -> bool {
    DEFEAT.load(std::sync::atomic::Ordering::Relaxed)
}

/// The step to work toward: the first of the walk whose flag the story has
/// not set, or a step without a flag before it that the room stands at (its
/// place and programs: a job board's choice, signal 0x3c, starts the job's
/// programs in the same room).
fn next(walk: &Walk, area: &AreaRes) -> Option<usize> {
    if super::story_fights::on() {
        return super::story_fights::step();
    }
    let progress = area.source.progress();
    let flagged = |h: &Hop| h.flag.filter(|&f| f >= 0);
    // The first step whose flag is not set, never one before a step the
    // drive has already passed: some flags switch each other off (Space
    // Paranoids' TRON_IN clears TRON_OUT, steps 609 and 607), and the walk
    // would go back to the older step for ever.
    let floor = floor();
    // A clear save has the ending behind it: the secret movies' flags stay
    // unset when they were not earned (steps 977 and 979), and the walk
    // does not go back to the ending's world for them. (The second clear
    // flag's own script clears it again: the first is the mark.)
    let cleared = crate::ending::CLEAR_FLAGS.iter().any(|&f| progress.test(f));
    let index = walk.hops.iter().skip(floor).position(|h| {
        flagged(h).is_some_and(|f| !progress.test(f as u32))
            && !(cleared && h.world == crate::ending::CHAIN_START.0)
    })? + floor;
    FLOOR.store(index, std::sync::atomic::Ordering::Relaxed);
    let from = walk.hops[..index]
        .iter()
        .rposition(|h| flagged(h).is_some())
        .map_or(0, |i| i + 1);
    let c = &area.current;
    let taken = TAKEN.lock().unwrap_or_else(|e| e.into_inner());
    Some(
        (from..index)
            .find(|&i| {
                let h = &walk.hops[i];
                // An unflagged arrival in this room at these programs has
                // played already: its event is what brought the room here
                // (Atlantica's lm02 event 900 before its second song).
                (h.world, h.area, h.programs) == (c.world, c.area, c.programs)
                    && !taken.contains(&i)
                    && !matches!(h.reach, Reach::Arrival(0))
            })
            .unwrap_or(index),
    )
}

/// The step `next` last found: the walk does not go back before it.
static FLOOR: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// The walk's index the drive does not go back before (`FLOOR`); the world
/// map's landing aid starts there too. A run started at
/// `KH2RW_STORY_STEP=<n>` begins it at step n + 1; one going on from a
/// checkpoint begins where the run that kept it was (`story_checkpoint`).
pub fn floor() -> usize {
    static START: std::sync::Once = std::sync::Once::new();
    START.call_once(|| {
        if let Some(state) = super::story_checkpoint::resumed() {
            restore(&state["drive"]);
        } else if let Some(n) =
            visual::env::var("KH2RW_STORY_STEP").and_then(|v| v.trim().parse::<usize>().ok())
        {
            FLOOR.store(n, std::sync::atomic::Ordering::Relaxed);
        }
    });
    FLOOR.load(std::sync::atomic::Ordering::Relaxed)
}

/// What the drive keeps from room to room (`story_checkpoint`).
pub fn kept_state() -> serde_json::Value {
    serde_json::json!({"floor":floor(),
        "taken":*TAKEN.lock().unwrap_or_else(|e| e.into_inner()),
        "opened":*OPENED.lock().unwrap_or_else(|e| e.into_inner()),
        "fell":*FELL.lock().unwrap_or_else(|e| e.into_inner())})
}

/// Puts `kept_state` back.
fn restore(state: &serde_json::Value) {
    let numbers = |key: &str| -> Vec<usize> {
        let list = state[key].as_array().into_iter().flatten();
        list.filter_map(|n| n.as_u64().map(|n| n as usize))
            .collect()
    };
    let floor = state["floor"].as_u64().unwrap_or(0) as usize;
    FLOOR.store(floor, std::sync::atomic::Ordering::Relaxed);
    *TAKEN.lock().unwrap_or_else(|e| e.into_inner()) = numbers("taken");
    *OPENED.lock().unwrap_or_else(|e| e.into_inner()) =
        numbers("opened").into_iter().map(|n| n as u16).collect();
    *FELL.lock().unwrap_or_else(|e| e.into_inner()) = state["fell"].as_u64().map(|n| n as usize);
}

/// Steps without a flag the drive has raised: the room comes back to the
/// same programs for the next of them (the three recaps' doors in tt27,
/// signals 10, 0xb and 0xc).
static TAKEN: std::sync::Mutex<Vec<usize>> = std::sync::Mutex::new(Vec::new());

/// The step without a flag the drive works toward, and the signal it waits
/// for.
static WAITING: std::sync::Mutex<Option<(usize, i32)>> = std::sync::Mutex::new(None);

/// The signal the drive's step without a flag waits for (the mission end
/// list's row, `mission_choice`).
pub fn waits_for() -> Option<i32> {
    let waiting = *WAITING.lock().unwrap_or_else(|e| e.into_inner());
    waiting.filter(|_| enabled()).map(|(_, signal)| signal)
}

/// An entry of the room answered `signal` (`story_events`): a step without
/// a flag that waited for it is taken, whoever raised the signal. The
/// drive's own raise marks it too; a talk, a gate, a door or a screen's
/// row the drive played raises it from the game's side, and without this
/// the room came back to the same step for ever (tt27's first recap,
/// step 193, was asked for seventy times).
pub fn answered(signal: i32) {
    if !enabled() {
        return;
    }
    let waiting = *WAITING.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((index, want)) = waiting
        && want == signal
    {
        let mut taken = TAKEN.lock().unwrap_or_else(|e| e.into_inner());
        if !taken.contains(&index) {
            taken.push(index);
        }
    }
}

/// Sora is in the room of a step that is raised there: the unattended
/// stick stays centred, so its wandering does not walk him out through
/// another exit before the step is reached (`hold`).
static HOLD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The step Sora fell on (a game over while the drive waited for it): on
/// the retry the drive stands in for the fight first, before its zones.
static FELL: std::sync::Mutex<Option<usize>> = std::sync::Mutex::new(None);

/// Sora fell (`game_over`): the drive's current step is retried with the
/// fight stood in for first.
pub fn fell() {
    if !enabled() {
        return;
    }
    super::story_fights::fell();
    let hop = STATE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .and_then(|d| d.hop);
    *FELL.lock().unwrap_or_else(|e| e.into_inner()) = hop;
}

/// A new room part of the one-window host: its ticks and area loads start
/// again, so the last part's room clock and tries are dropped.
pub fn part_start() {
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = None;
    take(None);
    WANT.store(-1, std::sync::atomic::Ordering::Relaxed);
    ROW.store(-1, std::sync::atomic::Ordering::Relaxed);
    HOLD.store(false, std::sync::atomic::Ordering::Relaxed);
    PLAY.store(false, std::sync::atomic::Ordering::Relaxed);
    *FOES.lock().unwrap_or_else(|e| e.into_inner()) = (Vec::new(), None);
}

/// Whether the unattended stick is held centred (`HOLD`).
pub fn hold() -> bool {
    enabled() && HOLD.load(std::sync::atomic::Ordering::Relaxed)
}

/// The reaction command the drive takes with Triangle: its owner
/// (`reaction_command::TALK`, a gate's) and the tick it stops trying at.
static TAKE: std::sync::Mutex<Option<(u32, u64)>> = std::sync::Mutex::new(None);

/// The signal the drive's talk is after (its choice row); -1 before the
/// drive's first talk in the room.
static WANT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);

fn take(owner: Option<(u32, u64)>) {
    *TAKE.lock().unwrap_or_else(|e| e.into_inner()) = owner;
    if owner.is_none() {
        *TALKER.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

/// Where the talker the drive wants stands. The room offers one talk at a
/// time, the nearest one's, and every talk has the same owner key: the
/// press is for this one only (tt27's seated boy and the book beside him).
static TALKER: std::sync::Mutex<Option<[f32; 3]>> = std::sync::Mutex::new(None);

/// Whether the drive presses Triangle at `tick` on the command `owner`
/// offers (`reaction_command::tour_press`): the one it stood Sora at for the
/// step's signal, every 10 ticks.
/// The answer signal the drive wants from the world screen it opened (a
/// job board's row, a terminal's), or -1.
static ROW: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);

/// The row answer the drive wants on the open world screen
/// (`world_menu_room`'s presses), if any.
pub fn row() -> Option<i32> {
    let row = ROW.load(std::sync::atomic::Ordering::Relaxed);
    (enabled() && row >= 0).then_some(row)
}

/// The signals that open a row screen one of whose rows answers with
/// `signal` in this room (the job board's rows follow the area). Several
/// screens answer with the same numbers; the room holds one of them.
fn screens_for(area: &AreaRes, signal: i32) -> impl Iterator<Item = i32> + '_ {
    [0x4f, 0x57, 0x58, 0x46, 0x59, 0x16, 0x62, 0x64]
        .into_iter()
        .filter(move |&open| {
            let Some(visual::world_menu::Kind::Rows(name)) = visual::world_menu::for_signal(open)
            else {
                return false;
            };
            super::world_menu_room::row_spec(name, Some(area))
                .is_some_and(|spec| spec.answers().contains(&signal))
        })
}

/// Whether a reaction command is still being asked for.
fn taking(tick: u64) -> bool {
    TAKE.lock()
        .unwrap_or_else(|e| e.into_inner())
        .is_some_and(|(_, until)| tick < until)
}

/// The most periods a running fight is left to the defeat stand-in before
/// the step's signal is raised for it.
const FIGHT_WAITS: u8 = 4;

/// The most periods the drive plays a fight itself before the defeat
/// stand-in, and the periods with no fighter down after which it gives the
/// fight up (a boss's health is beyond a minute of blows).
const PLAY_WAITS: u8 = 12;
const PLAY_IDLE: u8 = 2;
/// How near (scene units, on the ground) Sora runs to a fighter before he
/// stands and strikes, and how near he strikes from.
const REACH: f32 = 110.;
const STRIKE: f32 = 260.;

/// The drive is playing the room's fight: Sora runs at the nearest fighter
/// and strikes it (`chase`, `attack`).
static PLAY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The fighters that went down while the drive played, since it last looked.
static PLAY_DOWN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// The fighters standing in the room (their actor ids) and how the nearest
/// lies from Sora (scene x, z), as `area_enemies` last saw them.
type Foes = (Vec<u64>, Option<[f32; 2]>);
static FOES: std::sync::Mutex<Foes> = std::sync::Mutex::new((Vec::new(), None));

/// The fighters standing now and the nearest one's offset from Sora
/// (`area_enemies`, every few ticks). One that stood at the last look and
/// is gone went down; it is counted while the drive plays.
pub fn foes(standing: Vec<u64>, nearest: Option<[f32; 2]>) {
    let mut foes = FOES.lock().unwrap_or_else(|e| e.into_inner());
    if PLAY.load(std::sync::atomic::Ordering::Relaxed) {
        let down = foes.0.iter().filter(|id| !standing.contains(id)).count();
        PLAY_DOWN.fetch_add(down as u32, std::sync::atomic::Ordering::Relaxed);
    }
    *foes = (standing, nearest);
}

/// The way (scene x, z) Sora runs while the drive plays a fight: at the
/// nearest fighter, until he is within reach of it.
pub fn chase() -> Option<[f32; 2]> {
    if !PLAY.load(std::sync::atomic::Ordering::Relaxed) {
        return None;
    }
    let [x, z] = FOES.lock().unwrap_or_else(|e| e.into_inner()).1?;
    let far = x.hypot(z);
    (far > REACH).then(|| [x / far, z / far])
}

/// The enemies the defeat stand-in put down since the drive last looked.
static DOWN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The defeat stand-in put `n` enemies down (`area_enemies`).
pub fn downed(n: usize) {
    DOWN.fetch_add(n as u32, std::sync::atomic::Ordering::Relaxed);
    DOWN_LATELY.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Enemies went down since the drive last thought of a door: the fight is
/// not over.
static DOWN_LATELY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the drive is asking for a talk now (the search's log of it).
pub fn wants_talk(tick: u64) -> bool {
    enabled()
        && TAKE
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some_and(|(o, until)| o == super::reaction_command::TALK && tick < until)
}

pub fn takes(owner: u32, tick: u64, talker: Option<[f32; 3]>, field: bool) -> bool {
    use super::reaction_command::{GATE, SORA};
    enabled()
        && tick.is_multiple_of(10)
        && TAKE
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some_and(|(o, until)| {
                // (A gate's command may be offered by the object that
                // stands on it, Space Paranoids' tournament terminal: in
                // the field, with no fight on, that one is taken too.)
                tick < until
                    && (o == owner || field && owner < SORA && (GATE..GATE + 0x100).contains(&o))
            })
        && (owner != super::reaction_command::TALK
            || match (*TALKER.lock().unwrap_or_else(|e| e.into_inner()), talker) {
                (Some(want), Some(now)) => {
                    bevy::math::Vec3::from_array(want).distance(bevy::math::Vec3::from_array(now))
                        < 5.
                }
                _ => true,
            })
}

/// Whether a field talk's windows page on by themselves, as a player reads
/// on: once the drive has started a talk in this room.
pub fn pages() -> bool {
    enabled() && WANT.load(std::sync::atomic::Ordering::Relaxed) >= 0
}

/// The choice row the drive decides among `rows` (their signals): the one
/// that raises the step's signal.
pub fn choice_row(rows: &[i32]) -> Option<usize> {
    let want = WANT.load(std::sync::atomic::Ordering::Relaxed);
    (enabled() && want >= 0)
        .then(|| rows.iter().position(|&s| s == want))
        .flatten()
}

/// Where the talker of try `id` stands (`reaction_for`'s ids), as the room
/// keeps its talker's place.
fn talker_of(area: &AreaRes, id: u16) -> Option<[f32; 3]> {
    let c = &area.current;
    let k = usize::from(id & 0xfff);
    match id & 0xf000 {
        0x8000 => c.npcs.get(k).map(|n| n.position.to_array()),
        0x9000 => c.talk_points.get(k).map(|p| p.position.to_array()),
        _ => None,
    }
}

/// What in the room raises `signal` when its reaction command is taken, not
/// yet tried: a townsperson or a talk point whose script raises it (an op-3
/// signal or a choice row), or a gate. The try's id, how it is logged, the
/// command's owner, its place and how far from it Sora stands.
fn reaction_for(
    area: &AreaRes,
    tried: &[u16],
    signal: i32,
) -> Option<(u16, &'static str, u32, bevy::math::Vec3, f32)> {
    use super::reaction_command::{GATE, TALK};
    use visual::dialogue::Op;
    let c = &area.current;
    let raises = |talk: u16| {
        c.scripts.get(&talk).is_some_and(|ops| {
            ops.iter().any(|op| match op {
                Op::Signal(n) => i64::from(*n) == i64::from(signal),
                Op::Message(id) => c
                    .lines
                    .get(id)
                    .is_some_and(|t| visual::dialogue::message_choices(t).contains(&signal)),
                _ => false,
            })
        })
    };
    let fresh = |id: u16| !tried.contains(&id);
    let person = c.npcs.iter().enumerate().find_map(|(i, n)| {
        let id = 0x8000 | i as u16;
        (n.alive && n.talk != 0 && fresh(id) && raises(n.talk))
            .then_some((id, "talk", TALK, n.position, 40.))
    });
    let point = || {
        c.talk_points.iter().enumerate().find_map(|(k, p)| {
            let id = 0x9000 | k as u16;
            (fresh(id) && raises(p.talk)).then(|| {
                let out = (f32::from(p.shape.radius) * 0.5).clamp(10., 60.);
                (id, "talk", TALK, p.centre(), out)
            })
        })
    };
    let gate = || {
        c.gates.iter().enumerate().find_map(|(k, g)| {
            let id = 0xa000 | k as u16;
            (fresh(id) && g.signal == signal).then(|| {
                let out = (f32::from(g.shape.radius) * 0.5).clamp(10., 60.);
                (id, "gate", GATE + k as u32, g.position, out)
            })
        })
    };
    person.or_else(point).or_else(gate)
}

/// The places left to try by a talk or gate (each with the heading that
/// faces it) and the tick of the next move.
type Places = (Vec<([f32; 3], f32)>, u64);

/// Stands Sora by `at`, on the floor and facing it, as a player walks up to
/// it. A command is dimmed from the wrong side (the row's cones,
/// `reaction_command::score`; a seated person's shape lies before him, so
/// too near is the wrong side as well), and the floor a player talks from
/// may be a stage or a step: the places are 8 sides at `out` and farther
/// out, on the floor under the thing and on the one above it. The first is
/// the one nearest its height, his own side first among equals; the others
/// are kept in `rest` for `tick`'s walk round it.
fn stand_at(
    game: &mut Game,
    rest: &mut Option<Places>,
    at: bevy::math::Vec3,
    out: f32,
    tick: u64,
) -> [f32; 3] {
    let sora = bevy::math::Vec3::from_array(game.sora.player.position);
    let mut away = sora - at;
    away.y = 0.;
    let away = away.try_normalize().unwrap_or(bevy::math::Vec3::X);
    let swims = game.sora.player.merman_tuning.is_some();
    let mut places: Vec<(f32, usize, [f32; 3], f32)> = Vec::new();
    for (ring, far) in [out, out + 60.].into_iter().enumerate() {
        for k in 0..8usize {
            // 0, 45, -45, 90, -90 ... degrees from his own side.
            let turn = k.div_ceil(2) as f32 * std::f32::consts::FRAC_PI_4;
            let turn = if k % 2 == 0 { -turn } else { turn };
            let dir = bevy::math::Quat::from_rotation_y(turn) * away;
            let p = at + dir * far;
            for above in [60., 400.] {
                let floor = player::World::floor(&game.world, p.x, p.z, p.y + above);
                // A swimmer comes up to it in the water (Atlantica's
                // people float well above the sea bed).
                let floor = if swims {
                    Some(floor.map_or(p.y, |y| y.max(p.y)))
                } else {
                    floor
                };
                let Some(y) = floor else {
                    continue;
                };
                if places
                    .iter()
                    .any(|q| q.2[0] == p.x && q.2[2] == p.z && q.2[1] == y)
                {
                    continue;
                }
                // (Heights within 20 of each other count as one level.)
                let level = ((y - at.y).abs() / 20.).floor();
                places.push((level, ring * 8 + k, [p.x, y, p.z], (-dir.x).atan2(-dir.z)));
            }
        }
    }
    places.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    places.truncate(SIDES);
    let (to, yaw) = match places.first() {
        Some(&(_, _, to, yaw)) => (to, yaw),
        None => (
            on_floor(game, (at + away * out).to_array()),
            (-away.x).atan2(-away.z),
        ),
    };
    game.sora.player.position = to;
    game.sora.player.yaw = yaw;
    TOOK.store(false, std::sync::atomic::Ordering::Relaxed);
    *rest = Some((
        places.iter().skip(1).rev().map(|p| (p.2, p.3)).collect(),
        tick + SIDE,
    ));
    to
}

/// The exit point of this room that leads to `hop`'s room.
fn exit_to(area: &AreaRes, hop: &Hop, tried: &[u16]) -> Option<(u16, [f32; 3], f32)> {
    exit_to_room(area, (hop.world, hop.area), tried)
}

/// The zone of an exit point that takes Sora out (option 0, FUN_1403ffb40).
/// Its other zones only show where the door leads, and one of those may be
/// the point's first: Sora walked into bb12's and tt30's and stood there.
fn jump_zone(o: &::area::SpawnObject) -> Option<&::area::zone::Zone> {
    o.zones.iter().find(|z| z.option == 0)
}

/// An exit point's direction argument and zones, for the log: an exit that
/// did not take Sora out is read from them.
fn zones_of(area: &AreaRes, id: u16) -> serde_json::Value {
    let point = area
        .current
        .state
        .objects
        .iter()
        .find(|o| o.point.kind == 1 && o.point.id == id);
    point.map_or(serde_json::Value::Null, |o| {
        let zones: Vec<_> = o
            .zones
            .iter()
            .map(|z| {
                serde_json::json!({"option":z.option,"shape":format!("{:?}", z.shape),
                    "center":z.center,"half":z.half,"rot_y":z.rot_y})
            })
            .collect();
        serde_json::json!({"direction":o.point.exit_zone_arg(),"zones":zones})
    })
}

/// The exit points of this room, the open ones or all of them: each one's
/// id, the room it leads to and its zone. An open one's room is not shut
/// by the story (`Progress::blocked`: the exit answers with the reason).
fn exits(area: &AreaRes, open: bool) -> impl Iterator<Item = (u16, (u8, u8), [f32; 3], f32)> + '_ {
    let world = area.current.world;
    let shut = area.source.blocked_destinations();
    area.current.state.objects.iter().filter_map(move |o| {
        if o.point.kind != 1 || open && (o.flags & 2 == 0 || o.flags & 1 != 0) {
            return None;
        }
        let to = match o.point.exit_area() {
            100 => (0x12, 1),
            101 => (2, 40),
            a => (world, a),
        };
        if open && shut.contains(&to) {
            return None;
        }
        jump_zone(o).map(|z| (o.point.id, to, z.center, z.rot_y))
    })
}

/// The exit point of this room that leads to `room`, not yet walked into.
fn exit_to_room(area: &AreaRes, room: (u8, u8), tried: &[u16]) -> Option<(u16, [f32; 3], f32)> {
    exits(area, true)
        .find(|&(id, to, ..)| to == room && !tried.contains(&id))
        .map(|(id, _, at, rot_y)| (id, at, rot_y))
}

/// Sora is stood `BACK` before exit `id` (its zone's centre and heading,
/// engine axes) and walks in, as `KH2RW_TOUR_GOTO` with a `back`. Returns
/// the place.
fn walk_into(
    game: &mut Game,
    drive: &mut Drive,
    tick: u64,
    id: u16,
    [x, y, z]: [f32; 3],
    rot_y: f32,
) -> [f32; 3] {
    drive.tried.push(id);
    // The way in (`direction_ok`'s heading, z flipped to the scene's).
    let way = ::area::forward(-rot_y - std::f32::consts::FRAC_PI_2);
    let to = on_floor(game, [x - way[0] * BACK, -y, -z + way[2] * BACK]);
    game.sora.player.position = to;
    game.sora.player.yaw = way[0].atan2(-way[2]);
    super::area_enemies::walk_in(tick + 90, [way[0], -way[2]]);
    to
}

/// The most rooms walked through toward one step before the warp.
const ROUTE_ROOMS: u8 = 8;

/// The step being walked to and the rooms walked through for it.
static ROUTED: std::sync::Mutex<(usize, u8)> = std::sync::Mutex::new((usize::MAX, 0));

/// Whether Sora is being walked room by room to step `index`'s room: the
/// unattended stick is held meanwhile, since its wandering took him out
/// another exit of each room on the way before the drive's next period
/// (tt07 to tt08 by tt06: eight rooms to and fro, then the warp).
fn on_the_way(index: usize) -> bool {
    let routed = ROUTED.lock().unwrap_or_else(|e| e.into_inner());
    routed.0 == index && routed.1 > 0
}

/// The room to walk into from `here` on the shortest way to `to` through
/// the world's rooms: this room's open exits, then each other room's as its
/// scripts open them for the story now (`AreaSource::area_exits`). A door
/// the game opens only once the room is come into is not known here.
fn route(area: &mut AreaRes, here: (u8, u8), to: (u8, u8)) -> Option<(u8, u8)> {
    if here.0 != to.0 {
        return None;
    }
    let world = here.0;
    let shut = area.source.blocked_destinations();
    let from_here: Vec<u8> = exits(area, true)
        .filter(|&(_, room, ..)| room.0 == world)
        .map(|(_, room, ..)| room.1)
        .collect();
    // Breadth first; each room remembers the first step taken and how far
    // it is.
    let mut seen = vec![here.1];
    let mut queue: std::collections::VecDeque<(u8, Option<u8>, u8)> =
        std::collections::VecDeque::from([(here.1, None, 0)]);
    while let Some((room, first, far)) = queue.pop_front() {
        if room == to.1 {
            return first.map(|a| (world, a));
        }
        if far >= ROUTE_ROOMS {
            continue;
        }
        let next = if room == here.1 {
            from_here.clone()
        } else {
            area.source.area_exits(world, room).unwrap_or_default()
        };
        for n in next {
            if n < 100 && !seen.contains(&n) && !shut.contains(&(world, n)) {
                seen.push(n);
                queue.push_back((n, first.or(Some(n)), far + 1));
            }
        }
    }
    None
}

/// The door of this room with point id `point` (a door raises signal 1 with
/// its point id, FUN_1403ffb40), not yet walked into. A negative `point` is
/// an entry any door answers: the first door that has no entry of its own
/// (an entry whose argument is the door's id answers before it,
/// `area::script::find_entry`).
fn door(
    area: &AreaRes,
    tried: &[u16],
    point: i32,
    onward: Option<&Hop>,
) -> Option<(u16, [f32; 3], f32)> {
    let own = |id: u16| {
        area.current
            .state
            .setup
            .events
            .iter()
            .any(|e| e.signal == 1 && e.spawn_id == i32::from(id))
    };
    // Where the entry jumps nowhere the door's own way stands: the door to
    // the walk's next room first.
    if point < 0
        && let Some(found) = onward
            .filter(|h| (h.world, h.area) != (area.current.world, area.current.area))
            .and_then(|h| exit_to(area, h, tried))
            .filter(|&(id, ..)| !own(id))
    {
        return Some(found);
    }
    area.current.state.objects.iter().find_map(|o| {
        (o.point.kind == 1
            && o.flags & 2 != 0
            && o.flags & 1 == 0
            && !tried.contains(&o.point.id)
            && if point < 0 {
                !own(o.point.id)
            } else {
                i32::from(o.point.id) == point
            })
        .then(|| jump_zone(o).map(|z| (o.point.id, z.center, z.rot_y)))
        .flatten()
    })
}

/// A zone point of this room that posts the step's signal, not yet walked into.
fn zone(area: &AreaRes, tried: &[u16], signal: i32) -> Option<(u16, [f32; 3])> {
    area.current.state.objects.iter().find_map(|o| {
        // Only a zone that raises the step's own signal: another one
        // fires a later step's event out of turn (hb10's zone 169 raised
        // signal 0xa, event 203, before step 568's signal 9).
        (o.point.kind == 3
            && o.flags & 2 != 0
            && o.flags & 1 == 0
            && !tried.contains(&o.point.id)
            && i64::from(o.point.header_word()) == i64::from(signal))
        .then(|| o.zones.first().map(|z| (o.point.id, z.center)))
        .flatten()
    })
}

/// The spot on the floor under or over `p` (a zone's centre may lie
/// below the floor or above it).
fn on_floor(game: &Game, p: [f32; 3]) -> [f32; 3] {
    let y = player::World::floor(&game.world, p[0], p[2], p[1] + 400.).unwrap_or(p[1]);
    [p[0], y, p[2]]
}

/// Whether Sora presses Attack at `tick` (the autoplay's own presses
/// aside): `KH2RW_TOUR_TAP_ATTACK`'s every n ticks while a job's aids have
/// it on, else every 20 while a mission runs, as a player fights.
pub fn attack(game: &Game, tick: u64) -> bool {
    if tick < 300 {
        return false;
    }
    match visual::env::var("KH2RW_TOUR_TAP_ATTACK")
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|&n| n > 0)
    {
        Some(n) => tick.is_multiple_of(n),
        None if super::story_fights::on() => super::story_fights::attack(tick),
        // In a fight the drive plays he strikes once a fighter is near
        // (a swing at nothing stops his run at it).
        None if PLAY.load(std::sync::atomic::Ordering::Relaxed) => {
            tick.is_multiple_of(20)
                && FOES
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .1
                    .is_some_and(|[x, z]| x.hypot(z) < STRIKE)
        }
        None => game.mission.is_some() && tick.is_multiple_of(20),
    }
}

/// The camp's pad while the drive runs: a camp the story opened (a party
/// notice) is answered with Cancel every 40 ticks and closed with START
/// every 200, as a player puts it away; a closed camp is left shut.
pub fn camp_press(open: bool, tick: u64) -> u64 {
    if !open {
        0
    } else if tick.is_multiple_of(200) {
        0x2
    } else if tick.is_multiple_of(40) {
        0x8
    } else {
        0
    }
}

/// One field tick (from `area_enemies::tick`, which has the room's points).
pub fn tick(game: &mut Game, area: &mut AreaRes, tick: u64) {
    if !enabled() {
        return;
    }
    let Some(walk) = walk(&area.source) else {
        return;
    };
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let drive = guard.get_or_insert_with(Drive::default);
    if drive.load != area.loads || drive.since == 0 {
        *drive = Drive {
            load: area.loads,
            since: tick.max(1),
            ..Drive::default()
        };
        DEFEAT.store(false, std::sync::atomic::Ordering::Relaxed);
        IN_BATTLE.store(false, std::sync::atomic::Ordering::Relaxed);
        TOOK.store(false, std::sync::atomic::Ordering::Relaxed);
        take(None);
        WANT.store(-1, std::sync::atomic::Ordering::Relaxed);
        ROW.store(-1, std::sync::atomic::Ordering::Relaxed);
    }
    if area.pending.is_some() || area.transition.is_some() {
        return;
    }
    // A talk the drive asked for runs to its end before the next step (for
    // a minute at most: a talk that never ends is stood in for). A window
    // the room opens by itself is not waited for: the unattended run walks
    // on meanwhile, and a step that needs the room's programs would be
    // reached by a door instead.
    if game.talking
        && WANT.load(std::sync::atomic::Ordering::Relaxed) >= 0
        && TOOK.load(std::sync::atomic::Ordering::Relaxed)
    {
        take(None);
        let seen = *drive.talk_seen.get_or_insert(tick);
        if tick < seen + 3600 {
            drive.since = tick;
            return;
        }
    } else {
        drive.talk_seen = None;
    }
    // While the command the drive stood Sora at is asked for and not taken,
    // he goes round it, one side every `SIDE` ticks.
    if let Some((places, at)) = drive.stand.as_mut() {
        if !taking(tick) || TOOK.load(std::sync::atomic::Ordering::Relaxed) {
            drive.stand = None;
        } else if tick >= *at
            && let Some((to, yaw)) = places.pop()
        {
            *at = tick + SIDE;
            game.sora.player.position = to;
            game.sora.player.yaw = yaw;
            game.event(serde_json::json!({"event":"story_drive_side","tick":tick,"to":to}));
        }
    }
    let Some(index) = next(walk, area) else {
        HOLD.store(false, std::sync::atomic::Ordering::Relaxed);
        return;
    };
    if !super::story_fights::on() {
        open_chests(game, area, &walk.hops[..index], tick);
    }
    {
        let hop = &walk.hops[index];
        *WAITING.lock().unwrap_or_else(|e| e.into_inner()) = match hop.reach {
            Reach::Raised(signal, _) if hop.flag.is_none_or(|f| f < 0) => Some((index, signal)),
            _ => None,
        };
        let here = (hop.world, hop.area) == (area.current.world, area.current.area);
        HOLD.store(
            here && matches!(hop.reach, Reach::Raised(..)) || !here && on_the_way(index),
            std::sync::atomic::Ordering::Relaxed,
        );
    }
    // A step fired, or a mission's end is on its way to the entries (its
    // overlays first): the room's clock starts again.
    // (For 20 s at most: an end that never reaches them is stood in for.)
    if game.mission.as_ref().is_some_and(|m| m.end.is_some()) {
        let seen = *drive.end_seen.get_or_insert(tick);
        if tick < seen + 1200 {
            drive.since = tick;
        }
    }
    if drive.hop != Some(index) {
        drive.hop = Some(index);
        drive.since = tick;
        drive.tried.clear();
        drive.reactions.clear();
        drive.stand = None;
        drive.window_waits = 0;
        drive.fight_waits = 0;
        drive.play_waits = 0;
        drive.play_idle = 0;
        PLAY.store(false, std::sync::atomic::Ordering::Relaxed);
        PLAY_DOWN.store(0, std::sync::atomic::Ordering::Relaxed);
        drive.doors = 0;
        DOWN_LATELY.store(false, std::sync::atomic::Ordering::Relaxed);
        DOWN.store(0, std::sync::atomic::Ordering::Relaxed);
        drive.defeated = false;
        drive.raised = false;
        drive.flagged = false;
        drive.stuck = false;
        drive.locked = false;
        drive.lock_until = None;
        drive.empty_until = None;
        DEFEAT.store(false, std::sync::atomic::Ordering::Relaxed);
        IN_BATTLE.store(false, std::sync::atomic::Ordering::Relaxed);
        TOOK.store(false, std::sync::atomic::Ordering::Relaxed);
        take(None);
        // The wanted row lasts for its step: the screen may still be up
        // when the step's next period comes.
        ROW.store(-1, std::sync::atomic::Ordering::Relaxed);
    }
    let job = game
        .mission
        .is_some()
        .then(|| {
            area.current
                .state
                .setup
                .missions
                .first()
                .map(|(_, n)| n.clone())
        })
        .flatten();
    let fell = *FELL.lock().unwrap_or_else(|e| e.into_inner()) == Some(index);
    let first = if job_aids(game, job.as_deref(), tick) {
        JOB_WAIT
    } else if fell || on_the_way(index) && drive.tried.is_empty() {
        // A retry after a fall stands in for the fight soon, before the
        // enemies catch Sora again. A room on the way to the step's room
        // is walked on from soon too (once: the walk into its exit takes
        // longer than this wait).
        FIRST / 5
    } else {
        FIRST
    };
    let nothing_down = || {
        DOWN.load(std::sync::atomic::Ordering::Relaxed) == 0
            && FOES.lock().unwrap_or_else(|e| e.into_inner()).0.is_empty()
    };
    if tick >= first
        && (drive.lock_until.take_if(|at| tick >= *at).is_some()
            || drive.empty_until.take_if(|at| tick >= *at).is_some() && nothing_down())
    {
        // The next step is due now, and the periods after it count from it.
        drive.since = tick - first;
    }
    let idle = tick.saturating_sub(drive.since);
    if idle < first || !(idle - first).is_multiple_of(EVERY) || taking(tick) {
        return;
    }
    let hop = &walk.hops[index];
    let here = (area.current.world, area.current.area);
    let log = |game: &mut Game, how: &str, detail: serde_json::Value| {
        game.event(
            serde_json::json!({"event":"story_drive","tick":tick,"step":index + 1,
            "world":here.0,"area":here.1,"to":[hop.world,hop.area],"how":how,
            "scripted":matches!(how, "warp" | "defeat" | "raise" | "object" | "flag"),"detail":detail}),
        );
    };
    take(None);
    WANT.store(-1, std::sync::atomic::Ordering::Relaxed);
    if (hop.world, hop.area) != here {
        if let Some((id, at, rot_y)) = exit_to(area, hop, &drive.tried) {
            let to = walk_into(game, drive, tick, id, at, rot_y);
            let zones = zones_of(area, id);
            log(
                game,
                "exit",
                serde_json::json!({"point":id,"to":to,"zones":zones}),
            );
        } else if hop.request == [-1; 3]
            && let Some(via) = route(area, here, (hop.world, hop.area))
            && let Some((id, at, rot_y)) = exit_to_room(area, via, &drive.tried)
            && {
                let mut routed = ROUTED.lock().unwrap_or_else(|e| e.into_inner());
                if routed.0 != index {
                    *routed = (index, 0);
                }
                routed.1 += 1;
                routed.1 <= ROUTE_ROOMS
            }
        {
            // The step's room is not next door: Sora walks toward it room
            // by room, through rooms the run has been in, as a player
            // walks back through a world.
            let to = walk_into(game, drive, tick, id, at, rot_y);
            let zones = zones_of(area, id);
            log(
                game,
                "exit",
                serde_json::json!({"point":id,"to":to,"via":[via.0, via.1],"zones":zones}),
            );
        } else if !drive.warped {
            drive.warped = true;
            super::debug_menu::warp_with(area, (hop.world, hop.area, hop.entrance), hop.request);
            log(
                game,
                "warp",
                serde_json::json!({"entrance":hop.entrance,"programs":hop.request}),
            );
        }
        return;
    }
    match hop.reach {
        Reach::Raised(signal, arg) => {
            if fell && !drive.defeated && !super::story_fights::on() {
                drive.defeated = true;
                PLAY.store(false, std::sync::atomic::Ordering::Relaxed);
                DEFEAT.store(true, std::sync::atomic::Ordering::Relaxed);
                log(game, "defeat", serde_json::json!({"after_fall":true}));
            } else if game.talking
                && drive.window_waits < 8
                && (reaction_for(area, &drive.tried, signal).is_some()
                    || screens_for(area, signal)
                        .any(|open| reaction_for(area, &drive.tried, open).is_some()))
            {
                // A window the room opened by itself is up (a notice at
                // the arrival): no command is taken under it, so the talk
                // or gate is left for the next period, and the window pages
                // on as a player reads on (`pages`). Bambi's glade's gate
                // was asked for under one and lost.
                drive.window_waits += 1;
                WANT.store(signal, std::sync::atomic::Ordering::Relaxed);
            } else if signal == 1
                // (An entry any door answers comes after the room's fight:
                // a mission's doors are shut while it runs.)
                && (arg >= 0
                    || super::story_fights::walks_out(drive.play_idle > 0, tick)
                    || drive.doors < 3
                        && (drive.defeated || game.mission.is_none())
                        && game.mission.as_ref().is_none_or(|m| m.end.is_some())
                        && !DOWN_LATELY.swap(false, std::sync::atomic::Ordering::Relaxed))
                && let Some((id, [x, y, z], rot_y)) =
                    door(area, &drive.tried, arg, walk.hops.get(index + 1)).or_else(|| {
                        // (In a fight he may be knocked back from it.)
                        super::story_fights::on()
                            .then(|| door(area, &[], arg, walk.hops.get(index + 1)))?
                    })
            {
                drive.doors += 1;
                // A door's own signal: Sora walks through that door, as he
                // does to reach another room.
                drive.tried.push(id);
                super::story_fights::leave(tick + 90);
                let way = ::area::forward(-rot_y - std::f32::consts::FRAC_PI_2);
                let to = on_floor(game, [x - way[0] * BACK, -y, -z + way[2] * BACK]);
                game.sora.player.position = to;
                game.sora.player.yaw = way[0].atan2(-way[2]);
                super::area_enemies::walk_in(tick + 90, [way[0], -way[2]]);
                log(
                    game,
                    "exit",
                    serde_json::json!({"point":id,"to":to,"door":true}),
                );
            } else if let Some((id, [x, y, z])) = zone(area, &drive.tried, signal) {
                drive.tried.push(id);
                game.sora.player.position = on_floor(game, [x, -y, -z]);
                log(game, "zone", serde_json::json!({"point":id}));
            } else if let Some((open, (id, how, owner, at, out))) = screens_for(area, signal)
                .find_map(|open| reaction_for(area, &drive.tried, open).map(|r| (open, r)))
            {
                // A world screen's row answers with the signal: the talk or
                // gate that opens the screen is taken, and the screen's
                // presses choose the row (`world_menu_room::drive_keys`).
                drive.tried.push(id);
                drive.reactions.push(id);
                let to = stand_at(game, &mut drive.stand, at, out, tick);
                take(Some((owner, tick + 2 * EVERY - 20)));
                *TALKER.lock().unwrap_or_else(|e| e.into_inner()) = talker_of(area, id);
                WANT.store(open, std::sync::atomic::Ordering::Relaxed);
                ROW.store(signal, std::sync::atomic::Ordering::Relaxed);
                log(
                    game,
                    how,
                    serde_json::json!({"try":id,"at":at.to_array(),"to":to,"screen":open}),
                );
            } else if let Some((id, how, owner, at, out)) = reaction_for(area, &drive.tried, signal)
            {
                // Its reaction command, taken while it is offered until the
                // next step is due.
                drive.tried.push(id);
                drive.reactions.push(id);
                let to = stand_at(game, &mut drive.stand, at, out, tick);
                // (Two periods: a command is refused while Sora is still in
                // his battle stance, which lasts some seconds after a blow.)
                take(Some((owner, tick + 2 * EVERY - 20)));
                *TALKER.lock().unwrap_or_else(|e| e.into_inner()) = talker_of(area, id);
                WANT.store(signal, std::sync::atomic::Ordering::Relaxed);
                log(
                    game,
                    how,
                    serde_json::json!({"try":id,"at":at.to_array(),"to":to}),
                );
            } else if game.mission.is_some() && !drive.locked {
                // A player locks on in a fight (Day 1's TT07_MS105 waits
                // for it: signal 0x9e).
                drive.locked = true;
                game.input_queues.lock_queued = true;
                drive.lock_until = (signal != LOCK_SIGNAL).then_some(tick + LOCK_WAIT);
                log(game, "lock", serde_json::Value::Null);
            } else if super::story_fights::on() {
                play_on(game, area, drive, tick);
            } else if !drive.defeated
                && drive.play_waits < PLAY_WAITS
                && drive.play_idle < PLAY_IDLE
                && let (standing, near) = {
                    let foes = FOES.lock().unwrap_or_else(|e| e.into_inner());
                    (foes.0.len(), foes.1.map(|[x, z]| x.hypot(z)))
                }
                && standing > 0
            {
                // The room's fight is played first: Sora runs at the
                // nearest fighter and strikes it, with no cheat on, for as
                // long as fighters go down. A fight won this way ends as a
                // player's does (the unit's count, the mission's script).
                let down = PLAY_DOWN.swap(0, std::sync::atomic::Ordering::Relaxed);
                if !PLAY.swap(true, std::sync::atomic::Ordering::Relaxed) {
                    game.unattended.cheats.invincible = false;
                    if !drive.locked {
                        drive.locked = true;
                        game.input_queues.lock_queued = true;
                    }
                } else if down == 0 {
                    drive.play_idle += 1;
                } else {
                    drive.play_idle = 0;
                }
                drive.play_waits += 1;
                log(
                    game,
                    "play",
                    serde_json::json!({"standing":standing,"down":down,"near":near}),
                );
            } else if !drive.defeated {
                drive.defeated = true;
                PLAY.store(false, std::sync::atomic::Ordering::Relaxed);
                DEFEAT.store(true, std::sync::atomic::Ordering::Relaxed);
                // A talk or gate refused because enemies were about is
                // tried once more now that they are down (the fight is the
                // stand-in; the command after it is played). Without this
                // the step's signal was raised for it.
                let again = IN_BATTLE.swap(false, std::sync::atomic::Ordering::Relaxed)
                    && !drive.reactions.is_empty();
                drive.empty_until = Some(tick + EMPTY_WAIT);
                if again {
                    let reactions = std::mem::take(&mut drive.reactions);
                    drive.tried.retain(|id| !reactions.contains(id));
                }
                log(
                    game,
                    "defeat",
                    if again {
                        serde_json::json!({"then":"command again"})
                    } else {
                        serde_json::Value::Null
                    },
                );
            } else if !drive.raised
                && drive.fight_waits < FIGHT_WAITS
                && let Some(m) = game.mission.as_ref()
                && let down = DOWN.swap(0, std::sync::atomic::Ordering::Relaxed)
                && (down > 0 || m.end.is_some() && drive.fight_waits < 2)
            {
                // The fight goes on: the stand-in put enemies down in this
                // period (a mission's next wave comes when the last is
                // down), or the mission has ended and is closing. Its
                // script ends it and the area answers the end, as after a
                // fight won; the signal was raised for it before the
                // second wave had come.
                drive.fight_waits += 1;
                log(
                    game,
                    "fight",
                    serde_json::json!({"down":down,"ended":m.end.is_some()}),
                );
            } else if !drive.raised {
                drive.raised = true;
                if hop.flag.is_none_or(|f| f < 0) {
                    let mut taken = TAKEN.lock().unwrap_or_else(|e| e.into_inner());
                    if !taken.contains(&index) {
                        taken.push(index);
                    }
                }
                game.world_signals
                    .mission_signals
                    .push((signal, arg.max(0)));
                log(
                    game,
                    "raise",
                    serde_json::json!({"signal":signal,"arg":arg.max(0)}),
                );
            } else if let Some(f) = hop.flag.filter(|&f| f >= 0)
                && area.current.programs != hop.programs
                && !drive.flagged
            {
                // The room runs other programs than the walk's step and its
                // entry never comes (Port Royal's medallion hunt ended in
                // success after three of the walk's five rooms, and the
                // last two run [0, 21, 0], not [0, 22, 0]): the step's flag
                // is set as its entry would set it, logged.
                drive.flagged = true;
                area.source.progress_mut().set(f as u32);
                log(
                    game,
                    "flag",
                    serde_json::json!({"flag":f,"programs":area.current.programs,
                    "step_programs":hop.programs}),
                );
            } else if !drive.stuck {
                drive.stuck = true;
                log(game, "stuck", serde_json::Value::Null);
            }
        }
        // The Final Mix mushroom the walk has the player use before he
        // leaves its world: its script's flag (trap 0:14), set as the
        // object sets it when used; its minigame is not played.
        Reach::Object(flag) if !drive.raised => {
            drive.raised = true;
            area.source.progress_mut().set(flag);
            log(game, "object", serde_json::json!({"flag":flag}));
        }
        // The room was come into by a door, and the step's event belongs
        // to programs only a jump asks for: the place is loaded with them.
        Reach::Arrival(_)
            if area.current.programs != hop.programs && hop.request != [-1; 3] && !drive.warped =>
        {
            drive.warped = true;
            super::debug_menu::warp_with(area, (hop.world, hop.area, hop.entrance), hop.request);
            log(
                game,
                "warp",
                serde_json::json!({"entrance":hop.entrance,"programs":hop.request,"here":true}),
            );
        }
        _ if !drive.stuck => {
            drive.stuck = true;
            log(
                game,
                "stuck",
                serde_json::json!({"reach":format!("{:?}", hop.reach)}),
            );
        }
        _ => {}
    }
}

/// A fight of `KH2RW_STORY_FIGHTS`, a period on: it is played for as long as
/// it lasts. With no fighter standing in this period and the last, Sora
/// walks into the next place the room's enemies come out at (a group point),
/// and then the zones, talks and gates of the step are tried again.
fn play_on(game: &mut Game, area: &AreaRes, drive: &mut Drive, tick: u64) {
    if !PLAY.swap(true, std::sync::atomic::Ordering::Relaxed) {
        game.unattended.cheats.invincible = false;
    }
    let standing = FOES.lock().unwrap_or_else(|e| e.into_inner()).0.len();
    if !game.target_state.target_locked && standing > 0 {
        game.input_queues.lock_queued = true;
    }
    drive.play_idle = if standing == 0 && !super::story_fights::leading() {
        drive.play_idle + 1
    } else {
        0
    };
    let mut at = None;
    if drive.play_idle > 1 {
        drive.play_idle = 0;
        let groups: Vec<[f32; 3]> = area
            .current
            .state
            .objects
            .iter()
            .filter(|o| o.point.kind == 2 && o.flags & 1 == 0)
            .filter_map(|o| o.zones.first().map(|z| z.center))
            .collect();
        if let Some(&[x, y, z]) = groups.get(usize::from(drive.play_waits)) {
            drive.play_waits += 1;
            let to = on_floor(game, [x, -y, -z]);
            game.sora.player.position = to;
            at = Some(to);
        } else {
            drive.play_waits = 0;
            drive.tried.clear();
            drive.reactions.clear();
        }
    }
    game.event(
        serde_json::json!({"event":"story_drive","tick":tick,"how":"play","scripted":false,
        "standing":standing,"group":at,"hp":game.sora.vitals.hp,"mp":game.sora.player.mp.cur,
        "at":game.sora.player.position,"foe":super::story_fights::foe_seen(),
            "shielded":enemy::world::player_shielded()}),
    );
}

/// The chest rows the drive has opened (a row with no opened bit is kept
/// here).
static OPENED: std::sync::Mutex<Vec<u16>> = std::sync::Mutex::new(Vec::new());

/// [Test aid] The chests the walk opens at the steps already passed (the
/// ones holding an item a flag check reads: a Torn Page, Atlantica's
/// items), which the drive does not walk to: each row's item and opened
/// bit as opening it gives them, logged as a stand-in. Without the Torn
/// Page the 100 Acre Wood's page chapter (flag 0x2408) never opens.
fn open_chests(game: &mut Game, area: &AreaRes, done: &[Hop], tick: u64) {
    let mut opened = OPENED.lock().unwrap_or_else(|e| e.into_inner());
    for (step, hop) in done.iter().enumerate() {
        for &row in &hop.chests {
            if opened.contains(&row) {
                continue;
            }
            opened.push(row);
            let Some(t) = area.source.treasure(row) else {
                continue;
            };
            if t.opened != 0 {
                let at = save::state::CHESTS + t.opened as usize / 8;
                if game.save.base.u8_at(at) & 1 << (t.opened % 8) != 0 {
                    continue;
                }
            }
            super::story_events::give_gift(game, &t, "story_drive_chest");
            game.event(serde_json::json!({"event":"story_drive","tick":tick,
                "step":step + 1,"how":"chest","scripted":true,"row":row,"item":t.item,
                "world":area.current.world,"area":area.current.area,
                "to":[t.game_world,t.room]}));
        }
    }
}
