//! The command manager's reaction command in the room (FUN_1403b2340): each
//! tick, before Sora's update, one search over everything that may fill the
//! Triangle slot (`player::reaction_command`, FUN_1404081c0), the slot it
//! keeps with its target marker (FUN_140408520), then Triangle. What wins
//! decides who carries a press out:
//!
//! - a battle actor's REACTION shape or attack: its script gets trigger 11
//!   (FUN_1403a8b10 → FUN_1403b5fa0) in the same tick;
//! - the Talk NPC's shape: the field talk starts (`talk_tick`);
//! - the manager's record 1 (a Limit Form limit's, a summon's or a party
//!   limit's follow-up): that module's follow-up;
//! - Auto Summon, an auto form or Auto Limit: the summon, the form or the
//!   limit starts as the deck's command would.
//!
//! A taken command is held (+0xdd8, FUN_1403a89a0) and shows in mode 8 until
//! another source outranks it, Sora's next command or hit clears it, or he can
//! act again (FUN_1403a92c0).
use super::enemy_gallery::{EnemyGallery, GalleryActor};
use super::field_npcs::{REACTION_SPHERE, SORA_OBJ, Talk};
use super::room_area::AreaRes;
use super::room_input::AUTOPLAY_TALK;
use super::room_load::bar_entry;
use super::room_state::{Game, Hud};
use super::shared_commands::{self, Press};
use super::shared_enemies::is_drawn;
use super::{
    deck_tour, drive_fx, enemy_battle, enemy_battle_tour, limit_tour, second_deck, summon,
    summon_tour,
};
use bevy::prelude::*;
use player::reaction_command as rc;
use std::collections::HashMap;
use std::sync::Arc;
use visual::field_command_menu;

/// Keys of the room's non-actor offerers in the search (actor ids are
/// small).
pub const SORA: u32 = 0xffff_0000;
pub const TALK: u32 = 0xffff_0001;
pub const SUMMON: u32 = 0xffff_0002;
/// Save point `k` of the area is `SAVE_POINT + k`.
pub const SAVE_POINT: u32 = 0xffff_0100;
/// Gate `k` of the area (`LoadedArea::gates`) is `GATE + k`.
pub const GATE: u32 = 0xffff_0200;
/// Chest `k` of the area (`LoadedArea::chests`) is `CHEST + k`.
pub const CHEST: u32 = 0xffff_0300;
/// A shop's shape is `SHOP + signal`.
pub const SHOP: u32 = 0xffff_0400;
/// Townsperson `k` of the area (`LoadedArea::npcs`) is `TOWNSPERSON + k`.
pub const TOWNSPERSON: u32 = 0xffff_0900;
/// Deliver (450), the mail job's skaters' command (chain 327: only on the
/// board).
const DELIVER: u16 = 450;
/// What n_ex690_skate_r's Deliver case raises (1:41): one letter delivered,
/// count 0 of TT06_WORK_LETTER up by one.
const DELIVERED: i32 = 82;
/// Command 0x37 "Save" (exec 0x37).
const SAVE_COMMAND: u16 = 0x37;
/// FUN_1403a89a0's mission signal: a reaction command was taken, its id
/// the argument (FUN_1403aabe0(0x1f, id)).
const COMMAND_TAKEN: i32 = 0x1f;
/// Effect owners of the save points' glow (element 1, started with the
/// object, FUN_140418e30) and of the pulse while Save heals (element 2 with
/// se000 #29, FUN_140418a00).
pub const SAVE_GLOW: u8 = 0xf7;
pub const SAVE_PULSE: u8 = 0xf6;
/// FUN_140418f30: the heal's step (DAT_140717480, 1.0 a frame) and the
/// timer it fires at (DAT_140623b18, 2.0).
const SAVE_HEAL_STEP: f32 = 1.;
const SAVE_HEAL_AT: f32 = 2.;

/// The `--save-point-tour`: Sora stands on the area's first save point from
/// tick 20 with 1 MP (and the party at 1 HP), and presses Triangle at 240;
/// the file menu opens, Save, up to an empty slot, save there, back out.
/// [Tour setup.]
pub const SAVE_TOUR_CAPTURES: [u64; 8] = [30, 120, 245, 290, 350, 410, 436, 520];
pub const SAVE_TOUR_END: u64 = 640;
/// The tour's presses in the file menu (pad mode 7 logical bits).
const SAVE_TOUR_MENU: [(u64, u64); 5] =
    [(300, 0x4), (360, 0x10), (420, 0x4), (540, 0x8), (590, 0x8)];

/// The save point tour's file menu press at `tick`.
pub fn save_tour_logical(tick: u64) -> u64 {
    // Another route through the menu: `<tick>:<bits>,...` (the World Map row).
    if let Ok(keys) = std::env::var("KH2RW_SAVE_TOUR_KEYS") {
        return keys
            .split(',')
            .filter_map(|k| k.split_once(':'))
            .filter(|(at, _)| at.parse() == Ok(tick))
            .filter_map(|(_, bits)| bits.parse::<u64>().ok())
            .fold(0, |acc, b| acc | b);
    }
    SAVE_TOUR_MENU
        .iter()
        .filter(|(at, _)| *at == tick)
        .fold(0, |acc, &(_, b)| acc | b)
}
fn gate_tour_tick() -> Option<u64> {
    static AT: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    *AT.get_or_init(|| {
        visual::env::var("KH2RW_TOUR_GATE")
            .map(str::to_owned)?
            .parse()
            .ok()
    })
}

fn shop_tour_tick() -> Option<u64> {
    static AT: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    *AT.get_or_init(|| {
        visual::env::var("KH2RW_TOUR_SHOP_POINT")
            .map(str::to_owned)?
            .parse()
            .ok()
    })
}

/// The townspeople's and the test NPC's reaction (cmd 31 "Talk").
pub const TALK_COMMAND: u16 = 0x1f;

/// An auto ability's `item` record (03system, 0x18-byte rows): its kind
/// (+2), its status bit (+4) and its command (+0x10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AutoRecord {
    pub kind: u8,
    pub bit: u16,
    pub command: u16,
}

/// The command records and names the search reads (03system `cmd`), and the
/// auto abilities' item records.
pub struct Commands {
    pub rows: HashMap<u16, rc::Row>,
    /// +0x26: each command's use counter (0: none).
    pub counters: HashMap<u16, u16>,
    pub names: HashMap<u16, Vec<u8>>,
    /// The message of each command whose name is not in the system text
    /// (a world's own, as the wrapping gun's 0x19b in nm's).
    pub unnamed: HashMap<u16, u32>,
    pub autos: HashMap<u16, AutoRecord>,
}

/// The records of 03system `cmd`, the names (messages) of the commands that
/// can show in the slot, and the auto items' records.
pub fn load(
    system: &[u8],
    names: impl FnOnce(&[u32]) -> Result<Vec<Option<Vec<u8>>>, String>,
) -> Result<Commands, String> {
    let table = data::command_table::read(bar_entry(system, b"cmd\0").map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let counters: HashMap<u16, u16> = table
        .iter()
        .filter(|c| c.reaction.counter != 0)
        .map(|c| (c.id, c.reaction.counter))
        .collect();
    let rows: HashMap<u16, rc::Row> = table
        .iter()
        .map(|c| {
            (
                c.id,
                rc::Row {
                    id: c.id,
                    exec: c.execute,
                    argument: c.argument,
                    submenu: c.submenu,
                    flags: c.flags,
                    facing_cos: c.reaction.facing_cos,
                    target_yaw: c.reaction.target_yaw,
                    target_cos: c.reaction.target_cos,
                    cost: c.cost,
                    camera: c.reaction.camera,
                    priority: c.reaction.priority,
                    decider: c.decider,
                    chain: c.chain,
                    mark: c.reaction.mark,
                    action: c.reaction.action,
                    distance: c.reaction.distance,
                    form_mask: c.form_mask,
                    group: c.group,
                },
            )
        })
        .collect();
    let named: Vec<&data::command_table::Command> = table.iter().filter(|c| c.name != 0).collect();
    let ids: Vec<u32> = named.iter().map(|c| c.name).collect();
    let texts = names(&ids)?;
    let mut unnamed = HashMap::new();
    let names = named
        .iter()
        .zip(texts)
        .filter_map(|(c, t)| {
            if t.is_none() {
                unnamed.insert(c.id, c.name);
            }
            Some((c.id, t?))
        })
        .collect();
    let mut autos = HashMap::new();
    if let Ok(items) = bar_entry(system, b"item") {
        let count = items
            .get(4..8)
            .map_or(0, |w| u32::from_le_bytes(w.try_into().unwrap()) as usize);
        let wanted: Vec<u16> = rc::AUTO_FORMS
            .iter()
            .chain(&rc::AUTO_SUMMONS)
            .copied()
            .chain([rc::AUTO_LIMIT, AUTO_SUMMON])
            .collect();
        for r in items
            .get(8..)
            .unwrap_or_default()
            .as_chunks::<0x18>()
            .0
            .iter()
            .take(count)
        {
            let id = u16::from_le_bytes([r[0], r[1]]);
            if wanted.contains(&id) {
                autos.insert(
                    id,
                    AutoRecord {
                        kind: r[2],
                        bit: u16::from_le_bytes([r[4], r[5]]),
                        command: u16::from_le_bytes([r[0x10], r[0x11]]),
                    },
                );
            }
        }
    }
    Ok(Commands {
        rows,
        counters,
        names,
        unnamed,
        autos,
    })
}

/// The Auto Summon ability (item 0x185: status bit 56, FUN_140407a90).
pub const AUTO_SUMMON: u16 = 0x185;

/// The manager's reaction state across ticks.
pub struct State {
    pub slot: rc::Slot,
    /// +0xdd8 / +0xbf8: the command taken last and its target.
    pub hold: Option<(u16, rc::Target)>,
    /// The search's winner this tick.
    pub offer: Option<rc::Offer>,
    /// A command Triangle took this tick, for its source to carry out.
    pub press: Option<rc::Candidate>,
    /// `DAT_140783ca0` for the auto offers.
    pub seed: u32,
    /// The target point of each shape offered this tick (for the marker).
    pub points: Vec<(rc::Target, [f32; 3])>,
    /// The Talk NPC's label.
    pub talk_label: Vec<u8>,
    /// The last marker the run log recorded.
    pub marker_logged: u32,
    /// The actor whose script captured Sora last (the partner).
    pub captor: Option<u32>,
    /// The save point's heal timer (+0xc0c).
    pub save_timer: f32,
    /// The area whose save points have their glow started, and whether the
    /// pulse element runs (the save point's +0xc08).
    pub glow_area: Option<(u8, u8)>,
    pub pulse: bool,
    /// Sora asked for a command since the last tick (his update's request).
    pub request_made: bool,
    /// The deck row (0..3) picked while an enemy's script held the decks
    /// ([`enemy_deck`]); carried out on the next tick.
    pub deck_pick: Option<usize>,
    /// A row of a script object's deck taken (object_deck.rs): the actor
    /// whose script gets it, and the command; carried out on the next tick.
    pub object_pick: Option<(u64, u16)>,
    /// mgr+0xbe4: the command groups a script locked (bit g locks the
    /// commands whose `cmd` +0x2e is g). The manager's set-up
    /// (FUN_1403f27d0) clears it, so it starts clear with each room.
    pub group_lock: u32,
    /// The command manager's input is off (mgr+0x24 bit 0 set, +0xc30 bit
    /// 0 clear: FUN_1403fd4c0 / FUN_1403fd5a0): no Triangle press and no
    /// command menu update (FUN_1403fd690 skips FUN_1403dd280).
    pub input_off: bool,
    /// The HUD's layers are off (`event_layer_off`, FUN_1403ac280: the
    /// command menu, the gauges and layers 7..10).
    pub layers_off: bool,
    /// The command menu's +0x24 bit 4: its set-up (FUN_1403b26b0) sets it
    /// when no consumable has been obtained yet (save +0x36e8 empty), and
    /// `command_enable_item` (1:322) clears it. While it is set, or the list
    /// is still empty, the Items row is the blank command 0x68
    /// (FUN_1403b27c0 in FUN_1403f36c0).
    pub items_locked: bool,
    /// `command_set_side_b` (1:337) asked for the second deck; the menu
    /// takes it on its next tick.
    pub side_b: bool,
    /// [Tour aid] Where `KH2RW_TOUR_RC_SHAPE` found Sora before it first
    /// stood him by a shape.
    pub aid_home: Option<[f32; 3]>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            slot: rc::Slot::default(),
            hold: None,
            offer: None,
            press: None,
            seed: 1,
            points: Vec::new(),
            talk_label: Vec::new(),
            marker_logged: 0,
            captor: None,
            save_timer: 0.,
            glow_area: None,
            pulse: false,
            request_made: false,
            deck_pick: None,
            object_pick: None,
            group_lock: 0,
            input_off: false,
            layers_off: false,
            items_locked: false,
            side_b: false,
            aid_home: None,
        }
    }
}

/// The menu's record numbers for an enemy's deck rows (a party limit's
/// special rows start at 100).
pub const ENEMY_DECK: usize = 200;

/// No consumable has been obtained yet: the save's list at +0x36e8 is empty
/// (`DAT_1409acf98`, FUN_1403c47a0 fills it).
/// [Rewrite] Some of the rewrite's grants (prize pickups, the sandbox's
/// unlocks, made saves) fill the stock or Sora's item slots without the
/// list, so a consumable held counts as one obtained.
pub fn no_consumable_yet(game: &Game) -> bool {
    if game.save.base.u16_at(save::state::FIRST_CONSUMABLES) != 0 {
        return false;
    }
    let Some(items) = game.items.as_ref() else {
        return true;
    };
    !game.save.items.iter().any(|r| {
        r.kind == 0
            && (items.stock.get(&r.id).is_some_and(|&n| n > 0) || items.slots.contains(&r.id))
    })
}

/// FUN_1403b27c0: the Items row is the blank command 0x68 while the menu's
/// bit 4 is set or no consumable has been obtained.
pub fn items_blank(game: &Game) -> bool {
    game.reaction.items_locked || no_consumable_yet(game)
}

/// FUN_1403f29c0 in FUN_140401d60: a command whose group (+0x2e, not 0)
/// is locked shows dimmed (5) and cannot be used.
pub fn group_locked(game: &Game, cmd: u16) -> bool {
    let lock = game.reaction.group_lock;
    lock != 0
        && game
            .reaction_commands
            .as_ref()
            .and_then(|c| c.rows.get(&cmd))
            .is_some_and(|r| r.group != 0 && lock >> (r.group & 0x1f) & 1 != 0)
}

/// The deck rows a battle actor's script holds (`command_override_top`,
/// FUN_1403b2910 → the manager's records 3..6, its object the target):
/// while record 3 holds a command, FUN_1403f36c0 and FUN_1403f3860 build the
/// top and the second deck from these four records alone.
pub fn enemy_deck(actors: &[GalleryActor]) -> Option<(u32, [u16; 4])> {
    actors.iter().find_map(|a| {
        let r = records(a)?;
        Some((a.id as u32, [r[3]?, r[4]?, r[5]?, r[6]?]))
    })
}

/// The records an actor's script put on this game's Sora's menu. An actor
/// after another player of a party puts them on his (`shared_commands`), and
/// one another player's game runs on this Sora's when it is after him.
fn records(a: &GalleryActor) -> Option<&[Option<u16>; 8]> {
    match &a.battle {
        Some(b) => match &b.brain {
            enemy_battle::Brain::Script(s) if a.chase_slot.is_none() => Some(&s.offers),
            _ => None,
        },
        None => a.drawn_fight.as_ref().map(|f| &f.reactions.records),
    }
}

/// A battle actor's script's command on record 0 (the Attack row) or 2 (the
/// Limit row): FUN_1403b0f20 puts it in that row's place while it holds one;
/// or on record 1, the reaction command.
pub fn enemy_record(actors: &[GalleryActor], record: usize) -> Option<(u32, u16)> {
    actors
        .iter()
        .find_map(|a| Some((a.id as u32, records(a)?.get(record).copied()??)))
}

/// The menu's pick of an enemy's record: `ENEMY_DECK + k` for deck row k
/// (record 3 + k), `ENEMY_DECK + ENEMY_RECORD + r` for record `r`.
pub const ENEMY_RECORD: usize = 100;

impl State {
    /// A script's switch of the HUD and the menu: `event_layer_off` (1:354:
    /// FUN_1403ac280 hides the HUD's layers, FUN_1403fd4c0 turns the
    /// manager's input off), `event_layer_on` (1:356: FUN_1403fd520 and
    /// FUN_1403ac2a0, the reverse), `command_enable` (1:334: Sora's
    /// manager's input on, FUN_1403fd5f0 inline) and `command_enable_item`
    /// (1:322: the command menu's bit 4 clear, FUN_140430130).
    pub fn switch_menu(&mut self, name: &str) {
        match name {
            "event_layer_off" => {
                self.layers_off = true;
                self.input_off = true;
            }
            "event_layer_on" => {
                self.layers_off = false;
                self.input_off = false;
            }
            "command_enable" => self.input_off = false,
            "command_enable_item" => self.items_locked = false,
            "command_set_side_b" => self.side_b = true,
            _ => {}
        }
    }

    /// 1:365 (FUN_140430230): `lock` sets bit `group`; 1:366
    /// (FUN_140430250) clears it, or every bit for group 0.
    pub fn lock_group(&mut self, lock: bool, group: u32) {
        let bit = 1u32 << (group & 0x1f);
        if lock {
            self.group_lock |= bit;
        } else if group == 0 {
            self.group_lock = 0;
        } else {
            self.group_lock &= !bit;
        }
    }

    /// The press this tick if it took `command` from `source`.
    pub fn pressed(&self, source: rc::Source) -> Option<u16> {
        self.press.filter(|p| p.source == source).map(|p| p.command)
    }

    /// The press this tick on a shape of `owner`.
    pub fn pressed_on(&self, owner: u32) -> Option<u16> {
        self.press
            .filter(|p| p.source == rc::Source::Shape && p.target.owner == owner)
            .map(|p| p.command)
    }

    /// The slot's command for the HUD.
    pub fn shown(&self) -> Option<rc::Candidate> {
        self.slot.shown.valid().then_some(self.slot.shown)
    }
}

/// The search's view of the room.
struct World<'a> {
    commands: &'a Commands,
    actors: &'a [GalleryActor],
    /// FUN_140401d60's cases with state: the room's colour of the Drive,
    /// summon and limit commands.
    modes: HashMap<u16, u8>,
    abilities: &'a player::abilities::Abilities,
    stock: Option<&'a std::collections::BTreeMap<u16, u8>>,
}

impl rc::Env for World<'_> {
    fn row(&self, id: u16) -> Option<rc::Row> {
        self.commands.rows.get(&id).copied()
    }

    fn exec_mode(&self, row: &rc::Row) -> u8 {
        self.modes
            .get(&row.id)
            .copied()
            .unwrap_or_else(|| rc::exec_mode(row))
    }

    fn offered(&self, shape: &rc::Shape) -> bool {
        if shape.owner >= SORA {
            // The Talk NPC's and the save points' shapes: their groups are
            // on by default (the table's mask), nothing switches them.
            return true;
        }
        let owner = self.actors.iter().find(|a| a.id as u32 == shape.owner);
        // (The game that runs it says only what it offers.)
        if owner.is_some_and(is_drawn) {
            return true;
        }
        owner.and_then(|a| a.battle.as_ref()).is_some_and(|b| {
            b.brain.reaction_offered(
                i32::from(shape.command),
                i32::from(shape.group),
                b.assets.default_groups,
            )
        })
    }

    fn inactive(&self, owner: u32) -> bool {
        if owner >= SORA {
            return false;
        }
        let owner = self.actors.iter().find(|a| a.id as u32 == owner);
        if let Some(drawn) = owner.filter(|a| is_drawn(a)) {
            return drawn.drawn_fight.as_ref().is_some_and(|f| f.reactions.off);
        }
        owner
            .and_then(|a| a.battle.as_ref())
            .is_none_or(|b| b.error.is_some() || !b.brain.reaction_active())
    }

    /// FUN_1403e39a0 with FUN_1403d7470 (an ability's status bit) and
    /// FUN_1403c4720 (an item owned).
    fn auto_item(&self, item: u16) -> Option<rc::AutoItem> {
        let r = self.commands.autos.get(&item)?;
        let held = match r.kind {
            0x13 => self.abilities.has(r.bit),
            _ => self
                .stock
                .is_some_and(|s| s.get(&item).is_some_and(|&n| n > 0)),
        };
        Some(rc::AutoItem {
            kind: r.kind,
            held,
            command: r.command,
        })
    }
}

/// Sora's FUN_1403ba070 state as the room keeps it, from his motion's
/// ranges (FUN_14040d810): ranges 0..2 for the window (+0x18c & 0x1c),
/// "allow combo" (11, and 35 for its own motion id) for +0x18c bit 10 and
/// range 50 for +0x194 bit 5, which open it too for a record without flag
/// bit 7 (every enemy command's), so a press mid-combo is taken in the
/// combo's window; range 26 for the state, also of the motions a summon's
/// limit captures him in (Genie's 543 chains to the 535 of capture 253,
/// Stitch's 527 to the 600 of his). [U] Ranges 14 (+0x18c bit 19, with
/// record flag bit 8) and 40 (bit 30) are not kept by his kit.
fn sora_actor(game: &Game, captor: Option<u32>) -> rc::Actor {
    use player::Action;
    let p = &game.sora.player;
    let clips = &game.clips;
    let live = !p.dead() && p.action != Action::Drive;
    let in_range = p.in_command_range(clips);
    let clip = p.clip(clips);
    let frame = p.motion_frame(clips);
    let within = |r: &[(u32, u32)]| r.iter().any(|&(a, b)| (a..=b).contains(&frame));
    let range = |id: u8| {
        clip.windows
            .iter()
            .any(|w| w.2 == id && (w.0..=w.1).contains(&frame))
    };
    // +0xb94 (frame trigger 16) counts down only inside a range 0..2 and is
    // cleared outside one, so it holds exactly when the player's own
    // window test refuses inside a range. [I] Hurt, guard, item and Drive
    // motions have a test of their own there; their lockout is taken as
    // run out.
    let special = matches!(
        p.action,
        Action::Hurt(_)
            | Action::Guard
            | Action::GuardRecoil
            | Action::WallRecoil
            | Action::Item
            | Action::DriveIn
    );
    rc::Actor {
        no_control: p.no_control(clips),
        state: p.reaction_state(clips),
        window: live && in_range,
        bit10: live && within(&clip.combo_windows),
        finisher: live && within(&clip.finisher_windows),
        // FUN_14040d810 case 0xe (+0x18c bit 19: a row with flag bit 8 is
        // taken in it) and case 0x28 (bit 30: none is).
        bit19: range(14),
        bit30: range(40),
        lockout: in_range && !special && !p.can_command(clips),
        // +0x18c bit 17 with +0x638: range 20 of a captured motion
        // (FUN_14040d810 case 0x14, sora_capture.rs).
        takes: super::sora_capture::offer(game, captor).map(|(c, _)| c),
        ..Default::default()
    }
}

/// FUN_1403ba4c0 on Sora: no search at all this tick, so the slot empties
/// (FUN_140408520 clears it when the search finds nothing). The search runs
/// only while:
/// - he is not dead (+0x9b8 bit 2);
/// - he was posed (+0x9b8 bit 10, set after every pose; always so here);
/// - +0x120 bit 6 is clear (only FUN_140390510 and FUN_14039a350 set it,
///   for world map objects; never Sora);
/// - motion range 34 does not hold (+0x18c bit 27, FUN_14040d810 case 0x22);
/// - FUN_1403baad0 finds him not stopped. Of its terms, the summon appearing
///   does not count for him (+0x6c8 & 0x44: his class is PARTY), as
///   `room_sound::sound_owner_seen` takes it; no minigame pool parks him and
///   no world map scene plays in the room. [U] His stop requests (+0x64c)
///   are not kept by the room;
/// - [U] his class record's flag bit 13 (the record his +0xc names) is clear.
///
/// The caller's DAT_142a11400 bit 14 is cleared by FUN_1401cb180 (a party
/// limit's end); [U] where it is set was not found, so it is left out.
fn search_off(game: &Game) -> bool {
    let p = &game.sora.player;
    let frame = p.motion_frame(&game.clips);
    let range_34 = p
        .clip(&game.clips)
        .windows
        .iter()
        .any(|w| w.2 == 34 && (w.0..=w.1).contains(&frame));
    p.dead() || range_34
}

/// FUN_1403b2340's reaction part, every tick before Sora's update.
#[allow(clippy::too_many_arguments)]
pub fn tick(
    mut game: ResMut<Game>,
    gallery: Option<ResMut<EnemyGallery>>,
    talk: Option<Res<Talk>>,
    hud: Option<ResMut<Hud>>,
    area: Option<Res<AreaRes>>,
    mut boards: ResMut<super::skateboard_room::Boards>,
    mut pooh: ResMut<super::pooh_room::PoohLink>,
    mut minigames: ResMut<super::minigame_room::MinigameLink>,
    targeting: Option<Res<super::enemy_target::Targeting>>,
) {
    let tick = game.tick;
    // The actor the target holder (Sora's +0xdc8 record) holds a TARGET
    // point of, automatic or locked.
    let held = match targeting.as_deref().and_then(|t| t.holder.target) {
        Some(super::enemy_target::TargetId::Gallery(actor, _)) => Some(actor),
        _ => None,
    };
    let mut gallery = gallery;
    let actors: &mut [GalleryActor] = match gallery.as_mut() {
        Some(g) => &mut g.actors,
        None => &mut [],
    };
    let Some(commands) = game.reaction_commands.take() else {
        return;
    };
    let mut state = std::mem::take(&mut game.reaction);
    state.press = None;
    if let Some(t) = talk.as_deref() {
        state.talk_label.clone_from(&t.label);
    }
    // The hold ends with Sora's next request (FUN_1403a89a0 clears +0xdd8
    // for any request before it holds a Triangle one), and with his object's
    // reset or KO (FUN_1403a7330, slot 0 of the player classes; FUN_1403a81c0
    // from the KO handlers, e.g. FUN_140404d60 at Sora's vt+0xb0). A talk
    // does not end it (FUN_1403a8b10 case 0x1f and FUN_140401410 leave
    // +0xdd8 alone).
    if state.hold.is_some() && (state.request_made || game.sora.player.dead()) {
        state.hold = None;
    }
    // Sora's update (FUN_1403a92c0) also clears +0xdd8 on every frame he
    // can act again (FUN_1403bfb30: his class's vt+0x78, a bare `ret` taken
    // as true, and an ANB range 0..2 over his motion frame, +0x18c & 0x1c).
    // So a taken command stays on the slot only while the motion it started
    // plays; one that starts none (Talk, Save) is let go at once.
    if state.hold.is_some() && game.sora.player.in_command_range(&game.clips) {
        state.hold = None;
    }
    // A held follow-up of a summon's limit is the summon's to take
    // (trigger 23 of its script): once that limit is over nothing can
    // decide it (FUN_1403b6950 on a target that is gone or out of its
    // limit) and it is not offered again.
    if state.hold.is_some_and(|(_, t)| t.owner == SUMMON) && !summon::in_limit(&game) {
        state.hold = None;
    }
    state.request_made = false;
    let menu_kind = hud
        .as_ref()
        .and_then(|h| h.menu.as_ref())
        .map(|m| match m.menu.sub.as_ref() {
            Some(sub) => sub.kind as u8,
            None => m.menu.kind as u8,
        });
    let save_points = area
        .as_deref()
        .map_or(&[][..], |a| a.current.save_points.as_slice());
    // The place a save written here records.
    if !save_points.is_empty() {
        game.menu_asks.save_place = area.as_deref().map(|a| (a.current.world, a.current.area));
    }
    if game.tours.save_point
        && let Some(&(at, _)) = save_points.first()
    {
        if tick >= 20 {
            game.sora.player.position = (at + Vec3::Z * 20.).to_array();
        }
        if tick == 20 {
            game.sora.player.mp.cur = 1;
            for m in &mut game.party {
                m.hp = 1;
            }
        }
        // [Tour aid] `KH2RW_TOUR_SAVE_AT=<tick>`: the press comes then, for
        // a room whose save point is ready a few ticks later (the file
        // menu's own presses are `KH2RW_SAVE_TOUR_KEYS`).
        let press = visual::env::var("KH2RW_TOUR_SAVE_AT")
            .and_then(|v| v.parse().ok())
            .unwrap_or(240);
        if tick == press {
            game.input_queues.rc_queued = true;
        }
        if tick == SAVE_TOUR_END - 1 {
            let saved = game.menu_asks.files_saved;
            let pass = saved > 0;
            game.unattended.autoplay_failed |= !pass;
            game.event(
                serde_json::json!({"event":"save_point_tour_verdict","tick":tick,
                "pass":pass,"files_saved":saved}),
            );
        }
    }
    let mut inputs = inputs(
        &game,
        actors,
        talk.as_deref(),
        &state,
        menu_kind,
        &boards,
        &pooh,
        &minigames,
    );
    // [Test aid] `KH2RW_AREA_DEBUG`: the commands attacks carry, and the
    // state a chained one waits for.
    if (!inputs.attacks.is_empty() || inputs.sora.state.is_some())
        && tick.is_multiple_of(5)
        && visual::env::var("KH2RW_AREA_DEBUG").is_some()
    {
        let carried: Vec<_> = (inputs.attacks.iter())
            .map(|s| serde_json::json!([s.owner, s.command, s.centre, s.radius, s.height]))
            .collect();
        let stand: Vec<_> = (actors.iter())
            .map(|a| serde_json::json!([a.id, a.entry, a.position.to_array()]))
            .collect();
        game.event(
            serde_json::json!({"event":"attack_commands","tick":tick,"actors":stand,
            "attacks":carried,"state":inputs.sora.state,"sora":inputs.sora.centre,
            "disabled":inputs.sora.disabled,"no_shapes":inputs.sora.no_shapes,
            "battle":inputs.sora.battle,"form":inputs.sora.form}),
        );
    }
    // [Test aid] What the search is given of the talk the story drive
    // stands Sora at, for a talk that is never offered.
    if super::story_drive::wants_talk(tick) && tick.is_multiple_of(60) {
        let shapes: Vec<_> = inputs
            .shapes
            .iter()
            .filter(|s| s.owner == TALK)
            .map(|s| {
                let row = commands.rows.get(&s.command);
                serde_json::json!({"command":s.command,"centre":s.centre,
                    "radius":s.radius,"height":s.height,
                    "row":row.map(|r| (r.exec, r.flags, r.chain, r.priority))})
            })
            .collect();
        let t = talk.as_deref();
        let talking = game.talking;
        game.event(
            serde_json::json!({"event":"story_drive_talk_shape","tick":tick,
            "shapes":shapes,"talker":t.map(|t| t.position.to_array()),
            "active":t.map(|t| t.active.is_some()),"talking":talking,
            "battle":inputs.sora.battle,"sora":inputs.sora.centre,
            "state":inputs.sora.state}),
        );
    }
    // The area's save points (REACTION entries of SAVE_POINT, command 0x37).
    for (k, &(at, e)) in save_points.iter().enumerate() {
        inputs.shapes.push(rc::Shape {
            owner: SAVE_POINT + k as u32,
            group: e.group,
            command: rc::shape_command(5, e.argument as u16, 0, None),
            centre: (at + Vec3::Y * f32::from(e.position_height)).to_array(),
            radius: f32::from(e.radius),
            height: f32::from(e.height),
            owner_yaw: 0.,
            attack: None,
        });
    }
    // The area's closed chests (REACTION shape, command 32; FUN_140402200
    // takes an opened chest's command off with its kill list). The shape's
    // centre is carried in `position` y (game +y is down).
    if let Some(a) = area.as_deref() {
        for (k, c) in a.current.chests.iter().enumerate() {
            if c.state != crate::chests::ChestState::Closed || c.hidden {
                continue;
            }
            let e = c.kind.reaction;
            inputs.shapes.push(rc::Shape {
                owner: CHEST + k as u32,
                group: e.group,
                command: rc::shape_command(5, e.argument as u16, 0, None),
                centre: (c.position
                    + Vec3::Y * (f32::from(e.position_height) - f32::from(e.position[1])))
                .to_array(),
                radius: f32::from(e.radius),
                height: f32::from(e.height),
                owner_yaw: c.yaw,
                attack: None,
            });
        }
    }
    // The area's skateboards (Hop On, skateboard_room.rs).
    inputs.shapes.extend(boards.shapes());
    // Townspeople whose own REACTION shape holds Deliver: the mail job's
    // skaters (N_EX690_TT_*_SKATE_RTN, shape group 1, on by default). The
    // shape's offset is Y-down, so its centre is raised by it.
    if let Some(a) = area.as_deref() {
        for (k, n) in a.current.npcs.iter().enumerate() {
            let Some(e) = a.source.kinds[n.kind]
                .reaction
                .filter(|e| n.alive && !n.hidden && e.argument as u16 == DELIVER)
            else {
                continue;
            };
            inputs.shapes.push(rc::Shape {
                owner: TOWNSPERSON + k as u32,
                group: e.group,
                command: rc::shape_command(5, DELIVER, 0, None),
                centre: (n.position
                    + Vec3::Y * (f32::from(e.position_height) - f32::from(e.position[1])))
                .to_array(),
                radius: f32::from(e.radius),
                height: f32::from(e.height),
                owner_yaw: n.yaw,
                attack: None,
            });
        }
    }
    // The area's shops.
    if let Some(a) = area.as_deref() {
        for g in &a.current.shops {
            inputs.shapes.push(rc::Shape {
                owner: SHOP + g.signal as u32,
                group: g.shape.group,
                command: g.command,
                centre: (g.position + Vec3::Y * f32::from(g.shape.position_height)).to_array(),
                radius: f32::from(g.shape.radius),
                height: f32::from(g.shape.height),
                owner_yaw: 0.,
                attack: None,
            });
        }
    }
    // The area's gates: objects whose reaction raises a signal.
    if let Some(a) = area.as_deref() {
        for (k, g) in a.current.gates.iter().enumerate() {
            inputs.shapes.push(rc::Shape {
                owner: GATE + k as u32,
                group: g.shape.group,
                command: g.command,
                centre: (g.position + Vec3::Y * f32::from(g.shape.position_height)).to_array(),
                radius: f32::from(g.shape.radius),
                height: f32::from(g.shape.height),
                owner_yaw: 0.,
                attack: None,
            });
        }
        // `KH2RW_TOUR_GATE=<tick>`: Sora stands at the area's first gate from
        // tick 20 and presses Triangle from that tick on, until he is free to
        // take it [tour setup]. With `KH2RW_TOUR_SORA_AT` set, that places
        // him instead (a gate on a pedestal, as the Pit Cell's core).
        if let Some(at) = gate_tour_tick()
            && let Some(g) = a.current.gates.first()
            && tick >= 20
            && tick < at + 120
        {
            if visual::env::var("KH2RW_TOUR_SORA_AT").is_none() {
                game.sora.player.position = g.position.to_array();
            }
            game.input_queues.rc_queued = tick >= at;
        }
        // `KH2RW_TOUR_SHOP_POINT=<tick>`: the same before the area's first
        // shop, facing it (its command dims otherwise).
        if let Some(at) = shop_tour_tick()
            && let Some(g) = a.current.shops.first()
            && tick >= 20
            && tick < at + 120
        {
            let (s, c) = game.sora.player.yaw.sin_cos();
            let p = g.position - Vec3::new(s, 0., c) * 100.;
            game.sora.player.position = p.to_array();
            game.input_queues.rc_queued = tick >= at;
        }
    }
    // `KH2RW_TOUR_RC_SHAPE=<command>[,<command>...]` [Tour aid]: while Sora
    // stands free, he is put on the floor inside a battle actor's shape that
    // offers the first of these commands any shape offers now (its group
    // on), a little out from its centre on the side away from the actor
    // and facing it (FUN_140407de0's facing and cone tests dim a command
    // taken from the centre itself), so `KH2RW_RC_PRESS` takes it again
    // after a use moved the actor or him out of it (BB08's servant: Push,
    // 53, a few units a push). Inside the shape with the command shown
    // dimmed (an idle Sora facing away: F_TR160's Freeze in TR03_MS103) he
    // is placed and turned the same way.
    // A command the aid took and that its actor's script did not let go of
    // (`obj_idle` on Sora) stays held (mode 8) and outranks the shapes; a
    // player's next request (a step, a swing) would clear it (FUN_1403a89a0),
    // so with Sora free again the aid lets it go.
    if game.unattended.autoplay.is_some()
        && rc_shape_commands().is_some()
        && matches!(
            game.sora.player.action,
            player::Action::Idle | player::Action::StanceSwitch
        )
    {
        state.hold = None;
    }
    if game.unattended.autoplay.is_some()
        && let Some(shape_commands) = rc_shape_commands()
        && matches!(
            game.sora.player.action,
            player::Action::Idle
                | player::Action::Walk
                | player::Action::Run
                | player::Action::StanceSwitch
        )
        && let Some(s) = shape_commands.iter().find_map(|&command| {
            inputs.shapes.iter().find(|s| {
                s.command == command
                    && s.owner < SORA
                    // With `KH2RW_TOUR_RC_ROTATE`, the actor whose turn it is.
                    && rc_rotate().is_none_or(|_| {
                        let turn = RC_ROTATE_LAST.load(std::sync::atomic::Ordering::Relaxed);
                        turn == 0 || u64::from(s.owner) == turn
                    })
                    && actors.iter().any(|a| {
                        a.id as u32 == s.owner
                            && (is_drawn(a)
                                || a.battle.as_ref().is_some_and(|b| {
                                    b.brain.reaction_offered(
                                        i32::from(command),
                                        i32::from(s.group),
                                        b.assets.default_groups,
                                    )
                                }))
                    })
            })
        })
        && {
            let [x, _, z] = game.sora.player.position;
            (x - s.centre[0]).hypot(z - s.centre[2]) > s.radius
                || state
                    .offer
                    .is_some_and(|o| o.command() == s.command && o.candidate.mode == rc::MODE_DIM)
        }
        && let Some(owner) = actors.iter().find(|a| a.id as u32 == s.owner)
    {
        let centre = Vec3::from_array(s.centre);
        let flat = Vec3::new(1., 0., 1.);
        let mut out = ((centre - owner.position) * flat).normalize_or_zero();
        if out == Vec3::ZERO {
            // A shape about the actor itself: from the side Sora is on.
            out = ((Vec3::from_array(game.sora.player.position) - centre) * flat)
                .normalize_or(Vec3::Z);
        }
        // Within the record's reach of the centre too (F_TR160's shape is
        // 2000 across; past the record's distance the offer is dimmed).
        let reach = commands
            .rows
            .get(&s.command)
            .map_or(s.radius, |r| match r.distance {
                0 => s.radius,
                d => s.radius.min(f32::from(d)),
            });
        let floor_at = |p: Vec3| player::World::floor(&game.world, p.x, p.z, p.y + 30.);
        let mut at = centre + out * reach * 0.6;
        // No floor that way (a poster on a wall faces the street, its
        // object's centre is behind it): the side of the centre that has one.
        if floor_at(at).is_none()
            && let Some(d) = (0..16)
                .map(|k| {
                    let a = k as f32 * std::f32::consts::TAU / 16.;
                    Vec3::new(a.sin(), 0., a.cos())
                })
                .find(|&d| floor_at(centre + d * reach * 0.6).is_some())
        {
            out = d;
            at = centre + d * reach * 0.6;
        }
        // Still none: the nearest floor farther out ([`stand_by_floor`]).
        let floor = match floor_at(at) {
            Some(y) => Some(y),
            None => stand_by_floor(&game.world, centre).map(|p| {
                out = ((p - centre) * flat).normalize_or(out);
                at = p;
                p.y
            }),
        };
        if let Some(floor) = floor {
            state.aid_home.get_or_insert(game.sora.player.position);
            game.sora.player.position = [at.x, floor, at.z];
            game.sora.player.yaw = (-out.x).atan2(-out.z);
        }
    }
    // [Tour aid] A place the aid stood him on that does not hold him once
    // the shape's object goes (F_TR160's beam leaves after its Freeze, its
    // shape reaching past the arena's edge): falling well below where the
    // aid found him, he is put back there.
    if game.unattended.autoplay.is_some()
        && rc_shape_commands().is_some()
        && let Some(home) = state.aid_home
        && game.sora.player.position[1] < home[1] - 500.
    {
        game.sora.player.position = home;
    }
    // `KH2RW_TOUR_RC_ROTATE=<ticks>` [Tour aid]: every that many ticks Sora
    // goes on to the next actor of the same objentry row as an owner of
    // the aid's command, and the aid above takes its shape once its pose
    // is near: several alike (CA03_MS106's five barrels, where only a lit
    // one counts) each get their turn.
    if game.unattended.autoplay.is_some()
        && let Some(commands) = rc_shape_commands()
        && let Some(every) = rc_rotate()
        && every > 0
        && tick.is_multiple_of(every)
        // Not while he carries or throws (a barrel's Launch holds him). A
        // ledge he caught after a leap (motion 7, no climb without a press)
        // is let go of.
        && (matches!(
            game.sora.player.action,
            player::Action::Idle
                | player::Action::Walk
                | player::Action::Run
                | player::Action::StanceSwitch
        ) || game.sora.player.hang_camera())
        && let Some(entry) = inputs.shapes.iter().find_map(|s| {
            commands.contains(&s.command).then(|| {
                actors
                    .iter()
                    .find(|a| a.id as u32 == s.owner)
                    .map(|a| a.entry)
            })?
        })
    {
        let last = RC_ROTATE_LAST.load(std::sync::atomic::Ordering::Relaxed);
        let mut alike: Vec<_> = actors
            .iter()
            .filter(|a| {
                a.entry == entry && a.battle.as_ref().is_some_and(|b| b.brain.reaction_active())
            })
            .collect();
        alike.sort_by_key(|a| a.id);
        if let Some(next) = alike.iter().find(|a| a.id > last).or(alike.first()) {
            RC_ROTATE_LAST.store(next.id, std::sync::atomic::Ordering::Relaxed);
            // The nearest floor beside it (a poster's object stands in its
            // wall, above a street that may lie some way out from it).
            // In front of it first: a poster's leap (F_TT060) lerps Sora to
            // 100 before its face, and a lerp across a ledge drops him.
            let ahead = Vec3::new(next.yaw.sin(), 0., next.yaw.cos());
            let spot = [100., 150., 200.]
                .into_iter()
                .find_map(|r| {
                    let p = next.position + ahead * r;
                    let y = player::World::floor(&game.world, p.x, p.z, next.position.y + 60.)?;
                    (y >= next.position.y - 250.).then_some(Vec3::new(p.x, y, p.z))
                })
                .or_else(|| stand_by_floor(&game.world, next.position));
            game.event(serde_json::json!({"event":"tour_rc_rotate","tick":tick,
                "actor":next.id,"at":next.position.to_array(),"yaw":next.yaw,
                "stand":spot.map(|s| s.to_array())}));
            // None: this one is skipped, the next turn goes on.
            if let Some(spot) = spot {
                let to = next.position - spot;
                game.sora
                    .player
                    .tour_drop(spot.to_array(), to.x.atan2(to.z));
                state.aid_home = Some(spot.to_array());
            }
        }
    }
    let world = World {
        commands: &commands,
        actors,
        modes: exec_modes(&game, &commands),
        abilities: &game.sora.player.abilities,
        stock: game.items.as_ref().map(|i| &i.stock),
    };
    let offer = rc::search(&world, &inputs, &mut state.seed);
    // [Tour aid] The crowd sweep aid stands Sora by an M_EX770 whose Snag
    // (27) shows dimmed (out of its reach).
    if game.tours.crowd
        && super::crowd::sweep_aid()
        && let Some(o) = offer
        && o.command() == super::crowd::SNAG
        && o.candidate.source == rc::Source::Shape
        && o.candidate.mode == rc::MODE_DIM
        && let Some(a) = actors
            .iter()
            .find(|a| a.id as u32 == o.candidate.target.owner)
    {
        super::crowd::stand_by(a.position.to_array());
    }
    // FUN_140408bd0: a source other than the hold clears it.
    if offer.is_some_and(|o| o.candidate.source != rc::Source::Hold) {
        state.hold = None;
    }
    // FUN_140408520: +0xde0 == 6 (Antiform) shows the slot dimmed.
    let force_dim = game
        .drive
        .as_ref()
        .is_some_and(|d| d.active && d.form == player::forms::ANTI);
    state.slot.update(
        &world,
        offer,
        rc::SlotState {
            force_dim,
            ..Default::default()
        },
    );
    // `player_get_rc` (1:297) reads the shown command.
    enemy::world::set_shown_rc(state.slot.shown.command);
    state.points = inputs
        .shapes
        .iter()
        .map(|s| {
            let at = mark_point(world.actors, talk.as_deref(), area.as_deref(), s);
            (s.target(), at.to_array())
        })
        // [I] An attack's marker stands at its sphere (FUN_1403be0f0 takes
        // the attack's +0xe4).
        .chain(inputs.attacks.iter().map(|s| (s.target(), s.centre)))
        .collect();
    // FUN_140408520: while "Save" shows usable, FUN_140418f30 heals.
    let healing = state.slot.shown.command == SAVE_COMMAND && state.slot.shown.mode < 4;
    if healing {
        save_heal(&mut game, &mut state.save_timer);
    }
    save_point_effects(&mut game, &mut state, area.as_deref(), healing, offer);
    // [Run log] Logged when the command, its source or its mode changes.
    let seen =
        |o: Option<rc::Offer>| o.map(|o| (o.command(), o.candidate.source, o.candidate.mode));
    if seen(offer) != seen(state.offer) {
        if offer.is_some() && offer.map(|o| o.command()) != state.offer.map(|o| o.command()) {
            game.offers_seen += 1;
        }
        game.event(serde_json::json!({"event":"reaction_offer","tick":tick,
            "command":offer.map(|o| o.command()),
            "command_name":offer.and_then(|o| crate::dev_names::command(o.command())),"owner":offer.map(|o| o.candidate.target.owner),
            "source":offer.map(|o| format!("{:?}", o.candidate.source)),
            "priority":offer.map(|o| o.priority),"mode":offer.map(|o| o.candidate.mode),
            "score":offer.map(|o| o.score)}));
    }

    state.offer = offer;
    // Triangle (logical bit 10), and the tours' presses on their own offers.
    let shown = state.shown();
    enemy_battle_tour::set_offer_shown(shown.is_some_and(|c| {
        c.target.owner < SORA && !matches!(c.source, rc::Source::Hold | rc::Source::Auto(_))
    }));
    let triangle = std::mem::take(&mut game.input_queues.rc_queued)
        || tour_press(
            &game,
            shown,
            tick,
            talk.as_deref().map(|t| t.position.to_array()),
        );
    let row = shown.and_then(|c| commands.rows.get(&c.command).copied());
    let mut sora = sora_actor(&game, state.captor);
    // [I] The gun (NMPLAYER) runs its own reload (FUN_140404410); the
    // player is the gun there, so the hidden Sora's state does not gate it.
    if shown.is_some_and(|c| c.target.owner == super::nm_gun::OWNER) {
        sora = rc::Actor {
            window: true,
            ..Default::default()
        };
    }
    let battle = inputs.sora.battle;
    // The partner's mode 7 command (capture 253's Sparkle Ray) is only
    // shown; the press takes it from record 1 once Sora lands
    // (sora_capture.rs).
    let press = rc::press(
        &mut state.slot,
        rc::Manager {
            no_input: state.input_off,
            ..Default::default()
        },
        triangle,
        row.as_ref(),
        |row| {
            // FUN_1403b6950: Sora's windows, the target's (the room's
            // others take commands at any time [I]), or both.
            let target = rc::Actor {
                window: true,
                ..Default::default()
            };
            rc::usable(row, &sora, Some(&target), battle)
        },
    );
    match press {
        Some(rc::Press::Taken { command, .. }) => {
            if game.tours.crowd && super::crowd::sweep_aid() {
                super::crowd::free_sora();
            }
            let c = state.slot.shown;
            state.press = Some(c);
            // FUN_14015d660: the HUD's burst.
            if let Some(mut hud) = hud
                && let Some(m) = hud.menu.as_mut()
            {
                m.menu.burst();
            }
            // A code mod's prompt (host API 1.15): its mod alone is told,
            // and the command does none of its own work.
            let prompt = game.mod_ui.prompt(c.target.owner).map(|m| (m.slot, m.key));
            if let Some((slot, key)) = prompt {
                crate::mods::code::tell(
                    slot,
                    code_mods::frame::event::PROMPT_TAKEN,
                    key as i32,
                    0,
                    0,
                );
                game.event(serde_json::json!({"event":"mod_prompt_taken","tick":tick,
                    "slot":slot,"key":key}));
            } else {
                // FUN_1403a89a0: the taken command is held unless its record's
                // flag bit 9 says not to.
                if let Some(row) = row {
                    state.hold = rc::hold_after(&row, true).map(|cmd| (cmd, c.target));
                }
                // [I] FUN_1404025c0 puts the chest's command on its kill list
                // (FUN_14040a500), so nothing is left to hold.
                if (CHEST..CHEST + 0x100).contains(&c.target.owner) {
                    state.hold = None;
                }
                // FUN_1403a89a0 raises signal 0x1f with the command's id.
                if command != 0 {
                    game.world_signals
                        .mission_signals
                        .push((COMMAND_TAKEN, i32::from(command)));
                }
                // FUN_1403a8b10: the command's use count.
                if let Some(&counter) = commands.counters.get(&command) {
                    game.hit_state.command_presses.push(counter);
                }
                super::story_drive::took();
                game.event(serde_json::json!({"event":"reaction_taken","tick":tick,
                "command":command,"command_name":crate::dev_names::command(command),
                "source":format!("{:?}", c.source),"owner":c.target.owner}));
                // For code mods (host API 1.13): a reaction command taken.
                game.party_state.mod_events.push((
                    code_mods::frame::event::REACTION_USED,
                    i32::from(command),
                    0,
                ));
                carry_out(
                    &mut game,
                    actors,
                    c,
                    row,
                    tick,
                    &mut boards,
                    &mut pooh,
                    &mut minigames,
                    held,
                );
            }
        }
        Some(rc::Press::Refused) => {
            game.sound_requests.sound_queue.push((5, "menu_denied"));
            // [Run log] What dims a shown command (FUN_140402130's locks).
            let action = format!("{:?}", game.sora.player.action);
            if inputs.sora.battle {
                // [Test aid] The story drive fights first, then asks again.
                super::story_drive::refused_in_battle();
            }
            game.event(serde_json::json!({"event":"reaction_refused","tick":tick,
                "command":shown.map(|c| c.command),"flags":row.map(|r| r.flags),
                "no_control":inputs.sora.no_control,"won":inputs.sora.won,
                "battle":inputs.sora.battle,"group_lock":inputs.sora.group_lock,
                "action":action}));
        }
        Some(rc::Press::Ignored) => {
            // [Run log] Why a shown command was not taken.
            let action = format!(
                "{:?} frame {}",
                game.sora.player.action,
                game.sora.player.motion_frame(&game.clips)
            );
            game.event(serde_json::json!({"event":"reaction_ignored","tick":tick,
                "command":shown.map(|c| c.command),"mode":shown.map(|c| c.mode),
                "flags":row.map(|r| r.flags),"decider":row.map(|r| r.decider),
                "chain":row.map(|r| r.chain),"sora":format!("{sora:?}"),
                "action":action}));
        }
        _ => {}
    }
    // A row picked from an enemy's deck: the request runs as any command's
    // (FUN_1403d6fc0), so dispatcher case 0 (the "?" rows, command 104) does
    // nothing and the others reach FUN_1403a8b10's default branch on the
    // script's object. A menu decide is not held (+0xdd8 takes Triangle's).
    let picked = state
        .deck_pick
        .take()
        .and_then(|k| match k.checked_sub(ENEMY_RECORD) {
            Some(r) => enemy_record(actors, r).map(|(owner, cmd)| (k, owner, cmd)),
            None => enemy_deck(actors).and_then(|(owner, rows)| {
                // [Test aid] The story fights' player reads the rows.
                let k = super::story_fights::deck_row(k, rows)?;
                Some((k, owner, *rows.get(k)?))
            }),
        });
    if let Some((k, owner, command)) = picked {
        let row = commands.rows.get(&command).copied();
        // FUN_1403b21d0 asks the manager's vt+0x20 (FUN_1403b1e90) first:
        // FUN_1403b6950 on Sora, as for a reaction command. Hit on the crane
        // of Pete's boat (276) waits for the window of the swing before it.
        let taken = row.is_some_and(|r| rc::usable(&r, &sora, None, battle));
        game.event(serde_json::json!({"event":"enemy_deck_pick","tick":tick,
            "row":k,"command":command,"command_name":crate::dev_names::command(command),
            "owner":owner,"taken":taken}));
        if taken && row.is_some_and(|r| r.exec != 0) {
            if let Some(&counter) = commands.counters.get(&command) {
                game.hit_state.command_presses.push(counter);
            }
            let c = rc::Candidate {
                command,
                target: rc::Target {
                    owner,
                    ..Default::default()
                },
                source: rc::Source::Offered,
                ..Default::default()
            };
            carry_out(
                &mut game,
                actors,
                c,
                row,
                tick,
                &mut boards,
                &mut pooh,
                &mut minigames,
                held,
            );
        }
    }
    // A row of a script object's deck (FUN_1403b21d0): its mode below 4
    // (FUN_140401d60, its record's locks) runs it as Sora's request, whose
    // default branch (FUN_1403a8b10) is trigger 11 on the row's target, the
    // object that set the deck. [U] What the manager's vt+0x20 checks
    // before the request is not traced; the script's own case checks Riku's
    // state (B_EX170_LAST L9370).
    if let Some((actor, command)) = state.object_pick.take() {
        let row = commands.rows.get(&command).copied();
        let mode = row.map(|r| {
            let world = World {
                commands: &commands,
                actors,
                modes: exec_modes(&game, &commands),
                abilities: &game.sora.player.abilities,
                stock: game.items.as_ref().map(|i| &i.stock),
            };
            rc::mode(&world, &r, &inputs.sora)
        });
        game.event(serde_json::json!({"event":"object_deck_pick","tick":tick,
            "command":command,"command_name":crate::dev_names::command(command),
            "owner":actor,"mode":mode}));
        if mode.is_some_and(|m| m < 4) {
            if let Some(&counter) = commands.counters.get(&command) {
                game.hit_state.command_presses.push(counter);
            }
            let c = rc::Candidate {
                command,
                target: rc::Target {
                    owner: actor as u32,
                    ..Default::default()
                },
                source: rc::Source::Offered,
                ..Default::default()
            };
            carry_out(
                &mut game,
                actors,
                c,
                row,
                tick,
                &mut boards,
                &mut pooh,
                &mut minigames,
                held,
            );
        } else if mode.is_some_and(|m| m.wrapping_sub(5) < 2) {
            // FUN_140402110: a mode 5 or 6 row buzzes (se 5).
            game.sound_requests.sound_queue.push((5, "menu_denied"));
        }
    }
    game.reaction = state;
    game.reaction_commands = Some(commands);
}

/// The commands an actor offers now: its REACTION shapes and its script's
/// attacks that carry one (`Shape::attack`). One drawn for another player's
/// game offers what that game says it does (`shared_commands`).
pub fn actor_shapes(actor: &GalleryActor) -> Vec<rc::Shape> {
    let owner = actor.id as u32;
    if let (None, Some(fight)) = (&actor.battle, &actor.drawn_fight) {
        return fight
            .reactions
            .offers
            .iter()
            .map(|(o, centre)| rc::Shape {
                owner,
                group: o.group,
                command: o.command,
                centre: centre.to_array(),
                radius: o.radius.into(),
                height: o.height.into(),
                owner_yaw: actor.yaw,
                attack: o.attack,
            })
            .collect();
    }
    let mut shapes = Vec::new();
    let Some(battle) = actor.battle.as_ref().filter(|b| b.error.is_none()) else {
        return shapes;
    };
    if battle.brain.reaction_active() {
        for &(ref shape, kind, argument) in &battle.pose.reactions {
            // Kind 14 offers the command a clashed attack left (+0xcf0) and
            // argument 0x83 the spawn record's (+0x2c). [U] The clash
            // command isn't kept; actors made without a spawn record have 0.
            if kind != data::object_collision::REACTION {
                continue;
            }
            let Ok(argument) = u16::try_from(argument) else {
                continue;
            };
            let spawn = Some(battle.brain.spawn_command()).filter(|&c| c != 0);
            let command = rc::shape_command(5, argument, 0, spawn);
            if command == 0x83 {
                continue;
            }
            shapes.push(rc::Shape {
                owner,
                group: shape.group,
                command,
                centre: shape.centre.to_array(),
                radius: shape.radius,
                height: shape.height,
                owner_yaw: actor.yaw,
                attack: None,
            });
        }
    }
    // FUN_140407b40: attacks carrying a command (`attack_set_rc`), a sphere
    // at the attack's position plus its offset. [U] The facing gate turns
    // with the maker, not with an `attack_set_rc_owner` object.
    for a in battle.brain.script_attacks() {
        // Every attack carrying a command counts (+0x11c); its +0x118
        // owner only names the object of the candidate's reference
        // (FUN_1403bee00), Sora himself for Xigbar's 597 / 598. The
        // maker's script takes the command [I: trigger 11 to the maker,
        // whose own trigger 11 handles those commands].
        let Some(r) = a.rc else {
            continue;
        };
        let at = Vec3::from_array(a.position) + Vec3::from_array(r.offset);
        shapes.push(rc::Shape {
            owner,
            group: 0,
            command: r.command,
            centre: at.to_array(),
            radius: r.radius,
            height: r.height,
            owner_yaw: actor.yaw,
            attack: Some(a.serial as u32),
        });
    }
    shapes
}

/// The search's inputs from the room.
#[allow(clippy::too_many_arguments)]
fn inputs(
    game: &Game,
    actors: &[GalleryActor],
    talk: Option<&Talk>,
    state: &State,
    menu_kind: Option<u8>,
    boards: &super::skateboard_room::Boards,
    pooh: &super::pooh_room::PoohLink,
    minigames: &super::minigame_room::MinigameLink,
) -> rc::Inputs {
    let mut shapes = Vec::new();
    let mut attacks = Vec::new();
    for actor in actors {
        // An enemy in another player's command is his.
        if matches!(shared_commands::engaged(actor, game.tick), Some(Some(_))) {
            continue;
        }
        for s in actor_shapes(actor) {
            match s.attack {
                Some(_) => attacks.push(s),
                None => shapes.push(s),
            }
        }
    }
    // The Talk NPC's REACTION shape while nobody talks: a townsperson's own
    // entry (kind 5; argument 0x83 takes its spawn record's command, +0x2c,
    // FUN_140407de0), centred on the root raised by its height offset [I:
    // the root bone, the offset turned by the NPC's heading]; the test NPC
    // keeps the measured sphere (r 200, h 200, 200 up) and command 31.
    if let Some(t) = talk
        && t.active.is_none()
        && !game.talking
    {
        let shape = match t.reaction_shape {
            Some(e) => {
                let offset = Quat::from_rotation_y(t.yaw)
                    * Vec3::new(
                        f32::from(e.position[0]),
                        -f32::from(e.position[1]),
                        f32::from(e.position[2]),
                    );
                let spawn = (t.spawn_command != 0).then_some(t.spawn_command);
                let command = rc::shape_command(5, e.argument as u16, 0, spawn);
                (command != 0x83).then(|| rc::Shape {
                    owner: TALK,
                    group: e.group,
                    command,
                    centre: (t.position + offset + Vec3::Y * f32::from(e.position_height))
                        .to_array(),
                    radius: f32::from(e.radius),
                    height: f32::from(e.height),
                    owner_yaw: t.yaw,
                    attack: None,
                })
            }
            None => Some(rc::Shape {
                owner: TALK,
                group: 0,
                command: TALK_COMMAND,
                centre: (t.position + Vec3::Y * REACTION_SPHERE[2]).to_array(),
                radius: REACTION_SPHERE[0],
                height: REACTION_SPHERE[1],
                owner_yaw: t.yaw,
                attack: None,
            }),
        };
        shapes.extend(shape);
    }
    let p = Vec3::from_array(game.sora.player.position);
    // Code mods' prompts (`prompt_set`, host API 1.15): each a shape of
    // Talk's command (its row's distance and facing rules) under the mod's
    // own label, turned to Sora as a townsperson he talks to is.
    // [rewrite design: the original has no mods]
    if !game.talking {
        shapes.extend(game.mod_ui.prompts.iter().map(|m| {
            let to_sora = p - m.centre;
            rc::Shape {
                owner: m.owner,
                group: 0,
                command: TALK_COMMAND,
                centre: m.centre.to_array(),
                radius: m.radius,
                height: m.height,
                owner_yaw: to_sora.x.atan2(to_sora.z),
                attack: None,
            }
        }));
    }
    let drive = game.drive.as_ref();
    // The battle flag (DAT_142a11404) as the room keeps it. The room's own
    // Shadow is a battle for as long as it is in the room (a test-room
    // choice); a loaded game has it out (`game_save::apply_game`), and
    // counting it there kept the flag on for good: no field-only command
    // (flag bit 4 clear) was ever offered in a story room.
    let battle = game.enemy.as_ref().is_some_and(|rt| rt.enabled) || second_deck::battle(game);
    let sora = rc::Sora {
        centre: (p + Vec3::Y * SORA_OBJ[2]).to_array(),
        radius: SORA_OBJ[0],
        height: SORA_OBJ[1],
        yaw: game.sora.player.yaw,
        battle,
        no_control: game.sora.player.no_control(&game.clips),
        state: sora_actor(game, state.captor).state,
        form: drive.filter(|d| d.active).map_or(0, |d| d.form),
        // FUN_1403b6a10 refuses everything for +0xde0 == 0xc, a state the
        // room's forms never take [U: which]; Antiform (6) only dims the
        // slot (FUN_140408520, below).
        anti: false,
        // FUN_1403b5c10: the player object's class (its entry's +7); a
        // worn Roxas or lion Sora is not 1.
        class: game.drive.as_ref().map_or(1, |d| d.shown_class()),
        // +0x6cb bit 0 (set on every player object by its constructor,
        // FUN_140405030) with +0xe14: a limit runs (Limit Form's limits run
        // as limit scenes too, T210), or Sora rides a board (the skateboard
        // modes write 1..3 there, FUN_14053d430 / FUN_14053d580 /
        // FUN_14053d4f0 through FUN_140405a50). Then only 0x8000 bars a
        // command: Deliver (0x3d51) bars Sora and Roxas on foot but not on
        // a board, and Hop On (0xb313) is not offered while riding.
        limit: game.limits.party_limit.is_some() || boards.skate_state() != 0,
        won: game.battle_rules.battle_won,
        // [Rewrite] Nor while the kit lacks a capture a command may start.
        disabled: search_off(game) || super::boss::captures_loading(game),
        leader: true,
        hold: state.hold,
        // Range 25 of Sora's motion (+0x18c bit 20, +0x638) with the
        // partner (+0x2b0).
        partner: game
            .sora
            .player
            .partner_command(&game.clips)
            .zip(state.captor),
        no_shapes: game.limits.party_limit.is_some(),
        group_lock: state.group_lock,
        ..Default::default()
    };
    let sora_target = rc::Target {
        owner: SORA,
        ..Default::default()
    };
    // The lock-on target: the actor whose TARGET point is the one held.
    let locked = game
        .target_state
        .selected_target
        .filter(|_| game.target_state.target_locked)
        .and_then(|at| {
            actors.iter().find_map(|a| {
                let centre = match (&a.battle, &a.drawn_lock) {
                    (None, Some(l)) => Vec3::from_array(l.shapes.first()?.1.centre),
                    (b, _) => b.as_ref()?.pose.targets.first()?.centre,
                };
                (centre.distance(Vec3::from_array(at)) < 1.).then_some(a.id as u32)
            })
        });
    // The manager's record 1: whichever of a limit scene (a party limit or,
    // since T210, a Limit Form limit), a summon or a battle actor's script
    // (`command_override` on record 1, FUN_1403b2850; the record names the
    // actor) offered last tick.
    let offered = game
        .limits
        .party_limit
        .as_ref()
        .and_then(|l| l.offers[1])
        .map(|c| (c, sora_target))
        .or_else(|| {
            summon::offers(game).and_then(|o| o[1]).map(|c| {
                (
                    c,
                    rc::Target {
                        owner: SUMMON,
                        ..Default::default()
                    },
                )
            })
        })
        .or_else(|| {
            enemy_record(actors, 1).map(|(owner, c)| {
                (
                    c,
                    rc::Target {
                        owner,
                        ..Default::default()
                    },
                )
            })
        })
        // Balloon Bounce's Bounce (pooh_room.rs).
        .or_else(|| pooh.offer())
        // The final ride's Megalaser (minigame_room.rs).
        .or_else(|| {
            minigames.ride_offer().map(|c| {
                (
                    c,
                    rc::Target {
                        owner: super::minigame_room::RIDE_OWNER,
                        ..Default::default()
                    },
                )
            })
        })
        // The board's Grind while a rail is in reach (skateboard_room.rs).
        .or_else(|| {
            boards.grind_offer().map(|(c, owner)| {
                (
                    c,
                    rc::Target {
                        owner,
                        ..Default::default()
                    },
                )
            })
        })
        // The wrapping gun's reload while its shots warn (nm_gun.rs).
        .or_else(|| {
            super::nm_gun::offer().map(|c| {
                (
                    c,
                    rc::Target {
                        owner: super::nm_gun::OWNER,
                        ..Default::default()
                    },
                )
            })
        })
        // Range 20 of the motion a captor plays on Sora (sora_capture.rs).
        // [I] Which of several writers of record 1 in one tick wins is not
        // traced; this one is taken when no other offers.
        .or_else(|| super::sora_capture::offer(game, state.captor));
    // Mickey's record 1 (FUN_140414eb0) while his turn runs.
    let offered = super::mickey::offer(game)
        .map(|c| {
            (
                c,
                rc::Target {
                    owner: super::mickey::OWNER,
                    ..Default::default()
                },
            )
        })
        .or(offered);
    rc::Inputs {
        sora,
        sora_target,
        shapes,
        attacks,
        offered,
        shown: state.shown().map(|c| (c.command, c.target)),
        locked,
        auto: auto(game, menu_kind),
    }
}

/// The auto tail's inputs (FUN_1404081c0 after the shapes).
fn auto(game: &Game, menu_kind: Option<u8>) -> rc::Auto {
    let hp = game
        .enemy
        .as_ref()
        .map(|_| (game.sora.vitals.hp, game.sora.vitals.target.max_hp));
    let members: Vec<_> = game.party.iter().filter(|m| !m.stored).collect();
    let sora = Vec3::from_array(game.sora.player.position);
    // FUN_1403e7950: the limits the deck lists usable whose members carry
    // Auto Limit and stand within 500 of Sora. The room's members carry no
    // ability record: their Auto Limit counts as equipped [test-room choice,
    // as the Limit list's].
    let limits = game
        .limits
        .second_deck
        .as_ref()
        .map(|sd| {
            let room = second_deck::room(game, None);
            sd.limit_list(&room)
                .into_iter()
                .filter(|&(_, colour)| colour < 4)
                .filter_map(|(cmd, _)| {
                    let row = sd.limits.iter().find(|l| l.command == cmd)?;
                    let member = members.iter().position(|m| {
                        m.kind.character == row.members[1]
                            && Vec3::from_array(m.follower.position).distance(sora)
                                <= rc::AUTO_LIMIT_DISTANCE
                    })?;
                    Some((
                        cmd,
                        rc::Target {
                            owner: member as u32,
                            ..Default::default()
                        },
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    rc::Auto {
        menu_kind,
        blocked: false,
        status: hp.is_some(),
        auto_summon: game.sora.player.abilities.has(56),
        member_down: members.iter().any(|m| m.hp <= 0),
        hp_low: hp.is_some_and(|(cur, max)| cur <= max / 4),
        // FUN_1403e75d0: Sora up, no party limit, in battle, no MP charge.
        limit_ready: game.limits.party_limit.is_none()
            && second_deck::battle(game)
            && !game.sora.player.mp_charging
            && hp.is_some_and(|(cur, _)| cur > 0),
        limits,
    }
}

/// FUN_140401d60's cases that read the room: the Drive command of a form
/// (case 4, the Drive submenu's colour), the summons (0x48) and the limits
/// (0x2c3) as the second deck colours them.
fn exec_modes(game: &Game, commands: &Commands) -> HashMap<u16, u8> {
    let mut modes = HashMap::new();
    if let Some(d) = game.drive.as_ref() {
        for (&id, row) in &commands.rows {
            if row.exec == 4 && (1..6).contains(&row.argument) {
                let ok = d.selectable(row.argument as u8, &game.sora.player.drive);
                modes.insert(id, if ok { 0 } else { rc::MODE_DIM });
            }
        }
    }
    if let Some(sd) = game.limits.second_deck.as_ref() {
        let room = second_deck::room(game, None);
        for (cmd, colour) in sd
            .summon_list(&room)
            .into_iter()
            .chain(sd.limit_list(&room))
        {
            modes.insert(cmd, colour.min(9) as u8);
        }
    }
    modes
}

/// The actor `KH2RW_TOUR_RC_ROTATE` put Sora by last [Tour aid].
static RC_ROTATE_LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// `KH2RW_TOUR_RC_ROTATE`'s period [Tour aid].
/// [Tour aid] The nearest floor to `centre` that a standing Sora can reach
/// it from: rings 120 to 600 out, sixteen ways each (+x first), a floor no
/// higher than a little above the centre. A floor within 250 below it is
/// taken first (a street beside a poster, not the ground under the street's
/// edge), then within 500, then within 800.
fn stand_by_floor(world: &impl player::World, centre: Vec3) -> Option<Vec3> {
    let around = [120., 180., 240., 320., 420., 600.]
        .into_iter()
        .flat_map(|r| {
            (0..16).map(move |k| {
                let a = std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::TAU / 16.;
                centre + Vec3::new(a.sin(), 0., a.cos()) * r
            })
        });
    [250., 500., 800.].into_iter().find_map(|drop| {
        around.clone().find_map(|p| {
            let y = player::World::floor(world, p.x, p.z, centre.y + 60.)?;
            (y >= centre.y - drop).then_some(Vec3::new(p.x, y, p.z))
        })
    })
}

fn rc_rotate() -> Option<u64> {
    visual::env::var("KH2RW_TOUR_RC_ROTATE").and_then(|v| v.trim().parse().ok())
}

/// `KH2RW_TOUR_RC_SHAPE`'s commands [Tour aid].
fn rc_shape_commands() -> Option<Vec<u16>> {
    visual::env::var("KH2RW_TOUR_RC_SHAPE")
        .map(|v| v.split(',').filter_map(|c| c.trim().parse().ok()).collect())
}

/// The tours' Triangle presses, each on its own source's offer as before.
fn tour_press(
    game: &Game,
    shown: Option<rc::Candidate>,
    tick: u64,
    talker: Option<[f32; 3]>,
) -> bool {
    let Some(c) = shown else { return false };
    // The story drive takes the talk or gate it stood Sora at.
    if super::story_drive::takes(c.target.owner, tick, talker, game.mission.is_none()) {
        return true;
    }
    // [Test aid] A fight of `KH2RW_STORY_FIGHTS`: a player takes them.
    if c.target.owner != TALK
        && let Some(taken) = super::story_fights::press(c.command, tick)
    {
        return taken;
    }
    // The crowd tour's sweep aid takes the crowd's enemies' commands.
    if game.tours.crowd
        && super::crowd::sweep_aid()
        && c.target.owner < SORA
        && matches!(
            c.source,
            rc::Source::Shape | rc::Source::Partner | rc::Source::Offered
        )
    {
        return tick.is_multiple_of(2);
    }
    match c.source {
        rc::Source::Offered if game.limits.party_limit.is_some() => {
            // The autoplay taps a Limit Form limit's follow-up every 10
            // ticks (T210).
            let form = game.unattended.autoplay.is_some()
                && tick.is_multiple_of(10)
                && game
                    .limits
                    .party_limit
                    .as_ref()
                    .is_some_and(|r| player::limit_form::LIMITS.contains(&r.command));
            form || game.tours.deck && deck_tour::reaction(tick)
                || game.tours.limit && limit_tour::reaction(tick)
                || super::guest_limit_tour::reaction(game, tick)
        }
        rc::Source::Offered if c.target.owner == SUMMON => {
            game.tours.summon && summon_tour::mash(tick)
        }
        // The area tour takes a battle actor's offer as it does its shapes'.
        rc::Source::Offered
            if c.target.owner < SORA
                && game.tours.enemy_battle
                && enemy_battle_tour::presses_reactions() =>
        {
            enemy_battle_tour::reaction_press(tick)
        }
        rc::Source::Offered => game.unattended.autoplay.is_some(),
        // `KH2RW_TALK_PRESS=<tick>,...` [Test]: the ticks the autoplay
        // takes Talk on instead (a talk room's tutorial can hold tick 60).
        rc::Source::Shape if c.target.owner == TALK => {
            game.unattended.autoplay.is_some()
                && visual::env::var("KH2RW_TALK_PRESS").map_or(AUTOPLAY_TALK.contains(&tick), |v| {
                    v.split(',').any(|t| t.trim().parse() == Ok(tick))
                })
        }
        // `KH2RW_RC_PRESS=<tick>,...` [Test]: an unattended run takes an
        // object's command at those ticks (a story run's job objects), the
        // held one too (mode 8: a push pressed again, BB08's servant); with
        // `KH2RW_TOUR_RC_SHAPE=<command>`, that command only. `*` takes it
        // whenever it is offered (TT12_WORK_BOX's Jump, offered again each
        // time the bag throws Sora off).
        rc::Source::Shape | rc::Source::Hold
            if game.unattended.autoplay.is_some()
                && rc_shape_commands().is_none_or(|l| l.contains(&c.command))
                && visual::env::var("KH2RW_RC_PRESS").is_some_and(|v| {
                    v.trim() == "*" || v.split(',').any(|t| t.trim().parse() == Ok(tick))
                }) =>
        {
            true
        }
        // The area tour takes every reaction command an enemy offers.
        rc::Source::Shape if game.tours.enemy_battle && enemy_battle_tour::presses_reactions() => {
            enemy_battle_tour::reaction_press(tick)
        }
        rc::Source::Partner
            if game.tours.enemy_battle && enemy_battle_tour::presses_reactions() =>
        {
            enemy_battle_tour::reaction_press(tick)
        }
        rc::Source::Shape => {
            game.tours.sephiroth
                && super::sephiroth::tour_reaction(
                    tick,
                    game.sora.player.action.airborne(),
                    game.offers_seen,
                )
        }
        _ => false,
    }
}

/// The request's execution (FUN_1403d6fc0's default branch for a reaction
/// row). Talk and the record-1 follow-ups are carried out by their modules
/// from [`State::press`].
#[allow(clippy::too_many_arguments)]
fn carry_out(
    game: &mut Game,
    actors: &mut [GalleryActor],
    c: rc::Candidate,
    row: Option<rc::Row>,
    tick: u64,
    boards: &mut super::skateboard_room::Boards,
    pooh: &mut super::pooh_room::PoohLink,
    minigames: &mut super::minigame_room::MinigameLink,
    held: Option<u64>,
) {
    // FUN_140415500: Mickey's own commands.
    if c.target.owner == super::mickey::OWNER {
        super::mickey::press(game, c.command);
        return;
    }
    match c.source {
        // The 100 Acre Wood game's command (pooh_room.rs).
        rc::Source::Offered if c.target.owner == super::pooh_room::OWNER => {
            pooh.taken();
        }
        rc::Source::Offered if c.target.owner == super::minigame_room::RIDE_OWNER => {
            minigames.ride_taken();
        }
        // The wrapping gun's reload (FUN_140404410, nm_gun.rs).
        rc::Source::Offered if c.target.owner == super::nm_gun::OWNER => {
            super::nm_gun::reload_taken();
        }
        // Grind (523): the board's script runs `skateboard_ride_edge`.
        rc::Source::Offered
            if (super::skateboard_room::BOARD..super::skateboard_room::BOARD + 0x100)
                .contains(&c.target.owner) =>
        {
            boards.grind_taken();
        }
        rc::Source::Shape | rc::Source::Partner | rc::Source::Offered if c.target.owner < SORA => {
            // Sora's update (FUN_1403a89a0) runs the request the same tick
            // (FUN_1403d6fc0 → vt+0x138 → FUN_1403a8b10); the press already
            // tested his windows (FUN_1403b6950). FUN_1401b15f0, which takes
            // a request only in a command window, is the party members'
            // update (+0xe18 flags), not his.
            // Camera 3's object: the target of Sora's +0xdc8 record. His
            // constructor (FUN_1403a7a40) points +0xdc8 at the field
            // command's target holder (DAT_142a11208 = FIELD_COMMAND +
            // 0xbe8, updated by FUN_1403dd280 from FUN_1403fd690), whose
            // automatic and manual states FUN_1403dcd70 keeps: the room's
            // target holder (`enemy_target`). Its +4 is the object whose
            // TARGET point is held: the holder's actor.
            let selected = held.filter(|&id| actors.iter().any(|a| a.id == id));
            // FUN_1403a8b10 case 0x7f: a command whose row executes 0x7f
            // raises the signal of the target's record and nothing else,
            // whatever the target is. An object the area lists as a gate
            // is made as an actor too where it has a script, and its own
            // shape wins the slot from the gate's: the press then went to
            // the actor's script and nothing came of it (Space Paranoids'
            // tournament terminal, "Go To The Tournament").
            if row.is_some_and(|r| r.exec == 0x7f)
                && let Some(a) = actors.iter().find(|a| a.id as u32 == c.target.owner)
            {
                game.world_signals.gate_object_wanted = Some((c.command, a.position));
                return;
            }
            // One another player's game runs: this Sora does his part here and
            // its script hears of it there (`shared_commands::take_presses`).
            if let Some(a) = actors.iter().find(|a| a.id as u32 == c.target.owner)
                && is_drawn(a)
                && let Some(fight) = a.drawn_fight.as_ref()
            {
                sora_executes(game, row, c.target.owner, selected);
                let press = Press {
                    serial: 0,
                    age: 0,
                    actor: fight.host,
                    command: c.command,
                    group: c.target.group,
                    attack: c.target.attack,
                };
                super::shared_fight::note_press(tick, press);
                game.event(serde_json::json!({"event":"reaction_executed","tick":tick,
                    "command":c.command,"owner":c.target.owner,"host_actor":fight.host,
                    "drawn":true}));
                return;
            }
            if let Some(k) = actors
                .iter()
                .position(|a| a.id as u32 == c.target.owner && a.battle.is_some())
            {
                if super::other_players::here(game) {
                    shared_commands::pin(&mut actors[k], None, tick);
                }
                let (before, rest) = actors.split_at_mut(k);
                let Some((target, after)) = rest.split_first_mut() else {
                    return;
                };
                let Some(battle) = target.battle.as_mut() else {
                    return;
                };
                let camera = row.map(|r| r.camera);
                sora_executes(game, row, c.target.owner, selected);
                // FUN_1403b5fa0: trigger 11 on the target's script, with the
                // engine's one object list: F_BB100's Sprinkle looks for
                // Mrs. Potts and Cogsworth (`obj_search_by_entry`).
                let lend = |me: &mut super::enemy_battle::Brain,
                            others: &mut [super::enemy_gallery::GalleryActor],
                            back: bool| {
                    if let super::enemy_battle::Brain::Script(me) = me {
                        for other in others.iter_mut() {
                            if let Some(other) = super::enemy_battle::fighter_brain(other) {
                                if back {
                                    other.take_back_objects(me);
                                } else {
                                    other.lend_objects(me);
                                }
                            }
                        }
                    }
                };
                lend(&mut battle.brain, before, false);
                lend(&mut battle.brain, after, false);
                battle
                    .brain
                    .command(c.command, c.target.group, c.target.attack);
                lend(&mut battle.brain, before, true);
                lend(&mut battle.brain, after, true);
                let action = format!("{:?}", game.sora.player.action);
                let frame = game.sora.player.frame;
                let watch = format!("{:?}", game.target_state.camera_watch);
                game.event(serde_json::json!({"event":"reaction_executed","tick":tick,
                    "command":c.command,"owner":c.target.owner,"sora_action":action,"sora_frame":frame,
                    "camera":camera,"watch":watch}));
            }
        }
        // FUN_1403a8b10 case 0x37: the save point's menu (FUN_1403a5650(7),
        // FUN_1402e4950); the camp hosts it.
        rc::Source::Shape if c.command == SAVE_COMMAND => {
            game.menu_asks.save_menu_wanted = true;
            game.event(
                serde_json::json!({"event":"save_menu_requested","tick":tick,
                "save_point":c.target.owner - SAVE_POINT}),
            );
        }
        // FUN_1403a8b10 case 0x20: the chest opens (chest.rs).
        rc::Source::Shape if (CHEST..CHEST + 0x100).contains(&c.target.owner) => {
            game.treasure.chest_wanted = Some((c.target.owner - CHEST) as usize);
        }
        // The board's script, trigger 11 with Hop On (skateboard_room.rs).
        rc::Source::Shape
            if (super::skateboard_room::BOARD..super::skateboard_room::BOARD + 0x100)
                .contains(&c.target.owner) =>
        {
            boards.hop_on(c.target.owner);
        }
        // FUN_1403a8b10's default branch: the skater's trigger 11
        // (FUN_1403b5fa0) with Deliver. n_ex690_skate_r's case raises 82
        // (1:41), then plays the hand-off on the rider (6:33 motion 264,
        // 6:34 252, 6:48 40 points in 60), the same as the board script's
        // own case for the command (skateboard_room's trick table).
        rc::Source::Shape
            if (TOWNSPERSON..TOWNSPERSON + 0x100).contains(&c.target.owner)
                && c.command == DELIVER =>
        {
            game.world_signals.mission_signals.push((DELIVERED, 0));
            boards.choose(DELIVER);
        }
        // FUN_1403a8b10 case 0x7f, FUN_1403aabe0: a shop's signal.
        rc::Source::Shape if (SHOP..SHOP + 0x100).contains(&c.target.owner) => {
            game.menu_asks.shop_wanted = Some((c.target.owner - SHOP) as i16);
        }
        // FUN_1403a8b10 case 0x1e (the talk's op 3) or 0x7f: the signal.
        rc::Source::Shape if (GATE..GATE + 0x100).contains(&c.target.owner) => {
            game.world_signals.gate_wanted = Some((c.target.owner - GATE) as usize);
        }
        rc::Source::Auto(item) => {
            let Some(row) = game
                .reaction_commands
                .as_ref()
                .and_then(|r| r.rows.get(&c.command))
                .copied()
            else {
                return;
            };
            match row.exec {
                // An auto form: the Drive command of its form.
                4 => {
                    if let Some(d) = game.drive.as_mut() {
                        d.request = Some(row.argument as u8);
                    }
                }
                // Auto Summon: the summon's command.
                0x48 => {
                    if let Err(e) = summon::start(game, c.command, tick) {
                        game.event(serde_json::json!({"event":"auto_summon_refused",
                            "tick":tick,"command":c.command,"error":e}));
                    }
                }
                // Auto Limit: the limit's command.
                _ => game.limits.limit_request = Some(c.command),
            }
            game.event(serde_json::json!({"event":"reaction_auto","tick":tick,
                "item":item,"command":c.command}));
        }
        _ => {}
    }
}

/// FUN_1403a8b10's default branch, Sora's side: his combo counters, the
/// record's +0x25 on his physics mode and his knock-slide, and the camera.
fn sora_executes(game: &mut Game, row: Option<rc::Row>, owner: u32, selected: Option<u64>) {
    game.sora
        .player
        .reaction_executed(row.map_or(0, |r| r.action));
    // FUN_1403d6fc0 → FUN_1403aa180 for the leader (+0x6c8 bit 7, set by his
    // constructor FUN_1403a7a40): the record's +0x1d camera 1 watches the
    // command's target (FUN_140176310, camera mode 3) until Sora can act
    // again; camera 3 watches the +0xdc8 record's target (Dragoon's and
    // B_EX130's Jump) when there is one. [U] The exe makes this call for
    // every command FUN_1403d6fc0 runs; the room only for these.
    match row.map(|r| r.camera) {
        Some(1) => {
            game.target_state.camera_watch = Some(super::boss::Watch::Actor(owner.into()));
        }
        Some(3) => {
            if let Some(id) = selected {
                game.target_state.camera_watch = Some(super::boss::Watch::Actor(id));
            }
        }
        _ => {}
    }
}

/// FUN_1403c9c00 for a collision entry on an object's root (bone code
/// 0x4000, the object's own matrix): the entry's offset (Y down) turned by
/// the object's heading, raised by its height offset. [I] An entry on another
/// bone of an object whose pose the room does not keep is taken on the root.
fn root_point(position: Vec3, yaw: f32, e: &data::object_collision::Entry) -> Vec3 {
    let [x, y, z] = e.position.map(f32::from);
    position
        + Quat::from_rotation_y(yaw) * Vec3::new(x, -y, z)
        + Vec3::Y * f32::from(e.position_height)
}

/// Where the marker of a shape the search offered stands (FUN_140408520 ->
/// FUN_1403bdde0 -> FUN_1403be0f0): the target's TARGET shape (kind 3) of
/// the REACTION shape's group, else its first live TARGET shape, else the
/// object's own position. Not the REACTION shape itself, whose centre sits
/// far over the object (a townsperson's is 200 up, a chest's 150 up). Save
/// points' models (SAVE_POINT, WORLD_POINT) hold no TARGET entry, so theirs
/// stands at the object. Other offerers (Sora, boards, the summon) keep
/// the shape's centre.
fn mark_point(
    actors: &[GalleryActor],
    talk: Option<&Talk>,
    area: Option<&AreaRes>,
    s: &rc::Shape,
) -> Vec3 {
    let centre = Vec3::from_array(s.centre);
    let current = area.map(|a| &a.current);
    let gate = |g: &crate::area::Gate| {
        g.mark
            .map_or(g.position, |e| root_point(g.position, 0., &e))
    };
    match s.owner {
        TALK => talk.map_or(centre, Talk::mark_point),
        o if (SAVE_POINT..GATE).contains(&o) => current
            .and_then(|c| c.save_points.get((o - SAVE_POINT) as usize))
            .map_or(centre, |&(at, _)| at),
        o if (GATE..CHEST).contains(&o) => current
            .and_then(|c| c.gates.get((o - GATE) as usize))
            .map_or(centre, gate),
        o if (CHEST..SHOP).contains(&o) => current
            .and_then(|c| c.chests.get((o - CHEST) as usize))
            .map_or(centre, |c| {
                c.kind
                    .mark
                    .map_or(c.position, |e| root_point(c.position, c.yaw, &e))
            }),
        o if (SHOP..SHOP + 0x100).contains(&o) => current
            .and_then(|c| c.shops.iter().find(|g| g.signal == (o - SHOP) as i32))
            .map_or(centre, gate),
        o if o < SORA => actors
            .iter()
            .find(|a| a.id as u32 == o)
            .map_or(centre, |a| {
                if let (None, Some(l)) = (&a.battle, &a.drawn_lock) {
                    return l
                        .shapes
                        .first()
                        .map_or(a.position, |s| Vec3::from_array(s.1.centre));
                }
                a.battle
                    .as_ref()
                    .and_then(|b| {
                        let groups = b.assets.default_groups;
                        super::enemy_target::group_shape(
                            &b.pose.targets,
                            |g| b.brain.group_on(g, groups),
                            s.group,
                        )
                    })
                    .map_or(a.position, |t| t.centre)
            }),
        _ => centre,
    }
}

/// The slot's marker for the HUD: its creation serial, `fiel` group and the
/// target point (Sora's body for his own offers).
pub fn marker(game: &Game) -> Option<(u32, usize, [f32; 3])> {
    let (serial, group) = game.reaction.slot.marker_group()?;
    let target = game.reaction.slot.shown.target;
    let at = game
        .reaction
        .points
        .iter()
        .find(|(t, _)| *t == target)
        .map(|(_, at)| *at)
        .unwrap_or_else(|| {
            let p = Vec3::from_array(game.sora.player.position);
            (p + Vec3::Y * SORA_OBJ[2]).to_array()
        });
    Some((serial, usize::from(group), at))
}

/// The slot as the command menu shows it (FUN_14015d670's inputs).
pub fn menu_reaction(game: &Game) -> Option<field_command_menu::Reaction> {
    // The room hides the slot while a field talk runs.
    if game.talking {
        return None;
    }
    let c = game.reaction.shown()?;
    let commands = game.reaction_commands.as_ref()?;
    let row = commands.rows.get(&c.command)?;
    Some(field_command_menu::Reaction {
        command: c.command,
        // (A code mod's prompt shows the mod's own label.)
        label: game
            .mod_ui
            .prompt(c.target.owner)
            .map(|m| &m.label)
            .or(commands.names.get(&c.command))
            .or((c.target.owner == TALK).then_some(&game.reaction.talk_label))
            .cloned()
            .unwrap_or_default(),
        mode: c.mode,
        flag3: row.flags & 8 != 0,
        restart: c.flags & 2 != 0,
    })
}

/// The save points' effects: each starts its element 1 when the area loads
/// (FUN_140418e30); while the heal sets a save point's pulse (+0xc08,
/// FUN_140418f30) FUN_140418a00 keeps its element 2 running (se000 #29) and
/// ends it once the pulse is gone. An area change ends them all.
/// A save point's own object effects (`obj/SAVE_POINT.a.us`,
/// `obj/WORLD_POINT.a.us`).
fn point_pax(a: &AreaRes, k: usize) -> Option<Arc<data::object_effect::Pax>> {
    if a.current.world_points.get(k).copied().unwrap_or(false) {
        a.current
            .world_point_pax
            .clone()
            .or_else(|| a.current.save_point_pax.clone())
    } else {
        a.current
            .save_point_pax
            .clone()
            .or_else(|| a.current.world_point_pax.clone())
    }
}

fn save_point_effects(
    game: &mut Game,
    state: &mut State,
    area: Option<&AreaRes>,
    healing: bool,
    offer: Option<rc::Offer>,
) {
    let place = area.map(|a| (a.current.world, a.current.area));
    if place != state.glow_area {
        if state.glow_area.is_some() {
            game.fx_state.fx_release.extend([SAVE_GLOW, SAVE_PULSE]);
        }
        state.glow_area = place;
        state.pulse = false;
        if let Some(a) = area {
            for (k, &(at, _)) in a.current.save_points.iter().enumerate() {
                let Some(pax) = point_pax(a, k) else { continue };
                game.fx_state.fx_queue.push(drive_fx::Placed {
                    req: drive_fx::FxRequest {
                        pax: pax.clone(),
                        id: 1,
                        owner: SAVE_GLOW,
                    },
                    anchor: drive_fx::Anchor::World {
                        at,
                        pitch: 0.,
                        yaw: 0.,
                    },
                });
            }
        }
    }
    let index = offer
        .map(|o| o.candidate.target.owner)
        .filter(|&o| o >= SAVE_POINT)
        .map(|o| (o - SAVE_POINT) as usize);
    let point = index
        .and_then(|k| area?.current.save_points.get(k))
        .map(|&(at, _)| at);
    let pulse = healing && point.is_some();
    if pulse
        && !state.pulse
        && let (Some(at), Some(pax)) = (point, area.zip(index).and_then(|(a, k)| point_pax(a, k)))
    {
        game.fx_state.fx_queue.push(drive_fx::Placed {
            req: drive_fx::FxRequest {
                pax,
                id: 2,
                owner: SAVE_PULSE,
            },
            anchor: drive_fx::Anchor::World {
                at,
                pitch: 0.,
                yaw: 0.,
            },
        });
        let tick = game.tick;
        game.event(serde_json::json!({"event":"save_point_pulse","tick":tick,"on":true}));
    } else if !pulse && state.pulse {
        game.fx_state.fx_release.push(SAVE_PULSE);
        let tick = game.tick;
        game.event(serde_json::json!({"event":"save_point_pulse","tick":tick,"on":false}));
    }
    state.pulse = pulse;
}

/// FUN_140418f30: the save point's heal. Its timer gains 1.0 a frame; at
/// 2.0 each party member gets 1 HP and 1 MP (FUN_1403c0c30 / FUN_1403c0cd0,
/// which shortens a running MP charge instead) unless already full, a member
/// whose object is not out is refilled at once (FUN_1403c2040 /
/// FUN_1403c0860), and the timer starts again.
fn save_heal(game: &mut Game, timer: &mut f32) {
    *timer += SAVE_HEAL_STEP;
    if *timer < SAVE_HEAL_AT {
        return;
    }
    *timer = 0.;
    let mut healed = 0;
    // Sora (his HP is kept by the battle runtime, when there is one).
    let hp_full = game
        .enemy
        .as_ref()
        .is_none_or(|_| game.sora.vitals.hp >= game.sora.vitals.target.max_hp);
    let mp = &game.sora.player.mp;
    if !(hp_full && !mp.charging() && mp.cur >= mp.max) {
        if game.enemy.is_some() {
            let v = &mut game.sora.vitals;
            v.hp = (v.hp + 1).min(v.target.max_hp);
        }
        game.sora.player.mp.add(1);
        healed += 1;
    }
    for m in &mut game.party {
        if m.stored {
            m.hp = m.max_hp;
            m.mp.cur = m.mp.max;
            continue;
        }
        let full = m.hp >= m.max_hp && !m.mp.charging() && m.mp.cur >= m.mp.max;
        if !full {
            m.hp = (m.hp + 1).min(m.max_hp);
            m.mp.add(1);
            healed += 1;
        }
    }
    if healed > 0 {
        let tick = game.tick;
        let hp = game.enemy.as_ref().map(|_| game.sora.vitals.hp);
        let mp = game.sora.player.mp.cur;
        game.event(serde_json::json!({"event":"save_heal","tick":tick,"sora_hp":hp,"sora_mp":mp}));
    }
}
