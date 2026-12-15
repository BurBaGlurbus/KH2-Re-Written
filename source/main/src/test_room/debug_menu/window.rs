//! The debug menu as a window on the HUD canvas: where its parts sit for a
//! place and a text size, what the mouse is over, and the screen's edges
//! it is kept inside. Everything is in HUD layout units (x 0..512 is the
//! 4:3 middle of the 16:9 picture, y 0..416 its height).
use bevy::prelude::*;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use visual::gauge::{CANVAS_HEIGHT, CANVAS_PAD, CANVAS_WIDTH};

/// The 16:9 picture's edges in layout units.
pub const LEFT: f32 = -CANVAS_PAD;
pub const RIGHT: f32 = CANVAS_WIDTH - CANVAS_PAD;
pub const TOP: f32 = 0.;
pub const BOTTOM: f32 = CANVAS_HEIGHT;

/// The view's width over the 16:9 picture's (above 1 on a window wider
/// than 16:9, whose HUD canvas then reaches the window's sides), as f32
/// bits.
static WIDEN: AtomicU32 = AtomicU32::new(0x3f80_0000);

/// Sets the view's widening (`visual::overlay::Ui2dFrame::widen`).
pub fn set_widen(widen: f32) {
    WIDEN.store(widen.clamp(1., 8.).to_bits(), Relaxed);
}

/// How far the view reaches past the picture on each side.
fn extra() -> f32 {
    (f32::from_bits(WIDEN.load(Relaxed)) - 1.) * CANVAS_WIDTH / 2.
}

/// The window's edges in layout units: the picture's, widened to the view.
pub fn left() -> f32 {
    LEFT - extra()
}

pub fn right() -> f32 {
    RIGHT + extra()
}

/// The window's first place: down the left side, leaving Sora in view.
pub const DEFAULT_RECT: [f32; 4] = [LEFT + 10., 34., LEFT + 290., 376.];
/// How much of a moved window stays on the screen, to grab it back.
const KEEP_SHOWN: f32 = 60.;
/// The smallest size a resize leaves.
pub const MIN_SIZE: [f32; 2] = [200., 140.];
/// How far outside and inside the border an edge can be taken.
const GRAB: f32 = 4.;
/// A filled window keeps this margin from the screen's edges.
const FILL_MARGIN: f32 = 6.;

/// Sizes at text size 100 %.
const TITLE_BAR: f32 = 17.;
const BUTTON: f32 = 16.;
const SIDEBAR: f32 = 66.;
const TAB_ROW: f32 = 16.;
const HEAD_LINE: f32 = 16.;
const SEARCH_LINE: f32 = 15.;
const INFO_LINE: f32 = 13.;
const ROW: f32 = 14.;
const FOOT_LINE: f32 = 13.;
const HINT_LINE: f32 = 12.;
const PAD: f32 = 5.;
/// A minimized window's title chip, at most this wide.
const CHIP_WIDTH: f32 = 150.;
/// The value column of a row with arrows (Left / Right change it).
pub const STEPPER: f32 = 74.;
/// The pin star's square at a row's left.
pub const STAR: f32 = 11.;

/// The model preview panel's width at 100 % (it is narrower beside a
/// short window: its picture is square).
const PANEL_WIDTH: f32 = 210.;

/// Text sizes at 100 %.
pub const TEXT: f32 = 10.5;
pub const SMALL: f32 = 9.;
pub const TITLE_TEXT: f32 = 10.5;

/// The screen's area a window may take (a filled window's place).
pub fn filled() -> [f32; 4] {
    [
        left() + FILL_MARGIN,
        TOP + FILL_MARGIN,
        right() - FILL_MARGIN,
        BOTTOM - FILL_MARGIN,
    ]
}

/// `rect` at least the smallest size and inside the screen.
pub fn clamp_rect(rect: [f32; 4]) -> [f32; 4] {
    let w = (rect[2] - rect[0]).clamp(MIN_SIZE[0], right() - left());
    let h = (rect[3] - rect[1]).clamp(MIN_SIZE[1], BOTTOM - TOP);
    let x = rect[0].clamp(left(), right() - w);
    let y = rect[1].clamp(TOP, BOTTOM - h);
    [x, y, x + w, y + h]
}

/// A window point (logical pixels, the window `size`) in layout units:
/// the 16:9 picture in the window's middle holds the canvas
/// (`visual::overlay::picture_rect`, `mod_hooks::canvas_point`).
pub fn pointer(cursor: Vec2, size: Vec2) -> Vec2 {
    let (w, h) = (size.x.max(1.), size.y.max(1.));
    let (pw, ph) = if w * 9. >= h * 16. {
        (h * 16. / 9., h)
    } else {
        (w, w * 9. / 16.)
    };
    let (left, top) = ((w - pw) / 2., (h - ph) / 2.);
    Vec2::new(
        (cursor.x - left) / pw * CANVAS_WIDTH - CANVAS_PAD,
        (cursor.y - top) / ph * CANVAS_HEIGHT,
    )
}

pub fn inside(r: [f32; 4], p: Vec2) -> bool {
    p.x >= r[0] && p.x < r[2] && p.y >= r[1] && p.y < r[3]
}

/// The edges a resize moves: left 1, right 2, top 4, bottom 8.
pub type Edges = u8;
pub const EDGE_LEFT: Edges = 1;
pub const EDGE_RIGHT: Edges = 2;
pub const EDGE_TOP: Edges = 4;
pub const EDGE_BOTTOM: Edges = 8;

/// The title bar's buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Minimize,
    Maximize,
    Close,
}

/// The part of a row under the mouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowPart {
    Body,
    /// The pin star.
    Star,
    /// The stepper's left (lower) and right (higher) arrows.
    Less,
    More,
}

/// What the mouse is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Hit {
    #[default]
    Outside,
    Button(Button),
    Title,
    Edge(Edges),
    Tab(usize),
    /// A shown row (an index among the shown lines) and its part.
    Row(usize, RowPart),
    Search,
    /// Elsewhere in the window.
    Inside,
}

/// Where everything sits for one window place and text size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub rect: [f32; 4],
    /// Text size, 1 = 100 %.
    pub s: f32,
    pub minimized: bool,
    pub title: [f32; 4],
    /// Minimize, maximize and close.
    pub buttons: [[f32; 4]; 3],
    pub side: [f32; 4],
    pub tab_h: f32,
    pub body: [f32; 4],
    /// The page's title line, the search line and the info lines.
    pub head_y: f32,
    pub search_y: Option<f32>,
    pub info_y: f32,
    pub info_h: f32,
    /// The rows: their area, height and how many fit.
    pub list: [f32; 4],
    pub row_h: f32,
    pub rows: usize,
    /// The description and key hint lines.
    pub foot_y: f32,
    pub hint_y: f32,
    pub foot_h: f32,
    pub hint_h: f32,
    pub text: f32,
    pub small: f32,
    pub title_text: f32,
}

/// The model preview panel joined to a window's side (`Layout::panel`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Panel {
    pub rect: [f32; 4],
    /// The model's square picture and the top of the name and note lines
    /// under it.
    pub picture: [f32; 4],
    pub caption: f32,
    /// The x range it may show in: outside the window, which it slides
    /// out from behind.
    pub clip: [f32; 2],
}

impl Default for Layout {
    fn default() -> Self {
        Self::new(DEFAULT_RECT, 1., false, false, 0)
    }
}

impl Layout {
    /// The layout of a window at `rect` (its full place even while
    /// minimized; the chip is drawn from its corner) with `info` lines
    /// over the rows and a search line on pages that take typing.
    pub fn new(rect: [f32; 4], s: f32, minimized: bool, search: bool, info: usize) -> Self {
        let [x0, y0, x1, y1] = rect;
        let title_h = TITLE_BAR * s;
        let title = if minimized {
            [x0, y0, x0 + (CHIP_WIDTH * s).min(x1 - x0), y0 + title_h]
        } else {
            [x0, y0, x1, y0 + title_h]
        };
        let b = BUTTON * s;
        let by = title[1] + (title_h - b) / 2.;
        let bx = title[2] - 2. - b;
        let buttons = [
            [bx - 2. * b, by, bx - b, by + b],
            [bx - b, by, bx, by + b],
            [bx, by, bx + b, by + b],
        ];
        let top = y0 + title_h + 1.;
        let side = [x0 + 1., top, x0 + SIDEBAR * s, y1 - 1.];
        let body = [side[2] + 1., top, x1 - 1., y1 - 1.];
        let head_y = body[1] + PAD * s * 0.6;
        let mut at = head_y + HEAD_LINE * s;
        let search_y = search.then(|| {
            let y = at;
            at += SEARCH_LINE * s;
            y
        });
        let info_y = at;
        let info_h = INFO_LINE * s;
        at += info as f32 * info_h + 2. * s;
        let hint_h = HINT_LINE * s;
        let foot_h = FOOT_LINE * s;
        let hint_y = body[3] - PAD * s * 0.6 - hint_h;
        let foot_y = hint_y - foot_h;
        let row_h = ROW * s;
        let list_bottom = foot_y - 4. * s;
        let rows = ((list_bottom - at) / row_h).floor().max(1.) as usize;
        let list = [body[0], at, body[2], at + rows as f32 * row_h];
        Self {
            rect,
            s,
            minimized,
            title,
            buttons,
            side,
            tab_h: TAB_ROW * s,
            body,
            head_y,
            search_y,
            info_y,
            info_h,
            list,
            row_h,
            rows,
            foot_y,
            hint_y,
            foot_h,
            hint_h,
            text: TEXT * s,
            small: SMALL * s,
            title_text: TITLE_TEXT * s,
        }
    }

    /// The model preview panel at slide `t` (0 hidden, 1 out): joined to
    /// the window's right side, as tall as the window allows, sliding out
    /// from behind it; on the left side when the screen has no room on the
    /// right.
    pub fn panel(&self, t: f32) -> Panel {
        let s = self.s;
        let f = self.frame();
        let pad = 6. * s;
        let caption = self.row_h + self.info_h;
        let room = (f[3] - f[1] - pad * 3. - caption).max(20. * s);
        let side = (PANEL_WIDTH * s - pad * 2.).min(room);
        let w = side + pad * 2.;
        let h = side + pad * 3. + caption;
        let e = 1. - (1. - t.clamp(0., 1.)).powi(3);
        let on_right = f[2] + w <= right();
        let (x0, clip) = if on_right {
            (f[2] - w * (1. - e), [f[2], f32::INFINITY])
        } else {
            (f[0] - w * e, [f32::NEG_INFINITY, f[0]])
        };
        let y0 = f[1];
        Panel {
            rect: [x0, y0, x0 + w, y0 + h],
            picture: [x0 + pad, y0 + pad, x0 + pad + side, y0 + pad + side],
            caption: y0 + pad * 2. + side,
            clip,
        }
    }

    /// The layout with no tabs down the side (a window of the menu's own:
    /// its rows take the whole width).
    pub fn without_side(mut self) -> Self {
        let x = self.rect[0] + 1.;
        self.side[2] = self.side[0];
        self.body[0] = x;
        self.list[0] = x;
        self
    }

    /// The whole window as drawn (the chip while minimized).
    pub fn frame(&self) -> [f32; 4] {
        if self.minimized {
            self.title
        } else {
            self.rect
        }
    }

    /// Tab `k`'s place in the sidebar.
    pub fn tab(&self, k: usize) -> [f32; 4] {
        let y = self.side[1] + 4. * self.s + k as f32 * self.tab_h;
        [self.side[0], y, self.side[2], y + self.tab_h]
    }

    /// Shown row `i`'s place.
    pub fn row(&self, i: usize) -> [f32; 4] {
        let y = self.list[1] + i as f32 * self.row_h;
        [self.list[0], y, self.list[2], y + self.row_h]
    }

    /// The star's square, the label's left, the value column's right and
    /// the stepper's span on row `r`.
    pub fn star(&self, r: [f32; 4]) -> [f32; 4] {
        let x = r[0] + 3. * self.s;
        let c = (r[1] + r[3]) / 2.;
        let h = STAR * self.s / 2.;
        [x, c - h, x + STAR * self.s, c + h]
    }
    pub fn label_x(&self, r: [f32; 4]) -> f32 {
        r[0] + (STAR + 6.) * self.s
    }
    pub fn value_right(&self, r: [f32; 4]) -> f32 {
        r[2] - 9. * self.s
    }
    pub fn stepper(&self, r: [f32; 4]) -> [f32; 2] {
        let right = self.value_right(r);
        [right - STEPPER * self.s, right]
    }

    /// What is under `p`. `tabs` tabs show; `lines` rows show, `steps`
    /// telling which have arrows and `pins` which can be pinned.
    pub fn hit(&self, p: Vec2, tabs: usize, lines: &[(bool, bool)], maximized: bool) -> Hit {
        let frame = self.frame();
        let grown = [
            frame[0] - GRAB,
            frame[1] - GRAB,
            frame[2] + GRAB,
            frame[3] + GRAB,
        ];
        if !inside(grown, p) {
            return Hit::Outside;
        }
        for (b, button) in
            self.buttons
                .iter()
                .zip([Button::Minimize, Button::Maximize, Button::Close])
        {
            if inside(*b, p) {
                return Hit::Button(button);
            }
        }
        if !self.minimized && !maximized {
            let mut edges = 0;
            if p.x < frame[0] + GRAB {
                edges |= EDGE_LEFT;
            }
            if p.x >= frame[2] - GRAB {
                edges |= EDGE_RIGHT;
            }
            if p.y < frame[1] + GRAB / 2. {
                edges |= EDGE_TOP;
            }
            if p.y >= frame[3] - GRAB {
                edges |= EDGE_BOTTOM;
            }
            if edges != 0 {
                return Hit::Edge(edges);
            }
        }
        if !inside(frame, p) {
            return Hit::Outside;
        }
        if inside(self.title, p) {
            return Hit::Title;
        }
        if self.minimized {
            return Hit::Outside;
        }
        if inside(self.side, p) {
            return (0..tabs)
                .find(|&k| inside(self.tab(k), p))
                .map_or(Hit::Inside, Hit::Tab);
        }
        if let Some(y) = self.search_y
            && p.y >= y
            && p.y < y + SEARCH_LINE * self.s
            && p.x >= self.body[0]
        {
            return Hit::Search;
        }
        for (i, &(steps, pin)) in lines.iter().enumerate().take(self.rows) {
            let r = self.row(i);
            if !inside(r, p) {
                continue;
            }
            let part = if pin && inside(self.star(r), p) {
                RowPart::Star
            } else if steps {
                let [a, b] = self.stepper(r);
                let mid = (a + b) / 2.;
                if p.x >= a - 4. * self.s && p.x < mid - STEPPER * self.s * 0.25 {
                    RowPart::Less
                } else if p.x >= mid + STEPPER * self.s * 0.25 && p.x < b + 8. * self.s {
                    RowPart::More
                } else {
                    RowPart::Body
                }
            } else {
                RowPart::Body
            };
            return Hit::Row(i, part);
        }
        Hit::Inside
    }
}

/// `rect` with `edges` moved by `d`, kept at least the smallest size and
/// inside the screen.
pub fn resized(rect: [f32; 4], edges: Edges, d: Vec2) -> [f32; 4] {
    let mut r = rect;
    if edges & EDGE_LEFT != 0 {
        r[0] = (r[0] + d.x).clamp(left(), r[2] - MIN_SIZE[0]);
    }
    if edges & EDGE_RIGHT != 0 {
        r[2] = (r[2] + d.x).clamp(r[0] + MIN_SIZE[0], right());
    }
    if edges & EDGE_TOP != 0 {
        r[1] = (r[1] + d.y).clamp(TOP, r[3] - MIN_SIZE[1]);
    }
    if edges & EDGE_BOTTOM != 0 {
        r[3] = (r[3] + d.y).clamp(r[1] + MIN_SIZE[1], BOTTOM);
    }
    r
}

/// `rect` moved by `d`, its title bar kept on the screen.
pub fn moved(rect: [f32; 4], d: Vec2) -> [f32; 4] {
    let w = (rect[2] - rect[0]).clamp(MIN_SIZE[0], (right() - left()).max(MIN_SIZE[0]));
    let h = (rect[3] - rect[1]).clamp(MIN_SIZE[1], BOTTOM - TOP);
    let x = (rect[0] + d.x).clamp(left() - w + KEEP_SHOWN, right() - KEEP_SHOWN);
    let y = (rect[1] + d.y).clamp(TOP, BOTTOM - TITLE_BAR);
    [x, y, x + w, y + h]
}

/// `at` moved the fraction `k` of the way to `to`; close enough lands.
pub fn follow_rect(at: [f32; 4], to: [f32; 4], k: f32) -> [f32; 4] {
    let mut out = [0.; 4];
    for i in 0..4 {
        let next = at[i] + (to[i] - at[i]) * k;
        out[i] = if (to[i] - next).abs() < 0.2 {
            to[i]
        } else {
            next
        };
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The window's parts stay inside it at every text size, and a resize
    /// or a move keeps it on the screen and at least its smallest size.
    #[test]
    fn window_layout_and_moves_stay_on_screen() {
        for s in [0.7, 1., 1.5] {
            let l = Layout::new(DEFAULT_RECT, s, false, true, 2);
            assert!(l.rows >= 1);
            assert!(l.list[3] <= l.foot_y);
            assert!(l.hint_y + l.hint_h <= l.rect[3]);
            assert!(l.buttons[0][0] > l.rect[0]);
        }
        let r = resized(
            DEFAULT_RECT,
            EDGE_RIGHT | EDGE_BOTTOM,
            Vec2::new(-900., -900.),
        );
        assert_eq!([r[2] - r[0], r[3] - r[1]], MIN_SIZE);
        let m = moved(DEFAULT_RECT, Vec2::new(5000., 5000.));
        assert!(m[0] <= right() - KEEP_SHOWN && m[1] <= BOTTOM - TITLE_BAR);
        let c = clamp_rect([1000., 1000., 1001., 1001.]);
        assert!(c[2] <= right() && c[3] <= BOTTOM);
        // The title bar's middle is the title, its corner the close button.
        let l = Layout::new(DEFAULT_RECT, 1., false, false, 0);
        let mid = Vec2::new((l.title[0] + l.title[2]) / 2. - 30., l.title[1] + 8.);
        assert_eq!(l.hit(mid, 0, &[], false), Hit::Title);
        let close = Vec2::new(l.buttons[2][0] + 4., l.buttons[2][1] + 4.);
        assert_eq!(l.hit(close, 0, &[], false), Hit::Button(Button::Close));
        // The model preview panel: hidden behind the window at 0, joined
        // to its side and on screen at 1, its picture square and inside it.
        for (rect, s) in [
            (DEFAULT_RECT, 0.7),
            (DEFAULT_RECT, 1.5),
            ([300., 20., 590., 360.], 1.),
        ] {
            let l = Layout::new(rect, s, false, true, 0);
            let f = l.frame();
            let hidden = l.panel(0.);
            let c = hidden.clip;
            assert!(hidden.rect[2] <= c[0] + 0.01 || hidden.rect[0] >= c[1] - 0.01);
            let p = l.panel(1.);
            let r = p.rect;
            assert!(
                (r[0] - f[2]).abs() < 0.01 || (r[2] - f[0]).abs() < 0.01,
                "{rect:?} {s}"
            );
            assert!(
                r[0] >= left() - 0.01 && r[2] <= right() + 0.01,
                "{rect:?} {s}"
            );
            assert!(r[1] >= f[1] && r[3] <= f[3] + 0.01, "{rect:?} {s}");
            let q = p.picture;
            assert!((q[2] - q[0] - (q[3] - q[1])).abs() < 0.01);
            assert!(q[0] >= r[0] && q[2] <= r[2] && q[1] >= r[1] && p.caption < r[3]);
            assert!(q[0] >= p.clip[0] && q[2] <= p.clip[1], "{rect:?} {s}");
        }
    }
}
