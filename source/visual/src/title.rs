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
    /// The sandbox's title: New Game, Sandbox, Cutscenes and Mods on the
    /// four-row layout (`theater` set) [rewrite design].
    pub continue_only: bool,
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
        }
    }

    pub fn count(&self) -> usize {
        if self.continue_only {
            return continue_row::ROWS;
        }
        3 + self.theater as usize
    }

    fn cursor_scene(&self) -> usize {
        CURSOR_SCENES[self.theater as usize][self.cursor]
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
                    && let Some(c) = self.cursor_layout.as_mut()
                {
                    c.set_scene(CURSOR_SCENES[self.theater as usize][self.cursor], None);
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
            let rows: &[Row] = if self.continue_only {
                &[
                    Go(Action::NewGame),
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

/// The sandbox title's Sandbox, Cutscenes and Mods rows [rewrite design]:
/// title.2ld has no such labels, so they are set from the letters of its
/// own row labels, in image 8's texels: the `(left, right)` columns of each
/// letter, the label band it is cut from and its scale (the U, S and X come
/// from the smaller SQUARE ENIX line, scaled to the rows' cap height). The
/// sandbox title is the four-row (Theater) title: NEW GAME stays, SANDBOX
/// takes LOAD's place, CUTSCENES takes THEATER's and MODS takes BACK's, so
/// the layout's own four cursor scenes light them.
pub mod continue_row {
    use data::sprite_sequence::Quad;

    /// The sandbox title's rows: New Game, Sandbox, Cutscenes, Mods.
    pub const ROWS: usize = 4;
    /// The image the rows are drawn from (title.2ld image 8).
    pub const IMAGE: usize = 8;
    /// The LOAD label's texel band: the quads that draw it become SANDBOX.
    pub const LOAD_UV: [i32; 4] = [0, 57, 255, 77];
    /// The THEATER label's texel band: the quads that draw it become
    /// CUTSCENES. Its band starts a texel above its letters' (81), where
    /// the other labels' bands start at their letters' band.
    pub const THEATER_UV: [i32; 4] = [0, 80, 255, 100];
    /// The BACK label's texel band: the quads that draw it become MODS.
    pub const BACK_UV: [i32; 4] = [0, 133, 255, 153];
    /// A label band of image 8: top and bottom texel rows, and the scale
    /// that brings its letters to the rows' cap height.
    type Band = (i32, i32, f32);
    /// A letter: left and right texel columns, its band, and a widening.
    type Letter = (i32, i32, Band, f32);
    const ROW: Band = (33, 53, 1.);
    const LOAD: Band = (57, 77, 1.);
    const THEATER: Band = (81, 101, 1.);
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

    /// CUTSCENES: the C of BACK, the U, S of the small line, the T of
    /// THEATER, the E and N of NEW GAME.
    #[rustfmt::skip]
    const CUTSCENES: [Letter; 9] = [
        (39, 52, BACK, 1.),     // C
        (25, 34, SMALL, 1.2),   // U
        (2, 15, THEATER, 1.),   // T
        (2, 10, SMALL, 1.3),    // S
        (39, 52, BACK, 1.),     // C
        (21, 33, ROW, 1.),      // E
        (3, 16, ROW, 1.),       // N
        (21, 33, ROW, 1.),      // E
        (2, 10, SMALL, 1.3),    // S
    ];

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

    /// `word` in place of one label quad (same colours and blend; its left
    /// edge and band top are the label's).
    fn spell(label: &Quad, word: &[Letter]) -> Vec<Quad> {
        let x0 = label.corners[0][0];
        let y0 = label.corners[0][1];
        let mut x = x0 + START;
        let mut out = Vec::with_capacity(word.len());
        for &(left, right, (top, bottom, scale), widen) in word {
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

    /// One batch of image 8 as the sandbox title draws it.
    pub fn apply(quads: &mut Vec<Quad>) {
        let mut out = Vec::with_capacity(quads.len() + 12);
        for q in quads.drain(..) {
            if q.uv == BACK_UV {
                out.extend(spell(&q, &MODS));
            } else if q.uv == LOAD_UV {
                out.extend(spell(&q, &SANDBOX));
            } else if q.uv == THEATER_UV {
                let mut band = q;
                for c in &mut band.corners {
                    c[1] += 1.;
                }
                out.extend(spell(&band, &CUTSCENES));
            } else {
                out.push(q);
            }
        }
        *quads = out;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
