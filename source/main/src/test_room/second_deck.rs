//! The second command deck (menu 6, FUN_1403f3860): Attack, Summon, Party
//! and Limit, shown in place of the top deck with left (FUN_1403f2470), and
//! the lists its rows open (FUN_1403f29e0 fills them every frame): Summon
//! (menu 7, FUN_1403e6d10), Party (menu 8) and Limit (menu 9,
//! FUN_1403e7b30). Row colours follow FUN_140401d60 and FUN_1403b0f20's
//! submenu rule (5 when the list is empty, 1 when no entry is usable).
//!
//! An entry executed from a list closes the menu (as the original queues the
//! command) and is logged; a limit, a summon, a Genie form and a member's
//! party change (`party_change`) then run.
use super::game_save;
use super::room_load::bar_entry;
use super::room_state::Game;
use data::{command_table::Command, item_table};
use std::collections::HashMap;
use visual::field_command_menu::{Decision, Item, SECOND_DECK};

pub const SUMMON: u16 = 0x48;
pub const PARTY: u16 = 0x49;
pub const LIMIT: u16 = 0x51;
/// The deck's Limit row (FUN_1403f3860: Attack, Summon, Party, Limit).
pub const LIMIT_ROW: usize = 3;
/// Shown while a summon is out (FUN_1403de250 != 0).
pub const DISMISS: u16 = 0x13c;
/// The empty row (message 0x8503, icon 0; FUN_140401d60 gives it 5).
pub const BLANK: u16 = 0x68;
/// Row 2 while Genie is out (0x25d, submenu 3: his forms).
pub const GENIE: u16 = 0x25d;
/// Menu 3 as FUN_1403f3230 builds it with Genie out.
pub const GENIE_LIST: usize = 3;
/// FUN_1403de370's forms (1..5 without Anti) and FUN_1403de240's command
/// for each (0x1405c83a6).
const GENIE_FORMS: [(u8, u16); 4] = [(1, 0x217), (2, 0x218), (4, 0x219), (5, 0x21a)];
/// Menu kinds of the lists.
pub const SUMMON_LIST: usize = 7;
pub const PARTY_LIST: usize = 8;
pub const LIMIT_LIST: usize = 9;
/// A code mod's own list in the Party row's place (host API 1.10).
pub const MOD_LIST: usize = visual::field_command_menu::MOD_LIST;
/// 0x1405c8fa0 (FUN_1403e6080): the Party list's command by character id
/// (2 Donald, 3 Goofy, 5 Auron, 6 Mulan, 7 Aladdin, 8 Jack Sparrow, 9 Beast,
/// 10 Jack Skellington, 11 Simba, 12 Tron, 13 Riku, 15 Ping).
const MEMBER_COMMANDS: [u16; 16] = [
    0, 0, 0x5c, 0x5d, 0, 0x5e, 0x60, 0x72, 0x62, 0x63, 0x64, 0x65, 0x66, 0xb4, 0, 0x5f,
];
/// Item category of an ability (item +2), whose +4 is its bit.
const ABILITY_KIND: u8 = 0x13;

/// 00battle `sumn` (0x40-byte rows after an 8-byte header): the summon's
/// command, the charm item that offers it, its object entry (+4, the one
/// FUN_1403de610 spawns), a second object (+8: Tinker Bell) and its
/// finisher's command (+0xc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SummonRow {
    pub command: u16,
    pub charm: u16,
    pub object: u16,
    pub extra: u16,
    pub limit: u16,
}

/// 00battle `limt` (0x40-byte rows after an 8-byte header): id, the three
/// participants (character ids; 200-204 are summons), the command (+0x28),
/// the ability the first participant needs (+0x2a) and the world (+0x2c, 0
/// any).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LimitRow {
    pub id: u8,
    pub members: [u8; 3],
    pub command: u16,
    pub ability: u16,
    pub world: u8,
    /// +4: the limit file's name (`limit/<lang>/<file>`).
    pub file: [u8; 32],
}

impl LimitRow {
    pub fn file_name(&self) -> String {
        let end = self.file.iter().position(|&b| b == 0).unwrap_or(32);
        String::from_utf8_lossy(&self.file[..end]).into_owned()
    }
}

fn rows(table: &[u8]) -> impl Iterator<Item = &[u8; 0x40]> {
    let count = table
        .get(4..8)
        .map_or(0, |w| u32::from_le_bytes(w.try_into().unwrap()) as usize);
    table
        .get(8..)
        .unwrap_or_default()
        .as_chunks::<0x40>()
        .0
        .iter()
        .take(count)
}

pub fn read_summons(sumn: &[u8]) -> Vec<SummonRow> {
    rows(sumn)
        .map(|r| SummonRow {
            command: u16::from_le_bytes([r[0], r[1]]),
            charm: u16::from_le_bytes([r[2], r[3]]),
            object: u16::from_le_bytes([r[4], r[5]]),
            extra: u16::from_le_bytes([r[8], r[9]]),
            limit: u16::from_le_bytes([r[0xc], r[0xd]]),
        })
        .collect()
}

pub fn read_limits(limt: &[u8]) -> Vec<LimitRow> {
    rows(limt)
        .map(|r| LimitRow {
            id: r[0],
            members: [r[1], r[2], r[3]],
            command: u16::from_le_bytes([r[0x28], r[0x29]]),
            ability: u16::from_le_bytes([r[0x2a], r[0x2b]]),
            world: r[0x2c],
            file: r[4..0x24].try_into().expect("32 bytes"),
        })
        .collect()
}

/// What the deck's rules read from the room this frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Room {
    /// The party slots 1 and 2 in the field: character id and whether the
    /// member is up (not KO).
    pub members: Vec<(u8, bool)>,
    pub airborne: bool,
    /// The battle flag (DAT_142a11404).
    pub battle: bool,
    pub mp: i32,
    pub charging: bool,
    /// A limit is running (DAT_142a24cc0).
    pub limit_running: bool,
    /// FUN_1403a39b0: the running mission's limit cost (+0x6a4, its record
    /// kind 10) in place of every party limit's own, when not 0.
    pub limit_cost: Option<i32>,
    /// Full Drive bars (stat +0x1b1) and whether a form is on.
    pub drive_level: u8,
    pub in_form: bool,
    /// The world index, when the room stands in one.
    pub world: Option<u8>,
    /// Owned charm items.
    pub charms: Vec<u16>,
    /// The limit abilities each participant's own ability block holds
    /// (FUN_1403e81a0 -> FUN_1403d7470): character, bit.
    pub held_bits: Vec<(u8, u16)>,
    /// FUN_1403e8f30 refuses a party change (no reserve in the world's row,
    /// or a change or summon holds the flags); a running limit is
    /// `limit_running`.
    pub change_blocked: bool,
    /// The members FUN_1403c3950 / FUN_1403e37f0 hold back from a change
    /// (in a limit's motion, rebuilt, or locked in the row), by character.
    pub change_locked: Vec<u8>,
    /// A code mod manages the party (`party_manage`): every member is
    /// listed, one out of the field too, and choosing one tells the mod
    /// (`party_change::party_change_request`). [rewrite design]
    pub managed: bool,
    /// Commands the current form disables (FUN_1403b6cb0).
    pub masked: Vec<u16>,
    /// The summon state (DAT_142a24edc: 0 none, 1 appearing, 2 out, 3
    /// leaving).
    pub summon_state: u8,
    /// The summon out is Genie (DAT_1409acdd5).
    pub genie: bool,
    /// Drive forms owned (FUN_1403c4720 of FUN_1403c3ef0(form)), by form.
    pub forms_owned: [bool; 7],
    /// Sora's body is the lion (his class's kind, +0xde0, is 7).
    pub lion: bool,
    /// A code mod's own command in the Party row's place (`deck_party`,
    /// host API 1.10). [rewrite design]
    pub mod_deck: Option<std::sync::Arc<code_mods::frame::DeckParty>>,
}

/// A code mod's text in the system font: a letter the font lacks (and a
/// brace, which would start a code) is a space. [rewrite design]
pub fn mod_text(text: &str) -> Vec<u8> {
    let space = data::message_write::encode_text(" ").unwrap_or_default();
    let mut out = Vec::new();
    for c in text.chars() {
        let one = if matches!(c, '{' | '}') {
            None
        } else {
            data::message_write::encode_text(&c.to_string()).ok()
        };
        let one = one.unwrap_or_else(|| space.clone());
        out.extend(one.iter().take_while(|&&b| b != 0));
    }
    out
}

/// FUN_1403e81a0 / FUN_1403e7800: with the lion's body (+0xde0 = 7) no
/// limit row with Donald (2) or Goofy (3) is listed or found.
pub fn lion_refuses(lion: bool, members: &[u8]) -> bool {
    lion && members.iter().any(|&m| m == 2 || m == 3)
}

pub struct SecondDeck {
    pub summons: Vec<SummonRow>,
    pub limits: Vec<LimitRow>,
    pub commands: HashMap<u16, Command>,
    /// Command labels by command id.
    pub names: HashMap<u16, Vec<u8>>,
    /// Ability item id to its bit (item +4) for ability items.
    pub ability_bits: HashMap<u16, u16>,
    /// The open list's commands in row order, and its kind.
    pub list: Vec<u16>,
    pub list_kind: usize,
}

pub fn load(battle: &[u8], system: &[u8]) -> Result<SecondDeck, Box<dyn std::error::Error>> {
    let commands = data::command_table::read(bar_entry(system, b"cmd\0")?)?
        .into_iter()
        .map(|c| (c.id, c))
        .collect();
    let ability_bits = item_table::read(bar_entry(system, b"item")?)?
        .into_iter()
        .filter(|i| i.kind == ABILITY_KIND)
        .map(|i| (i.id, i.amount))
        .collect();
    Ok(SecondDeck {
        summons: read_summons(bar_entry(battle, b"sumn")?),
        limits: read_limits(bar_entry(battle, b"limt")?),
        commands,
        names: HashMap::new(),
        ability_bits,
        list: Vec::new(),
        list_kind: 0,
    })
}

impl SecondDeck {
    /// (command, message id) of every label the deck and its lists show.
    pub fn wanted_names(&self) -> Vec<(u16, u32)> {
        let mut ids = vec![SUMMON, PARTY, LIMIT, DISMISS, BLANK, GENIE];
        ids.extend(GENIE_FORMS.iter().map(|f| f.1));
        ids.extend(self.summons.iter().map(|s| s.command));
        ids.extend(MEMBER_COMMANDS.iter().filter(|&&c| c != 0));
        ids.extend(self.limits.iter().map(|l| l.command));
        // The limits' follow-ups (execute 81) show as reaction commands.
        ids.extend(
            self.commands
                .values()
                .filter(|c| c.execute == 81)
                .map(|c| c.id),
        );
        ids.sort_unstable();
        ids.dedup();
        ids.into_iter()
            .filter_map(|id| Some((id, self.commands.get(&id)?.name)))
            .collect()
    }

    /// The ability bits the limits ask of their first participants
    /// (character, bit).
    pub fn limit_bits(&self) -> Vec<(u8, u16)> {
        self.limits
            .iter()
            .filter_map(|l| Some((l.members[0], *self.ability_bits.get(&l.ability)?)))
            .collect()
    }

    fn item(&self, command: u16, colour: usize) -> Item {
        Item {
            label: self.names.get(&command).cloned().unwrap_or_default(),
            icon: self.commands.get(&command).map_or(0, |c| c.icon),
            colour,
        }
    }

    /// FUN_1403b6cf0 and FUN_1403b6cb0, the tail of FUN_140401d60: flag
    /// bit 1 commands are unusable in the air, flag bit 16 ones outside a
    /// battle, and the form's mask.
    fn masked(&self, room: &Room, command: u16) -> bool {
        let flags = self.commands.get(&command).map_or(0, |c| c.flags);
        (flags & 2 != 0 && room.airborne)
            || (flags & 0x1_0000 != 0 && !room.battle)
            || room.masked.contains(&command)
    }

    fn with_mask(&self, room: &Room, command: u16, colour: usize) -> usize {
        if self.masked(room, command) {
            5
        } else {
            colour
        }
    }

    /// Menu 7 (FUN_1403e6d10): each summon whose charm is owned, in table
    /// order. An entry (execute 72, no submenu) takes Drive's test: usable
    /// with its cost (+0x1c) in full bars outside a form [I: the player
    /// state bits and FUN_1404005e0 are not modelled].
    pub fn summon_list(&self, room: &Room) -> Vec<(u16, usize)> {
        self.summons
            .iter()
            .filter(|s| room.charms.contains(&s.charm))
            .map(|s| {
                let cost = self.commands.get(&s.command).map_or(0, |c| c.cost);
                let colour = if !room.in_form && room.drive_level >= cost {
                    0
                } else {
                    5
                };
                (s.command, self.with_mask(room, s.command, colour))
            })
            .collect()
    }

    /// Menu 8 (FUN_1403f3000): the two party slots' members (FUN_1403e3680)
    /// with their command from 0x1405c8fa0; 5 unless FUN_1403e8f30 (no limit
    /// running, a reserve, no change) and FUN_1403c38f0 (the member up and
    /// free to leave) allow the change.
    pub fn party_list(&self, room: &Room) -> Vec<(u16, usize)> {
        room.members
            .iter()
            .take(if room.managed {
                code_mods::frame::PARTY_MAX
            } else {
                2
            })
            .filter_map(|&(character, up)| {
                let command = *MEMBER_COMMANDS.get(character as usize)?;
                (command != 0).then(|| {
                    let colour = if room.limit_running
                        || room.change_blocked
                        || !up
                        || room.change_locked.contains(&character)
                    {
                        5
                    } else {
                        0
                    };
                    (command, self.with_mask(room, command, colour))
                })
            })
            .collect()
    }

    /// Menu 9 (FUN_1403e7b30 with FUN_1403e81a0): every limit whose
    /// participants are all in the field, whose world is this one (or
    /// any), whose first participant has its ability, and that is not a
    /// summon's; the first row of each id wins. Colour from FUN_1403d88e0
    /// (all-MP cost: 2 while MP is short), then 5 outside a battle, while
    /// MP charges or a limit runs (FUN_1403e75d0) or with a participant
    /// down (FUN_1403e7e10). The ability (+0x2a, an item of kind 0x13) is
    /// tested on the first participant's own block: Sora's for Trinity
    /// Limit, Donald's or Goofy's for theirs (their character records).
    pub fn limit_list(&self, room: &Room) -> Vec<(u16, usize)> {
        let present = |m: u8| m == 0 || m == 1 || room.members.iter().any(|&(c, _)| c == m);
        let up = |m: u8| m <= 1 || room.members.iter().any(|&(c, up)| c == m && up);
        let mut seen = 0u32;
        let mut out = Vec::new();
        for l in &self.limits {
            let summon = l.members[1].wrapping_add(0x38) < 5;
            if summon
                || l.ability == 0
                || !(l.world == 0 || Some(l.world) == room.world)
                || !l.members.iter().all(|&m| present(m))
                || lion_refuses(room.lion, &l.members)
            {
                continue;
            }
            if let Some(&bit) = self.ability_bits.get(&l.ability)
                && !room.held_bits.contains(&(l.members[0], bit))
            {
                continue;
            }
            let bit = 1u32 << (l.id & 0x1f);
            if seen & bit != 0 {
                continue;
            }
            seen |= bit;
            let own = self.commands.get(&l.command).map_or(0, |c| c.cost);
            let cost = super::boss::limit_cost(room.limit_cost, own);
            let mut colour =
                player::limit_form::colour(cost, room.limit_running, room.mp, room.charging);
            colour = self.with_mask(room, l.command, colour);
            let usable = room.battle
                && !room.charging
                && !room.limit_running
                && l.members.iter().all(|&m| up(m));
            if !usable {
                colour = 5;
            }
            out.push((l.command, colour));
        }
        out
    }

    /// Menu 3 with Genie out (FUN_1403f3230): Sora's owned forms but Anti
    /// (FUN_1403de370), each as Genie's form command aimed at Genie.
    /// [I] Colour 0 (FUN_1403b0f20 with Genie's record).
    pub fn genie_list(&self, room: &Room) -> Vec<(u16, usize)> {
        GENIE_FORMS
            .iter()
            .filter(|&&(form, _)| room.forms_owned[form as usize])
            .map(|&(_, command)| (command, self.with_mask(room, command, 0)))
            .collect()
    }

    /// FUN_1403b0f20's submenu rule on a row's colour.
    fn list_rule(colour: usize, list: &[(u16, usize)]) -> usize {
        if list.is_empty() {
            5
        } else if list.iter().all(|e| e.1 >= 4) {
            1
        } else {
            colour
        }
    }

    /// Menu 6 (FUN_1403f3860): Attack as on the top deck; Dismiss while a
    /// summon is out, else Summon when the list has an entry (else the
    /// empty row); Genie's forms (0x25d) while Genie is out (state 2), else
    /// Party; Limit.
    pub fn deck(&self, room: &Room, attack: &Item) -> (Vec<Item>, Vec<Option<usize>>) {
        let summons = self.summon_list(room);
        let party = self.party_list(room);
        let limits = self.limit_list(room);
        let mut items = vec![attack.clone()];
        let mut opens = vec![None];
        if room.summon_state != 0 {
            items.push(self.item(DISMISS, self.with_mask(room, DISMISS, 0)));
            opens.push(None);
        } else if summons.is_empty() {
            items.push(self.item(BLANK, 5));
            opens.push(None);
        } else {
            // FUN_1403b6d50: a command with a submenu skips Drive's test.
            let colour = Self::list_rule(self.with_mask(room, SUMMON, 0), &summons);
            items.push(self.item(SUMMON, colour));
            opens.push(Some(SUMMON_LIST));
        }
        if room.summon_state == super::summon::state::OUT && room.genie {
            let forms = self.genie_list(room);
            let colour = Self::list_rule(self.with_mask(room, GENIE, 0), &forms);
            items.push(self.item(GENIE, colour));
            opens.push(Some(GENIE_LIST));
        } else if let Some(d) = room.mod_deck.as_ref() {
            // [rewrite design] A code mod's own command, with Party's icon.
            items.push(Item {
                label: mod_text(&d.label),
                icon: self.commands.get(&PARTY).map_or(0, |c| c.icon),
                colour: if d.rows.is_empty() { 5 } else { 0 },
            });
            opens.push(Some(MOD_LIST));
        } else {
            let colour = Self::list_rule(self.with_mask(room, PARTY, 0), &party);
            items.push(self.item(PARTY, colour));
            opens.push(Some(PARTY_LIST));
        }
        // FUN_1403d88e0: no limit row has command 0x51, so it starts at 0.
        let colour = Self::list_rule(self.with_mask(room, LIMIT, 0), &limits);
        items.push(self.item(LIMIT, colour));
        opens.push(Some(LIMIT_LIST));
        (items, opens)
    }

    /// The list a row opens, as menu items.
    pub fn list(&self, room: &Room, kind: usize) -> Vec<(u16, usize)> {
        match kind {
            SUMMON_LIST => self.summon_list(room),
            PARTY_LIST => self.party_list(room),
            LIMIT_LIST => self.limit_list(room),
            GENIE_LIST => self.genie_list(room),
            _ => Vec::new(),
        }
    }

    pub fn items(&self, list: &[(u16, usize)]) -> Vec<Item> {
        list.iter()
            .map(|&(c, colour)| self.item(c, colour))
            .collect()
    }
}

/// The room's state for the rules.
pub fn room(game: &Game, world: Option<u8>) -> Room {
    let Some(sd) = game.limits.second_deck.as_ref() else {
        return Room::default();
    };
    // Menu 8 reads the row, so a swap shows here at once (FUN_1403f29e0).
    let row = game_save::world_party(&game.save.party_table, world.unwrap_or(0));
    let characters: Vec<u8> = game.party.iter().map(|m| m.kind.character).collect();
    // With a code mod managing the party every member is listed in party
    // order, one out of the field too (it can be called back, even down).
    let managed = crate::mods::code::party_managed();
    let members = if managed {
        game.party
            .iter()
            .map(|m| (m.kind.character, m.hp > 0 || m.away))
            .collect()
    } else {
        game_save::party_order(&row, &characters)
            .into_iter()
            .map(|i| &game.party[i])
            .filter(|m| !m.stored)
            .map(|m| (m.kind.character, m.hp > 0))
            .collect()
    };
    let charms = sd
        .summons
        .iter()
        .map(|s| s.charm)
        .filter(|c| {
            game.items
                .as_ref()
                .is_some_and(|it| it.stock.get(c).is_some_and(|&n| n > 0))
        })
        .collect();
    let held_bits = sd
        .limit_bits()
        .into_iter()
        .filter(|&(character, bit)| {
            if character == 1 {
                return game.sora.player.abilities.has(bit);
            }
            game.party
                .iter()
                .any(|m| m.kind.character == character && m.abilities.has(bit))
        })
        .collect();
    let w = world.unwrap_or(0);
    let can = if managed {
        !super::party_change::limit_running(game)
            && game.party_state.change_in.is_none()
            && game.summon.is_none()
    } else {
        super::party_change::can_start(game, w)
    };
    let change_blocked = !can && !super::party_change::limit_running(game);
    let change_locked = (0..game.party.len())
        .filter(|&i| {
            let m = &game.party[i];
            if managed && m.away {
                m.reload.is_some() || m.replacing.is_some()
            } else {
                !super::party_change::member_free(game, i, w)
            }
        })
        .map(|i| game.party[i].kind.character)
        .collect();
    let mut commands = vec![SUMMON, PARTY, LIMIT, DISMISS];
    commands.extend(sd.summons.iter().map(|s| s.command));
    commands.extend(sd.limits.iter().map(|l| l.command));
    commands.extend(MEMBER_COMMANDS.iter().filter(|&&c| c != 0));
    let masked = commands
        .into_iter()
        .filter(|&c| game.drive.as_ref().is_some_and(|d| d.masked(c)))
        .collect();
    Room {
        members,
        airborne: game.sora.player.in_air(),
        battle: battle(game),
        mp: game.sora.player.mp.cur,
        charging: game.sora.player.mp_charging,
        limit_running: game.drive.as_ref().is_some_and(|d| d.limit_running),
        limit_cost: game.mission.as_ref().and_then(|m| m.limit_cost),
        drive_level: game.sora.player.drive.level,
        in_form: game.drive.as_ref().is_some_and(|d| d.active),
        world,
        charms,
        held_bits,
        change_blocked,
        change_locked,
        managed,
        masked,
        summon_state: super::summon::state_of(game),
        genie: game
            .summon
            .as_ref()
            .is_some_and(|s| s.command == super::summon::GENIE),
        forms_owned: game.drive.as_ref().map_or([false; 7], |d| d.forms.owned),
        lion: sora_is_lion(game),
        mod_deck: crate::mods::code::deck_party(),
    }
}

/// Sora's body on screen is the lion (class kind 7).
pub fn sora_is_lion(game: &Game) -> bool {
    game.drive
        .as_ref()
        .is_some_and(|d| d.player_class().1 == player::lion::KIND)
}

/// The battle flag as the room keeps it (party room or Drive state).
pub fn battle(game: &Game) -> bool {
    game.party_state.party_battle.on || game.drive.as_ref().is_some_and(|d| d.battle.on)
}

/// This frame's second-deck rows, and the open list's colours.
pub fn refresh(game: &Game, menu: &mut visual::field_command_menu::CommandMenu, room: &Room) {
    let Some(sd) = game.limits.second_deck.as_ref() else {
        return;
    };
    let attack = menu.items.first().cloned().unwrap_or(Item {
        label: Vec::new(),
        icon: 1,
        colour: 0,
    });
    let (items, opens) = sd.deck(room, &attack);
    menu.second = items;
    menu.second_opens = opens;
    if menu.kind == SECOND_DECK
        && let Some(sub) = menu.sub.as_mut()
        && matches!(sub.kind, SUMMON_LIST | PARTY_LIST | LIMIT_LIST | GENIE_LIST)
    {
        let list = sd.list(room, sub.kind);
        if list.len() == sub.items.len() {
            for (item, (_, c)) in sub.items.iter_mut().zip(&list) {
                item.colour = *c;
            }
        }
    }
}

/// The second deck's part of a decision: its rows open their lists, and
/// an executed entry is logged. Returns what is left for the top deck's
/// handling (Attack, an unusable row).
pub fn decide(
    game: &mut Game,
    menu: &mut visual::field_command_menu::CommandMenu,
    decision: Decision,
    room: &Room,
) -> Decision {
    let tick = game.tick;
    let Some(sd) = game.limits.second_deck.as_mut() else {
        return decision;
    };
    match decision {
        Decision::Open(row) if menu.opens_of(row) == Some(MOD_LIST) => {
            // [rewrite design] The mod's rows; the one chosen goes to it.
            let rows = room.mod_deck.as_ref().map_or(&[][..], |d| &d.rows[..]);
            sd.list = (0..rows.len() as u16).collect();
            sd.list_kind = MOD_LIST;
            let items = rows
                .iter()
                .map(|r| Item {
                    label: mod_text(r),
                    icon: 0,
                    colour: 0,
                })
                .collect();
            menu.open_sub(MOD_LIST, items);
            // Its title is the mod's label, in capitals as the game's are.
            if let (Some(sub), Some(d)) = (menu.sub.as_mut(), room.mod_deck.as_ref()) {
                sub.title = Some(mod_text(&d.label.to_uppercase()));
            }
            game.event(serde_json::json!({"event":"second_deck_list","tick":tick,
                "kind":MOD_LIST,"rows":rows.len()}));
            Decision::None
        }
        Decision::ExecuteSub { row, index } if sd.list_kind == MOD_LIST => {
            let rows = sd.list.len() as i32;
            game.party_state.mod_events.push((
                code_mods::frame::event::DECK_ROW,
                index as i32,
                rows,
            ));
            game.event(
                serde_json::json!({"event":"second_deck_command","tick":tick,
                "row":row,"mod_row":index,"built":true}),
            );
            Decision::None
        }
        Decision::Open(row) => {
            if let Some(kind) = menu.opens_of(row) {
                let list = sd.list(room, kind);
                sd.list = list.iter().map(|e| e.0).collect();
                sd.list_kind = kind;
                let items = sd.items(&list);
                menu.open_sub(kind, items);
                game.event(serde_json::json!({"event":"second_deck_list","tick":tick,
                    "kind":kind,"commands":list.iter().map(|e| e.0).collect::<Vec<_>>(),
                    "colours":list.iter().map(|e| e.1).collect::<Vec<_>>()}));
            }
            Decision::None
        }
        Decision::ExecuteSub { row, index } => {
            let command = sd.list.get(index).copied();
            let limit = sd.list_kind == LIMIT_LIST;
            let summon = sd.list_kind == SUMMON_LIST;
            let genie = sd.list_kind == GENIE_LIST;
            // A Party entry (execute 73) changes its member for the reserve.
            let member = (sd.list_kind == PARTY_LIST)
                .then(|| command.and_then(|c| MEMBER_COMMANDS.iter().position(|&m| m == c)))
                .flatten()
                .map(|character| character as u8);
            game.event(
                serde_json::json!({"event":"second_deck_command","tick":tick,
                "row":row,"command":command,
                "built":limit || summon || genie || member.is_some()}),
            );
            if member.is_some() {
                game.party_state.party_change_request = member;
            }
            // A party limit starts with the tick's Sora update (party_limit);
            // a summon with the summon tick (summon.rs).
            if limit {
                game.limits.limit_request = command;
            } else if summon {
                game.summon_asks.summon_request = command;
            } else if genie {
                // FUN_1403a8b10: the command goes to its target, Genie.
                game.summon_asks.genie_command = command;
            }
            Decision::None
        }
        // Row 1 is Dismiss while a summon is out (execute 316).
        Decision::Execute(1) if super::summon::state_of(game) != 0 => {
            game.event(
                serde_json::json!({"event":"second_deck_command","tick":tick,
                "row":1,"command":DISMISS,"built":true}),
            );
            game.summon_asks.summon_dismiss = true;
            Decision::None
        }
        Decision::Execute(row) if row > 0 => {
            game.event(
                serde_json::json!({"event":"second_deck_command","tick":tick,
                "row":row,"built":false}),
            );
            Decision::None
        }
        other => other,
    }
}
