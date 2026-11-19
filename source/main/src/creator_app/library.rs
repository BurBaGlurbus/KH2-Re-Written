//! The Library: every mod in the mods folder as a card (grid) or a row
//! (list), each with its cover, name, author, version, kinds, health and an
//! on/off switch that takes effect at the next Play. The list is the load
//! order, dragged by a card's handle or moved with its arrows, with a line
//! on why the place matters. A selected mod opens a panel with what it
//! changes, what is wrong, and the fights it is in, settled in plain words.
use super::theme::{self, Btn, Ctx, Icon, grow};
use super::workshop::{Card, Health, Library, TAGS};
use super::{Field, Kit, Mouse, Purpose, SIDE_W, STATUS_Y, TOP_H, Ui, shell};
use crate::launcher::paint::{self, Face};

const X: f32 = SIDE_W + 28.;
const LIST_TOP: f32 = TOP_H + 132.;
const ROW_H: f32 = 70.;
const CARD_W: f32 = 236.;
const CARD_H: f32 = 236.;
const GAP: f32 = 16.;
const PANEL_W: f32 = 372.;

fn right_edge(k: &Kit) -> f32 {
    if k.lib_sel.is_some() {
        paint::W - PANEL_W - 30.
    } else {
        paint::W - 24.
    }
}

/// The cards the search and filter leave, in load order.
pub fn visible<'a>(k: &Kit, lib: &'a Library) -> Vec<&'a Card> {
    let p = k.store.profile();
    let search = k.lib_search.to_lowercase();
    let week = std::time::Duration::from_secs(7 * 86_400);
    lib.cards
        .iter()
        .filter(|c| {
            search.is_empty()
                || c.name.to_lowercase().contains(&search)
                || c.author.to_lowercase().contains(&search)
                || c.description.to_lowercase().contains(&search)
        })
        .filter(|c| match k.lib_filter.as_deref() {
            None => true,
            Some("attention") => lib.health(c, p) != Health::Good,
            Some("recent") => c
                .updated
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|d| d < week),
            Some("on") => lib.on(c, p),
            Some(tag) => c.tags.iter().any(|t| t.eq_ignore_ascii_case(tag)),
        })
        .collect()
}

pub fn wheel(k: &mut Kit, by: f32) {
    let Some(lib) = &k.library else { return };
    let count = visible(k, lib).len();
    let content = if k.store.library_grid {
        let per_row = (((right_edge(k) - X) + GAP) / (CARD_W + GAP))
            .floor()
            .max(1.) as usize;
        count.div_ceil(per_row) as f32 * (CARD_H + GAP)
    } else {
        count as f32 * ROW_H
    };
    let room = STATUS_Y - LIST_TOP - 10.;
    k.lib_scroll = (k.lib_scroll - by * 60.).clamp(0., (content - room).max(0.));
}

/// A card held by its handle: let go, it takes the place under the mouse.
pub fn drag(k: &mut Kit, m: Mouse) {
    if m.down && !m.released {
        return;
    }
    let Some((id, _)) = k.lib_drag.take() else {
        return;
    };
    let Some(at) = m.at else { return };
    let Some(lib) = &k.library else { return };
    let shown: Vec<String> = visible(k, lib).iter().map(|c| c.id.clone()).collect();
    let place = (((at[1] - LIST_TOP + k.lib_scroll) / ROW_H).floor().max(0.) as usize)
        .min(shown.len().saturating_sub(1));
    let Some(target) = shown.get(place).cloned() else {
        return;
    };
    if target == id {
        return;
    }
    let order = &k.store.profile().order;
    let (Some(from), Some(to)) = (
        order.iter().position(|x| *x == id),
        order.iter().position(|x| *x == target),
    ) else {
        return;
    };
    super::actions::run(k, Ui::LibMove(id, to as i32 - from as i32));
}

pub fn draw(k: &Kit, c: &mut Ctx) {
    let right = right_edge(k);
    c.write(
        Face::Bold,
        26.,
        [X, TOP_H + 22.],
        0.,
        "Library",
        theme::INK,
        1.,
    );
    let count = k.library.as_ref().map_or(0, |l| l.cards.len());
    c.write(
        Face::Plain,
        14.,
        [X + 116., TOP_H + 32.],
        0.,
        &format!(
            "{count} mod{} · profile \"{}\"",
            if count == 1 { "" } else { "s" },
            k.store.active
        ),
        theme::SOFT,
        1.,
    );
    let top = TOP_H + 18.;
    let mut bx = paint::W - 24.;
    let mut button = |c: &mut Ctx, w: f32, label: &str, icon: Icon, kind: Btn, act: Ui| {
        bx -= w;
        c.button([bx, top, w, 36.], label, Some(icon), kind, Some(act));
        bx -= 10.;
    };
    button(
        c,
        150.,
        "Install a mod",
        Icon::Plus,
        Btn::Gold,
        Ui::LibInstall,
    );
    button(
        c,
        154.,
        "Verify & repair",
        Icon::Shield,
        Btn::Quiet,
        Ui::Verify,
    );
    button(
        c,
        150.,
        "Restore points",
        Icon::Restore,
        Btn::Quiet,
        Ui::Points,
    );
    // Search, filters, view.
    let fy = TOP_H + 74.;
    let typing = k
        .typing
        .as_ref()
        .filter(|t| matches!(t.purpose, Purpose::Ws(Field::LibrarySearch)))
        .map(|t| t.text.as_str());
    c.field(
        [X, fy, 220., 32.],
        "",
        &k.lib_search,
        "Search mods",
        typing,
        Ui::Type(Field::LibrarySearch),
        false,
    );
    let mut x = X + 232.;
    let mut chips: Vec<(String, Option<String>)> = vec![("All".into(), None)];
    chips.extend(
        TAGS.iter()
            .map(|t| ((*t).to_owned(), Some((*t).to_owned()))),
    );
    chips.push(("Needs attention".into(), Some("attention".into())));
    chips.push(("Updated recently".into(), Some("recent".into())));
    for (label, tag) in chips {
        let w = c.chip_width(&label);
        if x + w > right - 80. {
            break;
        }
        let on = k.lib_filter == tag;
        c.chip([x, fy + 2., w, 28.], &label, on, Some(Ui::LibFilter(tag)));
        x += w + 6.;
    }
    c.icon_button(
        [right - 70., fy + 1., 30., 30.],
        Icon::Grid,
        "Grid",
        k.store.library_grid,
        Some(Ui::LibGrid(true)),
    );
    c.icon_button(
        [right - 34., fy + 1., 30., 30.],
        Icon::List,
        "List (load order)",
        !k.store.library_grid,
        Some(Ui::LibGrid(false)),
    );
    let Some(lib) = &k.library else {
        // Loading: skeleton cards in the final layout.
        for i in 0..4 {
            let r = [X + i as f32 * (CARD_W + GAP), LIST_TOP, CARD_W, CARD_H];
            c.panel(r, theme::PANEL);
            c.round(
                [r[0] + 12., r[1] + 12., r[2] - 24., 110.],
                8.,
                theme::RAISED,
                1.,
            );
            c.round([r[0] + 12., r[1] + 136., 120., 14.], 7., theme::RAISED, 1.);
        }
        return;
    };
    let shown = visible(k, lib);
    if lib.cards.is_empty() {
        empty(
            c,
            right,
            "No mods yet",
            "Install one from a file, or drop a .kh2mod file anywhere on this window.",
            Some(("Install a mod", Ui::LibInstall)),
        );
    } else if shown.is_empty() {
        empty(
            c,
            right,
            "Nothing here",
            "No mod matches this search or filter.",
            Some(("Show all", Ui::LibFilter(None))),
        );
    }
    // A note when mods fight over the same thing.
    let open: Vec<&super::workshop::Fight> = lib
        .fights
        .iter()
        .filter(|f| f.files > 0)
        .filter(|f| {
            !k.store
                .profile()
                .settled
                .iter()
                .any(|[w, l]| *w == f.winner && *l == f.loser)
        })
        .collect();
    let mut list_top = LIST_TOP;
    if let Some(first) = open.first() {
        let r = [X, LIST_TOP - 6., right - X, 40.];
        c.round(r, 10., theme::WARN, 0.14);
        c.icon(Icon::Warn, [r[0] + 20., r[1] + 20.], 14., theme::WARN, 1.);
        let words = format!(
            "{} pair{} of mods change the same things. Choose which wins.",
            open.len(),
            if open.len() == 1 { "" } else { "s" }
        );
        c.write(
            Face::Body,
            14.,
            [r[0] + 40., r[1] + 11.],
            0.,
            &words,
            theme::INK,
            1.,
        );
        c.button(
            [r[0] + r[2] - 120., r[1] + 5., 110., 30.],
            "Show me",
            None,
            Btn::Plain,
            Some(Ui::LibSelect(first.loser.clone())),
        );
        list_top += 44.;
    }
    if k.store.library_grid {
        grid(k, c, lib, &shown, list_top, right);
    } else {
        list(k, c, lib, &shown, list_top, right);
    }
    if let Some(card) = k
        .lib_sel
        .as_ref()
        .and_then(|id| lib.cards.iter().find(|c| &c.id == id))
    {
        detail(k, c, lib, card);
    }
}

fn empty(c: &mut Ctx, right: f32, title: &str, line: &str, button: Option<(&str, Ui)>) {
    let cx = X + (right - X) / 2.;
    let y = LIST_TOP + 60.;
    c.icon(Icon::Library, [cx, y], 54., theme::SKY, 0.45);
    c.write(Face::Bold, 18., [cx, y + 48.], 0.5, title, theme::INK, 1.);
    c.write(Face::Plain, 14., [cx, y + 76.], 0.5, line, theme::SOFT, 1.);
    if let Some((label, act)) = button {
        c.button(
            [cx - 80., y + 108., 160., 36.],
            label,
            None,
            Btn::Plain,
            Some(act),
        );
    }
}

fn logo(k: &Kit, c: &mut Ctx, card: &Card, r: [f32; 4]) {
    c.round(r, 9., theme::BG, 1.);
    match k.pictures.get(&shell::picture_key(card)).copied().flatten() {
        Some((sheet, size)) => c.picture(grow(r, -6.), sheet, size),
        None => {
            let icon = match card.tags.first().map(String::as_str) {
                Some("Audio") => Icon::Audio,
                Some("Text") => Icon::Text,
                Some("Visual") => Icon::Image,
                Some("Boss") => Icon::Boss,
                _ if card.broken.is_some() => Icon::Cross,
                _ => Icon::Box,
            };
            c.icon(
                icon,
                [r[0] + r[2] / 2., r[1] + r[3] / 2.],
                (r[3] * 0.4).min(42.),
                theme::SOFT,
                0.8,
            );
        }
    }
}

fn grid(k: &Kit, c: &mut Ctx, lib: &Library, shown: &[&Card], top: f32, right: f32) {
    let per_row = (((right - X) + GAP) / (CARD_W + GAP)).floor().max(1.) as usize;
    let p = k.store.profile();
    for (i, card) in shown.iter().enumerate() {
        let (col, row) = (i % per_row, i / per_row);
        let y = top + row as f32 * (CARD_H + GAP) - k.lib_scroll;
        if y + CARD_H < top - 10. || y > STATUS_Y {
            continue;
        }
        let r = [X + col as f32 * (CARD_W + GAP), y, CARD_W, CARD_H];
        let selected = k.lib_sel.as_deref() == Some(card.id.as_str());
        let (hot, _) = c.hit(r, Ui::LibSelect(card.id.clone()), theme::CORNER);
        let lift = c.ease(&format!("card{}", card.id), if hot { 1. } else { 0. });
        let r = [r[0], r[1] - lift * 2., r[2], r[3]];
        if selected {
            c.round(grow(r, 2.), theme::CORNER + 2., theme::SKY, 1.);
        }
        c.panel(r, theme::mix(theme::PANEL, theme::RAISED, lift));
        logo(k, c, card, [r[0] + 10., r[1] + 10., r[2] - 20., 112.]);
        let name = c.fit(Face::Bold, 15., &card.name, r[2] - 24.);
        c.write(
            Face::Bold,
            15.,
            [r[0] + 14., r[1] + 132.],
            0.,
            &name,
            theme::INK,
            1.,
        );
        let by = byline(card);
        let by = c.fit(Face::Plain, 12.5, &by, r[2] - 24.);
        c.write(
            Face::Plain,
            12.5,
            [r[0] + 14., r[1] + 154.],
            0.,
            &by,
            theme::SOFT,
            1.,
        );
        let mut tx = r[0] + 14.;
        for tag in card.tags.iter().take(2) {
            let w = c.measure(Face::Plain, 11., tag) + 14.;
            c.round([tx, r[1] + 176., w, 18.], 9., theme::LINE, 1.);
            c.write(
                Face::Plain,
                11.,
                [tx + 7., r[1] + 178.],
                0.,
                tag,
                theme::SOFT,
                1.,
            );
            tx += w + 4.;
        }
        c.status([r[0] + 14., r[1] + r[3] - 28.], lib.health(card, p), 12.5);
        if card.broken.is_none() {
            let on = lib.on(card, p);
            c.toggle(
                [r[0] + r[2] - 56., r[1] + r[3] - 32., 42., 22.],
                on,
                Ui::LibToggle(card.id.clone()),
                &format!("t{}", card.id),
            );
        }
    }
}

fn byline(card: &Card) -> String {
    let mut parts = Vec::new();
    if !card.author.is_empty() {
        parts.push(format!("By {}", card.author));
    }
    if !card.version.is_empty() {
        parts.push(format!("v{}", card.version));
    }
    if card.openkh {
        parts.push("OpenKH mod".into());
    }
    if card.folder {
        parts.push("project".into());
    }
    if parts.is_empty() {
        card.id.clone()
    } else {
        parts.join(" · ")
    }
}

fn list(k: &Kit, c: &mut Ctx, lib: &Library, shown: &[&Card], top: f32, right: f32) {
    let p = k.store.profile();
    let held = k.lib_drag.as_ref().map(|(id, _)| id.clone());
    let mouse_y = c.mouse.map_or(0., |m| m[1]);
    for (i, card) in shown.iter().enumerate() {
        let y = top + i as f32 * ROW_H - k.lib_scroll;
        if y + ROW_H < top - 4. || y > STATUS_Y - 10. {
            continue;
        }
        let dragging = held.as_deref() == Some(card.id.as_str());
        let y = if dragging { mouse_y - ROW_H / 2. } else { y };
        let r = [X, y, right - X, ROW_H - 8.];
        let selected = k.lib_sel.as_deref() == Some(card.id.as_str());
        let (hot, _) = c.hit(r, Ui::LibSelect(card.id.clone()), 10.);
        if selected {
            c.round(grow(r, 2.), 12., theme::SKY, 1.);
        }
        c.panel(
            r,
            if hot || dragging {
                theme::RAISED
            } else {
                theme::PANEL
            },
        );
        // The handle to drag by.
        let handle = [r[0] + 4., r[1] + 4., 24., r[3] - 8.];
        c.hit(handle, Ui::LibGrab(card.id.clone()), 6.);
        c.icon(
            Icon::Handle,
            [handle[0] + 12., handle[1] + handle[3] / 2.],
            14.,
            theme::FAINT,
            1.,
        );
        c.write(
            Face::Body,
            13.,
            [r[0] + 40., r[1] + 22.],
            0.5,
            &format!("{}", i + 1),
            theme::FAINT,
            1.,
        );
        logo(k, c, card, [r[0] + 56., r[1] + 7., 48., 48.]);
        let x = r[0] + 118.;
        let name = c.fit(Face::Bold, 15., &card.name, 260.);
        c.write(Face::Bold, 15., [x, r[1] + 10.], 0., &name, theme::INK, 1.);
        let by = byline(card);
        let by = c.fit(Face::Plain, 12.5, &by, 260.);
        c.write(Face::Plain, 12.5, [x, r[1] + 33.], 0., &by, theme::SOFT, 1.);
        let hx = r[0] + r[2] - 270.;
        if let Some(reason) = lib.order_reason(card) {
            // The reason, after the byline, as far as the status mark.
            let rx = x + c.measure(Face::Plain, 12.5, &by) + 16.;
            if hx - rx > 80. {
                c.icon(Icon::Up, [rx + 5., r[1] + 41.], 9., theme::SKY, 1.);
                let reason = c.fit(Face::Plain, 12.5, &reason, hx - rx - 30.);
                c.write(
                    Face::Plain,
                    12.5,
                    [rx + 16., r[1] + 33.],
                    0.,
                    &reason,
                    theme::SKY,
                    1.,
                );
            }
        }
        c.status([hx, r[1] + 22.], lib.health(card, p), 12.5);
        c.icon_button(
            [r[0] + r[2] - 128., r[1] + 15., 28., 28.],
            Icon::Up,
            "Load earlier",
            false,
            (i > 0).then(|| Ui::LibMove(card.id.clone(), -1)),
        );
        c.icon_button(
            [r[0] + r[2] - 96., r[1] + 15., 28., 28.],
            Icon::Down,
            "Load later",
            false,
            (i + 1 < shown.len()).then(|| Ui::LibMove(card.id.clone(), 1)),
        );
        if card.broken.is_none() {
            let on = lib.on(card, p);
            c.toggle(
                [r[0] + r[2] - 56., r[1] + 19., 42., 22.],
                on,
                Ui::LibToggle(card.id.clone()),
                &format!("t{}", card.id),
            );
        }
    }
    if !shown.is_empty() {
        c.write(Face::Plain, 12., [X, STATUS_Y - 22.], 0., "Higher in the list loads first and keeps a file two mods both change. Drag by the handle, or use the arrows.", theme::FAINT, 1.);
    }
}

/// The selected mod: what it changes, what is wrong, its fights, its
/// switch, its place, Open in Studio and Remove.
fn detail(k: &Kit, c: &mut Ctx, lib: &Library, card: &Card) {
    let r = [
        paint::W - PANEL_W - 16.,
        TOP_H + 120.,
        PANEL_W,
        STATUS_Y - TOP_H - 132.,
    ];
    c.floating(r);
    c.icon_button(
        [r[0] + r[2] - 38., r[1] + 10., 28., 28.],
        Icon::Close,
        "Close",
        false,
        Some(Ui::LibSelect(card.id.clone())),
    );
    logo(k, c, card, [r[0] + 16., r[1] + 16., 88., 88.]);
    let x = r[0] + 118.;
    c.para(
        Face::Bold,
        17.,
        [x, r[1] + 18.],
        r[2] - 168.,
        &card.name,
        theme::INK,
        2,
    );
    let by = c.fit(Face::Plain, 12.5, &byline(card), r[2] - 140.);
    c.write(Face::Plain, 12.5, [x, r[1] + 62.], 0., &by, theme::SOFT, 1.);
    let p = k.store.profile();
    c.status([x, r[1] + 84.], lib.health(card, p), 13.);
    let mut y = r[1] + 118.;
    if let Some(why) = &card.broken {
        c.para(
            Face::Plain,
            13.5,
            [r[0] + 16., y],
            r[2] - 32.,
            why,
            theme::BAD,
            4,
        );
        y += 80.;
    } else {
        y += c.para(
            Face::Plain,
            13.5,
            [r[0] + 16., y],
            r[2] - 32.,
            &shell::change_words(card),
            theme::INK,
            3,
        ) + 8.;
        if !card.description.is_empty() {
            y += c.para(
                Face::Plain,
                13.,
                [r[0] + 16., y],
                r[2] - 32.,
                &card.description,
                theme::SOFT,
                3,
            ) + 8.;
        }
        if let Some(reason) = lib.order_reason(card) {
            c.icon(Icon::Up, [r[0] + 22., y + 9.], 10., theme::SKY, 1.);
            y += c.para(
                Face::Plain,
                12.5,
                [r[0] + 34., y],
                r[2] - 50.,
                &reason,
                theme::SKY,
                2,
            ) + 6.;
        }
        for w in card.warnings.iter().take(2) {
            c.icon(Icon::Warn, [r[0] + 22., y + 9.], 11., theme::WARN, 1.);
            y += c.para(
                Face::Plain,
                12.5,
                [r[0] + 34., y],
                r[2] - 50.,
                w,
                theme::WARN,
                2,
            ) + 4.;
        }
        for d in lib.missing_dependencies(card) {
            c.icon(Icon::Warn, [r[0] + 22., y + 9.], 11., theme::WARN, 1.);
            y += c.para(
                Face::Plain,
                12.5,
                [r[0] + 34., y],
                r[2] - 50.,
                &format!("Needs {d}, which is not in your Library."),
                theme::WARN,
                2,
            ) + 4.;
        }
    }
    // Fights, side by side.
    let name = |id: &str| {
        lib.cards
            .iter()
            .find(|c| c.id == id)
            .map_or(id.to_owned(), |c| c.name.clone())
    };
    for f in lib
        .fights
        .iter()
        .filter(|f| f.loser == card.id || f.winner == card.id)
        .take(2)
    {
        let settled = p
            .settled
            .iter()
            .any(|[w, l]| *w == f.winner && *l == f.loser);
        let box_ = [
            r[0] + 12.,
            y,
            r[2] - 24.,
            if f.files > 0 { 118. } else { 64. },
        ];
        c.round(
            box_,
            10.,
            if settled || f.files == 0 {
                theme::LINE
            } else {
                theme::WARN
            },
            if settled || f.files == 0 { 1. } else { 0.5 },
        );
        c.round(grow(box_, -1.), 9., theme::BG_LOW, 1.);
        let words = if f.files > 0 {
            format!("Both mods change {}.", f.example)
        } else {
            format!("Both change inside {}: the changes merge.", f.example)
        };
        c.para(
            Face::Body,
            13.,
            [box_[0] + 12., box_[1] + 8.],
            box_[2] - 24.,
            &words,
            theme::INK,
            2,
        );
        if f.files > 0 {
            let half = (box_[2] - 36.) / 2.;
            for (j, (id, wins)) in [(&f.winner, true), (&f.loser, false)].iter().enumerate() {
                let rr = [
                    box_[0] + 12. + j as f32 * (half + 12.),
                    box_[1] + 44.,
                    half,
                    30.,
                ];
                c.round(rr, 7., if *wins { theme::SELECT } else { theme::PANEL }, 1.);
                let label = c.fit(Face::Body, 12.5, &name(id), rr[2] - 60.);
                c.write(
                    Face::Body,
                    12.5,
                    [rr[0] + 10., rr[1] + 7.],
                    0.,
                    &label,
                    theme::INK,
                    1.,
                );
                c.write(
                    Face::Plain,
                    11.5,
                    [rr[0] + rr[2] - 8., rr[1] + 8.],
                    1.,
                    if *wins { "wins" } else { "loses" },
                    if *wins { theme::GOOD } else { theme::FAINT },
                    1.,
                );
            }
            let by = box_[1] + 80.;
            let other = c.fit(Face::Body, 12., &name(&f.loser), 80.);
            c.button(
                [box_[0] + 12., by, 150., 28.],
                &format!("Let {other} win"),
                None,
                Btn::Plain,
                Some(Ui::LibLetWin(f.winner.clone(), f.loser.clone())),
            );
            if !settled {
                c.button(
                    [box_[0] + 170., by, 120., 28.],
                    "Keep it so",
                    None,
                    Btn::Quiet,
                    Some(Ui::LibKeep(f.winner.clone(), f.loser.clone())),
                );
            } else {
                c.write(
                    Face::Plain,
                    12.,
                    [box_[0] + 176., by + 7.],
                    0.,
                    "Settled for this profile",
                    theme::FAINT,
                    1.,
                );
            }
        }
        y += box_[3] + 8.;
    }
    let by = r[1] + r[3] - 52.;
    if card.broken.is_none() {
        let on = lib.on(card, p);
        c.toggle(
            [r[0] + 16., by + 7., 42., 22.],
            on,
            Ui::LibToggle(card.id.clone()),
            &format!("d{}", card.id),
        );
        c.write(
            Face::Body,
            13.5,
            [r[0] + 66., by + 8.],
            0.,
            if on { "On" } else { "Off" },
            theme::INK,
            1.,
        );
    }
    let mut x = r[0] + r[2] - 16.;
    x -= 92.;
    c.button(
        [x, by, 92., 34.],
        "Remove",
        None,
        Btn::Danger,
        Some(Ui::LibRemove(card.id.clone())),
    );
    if card.folder {
        x -= 142.;
        c.button(
            [x, by, 134., 34.],
            "Open in Studio",
            Some(Icon::Studio),
            Btn::Plain,
            Some(Ui::LibOpen(card.place.clone())),
        );
    }
}
