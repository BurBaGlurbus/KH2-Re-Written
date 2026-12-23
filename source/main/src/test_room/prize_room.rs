//! What a kill gives in the test room: EXP and level-ups (FUN_140410af0,
//! FUN_1403ecf30), the prizes scattered on the ground (FUN_1403dc170) and
//! their pickup effects (FUN_1403dca50).
use super::fighter::{Fighter, Vitals};
use super::room_area::RoomWorld;
use super::room_enemy::EnemyRuntime;
use super::room_state::Game;
use super::{game_save, party_room, spell_fx};
use bevy::prelude::*;
use player::enemy_prizes::{self, Orb};
use player::{Player, World, abilities, combat, shadow};

/// The owner the prize heal effect (system element 6) runs under, so its
/// release ends only it.
pub const HEAL_OWNER: u8 = 0xf7;
/// [I] A dropped box against the map's walls.
const BOX_RADIUS: f32 = 30.;

/// FUN_1403f8310's signal: the leader lost this many presents.
const PRESENTS_LOST: i32 = 0x50;
/// FUN_1403f8770's signal: the leader took a present.
const PRESENT_TAKEN: i32 = 0x51;

/// `n` present boxes fall from `at` (FUN_1403f8310: FUN_1403df930(0x883,
/// place, 0) each), to land and wait for Sora as item boxes do.
pub fn drop_presents(rt: &mut EnemyRuntime, n: i32, at: [f32; 3]) {
    for _ in 0..n.max(0) {
        let id = rt.next_drop;
        rt.next_drop += 1;
        let r = [(); 4].map(|_| rt.rng.range(0., 1.));
        rt.drops.push(enemy_prizes::ItemDrop::present(id, at, r));
    }
}

/// One line of the unattended log.
pub fn log_event(log: &mut Option<std::fs::File>, record: serde_json::Value) {
    crate::event_log::write_to(log, &record);
}

/// The unattended `--prize-tour`: one prize of every kind lands in a ring
/// round Sora (tick 20), the HP, MP and Drive ones are then moved onto him
/// (tick 140) to show the pickup and the heal effect.
pub const CAPTURES: [u64; 8] = [70, 110, 150, 160, 175, 190, 220, 260];
pub const END: u64 = 300;

/// The `--badge-tour`: a box lands on Sora at tick 20 (the item is picked
/// up at once), START opens the camp at tick 100 (the Items row shows
/// NEW!), DECIDE enters Items at 180 (the Stock row's badge).
pub fn badge_tour(
    inventory: &super::ability_inventory::Inventory,
) -> super::ability_inventory::Tour {
    super::ability_inventory::Tour {
        inputs: vec![(100, 2), (180, 4)],
        captures: vec![150, 230],
        close: 10_000,
        end: 260,
        expected_slots: inventory.slots.clone(),
        attacks: Vec::new(),
    }
}

pub fn tour(game: &mut Game) {
    let tick = game.tick;
    let Game {
        sora: Fighter { player, .. },
        enemy,
        world,
        party,
        log,
        ..
    } = game;
    let Some(rt) = enemy.as_mut() else { return };
    let at = player.position;
    // An HP prize at Donald's feet: he collects it and wears the effect.
    if tick == 200
        && let Some(m) = party.first()
    {
        let mut orb = Orb::spawn(0, m.follower.position, [0.5, 0.5, 0.5]);
        orb.landed = true;
        rt.orbs.push(orb);
    }
    if game.tours.badge {
        if tick == 20 {
            let id = rt.next_drop;
            rt.next_drop += 1;
            if let Some(s) = enemy_prizes::box_style(0) {
                rt.drops.push(enemy_prizes::ItemDrop::spawn(
                    id,
                    280,
                    s,
                    [at[0], at[1] + 5., at[2]],
                    [0.5; 4],
                ));
            }
        }
        return;
    }
    if tick == 20 {
        for kind in 0..9u8 {
            let angle = (kind as f32 - 4.) * 0.35;
            let (x, z) = (at[0] + 260. * angle.sin(), at[2] + 260. * angle.cos());
            let floor = world.floor(x, z, at[1] + 30.).unwrap_or(at[1]);
            rt.orbs
                .push(Orb::spawn(kind, [x, floor + 20., z], [0.5, 0.5, 0.5]));
        }
    }
    if tick == 20 {
        // One item box of each colour, three on the ground in front.
        for (i, style) in [0u8, 4, 8, 11].into_iter().enumerate() {
            let (x, z) = (at[0] - 120. + 80. * i as f32, at[2] + 330.);
            let floor = world.floor(x, z, at[1] + 30.).unwrap_or(at[1]);
            let id = rt.next_drop;
            rt.next_drop += 1;
            if let Some(s) = enemy_prizes::box_style(style) {
                rt.drops.push(enemy_prizes::ItemDrop::spawn(
                    id,
                    280,
                    s,
                    [x, floor + 20., z],
                    [0.3 * i as f32, 0.5, 0.5, 0.5],
                ));
            }
        }
    }
    // A box thrown at the nearest wall, which stops it.
    if tick == 30 {
        let from = [at[0], at[1] + 40., at[2]];
        let wall = (0..16)
            .filter_map(|k| {
                let a = k as f32 * std::f32::consts::TAU / 16.;
                let (s, c) = a.sin_cos();
                let to = [from[0] + 1500. * s, from[1], from[2] + 1500. * c];
                let hit = world.line_hit(from, to)?;
                Some((Vec3::from(hit).distance(Vec3::from(from)), s, c, hit))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let (Some((_, s, c, hit)), Some(style)) = (wall, enemy_prizes::box_style(0)) {
            let id = rt.next_drop;
            rt.next_drop += 1;
            let at = [hit[0] - 120. * s, hit[1] + 40., hit[2] - 120. * c];
            let mut d = enemy_prizes::ItemDrop::spawn(id, 280, style, at, [0.5; 4]);
            d.velocity = [6. * s, 15., 6. * c];
            log_event(
                log,
                serde_json::json!({"event":"box_thrown","tick":tick,"id":id,"wall":hit,"from":at}),
            );
            rt.drops.push(d);
        }
    }
    if tick == 135 {
        let boxes: Vec<_> = rt
            .drops
            .iter()
            .map(|d| (d.id, d.rested, d.position))
            .collect();
        log_event(
            log,
            serde_json::json!({"event":"boxes","tick":tick,"boxes":boxes}),
        );
    }
    if tick == 140 {
        for orb in rt
            .orbs
            .iter_mut()
            .filter(|o| enemy_prizes::heal_ticks(o.kind) > 0.)
        {
            orb.position = [at[0] + 40., at[1], at[2]];
            orb.landed = true;
        }
        // The first box beside him, to show its flight and name window.
        if let Some(d) = rt.drops.first_mut() {
            d.position = [at[0] + 90., at[1], at[2]];
            d.collectable = true;
            d.rested = true;
        }
    }
}

pub fn tick(game: &mut Game, tick: u64) {
    let Game {
        sora: Fighter { player, vitals, .. },
        hit_state: crate::test_room::room_state::HitState { defeated_keys, .. },
        fx_state:
            crate::test_room::room_state::FxState {
                fx_queue,
                fx_release,
                fx_calls,
                ..
            },
        enemy,
        magic,
        world,
        log,
        party_state: crate::test_room::room_state::PartyState { prize_drain, .. },
        sound_requests: crate::test_room::room_state::SoundRequests { sound_at, .. },
        unattended: crate::test_room::room_state::Unattended { autoplay, .. },
        drive,
        items,
        save,
        treasure: super::room_state::Treasure { treasure_items, .. },
        party,
        mission,
        world_signals,
        ..
    } = game;
    let drained = std::mem::take(prize_drain);
    let status_drain = mission.as_ref().is_some_and(|m| m.prize_drain());
    let body_lift = magic.as_ref().map_or(85., |m| m.src.body_lift);
    let system = drive.as_ref().and_then(|d| d.src.system_pax.clone());
    // The Drive form Sora is in (0 without one).
    let form = drive.as_ref().filter(|d| d.active).map_or(0, |d| d.form);
    let Some(rt) = enemy.as_mut() else { return };
    if autoplay.is_some() && tick == 1 && !save.loaded {
        // The unattended run starts two EXP short of level 2.
        rt.exp_total = 38;
    }
    let dead = rt.enemy.current_act() == Some(shadow::ActKind::Dead);
    if dead && !rt.was_dead {
        let styles = items.as_ref().map(|i| &i.src.box_styles);
        let rates = party_room::prize_rates(&player.abilities, party);
        kill(player, vitals, rt, world, styles, rates, log, tick);
        // FUN_1403e8780: Wisdom counts Heartless, Final Nobodies.
        if let Some(d) = drive.as_mut() {
            d.pending_exp += player::forms::kill_exp(form, d.enemy_character);
            defeated_keys.push(d.enemy_character);
        }
    }
    rt.was_dead = dead;
    // FUN_1403f8310(sora, 1) for each blow he took: one present (if he
    // has one) falls from him, and the leader's signal 0x50 says how many.
    let mut presents_taken = 0;
    if let Ok(mut t) = super::enemy_script::fighters_teamwork().lock() {
        for _ in 0..std::mem::take(&mut t.presents.blows) {
            let n = t.presents.player.min(1);
            if n > 0 {
                let at = player.position;
                drop_presents(rt, n, [at[0], at[1] + 20., at[2]]);
            }
            t.presents.player -= n.max(0);
            world_signals.mission_signals.push((PRESENTS_LOST, n));
            log_event(
                log,
                serde_json::json!({"event":"presents_lost","tick":tick,"count":n,
                    "left":t.presents.player}),
            );
        }
    }
    // The item boxes fall, bounce and rest; Sora in range takes one
    // (FUN_1403f7df0 → FUN_1403f8770 adds the item), it flies to his middle
    // and its name shows as it arrives (FUN_1403f8590 → FUN_1401595d0). A full
    // stock adds nothing and the box still flies.
    let body = player.position;
    let anchor = [body[0], body[1] + body_lift, body[2]];
    rt.drops.retain_mut(|drop| {
        if drop.flight.is_some() {
            if !player.dead() && drop.fly(anchor) {
                return true;
            }
            if !drop.is_present() {
                treasure_items.push(drop.item);
            }
            return false;
        }
        let floor = world
            .floor(drop.position[0], drop.position[2], drop.position[1] + 30.)
            .unwrap_or(0.);
        let before = drop.position;
        if let Some(id) = drop.tick(floor) {
            // FUN_1403f88c0 → FUN_1401de150: at the box.
            sound_at.push((id, "box_bounce", drop.position));
        }
        // [I] The map's walls stop it, as its object's map body does; the
        // radius is the box's own size.
        let (dx, dz) = (drop.position[0] - before[0], drop.position[2] - before[2]);
        let moved = dx.hypot(dz);
        if moved > 1e-3 {
            let (s, c) = (dx / moved, dz / moved);
            let y = before[1] + BOX_RADIUS;
            let from = [before[0], y, before[2]];
            let to = [
                drop.position[0] + s * BOX_RADIUS,
                y,
                drop.position[2] + c * BOX_RADIUS,
            ];
            if let Some(hit) = world.line_hit(from, to) {
                drop.position[0] = hit[0] - s * BOX_RADIUS;
                drop.position[2] = hit[2] - c * BOX_RADIUS;
                drop.velocity[0] = 0.;
                drop.velocity[2] = 0.;
                log_event(
                    log,
                    serde_json::json!({"event":"box_wall","tick":tick,"id":drop.id,"at":hit}),
                );
            }
        }
        // FUN_1403f7df0: with the status drain a box Sora may take is his
        // wherever it lies.
        let take =
            !player.dead() && (drop.collected_by(body) || (status_drain && drop.collectable));
        if take && drop.is_present() {
            // FUN_1403f8770 for 0x883: the leader's signal 0x51 with 1, then
            // his count (+0xd20) up.
            presents_taken += 1;
            drop.take_off(anchor);
            sound_at.push((enemy_prizes::BOX_FLY_SOUND, "box_fly", drop.position));
        } else if take {
            if let Some(i) = items.as_mut() {
                i.give(drop.item);
            }
            game_save::note_obtained(&mut save.base, &save.items, drop.item);
            crate::mods::code::note(
                code_mods::frame::event::ITEM_OBTAINED,
                i32::from(drop.item),
                1,
            );
            drop.take_off(anchor);
            // FUN_1403f8a10 → FUN_1401de150.
            sound_at.push((enemy_prizes::BOX_FLY_SOUND, "box_fly", drop.position));
            log_event(
                log,
                serde_json::json!({"event":"item_pickup","tick":tick,"item":drop.item,
                    "slots":items.as_ref().map(|i| i.slots.clone()),
                    "stock":items.as_ref().and_then(|i| i.stock.get(&drop.item).copied())}),
            );
        }
        true
    });
    if presents_taken > 0
        && let Ok(mut t) = super::enemy_script::fighters_teamwork().lock()
    {
        for _ in 0..presents_taken {
            world_signals.mission_signals.push((PRESENT_TAKEN, 1));
            t.presents.player += 1;
        }
        log_event(
            log,
            serde_json::json!({"event":"presents_taken","tick":tick,"count":presents_taken,
                "held":t.presents.player}),
        );
    }
    // A collected prize flies into its collector's middle, read live
    // (FUN_1404130a0), and goes when its time is up or the collector is
    // gone. [I] A member's middle is Sora's lift above where it stands.
    let member_anchor = |m: &party_room::MemberRt| {
        let p = m.follower.position;
        [p[0], p[1] + body_lift, p[2]]
    };
    rt.orbs.retain_mut(|orb| {
        let Some(f) = orb.flight else { return true };
        let to = match f.by {
            0 => Some(anchor),
            k => party.get(k as usize - 1).map(member_anchor),
        };
        to.is_some_and(|to| orb.fly(to))
    });
    // The prizes fall and wait to be collected.
    let at = player.position;
    let draw = player.abilities.draw;
    let mut collected = Vec::new();
    for (i, orb) in rt.orbs.iter_mut().enumerate() {
        let floor = world
            .floor(orb.position[0], orb.position[2], orb.position[1] + 30.)
            .unwrap_or(0.);
        if let Some(id) = orb.tick(floor) {
            // FUN_1404132d0 → FUN_1401de150: at the prize.
            sound_at.push((id, "prize_bounce", orb.position));
        }
        // A dead Sora collects nothing (FUN_1403dc500: 0x9b8 bit 2), and
        // the leader in Antiform passes over HP prizes, kinds 0 and 1
        // (FUN_1403dbea0: +0xde0 == 6 skips kinds below 2); they stay.
        let refused = form == player::forms::ANTI && orb.kind < 2;
        // FUN_1403dc0d0 (Aladdin's limit): every prize that has started
        // to fall goes to Sora, wherever it lies.
        let taken = orb.collected_by(at, draw) || (drained && orb.falling());
        // FUN_1403dbea0: with the status drain (FUN_1403abd40) every prize
        // goes to Sora at once, before his own tests [I: from when the prize
        // starts to fall, as its take step is reached].
        if (status_drain && orb.falling()) || (!player.dead() && !refused && taken) {
            collected.push((i, None));
            continue;
        }
        // FUN_1403dbea0: then Donald and Goofy, by the same range from where
        // each stands; the first in range collects, and they pass over Drive
        // prizes. The prize acts on the collector only.
        if orb.kind < 7
            && let Some(k) = party
                .iter()
                .position(|m| !m.down() && orb.collected_by(m.follower.position, m.abilities.draw))
        {
            collected.push((i, Some(k)));
        }
    }
    // The members' heal effects run down as Sora's does.
    for (k, m) in party.iter_mut().enumerate() {
        if m.heal_ticks > 0. {
            m.heal_ticks -= 1.;
            if m.heal_ticks <= 0. {
                m.heal_ticks = 0.;
                fx_calls.push(spell_fx::Call {
                    pax: None,
                    fx: player::magic::Fx::LoopEnd(party_room::heal_fx(k)),
                });
            }
        }
    }
    // FUN_1403d4cc0: the heal effect's time runs down every frame; at zero
    // its handle is released (FUN_1402be8f0, the looping element drains)
    // and forgotten.
    if rt.heal_ticks > 0. {
        rt.heal_ticks -= 1.;
        if rt.heal_ticks <= 0. {
            rt.heal_ticks = 0.;
            fx_release.push(HEAL_OWNER);
        }
    }
    for (i, member) in collected.into_iter().rev() {
        // FUN_1403dbea0 → FUN_140413650: the prize takes off toward the
        // collector, its pickup sound plays at the collector's middle, and
        // the prize acts at once (FUN_1403dca50).
        let to = match member.and_then(|k| party.get(k)) {
            Some(m) => member_anchor(m),
            None => anchor,
        };
        rt.orbs[i].take_off(to, member.map_or(0, |k| k as u8 + 1));
        let orb = rt.orbs[i];
        crate::mods::code::note(
            code_mods::frame::event::PRIZE_TAKEN,
            i32::from(orb.kind),
            member.map_or(0, |k| k as i32 + 1),
        );
        let e = enemy_prizes::effect(orb.kind);
        if let Some(m) = member.and_then(|k| party.get_mut(k).map(|m| (k, m))) {
            let (k, m) = m;
            // FUN_1403d7bd0 has no member test: element 6 on that member, a
            // repeat only raising its time.
            let heal = enemy_prizes::heal_ticks(orb.kind);
            if heal > 0. {
                if m.heal_ticks <= 0. {
                    fx_calls.push(spell_fx::Call {
                        pax: system.clone(),
                        fx: player::magic::Fx::Start {
                            key: party_room::heal_fx(k),
                            id: 6,
                            bound: Some(player::magic::Anchor::Party(k + 1)),
                            at: None,
                        },
                    });
                }
                m.heal_ticks = m.heal_ticks.max(heal);
            }
            sound_at.push((enemy_prizes::sounds(orb.kind).1, "prize_pickup", to));
            if e.hp > 0 {
                m.hp = (m.hp + e.hp).min(m.max_hp);
            }
            if e.mp > 0 {
                m.mp.add(e.mp);
            }
            rt.munny += e.munny as u32;
            // FUN_1403dca50 → FUN_14017b650: the munny window.
            if e.munny > 0 {
                rt.munny_pickups.push(e.munny as u32);
            }
            log_event(
                log,
                serde_json::json!({"event":"prize","tick":tick,"kind":orb.kind,"member":k,"hp":m.hp}),
            );
            continue;
        }
        // FUN_1403dca50 → FUN_1403d7bd0: HP, MP and Drive prizes start the
        // heal effect (system element 6) unless it still plays, which only
        // extends its time.
        let heal = enemy_prizes::heal_ticks(orb.kind);
        if heal > 0. {
            if rt.heal_ticks <= 0.
                && let Some(pax) = system.clone()
            {
                fx_queue.push(super::drive_fx::Placed {
                    req: super::drive_fx::FxRequest {
                        pax,
                        id: 6,
                        owner: HEAL_OWNER,
                    },
                    anchor: super::drive_fx::Anchor::Sora,
                });
            }
            rt.heal_ticks = rt.heal_ticks.max(heal);
        }
        // FUN_140413650: the descriptor's pickup sound (FUN_1401de150).
        sound_at.push((enemy_prizes::sounds(orb.kind).1, "prize_pickup", to));
        if e.hp > 0 {
            vitals.hp = (vitals.hp + e.hp).min(vitals.target.max_hp);
        }
        if e.mp > 0 {
            player.mp.add(e.mp);
        }
        if e.drive > 0 {
            let (charging, boost) = (player.mp_charging, player.abilities.drive_boost);
            let rate = player.drive.rate;
            player.drive.gain(e.drive as f32, charging, boost, rate);
            // FUN_1403e8760: Master Form EXP is the orb's drive value.
            if form == player::forms::MASTER
                && let Some(d) = drive.as_mut()
            {
                d.pending_exp += e.drive as i32;
            }
        }
        rt.munny += e.munny as u32;
        if e.munny > 0 {
            rt.munny_pickups.push(e.munny as u32);
        }
        log_event(
            log,
            serde_json::json!({"event":"prize","tick":tick,"kind":orb.kind,
                "hp":vitals.hp,"mp":player.mp.cur,"drive":player.drive.level,
                "drive_partial":player.drive.partial,"munny":rt.munny}),
        );
    }
}

/// The kill (FUN_140410af0): EXP, level-ups, then the prize scatter.
#[allow(clippy::too_many_arguments)]
fn kill(
    player: &mut Player,
    vitals: &mut Vitals,
    rt: &mut EnemyRuntime,
    world: &RoomWorld,
    styles: Option<&std::collections::HashMap<u16, u8>>,
    rates: player::enemy_prizes::PartyRates,
    log: &mut Option<std::fs::File>,
    tick: u64,
) {
    let (enemy_exp, level_exp) = rt.exp_rule;
    let critical = rt.difficulty == combat::Difficulty::Critical;
    let low = vitals.hp * 2 <= vitals.target.max_hp;
    let boost = low.then_some(player.abilities.experience_boost as u32);
    let exp = enemy_prizes::kill_exp(enemy_exp, level_exp, critical, boost);
    // FUN_1403ed110: No Experience (ability bit 116) takes the kill's EXP.
    if !player.abilities.has(abilities::bit::NO_EXPERIENCE) {
        // [Rewrite debug] The debug menu's EXP rate (100 % by default).
        let exp = player::debug_config::scale_u32(exp, &player::debug_config::EXP_RATE);
        let to_next = grant_exp(rt, vitals, exp, log, tick);
        // FUN_14017ca70 at the enemy's point (FUN_1403b58c0: its TARGET
        // shape [I: the kind 0x11 point], else its position).
        if exp > 0 && to_next > 0 {
            let at = super::enemy_targets(rt)
                .first()
                .map_or(Vec3::from_array(rt.enemy.position), |t| {
                    Vec3::from_array(t.centre)
                });
            rt.exp_popups.push((at, exp, to_next));
        }
    }
    // FUN_1403dc170: counts scaled by Jackpot, munny converted by Drive
    // Converter, three item rolls with Lucky Lucky: the whole party's.
    let jackpot = rates.jackpot;
    let converter = rates.converter;
    let at = rt.enemy.position;
    let floor = world
        .floor(at[0], at[2], at[1] + 30.)
        .unwrap_or(at[1].max(0.));
    for (kind, n) in enemy_prizes::drops(&rt.prize.counts, jackpot, converter) {
        for _ in 0..n {
            let r = [
                rt.rng.range(0., 1.),
                rt.rng.range(0., 1.),
                rt.rng.range(0., 1.),
            ];
            rt.orbs
                .push(Orb::spawn(kind, [at[0], floor.max(at[1]) + 20., at[2]], r));
        }
    }
    let luck = rates.lucky;
    for (item, chance) in rt.prize.items {
        if item != 0 && rt.rng.range(0., 100.) < chance as f32 * luck {
            log_event(
                log,
                serde_json::json!({"event":"item_drop","tick":tick,"item":item}),
            );
            // FUN_1403f8170: the item's treasure box, at the kill.
            if let Some(style) = styles
                .and_then(|s| s.get(&item))
                .and_then(|&s| enemy_prizes::box_style(s))
            {
                let id = rt.next_drop;
                rt.next_drop += 1;
                let r = [(); 4].map(|_| rt.rng.range(0., 1.));
                rt.drops.push(enemy_prizes::ItemDrop::spawn(
                    id,
                    item,
                    style,
                    [at[0], floor.max(at[1]) + 20., at[2]],
                    r,
                ));
            }
        }
    }
}

/// EXP into Sora's total, then each level gained (FUN_140410af0's level
/// loop). The debug menu's level-up uses it too. Returns the EXP Sora
/// still needs for his next level, 0 past level 98 (FUN_1403a14b0).
pub fn grant_exp(
    rt: &mut EnemyRuntime,
    vitals: &mut Vitals,
    exp: u32,
    log: &mut Option<std::fs::File>,
    tick: u64,
) -> u32 {
    if exp == 0 {
        return to_next(rt, vitals.level);
    }
    rt.exp_total = (rt.exp_total + exp).min(9_999_999);
    let before = vitals.level;
    let levels = &rt.sora_levels;
    let after = enemy_prizes::level_for(rt.exp_total, before, |l| {
        levels.get(l as usize - 1).map(|r| r.exp)
    });
    for l in before + 1..=after {
        // Each level's row sets Strength, Magic, Defence and AP; the
        // room's equipment bonuses stay on top.
        let (old, new) = (levels[l as usize - 2], levels[l as usize - 1]);
        // The level's panel (FUN_1403ed7d0): the raised stats, then the
        // growth ability of the record's column (+0xe).
        let column = usize::from(vitals.growth_column.min(2));
        let critical = rt.difficulty == combat::Difficulty::Critical;
        rt.panels.push(super::level_growth::Panel {
            kind: visual::level_up::Kind::Level,
            character: 0,
            name: 1,
            level: l,
            lines: super::level_growth::level_lines(&old, &new, critical, column),
        });
        rt.level_effect = true;
        vitals.attacker.strength += new.strength as i32 - old.strength as i32;
        vitals.attacker.magic += new.magic as i32 - old.magic as i32;
        vitals.target.defense += new.defense as i32 - old.defense as i32;
        let learned = new.abilities[column];
        if learned != 0 {
            rt.learned.push(learned);
        }
        log_event(
            log,
            serde_json::json!({"event":"level_up","tick":tick,"level":l,
                "strength":vitals.attacker.strength,"magic":vitals.attacker.magic,
                "defense":vitals.target.defense,"learned":learned}),
        );
    }
    if after != before {
        vitals.level = after;
        rt.numbers_dirty = true;
    }
    log_event(
        log,
        serde_json::json!({"event":"exp","tick":tick,"gain":exp,"total":rt.exp_total,
            "level":vitals.level}),
    );
    to_next(rt, vitals.level)
}

/// FUN_1403a14b0: the level's threshold less the total, none past 98.
fn to_next(rt: &EnemyRuntime, level: u8) -> u32 {
    if level > 98 {
        return 0;
    }
    rt.sora_levels
        .get((level as usize).saturating_sub(1))
        .map_or(0, |r| r.exp.saturating_sub(rt.exp_total))
}
