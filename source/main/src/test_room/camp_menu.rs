//! The camp (pause) menu while the room runs: its resource, the scripted
//! autoplay steps, the per-tick menu (`camp_tick`), party member pages,
//! journal and save menus and their presentation.

use super::camp_load::{
    CampMember, CampSource, ELEMENT_ITEMS, JournalSource, PARTY_STATS, PartyCampSource,
    load_wanted_journal, load_wanted_notice, load_wanted_picture,
};
use super::menu_models::{MenuModel, NOTICE_AFTER};
use super::room_area::AreaRes;
use super::room_sound::Audio;
use super::room_state::{Game, Hud};
use super::{
    debug_menu, drive_room, extension, field_tutorial, game_over, game_save, item_room,
    journal_tour, magic_room, mickey, minigame_room, mission_choice, party_room, reaction_command,
    settings_room, shop_room, status_forms, tutorial_pause, world_menu_room,
};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use data::probe_source::ProbeSource;
use std::collections::HashMap;
use std::path::PathBuf;
use visual::controller::Pad;
use visual::overlay::Ui2dFrame;
use visual::pause_menu::journal::{Curtain, Journal};
use visual::pause_menu::{Camp, journal};
use visual::{controller, field_command_menu, input, menu_screen, pause_menu};

/// A screen's 2LD and its image sheets.
pub type ScreenArt = (std::sync::Arc<menu_screen::Menu2ld>, Vec<Option<usize>>);

/// The images the screens over the field put in the overlay, by file: the
/// overlay keeps a sheet for the whole visit, so each is added once.
#[derive(Default)]
pub struct ArtSheets {
    /// The members' shop faces.
    pub faces: HashMap<String, usize>,
    /// The world screens' files.
    pub screens: HashMap<String, ScreenArt>,
}

/// The camp (pause) menu: its sources, the open menu and the menu pad.
#[derive(Resource)]
pub struct CampRes {
    pub source: CampSource,
    pub open: Option<Camp>,
    /// The shop's screen, its files and each member's face.
    pub shop: Option<visual::pause_menu::shop::Shop>,
    pub world_menu: Option<world_menu_room::WorldMenuUp>,
    pub shop_art: Option<shop_room::ShopArt>,
    pub shop_faces: Vec<Option<usize>>,
    pub art_sheets: ArtSheets,
    /// Progress flags a synthesis collection set, for the area's progress.
    pub shop_flags: Vec<i16>,
    /// Cursor memory and the save's config bits / game mode.
    pub memory: pause_menu::Memory,
    /// What FUN_1403030e0 compares: party count, forms held, world; and the
    /// row at the last close (DAT_140beed60).
    pub memory_key: Option<(usize, usize, u8)>,
    pub memory_row: Option<[u8; 4]>,
    pub config_flags: u32,
    pub game_mode: u32,
    pub pad: Pad,
    /// Sheet slots: camp art per glyph variant, then the font.
    pub art: [Option<usize>; 4],
    pub font_sheet: usize,
    pub icon_sheet: usize,
    pub glyph: usize,
    pub keyboard_last: bool,
    /// The room's stock (ROOM_STOCK, then what the camp leaves) and the
    /// stock list's seen marks.
    pub stock: std::collections::BTreeMap<u16, u8>,
    pub seen: Vec<u16>,
    /// The items the room starts with (never NEW!).
    pub starting: Vec<u16>,
    /// Sora's 80 ability slots, seeded from the installed development catalog.
    pub ability_slots: Vec<u16>,
    /// Shortcut command ids (save+0x36f8; empty in a new save [test-room
    /// value]) and the MP-charge bits (save+0x3744).
    pub shortcuts: [u16; 4],
    pub no_charge: u8,
    /// Sora's equipment [test-room values]: the Kingdom Key, one empty
    /// armor and accessory slot, two empty item slots.
    pub equipment: pause_menu::items::Equipment,
    /// The equipment last logged from the open menu.
    pub logged_equipment: Option<pause_menu::items::Equipment>,
    /// The menu chain past the camp: the journal and the curtain between.
    pub journal_source: Option<JournalSource>,
    pub journal: Option<Journal>,
    pub curtain: Option<Curtain>,
    pub journal_sheets: JournalSheets,
    /// The item pictures: the selected source they load from at run time
    /// (`itempic/item-%03d.imd` in kh2_fifth) and their sheets (None:
    /// the install has no such file).
    pub picture_source: Option<std::sync::Arc<ProbeSource>>,
    /// The journal's seen `char` and `albu` rows (save+0x4c38 / 0x4c7c).
    pub seen_chars: Vec<u16>,
    pub seen_albums: Vec<u16>,
    pub seen_limits: Vec<u16>,
    pub seen_quests: Vec<u16>,
    pub seen_minigames: Vec<u16>,
    pub seen_story: Vec<u16>,
    pub seen_synthesis: Vec<u8>,
    pub seen_reports: Vec<u16>,
    /// The save's puzzle fields [test-room values: no piece lies in the
    /// rooms yet].
    pub puzzles: journal::PuzzleSave,
    pub seen_chests: Vec<u16>,
    pub seen_maps: Vec<u16>,
    pub picture_sheets: HashMap<u16, Option<usize>>,
    pub notice_sheets: HashMap<String, usize>,
    /// The menus' language code (`menu/<lang>/` notice and photo files).
    pub lang: String,
    /// The save point's file menu (save.2ld), read the first time it opens
    /// with its sheets; the install it saves beside.
    pub files: Option<crate::save_files::Files>,
    pub steam_root: PathBuf,
    /// Each character's obtained-order ability list and seen bits
    /// (save+0x4278 / +0x41f8 for Sora, +0x4318 / +0x4204 for the party),
    /// by character id (Sora 1).
    pub ability_marks: HashMap<u8, (Vec<u16>, Vec<bool>)>,
    /// The same for the forms and Lion (save+0x4798, +0x424c), by form bit.
    pub form_marks: HashMap<u8, (Vec<u16>, Vec<bool>)>,
    /// The journal's numbers a loaded save holds.
    pub journal_save: game_save::JournalSave,
    /// The forms' and Summons' seen bits (save+0x4274).
    pub status_seen: u16,
    /// The kill counters by object key, and the reaction commands' use counts
    /// by counter.
    pub kills: HashMap<u16, u32>,
    /// The field's side of the open camp's or shop's copy.
    pub underneath: Option<Underneath>,
    pub command_uses: HashMap<u16, u16>,
}

/// FUN_140368ed0 at the camp's start for one member: its order list and
/// seen bits from the room, the new marks of this camp.
pub fn with_marks(
    c: &CampRes,
    character: u8,
    mut m: pause_menu::abilities::MemberAbilities,
) -> pause_menu::abilities::MemberAbilities {
    let cap = if character == SORA_CHARACTER { 80 } else { 48 };
    let (mut order, mut seen) = c.ability_marks.get(&character).cloned().unwrap_or_default();
    m.new = pause_menu::abilities::new_marks(&mut order, &mut seen, &m.slots, cap);
    m.order = order;
    m.seen = seen;
    m
}

/// Sora's character id (FUN_1403e60c0 maps Roxas 0xe to it too).
pub const SORA_CHARACTER: u8 = 1;

/// Sheet slots of the journal's images.
#[derive(Default)]
pub struct JournalSheets {
    pub book: usize,
    pub curtain: usize,
    pub worlds: Vec<usize>,
    /// Made worlds with a journal icon of their own (`data::worlds::Own`):
    /// which of `worlds` each one's is (they follow the game's).
    pub made_worlds: Vec<(u8, usize)>,
    pub tops: HashMap<String, Vec<usize>>,
    /// jmface_<code>.2ld faces by journal world, photos by `albu` row
    /// (loaded when the journal asks).
    pub faces: HashMap<u8, Vec<usize>>,
    pub photos: HashMap<u16, usize>,
    /// Puzzle pictures by `puzz` row.
    pub puzzles: HashMap<u8, usize>,
    /// The Character Files' model target, once a page has asked for it.
    pub model: Option<usize>,
}

impl CampRes {
    /// A menu (camp, curtain or journal) holds the screen and the pad.
    pub fn menu_up(&self) -> bool {
        self.open.is_some()
            || self.shop.is_some()
            || self.world_menu.is_some()
            || self.journal.is_some()
            || self.curtain.is_some()
            || self.files.as_ref().is_some_and(|f| f.ui.is_some())
    }
}

/// Unattended camp check after the combat plan: open, down to Status,
/// the character list, the stat browser (column switch, move), back out,
/// down to Config, change Field Camera and Summon Effects, jump to the
/// bottom with R1, R2 to the Graphics page, back out, close with START.
pub const AUTOPLAY_CAMP: &[(u64, u64)] = &[
    (1810, 0x2),
    (1840, 0x20),
    (1850, 0x20),
    (1860, 0x20),
    (1870, 0x20),
    (1890, 0x4),
    (1940, 0x4),
    (2040, 0x80),
    (2060, 0x20),
    (2090, 0x8),
    (2140, 0x8),
    (2240, 0x20),
    (2250, 0x20),
    (2270, 0x4),
    (2320, 0x80),
    (2340, 0x20),
    (2350, 0x20),
    (2360, 0x20),
    (2380, 0x80),
    (2400, 0x4000),
    // R2: the Graphics settings page.
    (2405, 0x1_0000),
    (2430, 0x8),
    (2480, 0x2),
    // Items: reopen, wrap to Items, Stock, the consumables tab, use an
    // Ether, use another (MP full: the no-effect box), throw it away.
    (2600, 0x2),
    (2640, 0x20),
    (2660, 0x4),
    (2700, 0x20),
    (2730, 0x4),
    (2770, 0x80),
    (2790, 0x1_0000),
    (2830, 0x20),
    (2850, 0x4),
    (2920, 0x4),
    (2960, 0x4),
    (3010, 0x4),
    (3040, 0x4),
    (3080, 0x4),
    (3120, 0x4),
    (3150, 0x8),
    (3180, 0x20),
    (3200, 0x4),
    (3240, 0x40),
    (3260, 0x4),
    (3310, 0x8),
    (3350, 0x8),
    (3430, 0x2),
    // Abilities: reopen, down to Abilities, Sora, the list; unequip Guard
    // with TRIANGLE, re-equip it in the popup, back out, SQUARE to Items
    // and back, close.
    (3490, 0x2),
    (3530, 0x20),
    (3550, 0x4),
    (3610, 0x4),
    (3710, 0x20),
    (3730, 0x10),
    (3750, 0x1000),
    (3780, 0x4),
    (3850, 0x20),
    (3880, 0x4),
    (3950, 0x8),
    (4020, 0x800),
    (4110, 0x800),
    (4200, 0x8),
    (4270, 0x2),
    // Party: reopen, down to Party, the card (nothing to switch), back.
    (4330, 0x2),
    (4370, 0x20),
    (4380, 0x20),
    (4400, 0x4),
    (4470, 0x80),
    (4490, 0x8),
    (4570, 0x2),
    // Customize: reopen, up to Customize, Sora, shortcut 1 → Potion, back
    // out, close.
    (4630, 0x2),
    (4670, 0x10),
    (4690, 0x4),
    (4750, 0x4),
    (4860, 0x4),
    (4930, 0x20),
    (4950, 0x4),
    (5050, 0x8),
    (5150, 0x8),
    (5220, 0x2),
    // Equip: reopen, up to Items, Sora, item slot 1 → Potion, auto-reload
    // on with TRIANGLE, back to Items, close.
    (5290, 0x2),
    (5330, 0x10),
    (5340, 0x10),
    (5360, 0x4),
    (5440, 0x4),
    (5610, 0x20),
    (5620, 0x20),
    (5630, 0x20),
    (5670, 0x4),
    (5760, 0x20),
    (5800, 0x4),
    (5910, 0x1000),
    (5950, 0x8),
    (6050, 0x8),
    (6120, 0x2),
    // Journal: reopen, down to Jiminy's Journal (curtain, Notes of the
    // world), Characters (the free hand walks left and down onto Donald),
    // back, down to Album, the list, a photo, R2, back out, Select World,
    // out (the camp comes back as the curtain lifts), close.
    (6190, 0x2),
    (6230, 0x20),
    (6240, 0x20),
    (6250, 0x20),
    (6260, 0x20),
    (6270, 0x20),
    (6290, 0x4),
    (6360, 0x4),
    (6450, 0x40),
    (6451, 0x40),
    (6452, 0x40),
    (6453, 0x40),
    (6454, 0x40),
    (6455, 0x40),
    (6456, 0x40),
    (6457, 0x40),
    (6458, 0x40),
    (6459, 0x40),
    (6460, 0x40),
    (6461, 0x40),
    (6462, 0x40),
    (6450, 0x20),
    (6451, 0x20),
    (6452, 0x20),
    (6453, 0x20),
    (6454, 0x20),
    (6455, 0x20),
    (6456, 0x20),
    (6457, 0x20),
    (6458, 0x20),
    (6500, 0x4),
    (6540, 0x8),
    (6610, 0x20),
    (6620, 0x20),
    (6650, 0x4),
    (6760, 0x4),
    (6880, 0x1_0000),
    (6980, 0x8),
    (7040, 0x8),
    (7110, 0x8),
    (7180, 0x8),
    (7270, 0x2),
    // Character Files: reopen, Journal (Notes), R1 to Collection, the
    // first option (Character Files), the world menu, the list, a detail page, R2, then
    // back out and close.
    (7450, 0x2),
    (7500, 0x4),
    (7580, 0x4000),
    (7740, 0x4),
    (7820, 0x4),
    (7900, 0x4),
    (7980, 0x1_0000),
    (8120, 0x8),
    (8190, 0x8),
    (8260, 0x8),
    (8400, 0x2),
    (8480, 0x2),
    // Treasures: reopen, Journal (Notes), down to Treasures, the grid, a
    // few cursor moves, START.
    (8550, 0x2),
    (8600, 0x4),
    (8680, 0x20),
    (8700, 0x20),
    (8720, 0x20),
    (8780, 0x4),
    (8960, 0x20),
    (8990, 0x80),
    (9020, 0x80),
    (9050, 0x4000),
    (9200, 0x100),
];

pub fn camp_setup(
    camp: Option<ResMut<CampRes>>,
    mut frame: ResMut<Ui2dFrame>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(mut c) = camp else { return };
    upload_camp_sheets(&mut c, &mut frame, &mut images);
}

/// The camp's and the journal's images as 2D sheets (again after a text
/// language change).
pub fn upload_camp_sheets(c: &mut CampRes, frame: &mut Ui2dFrame, images: &mut Assets<Image>) {
    // The pictures move to the GPU, as the font and icons do: every upload
    // comes with a fresh `source` (a language change reloads it).
    for n in 0..4 {
        let scale = c.source.menu.texture_for(0, n).map(|(_, s)| s);
        if let (Some(scale), Some(t)) = (scale, c.source.menu.replacements[n].as_mut()) {
            let (rgba, size) = (std::mem::take(&mut t.rgba), t.size);
            c.art[n] = Some(frame.add_sheet(images, rgba, size, scale));
        }
    }
    c.font_sheet = frame.add_sheet(
        images,
        std::mem::take(&mut c.source.font.rgba),
        c.source.font.size,
        c.source.font.texel_scale as f32,
    );
    c.icon_sheet = frame.add_sheet(
        images,
        std::mem::take(&mut c.source.icons.rgba),
        c.source.icons.size,
        c.source.icons.texel_scale as f32,
    );
    if let Some(j) = c.journal_source.as_mut() {
        let mut add = |t: &mut menu_screen::Texture| {
            frame.add_sheet(images, std::mem::take(&mut t.rgba), t.size, t.texel_scale)
        };
        let s = &mut c.journal_sheets;
        let book = j.book.texture_for(0, 0).map(|(_, k)| k);
        if let (Some(t), Some(k)) = (j.book.replacements[0].as_mut(), book) {
            t.texel_scale = k;
            s.book = add(t);
        }
        let curtain = j.curtain.texture_for(0, 0).map(|(_, k)| k);
        if let (Some(t), Some(k)) = (j.curtain.replacements[0].as_mut(), curtain) {
            t.texel_scale = k;
            s.curtain = add(t);
        }
        // (The size of the game's icons, for the made worlds' own.)
        let icon = j.world_icons.first().map(|t| (t.size, t.texel_scale));
        s.worlds = j.world_icons.iter_mut().map(&mut add).collect();
        s.made_worlds.clear();
        if let Some((size, texel_scale)) = icon {
            for made in ::data::worlds::all_made() {
                if let Some(p) = made.own.journal.as_ref().and_then(|p| p.framed(size)) {
                    s.made_worlds.push((made.index, s.worlds.len()));
                    s.worlds.push(add(&mut menu_screen::Texture {
                        rgba: p.rgba,
                        size,
                        texel_scale,
                    }));
                }
            }
        }
        for (code, t) in &mut j.tops {
            s.tops
                .insert(code.clone(), t.iter_mut().map(&mut add).collect());
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn field_running(
    camp: Option<Res<CampRes>>,
    debug: Res<debug_menu::DebugMenu>,
    game_over: Option<Res<game_over::GameOverRes>>,
    tutorial_pause: Option<Res<tutorial_pause::TutorialPause>>,
    mission_choice: Option<Res<mission_choice::MissionChoice>>,
    game_settings: Option<Res<crate::game_settings::GameSettings>>,
    game: Res<Game>,
    hud: Option<Res<Hud>>,
    area: Option<Res<AreaRes>>,
) -> bool {
    // Another player in the room keeps playing: no menu of this one's pauses
    // it (the enemies he fights are this game's, or fight this Sora too).
    let menus = || {
        camp.is_some_and(|c| c.menu_up())
            || tutorial_pause.is_some_and(|p| p.up())
            || mission_choice.is_some_and(|p| p.up())
            || game_settings.is_some_and(|g| g.up())
            // A big chest's window is a mode of its own, as the camp is
            // (FUN_1401595b0 -> FUN_1402e4950(7)).
            || hud.is_some_and(|h| h.treasure.event_up())
    };
    game.battle_rules.field_step
        && (game.versus
            // An area change shows the frame it started on until the next
            // area is in (`Transition::holds_field`); `area_tick` goes on.
            || !super::room_area::field_held(area.as_deref())
                && (super::other_players::here(&game) || !menus())
                && !debug.holds_field(&game)
                && game_over.is_none_or(|g| g.field_runs()))
}

/// This player's own numbers as the field last had them, while a menu that
/// took a copy of them is up: under another player's eyes the field goes on,
/// so what it gave or took meanwhile is carried into the copy, which the
/// menu's close writes back. [rewrite design]
#[derive(Clone, Debug, Default)]
pub struct Underneath {
    hp: i32,
    mp: i32,
    munny: u32,
    stock: std::collections::BTreeMap<u16, u8>,
    slots: Vec<u16>,
}

impl Underneath {
    pub fn of(game: &Game, stock: &std::collections::BTreeMap<u16, u8>) -> Self {
        Underneath {
            hp: game.sora.vitals.hp,
            mp: game.sora.player.mp.cur,
            munny: game.enemy.as_ref().map_or(0, |rt| rt.munny),
            stock: game.items.as_ref().map_or(stock, |i| &i.stock).clone(),
            slots: game
                .items
                .as_ref()
                .map_or_else(Vec::new, |i| i.slots.clone()),
        }
    }

    /// The hits and heals since the last look, on the menu's HP and MP. A
    /// blow that fells him fells the copy too.
    fn vitals(&mut self, now: &Underneath, hp: &mut i32, mp: &mut i32, most: [i32; 2]) {
        if now.hp != self.hp {
            *hp = match now.hp {
                0 => 0,
                n => (*hp + n - self.hp).clamp(1, most[0].max(1)),
            };
        }
        if now.mp != self.mp {
            *mp = (*mp + now.mp - self.mp).clamp(0, most[1].max(0));
        }
        (self.hp, self.mp) = (now.hp, now.mp);
    }

    /// What was picked up (or drawn by an item slot) since the menu opened,
    /// on the menu's own stock.
    pub fn stock(
        &self,
        now: &Underneath,
        mut menu: std::collections::BTreeMap<u16, u8>,
    ) -> std::collections::BTreeMap<u16, u8> {
        let ids: std::collections::BTreeSet<u16> =
            self.stock.keys().chain(now.stock.keys()).copied().collect();
        for id in ids {
            let count = |of: &Underneath| of.stock.get(&id).copied().unwrap_or(0);
            let (was, is) = (count(self), count(now));
            if was != is {
                let to = menu.entry(id).or_insert(0);
                *to = (*to + is.saturating_sub(was))
                    .min(99)
                    .saturating_sub(was.saturating_sub(is));
            }
        }
        menu
    }

    /// The item slots filled by a drop or emptied by a use since the menu
    /// opened, on the slots (and stock) the menu leaves.
    fn slots(
        &self,
        now: &Underneath,
        menu: &mut [u16],
        stock: &mut std::collections::BTreeMap<u16, u8>,
    ) {
        for (k, (&was, &is)) in self.slots.iter().zip(&now.slots).enumerate() {
            if was == is {
                continue;
            }
            if was != 0 {
                // Used: gone from where the menu has it now.
                let at = if menu.get(k) == Some(&was) {
                    Some(k)
                } else {
                    menu.iter().position(|&i| i == was)
                };
                match at {
                    Some(at) => menu[at] = 0,
                    None => {
                        if let Some(n) = stock.get_mut(&was) {
                            *n = n.saturating_sub(1);
                        }
                    }
                }
            }
            if is != 0 {
                match menu.get_mut(k).filter(|i| **i == 0) {
                    Some(slot) => *slot = is,
                    None => {
                        let n = stock.entry(is).or_insert(0);
                        *n = n.saturating_add(1).min(99);
                    }
                }
            }
        }
    }

    pub fn munny(&self, now: &Underneath, menu: u32) -> u32 {
        menu.saturating_add(now.munny.saturating_sub(self.munny))
    }
}

/// An unattended run's own camp presses in place of `AUTOPLAY_CAMP`
/// (`KH2RW_TOUR_CAMP_KEYS`: `tick:bits` pairs, the bits in hex, split by
/// commas), for a run that checks one screen of the camp.
fn camp_keys() -> Option<&'static [(u64, u64)]> {
    static KEYS: std::sync::OnceLock<Option<Vec<(u64, u64)>>> = std::sync::OnceLock::new();
    KEYS.get_or_init(|| {
        let text = std::env::var("KH2RW_TOUR_CAMP_KEYS").ok()?;
        text.split(',')
            .map(|pair| {
                let (at, bits) = pair.split_once(':')?;
                Some((
                    at.trim().parse().ok()?,
                    u64::from_str_radix(bits.trim(), 16).ok()?,
                ))
            })
            .collect()
    })
    .as_deref()
}

/// The first id of the code mods' entries on the camp's top level (host
/// API 1.20), over the callers' own.
const MOD_ENTRY: u8 = pause_menu::CALLER_ENTRY + 0x20;

/// `camp_tick`'s system parameters.
#[derive(SystemParam)]
pub struct CampTickParams<'w, 's> {
    keys: Res<'w, ButtonInput<KeyCode>>,
    mouse: Res<'w, ButtonInput<MouseButton>>,
    pads: Query<'w, 's, (&'static Gamepad, Option<&'static Name>)>,
    camp: Option<ResMut<'w, CampRes>>,
    game: ResMut<'w, Game>,
    audio: ResMut<'w, Audio>,
    hud: Option<ResMut<'w, Hud>>,
    frame: ResMut<'w, Ui2dFrame>,
    images: ResMut<'w, Assets<Image>>,
    settings: ResMut<'w, settings_room::SettingsRes>,
    debug: Res<'w, debug_menu::DebugMenu>,
    controls: Res<'w, input::Controls>,
    area: Option<Res<'w, AreaRes>>,
    tutorial: Option<Res<'w, field_tutorial::FieldTutorial>>,
    tutorial_pause: Option<Res<'w, tutorial_pause::TutorialPause>>,
    game_settings: Option<Res<'w, crate::game_settings::GameSettings>>,
    pooh: Res<'w, super::pooh_room::PoohLink>,
    minigames: Res<'w, minigame_room::MinigameLink>,
}

/// START (logical 0x2 in the field's pad mode) opens the camp
/// (FUN_1401572b0 → FUN_1402e4950(0)); while it runs the field is not
/// stepped, the menu reads pad mode 7 and the frame counter keeps going.
pub fn camp_tick(params: CampTickParams) {
    let CampTickParams {
        keys,
        mouse,
        pads,
        camp,
        mut game,
        mut audio,
        mut hud,
        mut frame,
        mut images,
        mut settings,
        debug,
        controls,
        area,
        tutorial,
        tutorial_pause,
        game_settings,
        pooh,
        minigames,
    } = params;
    let Some(mut c) = camp else { return };
    let c = &mut *c;
    // A menu up pauses the field's sounds (FUN_1402eb810(-1) as the camp,
    // a world screen, the shop or the journal opens: mode 1 while an event
    // is current, else 2; FUN_1402eb790 pops it as the menu closes). The
    // menu's own sounds (bus 4) and, in mode 2, the music at half go on.
    // (Not while the field goes on under it for another player.)
    let pause = if c.menu_up() && !super::other_players::here(&game) {
        if super::current_event::is_current(&game) {
            1
        } else {
            2
        }
    } else {
        0
    };
    if pause != audio.menu_pause {
        audio.menu_pause = pause;
        if let Some(output) = audio.output.as_ref()
            && let Ok(mut mixer) = output.mixer.lock()
        {
            mixer.set_menu_pause(pause);
        }
        let tick = game.tick;
        game.event(serde_json::json!({"event":"menu_sound_pause","tick":tick,"mode":pause}));
    }
    // FUN_1401572b0: while a system tutorial has pushed its pause definition,
    // Start opens that (`tutorial_pause`) instead of the camp.
    let tutorial_held =
        tutorial.is_some_and(|t| t.open()) || tutorial_pause.is_some_and(|p| p.up());
    let (data, keyboard, glyph) = input::read_devices(&keys, &mouse, 0., &pads, &controls);
    if keyboard {
        c.keyboard_last = true;
    } else if glyph.is_some() {
        c.keyboard_last = false;
    }
    let mut g = if c.keyboard_last {
        0
    } else {
        glyph.map_or(c.glyph, usize::from)
    };
    // Button Icons (CButtonIcon): a chosen type replaces the pad's own
    // (FUN_1403af840 with Auto off).
    if g != 0 && (1..=3).contains(&settings.current.button_icons) {
        g = usize::from(settings.current.button_icons);
    }
    // A window given a controller alone shows a pad's glyphs from the start.
    if g == 0
        && let Some(f) = input::pad_family(&pads, &controls)
    {
        c.keyboard_last = false;
        g = usize::from(f);
    }
    if c.art[g].is_some() {
        c.glyph = g;
    }
    let menu = c.menu_up();
    let mode = if menu {
        controller::MODE_TITLE
    } else {
        controller::MODE_FIELD
    };
    // Level-ups change the Status numbers and teach abilities.
    let gear = game.sora_record.gear;
    let g = &mut *game;
    if let Some(rt) = g.enemy.as_mut()
        && rt.numbers_dirty
    {
        rt.numbers_dirty = false;
        let v = &g.sora.vitals;
        if let Some(row) = rt.sora_levels.get(v.level as usize - 1) {
            let n = &mut c.source.numbers;
            // The AP row moves with the level (FUN_1403c1d90), the bonus stays.
            let old_ap = rt
                .sora_levels
                .get(n.level.max(1) as usize - 1)
                .map_or(0, |r| i32::from(r.ap));
            n.ap += i32::from(row.ap) - old_ap;
            n.level = v.level;
            n.next_exp = row.exp.saturating_sub(rt.exp_total);
            n.strength = v.attacker.strength - i32::from(gear.strength);
            n.magic = v.attacker.magic - i32::from(gear.magic);
            n.defense = v.target.defense - i32::from(gear.defense);
        }
        for id in rt.learned.drain(..) {
            // FUN_1403c3f00 by the item's kind: an ability (0x13) is learned,
            // anything else a bonus row names (the magic elements 0x15..0x17,
            // 0x57, 0x58 of FUN_1403edf90's rows) counts in the stock.
            let kind = c.source.items.table.iter().find(|r| r.id == id);
            if kind.is_some_and(|r| r.kind != data::creations::ABILITY_KIND) {
                match g.items.as_mut() {
                    Some(items) => {
                        items.give(id);
                    }
                    None => {
                        let n = c.stock.entry(id).or_insert(0);
                        *n = n.saturating_add(1).min(99);
                    }
                }
                continue;
            }
            // (Into the open camp's copy too: its close writes that back.)
            let copy = c
                .open
                .as_mut()
                .and_then(|m| m.data.abilities.members.first_mut())
                .map(|m| &mut m.slots);
            for slots in std::iter::once(&mut c.ability_slots).chain(copy) {
                if !slots.iter().any(|&s| s & 0x7fff == id)
                    && let Some(slot) = slots.iter_mut().find(|s| **s == 0)
                {
                    *slot = id;
                }
            }
        }
    }
    let tick = game.tick;
    if game.unattended.autoplay.is_some() {
        let asked = camp_keys().filter(|_| super::other_players::here(&game));
        let logical = if let Some(keys) = asked {
            // [Test aid] The named presses, whatever the tour, in a party.
            keys.iter()
                .filter(|(at, _)| *at == tick)
                .fold(0, |acc, &(_, b)| acc | b)
        } else if let Some(tour) = &game.ability_tour {
            tour.logical(game.tick)
        } else if game.tours.save_point {
            reaction_command::save_tour_logical(tick)
        } else if game.tours.magic
            || game.tours.sephiroth
            || game.tours.enemy_battle
            || game.outfit_tour.is_some()
            || minigames.holds_sora(&pooh)
            || mickey::tour()
            || game.sora.player.cycle_tuning.is_some()
        {
            // The magic, Sephiroth, enemy combat and outfit tours never open the
            // camp (the enemy roster runs past the camp check's ticks), nor does
            // a run a course minigame drives, nor King Mickey's tour (its
            // light runs past them), nor a Light Cycle ride (the menu's pause
            // would hold a long race past the run's end).
            0
        } else if game.versus {
            // A screen's script's keys.
            std::mem::take(&mut game.menu_asks.camp_press)
        } else if super::story_drive::enabled() {
            super::story_drive::camp_press(c.open.is_some(), tick)
        } else if super::room_input::autoplay_quiet() {
            0
        } else {
            camp_keys()
                .unwrap_or(AUTOPLAY_CAMP)
                .iter()
                .filter(|(at, _)| *at == tick)
                .fold(0, |acc, &(_, b)| {
                    // Menu START is 0x100 in mode 7.
                    acc | if menu && b == 0x2 { 0x100 } else { b }
                })
        };
        let logical = if menu && logical == 2 { 0x100 } else { logical };
        c.pad.update(logical, 1.);
    } else {
        c.pad.update_raw(controller::raw(&data), mode, 1.);
    }
    // The Game Settings overlay runs in a loop of its own on PC
    // (FUN_140103440): the camp under it takes no press, and a button held
    // when it closes is no new press.
    let overlay_up = game_settings.is_some_and(|g| g.up());
    // [Rewrite] While a mod's key option waits for a press, the camp takes
    // none (the press is the key).
    if overlay_up
        || crate::mods::code::key_capture().is_some()
        || crate::mods::code::key_captured_pending()
    {
        c.pad.pressed = 0;
        c.pad.repeat = 0;
        c.pad.released = 0;
    }
    // The debug menu holds the pad while it has the keys.
    if debug.takes_input() {
        return;
    }
    // A big chest's window (FUN_1401595b0 -> FUN_1402e4950(7), state 7's
    // task FUN_14031f5d0): the field is not stepped under it (`field_running`)
    // and the frame counter goes on. Decide closes it: FUN_140158ee0 opens
    // it with se000 #10, FUN_140159ae0 plays #24 at the confirm.
    if let Some(h) = hud.as_deref_mut().filter(|h| h.treasure.event_up()) {
        let confirm = c.pad.pressed & 0x4 != 0
            || (game.unattended.autoplay.is_some() && tick.is_multiple_of(300));
        let Hud {
            sheets, treasure, ..
        } = h;
        // Played here, as the camp's own: the field's sound step waits.
        for n in treasure.update_event(&sheets[0].sequence, confirm) {
            game.event(
                serde_json::json!({"event":"sound","tick":tick,"id":n,"cause":"treasure_event"}),
            );
            let Audio { output, banks, .. } = &mut *audio;
            if let (Some(output), Ok(Some(r))) = (output.as_ref(), banks.request(n))
                && let Ok(mut mixer) = output.mixer.lock()
            {
                for layer in r.layers {
                    mixer.play(layer, n, r.volume, 1.);
                }
            }
        }
        if !treasure.event_up() {
            game.event(serde_json::json!({"event":"treasure_event_closed","tick":tick}));
        }
        // The HUD is drawn again with the window's step.
        h.updated = true;
        // Another player's room keeps stepping (and counting) under it.
        super::other_players::count_held_tick(&mut game);
        return;
    }
    if game.versus
        && c.open.is_none()
        && game.menu_asks.camp_request.is_none()
        && c.pad.pressed & 0x2 != 0
    {
        game.menu_asks.start_pressed = true;
    }
    if shop_room::tick(c, &mut game, &mut audio, &mut frame, &mut images) {
        return;
    }
    if world_menu_room::tick(c, &mut game, &mut audio) {
        return;
    }
    if save_menu_tick(
        c,
        &mut game,
        &mut audio,
        &mut frame,
        &mut images,
        area.as_deref(),
    ) {
        return;
    }
    // A code mod's page goes with the camp, and the mods hear of a page
    // opened or closed (host API 1.20).
    if c.open.is_none() {
        game.mod_ui.camp.close();
    }
    game.mod_ui.camp.tell();
    let mut sounds = Vec::new();
    let fell = game.sora.player.dead() && super::other_players::lies_on(&game);
    let layout = &c.source.menu.layout;
    // Built now while the camp or journal is open (their frames change what
    // it reads); a closed camp builds it only on the tick it opens.
    let mut inputs = (c.open.is_some() || c.journal.is_some())
        .then(|| camp_inputs(&game, c, hud.as_deref(), area.as_deref(), tick));
    // The menu chain (menu mode 10, FUN_14031aac0): the camp; deciding a
    // journal brings the curtain down over the camp's close; the journal
    // runs; then the camp is rebuilt as the curtain lifts.
    if let Some(menu) = c.open.as_mut() {
        if let Some(under) = c.underneath.as_mut()
            && game.enemy.is_some()
            && let Some(p) = menu.data.panels.members.first_mut()
        {
            let now = Underneath {
                hp: game.sora.vitals.hp,
                mp: game.sora.player.mp.cur,
                ..Underneath::default()
            };
            under.vitals(&now, &mut p.hp, &mut p.mp, [p.max_hp, p.max_mp]);
        }
        // The images loaded so far (FUN_1403018e0's cache).
        menu.pictures.loaded = c
            .picture_sheets
            .iter()
            .filter(|(_, s)| s.is_some())
            .map(|(&id, _)| id)
            .collect();
        let time = game.save.play_frames(tick);
        let t0 = std::time::Instant::now();
        // A code mod's page is open over the camp (host API 1.20): the
        // presses are the mod's, and the camp waits as it is.
        let (pressed, repeat) = if game.mod_ui.camp.open().is_some() {
            (0, 0)
        } else {
            (c.pad.pressed, c.pad.repeat)
        };
        sounds = menu.frame(layout, pressed, repeat, time);
        if let Some(id) = menu.mod_pick.take() {
            game.mod_ui
                .camp
                .pick(usize::from(id.saturating_sub(MOD_ENTRY)));
        }
        if let Some(equipment) = menu.data.items.equipment.first()
            && equipment.weapon != game.sora_record.equipment.weapon
            && let Some(drive) = game.drive.as_mut()
        {
            drive.prefetch_equipped(equipment.weapon);
        }
        if menu_timing() {
            game.event(serde_json::json!({"event":"camp_timing","tick":tick,
                "state":format!("{:?}",menu.state),"sub":menu.substate,
                "pressed":c.pad.pressed,"ms":wall_ms(),"frame_us":t0.elapsed().as_micros() as u64}));
        }
        super::other_players::count_held_tick(&mut game);
        // [Rewrite] Steps on a code mod's settings page: the mod's values
        // change (and are kept), and the page shows them.
        if !menu.data.mod_steps.is_empty() {
            apply_mod_steps(&mut menu.data);
        }
        if crate::mods::code::take_key_captured() {
            menu.data.mod_pages = mod_pages();
        }
        // The settings pages apply as they change; while the overlay is up
        // its pages hold the settings and the camp's copy follows them.
        if let Some(s) = &mut menu.data.settings {
            if overlay_up {
                s.clone_from(&settings.current);
            } else {
                settings.current.clone_from(s);
            }
        }
        // Each equipment change in the open menu, with the totals the
        // Equip screen then shows.
        let shown = menu.data.items.equipment.first().cloned();
        if shown != c.logged_equipment {
            if let Some(e) = &shown {
                let totals = menu.data.equip.totals.first().copied().unwrap_or_default();
                let gg = game.sora_record.gear;
                game.event(serde_json::json!({"event":"menu_equipment","weapon":e.weapon,
                    "forms":e.forms,"armor":e.armor,"accessories":e.accessories,
                    "ap":totals.ap,"strength":totals.strength,"magic":totals.magic,
                    "defense":totals.defense,"resists":totals.resists,
                    "weapon_ability":menu.data.abilities.members.first().map(|m| m.weapon_ability),
                    "tick":tick,"level_base":[c.source.numbers.strength,c.source.numbers.magic,c.source.numbers.defense],
                    "game_gear":[gg.strength,gg.magic,gg.defense]}));
            }
            c.logged_equipment = shown;
        }
        if menu.journal.is_some()
            && c.curtain.is_none()
            && let Some(j) = &c.journal_source
        {
            c.curtain = Some(Curtain::cover(&j.curtain.layout));
        }
        // FUN_140305480 once the curtain holds black.
        if menu.journal.is_some()
            && !menu.closed
            && c.curtain.as_ref().is_some_and(Curtain::covered)
        {
            menu.kill_all();
        }
        // A blow that fells him in another player's fight puts the menu away.
        if fell && !menu.closed {
            menu.journal = None;
            c.curtain = None;
            menu.kill_all();
        }
        if menu.closed {
            settings.save_if_changed();
            // A screen's cursor places are not the player's own menu's.
            if menu.data.duel.is_none() {
                c.memory = menu.memory;
            }
            c.config_flags = menu.data.config_flags;
            game.config_flags = c.config_flags;
            c.stock = menu.data.items.counts.clone();
            let carried = c.underneath.take().map(|under| {
                let now = Underneath::of(&game, &under.stock);
                (under, now)
            });
            if let Some((under, now)) = &carried {
                c.stock = under.stock(now, std::mem::take(&mut c.stock));
            }
            c.seen = menu.data.items.seen.clone();
            c.status_seen = menu.data.status_seen;
            // The obtained-order lists and seen bits stay with each
            // character (a Party swap reorders the camp's pages).
            for (i, a) in menu.data.abilities.members.iter().enumerate() {
                let character = match i {
                    0 => SORA_CHARACTER,
                    _ => menu.data.items.equipment.get(i).map_or(0, |e| e.character),
                };
                if character != 0 {
                    c.ability_marks
                        .insert(character, (a.order.clone(), a.seen.clone()));
                }
            }
            for f in &menu.data.abilities.forms {
                c.form_marks
                    .insert(f.bit, (f.own.order.clone(), f.own.seen.clone()));
            }
            c.shortcuts = menu.data.customize.shortcuts;
            if let Some(e) = menu.data.items.equipment.first() {
                c.equipment = e.clone();
            }
            if let Some((under, now)) = &carried {
                under.slots(now, &mut c.equipment.items, &mut c.stock);
            }
            // The Equip menu's form weapons (FUN_1402fc7c0) and the member's
            // Keyblade: a change replaces the weapon objects.
            let previous_weapon = game.sora_record.equipment.weapon;
            game.sora_record.equipment = c.equipment.clone();
            if let Some(d) = game.drive.as_mut() {
                let mut changed = c.equipment.weapon != previous_weapon;
                for (&f, &id) in c.equipment.form_ids.iter().zip(&c.equipment.forms) {
                    if let Some(r) = d.forms.record_mut(f)
                        && r.keyblade != id
                    {
                        r.keyblade = id;
                        changed |= d.active && d.form == f;
                    }
                }
                if changed {
                    d.keyblades_changed(c.equipment.weapon);
                }
            }
            c.source.weapon_ability = game
                .sora_record
                .ability_source
                .equipment_abilities
                .get(&c.equipment.weapon)
                .copied()
                .unwrap_or(0);
            c.no_charge = menu.data.customize.no_charge;
            if let Some(it) = game.items.as_mut() {
                it.slots = c.equipment.items.clone();
                it.originals = c.equipment.originals.clone();
                it.stock = c.stock.clone();
            }
            if let Some(m) = menu.data.abilities.members.first() {
                c.ability_slots = m.slots.clone();
            }
            // The battle ability record follows the equipped slots;
            // Guard's ability bit gates PTYA 0x0b (FUN_140402750).
            // In a Drive form the form's own slots are linked as well.
            let slots = c.ability_slots.clone();
            drive_room::rebuild_abilities(&mut game, Some(&slots));
            let equipped = serde_json::json!({"event":"equipped_abilities","growth":game.sora.player.abilities.growth,
                "ground_combo":game.sora.player.abilities.ground_combo,"air_combo":game.sora.player.abilities.air_combo,
                "finishers":game.sora.player.abilities.finishers,"combo_boost":game.sora.player.abilities.combo_boost,
                "air_combo_boost":game.sora.player.abilities.air_combo_boost,"reaction_boost":game.sora.player.abilities.reaction_boost});
            game.event(equipped);
            // Owned spell levels (the element items), the shortcut slots
            // and the MP-charge toggles follow the camp.
            game.sora_record.shortcuts = c.shortcuts;
            let shortcuts = game.sora_record.shortcuts;
            if let Some(m) = game.magic.as_mut() {
                for (t, item) in ELEMENT_ITEMS.iter().enumerate() {
                    m.levels[t] = c.stock.get(item).copied().unwrap_or(0);
                }
                m.dont_charge = c.no_charge;
                // FUN_1403f2290 after the levels' rebuild.
                c.shortcuts = m.current_shortcuts(shortcuts);
                game.sora_record.shortcuts = c.shortcuts;
            }
            // The party members' records and HP / MP, by character (a Party
            // swap reorders the camp's pages; the room's party order is
            // not written back).
            let Game {
                party,
                limits: crate::test_room::room_state::Limits { party_limits, .. },
                sora_record: crate::test_room::room_state::SoraRecord { ability_source, .. },
                party_state: crate::test_room::room_state::PartyState { party_reload, .. },
                ..
            } = &mut *game;
            for rt in party.iter_mut() {
                let Some(m) = menu
                    .data
                    .items
                    .equipment
                    .iter()
                    .skip(1)
                    .position(|e| e.character == rt.kind.character)
                    .map(|p| p + 1)
                else {
                    continue;
                };
                if let Some(e) = menu.data.items.equipment.get(m) {
                    write_member(
                        &mut rt.save,
                        e,
                        menu.data.abilities.members.get(m),
                        menu.data.customize.styles.get(m).copied(),
                    );
                    // FUN_1402fc760 → FUN_1403c2100: the record's status
                    // totals follow its equipment.
                    rt.gear = ability_source.gear(e, None);
                    rt.abilities = party_room::member_abilities(ability_source, &rt.save);
                    // A new staff or shield: the member's weapon object.
                    if let Some(src) = party_reload.as_ref() {
                        party_room::start_reweapon(src, party_limits, rt);
                    }
                }
                if let Some(p) = menu.data.panels.members.get(m) {
                    rt.hp = p.hp;
                    let delta = p.mp - rt.mp.cur;
                    if delta != 0 {
                        rt.mp.add(delta);
                    }
                }
            }
            // FUN_14036b460: a Party swap goes into the world's table.
            let world = area.as_deref().map_or(0, |a| a.current.world);
            let order: Vec<u8> = menu.data.items.equipment[1..]
                .iter()
                .map(|e| e.character)
                .collect();
            // The reserve's own record, as the camp left it (FUN_14036b210: its
            // new weapon reloads nothing until it joins).
            if let Some(r) = game.party_state.reserve.as_mut()
                && let Some(m) = menu
                    .data
                    .items
                    .equipment
                    .iter()
                    .skip(1)
                    .position(|e| e.character == r.character)
                    .map(|p| p + 1)
            {
                if let Some(e) = menu.data.items.equipment.get(m) {
                    write_member(
                        &mut r.save,
                        e,
                        menu.data.abilities.members.get(m),
                        menu.data.customize.styles.get(m).copied(),
                    );
                }
                if let Some(p) = menu.data.panels.members.get(m) {
                    r.hp = p.hp;
                    r.mp = p.mp;
                }
            }
            let mut row = game_save::world_party(&game.save.party_table, world);
            let camp = game_save::camp_row(&row, &order);
            // `DAT_140742da4`: 1 for the player's camp, 0 or 2 for an event's,
            // whose following jump rebuilds the field.
            let field_camp = menu.data.party_notice.is_none();
            let leaver = game_save::write_party_order(&mut row, &camp, field_camp);
            if let Some(to) = game.save.party_table.get_mut(world as usize) {
                *to = row;
            }
            // The reserve came out: it replaces the leaver's field object at once
            // and the leaver takes the reserve (FUN_14036b400). With no field
            // object only the bytes changed.
            if let Some(l) = leaver
                && let Some(i) = game
                    .party
                    .iter()
                    .position(|m| game_save::character_type(m.kind.character) == l.party_type)
                && let Some(new) = game.party_state.reserve.take()
            {
                let m = &game.party[i];
                let object = area.as_deref().and_then(|a| {
                    a.current
                        .members
                        .objects
                        .get(l.party_type as usize)
                        .copied()
                });
                game.party_state.reserve = Some(party_room::Reserve {
                    character: m.kind.character,
                    object: object.unwrap_or(0),
                    save: m.save,
                    hp: m.hp,
                    max_hp: m.max_hp,
                    mp: m.mp.cur,
                    max_mp: m.mp.max,
                });
                party_room::start_replace(&mut game, i, new);
            }
            // The field's list keeps its order until the next area: gauges and
            // follow angles read it, not the row (FUN_1401b7f70, FUN_1403c2db0).
            let field: Vec<u8> = game.party.iter().map(|m| m.kind.character).collect();
            game.event(
                serde_json::json!({"event":"party_row","tick":tick,"row":row,"field":field}),
            );
            c.memory_row = Some(row);
            if !game.party.is_empty() {
                let records: Vec<_> = game.party.iter().map(|m| serde_json::json!({
                    "character": m.kind.character, "style": m.save.style,
                    "frequency": m.save.frequency.to_vec(), "items": m.save.items.to_vec(),
                    "originals": m.save.originals.to_vec(),
                    "abilities": m.save.abilities.iter().filter(|&&v| v != 0).copied().collect::<Vec<_>>(),
                    "weapon": m.save.weapon, "hp": m.hp, "mp": m.mp.cur,
                    "gear": [m.gear.strength, m.gear.magic, m.gear.defense],
                    "element": m.abilities.element})).collect();
                game.event(serde_json::json!({"event":"camp_party","tick":tick,"members":records}));
            }
            // Items used in the camp change the room's HP / MP.
            if let Some(sora) = menu.data.panels.members.first() {
                if game.enemy.is_some() {
                    game.sora.vitals.hp = sora.hp;
                }
                if let Some(h) = hud.as_mut() {
                    h.stats.hp = sora.hp;
                }
                // Items used in the camp restore MP through the charge
                // rules (FUN_1403c0890).
                let delta = sora.mp - game.sora.player.mp.cur;
                if delta != 0 {
                    game.sora.player.mp.add(delta);
                }
            }
            let kind = menu.journal;
            c.open = None;
            game.event(serde_json::json!({"event":"camp_close","tick":tick}));
            if let (Some(kind), Some(j)) = (kind, &c.journal_source) {
                // (In a world a mod added the journal opens on that
                // world's page, if it has one.)
                let here = area.as_deref().map_or(0, |a| a.current.world);
                let world = if ::data::worlds::is_made(here) {
                    i32::from(here)
                } else {
                    2
                };
                let data = journal_data(c, j, kind, world, game.tours.journal);
                let (opened, s) = Journal::open(&j.book.layout, data);
                game.event(serde_json::json!({"event":"journal_open","tick":tick,
                    "kind":kind,"state":opened.state}));
                c.journal = Some(opened);
                sounds.extend(s);
            }
        }
    } else if let Some(open) = c.journal.as_mut() {
        let j = c.journal_source.as_ref().expect("journal source");
        // The left stick drives the Characters page's free hand.
        let stick = if game.unattended.autoplay.is_some() {
            [0.; 3]
        } else {
            controller::analog(data.left)
        };
        sounds = open.frame(
            &j.book.layout,
            c.pad.pressed,
            c.pad.repeat,
            c.pad.held,
            stick,
        );
        super::other_players::count_held_tick(&mut game);
        if open.closed || fell {
            (c.seen_chars, c.seen_albums) = open.seen();
            c.seen_limits = open.seen_limits();
            (c.seen_quests, c.seen_minigames) = open.seen_lists();
            c.seen_story = open.seen_story();
            c.seen_synthesis = open.seen_synthesis();
            c.seen_reports = open.seen_reports();
            (c.seen_chests, c.seen_maps) = open.seen_treasures();
            take_journal_puzzles(open, &mut c.stock, &mut c.puzzles);
            c.journal = None;
            game.event(serde_json::json!({"event":"journal_close","tick":tick}));
            if fell {
                c.curtain = None;
            } else if world_menu_room::journal_closed(&mut game) {
                // A world screen's journal: the screen comes back instead
                // of the camp as the curtain lifts.
                if let Some(cur) = c.curtain.as_mut() {
                    cur.uncover(&j.curtain.layout);
                }
            } else {
                // FUN_140304ea0: the camp is rebuilt (its open sound) and
                // the curtain lifts (FUN_14031a690).
                let inputs = inputs
                    .as_mut()
                    .expect("camp inputs while the journal is open");
                let panels = inputs.panels.take().expect("camp panels");
                let (menu, s) = Camp::open(
                    layout,
                    camp_data(c, panels, game.items.as_ref(), &settings, &inputs.side),
                    c.memory,
                );
                c.open = Some(menu);
                c.underneath = Some(Underneath::of(&game, &c.stock));
                sounds.extend(s);
                if let Some(cur) = c.curtain.as_mut() {
                    cur.uncover(&j.curtain.layout);
                }
                game.event(serde_json::json!({"event":"camp_open","tick":tick}));
            }
        }
    } else if c.curtain.is_none()
        && !tutorial_held
        // A member being replaced: the camp's order is read from the field.
        && game.party.iter().all(|m| m.replacing.is_none())
        && (c.pad.pressed & 0x2 != 0
            || std::mem::take(&mut game.menu_asks.camp_open_request)
            || (game.party_state.party_notice.is_some() && game.tick > NOTICE_AFTER))
        && !game.talking
        // (Nor while an area change holds the field: the pad is off.)
        && !super::room_area::field_held(area.as_deref())
        && (!game.versus || game.menu_asks.camp_request.is_some())
        // (Nor while he lies beaten and another player fights on.)
        && !(game.sora.player.dead() && super::other_players::lies_on(&game))
    {
        let notice = if game.tick > NOTICE_AFTER {
            game.party_state.party_notice.take()
        } else {
            None
        };
        // FUN_1403030e0: the party count, the forms held, Pride Lands, the world
        // or the row against the last close zeroes the cursor memory.
        let world = area.as_deref().map_or(0, |a| a.current.world);
        let row = game_save::world_party(&game.save.party_table, world);
        let key = (
            game.party.len(),
            game.drive
                .as_ref()
                .map_or(0, |d| d.forms.owned.iter().filter(|&&o| o).count()),
            world,
        );
        let same_row = c.memory_row.is_none_or(|last| {
            (0..4).all(|k| game_save::party_type(last[k]) == game_save::party_type(row[k]))
        });
        if c.memory_key.is_some_and(|last| last != key) || !same_row {
            c.memory.clear();
        }
        c.memory_key = Some(key);
        let inputs = inputs
            .get_or_insert_with(|| camp_inputs(&game, c, hud.as_deref(), area.as_deref(), tick));
        let panels = inputs.panels.take().expect("camp panels");
        let mut data = camp_data(c, panels, game.items.as_ref(), &settings, &inputs.side);
        if let Some((old, mode)) = notice {
            let objects = area
                .as_deref()
                .map_or(&[][..], |a| &a.current.members.objects);
            data.party_notice = Some(party_room::notice_texts(
                &game, c, objects, world, old, mode,
            ));
        }
        // A screen's request: its entries (the camp's own by id)
        // and its pages on the Config screen, the cursor on its first entry.
        let (menu, s) = if let Some(req) = game.menu_asks.camp_request.take() {
            data.entries = req
                .entries
                .iter()
                .filter_map(|e| match e {
                    extension::CampItem::Own(id) => {
                        data.entries.iter().find(|x| x.id == *id).cloned()
                    }
                    extension::CampItem::New(e) => Some(e.clone()),
                })
                .collect();
            data.duel = Some(req.pages);
            data.settings = None;
            let memory = pause_menu::Memory {
                entry: data.entries.first().map_or(0, |e| e.id),
                config_page: 0,
                config_row: 0,
                ..c.memory
            };
            if req.on_config {
                (Camp::open_on_config(layout, data, memory, 0), Vec::new())
            } else {
                Camp::open(layout, data, memory)
            }
        } else if data.party_notice.is_some() {
            (Camp::open_party_notice(layout, data, c.memory), Vec::new())
        } else {
            // The code mods' own entries (host API 1.20) after the camp's.
            for (i, (label, help)) in game.mod_ui.camp.opening().into_iter().enumerate() {
                data.entries.push(pause_menu::Entry {
                    id: MOD_ENTRY + i as u8,
                    label: pause_menu::encode_text(&label),
                    help: pause_menu::encode_text(&help),
                });
            }
            Camp::open(layout, data, c.memory)
        };
        c.open = Some(menu);
        c.underneath = Some(Underneath::of(&game, &c.stock));
        sounds = s;
        super::other_players::count_held_tick(&mut game);
        game.event(serde_json::json!({"event":"camp_open","tick":tick}));
    }
    load_wanted_picture(c, &mut frame, &mut images);
    load_wanted_notice(c, &mut frame, &mut images);
    load_wanted_journal(c, &mut frame, &mut images);
    if let (Some(cur), Some(j)) = (c.curtain.as_mut(), c.journal_source.as_ref()) {
        cur.update(&j.curtain.layout);
        if cur.dead {
            c.curtain = None;
        }
    }
    for n in sounds {
        game.event(serde_json::json!({"event":"sound","tick":tick,"id":n,"cause":"camp"}));
        let Audio { output, banks, .. } = &mut *audio;
        if let (Some(output), Ok(Some(r))) = (output.as_ref(), banks.request(n))
            && let Ok(mut mixer) = output.mixer.lock()
        {
            for layer in r.layers {
                mixer.play(layer, n, r.volume, 1.);
            }
        }
    }
    // A new text language: the menus reload in it and the camp comes back
    // on Config with its state.
    if settings.language_pending() && c.open.is_some() {
        match settings.switch_language(c, hud.as_deref_mut(), &mut frame, &mut images) {
            Ok(()) => {
                let mut old = c.open.take().expect("camp open");
                old.commit_config();
                let inputs = inputs.as_mut().expect("camp inputs while the camp is open");
                let panels = inputs.panels_again.take().expect("camp panels");
                let mut data = camp_data(c, panels, game.items.as_ref(), &settings, &inputs.side);
                let o = &old.data;
                data.config_flags = o.config_flags;
                data.items.counts.clone_from(&o.items.counts);
                data.items.seen.clone_from(&o.items.seen);
                data.items.equipment.clone_from(&o.items.equipment);
                data.customize.shortcuts = o.customize.shortcuts;
                data.customize.no_charge = o.customize.no_charge;
                data.customize.styles.clone_from(&o.customize.styles);
                data.abilities.members.clone_from(&o.abilities.members);
                data.notice.flags.clone_from(&o.notice.flags);
                for (m, was) in data.panels.members.iter_mut().zip(&o.panels.members) {
                    m.hp = was.hp;
                    m.mp = was.mp;
                }
                let row = old.config_cursor();
                c.open = Some(Camp::open_on_config(
                    &c.source.menu.layout,
                    data,
                    old.memory,
                    row,
                ));
                settings.save_if_changed();
                game.event(serde_json::json!({"event":"language","tick":tick,
                    "language":settings.current.language}));
            }
            Err(e) => {
                eprintln!("Text language not changed: {e}");
                settings.keep_loaded_language();
                if let Some(s) = c.open.as_mut().and_then(|m| m.data.settings.as_mut()) {
                    s.language.clone_from(&settings.current.language);
                }
            }
        }
    }
}

/// What the camp shows that the room holds: the panels' members and
/// numbers (twice: one for a language switch's rebuild) and the side data
/// (party, forms, status). Built while the camp or journal is open, and on
/// the tick the camp opens; it reads nothing the closed camp's tick changes.
struct CampInputs {
    panels: Option<pause_menu::Panels>,
    panels_again: Option<pause_menu::Panels>,
    side: CampSide,
}

fn camp_inputs(
    game: &Game,
    c: &CampRes,
    hud: Option<&Hud>,
    area: Option<&AreaRes>,
    tick: u64,
) -> CampInputs {
    // The room's HP/MP; the munny, level and clock as a save holds them.
    let (hp, max_hp, mp, max_mp) = match (&game.enemy, &hud) {
        (Some(_), Some(_)) => (
            game.sora.vitals.hp,
            game.sora.vitals.target.max_hp,
            game.sora.player.mp.cur,
            game.sora.player.mp.max,
        ),
        (None, Some(h)) => (
            h.stats.hp,
            h.stats.max_hp,
            game.sora.player.mp.cur,
            game.sora.player.mp.max,
        ),
        _ => (1, 1, 0, 1),
    };
    // The party list (FUN_1402fc360): Sora, then the members in the row's
    // order, which a swap changes at once while the field keeps its own until
    // the next area (FUN_14036b460) — also one a Drive form holds out of the
    // field [I: the camp's MENU_FRIEND objects stand for them].
    let party_row =
        game_save::world_party(&game.save.party_table, area.map_or(0, |a| a.current.world));
    let by_row = game_save::party_order(
        &party_row,
        &game
            .party
            .iter()
            .map(|m| m.kind.character)
            .collect::<Vec<_>>(),
    );
    let mut party_models: Vec<usize> = std::iter::once(0)
        .chain(by_row.iter().map(|&i| i + 1))
        .collect();
    let mut party: Vec<CampMember> = by_row
        .iter()
        .map(|&i| &game.party[i])
        .map(|m| CampMember {
            character: m.kind.character,
            hp: m.hp,
            max_hp: m.max_hp,
            mp: m.mp.cur,
            max_mp: m.mp.max,
            save: m.save,
        })
        .collect();
    // The party list holds the row's fourth too (FUN_1402fc360); its model is
    // the member after the two in the field.
    if let Some(r) = &game.party_state.reserve {
        party.push(CampMember {
            character: r.character,
            hp: r.hp,
            max_hp: r.max_hp,
            mp: r.mp,
            max_mp: r.max_mp,
            save: r.save,
        });
        party_models.push(3);
    }
    let panels = pause_menu::Panels {
        munny: game.enemy.as_ref().map_or(0, |rt| rt.munny),
        time_frames: game.save.play_frames(tick),
        members: std::iter::once(pause_menu::Member {
            name: c.source.name.clone(),
            level: i32::from(game.sora.vitals.level),
            hp,
            max_hp,
            mp,
            max_mp,
        })
        .chain(party.iter().map(|m| pause_menu::Member {
            name: party_source(c, m.character).map_or_else(Vec::new, |s| s.name.clone()),
            level: i32::from(m.save.level),
            hp: m.hp,
            max_hp: m.max_hp,
            mp: m.mp,
            max_mp: m.max_mp,
        }))
        .collect(),
        labels: c.source.labels.clone(),
    };
    let panels_again = panels.clone();
    // Status values are built when the camp opens (FUN_140354340).
    let gear = game.sora_record.gear;
    let form_weapon = game.form_weapon();
    // Equip's form rows: the owned Valor, Master and Final Forms and the
    // Keyblade each holds (FUN_1402fc630).
    let form_slots: Vec<(u8, u16)> = game
        .drive
        .as_ref()
        .map(|d| {
            [
                player::forms::VALOR,
                player::forms::MASTER,
                player::forms::FINAL,
            ]
            .into_iter()
            .filter(|&f| d.forms.owned[f as usize])
            .map(|f| (f, d.forms.record(f).map_or(0, |r| r.keyblade)))
            .collect()
        })
        .unwrap_or_default();
    let side = CampSide {
        party_models,
        gear,
        form_slots,
        ability_forms: status_forms::ability_forms(game, c, area.map_or(0, |a| a.current.world)),
        form_weapon,
        hp,
        max_hp,
        mp,
        max_mp,
        party,
        journal_tour: game.tours.journal,
        status: status_forms::numbers(game, c, area.map_or(0, |a| a.current.world)),
        spells: game
            .magic
            .as_ref()
            .map(magic_room::MagicRt::spell_commands)
            .unwrap_or_default(),
        shortcuts: Some(game.magic.as_ref().map_or(game.sora_record.shortcuts, |m| {
            m.current_shortcuts(game.sora_record.shortcuts)
        })),
        party_locked: {
            let world = area.map_or(0, |a| a.current.world);
            let row = game_save::world_party(&game.save.party_table, world);
            let absent: Vec<u8> = game
                .party
                .iter()
                .filter(|m| m.stored)
                .map(|m| game_save::character_type(m.kind.character))
                .collect();
            (0..4)
                .map(|k| game_save::party_locked(&row, k, &absent))
                .collect()
        },
    };
    CampInputs {
        panels: Some(panels),
        panels_again: Some(panels_again),
        side,
    }
}

/// What the field (or the world map) lends the camp: the equipment's
/// totals, the owned forms with their Keyblades and abilities, the form
/// weapon, Sora's HP and MP and the party members.
pub struct CampSide {
    pub gear: player::equipment_stats::Totals,
    pub form_slots: Vec<(u8, u16)>,
    pub ability_forms: Vec<pause_menu::abilities::FormAbilities>,
    pub form_weapon: Option<u16>,
    pub hp: i32,
    pub max_hp: i32,
    pub mp: i32,
    pub max_mp: i32,
    pub party: Vec<CampMember>,
    /// The journal tour's extras count toward the Journal badge.
    pub journal_tour: bool,
    /// Party slots that cannot be picked (FUN_1403e37c0).
    pub party_locked: Vec<bool>,
    /// Which member's model each card shows: the actor of its row's slot.
    pub party_models: Vec<usize>,
    /// The Status list's forms and Summons.
    pub status: status_forms::Numbers,
    /// Each owned spell's current command and its name, by element item
    /// (`MagicRt::spell_commands`): what Customize offers and stores.
    pub spells: Vec<(u16, u16, Vec<u8>)>,
    /// The field's shortcut slots at their spells' current tiers; none
    /// keeps the camp's own.
    pub shortcuts: Option<[u16; 4]>,
}

pub fn party_source(c: &CampRes, character: u8) -> Option<&PartyCampSource> {
    c.source.party.iter().find(|s| s.character == character)
}

/// A party member's camp pages: its equipment (Equip, Items, Customize),
/// abilities with frequencies, level base, totals and Status row (bit
/// `bit`) — FUN_140354340 and FUN_1403c1d90 for a member record.
pub fn member_pages(
    c: &CampRes,
    m: &CampMember,
    bit: u8,
    exp: u32,
) -> (
    pause_menu::items::Equipment,
    pause_menu::abilities::MemberAbilities,
    player::equipment_stats::Totals,
    pause_menu::equip::Totals,
    pause_menu::StatusEntry,
) {
    let s = &m.save;
    let source = party_source(c, m.character);
    let take = |v: &[u16; 8], n: u8| v[..usize::from(n.min(8))].to_vec();
    let equipment = pause_menu::items::Equipment {
        character: m.character,
        weapon: s.weapon,
        armor: take(&s.armor, s.armor_slots),
        accessories: take(&s.accessories, s.accessory_slots),
        items: take(&s.items, s.item_slots),
        originals: take(&s.originals, s.item_slots),
        ..Default::default()
    };
    let level = source.and_then(|p| p.levels.get(usize::from(s.level.max(1)) - 1));
    let [ap, strength, magic, defense] = s.bonus.map(u16::from);
    let base = player::equipment_stats::Totals::start(
        level.map_or(0, |l| u16::from(l.strength)) + strength,
        level.map_or(0, |l| u16::from(l.magic)) + magic,
        level.map_or(0, |l| u16::from(l.defense)) + defense,
        level.map_or(0, |l| u16::from(l.ap)) + ap,
    );
    let (totals, weapon_ability) = pause_menu::equip::gear_totals(
        &c.source.items.table,
        &c.source.equip_stats,
        base,
        &equipment,
        None,
    );
    let abilities = with_marks(
        c,
        m.character,
        pause_menu::abilities::MemberAbilities {
            slots: s.abilities.to_vec(),
            ap_max: totals.ap,
            weapon_ability,
            frequency: s.frequency.to_vec(),
            ..Default::default()
        },
    );
    let used = pause_menu::abilities::used(&pause_menu::abilities::entries(
        &c.source.items.table,
        &abilities,
    ));
    // The EXP is the party's one total (FUN_1403a14b0 for what is left).
    let value = |b: usize| -> String {
        match b {
            0 => format!("{}", s.level),
            1 => format!("{exp}"),
            2 => match s.level {
                99.. => "0".into(),
                _ => format!("{}", level.map_or(0, |l| l.exp.saturating_sub(exp))),
            },
            3 => format!("{}/{}", m.hp, m.max_hp),
            4 => format!("{}/{}", m.mp, m.max_mp),
            5 => format!("{used}/{}", totals.ap),
            10 => format!("{}", totals.strength),
            11 => format!("{}", totals.magic),
            12 => format!("{}", totals.defense),
            13..=16 => format!("{}%", 100 - i32::from(totals.resists[b - 13])),
            _ => String::new(),
        }
    };
    let mut stats = vec![None; 20];
    for (b, label, help, style) in &c.source.stats {
        if PARTY_STATS >> b & 1 != 0 {
            stats[*b] = Some(pause_menu::Stat {
                label: label.clone(),
                help: help.clone(),
                style: *style,
                value: pause_menu::encode_number(&value(*b)),
            });
        }
    }
    let status = pause_menu::StatusEntry {
        bit,
        label: source.map_or_else(Vec::new, |p| p.name.clone()),
        help: source.map_or_else(Vec::new, |p| p.help.clone()),
        stats,
    };
    (equipment, abilities, base, totals, status)
}

/// The camp's changes to a party member's record: equipment, item slots and
/// auto-reload, abilities, frequencies, battle style, HP and MP.
pub fn write_member(
    save: &mut player::party_members::Save,
    e: &pause_menu::items::Equipment,
    a: Option<&pause_menu::abilities::MemberAbilities>,
    style: Option<u8>,
) {
    let put = |dst: &mut [u16; 8], src: &[u16]| {
        for (k, d) in dst.iter_mut().enumerate() {
            *d = src.get(k).copied().unwrap_or(0);
        }
    };
    save.weapon = e.weapon;
    put(&mut save.armor, &e.armor);
    put(&mut save.accessories, &e.accessories);
    put(&mut save.items, &e.items);
    put(&mut save.originals, &e.originals);
    if let Some(a) = a {
        for (d, &s) in save.abilities.iter_mut().zip(&a.slots) {
            *d = s;
        }
        for (d, &f) in save.frequency.iter_mut().zip(&a.frequency) {
            *d = f;
        }
    }
    if let Some(s) = style {
        save.style = s;
    }
}

/// The camp's data when it opens (FUN_140354340 and the pages' sources):
/// the room's camp state, the panels and what the field (or the world map)
/// lends it.
pub fn camp_data(
    c: &CampRes,
    panels: pause_menu::Panels,
    battle_items: Option<&item_room::ItemRt>,
    settings: &settings_room::SettingsRes,
    side: &CampSide,
) -> pause_menu::Data {
    let CampSide {
        party_locked: _,
        party_models: _,
        status: status_numbers,
        gear,
        form_slots,
        ability_forms,
        form_weapon,
        hp,
        max_hp,
        mp,
        max_mp,
        party,
        journal_tour,
        spells,
        shortcuts,
    } = side;
    let (gear, hp, max_hp, mp, max_mp) = (*gear, *hp, *max_hp, *mp, *max_mp);
    // FUN_1403c41c0: a spell item's command is its spell's current tier
    // (the item record holds none), named by that command.
    let mut item_source = c.source.items.clone();
    for r in &mut item_source.table {
        if let Some((_, command, name)) = spells.iter().find(|s| s.0 == r.id) {
            r.command = *command;
            r.command_name.clone_from(name);
        }
    }
    // The battle's item slots and stock are the live ones.
    let mut equipment = c.equipment.clone();
    equipment.form_ids = form_slots.iter().map(|s| s.0).collect();
    equipment.forms = form_slots.iter().map(|s| s.1).collect();
    let mut counts = c.stock.clone();
    if let Some(it) = battle_items {
        equipment.items = it.slots.clone();
        equipment.originals = it.originals.clone();
        counts = it.stock.clone();
    }
    // The camp's "new" bits (FUN_140369520): what the stock holds now
    // that the save has not marked seen. The room's starting stock
    // never shows NEW! [I: the new-game save's seen bits are not
    // decoded].
    let new_items = pause_menu::items::new_items(&counts, &c.seen, &c.starting);
    // Level and record numbers plus what the equipment adds (stats
    // +0x188..+0x18e, resists +0x1a8..).
    let mut n = c.source.numbers;
    n.strength += i32::from(gear.strength);
    n.magic += i32::from(gear.magic);
    n.defense += i32::from(gear.defense);
    n.ap += i32::from(gear.ap);
    let sora_abilities = with_marks(
        c,
        SORA_CHARACTER,
        pause_menu::abilities::MemberAbilities {
            slots: c.ability_slots.clone(),
            ap_max: n.ap,
            weapon_ability: c.source.weapon_ability,
            ..Default::default()
        },
    );
    let ap_used = pause_menu::abilities::used(&pause_menu::abilities::entries(
        &c.source.items.table,
        &sora_abilities,
    ));
    let value = |bit: usize| -> String {
        match bit {
            0 => format!("{}", n.level),
            1 => format!("{}", status_numbers.exp),
            7 => format!("{}", status_numbers.bonus_levels),
            2 => format!("{}", n.next_exp),
            3 => format!("{hp}/{max_hp}"),
            4 => format!("{mp}/{max_mp}"),
            5 => format!("{ap_used}/{}", n.ap),
            10 => format!("{}", n.strength),
            11 => format!("{}", n.magic),
            12 => format!("{}", n.defense),
            13..=16 => format!("{}%", 100 - i32::from(gear.resist[bit - 12])),
            _ => "0%".into(),
        }
    };
    let mut stats = vec![None; 20];
    for (bit, label, help, style) in &c.source.stats {
        stats[*bit] = Some(pause_menu::Stat {
            label: label.clone(),
            help: help.clone(),
            style: *style,
            value: pause_menu::encode_number(&value(*bit)),
        });
    }
    status_forms::sora_rows(&c.source.status_texts, status_numbers, &mut stats);
    // The party members after Sora (status bits 7.., party order).
    let pages: Vec<_> = party
        .iter()
        .enumerate()
        .map(|(k, m)| member_pages(c, m, 7 + k as u8, status_numbers.exp))
        .collect();
    let mut status = vec![pause_menu::StatusEntry {
        bit: 0,
        label: c.source.name.clone(),
        help: c.source.help.clone(),
        stats,
    }];
    status.extend(status_forms::entries(
        &c.source.status_texts,
        status_numbers,
    ));
    let mut equipments = vec![equipment];
    let mut ability_members = vec![sora_abilities.clone()];
    let sora_totals = pause_menu::equip::Totals {
        ap: n.ap,
        strength: n.strength,
        magic: n.magic,
        defense: n.defense,
        resists: [
            gear.resist[1],
            gear.resist[2],
            gear.resist[3],
            gear.resist[4],
        ],
    };
    let mut totals = vec![sora_totals];
    let mut bases = vec![player::equipment_stats::Totals::start(
        c.source.numbers.strength as u16,
        c.source.numbers.magic as u16,
        c.source.numbers.defense as u16,
        c.source.numbers.ap as u16,
    )];
    let mut form_weapons = vec![form_weapon.unwrap_or(0)];
    let mut styles = vec![0];
    for ((e, a, base, t, s), m) in pages.into_iter().zip(party) {
        equipments.push(e);
        ability_members.push(a);
        bases.push(base);
        totals.push(t);
        form_weapons.push(0);
        status.push(s);
        styles.push(m.save.style);
    }
    pause_menu::Data {
        entries: c.source.entries.clone(),
        panels,
        status,
        banner: c.source.banner.clone(),
        config: c.source.config.clone(),
        config_flags: c.config_flags,
        game_mode: c.game_mode,
        items: pause_menu::items::ItemsData {
            counts,
            equipment: equipments,
            seen: c.seen.clone(),
            new_items,
            ..item_source
        },
        abilities: pause_menu::abilities::AbilitiesData {
            members: ability_members,
            forms: ability_forms.clone(),
            texts: c.source.abilities.clone(),
        },
        party_help: c.source.party_help.clone(),
        party_locked: side.party_locked.clone(),
        party_models: side.party_models.clone(),
        party_notice: None,
        status_new: status_numbers.new & !c.status_seen,
        status_seen: c.status_seen,
        equip: pause_menu::equip::EquipData {
            stats: c.source.equip_stats.clone(),
            totals,
            bases,
            form_weapons,
            texts: c.source.equip_texts.clone(),
        },
        customize: pause_menu::customize::CustomizeData {
            shortcuts: shortcuts.unwrap_or(c.shortcuts),
            no_charge: c.no_charge,
            styles,
            texts: c.source.customize.clone(),
        },
        picture_sequence: c.source.picture_sequence.clone(),
        notice: pause_menu::notice::NoticeData {
            flags: c
                .journal_source
                .as_ref()
                .map_or_else(Vec::new, |j| j.flags.clone()),
            headings: c.source.notice_headings.clone(),
            page: c.source.notice_page.clone(),
            callouts: c.source.notice_callouts.clone(),
        },
        settings: Some(settings.current.clone()),
        languages: settings.languages.clone(),
        duel: None,
        // FUN_140305dc0: DAT_140beec27 = FUN_140346b30() as the camp
        // starts.
        journal_new: c
            .journal_source
            .as_ref()
            .is_some_and(|j| journal_data(c, j, 1, 2, *journal_tour).any_new()),
        mod_pages: mod_pages(),
        mod_steps: Vec::new(),
    }
}

/// [Rewrite] The running code mods' settings pages, as the Abilities
/// character list's rows.
pub fn mod_pages() -> Vec<pause_menu::ModPage> {
    let mut out = Vec::new();
    for (id, values) in crate::mods::code::settings() {
        let Ok(v) = values.lock() else { continue };
        for (p, page) in v.pages.iter().enumerate() {
            out.push(pause_menu::ModPage {
                mod_id: id.clone(),
                page: p,
                title: page.title.clone(),
                help: page.help.clone(),
                rows: mod_rows(&v, p),
            });
        }
    }
    out
}

fn mod_rows(v: &code_mods::settings::Values, page: usize) -> Vec<pause_menu::ModRow> {
    v.pages[page]
        .options
        .iter()
        .enumerate()
        .map(|(o, opt)| pause_menu::ModRow {
            title: opt.title.clone(),
            value: opt.shown(v.value(page, o).unwrap_or(opt.default)),
        })
        .collect()
}

/// The camp's steps on mod settings rows into the mods' values (each
/// change written to its file), then the pages' rows again.
fn apply_mod_steps(data: &mut pause_menu::Data) {
    let mods = crate::mods::code::settings();
    for (page, row, forward) in std::mem::take(&mut data.mod_steps) {
        let Some(shown) = data.mod_pages.get_mut(page) else {
            continue;
        };
        let Some((_, values)) = mods.iter().find(|(id, _)| *id == shown.mod_id) else {
            continue;
        };
        let Ok(mut v) = values.lock() else { continue };
        if v.kind(shown.page, row) == Some(&code_mods::settings::Kind::Key) {
            // A key option waits for the next press (taken by the field's
            // mod tick, `mods::code::feed_key_capture`).
            crate::mods::code::start_key_capture(&shown.mod_id, shown.page, row);
            shown.rows = mod_rows(&v, shown.page);
            if let Some(r) = shown.rows.get_mut(row) {
                r.value = "Press a key".to_owned();
            }
            continue;
        }
        v.step(shown.page, row, forward);
        shown.rows = mod_rows(&v, shown.page);
    }
}

/// The journal's data when it opens: its tables and the camp's seen marks;
/// `world` is the game world it opens for (DAT_140717008) and `tour` the
/// journal tour's extras.
/// The puzzle fields after the journal; a solved puzzle's item goes to the
/// stock (FUN_1403c3f00).
pub fn take_journal_puzzles(
    open: &Journal,
    stock: &mut std::collections::BTreeMap<u16, u8>,
    puzzles: &mut journal::PuzzleSave,
) {
    let mut save = open.take_puzzles();
    for item in save.rewards.drain(..) {
        let count = stock.entry(item).or_default();
        *count = count.saturating_add(1);
    }
    *puzzles = save;
}

pub fn journal_data(
    c: &CampRes,
    j: &JournalSource,
    kind: u8,
    world: i32,
    tour: bool,
) -> journal::JournalData {
    // The tour's pieces are its own until its first journal has closed.
    let puzzles = if tour && c.puzzles == journal::PuzzleSave::default() {
        journal_tour::puzzles()
    } else {
        c.puzzles.clone()
    };
    let mut data = journal::JournalData {
        kind,
        world,
        worlds: j.worlds.clone(),
        stories: j.stories.clone(),
        flags: {
            let mut f = j.flags.clone();
            f.extend(&c.journal_save.story_flags);
            // The tour shows everything (story flag 0x4837).
            if tour {
                f.extend(journal_tour::STORY_FLAGS);
            }
            f
        },
        // FUN_140339500: a `limi` command's limit used (save+0x3d48,
        // FUN_1403e7c30 / FUN_1403e8150); the others from the same save.
        unlocks: journal::Unlocks {
            limits: tour
                || j.limits.iter().any(|l| {
                    c.journal_save
                        .limit_counts
                        .get(&l.id)
                        .is_some_and(|&n| n > 0)
                }),
            pieces: !puzzles.owned.is_empty(),
            reports: j.reports.iter().any(|r| c.stock.contains_key(&r.item)),
            minigames: c.journal_save.minigames.iter().any(|r| r.0 > 1),
            missions: !c.journal_save.menu_flags.is_empty(),
            synthesis: c.journal_save.synthesis.moogle_seen
                || c.journal_save.synthesis.materials > 0,
        },
        puzzles: j.puzzles.clone(),
        pieces: j.pieces.clone(),
        puzzle: puzzles,
        ipic: j.ipic.clone(),
        texts: j.texts.clone(),
        tops: j.tops.iter().map(|(code, _)| code.clone()).collect(),
        world_icons: !j.world_icons.is_empty(),
        made_icons: c.journal_sheets.made_worlds.clone(),
        chars: j.chars.clone(),
        kills: j
            .char_keys
            .iter()
            .map(|k| c.kills.get(k).copied().unwrap_or(0))
            .collect(),
        file_rows: j
            .char_keys
            .iter()
            .map(|k| {
                j.key_commands.get(k).map_or_else(Vec::new, |rows| {
                    rows.iter()
                        .map(|(name, counter)| {
                            let n = c.command_uses.get(counter).copied().unwrap_or(0);
                            (name.clone(), n)
                        })
                        .collect()
                })
            })
            .collect(),
        diag: j.diag.clone(),
        albums: j.albums.clone(),
        reports: j.reports.clone(),
        seen_reports: c.seen_reports.clone(),
        seen_chests: c.seen_chests.clone(),
        seen_maps: c.seen_maps.clone(),
        treasures: j.treasures.clone(),
        item_names: j.item_names.clone(),
        opened_bits: {
            let mut b = j.opened_bits.clone();
            b.extend(&c.journal_save.opened_bits);
            b
        },
        owned_items: {
            let mut o = j.owned_items.clone();
            o.extend(c.stock.keys());
            o
        },
        seen_chars: c.seen_chars.clone(),
        seen_albums: c.seen_albums.clone(),
        // FUN_140339500 reads each `limi` command's limit in save+0x3d48.
        limit_counts: (0..j.limits.len())
            .map(|i| {
                if tour {
                    journal_tour::LIMIT_COUNTS.get(i).copied().unwrap_or(0)
                } else {
                    c.journal_save
                        .limit_counts
                        .get(&j.limits[i].id)
                        .copied()
                        .unwrap_or(0)
                }
            })
            .collect(),
        limits: j.limits.clone(),
        seen_limits: c.seen_limits.clone(),
        quests: j.quests.clone(),
        minigames: j.minigames.clone(),
        minigame_records: if tour {
            journal_tour::minigame_records()
        } else {
            c.journal_save.minigames.clone()
        },
        menu_flags: c.journal_save.menu_flags.clone(),
        seen_quests: c.seen_quests.clone(),
        seen_minigames: c.seen_minigames.clone(),
        seen_story: c.seen_story.clone(),
        // The tour gives the Moogle and some finds.
        synthesis: if tour {
            journal_tour::SYNTHESIS
        } else {
            c.journal_save.synthesis
        },
        moogle_names: j.moogle_names.clone(),
        seen_synthesis: c.seen_synthesis.clone(),
    };
    made_journal_worlds(&mut data);
    data
}

/// A story flag that is always set: what lists a made world's page.
const MADE_WORLD_FLAG: u16 = 0xfffe;

/// How many letters a line of a made world's journal text holds.
const MADE_JOURNAL_LINE: usize = 36;

/// The worlds mods added, as the journal's own tables would hold them: a
/// `worl` row for each (its chests are listed under its name), and for a
/// world with a page (`data::worlds::Journal`) the flag that lists it and a
/// `stor` row with its text. Their messages take ids the journal's texts do
/// not use.
fn made_journal_worlds(data: &mut journal::JournalData) {
    use ::data::journal_table::{Story, World};
    let mut next = 0xff00u16;
    let mut text = |data: &mut journal::JournalData, words: &str, wrap: Option<usize>| -> u16 {
        let lines = match wrap {
            Some(most) => wrap_words(words, most),
            None => words.to_owned(),
        };
        let mut bytes = ::data::message_write::encode_text(&lines).unwrap_or_default();
        if bytes.last() == Some(&0) {
            bytes.pop();
        }
        while data.texts.contains_key(&next) {
            next -= 1;
        }
        data.texts.insert(next, bytes);
        next
    };
    let mut any = false;
    for m in ::data::worlds::all_made() {
        let world = ::data::journal_table::journal_world(m.index);
        if world < 0 {
            continue;
        }
        let name = text(data, &m.name, None);
        data.worlds.push(World {
            world,
            code: String::new(),
            names: [name; 2],
            alt_names: [name; 2],
            unlock: if m.journal.is_some() {
                MADE_WORLD_FLAG
            } else {
                0xffff
            },
            alt_flag: 0xffff,
        });
        if let Some(page) = &m.journal {
            any = true;
            let summary = text(data, &page.text, Some(MADE_JOURNAL_LINE));
            let objective = match &page.objective {
                Some(o) => text(data, o, Some(MADE_JOURNAL_LINE)),
                None => journal::NO_STORY,
            };
            data.stories.push(Story {
                world,
                summary,
                objective,
                entry: summary,
                flag: MADE_WORLD_FLAG,
            });
        }
    }
    if any {
        data.flags.push(MADE_WORLD_FLAG);
    }
}

/// `words` broken into lines of `most` letters at most, at spaces; its own
/// line breaks kept.
fn wrap_words(words: &str, most: usize) -> String {
    let mut out: Vec<String> = Vec::new();
    for own in words.lines() {
        let mut line = String::new();
        for word in own.split_whitespace() {
            if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > most {
                out.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        out.push(line);
    }
    out.join("\n")
}

/// The save point's file menu (FUN_1403a8b10 case 0x37 → FUN_1402e78e0):
/// opened when Save is chosen, then fed the camp's pad until it closes.
/// Returns true while it holds the pad.
pub fn save_menu_tick(
    c: &mut CampRes,
    game: &mut Game,
    audio: &mut Audio,
    frame: &mut Ui2dFrame,
    images: &mut Assets<Image>,
    area: Option<&AreaRes>,
) -> bool {
    let tick = game.tick;
    let mut sounds = Vec::new();
    if std::mem::take(&mut game.menu_asks.save_menu_wanted) && !c.menu_up() {
        let world_map = game_save::at_world_point(game, area);
        if c.files.is_none()
            && let Some(source) = c.picture_source.clone()
        {
            // Unattended runs save into generated files kept in memory,
            // or into the test folder's container when one is named
            // (`save_files::SAVE_DIR`), as the title's Load reads it.
            let backend = if game.unattended.autoplay.is_some() {
                crate::save_files::unattended_backend(&c.steam_root)
            } else {
                crate::save_files::FileBackend::open(&crate::launcher::data_dir(), &c.steam_root)
            };
            let sys = &c.source.sys;
            match backend.and_then(|b| {
                crate::save_files::Files::load(
                    &source,
                    (&sys.index, sys.ordinal, sys.name_hash),
                    b,
                    usize::from(world_map),
                )
            }) {
                Ok(mut f) => {
                    let own = f.made_icon_pictures();
                    for k in 0..f.menu.image_sizes.len() {
                        if let Some(t) = f.menu.replacements[k].take() {
                            f.sheets
                                .push(frame.add_sheet(images, t.rgba, t.size, t.texel_scale));
                        }
                    }
                    // (Made worlds' own card icons, after the menu's pictures.)
                    for (world, origin, picture, scale) in own {
                        let sheet = f.sheets.len();
                        f.sheets
                            .push(frame.add_sheet(images, picture.rgba, picture.size, scale));
                        f.made_icons.push(visual::file_menu::MadeIcon {
                            world,
                            sheet,
                            origin,
                        });
                    }
                    c.files = Some(f);
                }
                Err(e) => {
                    game.event(
                        serde_json::json!({"event":"file_menu_unavailable","tick":tick,
                        "error":e.to_string()}),
                    );
                }
            }
        }
        let snapshot = game_save::capture(game, c, area);
        if let (Some(f), Some(source)) = (&mut c.files, &c.picture_source)
            && let Err(e) = f.select_point_layout(source, world_map)
        {
            game.event(
                serde_json::json!({"event":"file_layout_unavailable","tick":tick,
                "error":e.to_string()}),
            );
        }
        if world_map {
            game_save::world_map_ahead(game, c, area);
        }
        if let Some(f) = c.files.as_mut() {
            f.backend.set_snapshot(snapshot);
            f.backend.refresh();
            let menu = save::menu::Menu::new(
                save::menu::Kind::SavePoint { world_map },
                &f.backend,
                f.last_slot,
            );
            f.ui = Some(visual::file_menu::FileMenu::new(
                menu,
                f.texts.clone(),
                &f.menu.layout,
                c.source.font.widths.clone(),
            ));
            // The menu asks for its open sound (se000 #11) itself.
            game.event(serde_json::json!({"event":"file_menu_open","tick":tick}));
        }
    }
    let Some(f) = c.files.as_mut() else {
        return false;
    };
    let Some(ui) = f.ui.as_mut() else {
        return false;
    };
    let pressed = crate::save_files::inputs(c.pad.pressed, c.pad.repeat);
    let layout = &f.menu.layout;
    let mut to_world_map = false;
    for e in ui.frame(layout, &mut f.backend, &pressed) {
        match e {
            save::menu::Event::Sound(n) => sounds.push(n as u32),
            save::menu::Event::JumpToWorldMap => {
                to_world_map = true;
                ui.close(layout);
            }
            save::menu::Event::Saved { slot } => {
                f.last_slot = Some(slot);
                game.menu_asks.files_saved += 1;
                if let Some(path) = &game.save.dump {
                    use save::menu::Backend;
                    if let Err(e) = std::fs::write(path, f.backend.capture().bytes()) {
                        eprintln!("Save dump rejected: {e}");
                    }
                }
                game.event(serde_json::json!({"event":"file_saved","tick":tick,"slot":slot}));
            }
            save::menu::Event::Closed => ui.close(layout),
            // FUN_140154dd0(0): the room closes and the launcher starts the
            // title.
            save::menu::Event::ReturnToTitle => {
                if !crate::host::handoff("Title") {
                    crate::load_timer::trace("handoff room Title");
                    println!("kh2fm-handoff Title");
                }
                game.limits.limit = Some(tick);
                ui.close(layout);
            }
            other => {
                game.event(serde_json::json!({"event":"file_menu","tick":tick,
                    "what":format!("{other:?}")}));
                ui.close(layout);
            }
        }
    }
    if ui.is_finished() {
        f.ui = None;
        game.event(serde_json::json!({"event":"file_menu_closed","tick":tick}));
    }
    if to_world_map {
        game_save::jump_to_world_map(game, c, area);
    }
    super::other_players::count_held_tick(game);
    for n in sounds {
        game.event(serde_json::json!({"event":"sound","tick":tick,"id":n,"cause":"file menu"}));
        let Audio { output, banks, .. } = audio;
        if let (Some(output), Ok(Some(r))) = (output.as_ref(), banks.request(n))
            && let Ok(mut mixer) = output.mixer.lock()
        {
            for layer in r.layers {
                mixer.play(layer, n, r.volume, 1.);
            }
        }
    }
    true
}

/// The camp over the frozen field (the field HUD is hidden meanwhile
/// [inferred]), the curtain (0x7554) over it, the journal (0x7557 up) over
/// that.
/// `KH2RW_MENU_TIMING` set: every camp tick logs a `camp_timing` record
/// (state, substate, buttons, wall-clock ms and the menu's own cost), for
/// timing screen changes. Off by default: logs stay free of wall time.
pub fn menu_timing() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| visual::env::is_set("KH2RW_MENU_TIMING"))
}

/// Milliseconds since the first call.
pub fn wall_ms() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_secs_f64()
        * 1000.
}

pub fn camp_present(
    camp: Option<ResMut<CampRes>>,
    model: Option<Res<MenuModel>>,
    mut frame: ResMut<Ui2dFrame>,
) {
    let Some(mut c) = camp else { return };
    let c = &mut *c;
    let font = field_command_menu::Font {
        widths: &c.source.font.widths,
        // The keyboard or mouse was last used: key caps (pad 0).
        pad: c.glyph as u8,
    };
    if let Some(f) = &c.files
        && let Some(ui) = &f.ui
    {
        let d = ui.draw_made(&f.menu, &font, &f.made_icons);
        for (image, quads) in d.art {
            if let Some(&sheet) = f.sheets.get(image) {
                frame.push_menu(sheet, quads);
            }
        }
        for (sheet, quads) in d.sheets {
            let slot = match sheet {
                visual::sprite_player::Sheet::Art(image) => f.sheets.get(image).copied(),
                visual::sprite_player::Sheet::Font => Some(c.font_sheet),
                visual::sprite_player::Sheet::Icon => Some(c.icon_sheet),
            };
            if let Some(slot) = slot {
                frame.draws.push((slot, quads));
            }
        }
    }
    shop_room::present(c, &mut frame, &font);
    world_menu_room::present(c, &mut frame, &font);
    if let Some(menu) = c.open.as_mut() {
        let art = c.art[c.glyph].or(c.art[0]).expect("camp art");
        for (sheet, mut quads) in menu.draw(&c.source.menu.layout, &font) {
            let slot = match sheet {
                pause_menu::Sheet::Art => art,
                pause_menu::Sheet::Font => c.font_sheet,
                pause_menu::Sheet::Icon => c.icon_sheet,
                // Sora's target, or the member's (MENU_FRIEND_n).
                pause_menu::Sheet::Model(i) => {
                    let sheet = model.as_ref().and_then(|m| match i {
                        0 => Some(m.sheet),
                        _ => m.friends.get(i - 1)?.as_ref().map(|f| f.sheet),
                    });
                    let Some(sheet) = sheet else {
                        continue;
                    };
                    // (The target follows the picture's size.)
                    let [w, h] = frame.sheets[sheet].size;
                    for q in &mut quads {
                        q.uv = [0, 0, w as i32, h as i32];
                    }
                    sheet
                }
                pause_menu::Sheet::Picture(id) => {
                    let Some(&Some(s)) = c.picture_sheets.get(&id) else {
                        continue;
                    };
                    s
                }
                pause_menu::Sheet::Notice(name) => {
                    let Some(&s) = c.notice_sheets.get(&name) else {
                        continue;
                    };
                    s
                }
            };
            frame.push_menu(slot, quads);
        }
    }
    let Some(j) = &c.journal_source else { return };
    let s = &c.journal_sheets;
    if let Some(cur) = &c.curtain {
        frame.draws.push((s.curtain, cur.quads(&j.curtain.layout)));
    }
    if let Some(open) = &c.journal {
        let top = open.top.as_ref().and_then(|code| s.tops.get(code));
        for (sheet, quads) in open.draw(&j.book.layout, &font) {
            let slot = match sheet {
                journal::Sheet::Art => Some(s.book),
                journal::Sheet::Font => Some(c.font_sheet),
                journal::Sheet::Icon => Some(c.icon_sheet),
                journal::Sheet::World(i) => s.worlds.get(i).copied(),
                journal::Sheet::Top(i) => top.and_then(|t| t.get(i).copied()),
                journal::Sheet::Face(k, i) => {
                    s.faces.get(&k).and_then(|v| v.get(i as usize).copied())
                }
                journal::Sheet::Photo(r) => s.photos.get(&r).copied(),
                journal::Sheet::Puzzle(r) => s.puzzles.get(&r).copied(),
                journal::Sheet::Picture(i) => c.picture_sheets.get(&i).copied().flatten(),
                journal::Sheet::Model => s.model,
            };
            if let Some(slot) = slot {
                frame.draws.push((slot, quads));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Underneath;

    fn at(hp: i32, mp: i32, munny: u32, stock: &[(u16, u8)]) -> Underneath {
        Underneath {
            hp,
            mp,
            munny,
            stock: stock.iter().copied().collect(),
            slots: Vec::new(),
        }
    }

    /// Under an open menu the field goes on for another player: its blows and
    /// finds stay when the menu's copy is written back.
    #[test]
    fn the_field_under_a_menu_is_kept() {
        let mut under = at(80, 40, 100, &[(1, 2), (5, 98)]);
        // The menu healed 20 of his 80; a blow took 30, and MP came in.
        let (mut hp, mut mp) = (100, 40);
        under.vitals(&at(50, 60, 0, &[]), &mut hp, &mut mp, [100, 50]);
        assert_eq!((hp, mp), (70, 50));
        // Nothing new: the copy is the menu's to change.
        hp = 90;
        under.vitals(&at(50, 60, 0, &[]), &mut hp, &mut mp, [100, 50]);
        assert_eq!((hp, mp), (90, 50));
        // A blow that fells him leaves nothing of the menu's heal.
        under.vitals(&at(0, 60, 0, &[]), &mut hp, &mut mp, [100, 50]);
        assert_eq!(hp, 0);
        // One of item 1 used in the menu; one of it, three of item 5 and a
        // new one found meanwhile, and 30 munny.
        let now = at(0, 0, 130, &[(1, 3), (5, 101), (9, 1)]);
        let menu = [(1, 1), (5, 98)].into_iter().collect();
        let stock = under.stock(&now, menu);
        assert_eq!(
            stock.into_iter().collect::<Vec<_>>(),
            [(1, 2), (5, 99), (9, 1)]
        );
        assert_eq!(under.munny(&now, 60), 90);
        // Drawn from the stock by an item slot meanwhile.
        let menu = [(1, 2), (5, 98)].into_iter().collect();
        let stock = under.stock(&at(0, 0, 100, &[(1, 1), (5, 98)]), menu);
        assert_eq!(stock.into_iter().collect::<Vec<_>>(), [(1, 1), (5, 98)]);
    }

    /// An item used and one found under the menu, whatever it did to the slots.
    #[test]
    fn the_item_slots_under_a_menu_are_kept() {
        let with = |slots: &[u16]| Underneath {
            slots: slots.to_vec(),
            ..Underneath::default()
        };
        let (under, now) = (with(&[1, 2, 0, 0]), with(&[0, 2, 7, 8]));
        // The menu moved item 1 to the third slot and left the first empty.
        let (mut menu, mut stock) = (vec![0, 2, 1, 0], Default::default());
        under.slots(&now, &mut menu, &mut stock);
        assert_eq!(menu, [0, 2, 7, 8]);
        assert!(stock.is_empty());
        // It filled the slots the finds went to, and put item 1 away.
        let mut menu = vec![0, 2, 5, 6];
        let mut stock = [(1, 1)].into_iter().collect();
        under.slots(&now, &mut menu, &mut stock);
        assert_eq!(menu, [0, 2, 5, 6]);
        assert_eq!(
            stock.into_iter().collect::<Vec<_>>(),
            [(1, 0), (7, 1), (8, 1)]
        );
    }
}
