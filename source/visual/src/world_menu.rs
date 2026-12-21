//! The world screens of the menu-task table at 0x1405ba028 (one row per
//! screen, stride 0x18): a field signal opens one through FUN_1403aabe0 →
//! FUN_1402e4570 (the signal list at 0x1405ba140), the camp's pause path
//! hosts it (FUN_1402e4800(10) → FUN_14031a810), and on close
//! FUN_1402f5e50 raises the chosen row's answer as an ordinary signal.
//!
//! Rows 3 (`mu_mi.2ld`, Land of Dragons missions), 4 (`tr_tm.2ld`, Space
//! Paranoids' terminal) and 5 (`hb_co.2ld`, Ansem's Study) share one
//! template (FUN_14030db20 / FUN_14030def0 and their siblings). Row 9
//! (`ca_na.2ld`, Port Royal's helm) is its own (FUN_140318560 /
//! FUN_140318920). The layouts are `file/<lang>/<name>`; texts are in the
//! world's message bar.
use crate::field_command_menu::Font;
use crate::sprite_player::{self, Id, Sprites, Text};
use crate::world_map_menu::anchor;
use data::menu_layout::{Layout, LayoutTask};
use data::sprite_sequence::{Modifiers, Quad};
use std::collections::BTreeMap;

const UP: u64 = 0x10;
const DOWN: u64 = 0x20;
const LEFT: u64 = 0x40;
const RIGHT: u64 = 0x80;
const DECIDE: u64 = 0x4;
const CANCEL: u64 = 0x8;
const START: u64 = 0x100;
const TRIANGLE: u64 = 0x1000;

/// se000 in sound mode 1 (FUN_1402eb7b0(1)).
const SOUND_CURSOR: u32 = 1;
const SOUND_DECIDE: u32 = 2;
const SOUND_BACK: u32 = 4;
const SOUND_REFUSED: u32 = 5;

const TEXT_SIZE: f32 = 15.;
/// `DAT_140743710` for these screens, and the badge above it.
const PRIO_ROW: u32 = 0x753c;
const PRIO_BADGE: u32 = 0x753d;
const PRIO_GLOVE: u32 = 0x754a;

/// The background's scenes (in, out, idle) and the upper layer's.
const BACK: [usize; 3] = [0x1e, 0x1f, 0x20];
const UPPER: [usize; 3] = [0x21, 0x22, 0x23];
/// NEW badge and its seen form (layout groups 0x26 / 0x25).
const BADGES: [usize; 2] = [0x26, 0x25];
/// FUN_1402f6610(hand, 0, 0, layout, 0xf, 0xe, 0): the glove and its dim.
const GLOVE: usize = 0xf;

/// tr's extras while menu flag 9 is set (FUN_14030ff30 / FUN_14030e9a0):
/// the Light Cycle's minigame record (10), the Journal prompt's groups (in,
/// out, idle) and tr message, the record line's groups, their priority, and
/// the sys.bar texts after the number or in its place (kept under their full
/// ids).
const TR_JOURNAL_FLAG: i8 = 9;
const TR_RECORD: usize = 10;
const TR_PROMPT: [usize; 3] = [0x1f, 0x20, 0x21];
const TR_PROMPT_LABEL: u16 = 0x432;
const TR_SCORE: [usize; 3] = [0x27, 0x28, 0x29];
const PRIO_EXTRA: u32 = 0x753b;
pub const SYS_POINTS: u16 = 0xcb98;
pub const SYS_NO_RECORD: u16 = 0xcb9b;
/// Story flag 0x4837 (FUN_1402f5db0): everything shown.
pub const SHOW_ALL: u32 = 0x4837;

/// mu's soldier (FUN_14030e040): Tz::MenuObj slot 0 pasted at 0x7538, object
/// 0x43f on motion 0x86 (variant 2; 0x87 is its fidget, FUN_1402ff480) at
/// projection offset (0xb8, 0x1b9), tilted 8 degrees (+0x840), turned 32
/// (+0x844), depth -345 (+0x858), and tied to the info window's layout
/// (FUN_1402ff940).
const MU_SOLDIER: u16 = 0x43f;
const MU_SOLDIER_MOTION: u16 = 0x86;
const MU_SOLDIER_AT: [f32; 2] = [184., 441.];
const MU_SOLDIER_TILT: f32 = 8.;
const MU_SOLDIER_TURN: f32 = 32.;
const MU_SOLDIER_Z: f32 = -345.;
const PRIO_MODEL: u32 = 0x7538;

/// A row record (0x24 bytes): groups when not under the cursor (in, out,
/// idle) and under it (in, out, idle, decided), the default-cursor byte,
/// the label, three info lines, the footer, the menu flags that must all be
/// set and those that grey it (-1 ends).
#[derive(Clone, Copy, Debug)]
pub struct Record {
    normal: [i16; 4],
    cursor: [i16; 4],
    default: u8,
    label: u16,
    lines: [u16; 3],
    footer: u16,
    need: [i8; 4],
    refuse: [i8; 4],
}

const NORMAL: [i16; 4] = [4, 5, 6, -1];
const CURSOR: [i16; 4] = [0, 1, 3, 2];
const NONE: [i8; 4] = [-1; 4];

const fn rec(default: u8, label: u16, lines: [u16; 3], footer: u16, need: [i8; 4]) -> Record {
    Record {
        normal: NORMAL,
        cursor: CURSOR,
        default,
        label,
        lines,
        footer,
        need,
        refuse: NONE,
    }
}

const fn confirm(groups: [[i16; 4]; 2], default: u8, label: u16, footer: u16) -> Record {
    Record {
        normal: groups[0],
        cursor: groups[1],
        default,
        label,
        lines: [0; 3],
        footer,
        need: NONE,
        refuse: NONE,
    }
}

/// The info window's LayMsg tables (FUN_14036bad0): raw layout groups
/// {in, out, idle} of the three lines and the footer. (The title's text
/// is a blank in all three screens: 0x11e9, 0xcb96, 0xba9.) Layers draw in
/// priority order: background and picture 0x7532, info 0x7533, rows 0x753c,
/// the upper layer 0x7543.
#[derive(Clone, Copy, Debug)]
struct Tables {
    lines: [[usize; 3]; 3],
    footer: [usize; 3],
}

const TABLES: Tables = Tables {
    lines: [[0x36, 0x37, 0x38], [0x39, 0x3a, 0x3b], [0x3c, 0x3d, 0x3e]],
    footer: [0x22, 0x23, 0x24],
};

/// One row-template screen.
#[derive(Clone, Copy, Debug)]
pub struct Spec {
    /// `file/<lang>/<file>` and the world's message bar.
    pub file: &'static str,
    pub bar: &'static str,
    /// The NEW bits' block g (save+0x49d8 bit 8g + i), and the first bit
    /// (the Paradox cups follow the regular ones).
    pub seen: Option<u8>,
    seen_first: usize,
    rows: &'static [Record],
    /// mu: the record a refused row draws with.
    grey: Option<Record>,
    /// tr: row 1 is this one while menu flag 0x44 is set and 0x45 clear
    /// (FUN_140310930), with its own picture and answer.
    alt: Option<(Record, [usize; 3], i32)>,
    confirm: [Record; 2],
    /// Each row's picture scenes (in, out, idle).
    pictures: &'static [[usize; 3]],
    answers: &'static [i32],
    tables: Tables,
    /// FUN_1402eb720(n): the opening sound (bank × 1000 + entry).
    pub open_sound: Option<u32>,
    /// The Coliseum cups: Yes jumps instead of answering.
    cups: Option<Cups>,
    /// The NEW badge's layout groups: new, and seen.
    badges: [usize; 2],
    /// lm: Yes also sets the row's menu flag (FUN_140316890).
    yes_flags: &'static [i8],
}

/// The cups' tables (0x1405bb208.., 0x1405bb210.., 0x1405bb218..): battle
/// program, record index and rounds, by cup.
#[derive(Clone, Copy, Debug)]
pub struct Cups {
    programs: [u16; 4],
    records: [usize; 4],
    rounds: [u32; 4],
}

/// Row 3: Land of Dragons (0x1405bb250..0x1405bb364).
pub const MU_MI: Spec = Spec {
    file: "mu_mi.2ld",
    bar: "mu",
    seen: Some(5),
    seen_first: 0,
    rows: &[
        Record {
            refuse: [3, 6, -1, -1],
            ..rec(0, 0x11eb, [0x11f2, 0x11f3, 0x11f4], 0x1200, [2, -1, -1, -1])
        },
        Record {
            refuse: [4, 6, -1, -1],
            ..rec(0, 0x11ec, [0x11f5, 0x11f6, 0x11f7], 0x1200, [2, -1, -1, -1])
        },
        Record {
            refuse: [5, 6, -1, -1],
            ..rec(0, 0x11ed, [0x11f8, 0x11f9, 0x11fa], 0x1200, [2, -1, -1, -1])
        },
    ],
    grey: Some(Record {
        normal: [11, 12, 13, -1],
        cursor: [7, 8, 10, 9],
        ..rec(0, 0, [0; 3], 0, NONE)
    }),
    alt: None,
    confirm: [
        confirm([[48, 49, 50, -1], [45, 46, 47, -1]], 0, 0x11fe, 0x1201),
        confirm([[48, 49, 50, -1], [45, 46, 47, -1]], 1, 0x11ff, 0x1201),
    ],
    pictures: &[[3, 5, 4], [6, 8, 7], [9, 11, 10]],
    answers: &[0x2f, 0x30, 0x31],
    tables: TABLES,
    open_sound: None,
    badges: BADGES,
    yes_flags: &[],
    cups: None,
};

/// Row 4: Space Paranoids' terminal (0x1405bb380..0x1405bb488).
pub const TR_TM: Spec = Spec {
    file: "tr_tm.2ld",
    bar: "tr",
    seen: Some(2),
    seen_first: 0,
    rows: &[
        rec(1, 0x433, [0x436, 0x437, 0x438], 0x441, NONE),
        rec(0, 0x434, [0x439, 0x43a, 0x43b], 0x441, [8, -1, -1, -1]),
    ],
    grey: None,
    alt: Some((
        Record {
            refuse: [0x45, -1, -1, -1],
            ..rec(
                0,
                0x1f75,
                [0x1f76, 0x1f77, 0x1f78],
                0x441,
                [0x44, -1, -1, -1],
            )
        },
        [9, 11, 10],
        0x3e,
    )),
    confirm: [
        confirm([[51, 52, 53, -1], [48, 49, 50, -1]], 0, 0x43f, 0x442),
        confirm([[51, 52, 53, -1], [48, 49, 50, -1]], 1, 0x440, 0x442),
    ],
    pictures: &[[0, 2, 1], [3, 5, 4]],
    answers: &[0x3c, 0x3d],
    tables: Tables {
        lines: [[0x39, 0x3a, 0x3b], [0x3c, 0x3d, 0x3e], [0x3f, 0x40, 0x41]],
        footer: [0x22, 0x23, 0x24],
    },
    open_sound: Some(0x465e),
    badges: BADGES,
    yes_flags: &[],
    cups: None,
};

/// Row 5: Ansem's Study (0x1405bb4a0..0x1405bb59c).
pub const HB_CO: Spec = Spec {
    file: "hb_co.2ld",
    bar: "hb",
    seen: Some(7),
    seen_first: 0,
    rows: &[
        rec(1, 0xbaa, [0xbad, 0xbae, 0xbaf], 0xbb8, NONE),
        rec(0, 0xbab, [0xbb0, 0xbb1, 0xbb2], 0xbb8, [0x26, -1, -1, -1]),
        rec(0, 0xbac, [0xbb3, 0xbb4, 0xbb5], 0xbb8, [0x26, 0x27, -1, -1]),
    ],
    grey: None,
    alt: None,
    confirm: [
        confirm([[48, 49, 50, -1], [45, 46, 47, -1]], 0, 0xbb6, 0xbb9),
        confirm([[48, 49, 50, -1], [45, 46, 47, -1]], 1, 0xbb7, 0xbb9),
    ],
    pictures: &[[0, 2, 1], [3, 5, 4], [6, 8, 7]],
    answers: &[0x3c, 0x3d, 0x3e],
    tables: TABLES,
    open_sound: Some(0x1396),
    badges: BADGES,
    yes_flags: &[],
    cups: None,
};

/// Row 0: the training with Phil (0x1405baf40..0x1405bb018). Practice
/// hides when menu flag 1 is set without 0x76.
pub const HE_FT: Spec = Spec {
    file: "he_ft.2ld",
    bar: "he",
    seen: None,
    seen_first: 0,
    rows: &[
        rec(1, 0xf84, [0xf86, 0xf87, 0xf88], 0xf8e, NONE),
        rec(0, 0xf85, [0xf89, 0xf8a, 0xf8b], 0xf8e, [1, -1, -1, -1]),
    ],
    grey: None,
    alt: None,
    confirm: [
        confirm(
            [[0x33, 0x34, 0x35, -1], [0x30, 0x31, 0x32, -1]],
            0,
            0xf8c,
            0xf8f,
        ),
        confirm(
            [[0x33, 0x34, 0x35, -1], [0x30, 0x31, 0x32, -1]],
            1,
            0xf8d,
            0xf8f,
        ),
    ],
    pictures: &[[0, 2, 1], [3, 5, 4]],
    answers: &[0x2e, 0x2f],
    tables: Tables {
        lines: [[0x39, 0x3a, 0x3b], [0x3c, 0x3d, 0x3e], [0x3f, 0x40, 0x41]],
        footer: [0x22, 0x23, 0x24],
    },
    open_sound: None,
    badges: BADGES,
    yes_flags: &[],
    cups: None,
};

const fn cup(
    normal: [i16; 4],
    cursor: [i16; 4],
    default: u8,
    label: u16,
    lines: u16,
    flag: i8,
) -> Record {
    Record {
        normal,
        cursor,
        default,
        label,
        lines: [lines, lines + 1, lines + 2],
        footer: 0xfcb,
        need: [flag, -1, -1, -1],
        refuse: NONE,
    }
}

const CUP_CONFIRM: [Record; 2] = [
    confirm(
        [[0x5d, 0x5e, 0x5f, -1], [0x5a, 0x5b, 0x5c, -1]],
        0,
        0xfc9,
        0x4c17,
    ),
    confirm(
        [[0x5d, 0x5e, 0x5f, -1], [0x5a, 0x5b, 0x5c, -1]],
        1,
        0xfca,
        0x4c17,
    ),
];
const CUP_TABLES: Tables = Tables {
    lines: [[0x64, 0x65, 0x66], [0x67, 0x68, 0x69], [0x6a, 0x6b, 0x6c]],
    footer: [0x4f, 0x50, 0x51],
};

/// Rows 1 and 2: the Coliseum cups (0x1405bb040..0x1405bb230); `he_co2`
/// when Hades opened it (signal 0x16, FUN_14030cc50).
pub const HE_CO: Spec = Spec {
    file: "he_co.2ld",
    bar: "he",
    seen: Some(4),
    seen_first: 0,
    rows: &[
        cup([0x11, 0x16, 0x2a, -1], [0, 1, 2, 2], 1, 0xf99, 0xfa5, 0x61),
        cup([0x12, 0x17, 0x2b, -1], [3, 4, 5, 5], 0, 0xf9a, 0xfa8, 0x69),
        cup([0x13, 0x18, 0x2c, -1], [6, 7, 8, 8], 0, 0xf9b, 0xfab, 0x63),
        cup(
            [0x14, 0x19, 0x2d, -1],
            [9, 10, 11, 11],
            0,
            0xf9c,
            0xfae,
            0x64,
        ),
    ],
    grey: None,
    alt: None,
    confirm: CUP_CONFIRM,
    pictures: &[[0, 2, 1], [3, 5, 4], [6, 8, 7], [9, 0xb, 0xa]],
    answers: &[0; 4],
    tables: CUP_TABLES,
    open_sound: None,
    badges: BADGES,
    yes_flags: &[],
    cups: Some(Cups {
        programs: [0xbd, 0xbe, 0xbf, 0xc0],
        records: [0, 1, 2, 3],
        rounds: [10; 4],
    }),
};

/// Row 6: the job board (`tt_pt.2ld`, 0x1405bb5c0..0x1405bb758). Station
/// Plaza (tt06) shows board A, anywhere else board B (FUN_140313bc0:
/// `DAT_140717009 != 6`); B's NEW bits follow A's.
const TT_PT_CONFIRM: [Record; 2] = [
    confirm(
        [[0x33, 0x34, 0x35, -1], [0x30, 0x31, 0x32, -1]],
        0,
        0xb64,
        0xb67,
    ),
    confirm(
        [[0x33, 0x34, 0x35, -1], [0x30, 0x31, 0x32, -1]],
        1,
        0xb65,
        0xb67,
    ),
];
const TT_PT_TABLES: Tables = Tables {
    lines: [[0x39, 0x3a, 0x3b], [0x3c, 0x3d, 0x3e], [0x3f, 0x40, 0x41]],
    footer: [0x22, 0x23, 0x24],
};

pub const TT_PT_A: Spec = Spec {
    file: "tt_pt.2ld",
    bar: "tt",
    seen: Some(0),
    seen_first: 0,
    rows: &[
        rec(1, 0xb48, [0xb4f, 0xb50, 0xb51], 0xb66, NONE),
        rec(0, 0xb49, [0xb52, 0xb53, 0xb54], 0xb66, NONE),
        rec(0, 0xb4a, [0xb55, 0xb56, 0xb57], 0xb66, NONE),
    ],
    grey: None,
    alt: None,
    confirm: TT_PT_CONFIRM,
    pictures: &[[0, 2, 1], [3, 5, 4], [6, 8, 7]],
    answers: &[0x3c, 0x3d, 0x3e],
    tables: TT_PT_TABLES,
    open_sound: None,
    badges: BADGES,
    yes_flags: &[],
    cups: None,
};

pub const TT_PT_B: Spec = Spec {
    file: "tt_pt.2ld",
    bar: "tt",
    seen: Some(0),
    seen_first: 3,
    rows: &[
        rec(0, 0xb4b, [0xb58, 0xb59, 0xb5a], 0xb66, NONE),
        rec(0, 0xb4c, [0xb5b, 0xb5c, 0xb5d], 0xb66, NONE),
        rec(0, 0xb4d, [0xb5e, 0xb5f, 0xb60], 0xb66, NONE),
    ],
    grey: None,
    alt: None,
    confirm: TT_PT_CONFIRM,
    pictures: &[[9, 0xb, 0xa], [0xc, 0xe, 0xd], [0xf, 0x11, 0x10]],
    answers: &[0x3f, 0x40, 0x41],
    tables: TT_PT_TABLES,
    open_sound: None,
    badges: BADGES,
    yes_flags: &[],
    cups: None,
};

/// The job board for an area (tt06 or elsewhere).
pub fn job_board(area: u8) -> &'static Spec {
    if area == 6 { &TT_PT_A } else { &TT_PT_B }
}

pub const HE_CO2: Spec = Spec {
    file: "he_co2.2ld",
    bar: "he",
    seen: Some(4),
    seen_first: 4,
    rows: &[
        cup([0x11, 0x16, 0x2a, -1], [0, 1, 2, 2], 1, 0xf9f, 0xfb7, 0x65),
        cup([0x12, 0x17, 0x2b, -1], [3, 4, 5, 5], 0, 0xfa0, 0xfba, 0x6a),
        cup([0x13, 0x18, 0x2c, -1], [6, 7, 8, 8], 0, 0xfa1, 0xfbd, 0x67),
        cup(
            [0x14, 0x19, 0x2d, -1],
            [9, 10, 11, 11],
            0,
            0xfa2,
            0xfc0,
            0x68,
        ),
    ],
    grey: None,
    alt: None,
    confirm: CUP_CONFIRM,
    pictures: &[
        [0xc, 0xe, 0xd],
        [0xf, 0x11, 0x10],
        [0x12, 0x14, 0x13],
        [0x15, 0x17, 0x16],
    ],
    answers: &[0; 4],
    tables: CUP_TABLES,
    open_sound: None,
    badges: BADGES,
    yes_flags: &[],
    cups: Some(Cups {
        programs: [0xc1, 0xc2, 0xc3, 0xc4],
        records: [4, 5, 6, 7],
        rounds: [10, 10, 10, 50],
    }),
};

/// Atlantica's song select (`lm_al.2ld`, signal 0x64, FUN_1403164c0 and
/// its task FUN_140316890; tables 0x1405bb7a0..). The songs follow menu
/// flags 0x1d..0x20; Yes sets the song's flag 0x17..0x1b.
const LM_AL_CONFIRM: [Record; 2] = [
    confirm(
        [[0x2d, 0x2e, 0x2f, -1], [0x2a, 0x2b, 0x2c, -1]],
        0,
        0x14d3,
        0x14d6,
    ),
    confirm(
        [[0x2d, 0x2e, 0x2f, -1], [0x2a, 0x2b, 0x2c, -1]],
        1,
        0x14d4,
        0x14d6,
    ),
];

pub const LM_AL: Spec = Spec {
    file: "lm_al.2ld",
    bar: "lm",
    seen: Some(6),
    seen_first: 0,
    rows: &[
        rec(1, 0x14bf, [0x14c4, 0x14c5, 0x14c6], 0x14d5, NONE),
        rec(
            0,
            0x14c0,
            [0x14c7, 0x14c8, 0x14c9],
            0x14d5,
            [0x1d, -1, -1, -1],
        ),
        rec(
            0,
            0x14c1,
            [0x14ca, 0x14cb, 0x14cc],
            0x14d5,
            [0x1e, -1, -1, -1],
        ),
        rec(
            0,
            0x14c2,
            [0x14cd, 0x14ce, 0x14cf],
            0x14d5,
            [0x1f, -1, -1, -1],
        ),
        rec(
            0,
            0x14c3,
            [0x14d0, 0x14d1, 0x14d2],
            0x14d5,
            [0x20, -1, -1, -1],
        ),
    ],
    grey: None,
    alt: None,
    confirm: LM_AL_CONFIRM,
    pictures: &[
        [0, 2, 1],
        [3, 5, 4],
        [6, 8, 7],
        [9, 0xb, 0xa],
        [0xc, 0xe, 0xd],
    ],
    answers: &[0x3c, 0x3d, 0x3e, 0x3f, 0x40],
    tables: Tables {
        lines: [[0x33, 0x34, 0x35], [0x36, 0x37, 0x38], [0x39, 0x3a, 0x3b]],
        footer: [0x1f, 0x20, 0x21],
    },
    open_sound: Some(0x2ef6),
    badges: [0x23, 0x22],
    yes_flags: &[0x17, 0x18, 0x19, 0x1a, 0x1b],
    cups: None,
};

/// Which screen a signal opens (0x1405ba140's rows 3, 4, 5 and 9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Rows(&'static str),
    Ship,
    /// Agrabah's carpet pages (`al_ca.2ld`).
    Pages,
    /// Pence's map of the wonders (`tt_my.2ld`).
    Wonders,
}

pub fn for_signal(signal: i32) -> Option<Kind> {
    match signal {
        0x4f => Some(Kind::Rows("mu_mi")),
        0x57 => Some(Kind::Rows("tr_tm")),
        0x58 => Some(Kind::Rows("hb_co")),
        0x46 => Some(Kind::Rows("he_ft")),
        0x59 => Some(Kind::Rows("he_co.")),
        0x16 => Some(Kind::Rows("he_co2")),
        0x62 => Some(Kind::Rows("tt_pt")),
        0x64 => Some(Kind::Rows("lm_al")),
        0x76 => Some(Kind::Ship),
        0x81 => Some(Kind::Pages),
        0x65 => Some(Kind::Wonders),
        _ => None,
    }
}

pub fn spec(name: &str) -> Option<&'static Spec> {
    [&MU_MI, &TR_TM, &HB_CO, &HE_FT, &HE_CO, &HE_CO2, &LM_AL]
        .into_iter()
        .find(|s| s.file.starts_with(name))
}

/// The sys.bar texts a row screen draws (tr's record line).
pub fn sys_messages(spec: &Spec) -> Vec<u16> {
    if spec.file == TR_TM.file {
        vec![SYS_POINTS, SYS_NO_RECORD]
    } else {
        Vec::new()
    }
}

/// Every message a row screen shows.
pub fn messages(spec: &Spec) -> Vec<u16> {
    let mut out = Vec::new();
    let all = spec
        .rows
        .iter()
        .chain(spec.alt.iter().map(|a| &a.0))
        .chain(spec.confirm.iter());
    for r in all {
        out.extend([r.label, r.footer]);
        out.extend(r.lines);
    }
    if spec.file == TR_TM.file {
        out.push(TR_PROMPT_LABEL);
    }
    out.retain(|&id| id != 0);
    out.sort_unstable();
    out.dedup();
    out
}

/// What the screen reads of the save and gives back.
#[derive(Clone, Debug, Default)]
pub struct State {
    /// Menu flags (save+0x2390, FUN_1403e38f0) by number.
    pub menu_flags: Vec<bool>,
    /// Story flags the ship's start reads (FUN_14039a980).
    pub story_flags: Vec<u32>,
    /// save+0x49d8 .. +0x49e0: the NEW bits.
    pub seen: [u8; 8],
    /// The answer, raised when the screen is gone (0 = none).
    pub answer: i32,
    /// The minigame records (save+0x3db4: state, value; FUN_1403e6690).
    pub records: Vec<(u8, u32)>,
    /// A cup's Yes (FUN_14030a3b0): its battle program and the starting
    /// round as the entrance.
    pub jump: Option<(u16, u8)>,
    /// Menu flags the screen set (lm's Yes), for the save.
    pub flags_set: Vec<u8>,
    /// The list cursor a return from the journal restores (FUN_14030ff30
    /// pops the one FUN_1402e4ec0 queued).
    pub resume_cursor: Option<usize>,
}

impl State {
    fn flag(&self, f: i8) -> bool {
        f >= 0 && self.menu_flags.get(f as usize).copied().unwrap_or(false)
    }
}

fn seen(s: &State, g: u8, i: usize) -> bool {
    let b = usize::from(g) * 8 + i;
    s.seen.get(b / 8).is_some_and(|v| v >> (b % 8) & 1 != 0)
}

fn mark_seen(s: &mut State, g: u8, i: usize) {
    let b = usize::from(g) * 8 + i;
    if let Some(v) = s.seen.get_mut(b / 8) {
        *v |= 1 << (b % 8);
    }
}

fn text(bytes: Vec<u8>, align: u8) -> Text {
    let mut t = Text::new(bytes, TEXT_SIZE);
    t.group_position = false;
    t.align = align;
    t
}

fn group(g: i16) -> Option<usize> {
    (g >= 0).then_some(g as usize)
}

/// The row-template screen (rows 3, 4, 5).
pub struct RowMenu {
    pub spec: &'static Spec,
    pub state: State,
    messages: BTreeMap<u16, Vec<u8>>,
    back: LayoutTask,
    picture: LayoutTask,
    upper: LayoutTask,
    sprites: Sprites,
    /// The shown rows: (slot, record, refused, answer, picture).
    rows: Vec<(usize, Record, bool, i32, [usize; 3])>,
    row_ids: Vec<Id>,
    badges: Vec<Option<Id>>,
    cursor: usize,
    confirm: Option<(Vec<Id>, usize)>,
    glove: Option<Id>,
    /// 0 the list, 1 the confirm; substate 0 in, 1 idle, 2 leaving.
    page: u8,
    substate: u8,
    exit: bool,
    /// The record whose lines the info window shows.
    info: Record,
    pub sound_playing: bool,
    /// Each cup row's starting round (`DAT_140beee80` +0x46e0).
    starts: Vec<u32>,
    /// tr's Journal prompt and Light Cycle record line, and whether the
    /// list takes Triangle (list key 0x200).
    prompt: Option<Id>,
    score: Option<Id>,
    triangle: bool,
    /// Triangle was pressed on this row: the journal opens on its
    /// Minigames page (kind 3) under the curtain, and the screen comes back
    /// on this row after it.
    pub journal: Option<usize>,
    /// The screen's model (mu's soldier) for the host's model target: asked
    /// once, ready when posed; the frames it has been up and the info
    /// window's alpha it takes.
    pub wanted_model: Option<(u16, u16)>,
    pub model_ready: Option<(u16, u16)>,
    model_ticks: u32,
    model_alpha: f32,
}

impl Spec {
    /// The signals the screen's rows answer with (the alternative row's
    /// too), for an unattended run that looks for the screen of a signal.
    pub fn answers(&self) -> Vec<i32> {
        self.answers
            .iter()
            .copied()
            .chain(self.alt.map(|(_, _, a)| a))
            .filter(|&a| a != 0)
            .collect()
    }
}

impl RowMenu {
    /// [Test aid] The press that goes on toward choosing the row that
    /// answers with `answer` and saying Yes: Up or Down to the row, Decide,
    /// Left to Yes, Decide. None when no row that can be chosen answers so.
    pub fn press_toward(&self, answer: i32) -> Option<u64> {
        if self.page != 0 {
            let at_yes = self.confirm.as_ref().is_none_or(|(_, c)| *c == 0);
            return Some(if at_yes { DECIDE } else { LEFT });
        }
        let row = self.rows.iter().position(|r| r.3 == answer && !r.2)?;
        Some(match self.cursor.cmp(&row) {
            std::cmp::Ordering::Equal => DECIDE,
            std::cmp::Ordering::Less => DOWN,
            std::cmp::Ordering::Greater => UP,
        })
    }
    /// FUN_14030cbc0: a cup's start can be picked once it was cleared, or
    /// the Hades Paradox Cup's past round 10. (count, step).
    fn selector(&self, k: usize) -> Option<(u32, u32)> {
        let cups = self.spec.cups?;
        let c = self.rows.get(k)?.0;
        let (state, value) = self
            .state
            .records
            .get(cups.records[c])
            .copied()
            .unwrap_or_default();
        let rounds = cups.rounds[c];
        if state == 3 {
            Some((rounds, 1))
        } else if rounds == 50 && state == 2 && value > 9 {
            Some((value / 10 * 10 + 1, 10))
        } else {
            None
        }
    }

    /// The start and init (FUN_14030db20, FUN_14030e040 and siblings).
    pub fn open(
        layout: &Layout,
        spec: &'static Spec,
        state: State,
        messages: BTreeMap<u16, Vec<u8>>,
    ) -> (Self, Vec<u32>) {
        let mut rows = Vec::new();
        let mut default = 0;
        let resume = state.resume_cursor;
        for (i, r) in spec.rows.iter().enumerate() {
            let (mut r, mut picture, mut answer) = (
                *r,
                spec.pictures[i.min(spec.pictures.len() - 1)],
                spec.answers[i],
            );
            if i == 1
                && let Some((alt, p, a)) = spec.alt
                && state.flag(0x44)
                && !state.flag(0x45)
            {
                (r, picture, answer) = (alt, p, a);
            }
            if !r.need.iter().filter(|&&f| f >= 0).all(|&f| state.flag(f)) {
                continue;
            }
            if spec.file == HE_FT.file && i == 0 && state.flag(1) && !state.flag(0x76) {
                continue;
            }
            let refused = r.refuse.iter().any(|&f| state.flag(f));
            if r.default != 0 {
                default = rows.len();
            }
            rows.push((i, r, refused, answer, picture));
        }
        if let Some(c) = resume.filter(|&c| c < rows.len()) {
            default = c;
        }
        let starts = vec![0; rows.len()];
        let seq = &layout.sequences[0];
        let mut m = Self {
            starts,
            prompt: None,
            score: None,
            triangle: false,
            journal: None,
            wanted_model: (spec.file == MU_MI.file).then_some((MU_SOLDIER, MU_SOLDIER_MOTION)),
            model_ready: None,
            model_ticks: 0,
            model_alpha: 0.,
            spec,
            state,
            messages,
            back: LayoutTask::new(layout, BACK[0]),
            picture: LayoutTask::new(layout, 0),
            upper: LayoutTask::new(layout, UPPER[0]),
            sprites: Sprites::default(),
            rows,
            row_ids: Vec::new(),
            badges: Vec::new(),
            cursor: default,
            confirm: None,
            glove: None,
            page: 0,
            substate: 0,
            exit: false,
            info: spec.rows[0],
            // Back from the journal, FUN_14030fc70 stops the opening sound
            // at once.
            sound_playing: spec.open_sound.is_some() && resume.is_none(),
        };
        m.back.set_scene(BACK[0], Some(BACK[2]));
        m.upper.set_scene(UPPER[0], Some(UPPER[2]));
        if let Some(&(_, r, ..)) = m.rows.get(m.cursor) {
            m.info = r;
        }
        m.build_rows(seq);
        m.show_picture();
        m.extras(seq);
        let sounds = if resume.is_none() {
            spec.open_sound.into_iter().collect()
        } else {
            Vec::new()
        };
        (m, sounds)
    }

    /// The soldier for the host to pose (`journal::ModelView`).
    pub fn model_view(&self) -> Option<crate::pause_menu::journal::ModelView> {
        if self.spec.file != MU_MI.file || self.done() {
            return None;
        }
        Some(crate::pause_menu::journal::ModelView {
            object: MU_SOLDIER,
            motion: MU_SOLDIER_MOTION,
            at: MU_SOLDIER_AT,
            turn: MU_SOLDIER_TURN,
            tilt: MU_SOLDIER_TILT,
            scale: 1.,
            z: MU_SOLDIER_Z,
            drop: 0.,
            hidden_parts: 0,
            ticks: self.model_ticks,
            alpha: self.model_alpha,
            prio: PRIO_MODEL,
        })
    }

    /// The info window's alpha: its first line's anchor.
    fn info_alpha(&self, layout: &Layout) -> f32 {
        self.spec.tables.lines[0]
            .iter()
            .find_map(|&g| {
                [&self.back, &self.upper, &self.picture]
                    .iter()
                    .find_map(|t| anchor(layout, t, g))
            })
            .map_or(0., |a| a.color[3])
    }

    /// FUN_140310930: tr's row 1 is the alternative one.
    fn alt_row(&self) -> bool {
        self.spec.alt.is_some() && self.state.flag(0x44) && !self.state.flag(0x45)
    }

    /// tr while menu flag 9 is set (FUN_14030ff30 / FUN_14030e9a0): once
    /// the Light Cycle record's state is 2 or more (or story flag 0x4837 is
    /// set), the list takes Triangle (list key 0x200) and the Journal prompt
    /// shows; the record line ("%d" and the points text when its state is 3,
    /// else the no-record text) is drawn except while the cursor is on the
    /// first row.
    fn extras(&mut self, seq: &data::sprite_sequence::Sequence) {
        if self.spec.file != TR_TM.file || !self.state.flag(TR_JOURNAL_FLAG) {
            return;
        }
        let (state, value) = self
            .state
            .records
            .get(TR_RECORD)
            .copied()
            .unwrap_or_default();
        if state >= 2 || self.state.story_flags.contains(&SHOW_ALL) {
            self.triangle = true;
            let label = self.msg(TR_PROMPT_LABEL);
            let id = self.sprites.create(
                seq,
                PRIO_EXTRA,
                0,
                TR_PROMPT[0],
                Some(TR_PROMPT[2]),
                Some(text(label, 2)),
            );
            self.prompt = Some(id);
        }
        let bytes = if state == 3 {
            let mut v = crate::pause_menu::encode_number(&value.to_string());
            v.extend(self.msg(SYS_POINTS));
            v
        } else {
            self.msg(SYS_NO_RECORD)
        };
        let id = self.sprites.create(
            seq,
            PRIO_EXTRA,
            0,
            TR_SCORE[0],
            Some(TR_SCORE[2]),
            Some(text(bytes, 2)),
        );
        // FUN_140166bd0(100) on the line's tag.
        self.sprites.get_mut(id).hidden = self.cursor == 0;
        self.score = Some(id);
    }

    fn msg(&self, id: u16) -> Vec<u8> {
        self.messages.get(&id).cloned().unwrap_or_default()
    }

    fn groups_of(&self, k: usize) -> ([i16; 4], [i16; 4]) {
        let (_, r, refused, ..) = self.rows[k];
        match self.spec.grey.filter(|_| refused) {
            Some(g) => (g.normal, g.cursor),
            None => (r.normal, r.cursor),
        }
    }

    /// Rows centred: y = -(h × count)/2 + j × h (FUN_14016b2a0).
    fn build_rows(&mut self, seq: &data::sprite_sequence::Sequence) {
        let count = self.rows.len();
        let h = self
            .rows
            .first()
            .and_then(|_| group(self.groups_of(0).0[0]))
            .map_or(0., |g| seq.groups[g].ui_padding as f32);
        for k in 0..count {
            let (normal, cursor) = self.groups_of(k);
            let set = if k == self.cursor { cursor } else { normal };
            let (Some(g), q) = (group(set[0]), group(set[2])) else {
                continue;
            };
            let label = self.msg(self.rows[k].1.label);
            let id = self
                .sprites
                .create(seq, PRIO_ROW, 0, g, q, Some(text(label, 0)));
            let y = -(h * count as f32) / 2. + k as f32 * h;
            self.sprites.get_mut(id).offset = [0., y];
            self.row_ids.push(id);
        }
        self.badges = vec![None; count];
    }

    fn show_picture(&mut self) {
        if let Some(&(.., p)) = self.rows.get(self.cursor) {
            self.picture.set_scene(p[0], Some(p[2]));
        }
    }

    /// FUN_14030e700: the NEW badges, the cursor's marked seen.
    fn badges(&mut self, seq: &data::sprite_sequence::Sequence) {
        for k in 0..self.rows.len() {
            let slot = self.rows[k].0;
            let row = self.row_ids[k];
            let Some(g) = self.spec.seen else {
                return;
            };
            let bit = slot + self.spec.seen_first;
            let unseen = !seen(&self.state, g, bit);
            if k == self.cursor && unseen {
                mark_seen(&mut self.state, g, bit);
            }
            let want = if !unseen {
                None
            } else if k == self.cursor {
                Some(self.spec.badges[1])
            } else {
                Some(self.spec.badges[0])
            };
            match (self.badges[k], want) {
                (None, Some(g)) => {
                    let b = self.sprites.create(seq, PRIO_BADGE, 0, g, None, None);
                    self.sprites.attach(b, row);
                    self.sprites.get_mut(b).die_with_parent = true;
                    let gg = &seq.groups[self.sprites.get(row).player.group];
                    self.sprites.get_mut(b).offset =
                        [gg.light_position_x as f32, gg.text_position_y as f32];
                    self.badges[k] = Some(b);
                }
                (Some(b), Some(g)) if self.sprites.get(b).player.group != g => {
                    self.sprites.set(seq, b, g, None);
                }
                _ => {}
            }
        }
    }

    fn set_row(&mut self, seq: &data::sprite_sequence::Sequence, k: usize, cursor: bool) {
        let (normal, cur) = self.groups_of(k);
        let set = if cursor { cur } else { normal };
        if let (Some(&id), Some(g)) = (self.row_ids.get(k), group(set[2]))
            && self.sprites.alive(id)
        {
            self.sprites.set(seq, id, g, None);
        }
    }

    fn start_exit(&mut self, seq: &data::sprite_sequence::Sequence) {
        self.exit = true;
        self.back.set_scene(BACK[1], None);
        self.upper.set_scene(UPPER[1], None);
        if let Some(&(.., p)) = self.rows.get(self.cursor) {
            self.picture.set_scene(p[1], None);
        }
        for k in 0..self.rows.len() {
            let (normal, cur) = self.groups_of(k);
            let set = if k == self.cursor { cur } else { normal };
            if let (Some(&id), Some(g)) = (self.row_ids.get(k), group(set[1]))
                && self.sprites.alive(id)
            {
                self.sprites.close(seq, id, g);
            }
        }
        self.close_confirm(seq);
        if let Some(g) = self.glove.take() {
            self.sprites.kill(g);
        }
        // FUN_140300c50: the prompt and the record line close too.
        for (id, out) in [(self.prompt, TR_PROMPT[1]), (self.score, TR_SCORE[1])] {
            if let Some(id) = id.filter(|&id| self.sprites.alive(id)) {
                self.sprites.close(seq, id, out);
            }
        }
    }

    fn open_confirm(&mut self, seq: &data::sprite_sequence::Sequence) {
        let mut ids = Vec::new();
        let mut cursor = 0;
        for (i, r) in self.spec.confirm.iter().enumerate() {
            if r.default != 0 {
                cursor = i;
            }
            let set = if i == cursor && r.default != 0 {
                r.cursor
            } else {
                r.normal
            };
            let Some(g) = group(set[0]) else { continue };
            let id = self.sprites.create(
                seq,
                PRIO_ROW,
                0,
                g,
                group(set[2]),
                Some(text(self.msg(r.label), 0)),
            );
            // FUN_1402f8db0: Yes and No side by side [I].
            let pitch = seq.groups[g].ui_padding as f32;
            self.sprites.get_mut(id).offset = [pitch * i as f32, 0.];
            ids.push(id);
        }
        self.info = self.spec.confirm[cursor];
        self.confirm = Some((ids, cursor));
        self.page = 1;
        self.substate = 0;
    }

    fn close_confirm(&mut self, seq: &data::sprite_sequence::Sequence) {
        let Some((ids, cursor)) = self.confirm.as_ref() else {
            return;
        };
        for (i, &id) in ids.iter().enumerate() {
            let r = self.spec.confirm[i];
            let set = if i == *cursor { r.cursor } else { r.normal };
            if self.sprites.alive(id)
                && let Some(g) = group(set[1])
            {
                self.sprites.close(seq, id, g);
            }
        }
    }

    /// One frame (FUN_14030d1d0 / FUN_14030d040 then the draw's
    /// bookkeeping). Returns the sounds.
    pub fn frame(&mut self, layout: &Layout, trig: u64, repeat: u64) -> Vec<u32> {
        let seq = &layout.sequences[0];
        let mut sounds = Vec::new();
        if !self.exit && self.journal.is_none() {
            if self.sound_playing && trig != 0 {
                // FUN_1402eb840(0): the first press stops the opening sound.
                self.sound_playing = false;
            }
            match self.page {
                0 => self.list_tick(seq, trig, repeat, &mut sounds),
                _ => self.confirm_tick(seq, trig, repeat, &mut sounds),
            }
        }
        for t in [&mut self.back, &mut self.picture, &mut self.upper] {
            t.update(layout, 1.);
        }
        self.sprites.update(seq);
        self.place_glove(seq);
        self.model_ticks += 1;
        self.model_alpha = self.info_alpha(layout);
        sounds
    }

    fn list_tick(
        &mut self,
        seq: &data::sprite_sequence::Sequence,
        trig: u64,
        repeat: u64,
        sounds: &mut Vec<u32>,
    ) {
        let n = self.rows.len();
        if self.substate == 0 {
            if trig != 0 {
                // Any press before the list settles skips to idle.
                self.back.set_scene(BACK[2], None);
                self.upper.set_scene(UPPER[2], None);
            }
            if self.back.scene == BACK[2] || self.back.dead {
                self.substate = 1;
                self.badges(seq);
            }
            return;
        }
        let before = self.cursor;
        if n > 0 && repeat & UP != 0 {
            if self.cursor > 0 {
                self.cursor -= 1;
            } else if trig & UP != 0 {
                self.cursor = n - 1;
            }
        } else if n > 0 && repeat & DOWN != 0 {
            if self.cursor + 1 < n {
                self.cursor += 1;
            } else if trig & DOWN != 0 {
                self.cursor = 0;
            }
        }
        if self.cursor != before {
            sounds.push(SOUND_CURSOR);
            self.set_row(seq, before, false);
            self.set_row(seq, self.cursor, true);
            // The picture jumps to the new row's idle scene.
            if let Some(&(.., p)) = self.rows.get(self.cursor) {
                self.picture.set_scene(p[2], None);
            }
            self.info = self.rows[self.cursor].1;
            self.badges(seq);
            // FUN_14030f4b0: the record line shows on the Light Cycle's row
            // (FUN_140167470 / FUN_140166bd0 by tag), not on the alternative
            // one.
            if let Some(s) = self.score
                && !self.alt_row()
            {
                self.sprites.get_mut(s).hidden = self.cursor != 1;
            }
            return;
        }
        // FUN_14030a620 cases -0xc / -0xd: the starting round.
        if let Some((count, step)) = self.selector(self.cursor)
            && repeat & (LEFT | RIGHT) != 0
        {
            let s = self.starts[self.cursor];
            let last = count.saturating_sub(1) / step * step;
            let next = if repeat & LEFT != 0 {
                if s >= step {
                    s - step
                } else if trig & LEFT != 0 {
                    last
                } else {
                    s
                }
            } else if s + step <= last {
                s + step
            } else if trig & RIGHT != 0 {
                0
            } else {
                s
            };
            if next != s {
                self.starts[self.cursor] = next;
                sounds.push(SOUND_CURSOR);
            }
            return;
        }
        if trig & DECIDE != 0 && n > 0 {
            if self.rows[self.cursor].2 {
                sounds.push(SOUND_REFUSED);
                return;
            }
            sounds.push(SOUND_DECIDE);
            self.open_confirm(seq);
        } else if trig & (CANCEL | START) != 0 {
            sounds.push(SOUND_BACK);
            self.start_exit(seq);
        } else if trig & TRIANGLE != 0 && self.triangle {
            // FUN_14030ecd0's -6: the decide sound (FUN_1402f6270), the
            // cursor queued (FUN_1402e4ec0), journal kind 3 (FUN_1402e4930)
            // and the menu queue's curtain (FUN_14031ad20(2) /
            // FUN_14031adc0).
            sounds.push(SOUND_DECIDE);
            self.journal = Some(self.cursor);
        }
    }

    fn confirm_tick(
        &mut self,
        seq: &data::sprite_sequence::Sequence,
        trig: u64,
        repeat: u64,
        sounds: &mut Vec<u32>,
    ) {
        let Some((ids, cursor)) = self.confirm.clone() else {
            return;
        };
        if self.substate == 2 {
            if ids.iter().all(|&i| !self.sprites.alive(i)) {
                self.confirm = None;
                self.info = self.rows[self.cursor].1;
                self.page = 0;
                self.substate = 1;
            }
            return;
        }
        self.substate = 1;
        // FUN_1402f8eb0(confirm, 0x40, 0x80): Left back, Right on.
        let mut c = cursor;
        if repeat & LEFT != 0 && c > 0 {
            c -= 1;
        } else if repeat & RIGHT != 0 && c + 1 < ids.len() {
            c += 1;
        }
        if c != cursor {
            sounds.push(SOUND_CURSOR);
            for (i, &id) in ids.iter().enumerate() {
                let r = self.spec.confirm[i];
                let set = if i == c { r.cursor } else { r.normal };
                if let Some(g) = group(set[2]) {
                    self.sprites.set(seq, id, g, None);
                }
            }
            self.info = self.spec.confirm[c];
            self.confirm = Some((ids, c));
            return;
        }
        if trig & DECIDE != 0 {
            sounds.push(SOUND_DECIDE);
            if c == 0 {
                match self.spec.cups {
                    Some(cups) => {
                        let c = self.rows[self.cursor].0;
                        let start = self.starts[self.cursor];
                        self.state.jump = Some((cups.programs[c], (start + 1) as u8));
                    }
                    None => {
                        self.state.answer = self.rows[self.cursor].3;
                        let slot = self.rows[self.cursor].0;
                        if let Some(&f) = self.spec.yes_flags.get(slot)
                            && !self.state.flag(f)
                        {
                            if let Some(m) = self.state.menu_flags.get_mut(f as usize) {
                                *m = true;
                            }
                            self.state.flags_set.push(f as u8);
                        }
                    }
                }
                self.start_exit(seq);
            } else {
                self.close_confirm(seq);
                self.substate = 2;
            }
        } else if trig & CANCEL != 0 {
            sounds.push(SOUND_BACK);
            self.close_confirm(seq);
            self.substate = 2;
        } else if trig & START != 0 {
            sounds.push(SOUND_REFUSED);
        }
    }

    /// The glove on the live list's cursor row (FUN_1402f6c10).
    fn place_glove(&mut self, seq: &data::sprite_sequence::Sequence) {
        let row = match (&self.confirm, self.page) {
            (Some((ids, c)), 1) => ids.get(*c).copied(),
            _ => self.row_ids.get(self.cursor).copied(),
        };
        let live = row.is_some_and(|r| self.sprites.alive(r)) && self.substate == 1 && !self.exit;
        if !live {
            if let Some(g) = self.glove.take() {
                self.sprites.kill(g);
            }
            return;
        }
        let row = row.expect("live");
        let g = match self.glove.filter(|&g| self.sprites.alive(g)) {
            Some(g) => g,
            None => {
                let g = self.sprites.create(seq, PRIO_GLOVE, 0, GLOVE, None, None);
                self.glove = Some(g);
                g
            }
        };
        self.sprites.get_mut(g).parent = Some(row);
    }

    /// The task ends (FUN_14030cc70): lists and layouts are gone.
    pub fn done(&self) -> bool {
        self.exit
            && self.row_ids.iter().all(|&r| !self.sprites.alive(r))
            && [&self.back, &self.picture, &self.upper]
                .iter()
                .all(|t| t.dead || !t.player.alive())
    }

    /// A LayMsg (FUN_1402f9bc0): its text on the first shown anchor.
    fn lay_msg(
        &self,
        layout: &Layout,
        table: [usize; 3],
        bytes: &[u8],
        align: u8,
        font: &Font,
        out: &mut Vec<(Sheet, Vec<Quad>)>,
    ) {
        let found = table.iter().find_map(|&g| {
            [&self.back, &self.upper, &self.picture]
                .iter()
                .find_map(|t| anchor(layout, t, g))
        });
        let Some(a) = found else { return };
        let g = &layout.sequences[a.sequence].groups[a.group];
        let size = if g.text_scale > 0 {
            g.text_scale as f32
        } else {
            TEXT_SIZE
        };
        let q = sprite_player::text_quads(
            bytes,
            [
                a.at[0] + g.light_position_x as f32,
                a.at[1] + g.text_position_y as f32,
            ],
            size,
            align,
            g.ui_padding as f32,
            [0.898, 0.898, 0.898, a.color[3]],
            true,
            font,
        );
        out.push((Sheet::Font, q.glyphs));
        if !q.icons.is_empty() {
            out.push((Sheet::Icon, q.icons));
        }
    }

    pub fn draw(&self, layout: &Layout, font: &Font) -> Vec<(Sheet, Vec<Quad>)> {
        let m = Modifiers::default();
        let mut out = Vec::new();
        let layer = |t: &LayoutTask, out: &mut Vec<(Sheet, Vec<Quad>)>| {
            if t.dead {
                return;
            }
            for (prop, player, origin) in t.player.visible(layout, [0, 0]) {
                out.push((
                    Sheet::Image(prop.texture),
                    layout.sequences[prop.sequence].quads(player, origin, &m),
                ));
            }
        };
        layer(&self.back, &mut out);
        layer(&self.picture, &mut out);
        let t = self.spec.tables;
        let info = self.info;
        for (k, table) in t.lines.iter().enumerate() {
            let bytes = self.msg(info.lines[k]);
            self.lay_msg(layout, *table, &bytes, 0, font, &mut out);
        }
        self.lay_msg(layout, t.footer, &self.msg(info.footer), 0, font, &mut out);
        // The soldier's paste at 0x7538, under the rows.
        if let Some(v) = self.model_view().filter(|_| self.model_ready.is_some()) {
            out.push((
                Sheet::Model,
                vec![crate::pause_menu::journal::model_quad(v.at, v.alpha)],
            ));
        }
        let seq = &layout.sequences[0];
        for (sheet, quads) in self.sprites.draw(seq, font) {
            out.push((
                match sheet {
                    sprite_player::Sheet::Art(k) => Sheet::Image(k),
                    sprite_player::Sheet::Font => Sheet::Font,
                    sprite_player::Sheet::Icon => Sheet::Icon,
                },
                quads,
            ));
        }
        layer(&self.upper, &mut out);
        out
    }
}

/// What a draw item samples.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sheet {
    Image(usize),
    Font,
    Icon,
    /// The screen's Tz::MenuObj render (the journal's model target).
    Model,
}

// ---- Row 9: Port Royal's helm (ca_na.2ld) --------------------------------

/// The destinations' names (ca bar), the flag that lists each, the done
/// mark's flag and group, the flag that blocks it (0x1405bb9c0..).
const SHIP_NAMES: [u16; 4] = [0x1841, 0x1842, 0x1843, 0x1844];
const SHIP_DONE: [(i8, usize); 4] = [(0x74, 0x19), (-1, 0x1a), (0x75, 0x1b), (-1, 0x1c)];
const SHIP_BLOCK: [i8; 4] = [0x46, -1, 0x47, -1];
/// The big picture per destination (in, out, idle; SEQD 3).
const SHIP_PICTURE: [[usize; 3]; 4] = [[1, 0, 2], [4, 3, 5], [7, 6, 8], [10, 9, 11]];
/// "Go", "Quit", "This place is not accessible now."
const SHIP_GO: [u16; 2] = [0x1849, 0x184a];
const SHIP_BLOCKED: u16 = 0x47e5;
/// The ship's place by story flag (0x1405bba78).
const SHIP_PLACE: [(u32, usize); 4] = [(0x4040, 0), (0x4042, 2), (0x4043, 3), (0x4049, 2)];
/// Each destination's anchor on the back layout: the flat group its prop
/// plays in the back's in, out and idle scenes (0x1405bb9c8).
const SHIP_ANCHOR: [[usize; 3]; 4] = [[3, 5, 4], [6, 8, 7], [9, 0xb, 0xa], [0xc, 0xe, 0xd]];
/// The ship marker's SEQD 1 group by place, with flag 0x78 (0x1405bb9f8)
/// and without (0x1405bba00).
const SHIP_MARKER: [[usize; 4]; 2] = [[0x1b, 0x1c, 0x1d, 0x1e], [0x15, 0x16, 0x17, 0x18]];
/// A destination's NEW mark (SEQD 2), and the group it turns to once seen.
const SHIP_NEW: usize = 0x17;
const SHIP_NEW_SEEN: usize = 0x18;
/// The hands (FUN_1402f6610, SEQD 2): the destination list's glove and its
/// dim form, and the Go / Quit list's.
const SHIP_GLOVE: usize = 4;
const SHIP_GLOVE_DIM: usize = 6;
const SHIP_GO_GLOVE: usize = 0xc;

pub fn ship_messages() -> Vec<u16> {
    let mut v: Vec<u16> = SHIP_NAMES.to_vec();
    v.extend(SHIP_GO);
    v.push(SHIP_BLOCKED);
    v
}

/// FUN_140318560 / FUN_140318c20 / FUN_140317310 / FUN_140317760.
pub struct ShipMenu {
    pub state: State,
    messages: BTreeMap<u16, Vec<u8>>,
    back: LayoutTask,
    /// SEQD 1, 2 and 3 sprites.
    sprites: [Sprites; 4],
    /// The listed destinations.
    list: Vec<usize>,
    cursor: usize,
    picture: Option<Id>,
    /// Sprites laid on a destination's anchor (FUN_14034b4c0): the SEQD,
    /// the sprite and the destination.
    marks: Vec<(usize, Id, usize)>,
    /// Each destination's NEW mark.
    new_marks: [Option<Id>; 4],
    blocked: Option<Id>,
    frame: Option<Id>,
    go: Vec<Id>,
    go_cursor: usize,
    page: u8,
    substate: u8,
    exit: bool,
    /// Hand 0, on the current destination's place.
    glove: Option<Id>,
    /// Hand 1, on the Go / Quit list's cursor row.
    go_glove: Option<Id>,
    pub sound_playing: bool,
}

impl ShipMenu {
    pub fn open(
        layout: &Layout,
        state: State,
        messages: BTreeMap<u16, Vec<u8>>,
    ) -> (Self, Vec<u32>) {
        let black_pearl = !state.flag(0x39);
        let mut list = vec![0];
        if black_pearl {
            list.push(1);
        }
        if state.flag(0x3a) {
            list.push(2);
        }
        if state.flag(0x3b) {
            list.push(3);
        }
        let mut place = SHIP_PLACE
            .iter()
            .find(|(f, _)| state.story_flags.contains(f))
            .map_or(0, |&(_, p)| p);
        let ship_at = place;
        if place != 0 && !black_pearl {
            place -= 1;
        }
        let cursor = place.min(list.len() - 1);
        let mut m = Self {
            state,
            messages,
            back: LayoutTask::new(layout, 0),
            sprites: Default::default(),
            list,
            cursor,
            picture: None,
            marks: Vec::new(),
            new_marks: [None; 4],
            blocked: None,
            frame: None,
            go: Vec::new(),
            go_cursor: 1,
            page: 0,
            substate: 0,
            exit: false,
            glove: None,
            go_glove: None,
            sound_playing: true,
        };
        m.back.set_scene(0, Some(1));
        m.lay_marks(layout, ship_at);
        (m, vec![0x4276])
    }

    /// FUN_140318c20's marks, each laid on a destination's anchor: the Black
    /// Pearl's, the ship marker at its place, the done marks and the NEW
    /// marks. The current destination's NEW mark turns to its seen group.
    fn lay_marks(&mut self, layout: &Layout, place: usize) {
        if let Some(seq) = layout.sequences.get(1) {
            if !self.state.flag(0x39) {
                let id = self.sprites[1].create(seq, 0x7533, 1, 0x1a, None, None);
                self.marks.push((1, id, 1));
            }
            let g = SHIP_MARKER[usize::from(self.state.flag(0x78))][place];
            let id = self.sprites[1].create(seq, 0x7534, 1, g, None, None);
            self.marks.push((1, id, place));
        }
        let Some(seq) = layout.sequences.get(2) else {
            return;
        };
        for (d, &(f, g)) in SHIP_DONE.iter().enumerate() {
            if f >= 0 && self.state.flag(f) {
                let id = self.sprites[2].create(seq, 0x753b, 2, g, None, None);
                self.marks.push((2, id, d));
            }
        }
        let current = self.destination();
        for d in self.list.clone() {
            let seen = self.state.seen.get(1).is_some_and(|v| v & (1 << d) != 0);
            if seen {
                continue;
            }
            let g = if d == current {
                SHIP_NEW_SEEN
            } else {
                SHIP_NEW
            };
            let id = self.sprites[2].create(seq, 0x753c, 2, g, None, None);
            self.marks.push((2, id, d));
            self.new_marks[d] = Some(id);
        }
    }

    /// FUN_140318b50: a destination the cursor reaches is seen, and its NEW
    /// mark turns to the seen group.
    fn see(&mut self, layout: &Layout, d: usize) {
        mark_seen(&mut self.state, 1, d);
        if let (Some(id), Some(seq)) = (self.new_marks[d], layout.sequences.get(2))
            && self.sprites[2].alive(id)
            && self.sprites[2].get(id).player.group != SHIP_NEW_SEEN
        {
            self.sprites[2].set(seq, id, SHIP_NEW_SEEN, None);
        }
    }

    /// FUN_140317e80's hands. Once the back is idle, hand 0 sits on the
    /// current destination's place, dimmed while the Go / Quit list is up;
    /// hand 1 sits on that list's cursor row. They go at the exit.
    fn place_gloves(&mut self, layout: &Layout) {
        let Some(seq) = layout.sequences.get(2) else {
            return;
        };
        let s = &mut self.sprites[2];
        if self.exit {
            for g in [self.glove.take(), self.go_glove.take()]
                .into_iter()
                .flatten()
            {
                s.kill(g);
            }
            return;
        }
        let idle = self.back.scene == 1;
        let glove = match self.glove.filter(|&g| s.alive(g)) {
            Some(g) => Some(g),
            None if idle => Some(s.create(seq, PRIO_GLOVE, 2, SHIP_GLOVE, None, None)),
            None => None,
        };
        self.glove = glove;
        if let Some(g) = glove {
            let want = if self.page == 1 {
                SHIP_GLOVE_DIM
            } else {
                SHIP_GLOVE
            };
            if s.get(g).player.group != want {
                s.set(seq, g, want, None);
            }
            let d = self.list[self.cursor.min(self.list.len() - 1)];
            let sp = s.get_mut(g);
            match anchor(layout, &self.back, SHIP_ANCHOR[d][2]) {
                Some(a) => {
                    sp.base = a.at;
                    sp.multiplier[3] = a.color[3];
                    sp.hidden = false;
                }
                None => sp.hidden = true,
            }
        }
        let row = (self.page == 1 && self.substate != 2)
            .then(|| self.go.get(self.go_cursor).copied())
            .flatten()
            .filter(|&r| s.alive(r));
        match row {
            Some(r) => {
                let g = match self.go_glove.filter(|&g| s.alive(g)) {
                    Some(g) => g,
                    None => s.create(seq, PRIO_GLOVE, 2, SHIP_GO_GLOVE, None, None),
                };
                s.get_mut(g).parent = Some(r);
                self.go_glove = Some(g);
            }
            None => {
                if let Some(g) = self.go_glove.take() {
                    s.kill(g);
                }
            }
        }
    }

    /// The laid marks follow their destination's prop for the back's scene
    /// (in, idle, out); they go when the back has gone.
    fn place_marks(&mut self, layout: &Layout) {
        let slot = match self.back.scene {
            0 => 0,
            2 => 1,
            _ => 2,
        };
        let gone = self.exit && (self.back.dead || !self.back.player.alive());
        for &(k, id, d) in &self.marks {
            let s = &mut self.sprites[k];
            if !s.alive(id) {
                continue;
            }
            if gone {
                s.kill(id);
                continue;
            }
            let sp = s.get_mut(id);
            match anchor(layout, &self.back, SHIP_ANCHOR[d][slot]) {
                Some(a) => {
                    sp.base = a.at;
                    sp.multiplier[3] = a.color[3];
                    sp.hidden = false;
                }
                None => sp.hidden = true,
            }
        }
    }

    fn msg(&self, id: u16) -> Vec<u8> {
        self.messages.get(&id).cloned().unwrap_or_default()
    }

    fn destination(&self) -> usize {
        self.list[self.cursor.min(self.list.len() - 1)]
    }

    /// FUN_140319360: the destination's big picture.
    fn show_picture(&mut self, layout: &Layout) {
        let Some(seq) = layout.sequences.get(3) else {
            return;
        };
        if let Some(p) = self.picture.take()
            && self.sprites[3].alive(p)
        {
            let out = SHIP_PICTURE[self.destination()][1];
            self.sprites[3].close(seq, p, out);
        }
        let d = self.destination();
        let [i, _, idle] = SHIP_PICTURE[d];
        let p = self.sprites[3].create(seq, 0x753f, 3, i, Some(idle), None);
        self.picture = Some(p);
    }

    pub fn frame(&mut self, layout: &Layout, trig: u64, repeat: u64) -> Vec<u32> {
        let mut sounds = Vec::new();
        if !self.exit {
            if trig != 0 {
                self.sound_playing = false;
                if self.back.scene == 0 {
                    self.back.set_scene(1, None);
                }
            }
            match self.page {
                0 => self.list_tick(layout, trig, repeat, &mut sounds),
                _ => self.go_tick(layout, trig, repeat, &mut sounds),
            }
        }
        self.back.update(layout, 1.);
        self.place_marks(layout);
        self.place_gloves(layout);
        for (k, s) in self.sprites.iter_mut().enumerate() {
            if let Some(seq) = layout.sequences.get(k) {
                s.update(seq);
            }
        }
        sounds
    }

    fn list_tick(&mut self, layout: &Layout, trig: u64, repeat: u64, sounds: &mut Vec<u32>) {
        if self.substate == 0 {
            if self.back.scene == 1 {
                self.substate = 1;
                self.show_picture(layout);
                let d = self.destination();
                self.see(layout, d);
            }
            return;
        }
        let n = self.list.len();
        let before = self.cursor;
        if repeat & LEFT != 0 {
            if self.cursor > 0 {
                self.cursor -= 1;
            } else if trig & LEFT != 0 {
                self.cursor = n - 1;
            }
        } else if repeat & RIGHT != 0 {
            if self.cursor + 1 < n {
                self.cursor += 1;
            } else if trig & RIGHT != 0 {
                self.cursor = 0;
            }
        }
        if self.cursor != before {
            sounds.push(SOUND_CURSOR);
            self.close_blocked(layout);
            let old = self.list[before];
            if let (Some(p), Some(seq)) = (self.picture.take(), layout.sequences.get(3))
                && self.sprites[3].alive(p)
            {
                self.sprites[3].close(seq, p, SHIP_PICTURE[old][1]);
            }
            self.show_picture(layout);
            let d = self.destination();
            self.see(layout, d);
            return;
        }
        let Some(seq) = layout.sequences.get(2) else {
            return;
        };
        if trig & DECIDE != 0 {
            sounds.push(SOUND_DECIDE);
            let d = self.destination();
            if SHIP_BLOCK[d] >= 0 && self.state.flag(SHIP_BLOCK[d]) {
                if self.blocked.is_none_or(|b| !self.sprites[2].alive(b)) {
                    let t = text(self.msg(SHIP_BLOCKED), 2);
                    self.blocked =
                        Some(self.sprites[2].create(seq, 0x7546, 2, 0x14, Some(0x15), Some(t)));
                }
                return;
            }
            self.close_blocked(layout);
            let f = self.sprites[2].create(seq, 0x753d, 2, 7, Some(8), None);
            self.frame = Some(f);
            let h = seq.groups[10].ui_padding as f32;
            self.go = SHIP_GO
                .iter()
                .enumerate()
                .map(|(i, &id)| {
                    let g = 10 + i;
                    let r = self.sprites[2].create(
                        seq,
                        0x753e,
                        2,
                        g,
                        None,
                        Some(text(self.msg(id), 0)),
                    );
                    self.sprites[2].attach(r, f);
                    self.sprites[2].get_mut(r).die_with_parent = true;
                    self.sprites[2].get_mut(r).offset = [0., h * i as f32];
                    r
                })
                .collect();
            self.go_cursor = 1;
            self.page = 1;
        } else if trig & (CANCEL | START) != 0 {
            sounds.push(SOUND_BACK);
            if self.blocked.is_some_and(|b| self.sprites[2].alive(b)) {
                self.close_blocked(layout);
            } else {
                self.start_exit(layout);
            }
        }
    }

    fn close_blocked(&mut self, layout: &Layout) {
        if let (Some(b), Some(seq)) = (self.blocked.take(), layout.sequences.get(2))
            && self.sprites[2].alive(b)
        {
            self.sprites[2].close(seq, b, 0x16);
        }
    }

    fn go_tick(&mut self, layout: &Layout, trig: u64, repeat: u64, sounds: &mut Vec<u32>) {
        let Some(seq) = layout.sequences.get(2) else {
            return;
        };
        if self.substate == 2 {
            if self.frame.is_none_or(|f| !self.sprites[2].alive(f)) {
                self.frame = None;
                self.go.clear();
                self.page = 0;
                self.substate = 1;
            }
            return;
        }
        self.substate = 1;
        let before = self.go_cursor;
        if repeat & UP != 0 && self.go_cursor > 0 {
            self.go_cursor -= 1;
        } else if repeat & DOWN != 0 && self.go_cursor + 1 < self.go.len() {
            self.go_cursor += 1;
        }
        if self.go_cursor != before {
            sounds.push(SOUND_CURSOR);
            return;
        }
        if trig & DECIDE != 0 {
            sounds.push(SOUND_DECIDE);
            if self.go_cursor == 0 {
                self.state.answer = 0x3c + self.destination() as i32;
                self.start_exit(layout);
            } else {
                self.close_go(seq);
            }
        } else if trig & CANCEL != 0 {
            sounds.push(SOUND_BACK);
            self.close_go(seq);
        }
    }

    fn close_go(&mut self, seq: &data::sprite_sequence::Sequence) {
        if let Some(f) = self.frame.filter(|&f| self.sprites[2].alive(f)) {
            self.sprites[2].close(seq, f, 9);
        }
        self.substate = 2;
    }

    fn start_exit(&mut self, layout: &Layout) {
        self.exit = true;
        self.back.set_scene(2, None);
        if let (Some(p), Some(seq)) = (self.picture.take(), layout.sequences.get(3))
            && self.sprites[3].alive(p)
        {
            self.sprites[3].close(seq, p, SHIP_PICTURE[self.destination()][1]);
        }
        self.close_blocked(layout);
        if let Some(seq) = layout.sequences.get(2)
            && let Some(f) = self.frame.filter(|&f| self.sprites[2].alive(f))
        {
            self.sprites[2].close(seq, f, 9);
        }
    }

    pub fn done(&self) -> bool {
        self.exit
            && (self.back.dead || !self.back.player.alive())
            && self.sprites.iter().all(|s| s.list.iter().all(|x| x.dead))
    }

    pub fn draw(&self, layout: &Layout, font: &Font) -> Vec<(Sheet, Vec<Quad>)> {
        let m = Modifiers::default();
        let mut out = Vec::new();
        if !self.back.dead {
            for (prop, player, origin) in self.back.player.visible(layout, [0, 0]) {
                out.push((
                    Sheet::Image(prop.texture),
                    layout.sequences[prop.sequence].quads(player, origin, &m),
                ));
            }
        }
        // The title: the destination's name (FUN_1402fa000) on its anchor.
        let name = self.msg(SHIP_NAMES[self.destination()]);
        if let Some(a) = [0x46, 0x48, 0x47]
            .iter()
            .find_map(|&g| anchor(layout, &self.back, g))
        {
            let q = sprite_player::text_quads(
                &name,
                a.at,
                TEXT_SIZE,
                2,
                0.,
                [0.898, 0.898, 0.898, a.color[3]],
                true,
                font,
            );
            out.push((Sheet::Font, q.glyphs));
        }
        for (k, s) in self.sprites.iter().enumerate() {
            let Some(seq) = layout.sequences.get(k) else {
                continue;
            };
            for (sheet, quads) in s.draw(seq, font) {
                out.push((
                    match sheet {
                        sprite_player::Sheet::Art(i) => Sheet::Image(i),
                        sprite_player::Sheet::Font => Sheet::Font,
                        sprite_player::Sheet::Icon => Sheet::Icon,
                    },
                    quads,
                ));
            }
        }
        out
    }
}

// ---- Row 10: Agrabah's carpet pages (al_ca.2ld) ---------------------------

/// The pages' scenes (in, out, idle; 0x1405bba9c) and the menu flag that adds
/// each (0x1405bbab4).
const PAGES: [([usize; 3], i8); 3] = [([2, 4, 3], 0x3c), ([5, 7, 6], 0x3d), ([8, 0xa, 9], 0x3e)];
/// The layout's opening and closing scenes.
const PAGES_OPEN: usize = 0;
const PAGES_CLOSE: usize = 1;
/// "Next" and "End" (al bar).
const PAGES_NEXT: u16 = 0x1004;
const PAGES_END: u16 = 0x1005;
/// The prompt's groups (in, idle) and its close (SEQD 0).
const PROMPT: (usize, usize) = (0xd, 0xe);
const PROMPT_CLOSE: usize = 0xf;

pub fn pages_messages() -> Vec<u16> {
    vec![PAGES_NEXT, PAGES_END]
}

/// FUN_1403199a0 / FUN_140319a70: the carpet's pages. The layout plays its
/// opening, then each page whose menu flag is set (in, idle, out), then its
/// close. A page's idle holds until Decide; the prompt under it reads "Next",
/// "End" on the last page, and closes with the last page.
pub struct PagesMenu {
    pub state: State,
    messages: BTreeMap<u16, Vec<u8>>,
    back: LayoutTask,
    /// The scene list (FUN_140319a70's +0x140bef2c0).
    scenes: Vec<usize>,
    sprites: Sprites,
    prompt: Option<Id>,
    pub sound_playing: bool,
}

impl PagesMenu {
    pub fn open(
        layout: &Layout,
        state: State,
        messages: BTreeMap<u16, Vec<u8>>,
    ) -> (Self, Vec<u32>) {
        let mut scenes = vec![PAGES_OPEN];
        for &([i, o, idle], f) in &PAGES {
            if state.flag(f) {
                scenes.extend([i, idle, o]);
            }
        }
        scenes.push(PAGES_CLOSE);
        let mut back = LayoutTask::new(layout, scenes[0]);
        back.set_scene(scenes[0], Some(scenes[1]));
        (
            Self {
                state,
                messages,
                back,
                scenes,
                sprites: Sprites::default(),
                prompt: None,
                sound_playing: false,
            },
            Vec::new(),
        )
    }

    /// The page the scene belongs to (FUN_140319640): 0 the opening, 4 the
    /// close, else 1..3.
    fn page(scene: usize) -> usize {
        match scene {
            PAGES_OPEN => 0,
            PAGES_CLOSE => 4,
            s => PAGES
                .iter()
                .position(|(t, _)| t.contains(&s))
                .map_or(usize::MAX, |p| p + 1),
        }
    }

    /// FUN_140319fb0 + FUN_140319e70: queue the list's next scene and set the
    /// prompt for this one.
    fn queue(&mut self, layout: &Layout) {
        let Some(i) = self.scenes.iter().position(|&s| s == self.back.scene) else {
            return;
        };
        if let Some(&n) = self.scenes.get(i + 1) {
            self.back.next = Some(n);
        }
        let Some(seq) = layout.sequences.first() else {
            return;
        };
        let n = self.scenes.len();
        if i + 2 == n {
            if let Some(p) = self.prompt.filter(|&p| self.sprites.alive(p)) {
                self.sprites.close(seq, p, PROMPT_CLOSE);
            }
            return;
        }
        let id = if i + 4 >= n { PAGES_END } else { PAGES_NEXT };
        let bytes = self.messages.get(&id).cloned().unwrap_or_default();
        match self.prompt.filter(|&p| self.sprites.alive(p)) {
            Some(p) => {
                if let Some(t) = self.sprites.get_mut(p).text.as_mut()
                    && t.bytes != bytes
                {
                    t.bytes = bytes;
                }
            }
            None => {
                // FUN_140300790: the group's TextPositionX % 10 picks the
                // alignment (1 centred, 2 right).
                let align = match seq.groups.get(PROMPT.0).map(|g| g.text_position_x % 10) {
                    Some(1) => 2,
                    Some(2) => 1,
                    _ => 0,
                };
                let p = self.sprites.create(
                    seq,
                    0x753c,
                    0,
                    PROMPT.0,
                    Some(PROMPT.1),
                    Some(text(bytes, align)),
                );
                self.prompt = Some(p);
            }
        }
    }

    pub fn frame(&mut self, layout: &Layout, trig: u64, _repeat: u64) -> Vec<u32> {
        let mut sounds = Vec::new();
        if !self.back.dead {
            let page = Self::page(self.back.scene);
            if self.back.next.is_none() && page < 4 {
                self.queue(layout);
            }
            if (1..4).contains(&page)
                && self.back.scene == PAGES[page - 1].0[2]
                && trig & DECIDE != 0
                && let Some(n) = self.back.next
            {
                // FUN_1402eb740(2, 1) and FUN_1402ec250: the idle gives way
                // to the page's out at once.
                sounds.push(SOUND_DECIDE);
                self.back.set_scene(n, None);
                self.queue(layout);
            }
        }
        self.back.update(layout, 1.);
        if let Some(seq) = layout.sequences.first() {
            self.sprites.update(seq);
        }
        sounds
    }

    pub fn done(&self) -> bool {
        (self.back.dead || !self.back.player.alive()) && self.sprites.list.iter().all(|x| x.dead)
    }

    pub fn draw(&self, layout: &Layout, font: &Font) -> Vec<(Sheet, Vec<Quad>)> {
        let m = Modifiers::default();
        let mut out = Vec::new();
        if !self.back.dead {
            for (prop, player, origin) in self.back.player.visible(layout, [0, 0]) {
                out.push((
                    Sheet::Image(prop.texture),
                    layout.sequences[prop.sequence].quads(player, origin, &m),
                ));
            }
        }
        if let Some(seq) = layout.sequences.first() {
            for (sheet, quads) in self.sprites.draw(seq, font) {
                out.push((
                    match sheet {
                        sprite_player::Sheet::Art(i) => Sheet::Image(i),
                        sprite_player::Sheet::Font => Sheet::Font,
                        sprite_player::Sheet::Icon => Sheet::Icon,
                    },
                    quads,
                ));
            }
        }
        out
    }
}

// ---- Pence's map of the wonders (tt_my.2ld, signal 0x65) -------------------

/// Each wonder's place on the map: the back's flat groups for its scenes in,
/// out and idle (0x1405bb7f8, read by FUN_140300800 with the scenes
/// 0x1405bb780).
const WONDER_ANCHOR: [[usize; 3]; 5] = [
    [6, 8, 7],
    [0xf, 0x11, 0x10],
    [0xc, 0xe, 0xd],
    [9, 0xb, 0xa],
    [3, 5, 4],
];
/// The menu flag that puts each wonder's mark on the map (0x1405bb7e0; âˆ’1:
/// always).
const WONDER_FLAG: [i8; 5] = [0x21, 0x24, 0x23, 0x22, -1];
/// The title's text for each wonder (0x1405bb7a0, FUN_140315410).
const WONDER_NAMES: [u16; 5] = [0xb33, 0xb36, 0xb35, 0xb34, 0xb32];
/// Decide's text for each wonder, without and with its mark (0x1405bb7b8).
const WONDER_TEXTS: [[u16; 5]; 2] = [
    [0xb3b, 0xb41, 0xb3f, 0xb3d, 0xb39],
    [0xb3c, 0xb42, 0xb40, 0xb3e, 0xb3a],
];
/// The text window's two forms (SEQD 2 groups in, out, idle; 0x1405bb790)
/// and the one each wonder takes (0x1405bb818).
const WONDER_WINDOW: [[usize; 3]; 2] = [[6, 8, 7], [9, 0xb, 0xa]];
const WONDER_WINDOW_OF: [usize; 5] = [1, 0, 1, 0, 1];
/// The mark (FUN_1402f74a0(0, ..): SEQD 2 group 0, idle 1, out 2).
const WONDER_MARK: [usize; 3] = [0, 2, 1];
/// The title's anchor (0x1405bb788: flat groups in, out, idle).
const WONDER_TITLE: [usize; 3] = [0x26, 0x28, 0x27];
/// FUN_1402f6610(0, 2, 2, layout, 4, 4, 0): the glove.
const WONDER_GLOVE: usize = 4;
const WONDER_SEQD: usize = 2;

pub fn wonders_messages() -> Vec<u16> {
    let mut v = WONDER_NAMES.to_vec();
    v.extend(WONDER_TEXTS.iter().flatten());
    v
}

/// FUN_140315020 / FUN_140315100 / FUN_140314880 / FUN_140314c90: a
/// read-only map. Left and Right walk five places (FUN_1402f8eb0(list,
/// 0x40, 0x80)); the glove sits on the place and the title names it. Each
/// wonder whose menu flag is set has its mark on the map. Decide opens a
/// text window on the place's text (the found text where the mark is);
/// moving or Cancel closes it, and Cancel with no window leaves.
pub struct WondersMenu {
    pub state: State,
    messages: BTreeMap<u16, Vec<u8>>,
    back: LayoutTask,
    sprites: Sprites,
    cursor: usize,
    marks: [Option<Id>; 5],
    /// The window and the wonder it shows (DAT_140bef130, DAT_1407445f8).
    window: Option<(Id, usize)>,
    glove: Option<Id>,
    /// FUN_1402f5f70: the marks are laid and the list takes presses.
    started: bool,
    exit: bool,
    pub sound_playing: bool,
}

impl WondersMenu {
    pub fn open(
        layout: &Layout,
        state: State,
        messages: BTreeMap<u16, Vec<u8>>,
    ) -> (Self, Vec<u32>) {
        let cursor = state.resume_cursor.unwrap_or(0).min(4);
        let mut back = LayoutTask::new(layout, 0);
        back.set_scene(0, Some(1));
        (
            Self {
                state,
                messages,
                back,
                sprites: Sprites::default(),
                cursor,
                marks: [None; 5],
                window: None,
                glove: None,
                started: false,
                exit: false,
                sound_playing: false,
            },
            Vec::new(),
        )
    }

    fn msg(&self, id: u16) -> Vec<u8> {
        self.messages.get(&id).cloned().unwrap_or_default()
    }

    /// FUN_140314610: the window plays its out.
    fn close_window(&mut self, seq: &data::sprite_sequence::Sequence) {
        if let Some((w, k)) = self.window.take()
            && self.sprites.alive(w)
        {
            let out = WONDER_WINDOW[WONDER_WINDOW_OF[k]][1];
            self.sprites.close(seq, w, out);
        }
    }

    /// FUN_140314880's decided row: the window on the wonder's text, the
    /// found one where its mark is.
    fn show_window(&mut self, seq: &data::sprite_sequence::Sequence, k: usize) {
        if self
            .window
            .is_some_and(|(w, s)| s == k && self.sprites.alive(w))
        {
            return;
        }
        let found = usize::from(self.marks[k].is_some());
        let bytes = self.msg(WONDER_TEXTS[found][k]);
        let [i, _, idle] = WONDER_WINDOW[WONDER_WINDOW_OF[k]];
        // FUN_140300790: the group's TextPositionX % 10 picks the
        // alignment (1 centred, 2 right).
        let align = match seq.groups.get(i).map(|g| g.text_position_x % 10) {
            Some(1) => 2,
            Some(2) => 1,
            _ => 0,
        };
        match self.window.filter(|&(w, _)| self.sprites.alive(w)) {
            Some((w, _)) => {
                self.sprites.set(seq, w, i, Some(idle));
                self.sprites.get_mut(w).text = Some(text(bytes, align));
            }
            None => {
                let w = self.sprites.create(
                    seq,
                    PRIO_ROW,
                    WONDER_SEQD,
                    i,
                    Some(idle),
                    Some(text(bytes, align)),
                );
                self.window = Some((w, k));
            }
        }
        if let Some((w, _)) = self.window {
            self.window = Some((w, k));
        }
    }

    fn start_exit(&mut self, seq: &data::sprite_sequence::Sequence) {
        self.exit = true;
        self.back.set_scene(2, None);
        self.close_window(seq);
        for m in self.marks.iter().flatten() {
            if self.sprites.alive(*m) {
                self.sprites.close(seq, *m, WONDER_MARK[1]);
            }
        }
        if let Some(g) = self.glove.take() {
            self.sprites.kill(g);
        }
    }

    pub fn frame(&mut self, layout: &Layout, trig: u64, repeat: u64) -> Vec<u32> {
        let mut sounds = Vec::new();
        let Some(seq) = layout.sequences.get(WONDER_SEQD) else {
            return sounds;
        };
        if !self.exit {
            if self.back.scene != 1 {
                // A press skips the opening.
                if trig != 0 && self.back.scene == 0 {
                    self.back.set_scene(1, None);
                }
            } else if !self.started {
                for (k, &f) in WONDER_FLAG.iter().enumerate() {
                    if f < 0 || self.state.flag(f) {
                        let id = self.sprites.create(
                            seq,
                            PRIO_BADGE,
                            WONDER_SEQD,
                            WONDER_MARK[0],
                            Some(WONDER_MARK[2]),
                            None,
                        );
                        self.marks[k] = Some(id);
                    }
                }
                self.started = true;
            } else {
                let before = self.cursor;
                if repeat & LEFT != 0 && self.cursor > 0 {
                    self.cursor -= 1;
                } else if repeat & RIGHT != 0 && self.cursor + 1 < WONDER_ANCHOR.len() {
                    self.cursor += 1;
                }
                if self.cursor != before {
                    sounds.push(SOUND_CURSOR);
                    self.close_window(seq);
                } else if trig & DECIDE != 0 {
                    sounds.push(SOUND_DECIDE);
                    self.show_window(seq, self.cursor);
                } else if trig & CANCEL != 0 {
                    sounds.push(SOUND_BACK);
                    if self.window.is_some() {
                        self.close_window(seq);
                    } else {
                        self.start_exit(seq);
                    }
                } else if trig & START != 0 {
                    sounds.push(SOUND_BACK);
                    self.start_exit(seq);
                }
            }
        }
        self.back.update(layout, 1.);
        self.place(layout);
        if let Some(seq) = layout.sequences.get(WONDER_SEQD) {
            self.sprites.update(seq);
        }
        sounds
    }

    /// The marks follow their place on the back's scene (in, out, idle), as
    /// does the glove on the cursor's.
    fn place(&mut self, layout: &Layout) {
        let slot = match self.back.scene {
            0 => 0,
            2 => 1,
            _ => 2,
        };
        let gone = self.exit && (self.back.dead || !self.back.player.alive());
        if !self.exit
            && self.started
            && self.back.scene == 1
            && self.glove.is_none_or(|g| !self.sprites.alive(g))
            && let Some(seq) = layout.sequences.get(WONDER_SEQD)
        {
            self.glove =
                Some(
                    self.sprites
                        .create(seq, PRIO_GLOVE, WONDER_SEQD, WONDER_GLOVE, None, None),
                );
        }
        let mut laid: Vec<(Id, usize)> = self
            .marks
            .iter()
            .enumerate()
            .filter_map(|(k, m)| m.map(|m| (m, k)))
            .collect();
        if let Some(g) = self.glove {
            laid.push((g, self.cursor));
        }
        for (id, k) in laid {
            if !self.sprites.alive(id) {
                continue;
            }
            if gone {
                self.sprites.kill(id);
                continue;
            }
            let at = anchor(layout, &self.back, WONDER_ANCHOR[k][slot]);
            let sp = self.sprites.get_mut(id);
            match at {
                Some(a) => {
                    sp.base = a.at;
                    sp.multiplier[3] = a.color[3];
                    sp.hidden = false;
                }
                None => sp.hidden = true,
            }
        }
    }

    pub fn done(&self) -> bool {
        self.exit
            && (self.back.dead || !self.back.player.alive())
            && self.sprites.list.iter().all(|x| x.dead)
    }

    pub fn draw(&self, layout: &Layout, font: &Font) -> Vec<(Sheet, Vec<Quad>)> {
        let m = Modifiers::default();
        let mut out = Vec::new();
        if !self.back.dead {
            for (prop, player, origin) in self.back.player.visible(layout, [0, 0]) {
                out.push((
                    Sheet::Image(prop.texture),
                    layout.sequences[prop.sequence].quads(player, origin, &m),
                ));
            }
        }
        // The title (FUN_1402f9bc0 at 0x7533): the place's name on its
        // anchor, once the list is up.
        if self.started
            && let Some(a) = WONDER_TITLE
                .iter()
                .find_map(|&g| anchor(layout, &self.back, g))
        {
            let name = self.msg(WONDER_NAMES[self.cursor]);
            let q = sprite_player::text_quads(
                &name,
                a.at,
                TEXT_SIZE,
                2,
                0.,
                [0.898, 0.898, 0.898, a.color[3]],
                true,
                font,
            );
            out.push((Sheet::Font, q.glyphs));
        }
        if let Some(seq) = layout.sequences.get(WONDER_SEQD) {
            for (sheet, quads) in self.sprites.draw(seq, font) {
                out.push((
                    match sheet {
                        sprite_player::Sheet::Art(i) => Sheet::Image(i),
                        sprite_player::Sheet::Font => Sheet::Font,
                        sprite_player::Sheet::Icon => Sheet::Icon,
                    },
                    quads,
                ));
            }
        }
        out
    }
}

/// One of the world screens.
pub enum Screen {
    Rows(Box<RowMenu>),
    Ship(Box<ShipMenu>),
    Pages(Box<PagesMenu>),
    Wonders(Box<WondersMenu>),
}

impl Screen {
    pub fn frame(&mut self, layout: &Layout, trig: u64, repeat: u64) -> Vec<u32> {
        match self {
            Self::Rows(m) => m.frame(layout, trig, repeat),
            Self::Ship(m) => m.frame(layout, trig, repeat),
            Self::Pages(m) => m.frame(layout, trig, repeat),
            Self::Wonders(m) => m.frame(layout, trig, repeat),
        }
    }

    pub fn done(&self) -> bool {
        match self {
            Self::Rows(m) => m.done(),
            Self::Ship(m) => m.done(),
            Self::Pages(m) => m.done(),
            Self::Wonders(m) => m.done(),
        }
    }

    pub fn draw(&self, layout: &Layout, font: &Font) -> Vec<(Sheet, Vec<Quad>)> {
        match self {
            Self::Rows(m) => m.draw(layout, font),
            Self::Ship(m) => m.draw(layout, font),
            Self::Pages(m) => m.draw(layout, font),
            Self::Wonders(m) => m.draw(layout, font),
        }
    }

    pub fn state(&self) -> &State {
        match self {
            Self::Rows(m) => &m.state,
            Self::Ship(m) => &m.state,
            Self::Pages(m) => &m.state,
            Self::Wonders(m) => &m.state,
        }
    }

    /// The row screen, for the host's model target.
    pub fn rows_mut(&mut self) -> Option<&mut RowMenu> {
        match self {
            Self::Rows(m) => Some(m),
            _ => None,
        }
    }

    /// A row screen's Triangle: the journal is wanted, back on this row.
    pub fn journal_wanted(&self) -> Option<usize> {
        match self {
            Self::Rows(m) => m.journal,
            _ => None,
        }
    }

    /// The journal could not open: the list takes presses again.
    pub fn journal_refused(&mut self) {
        if let Self::Rows(m) = self {
            m.journal = None;
        }
    }

    /// The opening sound is still playing (stopped by the first press).
    pub fn sound_playing(&self) -> bool {
        match self {
            Self::Rows(m) => m.sound_playing,
            Self::Ship(m) => m.sound_playing,
            Self::Pages(m) => m.sound_playing,
            Self::Wonders(m) => m.sound_playing,
        }
    }
}
