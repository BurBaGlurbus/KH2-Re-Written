//! The title screen (overlay task FUN_1402b4590, menu frame FUN_1402b35a0,
//! leave FUN_1402b3c10, cursor layout FUN_1402b4480 / FUN_1402b3d20): the
//! main layout plays the start fade, intro and idle scenes of title.2ld; once
//! idle, a cursor layout shows the rows. Decisions hand off to the New Game
//! dialog, the file menu, the Theater or the collection launcher.
use data::menu_layout::{Layout, LayoutTask};

/// Logical pad bits read by the title (pad mode 7, FUN_14039c720).
pub mod bits {
    pub const DECIDE: u64 = 0x4;
    pub const CANCEL: u64 = 0x8;
    pub const UP: u64 = 0x10;
    pub const DOWN: u64 = 0x20;
    pub const START: u64 = 0x400;
}

pub const SCENE_BOOT: usize = 8;
pub const SCENE_START: usize = 17;
pub const SCENE_INTRO: [usize; 2] = [12, 13];
pub const SCENE_IDLE: usize = 14;
pub const SCENE_EXIT: [usize; 2] = [15, 16];
/// The presses that skip to the rows: Decide (Enter, left click, the pad's
/// Cross / A, or Circle with the Japanese confirm), Start (M) and Back
/// (Space, Backspace). [rewrite design: the exe skips only the intro, and
/// only on Decide or Start]
pub const SKIP: u64 = bits::DECIDE | bits::START | bits::CANCEL;
/// Cursor scenes per row: 3-row (0x1405b8620) and 4-row (0x1405b8624).
pub const CURSOR_SCENES: [&[usize]; 2] = [&[0, 1, 18], &[2, 3, 4, 19]];
/// Frames without decide/up/down before the attract demo.
pub const IDLE_LIMIT: f32 = 5100.;
/// FUN_1402eb740 requests and their se000 sounds: 7 cursor (#1), 8
/// decide (#2), 0xe New Game start (#21).
pub const SOUND_CURSOR: u32 = 1;
pub const SOUND_DECIDE: u32 = 2;
pub const SOUND_NEW_GAME: u32 = 21;
/// BGM fade-out (FUN_1405373e0(0x2d0)) and screen fade (0x3c).
pub const BGM_FADE: u32 = 720;
pub const SCREEN_FADE: u32 = 0x3c;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// The sandbox title's Sandbox row [rewrite design]: leaves like New
    /// Game, for the sandbox's world map.
    Continue,
    NewGame,
    Load,
    Theater,
    Demo,
    Back,
}

/// Sub-state DAT_140b1d5ec.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Menu,
    NewGameDialog,
    Theater,
    Back,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// se000 sound number.
    Sound(u32),
    /// Start `vagstream/Title.win32.scd` unless a stream already plays.
    StartBgm,
    /// Fade the BGM out (FUN_1405373e0 units).
    FadeBgm(u32),
    /// Screen fade to black over n (FUN_140156ce0).
    FadeOut(u32),
    /// The file menu (menu 3) opens over the title.
    OpenFileMenu,
    /// The Mods screen opens over the title [rewrite design].
    OpenMods,
    /// The Cutscenes screen opens over the title [rewrite design].
    OpenCutscenes,
    /// A code mod's row was decided: its menu holds the title (host API
    /// 1.5) [rewrite design].
    OpenModRow,
    /// The title has decided; play out and hand off.
    Leave(Action),
}

pub struct Title {
    pub main: LayoutTask,
    pub cursor_layout: Option<LayoutTask>,
    pub cursor: usize,
    pub prev_cursor: Option<usize>,
    /// Theater unlocked (DAT_140b0d54d): 4 rows.
    pub theater: bool,
    pub action: Option<Action>,
    pub state: State,
    pub timer: f32,
    pub leaving: bool,
    /// The sandbox's title: New Game, Load, Sandbox, Theater and Mods on
    /// the four-row layout (`theater` set) and a fifth row under it
    /// (`continue_row`) [rewrite design].
    pub continue_only: bool,
    /// The sandbox title has a code mod's row after LOAD (host API 1.5,
    /// `continue_row::mod_word`) [rewrite design].
    pub mod_row: bool,
}

/// Whether this frame's presses (`trig`) skip the title's opening on
/// `scene` straight to its rows: the boot splash (Disney, Square Enix,
/// copyright), the start fade and the intro all skip on any confirm press.
/// The exe skips the intro alone, on Decide or Start (FUN_1402b35a0); the
/// splash and the fade are skipped too here, and Back counts, so Space
/// works as well as Enter. [rewrite design]
pub fn skips_to_rows(scene: usize, trig: u64) -> bool {
    let opening = scene == SCENE_BOOT || scene == SCENE_START || SCENE_INTRO.contains(&scene);
    opening && trig & SKIP != 0
}

/// What a row does when it is decided.
#[derive(Clone, Copy)]
enum Row {
    Go(Action),
    /// The Mods screen opens over the rows; the title stays.
    Mods,
    /// The Cutscenes screen opens over the rows; the title stays.
    Cutscenes,
    /// A code mod's menu opens over the rows; the title stays.
    FromMod,
}

impl Title {
    /// Task start (FUN_1402b4590): the main layout on the start scene (or
    /// the boot splash on a process's first title) with the intro queued.
    pub fn new(layout: &Layout, first_boot: bool, theater: bool) -> Self {
        let mut main = LayoutTask::new(layout, if first_boot { SCENE_BOOT } else { SCENE_START });
        main.next = Some(SCENE_INTRO[theater as usize]);
        Self {
            main,
            cursor_layout: None,
            cursor: 0,
            prev_cursor: None,
            theater,
            action: None,
            state: State::Menu,
            timer: 0.,
            leaving: false,
            continue_only: false,
            mod_row: false,
        }
    }

    pub fn count(&self) -> usize {
        if self.continue_only {
            return continue_row::ROWS + self.mod_row as usize;
        }
        3 + self.theater as usize
    }

    fn cursor_scene(&self) -> usize {
        // (The sandbox title's fifth row is lit by the fourth row's scene
        // drawn a row lower, `continue_row::shifted`.)
        let rows = CURSOR_SCENES[self.theater as usize];
        rows[self.cursor.min(rows.len() - 1)]
    }

    /// FUN_1402b4480: the row layout on the cursor's scene.
    fn create_cursor_layout(&mut self, layout: &Layout) {
        let mut task = LayoutTask::new(layout, self.cursor_scene());
        task.next = None;
        self.cursor_layout = Some(task);
    }

    /// One title-task frame with this frame's new presses (`trig`).
    pub fn frame(&mut self, layout: &Layout, trig: u64, step: f32) -> Vec<Event> {
        let mut events = Vec::new();
        if self.leaving {
            return events;
        }
        match self.state {
            State::Menu => {
                if self.menu_frame(layout, trig, step, &mut events) {
                    self.leaving = true;
                } else if self.main.scene == SCENE_IDLE
                    && self.prev_cursor != Some(self.cursor)
                    && self.cursor_layout.is_some()
                {
                    let scene = self.cursor_scene();
                    if let Some(c) = self.cursor_layout.as_mut() {
                        c.set_scene(scene, None);
                    }
                }
            }
            // The dialog / Theater / Back hand-offs are driven by the caller.
            State::NewGameDialog | State::Theater | State::Back => {}
        }
        events
    }

    /// FUN_1402b35a0; true when the title leaves.
    fn menu_frame(&mut self, layout: &Layout, trig: u64, step: f32, ev: &mut Vec<Event>) -> bool {
        if trig & 0x34 == 0 {
            self.timer += step;
            if self.timer as i32 >= IDLE_LIMIT as i32 {
                self.timer = IDLE_LIMIT;
            }
        } else {
            self.timer = 0.;
        }
        if self.cursor_layout.is_none() {
            let intro = SCENE_INTRO.contains(&self.main.scene);
            if !self.main.just_switched {
                if skips_to_rows(self.main.scene, trig) {
                    // The boot splash and the start fade come before the
                    // intro, which starts the music.
                    if !intro {
                        ev.push(Event::StartBgm);
                    }
                    self.main.set_scene(SCENE_IDLE, None);
                    self.create_cursor_layout(layout);
                }
            } else if !intro {
                self.create_cursor_layout(layout);
                self.main.next = None;
            } else {
                self.main.next = Some(SCENE_IDLE);
                ev.push(Event::StartBgm);
            }
            return false;
        }
        self.prev_cursor = Some(self.cursor);
        let count = self.count();
        let mut leave = false;
        if trig & bits::UP != 0 {
            self.cursor = if self.cursor == 0 {
                count - 1
            } else {
                self.cursor - 1
            };
        } else if trig & bits::DOWN != 0 {
            self.cursor = if self.cursor + 1 >= count {
                0
            } else {
                self.cursor + 1
            };
        } else if trig & bits::DECIDE != 0 {
            use Row::Go;
            let rows: &[Row] = if self.continue_only && self.mod_row {
                &[
                    Go(Action::NewGame),
                    Go(Action::Load),
                    Row::FromMod,
                    Go(Action::Continue),
                    Row::Cutscenes,
                    Row::Mods,
                ]
            } else if self.continue_only {
                &[
                    Go(Action::NewGame),
                    Go(Action::Load),
                    Go(Action::Continue),
                    Row::Cutscenes,
                    Row::Mods,
                ]
            } else if self.theater {
                &[
                    Go(Action::NewGame),
                    Go(Action::Load),
                    Go(Action::Theater),
                    Go(Action::Back),
                ]
            } else {
                &[Go(Action::NewGame), Go(Action::Load), Go(Action::Back)]
            };
            match rows[self.cursor] {
                Row::Mods => {
                    ev.push(Event::Sound(SOUND_DECIDE));
                    ev.push(Event::OpenMods);
                }
                Row::Cutscenes => {
                    ev.push(Event::Sound(SOUND_DECIDE));
                    ev.push(Event::OpenCutscenes);
                }
                Row::FromMod => {
                    ev.push(Event::Sound(SOUND_DECIDE));
                    ev.push(Event::OpenModRow);
                }
                Go(action) => {
                    self.action = Some(action);
                    match action {
                        // Straight out, as a confirmed New Game leaves.
                        Action::Continue => {
                            ev.push(Event::Sound(SOUND_DECIDE));
                            leave = true;
                        }
                        Action::NewGame => {
                            self.state = State::NewGameDialog;
                            ev.push(Event::Sound(SOUND_DECIDE));
                        }
                        Action::Load => ev.push(Event::OpenFileMenu),
                        Action::Theater => {
                            self.state = State::Theater;
                            ev.push(Event::Sound(SOUND_DECIDE));
                        }
                        Action::Back => {
                            ev.push(Event::FadeBgm(BGM_FADE));
                            self.state = State::Back;
                            ev.push(Event::FadeOut(SCREEN_FADE));
                            ev.push(Event::Sound(SOUND_DECIDE));
                        }
                        Action::Demo => {}
                    }
                }
            }
        } else if self.timer as i32 >= IDLE_LIMIT as i32 {
            self.action = Some(Action::Demo);
            leave = true;
        }
        if self.prev_cursor != Some(self.cursor) {
            ev.push(Event::Sound(SOUND_CURSOR));
            let scene = self.cursor_scene();
            if let Some(c) = self.cursor_layout.as_mut() {
                c.set_scene(scene, None);
            }
        }
        if leave {
            self.leave(ev);
        }
        leave
    }

    /// FUN_1402b3c10: the rows go; the main layout plays its exit scene
    /// (none for Load; the demo fades out instead) and the BGM fades.
    pub fn leave(&mut self, ev: &mut Vec<Event>) {
        if let Some(c) = self.cursor_layout.as_mut() {
            c.kill();
        }
        match self.action {
            Some(Action::Load) => self.main.kill(),
            Some(Action::Demo) => ev.push(Event::FadeOut(SCREEN_FADE)),
            _ => self.main.set_scene(SCENE_EXIT[self.theater as usize], None),
        }
        ev.push(Event::FadeBgm(BGM_FADE));
        if self.action == Some(Action::NewGame) {
            ev.push(Event::Sound(SOUND_NEW_GAME));
        }
        if let Some(a) = self.action {
            ev.push(Event::Leave(a));
        }
        self.leaving = true;
    }

    /// The New Game dialog's result (FUN_1402b7420): confirmed leaves with
    /// the exit scene; cancelled returns to the menu with the timer reset.
    pub fn new_game_result(&mut self, confirmed: bool) -> Vec<Event> {
        let mut ev = Vec::new();
        if confirmed {
            self.action = Some(Action::NewGame);
            self.leave(&mut ev);
        } else {
            self.state = State::Menu;
            self.timer = 0.;
        }
        ev
    }

    /// Advances both layout tasks one frame (their own tasks).
    pub fn update_layouts(&mut self, layout: &Layout, step: f32) {
        self.main.update(layout, step);
        if let Some(c) = self.cursor_layout.as_mut() {
            c.update(layout, step);
        }
    }
}

/// The sandbox title's Load, Sandbox, Theater and Mods rows [rewrite
/// design]:
/// title.2ld has no such labels, so they are set from the letters of its
/// own row labels, in image 8's texels: the `(left, right)` columns of each
/// letter, the label band it is cut from and its scale (the U, S and X come
/// from the smaller SQUARE ENIX line, scaled to the rows' cap height). The
/// sandbox title is the four-row (Theater) title: NEW GAME and LOAD stay,
/// SANDBOX takes THEATER's place and THEATER takes BACK's, so the
/// layout's own cursor scenes light them; MODS is a fifth row, BACK's label
/// drawn one row step lower and lit by BACK's cursor scene drawn as low
/// (`shifted`).
pub mod continue_row {
    use data::sprite_sequence::Quad;

    /// The sandbox title's rows: New Game, Load, Sandbox, Theater, Mods.
    pub const ROWS: usize = 5;
    /// The image the rows are drawn from (title.2ld image 8).
    pub const IMAGE: usize = 8;

    /// The title's device sheet contains both the credit and the rows.
    /// Keep their left inset, moving the right-hand decoration separately.
    /// Only the thin strip between the two ends grows with the window.
    pub fn fit_to_view(quads: &mut Vec<Quad>, view_width: f32) {
        // The settings hint is a single sprite. The shortcut stays active.
        quads.retain(|q| q.uv != [3, 232, 256, 254]);
        let extra = (view_width - crate::overlay::WIDE_WIDTH) * 0.5;
        if extra <= 0. {
            return;
        }
        for q in quads {
            let strip = q.uv == [3, 160, 5, 185];
            let right = q.corners.iter().map(|c| c[0]).sum::<f32>() / 4. > 256.;
            for c in &mut q.corners {
                let anchor_right = if strip { c[0] > 256. } else { right };
                c[0] += if anchor_right { extra } else { -extra };
            }
        }
    }
    /// The LOAD label's texel band (the sandbox title keeps it as it is).
    pub const LOAD_UV: [i32; 4] = [0, 57, 255, 77];
    /// The THEATER label's texel band: the quads that draw it become
    /// SANDBOX. Its letters stand in it as NEW GAME's stand in theirs
    /// (T1373: measured on the title, its T and R lined up with NEW
    /// GAME's and LOAD's letters only from this band, not from 81).
    pub const THEATER_UV: [i32; 4] = [0, 80, 255, 100];
    /// The BACK label's texel band: the quads that draw it become
    /// THEATER, and MODS a row lower.
    pub const BACK_UV: [i32; 4] = [0, 133, 255, 153];
    /// A label band of image 8: top and bottom texel rows, and the scale
    /// that brings its letters to the rows' cap height.
    type Band = (i32, i32, f32);
    /// A letter: left and right texel columns, its band, and a widening.
    type Letter = (i32, i32, Band, f32);
    const ROW: Band = (33, 53, 1.);
    const LOAD: Band = (57, 77, 1.);
    const THEATER: Band = (80, 100, 1.);
    const BACK: Band = (133, 153, 1.);
    /// SQUARE ENIX: letters 12.25 texels tall against the rows' 14.
    const SMALL: Band = (114, 127, 14. / 12.25);
    /// Where a row's letters start in its band, and the gap between them.
    const START: f32 = 3.25;
    const GAP: f32 = 5.5;
    /// Top of a row letter in its band (37.75 - 33).
    const CAP_TOP: f32 = 4.75;
    /// Top of a SQUARE ENIX letter in its band (114.5 - 114).
    const SMALL_TOP: f32 = 0.5;

    /// MODS: the M of NEW GAME, the O and D of LOAD, the S of SQUARE ENIX.
    #[rustfmt::skip]
    const MODS: [Letter; 4] = [
        (107, 123, ROW, 1.),    // M
        (19, 32, LOAD, 1.),     // O
        (55, 68, LOAD, 1.),     // D
        (2, 10, SMALL, 1.3),    // S
    ];

    /// THEATER: the THEATER label itself, its whole band in BACK's place.
    /// The row read CUTSCENES until burba renamed it on 2026-12-16
    /// (T1344); it opens the same Cutscenes screen.
    const THEATER_ROW: [Letter; 1] = [(0, 255, THEATER, 1.)];

    /// SANDBOX: the S and X of the small line, the A, D and O of LOAD, the
    /// N of NEW GAME, the B of BACK. The small line's letters are widened
    /// to the rows' stroke and letter widths.
    #[rustfmt::skip]
    const SANDBOX: [Letter; 7] = [
        (2, 10, SMALL, 1.3),    // S
        (37, 50, LOAD, 1.),     // A
        (3, 16, ROW, 1.),       // N
        (55, 68, LOAD, 1.),     // D
        (3, 16, BACK, 1.),      // B
        (19, 32, LOAD, 1.),     // O
        (101, 111, SMALL, 1.15), // X
    ];

    /// DEVELOPED BY: letters 7.75 texels tall against the rows' 14.
    const TINY: Band = (103, 112, 14. / 7.75);

    /// Every capital the title's labels hold, for a code mod's row (host
    /// API 1.5): a row label's letter where one has it, else the SQUARE
    /// ENIX line's, else DEVELOPED BY's, brought to the rows' cap height
    /// and stroke. F, J and Z are in none of them. [rewrite design:
    /// title.2ld has no row for a mod]
    #[rustfmt::skip]
    const ALPHABET: [(char, Letter); 23] = [
        ('A', (37, 50, LOAD, 1.)),
        ('B', (3, 16, BACK, 1.)),
        ('C', (21, 34, BACK, 1.)),
        ('D', (55, 68, LOAD, 1.)),
        ('E', (21, 33, ROW, 1.)),
        ('G', (70, 84, ROW, 1.)),
        ('H', (20, 34, THEATER, 1.)),
        ('I', (97, 99, SMALL, 1.3)),
        ('K', (56, 70, BACK, 1.)),
        ('L', (3, 14, LOAD, 1.)),
        ('M', (107, 123, ROW, 1.)),
        ('N', (3, 16, ROW, 1.)),
        ('O', (19, 32, LOAD, 1.)),
        ('P', (45, 51, TINY, 1.1)),
        ('Q', (13, 23, SMALL, 1.15)),
        ('R', (106, 119, THEATER, 1.)),
        ('S', (2, 10, SMALL, 1.3)),
        ('T', (2, 15, THEATER, 1.)),
        ('U', (25, 34, SMALL, 1.3)),
        ('V', (16, 23, TINY, 1.)),
        ('W', (38, 55, ROW, 1.)),
        ('X', (101, 111, SMALL, 1.15)),
        ('Y', (77, 84, TINY, 1.)),
    ];
    /// A space between words: NEW GAME's, less the gap a letter keeps.
    const SPACE: f32 = 10.75;
    /// The most characters a mod's row may have (MULTIPLAYER is 11).
    pub const MOD_LABEL_CHARS: usize = 14;

    /// A code mod's row label in the title's letters: the capitals the
    /// labels hold (lower case is taken as upper) and spaces, up to
    /// `MOD_LABEL_CHARS`; None for any other.
    pub fn mod_word(label: &str) -> Option<Vec<Letter>> {
        let label = label.trim();
        if label.is_empty() || label.chars().count() > MOD_LABEL_CHARS {
            return None;
        }
        label
            .chars()
            .map(|c| {
                if c == ' ' {
                    return Some((0, 0, ROW, 0.));
                }
                let c = c.to_ascii_uppercase();
                ALPHABET.iter().find(|(l, _)| *l == c).map(|(_, l)| *l)
            })
            .collect()
    }

    /// What a row's label reads as: its own, a whole label band of image
    /// 8, or letters.
    #[derive(Clone, Debug, PartialEq)]
    pub enum Word {
        Keep,
        Whole(Letter),
        Letters(Vec<Letter>),
    }

    /// `word` in place of one label quad (same colours and blend; its left
    /// edge and band top are the label's). A letter of no width is a space.
    fn spell(label: &Quad, word: &[Letter]) -> Vec<Quad> {
        let x0 = label.corners[0][0];
        let y0 = label.corners[0][1];
        let mut x = x0 + START;
        let mut out = Vec::with_capacity(word.len());
        for &(left, right, (top, bottom, scale), widen) in word {
            if right == left {
                x += SPACE;
                continue;
            }
            let w = (right - left) as f32 * scale * widen;
            let h = (bottom - top) as f32 * scale;
            let y = if scale == 1. {
                y0
            } else {
                y0 + CAP_TOP - SMALL_TOP * scale
            };
            let (l, r, t, b) = (x, x + w, y, y + h);
            out.push(Quad {
                corners: [[l, t], [r, t], [l, b], [r, b]],
                uv: [left, top, right, bottom],
                colors: label.colors,
                blend: label.blend,
            });
            x = r + GAP;
        }
        out
    }

    /// The NEW GAME label's texel band.
    pub const NEW_GAME_UV: [i32; 4] = [0, 33, 255, 53];
    /// How much higher the rows start than the layout's four, and how
    /// much closer they stand, in layout units: five rows fit between the
    /// SQUARE ENIX credit and the bottom of the screen; six (with a code
    /// mod's row) stand closer still, the last where the fifth was, and
    /// the credit rises over them (`lift_credit`).
    fn packing(rows: usize) -> (f32, f32) {
        if rows > ROWS { (24.5, 4.5) } else { (11., 2.) }
    }
    /// How far the credit rises over six rows, in layout units.
    const CREDIT_LIFT: f32 = 16.;

    /// Where the cursor layout's rows lie: the first row's top and the step
    /// from one row to the next, read off its labels.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Rows {
        pub first: f32,
        pub step: f32,
    }

    fn top(q: &Quad) -> f32 {
        q.corners.iter().map(|c| c[1]).fold(f32::MAX, f32::min)
    }

    impl Rows {
        /// From the cursor layout's image-8 quads: the NEW GAME and BACK
        /// labels (the lower copy, where the lit row draws two).
        pub fn measure(quads: &[Quad]) -> Option<Self> {
            let y = |uv| {
                quads
                    .iter()
                    .filter(|q| q.uv == uv)
                    .map(top)
                    .reduce(f32::max)
            };
            let (first, back) = (y(NEW_GAME_UV)?, y(BACK_UV)?);
            let step = (back - first) / 3.;
            (step > 0.).then_some(Self { first, step })
        }

        /// The layout row (0..4) a quad of the cursor layout belongs to.
        fn row_of(&self, q: &Quad) -> Option<usize> {
            let t = top(q);
            if t < self.first - self.step * 0.5 {
                return None;
            }
            let i = ((t - self.first) / self.step).round();
            (0. ..4.).contains(&i).then_some(i as usize)
        }

        /// One batch of the cursor layout as the sandbox title draws it,
        /// with the cursor on `cursor` (0..5): the labels respelled, the
        /// fifth row made from the layout's own rows, and the five rows
        /// packed to fit.
        pub fn compose(&self, quads: &mut Vec<Quad>, cursor: usize) {
            self.compose_rows(quads, cursor, &words(None));
        }

        /// `compose` for any rows (`words`, one a row): each row is a
        /// layout row's pieces moved to it. The layout lights one of its
        /// four rows (the cursor's, or its last for a cursor past them):
        /// its pieces make the cursor's row; a dim row is its own layout
        /// row where that one is dim, else a copy of a dim one.
        pub fn compose_rows(&self, quads: &mut Vec<Quad>, cursor: usize, words: &[Word]) {
            let lit = cursor.min(3);
            let dim = if lit == 3 { 2 } else { 3 };
            let (lift, squeeze) = packing(words.len());
            let mut out = Vec::with_capacity(quads.len() * 2);
            for (i, word) in words.iter().enumerate() {
                let source = if i == cursor {
                    lit
                } else if i <= 3 && i != lit {
                    i
                } else {
                    dim
                };
                let dy = self.step * (i as f32 - source as f32) - lift - squeeze * i as f32;
                for q in quads.iter().filter(|q| self.row_of(q) == Some(source)) {
                    let mut q = *q;
                    shifted(std::slice::from_mut(&mut q), dy);
                    out.extend(respell(q, word));
                }
            }
            out.extend(quads.iter().filter(|q| self.row_of(q).is_none()).copied());
            *quads = out;
        }
    }

    /// The rows' words: NEW GAME and LOAD as they are, a code mod's row
    /// (`label`, from `mod_word`) after them, then SANDBOX, THEATER and
    /// MODS.
    pub fn words(label: Option<&[Letter]>) -> Vec<Word> {
        let mut w = vec![Word::Keep, Word::Keep];
        if let Some(l) = label {
            w.push(Word::Letters(l.to_vec()));
        }
        w.push(Word::Letters(SANDBOX.to_vec()));
        w.push(Word::Whole(THEATER_ROW[0]));
        w.push(Word::Letters(MODS.to_vec()));
        w
    }

    /// A label quad (any row label's band) read as `word`; any other quad
    /// as it is. Every label band holds its letters the same way, so a
    /// word takes the label's place as it stands (T1373: a texel's shift
    /// for THEATER's band left its rows a texel low).
    fn respell(q: Quad, word: &Word) -> Vec<Quad> {
        if ![THEATER_UV, BACK_UV, NEW_GAME_UV, LOAD_UV].contains(&q.uv) {
            return vec![q];
        }
        match word {
            Word::Keep => vec![q],
            &Word::Whole((left, right, (top, bottom, _), _)) => vec![Quad {
                uv: [left, top, right, bottom],
                ..q
            }],
            Word::Letters(w) => spell(&q, w),
        }
    }

    /// The main layout's image-8 pieces of the DEVELOPED BY / SQUARE
    /// ENIX credit (its letters and the line under it), raised over six
    /// rows.
    pub fn lift_credit(quads: &mut [Quad], rows: usize) {
        if rows <= ROWS {
            return;
        }
        for q in quads.iter_mut().filter(|q| (100..130).contains(&q.uv[1])) {
            shifted(std::slice::from_mut(q), -CREDIT_LIFT);
        }
    }

    /// `quads` moved down by `step`.
    pub fn shifted(quads: &mut [Quad], step: f32) {
        for q in quads {
            for c in &mut q.corners {
                c[1] += step;
            }
        }
    }

    /// One batch of image 8 as the sandbox title draws it: THEATER reads
    /// SANDBOX and BACK reads THEATER, or MODS when `fifth`.
    pub fn apply(quads: &mut Vec<Quad>, fifth: bool) {
        let mut out = Vec::with_capacity(quads.len() + 24);
        for q in quads.drain(..) {
            let word = if q.uv == BACK_UV && fifth {
                Word::Letters(MODS.to_vec())
            } else if q.uv == BACK_UV {
                Word::Whole(THEATER_ROW[0])
            } else if q.uv == THEATER_UV {
                Word::Letters(SANDBOX.to_vec())
            } else {
                out.push(q);
                continue;
            };
            out.extend(respell(q, &word));
        }
        *quads = out;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A code mod's row (host API 1.5) is spelled from the title's own
    /// letters and stands third of six, after LOAD, for every cursor; a
    /// label with a letter the title lacks has no row.
    #[test]
    fn a_mod_row_stands_after_load() {
        use continue_row::*;
        use data::sprite_sequence::Quad;
        let word = mod_word("Multiplayer").expect("MULTIPLAYER is spelled");
        assert_eq!(word.len(), 11);
        assert!(mod_word("FIZZ").is_none() && mod_word("").is_none());
        let label = |uv, y: f32| Quad {
            uv,
            corners: [[0., y], [255., y], [0., y + 20.], [255., y + 20.]],
            colors: [[1.; 4]; 4],
            blend: 0,
        };
        let rows = Rows {
            first: 100.,
            step: 28.,
        };
        let layout: Vec<Quad> = [NEW_GAME_UV, LOAD_UV, THEATER_UV, BACK_UV]
            .iter()
            .enumerate()
            .map(|(i, &uv)| label(uv, 100. + 28. * i as f32))
            .collect();
        let words = words(Some(&word));
        for cursor in 0..6 {
            let mut q = layout.clone();
            rows.compose_rows(&mut q, cursor, &words);
            // NEW GAME, LOAD, 11 letters, SANDBOX's 7, THEATER, MODS' 4.
            assert_eq!(q.len(), 1 + 1 + 11 + 7 + 1 + 4, "cursor {cursor}");
            let tops: Vec<f32> = q.iter().map(|q| q.corners[0][1]).collect();
            assert_eq!(tops[0], 100. - 24.5);
            assert_eq!(tops[1], 100. + 28. - 24.5 - 4.5);
            // The mod's row is a row step (less the squeeze) under LOAD:
            // its letters stand in that row (shorter ones a little lower),
            // above SANDBOX's.
            let row = 100. + 56. - 24.5 - 9.;
            assert!(
                tops[2..13]
                    .iter()
                    .all(|&t| (row - 0.5..row + 6.).contains(&t))
                    && tops[13] > row + 20.,
                "cursor {cursor}: {:?}",
                &tops[2..13]
            );
            assert_eq!(q[2].uv, [107, 33, 123, 53], "M of NEW GAME");
            // THEATER's T and R are cut from its label's own band, so they
            // stand level with the M (T1373).
            assert_eq!(q[5].uv, [2, 80, 15, 100], "T of THEATER");
            assert!(tops[5] == tops[2] && tops[12] == tops[2], "{tops:?}");
        }
    }

    #[test]
    fn wide_rows_keep_labels_and_credit_left_and_extend_the_strip() {
        use crate::overlay::WIDE_WIDTH;
        use data::sprite_sequence::Quad;
        let sprite = |uv, l, r| Quad {
            uv,
            corners: [[l, 0.], [r, 0.], [l, 20.], [r, 20.]],
            colors: [[1.; 4]; 4],
            blend: 0,
        };
        let mut rows = vec![
            sprite([3, 232, 256, 254], 344., 597.),
            sprite([0, 113, 170, 128], -61., 109.),
            sprite([3, 160, 5, 185], -47., 522.),
            sprite([19, 57, 32, 77], 48., 61.),
            sprite([128, 159, 255, 174], 461., 588.),
        ];
        let original = rows.clone();
        continue_row::fit_to_view(&mut rows, WIDE_WIDTH);
        assert_eq!(rows, original[1..]);
        continue_row::fit_to_view(&mut rows, WIDE_WIDTH + 256.);
        for (row, (l, r)) in
            rows.iter()
                .zip([(-189., -19.), (-175., 650.), (-80., -67.), (589., 716.)])
        {
            assert_eq!((row.corners[0][0], row.corners[1][0]), (l, r));
        }
    }

    /// Any confirm press (Decide, Start or Back) skips the boot splash, the
    /// start fade and the intro to the rows; nothing else does, and once
    /// the rows are up (the idle scene) a press is the rows' own.
    #[test]
    fn confirm_skips_the_opening() {
        for scene in [SCENE_BOOT, SCENE_START, SCENE_INTRO[0], SCENE_INTRO[1]] {
            for press in [bits::DECIDE, bits::START, bits::CANCEL] {
                assert!(
                    skips_to_rows(scene, press),
                    "scene {scene}, press {press:#x}"
                );
            }
            assert!(!skips_to_rows(scene, 0));
            assert!(!skips_to_rows(scene, bits::UP | bits::DOWN));
        }
        assert!(!skips_to_rows(SCENE_IDLE, bits::DECIDE));
        assert!(!skips_to_rows(SCENE_EXIT[0], bits::DECIDE));
    }
}
