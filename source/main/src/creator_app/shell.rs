//! The one layout every place shares: the sidebar (Home, Library, Studio,
//! Share, Settings at the bottom; icons with words), the top bar (the
//! project, the profile, search that is also the palette, the gold Play),
//! the status bar (the game, saving, warnings), and what floats over them:
//! the running game's card, notes with Undo, the palette and menus, a
//! dropped mod's question, problem cards and the name prompts.
use super::theme::{self, Btn, Ctx, Icon, grow};
use super::{
    Kit, Place, Purpose, SIDE_W, STATUS_Y, TOP_H, Tool, Ui, actions, covered, draw, home, library,
    pages, settings, setup, share, tools,
};
use crate::launcher::paint::{self, Face};
use bevy::prelude::*;
use std::path::PathBuf;
use visual::overlay::Ui2dFrame;

/// Rows a palette or menu shows at once.
pub const CHOICES: usize = 10;
/// The profile dropdown's place in the top bar: x and width.
pub const PROFILE: (f32, f32) = (372., 214.);
/// Where the Studio's New menu opens.
pub const NEW_X: f32 = 640.;
const SEARCH: [f32; 4] = [600., 10., 330., 36.];
const PLAY: [f32; 4] = [paint::W - 166., 9., 150., 38.];

pub fn draw(k: &Kit, c: &mut Ctx) {
    c.backdrop();
    let modal = covered(k);
    let mouse = c.mouse;
    if modal {
        c.mouse = None;
    }
    if k.place == Place::Setup {
        setup::draw(k, c);
    } else {
        match k.place {
            Place::Home => home::draw(k, c),
            Place::Library => library::draw(k, c),
            Place::Studio => match k.tool {
                Tool::Project => draw::workspace(k, c),
                _ => tools::draw(k, c),
            },
            Place::Share => share::draw(k, c),
            Place::Settings => settings::draw(k, c),
            Place::Setup => {}
        }
        sidebar(k, c);
        top_bar(k, c);
        status_bar(k, c);
        if !modal {
            game_card(k, c);
        }
    }
    if !modal {
        toast(k, c);
    }
    if modal {
        c.regions.clear();
        c.mouse = mouse;
        c.fill([0., 0., paint::W, paint::H], 0x02040c, 0.6);
    }
    if k.history_open {
        draw::history(k, c);
    }
    if k.pick.is_some() {
        draw::pick_list(k, c);
    }
    if let Some(ch) = &k.chooser {
        chooser(ch, c);
    }
    if k.incoming.is_some() {
        incoming(k, c);
    }
    if let Some(t) = k.typing.as_ref()
        && let Some(asks) = t.purpose.asks()
    {
        prompt(
            c,
            asks,
            &t.text,
            matches!(t.purpose, Purpose::Ws(super::Field::ProfileCode)),
        );
    }
    if let Some(e) = &k.error {
        error(e, c);
    }
}

fn sidebar(k: &Kit, c: &mut Ctx) {
    c.fill([0., 0., SIDE_W, STATUS_Y], theme::BG, 0.92);
    c.fill([SIDE_W - 1., 0., 1., STATUS_Y], theme::LINE, 1.);
    // The Workshop's mark: a cut crystal, drawn here.
    let (x, y) = (SIDE_W / 2., 28.);
    let pts = [
        [x, y - 13.],
        [x + 10., y - 4.],
        [x + 6., y + 12.],
        [x - 6., y + 12.],
        [x - 10., y - 4.],
        [x, y - 13.],
    ];
    for w in pts.windows(2) {
        c.line(w[0], w[1], 1.6, paint::rgba(theme::SKY, 1.));
    }
    c.line(
        [x - 10., y - 4.],
        [x + 10., y - 4.],
        1.2,
        paint::rgba(theme::SKY, 0.7),
    );
    c.line(
        [x, y - 13.],
        [x, y + 12.],
        1.2,
        paint::rgba(theme::SKY, 0.5),
    );
    let items = [
        (Place::Home, Icon::Home, "Home"),
        (Place::Library, Icon::Library, "Library"),
        (Place::Studio, Icon::Studio, "Studio"),
        (Place::Share, Icon::Share, "Share"),
    ];
    for (i, (place, icon, word)) in items.iter().enumerate() {
        nav(
            k,
            c,
            [8., 70. + i as f32 * 66., SIDE_W - 16., 60.],
            *place,
            *icon,
            word,
        );
    }
    nav(
        k,
        c,
        [8., STATUS_Y - 72., SIDE_W - 16., 60.],
        Place::Settings,
        Icon::Settings,
        "Settings",
    );
}

fn nav(k: &Kit, c: &mut Ctx, r: [f32; 4], place: Place, icon: Icon, word: &str) {
    let on = k.place == place;
    let (hot, _) = c.hit(r, Ui::Go(place), 10.);
    let t = c.ease(
        &format!("nav{word}"),
        if on {
            1.
        } else if hot {
            0.5
        } else {
            0.
        },
    );
    if t > 0. {
        c.round(
            r,
            10.,
            if on { theme::SELECT } else { theme::RAISED },
            t.min(1.),
        );
    }
    if on {
        c.round([r[0] - 8., r[1] + 14., 3., r[3] - 28.], 2., theme::SKY, 1.);
    }
    let ink = if on || hot { theme::INK } else { theme::SOFT };
    c.icon(
        icon,
        [r[0] + r[2] / 2., r[1] + 22.],
        20.,
        if on { theme::SKY } else { ink },
        1.,
    );
    c.write(
        Face::Body,
        12.5,
        [r[0] + r[2] / 2., r[1] + 38.],
        0.5,
        word,
        ink,
        1.,
    );
}

/// The project shown in the top bar: the Studio's, else the last one.
fn project_name(k: &Kit) -> String {
    let folder = super::mod_of(&k.sel).or_else(|| k.store.last_project.clone());
    match folder {
        Some(f) => {
            let name = pages::mod_name(&f);
            if name.is_empty() {
                pages::stem(&f)
            } else {
                name
            }
        }
        None => "No project yet".into(),
    }
}

fn top_bar(k: &Kit, c: &mut Ctx) {
    c.fill([SIDE_W, 0., paint::W - SIDE_W, TOP_H], theme::BG, 0.92);
    c.fill([SIDE_W, TOP_H - 1., paint::W - SIDE_W, 1.], theme::LINE, 1.);
    c.label([SIDE_W + 20., 9.], "Project");
    let name = project_name(k);
    let name = c.fit(Face::Bold, 16., &name, PROFILE.0 - SIDE_W - 40.);
    c.write(
        Face::Bold,
        16.,
        [SIDE_W + 20., 25.],
        0.,
        &name,
        theme::INK,
        1.,
    );
    // The profile.
    let r = [PROFILE.0, 9., PROFILE.1, 38.];
    let (hot, _) = c.hit(r, Ui::ProfileMenu, 9.);
    c.round(r, 9., if hot { 0x3a4a80 } else { theme::LINE }, 1.);
    c.round(grow(r, -1.), 8., theme::PANEL, 1.);
    c.icon(
        Icon::Profile,
        [r[0] + 18., r[1] + 19.],
        15.,
        theme::SOFT,
        1.,
    );
    c.write(
        Face::Plain,
        11.,
        [r[0] + 34., r[1] + 3.],
        0.,
        "Profile",
        theme::FAINT,
        1.,
    );
    let active = c.fit(Face::Body, 14., &k.store.active, r[2] - 64.);
    c.write(
        Face::Body,
        14.,
        [r[0] + 34., r[1] + 16.],
        0.,
        &active,
        theme::INK,
        1.,
    );
    c.icon(
        Icon::Down,
        [r[0] + r[2] - 16., r[1] + 19.],
        10.,
        theme::SOFT,
        1.,
    );
    // Search, which is the palette.
    let (hot, _) = c.hit(SEARCH, Ui::Palette, 9.);
    c.round(SEARCH, 9., if hot { 0x3a4a80 } else { theme::LINE }, 1.);
    c.round(grow(SEARCH, -1.), 8., theme::BG_LOW, 1.);
    c.icon(
        Icon::Search,
        [SEARCH[0] + 18., SEARCH[1] + 18.],
        14.,
        theme::SOFT,
        1.,
    );
    let ty = c.mid(SEARCH[1], SEARCH[3], 14.);
    c.write(
        Face::Plain,
        14.,
        [SEARCH[0] + 36., ty],
        0.,
        "Search or jump to...",
        theme::FAINT,
        1.,
    );
    let r = [SEARCH[0] + SEARCH[2] - 58., SEARCH[1] + 8., 48., 20.];
    c.round(r, 5., theme::LINE, 1.);
    c.write(
        Face::Plain,
        11.5,
        [r[0] + 24., r[1] + 3.],
        0.5,
        "Ctrl+K",
        theme::SOFT,
        1.,
    );
    // Play.
    let running = k.run.is_some();
    let ready = !running && k.problem.is_none();
    if ready && !c.reduce {
        let breath = 0.5 + 0.5 * (c.now * 1.6).sin();
        c.round(
            grow(PLAY, 2. + breath * 2.),
            11. + breath * 2.,
            theme::GOLD,
            0.10 + breath * 0.10,
        );
    }
    let what = if k.place == Place::Studio && super::mod_of(&k.sel).is_some() {
        "Play project"
    } else {
        "Play"
    };
    if running {
        c.button(
            PLAY,
            "Running",
            Some(Icon::Play),
            Btn::Plain,
            Some(Ui::Play),
        );
        c.round([PLAY[0] + 14., PLAY[1] + 16., 7., 7.], 3.5, theme::GOOD, 1.);
    } else {
        c.button(PLAY, what, Some(Icon::Play), Btn::Gold, Some(Ui::Play));
    }
}

fn status_bar(k: &Kit, c: &mut Ctx) {
    let y = STATUS_Y;
    c.fill([0., y, paint::W, paint::H - y], 0x080c1c, 1.);
    c.fill([0., y, paint::W, 1.], theme::LINE, 1.);
    let ty = y + 5.;
    let mut x = 14.;
    let (icon, ink, words) = if !k.game.attacks.is_empty() {
        (Icon::Check, theme::GOOD, "Game found".to_owned())
    } else if !k.game_note.is_empty() {
        (
            Icon::Warn,
            theme::WARN,
            "Game not found: lists typed by hand".to_owned(),
        )
    } else {
        (Icon::History, theme::SOFT, "Reading the game...".to_owned())
    };
    c.icon(icon, [x + 6., y + 13.], 11., ink, 1.);
    x += 18.;
    x += c.write(Face::Plain, 12.5, [x, ty], 0., &words, ink, 1.) + 24.;
    // Saving: every change is written at once.
    let (flash, words) = match k.saved_at {
        Some((at, when)) => (
            (1. - (k.now - at) / 0.8).clamp(0., 1.),
            format!("Auto-saved {}", super::workshop::ago(when)),
        ),
        None => (0., "Changes save as you make them".to_owned()),
    };
    if flash > 0. && !c.reduce {
        let w = c.measure(Face::Plain, 12.5, &words) + 26.;
        c.round([x - 6., y + 3., w, 19.], 6., theme::GOOD, 0.25 * flash);
    }
    c.icon(Icon::Check, [x + 5., y + 13.], 10., theme::SOFT, 1.);
    x += 16.;
    x += c.write(Face::Plain, 12.5, [x, ty], 0., &words, theme::SOFT, 1.) + 24.;
    // Warnings, a badge to click.
    let warnings = k.library.as_ref().map_or(0, |l| {
        l.cards
            .iter()
            .filter(|card| l.health(card, k.store.profile()) != super::workshop::Health::Good)
            .count()
    });
    if warnings > 0 {
        let words = format!(
            "{warnings} mod{} need{} a look",
            if warnings == 1 { "" } else { "s" },
            if warnings == 1 { "s" } else { "" }
        );
        let w = c.measure(Face::Body, 12.5, &words) + 34.;
        let r = [x - 6., y + 3., w, 19.];
        let (hot, _) = c.hit(r, Ui::LibFilter(Some("attention".into())), 6.);
        c.round(r, 6., theme::WARN, if hot { 0.3 } else { 0.18 });
        c.icon(Icon::Warn, [x + 6., y + 13.], 10., theme::WARN, 1.);
        c.write(Face::Body, 12.5, [x + 18., ty], 0., &words, theme::WARN, 1.);
    }
    if !k.said.is_empty() && k.place == Place::Studio {
        let room = paint::W - x - 420.;
        let said = c.fit(Face::Plain, 12.5, &k.said, room.max(100.));
        c.write(
            Face::Plain,
            12.5,
            [paint::W - 300., ty],
            1.,
            &said,
            theme::GOLD,
            1.,
        );
    }
    c.write(
        Face::Plain,
        12.,
        [paint::W - 14., ty],
        1.,
        "Ctrl+K search  ·  F5 play  ·  Tab moves",
        theme::FAINT,
        1.,
    );
}

/// "Game running", with Reload changes and Stop.
fn game_card(k: &Kit, c: &mut Ctx) {
    let Some(run) = k.run.as_ref().filter(|r| r.card) else {
        return;
    };
    let r = [paint::W - 376., STATUS_Y - 128., 360., 112.];
    c.floating(r);
    c.round([r[0] + 16., r[1] + 20., 9., 9.], 4.5, theme::GOOD, 1.);
    c.write(
        Face::Bold,
        15.,
        [r[0] + 34., r[1] + 14.],
        0.,
        "Game running",
        theme::INK,
        1.,
    );
    let what = c.fit(Face::Plain, 13., &run.what, r[2] - 70.);
    c.write(
        Face::Plain,
        13.,
        [r[0] + 16., r[1] + 40.],
        0.,
        &what,
        theme::SOFT,
        1.,
    );
    c.icon_button(
        [r[0] + r[2] - 36., r[1] + 10., 26., 26.],
        Icon::Close,
        "Hide",
        false,
        Some(Ui::HideGameCard),
    );
    let by = r[1] + r[3] - 46.;
    c.button(
        [r[0] + 16., by, 150., 32.],
        "Reload changes",
        Some(Icon::Restore),
        Btn::Plain,
        Some(Ui::ReloadGame),
    );
    c.button(
        [r[0] + 174., by, 76., 32.],
        "Stop",
        Some(Icon::Stop),
        Btn::Quiet,
        Some(Ui::StopGame),
    );
    c.button(
        [r[0] + 258., by, 86., 32.],
        "Log",
        Some(Icon::Log),
        Btn::Quiet,
        Some(Ui::Tool(Tool::Log)),
    );
}

fn toast(k: &Kit, c: &mut Ctx) {
    let Some(t) = &k.toast else {
        return;
    };
    let age = k.now - t.at;
    let show = c.ease("toast", if age < 5.6 { 1. } else { 0. });
    let w = (c.measure(Face::Plain, 14., &t.text) + 60. + if t.undo.is_some() { 90. } else { 0. })
        .min(760.);
    let lift = (1. - show) * 16.;
    let y = if k.run.as_ref().is_some_and(|r| r.card) {
        STATUS_Y - 190.
    } else {
        STATUS_Y - 62.
    };
    let r = [SIDE_W + (paint::W - SIDE_W - w) / 2., y + lift, w, 44.];
    c.floating(r);
    c.icon(Icon::Check, [r[0] + 20., r[1] + 22.], 13., theme::GOOD, 1.);
    let room = r[2] - 50. - if t.undo.is_some() { 90. } else { 0. };
    let text = c.fit(Face::Plain, 14., &t.text, room);
    let ty = c.mid(r[1], r[3], 14.);
    c.write(
        Face::Plain,
        14.,
        [r[0] + 36., ty],
        0.,
        &text,
        theme::INK,
        1.,
    );
    if t.undo.is_some() {
        c.button(
            [r[0] + r[2] - 84., r[1] + 7., 72., 30.],
            "Undo",
            Some(Icon::Undo),
            Btn::Quiet,
            Some(Ui::ToastUndo),
        );
    }
}

fn chooser(ch: &super::Chooser, c: &mut Ctx) {
    let shown = ch.shown();
    let rows = shown.len().min(CHOICES);
    let w = if ch.at.is_some() { 330. } else { 560. };
    let head = if ch.search { 66. } else { 40. };
    let h = head + rows.max(1) as f32 * 38. + 34.;
    let [x, y] = ch
        .at
        .unwrap_or([SIDE_W + (paint::W - SIDE_W - w) / 2., 80.]);
    let r = [x, y, w, h];
    c.floating(r);
    c.write(
        Face::Bold,
        14.,
        [x + 18., y + 12.],
        0.,
        &ch.title,
        theme::INK,
        1.,
    );
    if ch.search {
        let f = [x + 16., y + 34., w - 32., 26.];
        c.round(f, 7., theme::BG, 1.);
        c.icon(Icon::Search, [f[0] + 14., f[1] + 13.], 12., theme::SOFT, 1.);
        let caret = if (c.now * 2.) as i32 % 2 == 0 {
            "|"
        } else {
            " "
        };
        let (text, ink) = if ch.filter.is_empty() {
            (
                format!("Type a tool, a mod, a setting{caret}"),
                theme::FAINT,
            )
        } else {
            (format!("{}{caret}", ch.filter), theme::INK)
        };
        c.write(
            Face::Plain,
            13.5,
            [f[0] + 28., f[1] + 4.],
            0.,
            &text,
            ink,
            1.,
        );
    }
    if shown.is_empty() {
        c.write(
            Face::Plain,
            14.,
            [x + 18., y + head + 10.],
            0.,
            "Nothing by that name. Try fewer letters.",
            theme::SOFT,
            1.,
        );
    }
    for (line, i) in (ch.scroll..(ch.scroll + CHOICES).min(shown.len())).enumerate() {
        let choice = shown[i];
        let rr = [x + 8., y + head + line as f32 * 38., w - 16., 36.];
        let (hot, _) = c.hit(rr, Ui::Choice(i), 8.);
        if i == ch.cursor || hot {
            c.round(
                rr,
                8.,
                if i == ch.cursor {
                    theme::SELECT
                } else {
                    theme::RAISED
                },
                1.,
            );
        }
        c.icon(
            choice.icon,
            [rr[0] + 18., rr[1] + 18.],
            14.,
            if i == ch.cursor {
                theme::SKY
            } else {
                theme::SOFT
            },
            1.,
        );
        let label = c.fit(Face::Body, 14., &choice.label, rr[2] * 0.6);
        c.write(
            Face::Body,
            14.,
            [rr[0] + 38., rr[1] + 9.],
            0.,
            &label,
            theme::INK,
            1.,
        );
        let detail = c.fit(Face::Plain, 12.5, &choice.detail, rr[2] * 0.33);
        c.write(
            Face::Plain,
            12.5,
            [rr[0] + rr[2] - 12., rr[1] + 10.],
            1.,
            &detail,
            theme::FAINT,
            1.,
        );
    }
    c.write(
        Face::Plain,
        12.,
        [x + 18., y + h - 24.],
        0.,
        "Up and Down to choose  ·  Enter to go  ·  Esc to close",
        theme::FAINT,
        1.,
    );
}

fn incoming(k: &Kit, c: &mut Ctx) {
    let Some(inc) = &k.incoming else {
        return;
    };
    let card = &inc.card;
    let r = [SIDE_W + (paint::W - SIDE_W - 560.) / 2., 150., 560., 330.];
    c.floating(r);
    c.label([r[0] + 24., r[1] + 20.], "Install a mod");
    let pic = [r[0] + 24., r[1] + 48., 120., 120.];
    c.round(pic, 10., theme::BG, 1.);
    match card
        .logo
        .as_ref()
        .and_then(|_| k.pictures.get(&picture_key(card)).copied().flatten())
    {
        Some((sheet, size)) => c.picture(grow(pic, -6.), sheet, size),
        None => c.icon(
            Icon::Box,
            [pic[0] + 60., pic[1] + 60.],
            40.,
            theme::SOFT,
            1.,
        ),
    }
    let x = r[0] + 164.;
    let name = c.fit(Face::Bold, 20., &card.name, r[2] - 190.);
    c.write(Face::Bold, 20., [x, r[1] + 46.], 0., &name, theme::INK, 1.);
    let by = [
        (!card.author.is_empty()).then(|| format!("By {}", card.author)),
        (!card.version.is_empty()).then(|| format!("Version {}", card.version)),
        Some(size_words(card.size)),
        inc.from
            .file_name()
            .map(|n| format!("from {}", n.to_string_lossy())),
    ];
    let by: Vec<String> = by.into_iter().flatten().collect();
    c.write(
        Face::Plain,
        13.5,
        [x, r[1] + 76.],
        0.,
        &by.join("  ·  "),
        theme::SOFT,
        1.,
    );
    let changes = change_words(card);
    c.para(
        Face::Plain,
        14.,
        [x, r[1] + 102.],
        r[2] - 190.,
        &changes,
        theme::INK,
        3,
    );
    if !card.dependencies.is_empty() {
        c.write(
            Face::Plain,
            13.,
            [x, r[1] + 166.],
            0.,
            &format!("Needs: {}", card.dependencies.join(", ")),
            theme::WARN,
            1.,
        );
    }
    if !card.description.is_empty() {
        c.para(
            Face::Plain,
            13.5,
            [r[0] + 24., r[1] + 190.],
            r[2] - 48.,
            &card.description,
            theme::SOFT,
            2,
        );
    }
    c.write(
        Face::Body,
        15.,
        [r[0] + 24., r[1] + 244.],
        0.,
        "Add to current profile?",
        theme::INK,
        1.,
    );
    let profile = format!("\"{}\"", k.store.active);
    c.write(
        Face::Plain,
        13.,
        [r[0] + 214., r[1] + 245.],
        0.,
        &profile,
        theme::SOFT,
        1.,
    );
    let by = r[1] + r[3] - 54.;
    c.button(
        [r[0] + r[2] - 304., by, 136., 36.],
        "Install, off",
        None,
        Btn::Plain,
        Some(Ui::InstallYes(false)),
    );
    c.button(
        [r[0] + r[2] - 160., by, 136., 36.],
        "Yes, add it",
        Some(Icon::Check),
        Btn::Gold,
        Some(Ui::InstallYes(true)),
    );
    c.button(
        [r[0] + 24., by, 90., 36.],
        "Cancel",
        None,
        Btn::Quiet,
        Some(Ui::InstallNo),
    );
}

pub fn size_words(bytes: u64) -> String {
    match bytes {
        0..1024 => format!("{bytes} bytes"),
        1024..1_048_576 => format!("{} KB", bytes / 1024),
        _ => format!("{:.1} MB", bytes as f64 / 1_048_576.),
    }
}

/// What a mod changes, in words.
pub fn change_words(card: &super::workshop::Card) -> String {
    let mut parts = Vec::new();
    let n = |count: usize, one: &str, many: &str| {
        format!("{count} {}", if count == 1 { one } else { many })
    };
    if card.files > 0 {
        parts.push(n(
            card.files,
            "file of the game replaced",
            "files of the game replaced",
        ));
    }
    if card.edits > 0 {
        parts.push(n(
            card.edits,
            "change inside the game's files",
            "changes inside the game's files",
        ));
    }
    if card.creations > 0 {
        parts.push(n(
            card.creations,
            "new attack or spell",
            "new attacks and spells",
        ));
    }
    if parts.is_empty() {
        "It changes nothing yet.".into()
    } else {
        let mut words = parts.join(", ");
        if let Some(first) = words.get_mut(0..1) {
            first.make_ascii_uppercase();
        }
        if !card.tags.is_empty() {
            words.push_str(&format!(". {}", card.tags.join(", ")));
        }
        format!("{words}.")
    }
}

fn prompt(c: &mut Ctx, asks: &str, text: &str, mono: bool) {
    let r = [SIDE_W + (paint::W - SIDE_W - 540.) / 2., 260., 540., 150.];
    c.floating(r);
    c.write(
        Face::Bold,
        16.,
        [r[0] + 24., r[1] + 20.],
        0.,
        asks,
        theme::INK,
        1.,
    );
    let f = [r[0] + 24., r[1] + 56., r[2] - 48., 38.];
    c.field(f, "", "", "", Some(text), Ui::CloseOverlay, mono);
    c.write(
        Face::Plain,
        12.5,
        [r[0] + 24., r[1] + 112.],
        0.,
        "Enter to keep it  ·  Esc to leave",
        theme::FAINT,
        1.,
    );
}

fn error(e: &super::ErrorCard, c: &mut Ctx) {
    let r = [SIDE_W + (paint::W - SIDE_W - 560.) / 2., 200., 560., 236.];
    c.floating(r);
    c.icon(Icon::Warn, [r[0] + 32., r[1] + 34.], 22., theme::WARN, 1.);
    c.para(
        Face::Bold,
        17.,
        [r[0] + 58., r[1] + 22.],
        r[2] - 82.,
        &e.what,
        theme::INK,
        2,
    );
    c.label([r[0] + 58., r[1] + 66.], "Why");
    c.para(
        Face::Plain,
        14.,
        [r[0] + 58., r[1] + 84.],
        r[2] - 82.,
        &e.why,
        theme::SOFT,
        4,
    );
    let by = r[1] + r[3] - 52.;
    let mut x = r[0] + r[2] - 24.;
    if let Some((label, fix)) = &e.fix {
        let w = c.measure(Face::Body, 14., label) + 40.;
        x -= w;
        c.button(
            [x, by, w, 34.],
            label,
            None,
            Btn::Gold,
            Some(Ui::ErrorFix(Box::new(fix.clone()))),
        );
        x -= 10.;
    }
    c.button(
        [x - 84., by, 84., 34.],
        "Close",
        None,
        Btn::Plain,
        Some(Ui::CloseOverlay),
    );
    if !e.details.is_empty() {
        c.button(
            [r[0] + 50., by, 130., 34.],
            "Copy details",
            Some(Icon::Copy),
            Btn::Quiet,
            Some(Ui::ErrorCopy),
        );
    }
}

/// The key a card's logo picture is kept under.
pub fn picture_key(card: &super::workshop::Card) -> PathBuf {
    card.place.join("#logo")
}

const PICTURE_FILE_LIMIT: u64 = 8 << 20;
const PICTURE_SIDE_LIMIT: u32 = 8192;

fn load_picture(
    source: &data::mod_files::Source,
    texels: u32,
    images: &mut Assets<Image>,
    f: &mut Ui2dFrame,
) -> Option<(usize, [u32; 2])> {
    let bytes = source.read(PICTURE_FILE_LIMIT).ok()?;
    let reader =
        || image::ImageReader::with_format(std::io::Cursor::new(&bytes), image::ImageFormat::Png);
    let (w, h) = reader().into_dimensions().ok()?;
    if w == 0 || h == 0 || w > PICTURE_SIDE_LIMIT || h > PICTURE_SIDE_LIMIT {
        return None;
    }
    let mut picture = reader().decode().ok()?.into_rgba8();
    if w > texels || h > texels {
        let scale = texels as f32 / w.max(h) as f32;
        let (nw, nh) = (
            ((w as f32 * scale).round() as u32).max(1),
            ((h as f32 * scale).round() as u32).max(1),
        );
        picture = image::imageops::resize(&picture, nw, nh, image::imageops::FilterType::Triangle);
    }
    let size = [picture.width(), picture.height()];
    Some((f.add_sheet(images, picture.into_raw(), size, 1.), size))
}

/// Reads the pictures the place shows that are not read yet: mod logos,
/// the Share page's cover and screenshots.
pub fn load_pictures(k: &mut Kit, images: &mut Assets<Image>, f: &mut Ui2dFrame) {
    let mut wanted: Vec<(PathBuf, data::mod_files::Source, u32)> = Vec::new();
    let mut cards: Vec<&super::workshop::Card> = Vec::new();
    if matches!(k.place, Place::Library | Place::Home) {
        cards.extend(k.library.iter().flat_map(|l| l.cards.iter()));
    }
    if let Some(inc) = &k.incoming {
        cards.push(&inc.card);
    }
    for card in cards {
        if let Some(logo) = &card.logo {
            wanted.push((picture_key(card), logo.clone(), 256));
        }
    }
    if k.place == Place::Share
        && let Some(folder) = actions::share_project(k)
    {
        let m = pages::load(&folder.join("mod.json"));
        let logo = m.get("logo").and_then(|v| v.as_str()).unwrap_or("logo.png");
        let file = folder.join(logo);
        if file.is_file() {
            wanted.push((file.clone(), data::mod_files::Source::File(file), 512));
        }
        for shot in m
            .get("screenshots")
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
        {
            if let Some(name) = shot.as_str() {
                let file = folder.join(name);
                wanted.push((file.clone(), data::mod_files::Source::File(file), 384));
            }
        }
    }
    // A few a frame, so a full Library does not hold the window up.
    let mut read = 0;
    for (key, source, texels) in wanted {
        if read >= 4 {
            break;
        }
        if let std::collections::hash_map::Entry::Vacant(slot) = k.pictures.entry(key) {
            slot.insert(load_picture(&source, texels, images, f));
            read += 1;
        }
    }
}
