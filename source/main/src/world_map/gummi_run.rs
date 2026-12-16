//! The Gummi flight between worlds: the save write, the flight's result and
//! the per-tick Gummi update.

use super::*;

/// The result's start (FUN_140210730 state 4, once its first wait is over,
/// before the panel opens): the treasures the flight found (FUN_1402080f0:
/// their bits, their items and the 0x58 gift), then the unlocks
/// (FUN_140209b50) on the save as it was, into the loaded save and the image
/// the field starts from. Its flags pick the result's notices (states 6 and
/// 7). The route panel keeps the records it loaded.
pub(super) fn gummi_result_start(
    wm: &mut WorldMap,
    data: &visual::gummi_menu::GummiData,
    route: u8,
    (level, ex, run): (u8, bool, ::gummi::Mission),
) -> (::gummi::advice::ResultFlags, Vec<u32>) {
    let r = route.saturating_sub(1);
    let mut block = run;
    block.route = r;
    block.level = level;
    let images = wm
        .gummi_save
        .iter_mut()
        .chain(wm.field.as_mut().map(|f| &mut f.image));
    let rows: Vec<(u32, u32)> = data.treasure_rows.iter().map(|t| (t.bit, t.item)).collect();
    let mut log = None;
    for image in images {
        let mut bytes = image.bytes().to_vec();
        let mut given = ::gummi::record::write_found(&mut bytes, &rows, &wm.gummi_found);
        let blueprints = data.plans.as_ref().map_or_else(Vec::new, |plans| {
            ::gummi::blueprint::give_blueprints(&mut bytes, &data.blocks, plans)
        });
        given.extend(&blueprints);
        if let Some(mut records) = ::gummi::read_records(&bytes) {
            let unlocked = ::gummi::rules::unlock(&mut records, r, level, ex, &block);
            ::gummi::write_records(&mut bytes, &records);
            log.get_or_insert((given, unlocked, blueprints));
        }
        image.set_slice(0, &bytes);
        image.seal();
    }
    let (given, unlocked, blueprints) = log.unwrap_or_default();
    let flags = ::gummi::advice::ResultFlags {
        first: unlocked.first,
        third: unlocked.third,
        ex: unlocked.ex[usize::from(level.clamp(1, 3)) - 1],
        all_treasures: given.contains(&::gummi::record::ALL_TREASURES_ITEM),
    };
    let flags = (flags, blueprints);
    wm.log.push(
        serde_json::json!({"event":"gummi_result_start","tick":wm.tick,
        "found":wm.gummi_found,"given":given,"unlocked":format!("{unlocked:?}"),
        "flags":format!("{:?}", flags.0),"blueprints":flags.1}),
    );
    flags
}

/// The result's decide (FUN_140209750): the record write with the treasure
/// share (FUN_1402083d0), into the loaded save and the image the field
/// starts from.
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
        let Some(mut records) = ::gummi::read_records(image.bytes()) else {
            continue;
        };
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
            ::gummi::record::settings(image.bytes()),
            records[::gummi::record_index(r, level, ex)],
            share,
        ));
    }
    if let Some((settings, record, share)) = log {
        wm.log.push(
            serde_json::json!({"event":"gummi_save_write","tick":wm.tick,
            "route":route,"level":level,"ex":ex,
            "record":format!("{record:?}"),"share":share,"found":found,"settings":settings}),
        );
    }
}

/// FUN_140239580's last part: once the columns are up (frame 300, or 60
/// with no rank), each prize the flight found goes out in the order
/// DAT_140623d10 / DAT_1405b62f0 give (FUN_1402082e0's 0..=6): the first
/// clear's prize shows the window's first-clear look (FUN_140233870), a
/// rank prize the prize look with its item (FUN_1402337d0), each with sound
/// 0xf372f and a 60-frame hold that Decide cuts short. With none left and
/// the window gone (FUN_1402338e0) the hand-out is over (+0x1c5). Decide
/// (+0x1c4) counts on the frame it is pressed: FUN_1402378a0 sets it from
/// the pad and clears it at the end of every frame.
#[derive(Default)]
pub(super) struct Handout {
    /// +0x17c: the next place in the order; +0x178: the hold.
    next: usize,
    hold: f32,
    pub done: bool,
    pub window: visual::gummi_item_window::ItemWindow,
    /// State 8: the box is up, and the Treasure List it opens with
    /// Triangle (FUN_140211b40 / FUN_140211b20), and whether it is open
    /// (+0x169).
    boxed: bool,
    pub list: Option<visual::gummi_treasure::TreasureList>,
    list_open: bool,
    /// The result's start has run (`gummi_result_start`); states 6 and 7:
    /// the notices still to show, the window, its picture (to upload, then
    /// its slot on the 2D layer) and the frames since the result began.
    started: bool,
    notices: std::collections::VecDeque<(::gummi::advice::Advice, Option<u32>)>,
    pub notice: visual::gummi_advice_notice::AdviceNotice,
    pub notice_picture: Option<visual::gummi_advice_notice::Picture>,
    pub notice_slot: Option<usize>,
    elapsed: u32,
}

/// States 6 and 7 (FUN_140238820, FUN_1402378a0 case 7): while the panel
/// waits after its banner, each notice opens on `advice.lad` with its
/// picture and message, takes Decide once the result has run
/// [`::gummi::advice::RESULT_NOTICE_WAIT`] frames, and when its window is
/// gone the next one opens; with none left the columns go on.
fn notices_tick(
    wm: &mut WorldMap,
    data: &visual::gummi_menu::GummiData,
    waiting: bool,
    decide: bool,
) -> bool {
    let h = &mut wm.gummi_handout;
    h.elapsed += 1;
    let seqs = &data.advice_layout;
    wm.sounds.extend(h.notice.tick(seqs));
    if !waiting || h.notice.is_open() {
        if waiting && decide && h.elapsed >= ::gummi::advice::RESULT_NOTICE_WAIT {
            h.notice.close();
        }
        return h.notices.is_empty() && !h.notice.is_open();
    }
    let Some((r, item)) = h.notices.pop_front() else {
        return true;
    };
    let mut text = data.texts.get(&r.message).cloned().unwrap_or_default();
    // Kind 9: the blueprint's name (FUN_1402093c0, item.bin) in the message.
    if let Some(item) = item {
        let name = data
            .items
            .iter()
            .find(|i| i.id == item)
            .and_then(|i| data.texts.get(&i.name))
            .cloned()
            .unwrap_or_default();
        text = ::gummi::advice::with_name(&text, &name);
    }
    h.notice_picture = data.advice_pictures.get(&r.id).and_then(|p| p.decode());
    wm.log.push(
        serde_json::json!({"event":"gummi_result_notice","tick":wm.tick,
        "kind":r.kind,"id":r.id,"message":r.message,"item":item,"text":!text.is_empty(),
        "picture":h.notice_picture.is_some()}),
    );
    h.notice.show(text);
    false
}

/// The Treasure List's box label (message 0x184b, FUN_140238500).
const TREASURE_LABEL: u32 = 0x184b;

/// The result's Treasure List: the first clear's prize and the level's
/// treasures by place, and the rank prizes (as the flight's opening lists
/// them, `gummi_flight::hud`), each obtained by the save's bit or found in
/// the flight.
fn result_list(
    data: &visual::gummi_menu::GummiData,
    save: Option<&[u8]>,
    found: &[u32],
    route: u8,
    (level, ex, first): (u8, bool, bool),
) -> visual::gummi_treasure::TreasureList {
    use visual::gummi_treasure::Entry;
    let r = route.saturating_sub(1);
    let prize_level = ::gummi::rules::table_level(level, ex);
    let rows = &data.treasure_rows;
    let prize = |n: usize| {
        rows.iter().find(|t| {
            t.route == r && t.level == prize_level && t.stage == 0 && usize::from(t.slot) == 6 - n
        })
    };
    let treasure = |k: u8| {
        rows.iter()
            .find(|t| t.route == r && t.level == level && t.stage == k)
    };
    let text = |id: u32| data.texts.get(&id).cloned().unwrap_or_default();
    let entry = |t: &data::gummi_table::Treasure| {
        let item = data.items.iter().find(|i| i.id == t.item);
        Entry {
            name: item.map_or_else(Vec::new, |i| text(i.name)),
            icon: text(data::gummi_table::item_icon_message(item.map(|i| i.kind))),
            obtained: save.is_some_and(|s| ::gummi::obtained(s, t.bit)),
            found: found.contains(&t.bit),
        }
    };
    let left = prize(0)
        .into_iter()
        .chain((1..=254).filter_map(treasure))
        .map(entry)
        .collect();
    let right = std::array::from_fn(|n| prize(n + 1).map(entry));
    visual::gummi_treasure::TreasureList::new(first, ex, left, right)
}

/// The hold after each prize (0x42700000).
const HANDOUT_HOLD: f32 = 60.;
/// FUN_140212650(0xf372f).
const HANDOUT_SOUND: u32 = 0xf372f;

/// The frame the hand-out may start: DAT_140623bf8 (300) once the rank's
/// sprite is up, else DAT_140623bd4 (60), the columns' last.
fn handout_start(rank: u8) -> u32 {
    if rank != 0 { 300 } else { 60 }
}

/// One frame of the hand-out for the result of route `route`.
fn handout_tick(
    wm: &mut WorldMap,
    data: &visual::gummi_menu::GummiData,
    seqs: &[data::sprite_sequence::Sequence],
    route: u8,
    (level, ex, run): (u8, bool, ::gummi::Mission),
    timer: u32,
    decide: bool,
) {
    let h = &mut wm.gummi_handout;
    if !h.done && timer >= handout_start(run.rank) {
        h.hold -= 1.;
        if decide || h.hold <= 0. {
            h.hold = 0.;
            let level_byte = ::gummi::rules::table_level(level, ex);
            let prize = |n: usize| {
                data.treasure_rows.iter().find(|t| {
                    t.route == route.saturating_sub(1)
                        && t.level == level_byte
                        && t.stage == 0
                        && usize::from(t.slot) == 6 - n
                })
            };
            let mut shown = None;
            while let Some(&n) = ::gummi::treasure::RESULT_PRIZE_ORDER.get(h.next) {
                h.next += 1;
                if let Some(row) = prize(n).filter(|r| wm.gummi_found.contains(&r.bit)) {
                    shown = Some((n, *row));
                    break;
                }
            }
            match shown {
                Some((n, row)) => {
                    let item = data.items.iter().find(|i| i.id == row.item);
                    let text = |id: u32| data.texts.get(&id).cloned().unwrap_or_default();
                    let notice = if n == 0 {
                        ::gummi::treasure::Notice::FirstClear
                    } else {
                        ::gummi::treasure::Notice::Prize
                    };
                    h.window.open(
                        notice,
                        text(data::gummi_table::item_icon_message(item.map(|i| i.kind))),
                        item.map_or_else(Vec::new, |i| text(i.name)),
                    );
                    h.hold = HANDOUT_HOLD;
                    wm.sounds.push(HANDOUT_SOUND);
                    wm.log.push(serde_json::json!({"event":"gummi_prize_notice",
                        "tick":wm.tick,"prize":n,"bit":row.bit,"item":row.item,
                        "named":item.is_some()}));
                }
                None if !h.window.is_open() => {
                    h.done = true;
                    wm.log
                        .push(serde_json::json!({"event":"gummi_handout_done","tick":wm.tick}));
                }
                None => {}
            }
        }
    }
    h.window.tick(seqs, 1.);
}

/// What the route of the Gummi menu, the flight or its result is called:
/// a made world's route by its own name (`WorldMap::made_route`), else the
/// flight's.
fn route_name(wm: &WorldMap, ui: &UiRes, route: u8) -> Vec<u8> {
    wm.made_route
        .and_then(data::worlds::route_number)
        .and_then(|n| ui.ui.routes.get(&n))
        .map_or_else(
            || ui.ui.message(gummi::route_name(route)),
            |p| p.name.clone(),
        )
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
            route_name: route_name(wm, ui, route),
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

/// The Gummi menus' pad: they all set pad mode 4 (FUN_14039b580(4); table
/// 0x1405c38c0), which adds L1 as 0x1000 and R1 as 0x2000 (ship select's
/// page turns) and Triangle as 0x10000 (mission select's EX toggle) to the
/// base bits the World Map's pad shares.
fn menu_pad(bits: u64) -> u64 {
    use world_map::landing::pad;
    [
        (pad::L1, ::gummi::menu::ship::pad::PAGE_LEFT),
        (pad::R1, ::gummi::menu::ship::pad::PAGE_RIGHT),
        (pad::TRIANGLE, ::gummi::menu::mission_pad::EX),
    ]
    .into_iter()
    .filter(|&(from, _)| bits & from != 0)
    .fold(bits & 0xff, |a, (_, to)| a | to)
}

/// The Gummi menu for one tick; true while it is up. World Map asks in the
/// leave window (0x4ab0) first. [Not built] Ship select and the editor end
/// the run as the route did before.
pub(super) fn gummi_tick(wm: &mut WorldMap, ui: &UiRes) -> bool {
    // [Tour aid] KH2RW_GUMMI_KEYS=<tick>:<pad bits>,...: the menus' own
    // bits pressed then; KH2RW_GUMMI_PAD the same with the World Map pad's
    // bits, which go through `menu_pad` as a real press does.
    let aid = |name: &'static str| {
        visual::env::var(name).map_or(0, |v| {
            v.split(',')
                .filter_map(|p| {
                    let (t, b) = p.split_once(':')?;
                    let b = b.trim().trim_start_matches("0x");
                    (t.trim().parse::<u64>().ok()? == wm.tick)
                        .then(|| u64::from_str_radix(b, 16).ok())?
                })
                .fold(0, |a, b| a | b)
        })
    };
    let extra = aid("KH2RW_GUMMI_KEYS");
    let raw = aid("KH2RW_GUMMI_PAD");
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
                "route":route,"choice":failed,"plans":wm.ship_plans,"custom":wm.ship_custom}),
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
    // The result's start: the save's found treasures and unlocks, and the
    // notices they ask for.
    if let (Some((panel, route)), Some((_, data))) =
        (wm.gummi_result.as_ref(), ui.ui.gummi.as_ref())
        && !wm.gummi_handout.started
    {
        let (route, input) = (*route, panel.input());
        wm.gummi_handout.started = true;
        let (flags, blueprints) = gummi_result_start(wm, data, route, input);
        let notices = ::gummi::advice::result_notices(&data.advice, flags, input.0, &blueprints);
        if let Some((panel, _)) = wm.gummi_result.as_mut() {
            panel.hold = !notices.is_empty();
        }
        wm.gummi_handout.notices = notices.into();
    }
    if let (Some((panel, _)), Some((_, data))) = (wm.gummi_result.as_ref(), ui.ui.gummi.as_ref())
        && (panel.hold || wm.gummi_handout.notice.is_open())
    {
        let waiting = panel.waiting();
        let decide = pressed & world_map::landing::pad::DECIDE != 0;
        let over = notices_tick(wm, data, waiting, decide);
        if over && let Some((panel, _)) = wm.gummi_result.as_mut() {
            panel.hold = false;
        }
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
        let (input, timer, first) = (panel.input(), panel.timer(), panel.first());
        // The hand-out is state 5's, after the notices (states 6 and 7).
        let held = panel.hold;
        let seqs = &menu.layout.sequences;
        if let Some((_, data)) = ui.ui.gummi.as_ref() {
            if !held {
                handout_tick(wm, data, seqs, route, input, timer, decide);
            }
            if wm.gummi_handout.list.is_none() {
                let save = wm.gummi_save.as_ref().map(|s| s.bytes());
                let (level, ex, _) = input;
                let list = result_list(data, save, &wm.gummi_found, route, (level, ex, first));
                wm.gummi_handout.list = Some(list);
            }
        } else {
            wm.gummi_handout.done = true;
        }
        let Some((panel, _)) = wm.gummi_result.as_mut() else {
            return true;
        };
        // State 8: the box, then Triangle opens or closes the list.
        let h = &mut wm.gummi_handout;
        if h.done && !h.boxed {
            h.boxed = true;
            let label = ui
                .ui
                .gummi
                .as_ref()
                .and_then(|(_, d)| d.texts.get(&TREASURE_LABEL).cloned())
                .unwrap_or_default();
            let prize_found = ui.ui.gummi.as_ref().is_some_and(|(_, d)| {
                d.treasure_rows
                    .iter()
                    .any(|t| t.stage == 0 && wm.gummi_found.contains(&t.bit))
            });
            for e in panel.show_treasure_box(seqs, label, prize_found) {
                let visual::gummi_result::ResultEvent::Sound(id) = e;
                wm.sounds.push(id);
            }
            wm.log.push(
                serde_json::json!({"event":"gummi_result_box","tick":wm.tick,
                "prize_found":prize_found}),
            );
        }
        let h = &mut wm.gummi_handout;
        if h.boxed
            && pressed & world_map::landing::pad::TRIANGLE != 0
            && let Some(list) = h.list.as_mut()
        {
            if h.list_open {
                wm.sounds.extend(list.close());
            } else {
                list.open();
            }
            h.list_open = !h.list_open;
            wm.log.push(
                serde_json::json!({"event":"gummi_result_list","tick":wm.tick,
                "open":h.list_open}),
            );
        }
        let h = &mut wm.gummi_handout;
        if let Some(list) = h.list.as_mut() {
            use world_map::landing::pad;
            let scroll = if h.list_open {
                (if pressed & pad::UP != 0 {
                    visual::gummi_treasure::pad::UP
                } else {
                    0
                }) | (if pressed & pad::DOWN != 0 {
                    visual::gummi_treasure::pad::DOWN
                } else {
                    0
                })
            } else {
                0
            };
            wm.sounds.extend(list.tick(seqs, scroll));
        }
        if panel.done && !was_done {
            wm.log
                .push(serde_json::json!({"event":"gummi_result_done","tick":wm.tick}));
        }
        // Decide on the finished panel: the record write (FUN_140209750),
        // then the after-clear menu (0x35), or the map after a first clear.
        if was_done && decide && wm.gummi_handout.done {
            // The notice picture's slot is kept for the next result's.
            wm.gummi_handout = Handout {
                notice_slot: wm.gummi_handout.notice_slot,
                ..Handout::default()
            };
            wm.log
                .push(serde_json::json!({"event":"gummi_result_closed","tick":wm.tick}));
            let first = panel.first();
            let input = panel.input();
            wm.gummi_result = None;
            if let Some((_, data)) = ui.ui.gummi.as_ref() {
                gummi_save_write(wm, data, route, input);
            }
            // A made world's route flown to its end for the first time: the
            // world's flag is set, and the map opens again beside the route
            // with the world's symbol on it (`made::place`).
            if let Some(world) = wm.made_route
                && made::route_flown(world)
            {
                wm.log.push(serde_json::json!({"event":"made_route_flown",
                    "tick":wm.tick,"world":world,"route":route}));
                wm.reenter = Some(route);
            }
            // A first clear goes straight back to the map (battle phase 0x12).
            else if !first {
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
    let events = top.tick(
        &menu.layout,
        data,
        menu_pad(wm.pad.pressed | raw) | extra,
        menu_pad(wm.pad.repeat | raw) | extra,
    );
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
    // Ship select moves the blueprints' "new" states in the save itself
    // (FUN_14027a740, FUN_140279720, FUN_140279800); both images take them.
    if let Some(states) = top.take_plan_states() {
        let at = ::gummi::menu::ship::PLAN_STATES;
        wm.log.push(
            serde_json::json!({"event":"gummi_plan_states","tick":wm.tick,
            "states":states.bytes.iter().enumerate().filter(|(_, b)| **b != 0)
                .map(|(k, b)| [k, usize::from(*b)]).collect::<Vec<_>>()}),
        );
        for image in wm
            .gummi_save
            .iter_mut()
            .chain(wm.field.as_mut().map(|f| &mut f.image))
        {
            image.set_slice(at, &states.bytes);
            image.seal();
        }
    }
    if top.closed() {
        let choice = top.chosen;
        wm.log.push(
            serde_json::json!({"event":"gummi_menu_closed","tick":wm.tick,
            "route":route,"choice":format!("{choice:?}")}),
        );
        wm.gummi = None;
        if let (Some(visual::gummi_menu::Choice::Fly { level, ex, .. }), Ok(v)) =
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
        if let Some(visual::gummi_menu::Choice::Fly { level, ex, ship }) = choice {
            // A saved ship's plan lives in the save (+0x55a0 + 0x160,
            // FUN_14024f620); the flight reads it from the handed save.
            wm.ship_plans = match ship {
                Some(::gummi::menu::ship::Ship::Plans(p)) => Some(p),
                _ => None,
            };
            wm.ship_custom = match ship {
                Some(::gummi::menu::ship::Ship::Custom(k)) => Some(k),
                _ => None,
            };
            wm.log.push(
                serde_json::json!({"event":"gummi_flight_start","tick":wm.tick,
                "route":route,"level":level,"ex":ex,"ship":format!("{ship:?}")}),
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
    let mut top = visual::gummi_menu::GummiMenu::new(
        &m.layout,
        data,
        route.saturating_sub(1),
        route_name(wm, ui, route),
        missions,
        false,
    );
    let (pages, states) = ship_pages(wm, data);
    top.set_ships(pages, states);
    wm.gummi = Some((top, route));
}

/// Ship select's pages and the blueprints' "new" states from the save the
/// map holds (the Gummi save, else the field's), FUN_14024f5d0.
pub(super) fn ship_pages(
    wm: &WorldMap,
    data: &visual::gummi_menu::GummiData,
) -> (
    [Vec<::gummi::menu::ship::Cell>; 3],
    ::gummi::menu::ship::PlanStates,
) {
    let save = wm
        .gummi_save
        .as_ref()
        .map(|s| s.bytes())
        .or(wm.field.as_ref().map(|f| f.image.bytes()));
    match (save, data.plans.as_ref()) {
        (Some(save), Some(plans)) => (
            ::gummi::menu::ship::pages(save, plans, &data.blocks, &data.deco),
            ::gummi::menu::ship::PlanStates::read(save, plans),
        ),
        _ => Default::default(),
    }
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
