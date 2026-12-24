//! Sora's fixed-tick simulation (`simulate`) and the movement constants it
//! shares with the party.

use super::camp_menu::CampRes;
use super::extension::hooks;
use super::room_area::{
    AreaRes, RoomWorld, Transition, from_world, start_area_job, start_area_job_with, to_world,
};
use super::room_camera::{
    camera_input, first_person_allowed, follow_hang, hang_point, log_zoom_lock, ride_tour_holds,
    tour_hang, tour_ride, tour_zoom, zoom_action,
};
use super::room_effects::{sora_dust, start_map_effects};
use super::room_enemy::combat_tick;
use super::room_input::AUTOPLAY_GUARDS;
use super::room_music::battle_target;
use super::room_sound::{
    SE_CLOSE, SE_CURSOR, SE_DECK, SE_LOCK, SE_OPEN, SE_UNLOCK, sora_sounds, sora_vibration,
};
use super::room_state::{CameraRig, FadeRamp, Game, Hud};
use super::tour_input;
use super::{
    Stage, boss, carpet_room, current_event, drive_room, enemy_battle, enemy_battle_tour,
    enemy_gallery, enemy_target, extension, game_save, item_room, light_cycle_race,
    limit_form_tour, limit_tour, magic_room, magic_tour, mickey, mickey_deck, minigame_room,
    move_runner, object_deck, party_anim_tour, party_hit_tour, party_limit, party_room, pooh_room,
    prize_room, reaction_command, rival, second_deck, shortcut_menu, skateboard_room, sora_capture,
    spell_fx, story_events, summon, summon_tour, wall_hit,
};
use crate::area;
use bevy::prelude::*;
use data::object_effect;
use player::{Action, Input, abilities, actor_physics, follow_camera, magic, shadow};
use visual::fade::Fade;
use visual::field_command_menu::{Decision, Item};
use visual::{controller, field_command_menu, input};

/// Guard (PTYA 0x0b), its success recoil (guard-01) and the recoil of a
/// swing that met the map (FUN_1403d4650).
pub const SORA_GUARD: [u16; 3] = [173, 42, player::WALL_RECOIL_GROUND];

/// Public MotionSet names for the locomotion IDs used here.
pub const LOCOMOTION: [(&str, u16); 6] = [
    ("IDLE", 0),
    ("WALK", 1),
    ("RUN", 2),
    ("JUMP", 3),
    ("FALL", 4),
    ("LAND", 5),
];

/// Test-room choices, recorded in the startup log.
pub const STEP_HEIGHT: f32 = 24.;
/// The signal the lock manager raises as a lock engages (FUN_1403dd650).
const LOCK_ON: i32 = 0x9e;

/// Run at stick magnitude 0.8 (DAT_140585c7c).
pub const WALK_THRESHOLD: f32 = actor_physics::RUN_MAGNITUDE;

pub const BODY_RADIUS: f32 = 30.;

pub const BODY_HEIGHT: f32 = 140.;

pub const FLOOR_MIN_NORMAL_Y: f32 = 0.5;

/// Test-room choice: put the weapon away after 6 s without attacking.
pub const PARTY_STAND: u32 = 1 << 0;

pub const PARTY_COLLIDE: u32 = 1 << 4;

/// The deck's buttons this tick, after talk locks and tours.
struct DeckInput {
    up: bool,
    down: bool,
    back: bool,
    left: bool,
    right: bool,
    face: u8,
    talking: bool,
    scripted_menu: bool,
}

/// What the command deck decided this tick (`command_menu`).
struct MenuTick {
    attack: bool,
    sub_was_open: bool,
    cast: Option<u8>,
    item: Option<usize>,
    denied: bool,
    cursor_moved: bool,
}

/// The command deck's tick: the rows' colours, the open submenu's rows,
/// the cursor and what the decide button chose (an attack, a spell, an
/// item, a Drive form or a refused row).
fn command_menu(
    game: &mut Game,
    hud: Option<ResMut<Hud>>,
    gallery: &enemy_gallery::EnemyGallery,
    world_index: Option<u8>,
    decide: bool,
    input: DeckInput,
    // The board's and the ride's command rows.
    (boards, minigames): (
        &mut skateboard_room::Boards,
        &mut minigame_room::MinigameLink,
    ),
) -> MenuTick {
    let tick = game.tick;
    let DeckInput {
        up,
        down,
        back,
        left,
        right,
        face,
        talking,
        scripted_menu,
    } = input;
    let mut cursor_moved = false;
    let mut attack = decide;
    let mut sub_was_open = false;
    let mut menu_cast = None;
    let mut menu_item = None;
    let mut denied = false;
    if let Some(mut h) = hud
        && let Some(m) = h.menu.as_mut()
    {
        // Magic row colour (command-01 section 0.6: 5 without spells, 1
        // when every entry is unusable) and the open submenu's rows.
        // (A code mod's own rows, host API 1.16, keep a list open.)
        let mod_rows = [0, 1].map(|k| !game.mod_ui.acts.rows[k].is_empty());
        if let Some(mg) = game.magic.as_ref() {
            let list = mg.menu_list(&game.sora.player.mp);
            if let Some(row) = m.menu.items.get_mut(1) {
                row.colour = if mod_rows[0] {
                    0
                } else if list.is_empty() {
                    5
                } else if list.iter().all(|c| c.1 >= 4) {
                    1
                } else {
                    0
                };
            }
            if let Some(sub) = m.menu.sub.as_mut()
                && sub.kind == 1
            {
                for (item, (_, c)) in sub.items.iter_mut().zip(&list) {
                    item.colour = *c;
                }
            }
        }
        // Items row: 5 without items, 1 when every row is unusable.
        if let Some(it) = game.items.as_ref() {
            let list = it.menu_list(game.sora.player.in_air());
            if let Some(row) = m.menu.items.get_mut(2) {
                row.colour = if mod_rows[1] {
                    0
                } else if list.is_empty() {
                    5
                } else if list.iter().all(|c| c.1 >= 4) {
                    1
                } else {
                    0
                };
            }
        }
        // The command manager's reaction slot (reaction_command.rs) and the
        // prompt's pen for this layout (FUN_140153850).
        m.menu.reaction = reaction_command::menu_reaction(game);
        m.menu.reaction_pen = field_command_menu::reaction_pen(
            m.layout.as_deref().unwrap_or_default(),
            m.menu.list_mode,
            m.menu.list.is_some() && !m.menu.shortcut_up(),
        );
        // A Drive form greys the commands its mask disables (FUN_1403b6cb0:
        // Magic in Valor, Limit and Antiform, Items in Antiform), and
        // Wisdom's Attack row is "Shoot" (0x16d).
        if let Some(d) = game.drive.as_ref() {
            for (row, cmd) in [(1usize, 2u16), (2, 3)] {
                if d.masked(cmd)
                    && let Some(r) = m.menu.items.get_mut(row)
                {
                    r.colour = 5;
                }
            }
            if let (Some(r), Some(label)) = (m.menu.items.get_mut(0), d.attack_label()) {
                r.label = label;
            }
            // Limit Form's Magic slot is "Limit" (FUN_1403f36c0).
            if let Some(r) = m.menu.items.get_mut(1) {
                if d.limit_form() {
                    r.label = d.src.names.get(&0x2c3).cloned().unwrap_or_default();
                    r.colour = if d.limit_running { 5 } else { 0 };
                } else if !d.src.magic_label.is_empty() {
                    r.label = d.src.magic_label.clone();
                }
            }
        }
        // [rewrite design] A code mod's own command in the Attack row's
        // place (`deck_attack`, host API 1.16).
        let mod_attack = m
            .menu
            .items
            .get_mut(0)
            .is_some_and(|row| game.mod_ui.acts.attack_row(row));
        // The Drive row: "Drive" opening the forms (submenu 3), or "Revert"
        // in a form (FUN_1403f36c0), and the open submenu's colours.
        if let Some((label, colour, opens)) = drive_room::menu_row(game) {
            if let Some(row) = m.menu.items.get_mut(3) {
                row.label = label;
                row.colour = colour;
            }
            if let Some(o) = m.menu.opens.get_mut(3) {
                *o = opens.then_some(3);
            }
            if let (Some(sub), Some(d)) = (m.menu.sub.as_mut(), game.drive.as_ref())
                && sub.kind == 3
            {
                for (item, (_, _, c)) in sub.items.iter_mut().zip(d.menu(&game.sora.player.drive)) {
                    item.colour = c;
                }
            }
        }
        // A script's locked command groups (`command_disable_group`,
        // FUN_1403f29c0) dim Attack (1, or Wisdom's Shoot 0x16d), Magic (2)
        // and Items (3); Limit Form's Limit row is not the Magic command.
        let wisdom = game
            .drive
            .as_ref()
            .is_some_and(|d| d.active && d.form == player::forms::WISDOM);
        let limit_form = game.drive.as_ref().is_some_and(|d| d.limit_form());
        let attack_cmd = if wisdom { drive_room::SHOOT } else { 1 };
        if let Some(r) = m.menu.items.get_mut(0) {
            r.colour = if reaction_command::group_locked(game, attack_cmd) {
                5
            } else {
                0
            };
        }
        for (row, cmd) in [(1usize, 2u16), (2, 3)] {
            if (row != 1 || !limit_form)
                && reaction_command::group_locked(game, cmd)
                && let Some(r) = m.menu.items.get_mut(row)
            {
                r.colour = 5;
            }
        }
        // FUN_1403f36c0: before the first consumable, or until a script's
        // `command_enable_item`, the Items row is the blank command 0x68
        // (FUN_1403b27c0), which opens nothing.
        if reaction_command::items_blank(game) {
            let names = game.reaction_commands.as_ref().map(|r| &r.names);
            if let Some(r) = m.menu.items.get_mut(2) {
                r.label = names
                    .and_then(|n| n.get(&second_deck::BLANK))
                    .cloned()
                    .unwrap_or_default();
                r.colour = 5;
            }
            if let Some(o) = m.menu.opens.get_mut(2) {
                *o = None;
            }
        }
        // Riding a board (FUN_1404064d0): the menu's rows are the mode's
        // three commands, the fourth stays empty.
        if let Some(rows) = boards.menu().or_else(|| minigames.vehicle_menu()) {
            let names = game.reaction_commands.as_ref().map(|r| &r.names);
            for (i, row) in m.menu.items.iter_mut().enumerate() {
                match rows.get(i) {
                    Some(cmd) => {
                        row.label = names.and_then(|n| n.get(cmd)).cloned().unwrap_or_default();
                        row.colour = 0;
                    }
                    None => {
                        row.label.clear();
                        row.colour = 5;
                    }
                }
            }
            for o in m.menu.opens.iter_mut() {
                *o = None;
            }
        }
        // The second deck's rows and open list, and the art set: battle
        // style 1 while the battle flag is on (DAT_142a11404).
        let deck_room = second_deck::room(game, world_index);
        second_deck::refresh(game, &mut m.menu, &deck_room);
        if game.limits.second_deck.is_none() {
            m.menu.hold_first_deck();
        } else {
            m.menu.locked = false;
        }
        // 1:337 command_set_side_b: the second deck, at once.
        if std::mem::take(&mut game.reaction.side_b) && !m.menu.locked {
            m.menu.show_second_deck();
        }
        m.menu.style = usize::from(second_deck::battle(game));
        // A party limit's commands (FUN_1403b0f20 with FUN_1403b2660): record
        // 0 takes the row of the Attack kind (icon 1), record 2 the Limit
        // row (command 0x51), with the override art; record 1 is the
        // reaction command. The cursor keeps its row (FUN_1403b11e0).
        let limit_running = game.limits.party_limit.is_some();
        // An enemy's script holding the decks (`command_override_top`,
        // records 3..6; reaction_command::enemy_deck), unless a limit's or a
        // summon's commands hold the menu.
        let enemy_deck = (!limit_running && summon::offers(game).is_none())
            .then(|| reaction_command::enemy_deck(&gallery.actors))
            .flatten();
        // The top deck's rows as they were when the limit took the menu; they
        // come back when it ends.
        if limit_running
            || enemy_deck.is_some()
            || mickey_deck::on(game)
            || object_deck::on(game)
            || super::nm_gun::riding()
        {
            if game.limits.deck_saved.is_none() {
                game.limits.deck_saved = Some((m.menu.items.clone(), m.menu.opens.clone()));
            }
        } else if let Some((items, opens)) = game.limits.deck_saved.take() {
            m.menu.items = items;
            m.menu.opens = opens;
        }
        // [Tour setup] Each limit of the tour starts from the deck's top row
        // with no list open.
        if game.tours.limit && limit_tour::refill(tick) {
            m.menu.cursor = 0;
            m.menu.close_sub();
        }
        m.menu.overridden = [false; 8];
        let was_shortcut = m.menu.shortcut_up();
        m.menu.list = None;
        let mut records = [None; 8];
        // A party limit's offers, or else the summon's script's
        // (`command_override` on records 0, 1, 2).
        let offers = game
            .limits
            .party_limit
            .as_ref()
            .map(|run| run.offers)
            .or_else(|| summon::offers(game));
        // An enemy's script on record 0 or 2 (Xaldin's Jump in the Attack
        // row): the same rows take its commands.
        let enemy_rows = if offers.is_none() && enemy_deck.is_none() {
            let mut o = [None; 8];
            for r in [0, 2] {
                o[r] = reaction_command::enemy_record(&gallery.actors, r).map(|x| x.1);
            }
            o.iter().any(Option::is_some).then_some(o)
        } else {
            None
        };
        if let Some(offers) = offers.or(enemy_rows) {
            let deck = game.limits.second_deck.as_ref();
            let name = |cmd: u16| {
                deck.and_then(|d| d.names.get(&cmd).cloned())
                    .or_else(|| {
                        game.reaction_commands
                            .as_ref()
                            .and_then(|c| c.names.get(&cmd).cloned())
                    })
                    .unwrap_or_default()
            };
            let second = m.menu.kind == field_command_menu::SECOND_DECK;
            for (row, record) in [(0, 0), (second_deck::LIMIT_ROW, 2)] {
                let Some(cmd) = offers[record] else {
                    continue;
                };
                // The Limit row is the second deck's.
                if record == 2 && !second {
                    continue;
                }
                let item = Item {
                    label: name(cmd),
                    icon: deck
                        .and_then(|d| d.commands.get(&cmd))
                        .map_or(1, |c| c.icon),
                    colour: 0,
                };
                let rows = if second {
                    &mut m.menu.second
                } else {
                    &mut m.menu.items
                };
                if let Some(r) = rows.get_mut(row) {
                    *r = item;
                    m.menu.overridden[row] = true;
                    records[row] = Some(if enemy_rows.is_some() {
                        reaction_command::ENEMY_DECK + reaction_command::ENEMY_RECORD + record
                    } else {
                        record
                    });
                }
                // The command in its place opens no list.
                let opens = if second {
                    &mut m.menu.second_opens
                } else {
                    &mut m.menu.opens
                };
                if let Some(o) = opens.get_mut(row) {
                    *o = None;
                }
            }
        }
        // FUN_1403f36c0 / FUN_1403f3860: both decks are the four records
        // (FUN_1403b0f20 for each), and FUN_1403b2910 closed any list.
        if let Some((_, rows)) = enemy_deck {
            let names = game.reaction_commands.as_ref().map(|c| &c.names);
            let deck = game.limits.second_deck.as_ref();
            let items: Vec<Item> = rows
                .iter()
                .map(|cmd| Item {
                    label: names.and_then(|n| n.get(cmd).cloned()).unwrap_or_default(),
                    icon: deck.and_then(|d| d.commands.get(cmd)).map_or(1, |c| c.icon),
                    colour: 0,
                })
                .collect();
            m.menu.close_sub();
            // [Tour setup] An unattended enemy run puts the cursor on the
            // row that does something (dispatcher case not 0), or with
            // `KH2RW_TOUR_DECK_PICK=<command>` only that command's row.
            let only = std::env::var("KH2RW_TOUR_DECK_PICK")
                .ok()
                .and_then(|v| v.parse::<u16>().ok());
            if game.tours.enemy_battle
                && enemy_battle_tour::mashes()
                && let Some(k) = rows.iter().position(|&cmd| {
                    only.is_none_or(|c| c == cmd)
                        && game
                            .reaction_commands
                            .as_ref()
                            .and_then(|c| c.rows.get(&cmd))
                            .is_some_and(|r| r.exec != 0)
                })
            {
                m.menu.cursor = k;
            }
            m.menu.items = items.clone();
            m.menu.opens = vec![None; rows.len()];
            m.menu.second = items;
            m.menu.second_opens = vec![None; rows.len()];
            m.menu.overridden = [true, true, true, true, false, false, false, false];
            for (k, r) in records.iter_mut().take(rows.len()).enumerate() {
                *r = Some(reaction_command::ENEMY_DECK + k);
            }
        }
        // Trinity Limit's special deck (mode 3: FUN_1403b19b0 over
        // DAT_142ae9ab0), or Chicken Little's (mode 5), takes the shown
        // deck's rows.
        let special = game
            .limits
            .party_limit
            .as_ref()
            .and_then(|r| r.special_deck())
            .or_else(|| summon::special_deck(game))
            .or_else(|| mickey_deck::rows(game))
            // A script object's deck (mode 12, object_deck.rs).
            .or_else(|| object_deck::rows(game))
            // The wrapping gun's one row (FUN_140403f10, nm_gun.rs).
            .or_else(super::nm_gun::rows);
        if let Some(rows) = special {
            let deck = game.limits.second_deck.as_ref();
            let items: Vec<Item> = rows
                .iter()
                .map(|&(cmd, _)| Item {
                    label: deck
                        .and_then(|d| d.names.get(&cmd).cloned())
                        .or_else(|| mickey_deck::name(game, cmd))
                        .or_else(|| object_deck::name(game, cmd))
                        .or_else(|| super::nm_gun::name(game, cmd))
                        .unwrap_or_default(),
                    icon: deck
                        .and_then(|d| d.commands.get(&cmd))
                        .map_or(1, |c| c.icon),
                    colour: super::nm_gun::row_colour(cmd),
                })
                .collect();
            let n = rows.len();
            if m.menu.kind == field_command_menu::SECOND_DECK {
                m.menu.second = items;
                m.menu.second_opens = vec![None; n];
            } else {
                m.menu.items = items;
                m.menu.opens = vec![None; n];
            }
            m.menu.overridden = [false; 8];
            records = [None; 8];
            let base = object_deck::base(game);
            // The gun runs its own row on Decide (nm_gun::tick); no record.
            if !super::nm_gun::riding() {
                for (k, r) in records.iter_mut().take(n).enumerate() {
                    *r = Some(base + k);
                }
            }
            // FUN_1403b19b0's overrides on his rows (mickey_deck.rs): an
            // Attack-kind row takes record 0's command, Limit record 2's;
            // the same for the object deck's.
            if base == mickey_deck::RECORD || base == object_deck::RECORD {
                let icon = |cmd: u16| deck.and_then(|d| d.commands.get(&cmd)).map(|c| c.icon);
                for (k, record, cmd) in mickey_deck::overrides(&rows, icon, offers.or(enemy_rows)) {
                    let label = deck
                        .and_then(|d| d.names.get(&cmd).cloned())
                        .or_else(|| mickey_deck::name(game, cmd))
                        .or_else(|| object_deck::name(game, cmd))
                        .unwrap_or_default();
                    let item = Item {
                        label,
                        icon: icon(cmd).unwrap_or(1),
                        colour: 0,
                    };
                    let list = if m.menu.kind == field_command_menu::SECOND_DECK {
                        &mut m.menu.second
                    } else {
                        &mut m.menu.items
                    };
                    if let Some(row) = list.get_mut(k) {
                        *row = item;
                        m.menu.overridden[k] = true;
                        records[k] = Some(if enemy_rows.is_some() {
                            reaction_command::ENEMY_DECK + reaction_command::ENEMY_RECORD + record
                        } else {
                            record
                        });
                    }
                }
            }
            // Deck mode 0xE (FUN_1403b1780) with the limit file's `comd`
            // art: the list path, rows taken by their selector's button.
            let limit = game
                .limits
                .party_limit
                .as_ref()
                .map(|r| r.hud_values().0)
                .or_else(|| summon::hud_values(game).map(|h| h.0));
            if limit.is_some_and(|l| game.limits.party_limits.limits[l].menu_sheet.is_some()) {
                m.menu.list = Some(rows.iter().map(|r| r.1 as u8).collect());
                m.menu.list_mode = if game.limits.party_limit.is_some() {
                    3
                } else {
                    summon::special_mode(game).unwrap_or(5)
                };
            } else if base == mickey_deck::RECORD {
                // King Mickey's deck (mode 1) on his own `comd`.
                m.menu.list = Some(rows.iter().map(|r| r.1 as u8).collect());
                m.menu.list_mode = mickey_deck::MODE;
            } else if base == object_deck::RECORD {
                // A script object's deck (mode 12) on its own `comd`.
                m.menu.list = Some(rows.iter().map(|r| r.1 as u8).collect());
                m.menu.list_mode = object_deck::MODE;
            } else if super::nm_gun::riding() {
                // The wrapping gun's row on its own `comd` (sheet mode 10).
                m.menu.list = Some(rows.iter().map(|r| r.1 as u8).collect());
                m.menu.list_mode = field_command_menu::SHEET_MODE_10;
            }
        }
        // L1 over any deck but a limit's or summon's (FUN_1403f2470).
        let free_deck = offers.is_none() && m.menu.list.is_none() && enemy_deck.is_none();
        // The manager's input off (FUN_1403fd690 skips the menu's update):
        // the deck takes no presses and L1 opens nothing.
        let input_off = game.reaction.input_off;
        shortcut_menu::update(
            game,
            &mut m.menu,
            was_shortcut,
            free_deck && !talking && !input_off,
        );
        // [Test-room choice] While a limit runs only its rows are taken:
        // the checks other commands make during a limit are not traced.
        // [Tour setup] The tour's decide presses the top row's button in a
        // list-mode deck.
        let face = match m.menu.list.as_ref().and_then(|l| l.first()) {
            Some(&s) if scripted_menu && decide && (1..=4).contains(&s) => face | 1 << (s - 1),
            _ => face,
        };
        // [Tour aid] An unattended enemy run presses the object deck's row
        // of `KH2RW_TOUR_DECK_PICK=<command>[:<every>]` (every 20 ticks).
        let face = match object_deck::tour_selector(game) {
            Some((s, every)) if tick.is_multiple_of(every) => face | 1 << (s - 1),
            _ => face,
        };
        // The shortcut's own presses are taken below, by their slot.
        let face = if m.menu.shortcut_up() { 0 } else { face };
        let on_offer = records.get(m.menu.cursor).copied().flatten().is_some();
        let (decide, right) = if limit_running && m.menu.sub.is_none() && !on_offer {
            (false, false)
        } else {
            (decide, right)
        };
        sub_was_open = m.menu.sub.is_some();
        let before = (
            m.menu.kind,
            m.menu.cursor,
            m.menu.sub.as_ref().map(|s| s.cursor),
        );
        let decision = if input_off {
            Decision::None
        } else {
            m.menu.press(field_command_menu::Buttons {
                up,
                down,
                decide,
                back,
                left,
                right,
                face,
            })
        };
        cursor_moved = (
            m.menu.kind,
            m.menu.cursor,
            m.menu.sub.as_ref().map(|s| s.cursor),
        ) != before;
        attack = decision == Decision::Execute(0)
            && !limit_running
            && enemy_deck.is_none()
            && enemy_rows.is_none()
            && !super::nm_gun::riding()
            && !object_deck::on(game)
            && m.menu.rows().first().is_some_and(|i| i.icon == 1);
        // The press on a mod's own command there goes to the mod.
        if attack && mod_attack && m.menu.kind != field_command_menu::SECOND_DECK {
            attack = false;
            game.mod_ui.acts.attack_press();
        }
        // A row a limit's command took runs that command, not the row's own.
        let mut took_offer = false;
        if let Decision::Execute(row) = decision
            && let Some(record) = records.get(row).copied().flatten()
        {
            match record.checked_sub(reaction_command::ENEMY_DECK) {
                Some(k) => game.reaction.deck_pick = Some(k),
                None if mickey_deck::is_record(record) => {
                    attack |= mickey_deck::take(game, record);
                }
                None if object_deck::is_record(record) => {
                    game.reaction.object_pick = object_deck::take(game, record);
                }
                None => game.limits.limit_decide = Some(record),
            }
            took_offer = true;
        }
        // The command menu's own sounds (magicsfx-01 §5): a sub-menu push
        // plays se000 #3 (FUN_1403b2800 with its play flag), and backing out
        // of a sub-menu plays #4 (FUN_1403b20f0 with its play flag). Running
        // a command plays no menu sound (#2 is the dialogue choice's decide).
        // Opening and executing reset the cursor, which is not a move.
        match decision {
            Decision::Open(_) => {
                cursor_moved = false;
                game.sound_requests.sound_queue.push((SE_OPEN, "menu_open"));
            }
            Decision::Execute(_) | Decision::ExecuteSub { .. } => cursor_moved = false,
            Decision::Closed => {
                cursor_moved = false;
                game.sound_requests
                    .sound_queue
                    .push((SE_CLOSE, "menu_close"));
            }
            // The deck swap plays se000 #20 (FUN_1401dd170(0x14)); a cursor
            // move in the same frame plays its own sound.
            Decision::Toggled => {
                cursor_moved = m.menu.cursor != before.1;
                game.sound_requests.sound_queue.push((SE_DECK, "menu_deck"));
                game.event(serde_json::json!({"event":"command_deck","tick":tick,
                    "kind":m.menu.kind,"cursor":m.menu.cursor}));
            }
            _ => {}
        }
        // The second deck opens its own lists; what is left (Attack, an
        // unusable row) goes on like the top deck's.
        let decision = if took_offer {
            Decision::None
        } else if m.menu.kind == field_command_menu::SECOND_DECK {
            second_deck::decide(game, &mut m.menu, decision, &deck_room)
        } else {
            decision
        };
        // The final ride's deck row goes to the vehicle (minigame_room.rs).
        let decision = match (decision, minigames.vehicle_menu()) {
            (Decision::Execute(row) | Decision::Open(row), Some(rows)) => {
                if let Some(&cmd) = rows.get(row) {
                    minigames.vehicle_choose(cmd);
                }
                Decision::None
            }
            (d, _) => d,
        };
        // A riding menu row goes to the board's script (skateboard_room.rs).
        let decision = match (decision, boards.menu()) {
            (Decision::Execute(row) | Decision::Open(row), Some(rows)) => {
                if let Some(&cmd) = rows.get(row) {
                    boards.choose(cmd);
                }
                Decision::None
            }
            (d, _) => d,
        };
        match decision {
            // Limit Form: the Magic slot is "Limit" (0x2c3, submenu 12).
            Decision::Open(1) if game.drive.as_ref().is_some_and(|d| d.limit_form()) => {
                let time = game.sora.player.drive.time;
                if let Some(d) = game.drive.as_ref() {
                    let items = d
                        .limit_rows(time)
                        .into_iter()
                        .map(|(cmd, colour)| Item {
                            label: d.src.names.get(&cmd).cloned().unwrap_or_default(),
                            icon: d.src.commands.get(&cmd).map_or(7, |c| c.icon),
                            colour,
                        })
                        .collect();
                    m.menu.open_sub(12, items);
                }
            }
            Decision::ExecuteSub { row: 1, index }
                if game.drive.as_ref().is_some_and(|d| d.limit_form()) =>
            {
                if let Some(d) = game.drive.as_mut() {
                    d.limit_request = player::limit_form::LIMITS.get(index).copied();
                }
            }
            Decision::Open(1) => {
                let mp = game.sora.player.mp;
                if let Some(mg) = game.magic.as_mut() {
                    let list = mg.menu_list(&mp);
                    let items = list
                        .iter()
                        .map(|&(t, colour)| {
                            let cmd = mg.current(t).map(|r| r.command).unwrap_or(0);
                            Item {
                                label: mg.src.names.get(&cmd).cloned().unwrap_or_default(),
                                icon: mg.src.commands.get(&cmd).map_or(0, |c| c.icon),
                                colour,
                            }
                        })
                        .chain(game.mod_ui.acts.list_rows(1))
                        .collect();
                    mg.menu_types = list.iter().map(|l| l.0).collect();
                    m.menu.open_sub(1, items);
                }
            }
            Decision::Open(2) => {
                let air = game.sora.player.in_air();
                let g = &mut *game;
                let (items, magic, mods) = (&mut g.items, &g.magic, &mut g.mod_ui.acts);
                if let (Some(it), Some(mg)) = (items.as_mut(), magic.as_ref()) {
                    let list = it.menu_list(air);
                    let items = list
                        .iter()
                        .map(|&(slot, colour)| {
                            let cmd = it.command_of(slot).unwrap_or(0);
                            Item {
                                label: mg.src.names.get(&cmd).cloned().unwrap_or_default(),
                                icon: mg.src.commands.get(&cmd).map_or(0, |c| c.icon),
                                colour,
                            }
                        })
                        .chain(mods.list_rows(2))
                        .collect();
                    it.menu_slots = list.iter().map(|l| l.0).collect();
                    m.menu.open_sub(2, items);
                }
            }
            // A code mod's own row of the Items or the Magic list.
            Decision::ExecuteSub { row: 2, index }
                if game.mod_ui.acts.press(
                    2,
                    index,
                    game.items.as_ref().map_or(0, |it| it.menu_slots.len()),
                ) => {}
            Decision::ExecuteSub { row: 1, index }
                if game.mod_ui.acts.press(
                    1,
                    index,
                    game.magic.as_ref().map_or(0, |mg| mg.menu_types.len()),
                ) => {}
            Decision::ExecuteSub { row: 2, index } => {
                menu_item = game
                    .items
                    .as_ref()
                    .and_then(|it| it.menu_slots.get(index).copied());
            }
            Decision::ExecuteSub { row: 1, index } => {
                // A spell whose command opens a submenu (Cure, submenu 4)
                // first asks for the party member (FUN_1403f22e0).
                let picked = game.magic.as_ref().and_then(|mg| {
                    let t = *mg.menu_types.get(index)?;
                    let cmd = mg.src.commands.get(&mg.current(t)?.command)?;
                    Some((t, cmd.submenu))
                });
                match picked {
                    Some((_, 4)) if !game.party.is_empty() => {
                        let mg = game.magic.as_ref().expect("magic");
                        let name = |id: u16| mg.src.names.get(&id).cloned().unwrap_or_default();
                        let mut items = vec![Item {
                            label: name(magic_room::MEMBER_NAMES),
                            icon: 0,
                            colour: 0,
                        }];
                        for (i, member) in game.party.iter().enumerate() {
                            items.push(Item {
                                label: name(magic_room::MEMBER_NAMES + 1 + i as u16),
                                icon: 0,
                                colour: if member.stored || member.hp <= 0 {
                                    5
                                } else {
                                    0
                                },
                            });
                        }
                        game.party_state.cure_pick = Some(index);
                        m.menu.open_sub(4, items);
                    }
                    _ => {
                        menu_cast = game
                            .magic
                            .as_ref()
                            .and_then(|mg| mg.menu_types.get(index).copied());
                    }
                }
            }
            // The party list: the picked member is the Cure's target.
            Decision::ExecuteSub { row: 0, index } if game.party_state.cure_pick.is_some() => {
                let pick = game.party_state.cure_pick.take();
                menu_cast = game
                    .magic
                    .as_ref()
                    .and_then(|mg| mg.menu_types.get(pick?).copied());
                game.party_state.cure_target = index;
            }
            // Backing out of the list returns to the Magic list.
            Decision::Closed if game.party_state.cure_pick.take().is_some() => {
                let mp = game.sora.player.mp;
                if let Some(mg) = game.magic.as_mut() {
                    let list = mg.menu_list(&mp);
                    let items = list
                        .iter()
                        .map(|&(t, colour)| {
                            let cmd = mg.current(t).map(|r| r.command).unwrap_or(0);
                            Item {
                                label: mg.src.names.get(&cmd).cloned().unwrap_or_default(),
                                icon: mg.src.commands.get(&cmd).map_or(0, |c| c.icon),
                                colour,
                            }
                        })
                        .chain(game.mod_ui.acts.list_rows(1))
                        .collect();
                    mg.menu_types = list.iter().map(|l| l.0).collect();
                    m.menu.open_sub(1, items);
                }
            }
            Decision::Open(3) => {
                let gauge = game.sora.player.drive;
                if let Some(d) = game.drive.as_mut() {
                    let list = d.menu(&gauge);
                    let items = list
                        .iter()
                        .map(|&(_, cmd, colour)| Item {
                            label: d.src.names.get(&cmd).cloned().unwrap_or_default(),
                            icon: d.src.commands.get(&cmd).map_or(4, |c| c.icon),
                            colour,
                        })
                        .collect();
                    d.menu_forms = list.iter().map(|l| l.0).collect();
                    m.menu.open_sub(3, items);
                }
            }
            Decision::ExecuteSub { row: 3, index } => {
                if let Some(d) = game.drive.as_mut() {
                    d.request = d.menu_forms.get(index).copied();
                }
            }
            // Revert (Execute 5, FUN_140405440).
            Decision::Execute(3) => {
                if let Some(d) = game.drive.as_mut() {
                    d.request = Some(0);
                }
            }
            Decision::Invalid => denied = true,
            _ => {}
        }
    }
    // The Light Cycle's rider has button rows (mode 9, FUN_1404060e0):
    // Cross is command 0x191 itself, not the deck's top row
    // (`player::light_cycle::BUTTON_ROWS`).
    if game.sora.player.cycle_tuning.is_some() {
        attack = decide;
    }
    MenuTick {
        attack,
        sub_was_open,
        cast: menu_cast,
        item: menu_item,
        denied,
        cursor_moved,
    }
}

/// A group of the room's map comes or goes, its meshes, collision and effects
/// together (a zone's order, or a script's: FUN_14042e690 / FUN_14042e6a0).
/// Whether it changed: a zone asks every tick Sora stands in it, so the mask
/// is looked at first (FUN_1401625c0) and a group already so is left as it is.
fn switch_map_group(game: &mut Game, a: &mut AreaRes, bit: u8, state: bool) -> bool {
    if (a.bg_mask >> bit & 1 != 0) == state {
        return false;
    }
    if state {
        a.bg_mask |= 1 << bit;
    } else {
        a.bg_mask &= !(1u64 << bit);
    }
    if let RoomWorld::Map(w) = &mut game.world {
        w.set_group(bit, state);
    }
    // FUN_140162a00 spawns the group's elements, FUN_1401629b0 destroys them.
    if state {
        if let Some(pax) = a.current.pax.clone() {
            start_map_effects(game, &pax, 1 << bit, Some(bit));
        }
    } else {
        game.fx_state.fx_clear_map.push(Some(bit));
    }
    true
}

/// A made room's door that its story flag rule keeps shut says its words
/// on the guide line while Sora stands at it (`data::made_story`).
fn made_door_shut(game: &mut Game, a: &mut AreaRes, words: &str, tick: u64) {
    if a.guide_hold == 0 {
        game.event(serde_json::json!({"event":"door_shut","tick":tick,
            "why":"a story flag of a made world","says":words}));
    }
    a.guide = data::message_write::encode_text(words).ok();
    a.guide_hold = 120;
}

/// The field after Sora's step, when this instance simulates (a joiner's
/// snapshots carry it all): spells, shots, items, the area's zone task and
/// what it asks for, the party, the battle state and the Drive form's
/// updates.
#[allow(clippy::too_many_arguments)]
fn field_after_step(
    game: &mut Game,
    mut area: Option<&mut AreaRes>,
    camp: Option<&mut CampRes>,
    gallery: &enemy_gallery::EnemyGallery,
    boards: &mut skateboard_room::Boards,
    after_magic: fn(&mut Game),
    (direction, stick): (Vec2, Vec2),
    tick: u64,
) {
    magic_room::tick(&mut *game, tick);
    after_magic(game);
    // Wisdom's shots join the spell volumes before the hits are tested.
    drive_room::shots(&mut *game);
    // Mickey's Pearl orbs likewise.
    mickey::pearl_tick(&mut *game);
    item_room::tick(&mut *game, tick);
    // The area's zone task (FUN_1403a4f90, priority 12000) runs after the
    // objects: exits are tested against Sora's new position.
    if let Some(a) = area.as_deref_mut()
        && a.pending.is_none()
        && a.transition.is_none()
    {
        let moving = (direction.length() > 0.).then(|| direction.normalize().to_array());
        let running = stick.length() >= WALK_THRESHOLD;
        let probe = area::probe(
            Vec3::from_array(game.sora.player.position),
            game.sora.player.yaw,
            moving,
            running,
        );
        // A disable reason stays for 6 s (FUN_140167ef0 param 6.0).
        if a.guide_hold > 0 {
            a.guide_hold -= 1;
        } else {
            a.guide = None;
        }
        // The zone-tag points (FUN_1403ff000 type 4) tag Sora and the
        // battle actors; a tag newly taken posts the point's signal.
        // [U] The party members and the objects scripts made are not
        // tagged; Sora's spawn serial is taken as 0.
        let zones = &a.current.state;
        if game.world_signals.sora_zone.is_none() {
            let points: Vec<_> = zones
                .objects
                .iter()
                .filter(|o| o.point.kind == 4)
                .map(|o| {
                    serde_json::json!({"id":o.point.id,"signal":o.point.header_word(),
                        "flags":o.flags,"zones":o.zones.iter().map(|z| (z.center, z.half)).collect::<Vec<_>>()})
                })
                .collect();
            game.event(serde_json::json!({"event":"zone_tag_points","tick":tick,"points":points}));
        }
        let (tag, signals) = zones.zone_tag(
            probe.position,
            game.world_signals.sora_zone.unwrap_or(::area::NO_ZONE),
        );
        if game.world_signals.sora_zone != Some(tag) {
            game.event(serde_json::json!({"event":"zone_tag","tick":tick,"object":"sora","tag":tag as i32}));
        }
        game.world_signals.sora_zone = Some(tag);
        let mut posted: Vec<(i32, i32)> = signals.iter().map(|&c| (c as i32, 0)).collect();
        let mut tags = Vec::new();
        for actor in &gallery.actors {
            let Some(enemy_battle::Brain::Script(brain)) = actor.battle.as_ref().map(|b| &b.brain)
            else {
                continue;
            };
            let p = brain.position();
            let previous = game
                .world_signals
                .actor_zones
                .iter()
                .find(|(id, _)| *id == actor.id)
                .map_or(::area::NO_ZONE, |&(_, t)| t);
            let (tag, signals) = zones.zone_tag([p[0], -p[1], -p[2]], previous);
            if tag != previous {
                game.event(serde_json::json!({"event":"zone_tag","tick":tick,"object":actor.id,"tag":tag as i32}));
            }
            let serial = i32::from(brain.spawn_serial());
            posted.extend(signals.iter().map(|&c| (c as i32, serial)));
            // [Rewrite design] (Only the game that runs a party's enemies has
            // them here.)
            for &c in &signals {
                super::shared_enemies::note_signal(tick, 0, c as i32, serial);
            }
            tags.push((actor.id, tag));
        }
        game.world_signals.actor_zones = tags;
        game.world_signals.mission_signals.extend(posted);
        let blocked = a.source.blocked_destinations();
        // A made room's door that waits on a story flag
        // (`data::made_story`) is shut as a story-blocked exit is; what it
        // says is kept for the guide line.
        let shut_door = std::cell::RefCell::new(None::<String>);
        let here = (a.current.world, a.current.area);
        let source = &a.source;
        // (An exit a code mod keeps shut, `exit_block`: shut as the
        // story's are, with no line of the game's.)
        let mod_shut = std::cell::Cell::new(None::<(u8, u8)>);
        let mod_room = &game.mod_ui.room;
        let is_blocked = |w: u8, d: u8| {
            if blocked.contains(&(w, d)) {
                return true;
            }
            if mod_room.exit_shut(w, d) {
                mod_shut.set(Some((w, d)));
                return true;
            }
            let shut =
                data::made_story::door_shut(here.0, here.1, (w, d), &|f| source.story_flag(f));
            let is_shut = shut.is_some();
            if is_shut {
                *shut_door.borrow_mut() = shut;
            }
            is_shut
        };
        // [U] FUN_1403abc80's status bits and DAT_142a10500 are not read;
        // the current event is. The place's mission loads with the place in
        // the original (FUN_1403a3fd0) and its start event is current from
        // there; here it waits for the spawns (T638), and the points wait
        // with it.
        let mission_pending =
            !game.mission_state.mission_tried && !a.current.state.setup.missions.is_empty();
        let event_running = current_event::is_current(game) || mission_pending;
        let requests = area::requests(&mut a.current.state, &probe, event_running, is_blocked);
        // The room's enemies come for each player who walks up to them, in
        // the game that runs them.
        let mut called = Vec::new();
        if !event_running {
            for r in super::shared_enemies::other_soras(game) {
                let [x, y, z] = r.fighter.player.position;
                called.extend(a.current.state.groups_at([x, -y, -z]));
            }
        }
        // The scripts read each unit's zone-hit bit (1:239).
        super::area_units::set_zone_hits(&a.current.state.objects);
        if let Some(words) = shut_door.into_inner() {
            made_door_shut(game, a, &words, tick);
        }
        let mod_shut = mod_shut.into_inner();
        if let Some(to) = mod_shut
            && game.mod_ui.room.shut_reached(to, tick)
        {
            crate::mods::code::note(
                code_mods::frame::event::EXIT_SHUT,
                i32::from(to.0),
                i32::from(to.1),
            );
            game.event(
                serde_json::json!({"event":"mod_exit_shut","tick":tick,"world":to.0,"area":to.1}),
            );
        }
        for request in requests {
            if let ::area::Request::Blocked { world, area: dest } = &request
                && mod_shut != Some((*world, *dest))
            {
                a.guide = a.source.blocked_text(*world, *dest);
                a.guide_hold = 360;
            }
            if let ::area::Request::Guide {
                world, area: dest, ..
            } = &request
            {
                let known = a.visited.contains(&(*world, *dest));
                a.guide = if known {
                    a.source.place_name(*world, *dest).cloned()
                } else {
                    Some(a.source.unknown_place.clone())
                };
            }
            if let ::area::Request::Jump {
                world,
                area,
                entrance,
                point,
                ..
            } = request
            {
                game.event(serde_json::json!({"event":"exit","tick":tick,"world":world,
                "area":area,"entrance":entrance,"point":point}));
                // FUN_1403ffb40: the target is kept (DAT_140717028) for a
                // later jump of kind 3, whoever takes the jump now.
                enemy::world::set_next_place(enemy::world::Place {
                    world,
                    area,
                    entrance,
                    programs: [-1; 3],
                });
                // Another player's room stays where it is. The door's
                // signal 1 may take the jump over (story_events.rs).
                if a.transition.is_none()
                    && !game.versus
                    && !story_events::door(
                        &mut *game,
                        camp.as_deref(),
                        a,
                        point,
                        (world, area, entrance),
                    )
                {
                    // FUN_1403ffb40 -> FUN_140152990(jump, world changed):
                    // a door in this world closes the world's 'mapj' iris
                    // (mode 0); one to another world (areas 100 and 101)
                    // fades to black over 30 and in from black (mode 1).
                    let other_world = world != a.current.world;
                    let mut fade = Fade::default();
                    if other_world {
                        fade.fade_out(15, false);
                    }
                    a.transition = Some(Transition {
                        stage: if other_world {
                            Stage::Black
                        } else {
                            Stage::Closing
                        },
                        iris: None,
                        fade,
                        target: (world, area, entrance),
                        arrival: other_world.then_some(1),
                        job: start_area_job(&a.source, (world, area, entrance)),
                    });
                }
            } else if let ::area::Request::Rail { id } = request {
                boards.rail_zone(id);
            } else if let ::area::Request::Group { object } = request {
                // `KH2RW_AREA_DEBUG=1` [Test]: the group requests, with where
                // the zones were tested.
                if visual::env::is_set("KH2RW_AREA_DEBUG") && tick.is_multiple_of(30) {
                    let id = a.current.state.objects.get(object).map(|o| o.point.id);
                    game.event(serde_json::json!({"event":"area_group_request","tick":tick,
                        "point":id,"probe":probe.position}));
                }
                a.groups.push(object);
                called.retain(|&o| o != object);
            } else if let ::area::Request::Stream { object } = request {
                // The streaming points share the group list; `area_enemies`
                // tells them by their kind.
                a.groups.push(object);
            } else if let ::area::Request::CyclePrompt { mask, show } = request {
                game.world_signals.cycle_prompt.ask(mask, show);
            } else if let ::area::Request::Signal { signal, id } = request {
                // A made room's box sets its story flag, and its jump that
                // waits on one stays shut and asks again
                // (`data::made_story`).
                let here = (a.current.world, a.current.area);
                if let Some(flag) = data::made_story::box_flag(here.0, here.1, id)
                    && crate::save_files::raise_made_flag(&flag)
                {
                    game.event(serde_json::json!({"event":"made_flag","tick":tick,
                        "flag":data::made_story::words(&flag),"by":"box","point":id}));
                }
                let shut = data::made_story::jump_shut(here.0, here.1, i64::from(signal), &|f| {
                    a.source.story_flag(f)
                });
                if let Some(words) = shut {
                    a.current.state.set_unit(u32::from(id), true);
                    made_door_shut(game, a, &words, tick);
                    continue;
                }
                // FUN_1403fe320 type 3: FUN_1403aabe0(hdr+0x1c, id), once.
                game.world_signals
                    .mission_signals
                    .push((signal as i32, i32::from(id)));
            } else if let ::area::Request::BgGroups { on, off } = request {
                for (bit, state) in [(on, true), (off, false)] {
                    if let Some(bit) = bit {
                        switch_map_group(&mut *game, a, bit, state);
                    }
                }
            }
        }
        for (bit, state) in std::mem::take(&mut game.world_signals.map_groups) {
            // (A party guest's come from the game that runs the room's enemies,
            // which says what stands: `shared_enemies::show_room`.)
            if !super::shared_enemies::following() {
                let [shown, hidden] = &mut game.world_signals.script_groups;
                let (to, from) = if state {
                    (shown, hidden)
                } else {
                    (hidden, shown)
                };
                *to |= 1 << bit;
                *from &= !(1 << bit);
            }
            if switch_map_group(&mut *game, a, bit, state) {
                game.event(serde_json::json!({"event":"map_group","tick":tick,
                    "group":bit,"shown":state,"bg_mask":format!("{:#x}", a.bg_mask)}));
            }
        }
        for object in called {
            if !a.groups.contains(&object) {
                a.groups.push(object);
            }
        }
    }
    // The Light Cycle's prompt task (FUN_14040c640) after the zones asked.
    light_cycle_race::prompt_tick(&mut *game);
    // [Tour aid] `KH2RW_TOUR_FIELD_JUMP` (game_save.rs).
    if game.unattended.autoplay.is_some()
        && let (Some(a), Some(c)) = (area.as_deref(), camp.as_deref())
        && let Some(place) = game_save::tour_field_jump(tick)
    {
        game_save::jump_to_field(&mut *game, c, Some(a), (place, [-1; 3]));
    }
    // A gate's reaction was taken (reaction_command.rs), a world
    // screen's answer was raised (FUN_1402f5e50 → FUN_1403aabe0), or a
    // cup's Yes jumps to its battle program (FUN_14030a3b0).
    let program = game.world_signals.answer_jump.take();
    let raised = program
        .map(|_| (-1, 0, true))
        .or_else(|| {
            game.world_signals
                .answer_signal
                .take()
                .map(|s| (s, 0, true))
        })
        .or_else(|| {
            let k = game.world_signals.gate_wanted.take()?;
            let gate = area.as_deref()?.current.gates.get(k).copied()?;
            Some((gate.signal, gate.command, false))
        })
        .or_else(|| {
            // The gate that is this object: the one with its command
            // nearest where it stands.
            let (command, at) = game.world_signals.gate_object_wanted.take()?;
            let gate = area
                .as_deref()?
                .current
                .gates
                .iter()
                .filter(|g| g.command == command && g.position.distance(at) < 100.)
                .min_by(|a, b| a.position.distance(at).total_cmp(&b.position.distance(at)))
                .copied()?;
            Some((gate.signal, gate.command, false))
        });
    if let (Some(a), Some((signal, command, answer))) = (area, raised)
        && a.transition.is_none()
        && !game.versus
    {
        // FUN_1402e4570: the signal opens its world screen instead.
        let menu = !answer && visual::world_menu::for_signal(signal).is_some();
        let jump = if let Some((p, entrance)) = program {
            a.source.program_jump(a.current.world, p, entrance)
        } else if menu {
            game.world_signals.world_menu_wanted = Some(signal);
            None
        } else if story_events::enabled()
            && ::area::script::find_entry(&a.current.state.setup.events, signal, 0).is_some()
        {
            // FUN_1403aabe0 in the story: the area's entry answers the
            // signal with its event and flag before its jump
            // (`story_events::tick`; the Pit Cell's 9 plays event 105, SP's
            // terminal's 0x3c event 107).
            // The gate's reaction (FUN_1403a8b10 case 0x7f) and a world
            // screen's answer (FUN_1402f5e50) both raise it with arg 0, so
            // of two entries for the signal the last answers
            // (FUN_1403f60d0). With -1 the first did: the I/O Tower's gate
            // in tr10 left for the fight's programs without event 207 or
            // its flag, and the room came back to the gate for ever.
            game.world_signals.story_signals.push((signal, 0));
            None
        } else {
            a.source.signal_jump(&a.current.state.setup.events, signal)
        };
        // A door into a made world that is not there (its mod is off, or
        // the room was never made) stays shut.
        let jump = match jump {
            Some(crate::area::SignalJump::Field {
                world, area: place, ..
            }) if !data::worlds::of_game(world) && !a.source.rooms(world).contains(&place) => {
                game.event(serde_json::json!({"event":"door_shut","tick":tick,
                    "world":world,"area":place,"why":"no such room of a made world"}));
                None
            }
            jump => jump,
        };
        game.event(serde_json::json!({"event":"gate_taken","tick":tick,
            "command":command,"signal":signal,"answer":answer,"menu":menu,
            "jump":format!("{jump:?}")}));
        match jump {
            // FUN_1403a46e0 → FUN_140152990(target, 1): mode 1 fades to
            // black over n = 15 (FUN_140156520 → FUN_140156ce0).
            Some(crate::area::SignalJump::Field {
                world,
                area: place,
                entrance,
                programs,
            }) => {
                let mut fade = Fade::default();
                fade.fade_out(15, false);
                // A room's party is settled at its start, so another
                // world starts as a landing does (T324).
                let new_world = world != a.current.world && programs == [-1; 3] && camp.is_some();
                if new_world {
                    game.world_signals.door_out = Some(((world, place, entrance), programs));
                }
                a.transition = Some(Transition {
                    stage: Stage::Black,
                    iris: None,
                    fade,
                    target: (world, place, entrance),
                    arrival: None,
                    job: (!new_world)
                        .then(|| start_area_job_with(&a.source, (world, place, entrance), programs))
                        .flatten(),
                });
            }
            Some(crate::area::SignalJump::WorldMap(_)) => {
                if let Some(c) = camp.as_deref() {
                    game_save::jump_to_world_map(&mut *game, c, Some(&*a));
                }
            }
            // Kinds 5 and 6: the ending screen, or the end of the mode.
            Some(j @ (crate::area::SignalJump::Ending | crate::area::SignalJump::EndMode)) => {
                if let Some(c) = camp.as_deref() {
                    story_events::leave_mode(&mut *game, c, &*a, j, None);
                }
            }
            None => {}
        }
    }
    move_runner::tick(&mut *game);
    wall_hit::tick(&mut *game, tick);
    combat_tick(&mut *game, tick);
    prize_room::tick(&mut *game, tick);
    if game.tours.magic
        && let Some((member, spell, heal)) =
            magic_tour::party_cast(tick, game.unattended.magic_shift)
    {
        let ordered = party_room::order_cast(&mut *game, member, spell, heal);
        game.event(
            serde_json::json!({"event":"party_cast_order","tick":tick,"member":member,
        "spell":format!("{spell:?}"),"heal":heal,"ordered":ordered}),
        );
    }
    if game.tours.party_hit {
        party_hit_tour::drive(&mut *game, tick);
    }
    if game.tours.party_anim {
        party_anim_tour::drive(&mut *game, tick);
    }
    // The members move through the same map solver: what Sora rides
    // stays his.
    let riding = match &game.world {
        RoomWorld::Map(map) => map.riding(),
        RoomWorld::Triangles(_) => None,
    };
    party_room::tick(&mut *game, tick);
    party_room::push_party(&mut *game, tick);
    if let RoomWorld::Map(map) = &game.world {
        map.set_riding(riding);
    }
    party_limit::hand_over(&mut *game);
    // Drive: requests, the form change, the form gauge (after the player
    // tick, like FUN_1403a92c0 / FUN_140404a40).
    {
        let mut slots = camp.map(|c| &mut c.ability_slots);
        let exp = game
            .drive
            .as_mut()
            .map_or(0, |d| std::mem::take(&mut d.pending_exp));
        drive_room::add_form_exp(&mut *game, exp, slots.as_deref_mut());
        let battle = game.battle_rules.battle_style == 2 || battle_target(game, gallery);
        drive_room::tick(&mut *game, slots.as_deref().map(|s| s.as_slice()), battle);
        // The capture's form time (the die, the card) drains the same way.
        super::capture_form::tick(&mut *game, battle);
        drive_room::limit_tick(&mut *game);
        drive_room::motion_effects(&mut *game);
    }
}

/// Sora's own step (no hook moves him): an object's mesh under him carries
/// and turns him first (FUN_1403b89a0 -> FUN_14040a0a0), then his update.
fn sora_own_step(game: &mut Game, input: &Input, tick: u64) -> player::Step {
    let mut rode = None;
    let Game {
        sora,
        params,
        clips,
        world,
        mod_ui,
        ..
    } = &mut *game;
    // FUN_1403b89a0 -> FUN_14040a0a0: standing on an object's mesh,
    // its last move carries Sora along and turns him with it. The
    // carry is FUN_1403b9090's own argument, not part of the push.
    sora.player.ride_carry = [0.; 3];
    if let RoomWorld::Map(map) = world
        && let Ok(mut s) = map.ride_log.solve.lock()
    {
        *s = None;
        map.ride_log
            .edge_refused
            .store(false, std::sync::atomic::Ordering::Relaxed);
    }
    if let RoomWorld::Map(map) = world
        && let Some((carry, turn)) = map.ride(Vec3::from_array(sora.player.position))
    {
        sora.player.ride_carry = carry.to_array();
        sora.player.yaw += turn;
        rode = Some((carry, turn));
    }
    // [Rewrite debug] The debug menu's move speed (100 % by default), and
    // what code mods hold of his speed, jump and fastest fall
    // (`player_tune`, host API 1.16).
    let [speed, jump, fall] = mod_ui.acts.tune;
    sora.player.jump_scale = jump;
    let scaled;
    let params = match player::debug_config::percent(&player::debug_config::MOVE_SPEED) {
        100 if speed == 1. && fall == 1. => &*params,
        p => {
            let k = p as f32 / 100. * speed;
            scaled = player::Params {
                walk_speed: params.walk_speed * k,
                run_speed: params.run_speed * k,
                fall_max: params.fall_max * fall,
                ..*params
            };
            &scaled
        }
    };
    let step = sora.player.tick(input, params, clips, world);
    // [Log] FUN_1403bab20 held Sora at an edge this tick off a ride
    // (a range 0x1d, a knock-slide); a ride's own refusals are in
    // `sora_rides`.
    if rode.is_none() && player::World::last_edge_refused(&game.world) {
        let p = &game.sora.player;
        let record = serde_json::json!({"event":"sora_edge_held","tick":tick,
            "position":p.position,"knock":p.knock.is_some()});
        game.event(record);
    }
    if let Some((carry, turn)) = rode {
        let (on, solve) = match &game.world {
            RoomWorld::Map(map) => {
                let solve = map.ride_log.solve.lock().ok().and_then(|s| *s);
                (map.riding(), solve)
            }
            RoomWorld::Triangles(_) => (None, None),
        };
        let record = serde_json::json!({"event":"sora_rides","tick":tick,
            "carry":carry.to_array(),"turn":turn,"on":on,"solve":solve,
            "position":game.sora.player.position,"air":game.sora.player.in_air()});
        game.event(record);
    }
    step
}

/// The lock-on this tick (the lock toggle, the cycle, an attack's
/// acquisition), its sounds, and what Sora's step aims at: the target
/// (centre minus Sora, reach), the hop's vector (FUN_1403d7520), the
/// target's shapes and the nearby ones.
#[allow(clippy::type_complexity)]
fn lock_on(
    game: &mut Game,
    gallery: &enemy_gallery::EnemyGallery,
    targeting: &mut enemy_target::Targeting,
    attack: bool,
    tick: u64,
) -> (
    Option<[f32; 4]>,
    Option<[f32; 3]>,
    Vec<player::ptya::Target>,
    [Option<player::ptya::Target>; 4],
) {
    let toggle = std::mem::take(&mut game.input_queues.lock_queued);
    if toggle {
        game.target_state.camera_watch = None;
    }
    let cycle = std::mem::take(&mut game.input_queues.cycle_queued);
    let before = targeting.holder.target;
    // A script's `trap_player_lockon` sets the lock first.
    if let Some((mode, serial)) = enemy::world::take_player_lock() {
        let found = enemy_target::force(game, gallery, targeting, mode, serial);
        game.event(
            serde_json::json!({"event":"script_lockon","tick":tick,"mode":mode,
            "serial":serial,"found":found}),
        );
    }
    let mut selected = enemy_target::select(game, gallery, targeting, toggle, cycle, 1.);
    if attack {
        selected = enemy_target::acquire(game, gallery, targeting);
    }
    if before != selected.id || toggle || cycle {
        game.event(serde_json::json!({"event":"target_changed","tick":tick,"target":format!("{:?}",selected.id),"locked":selected.locked}));
    }
    game.target_state.selected_target = selected.target.map(|t| t.centre);
    // The lock plays se000 #7 as it engages (also when the lock moves to
    // another actor) and #8 when the toggle or an untargetable target releases it.
    let other_actor = match (before, selected.id) {
        (
            Some(enemy_target::TargetId::Gallery(a, _)),
            Some(enemy_target::TargetId::Gallery(b, _)),
        ) => a != b,
        (Some(old), Some(new)) => std::mem::discriminant(&old) != std::mem::discriminant(&new),
        _ => false,
    };
    if selected.locked && (!game.target_state.target_locked || other_actor) {
        game.sound_requests.sound_queue.push((SE_LOCK, "lock_on"));
        // FUN_1403dd650 state 2 / FUN_1403dcd70: FUN_1403aabe0(0x9e, the
        // locked object's spawn serial, FUN_1403b5bf0: its spawn record's
        // +0x1e, 0 with none). TT07_MS105 waits for it.
        let serial = match selected.id {
            Some(enemy_target::TargetId::Gallery(a, _)) => gallery
                .actors
                .iter()
                .find(|x| x.id == a)
                .and_then(|x| match x.battle.as_ref().map(|b| &b.brain) {
                    Some(enemy_battle::Brain::Script(brain)) => {
                        Some(i32::from(brain.spawn_serial()))
                    }
                    _ => None,
                })
                .unwrap_or(0),
            _ => 0,
        };
        game.world_signals.mission_signals.push((LOCK_ON, serial));
    } else if !selected.locked
        && game.target_state.target_locked
        && (toggle
            || before.is_some_and(|id| enemy_target::untargetable_but_present(game, gallery, id)))
    {
        game.sound_requests
            .sound_queue
            .push((SE_UNLOCK, "lock_off"));
    }
    game.target_state.target_locked = selected.locked;
    // FUN_1403d7520: the hop's vector is the target's TARGET point minus
    // Sora's own (his TARGET shape's point, not his feet).
    let hop_vector = selected.target.map(|s| {
        let p = enemy_target::player_targetcentre(game).unwrap_or(game.sora.player.position);
        [s.centre[0] - p[0], s.centre[1] - p[1], s.centre[2] - p[2]]
    });
    let target = selected.target.map(|s| {
        let p = game.sora.player.position;
        [
            s.centre[0] - p[0],
            s.centre[1] - p[1],
            s.centre[2] - p[2],
            game.enemy
                .as_ref()
                .map_or(s.radius, |rt| match selected.id {
                    Some(enemy_target::TargetId::Legacy(_)) => rt.target_reach,
                    _ => s.radius + rt.sora_target_radius,
                }),
        ]
    });
    let shapes = selected.shapes;
    let mut nearby = [None; 4];
    for (slot, t) in nearby.iter_mut().zip(&shapes) {
        *slot = Some(*t);
    }
    (target, hop_vector, shapes, nearby)
}

/// The field's presses after the locks (`field_presses`).
struct FieldPresses {
    talking: bool,
    stick: Vec2,
    stick_up: bool,
    direction: Vec2,
    jump: bool,
    decide: bool,
    up: bool,
    down: bool,
    back: bool,
    left: bool,
    right: bool,
    face: u8,
}

/// The field's presses this tick after the locks: talk, an area change, a
/// ride or a summon's hold zero them; a won mission dims the commands; first
/// person stops the stick; the tour aids drop Sora or point the stick; the
/// camera turns the stick into a direction; unattended area runs head for
/// an exit; the deck's queued presses, and Mickey's Pearl.
#[allow(clippy::too_many_arguments)]
fn field_presses(
    game: &mut Game,
    rig: &CameraRig,
    area: Option<&AreaRes>,
    held: (
        &skateboard_room::Boards,
        &minigame_room::MinigameLink,
        &pooh_room::PoohLink,
    ),
    (stick, jump, decide, up, down): (Vec2, bool, bool, bool, bool),
    deck_buttons: field_command_menu::Buttons,
    tick: u64,
) -> FieldPresses {
    let (boards, minigames, pooh) = held;
    // Field talk locks control (player+0xdc8 → +0x40 bit 0); an area
    // change turns the pad off from the jump (FUN_140152990 ->
    // FUN_14039b640) to the arrival, which turns it on before the opening
    // starts (FUN_140152cd0 -> FUN_14039b6d0): Sora moves as the iris opens.
    // FUN_1403de460 holds Sora (player +0x120 |= 0x104) until the summon is
    // out (FUN_1403de610 clears it).
    let talking = game.talking
        || super::room_area::field_held(area)
        || boards.riding()
        || carpet_room::riding()
        || super::nm_gun::riding()
        || minigames.holds_sora(pooh)
        || game.summon.as_ref().is_some_and(|s| s.holds_sora);
    let (stick, jump, decide) = if talking {
        (Vec2::ZERO, false, false)
    } else {
        (stick, jump, decide)
    };
    // A won mission locks the commands (DAT_142a11400 bit 1 dims every row
    // without flag bit 5, FUN_1403b6cf0).
    let decide = decide && !game.battle_rules.battle_won;
    let (up, down) = if talking { (false, false) } else { (up, down) };
    // First person: the "is moving" predicates the idle and run states test
    // (FUN_1403a7830, FUN_1403a8f00) are false, so the left stick starts no
    // walk or run [I: read from those two predicates, not from a capture].
    let stick = if rig.camera.first_person {
        Vec2::ZERO
    } else {
        stick
    };
    // [Tour aid] `KH2RW_TOUR_HANG=x,y,z,yaw,drop,climb`: Sora is dropped at
    // (x, y, z) facing `yaw` on tick `drop` and the stick points up for ten
    // ticks from `climb`.
    let tour_hang = tour_hang();
    if let Some(t) = tour_hang
        && tick == t.drop
    {
        game.sora.player.tour_drop(t.at, t.yaw);
    }
    // [Tour aid] `KH2RW_TOUR_RIDE=<tick>,<actor>[,<stick from>]`: on `tick`
    // Sora is dropped 60 above the middle of the actor's largest floor
    // polygon, to ride its meshes; from `stick from` the stick pushes
    // forward, toward an edge.
    let tour_ride = tour_ride();
    if let Some((at, actor, _)) = tour_ride
        && tick == at
        && let RoomWorld::Map(map) = &game.world
    {
        let point = map.collider_floor_point(actor);
        if let Some([x, y, z]) = point {
            let yaw = game.sora.player.yaw;
            game.sora.player.tour_drop([x, y + 60., z], yaw);
        }
        let record =
            serde_json::json!({"event":"tour_ride_drop","tick":tick,"actor":actor,"at":point});
        game.event(record);
    }
    let stick = match tour_ride {
        // `KH2RW_TOUR_RIDE_STICK=<x>,<y>`: another stick than straight up.
        Some((_, _, Some(from))) if tick >= from => visual::env::var("KH2RW_TOUR_RIDE_STICK")
            .map(str::to_owned)
            .and_then(|v| {
                let (x, y) = v.split_once(',')?;
                Some(Vec2::new(x.trim().parse().ok()?, y.trim().parse().ok()?))
            })
            .unwrap_or(Vec2::Y),
        _ => stick,
    };
    let stick = match tour_hang {
        Some(t) if (t.climb..t.climb + 10).contains(&tick) => Vec2::Y,
        _ => stick,
    };
    // The raw stick pointing up (pad +0xb54 < 0 with a magnitude): the
    // ledge hang's climb request (FUN_1403a8fa0, action 2).
    let stick_up = stick.y > 0. && stick.length() > 0.;
    // Camera-relative stick: forward is the view direction on the ground,
    // right is screen right.
    let eye = from_world(rig.camera.eye);
    let look_at = from_world(rig.camera.look_at);
    let forward = (look_at - eye).xz().normalize_or(Vec2::NEG_Y);
    let right = Vec2::new(-forward.y, forward.x);
    let direction = forward * stick.y + right * stick.x;
    // Unattended area runs head for an exit that does not lead back to the
    // previous area, so each run walks a chain of areas (not in a room
    // whose story step the story drive waits for, `story_drive::hold`).
    let (direction, stick) = match area
        .filter(|a| a.explore && game.unattended.autoplay.is_some() && !super::story_drive::hold())
    {
        // (Also while the next area opens: the pad is on again.)
        Some(a) if a.pending.is_none() && !super::room_area::field_held(Some(a)) => {
            let p = game.sora.player.position;
            match area::exit_target(&a.current.state, a.previous, [p[0], p[2]]) {
                Some(d) => (Vec2::from_array(d), Vec2::Y),
                None => (direction, stick),
            }
        }
        _ => (direction, stick),
    };
    // [Test aid] `KH2RW_ROOM_STAY=1`: an unattended run stands still.
    let (direction, stick) =
        if game.unattended.autoplay.is_some() && super::room_launch::stay_test() {
            (Vec2::ZERO, Vec2::ZERO)
        } else {
            (direction, stick)
        };
    // [Tour aid] `KH2RW_TOUR_GOTO` with a distance walks him into the zone.
    let (direction, stick) = match super::area_enemies::tour_walk(tick) {
        Some(way) => (Vec2::from_array(way), Vec2::Y),
        None => (direction, stick),
    };
    // [Test aid] A fight the story drive plays: he runs at the nearest
    // fighter (`story_drive::chase`).
    let (direction, stick) = match super::story_drive::chase() {
        Some(way) => (Vec2::from_array(way), Vec2::Y),
        None => (direction, stick),
    };
    // The decide button executes the command under the cursor; Attack
    // (icon 1) is the only command this room implements.
    let back =
        (std::mem::take(&mut game.input_queues.back_queued) || deck_buttons.back) && !talking;
    let left =
        (std::mem::take(&mut game.input_queues.deck_queued) || deck_buttons.left) && !talking;
    let right =
        (std::mem::take(&mut game.input_queues.open_queued) || deck_buttons.right) && !talking;
    let face = if talking {
        0
    } else {
        std::mem::take(&mut game.input_queues.face_queued) | deck_buttons.face
    };
    // Mickey's deck (mode 1, DAT_1405cc458): Square takes Pearl.
    let face = if game.mickey.as_ref().is_some_and(|m| !m.fell)
        && face & player::mickey::PEARL_FACE_BIT != 0
    {
        mickey::press(&mut *game, player::mickey::command::PEARL);
        face & !player::mickey::PEARL_FACE_BIT
    } else {
        face
    };
    FieldPresses {
        talking,
        stick,
        stick_up,
        direction,
        jump,
        decide,
        up,
        down,
        back,
        left,
        right,
        face,
    }
}

/// L1 + face button: the shortcut's command (a spell's level-1 command id
/// stands for the spell of its magic type, FUN_1403b68b0); a row that cannot
/// be used only plays the error sound (FUN_1403b21d0). Returns the spell cast
/// and the item slot used, over the menu's `menu_item`.
fn shortcut_command(
    game: &mut Game,
    talking: bool,
    mut menu_item: Option<usize>,
) -> (Option<u8>, Option<usize>) {
    let slot = std::mem::take(&mut game.input_queues.shortcut_queued);
    let slot = if game.reaction.input_off { 0 } else { slot };
    let mut cast = None;
    // FUN_1403b21d0: a row that cannot be used only plays the error sound.
    let shortcut_colour = (slot != 0).then(|| {
        shortcut_menu::rows(game)
            .get(slot.trailing_zeros() as usize)
            .map_or(0, |r| r.colour)
    });
    if shortcut_colour.is_some_and(|c| matches!(c, 5 | 6)) {
        game.sound_requests.sound_queue.push((5, "menu_denied"));
    }
    if slot != 0 && !talking && shortcut_colour.is_some_and(|c| c < 4) {
        let k = slot.trailing_zeros() as usize;
        let cmd = game.sora_record.shortcuts[k];
        // FUN_1403f22e0: a shortcut's Cure heals Sora, with no party list.
        game.party_state.cure_target = 0;
        // FUN_1403f29e0: in Limit Form every non-item slot is a limit.
        let item = game
            .magic
            .as_ref()
            .and_then(|m| m.src.commands.get(&cmd))
            .is_some_and(|c| c.execute == 3);
        if !item
            && let Some(d) = game.drive.as_mut()
            && d.limit_form()
        {
            d.limit_request = player::limit_form::LIMITS.get(k).copied();
        }
        let cmd = if game.drive.as_ref().is_some_and(|d| d.limit_form()) && !item {
            0
        } else {
            cmd
        };
        cast = game
            .magic
            .as_ref()
            .and_then(|m| m.src.commands.get(&cmd))
            .filter(|c| c.execute == 2)
            .map(|c| c.argument as u8);
        // An item shortcut uses the slot holding that item's command.
        if cast.is_none() {
            menu_item =
                menu_item.or_else(|| game.items.as_ref().and_then(|it| it.slot_for_command(cmd)));
        }
    }
    (cast, menu_item)
}

/// Magic Lock-On (FUN_1403aa560 from FUN_1403c5170): Fire, Blizzard,
/// Thunder and Magnet without a target choose one as an attack does and
/// lock it.
fn magic_lock_on(
    game: &mut Game,
    gallery: &enemy_gallery::EnemyGallery,
    targeting: &mut enemy_target::Targeting,
    cast: Option<u8>,
    talking: bool,
    tick: u64,
) {
    // Magic Lock-On (FUN_1403aa560 from FUN_1403c5170): Fire, Blizzard,
    // Thunder and Magnet without a target choose one as an attack does and
    // lock it.
    if let Some(t) = cast
        && !talking
        && matches!(
            game.magic.as_ref().map_or(t, |m| m.program(t)),
            magic::FIRE | magic::BLIZZARD | magic::THUNDER | magic::MAGNET
        )
        && game
            .sora
            .player
            .abilities
            .has(abilities::bit::MAGIC_LOCK_ON)
        && game.target_state.selected_target.is_none()
    {
        let chosen = enemy_target::acquire(game, gallery, targeting);
        game.target_state.selected_target = chosen.target.map(|s| s.centre);
        game.target_state.target_locked = chosen.locked;
        let count = enemy_target::candidates(game, gallery, None).len();
        let enemy_state = game.enemy.as_ref().map(|r| {
            (
                r.enabled,
                r.enemy.targetable(),
                r.enemy.hp,
                r.enemy.motion,
                r.targets.len(),
                r.clips.0.contains_key(&r.enemy.motion),
            )
        });
        game.event(serde_json::json!({"event":"magic_lock_on","tick":tick,
            "target":format!("{:?}", chosen.id),"locked":chosen.locked,
            "candidates":count,
            "params":gallery.target_params.is_some(),
            "enemy":enemy_state}));
    }
}

/// The commands taken this tick: a replica's go with its input (returned);
/// otherwise the spell is cast through the room's hook and the item used.
fn issue_commands(
    game: &mut Game,
    (cast, menu_item): (Option<u8>, Option<usize>),
    talking: bool,
    cast_hook: fn(&mut Game, u8, u64),
    tick: u64,
) -> rival::Command {
    // A replica's commands go with its input.
    let mut replica_command = rival::Command::None;
    if game.replica {
        if let Some(t) = cast.filter(|_| !talking) {
            replica_command = rival::Command::Cast(t);
        } else if let Some(slot) = menu_item.filter(|_| !talking) {
            replica_command = rival::Command::Item(slot as u8);
        } else if let Some(form) = game.drive.as_mut().and_then(|d| d.request.take()) {
            replica_command = rival::Command::Drive(form);
        }
    } else {
        if let Some(t) = cast
            && !talking
        {
            cast_hook(&mut *game, t, tick);
        }
        if let Some(slot) = menu_item
            && !talking
        {
            item_room::request(&mut *game, slot, tick);
        }
    }
    replica_command
}

/// Right after Sora's step: a captor's land motion, the scripts' object
/// cameras as the current event, the Keyblades, the Magic tour's probes and
/// the map's effects once the area is in.
fn after_sora_step(
    game: &mut Game,
    gallery: &enemy_gallery::EnemyGallery,
    area: Option<&AreaRes>,
    landed: bool,
    tick: u64,
) {
    // A captor's land motion on touching down (sora_capture.rs).
    sora_capture::after_tick(&mut *game, landed);
    // The scripts' object cameras: one current event for every script.
    let script_brain = |b: &enemy_battle::Brain| match b {
        enemy_battle::Brain::Script(s) => s.camera_event_running(),
        _ => false,
    };
    game.current_event.script_camera = gallery
        .actors
        .iter()
        .filter_map(|a| a.battle.as_ref())
        .any(|b| script_brain(&b.brain))
        || game
            .mission
            .as_ref()
            .is_some_and(boss::Mission::script_camera);
    current_event::tick(&mut *game);
    keyblade_tick(&mut *game, tick);
    if game.tours.magic && magic_tour::probing(tick, game.unattended.magic_shift) {
        let p = &game.sora.player;
        let record = serde_json::json!({"event":"move_probe","tick":tick,
            "action":format!("{:?}", p.action),"motion":p.motion_id(&game.clips),
            "frame":p.motion_frame(&game.clips),"position":p.position,"yaw":p.yaw,
            "combo":[p.combo.step,p.combo.finish],"invulnerable":p.range_invulnerable(&game.clips),
            "enemy":game.enemy.as_ref().map(|rt| rt.enemy.position)});
        game.event(record);
    }
    if game.fx_state.map_fx_pending
        && let Some(a) = area
    {
        game.fx_state.map_fx_pending = false;
        game.fx_state.map_pax = a.current.pax.clone();
        if let Some(pax) = a.current.pax.clone() {
            start_map_effects(&mut *game, &pax, a.bg_mask, None);
        }
    }
}

/// Sora's step this tick: a party limit's scene, else the summon's decks
/// and offers and then a summon's limit, a replica's input, the room's own
/// step hook or his own step.
#[allow(clippy::too_many_arguments)]
fn sora_step(
    game: &mut Game,
    input: &Input,
    replica_command: rival::Command,
    buttons: extension::ExtraButtons,
    frozen: bool,
    direction: Vec2,
    room_hooks: &extension::RoomHooks,
    tick: u64,
) -> player::Step {
    if game.limits.party_limit.is_some() {
        // The manager's record 1 taken with Triangle (reaction_command.rs).
        let rc = game
            .reaction
            .pressed(player::reaction_command::Source::Offered)
            .is_some();
        let decide = std::mem::take(&mut game.limits.limit_decide);
        let stick = [direction.x, 0., direction.y];
        party_limit::tick(&mut *game, tick, rc, decide, stick)
    } else {
        // The summon's offers: a decided row, or the reaction button on its
        // record 1, starts or carries on its limit.
        let offered = summon::offers(game).is_some_and(|o| o[0].is_some());
        // [Tour setup] The special deck's Cross row (Chicken Little's shot);
        // Stitch's two rows and the reaction command in turn.
        let rotate = game.tours.summon && summon::special_mode(game) == Some(4);
        let turn = summon_tour::rotation(tick);
        let special = if rotate {
            turn
        } else {
            summon::special_deck(game).and_then(|r| r.iter().position(|x| x.1 == 4))
        };
        let decide = std::mem::take(&mut game.limits.limit_decide).or_else(|| {
            game.tours
                .summon
                .then(|| summon_tour::follow_up(tick, offered, special))
                .flatten()
        });
        game.summon_stick = [direction.x, 0., direction.y];
        // The battle flag, and a Drive form, which holds the stance
        // (FUN_1403ba460).
        game.sora.player.battle_flag =
            second_deck::battle(game) || game.drive.as_ref().is_some_and(|d| d.active);
        let rc = game
            .reaction
            .pressed(player::reaction_command::Source::Offered)
            .is_some_and(|c| summon::offers(game).is_some_and(|o| o[1] == Some(c)));
        summon::decide(&mut *game, tick, if rc { Some(1) } else { decide });
        if summon::sora_in_limit(&mut *game) {
            player::Step::default()
        } else if game.replica {
            // Another instance moves this Sora; it gets the input.
            (room_hooks.replica_input)(&mut *game, input, replica_command, buttons, frozen, tick);
            player::Step::default()
        } else if let Some(step) = (room_hooks.sora_step)(&mut *game, input, buttons, tick) {
            step
        } else {
            sora_own_step(&mut *game, input, tick)
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn simulate(
    mut rig: ResMut<CameraRig>,
    mut game: ResMut<Game>,
    hud: Option<ResMut<Hud>>,
    mut area: Option<ResMut<AreaRes>>,
    mut camp: Option<ResMut<CampRes>>,
    gallery: Res<enemy_gallery::EnemyGallery>,
    mut targeting: ResMut<enemy_target::Targeting>,
    mut boards: ResMut<skateboard_room::Boards>,
    pooh: Res<pooh_room::PoohLink>,
    mut minigames: ResMut<minigame_room::MinigameLink>,
    tutorial: Option<Res<super::field_tutorial::FieldTutorial>>,
) {
    // A created hit's hit stop: Sora, the camera and the room's tick hold
    // still here for its ticks (the enemies in `enemy_battle::tick`;
    // effects, summons and the HUD keep playing); presses stay queued for
    // the tick after. Only a created move's hits have one. [rewrite design]
    if game.move_runner.hold() {
        return;
    }
    let tick = game.tick;
    // Every owned Drive form's kit is built ahead, one at a time off the
    // main thread, so pressing Drive never waits on its load: the swap
    // comes when the change task allows it (FUN_14040d000's 30 frames, or
    // the end of motion 0x34), not when a 0.5-1.8 s build ends. [Rewrite
    // bookkeeping: the original loads the form's object at the command
    // (FUN_1403e0630) from its own resident data.]
    if let Some(d) = game.drive.as_mut() {
        d.preload();
    }
    // The unattended runs press here in place of the pad (tour_input.rs).
    let deck = tour_input::deck(
        &mut game,
        hud.as_ref().and_then(|h| h.menu.as_ref()).map(|m| &m.menu),
        tick,
    );
    let deck_buttons = deck.buttons;
    let scripted_menu = deck.scripted;
    // A field talk's Up, Down and Decide stay queued for its window's
    // choice (`talk_tick`, after this system); `field_presses` keeps them
    // from Sora. A talk reads the queues even in a tour, as an unattended
    // run's choice presses arrive there like a person's.
    let talking = game.talking;
    let (up, down) = tour_input::up_down(&game, &deck, tick)
        .filter(|_| !talking)
        .unwrap_or_else(|| game.input_queues.take_menu_up_down(talking));
    let field_tour = tour_input::field(&game, &deck, tick).filter(|_| !talking);
    let (stick, jump, decide) = field_tour.unwrap_or_else(|| {
        // The left-stick vector past the game's 60-unit dead zone (up is
        // negative in PADDATA), magnitude capped at 1.
        let [x, y, magnitude] = controller::analog(game.input_queues.pad_data.left);
        let stick = Vec2::new(x, -y).normalize_or_zero() * magnitude;
        let (jump, decide) = game.input_queues.take_jump_decide(talking);
        (stick, jump, decide)
    });
    game.input_queues.decide_now = decide;
    let FieldPresses {
        talking,
        stick,
        stick_up,
        direction,
        jump,
        decide,
        up,
        down,
        back,
        left,
        right,
        face,
    } = field_presses(
        &mut game,
        &rig,
        area.as_deref(),
        (&boards, &minigames, &pooh),
        (stick, jump, decide, up, down),
        deck_buttons,
        tick,
    );
    // The limit, deck and summon tours' setup (tour_input.rs).
    tour_input::setup(&mut game, tick);
    let world_index = area.as_deref().map(|a| a.current.world);
    let menu = command_menu(
        &mut game,
        hud,
        &gallery,
        world_index,
        decide,
        DeckInput {
            up,
            down,
            back,
            left,
            right,
            face,
            talking,
            scripted_menu,
        },
        (&mut boards, &mut minigames),
    );
    let (attack, sub_was_open, menu_cast, menu_item, denied, cursor_moved) = (
        menu.attack,
        menu.sub_was_open,
        menu.cast,
        menu.item,
        menu.denied,
        menu.cursor_moved,
    );
    // Circle backs out of a submenu instead of jumping.
    let jump = jump && !sub_was_open;
    // Cursor moves play system sound 1 (FUN_1403bc640/FUN_1403b11e0).
    if cursor_moved {
        game.sound_requests
            .sound_queue
            .push((SE_CURSOR, "menu_cursor"));
    }
    if denied {
        game.sound_requests.sound_queue.push((5, "menu_denied"));
    }
    // Guard (Square): F or the pad's west button; unattended runs guard
    // just before two of the Shadow's claws.
    let guard = if game.unattended.autoplay.is_some() {
        let claw = game.enemy.as_ref().is_some_and(|rt| {
            matches!(
                rt.enemy.current_act(),
                Some(shadow::ActKind::ClawL | shadow::ActKind::ClawR | shadow::ActKind::ClawF)
            )
        });
        let guarding = matches!(game.sora.player.action, Action::Guard | Action::GuardRecoil);
        !game.tours.magic
            && !game.tours.sephiroth
            && !super::room_input::autoplay_quiet()
            && AUTOPLAY_GUARDS.contains(&tick)
            || game.tours.limit_form && limit_form_tour::guard(tick, claw, guarding)
            || game.tours.magic && magic_tour::guard(tick, game.unattended.magic_shift).0
            || game.tours.enemy_battle
                && enemy_battle_tour::guard_pressed(tick)
                && !ride_tour_holds(tick)
            || super::story_fights::guard(tick)
    } else {
        std::mem::take(&mut game.input_queues.guard_queued)
    } && !talking;
    // The Jump button up this tick (logical 0x100 not held): cuts a rising
    // jump. Unattended runs hold it.
    let jump_up = game.unattended.autoplay.is_none() && game.input_queues.pad.held & 0x100 == 0;
    let (target, hop_vector, shapes, nearby) =
        lock_on(&mut game, &gallery, &mut targeting, attack, tick);
    // An outside driver: a hold, a bench, a script, two more buttons.
    let room_hooks = hooks();
    // A code mod's control lock counts as a hold (mod_hooks.rs).
    let frozen = (room_hooks.frozen)(&game) || crate::mods::code::gate().0;
    let drive = (room_hooks.drive)(&mut game, tick);
    let bench = drive.bench;
    let (direction, attack, jump, guard) = match bench {
        Some(p) => (Vec2::from_array(p.direction), p.attack, false, false),
        None => (direction, attack, jump, guard),
    };
    let script = drive.script;
    let (direction, attack, jump, guard, jump_up) = match script {
        Some(p) => (
            Vec2::from_array(p.direction),
            p.attack,
            p.jump,
            p.guard,
            !p.jump_held,
        ),
        None => (direction, attack, jump, guard, jump_up),
    };
    let buttons = extension::ExtraButtons {
        shotlock: drive.buttons.shotlock && !frozen,
        flow: drive.buttons.flow && !frozen,
    };
    let blocked = |bit| crate::mods::code::blocked(bit);
    use code_mods::frame::block;
    let move_blocked = blocked(block::MOVE);
    let input = Input {
        direction: if frozen || move_blocked {
            [0.; 2]
        } else {
            direction.to_array()
        },
        jump: jump && !frozen && !blocked(block::JUMP),
        jump_up: jump_up && !frozen,
        attack: attack && !frozen && !blocked(block::ATTACK),
        guard: guard && !frozen && !blocked(block::GUARD),
        // Square held (logical 0x200).
        guard_held: !frozen
            && (game.unattended.autoplay.is_none() && game.input_queues.pad.held & 0x200 != 0
                || script.is_some_and(|p| p.guard_held)
                || game.tours.magic && magic_tour::guard(tick, game.unattended.magic_shift).1),
        target: target.map(|t| [t[0], t[2]]),
        hop_vector,
        target_reach: target.map_or(0., |t| t[3]),
        target_shape: shapes.first().copied(),
        nearby,
        probe_blocked: false,
        stick_up: !frozen && !move_blocked && stick_up,
    };
    // L1 + face button: the shortcut's command (a spell's level-1 command id
    // stands for the spell of its magic type, FUN_1403b68b0). Unattended
    // runs cast Fire, Thunder, Blizzard and Cure on fixed ticks.
    let (mut cast, mut menu_item) = shortcut_command(&mut game, talking, menu_item);
    // The tours' and the autoplay's spells and items (tour_input.rs).
    (cast, menu_item) = tour_input::casts(&mut game, tick, (cast, menu_item), room_hooks.layer_on);
    // A code mod's commands for Sora (host API 1.16): each is taken where
    // the player's own would be, and passes the same checks below.
    (cast, menu_item) = super::mod_acts::commands(
        &mut game,
        (cast, menu_item),
        frozen || talking || crate::mods::code::blocked(code_mods::frame::block::COMMANDS),
    );
    // The bench's spells, item and Drive, and no others (the unattended
    // script's would take their turns).
    let (cast, menu_item) = if drive.commands_only {
        match bench.map(|p| p.command) {
            Some(rival::Command::Cast(t)) => (Some(t), None),
            Some(rival::Command::Item(slot)) => (None, Some(slot as usize)),
            Some(rival::Command::Drive(form)) => {
                if let Some(d) = game.drive.as_mut().filter(|_| !frozen) {
                    d.request = Some(form);
                }
                (None, None)
            }
            _ => (None, None),
        }
    } else {
        (cast.or(menu_cast), menu_item)
    };
    let commands_blocked = blocked(block::COMMANDS);
    let cast = cast.filter(|_| !frozen && !commands_blocked);
    let menu_item = menu_item.filter(|_| !frozen && !commands_blocked);
    // Spells and items a form disables are refused (FUN_1403b6cb0).
    let (cast, menu_item) = match game.drive.as_ref() {
        Some(d) => (
            cast.filter(|_| !d.masked(2)),
            menu_item.filter(|_| !d.masked(3)),
        ),
        None => (cast, menu_item),
    };
    magic_lock_on(&mut game, &gallery, &mut targeting, cast, talking, tick);
    // A driver's script's spells.
    let cast = cast.or(match script {
        Some(p) if !frozen => match p.command {
            rival::Command::Cast(t) => Some(t),
            _ => None,
        },
        _ => None,
    });
    // One who lies there takes none, whoever asks (his menu, a shortcut, a
    // mod): its motion would stand him up in place of the fallen one.
    let (cast, menu_item) = if game.sora.player.dead() {
        if let Some(d) = game.drive.as_mut() {
            (d.request, d.limit_request) = (None, None);
        }
        game.limits.limit_request = None;
        game.summon_asks.summon_request = None;
        (None, None)
    } else {
        (cast, menu_item)
    };
    // A replica's commands go with its input.
    let replica_command =
        issue_commands(&mut game, (cast, menu_item), talking, room_hooks.cast, tick);
    // A party limit asked for from the second deck starts here
    // (FUN_1403d8b40); while it runs its scene moves Sora.
    if let Some(cmd) = game.limits.limit_request.take()
        && game.limits.party_limit.is_none()
        && let Err(e) = party_limit::start(&mut game, cmd, tick)
    {
        game.event(
            serde_json::json!({"event":"party_limit_refused","tick":tick,
            "command":cmd,"error":e}),
        );
    }
    super::mod_acts::attack(&mut game, &input, talking);
    move_runner::push(&mut game);
    let step = sora_step(
        &mut game,
        &input,
        replica_command,
        buttons,
        frozen,
        direction,
        room_hooks,
        tick,
    );
    after_sora_step(&mut game, &gallery, area.as_deref(), step.landed, tick);
    // The joiner simulates nothing: the host's snapshots carry it all.
    if !game.replica {
        field_after_step(
            &mut game,
            area.as_deref_mut(),
            camp.as_deref_mut(),
            &gallery,
            &mut boards,
            room_hooks.after_magic,
            (direction, stick),
            tick,
        );
    }
    // FUN_1403a8e90, Sora's follow gate for mode 6: shut while an area change
    // runs (FUN_140152940: DAT_1409ba928, the change task FUN_140152990 /
    // FUN_140152a90), while the system tutorial window is up (FUN_1403bbea0:
    // DAT_142a16328, YS::WINDOW_SYSTEM_TUTORIAL) or while the scripts' status
    // bit 20 holds, or while a mission has ended (FUN_1403a3a70: mission +4
    // bit 4, which its end sequences set and `trap_mission_return` clears),
    // or while Sora's control is off (FUN_1403bfa40: bit 0 of DAT_142a171e8,
    // his type index being 0; scripts set it with `func_obj_control_off(0)`).
    // The engine's own setters of that bit (an event's start and end, a
    // talk's) are in current_event.rs. FUN_1403bfa40 also shuts it on
    // Sora's +0x124 bit 21: the engine sets it in Sora's special motion
    // routines FUN_1404150e0 / FUN_140415500 / FUN_140415b40 /
    // FUN_140415c20 / FUN_140415ff0 [U: not modelled], and a script with
    // `obj_set_flag(Sora, 53)`. Sora's +0x9b8 bit 7 is taken as set.
    let follow_closed = area
        .as_deref()
        .is_some_and(|a| a.pending.is_some() || super::room_area::field_held(Some(a)))
        || tutorial.as_deref().is_some_and(|t| t.open())
        || game.mission_state.pete_curtain
        || enemy::world::control_off_test(0)
        || enemy::world::player_state_bit(21)
        || super::enemy_script::fighters_teamwork()
            .lock()
            .is_ok_and(|t| t.life.exists && t.life.ending);
    camera_tick(
        &mut game,
        &mut rig,
        tick,
        stick,
        &gallery,
        &targeting,
        follow_closed,
    );
    rig.fade.tick();
    rig.previous_position = game.sora.player.position;
    game.tick += 1;
    if let Some(action) = step.started {
        let position = game.sora.player.position;
        let armed = game.sora.player.armed;
        game.hit_state.action_started = game.tick;
        // A command Sora asked for (the manager's request): it ends a held
        // reaction command (FUN_1403a89a0).
        if !matches!(
            action,
            Action::Idle
                | Action::Walk
                | Action::Run
                | Action::Fall
                | Action::Land
                | Action::StanceSwitch
                | Action::Hurt(_)
        ) {
            game.reaction.request_made = true;
        }
        if game.logging() {
            let motion = game.sora.player.motion_id(&game.clips);
            let ptya_id = match action {
                Action::Attack(i) | Action::AirAttack(i) => Some(game.clips.records[i].id),
                _ => None,
            };
            let combo = [game.sora.player.combo.step, game.sora.player.combo.finish];
            game.event(
            serde_json::json!({"event":"action","tick":tick,"action":format!("{action:?}"),"armed":armed,
            "position":position,"landed":step.landed,"motion":motion,"ptya":ptya_id,"combo":combo}),
        );
        }
    }
    // The joiner's Sora sounds and raises dust on the host, which sends both.
    if !game.replica {
        sora_sounds(&mut game);
        sora_dust(&mut game);
    }
    sora_vibration(&mut game);
    if tick.is_multiple_of(60) && game.logging() {
        let (position, yaw, action) = (
            game.sora.player.position,
            game.sora.player.yaw,
            game.sora.player.action,
        );
        let enemy = game.enemy.as_ref().map(|e| {
            serde_json::json!({"position":e.enemy.position,"yaw":e.enemy.yaw,
                "hp":e.enemy.hp,"act":format!("{:?}", e.enemy.current_act()),"motion":e.enemy.motion})
        });
        game.event(
            serde_json::json!({"event":"state","tick":tick,"position":position,"yaw":yaw,
            "action":format!("{action:?}"),"camera_eye":rig.camera.eye,"camera_yaw":rig.camera.yaw,
            "camera_collision_triangles":rig.collision.polygons(),"camera_collision_hits":rig.collision_hits,"camera_sphere_cuts":follow_camera::SPHERE_CUTS.load(std::sync::atomic::Ordering::Relaxed),"camera_spheres":enemy_target::camera_spheres(&gallery, to_world).len(),
            "enemy":enemy,
            "npcs":area.as_deref().map(|a| a.current.npcs.iter().map(|n| serde_json::json!({
                "kind":a.source.kinds[n.kind].name,"position":n.position.to_array(),"yaw":n.yaw,
                "motion":n.ctl.motion,"talk":n.talk,"reaction":n.reaction,"alive":n.alive,"fade":n.fade,
                "serial":n.serial,"point":n.entity,"act":n.act_name(),
                "script":a.current.scripts.contains_key(&n.talk),
                "target":a.source.kinds[n.kind].target.is_some()})).collect::<Vec<_>>())}),
        );
    }
}

/// The tick's camera: its inputs (pad, mouse, unattended orbits), first
/// person and the zoom lock, the follow camera's step and the views that
/// replace it (limits, extensions), and Sora's fade with first person.
fn camera_tick(
    game: &mut Game,
    rig: &mut CameraRig,
    tick: u64,
    stick: Vec2,
    gallery: &enemy_gallery::EnemyGallery,
    targeting: &enemy_target::Targeting,
    follow_closed: bool,
) {
    let room_hooks = hooks();
    // Camera inputs: Q/E or J/L and the right stick turn, -/= zoom, C
    // recenters (test-room bindings for the original's camera buttons).
    let mut turn = 0f32;
    let mut zoom = 0f32;
    let mut right_stick = 0f32;
    let mut mouse_pitch = 0f32;
    if game.unattended.autoplay.is_some() {
        // Unattended runs orbit 180 degrees to check Sora from the front.
        if (660..720).contains(&tick) && !game.tours.sephiroth {
            turn = 1.;
        }
        // The survey looks all around each room.
        if game.unattended.room_survey {
            turn = 1.;
        }
    } else {
        // Camera bits (mode "A", right stick): yaw right 21 / left 20 and
        // height down 19 / up 18 scaled by the right stick's magnitude;
        // R3 (bit 17) recentres. Height drives the follow camera's radius
        // here [test-room mapping of the original height adjust].
        let held = game.input_queues.pad.held;
        let [_, _, magnitude] = controller::analog(game.input_queues.pad_data.right);
        right_stick = magnitude;
        let axis = |pos: u64, neg: u64| {
            ((held & pos != 0) as i32 - (held & neg != 0) as i32) as f32 * magnitude
        };
        turn = axis(0x20_0000, 0x10_0000);
        zoom = axis(0x8_0000, 0x4_0000);
        if game.input_queues.pad.pressed & 0x2_0000 != 0 {
            rig.recenter_queued = true;
        }
        // Mouse-look takes the right stick for a frame it moves in
        // (FUN_14039c180, FUN_140166100).
        if let Some(m) = input::mouse_look(std::mem::take(&mut rig.mouse_counts), rig.mouse_gain) {
            turn = m.turn;
            zoom = m.height;
            right_stick = m.turn.abs().max(m.height.abs()).min(1.);
            mouse_pitch = m.height;
        }
    }
    let mut camera = camera_input(
        &game.sora.player,
        rig.previous_position,
        game.params.run_speed,
    );
    // First person (camera mode 1, Select): FUN_140165110 enters on the press,
    // FUN_140165e30 reads the right stick's up/down bits (0xc0000) for the
    // pitch and R3 to level it, and the idle states (FUN_1403a70a0,
    // FUN_1403a9250) turn Sora in place by 3 degrees a frame while its left /
    // right bits (20, 21) are held and a command is possible.
    // [Tour aid] `KH2RW_TOUR_SELECT=<tick>,...`: Select is pressed then.
    let tour_select = visual::env::var("KH2RW_TOUR_SELECT").is_some_and(|v| {
        v.split(',')
            .any(|t| t.trim().parse::<u64>() == Ok(game.tick))
    });
    camera.select = game.input_queues.pad.pressed & 0x40_0000 != 0 || tour_select;
    camera.reset_pitch = game.input_queues.pad.pressed & 0x2_0000 != 0;
    camera.head_lift = game.params.head_height;
    camera.first_person_ok = first_person_allowed(&game.sora.player, &game.clips);
    if game.unattended.autoplay.is_none() && game.input_queues.pad.held & 0xc_0000 != 0 {
        let [_, y, magnitude] = controller::analog(game.input_queues.pad_data.right);
        camera.look = y * magnitude;
    }
    if mouse_pitch != 0. {
        camera.look = mouse_pitch;
    }
    if rig.camera.first_person
        && !game.sora.player.dead()
        && game.sora.player.can_command(&game.clips)
    {
        let held = game.input_queues.pad.held;
        let mut amount =
            (held & 0x20_0000 != 0) as i32 as f32 - (held & 0x10_0000 != 0) as i32 as f32;
        if amount == 0. {
            amount = turn.clamp(-1., 1.);
        }
        // A turn to the right lowers the scene yaw.
        game.sora.player.yaw -= amount * follow_camera::MANUAL_TURN;
        camera.player_forward =
            to_world([game.sora.player.yaw.sin(), 0., game.sora.player.yaw.cos()]);
    }
    camera.stick = [stick.x, -stick.y];
    camera.magnitude = stick.length().min(1.);
    camera.turn = turn.clamp(-1., 1.);
    camera.zoom = zoom.clamp(-1., 1.);
    camera.right_stick = right_stick;
    camera.recenter = std::mem::take(&mut rig.recenter_queued);
    // [Tour aid] `KH2RW_TOUR_ZOOM=<from>-<to>`: the right stick zooms out
    // over those ticks.
    if tour_zoom(game.tick) {
        camera.zoom = 1.;
        camera.right_stick = 1.;
    }
    // FUN_1403babf0: the zoom lock is flag 0x8 of Sora's current action
    // (the carpet ride, the merman's float); pad bit 32 (R2) keeps manual
    // zoom allowed through it.
    let action = zoom_action(game);
    camera.zoom_locked = action.is_some_and(player::player_class::action::zoom_locked);
    camera.zoom_override = game.input_queues.pad.held & (1 << 32) != 0;
    log_zoom_lock(game, action, camera.zoom_locked, rig.camera.radius);
    // Mode 3 ends with its object, or when the lock button changes mode.
    if game.target_state.camera_watch.is_some() && boss::watch_anchor(game, gallery).is_none() {
        game.target_state.camera_watch = None;
    }
    camera.watch_target = boss::watch_anchor(game, gallery).map(to_world);
    camera.scope = boss::scope_view(gallery).map(|(eye, look)| (to_world(eye), to_world(look)));
    camera.lock_target = if game.target_state.target_locked {
        targeting
            .holder
            .target
            .and_then(|id| enemy_target::camera_anchor(game, gallery, id))
            .map(to_world)
    } else {
        None
    };
    // Chicken Little's limit: camera mode 9 on his aim point
    // (FUN_140178760), turned to a target as it is locked.
    if let Some((aim, _, recenter)) = summon::aim_view(game) {
        camera.aim = Some(to_world(aim));
        camera.aim_recenter = recenter;
    }
    // FUN_1403b58c0: mode 6 casts its first frame's anchor ray to Sora's
    // HEAD shape, else his TARGET point.
    camera.hang_point = hang_point(game).map(|p| to_world(p.to_array()));
    camera.follow_closed = follow_closed;
    follow_hang(game, &mut rig.camera);
    if std::mem::take(&mut game.screen_state.camera_warp) {
        rig.camera.warp = true;
    }
    // A limit's camera event ended with op 0x31 (FUN_140177f20(1)): the
    // follow camera's current eye and look point become the event's last
    // view, and it eases on from there (FUN_140166100), its lens too: the
    // view's field of view and roll (+0x28 / +0x2c, FUN_140164d00).
    // A fighter's camera ended by `camera_cancel` with a nonzero argument
    // hands over the same way (FUN_140430be0 -> FUN_140177f20(1)).
    let cancelled = gallery
        .camera_hand_over
        .lock()
        .ok()
        .and_then(|mut v| v.take());
    if let Some(v) = cancelled.or(game
        .limits
        .limit_event
        .is_none()
        .then_some(game.screen_state.limit_camera)
        .flatten())
    {
        rig.camera.eye = to_world(v.eye.to_array());
        rig.camera.look_at = to_world(v.target.to_array());
        rig.camera.take_lens(v.fov, v.roll);
        game.event(
            serde_json::json!({"event":"limit_camera_hand_over","tick":tick,
            "eye":v.eye.to_array(),"target":v.target.to_array(),
            "fov":v.fov,"roll":v.roll,"cancel":cancelled.is_some()}),
        );
    }
    let CameraRig {
        camera: follow,
        collision,
        collision_hits,
        ..
    } = &mut *rig;
    let hits = std::cell::Cell::new(0);
    let spheres = enemy_target::camera_spheres(gallery, to_world);
    follow.tick_with(
        &camera,
        &|a, b| {
            let hit = collision.cast(a, b);
            hits.set(hits.get() + hit.is_some() as u64);
            hit
        },
        &spheres,
    );
    *collision_hits += hits.get();
    // An extension's camera over the follow camera.
    rig.extra_view = (room_hooks.camera_tick)(
        game,
        &extension::CameraFrame {
            turn,
            height: zoom,
            eye: from_world(rig.camera.eye),
            look: from_world(rig.camera.look_at),
            fov: rig.camera.vertical_fov(),
        },
    );
    // Sora fades out as first person starts and back in as it ends (the ramp
    // restarts from its far end each time, as FUN_1403b7810 does).
    if rig.camera.first_person != rig.was_first_person {
        rig.fade = if rig.camera.first_person {
            FadeRamp::start(1., 0.)
        } else {
            FadeRamp::start(0., 1.)
        };
        rig.was_first_person = rig.camera.first_person;
    }
    // FUN_1401cb6c0 / FUN_1401cb180: the limit view hides Sora at once and
    // shows him at once after it (FUN_1403b7810 over 0 frames).
    if rig.camera.aiming != rig.was_aiming {
        rig.fade = if rig.camera.aiming {
            FadeRamp {
                value: 0.,
                step: 0.,
                end: 0.,
            }
        } else {
            FadeRamp::SHOWN
        };
        rig.was_aiming = rig.camera.aiming;
    }
}

/// The camera's view matrix in game world space (Y down), in the effect
/// VM's convention: view x right, y down, z forward.
pub fn game_view(eye: [f32; 3], look_at: [f32; 3]) -> ::effect::math::Mat {
    let e = Vec3::from_array(eye);
    let f = (Vec3::from_array(look_at) - e).normalize_or(Vec3::Z);
    let down = (Vec3::Y - f * Vec3::Y.dot(f)).normalize_or(Vec3::Y);
    let right = down.cross(f);
    [
        [right.x, down.x, f.x, 0.],
        [right.y, down.y, f.y, 0.],
        [right.z, down.z, f.z, 0.],
        [-right.dot(e), -down.dot(e), -f.dot(e), 1.],
    ]
}

/// The enemy's object matrix in game world space (scene yaw θ is a game
/// rotation of −θ about Y) composed with a bound element's transform.
pub fn bound_world(
    position: [f32; 3],
    yaw: f32,
    element: &object_effect::Element,
) -> ::effect::math::Mat {
    let object = ::effect::instance_matrix(to_world(position), [0., -yaw, 0.], [1.; 3]);
    let local = ::effect::instance_matrix(element.translation, element.rotation, element.scale);
    ::effect::math::mul(&object, &local)
}

/// FUN_1403efa60 for Sora's Keyblade (slot 0, slot 1 the same): hidden when
/// its set has no motion for his slot, out, with element 0 and a fade, on
/// variant 0 or 3. In a limit's or summon's scene and for a Sora another
/// instance moves, it just follows the stance they set. As requested for
/// party members, fade the lowered weapon once the field stance resumes.
pub(super) fn keyblade_tick(game: &mut Game, tick: u64) {
    let p = &game.sora.player;
    if game.limits.party_limit.is_some() || game.replica || summon::sora_camera_pose(game).is_some()
    {
        game.sora.player.weapon = player::party_motion::WeaponDraw {
            shown: game.sora.player.armed,
            alpha: 1.,
        };
        return;
    }
    let Some(cp) = game
        .poses
        .get(&p.pose_key())
        .and_then(|&c| game.clip_poses.get(c))
    else {
        return;
    };
    let motion = cp.weapon_motions[0].is_some();
    let variant = p.clip(&game.clips).slot & 3;
    let was = p.weapon.shown;
    let put_away = !p.armed
        && !p.battle_flag
        && matches!(
            p.action,
            player::Action::Idle | player::Action::Walk | player::Action::Run
        );
    if game.sora.player.weapon.tick(motion, variant, put_away)
        && let Some(pax) = game
            .body_display
            .weapon_pax
            .clone()
            .filter(|p| p.by_id(0).is_some())
    {
        // [I] At the hand: effects have no weapon object to bind to yet.
        let root = Transform::from_translation(Vec3::from_array(game.sora.player.position))
            .with_rotation(Quat::from_rotation_y(game.sora.player.yaw));
        let at = root.transform_point(game.body_display.display_hand.translation);
        game.fx_state.fx_calls.push(spell_fx::Call {
            pax: Some(pax),
            fx: player::magic::Fx::Start {
                key: 1 << 62 | tick << 8 | 0xf0,
                id: 0,
                bound: None,
                at: Some(at.to_array()),
            },
        });
    }
    if game.sora.player.weapon.shown != was {
        let (shown, motion) = (
            game.sora.player.weapon.shown,
            game.sora.player.motion_id(&game.clips),
        );
        game.event(
            serde_json::json!({"event":"sora_weapon_draw","tick":tick,"shown":shown,
            "motion":motion,"variant":variant}),
        );
    }
}
