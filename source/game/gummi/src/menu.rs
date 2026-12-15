//! The Gummi menu's screen rules: the row selector (gm::GUMIMENU_SELECTOR,
//! FUN_140274850) and what the top menu's rows lead to (FUN_14024e4e0).

/// Pad bits the selector reads: pressed this frame (`pressed`, pad +8) and
/// pressed or repeating (`repeat`, pad +0x18).
pub mod pad {
    pub const DECIDE: u64 = 0x4;
    pub const CANCEL: u64 = 0x8;
    pub const UP: u64 = 0x10;
    pub const DOWN: u64 = 0x20;
    pub const LEFT: u64 = 0x40;
    pub const RIGHT: u64 = 0x80;
}

/// The menu's sound ids: bank × 1000 + entry, so 0xf3689 is se997 #1
/// (FUN_140271ca0).
pub mod sound {
    pub const MOVE: u32 = 0xf3689;
    pub const DECIDE: u32 = 0xf368a;
    pub const CANCEL: u32 = 0xf368b;
    pub const REFUSED: u32 = 0xf368c;
    pub const MISSION: u32 = 0xf3701;
    pub const OPEN: u32 = 0xf36fe;
}

/// What one frame of the selector did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    None,
    Moved,
    Decide(usize),
    Cancel,
}

/// FUN_140274850: decide, then cancel, then the cursor. A move repeats while
/// held, but wraps past either end only on a fresh press.
pub fn selector(cursor: &mut usize, rows: usize, pressed: u64, repeat: u64) -> Step {
    if pressed & pad::DECIDE != 0 {
        return Step::Decide(*cursor);
    }
    if pressed & pad::CANCEL != 0 {
        return Step::Cancel;
    }
    let before = *cursor;
    if repeat & pad::DOWN != 0 {
        if *cursor + 1 < rows {
            *cursor += 1;
        } else if pressed & pad::DOWN != 0 {
            *cursor = 0;
        }
    } else if repeat & pad::UP != 0 {
        if *cursor > 0 {
            *cursor -= 1;
        } else if pressed & pad::UP != 0 {
            *cursor = rows - 1;
        }
    }
    if *cursor != before {
        Step::Moved
    } else {
        Step::None
    }
}

/// The top menu's rows: their `menuentry.bar` record and help text.
pub const TOP_ROWS: [(usize, u32); 3] = [(0, 0x2102), (1, 0x2103), (4, 0x2119)];
/// Cancel on the top menu moves the cursor here ("World Map").
pub const TOP_CANCEL_ROW: usize = 2;

/// Where a top menu row leads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TopChoice {
    /// Mission select (screen 1).
    Mission,
    /// Straight to ship select (screen 2) while level 1 was never cleared.
    ShipSelect,
    /// The editor: its entry screen (5) when blueprints are owned, else
    /// its ship select (6).
    Editor { blueprints: bool },
    /// The leave window (message 0x4ab0), then the world map.
    WorldMap,
}

pub fn top_choice(row: usize, level1_cleared: bool, blueprints: bool) -> TopChoice {
    match row {
        0 if level1_cleared => TopChoice::Mission,
        0 => TopChoice::ShipSelect,
        1 => TopChoice::Editor { blueprints },
        _ => TopChoice::WorldMap,
    }
}

/// The leave window's question (FUN_14024e4e0: FUN_140275a40(window,
/// 0x4ab0, 0, 1, 0x80)) and its two answers (DAT_1405b7668), in row order:
/// "No" (0x49ee), then "Yes" (0x49ed).
pub const LEAVE_TEXT: u32 = 0x4ab0;
pub const ALERT_ANSWERS: [u32; 2] = [0x49ee, 0x49ed];
/// The cursor value the window opens on (its 4th argument): 1, "No".
pub const LEAVE_START: usize = 1;

/// What a frame of the two-answer window ended in (FUN_140275950).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alert {
    None,
    /// Decided on cursor 0 ("Yes") or 1 ("No").
    Decide(usize),
    Cancel,
}

/// The row the cursor value stands on (FUN_140275c00): row `rows - 1 -
/// cursor`, so cursor 0 is the last row ("Yes") and 1 the first ("No").
pub fn alert_row(cursor: usize, rows: usize) -> usize {
    rows - 1 - cursor
}

/// FUN_140275950 for a two-answer window: Left takes the cursor down (to
/// "Yes") and Right up, each wrapping on a fresh press only; then decide
/// gives the cursor and cancel gives 2. Also returns whether the cursor
/// moved (its sound plays before a decide in the same frame).
pub fn alert_step(cursor: &mut usize, pressed: u64, repeat: u64) -> (bool, Alert) {
    let before = *cursor;
    if repeat & pad::LEFT != 0 {
        if *cursor >= 1 {
            *cursor -= 1;
        } else if pressed & pad::LEFT != 0 {
            *cursor = 1;
        }
    } else if repeat & pad::RIGHT != 0 {
        if *cursor < 1 {
            *cursor += 1;
        } else if pressed & pad::RIGHT != 0 {
            *cursor = 0;
        }
    }
    let moved = *cursor != before;
    let end = if pressed & pad::DECIDE != 0 {
        Alert::Decide(*cursor)
    } else if pressed & pad::CANCEL != 0 {
        Alert::Cancel
    } else {
        Alert::None
    };
    (moved, end)
}

/// The world map entrance a Gummi route returns to (FUN_140153160,
/// DAT_1405b15e8): 13 + route, `route` 0..=8.
pub fn return_entrance(route: u8) -> u8 {
    13 + route
}

/// Mission select's extra pad bits (pad +0x18): the carousel's next and
/// previous level, and the EX toggle (pad +8; which button it is isn't
/// traced).
pub mod mission_pad {
    pub const NEXT: u64 = 0x80;
    pub const PREVIOUS: u64 = 0x40;
    pub const EX: u64 = 0x10000;
}

/// Mission select's sound ids.
pub mod mission_sound {
    pub const NEXT: u32 = 0xf3705;
    pub const PREVIOUS: u32 = 0xf3706;
    pub const EX: u32 = 0xf36f6;
    pub const OPEN: u32 = 0xf3704;
}

/// Levels on the carousel (FUN_14024ee90): two, and the third once it's
/// unlocked. `normal` is the route's three normal records.
pub fn level_count(normal: &[crate::Mission; 3]) -> usize {
    2 + usize::from(normal[2].unlocked)
}

/// FUN_140277b50: EX can be chosen for a level whose EX record is unlocked.
pub fn ex_available(ex: &[crate::Mission; 3], index: usize) -> bool {
    ex.get(index).is_some_and(|m| m.unlocked)
}

/// The carousel's turn (FUN_140276dd0, 5° a frame): input waits this long.
pub fn turn_frames(levels: usize) -> u32 {
    (360 / levels as u32) / 5
}

/// The level panel's records: MISSION_L1..L3.
pub const LEVEL_PANELS: [usize; 3] = [0x10, 0x11, 0x12];

/// The panel's re-skin for a level change (tables 0x1405b77e0 for next,
/// 0x1405b7760 for previous): the record whose groups slide it.
pub fn level_slide(from: usize, to: usize, next: bool) -> Option<usize> {
    Some(match (from, to, next) {
        (0, 1, true) => 0x14,
        (0, 1, false) => 0x248,
        (1, 0, true) => 0x249,
        (1, 0, false) => 0x15,
        (1, 2, _) => 0x16,
        (2, 1, _) => 0x17,
        (2, 0, _) => 0x152,
        (0, 2, _) => 0x153,
        _ => return None,
    })
}

/// What the level panel's counter shows (FUN_140277e30): its record
/// (MISSION_EMBLEM, MISSION_DESTROY, MISSION_SCORE), digit style, digit
/// count and value.
pub fn level_value(level: usize, m: &crate::Mission) -> (usize, usize, usize, u32) {
    match level {
        0 => (0x156, 1, 2, u32::from(m.medals)),
        1 => (0x158, 3, 7, u32::from(m.destroyed())),
        _ => (0x159, 0, 10, m.score),
    }
}

/// The rank counter: style 2 below rank 10, else 5, one digit.
pub fn rank_digit(rank: u8) -> (usize, u32) {
    (if rank < 10 { 2 } else { 5 }, u32::from(rank % 10))
}

/// The level's description: the route table's text, 0x483a + level for a
/// normal mission, the EX condition 0x4f8d + 3 × route + level for EX.
pub fn level_text(route: u8, level: usize, ex: bool) -> u32 {
    if ex {
        0x4f8d + 3 * route as u32 + level as u32
    } else {
        0x483a + level as u32
    }
}

/// Screen 2, ship select (gm::BODYSELECT: FUN_14024f2c0 runs it,
/// FUN_14024f5d0 fills its three pages, FUN_140278cb0 moves the grid).
pub mod ship {
    use crate::blueprint::{
        Block, Deco, Plan, PlanInfo, PlanRow, ShipName, buildable, stock, teeny_slots, teeny_used,
    };

    /// The Gummi menu's pad mode 4 (table 0x1405c38c0): L1 and R1 turn the
    /// page (FUN_14024f2c0 reads bits 12 and 13).
    pub mod pad {
        pub const PAGE_LEFT: u64 = 0x1000;
        pub const PAGE_RIGHT: u64 = 0x2000;
    }

    /// A page turn's sound (FUN_14027a090).
    pub const PAGE_SOUND: u32 = 0xf36ed;
    /// Table 0x1405b6c40: the page L1 and R1 go to from each page.
    pub const PAGE_TURN: [[usize; 2]; 3] = [[1, 2], [2, 0], [0, 1]];
    /// Each page's tab (BODYBACK_U/C/D, DAT_14073c328), frame
    /// (BODY_SCROLL_BACK_*, DAT_14073c368) and title (BODYSELECTTITLE_UCD_*,
    /// FUN_140279ce0 in mode 0).
    pub const TABS: [usize; 3] = [0x1c, 0x1d, 0x1e];
    pub const FRAMES: [usize; 3] = [0x23c, 0x23d, 0x23e];
    pub const TITLES: [usize; 3] = [0x21, 0x22, 0x23];
    /// FUN_140278610's tables 0x14073c338/48/58: the title's slide from one
    /// page (row) to another (column).
    pub const TITLE_TURNS: [[usize; 3]; 3] = [[0, 0x29, 0x27], [0x2a, 0, 0x2b], [0x28, 0x2c, 0]];
    /// The grid cursor (BODYSELECTCURSOR) and the L/R prompt
    /// (BODYSELECT_LR, re-skinned by a turn to BODYSELECT_LR_L / _R).
    pub const CURSOR: usize = 0x20;
    pub const PAGE_PROMPT: usize = 0x1c1;
    pub const PAGE_PROMPT_TURN: [usize; 2] = [0x1c2, 0x1c3];
    /// A cell's "no entry" mark (BODYSELECT_NOENTRY, FUN_1402922f0), shown
    /// while the cell cannot fly (FUN_140292590 clears its hide bit 5).
    pub const NO_ENTRY: usize = 0x24a;
    /// Priorities FUN_140279800, FUN_140279ce0 and FUN_1402922f0 open them
    /// at.
    pub const PAGE_PRIORITY: u32 = 0x10;
    pub const TITLE_PRIORITY: u32 = 0x11;
    pub const PROMPT_PRIORITY: u32 = 0x12;
    pub const NO_ENTRY_PRIORITY: u32 = 0x14;
    /// FUN_140279800 opens the cursor at 0x15 (`lea edx, [r8 + 0x15]`),
    /// over the marks.
    pub const CURSOR_PRIORITY: u32 = 0x15;

    /// The scroll bar's three items of `page` (DAT_14073c378, three apart):
    /// up end, middle, down end.
    /// The last check's answers (FUN_14024ffb0 → FUN_1402746d0): START (row
    /// value 0, text 0x4038) and BACK (row value 1, text 0x4039), the
    /// first selected, no help text on either.
    pub const LAST_CHECK_ROWS: [usize; 2] = [0x31, 0x32];
    /// Cancel waits this long after the last check opens (DAT_140623b20 =
    /// 2.0 seconds of `clock()`, taken here as frames at 60 per second).
    pub const LAST_CHECK_CANCEL_FRAMES: u32 = 120;

    pub fn scroll_items(page: usize) -> [usize; 3] {
        [0x23f + 3 * page, 0x240 + 3 * page, 0x241 + 3 * page]
    }

    /// The first page's 18 saved ships: the flag byte at save +0x55a0 (1
    /// when they exist; FUN_1402e0b60), each 0x710 bytes from +0x160.
    pub const CUSTOM_SHIPS: usize = 18;
    const GARAGE: usize = 0x55a0;
    const CUSTOM: usize = 0x160;
    const CUSTOM_BYTES: usize = 0x710;
    /// Their cell text in mode 0 (FUN_14027a740 case 0).
    pub const CUSTOM_TEXT: u32 = 0x4bc5;

    /// What a cell flies.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Ship {
        /// A saved ship, 0..18.
        Custom(usize),
        /// planinfo plan ids: the ship and its two Teeny ships.
        Plans([i16; 3]),
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Cell {
        pub ship: Option<Ship>,
        pub text: u32,
        /// Its ship has blocks (FUN_14024f2c0's test).
        pub filled: bool,
        /// Not marked "no entry" (cell bit 2 clear, FUN_140278810).
        pub usable: bool,
        /// The first plan's ability icons ([`Plan::ability_icons`]), -1
        /// past the last.
        pub icons: [i16; ABILITY_ICONS],
        /// The cell's +0x18: its row's first plan id, which keys the
        /// row's "new" state ([`PlanStates`]); -1 for a saved ship.
        pub plan: i16,
        /// The Teeny window's marks for this cell ([`teeny_marks`]).
        pub teeny: u8,
        /// The stats box's five values for the first plan
        /// ([`Plan::stats`]); zeros with no ship (FUN_14028ac40).
        pub stats: [i32; 5],
        /// The chart's tier for the save ([`chart_tier`]).
        pub tier: u8,
        /// The first plan's name, the stats box's title
        /// ([`ShipName::text`]); none without blocks (FUN_14028ac40).
        pub name: ShipName,
    }

    /// Ship select's stats box (FUN_14028ac40, on each cursor move and
    /// page open): its frame 0x38 (whose draw callback FUN_14028a530 draws
    /// the chart, [Not built]), the name 0x33, and one row per stat
    /// (DAT_1405b7c90, prio 0x18) attached to the frame, each with its
    /// value's digits (FUN_14028a870).
    pub const STATS_FRAME: usize = 0x38;
    pub const STATS_NAME: usize = 0x33;
    pub const STAT_ROWS: [usize; 5] = [0x213, 0x214, 0x215, 0x216, 0x217];
    pub const STAT_PRIORITY: u32 = 0x18;
    /// The digit records 0..9 (DAT_1405b7bc0), the red ones a negative
    /// value uses (DAT_1405b7be8) and its minus sign 0x20b.
    pub const STAT_DIGITS: usize = 0x1f7;
    pub const STAT_NEGATIVE_DIGITS: usize = 0x201;
    pub const STAT_MINUS: usize = 0x20b;

    /// FUN_14028a870's figures for `value`: its last four decimal digits
    /// with the leading zeros dropped (at least one kept), each as a digit
    /// record and its x (in digit widths of `width`, the first digit
    /// record's group field), then the minus sign's for a negative value.
    /// The figures are centred: the last digit sits at half the count's
    /// width (the sign counted) and each further one a width left.
    pub fn stat_figures(value: i32, width: i32) -> Vec<(usize, i32)> {
        let negative = value < 0;
        let v = value.unsigned_abs();
        let digits = [(v / 1000) % 10, (v / 100) % 10, (v / 10) % 10, v % 10];
        let mut count = 4;
        while count > 1 && digits[4 - count] == 0 {
            count -= 1;
        }
        let base = if negative {
            STAT_NEGATIVE_DIGITS
        } else {
            STAT_DIGITS
        };
        let shown = count as i32 + i32::from(negative);
        let mut x = shown * width / 2;
        let mut out = Vec::new();
        for d in digits[4 - count..].iter().rev() {
            out.push((base + *d as usize, x));
            x -= width;
        }
        if negative {
            out.push((STAT_MINUS, x));
        }
        out
    }

    /// The chart's corners, by row (DAT_1405b7cc0): HP at the top, then
    /// the gun, the ones at the bottom and the thruster's.
    pub const STAT_CORNERS: [usize; 5] = [0, 1, 4, 3, 2];
    /// Each corner's direction from the chart's middle (DAT_14073f600,
    /// stride 0x10), screen y down.
    pub const CHART_DIRECTIONS: [[f32; 2]; 5] = [
        [0., -0.553],
        [0.526, -0.191],
        [0.325, 0.447],
        [-0.325, 0.447],
        [-0.526, -0.191],
    ];
    /// gm::GUMISHIPPARAM +0x18c (FUN_140294420): the chart's scale.
    pub const CHART_SCALE: f32 = 64.;
    /// Its colour 0x80808080 (FUN_14028a530): 1.0 in every channel once
    /// the vertex shader scales it (program 2).
    pub const CHART_COLOUR: [f32; 4] = [1.; 4];

    /// FUN_14027f240: the chart's tier, 0..=2 (items 0xab and 0xaa).
    pub fn chart_tier(save: &[u8]) -> usize {
        let aa = usize::from(stock(save, 0xaa) != 0);
        if stock(save, 0xab) != 0 { 1 + aa } else { aa }
    }

    /// FUN_14028ab90 then FUN_1402948c0: each corner's radius (of
    /// [`CHART_SCALE`]) for the five row values at `tier`. The value is
    /// clamped to the corner's bounds (DAT_1405b7c10 / DAT_1405b7c50); a
    /// negative lower bound moves both the value and the top up by it.
    /// The radius is `min((v + 1) / top, 1) × 0.95 + 0.05` (DAT_1405b1c74,
    /// DAT_1406239e4), and 0.05 for a negative value.
    pub fn chart_radii(values: [i32; 5], tier: usize) -> [f32; 5] {
        const LOW: [i32; 5] = [0, 0, -100, 0, -100];
        const HIGH: [[i32; 5]; 3] = [
            [600, 600, 100, 100, 300],
            [800, 800, 150, 150, 600],
            [1000, 1000, 200, 200, 1000],
        ];
        let tier = tier.min(2);
        let mut r = [0.05; 5];
        for (row, &value) in values.iter().enumerate() {
            let c = STAT_CORNERS[row];
            let (low, high) = (LOW[c], HIGH[tier][c]);
            let v = value.clamp(low, high);
            let (v, top) = if low < 0 {
                (v - low, high - low)
            } else {
                (v, high)
            };
            let f = if v < 0 {
                0.
            } else if top == 0 {
                1.
            } else {
                ((v + 1) as f32 / top as f32).min(1.)
            };
            r[c] = f * 0.95 + 0.05;
        }
        r
    }

    /// TINY_WIN_1 / TINY_WIN_2 and their marks TINY_OFF / TINY_ON
    /// (FUN_140292680, all at prio 0x1a; the window at its own place).
    pub const TEENY_WINDOWS: [usize; 2] = [0x20c, 0x20d];
    pub const TEENY_OFF: usize = 0x20e;
    pub const TEENY_ON: usize = 0x20f;
    pub const TEENY_PRIORITY: u32 = 0x1a;

    /// FUN_140292680: the Teeny window's marks for a cell's plans. None
    /// for an empty ship; else its Teeny ships (one with a second plan, two
    /// with a third), at most the slots left (FUN_1405293b0 less the ship's
    /// slot abilities). The exe clamps the result to 2 unsigned
    /// (`cmova`), so slots left below zero show two marks.
    pub fn teeny_marks(save: &[u8], blocks: &[Block], p: [Option<Plan>; 3]) -> u8 {
        let Some(ship) = p[0].filter(|p| !p.is_empty()) else {
            return 0;
        };
        let free = teeny_slots(save) - teeny_used(&ship, blocks);
        let ships = match (p[1], p[2]) {
            (None, _) => 0,
            (Some(_), None) => 1,
            (Some(_), Some(_)) => 2,
        };
        (free.min(ships) as u32).min(2) as u8
    }

    /// BODYSELECT_NEW and BODYSELECT_NEW_HIST: the second item a cell
    /// opens (FUN_1402922f0, prio 0x16, hidden), shown and skinned by
    /// FUN_1402924f0 / FUN_140292540 at the cell's place.
    pub const NEW_MARK: usize = 0x24c;
    pub const NEW_MARK_SEEN: usize = 0x24d;
    pub const NEW_MARK_PRIORITY: u32 = 0x16;

    /// The blueprints' "new" states: one byte per plan id at save
    /// +0x55a0+0xbe (FUN_1402e0a20 + 0xbe), up to the saved ships at
    /// +0x160. 0: not owned; 1: owned, not yet seen; 2: seen
    /// (BODYSELECT_NEW); 3: the cursor has been on it (BODYSELECT_NEW_HIST);
    /// 4: past (no mark).
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct PlanStates {
        pub bytes: Vec<u8>,
        /// The rows FUN_14027a740's cases 2 and 4 walk (kind 1, then kind
        /// 0): the first plan id and whether the stock holds the row's item.
        rows: Vec<(i16, bool)>,
    }

    pub const PLAN_STATES: usize = GARAGE + 0xbe;
    const PLAN_STATE_COUNT: usize = CUSTOM - 0xbe;

    impl PlanStates {
        pub fn read(save: &[u8], info: &PlanInfo) -> Self {
            let bytes = save
                .get(PLAN_STATES..PLAN_STATES + PLAN_STATE_COUNT)
                .map_or_else(Vec::new, <[u8]>::to_vec);
            let rows = info.rows();
            let walk = |kind: i16| {
                rows.iter()
                    .filter(move |r: &&PlanRow| r.kind == kind)
                    .map(|r| (r.plans[0], stock(save, r.item) != 0))
            };
            let rows = walk(1).chain(walk(0)).collect();
            Self { bytes, rows }
        }

        fn at(&mut self, plan: i16) -> Option<&mut u8> {
            usize::try_from(plan)
                .ok()
                .and_then(|k| self.bytes.get_mut(k))
        }

        /// FUN_14027a740 cases 2 and 4, as ship select fills its pages: an
        /// owned row not yet marked becomes 1; a row at 3 becomes 4.
        pub fn fill(&mut self) {
            for (plan, owned) in self.rows.clone() {
                let Some(s) = self.at(plan) else { continue };
                match *s {
                    0 if owned => *s = 1,
                    3 => *s = 4,
                    _ => {}
                }
            }
        }

        /// FUN_140279720, as a cell comes into view: 1 becomes 2; 1 and 2
        /// show BODYSELECT_NEW, 3 shows BODYSELECT_NEW_HIST.
        pub fn shown(&mut self, plan: i16) -> Option<usize> {
            let s = self.at(plan)?;
            match *s {
                1 => {
                    *s = 2;
                    Some(NEW_MARK)
                }
                2 => Some(NEW_MARK),
                3 => Some(NEW_MARK_SEEN),
                _ => None,
            }
        }

        /// FUN_140279800's end and FUN_140278cb0's tail: the cursor's cell
        /// at 2 becomes 3 and its mark turns to BODYSELECT_NEW_HIST.
        pub fn cursor(&mut self, plan: i16) -> bool {
            match self.at(plan) {
                Some(s) if *s == 2 => {
                    *s = 3;
                    true
                }
                _ => false,
            }
        }

        /// The states back into a save image.
        pub fn write(&self, save: &mut [u8]) {
            if let Some(d) = save.get_mut(PLAN_STATES..PLAN_STATES + self.bytes.len()) {
                d.copy_from_slice(&self.bytes);
            }
        }
    }

    /// FUN_14052de60's limit: a plan lists at most 12 ability blocks.
    pub const ABILITY_ICONS: usize = 12;
    /// ABILITY_DISPWIN (FUN_140292ca0: prio 0x17, at its own place) and
    /// its icons (prio 0x18, two to a row at the icon group's +0x10 and
    /// +0x14 apart).
    pub const ABILITY_BOX: usize = 0x11b;
    pub const ABILITY_BOX_PRIORITY: u32 = 0x17;
    pub const ABILITY_ICON_PRIORITY: u32 = 0x18;

    /// Saved ship `k`'s bytes, if the save holds saved ships.
    pub fn custom(save: &[u8], k: usize) -> Option<Plan<'_>> {
        if save.get(GARAGE) != Some(&1) || k >= CUSTOM_SHIPS {
            return None;
        }
        let at = GARAGE + CUSTOM + k * CUSTOM_BYTES;
        save.get(at..at + CUSTOM_BYTES).map(Plan)
    }

    /// A cell's three plans.
    pub fn plans<'a>(save: &'a [u8], info: &'a PlanInfo, ship: Ship) -> [Option<Plan<'a>>; 3] {
        match ship {
            Ship::Custom(k) => [custom(save, k), None, None],
            Ship::Plans(ids) => ids.map(|id| info.plan(id)),
        }
    }

    /// FUN_14027a740 cases 0, 2 and 4 (FUN_14024f5d0): the saved ships, the
    /// kind-1 rows and the kind-0 rows whose item the stock holds.
    /// FUN_140278810 marks a cell "no entry" when it has no ship, or when
    /// (off the second page) the stock cannot build it (FUN_14052d140).
    /// [U] FUN_14026b100 also tests the ship against the mission's
    /// requirement list; with none it passes, and the lists are not read
    /// here. The rows' "new" marks are [`PlanStates`].
    pub fn pages(save: &[u8], info: &PlanInfo, blocks: &[Block], deco: &[Deco]) -> [Vec<Cell>; 3] {
        let cell = |page: usize, ship: Ship, text: u32| {
            let p = plans(save, info, ship);
            let filled = p[0].is_some_and(|p| !p.is_empty());
            let usable = p[0].is_some() && (page == 1 || buildable(save, blocks, p));
            let mut icons = [-1; ABILITY_ICONS];
            for (slot, icon) in icons
                .iter_mut()
                .zip(p[0].map(|p| p.ability_icons(blocks)).unwrap_or_default())
            {
                *slot = icon;
            }
            let plan = match ship {
                Ship::Plans(p) => p[0],
                Ship::Custom(_) => -1,
            };
            let teeny = teeny_marks(save, blocks, p);
            let stats = p[0]
                .filter(|p| !p.is_empty())
                .map_or([0; 5], |p| p.stats(blocks, deco));
            let tier = chart_tier(save) as u8;
            let name = p[0]
                .filter(|p| !p.is_empty())
                .map_or_else(ShipName::default, |p| p.name());
            Cell {
                ship: Some(ship),
                text,
                filled,
                usable,
                icons,
                plan,
                teeny,
                stats,
                tier,
                name,
            }
        };
        let rows = info.rows();
        let listed = |page: usize, kind: i16| -> Vec<Cell> {
            rows.iter()
                .filter(|r| r.kind == kind && stock(save, r.item) > 0)
                .map(|r| cell(page, Ship::Plans(r.plans), r.text))
                .collect()
        };
        [
            (0..CUSTOM_SHIPS)
                .map(|k| cell(0, Ship::Custom(k), CUSTOM_TEXT))
                .collect(),
            listed(1, 1),
            listed(2, 0),
        ]
    }

    /// The grid: 3 columns, 3 rows in view from `top`.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct Grid {
        pub cursor: usize,
        pub top: usize,
        pub count: usize,
    }

    /// What one frame of the grid did (FUN_140278cb0's returns).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum GridStep {
        None,
        /// The cursor moved (sound 0xf3689); `scrolled` when the rows in
        /// view changed.
        Moved {
            scrolled: bool,
        },
        /// Decide on a cell not marked "no entry" (0xf368a).
        Decide,
        /// Decide on a marked cell (0xf368c).
        Refused,
        Cancel,
    }

    impl Grid {
        /// FUN_140279800: the rows in view start at the cursor's row,
        /// kept 3 from the end; with under 4 rows, at the first.
        pub fn new(count: usize, cursor: usize) -> Self {
            let rows = count.div_ceil(3);
            let top = if rows < 4 {
                0
            } else {
                (cursor / 3).min(rows - 3)
            };
            Self { cursor, top, count }
        }

        /// The rows the cursor walks (at least 3).
        pub fn rows(&self) -> usize {
            self.count.div_ceil(3).max(3)
        }

        /// FUN_140278cb0 translated: decide and cancel on a press; the
        /// stick on a press or repeat, wrapping only on a fresh press.
        pub fn step(&mut self, cells: &[Cell], pressed: u64, repeat: u64) -> GridStep {
            use super::pad;
            if pressed & pad::DECIDE != 0 {
                // A place past the last cell has no ship: FUN_140279410 marks it
                // too.
                let usable = cells.get(self.cursor).is_some_and(|c| c.usable);
                return if usable {
                    GridStep::Decide
                } else {
                    GridStep::Refused
                };
            }
            if pressed & pad::CANCEL != 0 {
                return GridStep::Cancel;
            }
            let rows = self.rows() as i32;
            let old = (self.cursor, self.top);
            let top = self.top as i32;
            let mut row = self.cursor as i32 / 3;
            let mut col = self.cursor as i32 % 3;
            let mut t = top;
            if repeat & pad::UP != 0 {
                if row == top {
                    t = top - 1 + rows;
                }
                if row > 0 {
                    row -= 1;
                } else if pressed & pad::UP != 0 {
                    row = rows - 1;
                } else {
                    t = t - rows + 1;
                }
            } else if repeat & pad::DOWN != 0 {
                if row - top == 2 {
                    t = top + 1;
                }
                if row < rows - 1 {
                    row += 1;
                } else if pressed & pad::DOWN != 0 {
                    row = 0;
                } else {
                    t += 1;
                }
            }
            if repeat & pad::LEFT != 0 {
                if col > 0 {
                    col -= 1;
                } else if pressed & pad::LEFT != 0 {
                    col = 2;
                }
            } else if repeat & pad::RIGHT != 0 {
                if col < 2 {
                    col += 1;
                } else if pressed & pad::RIGHT != 0 {
                    col = 0;
                }
            }
            let mut new_top = t.rem_euclid(rows);
            if new_top > rows - 3 {
                new_top = if row % rows == 0 { 0 } else { rows - 3 };
            }
            self.top = new_top as usize;
            self.cursor = (col + (row % rows) * 3) as usize;
            if self.cursor == old.0 {
                return GridStep::None;
            }
            GridStep::Moved {
                scrolled: self.top != old.1,
            }
        }
    }
}
