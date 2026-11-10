//! The title's Theater (FUN_1402b9a20 and its helpers): the chapter list,
//! each chapter's scene list with "Play all" first, locked rows as "?????",
//! the chapter picture behind them, and the list's pad rules and sounds.
//! Drawn on `menu/eventviewer.2ld` (seq 0 the chapter pictures, seq 1 the
//! UI) and the system font.
//!
//! Not built: the panel's slide out when leaving (groups 14/15), the voice
//! toggle (JP builds only).
use crate::field_command_menu::{self, Font};
use data::sprite_sequence::{Modifiers, Player, Quad, Sequence};

/// Logical title pad bits (mode 7, 0x1405c3c00).
pub const DECIDE: u64 = 0x4;
pub const CANCEL: u64 = 0x8;
pub const UP: u64 = 0x10;
pub const DOWN: u64 = 0x20;
pub const START: u64 = 0x100;
pub const R1: u64 = 0x4000;
pub const L1: u64 = 0x8000;

/// se000 numbers (title sound profile 1).
pub const SOUND_MOVE: u32 = 1;
pub const SOUND_DECIDE: u32 = 2;
pub const SOUND_CANCEL: u32 = 4;
pub const SOUND_LOCKED: u32 = 5;

/// Visible rows: chapters 11, scenes 10 (FUN_1402f7720).
const CHAPTER_ROWS: usize = 11;
const SCENE_ROWS: usize = 10;
/// Row pitch (group field +0x1c).
const PITCH: f32 = 28.;
/// List anchors (groups 21 and 23).
const CHAPTER_ANCHOR: [f32; 2] = [32., 70.];
const SCENE_ANCHOR: [f32; 2] = [32., 98.];
/// The row text's offset from its row (sg4 at (18, -12)).
const TEXT_OFFSET: [f32; 2] = [18., -12.];
/// Row groups: 25 normal, 26 the cursor.
const ROW: usize = 25;
const ROW_CURSOR: usize = 26;
/// The locked picture.
pub const LOCKED_IMAGE: usize = 49;
/// The picture's frames to wait after a change, and its fade-in
/// (group 1: alpha 0 to 0x60 over 16 frames).
const PICTURE_DELAY: u32 = 5;
const PICTURE_FADE: f32 = 16.;
const PICTURE_ALPHA: f32 = 0x60 as f32 / 128.;

/// One chapter as the list shows it.
#[derive(Clone, Debug)]
pub struct ChapterView {
    pub name: Vec<u8>,
    /// Its flag is set (or it has none) in the union of saved flags.
    pub available: bool,
    pub scenes: Vec<Vec<u8>>,
}

/// The texts the screen uses besides the chapter and scene names.
#[derive(Clone, Debug, Default)]
pub struct Texts {
    /// sys 0x4f13 "Select a chapter." and 0x4f14 "Select a movie.".
    pub help: [Vec<u8>; 2],
    /// sys 0x4f2e "Play all".
    pub play_all: Vec<u8>,
}

/// What a frame asks of the title.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Out {
    Sound(u32),
    /// Play a scene; `scene` 0 is "Play all" (the chapter's first scene,
    /// the rest following).
    Play {
        chapter: usize,
        scene: usize,
    },
    /// Back to the title menu.
    Leave,
}

/// The cursors the title keeps across a played scene (DAT_140900640).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cursors {
    pub chapter: (usize, usize),
    pub scene: (usize, usize),
    /// The scene list was open.
    pub in_scenes: bool,
}

pub struct Theater {
    chapters: Vec<ChapterView>,
    texts: Texts,
    in_scenes: bool,
    /// (cursor row, top) of each list.
    chapter: (usize, usize),
    scene: (usize, usize),
    picture: Option<(usize, f32)>,
    pending: Option<(usize, u32)>,
    /// The panel's entry group (11 from the right, 12 from the left) and
    /// the frames since the list changed (then group 13, idle).
    panel: (usize, f32),
    /// The panel sliding out (14 to the left, 15 to the right), its frames
    /// and what follows.
    leaving: Option<(usize, f32, Next)>,
}

/// What follows the panel's slide-out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Next {
    Scenes,
    Chapters,
    Leave,
}

/// Panel anchor groups (FUN_1402bbef0 / FUN_1402bc480).
const PANEL_FROM_RIGHT: usize = 11;
const PANEL_FROM_LEFT: usize = 12;
const PANEL_IDLE: usize = 13;
const PANEL_OUT_LEFT: usize = 14;
const PANEL_OUT_RIGHT: usize = 15;
const PANEL_FRAMES: f32 = 16.;
/// Scroll tracks (chapters 22, scenes 24) and their lengths, the thumb
/// parts: top cap 28, body 27 (100 px), bottom cap 29 (DAT_1405b8768).
const TRACK_CHAPTERS: usize = 22;
const TRACK_SCENES: usize = 24;
const TRACK_LENGTH: [f32; 2] = [256., 224.];
const TRACK_X: f32 = 458.;
const TRACK_TOP: f32 = 16.;
const THUMB_TOP: usize = 28;
const THUMB_BODY: usize = 27;
const THUMB_BOTTOM: usize = 29;
const THUMB_BODY_LENGTH: f32 = 100.;

/// Moves quads by `d` and scales their alpha.
fn shift(quads: &mut [Quad], d: [f32; 2], alpha: f32) {
    for q in quads {
        for c in &mut q.corners {
            c[0] += d[0];
            c[1] += d[1];
        }
        for c in &mut q.colors {
            c[3] *= alpha;
        }
    }
}

/// FUN_1402f9440's move for one list: `total` rows, `visible` shown.
fn step(
    (cur, top): (usize, usize),
    total: usize,
    visible: usize,
    pressed: u64,
    repeat: u64,
) -> (usize, usize) {
    if total == 0 {
        return (0, 0);
    }
    let visible = visible.min(total);
    let abs = top + cur;
    let fresh = |bit| pressed & bit != 0;
    if repeat & DOWN != 0 {
        if abs + 1 < total {
            return if cur + 1 < visible {
                (cur + 1, top)
            } else {
                (cur, top + 1)
            };
        }
        if fresh(DOWN) {
            return (0, 0);
        }
    } else if repeat & UP != 0 {
        if abs > 0 {
            return if cur > 0 {
                (cur - 1, top)
            } else {
                (cur, top - 1)
            };
        }
        if fresh(UP) {
            return (visible - 1, total - visible);
        }
    } else if repeat & R1 != 0 {
        // FUN_1402f8650, page down.
        let page = visible;
        if abs + 1 < total {
            let mut nt = top + page;
            let mut nc = cur;
            if nt + nc < total {
                if nt + visible >= total {
                    nt = total - visible;
                    if nt + nc >= total {
                        nc = total - nt - 1;
                    }
                }
            } else {
                nt = total - visible;
                nc = total - nt - 1;
            }
            return (nc, nt);
        }
        if fresh(R1) {
            return (0, 0);
        }
    } else if repeat & L1 != 0 {
        // Page up.
        let page = visible as isize;
        if abs == 0 && !fresh(L1) {
            return (cur, top);
        }
        let nt = top as isize - page;
        if nt < 0 {
            if top == 0 && cur == 0 {
                let nt = total - visible;
                return (total - nt - 1, nt);
            }
            let abs = abs as isize - page;
            return if abs < 0 { (0, 0) } else { (abs as usize, 0) };
        }
        return (cur, nt as usize);
    }
    (cur, top)
}

impl Theater {
    pub fn new(chapters: Vec<ChapterView>, texts: Texts, resume: Option<Cursors>) -> Self {
        let c = resume.unwrap_or_default();
        let mut t = Theater {
            chapters,
            texts,
            in_scenes: c.in_scenes,
            chapter: c.chapter,
            scene: c.scene,
            picture: None,
            pending: None,
            panel: (PANEL_FROM_RIGHT, 0.),
            leaving: None,
        };
        t.request_picture();
        t
    }

    pub fn cursors(&self) -> Cursors {
        Cursors {
            chapter: self.chapter,
            scene: self.scene,
            in_scenes: self.in_scenes,
        }
    }

    fn chapter_index(&self) -> usize {
        self.chapter.0 + self.chapter.1
    }

    /// FUN_1402bb940: the picture of the chapter at the cursor (49 when
    /// locked), shown after the old one and five frames.
    fn request_picture(&mut self) {
        let k = self.chapter_index();
        let image = match self.chapters.get(k) {
            Some(c) if c.available && k < LOCKED_IMAGE => k,
            _ => LOCKED_IMAGE,
        };
        if self.picture.map(|p| p.0) != Some(image) {
            self.pending = Some((image, PICTURE_DELAY));
            self.picture = None;
        }
    }

    /// One frame (FUN_1402ba0b0); `pressed` this frame's new bits,
    /// `repeat` the repeating ones.
    pub fn frame(&mut self, pressed: u64, repeat: u64) -> Vec<Out> {
        let mut out = Vec::new();
        if let Some((image, delay)) = self.pending {
            if delay <= 1 {
                self.picture = Some((image, 0.));
                self.pending = None;
            } else {
                self.pending = Some((image, delay - 1));
            }
        } else if let Some((_, t)) = self.picture.as_mut() {
            *t += 1.;
        }
        self.panel.1 += 1.;
        if self.leaving.is_some() {
            return self.leave_step();
        }
        let k = self.chapter_index();
        let (total, visible) = if self.in_scenes {
            (
                self.chapters.get(k).map_or(0, |c| c.scenes.len() + 1),
                SCENE_ROWS,
            )
        } else {
            (self.chapters.len(), CHAPTER_ROWS)
        };
        let before = if self.in_scenes {
            self.scene
        } else {
            self.chapter
        };
        let after = step(before, total, visible, pressed, repeat);
        if after != before {
            out.push(Out::Sound(SOUND_MOVE));
            if self.in_scenes {
                self.scene = after;
            } else {
                self.chapter = after;
                self.request_picture();
            }
            return out;
        }
        if pressed & DECIDE != 0 {
            let available = self.chapters.get(k).is_some_and(|c| c.available);
            if !available {
                out.push(Out::Sound(SOUND_LOCKED));
            } else if self.in_scenes {
                out.push(Out::Sound(SOUND_DECIDE));
                out.push(Out::Play {
                    chapter: k,
                    scene: self.scene.0 + self.scene.1,
                });
            } else {
                // Phase 2: the panel leaves to the left (14), then the
                // scene list comes in from the right.
                out.push(Out::Sound(SOUND_DECIDE));
                self.leaving = Some((PANEL_OUT_LEFT, 0., Next::Scenes));
            }
        } else if pressed & CANCEL != 0 {
            out.push(Out::Sound(SOUND_CANCEL));
            let next = if self.in_scenes {
                Next::Chapters
            } else {
                Next::Leave
            };
            self.leaving = Some((PANEL_OUT_RIGHT, 0., next));
        } else if pressed & START != 0 {
            out.push(Out::Sound(SOUND_CANCEL));
            self.leaving = Some((PANEL_OUT_RIGHT, 0., Next::Leave));
        }
        out
    }

    /// The panel's way out (FUN_1402ba0b0 phase 2): once it has slid out,
    /// the other list comes in, or the Theater closes.
    fn leave_step(&mut self) -> Vec<Out> {
        let Some((group, t, next)) = self.leaving.as_mut() else {
            return Vec::new();
        };
        *t += 1.;
        if *t < PANEL_FRAMES {
            let _ = group;
            return Vec::new();
        }
        let next = *next;
        self.leaving = None;
        match next {
            Next::Scenes => {
                self.in_scenes = true;
                self.panel = (PANEL_FROM_RIGHT, 0.);
                self.scene = (0, 0);
                Vec::new()
            }
            Next::Chapters => {
                self.in_scenes = false;
                self.panel = (PANEL_FROM_LEFT, 0.);
                Vec::new()
            }
            Next::Leave => vec![Out::Leave],
        }
    }

    /// The draws: the chapter picture (sheet of its image), the black
    /// backdrop, rows and their text, the chapter title and the help line.
    /// `ui` is seq 1, `pictures` seq 0.
    pub fn draw(&self, pictures: &Sequence, ui: &Sequence, font: &Font) -> Vec<(Sheet, Vec<Quad>)> {
        let mut out = Vec::new();
        // The black backdrop (sg23 [-88,-4,600,420], opaque).
        out.push((
            Sheet::White,
            vec![Quad {
                corners: [[-88., -4.], [600., -4.], [-88., 420.], [600., 420.]],
                uv: [0, 0, 1, 1],
                colors: [[0., 0., 0., 1.]; 4],
                blend: 0,
            }],
        ));
        if let Some((image, t)) = self.picture {
            // Seq 0 group 1 (sg2): the 256 x 144 picture stretched over
            // [-87, 599] x [-2, 418], alpha 0 to 0x60 over 16 frames.
            let _ = pictures;
            let alpha = PICTURE_ALPHA * (t / PICTURE_FADE).min(1.);
            out.push((
                Sheet::Image(image),
                vec![Quad {
                    corners: [[-87., -2.], [599., -2.], [-87., 418.], [599., 418.]],
                    uv: [0, 0, 256, 144],
                    colors: [[1., 1., 1., alpha]; 4],
                    blend: 0,
                }],
            ));
        }
        let m = Modifiers::default();
        let k = self.chapter_index();
        let rows: Vec<(Vec<u8>, bool)> = if self.in_scenes {
            let c = &self.chapters[k];
            std::iter::once(self.texts.play_all.clone())
                .chain(c.scenes.iter().cloned())
                .map(|name| (name, c.available))
                .collect()
        } else {
            self.chapters
                .iter()
                .map(|c| {
                    if c.available {
                        (c.name.clone(), true)
                    } else {
                        // FUN_1403008d0: five "?" (DAT_1405bac98).
                        (crate::pause_menu::encode_text("?????"), false)
                    }
                })
                .collect()
        };
        let ((cur, top), visible, anchor) = if self.in_scenes {
            (self.scene, SCENE_ROWS, SCENE_ANCHOR)
        } else {
            (self.chapter, CHAPTER_ROWS, CHAPTER_ANCHOR)
        };
        // The panel anchor the rows hang from: its entry group slides it in
        // (pivot x +64 or -64 to 0, alpha 0 to 0x80, 16 frames), then idle.
        let (group, t) = match self.leaving {
            Some((g, t, _)) => (g, t),
            None if self.panel.1 >= PANEL_FRAMES => (PANEL_IDLE, 0.),
            None => self.panel,
        };
        let mut panel = Player::new(ui, group);
        panel.update(ui, t.min(PANEL_FRAMES));
        let slide = ui.child_context(&panel, &m).unwrap_or([0.; 2]);
        let fade = ui.context_color(&panel, &m).map_or(1., |c| c[3].min(1.));
        let mut rows_out: Vec<(Sheet, Vec<Quad>)> = Vec::new();
        for (i, (name, playable)) in rows.iter().skip(top).take(visible).enumerate() {
            let at = [anchor[0], anchor[1] + PITCH * i as f32];
            let group = if i == cur { ROW_CURSOR } else { ROW };
            let player = Player::new(ui, group);
            rows_out.push((Sheet::Ui, ui.quads(&player, at, &m)));
            // Group 3 playable 0x80ffffff, group 6 not 0x800000ff.
            let colour = if *playable {
                [1., 1., 1., 1.]
            } else {
                [1., 0., 0., 1.]
            };
            rows_out.push((
                Sheet::Font,
                field_command_menu::text_quads(
                    name,
                    [at[0] + TEXT_OFFSET[0], at[1] + TEXT_OFFSET[1]],
                    colour,
                    font,
                ),
            ));
        }
        // The scroll bar (FUN_1402facd0): thumb length min(1, visible /
        // total) of the track, at track / total x the top row.
        let total = rows.len().max(1) as f32;
        let k_list = usize::from(self.in_scenes);
        let track_len = TRACK_LENGTH[k_list];
        let track = Player::new(ui, [TRACK_CHAPTERS, TRACK_SCENES][k_list]);
        rows_out.push((Sheet::Ui, ui.quads(&track, anchor, &m)));
        let length = (visible as f32 / total).min(1.) * track_len;
        let offset = track_len / total * (top as f32).min(total - visible as f32).max(0.);
        let x = anchor[0] + TRACK_X;
        let y = anchor[1] + TRACK_TOP + offset;
        let mut thumb = Vec::new();
        thumb.extend(ui.quads(&Player::new(ui, THUMB_TOP), [x, y], &m));
        let mut body = ui.quads(&Player::new(ui, THUMB_BODY), [x, y], &m);
        for q in &mut body {
            for c in &mut q.corners {
                c[1] = y + (c[1] - y) * (length / THUMB_BODY_LENGTH);
            }
        }
        thumb.extend(body);
        thumb.extend(ui.quads(&Player::new(ui, THUMB_BOTTOM), [x, y + length], &m));
        rows_out.push((Sheet::Ui, thumb));
        for (sheet, mut quads) in rows_out {
            shift(&mut quads, slide, fade);
            out.push((sheet, quads));
        }
        if self.in_scenes {
            let name = &self.chapters[k].name;
            out.push((
                Sheet::Font,
                field_command_menu::text_quads(
                    name,
                    [SCENE_ANCHOR[0], SCENE_ANCHOR[1] - 43.],
                    [
                        0xf0 as f32 / 255.,
                        0xf0 as f32 / 255.,
                        0xf0 as f32 / 255.,
                        1.,
                    ],
                    font,
                ),
            ));
        }
        out.push((
            Sheet::Font,
            field_command_menu::text_quads(
                &self.texts.help[usize::from(self.in_scenes)],
                [32., 388.],
                [1., 1., 1., 1.],
                font,
            ),
        ));
        out
    }
}

/// Which sheet a draw uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sheet {
    Image(usize),
    Ui,
    Font,
    White,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theater(chapters: usize, scenes: usize) -> Theater {
        let chapters = (0..chapters)
            .map(|k| ChapterView {
                name: vec![b'A' + k as u8],
                available: k != 1,
                scenes: vec![b"s".to_vec(); scenes],
            })
            .collect();
        Theater::new(chapters, Texts::default(), None)
    }

    #[test]
    fn the_cursor_wraps_only_on_a_fresh_press() {
        assert_eq!(step((0, 0), 20, 11, UP, UP), (10, 9));
        assert_eq!(step((0, 0), 20, 11, 0, UP), (0, 0));
        assert_eq!(step((10, 9), 20, 11, 0, DOWN), (10, 9));
        assert_eq!(step((10, 9), 20, 11, DOWN, DOWN), (0, 0));
        assert_eq!(step((10, 0), 20, 11, 0, DOWN), (10, 1));
    }

    #[test]
    fn paging_follows_the_list_rules() {
        // R1 from the top: a page down, kept inside the list.
        assert_eq!(step((3, 0), 20, 11, R1, R1), (3, 9));
        assert_eq!(step((3, 9), 20, 11, 0, R1), (10, 9));
        // L1 at the first row wraps only on a fresh press.
        assert_eq!(step((0, 0), 20, 11, 0, L1), (0, 0));
        assert_eq!(step((0, 0), 20, 11, L1, L1), (10, 9));
        assert_eq!(step((4, 3), 20, 11, L1, L1), (0, 0));
    }

    #[test]
    fn locked_chapters_refuse_and_scenes_play() {
        let mut t = theater(3, 4);
        t.frame(DOWN, DOWN);
        assert_eq!(t.frame(DECIDE, DECIDE), vec![Out::Sound(SOUND_LOCKED)]);
        t.frame(UP, UP);
        assert_eq!(t.frame(DECIDE, DECIDE), vec![Out::Sound(SOUND_DECIDE)]);
        // The panel slides out for 16 frames before the scene list.
        for _ in 0..16 {
            assert!(t.frame(0, 0).is_empty());
        }
        t.frame(DOWN, DOWN);
        assert_eq!(
            t.frame(DECIDE, DECIDE),
            vec![
                Out::Sound(SOUND_DECIDE),
                Out::Play {
                    chapter: 0,
                    scene: 1
                }
            ]
        );
        assert_eq!(t.frame(CANCEL, CANCEL), vec![Out::Sound(SOUND_CANCEL)]);
        for _ in 0..16 {
            t.frame(0, 0);
        }
        assert_eq!(t.frame(CANCEL, CANCEL), vec![Out::Sound(SOUND_CANCEL)]);
        let mut left = Vec::new();
        for _ in 0..16 {
            left.extend(t.frame(0, 0));
        }
        assert_eq!(left, vec![Out::Leave]);
    }
}
