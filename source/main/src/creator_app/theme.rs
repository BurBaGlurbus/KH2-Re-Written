//! Mythril Studio's look: its colours, line icons drawn from segments, and
//! the controls every screen shares (buttons, cards, toggles, chips,
//! fields), each registered as a place to click or reach with Tab. A dark
//! charcoal studio: flat grey panels a step lighter than the background,
//! one blue for the actions that matter and for selection and focus, and
//! status always as a mark and a word.
use super::{Rect, Ui};
use crate::launcher::paint::{self, Face, Paint, Rgba, rgba};
use std::collections::HashMap;
use visual::overlay::Ui2dFrame;

pub const BG: u32 = 0x232325;
pub const BG_LOW: u32 = 0x1b1b1d;
pub const PANEL: u32 = 0x2b2b2e;
pub const RAISED: u32 = 0x38383c;
pub const LINE: u32 = 0x3e3e44;
pub const INK: u32 = 0xf0f0f2;
pub const SOFT: u32 = 0xc2c3c9;
pub const FAINT: u32 = 0x8d8e96;
/// The blue of Play, New Project, Export.
pub const ACCENT: u32 = 0x2f7cf6;
pub const ACCENT_HI: u32 = 0x4a90ff;
pub const ACCENT_INK: u32 = 0xffffff;
pub const SKY: u32 = 0x5aa7ff;
pub const SELECT: u32 = 0x23436c;
pub const GOOD: u32 = 0x5fd38a;
pub const WARN: u32 = 0xf2b84b;
pub const BAD: u32 = 0xf26d6d;

/// The corner radius of panels and cards.
pub const CORNER: f32 = 6.;

/// The design canvas: the window's size in logical pixels (one design pixel
/// to one, at the monitor's own scale), set every frame.
static CANVAS: [std::sync::atomic::AtomicU32; 2] = [
    std::sync::atomic::AtomicU32::new(0x44a0_0000), // 1280.0
    std::sync::atomic::AtomicU32::new(0x4434_0000), // 720.0
];

pub fn set_canvas(w: f32, h: f32) {
    use std::sync::atomic::Ordering::Relaxed;
    CANVAS[0].store(w.max(1.).to_bits(), Relaxed);
    CANVAS[1].store(h.max(1.).to_bits(), Relaxed);
}

/// The canvas's width this frame.
pub fn cw() -> f32 {
    f32::from_bits(CANVAS[0].load(std::sync::atomic::Ordering::Relaxed))
}

/// The canvas's height this frame.
pub fn ch() -> f32 {
    f32::from_bits(CANVAS[1].load(std::sync::atomic::Ordering::Relaxed))
}

pub fn inside(r: Rect, at: [f32; 2]) -> bool {
    at[0] >= r[0] && at[0] < r[0] + r[2] && at[1] >= r[1] && at[1] < r[1] + r[3]
}

pub fn grow(r: Rect, by: f32) -> Rect {
    [r[0] - by, r[1] - by, r[2] + 2. * by, r[3] + 2. * by]
}

/// What a frame of drawing needs, and what it leaves behind: the places to
/// click, in drawing order (Tab follows it).
pub struct Ctx<'a> {
    pub p: &'a mut Paint,
    pub f: &'a mut Ui2dFrame,
    pub regions: Vec<(Rect, Ui)>,
    /// The mouse in design space; None while something covers it.
    pub mouse: Option<[f32; 2]>,
    pub focus: Option<Ui>,
    pub focus_visible: bool,
    pub anims: HashMap<u64, f32>,
    pub dt: f32,
    pub reduce: bool,
    /// The last input was a key: changes it makes show at once (nothing
    /// keyboard-triggered animates).
    pub keyed: bool,
    pub now: f32,
    /// Text size, 1 = as designed.
    pub scale: f32,
    /// Window pixels per design pixel (the monitor's scale).
    pub px: f32,
    /// Text cut short this frame: where it is and all of it (its tooltip).
    pub cuts: Vec<(Rect, String)>,
    /// The last `fit` that cut its text: what it made and the whole text.
    pub last_cut: Option<(String, String)>,
    /// Something eased toward its value this frame (draw the next too).
    pub busy: bool,
    /// The left button is held (a press shows on what is under it).
    pub down: bool,
    /// Timed changes (`tween`): from, to, when they started, how long.
    pub tweens: HashMap<u64, Tween>,
}

/// A value moving from one place to another over a set time on a curve.
#[derive(Clone, Copy, Debug)]
pub struct Tween {
    pub from: f32,
    pub to: f32,
    pub at: f32,
    pub time: f32,
}

/// A CSS cubic-bezier(x1, y1, x2, y2) at `x` (0..1): y.
pub fn bezier(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    let curve = |a: f32, b: f32, t: f32| {
        let u = 1. - t;
        3. * u * u * t * a + 3. * u * t * t * b + t * t * t
    };
    // Halving toward the t whose x is `x` (the curve's x always rises).
    let (mut lo, mut hi) = (0f32, 1f32);
    let mut t = x;
    for _ in 0..20 {
        let at = curve(x1, x2, t);
        if (at - x).abs() < 1e-4 {
            break;
        }
        if at < x {
            lo = t;
        } else {
            hi = t;
        }
        t = (lo + hi) / 2.;
    }
    curve(y1, y2, t)
}

/// The strong ease-out things enter and leave with.
pub fn ease_out(t: f32) -> f32 {
    bezier(0.23, 1., 0.32, 1., t)
}

/// `r` scaled by `s` about its centre.
pub fn scaled(r: Rect, s: f32) -> Rect {
    let (w, h) = (r[2] * s, r[3] * s);
    [r[0] + (r[2] - w) / 2., r[1] + (r[3] - h) / 2., w, h]
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Btn {
    /// The blue of Play, New Project, Export.
    Primary,
    Plain,
    /// Text only, until hovered.
    Quiet,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Home,
    Library,
    Studio,
    Share,
    Settings,
    Play,
    Stop,
    Search,
    Check,
    Warn,
    Cross,
    Plus,
    Keyblade,
    Spell,
    Attack,
    Text,
    Audio,
    Outfit,
    Boss,
    Map,
    Profile,
    Folder,
    Undo,
    Redo,
    History,
    Grid,
    List,
    Handle,
    Up,
    Down,
    Right,
    Eye,
    Code,
    Restore,
    Shield,
    Export,
    Image,
    Close,
    Info,
    Star,
    Model,
    Log,
    Copy,
    Box,
}

fn hash(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
    })
}

impl Ctx<'_> {
    pub fn t(&self, size: f32) -> f32 {
        size * self.scale
    }

    /// A value easing toward `target` (150-250 ms), at once with reduced
    /// motion.
    pub fn ease(&mut self, key: &str, target: f32) -> f32 {
        let k = hash(key);
        let v = self.anims.entry(k).or_insert(target);
        if self.reduce || self.keyed {
            *v = target;
        } else {
            *v += (target - *v) * (1. - (-self.dt / 0.055).exp());
            if (target - *v).abs() < 0.002 {
                *v = target;
            } else {
                self.busy = true;
            }
        }
        *v
    }

    /// A value moving to `target` over `time` seconds on the strong
    /// ease-out curve, starting again from where it is whenever the target
    /// changes; at once with reduced motion.
    pub fn tween(&mut self, key: &str, target: f32, time: f32) -> f32 {
        let k = hash(key);
        let now = self.now;
        let t = self.tweens.entry(k).or_insert(Tween {
            from: target,
            to: target,
            at: now,
            time,
        });
        if t.to != target {
            let p = ((now - t.at) / t.time.max(0.001)).clamp(0., 1.);
            let here = t.from + (t.to - t.from) * ease_out(p);
            *t = Tween {
                from: here,
                to: target,
                at: now,
                time,
            };
        }
        if self.reduce || self.keyed {
            t.from = target;
            t.at = now - t.time;
            return target;
        }
        let p = ((now - t.at) / t.time.max(0.001)).clamp(0., 1.);
        if p < 1. {
            self.busy = true;
        }
        t.from + (t.to - t.from) * ease_out(p)
    }

    /// A pressable's rectangle as drawn: a touch smaller while the button
    /// is held on it (0.97, in 100 ms; back in 160 ms). Motion only: with
    /// reduced motion it stays put.
    pub fn pressed(&mut self, r: Rect, hot: bool, key: &str) -> Rect {
        let held = hot && self.down;
        let s = self.tween(
            &format!("press:{key}"),
            if held { 0.97 } else { 1. },
            if held { 0.1 } else { 0.16 },
        );
        if s == 1. { r } else { scaled(r, s) }
    }

    pub fn fill(&mut self, r: Rect, colour: u32, alpha: f32) {
        self.p.rect(self.f, r, [rgba(colour, alpha); 4], false);
    }

    pub fn round(&mut self, r: Rect, radius: f32, colour: u32, alpha: f32) {
        self.p
            .plate(self.f, r, radius, 0., [rgba(colour, alpha); 4], false);
    }

    /// A panel: a rounded box a step lighter, with a thin border.
    pub fn panel(&mut self, r: Rect, fill: u32) {
        self.round(r, CORNER, LINE, 1.);
        self.round(grow(r, -1.), CORNER - 1., fill, 1.);
    }

    /// A floating panel at an opacity (fading in or out).
    pub fn floating_alpha(&mut self, r: Rect, alpha: f32) {
        if alpha >= 1. {
            self.floating(r);
            return;
        }
        for i in 1..=4 {
            let i = i as f32;
            self.round(
                [r[0] - i * 2., r[1] - i + 6., r[2] + i * 4., r[3] + i * 3.],
                CORNER + i * 2.,
                0x000000,
                0.07 * alpha,
            );
        }
        self.round(r, CORNER, LINE, alpha);
        self.round(grow(r, -1.), CORNER - 1., RAISED, alpha);
    }

    /// A value going to 1 (entering) over `enter` seconds on the strong
    /// ease-out, and back to 0 (leaving, faster) over `leave`; a fade only
    /// with reduced motion is the caller's (this is its opacity too).
    pub fn presence(&mut self, key: &str, shown: bool, enter: f32, leave: f32) -> f32 {
        // (Its fade stays with reduced motion: the caller drops the slide.)
        let (keyed, reduce) = (self.keyed, self.reduce);
        self.keyed = false;
        self.reduce = false;
        // (It starts hidden: the first showing enters too.)
        let now = self.now;
        self.tweens.entry(hash(key)).or_insert(Tween {
            from: 0.,
            to: 0.,
            at: now,
            time: enter,
        });
        let v = self.tween(
            key,
            if shown { 1. } else { 0. },
            if shown { enter } else { leave },
        );
        self.keyed = keyed;
        self.reduce = reduce;
        v
    }

    /// A floating panel: the same with a soft shadow under it.
    pub fn floating(&mut self, r: Rect) {
        for i in 1..=4 {
            let i = i as f32;
            self.round(
                [r[0] - i * 2., r[1] - i + 6., r[2] + i * 4., r[3] + i * 3.],
                CORNER + i * 2.,
                0x000000,
                0.07,
            );
        }
        self.panel(r, RAISED);
    }

    /// Text with its top at `at`, `align` 0 left, 0.5 centred, 1 right.
    #[allow(clippy::too_many_arguments)]
    pub fn write(
        &mut self,
        face: Face,
        size: f32,
        at: [f32; 2],
        align: f32,
        words: &str,
        ink: u32,
        alpha: f32,
    ) -> f32 {
        let size = self.t(size);
        let w = self.p.text(
            self.f,
            face,
            size,
            at,
            align,
            words,
            [rgba(ink, alpha); 2],
            0.,
        );
        // Text `fit` cut short: its whole text shows when the mouse rests
        // on it.
        if let Some((cut, whole)) = self.last_cut.take() {
            if cut == words {
                self.cuts
                    .push(([at[0] - w * align, at[1], w, size * 1.36], whole));
            } else {
                self.last_cut = Some((cut, whole));
            }
        }
        w
    }

    pub fn measure(&mut self, face: Face, size: f32, words: &str) -> f32 {
        let size = self.t(size);
        self.p.measure(face, size, words)
    }

    pub fn fit(&mut self, face: Face, size: f32, words: &str, width: f32) -> String {
        let size = self.t(size);
        let fitted = self.cut(face, size, words, width);
        if fitted != words {
            self.last_cut = Some((fitted.clone(), words.to_owned()));
        }
        fitted
    }

    /// `words` made to fit `width` at text size `size` (already scaled):
    /// words cut at their end with "…", a path or a name with no spaces in
    /// its middle (its start and its end both tell).
    fn cut(&mut self, face: Face, size: f32, words: &str, width: f32) -> String {
        let pathish = words.contains(['\\', '/']) || !words.contains(' ');
        if pathish || self.p.measure(face, size, words) <= width {
            return self.p.fit(face, size, words, width);
        }
        let chars: Vec<char> = words.chars().collect();
        let mut keep = chars.len();
        while keep > 1 {
            keep -= 1;
            let head: String = chars[..keep].iter().collect();
            let line = format!("{}…", head.trim_end());
            if self.p.measure(face, size, &line) <= width {
                return line;
            }
        }
        "…".into()
    }

    /// Words in a band `h` high at `at` (left, top): one line when they fit
    /// `width`, else two smaller lines (cut with "…" only past two). Long
    /// values, names and paths take this rather than one cut line.
    #[allow(clippy::too_many_arguments)]
    pub fn fit_lines(
        &mut self,
        face: Face,
        size: f32,
        at: [f32; 2],
        width: f32,
        h: f32,
        words: &str,
        ink: u32,
    ) {
        if self.measure(face, size, words) <= width {
            let y = self.mid(at[1], h, size);
            self.write(face, size, [at[0], y], 0., words, ink, 1.);
        } else {
            let small = (size * 0.86).max(10.5);
            let top = at[1] + ((h - small * 2.6) / 2.).max(0.);
            if words.contains(' ') {
                self.para(face, small, [at[0], top], width, words, ink, 2);
            } else {
                // One long word (a path): split where the first line fills.
                let chars: Vec<char> = words.chars().collect();
                let mut cut = chars.len();
                while cut > 1
                    && self.measure(face, small, &chars[..cut].iter().collect::<String>()) > width
                {
                    cut -= 1;
                }
                let first: String = chars[..cut].iter().collect();
                let rest: String = chars[cut..].iter().collect();
                let rest = self.fit(face, small, &rest, width);
                self.last_cut = None;
                if rest.ends_with('…') {
                    self.cuts.push(([at[0], at[1], width, h], words.to_owned()));
                }
                self.write(face, small, [at[0], top], 0., &first, ink, 1.);
                self.write(face, small, [at[0], top + small * 1.4], 0., &rest, ink, 1.);
            }
        }
    }

    /// Words wrapped to `width`, at most `lines` lines (the last cut with
    /// "…"); the height used.
    #[allow(clippy::too_many_arguments)]
    pub fn para(
        &mut self,
        face: Face,
        size: f32,
        at: [f32; 2],
        width: f32,
        words: &str,
        ink: u32,
        lines: usize,
    ) -> f32 {
        let s = self.t(size);
        let wrapped = crate::launcher::wrap(self.p, face, s, words, width);
        let step = s * 1.4;
        let mut y = at[1];
        if wrapped.len() > lines {
            self.cuts
                .push(([at[0], at[1], width, step * lines as f32], words.to_owned()));
        }
        for (i, line) in wrapped.iter().enumerate().take(lines) {
            let line = if i + 1 == lines && wrapped.len() > lines {
                let rest = wrapped[i..].join(" ");
                self.cut(face, s, &format!("{rest} "), width)
            } else {
                line.clone()
            };
            self.p.text(
                self.f,
                face,
                s,
                [at[0], y],
                0.,
                &line,
                [rgba(ink, 1.); 2],
                0.,
            );
            y += step;
        }
        y - at[1]
    }

    /// The top of text of `size` centred in a band at `y` of height `h`.
    pub fn mid(&self, y: f32, h: f32, size: f32) -> f32 {
        y + (h - self.t(size) * 1.36) / 2.
    }

    /// A straight stroke from `a` to `b`.
    pub fn line(&mut self, a: [f32; 2], b: [f32; 2], width: f32, colour: Rgba) {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = dx.hypot(dy).max(0.001);
        let (nx, ny) = (-dy / len * width / 2., dx / len * width / 2.);
        let at = |x: f32, y: f32| paint::to_layout(x, y);
        let corners = [
            at(a[0] + nx, a[1] + ny),
            at(b[0] + nx, b[1] + ny),
            at(a[0] - nx, a[1] - ny),
            at(b[0] - nx, b[1] - ny),
        ];
        self.f.draws.push((
            self.p.white,
            vec![data::sprite_sequence::Quad {
                corners,
                uv: [1, 1, 3, 3],
                colors: [colour; 4],
                blend: 0,
            }],
        ));
    }

    fn poly(&mut self, pts: &[[f32; 2]], width: f32, c: Rgba) {
        for w in pts.windows(2) {
            self.line(w[0], w[1], width, c);
        }
    }

    fn ring(&mut self, centre: [f32; 2], radius: f32, width: f32, c: Rgba, from: f32, to: f32) {
        let steps = 20;
        let pts: Vec<[f32; 2]> = (0..=steps)
            .map(|i| {
                let a = from + (to - from) * i as f32 / steps as f32;
                [centre[0] + radius * a.cos(), centre[1] + radius * a.sin()]
            })
            .collect();
        self.poly(&pts, width, c);
    }

    pub fn tri(&mut self, pts: [[f32; 2]; 3], colour: Rgba) {
        crate::launcher::triangle(self.f, self.p, pts, colour);
    }

    /// One of the Studio's own line icons, `size` across, centred.
    pub fn icon(&mut self, icon: Icon, [x, y]: [f32; 2], size: f32, colour: u32, alpha: f32) {
        let c = rgba(colour, alpha);
        let s = size / 2.;
        let w = (size / 11.).max(1.4);
        let p = |dx: f32, dy: f32| [x + dx * s, y + dy * s];
        use std::f32::consts::{PI, TAU};
        match icon {
            Icon::Home => {
                self.poly(&[p(-0.85, -0.05), p(0., -0.85), p(0.85, -0.05)], w, c);
                self.poly(
                    &[p(-0.6, -0.25), p(-0.6, 0.8), p(0.6, 0.8), p(0.6, -0.25)],
                    w,
                    c,
                );
                self.poly(
                    &[p(-0.15, 0.8), p(-0.15, 0.3), p(0.15, 0.3), p(0.15, 0.8)],
                    w,
                    c,
                );
            }
            Icon::Library => {
                for (i, h) in [0.75_f32, 0.95, 0.65].iter().enumerate() {
                    let x0 = -0.75 + i as f32 * 0.5;
                    self.poly(
                        &[
                            p(x0, 0.8),
                            p(x0, 0.8 - 1.6 * h),
                            p(x0 + 0.38, 0.8 - 1.6 * h),
                            p(x0 + 0.38, 0.8),
                            p(x0, 0.8),
                        ],
                        w,
                        c,
                    );
                }
            }
            Icon::Studio => {
                self.poly(
                    &[
                        p(-0.75, 0.75),
                        p(-0.6, 0.3),
                        p(0.45, -0.75),
                        p(0.75, -0.45),
                        p(-0.3, 0.6),
                        p(-0.75, 0.75),
                    ],
                    w,
                    c,
                );
                self.line(p(0.25, -0.55), p(0.55, -0.25), w, c);
            }
            Icon::Share => {
                self.poly(
                    &[
                        p(-0.45, -0.05),
                        p(-0.75, -0.05),
                        p(-0.75, 0.8),
                        p(0.75, 0.8),
                        p(0.75, -0.05),
                        p(0.45, -0.05),
                    ],
                    w,
                    c,
                );
                self.line(p(0., 0.35), p(0., -0.85), w, c);
                self.poly(&[p(-0.35, -0.5), p(0., -0.85), p(0.35, -0.5)], w, c);
            }
            Icon::Settings => {
                self.ring([x, y], s * 0.5, w, c, 0., TAU);
                self.ring([x, y], s * 0.18, w, c, 0., TAU);
                for i in 0..8 {
                    let a = i as f32 * TAU / 8.;
                    self.line(
                        p(0.5 * a.cos(), 0.5 * a.sin()),
                        p(0.85 * a.cos(), 0.85 * a.sin()),
                        w * 1.3,
                        c,
                    );
                }
            }
            Icon::Play => self.tri([p(-0.55, -0.8), p(-0.55, 0.8), p(0.8, 0.)], c),
            Icon::Stop => self.fill_r([x - s * 0.6, y - s * 0.6, s * 1.2, s * 1.2], c),
            Icon::Search => {
                self.ring(p(-0.15, -0.15), s * 0.55, w, c, 0., TAU);
                self.line(p(0.25, 0.25), p(0.8, 0.8), w * 1.2, c);
            }
            Icon::Check => self.poly(&[p(-0.75, 0.), p(-0.25, 0.55), p(0.75, -0.55)], w * 1.3, c),
            Icon::Warn => {
                self.poly(
                    &[p(0., -0.85), p(0.9, 0.75), p(-0.9, 0.75), p(0., -0.85)],
                    w,
                    c,
                );
                self.line(p(0., -0.3), p(0., 0.2), w * 1.2, c);
                self.line(p(0., 0.4), p(0., 0.5), w * 1.4, c);
            }
            Icon::Cross | Icon::Close => {
                if icon == Icon::Cross {
                    self.ring([x, y], s * 0.85, w, c, 0., TAU);
                }
                let k = if icon == Icon::Cross { 0.35 } else { 0.6 };
                self.line(p(-k, -k), p(k, k), w * 1.2, c);
                self.line(p(k, -k), p(-k, k), w * 1.2, c);
            }
            Icon::Plus => {
                self.line(p(0., -0.75), p(0., 0.75), w * 1.2, c);
                self.line(p(-0.75, 0.), p(0.75, 0.), w * 1.2, c);
            }
            Icon::Keyblade => {
                // A key: a ring for the guard, a shaft, two teeth.
                self.ring(p(-0.55, 0.55), s * 0.28, w, c, 0., TAU);
                self.line(p(-0.35, 0.35), p(0.8, -0.8), w, c);
                self.poly(&[p(0.45, -0.45), p(0.65, -0.25), p(0.75, -0.35)], w, c);
                self.poly(&[p(0.6, -0.6), p(0.8, -0.4)], w, c);
            }
            Icon::Spell => {
                for i in 0..4 {
                    let a = i as f32 * PI / 2.;
                    self.line([x, y], p(0.85 * a.cos(), 0.85 * a.sin()), w, c);
                }
                for i in 0..4 {
                    let a = PI / 4. + i as f32 * PI / 2.;
                    self.line(
                        p(0.2 * a.cos(), 0.2 * a.sin()),
                        p(0.45 * a.cos(), 0.45 * a.sin()),
                        w,
                        c,
                    );
                }
            }
            Icon::Attack => {
                self.line(p(-0.7, 0.7), p(0.75, -0.75), w * 1.1, c);
                self.line(p(-0.65, 0.2), p(-0.2, 0.65), w, c);
                self.line(p(0.75, -0.75), p(0.4, -0.7), w, c);
            }
            Icon::Text => {
                self.line(p(-0.7, -0.7), p(0.7, -0.7), w, c);
                self.line(p(0., -0.7), p(0., 0.75), w, c);
                self.line(p(-0.3, 0.75), p(0.3, 0.75), w, c);
            }
            Icon::Audio => {
                self.poly(
                    &[p(-0.2, 0.55), p(-0.2, -0.75), p(0.65, -0.95), p(0.65, 0.35)],
                    w,
                    c,
                );
                self.ring(p(-0.45, 0.55), s * 0.25, w, c, 0., TAU);
                self.ring(p(0.4, 0.35), s * 0.25, w, c, 0., TAU);
            }
            Icon::Outfit => self.poly(
                &[
                    p(-0.3, -0.8),
                    p(-0.85, -0.45),
                    p(-0.6, 0.),
                    p(-0.45, -0.1),
                    p(-0.45, 0.8),
                    p(0.45, 0.8),
                    p(0.45, -0.1),
                    p(0.6, 0.),
                    p(0.85, -0.45),
                    p(0.3, -0.8),
                    p(0., -0.55),
                    p(-0.3, -0.8),
                ],
                w,
                c,
            ),
            Icon::Boss => {
                self.poly(
                    &[
                        p(-0.8, 0.6),
                        p(-0.8, -0.5),
                        p(-0.4, 0.),
                        p(0., -0.75),
                        p(0.4, 0.),
                        p(0.8, -0.5),
                        p(0.8, 0.6),
                        p(-0.8, 0.6),
                    ],
                    w,
                    c,
                );
            }
            Icon::Map => self.poly(
                &[
                    p(-0.85, -0.6),
                    p(-0.3, -0.8),
                    p(0.3, -0.6),
                    p(0.85, -0.8),
                    p(0.85, 0.6),
                    p(0.3, 0.8),
                    p(-0.3, 0.6),
                    p(-0.85, 0.8),
                    p(-0.85, -0.6),
                ],
                w,
                c,
            ),
            Icon::Profile => {
                self.ring(p(0., -0.35), s * 0.38, w, c, 0., TAU);
                self.ring(p(0., 0.95), s * 0.8, w, c, PI * 1.15, PI * 1.85);
            }
            Icon::Folder => self.poly(
                &[
                    p(-0.85, -0.6),
                    p(-0.25, -0.6),
                    p(-0.1, -0.4),
                    p(0.85, -0.4),
                    p(0.85, 0.7),
                    p(-0.85, 0.7),
                    p(-0.85, -0.6),
                ],
                w,
                c,
            ),
            Icon::Undo | Icon::Redo => {
                let flip = if icon == Icon::Undo { 1. } else { -1. };
                let arc: Vec<[f32; 2]> = (0..=16)
                    .map(|i| {
                        let a = -PI * 0.85 + PI * 1.35 * i as f32 / 16.;
                        p(flip * 0.6 * a.cos(), 0.1 + 0.6 * a.sin())
                    })
                    .collect();
                self.poly(&arc, w, c);
                let tip = arc[0];
                self.poly(
                    &[
                        [tip[0] - flip * s * 0.05, tip[1] - s * 0.45],
                        tip,
                        [tip[0] + flip * s * 0.45, tip[1] - s * 0.1],
                    ],
                    w,
                    c,
                );
            }
            Icon::History => {
                self.ring([x, y], s * 0.8, w, c, 0., TAU);
                self.poly(&[p(0., -0.5), p(0., 0.), p(0.4, 0.25)], w, c);
            }
            Icon::Grid => {
                for (dx, dy) in [(-0.8, -0.8), (0.1, -0.8), (-0.8, 0.1), (0.1, 0.1)] {
                    self.poly(
                        &[
                            p(dx, dy),
                            p(dx + 0.7, dy),
                            p(dx + 0.7, dy + 0.7),
                            p(dx, dy + 0.7),
                            p(dx, dy),
                        ],
                        w,
                        c,
                    );
                }
            }
            Icon::List => {
                for dy in [-0.6, 0., 0.6] {
                    self.line(p(-0.8, dy), p(-0.55, dy), w * 1.2, c);
                    self.line(p(-0.3, dy), p(0.8, dy), w, c);
                }
            }
            Icon::Handle => {
                for dy in [-0.55, 0., 0.55] {
                    for dx in [-0.25, 0.25] {
                        self.fill_r([x + dx * s - 1.2, y + dy * s - 1.2, 2.4, 2.4], c);
                    }
                }
            }
            Icon::Up => self.poly(&[p(-0.6, 0.3), p(0., -0.35), p(0.6, 0.3)], w * 1.2, c),
            Icon::Down => self.poly(&[p(-0.6, -0.3), p(0., 0.35), p(0.6, -0.3)], w * 1.2, c),
            Icon::Right => self.poly(&[p(-0.3, -0.6), p(0.35, 0.), p(-0.3, 0.6)], w * 1.2, c),
            Icon::Eye => {
                self.ring(p(0., 0.9), s * 1.25, w, c, -PI * 0.78, -PI * 0.22);
                self.ring(p(0., -0.9), s * 1.25, w, c, PI * 0.22, PI * 0.78);
                self.ring([x, y], s * 0.28, w, c, 0., TAU);
            }
            Icon::Code => {
                self.poly(&[p(-0.35, -0.6), p(-0.85, 0.), p(-0.35, 0.6)], w, c);
                self.poly(&[p(0.35, -0.6), p(0.85, 0.), p(0.35, 0.6)], w, c);
                self.line(p(0.15, -0.75), p(-0.15, 0.75), w, c);
            }
            Icon::Restore => {
                self.ring([x, y], s * 0.7, w, c, -PI * 0.6, PI * 1.25);
                self.poly(&[p(-0.6, -0.95), p(-0.25, -0.65), p(-0.65, -0.35)], w, c);
            }
            Icon::Shield => {
                self.poly(
                    &[
                        p(0., -0.85),
                        p(0.75, -0.55),
                        p(0.65, 0.25),
                        p(0., 0.85),
                        p(-0.65, 0.25),
                        p(-0.75, -0.55),
                        p(0., -0.85),
                    ],
                    w,
                    c,
                );
                self.poly(&[p(-0.35, 0.), p(-0.05, 0.3), p(0.4, -0.25)], w, c);
            }
            Icon::Export => {
                self.poly(
                    &[p(-0.8, 0.2), p(-0.8, 0.8), p(0.8, 0.8), p(0.8, 0.2)],
                    w,
                    c,
                );
                self.line(p(0., 0.4), p(0., -0.85), w, c);
                self.poly(&[p(-0.4, -0.45), p(0., -0.85), p(0.4, -0.45)], w, c);
            }
            Icon::Image => {
                self.poly(
                    &[
                        p(-0.85, -0.7),
                        p(0.85, -0.7),
                        p(0.85, 0.7),
                        p(-0.85, 0.7),
                        p(-0.85, -0.7),
                    ],
                    w,
                    c,
                );
                self.poly(
                    &[
                        p(-0.85, 0.45),
                        p(-0.3, -0.1),
                        p(0.15, 0.35),
                        p(0.4, 0.1),
                        p(0.85, 0.5),
                    ],
                    w,
                    c,
                );
                self.ring(p(0.4, -0.3), s * 0.15, w, c, 0., TAU);
            }
            Icon::Info => {
                self.ring([x, y], s * 0.85, w, c, 0., TAU);
                self.line(p(0., -0.1), p(0., 0.5), w * 1.2, c);
                self.line(p(0., -0.42), p(0., -0.32), w * 1.4, c);
            }
            Icon::Star => {
                let pts: Vec<[f32; 2]> = (0..=10)
                    .map(|i| {
                        let a = -PI / 2. + i as f32 * PI / 5.;
                        let r = if i % 2 == 0 { 0.9 } else { 0.4 };
                        p(r * a.cos(), r * a.sin())
                    })
                    .collect();
                self.poly(&pts, w, c);
            }
            Icon::Model => {
                self.poly(
                    &[
                        p(0., -0.85),
                        p(0.8, -0.4),
                        p(0.8, 0.45),
                        p(0., 0.9),
                        p(-0.8, 0.45),
                        p(-0.8, -0.4),
                        p(0., -0.85),
                    ],
                    w,
                    c,
                );
                self.poly(&[p(-0.8, -0.4), p(0., 0.05), p(0.8, -0.4)], w, c);
                self.line(p(0., 0.05), p(0., 0.9), w, c);
            }
            Icon::Log => {
                self.poly(
                    &[
                        p(-0.65, -0.85),
                        p(0.65, -0.85),
                        p(0.65, 0.85),
                        p(-0.65, 0.85),
                        p(-0.65, -0.85),
                    ],
                    w,
                    c,
                );
                for dy in [-0.4, 0., 0.4] {
                    self.line(p(-0.35, dy), p(0.35, dy), w, c);
                }
            }
            Icon::Copy => {
                self.poly(
                    &[
                        p(-0.75, -0.35),
                        p(-0.75, 0.85),
                        p(0.35, 0.85),
                        p(0.35, -0.35),
                        p(-0.75, -0.35),
                    ],
                    w,
                    c,
                );
                self.poly(
                    &[
                        p(-0.35, -0.35),
                        p(-0.35, -0.85),
                        p(0.75, -0.85),
                        p(0.75, 0.35),
                        p(0.35, 0.35),
                    ],
                    w,
                    c,
                );
            }
            Icon::Box => {
                self.poly(
                    &[
                        p(-0.8, -0.35),
                        p(0., -0.8),
                        p(0.8, -0.35),
                        p(0.8, 0.5),
                        p(0., 0.9),
                        p(-0.8, 0.5),
                        p(-0.8, -0.35),
                    ],
                    w,
                    c,
                );
                self.poly(&[p(-0.8, -0.35), p(0., 0.1), p(0.8, -0.35)], w, c);
                self.line(p(0., 0.1), p(0., 0.9), w, c);
            }
        }
    }

    fn fill_r(&mut self, r: Rect, c: Rgba) {
        self.p.rect(self.f, r, [c; 4], false);
    }

    /// Registers a place to click (and to reach with Tab); whether the mouse
    /// is over it and whether it has the keyboard's focus (a ring is drawn
    /// round it then).
    pub fn hit(&mut self, r: Rect, act: Ui, radius: f32) -> (bool, bool) {
        let hot = self.mouse.is_some_and(|m| inside(r, m));
        let focused = self.focus_visible && self.focus.as_ref() == Some(&act);
        if focused {
            self.round(grow(r, 3.), radius + 3., SKY, 1.);
            self.round(grow(r, 1.), radius + 1., BG, 1.);
        }
        self.regions.push((r, act));
        (hot, focused)
    }

    /// A button; with no action it is drawn as not available yet.
    pub fn button(
        &mut self,
        r: Rect,
        label: &str,
        icon: Option<Icon>,
        kind: Btn,
        act: Option<Ui>,
    ) -> bool {
        let id = format!("btn{}:{}:{label}", r[0] as i32, r[1] as i32);
        let available = act.is_some();
        let hot = match act {
            Some(a) => self.hit(r, a, 9.).0,
            None => false,
        };
        let lift = self.ease(&id, if hot { 1. } else { 0. });
        let r = self.pressed(r, hot, &id);
        let ink = match (kind, available) {
            (_, false) => {
                self.round(r, 9., LINE, 0.6);
                self.round(grow(r, -1.), 8., PANEL, 1.);
                FAINT
            }
            (Btn::Primary, true) => {
                self.round(r, 5., mix(ACCENT, ACCENT_HI, lift), 1.);
                ACCENT_INK
            }
            (Btn::Plain, true) => {
                self.round(r, 9., LINE, 1.);
                self.round(grow(r, -1.), 8., mix(RAISED, 0x46464c, lift), 1.);
                INK
            }
            (Btn::Quiet, true) => {
                if lift > 0. {
                    self.round(r, 9., RAISED, lift);
                }
                mix(SOFT, INK, lift)
            }
        };
        let size = 14.;
        let words = self.measure(Face::Body, size, label);
        let icon_w = if icon.is_some() { 22. } else { 0. };
        let x0 = r[0] + (r[2] - words - icon_w) / 2.;
        if let Some(icon) = icon {
            self.icon(icon, [x0 + 8., r[1] + r[3] / 2.], 14., ink, 1.);
        }
        let ty = self.mid(r[1], r[3], size);
        self.write(Face::Body, size, [x0 + icon_w, ty], 0., label, ink, 1.);
        hot
    }

    /// A small icon-only button with its word shown on hover beneath.
    pub fn icon_button(&mut self, r: Rect, icon: Icon, word: &str, on: bool, act: Option<Ui>) {
        let available = act.is_some();
        let hot = match act {
            Some(a) => self.hit(r, a, 8.).0,
            None => false,
        };
        let r = self.pressed(r, hot, &format!("ib{}:{}:{word}", r[0] as i32, r[1] as i32));
        if on {
            self.round(r, 8., SELECT, 1.);
        } else if hot {
            self.round(r, 8., RAISED, 1.);
        }
        let ink = if !available {
            FAINT
        } else if on {
            SKY
        } else {
            SOFT
        };
        self.icon(icon, [r[0] + r[2] / 2., r[1] + r[3] / 2.], 16., ink, 1.);
        if hot {
            let w = self.measure(Face::Plain, 12., word) + 14.;
            let tip = [r[0] + r[2] / 2. - w / 2., r[1] + r[3] + 4., w, 22.];
            self.round(tip, 6., 0x050812, 0.95);
            let ty = self.mid(tip[1], tip[3], 12.);
            self.write(Face::Plain, 12., [tip[0] + w / 2., ty], 0.5, word, INK, 1.);
        }
    }

    /// An on/off switch whose knob slides.
    pub fn toggle(&mut self, r: Rect, on: bool, act: Ui, key: &str) {
        self.hit(r, act, r[3] / 2.);
        let t = self.ease(key, if on { 1. } else { 0. });
        self.round(r, r[3] / 2., mix(0x2b355c, 0x2f7a5a, t), 1.);
        let d = r[3] - 6.;
        let x = r[0] + 3. + (r[2] - 6. - d) * t;
        self.round([x, r[1] + 3., d, d], d / 2., mix(SOFT, INK, t), 1.);
    }

    /// A filter or tag chip.
    pub fn chip(&mut self, r: Rect, label: &str, on: bool, act: Option<Ui>) {
        let hot = match act {
            Some(a) => self.hit(r, a, r[3] / 2.).0,
            None => false,
        };
        let r = self.pressed(
            r,
            hot,
            &format!("chip{}:{}:{label}", r[0] as i32, r[1] as i32),
        );
        let fill = if on {
            SELECT
        } else if hot {
            RAISED
        } else {
            PANEL
        };
        self.round(
            r,
            r[3] / 2.,
            if on { SKY } else { LINE },
            if on { 0.8 } else { 1. },
        );
        self.round(grow(r, -1.), r[3] / 2. - 1., fill, 1.);
        let ty = self.mid(r[1], r[3], 13.);
        self.write(
            Face::Body,
            13.,
            [r[0] + r[2] / 2., ty],
            0.5,
            label,
            if on { INK } else { SOFT },
            1.,
        );
    }

    pub fn chip_width(&mut self, label: &str) -> f32 {
        self.measure(Face::Body, 13., label) + 26.
    }

    /// A one-line field to type in: its label above, its value (or what to
    /// type, faint) in a box; a caret while it is being typed in.
    #[allow(clippy::too_many_arguments)]
    pub fn field(
        &mut self,
        r: Rect,
        label: &str,
        value: &str,
        hint: &str,
        typing: Option<&str>,
        act: Ui,
        mono: bool,
    ) {
        if !label.is_empty() {
            self.write(Face::Body, 13., [r[0], r[1] - 20.], 0., label, SOFT, 1.);
        }
        let (hot, _) = self.hit(r, act, 8.);
        let active = typing.is_some();
        self.round(
            r,
            8.,
            if active {
                SKY
            } else if hot {
                0x5a5a62
            } else {
                LINE
            },
            1.,
        );
        self.round(grow(r, -1.), 7., BG, 1.);
        let face = if mono { Face::Mono } else { Face::Plain };
        let ty = self.mid(r[1], r[3], 14.);
        match typing {
            Some(text) => {
                let caret = if (self.now * 2.) as i32 % 2 == 0 {
                    "|"
                } else {
                    " "
                };
                let shown = self.fit(face, 14., &format!("{text}{caret}"), r[2] - 20.);
                self.write(face, 14., [r[0] + 10., ty], 0., &shown, INK, 1.);
            }
            None if value.is_empty() => {
                let shown = self.fit(Face::Plain, 14., hint, r[2] - 20.);
                self.write(Face::Plain, 14., [r[0] + 10., ty], 0., &shown, FAINT, 1.);
            }
            None => {
                let shown = self.fit(face, 14., value, r[2] - 20.);
                self.write(face, 14., [r[0] + 10., ty], 0., &shown, INK, 1.);
            }
        }
    }

    /// A small section title in capitals.
    pub fn label(&mut self, at: [f32; 2], words: &str) {
        let upper = words.to_uppercase();
        self.write(Face::Body, 11.5, at, 0., &upper, FAINT, 1.);
    }

    /// A picture sheet drawn into `r`, fitted.
    pub fn picture(&mut self, r: Rect, sheet: usize, size: [u32; 2]) {
        self.picture_faded(r, sheet, size, 1.);
    }

    /// A picture drawn into `r`, fitted, at `alpha`.
    pub fn picture_faded(&mut self, r: Rect, sheet: usize, size: [u32; 2], alpha: f32) {
        let (w, h) = (size[0] as f32, size[1] as f32);
        let scale = (r[2] / w).min(r[3] / h);
        let (dw, dh) = (w * scale, h * scale);
        let at = [r[0] + (r[2] - dw) / 2., r[1] + (r[3] - dh) / 2., dw, dh];
        self.f.draws.push((
            sheet,
            vec![paint::quad(
                at,
                [0, 0, size[0] as i32, size[1] as i32],
                [[1., 1., 1., alpha]; 4],
                0,
            )],
        ));
    }

    /// The whole text of what was cut short under `at`, if any (the last
    /// drawn wins).
    pub fn cut_at(&self, at: [f32; 2]) -> Option<&str> {
        self.cuts
            .iter()
            .rev()
            .find(|(r, _)| inside(*r, at))
            .map(|(_, w)| w.as_str())
    }

    /// A tooltip with `words` (wrapped to at most 420 wide) by the mouse at
    /// `at`, kept inside the window.
    pub fn tooltip(&mut self, at: [f32; 2], words: &str) {
        let size = 12.5;
        let s = self.t(size);
        let most = 420f32.min(cw() - 40.);
        let wrapped = crate::launcher::wrap(self.p, Face::Plain, s, words, most - 20.);
        let lines = wrapped.len().clamp(1, 8);
        let wide = wrapped
            .iter()
            .take(lines)
            .map(|l| self.p.measure(Face::Plain, s, l))
            .fold(0., f32::max);
        let (w, h) = (wide + 20., lines as f32 * s * 1.4 + 12.);
        let x = (at[0] + 14.).min(cw() - w - 8.).max(8.);
        let mut y = at[1] + 22.;
        if y + h > ch() - 8. {
            y = (at[1] - h - 10.).max(8.);
        }
        let r = [x, y, w, h];
        self.round(grow(r, 1.), 5., LINE, 1.);
        self.round(r, 4., 0x111113, 0.97);
        self.para(
            Face::Plain,
            size,
            [x + 10., y + 6.],
            most - 20.,
            words,
            INK,
            8,
        );
    }

    /// The background: one flat charcoal.
    pub fn backdrop(&mut self) {
        self.fill([0., 0., cw(), ch()], BG, 1.);
    }
}

/// Colours mixed, `t` 0 to 1.
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0., 1.);
    let part = |s: u32| {
        let (x, y) = (((a >> s) & 0xff) as f32, ((b >> s) & 0xff) as f32);
        ((x + (y - x) * t).round() as u32) << s
    };
    part(16) | part(8) | part(0)
}
