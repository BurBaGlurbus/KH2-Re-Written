//! The launcher's screens drawn with KINGDOM HEARTS HD 1.5+2.5 ReMIX's own
//! menus (`collection_menu`), once the install's art is read:
//!
//! - the quick start on the first-run menu (`initialsetting.l2d` layout 1:
//!   title node 2, panel node 10, rows 21/23/25 under node 20 (sequence
//!   105), the Yes/No buttons 31/33 under node 30 (sequence 107), the help
//!   line node 35, the key help node 3, the finger cursor sequence 104);
//! - every other screen on the settings menu (`setting_1525.l2d`: layout
//!   100 background and title band, layout 150 frame and panel, its row
//!   anchors at x -430 from y -147 about 24 apart with the row button
//!   sequence 210 (0 plain, 3 refused, 4 chosen, its text at (6, -8) in
//!   size 14), the light cursor sequence 101 at a row + (196, -10), the
//!   description node 182).
//!
//! Positions are the layouts' own [Ghidra trace, private spec
//! launcher-menu-20261107 §2, §3]. Where this launcher shows something the
//! original's screens do not (a progress bar, a folder path, more rows than
//! the main menu's seven), it is placed in the same frame [launcher
//! design]; the finger's place beside a row is not traced [inference].
use super::collection_menu::{self, Art, Sheet, to_design};
use super::*;
use data::l2d_play::{Block, DrawText};

/// The settings menu's row anchors (layout 150, nodes 161..167).
const ROW_X: f32 = -430.;
const ROW_Y: f32 = -147.;
const ROW_STEP: f32 = 145. / 6.;
/// Rows shown before the list scrolls: as many as fit above the frame's
/// lower rule [launcher design; the main menu has seven].
const ROWS: usize = 13;
/// Sequence 210's plain bar (group 16): x0, y0, x1, y1.
const BAR: [f32; 4] = [-4., -13., 202., 11.];
/// Sequence 210's text layer and the row text slots (size 14, align 0,
/// edge 1).
const ROW_TEXT: ([f32; 2], f32) = ([6., -8.], 14.);
/// The light cursor beside a row (0x1401675b0).
const LIGHT_AT: [f32; 2] = [196., -10.];
/// The right-hand panel's text column [launcher design, inside layout 150's
/// frame].
const BODY: [f32; 3] = [-180., -150., 620.];
const BODY_SIZE: f32 = 14.;
/// The first-run menu's rows and buttons (sequences 105 and 107).
const QUICK_ROWS: [u16; 3] = [21, 23, 25];
const QUICK_BUTTONS: [u16; 2] = [31, 33];
const QUICK_ROW: [f32; 4] = [0., 0., 171., 25.];
const QUICK_BUTTON: [f32; 4] = [0., 0., 91., 23.];

/// Keys for the sequences this screen plays (their clocks).
const KEY_ROWS: u32 = 1000;
const KEY_NODES: u32 = 2000;
const KEY_CURSOR: u32 = 3000;

/// Whether this screen is the quick start's, on the first-run menu.
pub(super) fn quick(l: &Launcher) -> bool {
    matches!(l.screen, Screen::Ask(_)) || (l.quick && matches!(l.screen, Screen::Pick))
}

/// The row slots of the current screen: their anchors (logical) and the
/// rectangle a row covers from its anchor.
pub(super) fn slots(l: &Launcher) -> (Vec<[f32; 2]>, [f32; 4]) {
    if quick(l) {
        let (ids, rect): (&[u16], _) = if matches!(l.screen, Screen::Ask(_)) {
            (&QUICK_BUTTONS, QUICK_BUTTON)
        } else {
            (&QUICK_ROWS, QUICK_ROW)
        };
        let anchors = ids
            .iter()
            .filter_map(|&id| l.menu.node_position(Sheet::Initial, 1, id))
            .collect();
        return (anchors, rect);
    }
    let top = ROW_Y + said(l) as f32 * ROW_STEP;
    let anchors = (0..ROWS)
        .map(|k| [ROW_X, top + k as f32 * ROW_STEP])
        .take_while(|a| a[1] <= ROW_Y + (ROWS - 1) as f32 * ROW_STEP)
        .collect();
    (anchors, BAR)
}

/// Rows the list starts below (none: the rows stand on the left and the
/// screen's text on the right).
fn said(_l: &Launcher) -> usize {
    0
}

/// Slot `k`'s rectangle in the design space, for the mouse.
pub(super) fn slot_rect(l: &Launcher, k: usize) -> Option<[f32; 4]> {
    let (anchors, r) = slots(l);
    let a = anchors.get(k)?;
    let [x0, y0] = to_design([a[0] + r[0], a[1] + r[1]]);
    let [x1, y1] = to_design([a[0] + r[2], a[1] + r[3]]);
    Some([x0, y0, x1 - x0, y1 - y0])
}

/// A text slot's own style: size, align, edge and colour factors.
fn slot_style(art: &Art, sheet: Sheet, t: &DrawText) -> (f32, u8, u8, [f32; 4]) {
    let file = art.file(sheet);
    match t.slot.and_then(|s| file.texts.get(s)) {
        Some(s) => {
            let c = s.color;
            let base = [
                f32::from(c[0]) * 2. / 255.,
                f32::from(c[1]) * 2. / 255.,
                f32::from(c[2]) * 2. / 255.,
                f32::from(c[3]) / 255.,
            ];
            (
                f32::from(s.size.max(1)) * t.scale[0],
                s.align,
                s.edge,
                std::array::from_fn(|i| base[i] * t.color[i]),
            )
        }
        None => (ROW_TEXT.1, 0, 1, t.color),
    }
}

/// Writes `text` at the k-th text anchor of `texts`, in its slot's style.
fn write(art: &Art, f: &mut Ui2dFrame, sheet: Sheet, texts: &[DrawText], k: usize, text: &str) {
    if let Some(t) = texts.iter().find(|t| t.layer == k) {
        let (size, align, edge, color) = slot_style(art, sheet, t);
        art.text(f, text, t.at, size, align, color, edge);
    }
}

pub(super) fn draw(l: &mut Launcher, p: &mut Paint, f: &mut Ui2dFrame, dt: f32) {
    l.menu.advance(dt);
    if quick(l) {
        draw_quick(l, f);
    } else {
        draw_settings(l, p, f);
    }
}

/// The quick start on the first-run menu: its window opens (anim 1 of the
/// root node 1 and the title band, 20 frames) and the rows, buttons and
/// texts compose under it.
fn draw_quick(l: &mut Launcher, f: &mut Ui2dFrame) {
    let ask = matches!(l.screen, Screen::Ask(_));
    let detail = l
        .items
        .get(l.cursor)
        .and_then(|i| i.detail.clone())
        .unwrap_or_default();
    let step = if ask {
        "Preload all assets for less lag?"
    } else {
        "Step 1 of 2: the game folder"
    };
    let menu = &mut l.menu;
    let mut node = |f: &mut Ui2dFrame, id: u16, anim: usize, under: Option<Block>| {
        menu.node(
            f,
            KEY_NODES + u32::from(id),
            Sheet::Initial,
            (1, id),
            anim,
            under,
        )
    };
    let (_, root) = node(f, 1, 1, None);
    let (panel, _) = node(f, 10, 0, root);
    let (_, group) = node(f, if ask { 30 } else { 20 }, 0, root);
    let rows_root = if ask { group } else { group.or(root) };
    let (help, _) = node(f, 35, 0, if ask { root } else { group });
    let (band, _) = node(f, 2, 1, None);
    let (keys, _) = node(f, 3, 1, None);
    let Some(art) = &l.menu.art else { return };
    write(art, f, Sheet::Initial, &band, 0, "QUICK START");
    write(art, f, Sheet::Initial, &help, 0, step);
    // The cursor's description in the panel, wrapped to it [launcher
    // design: the first-run menu's panel line holds one short label].
    if let Some(t) = panel.iter().find(|t| t.layer == 0) {
        let (size, align, edge, color) = slot_style(art, Sheet::Initial, t);
        for (n, line) in art.wrap(&detail, size, 230.).iter().take(3).enumerate() {
            let at = [t.at[0], t.at[1] + n as f32 * (size + 6.)];
            art.text(f, line, at, size, align, color, edge);
        }
    }
    write(
        art,
        f,
        Sheet::Initial,
        &keys,
        0,
        "Enter  Decide      Esc  Back      F1  Controls",
    );
    let ids: &[u16] = if ask { &QUICK_BUTTONS } else { &QUICK_ROWS };
    let rows = visible_rows(l);
    let mut cursor_at = None;
    for (k, &id) in ids.iter().enumerate().take(rows) {
        let i = l.scroll + k;
        let Some(item) = l.items.get(i).cloned() else {
            continue;
        };
        let on = i == l.cursor;
        let (mut texts, _) = l.menu.node(
            f,
            KEY_ROWS + u32::from(id),
            Sheet::Initial,
            (1, id),
            if on { 4 } else { 0 },
            rows_root,
        );
        let Some(art) = &l.menu.art else { return };
        if item.action.is_none() {
            for t in &mut texts {
                t.color = t.color.map(|c| c * 0.5);
            }
        }
        write(art, f, Sheet::Initial, &texts, 0, &item.label);
        if on {
            cursor_at = l.menu.node_position(Sheet::Initial, 1, id);
        }
    }
    // The finger beside the chosen row [inference: its place is set by
    // code not traced].
    if let Some([x, y]) = cursor_at {
        l.menu.sequence(
            f,
            KEY_CURSOR,
            Sheet::Initial,
            104,
            0,
            [x - 36., y - 1.],
            None,
            [1.; 4],
        );
    }
}

/// Every other screen on the settings menu: the background and title band
/// (layout 100) stay; the frame (node 151, its rows' parent) and panel
/// (node 152: the divider 181 and the description 182) slide and fade in
/// with each screen (anim 1: 19 and 16 frames).
fn draw_settings(l: &mut Launcher, p: &mut Paint, f: &mut Ui2dFrame) {
    for id in [101u16, 102, 103] {
        l.menu.node(
            f,
            collection_menu::KEEP + u32::from(id),
            Sheet::Settings,
            (100, id),
            1,
            None,
        );
    }
    let (_, frame) = l
        .menu
        .node(f, KEY_NODES + 151, Sheet::Settings, (150, 151), 1, None);
    let (_, panel) = l
        .menu
        .node(f, KEY_NODES + 152, Sheet::Settings, (150, 152), 1, None);
    l.menu
        .node(f, KEY_NODES + 181, Sheet::Settings, (150, 181), 0, panel);
    let (description, _) = l
        .menu
        .node(f, KEY_NODES + 182, Sheet::Settings, (150, 182), 0, panel);
    let subtitle = match &l.screen {
        Screen::Settings(_) => String::new(),
        Screen::Guide(_) => "Controls".into(),
        Screen::Pick => "Game folder".into(),
        Screen::Browse(None) => browse_heading().into(),
        Screen::Browse(Some(_)) => "Browse".into(),
        Screen::BrowseIso(..) => "Skate 3 disc".into(),
        Screen::Preloading(..) => "Preloading".into(),
        Screen::Check(_) => "Checking the game".into(),
        Screen::Tests(_) => "Tests".into(),
        Screen::Bosses(_) => "Bosses".into(),
        Screen::Loading(run, _) => format!("Loading {}", run.name),
        Screen::Problem { title, .. } => title.clone(),
        Screen::Ask(_) | Screen::Boot => String::new(),
    };
    // The screen's own text fades with its panel.
    let fade = panel.map_or(1., |b| b.c[3].clamp(0., 1.));
    let Some(art) = &l.menu.art else { return };
    if !subtitle.is_empty() {
        art.text(f, &subtitle, [ROW_X, -175.], 15., 0, [1., 1., 1., fade], 1);
    }
    // The cursor's description in the panel (node 182, centred lines).
    let detail = l
        .items
        .get(l.cursor)
        .and_then(|i| i.detail.clone())
        .unwrap_or_default();
    if let Some(t) = description.first() {
        let (size, _, edge, color) = slot_style(art, Sheet::Settings, t);
        for (n, line) in art.wrap(&detail, size, 560.).iter().take(3).enumerate() {
            let at = [t.at[0], t.at[1] + n as f32 * (size + 6.)];
            art.text(f, line, at, size, 3, color, edge);
        }
    }
    body(l, p, f, fade);
    // The rows, under the frame.
    let (anchors, _) = slots(l);
    let rows = anchors.len().min(l.items.len().saturating_sub(l.scroll));
    let mut cursor_at = None;
    for (k, anchor) in anchors.iter().enumerate().take(rows) {
        let i = l.scroll + k;
        let item = l.items[i].clone();
        let on = i == l.cursor;
        let anim = match (item.action.is_some(), on) {
            (false, _) => 3,
            (true, true) => 4,
            (true, false) => 0,
        };
        let texts = l.menu.sequence(
            f,
            KEY_ROWS + k as u32,
            Sheet::Settings,
            210,
            anim,
            *anchor,
            frame,
            [1.; 4],
        );
        let Some(art) = &l.menu.art else { return };
        if let Some(t) = texts.first() {
            let label = fit(art, &item.label, ROW_TEXT.1, 180.);
            art.text(f, &label, t.at, ROW_TEXT.1, 0, t.color, 1);
        }
        if let Some(tag) = item.tag {
            let at = [anchor[0] + 196., anchor[1] + ROW_TEXT.0[1]];
            let gold = [1., 0.85, 0.45, fade];
            let white = [1., 1., 1., fade];
            art.text(f, tag, at, ROW_TEXT.1, 6, if on { gold } else { white }, 1);
        }
        if on {
            cursor_at = Some(*anchor);
        }
    }
    let Some(art) = &l.menu.art else { return };
    let white = [1., 1., 1., fade];
    if l.scroll > 0 {
        art.text(f, "↑", [ROW_X + 99., ROW_Y - 22.], 12., 3, white, 1);
    }
    if l.scroll + rows < l.items.len()
        && let Some(last) = anchors.last()
    {
        art.text(f, "↓", [last[0] + 99., last[1] + 12.], 12., 3, white, 1);
    }
    let hints = match l.screen {
        Screen::Tests(_) => "Enter  Start      F2  Folder      F1  Controls      Esc  Quit",
        Screen::Pick | Screen::Settings(_) => "Enter  Decide      F1  Controls      Esc  Back",
        Screen::Preloading(..) => "Enter  Skip",
        _ => "Enter  Decide      Esc  Back",
    };
    art.text(f, hints, [470., 208.], 12., 6, [1.; 4], 1);
    if let Screen::Tests(b) | Screen::Settings(b) = &l.screen
        && let Some(id) = &b.build_id
    {
        art.text(
            f,
            &format!("build {id}"),
            [-470., 208.],
            12.,
            0,
            [0.7, 0.7, 0.7, 1.],
            1,
        );
    }
    if let Some([x, y]) = cursor_at {
        l.menu
            .light_cursor(f, KEY_CURSOR, [x + LIGHT_AT[0], y + LIGHT_AT[1]]);
    }
}

/// `text` cut with "…" to fit `width`.
fn fit(art: &Art, text: &str, size: f32, width: f32) -> String {
    if art.measure(text, size) <= width {
        return text.to_owned();
    }
    let mut s: Vec<char> = text.chars().collect();
    while !s.is_empty() {
        s.pop();
        let t: String = s.iter().collect::<String>() + "...";
        if art.measure(&t, size) <= width {
            return t;
        }
    }
    String::new()
}

/// The right-hand panel's text: a problem, a path, progress, the controls.
fn body(l: &Launcher, p: &Paint, f: &mut Ui2dFrame, fade: f32) {
    let Some(art) = &l.menu.art else { return };
    let [x, mut y, width] = BODY;
    let line = BODY_SIZE + 8.;
    let say = |f: &mut Ui2dFrame, y: &mut f32, text: &str, color: [f32; 4]| {
        for l in art.wrap(text, BODY_SIZE, width) {
            art.text(f, &l, [x, *y], BODY_SIZE, 0, color, 1);
            *y += line;
        }
        *y += 6.;
    };
    let white = [1., 1., 1., fade];
    let grey = [0.75, 0.75, 0.75, fade];
    match &l.screen {
        Screen::Problem { lines, .. } => {
            for t in lines {
                say(f, &mut y, t, white);
            }
        }
        Screen::Browse(Some(path)) | Screen::BrowseIso(Some(path), _) => {
            say(f, &mut y, &plain(path), grey)
        }
        Screen::Pick => say(
            f,
            &mut y,
            "Select the folder KINGDOM HEARTS -HD 1.5+2.5 ReMIX- is installed in.",
            white,
        ),
        Screen::Settings(b) => say(f, &mut y, &plain(&b.folder), grey),
        Screen::Check(job) => {
            say(f, &mut y, &plain(&job.folder), grey);
            if job.scanning.load(Ordering::Relaxed) {
                let (done, total) = (
                    job.progress.load(Ordering::Relaxed),
                    job.total.load(Ordering::Relaxed).max(1),
                );
                let t = done as f32 / total as f32;
                bar(art, p, f, [x, y, width], t);
                y += 14.;
                say(
                    f,
                    &mut y,
                    &format!(
                        "Reading the game files once: {:.0}%  ({:.1} of {:.1} GB)",
                        t * 100.,
                        gb(done),
                        gb(total)
                    ),
                    white,
                );
            }
        }
        Screen::Preloading(job, _) => {
            say(
                f,
                &mut y,
                "Reading the game files so they load without a pause.",
                white,
            );
            bar(art, p, f, [x, y, width], job.progress());
            y += 14.;
            let done = job.done_bytes.load(Ordering::Relaxed);
            let mut text = format!(
                "{:.0}%  ({:.1} of {:.1} GB)",
                job.progress() * 100.,
                gb(done),
                gb(job.total_bytes)
            );
            if job.skipped_bytes > 0 {
                text.push_str(&format!(
                    "   {:.1} GB left out to fit this PC's memory",
                    gb(job.skipped_bytes)
                ));
            }
            say(f, &mut y, &text, white);
        }
        Screen::Loading(..) => say(f, &mut y, &".".repeat(1 + (l.now * 3.) as usize % 3), white),
        Screen::Guide(_) => {
            let columns = [x, x + 150., x + 400.];
            for (cx, head) in columns.iter().zip(["", "Keyboard", "Controller"]) {
                art.text(f, head, [*cx, y], 13., 0, grey, 1);
            }
            for (row, cells) in GUIDE_CONTROLS.iter().enumerate() {
                let cy = y + 24. + row as f32 * 21.;
                for (cx, cell) in columns.iter().zip(cells) {
                    art.text(f, cell, [*cx, cy], 13., 0, white, 1);
                }
            }
        }
        _ => {}
    }
}

fn bar(art: &Art, p: &Paint, f: &mut Ui2dFrame, [x, y, w]: [f32; 3], t: f32) {
    art.rect(p, f, [x, y, w, 3.], [0.1, 0.1, 0.1, 0.9]);
    art.rect(
        p,
        f,
        [x, y, w * t.clamp(0., 1.), 3.],
        [0.91, 0.77, 0.37, 1.],
    );
}
