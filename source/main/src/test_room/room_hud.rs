//! The field HUD: its per-tick state (`hud_tick`), mission gauges and
//! counters, and drawing (`hud_present`).

use super::camp_menu::CampRes;
use super::field_npcs::Talk;
use super::room_area::{AreaRes, PlaceBanner, to_world};
use super::room_input::PICTURE_INDEX;
use super::room_sound::SE_TREASURE;
use super::room_state::{CameraRig, Game, Hud};
use super::{
    debug_menu, drive_fx, drive_room, enemy_gallery, enemy_script, enemy_target, field_tutorial,
    level_growth, light_cycle_race, mickey_deck, mission_readout, nav_map, party_limit, prize_room,
    reaction_command, summon,
};
use bevy::prelude::*;
use code_mods::frame::hud as mod_hud;
use std::sync::Arc;
use visual::gauge::{Draw, FriendGauge, FriendStats, Texture};
use visual::hud::Sheet;
use visual::{field_command_menu, pause_menu};

/// The area signal a chest window's release raises (FUN_140159100).
const TREASURE_BOX_CLOSED: i32 = 0x24;

/// HUD frame: test-room debug keys (F4 blow hit, F5/F6 HP -/+2, F7/F8 MP -/+10, F9 drive +10)
/// or the unattended script change stats, then the gauge logic runs.
/// Sora's face, drawn for his own gauge, on a party gauge's smaller ring.
/// [rewrite design]
const OTHER_FACE_SCALE: f32 = 0.62;

#[allow(clippy::too_many_arguments)]
pub fn hud_tick(
    keys: Res<ButtonInput<KeyCode>>,
    mut game: ResMut<Game>,
    hud: Option<ResMut<Hud>>,
    gallery: Res<enemy_gallery::EnemyGallery>,
    targeting: Res<enemy_target::Targeting>,
    rig: Option<Res<CameraRig>>,
    camp: Option<Res<CampRes>>,
    area: Option<Res<AreaRes>>,
    others: Option<ResMut<super::other_players::OtherPlayers>>,
) {
    if keys.just_pressed(KeyCode::F4) && game.unattended.autoplay.is_none() {
        game.unattended.debug_blow = true;
    }
    // Test-room aids for Drive forms: F11 refills the gauge
    // (FUN_1403c2020), F12 lets the missing party count as present.
    // (Not in a duel, nor F6.)
    let aids = !game.versus;
    if game.unattended.autoplay.is_none() && game.drive.is_some() {
        if keys.just_pressed(KeyCode::F11) && aids {
            game.sora.player.drive.refill();
        }
        if keys.just_pressed(KeyCode::F12)
            && let Some(d) = game.drive.as_mut()
        {
            d.party = !d.party;
            eprintln!(
                "Drive: stand-in party {}",
                if d.party { "on" } else { "off" }
            );
        }
    }
    let Some(mut hud) = hud else { return };
    let mut s = hud.stats;
    if game.enemy.is_some() {
        // Combat drives HP; F6 refills it.
        let v = &mut game.sora.vitals;
        if keys.just_pressed(KeyCode::F6) && aids {
            v.hp = v.target.max_hp;
        }
        s.hp = v.hp;
        s.max_hp = v.target.max_hp;
    } else if game.unattended.autoplay.is_some() {
        match game.tick {
            420 => s.hp = s.max_hp * 7 / 10,
            640 => s.hp = s.max_hp / 5,
            900 => s.hp = s.max_hp,
            _ => {}
        }
    } else {
        if keys.just_pressed(KeyCode::F5) {
            s.hp = (s.hp - 2).max(0);
        }
        if keys.just_pressed(KeyCode::F6) {
            s.hp = (s.hp + 2).min(s.max_hp);
        }
        if keys.just_pressed(KeyCode::F7) {
            game.sora.player.mp.add(-10);
        }
        if keys.just_pressed(KeyCode::F8) {
            game.sora.player.mp.add(10);
        }
        if keys.just_pressed(KeyCode::F9) {
            game.sora.player.drive.add(10);
        }
    }
    // MP is Sora's (casts spend it, MP Charge refills it).
    s.mp = game.sora.player.mp.cur;
    s.max_mp = game.sora.player.mp.max;
    let mp = game.sora.player.mp;
    s.mp_charge = mp.charging().then_some((mp.remaining, mp.total));
    // The Drive gauge is Sora's (hits, damage and orbs fill it).
    let drive = game.sora.player.drive;
    (s.drive, s.drive_level, s.drive_max) = (drive.partial, drive.level, drive.max);
    s.drive_mode = drive.mode;
    (s.form_bars, s.form_time, s.form_max_time) = (drive.bars, drive.time, drive.max_time);
    hud.stats = s;
    // Trinity Limit's special deck: FUN_1403b2a90 -> FUN_14015de90 gives the
    // command menu the limit file's `comd` sequence and art (FUN_1401909e0,
    // +0x3a0) until the deck closes.
    // It goes with the list-mode deck the menu input set this frame.
    let listed = hud.menu.as_ref().is_some_and(|m| m.menu.list.is_some());
    let skin = game
        .limits
        .party_limit
        .as_ref()
        .map(|r| r.hud_values().0)
        .or_else(|| summon::hud_values(&game).map(|h| h.0))
        .filter(|_| listed)
        .filter(|&l| game.limits.party_limits.limits[l].menu_sheet.is_some())
        .map(|l| (game.limits.party_limits.clone(), l));
    let Hud {
        sheets,
        gauge,
        menu,
        enemy_gauge,
        scan,
        slots,
        friends,
        friend_faces,
        friend_players,
        seat_faces,
        menu_skin,
        object_skin,
        ..
    } = &mut *hud;
    let mut reskin = menu_skin.as_ref().map(|s| s.1) != skin.as_ref().map(|s| s.1);
    *menu_skin = skin;
    // An object's `comd` art, read once when its script hooks the menu, or
    // King Mickey's with his list deck (mickey_deck.rs).
    let mickey_skin = mickey_deck::skin(&game, listed).filter(|_| game.menu_object_skin.is_none());
    // The wrapping gun's `comd` with its list deck (nm_gun.rs).
    let gun_skin = (listed && super::nm_gun::riding()).then_some(super::nm_gun::GUN);
    // A script object's list deck wears its archive's `comd`
    // (FUN_1403db140, object_deck.rs).
    let deck_skin = super::object_deck::skin(&game, listed);
    let wanted_object = game
        .menu_object_skin
        .or(deck_skin)
        .or(mickey_skin.as_ref().map(|s| s.0))
        .or(gun_skin);
    if object_skin.as_ref().map(|s| s.0) != wanted_object {
        *object_skin = wanted_object.and_then(|object| {
            if let Some(s) = mickey_skin.filter(|s| s.0 == object) {
                return Some(s);
            }
            let entry = gallery
                .catalog
                .entries
                .iter()
                .find(|e| e.object_id == object)?;
            let library = data::path_lookup::Library::open(&gallery.source).ok()?;
            let found = library.find(&format!("obj/{}.a.us", entry.model_name))?;
            let sheet = visual::hud::load(
                &gallery.source,
                found.index,
                found.ordinal,
                found.name_hash,
                b"comd",
            )
            .inspect_err(|e| eprintln!("comd art of object {object}: {e}"))
            .ok()?;
            Some((object, Arc::new(sheet)))
        });
        reskin = true;
        let tick = game.tick;
        let worn = object_skin.as_ref().map(|s| s.0);
        let wanted = wanted_object;
        game.event(serde_json::json!({"event":"menu_object_skin","tick":tick,
            "object":wanted,"worn":worn}));
    }
    if let Some(m) = menu {
        let seq = menu_sheet(&m.sheet, menu_skin, object_skin);
        if reskin {
            m.menu.reload(&seq.sequence);
        }
        m.menu.update(&seq.sequence);
    }
    let seqs: Vec<_> = sheets.iter().map(|s| &s.sequence).collect();
    gauge.update(&seqs, &s);
    // Donald's and Goofy's gauges follow their members (hidden while a Drive
    // form holds them). FUN_140182400: party slot 1 set or cleared tells the
    // second gauge, which slides into the first one's place while it is empty.
    // Other players fill the gauges after the members, with Sora's own
    // face (the gauge sheet's face, sheet 1). [rewrite design]
    let mut players = others.map(|mut o| o.gauges()).unwrap_or_default();
    players.reverse();
    let slot1 = match game.party.first() {
        Some(m) => !m.stored,
        None => !players.is_empty(),
    };
    if slot1 != friends[0].is_some()
        && let Some(g) = friends[1].as_mut()
    {
        g.partner_changed(slot1);
    }
    let members = game.party.len();
    for (i, slot) in friends.iter_mut().enumerate() {
        let (stats, player) = match game.party.get_mut(i) {
            Some(m) => (
                (!m.stored).then(|| FriendStats {
                    hp: m.hp,
                    max_hp: m.max_hp,
                    mp: m.mp.cur,
                    max_mp: m.mp.max,
                    event: std::mem::take(&mut m.event),
                }),
                None,
            ),
            None if i >= members => match players.pop() {
                Some(p) => (
                    Some(FriendStats {
                        hp: p.hp,
                        max_hp: p.max_hp,
                        mp: p.mp,
                        max_mp: p.max_mp,
                        event: p.event,
                    }),
                    Some(p.slot),
                ),
                None => (None, None),
            },
            None => (None, None),
        };
        // A gauge changing owner is made anew with the new owner's face.
        if friend_players[i] != player {
            if let Some(old) = friend_players[i] {
                code_mods::players::set_gauge(old, None);
            }
            friend_players[i] = player;
            *slot = None;
        }
        // A party player's own body's face (party_bodies.rs), else Sora's.
        let seat_face = player.and_then(|slot| {
            let me = code_mods::players::seat()?;
            let seat = super::party_bodies::seat_of_slot(slot, me);
            seat_faces[usize::from(seat)].filter(|(at, _)| *at < sheets.len())
        });
        let face = match (player, seat_face) {
            (Some(_), Some((at, _))) => Some(at),
            (Some(_), None) => (sheets.len() > 1).then_some(1),
            (None, _) => friend_faces[i],
        };
        match (stats, slot.as_mut()) {
            (Some(st), Some(g)) => g.update(&seqs, &st),
            (Some(st), None) => {
                let mut g = FriendGauge::new(&seqs, face, i, &st);
                if player.is_some() {
                    g.scale_face(seat_face.map_or(OTHER_FACE_SCALE, |f| f.1));
                }
                *slot = Some(g);
            }
            (None, _) => *slot = None,
        }
    }
    // The Scan gauge follows the lock manager's target (priority 7000, after
    // the player's gauge).
    let view = enemy_target::scan_view(&game, &gallery, &targeting);
    // Unattended runs log each target the gauge starts showing, with the
    // pool its shape names.
    let logged = view
        .as_ref()
        .filter(|v| game.unattended.autoplay.is_some() && scan.shown_id() != Some(v.id))
        .map(|v| {
            serde_json::json!({"event":"scan_gauge","tick":game.tick,"target":format!("{:?}", v.id),
                "pool":v.pool,"hp":v.hp,"max_hp":v.max_hp})
        });
    scan.step(enemy_gauge, &sheets[0].sequence, slots, view);
    if let Some(record) = logged {
        game.event(record);
    }
    // The reticle (priority 4000) follows the held target's TARGET shape,
    // projected through the camera as last applied.
    let camera = rig.as_ref().map(|rig| rig.camera);
    // A limit's program may hide it (`lockon_hide`, FUN_14017c1d0).
    let hidden = game
        .limits
        .party_limit
        .as_ref()
        .is_some_and(party_limit::Running::hides_reticle);
    let held = camera
        .filter(|_| !hidden)
        .and_then(|_| enemy_target::reticle_view(&game, &gallery, &targeting));
    let Hud {
        reticle,
        field,
        reticle_draw,
        limit_reticle,
        reaction_marker,
        ..
    } = &mut *hud;
    let project = |at| camera.map_or([0.; 3], |camera| camera.project(at));
    *reticle_draw = reticle.step(&field.sequence, held, &project, 0);
    // The reaction command's marker over its target, drawn with the
    // reticle (both dk::LockOn sprites of the `fiel` sheet).
    // (The search runs in scene space; the camera projects game-world
    // points, Y down.)
    let marker =
        reaction_command::marker(&game).map(|(serial, group, at)| (serial, group, to_world(at)));
    if let Some((serial, group, at)) = marker
        && game.reaction.marker_logged != serial
    {
        game.reaction.marker_logged = serial;
        let groups = field.sequence.groups.len();
        let tick = game.tick;
        game.event(serde_json::json!({"event":"reaction_marker","tick":tick,
            "group":group,"fiel_groups":groups,"at":at,"screen":project(at),
            "reticle_at":held.map(|h| h.1),"reticle_screen":held.map(|h| project(h.1))}));
    }
    if let Some(Draw::Quads { quads, .. }) =
        reaction_marker.step(&field.sequence, marker, &project, 0)
    {
        match reticle_draw.as_mut() {
            Some(Draw::Quads { quads: q, .. }) => q.extend(quads),
            _ => {
                *reticle_draw = Some(Draw::Quads {
                    quads,
                    z: 0,
                    sheet: 0,
                })
            }
        }
    }
    // Chicken Little's limit (FUN_1401cb830): his reticle at the aim point,
    // group 0x19 on a locked target, else 3, in place of the lock's.
    match summon::aim_view(&game) {
        Some((aim, locked, _)) => {
            let group = if locked { 0x19 } else { 3 };
            let r = match limit_reticle {
                Some(r) if r.group() == group => r,
                _ => limit_reticle.insert(visual::lock_on::LockOn::new(&field.sequence, group)),
            };
            let at = to_world(aim);
            r.update(
                &field.sequence,
                camera.map_or([0.; 3], |camera| camera.project(at)),
            );
            *reticle_draw = r.draw(&field.sequence, 0);
        }
        None => *limit_reticle = None,
    }
    // Form levels gained this frame queue their panels (FUN_1403edb90).
    if let Some(d) = game.drive.as_mut() {
        for up in std::mem::take(&mut d.level_ups) {
            for e in drive_room::level_panels(&d.src, &up) {
                hud.panels.push(e);
            }
        }
        for level in std::mem::take(&mut d.summon_ups) {
            hud.panels.push(visual::level_up::Entry {
                kind: visual::level_up::Kind::Summon,
                form: 0,
                level,
                title: d.src.sora_title.clone(),
                line1: d.src.summon_up.clone(),
                line2: None,
            });
        }
    }
    if game.tours.growth {
        level_growth::tour(&mut game);
    }
    if game.tours.prize || game.tours.badge {
        prize_room::tour(&mut game);
    }
    // Level-ups and bonus levels queue theirs (FUN_1403eda60 / FUN_1403edb20)
    // and the first level of a kill starts the level-up effect
    // (FUN_1403ecf30: system element 15 on Sora).
    if let Some(rt) = game.enemy.as_mut() {
        let waiting = std::mem::take(&mut rt.panels);
        let effect = std::mem::take(&mut rt.level_effect);
        if let Some(d) = game.drive.as_mut() {
            if effect && let Some(p) = d.src.system_pax.clone() {
                d.fx_requests.push(drive_fx::FxRequest {
                    pax: p,
                    id: 15,
                    owner: 0xff,
                });
            }
            for e in level_growth::entries(&d.src, &waiting) {
                hud.panels.push(e);
            }
        }
    }
    let Hud { sheets, panels, .. } = &mut *hud;
    panels.update(&sheets[0].sequence);
    // FUN_1403c4330: `09 icon name`.
    for t in std::mem::take(&mut game.treasure.treasure_texts) {
        hud.treasure.push_prize(t);
    }
    for id in std::mem::take(&mut game.treasure.treasure_items) {
        let text = camp.as_ref().and_then(|c| {
            let r = c.source.items.table.iter().find(|r| r.id == id)?;
            let mut t = vec![0x09, r.icon];
            t.extend_from_slice(&r.name);
            Some(t)
        });
        if let Some(t) = text {
            hud.treasure.push_prize(t);
        }
    }
    // FUN_140159550: the item's name alone, and its picture.
    for id in std::mem::take(&mut game.treasure.treasure_boxes) {
        let Some(c) = camp.as_ref() else { continue };
        let Some(r) = c.source.items.table.iter().find(|r| r.id == id) else {
            continue;
        };
        // (Read while the window waits its 60 ticks.)
        let picture = c.picture_source.clone().map(|s| {
            let path = format!("itempic/item-{:03}.imd", r.picture);
            std::thread::spawn(move || {
                visual::menu_screen::load_imgd(&s, PICTURE_INDEX, &path)
                    .ok()
                    .flatten()
            })
        });
        let ipic = c.source.picture_sequence.clone();
        hud.treasure.push_box(r.name.clone(), picture, ipic);
    }
    // FUN_140158ee0: the name, the description and the picture.
    for id in std::mem::take(&mut game.treasure.treasure_events) {
        let Some(c) = camp.as_ref() else { continue };
        let Some(r) = c.source.items.table.iter().find(|r| r.id == id) else {
            continue;
        };
        let picture = c.picture_source.as_ref().and_then(|s| {
            let path = format!("itempic/item-{:03}.imd", r.picture);
            visual::menu_screen::load_imgd(s, PICTURE_INDEX, &path)
                .ok()
                .flatten()
        });
        hud.treasure.push_event(
            r.name.clone(),
            r.description.clone(),
            picture,
            c.source.picture_sequence.clone(),
        );
    }
    let Hud {
        sheets, treasure, ..
    } = &mut *hud;
    // FUN_140159ed0, FUN_140159970: se000 #10 as a window starts.
    if treasure.update(&sheets[0].sequence) {
        game.sound_requests
            .sound_queue
            .push((SE_TREASURE, "treasure_window"));
    }
    // FUN_140159100: each chest window's release raises the area's signal
    // 0x24 (Day 3's dream waits on it for the Items tutorial).
    for _ in 0..treasure.take_boxes_ended() {
        let tick = game.tick;
        game.event(serde_json::json!({"event":"treasure_box_closed","tick":tick}));
        game.world_signals
            .mission_signals
            .push((TREASURE_BOX_CLOSED, 0));
    }
    // A big chest's window (FUN_140158ee0) runs in `camp_tick`, with the
    // field stopped under it.
    // A kill's EXP popup opens NEXT_EXP with it (FUN_14017ca70 →
    // FUN_14017b890); each munny pickup adds to GET_MUNNY (FUN_14017b650).
    let (kills, munny) = game.enemy.as_mut().map_or_else(Default::default, |rt| {
        (
            std::mem::take(&mut rt.exp_popups),
            std::mem::take(&mut rt.munny_pickups),
        )
    });
    let infos = std::mem::take(&mut game.unattended.info_texts);
    // Code mods' lines for the bar (`info_show`, host API 1.15).
    let mod_infos = std::mem::take(&mut game.mod_ui.infos);
    let Hud {
        sheets,
        field,
        slots,
        exp_popups,
        next_exp,
        munny_window,
        info_bar,
        menu,
        ..
    } = &mut *hud;
    for (at, exp, to_next) in kills {
        exp_popups.push(&field.sequence, to_world(at.to_array()), exp);
        next_exp.show(&field.sequence, slots, to_next);
    }
    for amount in munny {
        munny_window.show(&field.sequence, slots, amount);
    }
    exp_popups.update(&field.sequence, |at| {
        camera.map_or([0.; 3], |camera| camera.project(at))
    });
    next_exp.update(&field.sequence, slots);
    munny_window.update(&field.sequence, slots);
    if let Some(m) = menu.as_ref() {
        let font = field_command_menu::Font {
            widths: &m.font.widths,
            pad: 1,
        };
        for text in infos {
            if let Some(se) = info_bar.show(&sheets[0].sequence, slots, &font, text) {
                game.sound_requests.sound_queue.push((se, "info_bar"));
            }
        }
        for (slot, ask) in mod_infos {
            let text = super::second_deck::mod_text(&ask.text);
            if let Some(se) = info_bar.show(&sheets[0].sequence, slots, &font, text.clone()) {
                game.sound_requests.sound_queue.push((se, "info_bar"));
            }
            super::mod_ui::info_shown(&mut game, slot, ask.id, text);
        }
    } else {
        // No bar to show them on: each mod is told its line is gone.
        for (slot, ask) in mod_infos {
            crate::mods::code::tell(
                slot,
                code_mods::frame::event::INFO_CLOSED,
                ask.id as i32,
                0,
                0,
            );
        }
    }
    info_bar.update(&sheets[0].sequence, slots);
    game.mod_ui.bar = menu.is_some();
    super::mod_ui::info_after(&mut game, info_bar.text());
    // dk::Radar (FUN_14017a470): made for the area and the picture its
    // script's op 0x0e names; the files load on a thread of their own.
    if let Some(a) = area.as_ref() {
        let key = (a.current.world, a.current.area, a.current.state.setup.radar);
        if hud.radar_key != Some(key) {
            hud.radar_key = Some(key);
            hud.radar = None;
            let source = gallery.source.clone();
            hud.radar_loading = crate::area::world_code(key.0)
                .map(|code| std::thread::spawn(move || nav_map::load(&source, code, key.1, key.2)));
        }
    }
    if hud.radar_loading.as_ref().is_some_and(|h| h.is_finished()) {
        let loaded = hud
            .radar_loading
            .take()
            .and_then(|h| h.join().ok())
            .flatten();
        let Hud { radar, slots, .. } = &mut *hud;
        *radar = loaded.map(|l| {
            let mut r = visual::radar::Radar::new(l.picture, visual::radar::WIDE_ORIGIN, slots);
            r.set_frame(&l.frame.rgba, l.frame.size, l.frame.texel_scale);
            (r, l.texture, l.frame)
        });
    }
    // FUN_140179fe0 draws while the save's config bit 3 (Navigation Map)
    // is set and no forced battle runs (FUN_1402e53b0, FUN_1403abd00); the
    // cursor turns by atan2(f.x, f.z) of the player's heading.
    let player = (game.config_flags & 8 != 0 && game.battle_rules.battle_style != 2).then(|| {
        let p = &game.sora.player;
        (to_world(p.position), p.yaw.sin().atan2(-p.yaw.cos()))
    });
    let Hud { radar, slots, .. } = &mut *hud;
    if let Some((r, _, _)) = radar.as_mut() {
        r.update(slots, player);
        // The mods' marks on it (`map_marker`, host API 1.19).
        let marks = game.mod_ui.fx.marks();
        if !marks.is_empty() || !r.marks.is_empty() {
            r.marks = marks
                .iter()
                .map(|m| {
                    let c = |s: u32| ((m.rgba >> s) & 0xff) as f32 / 255.;
                    (to_world(m.at), [c(24), c(16), c(8), c(0)])
                })
                .collect();
        }
    }
    // A party limit's gauge and combo counter (FUN_1403d96d0 shows them,
    // FUN_1403d8f40 hides them).
    let values = game
        .limits
        .party_limit
        .as_ref()
        .map(|r| r.hud_values())
        .or_else(|| summon::hud_values(&game));
    let Hud {
        limit_hud, slots, ..
    } = &mut *hud;
    match values {
        Some((limit, command, time, hits)) => {
            let h = limit_hud.get_or_insert_with(|| {
                party_limit::LimitHud::start(
                    game.limits.party_limits.clone(),
                    limit,
                    command,
                    time,
                    slots,
                )
            });
            h.update(time, hits, slots);
        }
        None => {
            if let Some(h) = limit_hud.take() {
                h.end(slots);
            }
        }
    }
    mission_readout::register(&game, &mut hud);
    mission_gauges(&game, &mut hud);
    mission_counts(&game, &mut hud);
    hud.widgets_hidden = summon::state_of(&game) == summon::state::APPEARING;
    mission_readout::update(&mut game, &mut hud);
    light_cycle_race::hud_update(&mut game, &mut hud);
    hud.updated = true;
}

/// A mission gauge on the HUD: dk::MISSION_GAUGE drawn from the mission's
/// own sheet, following its gauge in the mission's shared store.
pub struct MissionGaugeHud {
    pub(super) index: u8,
    pub(super) sheet: Arc<visual::hud::Sheet>,
    pub(super) gauge: visual::limit_hud::LimitGauge,
    pub(super) warned: bool,
}

pub struct MissionCountHud {
    pub(super) combo: bool,
    pub(super) index: u8,
    pub(super) sheet: Arc<visual::hud::Sheet>,
    pub(super) counter: visual::limit_hud::ComboCounter,
    /// The widget's warning bit (+0x18 bit 3) as the look last followed
    /// it; None until the first frame after the counter was made.
    pub(super) warned: Option<bool>,
}

/// The mission's counts and combo counter: shown as the mission starts
/// (FUN_1403fc080 -> FUN_1403f9da0: dk::COUNTER with the count's digits,
/// FUN_1403b6f90 of its maximum, mode 1 when the maximum had bit 30, its
/// second row the maximum; FUN_1403fa730 for the combo, its hits and best), each
/// following its value; a disabled count is taken down (FUN_1403fa070).
/// While the widgets are down (`trap_mission_deactivate2d`, FUN_1403fc0f0)
/// none is drawn; they are made again when they go back up.
pub(super) fn mission_counts(game: &Game, hud: &mut Hud) {
    let Hud {
        mission_counts,
        mission_banner,
        slots,
        ..
    } = hud;
    *mission_banner = game.mission.as_ref().and_then(|m| m.banner_quads());
    let Some(mission) = game.mission.as_ref() else {
        for c in mission_counts.take().into_iter().flatten() {
            c.counter.release(slots);
        }
        return;
    };
    let (counts, combo, up) = enemy_script::fighters_teamwork()
        .lock()
        .map(|t| (t.counts, t.combo, t.life.widgets_up))
        .unwrap_or_default();
    if !up {
        for c in mission_counts.take().into_iter().flatten() {
            c.counter.release(slots);
        }
        return;
    }
    let shown = mission_counts.get_or_insert_with(|| {
        mission
            .count_widgets
            .iter()
            .filter(|w| !w.timer && !w.watch)
            .filter(|w| {
                if w.combo {
                    combo.shown
                } else {
                    counts.get(usize::from(w.index)).is_some_and(|c| c.shown)
                }
            })
            .filter_map(|w| {
                // The combo counter is always two rows (FUN_1403fa730): the
                // hits and the best.
                let (max, two_rows) = if w.combo {
                    (combo.max, true)
                } else {
                    let raw = mission
                        .counts
                        .iter()
                        .find(|c| c.0 == w.index)
                        .map_or(0, |c| c.2);
                    ((raw & 0xbfff_ffff) as i32, raw >> 30 & 1 != 0)
                };
                let side = match w.side {
                    0 => visual::limit_hud::Side::Left,
                    1 => visual::limit_hud::Side::Right,
                    _ => visual::limit_hud::Side::Centre,
                };
                let counter = visual::limit_hud::ComboCounter::with_mode(
                    &w.sheet.sequence,
                    side,
                    w.slot,
                    visual::limit_hud::digits_of(max),
                    two_rows,
                    slots,
                )?;
                Some(MissionCountHud {
                    combo: w.combo,
                    index: w.index,
                    sheet: w.sheet.clone(),
                    counter,
                    warned: None,
                })
            })
            .collect()
    });
    shown.retain(|c| {
        let gone = !c.combo && counts.get(usize::from(c.index)).is_some_and(|k| k.disabled);
        if gone {
            c.counter.release(slots);
        }
        !gone
    });
    for c in shown.iter_mut() {
        let warned = if c.combo {
            c.counter.set_value(combo.value);
            c.counter.set_second(combo.best);
            combo.warned
        } else if let Some(k) = counts.get(usize::from(c.index)) {
            c.counter.set_value(k.value);
            c.counter.set_second(k.max);
            k.warned
        } else {
            c.warned.unwrap_or(false)
        };
        // The warning look follows the widget's bit 3 as its slots set it:
        // a count made while warned takes the held look (FUN_1403f9da0 ->
        // FUN_14018bd90), a warning coming on the "on" look, going off the
        // "off" look (counts only). [I] FUN_1403fa730 (the combo counter's
        // show) was not read for a held look; it takes the counts' rule.
        use visual::limit_hud::CounterLook;
        let look = match (c.warned, warned) {
            (None, true) => Some(CounterLook::Held),
            (Some(false), true) => Some(CounterLook::On),
            (Some(true), false) if !c.combo => Some(CounterLook::Off),
            _ => None,
        };
        if let Some(look) = look {
            c.counter.warn_look(&c.sheet.sequence, look);
        }
        c.warned = Some(warned);
        c.counter.update(&c.sheet.sequence, slots);
    }
}

/// The mission's gauges: shown as the mission starts (FUN_1403fc080), each
/// following its value and warning (FUN_1403fa310), and gone with the
/// mission (their slots emptied) or while the widgets are down.
pub(super) fn mission_gauges(game: &Game, hud: &mut Hud) {
    let Hud {
        mission_gauges,
        slots,
        ..
    } = hud;
    let Some(mission) = game.mission.as_ref() else {
        for g in mission_gauges.take().into_iter().flatten() {
            g.gauge.release(slots);
        }
        return;
    };
    let (gauges, up): (Vec<enemy::world::Gauge>, bool) = enemy_script::fighters_teamwork()
        .lock()
        .map(|t| (t.gauges.clone(), t.life.widgets_up))
        .unwrap_or_default();
    if !up {
        for g in mission_gauges.take().into_iter().flatten() {
            g.gauge.release(slots);
        }
        return;
    }
    let shown = mission_gauges.get_or_insert_with(|| {
        mission
            .widgets
            .iter()
            .filter_map(|w| {
                let g = gauges.iter().find(|g| g.index == w.index && g.shown)?;
                let side = match w.side {
                    0 => visual::limit_hud::Side::Left,
                    1 => visual::limit_hud::Side::Right,
                    _ => visual::limit_hud::Side::Centre,
                };
                let gauge = visual::limit_hud::LimitGauge::new(
                    &w.sheet.sequence,
                    side,
                    w.slot,
                    g.max as f32,
                    g.value,
                    slots,
                )?;
                Some(MissionGaugeHud {
                    index: w.index,
                    sheet: w.sheet.clone(),
                    gauge,
                    warned: false,
                })
            })
            .collect()
    });
    for h in shown.iter_mut() {
        if let Some(g) = gauges.iter().find(|g| g.index == h.index) {
            h.gauge.set(g.value);
            if g.warned != h.warned {
                h.warned = g.warned;
                h.gauge.warn(&h.sheet.sequence, g.warned);
            }
        }
        h.gauge.update(&h.sheet.sequence, slots);
    }
}

/// The command menu's sheet: a limit's `comd` while it wears one.
pub fn menu_sheet<'a>(
    own: &'a Sheet,
    skin: &'a Option<(Arc<party_limit::LimitSource>, usize)>,
    object: &'a Option<(u32, Arc<Sheet>)>,
) -> &'a Sheet {
    skin.as_ref()
        .and_then(|(src, l)| src.limits[*l].menu_sheet.as_ref())
        .or_else(|| object.as_ref().map(|(_, s)| &**s))
        .unwrap_or(own)
}

#[allow(clippy::too_many_arguments)]
pub fn hud_present(
    hud: Option<ResMut<Hud>>,
    talk: Option<Res<Talk>>,
    area: Option<Res<AreaRes>>,
    debug: Res<debug_menu::DebugMenu>,
    gallery: Res<enemy_gallery::EnemyGallery>,
    tutorial: Option<Res<field_tutorial::FieldTutorial>>,
    mut canvas: ResMut<visual::hud_canvas::HudCanvas>,
    mut commands: Commands,
    eyes: Query<(&GlobalTransform, &Projection), super::room_state::CameraOnly>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
) {
    let Some(mut hud) = hud else { return };
    if !hud.updated {
        return;
    }
    hud.updated = false;
    if std::mem::take(&mut hud.forget) {
        canvas.forget();
    }
    let Hud {
        sheets,
        gauge,
        friends,
        friend_players,
        enemy_gauge,
        field,
        reticle_draw,
        image,
        scale,
        compare,
        menu,
        panels,
        limit_hud,
        widgets_hidden,
        menu_skin,
        object_skin,
        treasure,
        mission_gauges,
        mission_counts,
        mission_timer,
        mission_watch,
        mission_banner,
        cycle_prompt,
        exp_popups,
        next_exp,
        munny_window,
        info_bar,
        radar,
        ..
    } = &mut *hud;
    // The limit file whose sheets the texture list borrows while a limit's
    // HUD is up.
    let limit_sheets = limit_hud.as_ref().map(|h| h.sheets());
    let mut textures: Vec<Texture> = sheets
        .iter()
        .map(|s| Texture {
            rgba: &s.texture_rgba,
            size: s.texture_size.map(|v| v as usize),
            texel_scale: s.texel_scale as f32,
        })
        .collect();
    let field_sheet = textures.len();
    textures.push(Texture {
        rgba: &field.texture_rgba,
        size: field.texture_size.map(|v| v as usize),
        texel_scale: field.texel_scale as f32,
    });
    // The radar's frame (radar.tm2) and picture.
    let radar_sheets = radar.as_ref().map(|(_, picture, frame)| {
        let at = textures.len();
        for t in [frame, picture] {
            textures.push(Texture {
                rgba: &t.rgba,
                size: t.size.map(|v| v as usize),
                texel_scale: t.texel_scale,
            });
        }
        at
    });
    let mut lock_on = reticle_draw.take();
    if let Some(Draw::Quads { sheet, .. }) = lock_on.as_mut() {
        *sheet = field_sheet;
    }
    // What code mods have hidden (mod_hooks.rs): only the drawing; each
    // part is still made, so its animations keep time.
    let hidden = crate::mods::code::hides_hud;
    // [Rewrite debug] Tools > Hide HUD parts.
    use debug_menu::hud_part;
    let off = |part: u16| debug.hud_hidden & part != 0;
    // The command menu (priorities 0x14b5..0x14b7) draws before the gauge
    // (7000).
    let mut draws: Vec<Draw> = Vec::new();
    let mut menu_font = None;
    // Where the parts are drawn, for the mods (`hud_part_rect`, host API
    // 1.19): measured only while mods run.
    let measured = crate::mods::code::running();
    let mut parts = [None; code_mods::frame::hud_part::COUNT];
    let mut white = None;
    if let Some(m) = menu {
        // (The reaction slot is the command menu's own drawing: it is put
        // aside for the draw.)
        let reaction = off(hud_part::REACTION)
            .then(|| m.menu.reaction.take())
            .flatten();
        let first = textures.len();
        menu_font = Some((first + 1, &m.font.widths));
        let sheet = menu_sheet(&m.sheet, menu_skin, object_skin);
        textures.push(Texture {
            rgba: &sheet.texture_rgba,
            size: sheet.texture_size.map(|v| v as usize),
            texel_scale: sheet.texel_scale as f32,
        });
        textures.push(Texture {
            rgba: &m.font.rgba,
            size: m.font.size.map(|v| v as usize),
            texel_scale: m.font.texel_scale as f32,
        });
        textures.push(Texture {
            rgba: &m.icons.rgba,
            size: m.icons.size.map(|v| v as usize),
            texel_scale: m.icons.texel_scale as f32,
        });
        draws = m.menu.draw(
            &sheet.sequence,
            &field_command_menu::Font {
                widths: &m.font.widths,
                pad: 1,
            },
            first,
            first + 1,
            first + 2,
        );
        if reaction.is_some() {
            m.menu.reaction = reaction;
        }
        if hidden(mod_hud::COMMAND_MENU) || off(hud_part::COMMANDS) {
            draws.clear();
        }
        if measured {
            parts[code_mods::frame::hud_part::COMMAND_MENU] = part_rect(&draws);
        }
    }
    // The EXP popups (3800), the reticle (4000), NEXT_EXP (4500) and
    // GET_MUNNY (4600) draw before the command menu.
    let mut early = exp_popups.draw(&field.sequence, field_sheet);
    if !off(hud_part::TARGET) {
        early.extend(lock_on);
    }
    early.extend(next_exp.draw(&field.sequence, field_sheet));
    early.extend(munny_window.draw(&field.sequence, field_sheet));
    if off(hud_part::PICKUPS) {
        early.clear();
    }
    // The radar (5000).
    if let (Some((r, _, _)), Some(at)) = (radar.as_ref(), radar_sheets)
        && !off(hud_part::MINIMAP)
    {
        let map = r.draw(at, at + 1);
        if measured && !hidden(mod_hud::OTHER) {
            // (The picture is clipped to the square; the square is the
            // part.)
            parts[code_mods::frame::hud_part::MAP] = part_rect(&map[..map.len().min(1)]);
        }
        early.extend(map);
        let marks = r.mark_quads();
        if !marks.is_empty() {
            let w = *white.get_or_insert_with(|| {
                textures.push(Texture {
                    rgba: &debug_menu::WHITE,
                    size: [1, 1],
                    texel_scale: 1.,
                });
                textures.len() - 1
            });
            early.push(Draw::Quads {
                quads: marks,
                z: 0,
                sheet: w,
            });
        }
    }
    if hidden(mod_hud::OTHER) {
        early.clear();
    }
    draws.splice(0..0, early);
    let seqs: Vec<_> = sheets.iter().map(|s| &s.sequence).collect();
    let gauges_from = draws.len();
    for (i, friend) in friends.iter_mut().enumerate() {
        let Some(friend) = friend else { continue };
        let faces = friend.draw(&seqs);
        // Where another player's gauge stands, for the mods (his name by
        // it): the ring art's bounds, on the mods' canvas.
        if let Some(slot) = friend_players[i] {
            code_mods::players::set_gauge(slot, gauge_point(&faces));
        }
        if !off(hud_part::FACES) {
            if measured && i < 2 {
                parts[code_mods::frame::hud_part::MEMBER_1 + i] = part_rect(&faces);
            }
            draws.extend(faces);
        }
    }
    let own = gauge.draw(&seqs);
    if !off(hud_part::GAUGES) {
        if measured {
            parts[code_mods::frame::hud_part::GAUGE] = part_rect(&own);
        }
        draws.extend(own);
    }
    let enemy_hp = enemy_gauge.draw(&sheets[0].sequence, 0);
    if !off(hud_part::ENEMY_HP) {
        if measured {
            parts[code_mods::frame::hud_part::TARGET] = part_rect(&enemy_hp);
        }
        draws.extend(enemy_hp);
    }
    if hidden(mod_hud::GAUGES) {
        draws.truncate(gauges_from);
        for part in [
            code_mods::frame::hud_part::GAUGE,
            code_mods::frame::hud_part::TARGET,
            code_mods::frame::hud_part::MEMBER_1,
            code_mods::frame::hud_part::MEMBER_2,
        ] {
            parts[part] = None;
        }
    }
    let other_from = draws.len();
    // A party limit's gauge and combo counter (MISSION_GAUGE, COUNTER).
    // Layers 7..10 are not drawn during a summon's `appear` event.
    let widgets = !*widgets_hidden && !off(hud_part::MISSION);
    if let (Some(h), Some((src, limit))) = (
        limit_hud.as_mut().filter(|_| widgets),
        limit_sheets.as_ref(),
    ) {
        let l = &src.limits[*limit];
        let mut at = [usize::MAX; 2];
        for (k, sheet) in [&l.gauge_sheet, &l.counter_sheet].into_iter().enumerate() {
            if let Some(s) = sheet {
                at[k] = textures.len();
                textures.push(Texture {
                    rgba: &s.texture_rgba,
                    size: s.texture_size.map(|v| v as usize),
                    texel_scale: s.texel_scale as f32,
                });
            }
        }
        draws.extend(h.draw(at[0], at[1]));
    }
    // The mission's gauges (dk::MISSION_GAUGE), each from its sheet.
    for g in mission_gauges.iter_mut().flatten().filter(|_| widgets) {
        let at = textures.len();
        textures.push(Texture {
            rgba: &g.sheet.texture_rgba,
            size: g.sheet.texture_size.map(|v| v as usize),
            texel_scale: g.sheet.texel_scale as f32,
        });
        draws.extend(g.gauge.draw(&g.sheet.sequence, at));
    }
    // The mission's counts and combo counter (dk::COUNTER).
    for c in mission_counts.iter_mut().flatten().filter(|_| widgets) {
        let at = textures.len();
        textures.push(Texture {
            rgba: &c.sheet.texture_rgba,
            size: c.sheet.texture_size.map(|v| v as usize),
            texel_scale: c.sheet.texel_scale as f32,
        });
        draws.extend(c.counter.draw(&c.sheet.sequence, at));
    }
    // The mission's start banner (sa::COUNTDOWN, sa::ROUND_NUMBER).
    if let Some((sheet, quads)) = mission_banner.as_ref() {
        let at = textures.len();
        textures.push(Texture {
            rgba: &sheet.texture_rgba,
            size: sheet.texture_size.map(|v| v as usize),
            texel_scale: sheet.texel_scale as f32,
        });
        if widgets {
            draws.push(visual::gauge::Draw::Quads {
                quads: quads.clone(),
                z: 0,
                sheet: at,
            });
        }
    }
    // The mission's timer and stopwatch (dk::TIMER, FUN_14018d830).
    let frames = enemy_script::fighters_teamwork()
        .lock()
        .map_or(0, |t| t.timer.shown_frames);
    for r in [mission_timer.as_ref(), mission_watch.as_ref()]
        .into_iter()
        .flatten()
        .filter(|_| widgets)
    {
        let at = textures.len();
        textures.push(Texture {
            rgba: &r.sheet.texture_rgba,
            size: r.sheet.texture_size.map(|v| v as usize),
            texel_scale: r.sheet.texel_scale as f32,
        });
        draws.push(visual::gauge::Draw::Quads {
            quads: r.quads(frames),
            z: 0,
            sheet: at,
        });
    }
    // The Light Cycle's turn arrows (tr_cy.2ld).
    if let Some((sheet, prompt)) = cycle_prompt.as_ref().filter(|_| !off(hud_part::REACTION)) {
        let at = textures.len();
        textures.push(Texture {
            rgba: &sheet.texture_rgba,
            size: sheet.texture_size.map(|v| v as usize),
            texel_scale: sheet.texel_scale as f32,
        });
        draws.extend(prompt.draw(&sheet.sequence, at));
    }
    if let Some((font_sheet, widths)) = menu_font.as_ref() {
        let font = field_command_menu::Font { widths, pad: 1 };
        // The information bar (8000) before the level-up panels (9000).
        let bar = info_bar.draw(&sheets[0].sequence, &font, 0, *font_sheet);
        if !off(hud_part::PICKUPS) {
            if measured && !hidden(mod_hud::OTHER) {
                parts[code_mods::frame::hud_part::INFO] = part_rect(&bar);
            }
            draws.extend(bar);
        }
        draws.extend(panels.draw(&sheets[0].sequence, &font, 0, *font_sheet));
        let picture = treasure.picture().map(|t| {
            textures.push(Texture {
                rgba: &t.rgba,
                size: t.size.map(|v| v as usize),
                texel_scale: t.texel_scale,
            });
            textures.len() - 1
        });
        draws.extend(treasure.draw(&sheets[0].sequence, &font, 0, *font_sheet, picture));
    }
    let messages_from = draws.len();
    // A field tutorial's window (WINDOW_OBJ2D, priority 25000).
    if let Some((w, art)) = tutorial.as_ref().and_then(|t| t.window()) {
        let first = textures.len();
        textures.push(Texture {
            rgba: &art.sheet.texture_rgba,
            size: art.sheet.texture_size.map(|v| v as usize),
            texel_scale: art.sheet.texel_scale as f32,
        });
        textures.push(Texture {
            rgba: &art.font.rgba,
            size: art.font.size.map(|v| v as usize),
            texel_scale: art.font.texel_scale as f32,
        });
        let icons = art.icons.as_ref().map(|i| {
            textures.push(Texture {
                rgba: &i.rgba,
                size: i.size.map(|v| v as usize),
                texel_scale: i.texel_scale as f32,
            });
            first + 2
        });
        draws.extend(w.draw_with_icons(first, first + 1, icons));
    }
    // The scripts' message balloons (WINDOW_OBJ2D, priority 25000).
    for (w, art) in tutorial.iter().flat_map(|t| t.balloons()) {
        let first = textures.len();
        textures.push(Texture {
            rgba: &art.sheet.texture_rgba,
            size: art.sheet.texture_size.map(|v| v as usize),
            texel_scale: art.sheet.texel_scale as f32,
        });
        textures.push(Texture {
            rgba: &art.balloon_font.rgba,
            size: art.balloon_font.size.map(|v| v as usize),
            texel_scale: art.balloon_font.texel_scale as f32,
        });
        let icons = art.icons.as_ref().map(|i| {
            textures.push(Texture {
                rgba: &i.rgba,
                size: i.size.map(|v| v as usize),
                texel_scale: i.texel_scale as f32,
            });
            first + 2
        });
        draws.extend(w.draw_with_icons(first, first + 1, icons));
    }
    if off(hud_part::MESSAGES) {
        draws.truncate(messages_from);
    }
    // Message windows (task priority 25000) draw above the HUD.
    if let Some(t) = &talk {
        let first = textures.len();
        textures.push(Texture {
            rgba: &t.sheet.texture_rgba,
            size: t.sheet.texture_size.map(|v| v as usize),
            texel_scale: t.sheet.texel_scale as f32,
        });
        textures.push(Texture {
            rgba: &t.font.rgba,
            size: t.font.size.map(|v| v as usize),
            texel_scale: t.font.texel_scale as f32,
        });
        // (A code mod's own window among them, host API 1.15.)
        let mods = t.mod_window.as_ref().map(|m| &m.window);
        for w in t.closing.iter().chain(&t.current).chain(mods) {
            draws.extend(w.draw(first, first + 1));
        }
    }
    // The place name: the area's own picture (dk::BILLBOARD_PLACE).
    if let Some(a) = area.as_ref().filter(|_| !off(hud_part::MESSAGES))
        && a.transition.is_none()
        && let Some(PlaceBanner::Image { sheet, player }) = &a.banner
    {
        let at = textures.len();
        textures.push(Texture {
            rgba: &sheet.texture_rgba,
            size: sheet.texture_size.map(|v| v as usize),
            texel_scale: sheet.texel_scale as f32,
        });
        draws.push(Draw::Quads {
            quads: sheet.sequence.quads(player, [0., 0.], &Default::default()),
            z: 0,
            sheet: at,
        });
    }
    // A text place name and the exit guide: font 2 (FUN_1403aeed0), white
    // 0x80ffffff in a black outline.
    if let (Some(a), Some((sheet, widths))) = (
        area.as_ref().filter(|_| !off(hud_part::MESSAGES)),
        menu_font.as_ref(),
    ) && a.transition.is_none()
    {
        let sheet = *sheet;
        let font = field_command_menu::Font { widths, pad: 1 };
        let text_banner = match &a.banner {
            Some(PlaceBanner::Text(t, _)) => Some(t),
            _ => None,
        };
        for (text, y) in [text_banner, a.guide.as_ref()]
            .into_iter()
            .zip([192., 384.])
            .filter_map(|(t, y)| t.map(|t| (t, y)))
        {
            let size = 20.;
            let width = field_command_menu::text_width(text, &font, size);
            let origin = [256. - width / 2., y - 24. * size / 18.];
            let white = visual::sprite_player::TEXT_WHITE;
            let glyphs = field_command_menu::text_quads_sized(text, origin, white, &font, size);
            draws.push(Draw::Quads {
                quads: visual::sprite_player::outline_glyphs(&glyphs),
                z: 0,
                sheet,
            });
        }
    }
    // [Rewrite] The debug line: the installed game draws nothing here, so it
    // shows only while inspection enemies from the debug menu are out.
    if !debug.visible()
        && !gallery.actors.is_empty()
        && let Some((sheet, widths)) = menu_font.as_ref()
    {
        let font = field_command_menu::Font { widths, pad: 1 };
        let status = format!(
            "F3 Debug menu   F2 Help   Enemies {}/{}: {}",
            gallery.actors.len(),
            enemy_gallery::MAX_ACTORS,
            gallery.status
        );
        let label = pause_menu::encode_text(&status);
        let size =
            12_f32.min(12. * 480. / field_command_menu::text_width(&label, &font, 12.).max(1.));
        draws.push(Draw::Quads {
            quads: field_command_menu::text_quads_sized(&label, [16., 20.], [1.; 4], &font, size),
            z: 0,
            sheet: *sheet,
        });
    }
    // The debug menu still shows while code mods hide the rest.
    if hidden(mod_hud::OTHER) {
        draws.truncate(other_from);
    }
    // [Rewrite debug] The debug menu's Hide the HUD leaves the menu and
    // the position readout only.
    if debug.hide_hud {
        draws.clear();
    }
    if !debug.readout.is_empty()
        && let Some((sheet, widths)) = menu_font.as_ref()
    {
        let font = field_command_menu::Font { widths, pad: 1 };
        draws.push(Draw::Quads {
            quads: field_command_menu::text_quads_sized(
                &debug.readout,
                // The top left corner of the screen.
                [8. - visual::gauge::CANVAS_PAD, 4.],
                [1.4, 1.4, 1.4, 1.],
                &font,
                10.,
            ),
            z: 0,
            sheet: *sheet,
        });
    }
    // [Rewrite debug] Tools left on that change how Sora plays, while the
    // menu is closed.
    let markers = debug.markers();
    if !debug.visible()
        && !markers.is_empty()
        && let Some((sheet, widths)) = menu_font.as_ref()
    {
        let font = field_command_menu::Font { widths, pad: 1 };
        let label = pause_menu::encode_text(&markers);
        let size = 10.;
        let width = field_command_menu::text_width(&label, &font, size);
        let glyphs = field_command_menu::text_quads_sized(
            &label,
            [256. - width / 2., 4.],
            visual::sprite_player::TEXT_WHITE,
            &font,
            size,
        );
        draws.push(Draw::Quads {
            quads: visual::sprite_player::outline_glyphs(&glyphs),
            z: 0,
            sheet: *sheet,
        });
    }
    // [Rewrite debug] The debug menu's views over the field: hitboxes,
    // trigger zones, damage numbers, enemy HP and the frame-time graph,
    // placed through the room's own camera.
    if !debug.marks.is_empty()
        && let Some((sheet, widths)) = menu_font.as_ref()
    {
        let aspect = windows
            .single()
            .map_or(4. / 3., |w| w.width() / w.height().max(1.));
        let eye = eyes
            .iter()
            .next()
            .and_then(|(t, p)| debug_menu::overlay::Eye::new(t, p, aspect));
        let w = *white.get_or_insert_with(|| {
            textures.push(Texture {
                rgba: &debug_menu::WHITE,
                size: [1, 1],
                texel_scale: 1.,
            });
            textures.len() - 1
        });
        draws.extend(debug_menu::overlay::draws(
            &debug.marks,
            eye.as_ref(),
            w,
            *sheet,
            widths,
        ));
    }
    // The debug menu (F3) draws over everything, also while it closes.
    if debug.visible()
        && let Some((sheet, widths)) = menu_font.as_ref()
    {
        let w = *white.get_or_insert_with(|| {
            textures.push(Texture {
                rgba: &debug_menu::WHITE,
                size: [1, 1],
                texel_scale: 1.,
            });
            textures.len() - 1
        });
        // The menu, then its windows of their own, the front one last.
        for view in debug.views().filter(|v| v.visible()) {
            draws.extend(debug_menu::draws(view, w, *sheet, widths));
        }
    }
    if measured {
        // (Hidden with the rest by the debug menu's Hide the HUD.)
        if debug.hide_hud {
            parts = Default::default();
        }
        crate::mods::code::set_hud_parts(parts);
    }
    canvas.draw(image.id(), *scale, &draws, &textures);
    if let Some(c) = compare {
        c.frame(&draws, &textures, image, &mut commands);
    }
}

/// A HUD part's place on the mods' HUD canvas (x, y, width, height; 720
/// high, as `gauge_point`): the bounds of its drawn quads. None for one
/// that draws nothing.
fn part_rect(draws: &[Draw]) -> Option<[f32; 4]> {
    use visual::gauge::{CANVAS_HEIGHT, CANVAS_PAD, CANVAS_WIDTH};
    let mut low = [f32::MAX; 2];
    let mut high = [f32::MIN; 2];
    for d in draws {
        let Draw::Quads { quads, .. } = d else {
            continue;
        };
        for q in quads {
            // (A fully clear quad is a part's art not shown now.)
            if q.colors.iter().all(|c| c[3] <= 0.) {
                continue;
            }
            for [x, y] in q.corners {
                low = [low[0].min(x), low[1].min(y)];
                high = [high[0].max(x), high[1].max(y)];
            }
        }
    }
    (low[0] <= high[0]).then(|| {
        let kx = 1280. / CANVAS_WIDTH;
        let ky = 720. / CANVAS_HEIGHT;
        [
            (low[0] + CANVAS_PAD) * kx,
            low[1] * ky,
            (high[0] - low[0]) * kx,
            (high[1] - low[1]) * ky,
        ]
    })
}

/// The centre and radius of a party gauge's ring art (its gauge-sheet
/// quads) on the mods' HUD canvas (720 high; layout x 0 at
/// `640 - 4:3 half width`, as `hud_canvas` places it).
fn gauge_point(draws: &[Draw]) -> Option<[f32; 3]> {
    use visual::gauge::{CANVAS_HEIGHT, CANVAS_PAD, CANVAS_WIDTH};
    let mut low = [f32::MAX; 2];
    let mut high = [f32::MIN; 2];
    for d in draws {
        let Draw::Quads {
            quads, sheet: 0, ..
        } = d
        else {
            continue;
        };
        for q in quads {
            for [x, y] in q.corners {
                low = [low[0].min(x), low[1].min(y)];
                high = [high[0].max(x), high[1].max(y)];
            }
        }
    }
    (low[0] <= high[0]).then(|| {
        let kx = 1280. / CANVAS_WIDTH;
        let ky = 720. / CANVAS_HEIGHT;
        [
            ((low[0] + high[0]) / 2. + CANVAS_PAD) * kx,
            (low[1] + high[1]) / 2. * ky,
            (high[0] - low[0]) / 2. * kx,
        ]
    })
}
