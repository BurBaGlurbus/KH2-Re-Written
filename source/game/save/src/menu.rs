//! The file menu's rules, apart from how it is drawn: the save point's
//! three-row menu, the 99-slot file lists for saving and loading, and the
//! questions and messages between them. Flows follow the screens of the
//! exe's file module (`FUN_1402e78e0` for the save point, `FUN_1402e5460`
//! for the title's Load): the screen ids below are the exe's.
//!
//! The memory-card states of the original (no card, unformatted card, not
//! enough free blocks, failed reads) have no counterpart for a file on disk
//! except a failed write or a damaged container; those show the PC build's
//! own messages (sys.bar 0x8a8b, 0x8a8c, 0x8a8d, 0x8aae).

use crate::{
    data::SaveData,
    slots::{SLOT_COUNT, Slot},
};

/// sys.bar message ids (`& 0x7fff`) the menu shows.
pub mod message {
    pub const SAVE: u32 = 0x8a7e;
    pub const LOAD: u32 = 0x8a7f;
    pub const WORLD_MAP: u32 = 0x8a80;
    pub const TITLE_SCREEN: u32 = 0x8a81;
    /// "Jump to World Map?" and "Return to the title screen."
    pub const JUMP_QUESTION: u32 = 0x8a82;
    pub const RETURN_TO_TITLE_HELP: u32 = 0x8a88;
    /// Help for the Save row ("Save data to storage device.") and the
    /// World Map row.
    pub const SAVE_HELP: u32 = 0xb858;
    pub const WORLD_MAP_HELP: u32 = 0xb859;
    pub const EXIT_QUESTION: u32 = 0x8a8a;
    pub const FAILED_SAVE: u32 = 0x8a8b;
    pub const FAILED_CHECK: u32 = 0x8a8c;
    pub const FAILED_LOAD: u32 = 0x8a8d;
    pub const DELETING_PREVIOUS: u32 = 0x8a8f;
    pub const SAVING: u32 = 0x8a90;
    pub const LOADING: u32 = 0x8a91;
    pub const DELETING: u32 = 0x8a93;
    pub const FAILED_DELETE: u32 = 0x8a95;
    pub const CORRUPT: u32 = 0x8a9a;
    pub const SAVE_NEW_FILE: u32 = 0x8a9d;
    pub const NO_SPACE: u32 = 0x8a9e;
    pub const NO_DATA: u32 = 0x8a9f;
    pub const HELP_SAVE_LIST: u32 = 0x8aa1;
    pub const HELP_LOAD_LIST: u32 = 0x8aa2;
    pub const OVERWRITE_QUESTION: u32 = 0x8aa4;
    pub const DELETE_QUESTION: u32 = 0x8aa6;
    pub const FILE_SYSTEM_CORRUPT: u32 = 0x8aae;
    /// Row labels of the two-row question window (`0x9fd1`, `0x9fd0`) and
    /// of the one-row notice window.
    pub const NO: u32 = 0x9fd1;
    pub const YES: u32 = 0x9fd0;
    pub const OK: u32 = 0x9fcf;
    /// The labels the file cards use: "LV", "Munny", beginner / proud /
    /// critical mode.
    pub const LEVEL: u32 = 0xcd96;
    pub const MUNNY: u32 = 0xb7db;
    pub const DIFFICULTY: [Option<u32>; 4] = [Some(0x991e), None, Some(0x991f), Some(0xce32)];
    /// The import list's own texts [rewrite design: the original has no
    /// import]. sys.bar has no message under these ids (`& 0x7fff`); the
    /// host gives their texts.
    pub const IMPORT: u32 = 0x7f00;
    pub const IMPORT_HELP: u32 = 0x7f01;
    pub const IMPORT_QUESTION: u32 = 0x7f02;
}

/// Which menu is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A save point (`world_map` false) or world point (true): Save, World
    /// Map (world point only) and Title Screen.
    SavePoint { world_map: bool },
    /// The title's Load list.
    Title,
    /// The list of the saves in a file the player chose to import, over
    /// the title's Load list [rewrite design].
    Import,
    /// The ending's save menu (menu mode 4, FUN_1402eaea0 sets
    /// DAT_140bee0c1): FUN_1402eb150 starts it in phase 1, which goes
    /// straight to the Save list; back from the list leaves the menu
    /// (FUN_1402e91d0), and a finished save ends it too (FUN_1402e8930
    /// answers 0x18, the title, in place of 0xc, the list).
    Ending,
}

/// What the player pressed this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Up,
    Down,
    /// Shoulder buttons: a page up or down in the list (4 rows).
    PageUp,
    PageDown,
    Decide,
    Back,
    Left,
    Right,
    /// The "Delete file" button (the glyph in message 0x8aa1). In the
    /// import list: pick every save and ask to import them.
    Delete,
    /// The Load list's "Import save" button (Square) [rewrite design]. In
    /// the import list: ask to import the picked saves.
    Import,
}

/// se000 sound numbers the menu asks for (FUN_1402f6270, FUN_1402eb740).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Move = 1,
    Decide = 2,
    Back = 3,
    Error = 4,
    Open = 0xb,
    Saved = 0xc,
    Loaded = 0xd,
}

/// What the menu tells the game.
#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    Sound(Sound),
    /// The state was written to `slot`.
    Saved {
        slot: usize,
    },
    /// The player chose `slot` to load; `data` is its verified image.
    Loaded {
        slot: usize,
        data: Box<SaveData>,
    },
    /// "Jump to World Map?" answered Yes (the game fades and jumps).
    JumpToWorldMap,
    /// "Title Screen" confirmed.
    ReturnToTitle,
    /// The menu was left without a choice.
    Closed,
    /// The Load list's "Import save": the host asks for a file.
    OpenImport,
    /// The import list's question answered Yes: import these slots.
    Import {
        slots: Vec<usize>,
    },
}

/// The save store as the menu sees it.
pub trait Backend {
    fn slots(&self) -> Vec<Slot>;
    /// The verified image in `slot`.
    fn load(&mut self, slot: usize) -> Option<SaveData>;
    fn save(&mut self, slot: usize, data: &SaveData) -> bool;
    fn delete(&mut self, slot: usize) -> bool;
    /// The live game state as a save image (FUN_1402ed110).
    fn capture(&mut self) -> SaveData;
}

/// Frames a message window stays up while the operation behind it runs:
/// the window's opening animation plus the operation's few steps (the
/// original polls once per frame after the window is ready).
pub const WORK_FRAMES: u32 = 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Save,
    Load,
    /// The saves of a file to import; Decide picks or unpicks one.
    Import,
}

/// A question with the No / Yes rows (No is row 0, the default).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    JumpToWorldMap,
    ReturnToTitle,
    Overwrite(usize),
    Delete(usize),
    /// Import the picked saves.
    Import,
}

impl Ask {
    pub fn message(self) -> u32 {
        match self {
            Self::JumpToWorldMap => message::JUMP_QUESTION,
            Self::ReturnToTitle => message::EXIT_QUESTION,
            Self::Overwrite(_) => message::OVERWRITE_QUESTION,
            Self::Delete(_) => message::DELETE_QUESTION,
            Self::Import => message::IMPORT_QUESTION,
        }
    }
}

/// What a timed message does when its time is up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Work {
    Save(usize),
    Load(usize),
    Delete(usize),
    /// The fade before leaving: the event fires when it ends.
    Leave(Leave),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Leave {
    WorldMap,
    Title,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Screen {
    Top {
        cursor: usize,
    },
    List {
        purpose: Purpose,
    },
    Ask {
        ask: Ask,
        cursor: usize,
    },
    Work {
        text: u32,
        frames: u32,
        work: Work,
    },
    /// A one-row OK window over a screen.
    Notice {
        text: u32,
    },
    /// The menu has told the game to leave; nothing more happens.
    Done,
}

/// The list's cursor: the slot under it and the row (0..4) it sits on in
/// the four-row window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cursor {
    pub slot: usize,
    pub row: usize,
}

/// Rows the window shows at once.
pub const ROWS: usize = 4;

pub struct Menu {
    kind: Kind,
    screen: Screen,
    /// The screens under the current one (a dialog over a list over the top
    /// menu).
    stack: Vec<Screen>,
    slots: Vec<Slot>,
    /// Counts the slot list's rereads (after a save or a delete).
    revision: u32,
    pub cursor: Cursor,
    events: Vec<Event>,
    /// The slot last saved or loaded in this process (FUN_1402e3980).
    last_slot: Option<usize>,
    /// The import list's picked slots, in order.
    picks: Vec<usize>,
}

impl Menu {
    pub fn new(kind: Kind, backend: &dyn Backend, last_slot: Option<usize>) -> Self {
        let slots = backend.slots();
        let screen = match kind {
            Kind::SavePoint { .. } => Screen::Top { cursor: 0 },
            Kind::Title => Screen::List {
                purpose: Purpose::Load,
            },
            Kind::Import => Screen::List {
                purpose: Purpose::Import,
            },
            Kind::Ending => Screen::List {
                purpose: Purpose::Save,
            },
        };
        let mut menu = Self {
            kind,
            screen,
            stack: Vec::new(),
            cursor: Cursor { slot: 0, row: 0 },
            slots,
            revision: 0,
            events: vec![Event::Sound(Sound::Open)],
            last_slot,
            picks: Vec::new(),
        };
        menu.place_cursor();
        menu
    }

    /// FUN_1402e3880 / FUN_1402eda20: the last slot used, else the slot
    /// written most recently, else the first.
    fn place_cursor(&mut self) {
        // The import list opens on the file's first save.
        let first = (self.kind == Kind::Import)
            .then(|| self.slots.iter().position(Slot::is_valid))
            .flatten();
        let slot = first
            .or(self.last_slot)
            .filter(|&s| s < SLOT_COUNT)
            .unwrap_or_else(|| {
                self.slots
                    .iter()
                    .enumerate()
                    .filter_map(|(i, s)| match s {
                        Slot::Valid { modified, .. } => Some((i, *modified)),
                        _ => None,
                    })
                    // The original keeps the later of equal times.
                    .fold(None::<(usize, i64)>, |best, (i, t)| match best {
                        Some((_, bt)) if t < bt => best,
                        _ => Some((i, t)),
                    })
                    .map_or(0, |(i, _)| i)
            });
        // FUN_1402f8c90: the first four slots open with the window at the
        // top; a later slot opens on the bottom row.
        self.cursor = Cursor {
            slot,
            row: slot.min(ROWS - 1),
        };
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    pub fn slots(&self) -> &[Slot] {
        &self.slots
    }

    /// Changes whenever the slot list is read again, so a view knows its
    /// cards are stale.
    pub fn revision(&self) -> u32 {
        self.revision
    }

    pub fn last_slot(&self) -> Option<usize> {
        self.last_slot
    }

    /// The import list's picked slots.
    pub fn picks(&self) -> &[usize] {
        &self.picks
    }

    /// Picks `slot` (a save) or unpicks it; the cards are drawn again.
    fn toggle_pick(&mut self, slot: usize) {
        match self.picks.iter().position(|&p| p == slot) {
            Some(i) => {
                self.picks.remove(i);
            }
            None => {
                self.picks.push(slot);
                self.picks.sort_unstable();
            }
        }
        self.revision += 1;
    }

    /// The events since the last call.
    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    fn sound(&mut self, s: Sound) {
        self.events.push(Event::Sound(s));
    }

    /// Rows of the top menu: (label, help) message ids.
    pub fn top_rows(&self) -> Vec<(u32, u32)> {
        let mut rows = vec![(message::SAVE, message::SAVE_HELP)];
        if matches!(self.kind, Kind::SavePoint { world_map: true }) {
            rows.push((message::WORLD_MAP, message::WORLD_MAP_HELP));
        }
        rows.push((message::TITLE_SCREEN, message::RETURN_TO_TITLE_HELP));
        rows
    }

    /// What the screen shows now.
    pub fn view(&self) -> View<'_> {
        match &self.screen {
            Screen::Top { cursor } => View {
                top: Some((self.top_rows(), *cursor)),
                ..View::empty(self)
            },
            Screen::List { purpose } => View {
                list: Some(*purpose),
                ..View::empty(self)
            },
            Screen::Ask { ask, cursor } => {
                let (top, list) = self.behind_view();
                View {
                    top,
                    list,
                    dialog: Some(Dialog::Ask {
                        message: ask.message(),
                        cursor: *cursor,
                    }),
                    ..View::empty(self)
                }
            }
            Screen::Work { text, .. } => {
                let (top, list) = self.behind_view();
                View {
                    top,
                    list,
                    dialog: Some(Dialog::Info { message: *text }),
                    ..View::empty(self)
                }
            }
            Screen::Notice { text } => {
                let (top, list) = self.behind_view();
                View {
                    top,
                    list,
                    dialog: Some(Dialog::Notice { message: *text }),
                    ..View::empty(self)
                }
            }
            Screen::Done => View::empty(self),
        }
    }

    fn behind_view(&self) -> (Option<TopView>, Option<Purpose>) {
        match self.stack.last() {
            Some(Screen::Top { cursor }) => (Some((self.top_rows(), *cursor)), None),
            Some(Screen::List { purpose }) => (None, Some(*purpose)),
            _ => (None, None),
        }
    }

    /// The help line under the window for the current row.
    pub fn help(&self) -> Option<u32> {
        match &self.screen {
            Screen::Top { cursor } => self.top_rows().get(*cursor).map(|r| r.1),
            Screen::List { purpose } => Some(match purpose {
                Purpose::Save => message::HELP_SAVE_LIST,
                Purpose::Load => message::HELP_LOAD_LIST,
                Purpose::Import => message::IMPORT_HELP,
            }),
            _ => None,
        }
    }

    /// The text a list card shows for `slot` when it holds no usable save
    /// (FUN_140323250): None means the card draws the save's summary.
    pub fn card_message(&self, slot: usize, purpose: Purpose) -> Option<u32> {
        match self.slots.get(slot)? {
            Slot::Empty => Some(match purpose {
                Purpose::Save => message::SAVE_NEW_FILE,
                Purpose::Load | Purpose::Import => message::NO_DATA,
            }),
            Slot::Corrupt => Some(message::CORRUPT),
            Slot::Valid { .. } => None,
        }
    }

    fn open(&mut self, screen: Screen) {
        let below = std::mem::replace(&mut self.screen, screen);
        self.stack.push(below);
    }

    fn close_dialog(&mut self) {
        if let Some(below) = self.stack.pop() {
            self.screen = below;
        }
    }

    /// FUN_1402f78d0: the cursor walks the four rows and the window moves
    /// only past the top or bottom row. The window never wraps on its own:
    /// one step past the last slot returns to slot 1 on the top row, and one
    /// step before slot 1 goes to the last slot on the bottom row. A page
    /// moves the window by four and stops at either end.
    fn step_cursor(&mut self, delta: isize) {
        let last = (SLOT_COUNT - ROWS) as isize;
        let rows = ROWS as isize;
        let mut row = self.cursor.row as isize;
        let mut window = self.cursor.slot as isize - row;
        match delta {
            1 if row < rows - 1 => row += 1,
            1 if window < last => window += 1,
            1 => (window, row) = (0, 0),
            -1 if row > 0 => row -= 1,
            -1 if window > 0 => window -= 1,
            -1 => (window, row) = (last, rows - 1),
            d => window = (window + d).clamp(0, last),
        }
        self.cursor = Cursor {
            slot: (window + row) as usize,
            row: row as usize,
        };
    }

    /// The first slot shown in the four-row window.
    pub fn window_start(&self) -> usize {
        self.cursor.slot - self.cursor.row
    }

    /// One press. Timed screens advance with [`Menu::tick`].
    pub fn input(&mut self, input: Input, backend: &mut dyn Backend) {
        match self.screen.clone() {
            Screen::Top { cursor } => self.top_input(input, cursor),
            Screen::List { purpose } => self.list_input(input, purpose, backend),
            Screen::Ask { ask, cursor } => self.ask_input(input, ask, cursor),
            Screen::Notice { .. } => {
                if matches!(input, Input::Decide | Input::Back) {
                    self.sound(Sound::Decide);
                    self.close_dialog();
                }
            }
            Screen::Work { .. } | Screen::Done => {}
        }
    }

    fn top_input(&mut self, input: Input, cursor: usize) {
        let rows = self.top_rows();
        match input {
            Input::Left
            | Input::Right
            | Input::PageUp
            | Input::PageDown
            | Input::Delete
            | Input::Import => {}
            Input::Up | Input::Down => {
                let n = rows.len();
                let next = if input == Input::Up {
                    (cursor + n - 1) % n
                } else {
                    (cursor + 1) % n
                };
                if next != cursor {
                    self.sound(Sound::Move);
                }
                self.screen = Screen::Top { cursor: next };
            }
            Input::Back => {
                self.sound(Sound::Back);
                self.events.push(Event::Closed);
            }
            Input::Decide => {
                self.sound(Sound::Decide);
                let label = rows[cursor].0;
                match label {
                    message::SAVE => {
                        self.open(Screen::List {
                            purpose: Purpose::Save,
                        });
                        self.place_cursor();
                    }
                    message::WORLD_MAP => {
                        self.open(Screen::Ask {
                            ask: Ask::JumpToWorldMap,
                            cursor: 0,
                        });
                    }
                    _ => {
                        self.open(Screen::Ask {
                            ask: Ask::ReturnToTitle,
                            cursor: 0,
                        });
                    }
                }
            }
        }
    }

    fn list_input(&mut self, input: Input, purpose: Purpose, backend: &mut dyn Backend) {
        match input {
            Input::Up => {
                self.step_cursor(-1);
                self.sound(Sound::Move);
            }
            Input::Down => {
                self.step_cursor(1);
                self.sound(Sound::Move);
            }
            Input::PageUp => {
                self.step_cursor(-(ROWS as isize));
                self.sound(Sound::Move);
            }
            Input::PageDown => {
                self.step_cursor(ROWS as isize);
                self.sound(Sound::Move);
            }
            Input::Back => {
                self.sound(Sound::Back);
                match self.kind {
                    Kind::SavePoint { .. } => {
                        if self.stack.is_empty() {
                            self.screen = Screen::Top { cursor: 0 };
                        } else {
                            self.close_dialog();
                        }
                    }
                    Kind::Title | Kind::Import | Kind::Ending => self.events.push(Event::Closed),
                }
            }
            Input::Left | Input::Right => {}
            Input::Import if purpose == Purpose::Load && self.kind == Kind::Title => {
                self.sound(Sound::Decide);
                self.events.push(Event::OpenImport);
            }
            Input::Import if purpose == Purpose::Import => {
                // Nothing picked: the save under the cursor.
                let slot = self.cursor.slot;
                if self.picks.is_empty() && self.slots[slot].is_valid() {
                    self.toggle_pick(slot);
                }
                self.ask_import();
            }
            Input::Import => {}
            Input::Delete if purpose == Purpose::Import => {
                let all: Vec<usize> = (0..self.slots.len())
                    .filter(|&s| self.slots[s].is_valid())
                    .collect();
                if self.picks != all {
                    self.picks = all;
                    self.revision += 1;
                }
                self.ask_import();
            }
            Input::Delete => {
                let slot = self.cursor.slot;
                if self.slots[slot].is_valid() {
                    self.sound(Sound::Decide);
                    self.open(Screen::Ask {
                        ask: Ask::Delete(slot),
                        cursor: 0,
                    });
                }
            }
            Input::Decide => self.list_decide(purpose, backend),
        }
    }

    /// The import list's question, when a save is picked.
    fn ask_import(&mut self) {
        if self.picks.is_empty() {
            self.sound(Sound::Error);
            return;
        }
        self.sound(Sound::Decide);
        self.open(Screen::Ask {
            ask: Ask::Import,
            cursor: 0,
        });
    }

    fn list_decide(&mut self, purpose: Purpose, _backend: &mut dyn Backend) {
        let slot = self.cursor.slot;
        match purpose {
            Purpose::Import => {
                if self.slots[slot].is_valid() {
                    self.sound(Sound::Decide);
                    self.toggle_pick(slot);
                } else {
                    self.sound(Sound::Error);
                }
            }
            Purpose::Load => {
                if self.slots[slot].is_valid() {
                    self.sound(Sound::Decide);
                    self.open(Screen::Work {
                        text: message::LOADING,
                        frames: WORK_FRAMES,
                        work: Work::Load(slot),
                    });
                } else {
                    self.sound(Sound::Error);
                }
            }
            Purpose::Save => {
                self.sound(Sound::Decide);
                if self.slots[slot].is_valid() {
                    self.open(Screen::Ask {
                        ask: Ask::Overwrite(slot),
                        cursor: 0,
                    });
                } else {
                    // An empty slot, or a damaged file, is written at once.
                    self.open(Screen::Work {
                        text: message::SAVING,
                        frames: WORK_FRAMES,
                        work: Work::Save(slot),
                    });
                }
            }
        }
    }

    fn ask_input(&mut self, input: Input, ask: Ask, cursor: usize) {
        match input {
            // The rows sit side by side: Yes on the left, No on the right.
            Input::Left | Input::Right => {
                let next = usize::from(input == Input::Left);
                if next != cursor {
                    self.sound(Sound::Move);
                    self.screen = Screen::Ask { ask, cursor: next };
                }
            }
            Input::Back => {
                self.sound(Sound::Back);
                self.close_dialog();
            }
            Input::Decide if cursor == 0 => {
                self.sound(Sound::Back);
                self.close_dialog();
            }
            Input::Decide => {
                self.sound(Sound::Decide);
                self.confirm(ask);
            }
            Input::Up
            | Input::Down
            | Input::PageUp
            | Input::PageDown
            | Input::Delete
            | Input::Import => {}
        }
    }

    fn confirm(&mut self, ask: Ask) {
        if ask == Ask::Import {
            // The host writes the files and closes the list.
            self.events.push(Event::Import {
                slots: self.picks.clone(),
            });
            self.screen = Screen::Done;
            return;
        }
        let (text, work) = match ask {
            Ask::JumpToWorldMap => (0, Work::Leave(Leave::WorldMap)),
            Ask::ReturnToTitle => (0, Work::Leave(Leave::Title)),
            Ask::Overwrite(slot) => (message::DELETING_PREVIOUS, Work::Save(slot)),
            Ask::Delete(slot) => (message::DELETING, Work::Delete(slot)),
            Ask::Import => unreachable!("answered above"),
        };
        let frames = if text == 0 { 2 } else { WORK_FRAMES };
        self.screen = Screen::Work { text, frames, work };
    }

    /// One frame of timed messages.
    pub fn tick(&mut self, backend: &mut dyn Backend) {
        let Screen::Work { text, frames, work } = self.screen.clone() else {
            return;
        };
        if frames > 1 {
            self.screen = Screen::Work {
                text,
                frames: frames - 1,
                work,
            };
            return;
        }
        match work {
            Work::Save(slot) => self.finish_save(text, slot, backend),
            Work::Load(slot) => match backend.load(slot) {
                Some(data) => {
                    self.last_slot = Some(slot);
                    self.sound(Sound::Loaded);
                    self.events.push(Event::Loaded {
                        slot,
                        data: Box::new(data),
                    });
                    self.close_dialog();
                }
                None => self.fail(message::FAILED_LOAD),
            },
            Work::Delete(slot) => {
                if backend.delete(slot) {
                    self.slots = backend.slots();
                    self.revision += 1;
                    self.close_dialog();
                } else {
                    self.fail(message::FAILED_DELETE);
                }
            }
            Work::Leave(Leave::WorldMap) => {
                self.events.push(Event::JumpToWorldMap);
                self.screen = Screen::Done;
            }
            Work::Leave(Leave::Title) => {
                self.events.push(Event::ReturnToTitle);
                self.screen = Screen::Done;
            }
        }
    }

    /// The "Deleting previous data" message of an overwrite is followed by
    /// the "Saving data" one before the write (screens 9 -> 0xe).
    fn finish_save(&mut self, shown: u32, slot: usize, backend: &mut dyn Backend) {
        if shown == message::DELETING_PREVIOUS {
            self.screen = Screen::Work {
                text: message::SAVING,
                frames: WORK_FRAMES,
                work: Work::Save(slot),
            };
            return;
        }
        let data = backend.capture();
        if backend.save(slot, &data) {
            self.slots = backend.slots();
            self.revision += 1;
            self.last_slot = Some(slot);
            self.sound(Sound::Saved);
            self.events.push(Event::Saved { slot });
            self.close_dialog();
        } else {
            self.fail(message::FAILED_SAVE);
        }
    }

    fn fail(&mut self, text: u32) {
        self.sound(Sound::Error);
        self.screen = Screen::Notice { text };
    }
}

/// The top menu: its rows (label, help) and the cursor.
pub type TopView = (Vec<(u32, u32)>, usize);

/// A modal window over the list or the top menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialog {
    /// A question with No (row 0) and Yes (row 1).
    Ask { message: u32, cursor: usize },
    /// A message while an operation runs.
    Info { message: u32 },
    /// An error with an OK row.
    Notice { message: u32 },
}

/// The screen as a description for the drawing code.
pub struct View<'a> {
    pub menu: &'a Menu,
    /// Top menu rows with the cursor.
    pub top: Option<TopView>,
    pub list: Option<Purpose>,
    pub dialog: Option<Dialog>,
}

impl<'a> View<'a> {
    fn empty(menu: &'a Menu) -> Self {
        Self {
            menu,
            top: None,
            list: None,
            dialog: None,
        }
    }
}
