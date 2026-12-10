//! The Gummi flight between worlds: the save write, the flight's result and
//! the per-tick Gummi update.

use super::*;

/// The result's save write (FUN_140210730 state 4): the treasures the
/// flight found (FUN_1402080f0: each one's bit), the unlocks
/// (FUN_140209b50) on the save as it was, then on decide the record write
/// (FUN_140209750) with the treasure share (FUN_1402083d0), into the loaded
/// save and the image the field starts from. [Not built] FUN_1402080f0's
/// gift of item 0x58 once every treasure is found, the found items
/// themselves (FUN_140209290) and the prizes; the route panel keeps the
/// records it loaded.
pub(super) fn gummi_save_write(
    wm: &mut WorldMap,
    data: &visual::gummi_menu::GummiData,
    route: u8,
    (level, ex, run): (u8, bool, ::gummi::Mission),
) {
    let r = route.saturating_sub(1);
    let mut block = run;
    block.route = r;
    block.level = level;
    let images = wm
        .gummi_save
        .iter_mut()
        .chain(wm.field.as_mut().map(|f| &mut f.image));
    let mut log = None;
    let found = std::mem::take(&mut wm.gummi_found);
    for image in images {
        for &bit in &found {
            let at = ::gummi::record::TREASURE_BITS + (bit as usize >> 5) * 4;
            if let Some(w) = image.bytes().get(at..at + 4) {
                let w = u32::from_le_bytes([w[0], w[1], w[2], w[3]]) | 1 << (bit & 31);
                image.set_slice(at, &w.to_le_bytes());
            }
        }
        let Some(mut records) = ::gummi::read_records(image.bytes()) else {
            continue;
        };
        let unlocked = ::gummi::rules::unlock(&mut records, r, level, ex, &block);
        // Normal and EX treasures of the level count together.
        let share = ::gummi::rules::treasure_share(data.treasures.iter().copied(), r, level, |b| {
            ::gummi::obtained(image.bytes(), b)
        });
        ::gummi::rules::write_clear(&mut records, r, level, ex, &block, share);
        let mut bytes = image.bytes().to_vec();
        ::gummi::write_records(&mut bytes, &records);
        image.set_slice(0, &bytes);
        image.seal();
        log.get_or_insert((
            unlocked,
            records[::gummi::record_index(r, level, ex)],
            share,
        ));
    }
    if let Some((unlocked, record, share)) = log {
        wm.log.push(
            serde_json::json!({"event":"gummi_save_write","tick":wm.tick,
            "route":route,"level":level,"ex":ex,"unlocked":format!("{unlocked:?}"),
            "record":format!("{record:?}"),"share":share,"found":found}),
        );
    }
}

/// Opens the result panel for a flight's numbers (score, medals,
/// destroyed, rank, rank up) on route `route`'s `level`.
pub(super) fn open_gummi_result(
    wm: &mut WorldMap,
    ui: &UiRes,
    route: u8,
    level: u8,
    ex: bool,
    numbers: [u32; 5],
) {
    let at = |k: usize| numbers[k];
    let missions = ui
        .ui
        .routes
        .get(&route)
        .map(|p| p.missions)
        .unwrap_or_default();
    let saved = missions[usize::from(ex)][(level.clamp(1, 3) - 1) as usize];
    let mut run = ::gummi::Mission {
        score: at(0),
        medals: at(1).min(255) as u8,
        rank: at(3).min(16) as u8,
        rank_up: at(4) != 0,
        ..::gummi::Mission::default()
    };
    run.counters[1] = at(2).min(0xffff) as u16;
    wm.log.push(
        serde_json::json!({"event":"gummi_result_open","tick":wm.tick,
                "route":route,"level":level,"ex":ex,"run":format!("{run:?}")}),
    );
    wm.gummi_result = Some((
        visual::gummi_result::ResultPanel::new(visual::gummi_result::ResultInput {
            route_name: ui.ui.message(gummi::route_name(route)),
            level,
            ex,
            kind: level - 1,
            run,
            saved,
            first: level == 1 && !saved.cleared,
            target: None,
        }),
        route,
    ));
}

/// The Gummi menu for one tick; true while it is up. World Map asks in the
/// leave window (0x4ab0) first. [Not built] Ship select and the editor end
/// the run as the route did before.
pub(super) fn gummi_tick(wm: &mut WorldMap, ui: &UiRes) -> bool {
    // [Tour aid] KH2RW_GUMMI_KEYS=<tick>:<pad bits>,...: pressed then.
    let extra = visual::env::var("KH2RW_GUMMI_KEYS").map_or(0, |v| {
        v.split(',')
            .filter_map(|p| {
                let (t, b) = p.split_once(':')?;
                let b = b.trim().trim_start_matches("0x");
                (t.trim().parse::<u64>().ok()? == wm.tick)
                    .then(|| u64::from_str_radix(b, 16).ok())?
            })
            .fold(0, |a, b| a | b)
    });
    let (pressed, repeat) = (wm.pad.pressed | extra, wm.pad.repeat | extra);
    // Back from a flight: its result panel first (battle phase 0xe on), or
    // after a destroyed ship the game-over list (mode 0x34).
    if let Some(
        [
            route,
            level,
            ex,
            score,
            medals,
            destroyed,
            rank,
            rank_up,
            failed,
        ],
    ) = wm.gummi_return.take()
    {
        let route = route.clamp(1, 9) as u8;
        let (level, ex) = (level.clamp(1, 3) as u8, ex != 0);
        // The pause menu's Retry (the flight again, FUN_1401e1630), Gummi
        // Menu and World Map: no result panel.
        if failed >= 2 {
            wm.log.push(
                serde_json::json!({"event":"gummi_pause_return","tick":wm.tick,
                "route":route,"choice":failed}),
            );
            match failed {
                2 => wm.flight = Some((route, level, ex)),
                3 => open_gummi_menu(wm, ui, route),
                _ => {}
            }
            return true;
        }
        if failed != 0 {
            open_gummi_list(
                wm,
                ui,
                visual::gummi_list::Kind::GameOver,
                (route, level, ex),
            );
            return true;
        }
        open_gummi_result(
            wm,
            ui,
            route,
            level,
            ex,
            [score, medals, destroyed, rank, rank_up],
        );
        return true;
    }
    // The after-clear menu (0x35) and the game-over one (0x34): 1 retry or
    // continue, the same flight again (FUN_1401e17d0 / FUN_1401e21f0 ->
    // FUN_1401e1630 on +3 == 1); 2 the Gummi menu, 3 the world map
    // (FUN_140151930).
    if let (Some((list, route, level, ex)), Some(menu)) =
        (wm.gummi_list.as_mut(), ui.ui.gummi_lists.as_ref())
    {
        let (route, level, ex) = (*route, *level, *ex);
        let sounds = list.tick(&menu.layout.sequences, pressed, repeat);
        wm.sounds.extend(sounds);
        if let Some(result) = list.result {
            wm.log.push(
                serde_json::json!({"event":"gummi_list_closed","tick":wm.tick,
                "route":route,"result":result}),
            );
            wm.gummi_list = None;
            if result == 1 {
                wm.log.push(
                    serde_json::json!({"event":"gummi_flight_start","tick":wm.tick,
                    "route":route,"level":level,"ex":ex,"again":true}),
                );
                wm.flight = Some((route, level, ex));
            } else if result == 2 {
                open_gummi_menu(wm, ui, route);
            }
        }
        return true;
    }
    if let (Some((panel, route)), Some(menu)) =
        (wm.gummi_result.as_mut(), ui.ui.gummi_sprites.as_ref())
    {
        let route = *route;
        let decide = pressed & world_map::landing::pad::DECIDE != 0;
        let was_done = panel.done;
        for e in panel.tick(&menu.layout.sequences, decide) {
            let visual::gummi_result::ResultEvent::Sound(id) = e;
            wm.sounds.push(id);
        }
        if panel.done && !was_done {
            wm.log
                .push(serde_json::json!({"event":"gummi_result_done","tick":wm.tick}));
        }
        // [Not built] The save write and the after-clear menu (0x35): decide
        // on the finished panel returns to the map.
        if was_done && decide {
            wm.log
                .push(serde_json::json!({"event":"gummi_result_closed","tick":wm.tick}));
            let first = panel.first();
            let input = panel.input();
            wm.gummi_result = None;
            if let Some((_, data)) = ui.ui.gummi.as_ref() {
                gummi_save_write(wm, data, route, input);
            }
            // A first clear goes straight back to the map (battle phase 0x12).
            if !first {
                let (level, ex, _) = input;
                open_gummi_list(
                    wm,
                    ui,
                    visual::gummi_list::Kind::AfterClear,
                    (route, level, ex),
                );
            }
        }
        return true;
    }
    let Some((top, route)) = wm.gummi.as_mut() else {
        return false;
    };
    let Some((menu, data)) = ui.ui.gummi.as_ref() else {
        return false;
    };
    let route = *route;
    let events = top.tick(&menu.layout, data, pressed, repeat);
    // Its ids are bank × 1000 + entry, all se997's.
    for e in &events {
        if let visual::gummi_menu::MenuEvent::Sound(id) = e {
            wm.sounds.push(*id);
        }
    }
    for e in &events {
        wm.log
            .push(serde_json::json!({"event":"gummi_menu","tick":wm.tick,
            "what":format!("{e:?}"),"cursor":top.cursor,"items":top.items()}));
    }
    if top.closed() {
        let choice = top.chosen;
        wm.log.push(
            serde_json::json!({"event":"gummi_menu_closed","tick":wm.tick,
            "route":route,"choice":format!("{choice:?}")}),
        );
        wm.gummi = None;
        if let (Some(visual::gummi_menu::Choice::Fly { level, ex }), Ok(v)) =
            (choice, std::env::var("KH2RW_GUMMI_RESULT"))
        {
            let n: Vec<u32> = v.split(':').filter_map(|p| p.trim().parse().ok()).collect();
            let at = |k: usize| n.get(k).copied().unwrap_or(0);
            open_gummi_result(
                wm,
                ui,
                route,
                level,
                ex,
                [at(0), at(1), at(2), at(3), at(4)],
            );
            return true;
        }
        // The flight (battle mode, FUN_14024ffb0 -> FUN_140151a50).
        if let Some(visual::gummi_menu::Choice::Fly { level, ex }) = choice {
            wm.log.push(
                serde_json::json!({"event":"gummi_flight_start","tick":wm.tick,
                "route":route,"level":level,"ex":ex}),
            );
            wm.flight = Some((route, level, ex));
            return true;
        }
        if choice
            == Some(visual::gummi_menu::Choice::Top(
                ::gummi::menu::TopChoice::WorldMap,
            ))
        {
            // FUN_14024e4e0's Yes -> FUN_140153160: the world map area again.
            wm.reenter = Some(route);
        } else {
            wm.jump = Some(world_state::Target::NONE);
        }
    }
    true
}

/// Opens the Gummi menu's top for `route` (FUN_140151930's Gummi Menu).
fn open_gummi_menu(wm: &mut WorldMap, ui: &UiRes, route: u8) {
    let Some((m, data)) = ui.ui.gummi.as_ref() else {
        return;
    };
    let missions = ui
        .ui
        .routes
        .get(&route)
        .map(|p| p.missions)
        .unwrap_or_default();
    let top = visual::gummi_menu::GummiMenu::new(
        &m.layout,
        data,
        route.saturating_sub(1),
        ui.ui.message(gummi::route_name(route)),
        missions,
        false,
    );
    wm.gummi = Some((top, route));
}

/// Opens a three-row list (`gm_ps.2ld`) for the flight `(route, level, ex)`.
fn open_gummi_list(
    wm: &mut WorldMap,
    ui: &UiRes,
    kind: visual::gummi_list::Kind,
    (route, level, ex): (u8, u8, bool),
) {
    let (Some(menu), Some((_, data))) = (ui.ui.gummi_lists.as_ref(), ui.ui.gummi.as_ref()) else {
        return;
    };
    let texts = kind.texts().map(|id| {
        data.texts
            .get(&id)
            .cloned()
            .unwrap_or_else(|| ui.ui.message(id))
    });
    let list = visual::gummi_list::ListMenu::new(&menu.layout.sequences, texts);
    wm.log
        .push(serde_json::json!({"event":"gummi_list_open","tick":wm.tick,
        "route":route,"kind":format!("{kind:?}")}));
    wm.gummi_list = Some((list, route, level, ex));
}
