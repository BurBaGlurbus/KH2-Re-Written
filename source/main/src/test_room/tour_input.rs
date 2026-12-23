//! What the unattended runs press in place of the pad. `simulate` asks
//! here once per tick and falls back to the pad when no tour drives that
//! part of the input; the order of the tours below is the order they win in.

use super::party_items_tour;
use super::room_camera::ride_tour_holds;
use super::room_input::{AUTOPLAY_TALK_END, autoplay_input};
use super::room_state::Game;
use super::{
    deck_tour, drive_tour, enemy_battle_tour, limit_form_tour, limit_tour, magic_tour, outfit,
    party_anim_tour, sephiroth, summon_tour,
};
use bevy::prelude::*;
use player::{Action, abilities, magic};
use visual::field_command_menu::{Buttons, CommandMenu};

/// The test-room autoplay's command menu presses: up at 7690 (back to
/// Attack for the Drive forms' combos) and down at 980.
pub const AUTOPLAY_MENU_UP: u64 = 7690;
pub const AUTOPLAY_MENU_DOWN: u64 = 980;

/// The command deck's presses this tick, and whether a tour works the menu
/// (then the stick, jump and the menu's up and down are the tour's too).
pub struct DeckPress {
    pub buttons: Buttons,
    pub scripted: bool,
}

/// The Drive, deck, summon and limit tours' deck presses (`KH2RW_TOUR_DRIVE`
/// works the deck while it opens a form, takes a limit or reverts).
pub fn deck(game: &mut Game, menu: Option<&CommandMenu>, tick: u64) -> DeckPress {
    let drive_buttons = drive_tour::press(game, menu);
    let buttons = if let Some(b) = drive_buttons {
        b
    } else if game.tours.deck {
        deck_tour::press(tick)
    } else if game.tours.summon {
        summon_tour::press(tick)
    } else if game.tours.limit {
        // While a limit offers a row and no reaction command, the tour walks
        // the cursor onto it.
        // While reaction commands keep coming the tour only presses Triangle;
        // the rows' commands are taken once none has been offered for a while.
        let running = game.limits.party_limit.as_ref().is_some_and(|r| {
            r.special_deck().is_some() || tick > r.last_reaction + limit_tour::REACTION_QUIET
        });
        if limit_tour::lock(tick) {
            game.input_queues.lock_queued = true;
        }
        let seek = game
            .limits
            .party_limit
            .as_ref()
            .is_some_and(|r| tick > r.last_reaction + limit_tour::REACTION_QUIET)
            && menu.is_some_and(|m| {
                let o = m.overridden;
                o.iter().any(|&b| b) && !o.get(m.cursor).copied().unwrap_or(false)
            });
        limit_tour::press(tick, running, seek)
    } else {
        Buttons::default()
    };
    let scripted =
        game.tours.deck || game.tours.limit || game.tours.summon || drive_buttons.is_some();
    DeckPress { buttons, scripted }
}

/// The command menu's up and down from a tour, or None for the pad's.
pub fn up_down(game: &Game, deck: &DeckPress, tick: u64) -> Option<(bool, bool)> {
    if deck.scripted {
        Some((deck.buttons.up, deck.buttons.down))
    } else if game.ability_tour.is_some()
        || game.tours.enemy
        || game.tours.enemy_battle
        || game.tours.sephiroth
        || game.tours.magic
    {
        Some((false, false))
    } else if game.unattended.autoplay.is_some() {
        let quiet = super::room_input::autoplay_quiet();
        Some((
            tick == AUTOPLAY_MENU_UP && !quiet,
            tick == AUTOPLAY_MENU_DOWN && !quiet,
        ))
    } else {
        None
    }
}

/// The stick, jump and decide from a tour, or None for the pad's.
pub fn field(game: &Game, deck: &DeckPress, tick: u64) -> Option<(Vec2, bool, bool)> {
    Some(if deck.scripted {
        (Vec2::ZERO, false, deck.buttons.decide)
    } else if game.tours.sephiroth {
        sephiroth::tour_input(game, tick)
    } else if game.tours.enemy_battle {
        // A ride tour stops the tour's attacks once it drops Sora, so only its
        // stick moves him.
        // `KH2RW_TOUR_RIDE_ATTACK=<n>` [tour aid]: once dropped, Sora
        // attacks every n ticks where he stands (an attack ray on the
        // ridden meshes).
        let ride_attack = super::room_camera::ride_tour_holds(tick)
            && visual::env::var("KH2RW_TOUR_RIDE_ATTACK")
                .and_then(|v| v.parse::<u64>().ok())
                .is_some_and(|n| n > 0 && tick.is_multiple_of(n));
        let attack = enemy_battle_tour::attack_pressed(tick)
            && !super::room_camera::ride_tour_holds(tick)
            || ride_attack;
        (Vec2::ZERO, false, attack)
    } else if game.tours.enemy {
        (Vec2::ZERO, false, false)
    } else if game.tours.party_anim {
        (party_anim_tour::stick(tick), false, false)
    } else if game.tours.place {
        (Vec2::ZERO, false, false)
    } else if game.outfit_tour.is_some() {
        (outfit::tour_stick(tick), false, false)
    } else if game.tours.magic {
        (
            Vec2::from_array(magic_tour::stick(tick, game.unattended.magic_shift)),
            magic_tour::jump(tick, game.unattended.magic_shift),
            magic_tour::attack(tick, game.unattended.magic_shift)
                // [Test] A duel's soak in a held form (`KH2RW_DUEL_FORM`)
                // attacks every 20 ticks: Wisdom Form's shots at the other.
                || game.versus
                    && tick.is_multiple_of(20)
                    && visual::env::is_set("KH2RW_DUEL_FORM")
                || game.tours.limit_form
                    && limit_form_tour::attack(
                        tick,
                        game.sora.player.action == Action::GuardRecoil,
                    ),
        )
    } else if let Some(tour) = &game.ability_tour {
        (
            Vec2::ZERO,
            tick == tour.close + 60,
            tour.attacks.contains(&tick),
        )
    } else if game.unattended.autoplay.is_some() {
        if game.unattended.autoplay_end == AUTOPLAY_TALK_END || game.tours.npc {
            // The talk room's and the townspeople's unattended runs stand still.
            (Vec2::ZERO, false, false)
        } else if game.sora.player.cycle_tuning.is_some() && super::story_fights::on() {
            if super::current_event::is_current(game) {
                (Vec2::ZERO, false, false)
            } else {
                let goal = cycle_goal_stick(game);
                let (side, swings) = super::story_fights::ride(game, tick);
                let stick = if goal == Vec2::ZERO {
                    Vec2::X * side
                } else {
                    goal
                };
                (stick, false, swings)
            }
        } else if game.sora.player.cycle_tuning.is_some()
            && visual::env::var("KH2RW_CYCLE_ATTACK") == Some("aim")
        {
            // `KH2RW_CYCLE_ATTACK=aim` [Test]: Cross while a rider is in
            // the swing's reach (enemy_battle.rs), and the autoplay's stick.
            let (mut stick, jump, _) = autoplay_input(tick);
            let side = CYCLE_AIM.swap(0, std::sync::atomic::Ordering::Relaxed);
            if side != 0 {
                stick.x = f32::from(side);
            }
            (stick, jump, side != 0)
        } else if let Some(every) = game
            .sora
            .player
            .cycle_tuning
            .and_then(|_| visual::env::var("KH2RW_CYCLE_ATTACK"))
            .and_then(|v| v.parse::<u64>().ok())
            .filter(|&n| n > 0)
        {
            // `KH2RW_CYCLE_ATTACK=<n>` [Test]: on the Light Cycle, Cross
            // every n ticks and the autoplay's stick.
            let (stick, jump, _) = autoplay_input(tick);
            (stick, jump, tick.is_multiple_of(every))
        } else if let Some((_, x)) = game
            .sora
            .player
            .cycle_tuning
            .and_then(|_| visual::env::var("KH2RW_CYCLE_LEAN"))
            .and_then(|v| {
                let (t, x) = v.split_once(':')?;
                Some((t.trim().parse::<u64>().ok()?, x.trim().parse::<f32>().ok()?))
            })
            .filter(|&(from, _)| tick >= from)
        {
            // `KH2RW_CYCLE_LEAN=<tick>:<x>` [Test]: on the Light Cycle, the
            // stick's x held at x from that tick (the cycle drifts sideways
            // into the track's walls).
            let (mut stick, jump, attack) = autoplay_input(tick);
            stick.x = x;
            (stick, jump, attack)
        } else if visual::env::is_set("KH2RW_CYCLE_TURN") {
            // `KH2RW_CYCLE_TURN` [Test] runs keep the stick centred and do
            // not jump: the autoplay's walk before the rider mounts (a kit
            // still on its way) turns him off the lane. Nothing is pressed
            // while an event is current: a press during the race's start
            // event ends the rider's start motion early.
            let (_, _, attack) = autoplay_input(tick);
            if super::current_event::is_current(game) {
                (Vec2::ZERO, false, false)
            } else {
                (cycle_goal_stick(game), false, attack)
            }
        } else if super::story_drive::enabled() {
            // The story drive's fights (`story_drive::attack`).
            let (stick, jump, attack) = autoplay_input(tick);
            (
                if super::story_drive::hold() {
                    Vec2::ZERO
                } else {
                    stick
                },
                jump || super::story_fights::jump(game, tick),
                attack || super::story_drive::attack(game, tick),
            )
        } else {
            autoplay_input(tick)
        }
    } else {
        return None;
    })
}

/// The tours' changes to the field before the command menu runs: the limit
/// tour's MP, stand-off and limit abilities, and the deck and summon tours'
/// summon charms.
pub fn setup(game: &mut Game, tick: u64) {
    // `KH2RW_TOUR_SORA_LEVEL=<n>` [Tour setup]: at tick 1 Sora takes the
    // EXP to level `n` (the level table's EXP, `prize_room::grant_exp`), so
    // a late fight is tried with a late-game Sora instead of the room's
    // level 1. Not a rule of the original.
    if tick == 1
        && let Some(want) =
            visual::env::var("KH2RW_TOUR_SORA_LEVEL").and_then(|v| v.parse::<u8>().ok())
    {
        let Game {
            enemy, sora, log, ..
        } = game;
        if let Some(battle) = enemy.as_mut()
            && let Some(row) = battle.sora_levels.get(usize::from(want.max(2)) - 2)
        {
            let need = row.exp.saturating_sub(battle.exp_total);
            if need > 0 {
                super::prize_room::grant_exp(battle, &mut sora.vitals, need, log, tick);
            }
        }
        let (level, strength) = (game.sora.vitals.level, game.sora.vitals.attacker.strength);
        game.event(serde_json::json!({"event":"tour_sora_level","tick":tick,
            "level":level,"strength":strength}));
    }
    // `KH2RW_TOUR_SORA_HP=<n>` [Tour setup]: at tick 1 Sora's maximum and
    // current HP become `n`. Levels give no HP in KH2 (the bonuses do), so a
    // late fight tried with the room's Sora has 20 HP however high his
    // level. Not a rule of the original.
    if tick == 1
        && let Some(hp) = visual::env::var("KH2RW_TOUR_SORA_HP").and_then(|v| v.parse::<i32>().ok())
    {
        let v = &mut game.sora.vitals;
        v.target.max_hp = hp.max(1);
        v.hp = v.target.max_hp;
        game.event(serde_json::json!({"event":"tour_sora_hp","tick":tick,"hp":hp}));
    }
    // The limit tour: full MP before each limit, and Trinity Limit.
    if game.tours.limit {
        if limit_tour::refill(tick) {
            game.sora.player.mp.cur = game.sora.player.mp.max;
            game.sora.player.mp.remaining = 0.;
            game.sora.player.mp.total = 0.;
            game.sora.player.mp_charging = false;
            // [Tour setup] Sora stands STAND_OFF units in front of the
            // Shadow, facing it, as a player would walk up before a limit.
            if let Some(rt) = game.enemy.as_ref() {
                let e = rt.enemy.position;
                game.sora.player.position = [e[0], e[1], e[2] + limit_tour::STAND_OFF];
                game.sora.player.yaw = std::f32::consts::PI;
            }
        }
        if tick == 1
            && let Some(&bit) = game
                .limits
                .second_deck
                .as_ref()
                .and_then(|d| d.ability_bits.get(&limit_tour::TRINITY_ABILITY))
        {
            game.sora.player.abilities.set(bit);
        }
        // [Tour setup] Donald and Goofy hold their limits' abilities: the
        // Limit list tests each row on its first participant's own block.
        if tick == 1
            && let Some(d) = game.limits.second_deck.as_ref()
        {
            let held = d.limit_bits();
            for m in &mut game.party {
                for &(character, bit) in &held {
                    if character == m.kind.character {
                        m.abilities.set(bit);
                    }
                }
            }
        }
    }
    // The deck and summon tours own the summon charms.
    if (game.tours.deck || game.tours.summon)
        && tick == 1
        && let Some(it) = game.items.as_mut()
    {
        for c in deck_tour::CHARMS {
            it.stock.insert(c, 1);
        }
    }
}

/// The tours' and the autoplay's spells and items this tick, over the
/// player's (`cast`, `menu_item`), and the Magic tour's ability switches.
/// `layer_on` is the room extension's hook: a layer's run casts nothing.
pub fn casts(
    game: &mut Game,
    tick: u64,
    (mut cast, mut menu_item): (Option<u8>, Option<usize>),
    layer_on: fn(&Game) -> bool,
) -> (Option<u8>, Option<usize>) {
    if game.tours.magic {
        // The Magic Lock-On probes switch the ability the tick before.
        match magic_tour::lock_on(tick, game.unattended.magic_shift) {
            Some(true) => game
                .sora
                .player
                .abilities
                .set(abilities::bit::MAGIC_LOCK_ON),
            Some(false) => game
                .sora
                .player
                .abilities
                .clear(abilities::bit::MAGIC_LOCK_ON),
            None => {}
        }
        cast = magic_tour::cast(tick, game.unattended.magic_shift);
        if magic_tour::chain(tick, game.unattended.magic_shift) {
            game.sora.player.abilities.set(abilities::bit::COMBO_MASTER);
        }
        game.party_state.cure_target = magic_tour::cure_target(tick, game.unattended.magic_shift);
    }
    if game.tours.enemy_battle {
        cast = cast.or_else(|| enemy_battle_tour::cast(tick).filter(|_| !ride_tour_holds(tick)));
    }
    if game.unattended.autoplay.is_some()
        && !game.tours.enemy_battle
        && !game.tours.sephiroth
        && !game.tours.magic
        && game.ability_tour.is_none()
        && game.unattended.autoplay_end != AUTOPLAY_TALK_END
        && !layer_on(game)
        && !super::room_input::autoplay_quiet()
    {
        cast = match tick {
            700 => Some(magic::FIRE),
            800 => Some(magic::BLIZZARD),
            900 => Some(magic::THUNDER),
            1000 => Some(magic::MAGNET),
            1100 => Some(magic::REFLECT),
            1250 => Some(magic::CURE),
            _ => None,
        };
    }
    if game.unattended.autoplay.is_some()
        && !game.tours.enemy_battle
        && !game.tours.sephiroth
        && !game.tours.magic
        && game.ability_tour.is_none()
        && game.unattended.autoplay_end != AUTOPLAY_TALK_END
        && !layer_on(game)
    {
        // The unattended run uses the Potion and the Ether.
        menu_item = match tick {
            1400 => Some(0),
            1460 => Some(1),
            _ => menu_item,
        };
    }
    if super::story_fights::on() {
        (cast, menu_item) = super::story_fights::heal(game, tick);
    }
    if game.tours.party_items {
        // [Tour setup] Sora's slots hold the three items before each use.
        if party_items_tour::use_slot(tick + 1).is_some()
            && let Some(rt) = game.items.as_mut()
        {
            rt.slots = party_items_tour::SLOTS.to_vec();
        }
        if let Some(k) = party_items_tour::wear(tick) {
            for (i, m) in game.party.iter_mut().enumerate() {
                m.hp = m.max_hp / 3;
                m.mp.cur = 0;
                if k == 2 && i == 1 {
                    m.hp = 0;
                    m.follower.ko(m.kind.ko_time);
                }
            }
        }
        menu_item = party_items_tour::use_slot(tick).or(menu_item);
    }
    (cast, menu_item)
}

/// `KH2RW_CYCLE_GOAL=<x>:<z>` [Test]: on the Light Cycle, while the room
/// point (x, z) lies ahead within 8000 units and within 1500 to a side, the
/// stick leans toward it (a goal zone narrower than the lane). Not a rule of
/// the original.
fn cycle_goal_stick(game: &Game) -> Vec2 {
    let goal = visual::env::var("KH2RW_CYCLE_GOAL").or(super::story_fights::gate());
    let goal = goal.and_then(|v| {
        let (x, z) = v.split_once(':')?;
        Some(Vec3::new(
            x.trim().parse().ok()?,
            0.,
            z.trim().parse().ok()?,
        ))
    });
    let Some(goal) = goal.filter(|_| game.sora.player.cycle_tuning.is_some()) else {
        return Vec2::ZERO;
    };
    let p = Vec3::from_array(game.sora.player.position) * Vec3::new(1., 0., 1.);
    // Local +x is Sora's left; the stick's -x leans left.
    let l = Quat::from_rotation_y(game.sora.player.yaw).inverse() * (goal - p);
    if l.z <= 0. || l.z > 8000. || l.x.abs() > 1500. || l.x.abs() < 40. {
        return Vec2::ZERO;
    }
    Vec2::new(-(l.x / 300.).clamp(-1., 1.), 0.)
}

/// [Test] A rider is in the Light Cycle swing's reach this tick
/// (`KH2RW_CYCLE_ATTACK=aim`).
/// The side to swing to: 1 right, -1 left (the stick's x), 0 none.
static CYCLE_AIM: std::sync::atomic::AtomicI8 = std::sync::atomic::AtomicI8::new(0);

pub fn aim_cycle_swing(side: i8) {
    CYCLE_AIM.store(side, std::sync::atomic::Ordering::Relaxed);
}
