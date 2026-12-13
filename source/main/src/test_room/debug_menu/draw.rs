//! Drawing the debug menu's window on the HUD canvas: the frame and title
//! bar with its buttons, the tabs down the side, the page's rows, the
//! footer and the right-click menu. The game's blue menu colours and its
//! system font; plain shapes, no glow.
use super::window::{Button, Layout, RowPart};
use data::sprite_sequence;
use visual::field_command_menu;
use visual::gauge::Draw;

/// One white texel, for the panel, the bars and the arrows.
pub const WHITE: [u8; 4] = [255; 4];

/// Colours (the font's are above 1: its sheet is dim and is brightened).
const PANEL_TOP: [f32; 4] = [0.10, 0.17, 0.38, 1.];
const PANEL_BOTTOM: [f32; 4] = [0.02, 0.04, 0.13, 1.];
const SIDE: [f32; 4] = [0.01, 0.03, 0.10, 0.55];
const TITLE_TOP: [f32; 4] = [0.22, 0.36, 0.75, 1.];
const TITLE_BOTTOM: [f32; 4] = [0.10, 0.18, 0.45, 1.];
const TITLE_IDLE_TOP: [f32; 4] = [0.15, 0.22, 0.42, 1.];
const TITLE_IDLE_BOTTOM: [f32; 4] = [0.07, 0.11, 0.26, 1.];
const BORDER: [f32; 4] = [0.55, 0.72, 1.0, 0.9];
const BORDER_IDLE: [f32; 4] = [0.35, 0.45, 0.65, 0.8];
const RULE: [f32; 4] = [0.45, 0.62, 1.0, 0.45];
const CURSOR_LEFT: [f32; 4] = [0.25, 0.50, 1.0, 0.60];
const CURSOR_RIGHT: [f32; 4] = [0.15, 0.32, 0.90, 0.05];
const CURSOR_EDGE: [f32; 4] = [0.88, 0.95, 1.0, 0.95];
const HOVER: [f32; 4] = [0.45, 0.62, 1.0, 0.16];
const BUTTON_HOVER: [f32; 4] = [0.55, 0.72, 1.0, 0.30];
const CLOSE_HOVER: [f32; 4] = [0.85, 0.20, 0.22, 0.95];
const ICON: [f32; 4] = [0.88, 0.94, 1.0, 1.];
const PIN: [f32; 4] = [1.0, 0.82, 0.30, 1.];
const PIN_HINT: [f32; 4] = [0.75, 0.82, 1.0, 0.45];
const TEXT: [f32; 4] = [1.406, 1.406, 1.406, 1.];
const TEXT_CHOSEN: [f32; 4] = [1.797, 1.797, 1.797, 1.];
const TEXT_DIM: [f32; 4] = [0.781, 0.781, 0.781, 1.];
const VALUE: [f32; 4] = [1.15, 1.30, 1.60, 1.];
const SECTION: [f32; 4] = [0.80, 1.10, 1.70, 1.];
const TAB_DIM: [f32; 4] = [0.95, 1.05, 1.30, 1.];
const INFO: [f32; 4] = [1.05, 1.30, 1.75, 1.];
const SEARCH: [f32; 4] = [1.80, 1.60, 0.85, 1.];
const DESCRIPTION: [f32; 4] = [1.50, 1.56, 1.70, 1.];
const HINT: [f32; 4] = [0.95, 1.05, 1.25, 1.];
const MARK: [f32; 4] = [0.85, 0.92, 1.0, 1.];
const MARK_HOT: [f32; 4] = [1.0, 0.95, 0.60, 1.];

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
}

/// The right-click menu.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ContextView {
    pub rect: [f32; 4],
    pub item_h: f32,
    pub items: Vec<Vec<u8>>,
    pub hover: Option<usize>,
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
}

impl View {
    pub fn visible(&self) -> bool {
        self.appear > 0.
    }
}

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
    let panel = |c: [f32; 4]| fade(c, view.opacity);
    let frame = l.frame();

    // The frame: a light edge round the blue body.
    shapes.push(rect(frame, if view.focused { BORDER } else { BORDER_IDLE }));
    let inner = [frame[0] + 1., frame[1] + 1., frame[2] - 1., frame[3] - 1.];
    shapes.push(shade_down(inner, panel(PANEL_TOP), panel(PANEL_BOTTOM)));
    // The title bar, lit while the menu has the keyboard.
    let title = [
        l.title[0] + 1.,
        l.title[1] + 1.,
        l.title[2] - 1.,
        l.title[3],
    ];
    let (top, bottom) = if view.focused {
        (TITLE_TOP, TITLE_BOTTOM)
    } else {
        (TITLE_IDLE_TOP, TITLE_IDLE_BOTTOM)
    };
    shapes.push(shade_down(title, top, bottom));
    let th = l.title[3] - l.title[1];
    let title_room = l.buttons[0][0] - l.title[0] - 8. * s;
    let title_size = fit(&view.title, l.title_text, title_room);
    say(
        &mut glyphs,
        &view.title,
        [l.title[0] + 5. * s, line(l.title[1], th, title_size)],
        if view.focused { TEXT_CHOSEN } else { TEXT },
        title_size,
    );
    if view.frozen && !l.minimized {
        let frozen = super::text("TIME FROZEN");
        let w = width(&frozen, l.small);
        say(
            &mut glyphs,
            &frozen,
            [l.buttons[0][0] - 6. * s - w, line(l.title[1], th, l.small)],
            SEARCH,
            l.small,
        );
    }
    // Minimize, fill / restore, close.
    for (b, kind) in l
        .buttons
        .iter()
        .zip([Button::Minimize, Button::Maximize, Button::Close])
    {
        let hot = view.button_hover == Some(kind);
        if hot {
            shapes.push(rect(
                *b,
                if kind == Button::Close {
                    CLOSE_HOVER
                } else {
                    BUTTON_HOVER
                },
            ));
        }
        let (cx, cy) = ((b[0] + b[2]) / 2., (b[1] + b[3]) / 2.);
        let h = (b[2] - b[0]) * 0.22;
        let w = s.max(1.);
        match kind {
            Button::Minimize => {
                shapes.push(rect([cx - h, cy + h - w, cx + h, cy + h], ICON));
            }
            Button::Maximize if view.maximized && !l.minimized => {
                let o = h * 0.45;
                outline(
                    &mut shapes,
                    [cx - h + o, cy - h, cx + h, cy + h - o],
                    w,
                    ICON,
                );
                outline(
                    &mut shapes,
                    [cx - h, cy - h + o, cx + h - o, cy + h],
                    w,
                    ICON,
                );
            }
            Button::Maximize => outline(&mut shapes, [cx - h, cy - h, cx + h, cy + h], w, ICON),
            Button::Close => {
                shapes.push(stroke([cx - h, cy - h], [cx + h, cy + h], w * 1.3, ICON));
                shapes.push(stroke([cx - h, cy + h], [cx + h, cy - h], w * 1.3, ICON));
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
    // The right-click menu, over everything.
    if let Some(c) = &view.context {
        shapes.push(rect(c.rect, BORDER));
        let r = c.rect;
        shapes.push(shade_down(
            [r[0] + 1., r[1] + 1., r[2] - 1., r[3] - 1.],
            PANEL_TOP,
            PANEL_BOTTOM,
        ));
        for (i, item) in c.items.iter().enumerate() {
            let y = r[1] + 2. + i as f32 * c.item_h;
            if c.hover == Some(i) {
                shapes.push(shade_across(
                    [r[0] + 2., y, r[2] - 2., y + c.item_h],
                    CURSOR_LEFT,
                    CURSOR_RIGHT,
                ));
            }
            say(
                &mut glyphs,
                item,
                [r[0] + 8. * s, line(y, c.item_h, l.text)],
                if c.hover == Some(i) {
                    TEXT_CHOSEN
                } else {
                    TEXT
                },
                l.text,
            );
        }
    }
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
    vec![
        Draw::Quads {
            quads: shapes,
            z: 0,
            sheet: white,
        },
        Draw::Quads {
            quads: glyphs,
            z: 0,
            sheet: font_sheet,
        },
    ]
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

    // The tabs down the side: a bar slides to the open one.
    shapes.push(rect(l.side, fade(SIDE, view.opacity)));
    if !view.tabs.is_empty() {
        let at = view.tab_at.clamp(0., (view.tabs.len() - 1) as f32);
        let t0 = l.tab(0);
        let y = t0[1] + at * l.tab_h;
        let bar = [l.side[0], y, l.side[2], y + l.tab_h];
        shapes.push(shade_across(bar, CURSOR_LEFT, CURSOR_RIGHT));
        shapes.push(rect([bar[0], bar[1], bar[0] + 2. * s, bar[3]], CURSOR_EDGE));
        for (k, label) in view.tabs.iter().enumerate() {
            let r = l.tab(k);
            if view.tab_hover == Some(k) && k != view.tab_open {
                shapes.push(rect(r, HOVER));
            }
            let colour = if k == view.tab_open {
                TEXT_CHOSEN
            } else {
                TAB_DIM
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
            HINT,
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
                        fade(CURSOR_LEFT, 0.8),
                    ));
                }
                say(
                    glyphs,
                    label,
                    [x, line(l.head_y, head_h, small)],
                    if k == *open { TEXT_CHOSEN } else { TAB_DIM },
                    small,
                );
                x += w + 9. * s;
            }
        }
        None => say(
            glyphs,
            &view.page_title,
            [bx0 + margin, line(l.head_y, head_h, text)],
            SECTION,
            fit(&view.page_title, text, room - position_w),
        ),
    }
    // The page's own parts slide in from the side they come from.
    let sx = view.slide * SLIDE_DISTANCE * s;
    let ink = |c: [f32; 4]| fade(c, 1. - view.slide.abs() * 0.75);
    if let (Some(y), Some((search, prompt))) = (l.search_y, &view.search) {
        let h = l.info_y - y;
        let r = [bx0 + margin - 2. * s, y + 1., bx1 - margin, y + h - 1.];
        shapes.push(rect(r, fade(SIDE, view.opacity)));
        shapes.push(rect([r[0], r[3] - 1., r[2], r[3]], RULE));
        say(
            glyphs,
            search,
            [bx0 + margin + 2. * s, line(y, h, small)],
            if *prompt { TEXT_DIM } else { SEARCH },
            fit(search, small, room - 4. * s),
        );
    }
    for (i, info) in view.info.iter().enumerate() {
        let y = l.info_y + i as f32 * l.info_h;
        say(
            glyphs,
            info,
            [bx0 + margin + sx, line(y, l.info_h, small)],
            ink(INFO),
            fit(info, small, room),
        );
    }
    // The rows.
    let list_right = if view.scrollbar.is_some() {
        l.list[2] - 6. * s
    } else {
        l.list[2]
    };
    let row_rect = |i: usize| {
        let r = l.row(i);
        [r[0] + sx, r[1], list_right + sx, r[3]]
    };
    if let Some(i) = view.hover_row
        && view.lines.get(i).is_some_and(|r| r.look != Look::Section)
        && view.selected != Some(i)
    {
        let r = row_rect(i);
        shapes.push(rect([r[0] + 2. * s, r[1], r[2] - 2. * s, r[3]], ink(HOVER)));
    }
    if view.selected.is_some() {
        let y = l.list[1] + view.cursor_at * l.row_h;
        let r = [
            l.list[0] + 2. * s + sx,
            y,
            list_right - 2. * s + sx,
            y + l.row_h,
        ];
        let strength = if view.focused { 1. } else { 0.5 };
        shapes.push(shade_across(
            r,
            ink(fade(CURSOR_LEFT, strength)),
            ink(fade(CURSOR_RIGHT, strength)),
        ));
        shapes.push(rect(
            [r[0], r[1], r[0] + 2. * s, r[3]],
            ink(fade(CURSOR_EDGE, strength)),
        ));
    }
    for (i, row) in view.lines.iter().enumerate() {
        let r = row_rect(i);
        let mid = (r[1] + r[3]) / 2.;
        if row.look == Look::Section {
            let size = small;
            let x = r[0] + 5. * s;
            say(
                glyphs,
                &row.label,
                [x, line(r[1], l.row_h, size)],
                ink(SECTION),
                size,
            );
            let end = x + width(&row.label, size) + 5. * s;
            shapes.push(shade_across(
                [end, mid, r[2] - 4. * s, mid + 1.],
                ink(fade(SECTION, 0.45)),
                ink(fade(SECTION, 0.)),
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
                PIN
            } else if hot {
                fade(PIN, 0.8)
            } else {
                PIN_HINT
            };
            star(
                shapes,
                [(b[0] + b[2]) / 2., (b[1] + b[3]) / 2.],
                (b[2] - b[0]) / 2.,
                ink(colour),
            );
        }
        let (label_colour, value_colour) = match (row.look, chosen) {
            (Look::Disabled, _) => (TEXT_DIM, TEXT_DIM),
            (Look::Info, _) => (TEXT, VALUE),
            (_, false) => (TEXT, VALUE),
            (_, true) => (TEXT_CHOSEN, TEXT_CHOSEN),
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
                    MARK_HOT
                } else if chosen || hovered {
                    MARK
                } else {
                    fade(MARK, 0.45)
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
        } else {
            if !row.value.is_empty() {
                say(
                    glyphs,
                    &row.value,
                    [right - value_w, line(r[1], l.row_h, text)],
                    ink(value_colour),
                    text,
                );
            }
            if row.opens {
                let h = 3. * s;
                let x = right + 2. * s;
                shapes.push(stroke([x, mid - h], [x + h, mid], s, ink(fade(MARK, 0.8))));
                shapes.push(stroke([x + h, mid], [x, mid + h], s, ink(fade(MARK, 0.8))));
            }
            right - value_w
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
            PIN,
        ));
    }
    // The scroll bar beside a list longer than the page.
    if let Some([from, to]) = view.scrollbar {
        let (top, track) = (l.list[1], l.list[3] - l.list[1]);
        let x = l.list[2] - 5. * s;
        let w = 3. * s;
        shapes.push(rect([x, top, x + w, top + track], fade(BORDER, 0.2)));
        shapes.push(rect(
            [x, top + track * from, x + w, top + track * to],
            BORDER,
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
        RULE,
        fade(RULE, 0.),
    ));
    say(
        glyphs,
        &view.description,
        [bx0 + margin, line(l.foot_y, l.foot_h, small)],
        if view.notice { SEARCH } else { DESCRIPTION },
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
            VALUE,
            size,
        );
        w + 8. * s
    };
    say(
        glyphs,
        &view.hints,
        [bx0 + margin, line(l.hint_y, l.hint_h, small)],
        HINT,
        fit(&view.hints, small, room - detail_w),
    );
}
