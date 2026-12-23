//! `KH2RW_STORY_FIGHTS=<list>` [Test aid], with `KH2RW_STORY_DRIVE=1` and
//! `KH2RW_CHAIN=1`: the story's fights one after another, each started at its
//! own story step, played and written down (`story_fight` in the logs). It
//! finds the fights a player could not win.
//!
//! The list is a JSON array of `{"step", "image", "level", "ticks"}`: the
//! story walk's step (counted from 1, as the drive logs them), a save image
//! with Sora as he would be there (his kit, items, gauges), the level he is
//! brought to and the most ticks the fight gets. The room is started on that
//! image with the story as the walk has it on arriving at the step.
//!
//! Nothing is stood in for: no enemy is put down, no signal raised, and Sora
//! can fall. He plays as a plain player would ([`stick`], [`attack`],
//! [`press`]): he runs at the fighter he is locked on to and strikes, jumps
//! at one above him, guards, takes the reaction commands offered, heals with
//! Cure or an item when low and goes into Valor Form in a long fight.
use super::game_save::story_image;
use super::room_area::AreaRes;
use super::room_state::Game;
use ::area::story_chain::Reach;
use bevy::math::Vec3;
use save::{data::SaveData, slots::field};
use std::sync::Mutex;

struct Fight {
    step: usize,
    image: std::path::PathBuf,
    level: Option<u64>,
    ticks: u64,
}

/// The fight under way.
#[derive(Default)]
struct Run {
    /// Its place in the list; none before the first.
    at: Option<usize>,
    /// The room it is in and the signal (with its argument) that ends it.
    place: (u8, u8),
    ends_on: Option<(i32, i32)>,
    /// The next room was asked for at this tick: the one it was asked in is
    /// left as it is. The next one's ticks count from 0 again (it may stand
    /// ready while this one still runs).
    left_at: Option<u64>,
    fell: bool,
    /// The fight's mission failed since the last tick.
    failed: bool,
    lowest: Option<i32>,
    used: u32,
    cures: u32,
    guards: u32,
    healed_at: u64,
    guarded_at: u64,
    /// The fighter he strikes at, since when, and its HP then; the ones given
    /// up on with the tick that ends at; and whether the lock on one is still
    /// to be let go.
    striking: Option<(u64, u64, i32)>,
    lets_go: bool,
    given_up: Vec<(u64, u64)>,
    /// How often he fell in this fight before ([`TRIES`]).
    tries: u32,
    /// The mission failed before, on its clock or gauge: he guards less.
    hurries: bool,
    /// The Reversals taken in a row and when the last one was.
    reversals: u32,
    reversed_at: u64,
    /// The last press of Wild Dance.
    danced_at: u64,
    /// The nearest he has been to a fighter out of his reach and since when;
    /// and when he set out round what stands between them, with the corners
    /// of the way (the next one last).
    nearing: Option<(f32, u64)>,
    round: Option<(u64, Vec<Vec3>)>,
    /// When the pot last came down on the Hydra (Phil One-Two's second press).
    stunned_at: Option<u64>,
    /// The HP the enemies had together and when a blow last took of it.
    health: i32,
    hurt_at: Option<u64>,
}

static RUN: Mutex<Option<Run>> = Mutex::new(None);

/// A fighter standing in the room, as `area_enemies` last saw it: how it lies
/// from Sora, and whether its running act is an attack.
#[derive(Clone, Copy)]
pub struct Foe {
    pub id: u64,
    pub hp: i32,
    pub away: Vec3,
    pub attacks: bool,
    /// The one going on strikes the floor.
    pub slams: bool,
    /// The way to where a reaction command of its comes up (the front of
    /// the stunned Hydra), while he stands outside of that.
    pub call: Option<Vec3>,
    /// The fighters within Fire's circle around Sora.
    pub crowd: usize,
    /// His Attack row holds a command of a fighter's script (Hit, on the
    /// crane of Pete's boat): he presses that, wherever he is.
    pub given: bool,
}

/// The fighter Sora is after.
static FOE: Mutex<Option<Foe>> = Mutex::new(None);

fn list() -> Option<&'static [Fight]> {
    static LIST: std::sync::OnceLock<Option<Vec<Fight>>> = std::sync::OnceLock::new();
    LIST.get_or_init(|| {
        let path = visual::env::var("KH2RW_STORY_FIGHTS")?;
        let bytes = std::fs::read(path)
            .map_err(|e| eprintln!("Story fights {path}: {e}"))
            .ok()?;
        let rows: Vec<serde_json::Value> = serde_json::from_slice(&bytes)
            .map_err(|e| eprintln!("Story fights {path}: {e}"))
            .ok()?;
        let fight = |r: &serde_json::Value| {
            Some(Fight {
                step: r["step"].as_u64().filter(|&n| n > 0)? as usize,
                image: r["image"].as_str()?.into(),
                level: r["level"].as_u64(),
                ticks: r["ticks"].as_u64().unwrap_or(18000),
            })
        };
        Some(rows.iter().filter_map(fight).collect())
    })
    .as_deref()
}

pub fn on() -> bool {
    list().is_some()
}

fn run<T>(with: impl FnOnce(&mut Run) -> T) -> T {
    let mut run = RUN.lock().unwrap_or_else(|e| e.into_inner());
    with(run.get_or_insert_with(Run::default))
}

/// The walk's index of the step whose fight is played (`story_drive::next`).
pub fn step() -> Option<usize> {
    let list = list()?;
    run(|r| r.at).and_then(|i| list.get(i)).map(|f| f.step - 1)
}

/// The fight's mission failed (`boss::fail_over`). The try is over, unless
/// `KH2RW_STORY_CONTINUE=1` has him go on from the game over by Continue.
pub fn failed() {
    let goes_on = visual::env::var("KH2RW_STORY_CONTINUE").is_some_and(|v| v == "1");
    if on() && !goes_on {
        // (A step the story reaches by losing ends on that very signal.)
        run(|r| r.failed = r.ends_on.is_none_or(|(s, _)| s != 8));
    }
}

/// The drive's step Sora fell on (`story_drive::fell`).
pub fn fell() {
    if on() {
        run(|r| r.fell = true);
    }
}

/// How often a fight he falls in is played, as a player tries again: each
/// time with another rhythm of his blows, guarding from farther off and
/// healing sooner.
const TRIES: u32 = 4;

/// Starts fight `at` (after `tries` falls), or ends the run after the last
/// one.
fn start(game: &mut Game, area: &AreaRes, at: usize, tries: u32) {
    let tick = game.tick;
    let Some(fight) = list().and_then(|l| l.get(at)) else {
        game.event(serde_json::json!({"event":"story_fights_done","tick":tick}));
        game.limits.limit = Some(tick);
        run(|r| r.left_at = Some(tick));
        return;
    };
    match request(game, area, fight) {
        Ok((next, hop)) => {
            super::story_events::choose_story();
            let level = fight.level.map(|l| l.to_string());
            visual::env::set("KH2RW_TOUR_SORA_LEVEL", level.as_deref());
            *FOE.lock().unwrap_or_else(|e| e.into_inner()) = None;
            run(|r| {
                *r = Run {
                    at: Some(at),
                    place: (hop.world, hop.area),
                    ends_on: match hop.reach {
                        Reach::Raised(signal, arg) => Some((signal, arg)),
                        _ => None,
                    },
                    left_at: Some(tick),
                    tries,
                    ..Run::default()
                };
            });
            // (The room ends as at any hand-over, `game_save::jump_to_field`.)
            game.limits.limit = Some(tick);
            crate::save_files::start_part(next);
        }
        Err(e) => {
            game.event(
                serde_json::json!({"event":"story_fight","tick":tick,"step":fight.step,
                "result":"not started","why":e}),
            );
            // (The next one at the next tick: `left_at` stays clear.)
            run(|r| {
                *r = Run {
                    at: Some(at),
                    ..Run::default()
                }
            });
        }
    }
}

/// The room of `fight`'s step on its image, the story as the walk has it on
/// arriving there.
fn request(
    game: &Game,
    area: &AreaRes,
    fight: &Fight,
) -> Result<(crate::host::Request, ::area::story_chain::Hop), String> {
    let (walk, progress) = area
        .source
        .story_walk(Some(fight.step - 1))
        .ok_or("no story walk")?;
    let hop = walk.hops.last().cloned().ok_or("no such step")?;
    let bytes = std::fs::read(&fight.image).map_err(|e| e.to_string())?;
    let (base, _) = SaveData::from_bytes_lenient(&bytes).map_err(|e| e.to_string())?;
    let mut image = story_image(&progress, &base);
    image.set_u8(field::WORLD, hop.world);
    image.set_u8(field::AREA, hop.area);
    image.set_u8(field::ENTRANCE, hop.entrance);
    image.seal();
    let [root, manifest, arena, ..] = &game.save.args[..] else {
        return Err("no room arguments".into());
    };
    let code = ::area::progress::world_code(hop.world).ok_or("no such world")?;
    let place = (hop.area, hop.entrance);
    let config = crate::launcher::landing_room_config(
        arena,
        code,
        place.0,
        place.1,
        Some(hop.programs),
        &[],
    )?;
    crate::save_files::write_handoff(&image).map_err(|e| e.to_string())?;
    let next = crate::host::Request::Room(
        crate::host::RoomKind::Room,
        super::RoomOptions::on_save(
            [root.clone(), manifest.clone(), config],
            crate::save_files::handoff_path(),
        ),
    );
    Ok((next, hop))
}

/// Writes the fight's result down and goes on to the next.
fn finish(game: &mut Game, area: &AreaRes, result: &str, detail: serde_json::Value) {
    let Some(at) = run(|r| r.at) else { return };
    let step = list().and_then(|l| l.get(at)).map(|f| f.step);
    let (lowest, used, cures, guards) = run(|r| (r.lowest, r.used, r.cures, r.guards));
    let tries = run(|r| r.tries) + 1;
    let hurries = run(|r| r.hurries) || result == "failed";
    let again = matches!(result, "fell" | "failed") && tries < TRIES;
    let name = if again {
        "story_fight_try"
    } else {
        "story_fight"
    };
    let (tick, v) = (game.tick, &game.sora.vitals);
    let party: Vec<_> = (game.party.iter().filter(|m| !m.away))
        .map(|m| {
            serde_json::json!({"character":m.kind.character,"hp":m.hp,"max_hp":m.max_hp,
            "level":m.save.level,"strength":m.numbers()[0],"defense":m.target().defense})
        })
        .collect();
    let record = serde_json::json!({"event":name,"tick":tick,"step":step,"result":result,"try":tries,
        "world":area.current.world,"area":area.current.area,"level":v.level,
        "hp":v.hp,"max_hp":v.target.max_hp,"lowest":lowest,"items":used,"cures":cures,
        "guards":guards,"party":party,
        "end":game.mission.as_ref().and_then(|m| m.end),"detail":detail});
    game.event(record);
    if again {
        start(game, area, at, tries);
        run(|r| r.hurries = hurries);
    } else {
        start(game, area, at + 1, 0);
    }
}

/// Once per field tick, before the area's entries (`story_events::tick`).
/// True while the room is being left for the next fight.
pub fn tick(game: &mut Game, area: &AreaRes) -> bool {
    let Some(list) = list() else { return false };
    let (at, leaving, fell) = run(|r| {
        if r.left_at.is_some_and(|t| game.tick < t) {
            r.left_at = None;
            r.fell = false;
            r.failed = false;
        }
        (r.at, r.left_at.is_some(), r.fell)
    });
    if leaving {
        return true;
    }
    if area.transition.is_some() || area.pending.is_some() {
        return false;
    }
    let Some(at) = at else {
        // (The first room settles first, as for `KH2RW_STORY_STEP`.)
        if game.tick >= 30 {
            start(game, area, 0, 0);
        }
        return false;
    };
    let hp = game.sora.vitals.hp;
    run(|r| {
        if game.tick > 30 {
            r.lowest = Some(r.lowest.map_or(hp, |l| l.min(hp)));
        }
    });
    let here = (area.current.world, area.current.area);
    if run(|r| r.ends_on.is_none() && r.place == (0, 0)) {
        start(game, area, at + 1, 0);
    } else if fell {
        finish(game, area, "fell", serde_json::Value::Null);
    } else if run(|r| r.failed) {
        finish(game, area, "failed", serde_json::Value::Null);
    } else if run(|r| r.place) != here {
        finish(
            game,
            area,
            "left",
            serde_json::json!({"to":[here.0, here.1]}),
        );
    } else if list.get(at).is_some_and(|f| game.tick >= f.ticks) {
        finish(game, area, "time", serde_json::Value::Null);
    }
    run(|r| r.left_at.is_some())
}

/// An entry of the room is about to answer `signal` (`story_events`): the
/// fight's own ends it won, and another that leaves the room ends it too.
/// True when the entry is not to be carried out.
pub fn answers(game: &mut Game, area: &AreaRes, index: usize, signal: i32) -> bool {
    if !on() || run(|r| r.at).is_none() || signal == 0 {
        return false;
    }
    if run(|r| r.left_at.is_some()) {
        return true;
    }
    let entry = &area.current.state.setup.events[index];
    let own = run(|r| r.ends_on).is_some_and(|(s, arg)| {
        s == signal && (arg < 0 || arg == entry.spawn_id || entry.spawn_id < 0)
    });
    if !own && entry.event.is_none() && entry.jump.is_none() {
        return false;
    }
    let detail = serde_json::json!({"signal":signal,"arg":entry.spawn_id,"flag":entry.flag});
    finish(game, area, if own { "won" } else { "other entry" }, detail);
    true
}

/// The fighter Sora is after (`area_enemies`, every few ticks): the one he is
/// locked on to, else the nearest. One he has struck at from near for six
/// seconds with nothing to show is left
/// alone for a while ([`given_up`]). The way to him, across the floor.
pub fn after(
    foe: Option<Foe>,
    tick: u64,
    world: &dyn player::World,
    body: &player::Body,
    sora: Vec3,
) -> Option<[f32; 2]> {
    let foe = foe.filter(|_| !leaving(tick));
    let near = foe.filter(|f| f.call.is_none() && on_ground(f.away) < STRIKE);
    run(|r| {
        if r.striking
            .is_none_or(|(id, _, hp)| near.is_none_or(|f| f.id != id || f.hp != hp))
        {
            r.striking = near.map(|f| (f.id, tick, f.hp));
        } else if let Some((id, since, _)) = r.striking
            && tick >= since + 360
        {
            r.given_up.retain(|&(_, until)| until > tick);
            r.given_up.push((id, tick + 900));
            r.striking = None;
            r.lets_go = true;
        }
    });
    let plain = foe.filter(|f| f.call.is_none() && !f.slams);
    if run(|r| r.round.is_none() && r.stands_off(plain, tick))
        && let Some(f) = plain
        && let Some(mut corners) = super::story_path::find(world, body, sora, sora + f.away)
    {
        corners.reverse();
        run(|r| r.round = Some((tick, corners)));
    }
    *FOE.lock().unwrap_or_else(|e| e.into_inner()) = foe;
    if let Some(way) = run(|r| r.next_corner(sora, plain, tick)) {
        return Some([way.x, way.z]);
    }
    // Away from a slam, whose wave reaches far across the floor.
    let turn = |f: &Foe| if f.slams { -1. } else { 1. };
    foe.map(|f| match f.call {
        Some(way) => [way.x, way.z],
        None => [f.away.x * turn(&f), f.away.z * turn(&f)],
    })
}

impl Run {
    /// Most of a second out of reach of the fighter and no nearer to it: a
    /// tent or a wall is in the way (MU01_MS103C's camp).
    fn stands_off(&mut self, foe: Option<Foe>, tick: u64) -> bool {
        let far = foe.map_or(0., |f| on_ground(f.away));
        if far <= STRIKE * 0.8 {
            self.nearing = None;
            return false;
        }
        match self.nearing {
            Some((best, since)) if far > best - 30. && since <= tick => {
                let stands = tick >= since + 45;
                if stands {
                    self.nearing = None;
                }
                stands
            }
            _ => {
                self.nearing = Some((far, tick));
                false
            }
        }
    }

    /// The next corner of the way round, until he is through or the fighter
    /// is near.
    fn next_corner(&mut self, sora: Vec3, foe: Option<Foe>, tick: u64) -> Option<Vec3> {
        let (made, corners) = self.round.as_mut()?;
        while corners.last().is_some_and(|&c| on_ground(c - sora) < 60.) {
            corners.pop();
        }
        let near = foe.is_some_and(|f| on_ground(f.away) < STRIKE * 0.5);
        let next = corners.last().copied();
        if near || next.is_none() || !(*made..*made + 600).contains(&tick) {
            self.round = None;
            return None;
        }
        // (Far enough for `story_drive::chase`, which stops within reach.)
        next.map(|c| (c - sora).with_y(0.).normalize_or_zero() * 1000.)
    }
}

/// Whether he is on his way round something.
fn going_round() -> bool {
    run(|r| r.round.is_some())
}

/// The way to a command that comes up behind a large fighter (the Hydra's
/// back), whose body stands `body` from him: round it, not into it.
pub fn around(way: Vec3, body: Vec3) -> Vec3 {
    const ROOM: f32 = 650.;
    let (flat, middle) = (way.with_y(0.), body.with_y(0.));
    let (to, far) = (flat.normalize_or_zero(), middle.length());
    let clear = (flat - middle).length() < 400.
        || middle.dot(to) <= 0.
        || flat.length() < far
        || (middle - to * middle.dot(to)).length() > ROOM;
    if clear {
        return way;
    }
    let inward = middle / far.max(1.);
    let side = Vec3::new(inward.z, 0., -inward.x);
    let side = side * if side.dot(flat) < 0. { -1. } else { 1. };
    (side - inward * ((ROOM - far) / 300.)) * 1000.
}

/// Whether he has someone to lead ([`leads`]).
static LEADS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The way with no fighter left and someone to bring along: Minnie offers the
/// end of her walk (DC02_MS100, DC00_MS101) inside the room's tag zone. He
/// goes on to the zone while she is near and back for her when she is not;
/// her Call Over he takes like any command.
pub fn leads(to: Option<(Vec3, Vec3)>) -> Option<[f32; 2]> {
    LEADS.store(to.is_some(), std::sync::atomic::Ordering::Relaxed);
    let (her, zone) = to?;
    let way = if on_ground(her) > 900. { her } else { zone };
    Some([way.x, way.z])
}

/// Whether [`play_on`](super::story_drive) leaves him where he is with no
/// fighter standing.
pub fn leading() -> bool {
    LEADS.load(std::sync::atomic::Ordering::Relaxed)
}

/// Whether he makes for the door a fight ends at: with no fighter left, or
/// after a minute with one that cannot be put down (Hades below the
/// Underworld's entrance, whom a player runs from).
pub fn walks_out(clear: bool, tick: u64) -> bool {
    on() && (clear || tick >= 3600)
}

/// He makes for the door until this tick, whoever is after him.
static LEAVING: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn leave(until: u64) {
    if on() {
        LEAVING.store(until, std::sync::atomic::Ordering::Relaxed);
    }
}

fn leaving(tick: u64) -> bool {
    // (A new room's ticks start again.)
    (tick..tick + 200).contains(&LEAVING.load(std::sync::atomic::Ordering::Relaxed))
}

/// Whether the lock-on button is due, to let go of one he gave up on: a lock
/// taken by hand stays on a fighter that cannot be struck.
pub fn lets_go() -> bool {
    run(|r| std::mem::take(&mut r.lets_go))
}

/// Whether he has given up on this fighter for now, for another if there is
/// one.
pub fn given_up(id: u64, tick: u64) -> bool {
    run(|r| r.given_up.iter().any(|&(i, until)| i == id && tick < until))
}

/// The fighter he is after, for the log: how it lies from him, its HP and
/// the fighters around him.
pub fn foe_seen() -> serde_json::Value {
    foe().map_or(serde_json::Value::Null, |f| {
        serde_json::json!({"id":f.id,"away":f.away.to_array(),"hp":f.hp,"crowd":f.crowd,
            "attacks":f.attacks,"call":f.call.map(|c| c.to_array())})
    })
}

fn foe() -> Option<Foe> {
    *FOE.lock().unwrap_or_else(|e| e.into_inner())
}

/// How near Sora strikes from, how high above him a fighter is jumped at and
/// how near an attack is guarded.
const STRIKE: f32 = 320.;
const ABOVE: f32 = 130.;
const GUARD: f32 = 420.;

/// Sora strikes while a fighter is near, and now and then while he runs at
/// one: a large one's middle is farther off than its body.
pub fn attack(tick: u64) -> bool {
    let Some(f) = foe() else {
        return !leaving(tick) && !leading() && tick.is_multiple_of(60);
    };
    if f.given {
        return tick.is_multiple_of(10);
    }
    if walled(&f) {
        return tick.is_multiple_of(12);
    }
    // (A swing at one far off only stops him: he hardly got to Dark Thorn,
    // who crosses the hall in a leap.)
    if f.slams || f.call.is_some() || on_ground(f.away) > STRIKE * 2. || going_round() {
        return false;
    }
    // (Against the water forms the first rhythm did best.)
    let tries = if water() { 0 } else { run(|r| r.tries) };
    let near = [12, 17, 10][tries.min(2) as usize];
    let every = if on_ground(f.away) < STRIKE { near } else { 45 };
    tick.is_multiple_of(every)
}

/// He jumps at a fighter above him, and at a command that comes up there (on
/// the Hydra's back). Not at Demyx's water forms, which hop: Wild Dance is
/// begun from the ground only.
pub fn jump(game: &Game, tick: u64) -> bool {
    let above = if water() { ABOVE * 2. } else { ABOVE };
    on() && tick.is_multiple_of(40)
        && !game.sora.player.action.airborne()
        && foe().is_some_and(|f| {
            let to = f.call.unwrap_or(f.away);
            to.y > above && on_ground(to) < STRIKE * 1.5
        })
}

/// The Light Cycle's way: the turns he takes (as `KH2RW_CYCLE_TURN` has them)
/// and the gate he makes for (`KH2RW_CYCLE_GOAL`), by the step. The first
/// race goes round for as long as riders come, the second has an end.
pub fn turns() -> Option<&'static str> {
    match step()? + 1 {
        597 => Some("arrow"),
        _ => Some("arrow,arrow,arrow,arrow,right,arrow"),
    }
}

pub fn gate() -> Option<&'static str> {
    (step()? + 1 == 598).then_some("-64:-975")
}

/// The rider he is after on the Light Cycle, in the cycle's own frame: x to
/// his left, z ahead.
fn rider(game: &Game) -> Option<Vec3> {
    let yaw = game.sora.player.yaw;
    foe().map(|f| bevy::math::Quat::from_rotation_y(yaw).inverse() * f.away)
}

/// On the Light Cycle he comes alongside the rider he is after, as far off as
/// his swing reaches (14 to 277 to the side, T880), and swings at it. The
/// stick's x and whether he swings; he keeps off the walls beside the lane.
pub fn ride(game: &Game, tick: u64) -> (f32, bool) {
    const BESIDE: f32 = 150.;
    const MARGIN: f32 = 250.;
    let Some(to) = rider(game) else {
        return (0., false);
    };
    let left = if to.x < 0. { -1. } else { 1. };
    if to.z.abs() < 200. && (30. ..340.).contains(&to.x.abs()) && tick.is_multiple_of(6) {
        return (-left, true);
    }
    let over = to.x - left * BESIDE;
    if over.abs() < 40. || to.z.abs() > 3000. {
        return (0., false);
    }
    // (What the swing's own lean takes him by is made good here too.)
    let side = over.signum();
    let (s, c) = game.sora.player.yaw.sin_cos();
    let at = game.sora.player.position;
    let body = player::Body {
        radius: game.params.radius,
        height: game.params.height,
        step: game.params.step_height,
    };
    let aside = [c * side * MARGIN, 0., -s * side * MARGIN];
    let world: &dyn player::World = &game.world;
    let moved = world.collide(at, aside, false, &body).position;
    // The room keeps the last floor's slope for his next move: his own again.
    world.collide(at, [0.; 3], false, &body);
    let free = (moved[0] - at[0]).hypot(moved[2] - at[2]) > MARGIN * 0.9;
    (if free { -side } else { 0. }, false)
}

/// He lets a rider behind him come up: the second of a pair stays there, out
/// of his swing's reach (T834). No button of the original's does this.
pub fn hangs_back(game: &mut Game) {
    if on() && rider(game).is_some_and(|to| to.z < -80. && to.length() < 5000.) {
        game.sora.player.cycle.speed = 0.;
    }
}

/// He guards as a near fighter attacks, for as long as the attack goes on.
pub fn guard(tick: u64) -> bool {
    if !on()
        || !foe()
            .is_some_and(|f| f.attacks && f.away.length() < GUARD + 150. * run(|r| r.tries) as f32)
    {
        return false;
    }
    let hurried = water() || run(|r| r.hurries);
    run(|r| {
        let wait = if hurried {
            240
        } else {
            50 - 10 * u64::from(r.tries)
        };
        let due = tick >= r.guarded_at + wait;
        if due {
            r.guarded_at = tick;
            r.guards += 1;
        }
        due
    })
}

/// Whether the reaction command offered in a fight is taken at `tick`: not
/// with no fighter standing (a gate's, taken again and again, keeps him from
/// walking on), and not a fourth Reversal in a row before he has struck for
/// a while (the Twilight Thorn offers the next as the last one ends).
/// None: not his to say (no fighter stands, nor anyone he leads).
pub fn press(command: u16, tick: u64) -> Option<bool> {
    if !on() || foe().is_none() && !leading() {
        return None;
    }
    if spent(command, tick) {
        return Some(false);
    }
    if command == ONE_TWO[1] && tick.is_multiple_of(6) {
        run(|r| r.stunned_at = Some(tick));
    }
    // Wild Dance's second and third press each cut the dance going on short,
    // and the form he swings is what strikes the others: he lets it end.
    if WILD_DANCE.contains(&command) {
        return Some(run(|r| {
            let due = if command == WILD_DANCE[0] {
                tick.is_multiple_of(6)
            } else {
                tick >= r.danced_at + 64
            };
            if due {
                r.danced_at = tick;
            }
            due
        }));
    }
    if !tick.is_multiple_of(6) || !REVERSALS.contains(&command) {
        return Some(tick.is_multiple_of(6));
    }
    Some(run(|r| {
        if tick >= r.reversed_at + 240 {
            r.reversals = 0;
        }
        let take = r.reversals < 3;
        if take && tick >= r.reversed_at + 30 {
            r.reversals += 1;
            r.reversed_at = tick;
        }
        take
    }))
}

/// The Dusks' reaction command and the Twilight Thorn's of the same name.
const REVERSALS: [u16; 2] = [0x45, 0x1aa];
/// Phil One-Two with the pot, and its next press, whose blow stuns the
/// Hydra's heads for 1000 frames.
pub const ONE_TWO: [u16; 2] = [346, 420];

/// The commands he goes any way for: Phil One-Two stuns the Hydra's heads,
/// which grow back otherwise, the crane swung out over the bank (274) is the
/// only way up to what Pete stole, Space Paranoids' computers are won by
/// their Freeze, and Hercules' ball (Aura Sphere, 463) lets Hades be hurt.
pub fn worth_any_way(command: u16) -> bool {
    command == ONE_TWO[0] || matches!(command, 274 | 463) || shown_far_off(command)
}

/// Freeze (516, 517) shows from anywhere around a computer, dimmed until he
/// is near it and faces it.
pub fn shown_far_off(command: u16) -> bool {
    matches!(command, 516 | 517)
}

/// Whether a command is left alone at `tick`: Phil One-Two while the heads
/// lie stunned and Aura Sphere while Hades takes harm, for he strikes them.
pub fn spent(command: u16, tick: u64) -> bool {
    let within = |at: Option<u64>, n| at.is_some_and(|at| (at..at + n).contains(&tick));
    match command {
        c if c == ONE_TWO[0] => within(run(|r| r.stunned_at), 1000),
        463 => within(run(|r| r.hurt_at), 240),
        _ => false,
    }
}

/// The enemies' HP together, each tick: less than the last tick's, one was
/// hurt.
pub fn note_health(health: i32, tick: u64) {
    run(|r| {
        if health < r.health {
            r.hurt_at = Some(tick);
        }
        r.health = health;
    });
}

/// The commands that let Sora out of Zexion's book (his script's TR11).
const OUT_OF_THE_BOOK: [u16; 4] = [711, 762, 763, 764];
/// A page of the book is turned with this one.
const TURN: u16 = 714;

/// The row he picks of an enemy's deck where the menu picked `k`: in
/// Zexion's book the way out, and nothing on a page without it.
pub fn deck_row(k: usize, rows: [u16; 4]) -> Option<usize> {
    let book = |c: &u16| (TURN - 4..=TURN).contains(c) || (730..=799).contains(c);
    if !on() || !rows.iter().any(book) {
        return Some(k);
    }
    rows.iter().position(|c| OUT_OF_THE_BOOK.contains(c))
}

/// Wild Dance with a water form, and its next press.
const WILD_DANCE: [u16; 2] = [397, 504];

/// The spell or item slot of this tick: Cure below two fifths of his HP, or
/// the first healing item while the MP charges.
pub fn heal(game: &mut Game, tick: u64) -> (Option<u8>, Option<usize>) {
    if !on() {
        return (None, None);
    }
    let v = &game.sora.vitals;
    let part = 2 + run(|r| r.tries.min(1)) as i32;
    let low = v.hp > 0 && v.hp * 5 < v.target.max_hp * part;
    // A fight lost before (often on time) is begun in Valor Form.
    if v.hp > 0 && run(|r| r.tries) > 0 && foe().is_some_and(|f| f.away.length() < 600.) {
        drive(game);
    }
    if !low || tick < run(|r| r.healed_at) + 60 {
        return (burn(game, tick), None);
    }
    run(|r| r.healed_at = tick);
    // Valor Form fills his HP, as well as making him stronger.
    if drive(game) {
        return (None, None);
    }
    let cure = usize::from(player::magic::CURE);
    // (Cure takes all his MP: against the water forms that is his Fire.)
    if !water()
        && game.magic.as_ref().is_some_and(|m| m.levels[cure] > 0)
        && !game.sora.player.mp_charging
        && game.sora.player.mp.cur > 0
    {
        run(|r| r.cures += 1);
        return (Some(player::magic::CURE), None);
    }
    let slot = game.items.as_ref().and_then(|it| {
        let heals = |i: &u16| matches!(i, 1 | 2 | 4 | 7);
        it.slots.iter().position(heals)
    });
    if slot.is_some() {
        run(|r| r.used += 1);
    }
    (None, slot)
}

/// How far around Sora Fire reaches.
pub const FIRE: f32 = 220.;

/// Fire with three fighters or more in its circle (it ends Demyx's water
/// forms at once), while the MP lasts.
fn burn(game: &Game, tick: u64) -> Option<u8> {
    let fire = player::magic::FIRE;
    let many = match run(|r| r.tries) {
        _ if water() => 1,
        0 => 3,
        _ => 2,
    };
    // Without Cure to save it for, his MP goes into any fight.
    let cure = usize::from(player::magic::CURE);
    let spare = (game.magic.as_ref()).is_some_and(|m| m.levels[cure] == 0);
    // One his blows leave at 1 HP goes by fire (Demyx's water forms).
    let ready = tick.is_multiple_of(6)
        && foe().is_some_and(|f| f.crowd >= many || f.crowd > 0 && (f.hp == 1 || spare))
        && !game.sora.player.mp_charging
        && game.sora.player.mp.cur > 20
        && game
            .magic
            .as_ref()
            .is_some_and(|m| m.levels[usize::from(fire)] > 0);
    ready.then_some(fire)
}

/// Demyx's water forms against the clock (steps 282 and 639): his Fire ends
/// them, and Valor Form has none.
fn water() -> bool {
    matches!(step(), Some(281 | 638))
}

/// Up against the wall round the MCP (step 690), who stands far behind it: a
/// panel has HP of its own and offers its command once it is broken, but no
/// lock takes hold of it.
fn walled(f: &Foe) -> bool {
    step() == Some(689) && (1700. ..2300.).contains(&on_ground(f.away)) && f.call.is_none()
}

/// Asks for Valor Form when it can be taken.
fn drive(game: &mut Game) -> bool {
    if water() {
        return false;
    }
    let gauge = game.sora.player.drive;
    let Some(d) = game.drive.as_mut() else {
        return false;
    };
    let ready = !d.active
        && d.change.is_none()
        && d.request.is_none()
        && d.selectable(player::forms::VALOR, &gauge);
    if ready {
        d.request = Some(player::forms::VALOR);
    }
    ready
}

fn on_ground(v: Vec3) -> f32 {
    v.x.hypot(v.z)
}
