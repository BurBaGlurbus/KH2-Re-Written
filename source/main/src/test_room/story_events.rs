//! `KH2RW_STORY_EVENTS=1`: an area's story events start from the field. On
//! arrival the area raises signal 0 (FUN_140152cd0 → FUN_1401561b0): the entry
//! it picks sets its flag at once (FUN_1403f61a0), and when it names an event
//! that event plays and the entry's jump follows its end (FUN_1403ac350,
//! FUN_1403a46e0). An event writes no story state, so the field does all the
//! writes, hands over one image and the event program starts the next field.
//!
//! A door raises signal 1 with its point id first (FUN_1403ffb40): an entry that
//! answers takes the jump over, kind 3 going on to the door's own target. The
//! signals scripts raise (a mission's 37 and 38) reach the entries after the
//! mission.
//!
//! After a skipped event (`--event-skipped`) arrivals pass through skippable
//! entries without their events (FUN_1403a55b0).
//!
//! An event with no jump gives the field back in place and raises 0x4c
//! (FUN_1403ac000): here the room reloads at the place Sora left with
//! `--story-resume`.
//!
//! An event over a running field (`evtp` flags bit 0 clear) plays the same
//! way [I]: the field stops while the event program runs and comes back in
//! place, without 0x4c. In the game the field keeps running beneath it.
use super::camp_menu::CampRes;
use super::room_area::{AreaRes, Transition, start_area_job_with};
use super::room_state::Game;
use super::{Stage, game_save, party_room};
use crate::area::{Fired, SignalJump};
use bevy::prelude::*;
use save::slots::field;
use visual::fade::Fade;

/// `evtp` rows whose flags bit 0 is clear play over the running field.
const OVER_THE_FIELD: [i16; 6] = [11, 12, 13, 14, 15, 17];

/// Codes FUN_1403aabe0 hands elsewhere and returns from (FUN_1401518e0, the
/// menus' FUN_1402e4570) before looking at the entries.
pub(crate) const OTHER_HANDLERS: [i32; 32] = [
    0x13, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x6b, 0x6c, 0x6d, 0x6e, 0x6f, 0x70, 0x71, 0x72, 0x73, 0x74,
    0x75, 0x83, 0x84, 0x85, 0x8a, 0x16, 0x46, 0x4f, 0x57, 0x58, 0x59, 0x62, 0x64, 0x65, 0x76, 0x81,
];

/// Set when the F3 Story chain page put a story point in the room: from
/// then on the story's entries run here, also in the sandbox.
static CHOSEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The F3 Story chain page chose a story point (`CHOSEN`).
pub fn choose_story() {
    CHOSEN.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Never in the sandbox, which has no story (crate::sandbox), unless a
/// story point was chosen in F3.
pub fn enabled() -> bool {
    CHOSEN.load(std::sync::atomic::Ordering::Relaxed)
        || !crate::sandbox::on()
            && (visual::env::is_set("KH2RW_STORY_EVENTS") || crate::story::on())
}

/// The event name's bytes (a type-22 entry's name).
fn event_name(name: u32) -> String {
    let bytes = name.to_le_bytes();
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(4);
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

/// An entry this step can carry out: an event with a jump to a place or
/// with none (it comes back in place; one that took the field over raises
/// 0x4c, FUN_1403ac000).
fn playable(jump: &Option<SignalJump>) -> bool {
    matches!(
        jump,
        Some(
            SignalJump::Field { .. }
                | SignalJump::WorldMap(_)
                | SignalJump::Ending
                | SignalJump::EndMode
        ) | None
    )
}

/// `evtp` flags bit 0 (FUN_1403ac750 case 0): the event takes the field
/// over; clear (modes 11-15 and 17), it plays over the running field.
fn takes_field(mode: i16) -> bool {
    !OVER_THE_FIELD.contains(&(mode & 0x3f))
}

/// The event signal FUN_1403ac000 raises when a field-holding event ends
/// (`DAT_142a11480` counts them).
pub const EVENT_END: i32 = 0x4c;

/// `--story-resume x,y,z,yaw[,end]` (scene coordinates and yaw; `end` 1 when
/// the event held the field and its end raises 0x4c, the default).
pub fn parse_resume(v: &str) -> Option<([f32; 3], f32, bool)> {
    let n: Vec<f32> = v
        .split(',')
        .map(|t| t.trim().parse().ok())
        .collect::<Option<_>>()?;
    match n.as_slice() {
        [x, y, z, yaw] => Some(([*x, *y, *z], *yaw, true)),
        [x, y, z, yaw, end] => Some(([*x, *y, *z], *yaw, *end != 0.)),
        _ => None,
    }
}

/// The notices of an area entry's gifts (DAT_142a0f6d8, FUN_1403a1b60): a
/// ring of eight items, newest last. The event's end shows each in the big
/// chest's window (FUN_1402cc0b0 -> FUN_1401595b0). The event runs as a part of
/// its own, so the ring stays in the process until a room shows it: the
/// field after the event's hand-over, or the same field when no event
/// started. The flag is set from the hand-over to the next field's arrival,
/// so the field that is leaving does not show them.
/// [I] A part started as a process of its own does not see it.
static GIFT_NOTICES: std::sync::Mutex<(std::collections::VecDeque<u16>, bool)> =
    std::sync::Mutex::new((std::collections::VecDeque::new(), false));
/// FUN_1403a1ad0: the ring's count is taken modulo 8.
const GIFT_RING: usize = 8;

fn note_gift(item: u16) {
    if let Ok(mut ring) = GIFT_NOTICES.lock() {
        if ring.0.len() == GIFT_RING {
            ring.0.pop_front();
        }
        ring.0.push_back(item);
    }
}

/// An event started from this field: its notices wait for the next field.
fn hand_gifts_over() {
    if let Ok(mut ring) = GIFT_NOTICES.lock()
        && !ring.0.is_empty()
    {
        ring.1 = true;
    }
}

/// A field arrived: the notices handed over are its to show.
fn take_gifts_over() {
    if let Ok(mut ring) = GIFT_NOTICES.lock() {
        ring.1 = false;
    }
}

/// FUN_1402cc0b0: a field that is up and has not handed its notices over
/// shows them, one window each.
fn show_gifts(game: &mut Game) {
    let items: Vec<u16> = match GIFT_NOTICES.lock() {
        Ok(mut ring) if !ring.0.is_empty() && !ring.1 => ring.0.drain(..).collect(),
        _ => return,
    };
    let tick = game.tick;
    game.event(serde_json::json!({"event":"story_gift_notice","tick":tick,"items":items}));
    game.treasure.treasure_events.extend(items);
}

/// The event-gift rows enemy scripts gave this tick (`treasure_get`, 1:362),
/// for the field to hand over.
static SCRIPT_TREASURES: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());

/// 1:362 FUN_1404317f0 from an enemy script: event-gift row `row`.
pub fn request_treasure(row: u32) {
    if let Ok(mut list) = SCRIPT_TREASURES.lock() {
        list.push(row);
    }
}

/// FUN_1403a1b60 for one gift: the item into the stock (FUN_1403c3f00),
/// the row's opened bit (save+0x23ac) and the notice ring
/// ([`GIFT_NOTICES`]).
fn give_gift(game: &mut Game, g: &data::journal_table::Treasure, cause: &str) {
    let tick = game.tick;
    note_gift(g.item);
    if let Some(items) = game.items.as_mut() {
        items.give(g.item);
    }
    let Game { save, .. } = &mut *game;
    game_save::note_obtained(&mut save.base, &save.items, g.item);
    if g.opened != 0 {
        let at = save::state::CHESTS + g.opened as usize / 8;
        let b = game.save.base.u8_at(at);
        game.save.base.set_u8(at, b | 1 << (g.opened % 8));
    }
    game.event(serde_json::json!({"event":cause,"tick":tick,"row":g.id,"item":g.item}));
}

/// The field signals an event raised for the field it returns to (a
/// musical's 0x12 / 99 and 0x87, `cutscene::musical`), raised there once it
/// is up. [I] A part started as a process of its own does not see them.
static AFTER_EVENT: std::sync::Mutex<Vec<i32>> = std::sync::Mutex::new(Vec::new());

/// FUN_1403aabe0 from an event: the signal waits for the field.
pub fn raise_after_event(code: i32) {
    if let Ok(mut list) = AFTER_EVENT.lock() {
        list.push(code);
    }
}

/// The area load the story last arrived at (`u32::MAX`: none yet).
static ARRIVED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(u32::MAX);

/// Whether the story has arrived at area load `loads`: until then the
/// signals raised there are dropped (read by the tour aids).
pub fn arrived(loads: u32) -> bool {
    ARRIVED.load(std::sync::atomic::Ordering::Relaxed) == loads
}

/// Once per arrival, when the area is up.
pub fn tick(
    mut game: ResMut<Game>,
    area: Option<ResMut<AreaRes>>,
    camp: Option<Res<CampRes>>,
    mut arrived: Local<Option<u32>>,
    mut step_taken: Local<bool>,
    mut screen: Option<ResMut<ArrivalScreen>>,
) {
    let (Some(mut area), Some(camp)) = (area, camp) else {
        return;
    };
    let a = &mut *area;
    // 1:362 `treasure_get` (FUN_1404317f0), Mushroom XIII No. 13's prize:
    // FUN_1403a1a60 finds the row, FUN_1403a1e80 gives it (FUN_1403a1b60),
    // then FUN_1401595b0 shows the ring's notices in the big chest's window
    // at once (FUN_1402e4950 state 7). [U] The task FUN_1403b0cc0 makes
    // with the item record's +0x14 is not traced.
    let rows: Vec<u32> = SCRIPT_TREASURES
        .lock()
        .map(|mut l| std::mem::take(&mut *l))
        .unwrap_or_default();
    if !rows.is_empty() {
        for row in rows {
            match a.source.event_gift(row) {
                Some(g) => give_gift(&mut game, &g, "script_treasure"),
                None => {
                    let tick = game.tick;
                    game.event(serde_json::json!({"event":"script_treasure_missing",
                        "tick":tick,"row":row}));
                }
            }
        }
        show_gifts(&mut game);
    }
    // `KH2RW_STORY_STEP=<n>` [Test]: the F3 Story chain page's step `n`,
    // taken once the first room has settled: the room's objects are placed
    // from tick 30 on, and a warp before the start room's scene is up let
    // the room change clear the new room's objects as they were made.
    if !*step_taken && game.tick >= 30 && a.transition.is_none() && a.pending.is_none() {
        *step_taken = true;
        // `KH2RW_TOUR_DAMAGE=<percent>` [Tour aid]: the debug menu's player
        // damage rate, for a tour Sora far below the level the story has
        // reached (hb22's switches heal 1 HP every 6 ticks).
        if let Some(p) = visual::env::var("KH2RW_TOUR_DAMAGE").and_then(|v| v.trim().parse().ok()) {
            player::debug_config::set_percent(&player::debug_config::PLAYER_DAMAGE, p);
        }
        if let Some(n) = visual::env::var("KH2RW_STORY_STEP").and_then(|v| v.trim().parse().ok()) {
            let message = super::debug_menu::story_jump(n, a);
            let tick = game.tick;
            game.event(
                serde_json::json!({"event":"story_step","tick":tick,"step":n,
                "message":message}),
            );
            return;
        }
    }
    // `KH2RW_TOUR_SORA_AT=<tick>:<x>:<y>:<z>[:<hold>:<yaw>]` [Tour aid]:
    // Sora stands there (the field's frame) at that tick, beside a gimmick
    // or a person the run must use; with `hold`, for that many ticks more,
    // facing `yaw`.
    if let Some(v) = visual::env::var("KH2RW_TOUR_SORA_AT") {
        let n: Vec<f32> = v.split(':').filter_map(|t| t.trim().parse().ok()).collect();
        let (at, hold, yaw) = match n[..] {
            [t, x, y, z] => (Some((t, [x, y, z])), 0., None),
            [t, x, y, z, hold, yaw] => (Some((t, [x, y, z])), hold, Some(yaw)),
            _ => (None, 0., None),
        };
        if let Some((t, p)) = at
            && (t as u64..=(t + hold) as u64).contains(&game.tick)
        {
            game.sora.player.position = p;
            if let Some(yaw) = yaw {
                game.sora.player.yaw = yaw;
            }
            let tick = game.tick;
            if tick == t as u64 {
                game.event(serde_json::json!({"event":"tour_sora_at","tick":tick,"at":p}));
            }
        }
    }
    if !enabled() {
        return;
    }
    // (The arrival's screen, if `screen` has not seen this load yet.)
    if let Some(screen) = screen.as_deref_mut() {
        decide_screen(&mut game, a, screen);
    }
    if a.transition.is_some() || a.pending.is_some() {
        return;
    }
    // Every load raises signal 0, a reload in place too (FUN_140152cd0).
    if *arrived == Some(a.loads) {
        show_gifts(&mut game);
        // Signals raised in the area (FUN_1403aabe0 step 4), the mission
        // having had them first.
        for (code, arg) in std::mem::take(&mut game.world_signals.story_signals) {
            if a.transition.is_some() || OTHER_HANDLERS.contains(&code) {
                continue;
            }
            if let Some(index) =
                ::area::script::find_entry(&a.current.state.setup.events, code, arg)
            {
                run_entry(&mut game, &camp, a, index, code, None, false);
            }
        }
        return;
    }
    game.world_signals.story_signals.clear();
    *arrived = Some(a.loads);
    if let Some(screen) = screen.as_deref_mut() {
        screen.processed = Some(a.loads);
    }
    ARRIVED.store(a.loads, std::sync::atomic::Ordering::Relaxed);
    take_gifts_over();
    // The event's signals reach the mission, the world scripts and the
    // area's entries as any raised here (`boss::mission_tick`).
    let raised: Vec<i32> = AFTER_EVENT
        .lock()
        .map(|mut l| std::mem::take(&mut *l))
        .unwrap_or_default();
    if !raised.is_empty() {
        let tick = game.tick;
        game.event(serde_json::json!({"event":"story_event_signals","tick":tick,"codes":raised}));
        game.world_signals
            .mission_signals
            .extend(raised.into_iter().map(|c| (c, 0)));
    }
    // An event with no jump ended: the field is back in place (here a reload
    // at the place it left), Sora where he stood, and FUN_1403ac000's 0x4c
    // stands for the arrival's signal 0.
    if let Some((position, yaw, end)) = game.world_signals.story_resume.take() {
        game.sora.player.position = position;
        game.sora.player.yaw = yaw;
        if end {
            game.world_signals.story_signals.push((EVENT_END, 0));
        }
        let record = serde_json::json!({"event":"story_resume","tick":game.tick,
            "world":a.current.world,"area":a.current.area,"position":position});
        game.event(record);
        return;
    }
    // The area's points (kind, id, the +0x1c signal word, flags): what of
    // the field can raise the signals its entries wait on.
    let points: Vec<_> = a
        .current
        .state
        .objects
        .iter()
        .map(|o| (o.point.kind, o.point.id, o.point.header_word(), o.flags))
        .collect();
    let waiting: Vec<_> = a
        .current
        .state
        .setup
        .events
        .iter()
        .filter(|e| e.signal > 0)
        .map(|e| (e.signal, e.spawn_id, e.flag))
        .collect();
    // What the room's talks can raise: each townsperson's and talk point's
    // script (its op-3 signals and its messages' choice rows) and the gates.
    let talks = a
        .current
        .npcs
        .iter()
        .map(|n| n.talk)
        .chain(a.current.deferred.iter().map(|d| d.spawn.entity.talk))
        .chain(a.current.talk_points.iter().map(|p| p.talk))
        .filter(|&t| t != 0);
    let mut talk_signals = std::collections::BTreeSet::new();
    for talk in talks {
        for op in a.current.scripts.get(&talk).into_iter().flatten() {
            match op {
                visual::dialogue::Op::Signal(n) => {
                    talk_signals.insert(*n as i32);
                }
                visual::dialogue::Op::Message(id) => {
                    if let Some(text) = a.current.lines.get(id) {
                        talk_signals.extend(visual::dialogue::message_choices(text));
                    }
                }
                _ => {}
            }
        }
    }
    let gate_signals: Vec<_> = a.current.gates.iter().map(|g| g.signal).collect();
    let talk_points: Vec<_> = a
        .current
        .talk_points
        .iter()
        .map(|p| (p.talk, p.command, p.position.to_array()))
        .collect();
    let record = serde_json::json!({"event":"story_arrival","tick":game.tick,
        "world":a.current.world,"area":a.current.area,"programs":a.current.programs,
        "loads":a.loads,"points":points,"waiting":waiting,
        "talk_signals":talk_signals,"gate_signals":gate_signals,"talk_points":talk_points});
    game.event(record);
    // Load-time writes: op 0x19 (FUN_1403a24c0).
    for flag in a.current.state.setup.set_flags.clone() {
        if !a.source.progress().test(flag) {
            a.source.progress_mut().set(flag);
        }
    }
    let Some(index) = ::area::script::find_entry(&a.current.state.setup.events, 0, 0) else {
        game.world_signals.event_skipped = false;
        return;
    };
    // FUN_1403a55b0: after a skipped event, an entry of mode 2 or 3 without
    // bits 0x40 and 0x80, in an area with no mission, fires with no event and
    // its jump follows at once; the chain stops at the first that can't.
    let skip = game.world_signals.event_skipped
        && a.current.state.setup.missions.is_empty()
        && a.current.state.setup.events[index]
            .event
            .is_some_and(|(_, mode)| matches!(mode & 0x3f, 2 | 3) && mode & 0xc0 == 0);
    game.world_signals.event_skipped = skip;
    run_entry(&mut game, &camp, a, index, 0, None, skip);
    // The field stays black only while it is being left: an event handed
    // over (the room ends) or a jump under way (its load lets go of the
    // hold). An unattended run that stops short of the event shows it.
    let ending = game.limits.limit.is_some_and(|n| n <= game.tick);
    if !ending && a.transition.is_none() && a.pending.is_none() {
        crate::loading_screen::hold(false);
    }
}

/// Which area loads have had their screen decided and their arrival
/// carried out (`screen`, `tick`).
#[derive(Resource, Default)]
pub struct ArrivalScreen {
    decided: Option<u32>,
    processed: Option<u32>,
}

/// FUN_140152cd0 raises signal 0 as the area loads, before the screen
/// opens: an entry that hands the screen to its event (or leaves at once)
/// means the field is never seen first. Every frame, ticking or not (an
/// unattended run's clock waits for its warm-up, a slow first frame has no
/// tick yet): as soon as an area is in, its screen is held black under its
/// fade-in until the hand-over (`loading_screen::hold`). The entry itself
/// still fires in `tick`.
pub fn screen(
    mut game: ResMut<Game>,
    area: Option<Res<AreaRes>>,
    mut screen: ResMut<ArrivalScreen>,
) {
    if let Some(a) = area
        && enabled()
    {
        decide_screen(&mut game, &a, &mut screen);
    }
}

fn decide_screen(game: &mut Game, a: &AreaRes, screen: &mut ArrivalScreen) {
    if a.pending.is_some() || screen.decided == Some(a.loads) || screen.processed == Some(a.loads) {
        return;
    }
    screen.decided = Some(a.loads);
    if arrival_leaves(game, a) {
        crate::loading_screen::hold(true);
        let tick = game.tick;
        game.event(serde_json::json!({"event":"story_arrival_held","tick":tick,
            "world":a.current.world,"area":a.current.area,"loads":a.loads}));
    }
}

/// Whether the arrival's signal-0 entry (`tick` below) will leave the field
/// before the player has it: an event that hands the screen over (or one
/// skipped into its jump), as `run_entry` carries them out.
fn arrival_leaves(game: &Game, a: &AreaRes) -> bool {
    // An event's end in place: the field comes back (0x4c, not signal 0).
    if game.world_signals.story_resume.is_some() {
        return false;
    }
    let events = &a.current.state.setup.events;
    let Some(index) = ::area::script::find_entry(events, 0, 0) else {
        return false;
    };
    let entry = &events[index];
    let jump = a.source.entry_jump(entry);
    match entry.event {
        Some(_) => playable(&jump),
        // No event: a jump straight away (a gate's, FUN_140152990).
        None => matches!(
            jump,
            Some(SignalJump::Field { .. } | SignalJump::WorldMap(_))
        ),
    }
}

/// FUN_1403ffb40 → FUN_1403aabe0(1, id): before a door's jump. True when an
/// entry answered and took the jump over; false leaves the door's own jump
/// (FUN_140152990).
pub fn door(
    game: &mut Game,
    camp: Option<&CampRes>,
    a: &mut AreaRes,
    point: u16,
    target: (u8, u8, u8),
) -> bool {
    if !enabled() {
        return false;
    }
    let Some(camp) = camp else {
        return false;
    };
    let Some(index) = ::area::script::find_entry(&a.current.state.setup.events, 1, point.into())
    else {
        return false;
    };
    run_entry(game, camp, a, index, 1, Some(target), false)
}

/// FUN_140154e20 → FUN_1403aabe0(0x21, 0) (`story_chain::world_exit`):
/// leaving for the world map first raises WORLD_EXIT to the area's entries;
/// the flag the answer writes goes into `image`, the world map's hand-off.
/// The flag set, if any.
pub fn world_exit(a: &AreaRes, image: &mut save::data::SaveData) -> Option<i16> {
    if !enabled() {
        return None;
    }
    let events = &a.current.state.setup.events;
    ::area::script::find_entry(events, ::area::story_chain::WORLD_EXIT, 0)?;
    let mut progress = a.source.progress().clone();
    let flag = ::area::story_chain::world_exit(events, &mut progress);
    *image = game_save::story_image(&progress, image);
    flag
}

/// FUN_1403f61a0 and what follows it for the entry a signal picked. `door` is
/// the stored target kind 3 goes on to (`DAT_140717028`); `skip` leaves the
/// event out. False when the entry is one this step can't carry out, which
/// is then left unfired.
fn run_entry(
    game: &mut Game,
    camp: &CampRes,
    a: &mut AreaRes,
    index: usize,
    signal: i32,
    door: Option<(u8, u8, u8)>,
    skip: bool,
) -> bool {
    let tick = game.tick;
    let here = (a.current.world, a.current.area);
    let entry = a.current.state.setup.events[index].clone();
    // FUN_1403a46e0: kind 3's target is the door's.
    let resolve = |a: &AreaRes| match (entry.jump, door) {
        (Some([3, ..]), Some((world, area, entrance))) => {
            a.source.redirect(Some(SignalJump::Field {
                world,
                area,
                entrance,
                programs: [-1; 3],
            }))
        }
        _ => a.source.entry_jump(&entry),
    };
    let jump = resolve(a);
    if entry.event.is_some() && !playable(&jump) {
        game.event(serde_json::json!({"event":"story_event_left","tick":tick,
            "world":here.0,"area":here.1,"signal":signal,"mode":entry.event.map(|e| e.1),
            "jump":format!("{jump:?}")}));
        return false;
    }
    let Fired { event, flag, gifts } = a
        .source
        .fire_entry(&mut a.current.state.setup.events, index);
    // FUN_1403f61a0: the entry's spawn points switch on or off.
    a.current.state.apply_points(&entry.points);
    for g in &gifts {
        give_gift(game, g, "story_gift");
    }
    let name = event.filter(|_| !skip).map(|(name, _)| event_name(name));
    let kept = entry.event.is_some_and(|(_, mode)| !takes_field(mode));
    // The jump is read when the event ends (FUN_1403ac750 case 9), after the
    // entry's flag: FUN_1403a46e0's redirect sees it.
    let jump = resolve(a);
    // FUN_1403a46e0: sub-op 4 works on the row of the jump's world; sub-op 7's
    // mode shows the notice, 2 also stripping whoever left.
    let notice = entry.party.filter(|&p| p >= 0).and_then(|party| {
        let world = match jump {
            Some(SignalJump::Field { world, .. }) => world,
            _ => here.0,
        };
        let preset = a.source.member_preset(party as usize)?;
        let old = game_save::world_party(&game.save.party_table, world);
        let new = game_save::row_with_presets(old, &[preset]);
        if let Some(to) = game.save.party_table.get_mut(world as usize) {
            *to = new;
        }
        let mode = entry.mode.unwrap_or(0);
        if mode == 2 {
            game_save::strip_departing(game, &old, &new);
        }
        (mode != 0).then_some((old, mode))
    });
    game.event(
        serde_json::json!({"event":"story_signal","tick":tick,"signal":signal,"world":here.0,
        "area":here.1,"programs":a.current.programs,"flag":flag,
        "flag_name":flag.and_then(|f| crate::dev_names::progress(f as u16 as u32)),"story_event":name,"skipped":skip,
        "jump":format!("{jump:?}")}),
    );
    // FUN_1403ac750 state 9 with kind 0: an event with no jump gives the
    // field back in place.
    if jump.is_none()
        && let Some(name) = name
    {
        let code = ::area::progress::WORLDS
            .get(here.0 as usize)
            .copied()
            .unwrap_or("zz");
        // FUN_1403a46e0 with no target: the reset kind runs on its own
        // (FUN_1403a5650), here as the event starts [I].
        if let Some(kind) = entry.party_reset.filter(|&k| k != 0) {
            super::area_reset::apply(game, kind.into());
        }
        let p = game.sora.player.position;
        let held = entry.event.is_some_and(|(_, mode)| takes_field(mode));
        let resume = format!(
            "{},{},{},{},{}",
            p[0],
            p[1],
            p[2],
            game.sora.player.yaw,
            u8::from(held)
        );
        start_event(
            game,
            camp,
            a,
            &format!("{code}:{}:{name}", here.1),
            (here.0, here.1, 0),
            a.current.programs,
            notice,
            Some(resume),
            false,
            kept,
        );
        return true;
    }
    // Kinds 5 and 6 leave the field for good: the ending screen, or the
    // end of the game mode.
    if let Some(j @ (SignalJump::Ending | SignalJump::EndMode)) = jump {
        let event = name.map(|name| {
            let code = ::area::progress::WORLDS
                .get(here.0 as usize)
                .copied()
                .unwrap_or("zz");
            format!("{code}:{}:{name}", here.1)
        });
        leave_mode(game, camp, a, j, event);
        return true;
    }
    // Kind 4: the world map beside its world (FUN_140154e20), after the
    // event when there is one.
    if let Some(SignalJump::WorldMap(map)) = jump {
        match name {
            Some(name) => {
                let code = ::area::progress::WORLDS
                    .get(here.0 as usize)
                    .copied()
                    .unwrap_or("zz");
                start_event(
                    game,
                    camp,
                    a,
                    &format!("{code}:{}:{name}", here.1),
                    (map, 0, 0),
                    [-1; 3],
                    notice,
                    None,
                    true,
                    kept,
                );
            }
            None => {
                game.party_state.party_notice = notice;
                game_save::jump_to_world_map(game, camp, Some(&*a));
            }
        }
        return true;
    }
    let Some(SignalJump::Field {
        world,
        area: place,
        entrance,
        programs,
    }) = jump
    else {
        return true;
    };
    match name {
        Some(name) => {
            let code = ::area::progress::WORLDS
                .get(here.0 as usize)
                .copied()
                .unwrap_or("zz");
            start_event(
                game,
                camp,
                a,
                &format!("{code}:{}:{name}", here.1),
                (world, place, entrance),
                programs,
                notice,
                None,
                false,
                kept,
            );
        }
        // No event: the jump as a gate's (FUN_1403a46e0 → FUN_140152990).
        None => {
            // [I] FUN_140152a90 waits for the camp: the notice opens as the
            // next room starts here, where no camp waits for the jump.
            game.party_state.party_notice = notice;
            // FUN_1403a46e0's mode from the jump's fade word (s5), then
            // FUN_140156520: bit 31 only stores the arrival, 1 fades out to
            // black and 2 to white over 15, 0 closes the iris.
            let (leave, arrival) = jump_mode(entry.jump.map_or(-1, |j| j[5]));
            let mut fade = Fade::default();
            let stage = match leave {
                Leave::Iris => Stage::Closing,
                Leave::Fade { white } => {
                    fade.fade_out(15, white);
                    Stage::Black
                }
                Leave::Cut => {
                    fade.fade_out(1, false);
                    Stage::Black
                }
                // Mode 3: no fade, the area loads under the still frame.
                Leave::Still => Stage::Black,
            };
            // FUN_140152990 keeps the jump's reset kind for FUN_140152a90.
            if let Some(kind) = entry.party_reset.filter(|&k| k != 0) {
                super::area_reset::apply(game, kind.into());
            }
            a.transition = Some(Transition {
                stage,
                iris: None,
                fade,
                target: (world, place, entrance),
                arrival,
                job: start_area_job_with(&a.source, (world, place, entrance), programs),
            });
        }
    }
    true
}

/// FUN_1403a46e0's kinds 5 and 6, after the entry's event when it has one
/// (FUN_1403ac750 state 9 reads the jump as the event ends):
/// - kind 5, FUN_1402e4950(0xf, -1): menu mode 0x0F, the ending screen
///   (the `ending` part, on the hand-off save);
/// - kind 6, FUN_140154dd0(0) -> FUN_140154ee0: the screen fades out over
///   15 frames (FUN_140156ce0(fade, 0xf)), the task waits for the fade
///   (state 4) and ends the game mode (FUN_140150a90's vtable +8): here the
///   launcher's title.
pub(super) fn leave_mode(
    game: &mut Game,
    c: &CampRes,
    a: &AreaRes,
    jump: SignalJump,
    event: Option<String>,
) {
    let tick = game.tick;
    let mut image = game_save::capture(game, c, Some(a));
    image.seal();
    let args = game.save.args.clone();
    let unattended = game.unattended.autoplay.is_some() && !crate::save_files::chain_test();
    let (root, manifest) = match (args.first(), args.get(1)) {
        (Some(r), Some(m)) => (
            r.to_string_lossy().into_owned(),
            m.to_string_lossy().into_owned(),
        ),
        _ => (String::new(), String::new()),
    };
    let started = match (&jump, &event) {
        _ if unattended || root.is_empty() => false,
        (SignalJump::Ending, Some(ev)) => {
            crate::save_files::write_handoff(&image).is_ok()
                && crate::save_files::start_next(vec![
                    "event".into(),
                    root,
                    manifest,
                    "--event".into(),
                    with_field_track(ev, a),
                    "--party-save".into(),
                    "--ending".into(),
                ])
        }
        (SignalJump::Ending, None) => {
            crate::save_files::write_handoff(&image).is_ok()
                && crate::save_files::start_next(vec![
                    "ending".into(),
                    root,
                    manifest,
                    "--load-image".into(),
                    crate::save_files::handoff_path()
                        .to_string_lossy()
                        .into_owned(),
                ])
        }
        // [I] An event before kind 6 plays, then the title.
        (_, Some(ev)) => crate::save_files::start_next(vec![
            "event".into(),
            root,
            manifest,
            "--event".into(),
            with_field_track(ev, a),
            "--then-title".into(),
            String::new(),
        ]),
        (_, None) => {
            game.screen_state.screen_fade.fade_out(15, false);
            crate::host::handoff("Title")
        }
    };
    if started {
        // Kind 6's fade runs its 15 frames before the room closes.
        let wait = if matches!(jump, SignalJump::EndMode) && event.is_none() {
            15
        } else {
            0
        };
        game.limits.limit = Some(tick + wait);
    }
    game.event(serde_json::json!({"event":"story_leave_mode","tick":tick,
        "jump":format!("{jump:?}"),"event_name":event,"started":started}));
}

/// How a jump leaves the field (FUN_140156520 by the mode).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Leave {
    /// Mode 0: the iris closes (FUN_14015f770, the door's sequence).
    Iris,
    /// Modes 1 and 2: a fade to black or white over 15.
    Fade { white: bool },
    /// Mode 3 (FUN_140156520 -> LAB_140156450): the frame is captured and
    /// stays, with no fade.
    Still,
    /// Bit 31: no fade-out, the arrival mode only.
    Cut,
}

/// FUN_1403a46e0's fade word (s5) into how the field is left and the arrival
/// FUN_1401561b0 plays (None, mode 0, is the iris opening, FUN_14015f560). A
/// word with bit 14 has no fade-out (bit 31); a negative one counts as 0.
fn jump_mode(word: i16) -> (Leave, Option<u8>) {
    let mut f = i32::from(word);
    if f < 0 {
        f = 0;
    } else if f & 0x4000 != 0 {
        f = (f & !0x4000) | i32::MIN;
    }
    let mode = (f & 0x3fff_ffff) as u8;
    let arrival = (mode != 0).then_some(mode);
    let leave = if f < 0 {
        Leave::Cut
    } else {
        match mode {
            0 => Leave::Iris,
            2 => Leave::Fade { white: true },
            3 => Leave::Still,
            _ => Leave::Fade { white: false },
        }
    };
    (leave, arrival)
}

/// The event player's `--event` for `event` (`<world>:<area>:<name>`),
/// with the field track that plays as it starts (`@<bgm>`).
fn with_field_track(event: &str, a: &AreaRes) -> String {
    let mut parts = event.split(':');
    let world = parts
        .next()
        .and_then(|code| ::area::progress::WORLDS.iter().position(|w| *w == code));
    let area = parts.next().and_then(|n| n.parse::<u8>().ok());
    let here = (a.current.world, a.current.area);
    match (world, area) {
        (Some(w), Some(n)) => match a.source.field_track(w as u8, n, here) {
            Some(bgm) => format!("{event}@{bgm}"),
            None => event.to_owned(),
        },
        _ => event.to_owned(),
    }
}

/// The programs of the room an event plays in, for the room's objects that
/// stand in it (`--programs`): this room's own when the event is here (the
/// entry's event starts in the room as it is, FUN_1403ac350; its jump is
/// read when the event ends), the jump's for an event at the jump's place,
/// none for an event somewhere else.
fn event_programs(
    event: &str,
    a: &AreaRes,
    jump: (u8, u8),
    programs: [i16; 3],
) -> Option<[i16; 3]> {
    let mut parts = event.split(':');
    let world = parts
        .next()
        .and_then(|code| ::area::progress::WORLDS.iter().position(|w| *w == code))?
        as u8;
    let area = parts.next().and_then(|n| n.parse::<u8>().ok())?;
    if (world, area) == (a.current.world, a.current.area) {
        Some(a.current.programs)
    } else if (world, area) == jump {
        Some(programs)
    } else {
        None
    }
}

/// The image at the jump's place, and the event program, which starts the next
/// field when it ends (`--then-room`).
#[allow(clippy::too_many_arguments)]
fn start_event(
    game: &mut Game,
    c: &CampRes,
    a: &AreaRes,
    event: &str,
    (world, number, entrance): (u8, u8, u8),
    programs: [i16; 3],
    notice: Option<([u8; 4], i16)>,
    resume: Option<String>,
    then_map: bool,
    // The event plays over the running field (`takes_field` false): the
    // room's save points stay in it (`--field-kept`).
    kept: bool,
) {
    let mut image = game_save::capture(game, c, Some(a));
    // The last fight's jump to es program 51 (eh20 evt 74, signal 7): the
    // ending chain of events and movies, then the ending screen.
    if (world, programs[0]) == crate::ending::CHAIN_START {
        image.seal();
        let args = game.save.args.clone();
        let started = (game.unattended.autoplay.is_none() || crate::save_files::chain_test())
            && crate::save_files::write_handoff(&image).is_ok()
            && match (args.first(), args.get(1)) {
                (Some(root), Some(manifest)) => {
                    let stock = game_save::read_stock(&game.save.items, &image);
                    // Jiminy's Journal completion from the camp's tables.
                    let journal = c.journal_source.as_ref().map_or(0, |j| {
                        super::journal_data(c, j, 1, i32::from(world), false).completion()
                    });
                    crate::save_files::start_next(crate::ending::chain_args(
                        root, manifest, event, &image, &stock, journal,
                    ))
                }
                _ => false,
            };
        if started {
            game.limits.limit = Some(game.tick);
        }
        let tick = game.tick;
        game.event(
            serde_json::json!({"event":"ending_chain","tick":tick,"name":event,
            "started":started}),
        );
        return;
    }
    // A world-map jump: the save holds the map's entrance beside `world`
    // (FUN_140154e20) and the event program starts the map after it.
    let (world, number, entrance) = if then_map {
        if let Some(flag) = world_exit(a, &mut image) {
            let tick = game.tick;
            game.event(serde_json::json!({"event":"story_world_exit","tick":tick,"flag":flag}));
        }
        let t = ::area::world_state::world_map_entry(world);
        (t.world, t.area, t.entrance)
    } else {
        (world, number, entrance)
    };
    image.set_u8(field::WORLD, world);
    image.set_u8(field::AREA, number);
    image.set_u8(field::ENTRANCE, entrance);
    image.seal();
    let tick = game.tick;
    if let Some(path) = &game.save.dump
        && let Err(e) = std::fs::write(path, image.bytes())
    {
        eprintln!("Save dump rejected: {e}");
    }
    let args = game.save.args.clone();
    let config = if then_map {
        args.get(2).cloned()
    } else {
        ::area::progress::WORLDS
            .get(world as usize)
            .zip(args.get(2))
            .and_then(|(code, arena)| {
                let programs = (programs != [-1; 3]).then_some(programs);
                crate::launcher::landing_room_config(arena, code, number, entrance, programs, &[])
                    .map_err(|e| eprintln!("The next field could not start: {e}"))
                    .ok()
            })
    };
    // An unattended run stops at the hand-over: its captures are the room's.
    let started = (game.unattended.autoplay.is_none() || crate::save_files::chain_test())
        && crate::save_files::write_handoff(&image).is_ok()
        && match (args.first(), args.get(1), &config) {
            (Some(root), Some(manifest), Some(config)) => crate::save_files::start_next(
                vec![
                    "event".into(),
                    root.to_string_lossy().into_owned(),
                    manifest.to_string_lossy().into_owned(),
                    "--event".into(),
                    with_field_track(event, a),
                    "--party-save".into(),
                ]
                .into_iter()
                .chain(
                    event_programs(event, a, (world, number), programs)
                        .into_iter()
                        .flat_map(|p| {
                            [
                                "--programs".to_owned(),
                                format!("{},{},{}", p[0], p[1], p[2]),
                            ]
                        }),
                )
                .chain(kept.then(|| "--field-kept".to_owned()))
                .chain([
                    if then_map {
                        "--then-map"
                    } else {
                        "--then-room"
                    }
                    .into(),
                    config.to_string_lossy().into_owned(),
                ])
                .chain(notice.into_iter().flat_map(|(old, mode)| {
                    [
                        "--party-notice".to_owned(),
                        party_room::notice_arg(old, mode),
                    ]
                }))
                .chain(
                    resume
                        .iter()
                        .flat_map(|r| ["--resume".to_owned(), r.clone()]),
                )
                .collect::<Vec<_>>(),
            ),
            _ => false,
        };
    if started {
        game.limits.limit = Some(tick);
        hand_gifts_over();
    }
    game.event(
        serde_json::json!({"event":"story_event","tick":tick,"name":event,
        "world":world,"area":number,"entrance":entrance,"programs":programs,"started":started,
        "resume":resume,"then_map":then_map}),
    );
}
