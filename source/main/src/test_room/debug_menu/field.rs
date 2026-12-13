//! LOCALSET, PROGRESS, SIGNAL and MISSION: the original debug menu's
//! editors, filled from the install's `dbg/` name files
//! (`crate::dev_names`). An install without the files shows empty lists.
//! The Story chain pages list the story walk (`area::story_chain`) and put
//! any of its steps in the room.
use super::super::room_area::AreaRes;
use super::super::room_state::Game;
use super::super::story_events;
use super::*;
use ::area::story_chain::{Reach, Walk};
use data::debug_names::{DebugNames, Jump, Mission};
use std::sync::{Arc, Mutex};

/// The story walk, made once per process when its page first opens.
static STORY: Mutex<Option<Arc<Walk>>> = Mutex::new(None);

fn names() -> Option<&'static DebugNames> {
    crate::dev_names::names()
}

fn code(world: u8) -> &'static str {
    ::area::progress::world_code(world).unwrap_or("??")
}

fn row(label: &str, value: String, action: Action, enabled: bool) -> Row {
    Row::new(label, action, enabled).value(&value)
}

/// Whether a warp can start now.
fn free(area: Option<&AreaRes>) -> bool {
    area.is_some_and(|a| a.transition.is_none() && a.pending.is_none())
}

/// Whether the install has room `room` of `world`.
fn has_room(area: Option<&AreaRes>, world: u8, room: u8) -> bool {
    area.is_some_and(|a| a.source.rooms(world).contains(&room))
}

/// The world list of a per-world file: each world with rows, and its count.
fn world_rows<T>(lists: Option<&Vec<Vec<T>>>, page: fn(u8) -> Page) -> Vec<Row> {
    let Some(lists) = lists else {
        return vec![row(
            "No dbg/ files in this install",
            String::new(),
            Action::Info,
            false,
        )];
    };
    let mut list = vec![section("Worlds")];
    list.extend(
        lists
            .iter()
            .enumerate()
            .filter(|(_, l)| !l.is_empty())
            .map(|(w, l)| {
                row(
                    area::world_name(w as u8),
                    format!("{} {}", code(w as u8), l.len()),
                    Action::Page(page(w as u8)),
                    true,
                )
            }),
    );
    list
}

pub(super) fn local_worlds() -> Vec<Row> {
    world_rows(names().map(|n| &n.jumps), Page::LocalSet)
}

pub(super) fn progress_worlds() -> Vec<Row> {
    world_rows(names().map(|n| &n.progress), Page::Progress)
}

pub(super) fn mission_worlds() -> Vec<Row> {
    world_rows(names().map(|n| &n.missions), Page::Missions)
}

/// The heading a jump goes under: missions, Theater chapters, the rest.
fn jump_group(name: &str) -> usize {
    if name.contains("_MS") {
        0
    } else if name.starts_with("CHAP") {
        1
    } else {
        2
    }
}

pub(super) fn local_set(world: u8, area: Option<&AreaRes>) -> Vec<Row> {
    let Some(jumps) = names().and_then(|n| n.jumps.get(usize::from(world))) else {
        return Vec::new();
    };
    let can = free(area);
    let mut list = Vec::new();
    for (group, heading) in ["Missions", "Theater", "Events"].into_iter().enumerate() {
        let mut first = true;
        for (i, j) in jumps.iter().enumerate() {
            if jump_group(&j.name) != group {
                continue;
            }
            if first {
                list.push(section(heading));
                first = false;
            }
            list.push(row(
                &j.name,
                format!("{}{:02} {}", code(world), j.area, j.program),
                Action::LocalJump(world, i as u16),
                can && has_room(area, world, j.area),
            ));
        }
    }
    list
}

pub(super) fn progress(world: u8, area: Option<&AreaRes>) -> Vec<Row> {
    let Some(flags) = names().and_then(|n| n.progress.get(usize::from(world))) else {
        return Vec::new();
    };
    flags
        .iter()
        .map(|f| {
            let on = area.is_some_and(|a| a.source.progress().test(f.id));
            row(
                &f.name,
                if on { "On" } else { "Off" }.into(),
                Action::Flag(f.id),
                area.is_some(),
            )
        })
        .collect()
}

/// The world events of `dbg/worldflag.dbg` (the E3 menu's world flags):
/// marked or not in the save's event bits.
pub(super) fn world_events(area: Option<&AreaRes>) -> Vec<Row> {
    let Some(n) = names().filter(|_| area.is_some()) else {
        return vec![info("Needs a game room loaded", "")];
    };
    n.world_flags
        .iter()
        .filter(|f| f.id < 256)
        .map(|f| {
            let bits = area.map(|a| a.source.progress().world.event_bits);
            let set = bits.is_some_and(|b| {
                b.get(f.id as usize / 32)
                    .is_some_and(|w| w >> (f.id % 32) & 1 != 0)
            });
            row(
                &f.name,
                if set { "Marked" } else { "" }.into(),
                Action::WorldEvent(f.id as u8),
                area.is_some() && !set,
            )
            .detail(format!("World event {}", f.id))
        })
        .collect()
}

/// The menu flags, by the developers' names.
pub(super) fn menu_flags(area: Option<&AreaRes>) -> Vec<Row> {
    let Some(n) = names().filter(|_| area.is_some()) else {
        return vec![info("Needs a game room loaded", "")];
    };
    n.menu_flags
        .iter()
        .map(|f| {
            let on = area.is_some_and(|a| a.source.progress().world.menu_flag(f.id));
            row(
                &f.name,
                if on { "On" } else { "Off" }.into(),
                Action::MenuFlag(f.id),
                area.is_some(),
            )
            .detail(format!("Menu flag {}", f.id))
        })
        .collect()
}

pub(super) fn signals() -> Vec<Row> {
    let Some(n) = names() else {
        return Vec::new();
    };
    n.signals
        .iter()
        .map(|s| row(&s.name, s.id.to_string(), Action::Signal(s.id), true))
        .collect()
}

/// Where a mission starts: its world, area and program.
fn mission_place(world: u8, m: &Mission) -> Option<(u8, u8, u16)> {
    let program = m.program();
    let world = if usize::from(m.world) < ::area::progress::WORLDS.len() {
        m.world
    } else {
        world
    };
    let area = m.area.or_else(|| {
        let p = program?;
        names()?
            .jumps
            .get(usize::from(world))?
            .iter()
            .find(|j: &&Jump| j.program == p)
            .map(|j| j.area)
    })?;
    Some((world, area, program.unwrap_or(u16::MAX)))
}

pub(super) fn missions(world: u8, area: Option<&AreaRes>) -> Vec<Row> {
    let Some(list) = names().and_then(|n| n.missions.get(usize::from(world))) else {
        return Vec::new();
    };
    let can = free(area);
    list.iter()
        .enumerate()
        .map(|(i, m)| {
            let place = mission_place(world, m);
            row(
                &m.name,
                place.map_or_else(
                    || "No area".into(),
                    |(w, a, _)| format!("{}{a:02}", code(w)),
                ),
                Action::MissionJump(world, i as u16),
                can && place.is_some_and(|(w, a, _)| has_room(area, w, a)),
            )
        })
        .collect()
}

/// The story walk (made with the room's install when first asked for).
fn story(area: Option<&AreaRes>) -> Option<Arc<Walk>> {
    let mut cached = STORY.lock().ok()?;
    if cached.is_none() {
        *cached = area?.source.story_walk(None).map(|(w, _)| Arc::new(w));
    }
    cached.clone()
}

/// The walk's parts: runs of steps in one world, `(first, end, world)`.
fn parts(walk: &Walk) -> Vec<(usize, usize, u8)> {
    let mut out: Vec<(usize, usize, u8)> = Vec::new();
    for (i, h) in walk.hops.iter().enumerate() {
        match out.last_mut() {
            Some(p) if p.2 == h.world => p.1 = i + 1,
            _ => out.push((i, i + 1, h.world)),
        }
    }
    out
}

pub(super) fn story_parts(area: Option<&AreaRes>) -> Vec<Row> {
    let Some(walk) = story(area) else {
        return vec![row(
            "The story walk needs a game room loaded",
            String::new(),
            Action::Info,
            false,
        )];
    };
    let events = walk.hops.iter().filter(|h| h.event.is_some()).count();
    let mut list = vec![section(&format!(
        "{} steps, {events} events, to {}",
        walk.hops.len(),
        walk.stop
    ))];
    for (i, (first, end, world)) in parts(&walk).into_iter().enumerate() {
        list.push(row(
            &format!("{}. {}", i + 1, area::world_name(world)),
            format!("{}-{end}", first + 1),
            Action::Page(Page::StoryPart(i as u16)),
            true,
        ));
    }
    list
}

pub(super) fn story_part_title(part: u16) -> String {
    let walk = STORY.lock().ok().and_then(|c| c.clone());
    walk.and_then(|w| {
        let (first, end, world) = *parts(&w).get(usize::from(part))?;
        Some(format!("{} {}-{end}", area::world_name(world), first + 1))
    })
    .unwrap_or_else(|| "Story Chain".into())
}

/// How the walk reached a step, short.
fn reach_text(reach: &Reach) -> String {
    let flag = |f: u32| {
        names()
            .and_then(|n| n.progress_name(f))
            .map_or_else(|| format!("flag {f:#x}"), str::to_owned)
    };
    match reach {
        Reach::Arrival(0) => String::new(),
        Reach::Arrival(s) => format!("after signal {s:#x}"),
        Reach::Walk => "walk in".into(),
        Reach::Raised(s, _) => names()
            .and_then(|n| n.signal_name(*s as u32))
            .map_or_else(|| format!("signal {s:#x}"), |n| format!("on {n}")),
        Reach::ScriptFlag(f) => format!("after {}", flag(*f)),
        Reach::WorldMap => "world map".into(),
        Reach::LandingFlag(f) => format!("world map, {}", flag(*f)),
        Reach::Object(f) => format!("an object sets {}", flag(*f)),
    }
}

pub(super) fn story_part(part: u16, area: Option<&AreaRes>) -> Vec<Row> {
    let Some(walk) = story(area) else {
        return Vec::new();
    };
    let Some(&(first, end, _)) = parts(&walk).get(usize::from(part)) else {
        return Vec::new();
    };
    let can = free(area);
    (first..end)
        .map(|i| {
            let h = &walk.hops[i];
            let what = match (h.event_name(), h.flag.filter(|&f| f >= 0)) {
                (Some(e), _) => format!("Event {e}"),
                (None, Some(f)) => names()
                    .and_then(|n| n.progress_name(f as u32))
                    .map_or_else(|| format!("Flag {f:#x}"), str::to_owned),
                (None, None) => "Jump".into(),
            };
            let how = reach_text(&h.reach);
            row(
                &format!("{} {what}", i + 1),
                format!("{}{:02} {how}", code(h.world), h.area),
                Action::StoryHop(i as u16),
                can && has_room(area, h.world, h.area),
            )
        })
        .collect()
}

/// Puts story step `index` in the room: the story state the walk had on
/// arriving there (replayed from New Game) replaces the room's, the story's
/// entries are turned on, and the room warps to the step's place with its
/// programs. A step that waits on a signal says which. Also `KH2RW_STORY_STEP=<n>` [Test], which an
/// unattended run takes on its first field tick (`story_events::tick`).
pub(crate) fn story_jump(index: u16, area: &mut AreaRes) -> Option<String> {
    let (walk, progress) = area.source.story_walk(Some(usize::from(index)))?;
    let hop = walk.hops.last()?.clone();
    *area.source.progress_mut() = progress;
    story_events::choose_story();
    // [Tour aid] `KH2RW_STORY_ENTRANCE=<n>`: the step's place by that
    // entrance. A walk hop takes entrance 0, not the door a player comes
    // through (hb22's switches, spawn type 1, stand only by entrance 2).
    let entrance = visual::env::var("KH2RW_STORY_ENTRANCE")
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(hop.entrance);
    warp_with(area, (hop.world, hop.area, entrance), hop.request);
    let what = hop
        .event_name()
        .map_or_else(String::new, |e| format!(" (event {e})"));
    Some(match hop.reach {
        Reach::Raised(s, _) => format!(
            "Story step {}{what}: send {} from Mission signals",
            index + 1,
            names()
                .and_then(|n| n.signal_name(s as u32))
                .map_or_else(|| format!("signal {s:#x}"), str::to_owned)
        ),
        _ => format!("Story step {}{what}", index + 1),
    })
}

/// Runs a FIELD editor row.
pub(super) fn act(action: Action, game: &mut Game, area: Option<&mut AreaRes>) -> Option<String> {
    if let Action::StoryHop(index) = action {
        return story_jump(index, area?);
    }
    let n = names()?;
    match action {
        Action::LocalJump(world, i) => {
            let area = area?;
            let j = n.jumps.get(usize::from(world))?.get(usize::from(i))?;
            let p = j.program as i16;
            warp_with(area, (world, j.area, 0), [p; 3]);
            Some(format!("Jump {}", j.name))
        }
        Action::MissionJump(world, i) => {
            let area = area?;
            let m = n.missions.get(usize::from(world))?.get(usize::from(i))?;
            let (w, a, p) = mission_place(world, m)?;
            let p = if p == u16::MAX { -1 } else { p as i16 };
            warp_with(area, (w, a, 0), [p; 3]);
            Some(format!("Mission {}", m.name))
        }
        Action::Flag(id) => {
            let progress = area?.source.progress_mut();
            let on = !progress.test(id);
            if on {
                progress.set(id);
            } else {
                progress.clear(id);
            }
            let name = n.progress_name(id).unwrap_or("Flag");
            Some(format!("{name} {}", if on { "set" } else { "cleared" }))
        }
        Action::WorldEvent(id) => {
            let progress = area?.source.progress_mut();
            progress.set_world_event(id);
            let marked = progress.world.event_bits[usize::from(id) / 32] >> (id % 32) & 1 != 0;
            let name = n.world_flag_name(u32::from(id)).unwrap_or("World event");
            Some(if marked {
                format!("{name} marked")
            } else {
                format!("{name}: the game holds it back until an earlier event")
            })
        }
        Action::MenuFlag(id) => {
            let progress = area?.source.progress_mut();
            let on = !progress.world.menu_flag(id);
            if on {
                progress.set_menu_flag(id);
            } else {
                progress.clear_menu_flag(id);
            }
            let name = n
                .menu_flags
                .iter()
                .find(|f| f.id == id)
                .map_or("Menu flag", |f| f.name.as_str());
            Some(format!("{name} {}", if on { "set" } else { "cleared" }))
        }
        Action::Signal(id) => {
            game.world_signals.mission_signals.push((id as i32, 0));
            Some(format!("Sent {}", n.signal_name(id).unwrap_or("signal")))
        }
        _ => None,
    }
}
