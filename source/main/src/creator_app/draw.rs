//! The Creator Kit window's drawing: the toolbar, the explorer, the
//! properties, the middle (what the selection is, and an attack's
//! timeline), the status line, and the pick-list and name prompt over them.
//! Flat panels in the launcher's colours, with the launcher's painter.
use super::{
    CARD_H, EXPLORER_W, HELP_Y, Kind, Kit, NodeKind, PICK, PICK_ROW, PICK_ROWS, PICK_TOP, PROP_ROW,
    PROP_ROWS, PROP_TOP, PROP_VALUE_X, PROPS_X, Rect, STATUS_Y, Sel, TIMELINE_Y, TOOLBAR_H,
    TRACK_H, TRACK_STEP, TRACK_TOP, TREE_ROW, TREE_ROWS, TREE_TOP, buttons, inside, pages,
    recipe_of, timeline,
};
use crate::launcher::paint::{self, Face, Paint, rgba};
use crate::launcher::{ACCENT_DEEP, GOLD, MUTED, TEXT, triangle, wrap};
use visual::overlay::Ui2dFrame;

const BACK: u32 = 0x0c0f15;
const PANEL: u32 = 0x131822;
const BAND: u32 = 0x1a2130;
const LINE: u32 = 0x263042;
const HOVER: u32 = 0x1d2636;
const BUTTON: u32 = 0x232c3e;
const INK: u32 = 0xdfe3ea;
const LINK: u32 = 0x8fb4ff;
const GOOD: u32 = 0x8fd08f;
const BAD: u32 = 0xf0a070;
const PLAY: u32 = 0x2e8b57;
const PLAY_HOT: u32 = 0x39a96a;
const STOP: u32 = 0x9a4040;
const WHOLE: u32 = 0x2b4370;
const GHOST: u32 = 0x3d4c66;
const DARK: u32 = 0x1a1406;

fn fill(p: &Paint, f: &mut Ui2dFrame, r: Rect, colour: u32) {
    p.rect(f, r, [rgba(colour, 1.); 4], false);
}

/// Body text with its top at `at`; `align` 0 left, 0.5 centred, 1 right.
fn text(
    p: &mut Paint,
    f: &mut Ui2dFrame,
    size: f32,
    at: [f32; 2],
    align: f32,
    words: &str,
    ink: u32,
) {
    p.text(
        f,
        Face::Body,
        size,
        at,
        align,
        words,
        [rgba(ink, 1.); 2],
        0.,
    );
}

/// The top of text of `size` centred in a row at `y` of height `h`.
fn mid(y: f32, h: f32, size: f32) -> f32 {
    y + (h - size * 1.33) / 2.
}

pub fn workspace(k: &Kit, p: &mut Paint, f: &mut Ui2dFrame) {
    // While a name is asked for or a list is open, nothing behind is hot.
    let behind = k.pick.is_some()
        || k.typing
            .as_ref()
            .is_some_and(|t| t.purpose.asks().is_some());
    let mouse = k.mouse.at.filter(|_| !behind);
    fill(p, f, [0., 0., paint::W, paint::H], BACK);
    toolbar(k, p, f, mouse);
    explorer(k, p, f, mouse);
    properties(k, p, f, mouse);
    middle(k, p, f, mouse);
    // The status line: what was last said, else the keys.
    fill(p, f, [0., STATUS_Y, paint::W, paint::H - STATUS_Y], BAND);
    let (line, ink) = if !k.said.is_empty() {
        (k.said.clone(), GOLD)
    } else if !k.game_note.is_empty() {
        (k.game_note.clone(), BAD)
    } else {
        (
            "Click to choose  |  Enter: open or type  |  Left / Right: change  |  Delete: as the game has it  |  Esc: back"
                .to_owned(),
            MUTED,
        )
    };
    let line = p.fit(Face::Body, 13., &line, 1060.);
    text(p, f, 13., [14., mid(STATUS_Y, 24., 13.)], 0., &line, ink);
    text(
        p,
        f,
        13.,
        [paint::W - 14., mid(STATUS_Y, 24., 13.)],
        1.,
        "F5: test in game",
        MUTED,
    );
    if let Some(pick) = &k.pick {
        pick_list(pick, k, p, f);
    }
    if let Some(t) = k.typing.as_ref()
        && let Some(asks) = t.purpose.asks()
    {
        p.rect(
            f,
            [0., 0., paint::W, paint::H],
            [rgba(0x000000, 0.55); 4],
            false,
        );
        let r = [390., 280., 500., 136.];
        p.plate(f, r, 8., 0., [rgba(LINE, 1.); 4], false);
        p.plate(
            f,
            [r[0] + 1., r[1] + 1., r[2] - 2., r[3] - 2.],
            7.,
            0.,
            [rgba(BAND, 1.); 4],
            false,
        );
        text(p, f, 16., [r[0] + 22., r[1] + 16.], 0., asks, TEXT);
        fill(p, f, [r[0] + 22., r[1] + 50., r[2] - 44., 34.], BACK);
        let caret = if (k.now * 2.) as i32 % 2 == 0 {
            "_"
        } else {
            " "
        };
        text(
            p,
            f,
            17.,
            [r[0] + 32., mid(r[1] + 50., 34., 17.)],
            0.,
            &format!("{}{caret}", t.text),
            GOLD,
        );
        text(
            p,
            f,
            13.,
            [r[0] + 22., r[1] + 100.],
            0.,
            "Enter to make it  |  Esc to leave",
            MUTED,
        );
    }
}

fn toolbar(k: &Kit, p: &mut Paint, f: &mut Ui2dFrame, mouse: Option<[f32; 2]>) {
    fill(p, f, [0., 0., paint::W, TOOLBAR_H], BAND);
    fill(p, f, [0., TOOLBAR_H - 1., paint::W, 1.], LINE);
    p.text(
        f,
        Face::Heading,
        21.,
        [16., 15.],
        0.,
        "CREATOR KIT",
        [rgba(TEXT, 1.); 2],
        0.,
    );
    for b in buttons(k) {
        let hot = mouse.is_some_and(|m| inside(b.rect, m)) && b.act.is_some();
        let testing = b.test && k.test.is_some();
        let colour = match (b.act.is_some(), b.test, hot) {
            (false, ..) => 0x171c27,
            (true, true, _) if testing => STOP,
            (true, true, false) => PLAY,
            (true, true, true) => PLAY_HOT,
            (true, false, false) => BUTTON,
            (true, false, true) => ACCENT_DEEP,
        };
        p.plate(f, b.rect, 6., 0., [rgba(colour, 1.); 4], false);
        let [x, y, w, h] = b.rect;
        let ink = if b.act.is_some() { TEXT } else { 0x5c6678 };
        if b.test {
            // A play triangle, or a stop square while a test runs.
            let (cx, cy) = (x + 22., y + h / 2.);
            if testing {
                fill(p, f, [cx - 6., cy - 6., 12., 12.], TEXT);
            } else {
                triangle(
                    f,
                    p,
                    [[cx - 5., cy - 7.], [cx - 5., cy + 7.], [cx + 7., cy]],
                    rgba(ink, 1.),
                );
            }
            text(p, f, 15., [x + 40., mid(y, h, 15.)], 0., &b.label, ink);
        } else {
            text(p, f, 15., [x + w / 2., mid(y, h, 15.)], 0.5, &b.label, ink);
        }
    }
    let (words, ink) = if !k.game.attacks.is_empty() {
        ("The game was found", GOOD)
    } else if !k.game_note.is_empty() {
        ("The game was not found", BAD)
    } else {
        ("Reading the game...", MUTED)
    };
    text(
        p,
        f,
        13.,
        [paint::W - 16., mid(0., TOOLBAR_H, 13.)],
        1.,
        words,
        ink,
    );
}

fn explorer(k: &Kit, p: &mut Paint, f: &mut Ui2dFrame, mouse: Option<[f32; 2]>) {
    let h = STATUS_Y - TOOLBAR_H;
    fill(p, f, [0., TOOLBAR_H, EXPLORER_W, h], PANEL);
    fill(p, f, [EXPLORER_W - 1., TOOLBAR_H, 1., h], LINE);
    text(p, f, 12., [14., TOOLBAR_H + 10.], 0., "EXPLORER", MUTED);
    for (shown, i) in (k.tree_scroll..(k.tree_scroll + TREE_ROWS).min(k.tree.len())).enumerate() {
        let node = &k.tree[i];
        let y = TREE_TOP + shown as f32 * TREE_ROW;
        let r = [0., y, EXPLORER_W - 1., TREE_ROW];
        let on = match (&node.kind, &k.sel) {
            (NodeKind::Mod(folder, _), Sel::Mod(sel)) => folder == sel,
            (NodeKind::Open(Sel::Attack(file)), Sel::Hit(sel, _)) => file == sel,
            (NodeKind::Open(open), sel) => open == sel,
            _ => false,
        };
        let hot = mouse.is_some_and(|m| inside(r, m)) && !matches!(node.kind, NodeKind::Group);
        if on {
            fill(p, f, r, ACCENT_DEEP);
        } else if hot {
            fill(p, f, r, HOVER);
        }
        let x = 14. + f32::from(node.depth) * 16.;
        match &node.kind {
            NodeKind::Mod(_, open) => {
                // The arrow: down when open, right when shut.
                let (cx, cy) = (x + 5., y + TREE_ROW / 2.);
                let pts = if *open {
                    [[cx - 5., cy - 3.], [cx + 5., cy - 3.], [cx, cy + 4.]]
                } else {
                    [[cx - 3., cy - 5.], [cx - 3., cy + 5.], [cx + 4., cy]]
                };
                triangle(f, p, pts, rgba(MUTED, 1.));
                let label = p.fit(Face::Body, 15., &node.label, EXPLORER_W - x - 30.);
                text(
                    p,
                    f,
                    15.,
                    [x + 16., mid(y, TREE_ROW, 15.)],
                    0.,
                    &label,
                    TEXT,
                );
            }
            NodeKind::Group => {
                let label = node.label.to_uppercase();
                text(
                    p,
                    f,
                    12.,
                    [x, mid(y, TREE_ROW, 12.) + 1.],
                    0.,
                    &label,
                    MUTED,
                );
            }
            NodeKind::Open(_) => {
                let label = p.fit(Face::Body, 15., &node.label, EXPLORER_W - x - 28.);
                text(p, f, 15., [x, mid(y, TREE_ROW, 15.)], 0., &label, INK);
                if node.mistake {
                    fill(
                        p,
                        f,
                        [EXPLORER_W - 18., y + TREE_ROW / 2. - 3., 6., 6.],
                        BAD,
                    );
                }
            }
            NodeKind::Do(_) => {
                text(p, f, 15., [x, mid(y, TREE_ROW, 15.)], 0., &node.label, LINK);
            }
        }
    }
}

fn properties(k: &Kit, p: &mut Paint, f: &mut Ui2dFrame, mouse: Option<[f32; 2]>) {
    let (w, h) = (paint::W - PROPS_X, STATUS_Y - TOOLBAR_H);
    fill(p, f, [PROPS_X, TOOLBAR_H, w, h], PANEL);
    fill(p, f, [PROPS_X, TOOLBAR_H, 1., h], LINE);
    let what = match &k.sel {
        Sel::None => String::new(),
        Sel::Mod(_) => " - MOD".into(),
        Sel::Attack(_) => " - ATTACK".into(),
        Sel::Hit(_, index) => format!(" - HIT {}", index + 1),
        Sel::Spell(_) => " - SPELL".into(),
    };
    text(
        p,
        f,
        12.,
        [PROPS_X + 14., TOOLBAR_H + 10.],
        0.,
        &format!("PROPERTIES{what}"),
        MUTED,
    );
    for (shown, i) in (k.scroll..(k.scroll + PROP_ROWS).min(k.rows.len())).enumerate() {
        let row = &k.rows[i];
        let y = PROP_TOP + shown as f32 * PROP_ROW;
        let r = [PROPS_X + 1., y, w - 1., PROP_ROW];
        if row.kind == Kind::Head {
            text(p, f, 12., [PROPS_X + 14., y + 11.], 0., &row.label, MUTED);
            continue;
        }
        let on = i == k.cursor;
        if on {
            fill(p, f, r, ACCENT_DEEP);
        } else if mouse.is_some_and(|m| inside(r, m)) {
            fill(p, f, r, HOVER);
        }
        // Something to press reads as a link; a field as label and value.
        let pressed = matches!(row.kind, Kind::Do(_)) && row.value.is_empty();
        let label = p.fit(Face::Body, 15., &row.label, PROP_VALUE_X - PROPS_X - 20.);
        text(
            p,
            f,
            15.,
            [PROPS_X + 14., mid(y, PROP_ROW, 15.)],
            0.,
            &label,
            if pressed { LINK } else { INK },
        );
        let typing = k
            .typing
            .as_ref()
            .filter(|t| on && t.purpose.asks().is_none());
        let value = match typing {
            Some(t) => format!(
                "{}{}",
                t.text,
                if (k.now * 2.) as i32 % 2 == 0 {
                    "_"
                } else {
                    " "
                }
            ),
            None => row.value.clone(),
        };
        let room = paint::W - PROP_VALUE_X - 26.;
        let value = p.fit(Face::Body, 15., &value, room);
        text(
            p,
            f,
            15.,
            [PROP_VALUE_X, mid(y, PROP_ROW, 15.)],
            0.,
            &value,
            if typing.is_some() {
                GOLD
            } else if on {
                TEXT
            } else {
                0xb8c0cf
            },
        );
        // A list to pick from, or a page to open.
        let (cx, cy) = (paint::W - 16., y + PROP_ROW / 2.);
        match row.kind {
            Kind::Pick { .. } => triangle(
                f,
                p,
                [[cx - 5., cy - 2.], [cx + 5., cy - 2.], [cx, cy + 4.]],
                rgba(MUTED, 1.),
            ),
            Kind::Go(_) => triangle(
                f,
                p,
                [[cx - 2., cy - 5.], [cx - 2., cy + 5.], [cx + 4., cy]],
                rgba(MUTED, 1.),
            ),
            _ => {}
        }
    }
    if k.scroll > 0 {
        text(
            p,
            f,
            12.,
            [paint::W - 14., TOOLBAR_H + 10.],
            1.,
            "more above",
            MUTED,
        );
    }
    if k.scroll + PROP_ROWS < k.rows.len() {
        text(
            p,
            f,
            12.,
            [paint::W - 14., HELP_Y - 12.],
            1.,
            "more below",
            MUTED,
        );
    }
    // What the row under the cursor is.
    fill(p, f, [PROPS_X + 14., HELP_Y, w - 28., 1.], LINE);
    let help = k.rows.get(k.cursor).map_or("", |r| r.help.as_str());
    let mut y = HELP_Y + 10.;
    for line in wrap(p, Face::Body, 14., help, w - 28.).into_iter().take(6) {
        text(p, f, 14., [PROPS_X + 14., y], 0., &line, MUTED);
        y += 19.;
    }
}

/// The middle: what the selection is, in words, with its check; and an
/// attack's timeline under it.
fn middle(k: &Kit, p: &mut Paint, f: &mut Ui2dFrame, mouse: Option<[f32; 2]>) {
    let (x, w) = (EXPLORER_W, PROPS_X - EXPLORER_W);
    let (title, lines) = pages::summary(&k.sel, &k.game, &k.mods_dir);
    let title = p.fit(Face::Heading, 28., &title, w - 40.);
    p.text(
        f,
        Face::Heading,
        28.,
        [x + 20., TOOLBAR_H + 18.],
        0.,
        &title,
        [rgba(TEXT, 1.); 2],
        0.,
    );
    let mut y = TOOLBAR_H + 66.;
    for line in lines {
        for part in wrap(p, Face::Body, 16., &line, w - 40.).into_iter().take(2) {
            text(p, f, 16., [x + 20., y], 0., &part, INK);
            y += 22.;
        }
        y += 4.;
    }
    if recipe_of(&k.sel).is_some() {
        let (line, ink) = match (&k.problem, k.checking) {
            (Some(problem), _) => (format!("Mistake: {problem}"), BAD),
            (None, true) => ("Checking against the game...".to_owned(), MUTED),
            (None, false) if k.game.attacks.is_empty() => (
                "Reads right. Not checked against the game.".to_owned(),
                MUTED,
            ),
            (None, false) => ("Good: the game takes it.".to_owned(), GOOD),
        };
        let mut y = TOOLBAR_H + CARD_H - 62.;
        for part in wrap(p, Face::Body, 15., &line, w - 40.).into_iter().take(3) {
            text(p, f, 15., [x + 20., y], 0., &part, ink);
            y += 20.;
        }
    }
    // The timeline's panel.
    fill(p, f, [x, TIMELINE_Y, w, STATUS_Y - TIMELINE_Y], 0x10141c);
    fill(p, f, [x, TIMELINE_Y, w, 1.], LINE);
    text(
        p,
        f,
        12.,
        [x + 14., TIMELINE_Y + 10.],
        0.,
        "TIMELINE",
        MUTED,
    );
    let Some(t) = timeline(k) else {
        let note = match &k.sel {
            Sel::Spell(_) => {
                "A spell has no timeline: it is timed as the spell it copies. What can change is under HOW IT RUNS in the properties."
            }
            Sel::Mod(_) => "Choose an attack on the left to see its animation and its hits here.",
            _ => "Make a mod with + New mod on the left, then an attack or a spell.",
        };
        let mut y = TIMELINE_Y + 44.;
        for part in wrap(p, Face::Body, 15., note, w - 40.) {
            text(p, f, 15., [x + 20., y], 0., &part, MUTED);
            y += 20.;
        }
        return;
    };
    // How long it is, in frames and in seconds at its speed.
    if let Some(length) = t.length {
        let seconds = length as f32 / 60. / t.speed.max(0.01);
        let speed = if (t.speed - 1.).abs() > 0.001 {
            format!(" at {} x speed", pages::number(f64::from(t.speed)))
        } else {
            String::new()
        };
        text(
            p,
            f,
            12.,
            [PROPS_X - 16., TIMELINE_Y + 10.],
            1.,
            &format!(
                "{length} frames  =  {} s{speed}",
                pages::number(f64::from((seconds * 100.).round() / 100.))
            ),
            MUTED,
        );
    }
    // The ruler: a line and a number every so many frames.
    let every = if t.frames <= 100. {
        10.
    } else if t.frames <= 240. {
        20.
    } else {
        50.
    };
    let bottom = TRACK_TOP + t.tracks.len() as f32 * TRACK_STEP;
    let mut frame = 0.;
    while frame <= t.frames {
        let at = t.x(frame);
        fill(
            p,
            f,
            [at, TIMELINE_Y + 46., 1., bottom - TIMELINE_Y - 46.],
            LINE,
        );
        text(
            p,
            f,
            12.,
            [at + 3., TIMELINE_Y + 32.],
            0.,
            &pages::number(f64::from(frame)),
            MUTED,
        );
        frame += every;
    }
    let held = k.drag.as_ref().map(|d| d.index);
    for (row, track) in t.tracks.iter().enumerate() {
        let y = TRACK_TOP + row as f32 * TRACK_STEP;
        let on = match (&k.sel, track.hit) {
            (Sel::Hit(_, index), Some(hit)) => *index == hit,
            _ => false,
        };
        text(
            p,
            f,
            13.,
            [x + 14., mid(y, TRACK_H, 13.)],
            0.,
            &track.label,
            if track.hit.is_some() { INK } else { MUTED },
        );
        for bar in &track.bars {
            let r = t.bar(row, *bar);
            let Some(hit) = track.hit else {
                p.plate(
                    f,
                    r,
                    3.,
                    0.,
                    [rgba(if track.whole { WHOLE } else { GHOST }, 1.); 4],
                    false,
                );
                continue;
            };
            let hot = mouse.is_some_and(|m| inside([r[0] - 4., r[1], r[2] + 8., r[3]], m));
            if on || held == Some(hit) {
                p.plate(
                    f,
                    [r[0] - 2., r[1] - 2., r[2] + 4., r[3] + 4.],
                    5.,
                    0.,
                    [rgba(TEXT, 1.); 4],
                    false,
                );
            }
            p.plate(
                f,
                r,
                3.,
                0.,
                [rgba(if hot || on { 0xf6d679 } else { GOLD }, 1.); 4],
                false,
            );
            // The ends to pull.
            if r[2] > 18. {
                fill(p, f, [r[0] + 2., r[1] + 4., 3., r[3] - 8.], 0x8a6f1e);
                fill(p, f, [r[0] + r[2] - 5., r[1] + 4., 3., r[3] - 8.], 0x8a6f1e);
            }
            let frames = format!("{} - {}", bar[0], bar[1]);
            if p.measure(Face::Body, 12., &frames) + 20. < r[2] {
                text(
                    p,
                    f,
                    12.,
                    [r[0] + r[2] / 2., mid(y, TRACK_H, 12.)],
                    0.5,
                    &frames,
                    DARK,
                );
            } else {
                text(
                    p,
                    f,
                    12.,
                    [r[0] + r[2] + 8., mid(y, TRACK_H, 12.)],
                    0.,
                    &frames,
                    MUTED,
                );
            }
        }
    }
    text(
        p,
        f,
        12.,
        [x + 14., STATUS_Y - 24.],
        0.,
        "Drag a hit's bar to move it, or its ends to make it longer or shorter. Frames are sixtieths of a second.",
        MUTED,
    );
}

fn pick_list(pick: &super::Pick, k: &Kit, p: &mut Paint, f: &mut Ui2dFrame) {
    p.rect(
        f,
        [0., 0., paint::W, paint::H],
        [rgba(0x000000, 0.55); 4],
        false,
    );
    p.plate(f, PICK, 8., 0., [rgba(LINE, 1.); 4], false);
    p.plate(
        f,
        [PICK[0] + 1., PICK[1] + 1., PICK[2] - 2., PICK[3] - 2.],
        7.,
        0.,
        [rgba(BAND, 1.); 4],
        false,
    );
    let (x, y, w) = (PICK[0], PICK[1], PICK[2]);
    p.text(
        f,
        Face::Heading,
        20.,
        [x + 20., y + 12.],
        0.,
        &pick.title,
        [rgba(TEXT, 1.); 2],
        0.,
    );
    let shown = pick.shown();
    let caret = if (k.now * 2.) as i32 % 2 == 0 {
        "_"
    } else {
        " "
    };
    fill(p, f, [x + 20., y + 42., w - 40., 24.], BACK);
    let search = if pick.filter.is_empty() {
        format!("Type to search{caret}")
    } else {
        format!("{}{caret}", pick.filter)
    };
    text(
        p,
        f,
        14.,
        [x + 28., mid(y + 42., 24., 14.)],
        0.,
        &search,
        if pick.filter.is_empty() { MUTED } else { GOLD },
    );
    text(
        p,
        f,
        12.,
        [x + w - 28., mid(y + 42., 24., 12.)],
        1.,
        &format!("{} of {}", shown.len(), pick.options.len()),
        MUTED,
    );
    for (line, i) in (pick.scroll..(pick.scroll + PICK_ROWS).min(shown.len())).enumerate() {
        let option = shown[i];
        let row_y = PICK_TOP + line as f32 * PICK_ROW;
        if i == pick.cursor {
            fill(p, f, [x + 8., row_y, w - 16., PICK_ROW], ACCENT_DEEP);
        }
        let label = p.fit(Face::Body, 15., &option.label, 210.);
        text(
            p,
            f,
            15.,
            [x + 20., mid(row_y, PICK_ROW, 15.)],
            0.,
            &label,
            TEXT,
        );
        let detail = p.fit(Face::Body, 13., &option.detail, w - 270.);
        text(
            p,
            f,
            13.,
            [x + 244., mid(row_y, PICK_ROW, 13.)],
            0.,
            &detail,
            MUTED,
        );
    }
    text(
        p,
        f,
        12.,
        [x + 20., y + PICK[3] - 22.],
        0.,
        "Click or Enter to take it  |  Esc or a click outside to leave",
        MUTED,
    );
}
