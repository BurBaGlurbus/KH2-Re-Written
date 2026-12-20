//! The Gummi menu's 2D screens on `gumimenu/<lang>/gumimenu.bar` `0000`
//! ("gummi_menu_lay"): its scenes (the frame and title, `0004`'s
//! transitions) and its items (`gumimenu/menuentry.bar` records, gm::MENUITEM,
//! FUN_140270e80). An item plays its record's appear group, then its loop;
//! selected, the record's selected groups. Its text is drawn at the loop
//! group's IS_ACTIVE anchor with that anchor's colour and the group's text
//! size (FUN_140271900). The help window and the course banner stay up from
//! screen to screen. The top menu's "World Map" asks first in the leave
//! window. [Not built] The 3D room, rows and carousel (G_MN100_BG,
//! G_MN200_*): their camera and easing aren't traced, so the screens are
//! drawn over black. The EX prompt's glyph is its art's own part (sprite
//! 123 of groups 89/90); the remaster's picture is blank there (T1423).
use crate::field_command_menu::Font;
use crate::sprite_player::{self, Id, Sprites, Text};
use crate::world_map_menu::Sheet;
use data::gummi_table::{DigitStyle, MenuEntry, Transition};
use data::menu_layout::{Layout, LayoutTask};
use data::sprite_sequence::{AnimationGroup, Modifiers, Quad};
use gummi::Mission;
use gummi::menu::ship::{self, Cell, Grid, GridStep, Ship};
use gummi::menu::{
    self as rules, ALERT_ANSWERS, Alert, LEAVE_START, LEAVE_TEXT, LEVEL_PANELS, Step,
    TOP_CANCEL_ROW, TOP_ROWS, TopChoice, mission_pad, mission_sound,
};
use std::collections::HashMap;

/// The data the screens play from.
pub struct GummiData {
    pub entries: Vec<MenuEntry>,
    pub transitions: Vec<Transition>,
    pub digits: Vec<DigitStyle>,
    /// `gumibattle/treasure.bin` rows as (route, level byte, obtained bit).
    pub treasures: Vec<(u8, u8, u32)>,
    /// The same rows whole, and `gumibattle/item.bin`, for the result's
    /// prize notices.
    pub treasure_rows: Vec<data::gummi_table::Treasure>,
    pub items: Vec<data::gummi_table::GummiItem>,
    /// `gumibattle/advice.bin`, `advice.lad`'s sequences and the pictures of
    /// the result's notices (kinds 6 and up), for gb::MENU_RESULT states 6
    /// and 7.
    pub advice: Vec<gummi::advice::Advice>,
    pub advice_layout: Vec<data::sprite_sequence::Sequence>,
    pub advice_pictures: HashMap<u32, crate::gummi_advice_notice::StoredPicture>,
    /// `gumimenu/gumiblockdata.bin` and `gumimenu/<lang>/planinfo.bar`, for
    /// the blueprints the result's start gives.
    pub blocks: Vec<gummi::blueprint::Block>,
    /// `gumibattle/decogumiparam.bin`'s records (ship select's stats).
    pub deco: Vec<gummi::blueprint::Deco>,
    pub plans: Option<gummi::blueprint::PlanInfo>,
    /// `msg/<lang>/gumi.bar` by id.
    pub texts: HashMap<u32, Vec<u8>>,
    /// The exe's table of ship names (PTR_DAT_1407844a0, each its count
    /// then its characters), which FUN_14052f180 turns into texts.
    pub ship_names: Vec<Vec<u16>>,
}

impl GummiData {
    fn text(&self, id: i32) -> Vec<u8> {
        u32::try_from(id)
            .ok()
            .and_then(|id| self.texts.get(&id))
            .cloned()
            .unwrap_or_default()
    }

    /// FUN_140252e50: the scenes going from screen `from` to `to`.
    pub fn scenes(&self, from: &str, to: &str) -> Option<(usize, usize)> {
        let t = self
            .transitions
            .iter()
            .find(|t| t.layout == "gummi_menu_lay" && t.from == from && t.to == to)?;
        let first = *t.scenes.first()? as usize;
        Some((first, *t.scenes.last()? as usize))
    }
}

/// The help window: record 0xf, with 0x15a's orange groups
/// (MENU_HELP_COLOR_ORANGE, FUN_140271710).
const HELP: usize = 0xf;
const HELP_SKIN: usize = 0x15a;
/// The course name banner: fresh on the top menu, then its moves between
/// the top menu and mission select (FUN_140276640).
const BANNER_TOP: usize = 0x1c4;
const BANNER_TO_MISSION: usize = 0x1c6;
/// Mission select opens the banner fresh when none is up (back from ship
/// select, whose open closed it: FUN_14024ee90 → FUN_140276640 with 0x1c5,
/// FUN_14024e9e0 → FUN_140276610).
const BANNER_MISSION: usize = 0x1c5;
const BANNER_TO_TOP: usize = 0x1c7;
/// Mission select's help text.
const MISSION_HELP: i32 = 0x1904;
/// Mission select's counters and marks (FUN_140277e30).
const RANK: usize = 0x155;
const TREASURE: usize = 0x157;
const PERCENT: usize = 0x1c0;
const EX_BADGE: usize = 0x262;
const EX_PROMPT: usize = 0x263;
/// The prompt's texts: "EX Mission" while EX is off, "Normal Mission" on.
const EX_TEXTS: [i32; 2] = [0x5014, 0x5015];
/// The description's text changes this long into a level slide
/// (DAT_140623bb4).
const TEXT_DELAY: u32 = 10;
/// The two-answer window's records (FUN_140275a40): ALERT_WINDOW,
/// ALERT_PLATE (one per answer) and ALERT_CURSOR, at priorities from 0x80.
const ALERT_WINDOW: usize = 0x238;
const ALERT_PLATE: usize = 0x239;
const ALERT_CURSOR: usize = 0x23a;
const ALERT_PRIORITY: u32 = 0x80;

/// One menu item: its sprite on its record's sequence, and the group to
/// queue once the queued one has started.
struct Item {
    entry: usize,
    seq: usize,
    id: Id,
    after: Option<usize>,
    groups: [[i32; 3]; 2],
    selected: bool,
    /// Attached to an item of another sequence (FUN_140270e30 attaches
    /// across them): that item and the offset; [`Items::update`] places it.
    anchor: Option<(usize, [f32; 2])>,
}

fn group(g: i32) -> Option<usize> {
    usize::try_from(g).ok()
}

/// Items on one layout, kept per sequence (`Sprites` plays one).
#[derive(Default)]
struct Items {
    sprites: Vec<Sprites>,
    list: Vec<Item>,
}

impl Items {
    fn sprites(&mut self, seq: usize) -> &mut Sprites {
        if self.sprites.len() <= seq {
            self.sprites.resize_with(seq + 1, Sprites::default);
        }
        &mut self.sprites[seq]
    }

    fn open(
        &mut self,
        layout: &Layout,
        data: &GummiData,
        entry: usize,
        skin: Option<usize>,
        text: Vec<u8>,
        selected: bool,
    ) -> usize {
        self.open_at(layout, data, (entry, skin), text, selected, 1)
    }

    /// FUN_140271210: appear, then loop; `selected` uses the selected
    /// groups after the plain appear (FUN_140274b00).
    fn open_at(
        &mut self,
        layout: &Layout,
        data: &GummiData,
        (entry, skin): (usize, Option<usize>),
        text: Vec<u8>,
        selected: bool,
        prio: u32,
    ) -> usize {
        let e = &data.entries[entry];
        let skin = &data.entries[skin.unwrap_or(entry)];
        let seq_index = e.sequence.max(0) as usize;
        let seq = &layout.sequences[seq_index];
        let g = [skin.normal, skin.selected];
        let (first, queued, after) = if selected {
            (g[0][0], g[1][0], group(g[1][1]))
        } else {
            (g[0][0], g[0][1], None)
        };
        let first = group(first).or(group(queued)).unwrap_or(0);
        let size = group(g[0][1])
            .and_then(|k| seq.groups.get(k))
            .map_or(14., |k| k.text_scale as f32);
        let mut t = Text::new(text, size);
        // The item's text is centred both ways (FUN_140270800 and
        // FUN_140270e80 set its alignment to 3).
        t.align = 3;
        t.group_position = false;
        t.keep_rgb = false;
        let id = self.sprites(seq_index).create(
            seq,
            prio,
            e.texture.max(0) as usize,
            first,
            group(queued).filter(|&q| q != first),
            Some(t),
        );
        self.list.push(Item {
            entry,
            seq: seq_index,
            id,
            after,
            groups: g,
            selected,
            anchor: None,
        });
        self.list.len() - 1
    }

    /// A digit of a counter (FUN_1402777b0), attached to `parent` at `x`.
    fn digit(&mut self, layout: &Layout, style: &DigitStyle, d: u32, parent: usize, x: f32) {
        let seq_index = style.sequence.max(0) as usize;
        let p = &self.list[parent];
        let (pseq, pid) = (p.seq, p.id);
        let Some(g) = group(style.digits[d as usize % 10].into()) else {
            return;
        };
        let seq = &layout.sequences[seq_index];
        let id =
            self.sprites(seq_index)
                .create(seq, 0x5e, style.texture.max(0) as usize, g, None, None);
        // A digit follows its item's position and alpha.
        if pseq == seq_index {
            let s = &mut self.sprites[seq_index];
            s.attach(id, pid);
            let d = s.get_mut(id);
            d.offset = [x, 0.];
            d.inherit_alpha = true;
            d.die_with_parent = true;
        }
        self.list.push(Item {
            entry: usize::MAX,
            seq: seq_index,
            id,
            after: None,
            groups: [[-1; 3]; 2],
            selected: false,
            anchor: None,
        });
    }

    /// A counter of `slots` digits right to left, leading zeros hidden
    /// (FUN_14026aed0). It starts `widths` digit widths in (FUN_140277a40,
    /// set by its owner), and FUN_1402777b0 places each digit at the running
    /// x before taking that digit's width off, so the ones digit stands at
    /// the start itself.
    fn counter(
        &mut self,
        layout: &Layout,
        style: &DigitStyle,
        (slots, widths): (usize, usize),
        value: u32,
        parent: usize,
    ) {
        let seq = &layout.sequences[style.sequence.max(0) as usize];
        let advance = |d: u32| {
            group(style.digits[d as usize].into())
                .and_then(|g| seq.groups.get(g))
                .map_or(0., |g| g.ui_padding as f32)
        };
        let mut x = advance(0) * widths as f32;
        let mut v = value;
        for k in 0..slots {
            if k > 0 && v == 0 {
                break;
            }
            let d = v % 10;
            self.digit(layout, style, d, parent, x);
            x -= advance(d);
            v /= 10;
        }
    }

    /// Puts item `k` on `parent`'s sprite at `x`, following its position
    /// and alpha (same sequence only).
    fn attach(&mut self, k: usize, parent: usize, x: f32) {
        let (c, p) = (&self.list[k], &self.list[parent]);
        if c.seq != p.seq {
            self.list[k].anchor = Some((parent, [x, 0.]));
            return;
        }
        let (seq, cid, pid) = (c.seq, c.id, p.id);
        let s = &mut self.sprites[seq];
        s.attach(cid, pid);
        let d = s.get_mut(cid);
        d.offset = [x, 0.];
        d.inherit_alpha = true;
    }

    /// FUN_140270e30 then FUN_1402718e0: item `k` follows `parent` at
    /// `at`.
    fn attach_at(&mut self, k: usize, parent: usize, at: [f32; 2]) {
        self.attach(k, parent, at[0]);
        let item = &self.list[k];
        if item.seq == self.list[parent].seq {
            self.sprites[item.seq].get_mut(item.id).offset = at;
        } else {
            self.list[k].anchor = Some((parent, at));
        }
    }

    /// The group item `k` plays now (FUN_140271470 reads its fields).
    fn current<'a>(&self, layout: &'a Layout, k: usize) -> Option<&'a AnimationGroup> {
        let item = &self.list[k];
        let g = self.sprites[item.seq].get(item.id).player.group;
        layout.sequences.get(item.seq)?.groups.get(g)
    }

    /// FUN_140270d60: straight to the selected or plain loop.
    fn select(&mut self, layout: &Layout, k: usize, on: bool) {
        let item = &mut self.list[k];
        if item.selected == on {
            return;
        }
        item.selected = on;
        item.after = None;
        if let Some(g) = group(item.groups[usize::from(on)][1]) {
            self.sprites[item.seq].set(&layout.sequences[item.seq], item.id, g, None);
        }
    }

    /// FUN_140271710 then the record's appear: another record's groups, and
    /// `then`'s loop after them.
    fn reskin(&mut self, layout: &Layout, data: &GummiData, k: usize, entry: usize, then: usize) {
        let skin = &data.entries[entry];
        let next = &data.entries[then];
        let item = &mut self.list[k];
        item.groups = [next.normal, next.selected];
        item.after = None;
        let seq = &layout.sequences[item.seq];
        if let Some(g) = group(skin.normal[0]) {
            self.sprites[item.seq].set(seq, item.id, g, group(next.normal[1]));
        }
    }

    /// FUN_140271310: the close group, and the item ends with it.
    fn close(&mut self, layout: &Layout, k: usize) {
        let item = &mut self.list[k];
        item.after = None;
        match group(item.groups[usize::from(item.selected)][2]) {
            Some(g) => self.sprites[item.seq].close(&layout.sequences[item.seq], item.id, g),
            None => self.sprites[item.seq].kill(item.id),
        }
    }

    fn kill(&mut self, k: usize) {
        let item = &self.list[k];
        self.sprites[item.seq].kill(item.id);
    }

    /// FUN_140271890: the text's alignment (FUN_1403aeed0's 0..5).
    fn set_align(&mut self, k: usize, align: u8) {
        let item = &self.list[k];
        if let Some(t) = self.sprites[item.seq].get_mut(item.id).text.as_mut() {
            t.align = align;
        }
    }

    fn set_text(&mut self, k: usize, text: Vec<u8>) {
        let item = &self.list[k];
        if let Some(t) = self.sprites[item.seq].get_mut(item.id).text.as_mut() {
            t.bytes = text;
        }
    }

    fn alive(&self, k: usize) -> bool {
        let item = &self.list[k];
        self.sprites[item.seq].alive(item.id)
    }

    fn update(&mut self, layout: &Layout) {
        for item in &mut self.list {
            let s = &mut self.sprites[item.seq];
            if s.alive(item.id) && s.get(item.id).queued.is_none() {
                s.get_mut(item.id).queued = item.after.take();
            }
        }
        for (k, s) in self.sprites.iter_mut().enumerate() {
            if let Some(seq) = layout.sequences.get(k) {
                s.update(seq);
            }
        }
        // Items on another sequence than their parent sit at its context.
        for k in 0..self.list.len() {
            let Some((parent, at)) = self.list[k].anchor else {
                continue;
            };
            let (p, c) = (&self.list[parent], &self.list[k]);
            if !self.sprites[p.seq].alive(p.id) || !self.sprites[c.seq].alive(c.id) {
                continue;
            }
            let base = self.sprites[p.seq].context(p.id);
            let (seq, id) = (c.seq, c.id);
            let d = self.sprites[seq].get_mut(id);
            d.base = base;
            d.offset = at;
        }
    }

    fn draw(&self, layout: &Layout, font: &Font) -> Vec<(Sheet, Vec<Quad>)> {
        self.draw_with_chart(layout, font, None)
    }

    /// `draw`, with ship select's chart drawn right after the art of the
    /// item that carries it (the frame's draw callback, FUN_14028a530):
    /// the item and each corner's radius.
    fn draw_with_chart(
        &self,
        layout: &Layout,
        font: &Font,
        chart: Option<(usize, [f32; 5])>,
    ) -> Vec<(Sheet, Vec<Quad>)> {
        let chart = chart.filter(|&(k, _)| self.alive(k));
        let mut out = Vec::new();
        for (k, s) in self.sprites.iter().enumerate() {
            for (id, sheet, quads) in s.draw_with_ids(&layout.sequences[k], font) {
                let after = match (chart, sheet) {
                    (Some((c, radii)), sprite_player::Sheet::Art(_))
                        if self.list[c].seq == k && self.list[c].id == id =>
                    {
                        let [x, y] = s.context(id);
                        Some(chart_fan([x, y - 2.], radii))
                    }
                    _ => None,
                };
                out.push((
                    match sheet {
                        sprite_player::Sheet::Art(i) => Sheet::Image(i),
                        sprite_player::Sheet::Font => Sheet::Font,
                        sprite_player::Sheet::Icon => Sheet::Icon,
                    },
                    quads,
                ));
                if let Some(fan) = after {
                    out.push((Sheet::White, fan));
                }
            }
        }
        out
    }
}

/// FUN_140294680's fan: the middle, then each corner at its direction ×
/// [`ship::CHART_SCALE`] × its radius, as five triangles (each a quad
/// whose last two corners meet), flat [`ship::CHART_COLOUR`]. [I] The
/// blend: the packet sets none, so it is taken as plain alpha.
fn chart_fan(middle: [f32; 2], radii: [f32; 5]) -> Vec<Quad> {
    let corner = |i: usize| {
        let d = ship::CHART_DIRECTIONS[i];
        let r = ship::CHART_SCALE * radii[i];
        [middle[0] + d[0] * r, middle[1] + d[1] * r]
    };
    (0..5)
        .map(|i| {
            let (a, b) = (corner(i), corner((i + 1) % 5));
            Quad {
                corners: [middle, a, b, b],
                uv: [0, 0, 1, 1],
                colors: [ship::CHART_COLOUR; 4],
                blend: 0,
            }
        })
        .collect()
}

/// Where the menu ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Top(TopChoice),
    /// Ship select decided after mission select: level 1..=3, EX or not,
    /// and the ship (`None` when no page had one to fly, see
    /// [`GummiMenu::set_ships`]).
    Fly {
        level: u8,
        ex: bool,
        ship: Option<Ship>,
    },
}

/// What the menu asks of its host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuEvent {
    Sound(u32),
    /// A screen began ("top", "mission").
    Screen(&'static str),
    /// The menu is closing towards this.
    Chosen(Choice),
}

/// Screen 1's state (FUN_14024ee90).
struct MissionScreen {
    index: usize,
    levels: usize,
    ex: bool,
    panel: usize,
    /// The counters, labels and EX marks rebuilt on each change.
    info: Vec<usize>,
    /// Input waits for the carousel's turn.
    wait: u32,
    /// The description's text, after the slide's delay.
    swap: Option<(u32, Vec<u8>)>,
}

/// Screen 2's state (FUN_14027a4f0 opens it, FUN_14024f2c0 runs it): the
/// page's items (FUN_140279800 mode 0), the title and the L/R prompt.
struct ShipScreen {
    level: u8,
    ex: bool,
    page: usize,
    grid: Grid,
    tab: usize,
    frame: usize,
    scroll: [usize; 3],
    cursor: usize,
    title: usize,
    prompt: usize,
    /// The "no entry" marks of the cells in view.
    marks: Vec<usize>,
    /// The "new" marks of the cells in view: the cell and its item.
    new_marks: Vec<(usize, usize)>,
}

/// The last check's phase (DAT_140afc0c4: bit 1 the answers are up, bit 0
/// START was taken).
enum CheckPhase {
    /// The lastcheck scene; decide brings the answers up.
    Wait,
    /// START / BACK; the selector's cursor.
    Answers { rows: [usize; 2], cursor: usize },
    /// START taken: the layout goes ("none"); decide takes off.
    Launch,
}

/// The last check before the flight (gm::LASTCHECK, FUN_14024ffb0).
struct LastCheck {
    level: u8,
    ex: bool,
    ship: Option<Ship>,
    /// When it opened (FUN_14024ffb0's `clock()` at +0x40): cancel waits
    /// for 2 seconds of real time.
    opened: std::time::Instant,
    phase: CheckPhase,
}

enum Screen {
    Top { rows: [usize; 3] },
    Mission(MissionScreen),
    Ship(ShipScreen),
    LastCheck(LastCheck),
}

/// The two-answer window over the top menu (FUN_140275a40 with 0x4ab0,
/// FUN_140275950 each frame, FUN_1402757f0 to close). It has items of its
/// own so it draws over the menu's (priorities 0x80..0x82).
struct LeaveWindow {
    items: Items,
    panel: usize,
    /// The answers in row order ("No", "Yes").
    rows: [usize; 2],
    cursor_item: usize,
    cursor: usize,
    /// Closing, with its answer; the host waits for the items to go.
    answer: Option<Alert>,
}

impl LeaveWindow {
    /// The window's text on ALERT_WINDOW; each answer on an ALERT_PLATE
    /// on it, the first at the window's group (+0x10, +0x14), the next a
    /// plate's pitch (+0x20) along x; the cursor on the chosen plate.
    fn open(layout: &Layout, data: &GummiData) -> Self {
        let mut items = Items::default();
        let text = data.text(LEAVE_TEXT as i32);
        let panel = items.open_at(
            layout,
            data,
            (ALERT_WINDOW, None),
            text,
            false,
            ALERT_PRIORITY,
        );
        let (x, y) = items.current(layout, panel).map_or((0., 0.), |g| {
            (g.light_position_x as f32, g.text_position_y as f32)
        });
        // FUN_140275a40 measures a plate opened for the purpose (its appear
        // group) and frees it at once.
        let pitch = data.entries.get(ALERT_PLATE).map_or(0., |e| {
            group(e.normal[0])
                .and_then(|g| {
                    layout
                        .sequences
                        .get(e.sequence.max(0) as usize)?
                        .groups
                        .get(g)
                })
                .map_or(0., |g| g.text_position_x as f32)
        });
        let cursor = LEAVE_START;
        let chosen = rules::alert_row(cursor, 2);
        let rows = std::array::from_fn(|k| {
            let text = data.text(ALERT_ANSWERS[k] as i32);
            let row = items.open_at(
                layout,
                data,
                (ALERT_PLATE, None),
                text,
                false,
                ALERT_PRIORITY + 1,
            );
            items.attach_at(row, panel, [x + pitch * k as f32, y]);
            row
        });
        let cursor_item = items.open_at(
            layout,
            data,
            (ALERT_CURSOR, None),
            Vec::new(),
            false,
            ALERT_PRIORITY + 2,
        );
        for (k, &row) in rows.iter().enumerate() {
            items.select(layout, row, k == chosen);
        }
        items.attach_at(cursor_item, rows[chosen], [0.; 2]);
        Self {
            items,
            panel,
            rows,
            cursor_item,
            cursor,
            answer: None,
        }
    }

    /// FUN_140275c00: the chosen plate selected, the cursor on it.
    fn show_cursor(&mut self, layout: &Layout) {
        let chosen = rules::alert_row(self.cursor, 2);
        for (k, &row) in self.rows.iter().enumerate() {
            self.items.select(layout, row, k == chosen);
        }
        self.items
            .attach_at(self.cursor_item, self.rows[chosen], [0.; 2]);
    }

    fn close(&mut self, layout: &Layout, answer: Alert) {
        self.answer = Some(answer);
        for k in [self.panel, self.rows[0], self.rows[1], self.cursor_item] {
            self.items.close(layout, k);
        }
    }

    fn gone(&self) -> bool {
        (0..self.items.list.len()).all(|k| !self.items.alive(k))
    }
}

/// The Gummi menu mode's screens 0 and 1 (FUN_14024e780 / FUN_14024e4e0
/// top menu, FUN_14024ee90 / FUN_14024e9e0 mission select).
pub struct GummiMenu {
    layout: LayoutTask,
    items: Items,
    help: usize,
    banner: usize,
    screen: Screen,
    /// The top menu's cursor (its screen stack entry keeps it).
    pub cursor: usize,
    pub chosen: Option<Choice>,
    /// The route's normal and EX records, `route` 0..=8.
    records: [[Mission; 3]; 2],
    route: u8,
    blueprints: bool,
    leave: Option<LeaveWindow>,
    /// Ship select's pages, and the page and cell its last decide left
    /// (the state record's +4 and +6, which FUN_14027a4f0 opens on).
    ships: [Vec<Cell>; 3],
    pub ship_page: usize,
    pub ship_cursor: usize,
    route_name: Vec<u8>,
    /// Ship select's ability box (FUN_140292ca0) and its icons.
    ability: Option<usize>,
    ability_icons: Vec<usize>,
    /// The blueprints' "new" states, and whether ship select changed them
    /// since the host last took them.
    plan_states: ship::PlanStates,
    plan_states_changed: bool,
    /// Ship select's Teeny window (FUN_140292680): its marks' count (`None`
    /// forces a rebuild, FUN_140292940's -1), the window and the marks.
    teeny_count: Option<u8>,
    teeny_window: Option<usize>,
    teeny_marks: Vec<usize>,
    /// Ship select's stats box (FUN_14028ac40): its frame and name, and the
    /// rows and figures each refresh makes again.
    stats_frame: Option<usize>,
    stats_name: Option<usize>,
    stats_parts: Vec<usize>,
    /// The chart's corner radii ([`ship::chart_radii`]).
    stats_chart: [f32; 5],
}

impl GummiMenu {
    /// The menu mode's start ("none" → "top") for `route` 0..=8 named
    /// `route_name`.
    pub fn new(
        layout: &Layout,
        data: &GummiData,
        route: u8,
        route_name: Vec<u8>,
        records: [[Mission; 3]; 2],
        blueprints: bool,
    ) -> Self {
        let (first, next) = data.scenes("none", "top").unwrap_or((34, 35));
        let mut task = LayoutTask::new(layout, first);
        task.set_scene(first, Some(next));
        let mut items = Items::default();
        let banner = items.open(layout, data, BANNER_TOP, None, route_name.clone(), false);
        let help = items.open(layout, data, HELP, Some(HELP_SKIN), Vec::new(), false);
        let mut menu = Self {
            layout: task,
            items,
            help,
            banner,
            screen: Screen::Top { rows: [0; 3] },
            cursor: 0,
            chosen: None,
            records,
            route,
            blueprints,
            leave: None,
            ships: Default::default(),
            ship_page: 0,
            ship_cursor: 0,
            route_name,
            ability: None,
            ability_icons: Vec::new(),
            plan_states: ship::PlanStates::default(),
            plan_states_changed: false,
            teeny_count: None,
            teeny_window: None,
            teeny_marks: Vec::new(),
            stats_frame: None,
            stats_name: None,
            stats_parts: Vec::new(),
            stats_chart: [0.05; 5],
        };
        menu.open_top(layout, data);
        menu
    }

    /// Ship select's three pages ([`ship::pages`] on the save the host
    /// holds) and the blueprints' "new" states from the same save.
    pub fn set_ships(&mut self, pages: [Vec<Cell>; 3], states: ship::PlanStates) {
        self.ships = pages;
        self.plan_states = states;
    }

    /// The "new" states once ship select has changed them, for the host to
    /// write into its save (the game changes the save's own bytes).
    pub fn take_plan_states(&mut self) -> Option<&ship::PlanStates> {
        std::mem::take(&mut self.plan_states_changed).then_some(&self.plan_states)
    }

    /// [Rewrite] Whether any page holds a ship that can fly. The installed
    /// game always has one by the first mission; a save without any (the
    /// rewrite's own test saves) would only be refused, so the menu then
    /// skips ship select and the host flies its default ship.
    fn any_ship(&self) -> bool {
        self.ships.iter().flatten().any(|c| c.usable && c.filled)
    }

    /// FUN_140279800 in mode 0: the page's tab (text left-aligned), its
    /// frame and scroll bar on it, the cursor and the cells' marks.
    fn open_ship_page(
        &mut self,
        layout: &Layout,
        data: &GummiData,
        page: usize,
        cursor: usize,
    ) -> (usize, usize, [usize; 3], usize, Grid) {
        let at = |entry| (entry, None);
        let tab = self.items.open_at(
            layout,
            data,
            at(ship::TABS[page]),
            Vec::new(),
            false,
            ship::PAGE_PRIORITY,
        );
        self.items.set_align(tab, 0);
        let frame = self.items.open_at(
            layout,
            data,
            at(ship::FRAMES[page]),
            Vec::new(),
            false,
            ship::PAGE_PRIORITY,
        );
        self.items.attach_at(frame, tab, [0.; 2]);
        let scroll = ship::scroll_items(page).map(|entry| {
            let k = self.items.open_at(
                layout,
                data,
                at(entry),
                Vec::new(),
                false,
                ship::PAGE_PRIORITY,
            );
            self.items.attach_at(k, frame, [0.; 2]);
            k
        });
        let cursor_item = self.items.open_at(
            layout,
            data,
            (ship::CURSOR, None),
            Vec::new(),
            false,
            ship::CURSOR_PRIORITY,
        );
        let grid = Grid::new(self.ships[page].len(), cursor);
        (tab, frame, scroll, cursor_item, grid)
    }

    /// The tab's pitch: its group's field 1 (+0x20) for both axes
    /// (FUN_140271470).
    fn ship_pitch(&self, layout: &Layout, s: &ShipScreen) -> f32 {
        self.items
            .current(layout, s.tab)
            .map_or(0., |g| g.text_position_x as f32)
    }

    /// FUN_140278cb0 after a move and FUN_140279800's end: the cursor on its
    /// cell, the tab's text (the cell's name, or none for an empty ship),
    /// and on a scroll the marks of the cells now in view (FUN_140279410,
    /// FUN_1402925d0) and the scroll bar (FUN_140279d60).
    fn lay_ship(&mut self, layout: &Layout, data: &GummiData, s: &mut ShipScreen, scrolled: bool) {
        let pitch = self.ship_pitch(layout, s);
        let (row, col) = (s.grid.cursor / 3, s.grid.cursor % 3);
        let y = row as f32 - s.grid.top as f32;
        self.items
            .attach_at(s.cursor, s.tab, [col as f32 * pitch, y * pitch]);
        let cells = &self.ships[s.page];
        let text = cells
            .get(s.grid.cursor)
            .filter(|c| c.filled)
            .map_or_else(Vec::new, |c| data.text(c.text as i32));
        self.items.set_text(s.tab, text);
        let icons = cells
            .get(s.grid.cursor)
            .map_or([-1; ship::ABILITY_ICONS], |c| c.icons);
        let teeny = cells.get(s.grid.cursor).map_or(0, |c| c.teeny);
        let cell = cells.get(s.grid.cursor).copied();
        self.show_abilities(layout, data, icons);
        self.show_teeny(layout, data, teeny);
        self.show_stats(layout, data, cell);
        if scrolled {
            self.lay_ship_cells(layout, data, s, pitch);
        }
        // The cursor's cell, once seen, keeps the faded mark (FUN_140279800's
        // end, FUN_140278cb0's tail).
        let cursor = s.grid.cursor;
        let plan = self.ships[s.page]
            .get(cursor)
            .filter(|c| c.filled)
            .map_or(-1, |c| c.plan);
        if self.plan_states.cursor(plan) {
            self.plan_states_changed = true;
            if let Some(&(_, k)) = s.new_marks.iter().find(|m| m.0 == cursor) {
                let seen = ship::NEW_MARK_SEEN;
                self.items.reskin(layout, data, k, seen, seen);
            }
        }
    }

    /// FUN_140279410 for the cells now in view: a "no entry" mark on each
    /// cell that cannot fly, a "new" mark by its blueprint's state
    /// (FUN_140279720), both at the cell's place (FUN_1402925d0); then the
    /// scroll bar (FUN_140279d60).
    fn lay_ship_cells(
        &mut self,
        layout: &Layout,
        data: &GummiData,
        s: &mut ShipScreen,
        pitch: f32,
    ) {
        for k in s.marks.drain(..) {
            self.items.kill(k);
        }
        for (_, k) in s.new_marks.drain(..) {
            self.items.kill(k);
        }
        let before = self.plan_states.bytes.clone();
        let first = s.grid.top * 3;
        for i in 0..9 {
            let at = [(i % 3) as f32 * pitch, (i / 3) as f32 * pitch];
            let cell = self.ships[s.page].get(first + i).copied();
            let new = cell
                .filter(|c| c.filled)
                .and_then(|c| self.plan_states.shown(c.plan));
            if let Some(entry) = new {
                let k = self.items.open_at(
                    layout,
                    data,
                    (entry, None),
                    Vec::new(),
                    false,
                    ship::NEW_MARK_PRIORITY,
                );
                self.items.attach_at(k, s.tab, at);
                s.new_marks.push((first + i, k));
            }
            if cell.is_some_and(|c| c.usable) {
                continue;
            }
            let k = self.items.open_at(
                layout,
                data,
                (ship::NO_ENTRY, None),
                Vec::new(),
                false,
                ship::NO_ENTRY_PRIORITY,
            );
            self.items.attach_at(k, s.tab, at);
            s.marks.push(k);
        }
        self.plan_states_changed |= self.plan_states.bytes != before;
        // The bar: its middle item's field 1 is its length; rows past 3
        // move the ends by the top row's share. [Not built] the middle's
        // scale to 3 / rows (FUN_1401933d0).
        let length = self
            .items
            .current(layout, s.scroll[1])
            .map_or(0., |g| g.text_position_x as f32);
        let rows = self.ships[s.page].len().div_ceil(3);
        let (y, end) = if rows > 3 {
            let y = (s.grid.top as f32 * length / rows as f32).trunc();
            (y, (length * (3. / rows as f32) - 0.5).trunc() + y)
        } else {
            (0., length - 1.)
        };
        for (k, at) in [(0, y), (1, y), (2, end)] {
            self.items.attach_at(s.scroll[k], s.frame, [0., at]);
        }
    }

    /// FUN_14027a4f0: the page and cell remembered, the L/R prompt, the
    /// page's items and its title (the layout moves from mission select,
    /// scenes 20 then 21).
    fn open_ship(&mut self, layout: &Layout, data: &GummiData, level: u8, ex: bool) {
        // FUN_14024f5d0's fill moves the blueprints' "new" states on.
        let before = self.plan_states.bytes.clone();
        self.plan_states.fill();
        self.plan_states_changed |= self.plan_states.bytes != before;
        let page = self.ship_page.min(2);
        let cursor = self.ship_cursor;
        let prompt = self.items.open_at(
            layout,
            data,
            (ship::PAGE_PROMPT, None),
            Vec::new(),
            false,
            ship::PROMPT_PRIORITY,
        );
        let (tab, frame, scroll, cursor_item, grid) =
            self.open_ship_page(layout, data, page, cursor);
        let title = self.items.open_at(
            layout,
            data,
            (ship::TITLES[page], None),
            Vec::new(),
            false,
            ship::TITLE_PRIORITY,
        );
        let mut s = ShipScreen {
            level,
            ex,
            page,
            grid,
            tab,
            frame,
            scroll,
            cursor: cursor_item,
            title,
            prompt,
            marks: Vec::new(),
            new_marks: Vec::new(),
        };
        self.lay_ship(layout, data, &mut s, true);
        self.screen = Screen::Ship(s);
    }

    /// FUN_140292ca0 → FUN_1402929b0: the box opens once, at its own
    /// place; its icons go and the cell's ship's come, two to a row, each
    /// the icon group's +0x10 across and +0x14 down from the last.
    /// The capacity and cost FUN_14028d970 keeps beside them (item 0xae's
    /// count x 4 + 8, at most 99; the blocks' +0xc) are not read on this
    /// screen: only the Garage's ability editor (FUN_14028dfb0) prints them
    /// ("%d/%d").
    fn show_abilities(&mut self, layout: &Layout, data: &GummiData, icons: [i16; 12]) {
        let panel = match self.ability {
            Some(k) => k,
            None => {
                let k = self.items.open_at(
                    layout,
                    data,
                    (ship::ABILITY_BOX, None),
                    Vec::new(),
                    false,
                    ship::ABILITY_BOX_PRIORITY,
                );
                self.ability = Some(k);
                k
            }
        };
        for k in self.ability_icons.drain(..) {
            self.items.kill(k);
        }
        let usable = icons.iter().filter_map(|&i| usize::try_from(i).ok());
        for (n, entry) in usable.enumerate() {
            if entry >= data.entries.len() {
                continue;
            }
            let k = self.items.open_at(
                layout,
                data,
                (entry, None),
                Vec::new(),
                false,
                ship::ABILITY_ICON_PRIORITY,
            );
            let (w, h) = self.items.current(layout, k).map_or((0., 0.), |g| {
                (g.light_position_x as f32, g.text_position_y as f32)
            });
            let at = [(n % 2) as f32 * w, (n / 2) as f32 * h];
            self.items.attach_at(k, panel, at);
            self.ability_icons.push(k);
        }
    }

    /// FUN_140292680: on a change of count the window and its marks go at
    /// once; TINY_WIN_1 or TINY_WIN_2 opens with that many TINY_ON marks
    /// (the window's flags are all set), each attached to the window and
    /// one mark's width (group field 1) left of the last.
    fn show_teeny(&mut self, layout: &Layout, data: &GummiData, count: u8) {
        if self.teeny_count == Some(count) {
            return;
        }
        self.teeny_count = Some(count);
        for k in self.teeny_marks.drain(..).chain(self.teeny_window.take()) {
            self.items.kill(k);
        }
        let Some(&entry) = ship::TEENY_WINDOWS.get(usize::from(count).wrapping_sub(1)) else {
            return;
        };
        let window = self.items.open_at(
            layout,
            data,
            (entry, None),
            Vec::new(),
            false,
            ship::TEENY_PRIORITY,
        );
        self.teeny_window = Some(window);
        let mut x = 0.;
        for _ in 0..count {
            let k = self.items.open_at(
                layout,
                data,
                (ship::TEENY_ON, None),
                Vec::new(),
                false,
                ship::TEENY_PRIORITY,
            );
            self.items.attach_at(k, window, [x, 0.]);
            x -= self
                .items
                .current(layout, k)
                .map_or(0., |g| g.text_position_x as f32);
            self.teeny_marks.push(k);
        }
    }

    /// FUN_14028ac40: the frame and the name open once; the five rows and
    /// their figures are made again each time, each row attached to the
    /// frame and its figures to the row at their x
    /// ([`ship::stat_figures`]); the frame draws the chart
    /// ([`chart_fan`]). The name 0x33 takes the first plan's name
    /// (FUN_14052f180, [`gummi::blueprint::ShipName::text`]), empty for a
    /// ship with no blocks.
    fn show_stats(&mut self, layout: &Layout, data: &GummiData, cell: Option<Cell>) {
        let open = |items: &mut Items, entry: usize, prio: u32| {
            items.open_at(layout, data, (entry, None), Vec::new(), false, prio)
        };
        let frame = match self.stats_frame {
            Some(k) => k,
            None => {
                let k = open(&mut self.items, ship::STATS_FRAME, 1);
                self.stats_frame = Some(k);
                k
            }
        };
        let name = match self.stats_name {
            Some(k) => k,
            None => {
                let k = open(&mut self.items, ship::STATS_NAME, 1);
                self.stats_name = Some(k);
                k
            }
        };
        let filled = cell.filter(|c| c.filled);
        let title = match filled.map(|c| c.name.text(&data.ship_names)) {
            Some(gummi::blueprint::NameText::Message(id)) => data.text(id as i32),
            Some(gummi::blueprint::NameText::Bytes(b)) => b,
            _ => Vec::new(),
        };
        self.items.set_text(name, title);
        for k in self.stats_parts.drain(..) {
            self.items.kill(k);
        }
        let stats = filled.map_or([0; 5], |c| c.stats);
        let tier = cell.map_or(0, |c| usize::from(c.tier));
        self.stats_chart = ship::chart_radii(stats, tier);
        // The digits' pitch: the first digit record's group UiPadding
        // (FUN_140271470 case 0, FUN_140192de0, on a made and dropped item).
        let probe = open(&mut self.items, ship::STAT_DIGITS, ship::STAT_PRIORITY);
        let width = self
            .items
            .current(layout, probe)
            .map_or(0, |g| g.ui_padding);
        self.items.kill(probe);
        for (&entry, &value) in ship::STAT_ROWS.iter().zip(&stats) {
            if entry >= data.entries.len() {
                continue;
            }
            let row = open(&mut self.items, entry, ship::STAT_PRIORITY);
            self.items.attach_at(row, frame, [0., 0.]);
            self.stats_parts.push(row);
            for (figure, x) in ship::stat_figures(value, width) {
                if figure >= data.entries.len() {
                    continue;
                }
                let k = open(&mut self.items, figure, ship::STAT_PRIORITY);
                self.items.attach_at(k, row, [x as f32, 0.]);
                self.stats_parts.push(k);
            }
        }
    }

    /// The ability box and its icons close with ship select, and so does
    /// the stats box.
    fn close_abilities(&mut self, layout: &Layout) {
        for k in self
            .stats_parts
            .drain(..)
            .chain(self.stats_frame.take())
            .chain(self.stats_name.take())
        {
            self.items.close(layout, k);
        }
        for k in self.teeny_marks.drain(..).chain(self.teeny_window.take()) {
            self.items.close(layout, k);
        }
        self.teeny_count = None;
        for k in self.ability_icons.drain(..) {
            self.items.close(layout, k);
        }
        if let Some(k) = self.ability.take() {
            self.items.close(layout, k);
        }
    }

    /// FUN_140278a80 with 0: the page's items close; the marks go at once.
    fn close_ship_page(&mut self, layout: &Layout, s: &mut ShipScreen) {
        for k in s.marks.drain(..) {
            self.items.kill(k);
        }
        for (_, k) in s.new_marks.drain(..) {
            self.items.kill(k);
        }
        for k in [s.cursor, s.tab, s.frame].into_iter().chain(s.scroll) {
            self.items.close(layout, k);
        }
    }

    /// FUN_14027a090: L1 or R1 turns the page; the prompt plays its side,
    /// the title slides (FUN_140278610) and the new page opens on its
    /// first cell.
    fn turn_ship_page(
        &mut self,
        layout: &Layout,
        data: &GummiData,
        s: &mut ShipScreen,
        right: bool,
        out: &mut Vec<MenuEvent>,
    ) {
        let side = usize::from(right);
        let prompt = ship::PAGE_PROMPT_TURN[side];
        self.items.reskin(layout, data, s.prompt, prompt, prompt);
        out.push(MenuEvent::Sound(ship::PAGE_SOUND));
        self.close_ship_page(layout, s);
        let to = ship::PAGE_TURN[s.page][side];
        let slide = ship::TITLE_TURNS[s.page][to];
        self.items.reskin(layout, data, s.title, slide, slide);
        let (tab, frame, scroll, cursor, grid) = self.open_ship_page(layout, data, to, 0);
        (s.page, s.tab, s.frame, s.scroll, s.cursor, s.grid) =
            (to, tab, frame, scroll, cursor, grid);
        self.lay_ship(layout, data, s, true);
    }

    /// FUN_14024ffb0's frame. Decide brings START / BACK up (FUN_14024feb0
    /// sets bit 1); START hides the layout and the next decide takes off
    /// (bits 0, then 3); cancel, or BACK, goes back to ship select once 2
    /// seconds have passed. [Not built] FUN_14027b450's object (0x5d38
    /// 25000) and the voices FUN_140271c50 stops.
    fn last_check_tick(
        &mut self,
        layout: &Layout,
        data: &GummiData,
        mut c: LastCheck,
        pressed: u64,
        repeat: u64,
        out: &mut Vec<MenuEvent>,
    ) -> Option<LastCheck> {
        let cancel_ok = c.opened.elapsed().as_secs_f32() > ship::LAST_CHECK_CANCEL_SECONDS;
        let mut back = false;
        match &mut c.phase {
            CheckPhase::Wait => {
                if pressed & rules::pad::DECIDE != 0 {
                    out.push(MenuEvent::Sound(rules::sound::DECIDE));
                    let rows = std::array::from_fn(|k| {
                        let entry = ship::LAST_CHECK_ROWS[k];
                        let text = data.text(data.entries[entry].text);
                        self.items.open(layout, data, entry, None, text, k == 0)
                    });
                    self.items.set_text(self.help, Vec::new());
                    c.phase = CheckPhase::Answers { rows, cursor: 0 };
                } else if pressed & rules::pad::CANCEL != 0 && cancel_ok {
                    out.push(MenuEvent::Sound(rules::sound::CANCEL));
                    back = true;
                }
            }
            CheckPhase::Answers { rows, cursor } => {
                let rows = *rows;
                let before = *cursor;
                match rules::selector(cursor, 2, pressed, repeat) {
                    Step::Moved => {
                        out.push(MenuEvent::Sound(rules::sound::MOVE));
                        self.items.select(layout, rows[before], false);
                        self.items.select(layout, rows[*cursor], true);
                    }
                    Step::Decide(0) => {
                        out.push(MenuEvent::Sound(rules::sound::DECIDE));
                        for k in rows {
                            self.items.close(layout, k);
                        }
                        // Scene "none" (FUN_140252e50 with 0xd): no
                        // transition is listed; the layout is hidden.
                        self.layout.dead = true;
                        c.phase = CheckPhase::Launch;
                    }
                    Step::Decide(_) => {
                        out.push(MenuEvent::Sound(rules::sound::DECIDE));
                        back = cancel_ok;
                    }
                    Step::Cancel => {
                        out.push(MenuEvent::Sound(rules::sound::CANCEL));
                        back = cancel_ok;
                    }
                    Step::None => {}
                }
                if back {
                    for k in rows {
                        self.items.close(layout, k);
                    }
                }
            }
            CheckPhase::Launch => {
                if pressed & rules::pad::DECIDE != 0 {
                    self.items.close(layout, self.help);
                    let choice = Choice::Fly {
                        level: c.level,
                        ex: c.ex,
                        ship: c.ship,
                    };
                    self.chosen = Some(choice);
                    out.push(MenuEvent::Chosen(choice));
                }
            }
        }
        if back {
            // FUN_1402434d0 back to state 2; its open (FUN_14024f570) plays
            // lastcheck → body and opens the page and cell kept.
            self.play_transition(data, "lastcheck", "body");
            out.push(MenuEvent::Screen("body"));
            self.open_ship(layout, data, c.level, c.ex);
            return None;
        }
        Some(c)
    }

    /// FUN_14024f2c0's frame.
    fn ship_tick(
        &mut self,
        layout: &Layout,
        data: &GummiData,
        mut s: ShipScreen,
        pressed: u64,
        repeat: u64,
        out: &mut Vec<MenuEvent>,
    ) -> Option<ShipScreen> {
        if pressed & ship::pad::PAGE_LEFT != 0 || pressed & ship::pad::PAGE_RIGHT != 0 {
            let right = pressed & ship::pad::PAGE_LEFT == 0;
            self.turn_ship_page(layout, data, &mut s, right, out);
            return Some(s);
        }
        match s.grid.step(&self.ships[s.page], pressed, repeat) {
            GridStep::None => {}
            GridStep::Moved { scrolled } => {
                out.push(MenuEvent::Sound(rules::sound::MOVE));
                self.lay_ship(layout, data, &mut s, scrolled);
            }
            GridStep::Refused => out.push(MenuEvent::Sound(rules::sound::REFUSED)),
            GridStep::Decide => {
                out.push(MenuEvent::Sound(rules::sound::DECIDE));
                let cell = self.ships[s.page].get(s.grid.cursor).copied();
                let Some(cell) = cell.filter(|c| c.filled) else {
                    out.push(MenuEvent::Sound(rules::sound::REFUSED));
                    return Some(s);
                };
                // The state record keeps the cell and page; plans 0..2 go to
                // the flight's slots (FUN_1402437f0), then the last check.
                // [Not built] the Teeny ship screen (page 0 with item 0xac
                // and Teeny ships, FUN_14052e080).
                self.ship_page = s.page;
                self.ship_cursor = s.grid.cursor;
                self.close_ship_page(layout, &mut s);
                self.close_abilities(layout);
                for k in [s.title, s.prompt] {
                    self.items.close(layout, k);
                }
                self.play_transition(data, "body", "lastcheck");
                out.push(MenuEvent::Screen("lastcheck"));
                self.screen = Screen::LastCheck(LastCheck {
                    level: s.level,
                    ex: s.ex,
                    ship: cell.ship,
                    opened: std::time::Instant::now(),
                    phase: CheckPhase::Wait,
                });
                return None;
            }
            GridStep::Cancel => {
                // Back to mission select on the chosen level (FUN_1402434d0;
                // the layout's scenes 18 then 17).
                out.push(MenuEvent::Sound(rules::sound::CANCEL));
                self.close_ship_page(layout, &mut s);
                self.close_abilities(layout);
                for k in [s.title, s.prompt] {
                    self.items.close(layout, k);
                }
                self.play_transition(data, "body", "mission");
                out.push(MenuEvent::Screen("mission"));
                let name = self.route_name.clone();
                self.banner = self
                    .items
                    .open(layout, data, BANNER_MISSION, None, name, false);
                self.open_mission_at(layout, data, usize::from(s.level.max(1) - 1), s.ex);
                return None;
            }
        }
        Some(s)
    }

    fn open_top(&mut self, layout: &Layout, data: &GummiData) {
        let cursor = self.cursor;
        let rows = std::array::from_fn(|k| {
            let (entry, _) = TOP_ROWS[k];
            let text = data.text(data.entries[entry].text);
            self.items
                .open(layout, data, entry, None, text, k == cursor)
        });
        self.items
            .set_text(self.help, data.text(TOP_ROWS[cursor].1 as i32));
        self.screen = Screen::Top { rows };
    }

    fn open_mission(&mut self, layout: &Layout, data: &GummiData) {
        self.open_mission_at(layout, data, 0, false);
    }

    /// Mission select on level `index` (EX or not).
    fn open_mission_at(&mut self, layout: &Layout, data: &GummiData, index: usize, ex: bool) {
        let levels = rules::level_count(&self.records[0]);
        let index = index.min(levels.saturating_sub(1));
        let ex = ex && rules::ex_available(&self.records[1], index);
        let text = data.text(rules::level_text(self.route, index, ex) as i32);
        let panel = self
            .items
            .open(layout, data, LEVEL_PANELS[index.min(2)], None, text, false);
        self.items.set_text(self.help, data.text(MISSION_HELP));
        let mut m = MissionScreen {
            index,
            levels,
            ex,
            panel,
            info: Vec::new(),
            wait: 0,
            swap: None,
        };
        self.fill_info(layout, data, &mut m);
        self.screen = Screen::Mission(m);
    }

    /// The level's rank, value, treasure share and EX marks (FUN_140277e30).
    fn fill_info(&mut self, layout: &Layout, data: &GummiData, m: &mut MissionScreen) {
        for k in m.info.drain(..) {
            self.items.kill(k);
        }
        let start = self.items.list.len();
        let record = self.records[usize::from(m.ex)][m.index];
        let style = |s: usize| data.digits.get(s);
        let rank = self.items.open(layout, data, RANK, None, Vec::new(), false);
        let (s, d) = rules::rank_digit(record.rank);
        if let Some(st) = style(s) {
            self.items.counter(layout, st, (1, 1), d, rank);
        }
        let (entry, s, slots, value) = rules::level_value(m.index, &record);
        let shown = self
            .items
            .open(layout, data, entry, None, Vec::new(), false);
        // FUN_140277e30 starts the record's value as many widths in as
        // the value has digits, not its slots.
        if let Some(st) = style(s) {
            let widths = value.checked_ilog10().map_or(1, |n| n as usize + 1);
            self.items
                .counter(layout, st, (slots, widths), value, shown);
        }
        let share = self
            .items
            .open(layout, data, TREASURE, None, Vec::new(), false);
        if let Some(st) = style(4) {
            self.items
                .counter(layout, st, (3, 3), record.treasure as u32, share);
        }
        // "%" after the three digits (3 × the style's width plus its own
        // group's +0x1c), on the treasure item. FUN_140277e30 measures it
        // right after opening it, so in its appear group (79; it has no
        // loop group).
        let percent = self
            .items
            .open(layout, data, PERCENT, None, Vec::new(), false);
        if let Some(st) = style(4) {
            let seq = &layout.sequences[st.sequence.max(0) as usize];
            let width = |g: Option<usize>| {
                g.and_then(|g| seq.groups.get(g))
                    .map_or(0., |g| g.ui_padding as f32)
            };
            let normal = data.entries[PERCENT].normal;
            let own = width(group(normal[0]).or(group(normal[1])));
            let x = 3. * width(group(st.digits[0].into())) + own;
            self.items.attach(percent, share, x);
        }
        if m.ex {
            self.items
                .open(layout, data, EX_BADGE, None, Vec::new(), false);
        }
        if rules::ex_available(&self.records[1], m.index) {
            let prompt = data.text(EX_TEXTS[usize::from(m.ex)]);
            let k = self
                .items
                .open(layout, data, EX_PROMPT, None, prompt, false);
            // FUN_140278240: this item's text is left-aligned
            // (FUN_140271890 with 0).
            self.items.set_align(k, 0);
        }
        m.info = (start..self.items.list.len()).collect();
    }

    fn play_transition(&mut self, data: &GummiData, from: &str, to: &str) {
        if let Some((first, next)) = data.scenes(from, to) {
            self.layout.set_scene(first, Some(next));
        }
    }

    fn top_tick(
        &mut self,
        layout: &Layout,
        data: &GummiData,
        rows: [usize; 3],
        pressed: u64,
        repeat: u64,
        out: &mut Vec<MenuEvent>,
    ) {
        if self.leave.is_some() {
            self.leave_tick(layout, rows, pressed, repeat, out);
            return;
        }
        let before = self.cursor;
        let moved = |menu: &mut Self, row: usize| {
            menu.items.select(layout, rows[before], false);
            menu.items.select(layout, rows[row], true);
            menu.items
                .set_text(menu.help, data.text(TOP_ROWS[row].1 as i32));
        };
        match rules::selector(&mut self.cursor, 3, pressed, repeat) {
            Step::Moved => {
                out.push(MenuEvent::Sound(rules::sound::MOVE));
                moved(self, self.cursor);
            }
            Step::Cancel => {
                out.push(MenuEvent::Sound(rules::sound::CANCEL));
                if self.cursor != TOP_CANCEL_ROW {
                    self.cursor = TOP_CANCEL_ROW;
                    out.push(MenuEvent::Sound(rules::sound::MOVE));
                    moved(self, TOP_CANCEL_ROW);
                }
            }
            Step::Decide(row) => {
                out.push(MenuEvent::Sound(rules::sound::DECIDE));
                let cleared = self.records[0][0].cleared;
                let choice = rules::top_choice(row, cleared, self.blueprints);
                // World Map asks first; the menu stays under the window
                // (FUN_14024e4e0's row 2).
                if choice == TopChoice::WorldMap {
                    self.leave = Some(LeaveWindow::open(layout, data));
                    out.push(MenuEvent::Screen("leave"));
                    return;
                }
                for k in rows {
                    self.items.close(layout, k);
                }
                // Level 1 never cleared: straight to ship select (screen 2)
                // for level 1, as mission select's decide goes on (below).
                // [I] The layout's scenes from top to the ship screen are
                // mission select's ("body"); the exe's were not traced.
                if choice == TopChoice::ShipSelect {
                    self.items.close(layout, self.banner);
                    if self.any_ship() {
                        out.push(MenuEvent::Screen("body"));
                        self.play_transition(data, "top", "body");
                        self.open_ship(layout, data, 1, false);
                        return;
                    }
                    self.items.close(layout, self.help);
                    let choice = Choice::Fly {
                        level: 1,
                        ex: false,
                        ship: None,
                    };
                    self.chosen = Some(choice);
                    out.push(MenuEvent::Chosen(choice));
                    return;
                }
                if choice == TopChoice::Mission {
                    out.push(MenuEvent::Sound(rules::sound::MISSION));
                    out.push(MenuEvent::Sound(mission_sound::OPEN));
                    out.push(MenuEvent::Screen("mission"));
                    self.items.reskin(
                        layout,
                        data,
                        self.banner,
                        BANNER_TO_MISSION,
                        BANNER_TO_MISSION,
                    );
                    self.play_transition(data, "top", "mission");
                    self.open_mission(layout, data);
                } else {
                    if row == 0 {
                        out.push(MenuEvent::Sound(rules::sound::MISSION));
                    }
                    self.items.close(layout, self.banner);
                    self.items.close(layout, self.help);
                    self.chosen = Some(Choice::Top(choice));
                    out.push(MenuEvent::Chosen(Choice::Top(choice)));
                }
            }
            Step::None => {}
        }
    }

    /// The leave window's frame. "Yes" closes it, then the menu, towards
    /// the world map; "No" and cancel close it and the top menu takes
    /// input again (FUN_14024e4e0 after FUN_140275950). Each answer waits
    /// for the window's items to go (FUN_1402757f0 with the task).
    fn leave_tick(
        &mut self,
        layout: &Layout,
        rows: [usize; 3],
        pressed: u64,
        repeat: u64,
        out: &mut Vec<MenuEvent>,
    ) {
        let Some(w) = self.leave.as_mut() else {
            return;
        };
        if let Some(answer) = w.answer {
            if !w.gone() {
                return;
            }
            self.leave = None;
            if answer == Alert::Decide(0) {
                for k in rows {
                    self.items.close(layout, k);
                }
                self.items.close(layout, self.banner);
                self.items.close(layout, self.help);
                let choice = Choice::Top(TopChoice::WorldMap);
                self.chosen = Some(choice);
                out.push(MenuEvent::Chosen(choice));
            } else {
                out.push(MenuEvent::Screen("top"));
            }
            return;
        }
        let (moved, end) = rules::alert_step(&mut w.cursor, pressed, repeat);
        if moved {
            out.push(MenuEvent::Sound(rules::sound::MOVE));
            w.show_cursor(layout);
        }
        match end {
            Alert::Decide(_) => {
                out.push(MenuEvent::Sound(rules::sound::DECIDE));
                w.close(layout, end);
            }
            Alert::Cancel => {
                out.push(MenuEvent::Sound(rules::sound::CANCEL));
                w.close(layout, end);
            }
            Alert::None => {}
        }
    }

    fn mission_tick(
        &mut self,
        layout: &Layout,
        data: &GummiData,
        mut m: MissionScreen,
        pressed: u64,
        repeat: u64,
        out: &mut Vec<MenuEvent>,
    ) -> Option<MissionScreen> {
        if let Some((n, text)) = m.swap.as_mut() {
            *n = n.saturating_sub(1);
            if *n == 0 {
                let text = std::mem::take(text);
                self.items.set_text(m.panel, text);
                m.swap = None;
            }
        }
        if m.wait > 0 {
            m.wait -= 1;
            return Some(m);
        }
        let close_info = |menu: &mut Self, m: &MissionScreen| {
            menu.items.close(layout, m.panel);
            for &k in &m.info {
                menu.items.close(layout, k);
            }
        };
        if pressed & rules::pad::DECIDE != 0 {
            out.push(MenuEvent::Sound(rules::sound::DECIDE));
            close_info(self, &m);
            let (level, ex) = (m.index as u8 + 1, m.ex);
            if self.any_ship() {
                self.items.close(layout, self.banner);
                out.push(MenuEvent::Screen("body"));
                self.play_transition(data, "mission", "body");
                self.open_ship(layout, data, level, ex);
                return None;
            }
            self.items.close(layout, self.banner);
            self.items.close(layout, self.help);
            let choice = Choice::Fly {
                level,
                ex,
                ship: None,
            };
            self.chosen = Some(choice);
            out.push(MenuEvent::Chosen(choice));
            return Some(m);
        }
        if pressed & rules::pad::CANCEL != 0 {
            out.push(MenuEvent::Sound(rules::sound::CANCEL));
            out.push(MenuEvent::Sound(rules::sound::MISSION));
            close_info(self, &m);
            self.items
                .reskin(layout, data, self.banner, BANNER_TO_TOP, BANNER_TO_TOP);
            self.play_transition(data, "mission", "top");
            out.push(MenuEvent::Screen("top"));
            self.open_top(layout, data);
            return None;
        }
        if pressed & mission_pad::EX != 0 && rules::ex_available(&self.records[1], m.index) {
            out.push(MenuEvent::Sound(mission_sound::EX));
            m.ex = !m.ex;
            let text = data.text(rules::level_text(self.route, m.index, m.ex) as i32);
            self.items.set_text(m.panel, text);
            self.fill_info(layout, data, &mut m);
            return Some(m);
        }
        let step = if repeat & mission_pad::NEXT != 0 {
            Some(true)
        } else if repeat & mission_pad::PREVIOUS != 0 {
            Some(false)
        } else {
            None
        };
        if let Some(next) = step {
            let from = m.index;
            m.index = if next {
                (from + 1) % m.levels
            } else {
                (from + m.levels - 1) % m.levels
            };
            out.push(MenuEvent::Sound(if next {
                mission_sound::NEXT
            } else {
                mission_sound::PREVIOUS
            }));
            out.push(MenuEvent::Sound(rules::sound::MOVE));
            if !rules::ex_available(&self.records[1], m.index) {
                m.ex = false;
            }
            if let Some(slide) = rules::level_slide(from, m.index, next) {
                self.items
                    .reskin(layout, data, m.panel, slide, LEVEL_PANELS[m.index]);
            }
            let text = data.text(rules::level_text(self.route, m.index, m.ex) as i32);
            m.swap = Some((TEXT_DELAY, text));
            m.wait = rules::turn_frames(m.levels);
            self.fill_info(layout, data, &mut m);
        }
        Some(m)
    }

    /// One frame of input and play.
    pub fn tick(
        &mut self,
        layout: &Layout,
        data: &GummiData,
        pressed: u64,
        repeat: u64,
    ) -> Vec<MenuEvent> {
        let mut out = Vec::new();
        if self.chosen.is_none() {
            match std::mem::replace(&mut self.screen, Screen::Top { rows: [0; 3] }) {
                Screen::Top { rows } => {
                    self.screen = Screen::Top { rows };
                    self.top_tick(layout, data, rows, pressed, repeat, &mut out);
                }
                Screen::Mission(m) => {
                    if let Some(m) = self.mission_tick(layout, data, m, pressed, repeat, &mut out) {
                        self.screen = Screen::Mission(m);
                    }
                }
                Screen::Ship(s) => {
                    if let Some(s) = self.ship_tick(layout, data, s, pressed, repeat, &mut out) {
                        self.screen = Screen::Ship(s);
                    }
                }
                Screen::LastCheck(c) => {
                    if let Some(c) =
                        self.last_check_tick(layout, data, c, pressed, repeat, &mut out)
                    {
                        self.screen = Screen::LastCheck(c);
                    }
                }
            }
        }
        self.layout.update(layout, 1.);
        self.items.update(layout);
        if let Some(w) = self.leave.as_mut() {
            w.items.update(layout);
        }
        out
    }

    /// Everything has finished closing.
    pub fn closed(&self) -> bool {
        self.chosen.is_some() && (0..self.items.list.len()).all(|k| !self.items.alive(k))
    }

    pub fn draw(&self, layout: &Layout, font: &Font) -> Vec<(Sheet, Vec<Quad>)> {
        let m = Modifiers::default();
        let mut out = Vec::new();
        if !self.layout.dead {
            for (prop, player, origin) in self.layout.player.visible(layout, [0, 0]) {
                out.push((
                    Sheet::Image(prop.texture),
                    layout.sequences[prop.sequence].quads(player, origin, &m),
                ));
            }
        }
        let chart = self.stats_frame.map(|k| (k, self.stats_chart));
        out.extend(self.items.draw_with_chart(layout, font, chart));
        if let Some(w) = &self.leave {
            out.extend(w.items.draw(layout, font));
        }
        out
    }

    /// The `menuentry.bar` records on screen (for logs).
    pub fn items(&self) -> Vec<usize> {
        (0..self.items.list.len())
            .filter(|&k| self.items.alive(k) && self.items.list[k].entry != usize::MAX)
            .map(|k| self.items.list[k].entry)
            .collect()
    }
}
