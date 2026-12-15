//! Landing in a world: the landing tick and image, and handing over to the
//! flight or the field.

use super::*;

/// The landing reaction, the info panel and the landing menu for one tick
/// (FUN_140394810 / FUN_140394fc0 / FUN_1403931f0). True while the menu
/// holds the cursor.
pub(super) fn landing_tick(wm: &mut WorldMap, ui: &UiRes) -> bool {
    if gummi_tick(wm, ui) {
        return true;
    }
    let layout = &ui.ui.layout.layout;
    let seq = &layout.sequences[world_map_menu::SEQUENCE];
    if let Some((state, menu, symbol)) = wm.landing.as_mut() {
        let symbol = *symbol;
        let pressed = wm.pad.pressed;
        let repeat = wm.pad.repeat;
        let mut mode_changed = false;
        if menu.ready(state) {
            let (sounds, changes) = state.input(pressed, repeat);
            wm.sounds.extend(sounds.iter().map(|&s| s as u32));
            mode_changed = changes
                .iter()
                .any(|c| matches!(c, landing::Change::Scene { .. }));
            if changes.contains(&landing::Change::Journal) {
                wm.journal_request = true;
            }
            menu.apply(layout, state, &changes);
            if !sounds.is_empty() || !changes.is_empty() {
                wm.log
                    .push(serde_json::json!({"event":"landing_input","tick":wm.tick,
                    "sounds":sounds.iter().map(|s| *s as u8).collect::<Vec<_>>(),
                    "changes":format!("{changes:?}"),"mode":state.mode,"cursor":state.cursor}));
            }
        }
        menu.update(layout, state);
        if mode_changed {
            let mode = state.mode;
            wm.pose = close_up(&wm.actors[symbol], mode, wm.pose);
        }
        // FUN_1403931f0 keeps the panel on the landing's world.
        if menu.done() {
            let outcome = state.outcome;
            wm.log
                .push(serde_json::json!({"event":"landing_closed","tick":wm.tick,
                "outcome":format!("{outcome:?}")}));
            wm.landing = None;
            // FUN_140391f50: camera slot 2 goes; the cameras below blend
            // back.
            wm.camera.suspend();
            if let Some(c) = wm.lock_camera.as_mut() {
                c.suspend();
            }
            match outcome {
                // A default landing by program id (wlds area ≥ 0x33) is
                // placed by FUN_14039fbc0. FUN_1403946d0 → FUN_140152990
                // (target, 1): mode 1 fades to black over n = 15
                // (FUN_140156520 → FUN_140156ce0) and the jump waits for it
                // (FUN_1401563f0), the input locked (DAT_142a10500 bit 2).
                Some(Outcome::Land(target)) => {
                    wm.fade.fade_out(15, false);
                    wm.leaving = Some(match target.spawn {
                        Some(p) if target.area == 0xff => {
                            world_state::resolve_program(&wm.program_areas, target.world, p)
                                .unwrap_or(target)
                        }
                        _ => target,
                    })
                }
                // FUN_1403946f0 → FUN_140394690: the Gummi menu mode starts
                // on its top screen (FUN_140243bc0: level 1, not EX). With
                // its files missing the run ends as a jump does.
                Some(Outcome::Route(route)) => {
                    let panel = ui.ui.routes.get(&route);
                    let missions = panel.map(|p| p.missions);
                    let own_name = panel.map(|p| p.name.clone());
                    // A made world's route flies one of the game's flights
                    // (`made::place_routes`): from here on the route is
                    // that flight's, and the world is kept beside it.
                    let (route, made_route) = made::flight(route);
                    wm.made_route = made_route;
                    if let Some((menu, data)) = ui.ui.gummi.as_ref() {
                        let name =
                            own_name.unwrap_or_else(|| ui.ui.message(gummi::route_name(route)));
                        let mut top = visual::gummi_menu::GummiMenu::new(
                            &menu.layout,
                            data,
                            route.saturating_sub(1),
                            name,
                            missions.unwrap_or_default(),
                            false,
                        );
                        let (pages, states) = super::gummi_run::ship_pages(wm, data);
                        top.set_ships(pages, states);
                        wm.log.push(serde_json::json!({"event":"gummi_menu_open",
                            "tick":wm.tick,"route":route,"made_world":made_route,
                            "items":top.items()}));
                        wm.gummi = Some((top, route));
                    } else {
                        wm.log
                            .push(serde_json::json!({"event":"gummi_mission","route":route}));
                        wm.jump = Some(world_state::Target::NONE);
                    }
                }
                _ => {}
            }
        }
    } else {
        let found = find_reaction(wm);
        wm.reaction = found.map(|(i, _)| i);
        wm.reaction_cmd = found.map(|(_, c)| c);
        // The reaction command (field logical 0x400, Triangle) on a route
        // object opens the route menu (FUN_140394fc0 → FUN_140398bd0).
        if let Some(r) = wm.reaction
            && wm.pad.pressed & 0x400 != 0
            && let Some(route) = actor_route(&wm.actors[r])
            && let Some(p) = ui.ui.routes.get(&route)
        {
            let state = Landing::route_menu(route);
            let menu = Menu::new(layout, &state, p.texts.clone(), &[], None);
            let (c, s) = (wm.actors[wm.cursor].position, wm.actors[r].position);
            wm.actors[wm.cursor].yaw = (s[0] - c[0]).atan2(s[2] - c[2]);
            wm.velocity = [0.; 2];
            wm.pose = close_up(&wm.actors[r], landing::ROWS, wm.pose);
            wm.log.push(
                serde_json::json!({"event":"route_menu_opened","tick":wm.tick,"route":route}),
            );
            // FUN_140398bd0 ends with sound 3; FUN_140394fc0 then closes the
            // total play time (FUN_14038e7e0).
            wm.sounds.push(landing::Sound::Open as u32);
            wm.landing = Some((state, menu, r));
            if let Some(t) = wm.total.as_mut() {
                t.close(seq);
            }
        }
        // The reaction command (field logical 0x400, Triangle) lands.
        if wm.landing.is_none()
            && let Some(r) = wm.reaction
            && wm.pad.pressed & 0x400 != 0
            && let Some(world) = actor_world(&wm.actors[r])
            && let Some(p) = ui.ui.worlds.get(&world)
        {
            // FUN_140394fc0: Twilight Town and The World That Never Was play
            // a world event instead while their world-event bits say so
            // (FUN_14038de90), and the panels close (FUN_1403966c0 /
            // FUN_140399cd0) [I: at once; their close animation would run
            // under the event].
            let gated = match wm.actors[r].kind {
                Kind::Symbol(e) => objects::land_event(e.object, |b| {
                    wm.after_world.as_ref().is_some_and(|w| w.event_seen(b))
                }),
                _ => None,
            };
            if let Some(event) = gated {
                wm.event_queue.push_back(event);
                wm.events_ended = false;
                wm.info = None;
                wm.route_info = None;
                wm.velocity = [0.; 2];
                wm.log.push(
                    serde_json::json!({"event":"land_event","tick":wm.tick,"world":world,"id":event}),
                );
                return false;
            }
            let state = Landing::new(world, p.grid.clone(), p.default_target, p.episodes.clone());
            let menu = Menu::new(
                layout,
                &state,
                p.texts.clone(),
                &p.pictures,
                ui.ui.ws_i.clone(),
            );
            // The cursor turns to the symbol (FUN_1403b6420).
            let (c, s) = (wm.actors[wm.cursor].position, wm.actors[r].position);
            wm.actors[wm.cursor].yaw = (s[0] - c[0]).atan2(s[2] - c[2]);
            wm.velocity = [0.; 2];
            wm.pose = close_up(&wm.actors[r], state.mode, wm.pose);
            wm.log.push(
                serde_json::json!({"event":"landing_opened","tick":wm.tick,"world":world,
                "mode":state.mode,"cells":state.cells.len(),"episodes":state.episodes.len()}),
            );
            // FUN_140392e70 ends with sound 3; FUN_140394fc0 then closes the
            // total play time (FUN_14038e7e0).
            wm.sounds.push(landing::Sound::Open as u32);
            wm.landing = Some((state, menu, r));
            if let Some(t) = wm.total.as_mut() {
                t.close(seq);
            }
        }
    }
    // FUN_140394810: the panels follow the object of the land or route
    // reaction, else the locked target (holder state 2): the route info
    // (FUN_140399db0 / FUN_140399cd0) for a route object, the world's for
    // a symbol.
    let focus = wm.reaction.or(wm.lock.map(|c| c.object));
    let route = match &wm.landing {
        Some((state, _, _)) => state.route,
        None => focus.and_then(|r| actor_route(&wm.actors[r])),
    };
    match (route, wm.route_info.as_mut()) {
        (Some(r), Some(info)) if info.route == r && !info.closing() => {}
        (Some(r), _) => {
            if let Some(p) = ui.ui.routes.get(&r) {
                wm.route_info = Some(RouteInfo::new(seq, r, p.name.clone(), p.missions));
            }
        }
        (None, Some(info)) => info.close(seq),
        (None, None) => {}
    }
    if let Some(info) = wm.route_info.as_mut() {
        info.update(seq);
        if info.done() {
            wm.route_info = None;
        }
    }
    // FUN_140396a00 / FUN_1403966c0: the info panel follows that (or the
    // landing) symbol's world.
    let shown = match &wm.landing {
        Some((state, _, _)) if state.route.is_none() => Some(state.world),
        Some(_) => None,
        None => focus.and_then(|r| actor_world(&wm.actors[r])),
    };
    match (shown, wm.info.as_mut()) {
        (Some(w), Some(info)) if info.world == w && !info.closing() => {}
        (Some(w), _) => {
            if let Some(p) = ui.ui.worlds.get(&w) {
                // The world's play time (FUN_140157430: save +0x244c + 4 ×
                // world in ticks, as hours, minutes and seconds).
                let t = wm.world_times.get(w as usize).copied().unwrap_or(0) / 60;
                wm.info = Some(Info::new(
                    seq,
                    w,
                    p.name.clone(),
                    p.visits,
                    p.battle_level,
                    [t / 3600, t % 3600 / 60, t % 60],
                ));
            }
        }
        (None, Some(info)) => info.close(seq),
        (None, None) => {}
    }
    if let Some(info) = wm.info.as_mut() {
        info.update(seq);
        if info.done() {
            wm.info = None;
        }
    }
    wm.landing.is_some()
}

/// What the landing needs to open the field: the arena config whose
/// sources the field uses, the selected install and the story ranges.
pub(super) struct FieldHandoff {
    pub(super) arena: PathBuf,
    pub(super) root: PathBuf,
    pub(super) manifest: PathBuf,
    pub(super) story: Vec<[u32; 2]>,
    /// The save the map started from, with the story its arrival left.
    pub(super) image: save::data::SaveData,
    pub(super) dump: Option<PathBuf>,
}

/// The save the field starts on (#143): what the map's arrival and the camp
/// changed, the play times and the place the landing opens.
pub(super) fn landing_image(
    wm: &WorldMap,
    h: &FieldHandoff,
    target: world_state::Target,
    camp: Option<&crate::test_room::world_map_camp::WorldMapCamp>,
) -> save::data::SaveData {
    let mut d = h.image.clone();
    let mut p = save::state::Persistent::read(&d);
    p.world = target.world;
    p.area = target.area;
    p.entrance = target.entrance;
    p.play_frames = wm.play_time;
    p.world_frames = wm.world_times;
    if let Some(w) = &wm.after_world {
        for (to, from) in p.world_records.iter_mut().zip(&w.records) {
            *to = [from.state, from.landing_set, from.value, from.flags];
        }
        p.symbol_slots = w.symbol_slots;
        p.world_events = w.event_bits;
        p.event_queue.clone_from(&w.queue);
        p.episodes = w.episodes;
        p.episodes_new = w.episodes_new;
        p.draw_group_set = w.draw_group_set;
        p.world_points = w.world_points;
        p.menu_flags = w.menu_flags;
    }
    p.write(&mut d);
    if let Some(c) = camp {
        c.write_save(&mut d);
    }
    d.seal();
    d
}

/// The save handed to the next part, standing at the route's place on the
/// map: world 0xf, area 0 and the route's entrance (FUN_140153160: the
/// table at 0x1405b15e8, 13 + route - 1). False when there is none to hand.
fn hand_over_at_route(
    wm: &WorldMap,
    camp: Option<&crate::test_room::world_map_camp::WorldMapCamp>,
    route: u8,
) -> bool {
    // (A made world's route has an entrance of its own past the game's:
    // `data::worlds::ROUTE_ENTRANCE`.)
    let target = world_state::Target {
        world: 0xf,
        area: 0,
        entrance: wm
            .made_route
            .and_then(data::worlds::route_entrance)
            .unwrap_or(13 + route.saturating_sub(1)),
        spawn: None,
    };
    let image = match (&wm.field, &wm.gummi_save) {
        (Some(h), _) => Some(landing_image(wm, h, target, camp)),
        // The loaded save, moved to the route's place.
        (None, Some(save)) => {
            use save::slots::field;
            let mut image = save.clone();
            image.set_u8(field::WORLD, target.world);
            image.set_u8(field::AREA, target.area);
            image.set_u8(field::ENTRANCE, target.entrance);
            image.seal();
            Some(image)
        }
        (None, None) => None,
    };
    image
        .as_ref()
        .is_some_and(|i| crate::save_files::write_handoff(i).is_ok())
}

/// The Gummi menu's World Map, answered Yes (FUN_14024e4e0 ->
/// FUN_140153160): the game changes area to the world map itself at the
/// route's entrance, so the map part starts again from a save that stands
/// there, with this map's other arguments.
pub(super) fn reenter_map(
    wm: &WorldMap,
    camp: Option<&crate::test_room::world_map_camp::WorldMapCamp>,
    route: u8,
) -> serde_json::Value {
    let (root, manifest, launch) = &wm.launch;
    let mut args = vec![
        "wm".to_owned(),
        root.to_string_lossy().into_owned(),
        manifest.to_string_lossy().into_owned(),
    ];
    // An unattended run's capture folder is its own (a chain test names the
    // next one, `chain_args`).
    let mut rest = launch.iter();
    while let Some(a) = rest.next() {
        if a == "--autoplay" {
            rest.next();
        } else {
            args.push(a.clone());
        }
    }
    let handed = hand_over_at_route(wm, camp, route);
    if handed {
        args.push("--load-image".into());
        args.push(
            crate::save_files::handoff_path()
                .to_string_lossy()
                .into_owned(),
        );
    }
    let started = crate::save_files::start_next(args);
    serde_json::json!({"event":"map_reenter","route":route,
        "entrance":13 + route.saturating_sub(1),"save":handed,"started":started})
}

/// Starts the flight part (`kh2fm gummi`) with this map's arguments to hand
/// back. The save it hands over stands at the route's place on the map
/// (FUN_140153160: world 0xf, area 0, entrance 13 + route - 1), where the
/// flight returns.
pub(super) fn start_flight(
    wm: &WorldMap,
    camp: Option<&crate::test_room::world_map_camp::WorldMapCamp>,
    route: u8,
    level: u8,
    ex: bool,
) -> serde_json::Value {
    let (root, manifest, launch) = &wm.launch;
    let mut args = vec![
        "gummi".to_owned(),
        root.to_string_lossy().into_owned(),
        manifest.to_string_lossy().into_owned(),
        "--route".into(),
        route.to_string(),
        "--level".into(),
        level.to_string(),
    ];
    if ex {
        args.push("--ex".into());
    }
    if let Some(plan) = wm.ship_plans.and_then(|p| (p[0] >= 0).then_some(p[0])) {
        args.push("--plan".into());
        args.push(plan.to_string());
    }
    if let Some(k) = wm.ship_custom {
        args.push("--custom".into());
        args.push(k.to_string());
    }
    for a in launch {
        args.push("--wm".into());
        args.push(a.clone());
    }
    let handed = hand_over_at_route(wm, camp, route);
    if handed {
        for a in [
            "--load-image".to_owned(),
            crate::save_files::handoff_path()
                .to_string_lossy()
                .into_owned(),
        ] {
            args.push("--wm".into());
            args.push(a);
        }
    }
    let started = crate::save_files::start_next(args);
    serde_json::json!({"event":"flight_start","route":route,"level":level,"ex":ex,
        "plans":wm.ship_plans,"custom":wm.ship_custom,"save":handed,"started":started})
}

/// Frames the landing menu's cursor rests on a point before its field
/// starts decoding (`landing_ahead`).
const AHEAD_REST: u64 = 45;

/// The landing decoded ahead: its target and key (`ahead_key`).
static AHEAD: std::sync::Mutex<Option<(world_state::Target, String)>> = std::sync::Mutex::new(None);

/// The landing menu's point under the cursor and since when, and the one
/// started ahead.
#[derive(Default)]
pub(super) struct LandingAhead {
    resting: Option<(world_state::Target, u64)>,
    started: Option<world_state::Target>,
}

/// The target a landing menu's choice jumps to (the Land outcome's).
fn resolved(wm: &WorldMap, target: world_state::Target) -> world_state::Target {
    match target.spawn {
        Some(p) if target.area == 0xff => {
            world_state::resolve_program(&wm.program_areas, target.world, p).unwrap_or(target)
        }
        _ => target,
    }
}

/// What a field decoded ahead was made from: the landing's save with its
/// clocks set aside (the field reads them again as it enters) and its
/// config. Equal keys start the same field.
fn ahead_key(image: &save::data::SaveData, config: &std::path::Path) -> Option<String> {
    use std::hash::{Hash, Hasher};
    let mut d = image.clone();
    let mut p = save::state::Persistent::read(&d);
    p.play_frames = 0;
    p.world_frames = [0; 19];
    p.write(&mut d);
    d.seal();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    d.bytes().hash(&mut h);
    std::fs::read(config).ok()?.hash(&mut h);
    Some(format!("{:016x}", h.finish()))
}

/// The field part's arguments for `target` from the image at `image_path`.
fn field_args(
    h: &FieldHandoff,
    config: &std::path::Path,
    image_path: &std::path::Path,
    key: Option<&str>,
) -> Vec<String> {
    let mut args = [
        "room",
        &h.root.to_string_lossy(),
        &h.manifest.to_string_lossy(),
        &config.to_string_lossy(),
        "--load-image",
        &image_path.to_string_lossy(),
    ]
    .map(str::to_owned)
    .to_vec();
    if let Some(k) = key {
        args.extend(["--ahead-key".to_owned(), k.to_owned()]);
    }
    args
}

/// With the nearby-rooms setting, the field of the landing menu's point under
/// the cursor decodes while the menu is up (`crate::host::decode_ahead`),
/// once the cursor has rested there, one field at a time. The jump takes it
/// when the save and config it would start from are still the same.
pub(super) fn landing_ahead(
    wm: &WorldMap,
    camp: Option<&crate::test_room::world_map_camp::WorldMapCamp>,
    st: &mut LandingAhead,
) {
    if !crate::preload::wanted()
        || !crate::host::active()
        || (wm.autoplay.is_some() && !crate::save_files::chain_test())
    {
        return;
    }
    let Some(h) = &wm.field else { return };
    let Some(target) = wm
        .landing
        .as_ref()
        .and_then(|(s, _, _)| s.highlighted())
        .map(|t| resolved(wm, t))
        .filter(|t| t.area != 0xff)
    else {
        st.resting = None;
        return;
    };
    let since = match st.resting {
        Some((t, since)) if t == target => since,
        _ => {
            st.resting = Some((target, wm.tick));
            return;
        }
    };
    if wm.tick < since + AHEAD_REST || st.started == Some(target) || crate::host::ahead_busy() {
        return;
    }
    st.started = Some(target);
    let Some(code) = ::area::progress::world_code(target.world) else {
        return;
    };
    let image = landing_image(wm, h, target, camp);
    let path = crate::save_files::ahead_handoff_path();
    let programs = target.spawn.map(|p| [p as i16; 3]);
    let Ok(config) = crate::launcher::landing_room_config_named(
        &h.arena,
        code,
        (target.area, target.entrance),
        programs,
        &h.story,
        "test-room-wm-ahead",
    ) else {
        return;
    };
    let Some(key) = ahead_key(&image, &config) else {
        return;
    };
    if crate::save_files::write_image(&path, &image).is_err() {
        return;
    }
    let args = field_args(h, &config, &path, Some(&key));
    if let Some(next) = crate::host::Request::from_strings(args) {
        crate::load_timer::trace(&format!("landing ahead {code}{:02}", target.area));
        if let Ok(mut a) = AHEAD.lock() {
            *a = Some((target, key));
        }
        crate::host::decode_ahead(next);
    }
}

/// Writes the field config for `target` and, unless the run is unattended,
/// starts the field there as a new `kh2fm room` process (the game's area
/// jump FUN_140152990 loads it in place; this rewrite's programs run one
/// window each). A target placed by program id (FUN_14039fbc0) starts the
/// area with that id as its map, battle and event programs.
pub(super) fn start_field(
    h: &FieldHandoff,
    target: world_state::Target,
    unattended: bool,
    image: &save::data::SaveData,
) -> serde_json::Value {
    let Some(code) = ::area::progress::world_code(target.world) else {
        return serde_json::json!({"event":"field_rejected","reason":"world outside the table"});
    };
    if target.area == 0xff {
        return serde_json::json!({"event":"field_rejected","reason":"no area","spawn":target.spawn});
    }
    let programs = target.spawn.map(|p| [p as i16; 3]);
    let config = match crate::launcher::landing_room_config(
        &h.arena,
        code,
        target.area,
        target.entrance,
        programs,
        &h.story,
    ) {
        Ok(c) => c,
        Err(e) => return serde_json::json!({"event":"field_rejected","reason":e}),
    };
    if let Some(path) = &h.dump
        && let Err(e) = std::fs::write(path, image.bytes())
    {
        eprintln!("Save dump rejected: {e}");
    }
    // The field decoded ahead for this target, when the save and config it
    // was made from are still the same: the same arguments, so the host
    // takes it; the image is written again for the field's clock.
    let ahead = AHEAD.lock().ok().and_then(|mut a| a.take());
    let ahead_path = crate::save_files::ahead_handoff_path();
    let ahead_args = ahead.filter(|(t, _)| *t == target).and_then(|(_, key)| {
        let config = crate::launcher::landing_room_config_named(
            &h.arena,
            code,
            (target.area, target.entrance),
            programs,
            &h.story,
            "test-room-wm-ahead",
        )
        .ok()?;
        (ahead_key(image, &config)? == key
            && crate::save_files::write_image(&ahead_path, image).is_ok())
        .then(|| field_args(h, &config, &ahead_path, Some(&key)))
    });
    let used_ahead = ahead_args.is_some();
    if let Some(args) = ahead_args
        && (!unattended || crate::save_files::chain_test())
    {
        let started = crate::save_files::start_next(args);
        return serde_json::json!({"event":"field_start","world":code,"area":target.area,
            "entrance":target.entrance,"programs":programs,"ahead":true,"started":started});
    }
    let started = (!unattended || crate::save_files::chain_test())
        && crate::save_files::write_handoff(image).is_ok()
        && crate::save_files::start_next(
            [
                "room",
                &h.root.to_string_lossy(),
                &h.manifest.to_string_lossy(),
                &config.to_string_lossy(),
                "--load-image",
                &crate::save_files::handoff_path().to_string_lossy(),
            ]
            .map(str::to_owned)
            .to_vec(),
        );
    serde_json::json!({"event":"field_start","world":code,"area":target.area,
        "entrance":target.entrance,"programs":programs,"config":config.file_name().map(|n| n.to_string_lossy().into_owned()),
        "ahead":used_ahead,"started":started})
}
