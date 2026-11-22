//! Settings (Game Settings on the ribbon): motion, text size, sound,
//! Advanced mode, the game and mods folders, the panels, and the keys. A
//! settings list: each row its name and a line on what it does at the left,
//! its control at the right, in sections; two columns when the window is
//! wide enough, one scrolled column when it is not.
use super::theme::{self, Btn, Ctx, Icon};
use super::workshop::Motion;
use super::{Kit, Layout, Rect, Ui};
use crate::launcher::paint::Face;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// How far the page can scroll (design pixels), from the last drawing.
static MOST: AtomicU32 = AtomicU32::new(0);

pub fn wheel(k: &mut Kit, by: f32) {
    let most = MOST.load(Relaxed) as f32;
    k.settings_scroll = (k.settings_scroll - by * 60.).clamp(0., most);
}

/// The space between sections, a row's padding, a section's title band.
const GAP: f32 = 22.;
const PAD: f32 = 20.;
const HEAD: f32 = 44.;

/// A row's text: its name and what it does, wrapped to `w`; the height.
fn row_text(c: &mut Ctx, at: [f32; 2], w: f32, name: &str, help: &str, draw: bool) -> f32 {
    if draw {
        c.write(Face::Body, 14.5, at, 0., name, theme::INK, 1.);
    }
    let h = if help.is_empty() {
        0.
    } else if draw {
        let y = at[1] + c.t(14.5) * 1.5;
        c.para(Face::Plain, 13., [at[0], y], w, help, theme::SOFT, 4)
    } else {
        let s = c.t(13.);
        let lines = crate::launcher::wrap(c.p, Face::Plain, s, help, w)
            .len()
            .min(4);
        lines as f32 * s * 1.4
    };
    c.t(14.5) * 1.5 + h
}

/// A control at a row's right.
#[derive(Clone)]
enum Control<'a> {
    Chips(Vec<(&'a str, bool, Ui)>),
    Steps(String, Option<Ui>, Option<Ui>),
    Toggle(bool, Ui, &'static str),
    Button(&'a str, Icon, Ui),
}

impl Control<'_> {
    fn width(&self, c: &mut Ctx) -> f32 {
        match self {
            Control::Chips(chips) => {
                chips
                    .iter()
                    .map(|(l, _, _)| c.chip_width(l) + 6.)
                    .sum::<f32>()
                    - 6.
            }
            Control::Steps(..) => 130.,
            Control::Toggle(..) => 46.,
            Control::Button(label, ..) => c.measure(Face::Body, 14., label) + 56.,
        }
    }

    fn draw(self, c: &mut Ctx, x: f32, y: f32) {
        match self {
            Control::Chips(chips) => {
                let mut cx = x;
                for (label, on, act) in chips {
                    let w = c.chip_width(label);
                    c.chip([cx, y, w, 30.], label, on, Some(act));
                    cx += w + 6.;
                }
            }
            Control::Steps(value, less, more) => {
                c.icon_button([x, y, 32., 30.], Icon::Down, "Smaller", false, less);
                let ty = c.mid(y, 30., 14.);
                c.write(Face::Body, 14., [x + 65., ty], 0.5, &value, theme::INK, 1.);
                c.icon_button([x + 98., y, 32., 30.], Icon::Up, "Larger", false, more);
            }
            Control::Toggle(on, act, key) => c.toggle([x, y + 3., 46., 24.], on, act, key),
            Control::Button(label, icon, act) => {
                let w = c.measure(Face::Body, 14., label) + 56.;
                c.button(
                    [x, y - 2., w, 34.],
                    label,
                    Some(icon),
                    Btn::Plain,
                    Some(act),
                );
            }
        }
    }
}

/// One row of a settings list.
type Row<'a> = (&'a str, &'a str, Control<'a>, Option<&'a str>);

/// One settings row inside a section `w` wide at `x`: the text at the left
/// and the control at the right (under the text when the two do not fit
/// side by side), with a value (a folder) under the text. Its height;
/// drawn only when `draw`.
fn row(c: &mut Ctx, [x, y, w]: [f32; 3], (name, help, control, value): Row, draw: bool) -> f32 {
    let cw = control.width(c);
    let side = w - 2. * PAD - cw - 24. >= 200.;
    let text_w = if side {
        w - 2. * PAD - cw - 24.
    } else {
        w - 2. * PAD
    };
    let mut h = row_text(c, [x + PAD, y + 14.], text_w, name, help, draw) + 26.;
    if let Some(value) = value {
        if draw {
            let at = [x + PAD, y + h - 12.];
            c.fit_lines(Face::Plain, 13., at, w - 2. * PAD, 36., value, theme::INK);
        }
        h += 38.;
    }
    if side {
        h = h.max(62.);
        if draw {
            control.draw(c, x + w - PAD - cw, y + 16.);
        }
    } else {
        if draw {
            control.draw(c, x + PAD, y + h - 8.);
        }
        h += 42.;
    }
    if draw {
        c.fill([x + PAD, y + h - 1., w - 2. * PAD, 1.], theme::LINE, 0.7);
    }
    h
}

/// A panel cut off at the list's bottom (what is past it scrolls in).
fn clip(r: Rect, bottom: f32) -> Rect {
    [r[0], r[1], r[2], r[3].min(bottom + 2. - r[1]).max(0.)]
}

/// A section: its title and rows, at `y` in a column at `x`, `w` wide; its
/// height. Rows are drawn only where they show whole between the span's
/// top and bottom.
fn section(
    c: &mut Ctx,
    [x, y, w]: [f32; 3],
    [top, bottom]: [f32; 2],
    title: &str,
    rows: Vec<Row>,
) -> f32 {
    // Measured first, so the panel goes under its rows.
    let heights: Vec<f32> = rows
        .iter()
        .map(|r| row(c, [x, 0., w], r.clone(), false))
        .collect();
    let h = HEAD + heights.iter().sum::<f32>() + 6.;
    if y + h > top && y < bottom {
        c.panel(clip([x, y, w, h], bottom), theme::PANEL);
    }
    if y + 10. >= top && y + HEAD <= bottom {
        c.label([x + PAD, y + 18.], title);
    }
    let mut ry = y + HEAD - 8.;
    for (r, rh) in rows.into_iter().zip(heights) {
        if ry >= top - 1. && ry + rh <= bottom + 1. {
            row(c, [x, ry, w], r, true);
        }
        ry += rh;
    }
    h
}

pub fn draw(k: &Kit, c: &mut Ctx) {
    let m = Layout::of(k).center;
    let x = m[0] + 40.;
    let avail = m[2] - 80.;
    let two = avail >= 980.;
    let col = if two {
        ((avail - GAP) / 2.).min(640.)
    } else {
        avail.min(760.)
    };
    let head_h = 100.;
    let (top, bottom) = (m[1] + head_h, m[1] + m[3] - 34.);
    let scroll = k.settings_scroll;
    let span = [top, bottom];
    let dir = crate::launcher::install::data_dir();
    let game = crate::launcher::install::load_settings(&dir)
        .game_folder
        .map_or_else(
            || "Not found yet".to_owned(),
            |f| crate::launcher::plain(&f),
        );
    let projects = crate::launcher::plain(&k.mods_dir);
    let exports = crate::launcher::plain(&super::actions::exports_dir(k));
    let motion = |label, m: Motion| (label, k.store.motion == m, Ui::Motion(m));
    let hz = format!("Display ({} Hz)", super::display_hz());
    let fps = |label, n: u32| (label, k.store.view_fps == n, Ui::ViewFps(n));
    let look = vec![
        (
            "3D view frame rate",
            "How smooth the 3D views move: as fast as the display refreshes, or a rate of your own.",
            Control::Chips(vec![
                fps(hz.as_str(), 0),
                fps("60", 60),
                fps("120", 120),
                fps("144", 144),
            ]),
            None,
        ),
        (
            "Sound while scrubbing",
            "Sounds play as the timeline's playhead is dragged over them.",
            Control::Toggle(k.store.scrub_sound, Ui::ToggleScrubSound, "scrub-sound"),
            None,
        ),
        (
            "Motion",
            "How much moves: as Windows is set, less, or all of it.",
            Control::Chips(vec![
                motion("Follow Windows", Motion::System),
                motion("Reduce", Motion::Reduced),
                motion("Full", Motion::Full),
            ]),
            None,
        ),
        (
            "Text size",
            "The size of the Studio's words, from 90% to 130%.",
            Control::Steps(
                format!("{}%", k.store.text_scale),
                (k.store.text_scale > 90).then_some(Ui::TextSize(-10)),
                (k.store.text_scale < 130).then_some(Ui::TextSize(10)),
            ),
            None,
        ),
        (
            "Sound",
            "A soft chime on export and a tick on switches. Off by default.",
            Control::Toggle(k.store.sound, Ui::Sound(!k.store.sound), "sound"),
            None,
        ),
        (
            "Advanced",
            "Shows raw data: a recipe's own text in the Studio.",
            Control::Toggle(
                k.store.advanced,
                Ui::Advanced(!k.store.advanced),
                "advanced",
            ),
            None,
        ),
    ];
    let folders = vec![
        (
            "Game folder",
            "Where the game is installed. Its files are read, never changed.",
            Control::Button("Run the quickstart", Icon::Search, Ui::RerunSetup),
            Some(game.as_str()),
        ),
        (
            "Projects folder",
            "Where new projects are saved and listed. Projects already made stay where they are.",
            Control::Button("Change...", Icon::Folder, Ui::ProjectsFolderBrowse),
            Some(projects.as_str()),
        ),
        (
            "Exports folder",
            "Where Export writes a project's .kh2mod file.",
            Control::Button("Change...", Icon::Folder, Ui::ExportsFolderBrowse),
            Some(exports.as_str()),
        ),
        (
            "Panels",
            "Drag a panel's edge to size it. The Explorer, Properties and Output close with their X and come back from the View menu; Reset puts them and their sizes back.",
            Control::Button("Reset layout", Icon::Restore, Ui::ResetLayout),
            None,
        ),
    ];
    // Two columns: the look on the left, the folders and keys on the right;
    // one column: all of them under each other.
    let mut ly = top - scroll;
    ly += section(c, [x, ly, col], span, "Look and feel", look) + GAP;
    let (rx, mut ry) = if two {
        (x + col + GAP, top - scroll)
    } else {
        (x, ly)
    };
    ry += section(c, [rx, ry, col], span, "Game and mods", folders) + GAP;
    // The keys under the shorter column.
    let (kx, ky) = if two { (x, ly) } else { (x, ry) };
    let keys_h = HEAD + 6. * 26. + 10.;
    if ky + keys_h > top && ky < bottom {
        c.panel(clip([kx, ky, col, keys_h], bottom), theme::PANEL);
        if ky + 10. >= top {
            c.label([kx + PAD, ky + 18.], "Keys");
        }
    }
    let keys = [
        ("Ctrl+K", "Search and go anywhere"),
        ("Ctrl+N / Ctrl+O", "New project / open a project"),
        ("F5", "Play"),
        ("Ctrl+Z / Ctrl+Y", "Undo / redo in the Studio"),
        ("Ctrl+1 to 4", "Home, Projects, Editor, Export"),
        ("Tab, Enter, Esc", "Move, press, leave"),
    ];
    for (i, (key, what)) in keys.iter().enumerate() {
        let y = ky + HEAD + i as f32 * 26.;
        if y < top || y + 20. > bottom {
            continue;
        }
        c.write(Face::Mono, 13., [kx + PAD, y], 0., key, theme::SKY, 1.);
        let what = c.fit(Face::Plain, 13.5, what, col - 2. * PAD - 170.);
        c.write(
            Face::Plain,
            13.5,
            [kx + PAD + 170., y],
            0.,
            &what,
            theme::SOFT,
            1.,
        );
    }
    let end = if two {
        (ly + keys_h).max(ry)
    } else {
        ry + keys_h + GAP
    } - GAP;
    let most = (end + scroll - bottom).max(0.);
    MOST.store(most as u32, Relaxed);
    // The heading over anything scrolled under it.
    c.fill([m[0], m[1], m[2], head_h - 8.], theme::BG, 1.);
    c.write(
        Face::Bold,
        26.,
        [x, m[1] + 24.],
        0.,
        "Settings",
        theme::INK,
        1.,
    );
    c.write(
        Face::Plain,
        14.,
        [x, m[1] + 62.],
        0.,
        "How the Studio looks and works. Changes are kept at once.",
        theme::SOFT,
        1.,
    );
    let right = x + if two { 2. * col + GAP } else { col };
    if most > 0. && scroll < most {
        c.write(
            Face::Plain,
            12.,
            [right, bottom + 10.],
            1.,
            "More below: scroll",
            theme::FAINT,
            1.,
        );
    }
    let note = c.fit(
        Face::Plain,
        12.,
        "Mythril Studio · an unofficial fan project, not affiliated with Square Enix or Disney. About has more.",
        right - x - 140.,
    );
    c.write(
        Face::Plain,
        12.,
        [x, bottom + 10.],
        0.,
        &note,
        theme::FAINT,
        1.,
    );
}
