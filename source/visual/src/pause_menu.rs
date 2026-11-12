//! The camp (pause) menu, translated from the camp process: build
//! FUN_140306040 / FUN_140306790 / FUN_140367b50, state machine
//! FUN_140303260 with the top level FUN_1403037d0, the Status screens
//! (0x17 FUN_140351db0 / FUN_140353020 / FUN_1403540b0, 0x18 FUN_140351a00 /
//! FUN_140352be0 / FUN_140353800) and Config (0x24 FUN_140364d70 /
//! FUN_140365580 / FUN_140365a20), the per-frame driver FUN_140303cd0
//! (glove pointer, LightCur), list input FUN_1402f9440, title tabs
//! FUN_140323c60, help FUN_1402fa1d0 and the digit rows FUN_1402fb450 /
//! FUN_140324690. Everything draws from `menu/<lang>/camp.2ld` sequence 1 in
//! layout space (x origin 0). The sub-screens live in the child modules;
//! the Journal runs after the camp (`journal`). The 3D party models are pasted from off-screen
//! renders the caller makes (Tz::MenuObj).
pub mod abilities;
pub mod customize;
pub mod equip;
pub mod items;
pub mod journal;
pub mod notice;
pub mod party;
pub mod picture;
pub mod shop;

use crate::field_command_menu::Font;
use crate::sprite_player::{self, Id, LightCur, Sprites, Text};
use data::menu_layout::{Layout, LayoutTask};
use data::sprite_sequence::{Modifiers, Player, Quad, Sequence};

mod config_page;
mod status_page;
mod top_page;

/// The camp sprites' SEQD (DAT_140743fd4) and image.
pub const SEQUENCE: usize = 1;
const ART: usize = 0;

/// Layout scenes (L2): open, idle, close.
const SCENE_OPEN: usize = 0;
const SCENE_IDLE: usize = 1;
const SCENE_CLOSE: usize = 2;
/// Layout elements the help text follows (open / idle / close).
const HELP_PARENTS: [usize; 3] = [39, 40, 41];

/// Priorities (draw order: ascending, then creation).
const PRIO_FRAME: u32 = 0x7533;
const PRIO_PANEL: u32 = 0x753b;
const PRIO_ROW: u32 = 0x753c;
/// The Status rows' NEW! badges (FUN_140353020).
const PRIO_STATUS_BADGE: u32 = 0x7541;
/// The top rows' NEW! badges (camp-01 §3.3).
const PRIO_ROW_BADGE: u32 = 0x753d;
const PRIO_BAR: u32 = 0x753d;
const PRIO_LIGHT: u32 = 0x754a;

/// Top-level rows (entry table 0x1405badb0): appear, close, idle, selected.
const TOP_ROWS: RowGroups = RowGroups {
    appear: 133,
    close: 135,
    idle: 134,
    selected: 132,
};
/// Status character list rows: characters, forms/Summon (0x1405bad68..80).
const FORM_ROWS: RowGroups = RowGroups {
    appear: 129,
    close: 131,
    idle: 130,
    selected: 128,
};
const TEXT_SIZE: f32 = 15.;

const LIGHT: [usize; 3] = [27, 28, 29];
const GLOVE: usize = 25;
const HELP_IN: usize = 116;
const HELP_OUT: usize = 117;
const FRAME: [usize; 3] = [46, 47, 48];
const PROMPT: [usize; 3] = [351, 352, 353];
const MUNNY: [usize; 3] = [107, 108, 109];
const TIME: [usize; 3] = [113, 114, 115];
const MUNNY_DIGIT: usize = 51;
const TIME_DIGIT: usize = 61;
const BLANK: usize = 31;
const COLON: usize = 71;
/// Title tabs (FUN_140323c60): appear, idle, close.
const TAB: [usize; 3] = [75, 76, 77];
/// Party status block (FUN_140367b50 mode 0).
const STATUS: [usize; 3] = [101, 102, 103];
const BLOCK: usize = 93;
const SUB_ANCHOR: usize = 90;
/// LV, HP, MP style groups (FUN_140304d70(2/4/6)); yellow values (124).
const STYLES: [usize; 3] = [124, 121, 118];
const VALUE: usize = 124;
const GAUGE_FRAME: usize = 95;
const GAUGE_BARS: [usize; 2] = [98, 99];
/// Status 0x17 panel, label group; 0x18 panel, banner.
const STATUS_PANEL: [usize; 3] = [140, 141, 142];
const STATUS_LABEL: usize = 137;
const BROWSE_PANEL: [usize; 3] = [320, 321, 322];
const BROWSE_ROW: usize = 323;
const BANNER: [usize; 3] = [237, 238, 239];
/// Stat style s → (0x17 label group, 0x18 row group) (0x1405bbef0).
const STAT_STYLES: [(usize, usize); 5] =
    [(137, 323), (143, 325), (150, 327), (139, 324), (144, 326)];
/// Config panel, label group; choice groups {selected, unselected,
/// cursor frame} by choice count (0x1405bc320..30).
const CONFIG_PANEL: [usize; 3] = [233, 234, 235];
const CONFIG_LABEL: usize = 279;
const CHOICES: [[usize; 3]; 3] = [[261, 260, 259], [255, 254, 253], [258, 257, 256]];

/// Priorities of the sub-screens (camp-04 §2-3).
const PRIO_STATUS_PANEL: u32 = 0x753d;
const PRIO_STATUS_LABEL: u32 = 0x753e;
const PRIO_STATUS_ROW: u32 = 0x753f;
const PRIO_CONFIG_PANEL: u32 = 0x753a;

/// se000 sounds (FUN_1402f6270 → FUN_1402eb740): open, move, decide,
/// close/cancel, invalid.
pub const SOUND_OPEN: u32 = 3;
pub const SOUND_CURSOR: u32 = 1;
pub const SOUND_DECIDE: u32 = 2;
pub const SOUND_CLOSE: u32 = 4;
pub const SOUND_INVALID: u32 = 5;

/// Logical bits (pad mode 7 while a menu runs).
mod bits {
    pub const UP: u64 = 0x10;
    pub const DOWN: u64 = 0x20;
    pub const LEFT: u64 = 0x40;
    pub const RIGHT: u64 = 0x80;
    pub const DECIDE: u64 = 0x4;
    pub const CANCEL: u64 = 0x8;
    pub const START: u64 = 0x100;
    pub const SQUARE: u64 = 0x800;
    pub const TRIANGLE: u64 = 0x1000;
    pub const SELECT: u64 = 0x2000;
    pub const R1: u64 = 0x4000;
    pub const L1: u64 = 0x8000;
    pub const R2: u64 = 0x1_0000;
    pub const L2: u64 = 0x2_0000;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RowGroups {
    appear: usize,
    close: usize,
    idle: usize,
    selected: usize,
}

/// A top-level entry: id 0..7 (Items, Abilities, Customize, Party, Status,
/// Jiminy's Journal, Roxas's Journal, Config), label and help text.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: u8,
    pub label: Vec<u8>,
    pub help: Vec<u8>,
}

/// One party member's status block values.
#[derive(Clone, Debug, PartialEq)]
pub struct Member {
    pub name: Vec<u8>,
    pub level: i32,
    pub hp: i32,
    pub max_hp: i32,
    pub mp: i32,
    pub max_mp: i32,
}

/// What the top-level panels show.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Panels {
    pub munny: u32,
    /// Play time in 60 Hz frames (save+0x2444).
    pub time_frames: u32,
    pub members: Vec<Member>,
    /// "LV", "HP", "MP" (sys.bar 0xb9fc..0xb9fe).
    pub labels: [Vec<u8>; 3],
}

/// One Status stat (camp-04 §2.4): label, help, style and its encoded
/// value text.
#[derive(Clone, Debug, PartialEq)]
pub struct Stat {
    pub label: Vec<u8>,
    pub help: Vec<u8>,
    pub style: usize,
    pub value: Vec<u8>,
}

/// A Status list entry: its list bit (0 Sora, 1..5 forms, 6 Summon, 7..9
/// party), label, help line and its 20 stats (None = not shown).
#[derive(Clone, Debug, PartialEq)]
pub struct StatusEntry {
    pub bit: u8,
    pub label: Vec<u8>,
    pub help: Vec<u8>,
    pub stats: Vec<Option<Stat>>,
}

/// A Config row: label, choice labels and the help line of each choice.
#[derive(Clone, Debug, PartialEq)]
pub struct ConfigRow {
    pub label: Vec<u8>,
    pub choices: Vec<Vec<u8>>,
    pub help: Vec<Vec<u8>>,
}

/// Top-level entry ids from this one up are the caller's own choices
/// (Rematch, a vote's options): picking one hands it back in
/// `DuelPages::picked`.
pub const CALLER_ENTRY: u8 = 0x40;

/// Pages a caller puts on the Config screen in place of the exe's and the
/// settings' (the LAN duel's screens): rows of choices the caller owns. The
/// camp shows them as Config shows its own and hands back the Left / Right
/// steps; the caller applies them and updates the rows, and the camp
/// redraws what changed. The top level's entries can be the caller's
/// choices too, and their help lines change when the caller changes them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DuelPages {
    /// Who opened the camp and which version of its screen (the caller's).
    pub owner: (u8, u32),
    pub names: Vec<Vec<u8>>,
    pub rows: Vec<Vec<DuelRow>>,
    /// Left / Right on a row that is not locked: (page, row, forward), for
    /// the caller to take.
    pub steps: Vec<(usize, usize, bool)>,
    /// A caller entry picked on the top level (CALLER_ENTRY and up).
    pub picked: Option<u8>,
    /// Start was pressed (the camp stays open for the caller).
    pub start: bool,
    /// Cancel was pressed on the top level (the caller may close it).
    pub cancel: bool,
    /// The top level's Cancel and Start do not close the camp.
    pub keep_open: bool,
    /// [Rewrite] Decide on a row that is not locked: (page, row), for the
    /// caller to take (a toggle, or its pick list).
    pub decided: Vec<(usize, usize)>,
    /// [Rewrite] A pick list is up on the Config screen: Cancel goes to the
    /// caller (`cancel`) instead of closing, and L2 / R2 stay on the page.
    pub picking: bool,
    /// [Rewrite] Puts the Config cursor on (page, row) once (taken).
    pub cursor: Option<(usize, usize)>,
}

/// [Rewrite] Config rows on screen at once; a longer caller page scrolls
/// to keep the cursor in view.
const CONFIG_VISIBLE: usize = 8;

/// One caller row: label, choices (game text), the chosen one, help, and
/// whether this player may change it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DuelRow {
    pub label: Vec<u8>,
    pub choices: Vec<Vec<u8>>,
    pub selected: usize,
    pub help: Vec<u8>,
    pub locked: bool,
}

/// Everything the camp shows besides its art.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Data {
    pub entries: Vec<Entry>,
    pub panels: Panels,
    pub status: Vec<StatusEntry>,
    /// The 0x18 banner ("Switch", 0xb61a).
    pub banner: Vec<u8>,
    /// 8 rows; row 7 (Game Mode) lists all four modes.
    pub config: Vec<ConfigRow>,
    /// save+0x41a4 and save+0x2498.
    pub config_flags: u32,
    pub game_mode: u32,
    pub items: items::ItemsData,
    pub abilities: abilities::AbilitiesData,
    /// Party help: 0xbb88 "There are no Party Members to switch.", 0x846b
    /// "Select Party Member.", 0x846c "Switch Party Member."
    pub party_help: [Vec<u8>; 3],
    /// Party slots that cannot be picked (FUN_1403e37c0).
    pub party_locked: Vec<bool>,
    /// Which member's model each card starts with (empty: its own).
    pub party_models: Vec<usize>,
    /// An event's change of party: the camp opens on its notice (state 0x15).
    pub party_notice: Option<party::PartyNotice>,
    /// The Status rows' new bits of this camp (FUN_140369520: forms 0..4,
    /// summons 5..8) and the seen bits (save+0x4274).
    pub status_new: u16,
    pub status_seen: u16,
    pub customize: customize::CustomizeData,
    pub equip: equip::EquipData,
    /// 03system.bin `ipic`: the item pictures' sequence (FUN_1403b0c90).
    pub picture_sequence: Option<Sequence>,
    /// The tutorial notices' flags, texts and callouts.
    pub notice: notice::NoticeData,
    /// The rebuild's settings pages after the exe's Config (None: only
    /// the exe's page); the caller applies them as they change.
    pub settings: Option<crate::settings::Settings>,
    /// The language codes the install has (the Text Language choices).
    pub languages: Vec<String>,
    /// The caller's pages on the Config screen (None: the exe's and the
    /// settings' pages).
    pub duel: Option<DuelPages>,
    /// DAT_140beec27: some journal entry is new (`JournalData::any_new`
    /// when the camp opens).
    pub journal_new: bool,
}

/// Cursor memory kept between camp openings (DAT_140beec30 / 7c).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Memory {
    /// Top-level entry id.
    pub entry: u8,
    /// Status list bit.
    pub status_bit: u8,
    pub config_row: usize,
    /// The Config page (0: the exe's; 1.. the settings pages).
    pub config_page: usize,
    /// mem[1]: the Items row; mem[10]: the stock cursor (in page) and scroll.
    pub items_row: usize,
    pub stock: (usize, usize),
    /// mem[0xf] / mem[0x10]: the Abilities character row; the ability
    /// list's cursor and scroll.
    pub ability_char: usize,
    pub ability_list: (usize, usize),
    /// mem[0x19] / mem[0x1a]: the Customize character row; the settings
    /// list's cursor and scroll.
    pub customize_char: usize,
    pub customize_list: (usize, usize),
    /// mem[2]: the Equip slot list's cursor and scroll.
    pub equip: (usize, usize),
    /// save+0x4270: the notices already seen (bit per `notice::ROWS`).
    pub notices_seen: u16,
}

impl Memory {
    /// FUN_140305ea0. The notices seen aren't in that block: they're the save's.
    pub fn clear(&mut self) {
        *self = Memory {
            notices_seen: self.notices_seen,
            ..Memory::default()
        };
    }
}

/// Tz::MenuObj's pastes: priority and (member, layout offset, alpha).
pub type ModelLayer = (u32, Vec<(usize, [f32; 2], f32)>);

/// What a draw item samples: the camp sheet, the system font, or member
/// `i`'s off-screen model render (Tz::MenuObj's paste, prio 0x7538).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sheet {
    Art,
    Font,
    /// The font image's icon plane (0x09 icons).
    Icon,
    Model(usize),
    /// `itempic/item-%03d.imd`.
    Picture(u16),
    /// A notice file (`menu/<lang>/<name>_<v>.bar`).
    Notice(String),
}

/// The menu model's layout offset for member `i` of `n` (FUN_140306400):
/// x {47, 145, 243}[i] - (98n - 98)/n, y 96 (61 in world 10): the shift of
/// the projection centre from the layout centre (camp-03 §1.4).
pub fn model_offset(i: usize, n: usize) -> [f32; 2] {
    let n = n.clamp(1, 3) as i32;
    let x = [47, 145, 243][i.min(2)] - (98 * n - 98) / n;
    [x as f32, 96.]
}

/// Motion time of the menu walk (FUN_1403001b0): t += 1, past the clip's
/// length it drops by the length, so it runs 1..=length.
pub fn model_time(t: f32, length: f32) -> f32 {
    let t = t + 1.;
    if t > length { t - length } else { t }
}

const PRIO_MODEL: u32 = 0x7538;
/// The paste tint (FUN_1402ff530: 0x60 = 0.75 of 0x80).
pub const MODEL_TINT: f32 = 0x60 as f32 / 128.;

/// Camp states (DAT_140bee64c).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Top,
    /// 1: members + Stock; 10: the stock grid; 11: Use / Throw away; 12:
    /// the use target; 13: the "no effect" box; 14: the throw-away box.
    Items,
    Stock,
    ItemCommand,
    UseTarget,
    NoEffect,
    ThrowAway,
    /// 0xf characters, 0x10 ability list, 0x11–0x13 the Equip popup of
    /// category 0 Action / 1 Growth / 2 Support.
    AbilityChars,
    AbilityList,
    AbilityPopup(u8),
    /// 0x14: pick a member; 0x16: pick the one to swap with.
    Party,
    PartySwap,
    /// State 0x15: an event changed the party, and the camp says who.
    PartyNotice,
    /// 0x19 characters, 0x1a Sora's settings, 0x1d–0x1f a choice popup of
    /// category 0 shortcut / 1 MP Charge / 2 Auto-Reload, 0x1c the
    /// Auto-Reload warning.
    CustomizeChars,
    CustomizeList,
    CustomizePopup(u8),
    CustomizeConfirm,
    /// 2: a member's slot list; 5–9 the pick list of section 0 weapon /
    /// 1 form / 2 armor / 3 accessory / 4 items; 3 the auto-reload box; 4
    /// the accessory AP box.
    Equip,
    EquipPick(u8),
    EquipReload,
    EquipApBox,
    StatusList,
    StatusBrowse,
    Config,
    /// 0x25: the tutorial notices.
    Notice,
}

/// FUN_1403adcc0: ASCII into the font's encoding (digits, upper-case
/// letters and the listed marks; anything else is the 0x7f blank).
pub fn encode_number(s: &str) -> Vec<u8> {
    s.bytes()
        .map(|b| match b {
            b'0'..=b'9' => 0x21 + (b - b'0'),
            b'A'..=b'Z' => 0x2e + (b - b'A'),
            b' ' => 0x01,
            b'!' => 0x48,
            b'"' => 0x61,
            b'%' => 0x4a,
            b'\'' => 0x57,
            b'*' => 0x2d,
            b'+' => 0x2b,
            b'-' => 0x2c,
            b'.' => 0x4f,
            b'/' => 0x4b,
            b':' => 0x52,
            b'?' => 0x49,
            _ => 0x7f,
        })
        .collect()
}

/// ASCII text into the system font's encoding: `encode_number`'s set plus
/// lower case 0x9a..0xb3 and ',' 0x50 (OpenKH's InternationalSystemDecode
/// table); anything else is the 0x01 space.
pub fn encode_text(s: &str) -> Vec<u8> {
    s.bytes()
        .map(|b| match b {
            b'a'..=b'z' => 0x9a + (b - b'a'),
            b',' => 0x50,
            _ => match encode_number(&char::from(b).to_string())[0] {
                0x7f => 0x01,
                e => e,
            },
        })
        .collect()
}

/// Config values from save+0x41a4 / +0x2498 (FUN_140365580, camp-04 §3.1).
pub fn config_values(flags: u32, mode: u32) -> [usize; 8] {
    let bit = |b: u32| (flags >> b & 1) as usize;
    let summon = match flags >> 9 & 3 {
        2 => 0,
        1 | 3 => 1,
        _ => 2,
    };
    [
        bit(4),
        bit(8),
        bit(7),
        summon,
        1 - bit(3),
        1 - bit(0),
        bit(6),
        mode.min(3) as usize,
    ]
}

/// FUN_140365460: the values back into save+0x41a4.
pub fn config_flags(flags: u32, v: &[usize; 8]) -> u32 {
    let set = |f: u32, b: u32, on: bool| if on { f | 1 << b } else { f & !(1 << b) };
    let mut f = flags;
    f = set(f, 4, v[0] == 1);
    f = set(f, 8, v[1] == 1);
    f = set(f, 7, v[2] == 1);
    f = (f & !(3 << 9)) | ([2u32, 1, 0][v[3].min(2)] << 9);
    f = set(f, 3, v[4] == 0);
    f = set(f, 0, v[5] == 0);
    set(f, 6, v[6] == 1)
}

/// The list object (0x48 B, FUN_1402f7720) and its input FUN_1402f9440.
#[derive(Clone, Debug, Default)]
struct MenuList {
    rows: Vec<Id>,
    /// Number of usable rows (the rest are hidden).
    total: usize,
    cursor: usize,
    /// Enable mask (+0x40); 0x73 by default.
    mask: u32,
    /// Page keys (+0x27) with this page size.
    page: Option<usize>,
    /// FUN_1402f8eb0(list, prev, next): the bits that step back / forward
    /// (None = UP / DOWN; the dialog choices use RIGHT / LEFT, the Party
    /// cards LEFT / RIGHT).
    keys: Option<(u64, u64)>,
    /// +0x20: rows the cursor steps over.
    skip: u32,
}

/// A Config row as shown (`Camp::config_view`).
struct ConfigView {
    label: Vec<u8>,
    shown: Vec<Vec<u8>>,
    selected: usize,
    help: Option<Vec<u8>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pick {
    None,
    Row(usize),
    Cancel,
    Start,
    /// −5 / −6 / −7 (SQUARE, TRIANGLE, SELECT).
    Square,
    Triangle,
    Select,
    Next,
    Previous,
    Left,
    Right,
}

struct Pad {
    trig: u64,
    repeat: u64,
}

impl MenuList {
    fn new(rows: Vec<Id>, cursor: usize) -> Self {
        let total = rows.len();
        Self {
            rows,
            total,
            cursor: cursor.min(total.saturating_sub(1)),
            mask: 0x73,
            page: None,
            keys: None,
            skip: 0,
        }
    }

    fn input(&mut self, p: &Pad) -> (Pick, bool) {
        use bits::*;
        let n = self.total;
        if n == 0 {
            return (Pick::None, false);
        }
        let (up, down) = self.keys.unwrap_or((UP, DOWN));
        let skipped = |c: usize| c < 32 && self.skip >> c & 1 != 0;
        let before = self.cursor;
        if p.repeat & up != 0 && self.mask & 0x1 != 0 {
            for _ in 0..n {
                if self.cursor > 0 {
                    self.cursor -= 1;
                } else if p.trig & up != 0 {
                    self.cursor = n - 1;
                } else {
                    self.cursor = before;
                    break;
                }
                if !skipped(self.cursor) {
                    break;
                }
            }
        } else if p.repeat & down != 0 && self.mask & 0x2 != 0 {
            for _ in 0..n {
                if self.cursor + 1 < n {
                    self.cursor += 1;
                } else if p.trig & down != 0 {
                    self.cursor = 0;
                } else {
                    self.cursor = before;
                    break;
                }
                if !skipped(self.cursor) {
                    break;
                }
            }
        } else if let Some(page) = self.page {
            if p.repeat & L1 != 0 && self.mask & 0x2000 != 0 {
                if self.cursor > 0 {
                    self.cursor = self.cursor.saturating_sub(page);
                } else if p.trig & L1 != 0 {
                    self.cursor = n - 1;
                }
            } else if p.repeat & R1 != 0 && self.mask & 0x1000 != 0 {
                if self.cursor + 1 < n {
                    self.cursor = (self.cursor + page).min(n - 1);
                } else if p.trig & R1 != 0 {
                    self.cursor = 0;
                }
            }
        }
        if self.cursor != before {
            return (Pick::None, true);
        }
        let pick = if p.trig & LEFT != 0 && self.mask & 0x4 != 0
            || p.repeat & LEFT != 0 && self.mask & 0x4_0000 != 0
        {
            Pick::Left
        } else if p.trig & RIGHT != 0 && self.mask & 0x8 != 0
            || p.repeat & RIGHT != 0 && self.mask & 0x8_0000 != 0
        {
            Pick::Right
        } else if p.trig & DECIDE != 0 && self.mask & 0x10 != 0 {
            Pick::Row(self.cursor)
        } else if p.trig & CANCEL != 0 && self.mask & 0x20 != 0 {
            Pick::Cancel
        } else if p.trig & START != 0 && self.mask & 0x40 != 0 {
            Pick::Start
        } else if let Some(b) = buttons(p, self.mask) {
            b
        } else if p.trig & R2 != 0 && self.mask & 0x4000 != 0 {
            Pick::Next
        } else if p.trig & L2 != 0 && self.mask & 0x8000 != 0 {
            Pick::Previous
        } else {
            Pick::None
        };
        (pick, false)
    }
}

/// FUN_1402f9440's −5 / −6 / −7 (trig 0x800 / 0x1000 / 0x2000 with mask
/// 0x100 / 0x200 / 0x400).
fn buttons(p: &Pad, mask: u32) -> Option<Pick> {
    use bits::*;
    if p.trig & SQUARE != 0 && mask & 0x100 != 0 {
        Some(Pick::Square)
    } else if p.trig & TRIANGLE != 0 && mask & 0x200 != 0 {
        Some(Pick::Triangle)
    } else if p.trig & SELECT != 0 && mask & 0x400 != 0 {
        Some(Pick::Select)
    } else {
        None
    }
}

/// FUN_1402f6270: the sound for a list result; `valid` is the validator.
fn pick_sound(pick: Pick, moved: bool, valid: bool) -> Option<u32> {
    match pick {
        _ if moved => Some(SOUND_CURSOR),
        Pick::Left | Pick::Right => Some(SOUND_CURSOR),
        Pick::Cancel | Pick::Start => Some(SOUND_CLOSE),
        Pick::Row(_)
        | Pick::Next
        | Pick::Previous
        | Pick::Square
        | Pick::Triangle
        | Pick::Select => Some(if valid { SOUND_DECIDE } else { SOUND_INVALID }),
        Pick::None => None,
    }
}

/// A title tab with its orb (FUN_140323c60).
struct Tab {
    id: Id,
    light: LightCur,
}

pub struct Camp {
    pub layout: LayoutTask,
    pub sprites: Sprites,
    pub data: Data,
    pub memory: Memory,
    pub state: State,
    /// 0 opening, 1 interactive, 2 leaving for `pending`.
    pub substate: u8,
    pending: Option<State>,
    pub exit: bool,
    pub closed: bool,
    /// Set when Jiminy's (1) or Roxas's (2) Journal was decided: the camp
    /// leaves under the curtain and the journal runs next (FUN_1402e4930 /
    /// FUN_14031ad20).
    pub journal: Option<u8>,
    // Top level.
    top: MenuList,
    frame_sprite: Option<Id>,
    prompt: Option<Id>,
    munny: Id,
    time: Id,
    munny_digits: Vec<Player>,
    time_digits: Vec<Player>,
    status_block: Option<Id>,
    /// Tz::MenuObj: the members' walk time while the party frame lives.
    pub model_time: Option<f32>,
    // Shared.
    light: LightCur,
    glove: Option<Id>,
    help: Option<Id>,
    help_offset: [f32; 2],
    tabs: [Option<Tab>; 3],
    /// Text for a tab not created yet (FUN_140324480 before FUN_140323c60).
    pending_tab_text: [Option<Vec<u8>>; 3],
    /// Sprites to close on exit, with their close groups.
    closers: Vec<(Id, usize)>,
    // Status.
    status_list: MenuList,
    /// Status entry index per list row.
    status_rows: Vec<usize>,
    /// The NEW! badges of the Status rows.
    status_badges: Vec<Id>,
    panel: Option<Id>,
    labels: Vec<Id>,
    values: Vec<Id>,
    columns: [MenuList; 2],
    column: usize,
    banner: Option<Id>,
    // Config.
    config_values: [usize; 8],
    /// The duel rows the Config screen last showed (its refresh).
    duel_seen: Vec<DuelRow>,
    config_list: MenuList,
    choices: Vec<Vec<Id>>,
    config_frame: Option<Id>,
    config_labels: Vec<Id>,
    config_page: usize,
    /// The first Config row on screen (a caller page longer than 8).
    config_scroll: usize,
    // Items.
    item_ui: items::Ui,
    // Abilities.
    ability_ui: abilities::Ui,
    // Party.
    party_ui: party::Ui,
    // Customize.
    custom_ui: customize::Ui,
    // Equip.
    equip_ui: equip::Ui,
    /// The item picture and the images the caller has loaded for it.
    picture: picture::Picture,
    pub pictures: picture::PictureCache,
    // Notices.
    notice: notice::Ui,
    pub notice_files: notice::NoticeCache,
}

impl Camp {
    /// FUN_140306040 (and the open sound the task plays right after).
    pub fn open(layout: &Layout, data: Data, memory: Memory) -> (Self, Vec<u32>) {
        let seq = &layout.sequences[SEQUENCE];
        let mut task = LayoutTask::new(layout, SCENE_OPEN);
        task.next = Some(SCENE_IDLE);
        let mut sp = Sprites::default();
        let munny = sp.create(seq, PRIO_PANEL, ART, MUNNY[0], Some(MUNNY[1]), None);
        let time = sp.create(seq, PRIO_PANEL, ART, TIME[0], Some(TIME[1]), None);
        let party_models = data.party_models.clone();
        let mut camp = Camp {
            layout: task,
            sprites: sp,
            config_values: config_values(data.config_flags, data.game_mode),
            duel_seen: Vec::new(),
            data,
            memory,
            state: State::Top,
            substate: 0,
            pending: None,
            exit: false,
            closed: false,
            journal: None,
            top: MenuList::default(),
            frame_sprite: None,
            prompt: None,
            munny,
            time,
            munny_digits: Vec::new(),
            time_digits: Vec::new(),
            status_block: None,
            model_time: None,
            light: LightCur::default(),
            glove: None,
            help: None,
            help_offset: [0.; 2],
            tabs: [None, None, None],
            pending_tab_text: [None, None, None],
            closers: vec![(munny, MUNNY[2]), (time, TIME[2])],
            status_list: MenuList::default(),
            status_rows: Vec::new(),
            status_badges: Vec::new(),
            panel: None,
            labels: Vec::new(),
            values: Vec::new(),
            columns: [MenuList::default(), MenuList::default()],
            column: 0,
            banner: None,
            config_list: MenuList::default(),
            choices: Vec::new(),
            config_frame: None,
            config_labels: Vec::new(),
            config_page: 0,
            config_scroll: 0,
            item_ui: items::Ui::default(),
            ability_ui: abilities::Ui::default(),
            party_ui: party::Ui::with_models(party_models),
            custom_ui: customize::Ui::default(),
            equip_ui: equip::Ui::default(),
            picture: picture::Picture::default(),
            pictures: picture::PictureCache::default(),
            notice: notice::Ui::default(),
            notice_files: notice::NoticeCache::default(),
        };
        camp.build_top(seq);
        // FUN_140306790: pending notices open over the camp.
        camp.start_notices(seq, None, State::Top);
        camp.munny_digits = digits(seq, &munny_groups(camp.data.panels.munny), Vec::new());
        let t = time_groups(camp.data.panels.time_frames);
        camp.time_digits = digits(seq, &t, Vec::new());
        (camp, vec![SOUND_OPEN])
    }

    /// One camp frame (the camp task runs before the sprite tasks): the
    /// state machine with this frame's presses and repeats (logical, mode
    /// 7), the driver, then every sprite's update.
    pub fn frame(&mut self, layout: &Layout, trig: u64, repeat: u64, time_frames: u32) -> Vec<u32> {
        let seq = &layout.sequences[SEQUENCE];
        let pad = Pad { trig, repeat };
        let mut sounds = Vec::new();
        self.duel_refresh(seq);
        if !self.exit {
            // FUN_1403249e0: the clock rebuilds every frame.
            let groups = time_groups(time_frames);
            self.time_digits = digits(seq, &groups, std::mem::take(&mut self.time_digits));
            // No input while the layout opens; any press skips it to idle.
            let gated = !self.layout.dead && self.layout.scene != SCENE_IDLE;
            if gated && trig != 0 {
                self.layout.set_scene(SCENE_IDLE, None);
            }
            if !gated || trig != 0 {
                let moved = match self.state {
                    State::Top => self.top_level(seq, &pad, &mut sounds),
                    State::Items => self.items(seq, &pad, &mut sounds),
                    State::Stock => self.stock(seq, &pad, &mut sounds),
                    State::ItemCommand => self.item_command(seq, &pad, &mut sounds),
                    State::UseTarget => self.use_target(seq, &pad, &mut sounds),
                    State::NoEffect => self.no_effect(seq, &pad, &mut sounds),
                    State::ThrowAway => self.throw_away(seq, &pad, &mut sounds),
                    State::AbilityChars => self.ability_chars(seq, &pad, &mut sounds),
                    State::AbilityList => self.ability_list(seq, &pad, &mut sounds),
                    State::AbilityPopup(_) => self.ability_popup(seq, &pad, &mut sounds),
                    State::Party => self.party(seq, &pad, &mut sounds),
                    State::PartySwap => self.party_swap(seq, &pad, &mut sounds),
                    State::PartyNotice => self.party_notice(seq, &pad, &mut sounds),
                    State::CustomizeChars => self.customize_chars(seq, &pad, &mut sounds),
                    State::CustomizeList => self.customize_list(seq, &pad, &mut sounds),
                    State::CustomizePopup(_) => self.customize_popup(seq, &pad, &mut sounds),
                    State::CustomizeConfirm => self.customize_confirm(seq, &pad, &mut sounds),
                    State::Equip => self.equip(seq, &pad, &mut sounds),
                    State::EquipPick(_) => self.equip_pick(seq, &pad, &mut sounds),
                    State::EquipReload => self.equip_reload_box(seq, &pad, &mut sounds),
                    State::EquipApBox => self.equip_ap_box(seq, &pad, &mut sounds),
                    State::StatusList => self.status_list(seq, &pad, &mut sounds),
                    State::StatusBrowse => self.status_browse(seq, &pad, &mut sounds),
                    State::Config => self.config(seq, &pad, &mut sounds),
                    State::Notice => self.notice(layout, &pad, &mut sounds),
                };
                self.driver(seq, moved);
            }
        }
        if self.exit {
            self.close(seq);
        }
        self.layout.update(layout, 1.);
        self.sprites.update(seq);
        self.notice_update(layout);
        if let Some(ipic) = &self.data.picture_sequence {
            self.picture.update(ipic, &self.sprites);
        }
        for d in self
            .munny_digits
            .iter_mut()
            .chain(self.time_digits.iter_mut())
        {
            d.update(seq, 1.);
        }
        self.place_help(layout);
        self.place_lights(seq);
        // FUN_1403001b0: the walk advances; the models go with their host
        // (the party frame, or Party's name cards).
        if self.models_hosted() {
            self.model_time = self.model_time.map(|t| model_time(t, MODEL_LENGTH));
        } else {
            self.model_time = None;
        }
        if self.exit && self.layout.dead {
            self.closed = true;
        }
        sounds
    }

    // ---- top level -------------------------------------------------------

    // ---- shared pieces ---------------------------------------------------

    fn child(&mut self, id: Id, parent: Id) {
        self.sprites.attach(id, parent);
        self.sprites.get_mut(id).die_with_parent = true;
    }

    // ---- Status 0x17 -----------------------------------------------------

    // ---- Status 0x18 -----------------------------------------------------

    // ---- Config 0x24 -----------------------------------------------------

    /// The caller keeps the camp open (the duel's lobby).
    fn keep_open(&self) -> bool {
        self.data.duel.as_ref().is_some_and(|d| d.keep_open)
    }

    /// FUN_1402e4bf0: an event's camp, on the party notice.
    pub fn open_party_notice(layout: &Layout, data: Data, memory: Memory) -> Self {
        let quiet = Memory {
            notices_seen: u16::MAX,
            ..memory
        };
        let (mut camp, _) = Camp::open(layout, data, quiet);
        camp.memory.notices_seen = memory.notices_seen;
        let seq = &layout.sequences[SEQUENCE];
        camp.layout.set_scene(SCENE_IDLE, None);
        for id in camp.top.rows.clone() {
            camp.sprites.kill(id);
        }
        for id in [camp.frame_sprite, camp.status_block, camp.prompt]
            .into_iter()
            .flatten()
        {
            camp.sprites.kill(id);
        }
        if let Some(h) = camp.help.take() {
            camp.sprites.kill(h);
        }
        let label = camp
            .data
            .entries
            .iter()
            .find(|e| e.id == 3)
            .map(|e| e.label.clone())
            .unwrap_or_default();
        camp.tab_text(0, label);
        camp.enter_party_notice(seq);
        camp
    }

    // ---- exit and drawing ------------------------------------------------

    /// FUN_140303cd0 with the exit flag (and the sub-screens' exit hooks):
    /// everything plays its close group; glove and help go at once.
    fn close(&mut self, seq: &Sequence) {
        if !self.layout.dead && self.layout.scene != SCENE_CLOSE {
            self.layout.set_scene(SCENE_CLOSE, None);
        }
        for (id, group) in self.closers.clone() {
            let s = self.sprites.get(id);
            if !s.dead && s.player.group != group && !s.die_when_done {
                self.sprites.close(seq, id, group);
            }
        }
        if let Some(l) = self.light.id
            && self.sprites.alive(l)
            && self.sprites.get(l).player.group != LIGHT[2]
        {
            self.sprites.close(seq, l, LIGHT[2]);
        }
        if let Some(g) = self.glove.take() {
            self.sprites.kill(g);
        }
        if let Some(h) = self.help.take() {
            self.sprites.kill(h);
        }
        if let Some(f) = self.config_frame.take() {
            self.sprites.kill(f);
        }
        self.item_ui.kill_dim(&mut self.sprites);
        self.picture_close(seq);
    }

    // ---- item picture --------------------------------------------------

    /// FUN_140302370 for `id` (None: FUN_140302280, no picture).
    fn picture_request(&mut self, seq: &Sequence, id: Option<u16>) {
        match (id, &self.data.picture_sequence) {
            (Some(id), Some(ipic)) => self.picture.request(seq, ipic, &mut self.sprites, id),
            _ => self.picture.reset(),
        }
    }

    /// FUN_140302040.
    fn picture_close(&mut self, seq: &Sequence) {
        if let Some(ipic) = &self.data.picture_sequence {
            self.picture.close(seq, ipic, &mut self.sprites);
        }
    }

    /// FUN_140301cc0 + FUN_140301c80.
    fn picture_timers(&mut self, seq: &Sequence) {
        if let Some(ipic) = &self.data.picture_sequence {
            self.picture
                .timers(seq, ipic, &mut self.sprites, &mut self.pictures);
        }
    }

    /// FUN_140305480 (the curtain's callback): every camp sprite goes and
    /// the camp ends.
    pub fn kill_all(&mut self) {
        self.layout.kill();
        for s in &mut self.sprites.list {
            s.dead = true;
        }
        self.model_time = None;
        self.picture.kill(&mut self.sprites);
        self.notice.kill();
        self.closed = true;
    }

    /// The draw list: the layout (0x7532), then every sprite in priority
    /// order with the digit rows after their labels.
    pub fn draw(&self, layout: &Layout, font: &Font) -> Vec<(Sheet, Vec<Quad>)> {
        let seq = &layout.sequences[SEQUENCE];
        let m = Modifiers::default();
        let mut out = Vec::new();
        if !self.layout.dead {
            for (prop, player, origin) in self.layout.player.visible(layout, [0, 0]) {
                out.push((
                    Sheet::Art,
                    layout.sequences[prop.sequence].quads(player, origin, &m),
                ));
            }
        }
        let convert = |items: Vec<(sprite_player::Sheet, Vec<Quad>)>| {
            items.into_iter().map(|(sheet, quads)| match sheet {
                sprite_player::Sheet::Art(_) => (Sheet::Art, quads),
                sprite_player::Sheet::Font => (Sheet::Font, quads),
                sprite_player::Sheet::Icon => (Sheet::Icon, quads),
            })
        };
        // The model paste at its priority (0x7538 on the top level, 0x7545
        // in Party); the digit rows (Tz::MultiSeq) follow the panel band
        // (0x753b) with their labels.
        let layer = self.model_layer();
        // The item picture goes after the sprites of its priority.
        let picture = self
            .data
            .picture_sequence
            .as_ref()
            .and_then(|ipic| self.picture.quads(ipic, &self.sprites));
        let mut cuts: Vec<(u32, Cut)> = vec![(PRIO_PANEL + 1, Cut::Digits)];
        cuts.push((0x7547, Cut::Notice));
        if let Some((prio, _)) = &layer {
            cuts.push((*prio, Cut::Models));
        }
        if let Some((_, prio, _)) = &picture {
            cuts.push((prio + 1, Cut::Picture));
        }
        cuts.sort_by_key(|c| c.0);
        let mut low = 0;
        for (cut, kind) in cuts {
            out.extend(convert(
                self.sprites
                    .draw_where(seq, font, |p| (low..cut).contains(&p)),
            ));
            match kind {
                Cut::Models => {
                    for &(member, offset, alpha) in &layer.as_ref().unwrap().1 {
                        out.push((Sheet::Model(member), model_quads(offset, alpha)));
                    }
                }
                Cut::Digits => out.push((Sheet::Art, self.digit_quads(seq))),
                Cut::Notice => out.extend(self.notice_draw(layout, font)),
                Cut::Picture => {
                    if let Some((id, _, quads)) = &picture {
                        out.push((Sheet::Picture(*id), quads.clone()));
                    }
                }
            }
            low = cut;
        }
        out.extend(convert(self.sprites.draw_where(seq, font, |p| p >= low)));
        out
    }

    /// Tz::MenuObj's pastes: (priority, [(member, layout offset, alpha)]).
    /// The top level pastes at 0x7538 with the party frame's colour alpha
    /// (FUN_1402ffac0); Party at 0x7545 on each name card, with the card's
    /// alpha (party-spec §4).
    pub fn model_layer(&self) -> Option<ModelLayer> {
        self.model_time?;
        if let Some(layer) = self.party_models() {
            return Some(layer);
        }
        let f = self.frame_sprite?;
        let s = self.sprites.get(f);
        if s.dead {
            return None;
        }
        let n = self.data.panels.members.len();
        let members = (0..n.min(3))
            .map(|i| {
                (
                    self.party_ui.model_of(i),
                    model_offset(i, n),
                    s.ctx_color[3],
                )
            })
            .collect();
        Some((PRIO_MODEL, members))
    }

    /// Whether a model host lives (the party frame or a Party name card).
    fn models_hosted(&self) -> bool {
        self.frame_sprite.is_some_and(|f| self.sprites.alive(f)) || self.party_models().is_some()
    }

    /// Tz::MultiSeq: from the label's context + (LightPositionX,
    /// TextPositionY), each digit at the cursor, which then moves left by
    /// its group's TextPositionX; alpha follows the label (0x200|0x400).
    fn digit_quads(&self, seq: &Sequence) -> Vec<Quad> {
        let mut out = Vec::new();
        for (label, players) in [
            (self.munny, &self.munny_digits),
            (self.time, &self.time_digits),
        ] {
            let s = self.sprites.get(label);
            if s.dead {
                continue;
            }
            let g = &seq.groups[s.player.group];
            let c = self.sprites.context(label);
            let mut x = c[0] + g.light_position_x as f32;
            let y = c[1] + g.text_position_y as f32;
            let a = seq
                .context_color(&s.player, &Modifiers::default())
                .map_or(1., |c| c[3]);
            let m = Modifiers {
                color: [1., 1., 1., a],
                ..Modifiers::default()
            };
            for p in players {
                out.extend(seq.quads(p, [x, y], &m));
                x -= seq.groups[p.group].text_position_x as f32;
            }
        }
        out
    }
}

/// Sora's menu motion 0x8b (P_EX100.mset slot 558 = the field walk) runs
/// 64 ticks.
pub const MODEL_LENGTH: f32 = 64.;

/// One whole-layout quad for a member's render shifted by `offset` (the
/// projection centre's shift from the layout centre); the caller samples
/// that member's target (uv in the caller's texels).
fn model_quads(offset: [f32; 2], alpha: f32) -> Vec<Quad> {
    let (l, r) = (256. - 512. * 2. / 3., 256. + 512. * 2. / 3.);
    let [dx, dy] = offset;
    vec![Quad {
        corners: [
            [l + dx, dy],
            [r + dx, dy],
            [l + dx, 416. + dy],
            [r + dx, 416. + dy],
        ],
        uv: [0, 0, 1, 1],
        colors: [[MODEL_TINT, MODEL_TINT, MODEL_TINT, alpha]; 4],
        blend: 0,
    }]
}

/// What the draw inserts between priority bands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cut {
    Digits,
    Models,
    Picture,
    Notice,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RowGroupsFor {
    Top,
    Status,
    AbilityChars,
    Fixed(RowGroups),
    None,
}

/// Munny digit groups, ones first: stops at the first leading zero except
/// the ones digit; 6 slots.
fn munny_groups(value: u32) -> Vec<usize> {
    let mut v = value % 1_000_000;
    (0..6)
        .map(|k| {
            let g = if k == 0 || v > 0 {
                MUNNY_DIGIT + (v % 10) as usize
            } else {
                BLANK
            };
            v /= 10;
            g
        })
        .collect()
}

/// Clock groups (FUN_140157390: h = t/216000, m = t%216000/3600): minute
/// ones and tens, the colon, then up to 3 hour digits; 9 slots.
fn time_groups(frames: u32) -> Vec<usize> {
    let hours = frames / 216_000;
    let minutes = frames % 216_000 / 3600;
    let mut g = vec![
        TIME_DIGIT + (minutes % 10) as usize,
        TIME_DIGIT + (minutes / 10) as usize,
        COLON,
    ];
    let mut h = hours;
    for k in 0..3 {
        if k > 0 && h == 0 {
            break;
        }
        g.push(TIME_DIGIT + (h % 10) as usize);
        h /= 10;
    }
    g.resize(9, BLANK);
    g
}

/// Players for digit groups, keeping a slot's player when its group is
/// unchanged (a group is only set when it changes).
fn digits(seq: &Sequence, groups: &[usize], mut old: Vec<Player>) -> Vec<Player> {
    old.resize_with(groups.len(), || Player::new(seq, BLANK));
    old.into_iter()
        .zip(groups)
        .map(|(p, &g)| if p.group == g { p } else { Player::new(seq, g) })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits_follow_the_exe_rules() {
        assert_eq!(munny_groups(0), vec![51, 31, 31, 31, 31, 31]);
        assert_eq!(munny_groups(1205), vec![56, 51, 53, 52, 31, 31]);
        // 2 h 05 min: 5, 0, colon, 2, blanks.
        let t = 2 * 216_000 + 5 * 3600 + 59;
        assert_eq!(time_groups(t), vec![66, 61, 71, 63, 31, 31, 31, 31, 31]);
        assert_eq!(
            encode_number("12/30%"),
            vec![0x22, 0x23, 0x4b, 0x24, 0x21, 0x4a]
        );
    }

    #[test]
    fn member_models_follow_the_exe_offsets_and_clock() {
        assert_eq!(model_offset(0, 1), [47., 96.]);
        assert_eq!(model_offset(0, 2), [-2., 96.]);
        assert_eq!(model_offset(1, 2), [96., 96.]);
        assert_eq!(model_offset(2, 3), [178., 96.]);
        assert_eq!(model_time(0., MODEL_LENGTH), 1.);
        assert_eq!(model_time(63., MODEL_LENGTH), 64.);
        assert_eq!(model_time(64., MODEL_LENGTH), 1.);
    }

    #[test]
    fn config_values_round_trip_the_save_bits() {
        // Default new-game config 0x40b: vibration on (bit 0), map off?
        let v = config_values(0x40b, 1);
        assert_eq!(v, [0, 0, 0, 0, 0, 0, 0, 1]);
        assert_eq!(config_flags(0x40b, &v), 0x40b);
        let mut w = v;
        w[3] = 1;
        w[5] = 1;
        w[6] = 1;
        let f = config_flags(0x40b, &w);
        assert_eq!(f & 0x600, 0x200);
        assert_eq!(f & 1, 0);
        assert_eq!(f & 0x40, 0x40);
        assert_eq!(config_values(f, 1), w);
    }

    #[test]
    fn lists_page_and_switch_with_the_exe_codes() {
        let rows: Vec<Id> = (0..8).map(Id).collect();
        let mut l = MenuList::new(rows, 0);
        l.mask = (0x73 & !0x10) | 0x3000 | 0xc_0000;
        l.page = Some(8);
        let p = |trig: u64, repeat: u64| Pad { trig, repeat };
        assert_eq!(l.input(&p(bits::R1, bits::R1)), (Pick::None, true));
        assert_eq!(l.cursor, 7);
        assert_eq!(l.input(&p(bits::R1, bits::R1)), (Pick::None, true));
        assert_eq!(l.cursor, 0);
        assert_eq!(l.input(&p(0, bits::LEFT)), (Pick::Left, false));
        assert_eq!(l.input(&p(bits::DECIDE, bits::DECIDE)), (Pick::None, false));
        assert_eq!(l.input(&p(bits::CANCEL, 0)), (Pick::Cancel, false));
        assert_eq!(pick_sound(Pick::Next, false, false), Some(SOUND_INVALID));
    }
}
