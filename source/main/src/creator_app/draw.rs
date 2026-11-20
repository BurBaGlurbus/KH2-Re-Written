//! The editor's drawing: the Explorer (the open project's parts and the
//! game's assets) and the Properties of the selection, docked on the
//! right; in the centre, what the selection is with its check and a live
//! preview (an attack's timeline, an item's numbers before and after, a
//! text's old and new words); the pick-list and history over them.
use super::theme::{self, Btn, Ctx, Icon, grow};
use super::{
    CARD_H, Field, Kind, Kit, Layout, NodeKind, PANEL_HEAD, PICK, PICK_ROW, PICK_ROWS, PICK_TOP,
    PROP_ROW, Panel, Purpose, Sel, TRACK_H, TRACK_STEP, TREE_ROW, Ui, inside, pages, recipe_of,
    tables, timeline,
};
use crate::launcher::paint::Face;
use serde_json::Value;

/// A filter box at the top of a panel.
fn filter(k: &Kit, c: &mut Ctx, r: [f32; 4], field: Field, value: &str, hint: &str) {
    let typing = k
        .typing
        .as_ref()
        .filter(|t| matches!(t.purpose, Purpose::Ws(f) if f == field))
        .map(|t| t.text.as_str());
    c.field(
        [r[0] + 6., r[1] + PANEL_HEAD + 5., r[2] - 12., 24.],
        "",
        value,
        hint,
        typing,
        Ui::Type(field),
        false,
    );
}

pub fn explorer(k: &Kit, c: &mut Ctx) {
    let l = Layout::of(k);
    let Some(r) = l.explorer else {
        return;
    };
    super::shell::panel_frame(c, r, "Explorer", Some(Panel::Explorer));
    filter(
        k,
        c,
        r,
        Field::ExplorerFilter,
        &k.explorer_filter,
        "Filter the project and assets",
    );
    let (top, rows) = l.tree();
    let mouse = c.mouse;
    for (shown, i) in (k.tree_scroll..(k.tree_scroll + rows).min(k.tree.len())).enumerate() {
        let node = &k.tree[i];
        let y = top + shown as f32 * TREE_ROW;
        let row = [r[0] + 4., y, r[2] - 8., TREE_ROW - 1.];
        let on = match (&node.kind, &k.sel) {
            (NodeKind::Mod(folder, _), Sel::Mod(sel)) => folder == sel,
            (NodeKind::Open(Sel::Attack(file)), Sel::Hit(sel, _)) => file == sel,
            (NodeKind::Open(open), sel) => open == sel,
            (NodeKind::Asset(kind, ..), _) => {
                k.place == super::Place::Studio
                    && k.tool == super::Tool::Assets
                    && k.asset_kind == Some(*kind)
            }
            _ => false,
        };
        let clickable = !matches!(node.kind, NodeKind::Group(_));
        let hot = clickable && mouse.is_some_and(|m| inside(row, m));
        if on {
            c.round(row, 3., theme::SELECT, 1.);
        } else if hot {
            c.round(row, 3., theme::RAISED, 1.);
        }
        let x = r[0] + 12. + f32::from(node.depth) * 14.;
        let cy = y + TREE_ROW / 2. - 0.5;
        let ty = c.mid(y, TREE_ROW - 1., 13.);
        let room = r[0] + r[2] - x - 40.;
        let text = |c: &mut Ctx, at: f32, face: Face, words: &str, ink: u32| {
            let words = c.fit(face, 13., words, room - (at - x));
            c.write(face, 13., [at, ty], 0., &words, ink, 1.);
        };
        match &node.kind {
            NodeKind::Mod(_, open) | NodeKind::Assets(open) => {
                c.icon(
                    if *open { Icon::Down } else { Icon::Right },
                    [x + 3., cy],
                    8.,
                    theme::SOFT,
                    1.,
                );
                let icon = if matches!(node.kind, NodeKind::Mod(..)) {
                    Icon::Box
                } else {
                    Icon::Map
                };
                c.icon(icon, [x + 18., cy], 13., theme::SKY, 1.);
                text(c, x + 30., Face::Body, &node.label, theme::INK);
            }
            NodeKind::Group(icon) => {
                c.icon(*icon, [x + 6., cy], 12., theme::ACCENT_HI, 1.);
                text(c, x + 18., Face::Body, &node.label, theme::SOFT);
            }
            NodeKind::Open(sel) => {
                let icon = match sel {
                    Sel::Spell(_) => Icon::Spell,
                    Sel::Item(_) => Icon::Keyblade,
                    Sel::Text(_) => Icon::Text,
                    _ => Icon::Attack,
                };
                c.icon(icon, [x + 6., cy], 11., theme::SOFT, 1.);
                text(c, x + 18., Face::Plain, &node.label, theme::INK);
                if node.mistake {
                    c.icon(Icon::Warn, [r[0] + r[2] - 18., cy], 11., theme::WARN, 1.);
                }
            }
            NodeKind::Do(_) => text(c, x, Face::Plain, &node.label, theme::SKY),
            NodeKind::Later(_, icon) => {
                c.icon(*icon, [x + 6., cy], 12., theme::FAINT, 1.);
                text(c, x + 18., Face::Plain, &node.label, theme::FAINT);
                c.write(
                    Face::Plain,
                    11.,
                    [r[0] + r[2] - 12., ty + 1.],
                    1.,
                    "later",
                    theme::FAINT,
                    1.,
                );
            }
            NodeKind::Asset(_, icon, count) => {
                c.icon(*icon, [x + 6., cy], 12., theme::SOFT, 1.);
                text(c, x + 18., Face::Plain, &node.label, theme::INK);
                c.write(
                    Face::Plain,
                    11.,
                    [r[0] + r[2] - 12., ty + 1.],
                    1.,
                    &count.to_string(),
                    theme::FAINT,
                    1.,
                );
            }
        }
    }
    if k.tree_scroll + rows < k.tree.len() {
        c.write(
            Face::Plain,
            11.,
            [r[0] + r[2] - 10., r[1] + r[3] - 16.],
            1.,
            "more below",
            theme::FAINT,
            1.,
        );
    }
}

pub fn properties(k: &Kit, c: &mut Ctx) {
    let l = Layout::of(k);
    let Some(r) = l.props else {
        return;
    };
    let what = match &k.sel {
        Sel::None => String::new(),
        Sel::Mod(_) => " · project".into(),
        Sel::Attack(_) => " · attack".into(),
        Sel::Hit(_, index) => format!(" · hit {}", index + 1),
        Sel::Spell(_) => " · spell".into(),
        Sel::Item(_) => " · item".into(),
        Sel::Text(_) => " · text".into(),
    };
    super::shell::panel_frame(c, r, &format!("Properties{what}"), Some(Panel::Properties));
    c.icon_button(
        [r[0] + r[2] - 54., r[1] + 2., 24., 22.],
        Icon::Code,
        if k.raw {
            "Back to the fields"
        } else {
            "Show raw data"
        },
        k.raw,
        Some(Ui::Raw(!k.raw)),
    );
    filter(
        k,
        c,
        r,
        Field::PropsFilter,
        &k.props_filter,
        "Filter properties",
    );
    if k.raw {
        raw(k, c, r);
        return;
    }
    let (top, rows, help_y) = l.prop_rows();
    let value_x = r[0] + (r[2] * 0.47).round();
    let shown = super::shown_props(k);
    let first = k.scroll.min(shown.len());
    let mouse = c.mouse;
    for (line, &i) in shown.iter().skip(first).take(rows).enumerate() {
        let row = &k.rows[i];
        let y = top + line as f32 * PROP_ROW;
        let rr = [r[0] + 4., y, r[2] - 8., PROP_ROW - 2.];
        if row.kind == Kind::Head {
            c.write(
                Face::Body,
                11.,
                [r[0] + 12., y + 8.],
                0.,
                &row.label.to_uppercase(),
                theme::FAINT,
                1.,
            );
            continue;
        }
        let on = i == k.cursor;
        if on {
            c.round(rr, 3., theme::SELECT, 1.);
            c.fill([rr[0], rr[1] + 4., 2., rr[3] - 8.], theme::SKY, 1.);
        } else if mouse.is_some_and(|m| inside(rr, m)) {
            c.round(rr, 3., theme::RAISED, 1.);
        }
        let pressed = matches!(row.kind, Kind::Do(_)) && row.value.is_empty();
        let ty = c.mid(y, PROP_ROW - 2., 13.);
        let room = if pressed {
            r[2] - 30.
        } else {
            value_x - r[0] - 18.
        };
        let label = c.fit(Face::Plain, 13., &row.label, room);
        c.write(
            Face::Plain,
            13.,
            [r[0] + 12., ty],
            0.,
            &label,
            if pressed { theme::SKY } else { theme::SOFT },
            1.,
        );
        if !pressed {
            c.fill([value_x - 6., y + 4., 1., PROP_ROW - 10.], theme::LINE, 1.);
        }
        let typing = k
            .typing
            .as_ref()
            .filter(|t| on && t.purpose.asks().is_none() && !matches!(t.purpose, Purpose::Ws(_)));
        let value = match typing {
            Some(t) => format!(
                "{}{}",
                t.text,
                if (k.now * 2.) as i32 % 2 == 0 {
                    "|"
                } else {
                    " "
                }
            ),
            None => row.value.clone(),
        };
        let room = r[0] + r[2] - value_x - 24.;
        let value = c.fit(Face::Body, 13., &value, room);
        c.write(
            Face::Body,
            13.,
            [value_x, ty],
            0.,
            &value,
            if typing.is_some() {
                theme::SKY
            } else {
                theme::INK
            },
            1.,
        );
        let (cx, cy) = (r[0] + r[2] - 14., y + PROP_ROW / 2. - 1.);
        match row.kind {
            Kind::Pick { .. } => c.icon(Icon::Down, [cx, cy], 8., theme::SOFT, 1.),
            Kind::Go(_) => c.icon(Icon::Right, [cx, cy], 8., theme::SOFT, 1.),
            _ => {}
        }
    }
    if k.rows.is_empty() {
        c.para(
            Face::Plain,
            13.,
            [r[0] + 12., top + 4.],
            r[2] - 24.,
            "Select something in the Explorer to see and change its properties here.",
            theme::SOFT,
            4,
        );
    } else if shown.is_empty() {
        c.para(
            Face::Plain,
            13.,
            [r[0] + 12., top + 4.],
            r[2] - 24.,
            "No property by that name.",
            theme::SOFT,
            2,
        );
    }
    if first + rows < shown.len() {
        c.write(
            Face::Plain,
            11.,
            [r[0] + r[2] - 10., help_y - 14.],
            1.,
            "more below",
            theme::FAINT,
            1.,
        );
    }
    c.fill([r[0] + 10., help_y, r[2] - 20., 1.], theme::LINE, 1.);
    let help = k.rows.get(k.cursor).map_or("", |row| row.help.as_str());
    c.para(
        Face::Plain,
        12.,
        [r[0] + 12., help_y + 7.],
        r[2] - 24.,
        help,
        theme::SOFT,
        3,
    );
    c.write(
        Face::Plain,
        11.,
        [r[0] + 12., r[1] + r[3] - 15.],
        0.,
        "Enter: change  ·  Left/Right: step  ·  Delete: game's own",
        theme::FAINT,
        1.,
    );
}

/// The recipe as written (View, Raw data).
fn raw(k: &Kit, c: &mut Ctx, r: [f32; 4]) {
    let Some(file) = super::recipe_of(&k.sel)
        .map(|(f, _)| f.to_path_buf())
        .or_else(|| super::mod_of(&k.sel).map(|f| f.join("mod.json")))
    else {
        return;
    };
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    let mut y = r[1] + PANEL_HEAD + 38.;
    for line in text.lines() {
        if y > r[1] + r[3] - 52. {
            break;
        }
        let line = c.fit(Face::Mono, 11.5, line, r[2] - 24.);
        c.write(
            Face::Mono,
            11.5,
            [r[0] + 12., y],
            0.,
            &line,
            theme::SOFT,
            1.,
        );
        y += 15.;
    }
    c.para(
        Face::Plain,
        11.5,
        [r[0] + 12., r[1] + r[3] - 40.],
        r[2] - 24.,
        &format!(
            "{} (read only here; Files on the Home tab opens it)",
            file.display()
        ),
        theme::FAINT,
        2,
    );
}

/// Before and After, for a recipe: the game's own or the change.
fn before_after(k: &Kit, c: &mut Ctx, r: [f32; 4]) {
    let half = [r[0], r[1], r[2] / 2., r[3]];
    c.round(r, 5., theme::LINE, 1.);
    c.round(grow(r, -1.), 4., theme::BG_LOW, 1.);
    for (i, (word, before)) in [("Before", true), ("After", false)].iter().enumerate() {
        let rr = [
            half[0] + i as f32 * half[2] + 2.,
            half[1] + 2.,
            half[2] - 4.,
            half[3] - 4.,
        ];
        let on = k.before == *before;
        c.hit(rr, Ui::Before(*before), 4.);
        if on {
            c.round(rr, 4., theme::SELECT, 1.);
        }
        let ty = c.mid(rr[1], rr[3], 12.5);
        c.write(
            Face::Body,
            12.5,
            [rr[0] + rr[2] / 2., ty],
            0.5,
            word,
            if on { theme::INK } else { theme::SOFT },
            1.,
        );
    }
}

/// The middle: what the selection is, its check, and its live preview.
pub fn middle(k: &Kit, c: &mut Ctx) {
    let m = super::middle_rect(k);
    let (x, w) = (m[0], m[2]);
    let (top, tl, bottom) = (m[1], m[1] + CARD_H, m[1] + m[3]);
    if recipe_of(&k.sel).is_some() {
        before_after(k, c, [x + w - 174., top + 16., 154., 28.]);
    }
    let (title, lines) = pages::summary(&k.sel, &k.game, &k.mods_dir);
    let title = c.fit(Face::Bold, 22., &title, w - 230.);
    c.write(
        Face::Bold,
        22.,
        [x + 24., top + 16.],
        0.,
        &title,
        theme::INK,
        1.,
    );
    let mut y = top + 54.;
    for line in lines.iter().take(3) {
        y += c.para(
            Face::Plain,
            14.5,
            [x + 24., y],
            w - 48.,
            line,
            theme::SOFT,
            2,
        ) + 4.;
    }
    if recipe_of(&k.sel).is_some() {
        let (icon, colour, line) = match (&k.problem, k.checking) {
            (Some(problem), _) => (Icon::Warn, theme::WARN, format!("Needs a fix: {problem}")),
            (None, true) => (
                Icon::History,
                theme::SOFT,
                "Checking against the game...".to_owned(),
            ),
            (None, false) if k.game.attacks.is_empty() => (
                Icon::Info,
                theme::SOFT,
                "Reads right. Not checked against the game.".to_owned(),
            ),
            (None, false) => (
                Icon::Check,
                theme::GOOD,
                "Ready: the game takes it.".to_owned(),
            ),
        };
        let y = tl - 46.;
        c.icon(icon, [x + 32., y + 10.], 13., colour, 1.);
        c.para(Face::Body, 14., [x + 46., y], w - 70., &line, colour, 2);
    }
    c.fill([x, tl, w, bottom - tl], theme::BG_LOW, 1.);
    c.fill([x, tl, w, 1.], theme::LINE, 1.);
    match &k.sel {
        Sel::Item(file) => item_preview(k, c, file),
        Sel::Text(file) => text_preview(k, c, file),
        _ => timeline_view(k, c),
    }
}

/// An item as the menus would show it, with its numbers before and after.
fn item_preview(k: &Kit, c: &mut Ctx, file: &std::path::Path) {
    let m = super::middle_rect(k);
    let (x, w) = (m[0], m[2]);
    let (tl, bottom) = (m[1] + CARD_H, m[1] + m[3]);
    let v = pages::load(file);
    let game = |key: &str| {
        v.get("game")
            .and_then(|g| g.get(key))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned()
    };
    c.label(
        [x + 20., tl + 10.],
        if k.before {
            "Preview · before (the game's own)"
        } else {
            "Preview · after (your change)"
        },
    );
    let r = [x + 24., tl + 32., w - 48., (bottom - tl - 42.).min(300.)];
    c.panel(r, theme::BG_LOW);
    let (name, description) = if k.before {
        (game("name"), game("description"))
    } else {
        (
            v.get("name")
                .and_then(Value::as_str)
                .map_or_else(|| game("name"), str::to_owned),
            v.get("description")
                .and_then(Value::as_str)
                .map_or_else(|| game("description"), str::to_owned),
        )
    };
    c.icon(
        Icon::Keyblade,
        [r[0] + 34., r[1] + 34.],
        26.,
        theme::ACCENT,
        1.,
    );
    c.write(
        Face::Bold,
        19.,
        [r[0] + 62., r[1] + 22.],
        0.,
        &name,
        theme::INK,
        1.,
    );
    c.para(
        Face::Plain,
        14.,
        [r[0] + 62., r[1] + 52.],
        r[2] - 90.,
        &description,
        theme::SOFT,
        2,
    );
    let numbers = [
        ("Strength", "strength", "Attack"),
        ("Magic", "magic", "Magic"),
        ("AP", "ap", "AbilityPoints"),
    ];
    let mut y = r[1] + 96.;
    for (label, key, field) in numbers {
        let base = pages::item_base(&v, field).unwrap_or(0);
        let now = if k.before {
            base
        } else {
            v.get("stats")
                .and_then(|s| s.get(key))
                .and_then(Value::as_i64)
                .unwrap_or(base)
        };
        c.write(
            Face::Plain,
            14.,
            [r[0] + 24., y],
            0.,
            label,
            theme::SOFT,
            1.,
        );
        let bar = [r[0] + 120., y + 4., r[2] - 220., 12.];
        c.round(bar, 6., theme::LINE, 1.);
        let most = 40f32.max(base as f32).max(now as f32);
        let fill = |n: i64| (n as f32 / most).clamp(0., 1.) * bar[2];
        c.round(
            [bar[0], bar[1], fill(now).max(12.), bar[3]],
            6.,
            if now > base {
                theme::GOOD
            } else if now < base {
                theme::WARN
            } else {
                theme::SKY
            },
            0.85,
        );
        if !k.before && now != base {
            c.fill(
                [bar[0] + fill(base), bar[1] - 3., 2., bar[3] + 6.],
                theme::INK,
                0.8,
            );
        }
        let words = if !k.before && now != base {
            format!("{now}  (was {base})")
        } else {
            now.to_string()
        };
        c.write(
            Face::Body,
            14.,
            [r[0] + r[2] - 24., y],
            1.,
            &words,
            theme::INK,
            1.,
        );
        y += 30.;
    }
    if y + 30. < r[1] + r[3] {
        c.para(Face::Plain, 12., [r[0] + 24., r[1] + r[3] - 36.], r[2] - 48., "A white mark shows the game's own value. Before and After switch between the game's item and yours.", theme::FAINT, 2);
    }
}

/// A text recipe's words, the game's and the new.
fn text_preview(k: &Kit, c: &mut Ctx, file: &std::path::Path) {
    let m = super::middle_rect(k);
    let (x, w) = (m[0], m[2]);
    let (tl, bottom) = (m[1] + CARD_H, m[1] + m[3]);
    let v = pages::load(file);
    c.label(
        [x + 20., tl + 10.],
        if k.before {
            "Preview · before (the game's words)"
        } else {
            "Preview · after (your words)"
        },
    );
    let texts = v
        .get("texts")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if texts.is_empty() {
        c.para(Face::Plain, 14., [x + 24., tl + 40.], w - 48., "No text changed yet. Choose + Change another text on the right and search all of the game's text.", theme::SOFT, 3);
        return;
    }
    let mut y = tl + 34.;
    for t in texts.iter().take(8) {
        if y + 40. > bottom {
            break;
        }
        let was = t.get("was").and_then(Value::as_str).unwrap_or("");
        let now = t.get("text").and_then(Value::as_str).unwrap_or("");
        let r = [x + 24., y, w - 48., 40.];
        c.panel(r, theme::BG_LOW);
        let shown = if k.before { was } else { now };
        let line = c.fit(
            Face::Body,
            14.,
            shown.lines().next().unwrap_or(""),
            r[2] - 160.,
        );
        c.write(
            Face::Body,
            14.,
            [r[0] + 14., r[1] + 11.],
            0.,
            &line,
            theme::INK,
            1.,
        );
        let mark = if was == now {
            "unchanged"
        } else if k.before {
            "the game's"
        } else {
            "changed"
        };
        c.write(
            Face::Plain,
            12.,
            [r[0] + r[2] - 14., r[1] + 13.],
            1.,
            mark,
            if was == now {
                theme::FAINT
            } else {
                theme::GOOD
            },
            1.,
        );
        y += 46.;
    }
    let _ = tables::TEXTS;
}

fn timeline_view(k: &Kit, c: &mut Ctx) {
    let m = super::middle_rect(k);
    let (x, w) = (m[0], m[2]);
    let (tl, bottom) = (m[1] + CARD_H, m[1] + m[3]);
    c.label(
        [x + 20., tl + 10.],
        if k.before {
            "Timeline · before (the copied animation's own)"
        } else {
            "Timeline"
        },
    );
    let Some(t) = timeline(k) else {
        let note = match &k.sel {
            Sel::Spell(_) => {
                "A spell has no timeline: it is timed as the spell it copies. What can change is under How it runs, on the right."
            }
            Sel::Mod(_) => {
                "Choose an attack on the left to see its animation and its hits here, or New to add one."
            }
            _ => {
                "Start a project from Home, or with + New project on the left, then add an attack, a spell, a Keyblade change or a text change."
            }
        };
        c.para(
            Face::Plain,
            14.5,
            [x + 24., tl + 40.],
            w - 48.,
            note,
            theme::SOFT,
            4,
        );
        return;
    };
    if let Some(length) = t.length {
        let seconds = length as f32 / 60. / t.speed.max(0.01);
        let speed = if (t.speed - 1.).abs() > 0.001 {
            format!(" at {} x speed", pages::number(f64::from(t.speed)))
        } else {
            String::new()
        };
        let words = format!(
            "{length} frames = {} s{speed}",
            pages::number(f64::from((seconds * 100.).round() / 100.))
        );
        c.write(
            Face::Plain,
            12.,
            [x + w - 18., tl + 10.],
            1.,
            &words,
            theme::FAINT,
            1.,
        );
    }
    let every = if t.frames <= 100. {
        10.
    } else if t.frames <= 240. {
        20.
    } else {
        50.
    };
    let tracks: Vec<(usize, &super::Track)> = t
        .tracks
        .iter()
        .enumerate()
        .filter(|(_, tr)| !k.before || tr.hit.is_none())
        .collect();
    let last = t.track_top + t.tracks.len() as f32 * TRACK_STEP;
    let mut frame = 0.;
    while frame <= t.frames {
        let at = t.x(frame);
        c.fill([at, tl + 44., 1., last - tl - 44.], theme::LINE, 0.8);
        c.write(
            Face::Plain,
            11.5,
            [at + 3., tl + 30.],
            0.,
            &pages::number(f64::from(frame)),
            theme::FAINT,
            1.,
        );
        frame += every;
    }
    let held = k.drag.as_ref().map(|d| d.index);
    let mouse = c.mouse;
    for (row, track) in tracks {
        let y = t.track_top + row as f32 * TRACK_STEP;
        if y + TRACK_H > bottom - 22. {
            break;
        }
        let on = matches!((&k.sel, track.hit), (Sel::Hit(_, index), Some(hit)) if *index == hit);
        c.write(
            Face::Plain,
            12.5,
            [x + 16., c.mid(y, TRACK_H, 12.5)],
            0.,
            &track.label,
            if track.hit.is_some() {
                theme::INK
            } else {
                theme::FAINT
            },
            1.,
        );
        for bar in &track.bars {
            let r = t.bar(row, *bar);
            let Some(hit) = track.hit else {
                c.round(r, 3., if track.whole { 0x3a4458 } else { 0x444a58 }, 1.);
                continue;
            };
            let hot = mouse.is_some_and(|m| inside([r[0] - 4., r[1], r[2] + 8., r[3]], m));
            if on || held == Some(hit) {
                c.round(grow(r, 2.), 6., theme::SKY, 1.);
            }
            c.round(
                r,
                4.,
                if hot || on {
                    theme::ACCENT_HI
                } else {
                    theme::ACCENT
                },
                1.,
            );
            if r[2] > 18. {
                c.fill([r[0] + 3., r[1] + 4., 2., r[3] - 8.], 0x1b4fa8, 1.);
                c.fill([r[0] + r[2] - 5., r[1] + 4., 2., r[3] - 8.], 0x1b4fa8, 1.);
            }
            let frames = format!("{} - {}", bar[0], bar[1]);
            if c.measure(Face::Body, 11.5, &frames) + 20. < r[2] {
                c.write(
                    Face::Body,
                    11.5,
                    [r[0] + r[2] / 2., c.mid(y, TRACK_H, 11.5)],
                    0.5,
                    &frames,
                    theme::ACCENT_INK,
                    1.,
                );
            } else {
                c.write(
                    Face::Plain,
                    11.5,
                    [r[0] + r[2] + 8., c.mid(y, TRACK_H, 11.5)],
                    0.,
                    &frames,
                    theme::SOFT,
                    1.,
                );
            }
        }
    }
    let note = if k.before {
        "Before: the animation's own hits and windows, as the game has them. After shows yours on top."
    } else {
        "Drag a hit's blue bar to move it, or its ends to change its length. Frames are 60ths of a second."
    };
    c.write(
        Face::Plain,
        12.,
        [x + 16., bottom - 20.],
        0.,
        note,
        theme::FAINT,
        1.,
    );
}

/// A Studio pick-list over everything.
pub fn pick_list(k: &Kit, c: &mut Ctx) {
    let Some(pick) = &k.pick else {
        return;
    };
    c.floating(PICK);
    let (x, y, w) = (PICK[0], PICK[1], PICK[2]);
    c.write(
        Face::Bold,
        17.,
        [x + 20., y + 14.],
        0.,
        &pick.title.to_uppercase(),
        theme::INK,
        1.,
    );
    let shown = pick.shown();
    let caret = if (k.now * 2.) as i32 % 2 == 0 {
        "|"
    } else {
        " "
    };
    let f = [x + 20., y + 42., w - 40., 26.];
    c.round(f, 7., theme::BG, 1.);
    c.icon(Icon::Search, [f[0] + 14., f[1] + 13.], 12., theme::SOFT, 1.);
    let (search, ink) = if pick.filter.is_empty() {
        (format!("Type to search{caret}"), theme::FAINT)
    } else {
        (format!("{}{caret}", pick.filter), theme::INK)
    };
    c.write(
        Face::Plain,
        13.5,
        [f[0] + 28., f[1] + 4.],
        0.,
        &search,
        ink,
        1.,
    );
    c.write(
        Face::Plain,
        12.,
        [f[0] + f[2] - 10., f[1] + 5.],
        1.,
        &format!("{} of {}", shown.len(), pick.options.len()),
        theme::FAINT,
        1.,
    );
    for (line, i) in (pick.scroll..(pick.scroll + PICK_ROWS).min(shown.len())).enumerate() {
        let option = shown[i];
        let row_y = PICK_TOP + line as f32 * PICK_ROW;
        if i == pick.cursor {
            c.round(
                [x + 8., row_y, w - 16., PICK_ROW - 1.],
                7.,
                theme::SELECT,
                1.,
            );
        }
        let label = c.fit(Face::Body, 14., &option.label, 230.);
        c.write(
            Face::Body,
            14.,
            [x + 20., c.mid(row_y, PICK_ROW, 14.)],
            0.,
            &label,
            theme::INK,
            1.,
        );
        let detail = c.fit(Face::Plain, 12.5, &option.detail, w - 290.);
        c.write(
            Face::Plain,
            12.5,
            [x + 264., c.mid(row_y, PICK_ROW, 12.5)],
            0.,
            &detail,
            theme::SOFT,
            1.,
        );
    }
    if shown.is_empty() {
        c.write(
            Face::Plain,
            14.,
            [x + 20., PICK_TOP + 6.],
            0.,
            "Nothing matches. Try fewer letters.",
            theme::SOFT,
            1.,
        );
    }
    c.write(
        Face::Plain,
        12.,
        [x + 20., y + PICK[3] - 24.],
        0.,
        "Click or Enter to take it  ·  Esc or a click outside to leave",
        theme::FAINT,
        1.,
    );
}

/// The Studio's history: every change, newest first; a click goes back to
/// just before it.
pub fn history(k: &Kit, c: &mut Ctx) {
    let m = super::middle_rect(k);
    let r = [m[0] + m[2] - 410., m[1] + 6., 400., 440.];
    c.floating(r);
    c.write(
        Face::Bold,
        15.,
        [r[0] + 18., r[1] + 14.],
        0.,
        "History",
        theme::INK,
        1.,
    );
    c.write(
        Face::Plain,
        12.,
        [r[0] + r[2] - 18., r[1] + 16.],
        1.,
        "a click goes back to before it",
        theme::FAINT,
        1.,
    );
    let changes: Vec<(usize, String, std::time::SystemTime)> = super::HISTORY
        .lock()
        .map(|h| {
            h.iter()
                .enumerate()
                .map(|(i, ch)| {
                    let file = ch
                        .file
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let project = ch
                        .file
                        .ancestors()
                        .find(|a| a.join("mod.json").is_file())
                        .map(pages::stem)
                        .unwrap_or_default();
                    let what = if ch.before.is_none() {
                        format!("Made {file}")
                    } else {
                        format!("Changed {file}")
                    };
                    (i, format!("{what}  ·  {project}"), ch.at)
                })
                .collect()
        })
        .unwrap_or_default();
    if changes.is_empty() {
        c.para(Face::Plain, 14., [r[0] + 18., r[1] + 50.], r[2] - 36., "Nothing changed yet in this session. Every change you make shows here, and any of them can be undone.", theme::SOFT, 4);
    }
    let mut y = r[1] + 46.;
    for (i, label, at) in changes.iter().rev().take(10) {
        let rr = [r[0] + 8., y, r[2] - 16., 34.];
        let (hot, _) = c.hit(rr, Ui::RevertTo(*i), 7.);
        if hot {
            c.round(rr, 7., theme::SELECT, 1.);
        }
        c.icon(
            Icon::History,
            [rr[0] + 16., rr[1] + 17.],
            12.,
            theme::SOFT,
            1.,
        );
        let label = c.fit(Face::Plain, 13.5, label, rr[2] - 130.);
        c.write(
            Face::Plain,
            13.5,
            [rr[0] + 32., rr[1] + 9.],
            0.,
            &label,
            theme::INK,
            1.,
        );
        c.write(
            Face::Plain,
            12.,
            [rr[0] + rr[2] - 10., rr[1] + 10.],
            1.,
            &super::workshop::ago(*at),
            theme::FAINT,
            1.,
        );
        y += 36.;
    }
    c.button(
        [r[0] + r[2] - 100., r[1] + r[3] - 46., 84., 32.],
        "Close",
        None,
        Btn::Plain,
        Some(Ui::History),
    );
}
