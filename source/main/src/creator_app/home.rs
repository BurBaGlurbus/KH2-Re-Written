//! Home answers three questions in order: where was I (Continue), what can
//! I start (templates), is everything healthy (your mods); and keeps one
//! small tip. A new person sees the templates first and a friendly empty
//! state where Continue would be.
use super::theme::{self, Btn, Ctx, Icon, grow};
use super::workshop::{self, Health};
use super::{Kit, Place, SIDE_W, STATUS_Y, TOP_H, Template, Ui, pages, recipe, tables};
use crate::launcher::paint::{self, Face};

const X: f32 = SIDE_W + 32.;
const W: f32 = paint::W - SIDE_W - 64.;

/// The tips, by the name they are dismissed under.
const TIPS: [(&str, &str); 6] = [
    (
        "ctrlk",
        "Press Ctrl+K to reach any tool, mod or setting by name.",
    ),
    (
        "drop",
        "Drop a .kh2mod file on this window to install it. It asks one question first.",
    ),
    (
        "undo",
        "Every change in the Studio can be undone with Ctrl+Z, or picked from its History.",
    ),
    (
        "profiles",
        "Profiles keep sets of mods apart: one for a challenge run, one for testing your own.",
    ),
    (
        "safe",
        "The game's own files are never changed. Mods are read in their place while they are on.",
    ),
    (
        "play",
        "F5 plays from anywhere. In the Studio it starts a test room with only your project on.",
    ),
];

pub fn draw(k: &Kit, c: &mut Ctx) {
    let has_project = k
        .store
        .last_project
        .as_ref()
        .is_some_and(|p| p.join("mod.json").is_file());
    let mut y = TOP_H + 26.;
    c.write(
        Face::Bold,
        26.,
        [X, y],
        0.,
        if has_project {
            "Welcome back"
        } else {
            "Welcome to the Mythril Workshop"
        },
        theme::INK,
        1.,
    );
    c.write(
        Face::Plain,
        15.,
        [X, y + 38.],
        0.,
        if has_project {
            "Pick up where you left off, or start something new."
        } else {
            "Make a mod in minutes: pick a template, change it, press Play."
        },
        theme::SOFT,
        1.,
    );
    y += 96.;
    if has_project {
        continue_card(k, c, y);
        mods_card(k, c, y);
        templates(c, y + 196.);
    } else {
        templates(c, y);
        continue_card(k, c, y + 196.);
        mods_card(k, c, y + 196.);
    }
    tip(k, c);
}

fn continue_card(k: &Kit, c: &mut Ctx, y: f32) {
    let r = [X, y, W * 0.6 - 10., 176.];
    c.label([r[0], y - 18.], "Continue");
    let Some(folder) = k
        .store
        .last_project
        .clone()
        .filter(|p| p.join("mod.json").is_file())
    else {
        c.panel(r, theme::PANEL);
        // A small drawing: a crystal over a dotted line.
        let (cx, cy) = (r[0] + 80., r[1] + 88.);
        c.icon(Icon::Star, [cx, cy - 8.], 46., theme::SKY, 0.5);
        for i in 0..7 {
            c.fill(
                [cx - 42. + i as f32 * 13., cy + 36., 6., 2.],
                theme::LINE,
                1.,
            );
        }
        c.write(
            Face::Bold,
            17.,
            [r[0] + 160., r[1] + 40.],
            0.,
            "Your projects will show up here",
            theme::INK,
            1.,
        );
        c.para(
            Face::Plain,
            14.,
            [r[0] + 160., r[1] + 70.],
            r[2] - 190.,
            "Nothing made yet. A template gets you a working mod you can change and play at once.",
            theme::SOFT,
            2,
        );
        c.button(
            [r[0] + 160., r[1] + r[3] - 54., 190., 36.],
            "Make my first mod",
            Some(Icon::Plus),
            Btn::Gold,
            Some(Ui::Use(Template::Attack)),
        );
        return;
    };
    let hot = c.mouse.is_some_and(|m| theme::inside(r, m));
    let lift = c.ease("continue", if hot { 1. } else { 0. });
    let r = [r[0], r[1] - lift * 2., r[2], r[3]];
    c.panel(r, theme::mix(theme::PANEL, theme::RAISED, lift));
    let pic = [r[0] + 18., r[1] + 18., 140., 140.];
    c.round(pic, 10., theme::BG, 1.);
    let key = k
        .library
        .as_ref()
        .and_then(|l| l.cards.iter().find(|card| card.place == folder))
        .map(super::shell::picture_key);
    match key.and_then(|key| k.pictures.get(&key).copied().flatten()) {
        Some((sheet, size)) => c.picture(grow(pic, -8.), sheet, size),
        None => c.icon(
            Icon::Box,
            [pic[0] + 70., pic[1] + 70.],
            46.,
            theme::SOFT,
            1.,
        ),
    }
    let x = r[0] + 180.;
    let name = pages::mod_name(&folder);
    let name = if name.is_empty() {
        pages::stem(&folder)
    } else {
        name
    };
    let name = c.fit(Face::Bold, 20., &name, r[2] - 200.);
    c.write(Face::Bold, 20., [x, r[1] + 22.], 0., &name, theme::INK, 1.);
    let edited = std::fs::metadata(folder.join("mod.json"))
        .and_then(|m| m.modified())
        .ok();
    let newest = newest_in(&folder).or(edited);
    let when = newest.map_or_else(|| "a while ago".to_owned(), workshop::ago);
    c.write(
        Face::Plain,
        14.,
        [x, r[1] + 54.],
        0.,
        &format!("Last edited {when}"),
        theme::SOFT,
        1.,
    );
    c.icon(Icon::Check, [x + 6., r[1] + 86.], 11., theme::GOOD, 1.);
    c.write(
        Face::Plain,
        14.,
        [x + 18., r[1] + 77.],
        0.,
        "0 unsaved changes: everything saves as you go",
        theme::SOFT,
        1.,
    );
    let count = |kind: &str| pages::recipes(&folder, kind).len();
    let parts = [
        (count(recipe::ATTACKS), "attack"),
        (count(recipe::SPELLS), "spell"),
        (count(tables::ITEMS), "item change"),
        (count(tables::TEXTS), "text change"),
    ];
    let inside: Vec<String> = parts
        .iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, what)| format!("{n} {what}{}", if *n == 1 { "" } else { "s" }))
        .collect();
    let inside = if inside.is_empty() {
        "Empty so far".to_owned()
    } else {
        inside.join(", ")
    };
    c.write(
        Face::Plain,
        14.,
        [x, r[1] + 100.],
        0.,
        &inside,
        theme::FAINT,
        1.,
    );
    c.button(
        [x, r[1] + r[3] - 52., 130., 36.],
        "Resume",
        Some(Icon::Right),
        Btn::Gold,
        Some(Ui::Resume),
    );
    c.button(
        [x + 140., r[1] + r[3] - 52., 110., 36.],
        "Share it",
        Some(Icon::Share),
        Btn::Quiet,
        Some(Ui::Go(Place::Share)),
    );
}

fn newest_in(folder: &std::path::Path) -> Option<std::time::SystemTime> {
    let mut newest = None;
    let mut stack = vec![folder.to_path_buf()];
    let mut seen = 0;
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            seen += 1;
            if seen > 500 {
                return newest;
            }
            if let Ok(m) = e.metadata() {
                if m.is_dir() {
                    stack.push(e.path());
                } else if let Ok(t) = m.modified() {
                    newest = Some(newest.map_or(t, |n: std::time::SystemTime| n.max(t)));
                }
            }
        }
    }
    newest
}

/// Your mods: the active profile, how many are on, a health badge.
fn mods_card(k: &Kit, c: &mut Ctx, y: f32) {
    let r = [X + W * 0.6 + 10., y, W * 0.4 - 10., 176.];
    c.label([r[0], y - 18.], "Your mods");
    c.panel(r, theme::PANEL);
    let x = r[0] + 22.;
    c.icon(Icon::Profile, [x + 8., r[1] + 30.], 15., theme::SOFT, 1.);
    let name = c.fit(Face::Bold, 17., &k.store.active, r[2] - 70.);
    c.write(
        Face::Bold,
        17.,
        [x + 24., r[1] + 19.],
        0.,
        &name,
        theme::INK,
        1.,
    );
    match &k.library {
        None => {
            c.round([x, r[1] + 60., r[2] - 44., 14.], 7., theme::RAISED, 1.);
            c.round([x, r[1] + 84., r[2] * 0.4, 14.], 7., theme::RAISED, 1.);
        }
        Some(lib) => {
            let p = k.store.profile();
            let on = lib.cards.iter().filter(|card| lib.on(card, p)).count();
            c.write(
                Face::Plain,
                14.5,
                [x, r[1] + 56.],
                0.,
                &format!("{on} of {} mods on", lib.cards.len()),
                theme::SOFT,
                1.,
            );
            let worst = lib
                .cards
                .iter()
                .map(|card| lib.health(card, p))
                .max()
                .unwrap_or(Health::Good);
            let attention = lib
                .cards
                .iter()
                .filter(|card| lib.health(card, p) != Health::Good)
                .count();
            c.status([x, r[1] + 84.], worst, 14.);
            if attention > 0 {
                c.write(
                    Face::Plain,
                    13.5,
                    [x + 130., r[1] + 85.],
                    0.,
                    &format!("{attention} need attention"),
                    theme::SOFT,
                    1.,
                );
            }
        }
    }
    c.button(
        [x, r[1] + r[3] - 52., 150., 36.],
        "Open Library",
        Some(Icon::Library),
        Btn::Plain,
        Some(Ui::Go(Place::Library)),
    );
}

fn templates(c: &mut Ctx, y: f32) {
    c.label([X, y - 18.], "Start something new");
    let cards = [
        (
            Template::Attack,
            Icon::Attack,
            "Custom attack",
            "A new move for Sora, with its hits on a timeline.",
        ),
        (
            Template::Spell,
            Icon::Spell,
            "New spell",
            "A Magic menu entry built on one of the six spells.",
        ),
        (
            Template::Keyblade,
            Icon::Keyblade,
            "Keyblade tweak",
            "A Keyblade's name, strength, magic and ability.",
        ),
        (
            Template::Text,
            Icon::Text,
            "Menu wording",
            "Rename items and change menu text, searching it all.",
        ),
        (
            Template::Blank,
            Icon::Plus,
            "Blank project",
            "An empty project, named by you.",
        ),
    ];
    let gap = 14.;
    let w = (W - gap * 4.) / 5.;
    for (i, (template, icon, title, line)) in cards.iter().enumerate() {
        let r = [X + i as f32 * (w + gap), y, w, 156.];
        let (hot, focused) = c.hit(r, Ui::Use(*template), theme::CORNER);
        let lift = c.ease(&format!("tpl{i}"), if hot || focused { 1. } else { 0. });
        let r = [r[0], r[1] - lift * 3., r[2], r[3]];
        c.panel(r, theme::mix(theme::PANEL, theme::RAISED, lift));
        let colour = if *template == Template::Blank {
            theme::SOFT
        } else {
            theme::GOLD
        };
        c.round([r[0] + 16., r[1] + 16., 40., 40.], 10., theme::BG, 1.);
        c.icon(*icon, [r[0] + 36., r[1] + 36.], 20., colour, 1.);
        c.write(
            Face::Bold,
            15.,
            [r[0] + 16., r[1] + 68.],
            0.,
            title,
            theme::INK,
            1.,
        );
        c.para(
            Face::Plain,
            12.5,
            [r[0] + 16., r[1] + 92.],
            r[2] - 32.,
            line,
            theme::SOFT,
            2,
        );
        if lift > 0.05 {
            c.write(
                Face::Body,
                12.5,
                [r[0] + 16., r[1] + r[3] - 24.],
                0.,
                "Use template",
                theme::SKY,
                lift,
            );
        }
    }
}

fn tip(k: &Kit, c: &mut Ctx) {
    let Some((id, words)) = TIPS
        .iter()
        .find(|(id, _)| !k.store.tips_dismissed.iter().any(|d| d == id))
    else {
        return;
    };
    let r = [X, STATUS_Y - 74., W * 0.6 - 10., 56.];
    c.panel(r, theme::BG_LOW);
    c.icon(Icon::Info, [r[0] + 24., r[1] + 28.], 15., theme::SKY, 1.);
    c.write(
        Face::Body,
        13.,
        [r[0] + 44., r[1] + 10.],
        0.,
        "Tip",
        theme::SKY,
        1.,
    );
    let words = c.fit(Face::Plain, 13.5, words, r[2] - 150.);
    c.write(
        Face::Plain,
        13.5,
        [r[0] + 44., r[1] + 28.],
        0.,
        &words,
        theme::INK,
        1.,
    );
    c.button(
        [r[0] + r[2] - 96., r[1] + 12., 82., 32.],
        "Dismiss",
        None,
        Btn::Quiet,
        Some(Ui::DismissTip((*id).to_owned())),
    );
    // The build's own note.
    let r = [X + W * 0.6 + 10., STATUS_Y - 74., W * 0.4 - 10., 56.];
    c.panel(r, theme::BG_LOW);
    c.write(
        Face::Body,
        13.,
        [r[0] + 18., r[1] + 10.],
        0.,
        "Mythril Workshop is a working title",
        theme::SOFT,
        1.,
    );
    c.write(
        Face::Plain,
        12.5,
        [r[0] + 18., r[1] + 29.],
        0.,
        "Unofficial fan project. Not affiliated with Square Enix or Disney.",
        theme::FAINT,
        1.,
    );
}
