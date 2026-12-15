//! Drawing the debug menu's window on the HUD canvas: the frame and title
//! bar with its buttons, the tabs down the side, the page's rows, the
//! footer and the right-click menu. The game's blue menu colours and its
//! system font; plain shapes, no glow.
use super::theme::Colours;
use super::window::{Button, Layout, RowPart};
use data::sprite_sequence;
use visual::field_command_menu;
use visual::gauge::Draw;

/// One white texel, for the panel, the bars and the arrows.
pub const WHITE: [u8; 4] = [255; 4];

/// How a row is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    #[default]
    Normal,
    Disabled,
    Section,
    /// A row that only shows a value.
    Info,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub label: Vec<u8>,
    pub value: Vec<u8>,
    pub look: Look,
    /// A chevron on the right: the row opens a page.
    pub opens: bool,
    /// Arrows either side of the value: Left / Right change it.
    pub adjustable: bool,
    /// The row can go on Quick, and is there.
    pub pinnable: bool,
    pub pinned: bool,
    /// The mouse's glow on the row (eases in and out), and the flash of
    /// its last use (fades from 1).
    pub hover: f32,
    pub flash: f32,
    /// An On/Off row drawn as a switch: the knob's place, 0 off .. 1 on.
    pub toggle: Option<f32>,
    /// A colour shown beside the value (the theme's colour rows).
    pub swatch: Option<[f32; 3]>,
}

/// The right-click menu.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ContextView {
    pub rect: [f32; 4],
    pub item_h: f32,
    pub items: Vec<Vec<u8>>,
    /// Lines that are text, not choices.
    pub notes: Vec<bool>,
    pub hover: Option<usize>,
}

/// The model preview panel joined to the window's side (T1302): the
/// model's name and a line on how the picture stands. The model itself is
/// drawn over the HUD (`preview::compose`).
#[derive(Clone, Debug, PartialEq)]
pub struct PreviewView {
    pub subject: super::preview::Subject,
    pub name: Vec<u8>,
    pub note: Vec<u8>,
    /// Its place as it slides, and its opacity.
    pub panel: super::window::Panel,
    pub alpha: f32,
}

/// What the HUD draws while the menu is open or closing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    pub layout: Layout,
    /// 0 hidden .. 1 open (eased); the inside's fade while the window
    /// grows; the panel's opacity.
    pub appear: f32,
    pub content: f32,
    pub opacity: f32,
    /// The menu has the keyboard (the title bar is lit).
    pub focused: bool,
    pub maximized: bool,
    /// Time is frozen (the title says so).
    pub frozen: bool,
    pub title: Vec<u8>,
    pub page_title: Vec<u8>,
    /// "4 / 31" on lists longer than the page.
    pub position: Vec<u8>,
    pub tabs: Vec<Vec<u8>>,
    pub tab_open: usize,
    /// The tab bar's place (it slides between tabs).
    pub tab_at: f32,
    pub tab_hover: Option<usize>,
    /// The inspector's own tabs, and the open one, on its head line.
    pub preview_tabs: Option<(Vec<Vec<u8>>, usize)>,
    pub info: Vec<Vec<u8>>,
    /// The search line and whether it is the "type to search" prompt.
    pub search: Option<(Vec<u8>, bool)>,
    pub lines: Vec<Line>,
    pub selected: Option<usize>,
    /// The cursor bar's place among the shown rows (it slides).
    pub cursor_at: f32,
    pub hover_row: Option<usize>,
    pub hover_part: Option<RowPart>,
    /// The scroll bar's thumb, as fractions of the list.
    pub scrollbar: Option<[f32; 2]>,
    pub description: Vec<u8>,
    /// A code or id for the row (model names, room codes).
    pub detail: Vec<u8>,
    /// The description line is a result notice.
    pub notice: bool,
    pub hints: Vec<u8>,
    /// A page sliding in: its offset as a fraction of the slide distance.
    pub slide: f32,
    pub button_hover: Option<Button>,
    pub context: Option<ContextView>,
    /// A dragged Quick row would land above this shown row.
    pub drop_line: Option<usize>,
    /// The theme's colours as shown (they cross-fade on a change).
    pub colours: Colours,
    /// Colour animations: the cursor's pulse, glows and flashes.
    pub motion: bool,
    /// 0..1 over the cursor bar's slow pulse.
    pub pulse: f32,
    /// Rows the list sits off its place while it eases to a scroll.
    pub scroll_shift: f32,
    /// Each tab's and title button's hover glow, 0..1.
    pub tab_glow: Vec<f32>,
    pub button_glow: [f32; 3],
    pub preview: Option<PreviewView>,
}

impl View {
    pub fn visible(&self) -> bool {
        self.appear > 0.
    }

    /// Whether `p` is on the model preview panel's part out of the window.
    pub fn over_panel(&self, p: bevy::math::Vec2) -> bool {
        self.preview.as_ref().is_some_and(|v| {
            let r = v.panel.rect;
            let (x0, x1) = (r[0].max(v.panel.clip[0]), r[2].min(v.panel.clip[1]));
            p.x >= x0 && p.x < x1 && p.y >= r[1] && p.y < r[3]
        })
    }
}

/// `quads` cut to the x range `clip`: shapes are cut at its edges, a
/// glyph not wholly inside is left out.
fn clip_x(quads: Vec<Quad>, clip: [f32; 2], glyphs: bool) -> Vec<Quad> {
    quads
        .into_iter()
        .filter_map(|mut q| {
            let lo = q.corners.iter().map(|c| c[0]).fold(f32::INFINITY, f32::min);
            let hi = q
                .corners
                .iter()
                .map(|c| c[0])
                .fold(f32::NEG_INFINITY, f32::max);
            if glyphs {
                return (lo >= clip[0] && hi <= clip[1]).then_some(q);
            }
            for c in &mut q.corners {
                c[0] = c[0].clamp(clip[0], clip[1]);
            }
            (hi.min(clip[1]) - lo.max(clip[0]) > 0.).then_some(q)
        })
        .collect()
}

/// The title bar's least opacity.
const TITLE_OPACITY_FLOOR: f32 = 0.35;

/// How far (layout units) a page slides in.
const SLIDE_DISTANCE: f32 = 14.;
/// The window's size at the start of opening, as a fraction.
const OPEN_SCALE: f32 = 0.94;

type Quad = sprite_sequence::Quad;

fn quad(corners: [[f32; 2]; 4], colors: [[f32; 4]; 4]) -> Quad {
    Quad {
        corners,
        uv: [0, 0, 1, 1],
        colors,
        blend: 0,
    }
}

fn rect(r: [f32; 4], rgba: [f32; 4]) -> Quad {
    let [x0, y0, x1, y1] = r;
    quad([[x0, y0], [x1, y0], [x0, y1], [x1, y1]], [rgba; 4])
}

fn shade_down(r: [f32; 4], top: [f32; 4], bottom: [f32; 4]) -> Quad {
    let [x0, y0, x1, y1] = r;
    quad(
        [[x0, y0], [x1, y0], [x0, y1], [x1, y1]],
        [top, top, bottom, bottom],
    )
}

fn shade_across(r: [f32; 4], left: [f32; 4], right: [f32; 4]) -> Quad {
    let [x0, y0, x1, y1] = r;
    quad(
        [[x0, y0], [x1, y0], [x0, y1], [x1, y1]],
        [left, right, left, right],
    )
}

/// A one-unit outline of `r`.
fn outline(shapes: &mut Vec<Quad>, r: [f32; 4], w: f32, rgba: [f32; 4]) {
    let [x0, y0, x1, y1] = r;
    shapes.push(rect([x0, y0, x1, y0 + w], rgba));
    shapes.push(rect([x0, y1 - w, x1, y1], rgba));
    shapes.push(rect([x0, y0 + w, x0 + w, y1 - w], rgba));
    shapes.push(rect([x1 - w, y0 + w, x1, y1 - w], rgba));
}

/// A line from `a` to `b`, `w` thick.
fn stroke(a: [f32; 2], b: [f32; 2], w: f32, rgba: [f32; 4]) -> Quad {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = (dx * dx + dy * dy).sqrt().max(0.001);
    let (nx, ny) = (-dy / len * w / 2., dx / len * w / 2.);
    quad(
        [
            [a[0] + nx, a[1] + ny],
            [b[0] + nx, b[1] + ny],
            [a[0] - nx, a[1] - ny],
            [b[0] - nx, b[1] - ny],
        ],
        [rgba; 4],
    )
}

fn triangle(a: [f32; 2], b: [f32; 2], c: [f32; 2], rgba: [f32; 4]) -> Quad {
    quad([a, b, c, b], [rgba; 4])
}

/// A small arrow with its flat side at `x`, centred on `y`.
fn arrow(x: f32, y: f32, h: f32, right: bool, rgba: [f32; 4]) -> Quad {
    let tip = if right { x + h } else { x - h };
    triangle([x, y - h], [tip, y], [x, y + h], rgba)
}

/// A five-pointed star of outer radius `r` round `c`.
fn star(shapes: &mut Vec<Quad>, c: [f32; 2], r: f32, rgba: [f32; 4]) {
    let point = |k: usize| {
        let a = -std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::PI / 5.;
        let r = if k.is_multiple_of(2) { r } else { r * 0.45 };
        [c[0] + a.cos() * r, c[1] + a.sin() * r]
    };
    for k in 0..10 {
        shapes.push(triangle(c, point(k), point(k + 1), rgba));
    }
}

fn fade(rgba: [f32; 4], alpha: f32) -> [f32; 4] {
    [rgba[0], rgba[1], rgba[2], rgba[3] * alpha]
}

/// `a` moved `t` of the way to `b`.
fn blend(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    let t = t.clamp(0., 1.);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}

/// The menu's draws: shapes on `white`, text on the system font sheet
/// `font_sheet`.
pub fn draws(view: &View, white: usize, font_sheet: usize, widths: &[u8]) -> Vec<Draw> {
    if !view.visible() {
        return Vec::new();
    }
    let font = field_command_menu::Font { widths, pad: 1 };
    let width = |text: &[u8], size: f32| field_command_menu::text_width(text, &font, size);
    // The size that fits `text` in `room`, at most `size`.
    let fit = |text: &[u8], size: f32, room: f32| {
        size.min(size * room.max(1.) / width(text, size).max(1.))
    };
    // The top of a glyph cell centred in a line `height` tall.
    let line = |y: f32, height: f32, size: f32| y + (height - 24. * size / 18.) / 2.;
    let l = &view.layout;
    let s = l.s;
    let mut shapes: Vec<Quad> = Vec::new();
    let mut glyphs: Vec<Quad> = Vec::new();
    let say = |glyphs: &mut Vec<Quad>, t: &[u8], at: [f32; 2], rgba: [f32; 4], size: f32| {
        glyphs.extend(field_command_menu::text_quads_sized(
            t, at, rgba, &font, size,
        ));
    };
    let c = &view.colours;
    let panel = |rgba: [f32; 4]| fade(rgba, view.opacity);
    let frame = l.frame();

    // The body at the window's opacity, then a light edge round it (an
    // outline, so a see-through body stays see-through).
    let inner = [frame[0] + 1., frame[1] + 1., frame[2] - 1., frame[3] - 1.];
    shapes.push(shade_down(inner, panel(c.panel_top), panel(c.panel_bottom)));
    outline(
        &mut shapes,
        frame,
        1.,
        if view.focused {
            c.border
        } else {
            c.border_idle
        },
    );
    // The title bar, lit while the menu has the keyboard.
    let title = [
        l.title[0] + 1.,
        l.title[1] + 1.,
        l.title[2] - 1.,
        l.title[3],
    ];
    let (top, bottom) = if view.focused {
        (c.title_top, c.title_bottom)
    } else {
        (c.title_idle_top, c.title_idle_bottom)
    };
    // The title bar fades with the body, but never below a third: the
    // window can always be found and grabbed.
    let bar = view.opacity.max(TITLE_OPACITY_FLOOR);
    shapes.push(shade_down(title, fade(top, bar), fade(bottom, bar)));
    let th = l.title[3] - l.title[1];
    let title_room = l.buttons[0][0] - l.title[0] - 8. * s;
    let title_size = fit(&view.title, l.title_text, title_room);
    say(
        &mut glyphs,
        &view.title,
        [l.title[0] + 5. * s, line(l.title[1], th, title_size)],
        if view.focused {
            c.title_text
        } else {
            fade(c.title_text, 0.75)
        },
        title_size,
    );
    if view.frozen && !l.minimized {
        let frozen = super::text("TIME FROZEN");
        let w = width(&frozen, l.small);
        say(
            &mut glyphs,
            &frozen,
            [l.buttons[0][0] - 6. * s - w, line(l.title[1], th, l.small)],
            c.notice,
            l.small,
        );
    }
    // Minimize, fill / restore, close.
    for ((b, kind), glow) in l
        .buttons
        .iter()
        .zip([Button::Minimize, Button::Maximize, Button::Close])
        .zip(view.button_glow)
    {
        if glow > 0.01 {
            shapes.push(rect(
                *b,
                fade(
                    if kind == Button::Close {
                        c.close_hover
                    } else {
                        c.button_hover
                    },
                    glow,
                ),
            ));
        }
        let (cx, cy) = ((b[0] + b[2]) / 2., (b[1] + b[3]) / 2.);
        let h = (b[2] - b[0]) * 0.22;
        let w = s.max(1.);
        match kind {
            Button::Minimize => {
                shapes.push(rect([cx - h, cy + h - w, cx + h, cy + h], c.icon));
            }
            Button::Maximize if view.maximized && !l.minimized => {
                let o = h * 0.45;
                outline(
                    &mut shapes,
                    [cx - h + o, cy - h, cx + h, cy + h - o],
                    w,
                    c.icon,
                );
                outline(
                    &mut shapes,
                    [cx - h, cy - h + o, cx + h - o, cy + h],
                    w,
                    c.icon,
                );
            }
            Button::Maximize => outline(&mut shapes, [cx - h, cy - h, cx + h, cy + h], w, c.icon),
            Button::Close => {
                shapes.push(stroke([cx - h, cy - h], [cx + h, cy + h], w * 1.3, c.icon));
                shapes.push(stroke([cx - h, cy + h], [cx + h, cy - h], w * 1.3, c.icon));
            }
        }
    }
    let mut body_shapes: Vec<Quad> = Vec::new();
    let mut body_glyphs: Vec<Quad> = Vec::new();
    if !l.minimized && view.content > 0. {
        draw_body(view, &font, &mut body_shapes, &mut body_glyphs);
    }
    // The inside fades in as the window reaches its size.
    for q in body_shapes.iter_mut().chain(body_glyphs.iter_mut()) {
        for c in &mut q.colors {
            c[3] *= view.content;
        }
    }
    shapes.extend(body_shapes);
    glyphs.extend(body_glyphs);
    // Opening and closing: the window grows from its middle and fades.
    let k = OPEN_SCALE + (1. - OPEN_SCALE) * view.appear;
    let (mx, my) = ((frame[0] + frame[2]) / 2., (frame[1] + frame[3]) / 2.);
    for q in shapes.iter_mut().chain(glyphs.iter_mut()) {
        for p in &mut q.corners {
            *p = [mx + (p[0] - mx) * k, my + (p[1] - my) * k];
        }
        for c in &mut q.colors {
            c[3] *= view.appear;
        }
    }
    // The model preview panel, joined to the window's side: it slides out
    // from behind the window (cut at its edge), drawn before it. A plain
    // panel, a darker square where the model is drawn (`preview::compose`),
    // the model's name and a note under it.
    let mut out = Vec::new();
    if let Some(p) = view.preview.as_ref().filter(|_| !l.minimized) {
        let a = p.alpha * view.appear;
        let r = p.panel.rect;
        let q = p.panel.picture;
        let mut ps = Vec::new();
        let mut pg = Vec::new();
        let body = view.opacity.max(0.85) * a;
        ps.push(shade_down(
            r,
            fade(c.panel_top, body),
            fade(c.panel_bottom, body),
        ));
        ps.push(rect(q, fade(c.side, 0.6 * a)));
        outline(
            &mut ps,
            r,
            1.,
            fade(
                if view.focused {
                    c.border
                } else {
                    c.border_idle
                },
                a,
            ),
        );
        let pad = q[0] - r[0];
        let foot = p.panel.caption;
        ps.push(rect(
            [r[0] + pad, foot - 1., r[2] - pad, foot],
            fade(c.rule, a),
        ));
        let w = r[2] - r[0] - pad * 2.;
        let mid = (r[0] + r[2]) / 2.;
        let size = fit(&p.name, l.text, w);
        say(
            &mut pg,
            &p.name,
            [mid - width(&p.name, size) / 2., line(foot, l.row_h, size)],
            fade(c.text, a),
            size,
        );
        let size = fit(&p.note, l.small, w);
        say(
            &mut pg,
            &p.note,
            [
                mid - width(&p.note, size) / 2.,
                line(foot + l.row_h, l.info_h, size),
            ],
            fade(c.hint, a),
            size,
        );
        out.push(Draw::Quads {
            quads: clip_x(ps, p.panel.clip, false),
            z: 0,
            sheet: white,
        });
        out.push(Draw::Quads {
            quads: clip_x(pg, p.panel.clip, true),
            z: 0,
            sheet: font_sheet,
        });
    }
    out.push(Draw::Quads {
        quads: shapes,
        z: 0,
        sheet: white,
    });
    out.push(Draw::Quads {
        quads: glyphs,
        z: 0,
        sheet: font_sheet,
    });
    // The right-click menu, over everything: its own shapes and text after
    // the window's, so no row's text shows through it.
    if let Some(m) = &view.context {
        let mut shapes = Vec::new();
        let mut glyphs = Vec::new();
        let r = m.rect;
        let a = view.appear;
        // A soft shadow down and right, a solid body, an edge.
        for (grow, alpha) in [(4., 0.10), (2., 0.18)] {
            shapes.push(rect(
                [
                    r[0] - grow + 3.,
                    r[1] - grow + 4.,
                    r[2] + grow + 3.,
                    r[3] + grow + 4.,
                ],
                [0., 0., 0., alpha * a],
            ));
        }
        let solid = |rgba: [f32; 4]| [rgba[0], rgba[1], rgba[2], a];
        shapes.push(shade_down(r, solid(c.panel_top), solid(c.panel_bottom)));
        outline(&mut shapes, r, 1., fade(c.border, a));
        let pad = 8. * s;
        for (i, item) in m.items.iter().enumerate() {
            let y = r[1] + 2. + i as f32 * m.item_h;
            let row = [r[0] + 2., y, r[2] - 2., y + m.item_h];
            if m.hover == Some(i) {
                shapes.push(shade_across(
                    row,
                    solid(c.cursor_left),
                    fade(c.cursor_right, a),
                ));
                shapes.push(rect(
                    [row[0], row[1], row[0] + 2. * s, row[3]],
                    fade(c.cursor_edge, a),
                ));
            }
            let size = fit(item, l.text, r[2] - r[0] - pad * 2.);
            say(
                &mut glyphs,
                item,
                [r[0] + pad, line(y, m.item_h, size)],
                fade(
                    if m.hover == Some(i) {
                        c.text_chosen
                    } else if m.notes.get(i).copied().unwrap_or(false) {
                        c.text_dim
                    } else {
                        c.text
                    },
                    a,
                ),
                size,
            );
        }
        out.push(Draw::Quads {
            quads: shapes,
            z: 0,
            sheet: white,
        });
        out.push(Draw::Quads {
            quads: glyphs,
            z: 0,
            sheet: font_sheet,
        });
    }
    out
}

/// The inside: tabs, the page's head, its rows and the footer.
fn draw_body(
    view: &View,
    font: &field_command_menu::Font,
    shapes: &mut Vec<Quad>,
    glyphs: &mut Vec<Quad>,
) {
    let width = |text: &[u8], size: f32| field_command_menu::text_width(text, font, size);
    let fit = |text: &[u8], size: f32, room: f32| {
        size.min(size * room.max(1.) / width(text, size).max(1.))
    };
    let line = |y: f32, height: f32, size: f32| y + (height - 24. * size / 18.) / 2.;
    let say = |glyphs: &mut Vec<Quad>, t: &[u8], at: [f32; 2], rgba: [f32; 4], size: f32| {
        glyphs.extend(field_command_menu::text_quads_sized(
            t, at, rgba, font, size,
        ));
    };
    let l = &view.layout;
    let s = l.s;
    let (text, small) = (l.text, l.small);
    let c = &view.colours;

    // The tabs down the side: a bar slides to the open one.
    shapes.push(rect(l.side, fade(c.side, view.opacity)));
    if !view.tabs.is_empty() {
        let at = view.tab_at.clamp(0., (view.tabs.len() - 1) as f32);
        let t0 = l.tab(0);
        let y = t0[1] + at * l.tab_h;
        let bar = [l.side[0], y, l.side[2], y + l.tab_h];
        shapes.push(shade_across(bar, c.cursor_left, c.cursor_right));
        shapes.push(rect(
            [bar[0], bar[1], bar[0] + 2. * s, bar[3]],
            c.cursor_edge,
        ));
        for (k, label) in view.tabs.iter().enumerate() {
            let r = l.tab(k);
            let glow = view.tab_glow.get(k).copied().unwrap_or(0.);
            if glow > 0.01 && k != view.tab_open {
                shapes.push(rect(r, fade(c.hover, glow)));
            }
            let colour = if k == view.tab_open {
                c.text_chosen
            } else {
                blend(c.tab_dim, c.text, glow)
            };
            let size = fit(label, text, r[2] - r[0] - 10. * s);
            say(
                glyphs,
                label,
                [r[0] + 6. * s, line(r[1], l.tab_h, size)],
                colour,
                size,
            );
        }
    }
    let [bx0, _, bx1, _] = l.body;
    let margin = 6. * s;
    let room = bx1 - bx0 - margin * 2.;
    // The head line: where the page sits (or the inspector's tabs) and the
    // place in a long list.
    let head_h = l.search_y.unwrap_or(l.info_y) - l.head_y;
    let mut position_w = 0.;
    if !view.position.is_empty() {
        position_w = width(&view.position, small) + 4. * s;
        say(
            glyphs,
            &view.position,
            [
                bx1 - margin - width(&view.position, small),
                line(l.head_y, head_h, small),
            ],
            c.hint,
            small,
        );
    }
    match &view.preview_tabs {
        Some((tabs, open)) => {
            let mut x = bx0 + margin;
            for (k, label) in tabs.iter().enumerate() {
                let w = width(label, small);
                if k == *open {
                    shapes.push(rect(
                        [
                            x - 3. * s,
                            l.head_y + 1.,
                            x + w + 3. * s,
                            l.head_y + head_h - 1.,
                        ],
                        fade(c.cursor_left, 0.8),
                    ));
                }
                say(
                    glyphs,
                    label,
                    [x, line(l.head_y, head_h, small)],
                    if k == *open { c.text_chosen } else { c.tab_dim },
                    small,
                );
                x += w + 9. * s;
            }
        }
        None => say(
            glyphs,
            &view.page_title,
            [bx0 + margin, line(l.head_y, head_h, text)],
            c.section,
            fit(&view.page_title, text, room - position_w),
        ),
    }
    // The page's own parts slide in from the side they come from.
    let sx = view.slide * SLIDE_DISTANCE * s;
    let ink = |c: [f32; 4]| fade(c, 1. - view.slide.abs() * 0.75);
    if let (Some(y), Some((search, prompt))) = (l.search_y, &view.search) {
        let h = l.info_y - y;
        let r = [bx0 + margin - 2. * s, y + 1., bx1 - margin, y + h - 1.];
        shapes.push(rect(r, fade(c.side, view.opacity)));
        shapes.push(rect([r[0], r[3] - 1., r[2], r[3]], c.rule));
        say(
            glyphs,
            search,
            [bx0 + margin + 2. * s, line(y, h, small)],
            if *prompt { c.text_dim } else { c.notice },
            fit(search, small, room - 4. * s),
        );
    }
    for (i, info) in view.info.iter().enumerate() {
        let y = l.info_y + i as f32 * l.info_h;
        say(
            glyphs,
            info,
            [bx0 + margin + sx, line(y, l.info_h, small)],
            ink(c.info),
            fit(info, small, room),
        );
    }
    // The rows.
    let list_right = if view.scrollbar.is_some() {
        l.list[2] - 6. * s
    } else {
        l.list[2]
    };
    // While the list eases to a scroll its rows sit off their places; a
    // row past the list's ends fades out.
    let shift = view.scroll_shift * l.row_h;
    let row_rect = |i: usize| {
        let r = l.row(i);
        [r[0] + sx, r[1] + shift, list_right + sx, r[3] + shift]
    };
    let shown = |r: [f32; 4]| {
        let over = (l.list[1] - r[1]).max(0.) + (r[3] - l.list[3]).max(0.);
        (1. - over / l.row_h.max(1.)).clamp(0., 1.)
    };
    for (i, row) in view.lines.iter().enumerate() {
        if row.look == Look::Section {
            continue;
        }
        let r = row_rect(i);
        let r = [r[0] + 2. * s, r[1], r[2] - 2. * s, r[3]];
        let seen = shown(r);
        if row.hover > 0.01 && view.selected != Some(i) {
            shapes.push(rect(r, ink(fade(c.hover, row.hover * seen))));
        }
        if row.flash > 0.01 {
            shapes.push(rect(r, ink(fade(c.flash, row.flash * seen))));
        }
    }
    if view.selected.is_some() {
        let y = l.list[1] + view.cursor_at * l.row_h + shift;
        let r = [
            l.list[0] + 2. * s + sx,
            y,
            list_right - 2. * s + sx,
            y + l.row_h,
        ];
        let strength = (if view.focused { 1. } else { 0.5 }) * shown(r);
        // A slow pulse on the edge while the menu has the keys.
        let pulse = if view.motion && view.focused {
            0.65 + 0.35 * view.pulse
        } else {
            1.
        };
        shapes.push(shade_across(
            r,
            ink(fade(c.cursor_left, strength)),
            ink(fade(c.cursor_right, strength)),
        ));
        shapes.push(rect(
            [r[0], r[1], r[0] + 2. * s, r[3]],
            ink(fade(c.cursor_edge, strength * pulse)),
        ));
    }
    for (i, row) in view.lines.iter().enumerate() {
        let r = row_rect(i);
        let seen = shown(r);
        if seen <= 0. {
            continue;
        }
        let ink = |rgba: [f32; 4]| fade(ink(rgba), seen);
        let mid = (r[1] + r[3]) / 2.;
        if row.look == Look::Section {
            let size = small;
            let x = r[0] + 5. * s;
            say(
                glyphs,
                &row.label,
                [x, line(r[1], l.row_h, size)],
                ink(c.section),
                size,
            );
            let end = x + width(&row.label, size) + 5. * s;
            shapes.push(shade_across(
                [end, mid, r[2] - 4. * s, mid + 1.],
                ink(fade(c.section, 0.45)),
                ink(fade(c.section, 0.)),
            ));
            continue;
        }
        let chosen = view.selected == Some(i);
        let hovered = view.hover_row == Some(i);
        // The pin star: gold when pinned, faint under the mouse.
        if row.pinnable && (row.pinned || hovered || chosen) {
            let b = l.star(r);
            let hot = hovered && view.hover_part == Some(RowPart::Star);
            let colour = if row.pinned {
                c.pin
            } else if hot {
                fade(c.pin, 0.8)
            } else {
                c.pin_hint
            };
            star(
                shapes,
                [(b[0] + b[2]) / 2., (b[1] + b[3]) / 2.],
                (b[2] - b[0]) / 2.,
                ink(colour),
            );
        }
        let (label_colour, value_colour) = match (row.look, chosen) {
            (Look::Disabled, _) => (c.text_dim, c.text_dim),
            (Look::Info, _) => (c.text, c.value),
            (_, false) => (c.text, c.value),
            (_, true) => (c.text_chosen, c.text_chosen),
        };
        let label_x = l.label_x(r);
        let right = l.value_right(r);
        let value_w = width(&row.value, text);
        let value_left = if row.adjustable {
            // The value sits in the middle of its stepper, arrows either side.
            let [a, b] = l.stepper(r);
            let room = b - a - 16. * s;
            let size = fit(&row.value, text, room);
            let w = width(&row.value, size);
            let x = (a + b) / 2. - w / 2.;
            say(
                glyphs,
                &row.value,
                [x, line(r[1], l.row_h, size)],
                ink(value_colour),
                size,
            );
            let arrow_h = 3.5 * s;
            let hot = |part| hovered && view.hover_part == Some(part);
            let shade = |part| {
                if hot(part) {
                    c.mark_hot
                } else if chosen || hovered {
                    c.mark
                } else {
                    fade(c.mark, 0.45)
                }
            };
            shapes.push(arrow(
                a + arrow_h + 1.,
                mid,
                arrow_h,
                false,
                ink(shade(RowPart::Less)),
            ));
            shapes.push(arrow(
                b - arrow_h - 1.,
                mid,
                arrow_h,
                true,
                ink(shade(RowPart::More)),
            ));
            a
        } else if let Some(t) = row.toggle {
            // A switch: the track fills with the accent and the knob slides.
            let h = (l.row_h * 0.52).max(4.);
            let w = h * 1.9;
            let track = [right - w, mid - h / 2., right, mid + h / 2.];
            let off = if row.look == Look::Disabled {
                fade(c.track_off, 0.5)
            } else {
                c.track_off
            };
            shapes.push(rect(track, ink(blend(off, c.track_on, t))));
            let inset = (h * 0.16).max(1.);
            let k = h - inset * 2.;
            let x = track[0] + inset + t * (w - inset * 2. - k);
            shapes.push(rect(
                [x, track[1] + inset, x + k, track[3] - inset],
                ink(c.knob),
            ));
            right - w
        } else {
            let mut value_x = right - value_w;
            if !row.value.is_empty() {
                say(
                    glyphs,
                    &row.value,
                    [value_x, line(r[1], l.row_h, text)],
                    ink(value_colour),
                    text,
                );
            }
            if let Some(rgb) = row.swatch {
                let h = (l.row_h * 0.6).max(4.);
                let x1 = value_x - 5. * s;
                let b = [x1 - h, mid - h / 2., x1, mid + h / 2.];
                outline(shapes, b, 1., ink(fade(c.mark, 0.9)));
                shapes.push(rect(
                    [b[0] + 1., b[1] + 1., b[2] - 1., b[3] - 1.],
                    ink([rgb[0], rgb[1], rgb[2], 1.]),
                ));
                value_x = b[0];
            }
            if row.opens {
                let h = 3. * s;
                let x = right + 2. * s;
                shapes.push(stroke(
                    [x, mid - h],
                    [x + h, mid],
                    s,
                    ink(fade(c.mark, 0.8)),
                ));
                shapes.push(stroke(
                    [x + h, mid],
                    [x, mid + h],
                    s,
                    ink(fade(c.mark, 0.8)),
                ));
            }
            value_x
        };
        let room = value_left - 6. * s - label_x;
        say(
            glyphs,
            &row.label,
            [label_x, line(r[1], l.row_h, text)],
            ink(label_colour),
            fit(&row.label, text, room),
        );
    }
    if let Some(i) = view.drop_line {
        let y = l.list[1] + i as f32 * l.row_h;
        shapes.push(rect(
            [l.list[0] + 2. * s, y - 1., list_right - 2. * s, y + 1.],
            c.pin,
        ));
    }
    // The scroll bar beside a list longer than the page.
    if let Some([from, to]) = view.scrollbar {
        let (top, track) = (l.list[1], l.list[3] - l.list[1]);
        let x = l.list[2] - 5. * s;
        let w = 3. * s;
        shapes.push(rect([x, top, x + w, top + track], fade(c.border, 0.2)));
        shapes.push(rect(
            [x, top + track * from, x + w, top + track * to],
            c.border,
        ));
    }
    // The footer: the row's description (or a result), then the keys and
    // the row's code.
    shapes.push(shade_across(
        [
            bx0 + margin,
            l.foot_y - 2. * s,
            bx1 - margin,
            l.foot_y - 2. * s + 1.,
        ],
        c.rule,
        fade(c.rule, 0.),
    ));
    say(
        glyphs,
        &view.description,
        [bx0 + margin, line(l.foot_y, l.foot_h, small)],
        if view.notice { c.notice } else { c.description },
        fit(&view.description, small, room),
    );
    let detail_w = if view.detail.is_empty() {
        0.
    } else {
        let size = fit(&view.detail, small, room * 0.4);
        let w = width(&view.detail, size);
        say(
            glyphs,
            &view.detail,
            [bx1 - margin - w, line(l.hint_y, l.hint_h, size)],
            c.value,
            size,
        );
        w + 8. * s
    };
    say(
        glyphs,
        &view.hints,
        [bx0 + margin, line(l.hint_y, l.hint_h, small)],
        c.hint,
        fit(&view.hints, small, room - detail_w),
    );
}
