//! LOCALSET, PROGRESS, SIGNAL and MISSION: the original debug menu's
//! editors, filled from the install's `dbg/` name files
//! (`crate::dev_names`). An install without the files shows empty lists.
use super::super::room_area::AreaRes;
use super::super::room_state::Game;
use super::*;
use data::debug_names::{DebugNames, Jump, Mission};

fn names() -> Option<&'static DebugNames> {
    crate::dev_names::names()
}

fn code(world: u8) -> &'static str {
    ::area::progress::WORLDS
        .get(usize::from(world))
        .copied()
        .unwrap_or("??")
}

fn row(label: &str, value: String, action: Action, enabled: bool) -> Row {
    Row {
        label: text(label),
        value: text(&value),
        action,
        enabled,
    }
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

/// Runs a FIELD editor row.
pub(super) fn act(
    action: Action,
    menu: &mut DebugMenu,
    game: &mut Game,
    area: Option<&mut AreaRes>,
) -> Option<String> {
    let n = names()?;
    match action {
        Action::LocalJump(world, i) => {
            let area = area?;
            let j = n.jumps.get(usize::from(world))?.get(usize::from(i))?;
            let p = j.program as i16;
            warp_with(area, (world, j.area, 0), [p; 3]);
            menu.open = false;
            Some(format!("Jump {}", j.name))
        }
        Action::MissionJump(world, i) => {
            let area = area?;
            let m = n.missions.get(usize::from(world))?.get(usize::from(i))?;
            let (w, a, p) = mission_place(world, m)?;
            let p = if p == u16::MAX { -1 } else { p as i16 };
            warp_with(area, (w, a, 0), [p; 3]);
            menu.open = false;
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
        Action::Signal(id) => {
            game.world_signals.mission_signals.push((id as i32, 0));
            Some(format!("Sent {}", n.signal_name(id).unwrap_or("signal")))
        }
        _ => None,
    }
}
