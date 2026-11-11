//! Synthesis: the shop module's states 8 to 0x17 on `itemshop.2ld`
//! (FUN_1402ad830 opens it from the top rows' third row). Every sprite is in
//! SEQD 2 like the shop's; the page builders are FUN_1402af060 (categories),
//! FUN_1402ae6a0 / FUN_1402b10d0 (result lists), FUN_1402ae4b0 /
//! FUN_1402b09f0 (a recipe's page), FUN_1402ade90 / FUN_1402aeac0 (Material
//! Log, Collection List), FUN_1402aed50 (materials in stock), and the
//! notices FUN_1402a5050 / FUN_1402a5290. The rules are `player::synthesis`.
use super::*;
use crate::pause_menu::items::format_message;
use player::synthesis::{self as rules_s, Book, Entry, List, Options, Pending, Save};

/// States (FUN_1402f5f30 values).
const TOP: u8 = 9;
const LOG: u8 = 10;
const LISTS: u8 = 0xb;
const CREATIONS: u8 = 0xc;
const FREE: u8 = 0xe;
const RECIPES: u8 = 0x10;
const ERROR: u8 = 0x12;
const ENTRY: u8 = 0x13;
const MADE: u8 = 0x14;
const COUNT: u8 = 0x15;
const LEVEL_UP: u8 = 0x16;
const STOCK_PAGE: u8 = 0x17;
/// The shop's own top rows (state 0).
const SHOP: u8 = 0;

/// se000: a synthesis is done (FUN_1402eb740(0x12)).
const SOUND_SYNTHESIZED: u32 = 39;

/// DAT_140743710: the list rows' priority.
const PRIO_LIST: u32 = PRIO_ROW;
const PRIO_SUB: u32 = 0x7538;
const PRIO_VAL: u32 = 0x7539;
const PRIO_HINT: u32 = 0x753b;
const PRIO_FRAME_2: u32 = 0x7547;

/// Layout scene on Start (FUN_1402aa170).
const SCENE_CLOSE_ALL: usize = 7;

/// Category rows (0x1405b8500, the selected set 0x74).
const CATEGORY_ROWS: [usize; 4] = [117, 119, 118, 116];
const CATEGORIES: [u16; 7] = [0xbc8c, 0xbc8d, 0xbc8e, 0xc48e, 0xbc8b, 0xbcdd, 0xbc8f];
const CATEGORY_HELP: [u16; 7] = [0xbc91, 0xbc92, 0xbc93, 0xc48f, 0xbc90, 0xbcde, 0xbc94];
const CATEGORY_STATE: [u8; 7] = [CREATIONS, FREE, RECIPES, STOCK_PAGE, LOG, LISTS, SHOP];

/// Text colour carriers (0x1405b84e8): white, grey, yellow, red, green,
/// light grey, orange.
const WHITE: usize = 188;
const GREY: usize = 184;
const YELLOW: usize = 189;
const GREEN: usize = 186;
const ORANGE: usize = 183;
const BLANK_GROUP: usize = 36;
const BADGE_SEEN_G: usize = 120;
const BADGE_NEW_G: usize = 121;
const DONE_MARK: usize = 97;
/// Rank icons by rank C..S (0x1405b8528).
const RANK_ICONS: [usize; 4] = [94, 93, 92, 95];
/// Rank labels C..S (0x1405b8540) and the type icons (0x1405b8548).
const RANK_LABELS: [u16; 4] = [0xbcbe, 0xbcbf, 0xbcc0, 0xbcc1];
const TYPE_LABELS: [u16; 15] = [
    0xbcc2, 0xbcc3, 0xbcc4, 0xbcc5, 0xbcc6, 0xbcc7, 0xbcc8, 0xbcc9, 0xbcca, 0xbccb, 0xbccc, 0xbccd,
    0xbcce, 0xd012, 0xd013,
];
/// The inline icon of each material type (0x1405b8568).
const TYPE_ICONS: [u8; 15] = [
    0x26, 0x27, 0x28, 0x29, 0x2a, 0x2b, 0x2c, 0x2d, 0x2e, 0x2f, 0x30, 0x31, 0x32, 0x18, 0x17,
];
/// Entry notices (0x1405b8530), in bit order.
const ENTRY_NOTICES: [u16; 6] = [0xbc89, 0xbed0, 0xc1ba, 0xcc7e, 0xc193, 0xbc8a];
/// Level-up texts by the level reached (0x1405b85a0).
const LEVEL_TEXTS: [u16; 9] = [
    0, 0xc05f, 0xc060, 0xc061, 0xc062, 0xc063, 0xc064, 0xc065, 0xc066,
];
/// A recipe page's help line by option (0x1405b85c0).
const OPTION_HELP: [u16; 5] = [0xbf1c, 0xbf1e, 0xbf1f, 0xbf20, 0xbf1d];

/// Every message the screen reads besides mixdata's.
pub const MESSAGES: &[u16] = &[
    0xbc8c, 0xbc8d, 0xbc8e, 0xc48e, 0xbc8b, 0xbcdd, 0xbc8f, 0xbc91, 0xbc92, 0xbc93, 0xc48f, 0xbc90,
    0xbcde, 0xbc94, 0xbcbe, 0xbcbf, 0xbcc0, 0xbcc1, 0xbcc2, 0xbcc3, 0xbcc4, 0xbcc5, 0xbcc6, 0xbcc7,
    0xbcc8, 0xbcc9, 0xbcca, 0xbccb, 0xbccc, 0xbccd, 0xbcce, 0xd012, 0xd013, 0xbc89, 0xbed0, 0xc1ba,
    0xcc7e, 0xc193, 0xbc8a, 0xc05f, 0xc060, 0xc061, 0xc062, 0xc063, 0xc064, 0xc065, 0xc066, 0xbf1c,
    0xbf1e, 0xbf1f, 0xbf20, 0xbf1d, 0xbc95, 0xbd71, 0xbecb, 0xbecc, 0xbecd, 0xbd90, 0xbcdf, 0xbce1,
    0xbd8c, 0xbd8d, 0xbd8e, 0xbd8f, 0xbd8a, 0xbd8b, 0xc237, 0xbeb6, 0xbeb7, 0xbbc6, 0xbbc7, 0xbbc8,
    0xbe22, 0xbce5, 0xbce7, 0xc194, 0xc1c3, 0xcc7d, 0xc1c4, 0xc1c5, 0xbf21, 0xbf1a, 0xbf1b, 0xbef4,
    0xbef5, 0xbf06, 0xbef6, 0xbed1, 0xbbbc, 0xbce0, 0xbbbf, 0xbd91, 0xbce6,
];

/// What the host hands the screen for synthesis, and gets back.
#[derive(Clone, Debug, Default)]
pub struct Setup {
    pub book: Book,
    pub save: Save,
    /// FUN_1402f5db0: the debug "show everything" flag 0x4837.
    pub show_all: bool,
    /// The story flag of `exp` +0x1c (0x814) is set.
    pub recipes_allowed: bool,
    /// Messages by id: `MESSAGES`, the levels' and conditions' texts.
    pub messages: BTreeMap<u16, Vec<u8>>,
    /// Each level's name and description; each condition's text.
    pub levels: Vec<(u16, u16)>,
    pub conditions: Vec<u16>,
    /// Progress flags a collection set (73..96), for the host.
    pub story_flags: Vec<i16>,
}

/// `N` (DAT_140b0d4e8): what's new at this visit.
#[derive(Clone, Copy, Debug, Default)]
struct New {
    result: u64,
    material: u64,
    changed: u64,
    condition: u64,
    ranks: u32,
    types: u32,
}

/// The notice on screen and its sprites.
#[derive(Default)]
struct Notice {
    backdrop: Option<Id>,
    frame: Option<Id>,
    name: Option<Id>,
}

/// Synthesis' part of the screen (`DAT_140b0d4d8`, `DAT_140b0d4e0`).
#[derive(Default)]
pub(super) struct Synth {
    pub(super) state: u8,
    substate: u8,
    next: u8,
    /// S[0], S+4.
    category: usize,
    shown: u32,
    /// S+8 / S+0xc: the result list's cursor and scroll.
    cursor: usize,
    scroll: usize,
    /// S+0x6c.
    back: Option<u8>,
    /// S+0x160 and its item bits.
    notices: u32,
    unlocked: u64,
    item_conditions: u64,
    new: New,
    first_page: bool,
    /// S+0x70: the lifetime counts as shown (counting up in the log).
    snapshot: Vec<u32>,
    list: Vec<Entry>,
    rows_list: Vec<(usize, bool)>,
    /// S+0x114a / +0x114b / +0x114c.
    options: Options,
    option_rows: Vec<usize>,
    level_seen: u8,
    pending: Pending,
    /// The page's rows and their group set.
    rows: MenuList,
    row_groups: [usize; 4],
    /// The cell pages' scroll (one row of two cells per step).
    view: usize,
    view_count: usize,
    /// SP+0xa50 and its out group; the level panel, needed and extras
    /// panels, the Square hint.
    panel: Option<(Id, usize)>,
    level_panel: Option<Id>,
    needed: Option<Id>,
    extras: Option<Id>,
    hint: Option<Id>,
    /// What a page refresh rebuilds.
    content: Vec<Id>,
    detail: Vec<Id>,
    notice: Notice,
    /// The title text.
    title: Vec<u8>,
    /// Item notices still to show (bit 1 conditions, bit 4 materials).
    made: u16,
}

fn label(bytes: Vec<u8>, align: u8, carrier: bool) -> Text {
    let mut t = Text::new(bytes, TEXT_SIZE);
    t.group_position = false;
    t.align = align;
    // FUN_1401672c0: the colour is the group's.
    if carrier {
        t.keep_rgb = false;
    }
    t
}

fn num(v: impl ToString) -> Vec<u8> {
    encode_number(&v.to_string())
}

fn bit(v: u64, b: usize) -> bool {
    b < 64 && v >> b & 1 != 0
}

impl Shop {
    fn setup(&self) -> &Setup {
        static EMPTY: std::sync::OnceLock<Setup> = std::sync::OnceLock::new();
        self.data
            .synthesis
            .as_ref()
            .unwrap_or_else(|| EMPTY.get_or_init(Setup::default))
    }

    fn setup_mut(&mut self) -> &mut Setup {
        self.data.synthesis.get_or_insert_with(Setup::default)
    }

    fn msg(&self, id: u16) -> Vec<u8> {
        self.setup().messages.get(&id).cloned().unwrap_or_default()
    }

    /// FUN_1403c4330(id, icon): the icon then the name.
    fn named(&self, id: u16, icon: Option<u8>) -> Vec<u8> {
        let Some(i) = self.data.info(id) else {
            return Vec::new();
        };
        let mut out = vec![0x09, icon.unwrap_or(i.icon)];
        out.extend_from_slice(&i.name);
        out
    }

    /// FUN_1403008d0: an item's name with every letter masked [I: '?'].
    fn masked(&self, id: u16) -> Vec<u8> {
        let Some(i) = self.data.info(id) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let mut k = 0;
        while k < i.name.len() {
            let b = i.name[k];
            if b < 0x20 && b != 0x01 {
                k += crate::dialogue::code_length(b).max(1);
                continue;
            }
            out.push(if b == 0x01 { b } else { 0x49 });
            k += 1;
        }
        out
    }

    /// A masked row with no item behind it.
    fn masked_text(&self) -> Vec<u8> {
        vec![0x49; 3]
    }

    fn material_icon(&self, id: u16) -> Option<u8> {
        let i = self.data.info(id)?;
        TYPE_ICONS.get(usize::from(i.amount as u8)).copied()
    }

    /// A sprite with its parent (it dies with it) and offset.
    #[allow(clippy::too_many_arguments)]
    fn put(
        &mut self,
        seq: &Sequence,
        prio: u32,
        group: usize,
        queued: Option<usize>,
        parent: Option<Id>,
        at: [f32; 2],
        text: Option<Text>,
    ) -> Id {
        let id = self.create(seq, prio, group, queued, text);
        if let Some(p) = parent {
            self.child(id, p);
        }
        self.sprites.get_mut(id).offset = at;
        id
    }

    fn pad_of(seq: &Sequence, g: usize) -> f32 {
        seq.groups[g].ui_padding as f32
    }

    fn text_x(seq: &Sequence, g: usize) -> f32 {
        seq.groups[g].text_position_x as f32
    }

    fn kill_all(&mut self, ids: Vec<Id>) {
        for i in ids {
            if self.sprites.alive(i) {
                self.sprites.kill(i);
            }
        }
    }

    fn creations(&self) -> bool {
        let s = self.synth.state;
        matches!(s, CREATIONS | 0xd) || (s == COUNT && self.synth.category == 0)
    }

    fn list_kind(state: u8) -> List {
        match state {
            CREATIONS | 0xd => List::Creations,
            FREE | 0xf => List::Free,
            _ => List::Recipes,
        }
    }

    // ---- Entry -----------------------------------------------------------

    /// FUN_1402ad830.
    pub(super) fn enter_synthesis(&mut self, seq: &Sequence) {
        self.state = State::Synthesis;
        self.page = 3;
        self.synth.first_page = true;
        self.synth.new = New::default();
        self.synth.back = None;
        self.layout
            .set_scene(PAGES[3].scene[0], Some(PAGES[3].scene[2]));
        let show_all = self.setup().show_all;
        let mut stock = std::mem::take(&mut self.data.stock);
        let setup = self.setup_mut();
        let (book, save) = (&setup.book, &mut setup.save);
        if setup.recipes_allowed {
            save.flags |= 1 << book.recipe_bit.min(63);
        }
        let snapshot = save.lifetime;
        let mut start = None;
        let mut notices = 0u32;
        let mut new = New::default();
        if let Some(m) = book.hand_over_materials(save, &mut stock) {
            new.material = m;
            start = Some(LOG);
            notices |= 1;
        }
        let c = book.collections(save, &mut stock, show_all);
        notices |= c.flags;
        new.condition = c.new;
        new.result |= c.results;
        let (unlocked, items) = (c.unlocked, c.items);
        let rows_list = c.rows.clone();
        setup.story_flags.extend(c.story_flags.iter().copied());
        if let Some(r) = setup.book.hand_over_recipes(&mut setup.save, &mut stock) {
            new.result |= r;
            start.get_or_insert(RECIPES);
            notices |= 0x20;
        }
        let save = &setup.save;
        for r in 0..59 {
            let unseen = !bit(save.seen, r);
            if unseen && (bit(save.known, r) || bit(save.made, r)) {
                new.result |= 1 << r;
            }
        }
        self.data.stock = stock;
        let start = start.unwrap_or(TOP);
        self.synth.category = match start {
            LOG => 4,
            RECIPES => 2,
            _ => self.synth.category.min(6),
        };
        self.synth.snapshot = snapshot.to_vec();
        self.synth.notices = notices;
        self.synth.unlocked = unlocked;
        self.synth.item_conditions = items;
        self.synth.rows_list = rows_list;
        self.synth.new = new;
        self.synth.cursor = 0;
        self.synth.scroll = 0;
        self.enter_page(seq, start, false);
        if self.synth.notices != 0 {
            self.synth.back = Some(start);
            self.synth.state = ENTRY;
            // The first notice shows without its item (the exe's own way).
            let k = self.synth.notices.trailing_zeros() as usize;
            self.synth.notices &= !(1 << k);
            let text = self.msg(ENTRY_NOTICES[k.min(5)]);
            self.open_synth_notice(seq, text);
        }
    }

    /// A page's build by state.
    fn enter_page(&mut self, seq: &Sequence, state: u8, back: bool) {
        self.synth.state = state;
        self.synth.substate = 0;
        match state {
            SHOP => {
                self.page = 0;
                self.synth = Synth {
                    category: self.synth.category,
                    ..Synth::default()
                };
                self.enter_top(seq);
            }
            TOP => self.build_categories(seq),
            LOG | LISTS => self.build_log(seq),
            CREATIONS | FREE | RECIPES => self.build_results(seq, back),
            0xd | 0xf | 0x11 => self.build_detail(seq),
            STOCK_PAGE => self.build_stock(seq),
            _ => {}
        }
        self.synth_help(seq);
        self.synth.title = self.title_for(state);
    }

    /// FUN_1402b1a40.
    fn title_for(&self, state: u8) -> Vec<u8> {
        let state = if state == ENTRY {
            self.synth.back.unwrap_or(TOP)
        } else {
            state
        };
        match state {
            TOP => self.msg(0xbc95),
            STOCK_PAGE => self.msg(0xbd71),
            LOG | LISTS | CREATIONS | FREE | RECIPES | 0xd | 0xf | 0x11 => {
                self.msg(CATEGORIES[self.synth.category.min(6)])
            }
            _ => self.synth.title.clone(),
        }
    }

    pub(super) fn synth_title(&self) -> Option<&[u8]> {
        (self.state == State::Synthesis).then_some(self.synth.title.as_slice())
    }

    /// FUN_1402afe90.
    fn synth_help(&mut self, seq: &Sequence) {
        let id = match self.synth.state {
            TOP => CATEGORY_HELP[self.category_at(self.synth.rows.cursor)],
            LOG => 0xbbbc,
            LISTS => 0xbce0,
            CREATIONS | FREE | RECIPES => 0xbbbf,
            0xd | 0xf | 0x11 => 0xbd91,
            STOCK_PAGE => 0xbce6,
            _ => return,
        };
        let text = self.msg(id);
        self.show_help(seq, text);
    }

    fn category_at(&self, row: usize) -> usize {
        (0..7)
            .filter(|&c| self.synth.shown >> c & 1 != 0)
            .nth(row)
            .unwrap_or(6)
    }

    // ---- Categories (state 9) ---------------------------------------------

    /// FUN_1402af060.
    fn build_categories(&mut self, seq: &Sequence) {
        let s = self.setup();
        let (book, save, all) = (&s.book, &s.save, s.show_all);
        let creations = book
            .list(save, List::Creations, all)
            .iter()
            .any(|e| !e.masked);
        let mut shown = 0u32;
        for c in 0..7 {
            let on = match c {
                0 => creations,
                1 => save.flag(0) || save.flag(1) || save.flag(2),
                2 => save.flag(rules_s::flag::RECIPES),
                _ => true,
            };
            if on {
                shown |= 1 << c;
            }
        }
        let new = self.synth.new;
        let recipes = &book.recipes;
        let badge = |c: usize| -> Option<bool> {
            let first = |b: bool| b;
            match c {
                3 | 4 => (new.material != 0).then_some(true),
                5 => (new.condition != 0).then_some(true),
                1 | 2 => {
                    let mut any = false;
                    let mut unseen = false;
                    for (i, r) in recipes.iter().enumerate() {
                        let fits = if c == 2 { r.unlock == 0 } else { r.unlock != 0 };
                        if fits && bit(new.result, 2 * i) {
                            any = true;
                            unseen |= !bit(save.seen, 2 * i);
                        }
                    }
                    any.then_some(first(unseen))
                }
                _ => (0..59)
                    .any(|r| bit(save.made, r) && bit(new.result, r))
                    .then_some(false),
            }
        };
        let badges: Vec<Option<bool>> = (0..7).map(badge).collect();
        let moogle = save.flag(0) || save.flag(1) || save.flag(2) || save.flag(10);
        self.synth.shown = shown;
        let pitch = Self::pad_of(seq, CATEGORY_ROWS[0]);
        let cursor = (0..7)
            .filter(|&c| shown >> c & 1 != 0)
            .position(|c| c == self.synth.category)
            .unwrap_or(0);
        let mut rows = Vec::new();
        for (i, c) in (0..7).filter(|&c| shown >> c & 1 != 0).enumerate() {
            let queued = if i == cursor {
                CATEGORY_ROWS[3]
            } else {
                CATEGORY_ROWS[2]
            };
            let text = kept(self.msg(CATEGORIES[c]));
            let r = self.put(
                seq,
                PRIO_LIST,
                CATEGORY_ROWS[0],
                Some(queued),
                None,
                [0., pitch * i as f32],
                Some(text),
            );
            rows.push(r);
            if let Some(unseen) = badges[c] {
                // 120, or 121 on the visit's first page (and unseen recipes).
                let g = if c == 1 || c == 2 {
                    if unseen { BADGE_NEW_G } else { BADGE_SEEN_G }
                } else if c == 0 {
                    BADGE_SEEN_G
                } else if self.synth.first_page {
                    BADGE_NEW_G
                } else {
                    BADGE_SEEN_G
                };
                let at = group_at(seq, CATEGORY_ROWS[0]);
                self.put(seq, PRIO_LIST + 3, g, None, Some(r), at, None);
            }
        }
        self.synth.rows = MenuList::new(rows, cursor);
        self.synth.row_groups = CATEGORY_ROWS;
        if moogle {
            self.moogle_panel(seq);
        }
    }

    /// FUN_1402a35d0: (rank sums, type sums, kinds, total) of the snapshot
    /// or the lifetime counts.
    fn tallies(&self, lifetime: bool) -> ([u32; 4], [u32; 15], u32, u32) {
        let s = self.setup();
        let (mut ranks, mut types, mut kinds, mut total) = ([0; 4], [0; 15], 0, 0);
        for (i, m) in s.book.materials.iter().enumerate().take(rules_s::MATERIALS) {
            if m.id == 0 {
                continue;
            }
            let n = if lifetime {
                s.save.lifetime[i]
            } else {
                self.synth.snapshot.get(i).copied().unwrap_or(0)
            };
            let r = usize::from(m.rank.min(3));
            ranks[r] = (ranks[r] + n).min(99_999);
            if let Some(t) = types.get_mut(usize::from(m.kind)) {
                *t = (*t + n).min(9_999);
            }
            kinds += u32::from(n != 0);
            total = (total + n).min(99_999);
        }
        (ranks, types, kinds, total)
    }

    /// FUN_1402a6b20: the Moogle's panel on the categories.
    fn moogle_panel(&mut self, seq: &Sequence) {
        let p = self.put(seq, PRIO_FRAME, 107, Some(108), None, [0.; 2], None);
        self.synth.panel = Some((p, 109));
        let lx = group_at(seq, 107)[0];
        let t = label(self.msg(0xbeb6), 0, true);
        self.put(seq, PRIO_SUB, GREEN, None, Some(p), [0.; 2], Some(t));
        let t = label(self.msg(0xbeb7), 1, true);
        self.put(seq, PRIO_SUB, GREEN, None, Some(p), [lx, 0.], Some(t));
        let level = self.setup().save.level;
        let pad = Self::pad_of(seq, 110);
        let lx = group_at(seq, 110)[0];
        for i in 0..=usize::from(level) {
            let row = self.put(
                seq,
                PRIO_SUB,
                110,
                None,
                Some(p),
                [0., pad * i as f32],
                None,
            );
            let t = label(num(i + 1), 2, true);
            self.put(seq, PRIO_VAL, WHITE, None, Some(row), [0.; 2], Some(t));
            let desc = self
                .setup()
                .levels
                .get(i)
                .map_or(Vec::new(), |&(_, d)| self.msg(d));
            let t = label(desc, 2, true);
            self.put(seq, PRIO_VAL, WHITE, None, Some(row), [lx, 0.], Some(t));
        }
        let (_, _, kinds, total) = self.tallies(false);
        let types = self.put(
            seq,
            PRIO_SUB,
            106,
            None,
            Some(p),
            [0.; 2],
            Some(label(self.msg(0xbbc6), 0, true)),
        );
        let (tx, lx) = (Self::text_x(seq, 106), group_at(seq, 106)[0]);
        let mut a = num(kinds);
        a.extend(self.msg(0xbbc7));
        self.put(
            seq,
            PRIO_SUB,
            YELLOW,
            None,
            Some(types),
            [tx, 0.],
            Some(label(a, 1, true)),
        );
        let mut b = num(total);
        b.extend(self.msg(0xbbc8));
        self.put(
            seq,
            PRIO_SUB,
            YELLOW,
            None,
            Some(types),
            [lx, 0.],
            Some(label(b, 1, true)),
        );
    }

    // ---- Result lists (0xc / 0xe / 0x10) ----------------------------------

    /// FUN_1402ae6a0(back).
    fn build_results(&mut self, seq: &Sequence, back: bool) {
        let s = self.setup();
        let list = s
            .book
            .list(&s.save, Self::list_kind(self.synth.state), s.show_all);
        let n = list.len().max(1);
        self.synth.list = list;
        // The recipe panel (FUN_1402a71f0).
        let p = self.put(seq, PRIO_FRAME, 76, Some(77), None, [0.; 2], None);
        self.synth.panel = Some((p, 78));
        let t = label(self.msg(0xbd8c), 0, false);
        self.put(seq, PRIO_SUB, 80, None, Some(p), [0.; 2], Some(t));
        if !back {
            self.needed_panels(seq);
            self.level_panel(seq);
        }
        self.square_hint(seq, 0xbd90);
        // The cursor comes back clamped (page 12).
        let (mut cur, mut scroll) = (self.synth.cursor, self.synth.scroll);
        if scroll + cur >= n {
            match (n as i64 - cur as i64 - 1).try_into() {
                Ok(s) => scroll = s,
                Err(_) => {
                    scroll = 0;
                    cur = n - 1;
                }
            }
        } else if scroll != 0 && n - scroll < 12 {
            match (n as i64 - 12).try_into() {
                Ok(s) => scroll = s,
                Err(_) => {
                    scroll = 0;
                    cur = n - 1;
                }
            }
        }
        self.synth.cursor = cur;
        self.synth.scroll = scroll;
        let pad = Self::pad_of(seq, 79);
        let rows: Vec<Id> = (0..n.min(12))
            .map(|i| {
                self.put(
                    seq,
                    PRIO_LIST,
                    79,
                    None,
                    Some(p),
                    [0., pad * i as f32],
                    Some(kept(Vec::new())),
                )
            })
            .collect();
        let mut l = MenuList::new(rows, cur);
        l.mask |= 0x100;
        self.synth.rows = l;
        self.synth.row_groups = [79; 4];
        self.synth_scrollbar(seq, n, 12);
        self.fill_results(seq);
        self.recipe_info(seq, Options::default());
        self.level_text(seq);
    }

    /// The list's scrollbar (FUN_1402fa930 under SP+0xa50).
    fn synth_scrollbar(&mut self, seq: &Sequence, count: usize, shown: usize) {
        for s in std::mem::take(&mut self.scrollbar) {
            self.sprites.kill(s);
        }
        if count <= shown {
            return;
        }
        for (k, g) in SCROLL.iter().enumerate() {
            let s = self.create(seq, PRIO_INFO, g[0], Some(g[1]), None);
            if let Some(&track) = self.scrollbar.first().filter(|_| k > 0) {
                self.child(s, track);
            }
            self.scrollbar.push(s);
        }
        self.place_synth_scrollbar(seq, count, shown, self.synth.scroll);
    }

    fn place_synth_scrollbar(&mut self, seq: &Sequence, count: usize, shown: usize, at: usize) {
        let &[_, top, middle, bottom] = self.scrollbar.as_slice() else {
            return;
        };
        let total = count.max(shown);
        let length = seq.groups[SCROLL[0][0]].text_scale as f32;
        let t = seq.groups[SCROLL[2][0]].text_scale as f32;
        let scale = shown as f32 / total as f32 * length / t;
        let y = ((length / total as f32) * at.min(total - shown) as f32) as i32 as f32;
        let thumb = (t * scale) as i32 as f32;
        self.sprites.get_mut(top).offset = [0., y];
        let m = self.sprites.get_mut(middle);
        m.offset = [0., y];
        m.scale = [1., scale];
        self.sprites.get_mut(bottom).offset = [0., y + thumb];
    }

    /// The entry under the cursor.
    fn current_entry(&self) -> Option<Entry> {
        self.synth
            .list
            .get(self.synth.scroll + self.synth.cursor)
            .copied()
    }

    /// FUN_1402b10d0.
    fn fill_results(&mut self, seq: &Sequence) {
        if let Some(e) = self.current_entry().filter(|e| !e.masked) {
            self.setup_mut().save.seen |= 1 << e.result;
        }
        let ids = std::mem::take(&mut self.synth.content);
        self.kill_all(ids);
        let rows = self.synth.rows.rows.clone();
        let creations = self.creations();
        if self.synth.list.is_empty() {
            if let Some(&r) = rows.first() {
                let t = label(self.msg(0xbe22), 2, true);
                let c = self.put(seq, PRIO_LIST + 1, 91, None, Some(r), [0.; 2], Some(t));
                self.synth.content.push(c);
            }
            return;
        }
        let at = group_at(seq, 79);
        for (i, &r) in rows.iter().enumerate() {
            let Some(e) = self.synth.list.get(self.synth.scroll + i).copied() else {
                continue;
            };
            let s = self.setup();
            let rec = s.book.recipes.get(e.recipe());
            let result = rec.map_or(0, |r| if e.upgraded() { r.upgraded } else { r.item });
            let makeable = !e.masked && s.book.can_make_any(&s.save, e, creations);
            let name = if e.masked {
                self.data
                    .info(result)
                    .map_or(Vec::new(), |_| self.masked(result))
            } else {
                self.named(result, None)
            };
            let g = if makeable { WHITE } else { GREY };
            let c = self.put(
                seq,
                PRIO_LIST + 1,
                g,
                None,
                Some(r),
                [0.; 2],
                Some(label(name, 0, true)),
            );
            self.synth.content.push(c);
            if !e.masked && bit(self.synth.new.result, usize::from(e.result)) {
                let seen = bit(self.setup().save.seen, usize::from(e.result));
                let g = if seen { BADGE_SEEN_G } else { BADGE_NEW_G };
                let b = self.put(seq, PRIO_LIST + 3, g, None, Some(r), at, None);
                self.synth.content.push(b);
            }
        }
    }

    /// FUN_1402a5650 (needed and extras panels) and FUN_1402a6900 (the level
    /// panel).
    fn needed_panels(&mut self, seq: &Sequence) {
        let n = self.put(seq, PRIO_FRAME, 66, Some(68), None, [0.; 2], None);
        self.synth.needed = Some(n);
        let e = self.put(seq, PRIO_SUB, 71, Some(72), None, [0.; 2], None);
        self.synth.extras = Some(e);
    }

    fn level_panel(&mut self, seq: &Sequence) {
        let p = self.put(seq, PRIO_FRAME, 63, Some(64), None, [0.; 2], None);
        self.synth.level_panel = Some(p);
    }

    /// FUN_1402b0f70: Moogle LV, its name, Next LV and the EXP left.
    fn level_text(&mut self, seq: &Sequence) {
        let Some(p) = self.synth.level_panel.filter(|&p| self.sprites.alive(p)) else {
            return;
        };
        let s = self.setup();
        let level = usize::from(s.save.level);
        let mut a = self.msg(0xbd8a);
        a.push(0x01);
        a.extend(num(level + 1));
        let b = s
            .levels
            .get(level)
            .map_or(Vec::new(), |&(name, _)| self.msg(name));
        let c = self.msg(0xbd8b);
        let left = if level + 1 < 9 {
            s.book
                .levels
                .get(level + 1)
                .map_or(0, |l| i64::from(l.1) - i64::from(s.save.exp))
        } else {
            0
        };
        let mut d = num(left);
        d.extend(self.msg(0xc237));
        let pad = Self::pad_of(seq, 64);
        let lx = group_at(seq, 64)[0];
        let at = [[0., 0.], [lx, 0.], [0., pad], [lx, pad]];
        for k in std::mem::take(&mut self.synth.detail) {
            if self.sprites.alive(k) {
                self.sprites.kill(k);
            }
        }
        for (k, text) in [a, b, c, d].into_iter().enumerate() {
            let g = if k % 2 == 0 { YELLOW } else { WHITE };
            let align = if k % 2 == 1 { 1 } else { 0 };
            let id = self.put(
                seq,
                PRIO_SUB,
                g,
                None,
                Some(p),
                at[k],
                Some(label(text, align, true)),
            );
            self.synth.detail.push(id);
        }
    }

    /// FUN_1402a7580: the Square hint, naming where Square goes.
    fn square_hint(&mut self, seq: &Sequence, id: u16) {
        let old = self.synth.hint.take();
        self.kill(old);
        let h = self.put(
            seq,
            PRIO_HINT,
            54,
            Some(55),
            None,
            [0.; 2],
            Some(label(self.msg(id), 1, false)),
        );
        self.synth.hint = Some(h);
    }

    /// FUN_1402b0420(bright, energy): the recipe's rank, EXP, materials
    /// needed and held, and the extras.
    fn recipe_info(&mut self, seq: &Sequence, o: Options) {
        let entry = match self.synth.state {
            CREATIONS | FREE | RECIPES => self.current_entry(),
            _ => self
                .synth
                .list
                .get(self.synth.scroll + self.synth.cursor)
                .copied(),
        };
        let (Some(n), Some(x)) = (self.synth.needed, self.synth.extras) else {
            return;
        };
        let keep: Vec<Id> = self.synth.content.clone();
        let _ = keep;
        let olds: Vec<Id> = self
            .sprites
            .list
            .iter()
            .enumerate()
            .filter(|(_, s)| !s.dead && (s.parent == Some(n) || s.parent == Some(x)))
            .map(|(i, _)| Id(i))
            .collect();
        self.kill_all(olds);
        let Some(e) = entry.filter(|e| !e.masked && !self.synth.list.is_empty()) else {
            self.sprites.get_mut(n).hidden = true;
            self.sprites.get_mut(x).hidden = true;
            return;
        };
        self.sprites.get_mut(n).hidden = false;
        let creations = self.creations();
        let s = self.setup();
        let Some(rec) = s.book.recipes.get(e.recipe()).cloned() else {
            return;
        };
        let rank = usize::from(rec.rank.min(3));
        let mut d = 1;
        if creations && s.save.flag(rules_s::flag::HALVE + rank as u32) {
            d = 2;
        }
        if o.energy {
            d *= 2;
        }
        let exp = s.book.exp_of(e.recipe(), o.bright);
        let extras_on = s.save.flag(rules_s::flag::EXTRAS);
        let serenity_row = s.save.flag(rules_s::flag::SERENITY)
            && rec.upgraded != 0
            && (matches!(self.synth.state, CREATIONS | 0xd)
                || (self.synth.state == COUNT && self.synth.category == 0));
        let store = |id: u16| s.book.store(&s.save, id);
        let mats: Vec<(Vec<u8>, u32, i64)> = rec
            .materials
            .iter()
            .map(|&(m, c)| {
                (
                    self.named(m, self.material_icon(m)),
                    rules_s::need(u32::from(c), d),
                    store(m),
                )
            })
            .collect();
        let mut extras = Vec::new();
        for (k, table) in [rules_s::BRIGHT, rules_s::ENERGY, rules_s::SERENITY]
            .iter()
            .enumerate()
        {
            if (k < 2 && extras_on) || (k == 2 && serenity_row) {
                let id = table[rank];
                let need = (k == 2 && e.upgraded()).then_some(1);
                extras.push((self.named(id, self.material_icon(id)), need, store(id)));
            }
        }
        let mut rank_text = format_message(&self.msg(0xbd8d), &[&self.msg(RANK_LABELS[rank])]);
        rank_text.truncate(0x40);
        let mut exp_text = num(exp);
        exp_text.extend(encode_number(" EXP"));
        // Header: rank and EXP, "Need/Quantity" and "Stock".
        let lx = group_at(seq, 66)[0];
        self.put(
            seq,
            PRIO_SUB,
            WHITE,
            None,
            Some(n),
            [0.; 2],
            Some(label(rank_text, 0, true)),
        );
        self.put(
            seq,
            PRIO_SUB,
            WHITE,
            None,
            Some(n),
            [lx, 0.],
            Some(label(exp_text, 1, true)),
        );
        let h = self.put(
            seq,
            PRIO_SUB,
            67,
            None,
            Some(n),
            [0.; 2],
            Some(label(self.msg(0xbd8e), 2, true)),
        );
        let hx = group_at(seq, 67)[0];
        self.put(
            seq,
            PRIO_SUB,
            BLANK_GROUP,
            None,
            Some(h),
            [hx, 0.],
            Some(label(self.msg(0xbd8f), 2, true)),
        );
        let (pad, tx, lx) = (
            Self::pad_of(seq, 70),
            Self::text_x(seq, 70),
            group_at(seq, 70)[0],
        );
        for (k, (name, need, have)) in mats.into_iter().enumerate().take(6) {
            let row = self.put(seq, PRIO_SUB, 70, None, Some(n), [0., pad * k as f32], None);
            self.put(
                seq,
                PRIO_VAL,
                WHITE,
                None,
                Some(row),
                [0.; 2],
                Some(label(name, 0, true)),
            );
            self.put(
                seq,
                PRIO_VAL,
                GREEN,
                None,
                Some(row),
                [tx, 0.],
                Some(label(num(need), 1, true)),
            );
            self.put(
                seq,
                PRIO_VAL,
                YELLOW,
                None,
                Some(row),
                [lx, 0.],
                Some(label(num(have), 1, true)),
            );
        }
        self.sprites.get_mut(x).hidden = !extras_on;
        let (pad, tx, lx) = (
            Self::pad_of(seq, 74),
            Self::text_x(seq, 74),
            group_at(seq, 74)[0],
        );
        for (k, (name, need, have)) in extras.into_iter().enumerate() {
            let row = self.put(seq, PRIO_SUB, 74, None, Some(x), [0., pad * k as f32], None);
            self.put(
                seq,
                PRIO_VAL,
                WHITE,
                None,
                Some(row),
                [0.; 2],
                Some(label(name, 0, true)),
            );
            if let Some(v) = need {
                self.put(
                    seq,
                    PRIO_VAL,
                    GREEN,
                    None,
                    Some(row),
                    [tx, 0.],
                    Some(label(num(v), 1, true)),
                );
            }
            self.put(
                seq,
                PRIO_VAL,
                YELLOW,
                None,
                Some(row),
                [lx, 0.],
                Some(label(num(have), 1, true)),
            );
        }
    }

    /// FUN_1402f9440 for a list that scrolls under fixed rows.
    fn scroll_list(
        &mut self,
        pad: &Pad,
        count: usize,
        shown: usize,
        page: usize,
        wrap: bool,
    ) -> bool {
        use bits::*;
        if count == 0 {
            return false;
        }
        let rows = count.min(shown);
        let max = count - rows;
        let (c, s) = (self.synth.cursor, self.synth.scroll);
        if pad.repeat & UP != 0 {
            if c > 0 {
                self.synth.cursor -= 1;
            } else if s > 0 {
                self.synth.scroll -= 1;
            } else if wrap && pad.trig & UP != 0 && count > 1 {
                self.synth.cursor = rows - 1;
                self.synth.scroll = max;
            }
        } else if pad.repeat & DOWN != 0 {
            if c + 1 < rows {
                self.synth.cursor += 1;
            } else if s < max {
                self.synth.scroll += 1;
            } else if wrap && pad.trig & DOWN != 0 && count > 1 {
                self.synth.cursor = 0;
                self.synth.scroll = 0;
            }
        } else if pad.repeat & L1 != 0 {
            if s > 0 {
                self.synth.scroll = s.saturating_sub(page);
            } else {
                self.synth.cursor = 0;
            }
        } else if pad.repeat & R1 != 0 {
            if s < max {
                self.synth.scroll = (s + page).min(max);
            } else {
                self.synth.cursor = rows - 1;
            }
        }
        (self.synth.cursor, self.synth.scroll) != (c, s)
    }

    // ---- A recipe's page (0xd / 0xf / 0x11) --------------------------------

    /// FUN_1402ae4b0, FUN_1402a60b0.
    fn build_detail(&mut self, seq: &Sequence) {
        self.synth.options = Options::default();
        let Some(e) = self.current_entry() else {
            return;
        };
        let s = self.setup();
        let rec = s.book.recipes.get(e.recipe()).cloned().unwrap_or_default();
        let extras = s.save.flag(rules_s::flag::EXTRAS);
        let serenity =
            rec.upgraded != 0 && self.synth.state == 0xd && s.save.flag(rules_s::flag::SERENITY);
        let mut options = vec![0];
        if extras {
            options.extend([1, 2]);
        }
        if serenity {
            options.push(3);
        }
        options.push(4);
        let plain_ok = s.book.can_make(&s.save, e.recipe(), false, false, true);
        self.synth.option_rows = options.clone();
        let p = self.put(seq, PRIO_FRAME, 82, Some(85), None, [0.; 2], None);
        self.synth.panel = Some((p, 86));
        let pad = Self::pad_of(seq, 89);
        let rows: Vec<Id> = (0..options.len())
            .map(|i| {
                self.put(
                    seq,
                    PRIO_LIST,
                    if i == 0 || i + 1 == options.len() {
                        87
                    } else {
                        89
                    },
                    None,
                    Some(p),
                    [0., pad * i as f32],
                    Some(kept(Vec::new())),
                )
            })
            .collect();
        let cursor = if !e.upgraded() && !plain_ok && options.len() > 3 {
            2
        } else {
            0
        };
        let mut l = MenuList::new(rows, cursor);
        // FUN_1402f8f70(list, 0): no wrap is the exe's; Start off.
        l.mask &= !0x40;
        self.synth.rows = l;
        self.synth.row_groups = [89; 4];
        let result = self.setup().book.result(e, false);
        if let (Some(ipic), Some(info)) =
            (self.data.picture_sequence.clone(), self.data.info(result))
        {
            let picture = info.picture;
            self.picture.request(seq, &ipic, &mut self.sprites, picture);
        }
        self.fill_detail(seq);
    }

    /// FUN_1402b09f0.
    fn fill_detail(&mut self, seq: &Sequence) {
        let Some((p, _)) = self.synth.panel.filter(|(p, _)| self.sprites.alive(*p)) else {
            return;
        };
        let Some(e) = self.current_entry() else {
            return;
        };
        let ids = std::mem::take(&mut self.synth.content);
        self.kill_all(ids);
        let o = self.synth.options;
        let s = self.setup();
        let rec = s.book.recipes.get(e.recipe()).cloned().unwrap_or_default();
        let rank = usize::from(rec.rank.min(3));
        let result = s.book.result(e, o.serenity);
        let r = usize::from(e.result) + usize::from(o.serenity && !e.upgraded());
        let badge = r % 2 == 1 && !bit(s.save.made, r);
        let two = s.save.flag(rules_s::flag::TWO_EXTRAS);
        let held = |id| self.data.stock_of(id);
        let name = self.named(result, None);
        let stock = held(result);
        let n = self.put(
            seq,
            PRIO_SUB,
            90,
            None,
            Some(p),
            [0.; 2],
            Some(label(name, 0, false)),
        );
        self.synth.content.push(n);
        if badge {
            let at = group_at(seq, 90);
            let b = self.put(seq, PRIO_VAL, BADGE_NEW_G, None, Some(n), at, None);
            self.synth.content.push(b);
        }
        let st = self.put(
            seq,
            PRIO_SUB,
            83,
            None,
            Some(p),
            [0.; 2],
            Some(label(self.msg(0xbf21), 0, true)),
        );
        self.synth.content.push(st);
        let lx = group_at(seq, 83)[0];
        let c = self.put(
            seq,
            PRIO_SUB,
            YELLOW,
            None,
            Some(st),
            [lx, 0.],
            Some(label(num(stock), 1, true)),
        );
        self.synth.content.push(c);
        let cursor_option = self
            .synth
            .option_rows
            .get(self.synth.rows.cursor)
            .copied()
            .unwrap_or(4);
        let help = self.msg(OPTION_HELP[cursor_option]);
        let h = self.put(
            seq,
            PRIO_SUB,
            84,
            None,
            Some(p),
            [0.; 2],
            Some(label(help, 0, true)),
        );
        self.synth.content.push(h);
        let tx = Self::text_x(seq, 89);
        let rows = self.synth.rows.rows.clone();
        let on = o.count();
        let save = self.setup().save.clone();
        let book = self.setup().book.clone();
        for (i, &row) in rows.iter().enumerate() {
            let option = self.synth.option_rows[i];
            let (text, grey) = match option {
                0 => (self.msg(0xbf1a), false),
                4 => (self.msg(0xbf1b), false),
                k => {
                    let id = [rules_s::BRIGHT, rules_s::ENERGY, rules_s::SERENITY][k - 1][rank];
                    let this_on = [o.bright, o.energy, o.serenity][k - 1];
                    let full = !this_on && on > u32::from(two);
                    let empty = book.store(&save, id) == 0;
                    (self.named(id, self.material_icon(id)), full || empty)
                }
            };
            let g = if grey { GREY } else { WHITE };
            let t = self.put(
                seq,
                PRIO_LIST + 1,
                g,
                None,
                Some(row),
                [tx, 0.],
                Some(label(text, 0, true)),
            );
            self.synth.content.push(t);
            let ticked = match option {
                1 => o.bright,
                2 => o.energy,
                3 => o.serenity,
                _ => false,
            };
            if ticked {
                let m = self.put(
                    seq,
                    PRIO_LIST + 1,
                    DONE_MARK,
                    None,
                    Some(row),
                    [0.; 2],
                    None,
                );
                self.synth.content.push(m);
            }
        }
    }

    // ---- Material Log, Collection List, stock (10, 0xb, 0x17) -------------

    /// FUN_1402ade90 / FUN_1402aeac0.
    fn build_log(&mut self, seq: &Sequence) {
        let p = self.put(seq, PRIO_FRAME, 103, Some(104), None, [0.; 2], None);
        self.synth.panel = Some((p, 105));
        self.tally_panel(seq, p);
        let log = self.synth.state == LOG;
        self.square_hint(seq, if log { 0xbcdf } else { 0xbce1 });
        let all = self.setup().show_all;
        let rows = if log {
            let n = (0..rules_s::MATERIALS)
                .filter(|&i| self.setup().save.lifetime[i] != 0 || all)
                .count();
            n.div_ceil(2)
        } else {
            self.synth.rows_list.len()
        };
        self.synth.view = 0;
        self.synth.view_count = rows.saturating_sub(8).max(1);
        let carrier = self.put(seq, PRIO_LIST, BLANK_GROUP, None, Some(p), [0.; 2], None);
        let mut l = MenuList::new(vec![carrier], 0);
        l.mask = (l.mask & !0x10) | 0x100;
        self.synth.rows = l;
        self.synth.row_groups = [BLANK_GROUP; 4];
        self.synth.cursor = 0;
        self.synth.scroll = 0;
        self.synth_scrollbar(seq, rows.max(1), 9);
        if log {
            self.fill_cells(seq);
        } else {
            self.fill_lists(seq);
        }
    }

    /// FUN_1402a4270: ranks S..C, the 15 types and the kinds.
    fn tally_panel(&mut self, seq: &Sequence, p: Id) {
        let ids = std::mem::take(&mut self.synth.detail);
        self.kill_all(ids);
        let (ranks, types, kinds, _) = self.tallies(false);
        let (_, ever, _, _) = self.tallies(true);
        let all = self.setup().show_all;
        let new = self.synth.new;
        let pad = Self::pad_of(seq, 99);
        let at = group_at(seq, 99);
        for i in 0..4 {
            let r = 3 - i;
            let row = self.put(
                seq,
                PRIO_SUB,
                99,
                None,
                Some(p),
                [0., pad * i as f32],
                Some(label(self.msg(RANK_LABELS[r]), 0, false)),
            );
            let g = if new.ranks >> i & 1 != 0 {
                WHITE
            } else {
                ORANGE
            };
            let v = self.put(
                seq,
                PRIO_VAL,
                g,
                None,
                Some(row),
                at,
                Some(label(num(ranks[r]), 1, true)),
            );
            self.synth.detail.extend([row, v]);
        }
        let (pad, tx, at) = (
            Self::pad_of(seq, 100),
            Self::text_x(seq, 100),
            group_at(seq, 100),
        );
        for (i, &t) in TYPE_LABELS.iter().enumerate() {
            let shown = ever[i] > 0 || all;
            let (g, text) = if shown {
                (100, Some(label(self.msg(t), 0, false)))
            } else {
                (BLANK_GROUP, None)
            };
            let cell = self.put(
                seq,
                PRIO_SUB,
                g,
                None,
                Some(p),
                [(i % 4) as f32 * tx, (i / 4) as f32 * pad],
                text,
            );
            self.synth.detail.push(cell);
            if shown {
                let g = if new.types >> i & 1 != 0 {
                    WHITE
                } else {
                    ORANGE
                };
                let v = self.put(
                    seq,
                    PRIO_VAL,
                    g,
                    None,
                    Some(cell),
                    at,
                    Some(label(num(types[i]), 1, true)),
                );
                self.synth.detail.push(v);
            }
        }
        let mut k = num(kinds);
        k.extend(self.msg(0xbbc7));
        let t = self.put(
            seq,
            PRIO_SUB,
            101,
            None,
            Some(p),
            [0.; 2],
            Some(label(k, 1, true)),
        );
        self.synth.detail.push(t);
    }

    /// FUN_1402aed50.
    fn build_stock(&mut self, seq: &Sequence) {
        let p = self.put(seq, PRIO_FRAME, 113, Some(114), None, [0.; 2], None);
        self.synth.panel = Some((p, 115));
        match self.synth.back {
            Some(CREATIONS) => self.square_hint(seq, 0xbecb),
            Some(FREE) => self.square_hint(seq, 0xbecc),
            Some(RECIPES) => self.square_hint(seq, 0xbecd),
            _ => {
                let h = self.synth.hint.take();
                self.kill(h);
            }
        }
        let n = self.setup().save.store.iter().filter(|&&v| v != 0).count();
        let rows = n.div_ceil(2);
        self.synth.view = 0;
        self.synth.view_count = rows.saturating_sub(12).max(1);
        let carrier = self.put(seq, PRIO_LIST, BLANK_GROUP, None, Some(p), [0.; 2], None);
        let mut l = MenuList::new(vec![carrier], 0);
        l.mask &= !0x10;
        if self.synth.back != Some(TOP) {
            l.mask |= 0x100;
        }
        self.synth.rows = l;
        self.synth.row_groups = [BLANK_GROUP; 4];
        self.synth_scrollbar(seq, rows.max(1), 13);
        self.fill_cells(seq);
    }

    /// FUN_1402a4910 + FUN_1402affa0: the material cells, two per row.
    fn fill_cells(&mut self, seq: &Sequence) {
        let Some((p, _)) = self.synth.panel else {
            return;
        };
        let ids = std::mem::take(&mut self.synth.content);
        self.kill_all(ids);
        let log = self.synth.state == LOG;
        let (cells, cell_group, count_group) = if log {
            (0x12, 0x60, ORANGE)
        } else {
            (0x1a, 0x6f, YELLOW)
        };
        let s = self.setup();
        let listed: Vec<usize> = (0..rules_s::MATERIALS)
            .filter(|&i| {
                if log {
                    s.save.lifetime[i] != 0 || s.show_all
                } else {
                    s.save.store[i] != 0
                }
            })
            .collect();
        let (pad, tx) = (Self::pad_of(seq, 0x60), Self::text_x(seq, 0x60));
        let at = group_at(seq, 0x60);
        if listed.is_empty() {
            let t = label(self.msg(if log { 0xbce5 } else { 0xbce7 }), 2, false);
            let g = if log { 0x66 } else { 0x70 };
            let c = self.put(seq, PRIO_SUB, g, None, Some(p), [0.; 2], Some(t));
            self.synth.content.push(c);
            return;
        }
        let first = self.synth.view * 2;
        for (k, &i) in listed.iter().skip(first).take(cells).enumerate() {
            let s = self.setup();
            let Some(m) = s.book.materials.get(i).copied() else {
                continue;
            };
            let count = if log {
                self.synth.snapshot.get(i).copied().unwrap_or(0)
            } else {
                s.save.store[i]
            };
            let masked = log && s.save.lifetime[i] == 0;
            let name = if masked {
                self.masked(m.id)
            } else {
                self.data.info(m.id).map_or(Vec::new(), |x| x.name.clone())
            };
            let changed = bit(self.synth.new.changed, i);
            let fresh = bit(self.synth.new.material, i);
            let rank_icon = RANK_ICONS[usize::from(m.rank.min(3))];
            let type_label = self.msg(TYPE_LABELS[usize::from(m.kind).min(14)]);
            let cell = self.put(
                seq,
                PRIO_SUB,
                cell_group,
                None,
                Some(p),
                [(k % 2) as f32 * tx, (k / 2) as f32 * pad],
                Some(label(name, 0, false)),
            );
            let g = if changed { WHITE } else { count_group };
            let v = self.put(
                seq,
                PRIO_VAL,
                g,
                None,
                Some(cell),
                at,
                Some(label(num(count), 1, true)),
            );
            let r = self.put(
                seq,
                PRIO_VAL,
                rank_icon,
                None,
                Some(cell),
                [0.; 2],
                Some(label(type_label, 0, false)),
            );
            self.synth.content.extend([cell, v, r]);
            if fresh {
                let g = if self.synth.first_page {
                    BADGE_NEW_G
                } else {
                    BADGE_SEEN_G
                };
                let b = self.put(seq, PRIO_HINT, g, None, Some(cell), at, None);
                self.synth.content.push(b);
            }
        }
    }

    /// FUN_1402a4cc0 + FUN_1402b1570: the collection rows.
    fn fill_lists(&mut self, seq: &Sequence) {
        let Some((p, _)) = self.synth.panel else {
            return;
        };
        let ids = std::mem::take(&mut self.synth.content);
        self.kill_all(ids);
        if self.synth.rows_list.is_empty() {
            let mut t = label(self.msg(0xc194), 2, false);
            t.offset = [15., 0.];
            let c = self.put(seq, PRIO_SUB, 102, None, Some(p), [0.; 2], Some(t));
            self.synth.content.push(c);
            return;
        }
        let pad = Self::pad_of(seq, 98);
        let at = group_at(seq, 98);
        let rows: Vec<(usize, bool)> = self
            .synth
            .rows_list
            .iter()
            .copied()
            .skip(self.synth.view)
            .take(9)
            .collect();
        for (k, (c, done)) in rows.into_iter().enumerate() {
            let s = self.setup();
            let text = s.conditions.get(c).map_or(Vec::new(), |&t| self.msg(t));
            let cond = s.book.conditions.get(c).copied().unwrap_or_default();
            let row = self.put(seq, PRIO_SUB, 98, None, Some(p), [0., pad * k as f32], None);
            let g = if done { WHITE } else { GREY };
            let t = self.put(
                seq,
                PRIO_SUB,
                g,
                None,
                Some(row),
                [0.; 2],
                Some(label(text, 0, true)),
            );
            self.synth.content.extend([row, t]);
            if done {
                let m = self.put(seq, PRIO_SUB, DONE_MARK, None, Some(row), [0.; 2], None);
                self.synth.content.push(m);
            }
            let reward = if !done && cond.kind == 0 {
                self.masked(cond.reward)
            } else if !done {
                self.masked_text()
            } else if cond.kind == 0 {
                self.named(cond.reward, self.material_icon(cond.reward))
            } else {
                let id = match cond.reward {
                    0 => 0xc1c3,
                    1 => 0xcc7d,
                    _ => 0xc1c4,
                };
                format_message(&self.msg(id), &[&self.msg(0xc1c5)])
            };
            let r = self.put(
                seq,
                PRIO_VAL,
                g,
                None,
                Some(row),
                [at[0], 0.],
                Some(label(reward, 0, true)),
            );
            self.synth.content.push(r);
            if bit(self.synth.new.condition, c) {
                let gb = if self.synth.first_page {
                    BADGE_NEW_G
                } else {
                    BADGE_SEEN_G
                };
                let b = self.put(seq, PRIO_HINT, gb, None, Some(row), at, None);
                self.synth.content.push(b);
            }
        }
    }

    /// FUN_1402a3b60: the log's counts climb toward the lifetime counts.
    fn count_up(&mut self, seq: &Sequence, fast: bool) {
        let lifetime = self.setup().save.lifetime;
        let mut changed = false;
        for (i, &life) in lifetime.iter().enumerate() {
            if self.synth.snapshot.get(i).is_none_or(|&v| v == life) {
                continue;
            }
            let m = self
                .setup()
                .book
                .materials
                .get(i)
                .copied()
                .unwrap_or_default();
            self.synth.new.changed |= 1 << i;
            self.synth.new.ranks |= 1 << (3 - usize::from(m.rank.min(3)));
            self.synth.new.types |= 1 << usize::from(m.kind).min(31);
            let s = &mut self.synth.snapshot[i];
            *s = if fast || *s > life { life } else { *s + 1 };
            changed = true;
        }
        if changed {
            if let Some((p, _)) = self.synth.panel {
                self.tally_panel(seq, p);
            }
            if self.synth.state == LOG {
                self.fill_cells(seq);
            }
        }
    }

    // ---- Notices ----------------------------------------------------------

    /// FUN_1402a5050: the backdrop, a box with the text and one OK.
    fn open_synth_notice(&mut self, seq: &Sequence, text: Vec<u8>) {
        if !self.sprites_alive(self.synth.notice.backdrop) {
            let b = self.put(seq, PRIO_NOTICE, 0, Some(1), None, [0.; 2], None);
            self.synth.notice.backdrop = Some(b);
        }
        let n = self.put(
            seq,
            PRIO_NOTICE,
            NOTICE[0],
            Some(NOTICE[1]),
            None,
            [0.; 2],
            Some(label(text, 2, false)),
        );
        self.notice = Some(n);
        self.notice_ok(seq, n);
    }

    fn notice_ok(&mut self, seq: &Sequence, n: Id) {
        let mut ok = kept(self.data.texts.ok.clone());
        ok.align = 2;
        ok.offset = [seq.groups[CHOICE_ROWS[0]].text_position_x as f32, 0.];
        let r = self.create(
            seq,
            PRIO_CHOICE,
            CHOICE_ROWS[0],
            Some(CHOICE_ROWS[3]),
            Some(ok),
        );
        self.child(r, n);
        let mut list = MenuList::new(vec![r], 0);
        // FUN_1402f8d50(list, 0x60): only decide.
        list.mask &= !0x60;
        self.choice = list;
        self.synth.substate = 0;
    }

    /// FUN_1402a5290: "Synthesized item!" with the item, its description
    /// and its picture.
    fn open_made(&mut self, seq: &Sequence, result: u16) {
        if !self.sprites_alive(self.synth.notice.backdrop) {
            let b = self.put(seq, PRIO_NOTICE, 0, Some(1), None, [0.; 2], None);
            self.synth.notice.backdrop = Some(b);
        }
        let n = self.put(
            seq,
            PRIO_NOTICE,
            10,
            Some(11),
            None,
            [0.; 2],
            Some(label(self.msg(0xbef6), 2, true)),
        );
        self.notice = Some(n);
        let f = self.put(seq, PRIO_FRAME_2, 48, Some(52), None, [0.; 2], None);
        self.synth.notice.frame = Some(f);
        let name = self.named(result, None);
        let nb = self.put(
            seq,
            PRIO_NOTICE,
            49,
            Some(50),
            None,
            [0.; 2],
            Some(label(name, 2, false)),
        );
        self.synth.notice.name = Some(nb);
        let desc = self
            .data
            .info(result)
            .map_or(Vec::new(), |i| i.description.clone());
        let at = group_at(seq, 49);
        self.put(
            seq,
            PRIO_NOTICE,
            WHITE,
            None,
            Some(nb),
            at,
            Some(label(desc, 2, true)),
        );
        self.notice_ok(seq, n);
        if let (Some(ipic), Some(info)) =
            (self.data.picture_sequence.clone(), self.data.info(result))
        {
            let picture = info.picture;
            self.picture.request(seq, &ipic, &mut self.sprites, picture);
        }
    }

    /// FUN_1402aa460 / FUN_1402aa4c0: the notice closes.
    fn close_synth_notice(&mut self, seq: &Sequence, last: bool) {
        let box_out = if self.synth.state == MADE {
            12
        } else {
            NOTICE[2]
        };
        self.close(seq, self.notice, box_out);
        let rows = self.choice.rows.clone();
        self.close_rows(seq, &rows, CHOICE_ROWS[1]);
        if self.synth.state == MADE {
            self.close(seq, self.synth.notice.frame, 53);
            self.close(seq, self.synth.notice.name, 51);
            if let Some(ipic) = self.data.picture_sequence.clone() {
                self.picture.close(seq, &ipic, &mut self.sprites);
            }
        }
        if last {
            self.close(seq, self.synth.notice.backdrop, 2);
        }
    }

    fn notice_gone(&self) -> bool {
        !self.sprites_alive(self.notice)
            && !self.rows_alive(&self.choice)
            && !self.sprites_alive(self.synth.notice.frame)
            && !self.sprites_alive(self.synth.notice.name)
    }

    /// The next entry notice (FUN_1402a7bc0), with its item when it has one.
    fn next_entry_notice(&mut self, seq: &Sequence) -> bool {
        let n = self.synth.notices;
        if n == 0 {
            return false;
        }
        let k = n.trailing_zeros() as usize;
        let mut arg = None;
        match k {
            1 => {
                let c = self.synth.item_conditions;
                if c != 0 {
                    let i = c.trailing_zeros() as usize;
                    self.synth.item_conditions &= !(1 << i);
                    let id = self.setup().book.conditions.get(i).map_or(0, |c| c.reward);
                    arg = Some(id);
                }
                if self.synth.item_conditions == 0 {
                    self.synth.notices &= !(1 << k);
                }
            }
            4 => {
                let u = self.synth.unlocked;
                if u != 0 {
                    let i = u.trailing_zeros() as usize;
                    self.synth.unlocked &= !(1 << i);
                    arg = self.setup().book.materials.get(i).map(|m| m.id);
                }
                if self.synth.unlocked == 0 {
                    self.synth.notices &= !(1 << k);
                }
            }
            _ => self.synth.notices &= !(1 << k),
        }
        let template = self.msg(ENTRY_NOTICES[k.min(5)]);
        let text = match arg {
            Some(id) => {
                let icon = match self.material_icon(id) {
                    Some(i) if self.data.info(id).is_some_and(|x| x.kind == 0x10) => vec![0x09, i],
                    _ => self
                        .data
                        .info(id)
                        .map_or(Vec::new(), |x| vec![0x09, x.icon]),
                };
                let name = self.data.info(id).map_or(Vec::new(), |x| x.name.clone());
                format_message(&template, &[&icon, &name])
            }
            None => template,
        };
        self.open_synth_notice(seq, text);
        true
    }

    // ---- The frame ----------------------------------------------------------

    /// Everything of synthesis on screen leaves (`out` = scene to play).
    fn leave_page(&mut self, seq: &Sequence) {
        if let Some((p, out)) = self.synth.panel.take()
            && self.sprites.alive(p)
        {
            self.sprites.close(seq, p, out);
        }
        for (id, out) in [
            (self.synth.needed.take(), 69),
            (self.synth.extras.take(), 73),
            (self.synth.level_panel.take(), 65),
            (self.synth.hint.take(), 56),
        ] {
            self.close(seq, id, out);
        }
        let rows = std::mem::take(&mut self.synth.rows.rows);
        let groups = self.synth.row_groups;
        for r in rows {
            if self.sprites.alive(r) {
                if groups[1] == BLANK_GROUP || groups[1] == 79 || groups[1] == 89 {
                    self.sprites.kill(r);
                } else {
                    self.sprites.close(seq, r, groups[1]);
                }
            }
        }
        for s in std::mem::take(&mut self.scrollbar) {
            self.sprites.kill(s);
        }
        let ids = std::mem::take(&mut self.synth.content);
        self.kill_all(ids);
        let ids = std::mem::take(&mut self.synth.detail);
        self.kill_all(ids);
        self.hide_help(seq);
    }

    /// The page's own sprites are gone. The side panels a list keeps while
    /// its recipe page opens and closes (`go_detail`: the level, needed and
    /// extras panels stay) are not waited for; a full page change has
    /// already taken and closed them (`leave_page`).
    fn page_gone(&self) -> bool {
        let kept: Vec<usize> = [self.synth.needed, self.synth.extras, self.synth.level_panel]
            .into_iter()
            .flatten()
            .map(|id| id.0)
            .collect();
        !self.rows_alive(&self.synth.rows)
            && self.sprites.list.iter().enumerate().all(|(i, s)| {
                s.dead
                    || !(PRIO_FRAME..=PRIO_HINT).contains(&s.prio)
                    || s.parent.is_some()
                    || kept.contains(&i)
            })
    }

    /// Leaves for `next` (substate 2).
    fn go(&mut self, seq: &Sequence, next: u8) {
        self.leave_page(seq);
        if next == SHOP {
            self.layout
                .set_scene(PAGES[3].scene[1], Some(PAGES[0].scene[2]));
        }
        self.synth.next = next;
        self.synth.substate = 2;
    }

    /// FUN_1402ad1e0: Start closes the whole shop.
    fn close_all(&mut self, seq: &Sequence) {
        self.leave_page(seq);
        self.layout.set_scene(SCENE_CLOSE_ALL, None);
        self.close_synth_notice(seq, true);
        self.state = State::Top;
        self.start_exit(seq);
    }

    /// One frame of synthesis input. Returns whether the cursor moved.
    pub(super) fn synth_tick(&mut self, seq: &Sequence, pad: &Pad, sounds: &mut Vec<u32>) -> bool {
        if self.synth.substate == 2 && !matches!(self.synth.state, ENTRY | ERROR | MADE | LEVEL_UP)
        {
            if self.page_gone() {
                let next = self.synth.next;
                let back = matches!(self.synth.state, 0xd | 0xf | 0x11 | STOCK_PAGE)
                    && matches!(next, CREATIONS | FREE | RECIPES);
                // S+0x124d: the visit's first page is over.
                self.synth.first_page = false;
                self.enter_page(seq, next, back && self.synth.state != STOCK_PAGE);
                if matches!(next, CREATIONS | FREE | RECIPES) && self.synth.needed.is_none() {
                    self.needed_panels(seq);
                    self.level_panel(seq);
                    self.recipe_info(seq, Options::default());
                    self.level_text(seq);
                }
            } else if pad.trig != 0 {
                let rows = self.synth.rows.rows.clone();
                self.kill_all(rows);
            }
            return false;
        }
        if self.synth.substate == 0 {
            self.synth.substate = 1;
        }
        match self.synth.state {
            TOP => self.categories_tick(seq, pad, sounds),
            LOG | LISTS => {
                if self.synth.first_page {
                    let fast = self.held != 0 || pad.trig != 0;
                    self.count_up(seq, fast);
                }
                self.cells_tick(seq, pad, sounds)
            }
            STOCK_PAGE => self.cells_tick(seq, pad, sounds),
            CREATIONS | FREE | RECIPES => self.results_tick(seq, pad, sounds),
            0xd | 0xf | 0x11 => self.detail_tick(seq, pad, sounds),
            ENTRY | ERROR | LEVEL_UP | MADE => {
                self.notice_state_tick(seq, pad, sounds);
                false
            }
            COUNT => {
                self.count_tick(seq, pad);
                false
            }
            _ => false,
        }
    }

    /// FUN_1402a99d0.
    fn categories_tick(&mut self, seq: &Sequence, pad: &Pad, sounds: &mut Vec<u32>) -> bool {
        let (pick, moved) = self.synth.rows.input(pad);
        if moved {
            sounds.push(SOUND_CURSOR);
            self.synth_help(seq);
            return true;
        }
        match pick {
            Pick::Row(i) => {
                sounds.push(SOUND_DECIDE);
                let c = self.category_at(i);
                self.synth.category = c;
                let next = CATEGORY_STATE[c];
                if next == STOCK_PAGE {
                    self.synth.back = Some(TOP);
                }
                if matches!(next, CREATIONS | FREE | RECIPES) {
                    self.synth.cursor = 0;
                    self.synth.scroll = 0;
                }
                self.go(seq, next);
            }
            Pick::Cancel => {
                sounds.push(SOUND_CLOSE);
                self.go(seq, SHOP);
            }
            Pick::Start => {
                sounds.push(SOUND_CLOSE);
                self.close_all(seq);
            }
            _ => {}
        }
        false
    }

    /// FUN_1402a79a0, FUN_1402a94a0, FUN_1402a9690.
    fn cells_tick(&mut self, seq: &Sequence, pad: &Pad, sounds: &mut Vec<u32>) -> bool {
        use bits::*;
        let before = self.synth.view;
        let n = self.synth.view_count;
        if pad.repeat & UP != 0 && self.synth.view > 0 {
            self.synth.view -= 1;
        } else if pad.repeat & DOWN != 0 && self.synth.view + 1 < n {
            self.synth.view += 1;
        } else if pad.repeat & L1 != 0 {
            self.synth.view = self.synth.view.saturating_sub(9);
        } else if pad.repeat & R1 != 0 {
            self.synth.view = (self.synth.view + 9).min(n - 1);
        }
        if self.synth.view != before {
            sounds.push(SOUND_CURSOR);
            if self.synth.state == LISTS {
                self.fill_lists(seq);
            } else {
                self.fill_cells(seq);
            }
            let (count, shown) = match self.synth.state {
                STOCK_PAGE => (n + 12, 13),
                _ => (n + 8, 9),
            };
            self.place_synth_scrollbar(seq, count, shown, self.synth.view);
            return false;
        }
        let state = self.synth.state;
        if pad.trig & DECIDE != 0 {
            sounds.push(SOUND_INVALID);
        } else if pad.trig & SQUARE != 0 && self.synth.rows.mask & 0x100 != 0 {
            sounds.push(SOUND_DECIDE);
            match state {
                LOG => {
                    self.synth.category = 5;
                    self.go(seq, LISTS);
                }
                LISTS => {
                    self.synth.category = 4;
                    self.go(seq, LOG);
                }
                _ => {
                    let back = self.synth.back.take().unwrap_or(TOP);
                    self.go(seq, back);
                }
            }
        } else if pad.trig & CANCEL != 0 {
            sounds.push(SOUND_CLOSE);
            let back = if state == STOCK_PAGE {
                self.synth.back.take().unwrap_or(TOP)
            } else {
                TOP
            };
            self.go(seq, back);
        } else if pad.trig & START != 0 {
            sounds.push(SOUND_CLOSE);
            self.close_all(seq);
        }
        false
    }

    /// FUN_1402a9130.
    fn results_tick(&mut self, seq: &Sequence, pad: &Pad, sounds: &mut Vec<u32>) -> bool {
        use bits::*;
        let count = self.synth.list.len();
        if self.scroll_list(pad, count, 12, 12, true) {
            sounds.push(SOUND_CURSOR);
            self.synth.rows.cursor = self.synth.cursor;
            self.fill_results(seq);
            self.recipe_info(seq, Options::default());
            let (s, n) = (self.synth.scroll, count);
            self.place_synth_scrollbar(seq, n, 12, s);
            return true;
        }
        let state = self.synth.state;
        if pad.trig & DECIDE != 0 {
            let creations = self.creations();
            let ok = self.current_entry().is_some_and(|e| {
                let s = self.setup();
                !e.masked && s.book.can_make_any(&s.save, e, creations)
            });
            if !ok {
                sounds.push(SOUND_INVALID);
                return false;
            }
            sounds.push(SOUND_DECIDE);
            let next = state + 1;
            self.go_detail(seq, next);
        } else if pad.trig & SQUARE != 0 {
            sounds.push(SOUND_DECIDE);
            self.synth.back = Some(state);
            self.go(seq, STOCK_PAGE);
        } else if pad.trig & CANCEL != 0 {
            sounds.push(SOUND_CLOSE);
            self.go(seq, TOP);
        } else if pad.trig & START != 0 {
            sounds.push(SOUND_CLOSE);
            self.close_all(seq);
        }
        false
    }

    /// The list stays; its panel goes and the recipe's page comes.
    fn go_detail(&mut self, seq: &Sequence, next: u8) {
        // FUN_1402aa740 / FUN_1402aa780: the recipe panel and the hint go.
        if let Some((p, out)) = self.synth.panel.take()
            && self.sprites.alive(p)
        {
            self.sprites.close(seq, p, out);
        }
        let h = self.synth.hint.take();
        self.close(seq, h, 56);
        let rows = std::mem::take(&mut self.synth.rows.rows);
        self.kill_all(rows);
        for s in std::mem::take(&mut self.scrollbar) {
            self.sprites.kill(s);
        }
        let ids = std::mem::take(&mut self.synth.content);
        self.kill_all(ids);
        self.hide_help(seq);
        self.synth.next = next;
        self.synth.substate = 2;
    }

    /// FUN_1402a8af0.
    fn detail_tick(&mut self, seq: &Sequence, pad: &Pad, sounds: &mut Vec<u32>) -> bool {
        let (pick, moved) = self.synth.rows.input(pad);
        if moved {
            sounds.push(SOUND_CURSOR);
            self.fill_detail(seq);
            return true;
        }
        let state = self.synth.state;
        let list_state = state - 1;
        match pick {
            Pick::Row(i) => {
                let option = self.synth.option_rows.get(i).copied().unwrap_or(4);
                match option {
                    0 => self.try_synthesize(seq, sounds),
                    4 => {
                        sounds.push(SOUND_DECIDE);
                        self.back_to_list(seq, list_state);
                    }
                    k => {
                        let o = self.synth.options;
                        let on = [o.bright, o.energy, o.serenity][k - 1];
                        // The exe tests the row's bit, not the option's.
                        let row_on = match i {
                            1 => o.bright,
                            2 => o.energy,
                            3 => o.serenity,
                            _ => false,
                        };
                        let e = self.current_entry();
                        let s = self.setup();
                        let rank = e
                            .and_then(|e| s.book.recipes.get(e.recipe()))
                            .map_or(0, |r| r.rank);
                        let two = u32::from(s.save.flag(rules_s::flag::TWO_EXTRAS));
                        let creations = state == 0xd;
                        let allowed = row_on
                            || (o.count() < 1 + two
                                && s.book.extra_allowed(&s.save, k - 1, rank, true, creations));
                        if !allowed {
                            sounds.push(SOUND_INVALID);
                            return false;
                        }
                        sounds.push(SOUND_DECIDE);
                        let o = &mut self.synth.options;
                        match k {
                            1 => o.bright = !on,
                            2 => o.energy = !on,
                            _ => o.serenity = !on,
                        }
                        let o = self.synth.options;
                        if k < 3 {
                            self.recipe_info(seq, o);
                        }
                        self.fill_detail(seq);
                    }
                }
            }
            Pick::Cancel => {
                sounds.push(SOUND_CLOSE);
                self.back_to_list(seq, list_state);
            }
            Pick::Start => {
                sounds.push(SOUND_CLOSE);
                self.close_all(seq);
            }
            _ => {}
        }
        false
    }

    fn back_to_list(&mut self, seq: &Sequence, list_state: u8) {
        if let Some(ipic) = self.data.picture_sequence.clone() {
            self.picture.close(seq, &ipic, &mut self.sprites);
        }
        self.go_detail(seq, list_state);
    }

    fn try_synthesize(&mut self, seq: &Sequence, sounds: &mut Vec<u32>) {
        let Some(e) = self.current_entry() else {
            return;
        };
        let creations = self.synth.state == 0xd;
        let o = self.synth.options;
        let s = self.setup();
        match s.book.check(&s.save, &self.data.stock, e, o, creations) {
            Err(refusal) => {
                sounds.push(SOUND_DECIDE);
                self.synth.back = Some(self.synth.state);
                self.synth.state = ERROR;
                let text = self.msg(refusal.message());
                self.open_synth_notice(seq, text);
            }
            Ok(result) => {
                sounds.push(SOUND_SYNTHESIZED);
                self.synth.back = Some(self.synth.state);
                self.synth.state = MADE;
                self.synth.made = result;
                self.open_made(seq, result);
            }
        }
    }

    /// The notice states: 0x12, 0x13, 0x14, 0x16.
    fn notice_state_tick(&mut self, seq: &Sequence, pad: &Pad, sounds: &mut Vec<u32>) {
        match self.synth.substate {
            0 | 1 => {
                let (pick, _) = self.choice.input(pad);
                if matches!(pick, Pick::Row(_)) {
                    sounds.push(SOUND_DECIDE);
                    let last = match self.synth.state {
                        ENTRY => self.synth.notices == 0,
                        LEVEL_UP => self.synth.level_seen >= self.setup().save.level,
                        _ => true,
                    };
                    if self.synth.state == MADE
                        && let Some((p, _)) = self.synth.panel.take()
                    {
                        self.close(seq, Some(p), 86);
                    }
                    self.close_synth_notice(seq, last);
                    self.synth.substate = 2;
                }
            }
            _ => {
                if !self.notice_gone() {
                    return;
                }
                self.notice = None;
                self.choice = MenuList::new(Vec::new(), 0);
                let state = self.synth.state;
                if state == ENTRY && self.next_entry_notice(seq) {
                    return;
                }
                match state {
                    LEVEL_UP if self.synth.level_seen < self.setup().save.level => {
                        self.level_up_notice(seq);
                    }
                    MADE => self.after_made(seq),
                    LEVEL_UP => {
                        self.synth.state = COUNT;
                        self.synth.substate = 2;
                        self.count_tick(seq, pad);
                    }
                    _ => {
                        let back = self.synth.back.take().unwrap_or(TOP);
                        self.synth.state = back;
                        self.synth.substate = 1;
                        if !self.rows_alive(&self.synth.rows) {
                            self.enter_page(seq, back, false);
                        }
                        let s = self.synth.notice.backdrop.take();
                        self.kill(s);
                    }
                }
            }
        }
    }

    /// State 0x14's close: the item goes to the stock, the count starts
    /// (FUN_1402ad530).
    fn after_made(&mut self, seq: &Sequence) {
        let Some(e) = self.current_entry() else {
            return;
        };
        let result = self.synth.made;
        let n = self.data.stock_of(result);
        self.data.stock.insert(result, (n + 1).min(99) as u8);
        self.synth.state = COUNT;
        self.synth.substate = 0;
        let o = self.synth.options;
        let creations = self.synth.category == 0;
        let s = self.setup();
        let (pending, level) = (s.book.cost(&s.save, e, o, creations), s.save.level);
        self.synth.pending = pending;
        self.synth.level_seen = level;
        let b = self.synth.notice.backdrop.take();
        self.kill(b);
        let _ = seq;
    }

    /// FUN_1402a76d0.
    fn count_tick(&mut self, seq: &Sequence, pad: &Pad) {
        if self.synth.substate != 2 {
            let fast = self.held != 0 || pad.trig != 0;
            let mut pending = std::mem::take(&mut self.synth.pending);
            let setup = self.setup_mut();
            let changed = pending.step(&setup.book, &mut setup.save, fast);
            self.synth.pending = pending;
            self.level_text(seq);
            if changed {
                return;
            }
            if self.synth.level_seen != self.setup().save.level {
                self.level_up_notice(seq);
                return;
            }
            self.synth.substate = 2;
        }
        // Leaving: the result is made, levels' bits set, back to the list.
        let Some(e) = self.current_entry() else {
            self.enter_page(seq, TOP, false);
            return;
        };
        let serenity = self.synth.options.serenity;
        let setup = self.setup_mut();
        let new = setup.book.finish(&mut setup.save, e.result, serenity);
        self.synth.new.result |= new;
        let list_state = [CREATIONS, FREE, RECIPES][self.synth.category.min(2)];
        self.enter_page(seq, list_state, true);
        if self.synth.needed.is_none() {
            self.needed_panels(seq);
            self.level_panel(seq);
            self.recipe_info(seq, Options::default());
            self.level_text(seq);
        }
    }

    /// State 0x16's notice: one per level gained.
    fn level_up_notice(&mut self, seq: &Sequence) {
        self.synth.level_seen += 1;
        self.synth.state = LEVEL_UP;
        let level = usize::from(self.synth.level_seen);
        let arg = self.msg(LEVEL_TEXTS[level.min(8)]);
        let text = format_message(&self.msg(0xbed1), &[&arg]);
        self.open_synth_notice(seq, text);
    }

    /// The synthesis rows the glove follows.
    pub(super) fn synth_active(&self) -> Option<(&MenuList, [usize; 4])> {
        match self.synth.state {
            TOP | CREATIONS | FREE | RECIPES | 0xd | 0xf | 0x11
                if !self.synth.rows.rows.is_empty() =>
            {
                Some((&self.synth.rows, self.synth.row_groups))
            }
            ENTRY | ERROR | MADE | LEVEL_UP => Some((&self.choice, CHOICE_ROWS)),
            _ => None,
        }
    }

    /// The list rows' groups don't change for the cursor on the result
    /// lists and a recipe's page; the cursor row is the list's.
    pub(super) fn synth_substate(&self) -> u8 {
        self.synth.substate
    }

    /// For the host's log: the synthesis state (0 while the shop's own
    /// pages show), the category (the cursor's on the categories), the
    /// Moogle's level and EXP and the results made so far.
    pub fn synthesis_progress(&self) -> Option<(u8, u8, u8, u32, u64)> {
        let s = self.data.synthesis.as_ref()?;
        let category = match self.synth.state {
            TOP => self.category_at(self.synth.rows.cursor),
            _ => self.synth.category,
        };
        let state = self.synth.state;
        Some((state, category as u8, s.save.level, s.save.exp, s.save.made))
    }

    /// Everything synthesis drew is gone.
    pub(super) fn synth_gone(&self) -> bool {
        self.synth.panel.is_none_or(|(p, _)| !self.sprites.alive(p))
            && self.synth.hint.is_none_or(|h| !self.sprites.alive(h))
    }

    /// Keeps the list's cursor on the list.
    pub(super) fn synth_sync(&mut self) {
        if matches!(self.synth.state, CREATIONS | FREE | RECIPES) {
            self.synth.rows.cursor = self.synth.cursor;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_categories_go_where_the_exe_sends_them() {
        assert_eq!(CATEGORY_STATE[0], CREATIONS);
        assert_eq!(CATEGORY_STATE[3], STOCK_PAGE);
        assert_eq!(CATEGORY_STATE[6], SHOP);
        // Each list's recipe page is the next state.
        assert_eq!(Shop::list_kind(CREATIONS + 1), List::Creations);
        assert_eq!(Shop::list_kind(FREE + 1), List::Free);
        assert_eq!(Shop::list_kind(RECIPES + 1), List::Recipes);
    }

    #[test]
    fn every_page_text_is_asked_of_the_host() {
        for id in CATEGORIES
            .iter()
            .chain(&CATEGORY_HELP)
            .chain(&ENTRY_NOTICES)
            .chain(&OPTION_HELP)
            .chain(&TYPE_LABELS)
            .chain(&RANK_LABELS)
        {
            assert!(MESSAGES.contains(id), "{id:#x}");
        }
    }
}
