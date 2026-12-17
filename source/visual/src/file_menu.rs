//! The file menu's screens (`menu/<lang>/save.2ld`): the save point's rows,
//! the four-row file cards, the question and message windows. The rules are
//! `save::menu`; this draws them with the 2LD's sequences. Sequence 0 holds
//! the frame, tab, rows, windows, hand, LightCur, help, munny and time
//! panels and the scroll bar, sequence 1 the eight card pictures, sequence 2
//! the world icons (survey S6; tables at 0x1405ba3d0 .. 0x1405ba670 and
//! 0x1405bbb68 .. 0x1405bbbd8; builders FUN_1402eb150 / FUN_140306040).

use crate::{
    menu_screen::{self, Menu2ld},
    pause_menu::{encode_number, encode_text},
    sprite_player::{self, Id, LightCur, Sheet, Sprites, Text},
};
use data::{
    menu_layout::{Layout, LayoutTask},
    sprite_sequence::{Modifiers, Player, Quad, Sequence, color},
};
use save::{
    menu::{Backend, Dialog, Event, Input, Menu, Purpose, ROWS, message},
    slots::{SLOT_COUNT, Slot, Summary},
};
use std::collections::HashMap;

/// sys.bar message ids the screens need (`& 0x7fff`), beyond
/// `save::menu::message`'s own.
pub fn message_ids() -> Vec<u32> {
    use message as m;
    let mut ids = vec![
        m::SAVE,
        m::LOAD,
        m::WORLD_MAP,
        m::TITLE_SCREEN,
        m::JUMP_QUESTION,
        m::RETURN_TO_TITLE_HELP,
        m::SAVE_HELP,
        m::WORLD_MAP_HELP,
        m::EXIT_QUESTION,
        m::FAILED_SAVE,
        m::FAILED_CHECK,
        m::FAILED_LOAD,
        m::DELETING_PREVIOUS,
        m::SAVING,
        m::LOADING,
        m::DELETING,
        m::FAILED_DELETE,
        m::CORRUPT,
        m::SAVE_NEW_FILE,
        m::NO_SPACE,
        m::NO_DATA,
        m::HELP_SAVE_LIST,
        m::HELP_LOAD_LIST,
        m::OVERWRITE_QUESTION,
        m::DELETE_QUESTION,
        m::FILE_SYSTEM_CORRUPT,
        m::NO,
        m::YES,
        m::OK,
        m::LEVEL,
        m::MUNNY,
        ENDING_PLACE,
    ];
    ids.extend(m::DIFFICULTY.iter().flatten());
    ids
}

/// Message texts by id, and place names by (world, area).
#[derive(Clone, Debug, Default)]
pub struct Texts {
    pub messages: HashMap<u32, Vec<u8>>,
    pub places: HashMap<(u8, u8), Vec<u8>>,
    /// The "???" shown for a place with no name.
    pub unknown_place: Vec<u8>,
}

impl Texts {
    pub fn message(&self, id: u32) -> Vec<u8> {
        self.messages
            .get(&(id & 0x7fff))
            .cloned()
            .unwrap_or_default()
    }
}

/// Layout scene numbers of save.2ld's LAYD `save`: open, idle, close.
const SCENE: [usize; 3] = [0, 1, 2];

/// Priorities: frame < tab/help < panels < rows/cards < hand < dialog.
const PRIO_TAB: u32 = 0x7558;
const PRIO_PANEL: u32 = 0x755d;
const PRIO_ROWS: u32 = 0x755f;
const PRIO_CARD_ART: u32 = 0x7560;
const PRIO_CARD_TEXT: u32 = 0x7561;
const PRIO_LIGHT: u32 = 0x7562;
const PRIO_DIALOG: u32 = 0x7570;

/// The place the ending's save menu names (DAT_140bee0c1 set).
const ENDING_PLACE: u32 = 0xce7b;

/// Sequence 0 groups: tab (in, out, idle), top rows (appear, close, idle,
/// selected), file cards, question and notice rows.
const TAB: [usize; 3] = [52, 54, 53];
const TOP_ROW: [usize; 4] = [79, 81, 80, 78];
const CARD: [usize; 4] = [86, 88, 87, 85];
const CHOICE: [usize; 4] = [25, 27, 26, 24];
/// The message window (open, idle, close).
const WINDOW: [usize; 3] = [4, 5, 6];
/// The hand on the cursor row (appear, idle bounce, close), parented to
/// the row like the camp's glove.
const GLOVE: [usize; 3] = [11, 12, 13];
/// The LightCur orb (appear, idle, close; 0x1405ba418) and the tab's own
/// orb (0x1405ba558).
const LIGHT: [usize; 3] = [15, 16, 17];
/// The help text (in, out) and the layout elements it hangs off, one per
/// scene (FUN_1402fa1d0).
const HELP: [usize; 2] = [76, 77];
const HELP_PARENTS: [usize; 3] = [21, 22, 23];
/// Help colours: the save layout's green, the load layout's orange.
const HELP_SAVE_COLOUR: u32 = 0x803cf03c;
const HELP_LOAD_COLOUR: u32 = 0x803cb4ff;
/// The place name (Tz::LayMsg) follows these layout elements; right
/// aligned, orange.
const PLACE_PARENTS: [usize; 3] = [70, 71, 72];
/// The orange of the card numbers' circle (sequence 0 anim colour), which
/// the card texts and place name share.
const ORANGE: u32 = 0x801f84ff;
/// The munny and time panels (appear, idle, close) and their digit groups
/// (FUN_1402fb450(·, 0x13, 0x1c, "CEDIKJ"), FUN_140324690(·, 0x13, 0x30,
/// 0x26, "IKJ")).
const MUNNY_PANEL: [usize; 3] = [67, 68, 69];
const TIME_PANEL: [usize; 3] = [73, 74, 75];
const MUNNY_DIGIT: usize = 28;
const TIME_DIGIT: usize = 38;
const COLON: usize = 48;
const BLANK: usize = 19;
/// The list's frame box (FUN_140322730 → FUN_1403006f0: appear, idle,
/// close).
const LIST_FRAME: [usize; 3] = [82, 83, 84];
/// The list's scroll bar (FUN_1402fa930, table 0x1405ba538, by part: in,
/// idle, out): the track, then on it the thumb's top, middle and bottom.
const SCROLL: [[usize; 3]; 4] = [[55, 56, 57], [61, 62, 63], [58, 59, 60], [64, 65, 66]];
/// Row pitches: each entry group's TextPositionX (79: 26, 86: 60).
const TOP_PITCH: f32 = 26.;
const CARD_PITCH: f32 = 60.;
const TEXT_SIZE: f32 = 15.;
/// Centre of the message window's box (its parts span -191..194 and
/// -91..95 around the group's translation, 256, 192).
const DIALOG_AT: [f32; 2] = [257.5, 194.];
/// The size the font's widths are given for (`sprite_player`).
const FONT_REFERENCE: f32 = 18.;
const CARD_TEXT_SIZE: f32 = 14.;
/// Card text slots (x, y, align) from table 0x1405bbbd0: level, munny,
/// difficulty, place, time, message. They are measured from the card row's
/// context (the number circle, (40, 99) in the card group).
const CARD_TEXT: [(f32, f32, u8); 6] = [
    (120., -14., 0),
    (300., -14., 1),
    (420., -14., 1),
    (120., 14., 0),
    (420., 14., 1),
    (120., 0., 0),
];
/// Card world icon group by world index (0x1405bbb68) and card picture
/// group by the saved background byte (0x1405bbb90).
const WORLD_ICON: [usize; 19] = [
    20, 7, 17, 5, 8, 2, 10, 1, 13, 15, 11, 12, 4, 18, 14, 19, 3, 16, 6,
];
const BACKGROUND: [usize; 8] = [1, 2, 3, 4, 5, 6, 7, 8];
/// Icon group a world with the "final" flag shows.
const FINAL_ICON: usize = 20;
/// The slot number, centred in its circle.
const NUMBER_AT: (f32, f32, u8) = (10., -1., 2);
/// A picked card's texts in the import list [rewrite design]: white, the
/// others keep the orange.
const PICKED: u32 = 0x80ffffff;
/// The prompts' Square and Triangle (`09 de`, `09 df`: the key caps of
/// the Square and Triangle slots, or the pad's buttons).
const SQUARE_GLYPH: u8 = 0xde;
const TRIANGLE_GLYPH: u8 = crate::field_command_menu::TRIANGLE_GLYPH;
/// Narrow spaces between "Delete file" and "Import save".
const PROMPT_GAP: usize = 6;

/// `09 xx` and its label.
fn prompt(glyph: u8, label: &str) -> Vec<u8> {
    [vec![0x09, glyph], encode_text(label)].concat()
}

/// The Load list's "Import save" prompt, after "Delete file" on the help's
/// last line [rewrite design].
fn import_prompt() -> Vec<u8> {
    [vec![0x01; PROMPT_GAP], prompt(SQUARE_GLYPH, " Import save")].concat()
}

/// `secs` (`time_t`, already moved to the PC's clock) as
/// `YYYY-MM-DD HH:MM`.
pub fn date_text(secs: i64) -> String {
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Days since 1970-01-01 to a civil date (H. Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}",
        rest / 3600,
        rest / 60 % 60
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shown {
    None,
    Top,
    List(Purpose),
}

pub struct FileMenu {
    pub menu: Menu,
    texts: Texts,
    frame: LayoutTask,
    closing: bool,
    pub finished: bool,
    s0: Sprites,
    s1: Sprites,
    s2: Sprites,
    /// What the sprites below currently show.
    shown: Shown,
    dialog_key: Option<(u32, u8)>,
    tab: Option<Id>,
    top_rows: Vec<Id>,
    top_cursor: usize,
    cards: Vec<Card>,
    list_start: usize,
    list_revision: u32,
    dialog: Vec<Id>,
    dialog_rows: Vec<Id>,
    dialog_text: Vec<Id>,
    /// The message window box (sequence 0 copy, refitted per message) and
    /// its text, drawn over the cards.
    s3: Sprites,
    s4: Sprites,
    dialog_seq: Sequence,
    widths: Vec<u8>,
    help: Option<Id>,
    help_offset: [f32; 2],
    frames: u32,
    glove: Option<Id>,
    light: LightCur,
    tab_light: Option<Id>,
    list_frame: Option<Id>,
    scrollbar: Vec<Id>,
    /// The munny and time panels with their digits (save point and ending
    /// only), and the place name.
    panels: Option<[Id; 2]>,
    munny_digits: Vec<Player>,
    time_digits: Vec<Player>,
    place: Option<Vec<u8>>,
    /// The title's Load list offers "Import save" (the host can open a
    /// file picker) [rewrite design].
    pub import_offer: bool,
    /// Seconds the PC's clock is ahead of UTC, for the import list's save
    /// dates.
    pub utc_offset: i64,
}

struct Card {
    row: Id,
    picture: Id,
    icon: Id,
    texts: Vec<Id>,
    /// The made world of the save on the card, when it is one.
    made: Option<u8>,
}

/// A made world's own icon on a save's card (`data::worlds::Own`): the
/// host's sheet that holds it, in place of the icon of the world it borrows
/// from, and where that icon lies on the menu's icon sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MadeIcon {
    pub world: u8,
    pub sheet: usize,
    pub origin: [i32; 2],
}

/// Where on the menu's icon sheet the card icon of `world` lies (a made
/// world's is the one of the world it borrows from): left, top, right and
/// bottom in the sheet's own pixels.
pub fn icon_rect(layout: &data::menu_layout::Layout, world: u8) -> Option<[i32; 4]> {
    let seq = layout.sequences.get(2)?;
    let group = WORLD_ICON[(data::worlds::base(world) as usize).min(18)];
    if group >= seq.groups.len() {
        return None;
    }
    let quads = seq.quads(&Player::new(seq, group), [0.; 2], &Modifiers::default());
    quads.iter().map(|q| q.uv).reduce(|a, b| {
        [
            a[0].min(b[0]),
            a[1].min(b[1]),
            a[2].max(b[2]),
            a[3].max(b[3]),
        ]
    })
}

/// What a host needs to draw the sprites.
pub struct Draw {
    pub art: Vec<(usize, Vec<Quad>)>,
    pub sheets: Vec<(Sheet, Vec<Quad>)>,
    /// Where the Load list's "Import save" prompt is drawn (left, top,
    /// right, bottom in layout units), so a click or tap on it chooses it.
    pub import_prompt: Option<[f32; 4]>,
}

impl FileMenu {
    pub fn new(
        menu: Menu,
        texts: Texts,
        layout: &data::menu_layout::Layout,
        widths: Vec<u8>,
    ) -> Self {
        let mut frame = LayoutTask::new(layout, SCENE[0]);
        frame.next = Some(SCENE[1]);
        let mut texts = texts;
        for (id, text) in [
            (message::IMPORT, encode_text("Import")),
            (
                message::IMPORT_QUESTION,
                [
                    encode_text("Import the picked saves?"),
                    vec![0x02],
                    encode_text("A save already in a slot is kept as a backup."),
                ]
                .concat(),
            ),
        ] {
            texts.messages.entry(id & 0x7fff).or_insert(text);
        }
        Self {
            menu,
            texts,
            frame,
            closing: false,
            finished: false,
            s0: Sprites::default(),
            s1: Sprites::default(),
            s2: Sprites::default(),
            shown: Shown::None,
            dialog_key: None,
            tab: None,
            top_rows: Vec::new(),
            top_cursor: usize::MAX,
            cards: Vec::new(),
            list_start: usize::MAX,
            list_revision: 0,
            dialog: Vec::new(),
            dialog_rows: Vec::new(),
            dialog_text: Vec::new(),
            s3: Sprites::default(),
            s4: Sprites::default(),
            dialog_seq: layout.sequences[0].clone(),
            widths,
            help: None,
            help_offset: [0.; 2],
            frames: 0,
            glove: None,
            light: LightCur::default(),
            tab_light: None,
            list_frame: None,
            scrollbar: Vec::new(),
            panels: None,
            munny_digits: Vec::new(),
            time_digits: Vec::new(),
            place: None,
            import_offer: false,
            utc_offset: 0,
        }
    }

    fn text(bytes: Vec<u8>, size: f32, align: u8) -> Text {
        let mut t = Text::new(bytes, size);
        t.align = align;
        t.group_position = false;
        t.keep_rgb = false;
        t
    }

    fn row_text(&self, bytes: Vec<u8>, seq0: &Sequence, group: usize) -> Text {
        let mut t = Self::text(bytes, TEXT_SIZE, 0);
        t.offset = [seq0.groups[group].text_position_x as f32, 0.];
        t
    }

    /// A list row's label: white, at the row's context like the camp's.
    fn label(bytes: Vec<u8>) -> Text {
        let mut t = Text::new(bytes, TEXT_SIZE);
        t.group_position = false;
        t
    }

    /// The save point and ending show the place, munny and time; the
    /// title's Load list does not.
    fn has_panels(&self) -> bool {
        !matches!(
            self.menu.kind(),
            save::menu::Kind::Title | save::menu::Kind::Import
        )
    }

    /// The help's text for message `id`: the import list's is made here
    /// (the cursor save's date, how many are picked, its two buttons); the
    /// Load list's gets "Import save" when it is offered.
    fn help_bytes(&self, id: u32) -> Vec<u8> {
        match id {
            message::IMPORT_HELP => {
                let saves = self.menu.slots().iter().filter(|s| s.is_valid()).count();
                let picked = self.menu.picks().len();
                let mut first = format!("Picked {picked}/{saves}.");
                if let Some(Slot::Valid { modified, .. }) =
                    self.menu.slots().get(self.menu.cursor.slot)
                    && *modified > 0
                {
                    first += &format!("  Saved {}", date_text(modified + self.utc_offset));
                }
                [
                    encode_text(&first),
                    vec![0x02],
                    prompt(SQUARE_GLYPH, " Import picked"),
                    vec![0x01; PROMPT_GAP],
                    prompt(TRIANGLE_GLYPH, " Import all"),
                ]
                .concat()
            }
            message::HELP_LOAD_LIST
                if self.import_offer && self.menu.kind() == save::menu::Kind::Title =>
            {
                [self.texts.message(id), import_prompt()].concat()
            }
            _ => self.texts.message(id),
        }
    }

    fn clear(&mut self) {
        for id in self
            .top_rows
            .drain(..)
            .chain(self.tab.take())
            .chain(self.tab_light.take())
            .chain(self.glove.take())
            .chain(self.list_frame.take())
            .chain(self.scrollbar.drain(..))
        {
            self.s0.kill(id);
        }
        self.light.kill(&mut self.s0);
        for c in self.cards.drain(..) {
            self.s0.kill(c.row);
            self.s1.kill(c.picture);
            self.s2.kill(c.icon);
            for t in c.texts {
                self.s2.kill(t);
            }
        }
        self.top_cursor = usize::MAX;
        self.list_start = usize::MAX;
    }

    fn clear_dialog(&mut self) {
        for id in self.dialog_rows.drain(..) {
            self.s0.kill(id);
        }
        for id in self.dialog.drain(..) {
            self.s3.kill(id);
        }
        for id in self.dialog_text.drain(..) {
            self.s4.kill(id);
        }
        self.dialog_key = None;
    }

    /// One frame: the player's presses in, the menu's events out.
    pub fn frame(
        &mut self,
        layout: &data::menu_layout::Layout,
        backend: &mut dyn Backend,
        pressed: &[Input],
    ) -> Vec<Event> {
        self.frames += 1;
        for &i in pressed {
            self.menu.input(i, backend);
        }
        self.menu.tick(backend);
        let events = self.menu.take_events();
        if self.panels.is_none() && self.has_panels() && !self.closing {
            self.build_panels(&layout.sequences[0], backend);
        }
        self.sync(layout);
        self.frame.update(layout, 1.);
        self.s0.update(&layout.sequences[0]);
        self.s1.update(&layout.sequences[1]);
        self.s2.update(&layout.sequences[2]);
        self.s3.update(&self.dialog_seq);
        self.s4.update(&layout.sequences[2]);
        self.place_help(layout);
        self.place_lights(&layout.sequences[0]);
        self.place_cards();
        events
    }

    /// FUN_1402eb150's panels for a save point (and the ending): munny and
    /// time from the live state, and the place name.
    fn build_panels(&mut self, seq0: &Sequence, backend: &mut dyn Backend) {
        let live = backend.capture();
        let mut s = Summary::of(&live);
        // (The summary knows the game's worlds only: a made world's number
        // is kept, so the panel names its room.)
        let world = live.u8_at(save::slots::field::WORLD);
        if data::worlds::is_made(world) {
            s.world = world;
        }
        let munny = self.s0.create(
            seq0,
            PRIO_PANEL,
            0,
            MUNNY_PANEL[0],
            Some(MUNNY_PANEL[1]),
            None,
        );
        let time = self.s0.create(
            seq0,
            PRIO_PANEL,
            0,
            TIME_PANEL[0],
            Some(TIME_PANEL[1]),
            None,
        );
        self.panels = Some([munny, time]);
        self.munny_digits = digits(seq0, &munny_groups(s.munny));
        self.time_digits = digits(seq0, &time_groups(s.frames));
        self.place = Some(match self.menu.kind() {
            save::menu::Kind::Ending => self.texts.message(ENDING_PLACE),
            _ => self
                .texts
                .places
                .get(&(s.world, s.area))
                .cloned()
                .unwrap_or_else(|| self.texts.unknown_place.clone()),
        });
    }

    /// Start the close animation (the exit scene) and finish when done.
    pub fn close(&mut self, layout: &data::menu_layout::Layout) {
        if !self.closing {
            self.closing = true;
            self.frame.set_scene(SCENE[2], None);
            let seq0 = &layout.sequences[0];
            for &id in &self.top_rows {
                self.s0.close(seq0, id, TOP_ROW[1]);
            }
            for c in &self.cards {
                self.s0.close(seq0, c.row, CARD[1]);
            }
            let closing = [
                (self.tab, TAB[1]),
                (self.tab_light, LIGHT[2]),
                (self.glove, GLOVE[2]),
                (self.light.id, LIGHT[2]),
                (self.help, HELP[1]),
                (self.list_frame, LIST_FRAME[2]),
                (self.panels.map(|p| p[0]), MUNNY_PANEL[2]),
                (self.panels.map(|p| p[1]), TIME_PANEL[2]),
            ];
            let bar = self
                .scrollbar
                .iter()
                .zip(SCROLL)
                .map(|(&id, g)| (Some(id), g[2]));
            for (id, group) in closing.into_iter().chain(bar.collect::<Vec<_>>()) {
                if let Some(id) = id.filter(|&i| self.s0.alive(i)) {
                    self.s0.close(seq0, id, group);
                }
            }
        }
    }

    pub fn is_finished(&self) -> bool {
        self.closing && self.frame.dead
    }

    /// Rebuilds or retargets the sprites to match the menu's view.
    fn sync(&mut self, layout: &data::menu_layout::Layout) {
        if self.closing {
            return;
        }
        let seq0 = &layout.sequences[0];
        let view = self.menu.view();
        let want = match (&view.top, view.list) {
            (Some(_), _) => Shown::Top,
            (_, Some(p)) => Shown::List(p),
            _ => self.shown,
        };
        let dialog_key = view.dialog.map(|d| match d {
            Dialog::Ask { message, .. } => (message, 0u8),
            Dialog::Info { message } => (message, 1),
            Dialog::Notice { message } => (message, 2),
        });
        let dialog = view.dialog;
        let top = view.top.clone();
        let list = view.list;
        drop(view);
        if want != self.shown {
            self.clear();
            self.shown = want;
            match want {
                Shown::Top => self.build_top(seq0, top.as_ref().map_or(0, |t| t.1)),
                Shown::List(p) => self.build_list(layout, p),
                Shown::None => {}
            }
        }
        match self.shown {
            Shown::Top => {
                if let Some((rows, cursor)) = top {
                    self.top_rows_sync(seq0, rows.len(), cursor);
                }
            }
            Shown::List(p) => {
                let _ = list;
                self.list_sync(layout, p);
            }
            Shown::None => {}
        }
        // FUN_1402eb620: the help follows the screen; a question hides it.
        let help = if dialog.is_some() {
            None
        } else {
            self.menu.help()
        };
        self.set_help(seq0, help);
        self.driver(seq0);
        if dialog_key != self.dialog_key {
            self.clear_dialog();
            self.dialog_key = dialog_key;
            if let Some(d) = dialog {
                self.build_dialog(seq0, &layout.sequences[2], d);
            }
        }
        if let Some(Dialog::Ask { cursor, .. }) = dialog {
            self.ask_cursor(seq0, cursor);
        }
    }

    /// FUN_1402fa1d0: a live help swaps its text (and fades in again if it
    /// was fading out); otherwise it is made on the layout element with
    /// that element's (LightPositionX, TextPositionY). FUN_1402fa720 fades
    /// it out (G77).
    fn set_help(&mut self, seq0: &Sequence, id: Option<u32>) {
        let Some(id) = id else {
            if let Some(h) = self.help.take()
                && self.s0.alive(h)
            {
                self.s0.close(seq0, h, HELP[1]);
            }
            return;
        };
        let bytes = self.help_bytes(id);
        if let Some(h) = self.help
            && self.s0.alive(h)
        {
            let s = self.s0.get_mut(h);
            if let Some(t) = s.text.as_mut()
                && t.bytes != bytes
            {
                t.bytes = bytes;
            }
            if self.s0.get(h).player.group != HELP[0] {
                self.s0.set(seq0, h, HELP[0], None);
            }
            return;
        }
        let mut t = Text::new(bytes, seq0.groups[HELP[0]].text_scale as f32);
        t.colour = match self.menu.kind() {
            save::menu::Kind::Title
            | save::menu::Kind::Import
            | save::menu::Kind::SavePoint { world_map: true } => HELP_LOAD_COLOUR,
            _ => HELP_SAVE_COLOUR,
        };
        let h = self.s0.create(seq0, PRIO_TAB, 0, HELP[0], None, Some(t));
        let g = &seq0.groups[HELP_PARENTS[1]];
        self.help_offset = [g.light_position_x as f32, g.text_position_y as f32];
        self.help = Some(h);
    }

    /// The help's parent is the layout element of the current scene: its
    /// context, with its alpha as the colour multiplier (0x200|0x400).
    fn place_help(&mut self, layout: &Layout) {
        let Some(h) = self.help.filter(|&h| self.s0.alive(h)) else {
            return;
        };
        let found = HELP_PARENTS
            .iter()
            .find_map(|&g| crate::world_map_menu::anchor(layout, &self.frame, g));
        let Some(a) = found else { return };
        let s = self.s0.get_mut(h);
        s.base = a.at;
        s.offset = self.help_offset;
        s.multiplier = [1., 1., 1., a.color[3]];
    }

    /// The rows the hand and LightCur follow: the top rows or the cards.
    fn cursor_row(&self) -> Option<Id> {
        match self.shown {
            Shown::Top => self.top_rows.get(self.top_cursor).copied(),
            Shown::List(_) => self.cards.get(self.menu.cursor.row).map(|c| c.row),
            Shown::None => None,
        }
        .filter(|&r| self.s0.alive(r))
    }

    /// The hand on the cursor row and the LightCur (as the camp's driver,
    /// FUN_140303cd0).
    fn driver(&mut self, seq0: &Sequence) {
        let Some(row) = self.cursor_row() else {
            return;
        };
        match self.glove {
            Some(g) if self.s0.alive(g) => self.s0.get_mut(g).parent = Some(row),
            _ => {
                let g = self
                    .s0
                    .create(seq0, PRIO_LIGHT, 0, GLOVE[0], Some(GLOVE[1]), None);
                self.s0.get_mut(g).parent = Some(row);
                self.glove = Some(g);
            }
        }
        if self.light.id.is_none_or(|l| !self.s0.alive(l)) {
            let l = self
                .s0
                .create(seq0, PRIO_LIGHT, 0, LIGHT[0], Some(LIGHT[1]), None);
            self.light = LightCur::new(l);
        }
    }

    /// A row's light point: its context + its group's (LightPositionX,
    /// TextPositionY).
    fn light_point(&self, seq0: &Sequence, id: Id) -> [f32; 2] {
        let c = self.s0.context(id);
        let g = &seq0.groups[self.s0.get(id).player.group];
        [
            c[0] + g.light_position_x as f32,
            c[1] + g.text_position_y as f32,
        ]
    }

    /// After the sprite update: the LightCur glides to the cursor row, the
    /// tab's orb sits on the tab.
    fn place_lights(&mut self, seq0: &Sequence) {
        if self.light.id.is_some_and(|l| self.s0.alive(l))
            && let Some(row) = self.cursor_row()
        {
            let t = self.light_point(seq0, row);
            self.light.place(&mut self.s0, t);
        }
        if let (Some(tab), Some(l)) = (self.tab, self.tab_light)
            && self.s0.alive(tab)
            && self.s0.alive(l)
        {
            let t = self.light_point(seq0, tab);
            self.s0.get_mut(l).base = t;
        }
    }

    /// The card pictures, icons and texts follow their row's context and
    /// alpha (they are the row's children, +0x1e0).
    fn place_cards(&mut self) {
        for c in &self.cards {
            if !self.s0.alive(c.row) {
                continue;
            }
            let at = self.s0.context(c.row);
            let a = self.s0.child_alpha(c.row);
            let follow = |s: &mut crate::sprite_player::Sprite| {
                s.base = [0., 0.];
                s.offset = at;
                s.multiplier = [1., 1., 1., a];
            };
            follow(self.s1.get_mut(c.picture));
            for &id in std::iter::once(&c.icon).chain(&c.texts) {
                follow(self.s2.get_mut(id));
            }
        }
    }

    /// The top rows (entry table 0x1405ba580). This screen has no tab.
    fn build_top(&mut self, seq0: &Sequence, cursor: usize) {
        let rows = self.menu.top_rows();
        for (i, (label, _)) in rows.iter().enumerate() {
            let text = Self::label(self.texts.message(*label));
            let queued = if i == cursor { TOP_ROW[3] } else { TOP_ROW[2] };
            let id = self
                .s0
                .create(seq0, PRIO_ROWS, 0, TOP_ROW[0], Some(queued), Some(text));
            self.s0.get_mut(id).offset = [0., TOP_PITCH * i as f32];
            self.top_rows.push(id);
        }
        self.top_cursor = cursor;
    }

    fn top_rows_sync(&mut self, seq0: &Sequence, rows: usize, cursor: usize) {
        if cursor == self.top_cursor || rows != self.top_rows.len() {
            return;
        }
        for (i, &id) in self.top_rows.clone().iter().enumerate() {
            let group = if i == cursor { TOP_ROW[3] } else { TOP_ROW[2] };
            self.s0.set(seq0, id, group, None);
        }
        self.top_cursor = cursor;
        self.light.retarget();
    }

    fn build_list(&mut self, layout: &data::menu_layout::Layout, purpose: Purpose) {
        let seq0 = &layout.sequences[0];
        let label = match purpose {
            Purpose::Save => message::SAVE,
            Purpose::Load => message::LOAD,
            Purpose::Import => message::IMPORT,
        };
        let tab = self.s0.create(
            seq0,
            PRIO_TAB,
            0,
            TAB[0],
            Some(TAB[2]),
            Some(Self::label(self.texts.message(label))),
        );
        self.tab = Some(tab);
        let l = self
            .s0
            .create(seq0, PRIO_TAB + 1, 0, LIGHT[0], Some(LIGHT[1]), None);
        self.tab_light = Some(l);
        let f = self
            .s0
            .create(seq0, PRIO_ROWS, 0, LIST_FRAME[0], Some(LIST_FRAME[1]), None);
        self.list_frame = Some(f);
        for (k, g) in SCROLL.iter().enumerate() {
            let s = self.s0.create(seq0, PRIO_ROWS, 0, g[0], Some(g[1]), None);
            if let Some(&track) = self.scrollbar.first().filter(|_| k > 0) {
                self.s0.attach(s, track);
                self.s0.get_mut(s).die_with_parent = true;
            }
            self.scrollbar.push(s);
        }
        for i in 0..ROWS {
            let row = self
                .s0
                .create(seq0, PRIO_ROWS, 0, CARD[0], Some(CARD[2]), None);
            self.s0.get_mut(row).offset = [0., CARD_PITCH * i as f32];
            let picture = self
                .s1
                .create(&layout.sequences[1], PRIO_CARD_ART, 1, 0, None, None);
            let icon = self
                .s2
                .create(&layout.sequences[2], PRIO_CARD_ART, 2, 0, None, None);
            self.cards.push(Card {
                row,
                picture,
                icon,
                texts: Vec::new(),
                made: None,
            });
        }
        self.list_start = usize::MAX;
    }

    fn list_sync(&mut self, layout: &data::menu_layout::Layout, purpose: Purpose) {
        if self.cards.len() != ROWS {
            return;
        }
        let cursor = self.menu.cursor;
        let start = self.menu.window_start();
        let seq0 = &layout.sequences[0];
        // Rows idle or selected.
        let mut moved = false;
        for (i, c) in self.cards.iter().enumerate() {
            let group = if i == cursor.row { CARD[3] } else { CARD[2] };
            if self.s0.get(c.row).player.group != group
                && self.s0.get(c.row).queued.is_none()
                && self.s0.get(c.row).player.group != CARD[0]
            {
                self.s0.set(seq0, c.row, group, None);
                moved = true;
            }
        }
        if moved {
            self.light.retarget();
        }
        self.place_scrollbar(seq0, start);
        // Contents once per window position, slot and slot-list change
        // (a save or a delete rewrites a card).
        let key = start * 1000 + cursor.slot;
        let revision = self.menu.revision();
        if key == self.list_start && revision == self.list_revision {
            return;
        }
        self.list_start = key;
        self.list_revision = revision;
        let seq1 = &layout.sequences[1];
        let seq2 = &layout.sequences[2];
        for i in 0..ROWS {
            let slot = (start + i) % SLOT_COUNT;
            // Drop the old text sprites.
            for t in std::mem::take(&mut self.cards[i].texts) {
                self.s2.kill(t);
            }
            let (bg, icon, texts) = self.card_content(slot, purpose);
            self.cards[i].made = match self.menu.slots().get(slot) {
                Some(Slot::Valid { summary: s, .. })
                    if !s.background_flag && !s.final_flag && data::worlds::is_made(s.world) =>
                {
                    Some(s.world)
                }
                _ => None,
            };
            let card = &self.cards[i];
            self.s1.set(seq1, card.picture, bg, None);
            self.s2.set(seq2, card.icon, icon, None);
            let colour = if purpose == Purpose::Import && self.menu.picks().contains(&slot) {
                PICKED
            } else {
                ORANGE
            };
            let mut ids = Vec::new();
            for (bytes, (x, y, align)) in texts {
                let mut t = Text::new(bytes, CARD_TEXT_SIZE);
                t.align = align;
                t.group_position = false;
                t.colour = colour;
                t.offset = [x, y];
                let id = self.s2.create(seq2, PRIO_CARD_TEXT, 2, 0, None, Some(t));
                ids.push(id);
            }
            self.cards[i].texts = ids;
        }
        self.place_cards();
    }

    /// FUN_1402facd0: the thumb's length and place for 99 slots shown four
    /// at a time.
    fn place_scrollbar(&mut self, seq0: &Sequence, start: usize) {
        let &[_, top, middle, bottom] = self.scrollbar.as_slice() else {
            return;
        };
        let total = SLOT_COUNT;
        let length = seq0.groups[SCROLL[0][0]].text_scale as f32;
        let t = seq0.groups[SCROLL[2][0]].text_scale as f32;
        let scale = ROWS as f32 / total as f32 * length / t;
        let y = ((length / total as f32) * start.min(total - ROWS) as f32) as i32 as f32;
        let thumb = (t * scale) as i32 as f32;
        self.s0.get_mut(top).offset = [0., y];
        let m = self.s0.get_mut(middle);
        m.offset = [0., y];
        m.scale = [1., scale];
        self.s0.get_mut(bottom).offset = [0., y + thumb];
    }

    /// FUN_140323250 for one slot: picture group, icon group and the text
    /// pieces with their slots.
    #[allow(clippy::type_complexity)]
    fn card_content(
        &self,
        slot: usize,
        purpose: Purpose,
    ) -> (usize, usize, Vec<(Vec<u8>, (f32, f32, u8))>) {
        let number = encode_number(&format!("{:02}", slot + 1));
        let mut out = vec![(number, NUMBER_AT)];
        let Some(card) = self.menu.slots().get(slot) else {
            return (0, 0, out);
        };
        match card {
            Slot::Valid { summary, .. } => {
                let s: &Summary = summary;
                let level = [
                    self.texts.message(message::LEVEL),
                    vec![0x01],
                    encode_number(&format!("{:2}", s.level)),
                ]
                .concat();
                out.push((level, CARD_TEXT[0]));
                let munny = [
                    encode_number(&format!("{:8}", s.munny)),
                    vec![0x01],
                    self.texts.message(message::MUNNY),
                ]
                .concat();
                out.push((munny, CARD_TEXT[1]));
                if let Some(Some(id)) = message::DIFFICULTY.get(s.difficulty as usize) {
                    out.push((self.texts.message(*id), CARD_TEXT[2]));
                }
                let place = self
                    .texts
                    .places
                    .get(&(s.world, s.area))
                    .cloned()
                    .unwrap_or_else(|| self.texts.unknown_place.clone());
                out.push((place, CARD_TEXT[3]));
                let (h, m) = s.hours_minutes();
                out.push((encode_number(&format!("{h:3}:{m:02}")), CARD_TEXT[4]));
                let icon = if s.world == 0xff {
                    0
                } else if s.background_flag {
                    9
                } else {
                    // (A made world shows the icon of the world it borrows
                    // from.)
                    WORLD_ICON[(data::worlds::base(s.world) as usize).min(18)]
                };
                let bg = BACKGROUND[(s.background as usize) % 8];
                let icon = if s.final_flag { FINAL_ICON } else { icon };
                (bg, icon, out)
            }
            other => {
                let id = match other {
                    Slot::Empty => match purpose {
                        Purpose::Save => message::SAVE_NEW_FILE,
                        Purpose::Load | Purpose::Import => message::NO_DATA,
                    },
                    _ => message::CORRUPT,
                };
                out.push((self.texts.message(id), CARD_TEXT[5]));
                (0, 0, out)
            }
        }
    }

    fn build_dialog(&mut self, seq0: &Sequence, seq2: &Sequence, dialog: Dialog) {
        let (message_id, ask) = match dialog {
            Dialog::Ask { message, .. } => (message, true),
            Dialog::Info { message } | Dialog::Notice { message } => (message, false),
        };
        if message_id != 0 {
            // The message window: sequence 0's groups 4 (open), 5 (idle)
            // and 6 (close) from the file module's window table (0x1405ba528,
            // FUN_140322dd0 → FUN_140300620). Its parts are a fixed box that
            // the group's own translation centres on (256, 192); the lines
            // are drawn from a text-only sprite.
            let bytes = self.texts.message(message_id);
            let (w, h) = crate::dialogue::measure(&bytes, &self.widths);
            let id = self.s3.create(
                &self.dialog_seq,
                PRIO_DIALOG,
                0,
                WINDOW[0],
                Some(WINDOW[1]),
                None,
            );
            self.dialog.push(id);
            // `measure` is in the font's reference units; the lines are drawn
            // at TEXT_SIZE.
            let k = TEXT_SIZE / FONT_REFERENCE;
            let mut t = Self::text(bytes, TEXT_SIZE, 0);
            t.anim_colour = false;
            t.offset = [
                DIALOG_AT[0] - w as f32 * k / 2.,
                DIALOG_AT[1] - h as f32 * k / 2.,
            ];
            let text = self.s4.create(seq2, PRIO_DIALOG + 1, 2, 0, None, Some(t));
            self.dialog_text.push(text);
        }
        match dialog {
            Dialog::Ask { cursor, .. } => {
                for (i, label) in [message::NO, message::YES].into_iter().enumerate() {
                    let queued = if i == cursor { CHOICE[3] } else { CHOICE[2] };
                    let text = self.row_text(self.texts.message(label), seq0, CHOICE[0]);
                    let id =
                        self.s0
                            .create(seq0, PRIO_DIALOG, 0, CHOICE[0], Some(queued), Some(text));
                    let pitch = seq0.groups[CHOICE[0]].ui_padding as f32;
                    self.s0.get_mut(id).offset = [pitch * i as f32, 0.];
                    self.dialog_rows.push(id);
                }
            }
            Dialog::Notice { .. } => {
                let text = self.row_text(self.texts.message(message::OK), seq0, CHOICE[0]);
                let id =
                    self.s0
                        .create(seq0, PRIO_DIALOG, 0, CHOICE[0], Some(CHOICE[3]), Some(text));
                self.dialog_rows.push(id);
            }
            Dialog::Info { .. } => {}
        }
        let _ = ask;
    }

    fn ask_cursor(&mut self, seq0: &Sequence, cursor: usize) {
        for (i, &id) in self.dialog_rows.clone().iter().enumerate() {
            let want = if i == cursor { CHOICE[3] } else { CHOICE[2] };
            let s = self.s0.get(id);
            if s.player.group != want && s.queued.is_none() && s.player.group != CHOICE[0] {
                self.s0.set(seq0, id, want, None);
            }
        }
    }

    /// This frame's art and text for the host to draw.
    pub fn draw(&self, menu: &Menu2ld, font: &crate::field_command_menu::Font) -> Draw {
        self.draw_made(menu, font, &[])
    }

    /// `draw`, with the made worlds' own card icons the host holds.
    pub fn draw_made(
        &self,
        menu: &Menu2ld,
        font: &crate::field_command_menu::Font,
        made: &[MadeIcon],
    ) -> Draw {
        let layout = &menu.layout;
        let mut art = Vec::new();
        for mut b in menu_screen::draw(menu, &self.frame, [0, 0]) {
            // A world point uses the red panels, but its header is SAVE.
            // Both titles are on the same sheet, including the shadow copy.
            if b.image == 0 && self.menu.kind() == (save::menu::Kind::SavePoint { world_map: true })
            {
                for q in &mut b.quads {
                    if q.uv == [1, 70, 115, 87] {
                        q.uv = [1, 53, 115, 70];
                    }
                }
            }
            art.push((b.image, b.quads));
        }
        let seq0 = &layout.sequences[0];
        let mut sheets = Vec::new();
        sheets.extend(self.s1.draw(&layout.sequences[1], font));
        sheets.extend(self.s0.draw_where(seq0, font, |p| p < PRIO_ROWS));
        sheets.push((Sheet::Art(0), self.digit_quads(seq0)));
        sheets.extend(self.place_quads(layout, font));
        sheets.extend(self.s0.draw_where(seq0, font, |p| p >= PRIO_ROWS));
        sheets.extend(self.s2.draw_own(
            &layout.sequences[2],
            font,
            |_| true,
            |id| {
                let world = self.cards.iter().find(|c| c.icon == id)?.made?;
                made.iter()
                    .find(|m| m.world == world)
                    .map(|m| (m.sheet, m.origin))
            },
        ));
        sheets.extend(self.s3.draw(&self.dialog_seq, font));
        sheets.extend(self.s4.draw(&layout.sequences[2], font));
        Draw {
            art,
            sheets,
            import_prompt: self.import_prompt_rect(seq0, font),
        }
    }

    /// Where "Import save" is drawn: the right end of the help's last line,
    /// as wide as the prompt (the help's box from its drawn glyphs).
    fn import_prompt_rect(
        &self,
        seq0: &Sequence,
        font: &crate::field_command_menu::Font,
    ) -> Option<[f32; 4]> {
        let h = self.help.filter(|&h| self.s0.alive(h))?;
        let text = self.s0.get(h).text.as_ref()?;
        if !text.bytes.ends_with(&import_prompt()) {
            return None;
        }
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for (id, _, quads) in self.s0.draw_with_ids(seq0, font) {
            if id != h {
                continue;
            }
            for c in quads.iter().flat_map(|q| q.corners) {
                b = [
                    b[0].min(c[0]),
                    b[1].min(c[1]),
                    b[2].max(c[0]),
                    b[3].max(c[1]),
                ];
            }
        }
        if b[0] > b[2] {
            return None;
        }
        let w = sprite_player::text_width(&import_prompt()[PROMPT_GAP..], text.size, font);
        Some([b[2] - w - 4., b[3] - text.size * 1.8, b[2] + 4., b[3] + 4.])
    }

    /// Tz::MultiSeq: from the panel's context + (LightPositionX,
    /// TextPositionY), each digit at the cursor, which then moves left by
    /// its group's TextPositionX; alpha follows the panel (0x200|0x400).
    fn digit_quads(&self, seq0: &Sequence) -> Vec<Quad> {
        let mut out = Vec::new();
        let Some(panels) = self.panels else {
            return out;
        };
        for (panel, players) in panels
            .into_iter()
            .zip([&self.munny_digits, &self.time_digits])
        {
            let s = self.s0.get(panel);
            if s.dead {
                continue;
            }
            let g = &seq0.groups[s.player.group];
            let c = self.s0.context(panel);
            let mut x = c[0] + g.light_position_x as f32;
            let y = c[1] + g.text_position_y as f32;
            let m = Modifiers {
                color: [1., 1., 1., s.ctx_color[3]],
                ..Modifiers::default()
            };
            for p in players {
                out.extend(seq0.quads(p, [x, y], &m));
                x -= seq0.groups[p.group].text_position_x as f32;
            }
        }
        out
    }

    /// Tz::LayMsg: the place name on its layout element, right-aligned.
    fn place_quads(
        &self,
        layout: &Layout,
        font: &crate::field_command_menu::Font,
    ) -> Vec<(Sheet, Vec<Quad>)> {
        let Some(name) = self.place.as_ref() else {
            return Vec::new();
        };
        let Some(a) = PLACE_PARENTS
            .iter()
            .find_map(|&g| crate::world_map_menu::anchor(layout, &self.frame, g))
        else {
            return Vec::new();
        };
        let g = &layout.sequences[a.sequence].groups[a.group];
        let mut rgba = color(ORANGE);
        rgba[3] *= a.color[3];
        let q = sprite_player::text_quads(
            name,
            [
                a.at[0] + g.light_position_x as f32,
                a.at[1] + g.text_position_y as f32,
            ],
            TEXT_SIZE,
            1,
            g.ui_padding as f32,
            rgba,
            true,
            font,
        );
        let mut out = vec![(Sheet::Font, q.glyphs)];
        if !q.icons.is_empty() {
            out.push((Sheet::Icon, q.icons));
        }
        out
    }
}

/// Munny digit groups, ones first: blanks after the first leading zero
/// except the ones digit; 6 slots.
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

/// Clock groups (h = t/216000, m = t%216000/3600): minute ones and tens,
/// the colon, then up to 3 hour digits; 9 slots.
fn time_groups(frames: u32) -> Vec<usize> {
    let minutes = frames % 216_000 / 3600;
    let mut g = vec![
        TIME_DIGIT + (minutes % 10) as usize,
        TIME_DIGIT + (minutes / 10) as usize,
        COLON,
    ];
    let mut h = frames / 216_000;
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

fn digits(seq: &Sequence, groups: &[usize]) -> Vec<Player> {
    groups.iter().map(|&g| Player::new(seq, g)).collect()
}
