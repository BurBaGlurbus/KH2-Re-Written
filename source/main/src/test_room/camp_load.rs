//! Reading the camp menu's sources: journal pages and pictures, item,
//! equipment, ability and customize data, Sora's camp numbers and the
//! room's starting stock.

use super::camp_menu::CampRes;
use super::room_config::{JournalConfig, Locator};
use super::room_input::PICTURE_INDEX;
use super::room_load::{bar_entry, read_archive, read_named};
use super::{shop_room, status_forms};
use bevy::prelude::*;
use data::objentry;
use data::probe_source::ProbeSource;
use serde::Deserialize;
use std::collections::HashMap;
use visual::hud::{Sheet, SystemFont};
use visual::menu_screen::Menu2ld;
use visual::overlay::Ui2dFrame;
use visual::pause_menu::journal;
use visual::{hud, menu_screen, pause_menu};

#[derive(Clone, Deserialize)]
pub struct MenuSources {
    /// field2d/<lang>/<world><n>command.2dd ('comw' sequence).
    pub command: Locator,
    /// msg/<lang>/fontimage.bar and msg/<lang>/fontinfo.bar.
    pub font_image: Locator,
    pub font_info: Locator,
    /// msg/<lang>/sys.bar (command labels).
    pub messages: Locator,
}

/// HUD sources loaded with the session.
pub struct HudSource {
    pub sheets: Vec<Sheet>,
    /// The sheet index of Donald's and Goofy's own face sequences.
    pub friend_faces: [Option<usize>; 2],
    /// The field 2D archive's 'fiel' sheet: the lock-on reticle.
    pub field: Sheet,
    /// The field 2D archive's 'mapj' area-change iris (areas only).
    pub iris: Option<Sheet>,
    pub stats: (i32, i32),
    pub menu: Option<(Sheet, SystemFont, SystemFont, Vec<Vec<u8>>)>,
}

/// Top-menu labels: Attack, Magic, Items, Drive (03system 'cmd' message ids).
pub const MENU_MESSAGES: [u32; 4] = [0x81e0, 0x81e1, 0x81e2, 0x81e3];

/// Sora's item slots in a fresh room [test-room values]: a Potion and an
/// Ether, taken out of the stock.
pub const ROOM_ITEM_SLOTS: [u16; 2] = [1, 3];

pub fn room_stock() -> std::collections::BTreeMap<u16, u8> {
    let mut s: std::collections::BTreeMap<u16, u8> = ROOM_STOCK.into_iter().collect();
    for id in ROOM_ITEM_SLOTS {
        if let Some(n) = s.get_mut(&id) {
            *n = n.saturating_sub(1);
        }
    }
    // A test of a mod's creations (`kh2create preview`, Mythril Studio's
    // Play) starts with a few of each new item it makes.
    // [rewrite design for testing]
    if std::env::var_os("KH2RW_EQUIP_CREATED").is_some() {
        for id in crate::mods::created_items() {
            s.entry(id).or_insert(9);
        }
    }
    s
}

/// The journal's art, tables and messages.
pub struct JournalSource {
    pub book: Menu2ld,
    pub curtain: Menu2ld,
    pub world_icons: Vec<menu_screen::Texture>,
    pub tops: Vec<(String, Vec<menu_screen::Texture>)>,
    pub worlds: Vec<data::journal_table::World>,
    pub stories: Vec<data::journal_table::Story>,
    pub texts: HashMap<u16, Vec<u8>>,
    pub flags: Vec<u16>,
    pub reports: Vec<data::journal_table::Report>,
    pub limits: Vec<data::journal_table::Limit>,
    pub quests: Vec<data::journal_table::Quest>,
    pub minigames: Vec<data::journal_table::Minigame>,
    pub moogle_names: Vec<Vec<u8>>,
    pub puzzles: Vec<data::journal_table::Puzzle>,
    pub pieces: Vec<data::journal_table::Piece>,
    pub ipic: Option<data::sprite_sequence::Sequence>,
    pub treasures: Vec<data::journal_table::Treasure>,
    pub item_names: HashMap<u16, journal::TreasureItem>,
    pub opened_bits: Vec<u16>,
    pub owned_items: Vec<u16>,
    pub chars: Vec<data::journal_table::Char>,
    /// Each `char` row's object key (objentry +0x4c), and each key's reaction
    /// commands (`rcct`): name and use counter.
    pub char_keys: Vec<u16>,
    pub key_commands: HashMap<u16, Vec<(Vec<u8>, u16)>>,
    /// objentry, for the model pages' objects.
    pub objects: std::sync::Arc<Vec<objentry::ObjectEntry>>,
    pub diag: Vec<data::journal_table::Diag>,
    pub albums: Vec<data::journal_table::Album>,
}

pub fn load_journal(
    source: &ProbeSource,
    j: &JournalConfig,
    sys: &Locator,
    system: &[u8],
) -> Result<JournalSource, Box<dyn std::error::Error>> {
    use data::journal_table;
    use visual::pause_menu::journal;
    let two_ld = |l: &Locator| menu_screen::load(source, &l.index, l.ordinal, l.name_hash);
    let images = |l: &Locator| menu_screen::load_images(source, &l.index, l.ordinal, l.name_hash);
    let book = two_ld(&j.book)?;
    let curtain = two_ld(&j.curtain)?;
    let world_icons = images(&j.worlds)?;
    let mut tops = Vec::new();
    for (code, l) in &j.tops {
        tops.push((code.clone(), images(l)?));
    }
    let tables = read_archive(source, &j.tables)?;
    let worlds = journal_table::read_worlds(bar_entry(&tables, b"worl")?)?;
    let stories = journal_table::read_stories(bar_entry(&tables, b"stor")?)?;
    let chars = journal_table::read_chars(bar_entry(&tables, b"char")?)?;
    let diag = journal_table::read_diag(bar_entry(&tables, b"diag")?)?;
    let albums = journal_table::read_albums(bar_entry(&tables, b"albu")?)?;
    let reports = journal_table::read_reports(bar_entry(&tables, b"anse")?)?;
    let limits = journal_table::read_limits(bar_entry(&tables, b"limi")?)?;
    let quests = journal_table::read_quests(bar_entry(&tables, b"ques")?)?;
    let minigames = journal_table::read_minigames(bar_entry(&tables, b"mini")?)?;
    let puzzles = journal_table::read_puzzles(bar_entry(&tables, b"puzz")?)?;
    // The piece table lies by name in the first archive (FUN_1403e7310).
    let pieces = journal_table::read_pieces(&menu_screen::load_file(
        source,
        "Image/dt/kh2_first.hed",
        "15jigsaw.bin",
    )?)?;
    let mut ids: Vec<u32> = journal::MESSAGES.iter().map(|&i| i as u32).collect();
    ids.extend(journal::PAGE_MESSAGES.map(u32::from));
    ids.extend(journal::PUZZLE_MESSAGES.map(u32::from));
    ids.extend(puzzles.iter().map(|p| p.name as u32));
    for c in &chars {
        ids.extend([c.name, c.description, c.origin].map(u32::from));
    }
    for a in &albums {
        ids.extend([a.title, a.caption].map(u32::from));
    }
    for r in &reports {
        ids.extend([r.title, r.text].map(u32::from));
    }
    for l in &limits {
        ids.extend([l.name, l.description].map(u32::from));
    }
    for q in &quests {
        ids.extend([q.heading, q.text].map(u32::from));
    }
    for m in &minigames {
        ids.extend([m.name, m.label].map(u32::from));
    }
    for w in &worlds {
        ids.extend([w.names[0], w.alt_names[0], w.names[1], w.alt_names[1]].map(u32::from));
    }
    for s in &stories {
        ids.extend([s.summary, s.objective, s.entry].map(u32::from));
    }
    ids.retain(|&i| i != 0);
    ids.sort_unstable();
    ids.dedup();
    let found = hud::load_messages_optional(
        source,
        &j.messages.index,
        j.messages.ordinal,
        j.messages.name_hash,
        &ids,
    )?;
    // The chests' items: names from the system table.
    let treasures = journal_table::read_treasures(bar_entry(system, b"trsr")?)?;
    let items = data::item_table::read(bar_entry(system, b"item")?)?;
    let wanted: Vec<u16> = {
        let mut v: Vec<u16> = treasures.iter().map(|t| t.item).collect();
        v.extend(puzzles.iter().map(|p| p.reward));
        v.sort_unstable();
        v.dedup();
        v
    };
    let rows: Vec<&data::item_table::Item> = wanted
        .iter()
        .filter_map(|id| items.iter().find(|r| r.id == *id))
        .collect();
    let name_ids: Vec<u32> = rows.iter().map(|r| r.name as u32).collect();
    let names =
        hud::load_messages_optional(source, &sys.index, sys.ordinal, sys.name_hash, &name_ids)?;
    let description_ids: Vec<u32> = rows.iter().map(|r| r.description as u32).collect();
    let descriptions = hud::load_messages_optional(
        source,
        &sys.index,
        sys.ordinal,
        sys.name_hash,
        &description_ids,
    )?;
    let item_names: HashMap<u16, journal::TreasureItem> = rows
        .iter()
        .zip(names.into_iter().zip(descriptions))
        .map(|(r, (n, d))| {
            (
                r.id,
                journal::TreasureItem {
                    name: n.unwrap_or_default(),
                    icon: r.icon,
                    map: r.kind == 22,
                    description: d.unwrap_or_default(),
                    picture: r.picture,
                },
            )
        })
        .collect();
    // The Character Files' counters: each row's object key, each key's
    // reaction commands (FUN_1403dfeb0, FUN_1403e6ff0, FUN_1403b68b0).
    let objects = data::path_lookup::Library::open(source)
        .ok()
        .and_then(|mut l| l.read("00objentry.bin").ok())
        .and_then(|b| objentry::read(&b).ok())
        .unwrap_or_default();
    let char_keys: Vec<u16> = chars
        .iter()
        .map(|c| {
            objects
                .iter()
                .find(|o| o.object_id == u32::from(c.object))
                .map_or(0, |o| o.character)
        })
        .collect();
    let commands = data::command_table::read(bar_entry(system, b"cmd\0")?)?;
    let mut key_commands: HashMap<u16, Vec<(Vec<u8>, u16)>> = HashMap::new();
    for (key, slots) in journal_table::read_rcct(bar_entry(system, b"rcct")?)? {
        let rows: Vec<&data::command_table::Command> = slots
            .iter()
            .filter(|&&id| id != 0)
            .filter_map(|&id| commands.iter().find(|c| c.id == id))
            .collect();
        let name_ids: Vec<u32> = rows.iter().map(|r| r.name & 0x7fff).collect();
        let names =
            hud::load_messages_optional(source, &sys.index, sys.ordinal, sys.name_hash, &name_ids)?;
        key_commands.insert(
            key,
            rows.iter()
                .zip(names)
                .map(|(r, n)| (n.unwrap_or_default(), r.reaction.counter))
                .collect(),
        );
    }
    let mut texts: HashMap<u16, Vec<u8>> = ids
        .iter()
        .zip(found)
        .filter_map(|(&id, m)| m.map(|m| (id as u16, m)))
        .collect();
    // The pieces' names are system messages under their biased ids.
    let piece_names: Vec<u32> = pieces.iter().map(|p| p.name as u32).collect();
    for (p, m) in pieces.iter().zip(hud::load_messages_optional(
        source,
        &sys.index,
        sys.ordinal,
        sys.name_hash,
        &piece_names,
    )?) {
        if let Some(m) = m {
            texts.insert(p.name, m);
        }
    }
    // 0x8adc is the system message 0xadc.
    let fake = hud::load_messages(
        source,
        &sys.index,
        sys.ordinal,
        sys.name_hash,
        &[journal::NO_STORY as u32],
    )?;
    texts.insert(
        journal::NO_STORY,
        fake.into_iter().next().unwrap_or_default(),
    );
    let moogle_names = hud::load_messages_optional(
        source,
        &sys.index,
        sys.ordinal,
        sys.name_hash,
        &journal::MOOGLE_NAMES,
    )?
    .into_iter()
    .map(Option::unwrap_or_default)
    .collect();
    Ok(JournalSource {
        book,
        curtain,
        world_icons,
        tops,
        worlds,
        stories,
        texts,
        flags: j.flags.clone(),
        reports,
        limits,
        quests,
        minigames,
        moogle_names,
        puzzles,
        pieces,
        ipic: bar_entry(system, b"ipic")
            .ok()
            .and_then(|b| data::sprite_sequence::read(b).ok()),
        treasures,
        char_keys,
        key_commands,
        objects: std::sync::Arc::new(objects),
        item_names,
        opened_bits: j.opened_bits.clone(),
        owned_items: j.owned_items.clone(),
        chars,
        diag,
        albums,
    })
}

/// Camp (pause) menu sources: camp.2ld, the entries' labels and help
/// lines (sys.bar), and the system font.
pub struct CampSource {
    pub menu: Menu2ld,
    /// msg/<lang>/sys.bar (the file menu's texts).
    pub sys: Locator,
    pub entries: Vec<pause_menu::Entry>,
    pub font: SystemFont,
    /// "LV", "HP", "MP" and Sora's name (0xb9fc..0xb9fe, 0x851f).
    pub labels: [Vec<u8>; 3],
    pub name: Vec<u8>,
    /// Sora's Status help line and the 0x18 banner.
    pub help: Vec<u8>,
    pub banner: Vec<u8>,
    /// Status stats: bit, label, help, style.
    pub stats: Vec<(usize, Vec<u8>, Vec<u8>, usize)>,
    pub config: Vec<pause_menu::ConfigRow>,
    pub numbers: SoraNumbers,
    /// The item table with its texts and the Items screens' messages.
    pub items: pause_menu::items::ItemsData,
    /// The Abilities screens' messages and the Kingdom Key's ability.
    pub abilities: pause_menu::abilities::AbilityTexts,
    pub weapon_ability: u16,
    pub party_help: [Vec<u8>; 3],
    /// 0x846d, 0x846e, 0x846f; 0xcc69; the lock messages by character.
    pub party_notice: [Vec<u8>; 3],
    pub party_notice_note: Vec<u8>,
    pub party_lock_notes: Vec<(u8, Vec<u8>)>,
    /// The Status rows of the forms and Summons.
    pub status_texts: status_forms::Texts,
    pub customize: pause_menu::customize::CustomizeTexts,
    pub equip_texts: pause_menu::equip::EquipTexts,
    pub equip_stats: Vec<pause_menu::equip::ItemStats>,
    pub shop: Option<shop_room::ShopSource>,
    /// Donald and Goofy: names, Status help and level-1 rows.
    pub party: Vec<PartyCampSource>,
    /// The font image's icon plane (0x09 icons).
    pub icons: SystemFont,
    /// 03system.bin `ipic`: the item pictures' sequence.
    pub picture_sequence: Option<data::sprite_sequence::Sequence>,
    /// The tutorial notices' headings, "PAGE " and callouts.
    pub notice_headings: [Vec<u8>; 4],
    pub notice_page: Vec<u8>,
    pub notice_callouts: Vec<(String, Vec<pause_menu::notice::Callout>)>,
}

/// A party member's camp texts and level row: character id, name (table
/// 0x1405c8f60: 0x8520 Donald, 0x8521 Goofy), the Status help 0xc5ae with
/// the name, and the level-1 `lvup` row (party-camp spec §2.4).
pub struct PartyCampSource {
    pub character: u8,
    pub name: Vec<u8>,
    pub help: Vec<u8>,
    pub level: data::battle_tables::PlayerLevel,
}

/// A party member as the camp opens: character id, HP, MP and its
/// character record.
#[derive(Clone)]
pub struct CampMember {
    pub character: u8,
    pub hp: i32,
    pub max_hp: i32,
    pub mp: i32,
    pub max_mp: i32,
    pub save: player::party_members::Save,
}

/// The Status rows a party member shows (FUN_140352350 for bits 7..9:
/// mask 0x1fc3f).
pub const PARTY_STATS: u32 = 0x1fc3f;

/// Items screen messages (camp-05 §9).
pub const ITEM_MESSAGES: [u32; 19] = [
    0x8455, 0x845a, 0x8456, 0x8457, 0x8448, 0xb943, 0xb944, 0xbb86, 0xbb87, 0xb90c, 0xb90f, 0xb90d,
    0xb90e, 0xb910, 0xb94f, 0xbb90, 0x9fcf, 0x9fd0, 0x9fd1,
];

/// The room's stock and Sora's equipment [test-room values: a new save's
/// inventory is not decoded]: 3 Potions, a Hi-Potion, 2 Ethers; the
/// Kingdom Key with one empty armor, accessory and two item slots.
pub const ROOM_STOCK: [(u16, u8); 9] = [
    (1, 3),
    (2, 1),
    (3, 2),
    // The element items (type 0x12): Fire, Blizzard, Thunder, Cure, Magnet
    // and Reflect at their top level [test-room values: a new save has
    // none].
    (0x15, 3),
    (0x16, 3),
    (0x17, 3),
    (0x18, 3),
    (0x57, 3),
    (0x58, 3),
];

/// Armor and accessory slots of the development room [test-room values: the
/// slots a new save gains are not decoded; four of each lets armor and
/// accessories stack].
pub const ROOM_GEAR_SLOTS: usize = 4;

pub fn room_equipment() -> pause_menu::items::Equipment {
    pause_menu::items::Equipment {
        weapon: KINGDOM_KEY,
        armor: vec![0; ROOM_GEAR_SLOTS],
        accessories: vec![0; ROOM_GEAR_SLOTS],
        items: ROOM_ITEM_SLOTS.to_vec(),
        originals: ROOM_ITEM_SLOTS.to_vec(),
        ..Default::default()
    }
}

/// The element items by magic type (Fire, Blizzard, Thunder, Cure,
/// Magnet, Reflect).
pub const ELEMENT_ITEMS: [u16; 6] = [0x15, 0x16, 0x17, 0x18, 0x57, 0x58];

/// Shortcut slots of a fresh room [test-room values]: Fire, Blizzard,
/// Thunder and Cure by their level-1 command ids; Customize changes them.
pub const ROOM_SHORTCUTS: [u16; 4] = [0x31, 0x33, 0x32, 0x34];

/// Equip messages (camp-09 §10): sections, None, no items, unequip help,
/// the two boxes, the info labels.
pub const EQUIP_MESSAGES: [u32; 22] = [
    0x845b, 0x845d, 0x8463, 0x8465, 0x8467, 0x8449, 0x844a, 0xcb8d, 0xcb8e, 0x8469, 0x846a, 0xc22e,
    0xc648, 0xc649, 0xc64a, 0xc64b, 0xc651, 0xc652, 0xc653, 0xc654, 0xc64c, 0,
];

/// Customize messages (camp-07 §1.3 / §7): help, category labels,
/// shortcut headings, remove help, MP Charge and Auto-Reload choices and
/// help, the Auto-Reload warning, the battle styles and their help, the
/// ability and item frequencies and their help.
pub const CUSTOMIZE_MESSAGES: [u32; 43] = [
    0xbb89, 0xbb8a, 0x847d, 0x8481, 0x8482, 0x8483, 0x8484, 0x847d, 0x847e, 0x847f, 0x8480, 0x9df7,
    0x9df9, 0x9df8, 0x9dfb, 0x9dfa, 0x9dfd, 0x9dfc, 0x9dff, 0x9dfe, 0x846a, 0x8486, 0x8487, 0x8488,
    0x8489, 0x848a, 0x848b, 0x9e55, 0x9e56, 0x9e57, 0x9e58, 0x9e59, 0x9e5a, 0x9e4e, 0x9e4f, 0x9e50,
    0x9e5b, 0x9e5c, 0x9e5d, 0x9e51, 0x9e52, 0x9e5e, 0x9e5f,
];

/// Abilities screen messages (camp-06 §7).
pub const ABILITY_MESSAGES: [u32; 15] = [
    0xbb8b, 0xbb8c, 0xb2ee, 0xb2ef, 0xb2f0, 0xb2ed, 0xb372, 0xb629, 0xb627, 0xb62a, 0xb628, 0xb373,
    0xb619, 0xb61a, 0x8454,
];

/// [test-room value] AP added to Sora's level-1 AP so the room's abilities
/// fit (the Critical start record's 50 plus Aerial Recovery's 2).
pub const ROOM_EXTRA_AP: i32 = 50;

/// The Kingdom Key (its stat record gives the weapon ability).
pub const KINGDOM_KEY: u16 = 0x29;

pub fn load_camp_abilities(
    system: &[u8],
    msg: impl Fn(&[u32]) -> Result<Vec<Option<Vec<u8>>>, Box<dyn std::error::Error>>,
) -> Result<(pause_menu::abilities::AbilityTexts, u16), Box<dyn std::error::Error>> {
    let item = bar_entry(system, b"item")?;
    let table = data::item_table::read(item)?;
    let stats = data::item_table::read_stats(item)?;
    // FUN_1403e3ef0: weapons (types 2..13) use the stat entry at +6.
    let weapon_ability = table
        .iter()
        .find(|r| r.id == KINGDOM_KEY)
        .and_then(|r| stats.iter().find(|s| s.id == r.weapon_stats))
        .map_or(0, |s| s.ability);
    let mut t = msg(&ABILITY_MESSAGES)?
        .into_iter()
        .map(Option::unwrap_or_default)
        .collect::<Vec<_>>()
        .into_iter();
    let mut take = || t.next().unwrap_or_default();
    let texts = pause_menu::abilities::AbilityTexts {
        help: [take(), take()],
        categories: [take(), take(), take(), take()],
        empty: take(),
        choices: [take(), take()],
        choice_help: [take(), take()],
        items_banner: take(),
        abilities_banner: take(),
        switch: take(),
        triangle: take(),
    };
    Ok((texts, weapon_ability))
}

/// 03system `item` with names and descriptions, and the screens' texts.
pub fn load_camp_items(
    system: &[u8],
    msg: impl Fn(&[u32]) -> Result<Vec<Option<Vec<u8>>>, Box<dyn std::error::Error>>,
) -> Result<pause_menu::items::ItemsData, Box<dyn std::error::Error>> {
    use pause_menu::items::{ItemInfo, ItemTexts, ItemsData};
    let table = data::item_table::read(bar_entry(system, b"item")?)?;
    // Consumables' commands (FUN_1403c41c0: type 0 → record +0x10) and the
    // commands' names (03system `cmd` +8).
    let commands = data::command_table::read(bar_entry(system, b"cmd\0")?)?;
    let command_name = |r: &data::item_table::Item| -> u32 {
        if r.kind != 0 {
            return 0;
        }
        commands
            .iter()
            .find(|c| c.id == r.command)
            .map_or(0, |c| c.name)
    };
    let ids: Vec<u32> = table
        .iter()
        .flat_map(|r| [r.name as u32, r.description as u32, command_name(r)])
        .collect();
    let texts = msg(&ids)?;
    let table = table
        .iter()
        .zip(texts.chunks(3))
        .map(|(r, t)| ItemInfo {
            command: if r.kind == 0 { r.command } else { 0 },
            command_name: t[2].clone().unwrap_or_default(),
            id: r.id,
            kind: r.kind,
            amount: r.amount,
            sell: r.sell,
            icon: r.icon,
            param: r.weapon_stats,
            picture: r.picture,
            name: t[0].clone().unwrap_or_default(),
            description: t[1].clone().unwrap_or_default(),
        })
        .collect();
    let fixed: Vec<u32> = ITEM_MESSAGES.to_vec();
    let mut f = msg(&fixed)?
        .into_iter()
        .map(Option::unwrap_or_default)
        .collect::<Vec<_>>()
        .into_iter();
    let mut take = || f.next().unwrap_or_default();
    // Category glyph messages (0x1405ba790): 0xb9c7 + t for t ≤ 0x11,
    // 0xbe2b for type 0x14.
    let category_ids: Vec<u32> = (0..=0x14u32)
        .map(|t| match t {
            0..=0x11 => 0xb9c7 + t,
            0x14 => 0xbe2b,
            _ => 0,
        })
        .collect();
    let categories = msg(&category_ids)?
        .into_iter()
        .map(Option::unwrap_or_default)
        .collect();
    let texts = ItemTexts {
        stock: take(),
        empty: take(),
        use_: take(),
        throw: take(),
        blank: take(),
        use_on: take(),
        all: take(),
        help: [take(), take()],
        tabs: [take(), take(), take(), take(), take()],
        throw_query: take(),
        no_effect: take(),
        ok: take(),
        yes: take(),
        no: take(),
        categories,
    };
    Ok(ItemsData {
        table,
        texts,
        ..ItemsData::default()
    })
}

/// Sora's Status numbers the room does not track elsewhere.
#[derive(Clone, Copy)]
pub struct SoraNumbers {
    pub level: u8,
    pub next_exp: u32,
    pub ap: i32,
    pub strength: i32,
    pub magic: i32,
    pub defense: i32,
}

/// Status stats Sora shows with nothing obtained (camp-04 §2.4): bit,
/// label id, help id, style.
pub const CAMP_STATS: [(usize, u32, u32, usize); 14] = [
    (0, 0xc559, 0xc56e, 0),
    (1, 0xc55a, 0xc56f, 0),
    (2, 0xc55b, 0xc570, 0),
    (3, 0xc55c, 0xc571, 1),
    (4, 0xc55d, 0xc572, 1),
    (5, 0xc55e, 0xc573, 1),
    (7, 0xc567, 0xc57c, 4),
    (10, 0xc560, 0xc575, 2),
    (11, 0xc561, 0xc576, 2),
    (12, 0xc562, 0xc577, 2),
    (13, 0xc563, 0xc578, 3),
    (14, 0xc564, 0xc579, 3),
    (15, 0xc565, 0xc57a, 3),
    (16, 0xc566, 0xc57b, 3),
];

/// Config rows (table 0x1405bc340): label, choice labels, help per choice.
pub const CAMP_CONFIG: [(u32, &[u32], &[u32]); 8] = [
    (0xb717, &[0xb71e, 0xb71f], &[0xb720, 0xb721]),
    (0xc2f5, &[0xc2f8, 0xc2f9], &[0xc2fa, 0xc2fb]),
    (0xc2f6, &[0xc2fc, 0xc2fd], &[0xc2fe, 0xc2ff]),
    (0xc2f7, &[0xc302, 0xc300, 0xc301], &[0xc305, 0xc303, 0xc304]),
    (0xb719, &[0xb726, 0xb727], &[0xb728, 0xb729]),
    (0xb71a, &[0xb72a, 0xb752], &[0xb72c, 0xb72d]),
    (0xb71c, &[0xb734, 0xb735], &[0xb736, 0xb737]),
    (
        0xb71d,
        &[0xb738, 0xb739, 0xb73a, 0xce30],
        &[0xb73b, 0xb73c, 0xb73d, 0xce31],
    ),
];

/// Camp entries (table 0x1405badb0): id, label and help ids. The test
/// room offers Items, Abilities, Customize, Party, Status, Jiminy's
/// Journal and Config [test-room choice: the menu flags come from a save].
pub const CAMP_ENTRIES: [(u8, u32, u32); 7] = [
    (0, 0x844b, 0xb70d),
    (1, 0x844d, 0xb70f),
    (2, 0x8451, 0xb713),
    (3, 0x844e, 0xb710),
    (4, 0x844f, 0xb711),
    (5, 0x8450, 0xb712),
    (7, 0xb617, 0xb715),
];

/// The camp menu's layout, texts and tables (menu/<lang>/camp.2ld and
/// msg/<lang>/sys.bar with the system font); again on a language change.
pub fn load_camp_source(
    source: &ProbeSource,
    l: &Locator,
    m: &MenuSources,
    battle: &[u8],
    system: &[u8],
) -> Result<CampSource, Box<dyn std::error::Error>> {
    let menu = menu_screen::load(source, &l.index, l.ordinal, l.name_hash)?;
    let ids: Vec<u32> = CAMP_ENTRIES
        .iter()
        .flat_map(|&(_, label, help)| [label, help])
        .collect();
    let texts = hud::load_messages(
        source,
        &m.messages.index,
        m.messages.ordinal,
        m.messages.name_hash,
        &ids,
    )?;
    let mut entries: Vec<_> = CAMP_ENTRIES
        .iter()
        .zip(texts.chunks(2))
        .map(|(&(id, _, _), t)| pause_menu::Entry {
            id,
            label: t[0].clone(),
            help: t[1].clone(),
        })
        .collect();
    // [Rewrite] Settings under Config (burba's request): the rewrite's
    // settings and the Game Settings overlay's on one screen. The text is
    // the rewrite's own, as the settings pages' is.
    entries.push(pause_menu::Entry {
        id: pause_menu::SETTINGS_ENTRY,
        label: pause_menu::encode_text("Settings"),
        help: pause_menu::encode_text("Change graphics, sound and controls."),
    });
    let font = hud::load_system_font(
        source,
        (
            &m.font_image.index,
            m.font_image.ordinal,
            m.font_image.name_hash,
        ),
        (
            &m.font_info.index,
            m.font_info.ordinal,
            m.font_info.name_hash,
        ),
    )?;
    let icons = hud::load_font(
        source,
        (
            &m.font_image.index,
            m.font_image.ordinal,
            m.font_image.name_hash,
        ),
        (
            &m.font_info.index,
            m.font_info.ordinal,
            m.font_info.name_hash,
        ),
        b"icon",
    )?;
    let msg = |ids: &[u32]| {
        hud::load_messages(
            source,
            &m.messages.index,
            m.messages.ordinal,
            m.messages.name_hash,
            ids,
        )
    };
    let mut status = msg(&[0xb9fc, 0xb9fd, 0xb9fe, 0x851f, 0xc5ae, 0xb61a])?;
    let banner = status.pop().unwrap_or_default();
    let status_help = status.pop().unwrap_or_default();
    let name = status.pop().unwrap_or_default();
    let labels = [status[0].clone(), status[1].clone(), status[2].clone()];
    // "<0d>´s Status.": code 0x0d takes the character's name.
    let mut help = Vec::new();
    for &b in &status_help {
        if b == 0x0d {
            help.extend_from_slice(&name);
        } else {
            help.push(b);
        }
    }
    let stat_ids: Vec<u32> = CAMP_STATS
        .iter()
        .flat_map(|&(_, label, help, _)| [label, help])
        .collect();
    let stat_texts = msg(&stat_ids)?;
    let stats = CAMP_STATS
        .iter()
        .zip(stat_texts.chunks(2))
        .map(|(&(bit, _, _, style), t)| (bit, t[0].clone(), t[1].clone(), style))
        .collect();
    let status_ids = status_forms::Texts::ids();
    let status_texts = status_forms::Texts::new(&status_ids, msg(&status_ids)?);
    let config_ids: Vec<u32> = CAMP_CONFIG
        .iter()
        .flat_map(|(label, choices, helps)| {
            std::iter::once(*label)
                .chain(choices.iter().copied())
                .chain(helps.iter().copied())
        })
        .collect();
    let mut config_texts = msg(&config_ids)?.into_iter();
    let config = CAMP_CONFIG
        .iter()
        .map(|(_, choices, helps)| {
            let mut take =
                |n: usize| -> Vec<Vec<u8>> { (0..n).filter_map(|_| config_texts.next()).collect() };
            let label = take(1).pop().unwrap_or_default();
            pause_menu::ConfigRow {
                label,
                choices: take(choices.len()),
                help: take(helps.len()),
            }
        })
        .collect();
    let lvup = bar_entry(battle, b"lvup")?;
    let plrp = bar_entry(battle, b"plrp")?;
    let lv = data::battle_tables::player_level(lvup, 1, 1)?;
    let byte = |at: usize| plrp.get(8 + at).copied().unwrap_or(0) as i32;
    // Sora at level 1 (LVUP row + PLRP id 0) [test-room values]; the
    // equipment's share is added from `Game::gear`.
    let numbers = SoraNumbers {
        level: 1,
        next_exp: lv.exp,
        ap: lv.ap as i32 + byte(5) + ROOM_EXTRA_AP,
        strength: lv.strength as i32 + byte(6),
        magic: lv.magic as i32 + byte(7),
        defense: lv.defense as i32 + byte(8),
    };
    let (abilities, weapon_ability) = load_camp_abilities(system, |ids| {
        hud::load_messages_optional(
            source,
            &m.messages.index,
            m.messages.ordinal,
            m.messages.name_hash,
            ids,
        )
    })?;
    // Customize texts (customize-spec §1.3 / §7).
    let mut cust = msg(&CUSTOMIZE_MESSAGES)?.into_iter();
    let mut take = || cust.next().unwrap_or_default();
    let customize = pause_menu::customize::CustomizeTexts {
        help: [take(), take()],
        labels: [take(), take(), take(), take(), take()],
        shortcut_headings: [take(), take(), take(), take()],
        remove_help: take(),
        mp_choices: [take(), take()],
        mp_help: [take(), take()],
        reload_choices: [take(), take()],
        reload_help: [take(), take()],
        reload_warning: take(),
        styles: std::array::from_fn(|_| take()),
        style_help: std::array::from_fn(|_| take()),
        ability_frequency: std::array::from_fn(|_| take()),
        ability_frequency_help: std::array::from_fn(|_| take()),
        item_frequency: std::array::from_fn(|_| take()),
        item_frequency_help: std::array::from_fn(|_| take()),
    };
    // Donald, Goofy and the guests (the name table at 0x1405c8f60; party-camp
    // spec §1.1, §2.4).
    const PARTY_NAMES: [(u8, u32); 12] = [
        (2, 0x8520),
        (3, 0x8521),
        (5, 0x8523),
        (6, 0x8525),
        (7, 0x8526),
        (8, 0x8527),
        (9, 0x8528),
        (10, 0x8529),
        (11, 0x852a),
        (12, 0x852b),
        (13, 0x852c),
        (15, 0x8524),
    ];
    let names = msg(&PARTY_NAMES.map(|n| n.1))?;
    let party_sources = PARTY_NAMES
        .into_iter()
        .map(|n| n.0)
        .zip(names)
        .map(|(character, name)| {
            let mut help = Vec::new();
            for &b in &status_help {
                if b == 0x0d {
                    help.extend_from_slice(&name);
                } else {
                    help.push(b);
                }
            }
            data::battle_tables::player_level(lvup, usize::from(character), 1).map(|level| {
                PartyCampSource {
                    character,
                    name,
                    help,
                    level,
                }
            })
        })
        .collect::<std::io::Result<Vec<_>>>()?;
    let mut eq = msg(&EQUIP_MESSAGES[..21])?.into_iter();
    let mut take = || eq.next().unwrap_or_default();
    // 0x845f Master and 0x8461 Final label the other two form weapons.
    let mut form_labels = msg(&[0x845f, 0x8461])?.into_iter();
    let equip_texts = pause_menu::equip::EquipTexts {
        sections: [take(), take(), take(), take(), take()],
        form_labels: [
            Vec::new(),
            form_labels.next().unwrap_or_default(),
            form_labels.next().unwrap_or_default(),
        ],
        none: take(),
        no_items: take(),
        unequip_help: [take(), take(), take()],
        reload_box: take(),
        accessory_box: take(),
        stat_labels: [
            take(),
            take(),
            take(),
            take(),
            take(),
            take(),
            take(),
            take(),
            take(),
        ],
    };
    // The shops (FUN_1402fbdf0): their rows, names and the screen's texts.
    let shop = match bar_entry(system, b"shop").and_then(|b| Ok(data::shop_table::read(b)?)) {
        Ok(table) => {
            let names: Vec<u32> = table.rows.iter().map(|r| u32::from(r.name)).collect();
            let names = msg(&names)?;
            let names = table.rows.iter().map(|r| r.signal).zip(names).collect();
            let prices = data::item_table::read(bar_entry(system, b"item")?)?
                .iter()
                .map(|i| (i.id, i.buy))
                .collect();
            // `menu/<lang>/mixdata.bar` and its texts (FUN_14029f260).
            let mixdata = data::path_lookup::Library::open(source)
                .and_then(|mut l| l.read("menu/us/mixdata.bar"))
                .map_err(|e| e.to_string())
                .and_then(|b| data::mixdata::read(&b).map_err(|e| e.to_string()));
            let (mixdata, synthesis_texts) = match mixdata {
                Ok(mix) => {
                    // A message missing from sys.bar only blanks its line.
                    let ids: Vec<u16> = shop_room::synthesis_message_ids(&mix);
                    let wanted: Vec<u32> = ids.iter().map(|&i| u32::from(i)).collect();
                    let texts = hud::load_messages_optional(
                        source,
                        &m.messages.index,
                        m.messages.ordinal,
                        m.messages.name_hash,
                        &wanted,
                    )?;
                    let missing = texts.iter().filter(|t| t.is_none()).count();
                    if missing != 0 {
                        eprintln!("Synthesis: {missing} messages absent from sys.bar");
                    }
                    let texts = ids
                        .into_iter()
                        .zip(texts)
                        .filter_map(|(id, t)| Some((id, t?)))
                        .collect();
                    (Some(mix), texts)
                }
                Err(e) => {
                    eprintln!("Synthesis data rejected: {e}");
                    (None, Default::default())
                }
            };
            Some(shop_room::ShopSource {
                table,
                prices,
                texts: shop_room::ShopSource::texts(msg(&shop_room::ShopSource::MESSAGES)?),
                names,
                mixdata,
                synthesis_texts,
            })
        }
        Err(e) => {
            eprintln!("Shop table rejected: {e}");
            None
        }
    };
    let equip_stats = data::item_table::read_stats(bar_entry(system, b"item")?)?
        .into_iter()
        .map(|s| pause_menu::equip::ItemStats {
            id: s.id,
            ability: s.ability,
            strength: s.strength,
            magic: s.magic,
            defense: s.defense,
            ap: s.ap,
            resists: s.resists,
            other_resists: [s.resist[0], s.resist[5], s.resist[6]],
        })
        .collect();
    // Party help (party-spec §11).
    let mut party = msg(&[0xbb88, 0x846b, 0x846c])?.into_iter();
    let mut next = || party.next().unwrap_or_default();
    let party_help = [next(), next(), next()];
    // The notice of an event's change of party (party-spec §8, §11).
    let mut notice = msg(&[0x846d, 0x846e, 0x846f, 0xcc69])?.into_iter();
    let party_notice = [
        notice.next().unwrap_or_default(),
        notice.next().unwrap_or_default(),
        notice.next().unwrap_or_default(),
    ];
    let party_notice_note = notice.next().unwrap_or_default();
    const LOCK_NOTES: [(u8, u32); 10] = [
        (5, 0x8473),
        (6, 0x8474),
        (7, 0x8475),
        (8, 0x8476),
        (9, 0x8477),
        (10, 0x8478),
        (11, 0x8479),
        (12, 0x847a),
        (13, 0x847b),
        (15, 0x847c),
    ];
    let party_lock_notes = LOCK_NOTES
        .iter()
        .map(|n| n.0)
        .zip(msg(&LOCK_NOTES.map(|n| n.1))?)
        .collect();
    let items = load_camp_items(system, |ids| {
        hud::load_messages_optional(
            source,
            &m.messages.index,
            m.messages.ordinal,
            m.messages.name_hash,
            ids,
        )
    })?;
    Ok(CampSource {
        sys: m.messages.clone(),
        menu,
        entries,
        font,
        labels,
        name,
        help,
        banner,
        stats,
        config,
        numbers,
        items,
        icons,
        abilities,
        weapon_ability,
        party_help,
        party_notice,
        party_notice_note,
        party_lock_notes,
        status_texts,
        customize,
        equip_texts,
        equip_stats,
        shop,
        party: party_sources,
        picture_sequence: bar_entry(system, b"ipic")
            .ok()
            .map(data::sprite_sequence::read)
            .transpose()?,
        notice_headings: {
            let mut h = msg(&pause_menu::notice::HEADING_IDS)?.into_iter();
            std::array::from_fn(|_| h.next().unwrap_or_default())
        },
        notice_page: msg(&[pause_menu::notice::PAGE_ID])?
            .pop()
            .unwrap_or_default(),
        notice_callouts: {
            let texts = msg(&[0x561e, 0x561f, 0x5620])?;
            let file = read_named(source, "Image/dt/kh2_first.hed", "THelpText.bin")?;
            file.map_or_else(Vec::new, |b| {
                pause_menu::notice::parse_callouts(&b, |id| {
                    texts
                        .get(id.wrapping_sub(0x561e) as usize)
                        .cloned()
                        .unwrap_or_default()
                })
            })
        },
    })
}

/// FUN_1403018e0's load (here at once): the item picture the camp asks for,
/// from the install (`itempic/item-%03d.imd`).
pub fn load_wanted_picture(c: &mut CampRes, frame: &mut Ui2dFrame, images: &mut Assets<Image>) {
    let Some(menu) = c.open.as_mut() else { return };
    let Some(id) = menu.pictures.wanted.take() else {
        return;
    };
    let Some(source) = &c.picture_source else {
        return;
    };
    if c.picture_sheets.contains_key(&id) {
        return;
    }
    let path = format!("itempic/item-{id:03}.imd");
    let sheet = match menu_screen::load_imgd(source, PICTURE_INDEX, &path) {
        Ok(Some(t)) => Some(frame.add_sheet(images, t.rgba, t.size, t.texel_scale)),
        Ok(None) => None,
        Err(e) => {
            eprintln!("Item picture {path} rejected: {e}");
            None
        }
    };
    c.picture_sheets.insert(id, sheet);
    if sheet.is_some() {
        menu.pictures.loaded.insert(id);
    }
}

/// The journal's face and photo files, loaded when a page asks
/// (FUN_14032db20 / FUN_14032a670): `menu/jmface_<code>.2ld` and
/// `menu/us/jm_photo/<code><nn>.bin`.
pub fn load_wanted_journal(c: &mut CampRes, frame: &mut Ui2dFrame, images: &mut Assets<Image>) {
    let (Some(open), Some(j), Some(source)) = (
        c.journal.as_mut(),
        c.journal_source.as_ref(),
        c.picture_source.as_ref(),
    ) else {
        return;
    };
    let code_of = |world: u8| {
        match world {
            0x10 => return Some("ex".to_owned()),
            0x11 => return Some("heart".to_owned()),
            0x12 => return Some("no".to_owned()),
            _ => {}
        }
        j.worlds
            .iter()
            .find(|w| w.world as u8 == world)
            .map(|w| w.code.clone())
    };
    if let Some(key) = open.cache.wanted_face.take() {
        if let std::collections::hash_map::Entry::Vacant(slot) = c.journal_sheets.faces.entry(key) {
            let faces = code_of(key).and_then(|code| {
                let path = format!("menu/jmface_{code}.2ld");
                match menu_screen::load_images_named(source, PICTURE_INDEX, &path) {
                    Ok(f) => f,
                    Err(e) => {
                        eprintln!("Journal faces {path} rejected: {e}");
                        None
                    }
                }
            });
            slot.insert(
                faces
                    .into_iter()
                    .flatten()
                    .map(|t| frame.add_sheet(images, t.rgba, t.size, t.texel_scale))
                    .collect(),
            );
        }
        open.cache.faces.insert(key);
    }
    if let Some(row) = open.cache.wanted_puzzle.take()
        && let Some(p) = j.puzzles.get(row as usize)
    {
        if let std::collections::hash_map::Entry::Vacant(sheet) =
            c.journal_sheets.puzzles.entry(row)
        {
            let path = format!("menu/jm_puzzle/{}.bin", p.file);
            match menu_screen::load_imgd(source, PICTURE_INDEX, &path) {
                Ok(Some(t)) => {
                    sheet.insert(frame.add_sheet(images, t.rgba, t.size, t.texel_scale));
                }
                Ok(None) => eprintln!("Journal puzzle {path} missing"),
                Err(e) => eprintln!("Journal puzzle {path} rejected: {e}"),
            }
        }
        if c.journal_sheets.puzzles.contains_key(&row) {
            open.cache.puzzles.insert(row);
        }
    }
    if let Some(id) = open.cache.pictures.wanted.take() {
        if let std::collections::hash_map::Entry::Vacant(slot) = c.picture_sheets.entry(id) {
            let path = format!("itempic/item-{id:03}.imd");
            slot.insert(match menu_screen::load_imgd(source, PICTURE_INDEX, &path) {
                Ok(Some(t)) => Some(frame.add_sheet(images, t.rgba, t.size, t.texel_scale)),
                Ok(None) => None,
                Err(e) => {
                    eprintln!("Item picture {path} rejected: {e}");
                    None
                }
            });
        }
        if c.picture_sheets.get(&id).is_some_and(Option::is_some) {
            open.cache.pictures.loaded.insert(id);
        }
    }
    if let Some(row) = open.cache.wanted_photo
        && c.journal_sheets.photos.contains_key(&row)
    {
        open.cache.wanted_photo = None;
        open.cache.photos.insert(row);
    }
    if let Some(row) = open.cache.wanted_photo.take()
        && !c.journal_sheets.photos.contains_key(&row)
        && let Some(a) = j.albums.get(row as usize)
        && let Some(code) = code_of(a.world as u8)
    {
        let mut path = format!("menu/{}/jm_photo/{code}{}.bin", c.lang, a.suffix);
        if c.lang != "us"
            && !matches!(
                menu_screen::load_imgd(source, PICTURE_INDEX, &path),
                Ok(Some(_))
            )
        {
            path = format!("menu/us/jm_photo/{code}{}.bin", a.suffix);
        }
        match menu_screen::load_imgd(source, PICTURE_INDEX, &path) {
            Ok(Some(t)) => {
                let slot = frame.add_sheet(images, t.rgba, t.size, t.texel_scale);
                c.journal_sheets.photos.insert(row, slot);
                open.cache.photos.insert(row);
            }
            other => {
                if let Err(e) = other {
                    eprintln!("Journal photo {path} rejected: {e}");
                }
            }
        }
    }
}

/// The notice file the camp asks for (FUN_140367150): `menu/us/<name>.bar`.
pub fn load_wanted_notice(c: &mut CampRes, frame: &mut Ui2dFrame, images: &mut Assets<Image>) {
    let Some(menu) = c.open.as_mut() else { return };
    let Some(file) = menu.notice_files.wanted.take() else {
        return;
    };
    let Some(source) = &c.picture_source else {
        return;
    };
    let mut path = format!("menu/{}/{file}", c.lang);
    if c.lang != "us"
        && !matches!(
            menu_screen::load_imgd(source, PICTURE_INDEX, &path),
            Ok(Some(_))
        )
    {
        path = format!("menu/us/{file}");
    }
    match menu_screen::load_imgd(source, PICTURE_INDEX, &path) {
        Ok(Some(t)) => {
            let slot = frame.add_sheet(images, t.rgba, t.size, t.texel_scale);
            c.notice_sheets.insert(file.clone(), slot);
            menu.notice_files.loaded.insert(file);
        }
        other => {
            if let Err(e) = other {
                eprintln!("Notice {path} rejected: {e}");
            }
            menu.notice_files.missing.insert(file);
        }
    }
}
