//! `KH2RW_TOUR_DRIVE=<forms>` on the area run (`--enemy-combat-tour` with
//! `KH2RW_AREA_ENEMIES=1`): the Drive forms the way a player reaches them.
//!
//! Sora starts with the unattended run's empty Drive gauge and fills it by
//! fighting the area's battle enemies (the area run's Attack presses). Once
//! the first form's Drive row is selectable (`DriveRt::menu`, FUN_140401d60)
//! the tour walks the command deck's cursor to Drive, opens the forms list
//! and picks the form, as a pad would. In the form it fights for a while
//! (in Limit Form it takes each of the four limits from the Magic slot's
//! Limit list, their follow-ups by the autoplay's Triangle), then reverts
//! from the deck's Revert row; Antiform cannot revert in battle and runs
//! out its time. Every form after the first gets its gauge from a refill
//! (FUN_1403c2020) [tour setup: the run would otherwise fight for minutes per
//! form]; the first is the check that play alone fills it, unless
//! `KH2RW_TOUR_DRIVE_FILL` refills it too.
//!
//! A later Limit Form in the list goes on from the next limit (`3,3` takes
//! all four when one form's time runs out after two).
//!
//! The list takes the form numbers 1 Valor, 2 Wisdom, 3 Limit, 4 Master,
//! 5 Final and 6 Antiform (a Valor request with Light & Darkness, chance
//! 100 in battle, FUN_140421d60). Events: `drive_tour_*` in the log;
//! screenshots as each form comes, mid-fight and at the revert.
use super::area_enemies;
use super::room_state::Game;
use std::sync::Mutex;
use visual::field_command_menu::{Buttons, CommandMenu};

/// Ticks between two menu presses: the menu moves on the press's tick and
/// the next press waits for it.
const PRESS_EVERY: u64 = 8;
/// Ticks of fighting in a form before the revert (Limit Form: after its
/// limits).
const FIGHT: u64 = 900;
/// Screenshots this long after a form comes and during its fight.
const SHOTS_AFTER_ENTRY: [u64; 3] = [40, 300, 700];
/// A limit gets this long to end before the next is taken.
const LIMIT_WAIT: u64 = 900;
/// The run ends this long after the last form is over.
const END_AFTER: u64 = 120;
/// The gauge is logged every this many ticks while it fills.
const GAUGE_LOG: u64 = 120;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    /// Fighting until the form's Drive row is selectable.
    Fill,
    /// The deck's cursor to Drive, the list open, the form picked.
    Open,
    /// The change runs.
    Changing,
    /// The cursor back to Attack.
    Home,
    /// Fighting in the form.
    Fight,
    /// Limit Form: the Limit list open and limit `limit` picked.
    Limit,
    /// The cursor to Revert and the press.
    Revert,
    /// The revert (or Antiform's time) runs out.
    Leaving,
    Done,
}

struct Tour {
    forms: Vec<u8>,
    index: usize,
    phase: Phase,
    since: u64,
    last_press: u64,
    limit: usize,
    limit_started: Option<u64>,
    entered: Option<u64>,
    /// The gauge as the fill began, and the hits and orbs seen since.
    fill_from: (u8, u8),
}

static TOUR: Mutex<Option<Tour>> = Mutex::new(None);

/// The forms the run asks for, in order.
pub fn forms() -> Vec<u8> {
    visual::env::var("KH2RW_TOUR_DRIVE")
        .map(str::to_owned)
        .map(|v| {
            v.split(',')
                .filter_map(|f| f.trim().parse::<u8>().ok())
                .filter(|f| (1..=6).contains(f))
                .collect()
        })
        .unwrap_or_default()
}

/// `KH2RW_TOUR_DRIVE_FILL=1`: the first form also starts from a refill
/// [tour setup], for runs that check the forms rather than the fill.
fn fill_first() -> bool {
    visual::env::is_set("KH2RW_TOUR_DRIVE_FILL")
}

pub fn enabled() -> bool {
    !forms().is_empty() && area_enemies::enabled()
}

/// The tour drives the menu this tick: its presses (empty on a waiting
/// tick); `None` while Sora fights (the area run's presses).
pub fn press(game: &mut Game, menu: Option<&CommandMenu>) -> Option<Buttons> {
    if !game.tours.enemy_battle || !enabled() {
        return None;
    }
    let mut guard = TOUR.lock().ok()?;
    let tour = guard.get_or_insert_with(|| Tour {
        forms: forms(),
        index: 0,
        phase: Phase::Fill,
        since: game.tick,
        last_press: 0,
        // `KH2RW_TOUR_LIMIT_FROM=<n>`: the first limit taken (0 Sonic Rave ..
        // 3 Infinity).
        limit: visual::env::var("KH2RW_TOUR_LIMIT_FROM")
            .map(str::to_owned)
            .and_then(|v| v.parse().ok())
            .unwrap_or(0),
        limit_started: None,
        entered: None,
        fill_from: (game.sora.player.drive.level, game.sora.player.drive.partial),
    });
    step(tour, game, menu)
}

fn log(game: &mut Game, event: &str, form: u8, extra: serde_json::Value) {
    let g = game.sora.player.drive;
    let mut v = serde_json::json!({"event":event,"tick":game.tick,"form":form,
        "gauge":{"mode":g.mode,"level":g.level,"partial":g.partial,"max":g.max,
        "bars":g.bars,"time":g.time},"hp":game.sora.vitals.hp,"max_hp":game.sora.vitals.target.max_hp,
        "mp":game.sora.player.mp.cur});
    if let (Some(o), serde_json::Value::Object(e)) = (v.as_object_mut(), extra) {
        o.extend(e);
    }
    game.event(v);
}

/// One screenshot at `at` (or the next tick it can).
fn shot(game: &mut Game, at: u64) {
    let from = game
        .unattended
        .captures_taken
        .min(game.unattended.captures.len());
    let k = from + game.unattended.captures[from..].partition_point(|&t| t <= at);
    game.unattended.captures.insert(k, at.max(game.tick + 1));
}

fn step(tour: &mut Tour, game: &mut Game, menu: Option<&CommandMenu>) -> Option<Buttons> {
    let tick = game.tick;
    let Some(&want) = tour.forms.get(tour.index) else {
        if tour.phase != Phase::Done {
            tour.phase = Phase::Done;
            game.unattended.autoplay_end = tick + END_AFTER;
            log(game, "drive_tour_done", 0, serde_json::json!({}));
        }
        return None;
    };
    // The form the deck asks for (Antiform comes from a Valor request).
    let ask = if want == player::forms::ANTI {
        player::forms::VALOR
    } else {
        want
    };
    let d = game.drive.as_ref()?;
    let (active, form, changing) = (d.active, d.form, d.change.is_some());
    let gauge = game.sora.player.drive;
    let selectable = d
        .menu(&gauge)
        .iter()
        .any(|&(f, _, colour)| f == ask && colour < 4);
    let form_row = d.menu_forms.iter().position(|&f| f == ask);
    let limit_running = d.limit_running || game.limits.party_limit.is_some();
    let revert_usable = d.revert_usable();
    // Antiform is rolled only in battle (FUN_140421d60 reads the battle
    // flag): its request waits for the battle state.
    let battle_ready = want != player::forms::ANTI || d.battle.on;
    let mut b = Buttons::default();
    let can_press = tick >= tour.last_press + PRESS_EVERY;
    let cursor = menu.map(|m| m.cursor);
    let sub = menu
        .and_then(|m| m.sub.as_ref())
        .map(|s| (s.kind, s.cursor));
    let next = |tour: &mut Tour, phase: Phase, tick: u64| {
        tour.phase = phase;
        tour.since = tick;
    };
    match tour.phase {
        Phase::Fill => {
            if (tour.index > 0 || fill_first()) && tick == tour.since + 1 {
                // [Tour setup] Later forms start from a full gauge.
                game.sora.player.drive.refill();
                log(game, "drive_tour_refill", want, serde_json::json!({}));
            }
            if (tick - tour.since).is_multiple_of(GAUGE_LOG) {
                log(game, "drive_tour_gauge", want, serde_json::json!({}));
            }
            let ready = !active && !changing && selectable && battle_ready;
            if ready && game.sora.player.can_command(&game.clips) {
                let (l, p) = tour.fill_from;
                log(
                    game,
                    "drive_tour_ready",
                    want,
                    serde_json::json!({"from":{"level":l,"partial":p},"ticks":tick - tour.since,
                        "first":tour.index == 0}),
                );
                if want == player::forms::ANTI {
                    // [Tour setup] Light & Darkness: the roll gives Antiform
                    // in battle (fmlv's chance 100).
                    game.sora
                        .player
                        .abilities
                        .set(player::forms::LIGHT_AND_DARKNESS);
                }
                next(tour, Phase::Open, tick);
                return Some(b);
            }
            None
        }
        Phase::Open => {
            if changing || active {
                log(
                    game,
                    "drive_tour_change",
                    want,
                    serde_json::json!({"menu_ticks":tick - tour.since}),
                );
                // The change itself: the dimmed scene and the afterimage.
                shot(game, tick + 20);
                shot(game, tick + 45);
                next(tour, Phase::Changing, tick);
                return Some(b);
            }
            if tick > tour.since + 600 {
                log(
                    game,
                    "drive_tour_stuck",
                    want,
                    serde_json::json!({"phase":"open",
                    "cursor":cursor,"sub":sub}),
                );
                tour.index += 1;
                next(tour, Phase::Home, tick);
                return Some(b);
            }
            if can_press {
                match sub {
                    Some((3, at)) => match form_row {
                        Some(r) if r == at => b.decide = true,
                        Some(r) if r < at => b.up = true,
                        Some(_) => b.down = true,
                        None => b.back = true,
                    },
                    Some(_) => b.back = true,
                    None if cursor == Some(3) => b.decide = true,
                    None => b.down = true,
                }
                tour.last_press = tick;
            }
            Some(b)
        }
        Phase::Changing => {
            if active && !changing {
                tour.entered = Some(tick);
                log(
                    game,
                    "drive_tour_in_form",
                    want,
                    serde_json::json!({"got":form,"change_ticks":tick - tour.since}),
                );
                for t in SHOTS_AFTER_ENTRY {
                    shot(game, tick + t);
                }
                next(tour, Phase::Home, tick);
            } else if tick > tour.since + 600 {
                log(
                    game,
                    "drive_tour_stuck",
                    want,
                    serde_json::json!({"phase":"change"}),
                );
                tour.index += 1;
                next(tour, Phase::Home, tick);
                return Some(b);
            }
            Some(b)
        }
        Phase::Home => {
            if sub.is_some() {
                if can_press {
                    b.back = true;
                    tour.last_press = tick;
                }
            } else if cursor.unwrap_or(0) != 0 {
                if can_press {
                    b.up = true;
                    tour.last_press = tick;
                }
            } else if active {
                next(tour, Phase::Fight, tick);
                return None;
            } else {
                next(tour, Phase::Fill, tick);
                return None;
            }
            Some(b)
        }
        Phase::Fight => {
            if !active {
                // The time ran out (or Antiform reverted itself).
                log(
                    game,
                    "drive_tour_reverted",
                    want,
                    serde_json::json!({"by":"time",
                    "ticks_in_form":tour.entered.map(|e| tick - e)}),
                );
                shot(game, tick + 30);
                tour.index += 1;
                next(tour, Phase::Home, tick);
                return Some(b);
            }
            if (tick - tour.since).is_multiple_of(GAUGE_LOG) {
                log(game, "drive_tour_form_gauge", want, serde_json::json!({}));
            }
            let limit_form = form == player::forms::LIMIT;
            if limit_form && tour.limit < player::limit_form::LIMITS.len() {
                let running = limit_running;
                if tour.limit_started.is_some() && !running {
                    tour.limit += 1;
                    tour.limit_started = None;
                    // The cursor is on Limit: back to Attack.
                    next(tour, Phase::Home, tick);
                    return Some(b);
                }
                if tour.limit_started.is_some_and(|s| tick > s + LIMIT_WAIT) {
                    log(
                        game,
                        "drive_tour_stuck",
                        want,
                        serde_json::json!({"phase":"limit",
                        "limit":tour.limit}),
                    );
                    tour.limit += 1;
                    tour.limit_started = None;
                }
                if !running
                    && tour.limit < player::limit_form::LIMITS.len()
                    && tick > tour.since + 120
                    && game.sora.player.can_command(&game.clips)
                {
                    // [Tour setup] Sora at half HP so the limit's HP drain
                    // shows.
                    let v = &mut game.sora.vitals;
                    v.hp = v.hp.min(v.target.max_hp / 2).max(1);
                    log(
                        game,
                        "drive_tour_limit_menu",
                        want,
                        serde_json::json!({"limit":player::limit_form::LIMITS[tour.limit]}),
                    );
                    next(tour, Phase::Limit, tick);
                    return Some(b);
                }
                return if running { Some(b) } else { None };
            }
            if tick > tour.since + FIGHT {
                if revert_usable {
                    next(tour, Phase::Revert, tick);
                    return Some(b);
                }
                if tick == tour.since + FIGHT + 1 {
                    // Antiform in battle: Revert is greyed (FUN_1403f36c0);
                    // its time runs out.
                    log(
                        game,
                        "drive_tour_revert_greyed",
                        want,
                        serde_json::json!({}),
                    );
                }
            }
            None
        }
        Phase::Limit => {
            if limit_running {
                tour.limit_started = Some(tick);
                shot(game, tick + 60);
                shot(game, tick + 160);
                next(tour, Phase::Fight, tick);
                return Some(b);
            }
            if tick > tour.since + 400 {
                log(
                    game,
                    "drive_tour_stuck",
                    want,
                    serde_json::json!({"phase":"limit_menu",
                    "limit":tour.limit,"cursor":cursor,"sub":sub}),
                );
                tour.limit += 1;
                next(tour, Phase::Home, tick);
                return Some(b);
            }
            if can_press {
                match sub {
                    Some((12, at)) => {
                        if at == tour.limit {
                            b.decide = true;
                        } else if at > tour.limit {
                            b.up = true;
                        } else {
                            b.down = true;
                        }
                    }
                    Some(_) => b.back = true,
                    None if cursor == Some(1) => b.decide = true,
                    None if cursor.unwrap_or(0) > 1 => b.up = true,
                    None => b.down = true,
                }
                tour.last_press = tick;
            }
            Some(b)
        }
        Phase::Revert => {
            if !active || changing {
                log(
                    game,
                    "drive_tour_reverted",
                    want,
                    serde_json::json!({"by":"deck",
                    "ticks_in_form":tour.entered.map(|e| tick - e)}),
                );
                shot(game, tick + 20);
                next(tour, Phase::Leaving, tick);
                return Some(b);
            }
            if !revert_usable {
                next(tour, Phase::Home, tick);
                return Some(b);
            }
            if can_press {
                match sub {
                    Some(_) => b.back = true,
                    None if cursor == Some(3) => b.decide = true,
                    None => b.down = true,
                }
                tour.last_press = tick;
            }
            Some(b)
        }
        Phase::Leaving => {
            if !active && !changing {
                // Back to Attack, then the next fill.
                next(tour, Phase::Home, tick);
                tour.index += 1;
                tour.fill_from = (game.sora.player.drive.level, game.sora.player.drive.partial);
            }
            Some(b)
        }
        Phase::Done => None,
    }
}
