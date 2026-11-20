//! The layout every place shares, after a game-making studio: the ribbon
//! (tabs Home, Model, Test, View and Plugins over groups of buttons, each
//! one wired to something the Studio really does), the sidebar on the left
//! (the KH2 logo from the install, Home, New, Open and Recent projects,
//! Plugins, Settings, About, then the open project's parts), the Explorer
//! and Properties docked on the right, the Output along the bottom, the
//! status bar, and what floats over them: the running game's card, notes
//! with Undo, the palette and menus, problem cards and the name prompts.
use super::theme::{self, Btn, Ctx, Icon, grow};
use super::{
    Act, Feature, Kit, Layout, PANEL_HEAD, Panel, Place, Ribbon, SIDE_W, STATUS_Y, Sel, TABS_H,
    TOP_H, Tool, Ui, actions, covered, draw, home, info_pages, output, pages, projects, recipe,
    settings, setup, share, tables, tools,
};
use crate::launcher::paint::{self, Face};
use bevy::prelude::*;
use std::path::PathBuf;
use visual::overlay::Ui2dFrame;

/// Rows a palette or menu shows at once.
pub const CHOICES: usize = 10;
/// Where the editor's New menu opens.
pub const NEW_X: f32 = 360.;
const SEARCH: [f32; 4] = [paint::W - 250., 3., 236., 22.];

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
            Place::Projects => projects::draw(k, c),
            Place::Studio => match k.tool {
                Tool::Project => draw::middle(k, c),
                Tool::Assets => tools::draw(k, c),
            },
            Place::Share => share::draw(k, c),
            Place::Settings => settings::draw(k, c),
            Place::Plugins | Place::About | Place::Tutorials | Place::Later(_) => {
                info_pages::draw(k, c)
            }
            Place::Setup => {}
        }
        draw::explorer(k, c);
        draw::properties(k, c);
        output::draw(k, c);
        sidebar(k, c);
        ribbon(k, c);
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
        c.fill([0., 0., paint::W, paint::H], 0x000000, 0.45);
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
    if let Some(t) = k.typing.as_ref()
        && let Some(asks) = t.purpose.asks()
    {
        prompt(c, asks, &t.text);
    }
    if let Some(e) = &k.error {
        error(e, c);
    }
}

/// A docked panel: its body, a title bar with its name, and a close
/// button that hides it (View brings it back).
pub fn panel_frame(c: &mut Ctx, r: [f32; 4], title: &str, close: Option<Panel>) {
    c.fill(r, theme::PANEL, 1.);
    c.fill([r[0], r[1], r[2], PANEL_HEAD], 0x313134, 1.);
    c.fill([r[0], r[1], 1., r[3]], theme::LINE, 1.);
    c.fill([r[0], r[1] + PANEL_HEAD - 1., r[2], 1.], theme::LINE, 1.);
    c.fill([r[0], r[1], r[2], 1.], theme::LINE, 1.);
    let ty = c.mid(r[1], PANEL_HEAD, 13.);
    c.write(Face::Body, 13., [r[0] + 10., ty], 0., title, theme::INK, 1.);
    if let Some(panel) = close {
        let b = [r[0] + r[2] - 26., r[1] + 3., 20., 20.];
        let (hot, _) = c.hit(b, Ui::Panel(panel), 4.);
        if hot {
            c.round(b, 4., theme::RAISED, 1.);
        }
        c.icon(Icon::Close, [b[0] + 10., b[1] + 10.], 10., theme::SOFT, 1.);
    }
}

/// The project open now, if any.
fn project(k: &Kit) -> Option<PathBuf> {
    super::current_project(k)
}

/// One ribbon button: `state` 1 shows it switched on, 2 in the accent.
type RibbonButton<'a> = (&'a str, Icon, Option<Ui>, u8);

/// One big ribbon button (an icon over its word); its width.
fn rbtn(c: &mut Ctx, x: f32, (label, icon, act, state): RibbonButton) -> f32 {
    let w = (c.measure(Face::Plain, 12., label) + 16.).max(52.);
    let r = [x, TABS_H + 4., w, 52.];
    let available = act.is_some();
    let hot = match act {
        Some(a) => c.hit(r, a, 4.).0,
        None => false,
    };
    if state == 1 {
        c.round(r, 4., theme::SELECT, 1.);
    } else if hot {
        c.round(r, 4., theme::RAISED, 1.);
    }
    let ink = if available { theme::INK } else { theme::FAINT };
    let icon_ink = if !available {
        theme::FAINT
    } else if state > 0 {
        theme::SKY
    } else {
        theme::SOFT
    };
    c.icon(icon, [x + w / 2., r[1] + 19.], 22., icon_ink, 1.);
    c.write(
        Face::Plain,
        12.,
        [x + w / 2., r[1] + 35.],
        0.5,
        label,
        ink,
        if available { 1. } else { 0.7 },
    );
    w
}

/// A group of ribbon buttons with its name under them; where the next
/// group starts.
fn group(c: &mut Ctx, x: f32, title: &str, buttons: Vec<RibbonButton>) -> f32 {
    let mut bx = x + 6.;
    for b in buttons {
        bx += rbtn(c, bx, b) + 2.;
    }
    let end = bx + 6.;
    c.write(
        Face::Plain,
        11.,
        [(x + end) / 2., TOP_H - 17.],
        0.5,
        title,
        theme::FAINT,
        1.,
    );
    c.fill(
        [end, TABS_H + 8., 1., TOP_H - TABS_H - 16.],
        theme::LINE,
        1.,
    );
    end + 1.
}

fn ribbon(k: &Kit, c: &mut Ctx) {
    c.fill([0., 0., paint::W, TABS_H], 0x1d1d1f, 1.);
    c.fill([0., TABS_H, paint::W, TOP_H - TABS_H], 0x2a2a2d, 1.);
    c.fill([0., TOP_H - 1., paint::W, 1.], theme::LINE, 1.);
    let tabs = [
        (Ribbon::Home, "Home"),
        (Ribbon::Model, "Model"),
        (Ribbon::Test, "Test"),
        (Ribbon::View, "View"),
        (Ribbon::Plugins, "Plugins"),
    ];
    let mut x = 12.;
    for (tab, word) in tabs {
        let w = c.measure(Face::Body, 13., word) + 28.;
        let r = [x, 0., w, TABS_H];
        let (hot, _) = c.hit(r, Ui::Tab(tab), 0.);
        let on = k.ribbon == tab;
        if on {
            c.fill([x, TABS_H - 2., w, 2.], theme::ACCENT, 1.);
        } else if hot {
            c.fill(r, theme::RAISED, 0.6);
        }
        let ty = c.mid(0., TABS_H, 13.);
        c.write(
            Face::Body,
            13.,
            [x + w / 2., ty],
            0.5,
            word,
            if on {
                theme::SKY
            } else if hot {
                theme::INK
            } else {
                theme::SOFT
            },
            1.,
        );
        x += w;
    }
    // The project's name, and search (the palette).
    let name = project(k).map_or_else(|| "No project open".to_owned(), |f| pages::mod_name(&f));
    let name = c.fit(Face::Plain, 12.5, &name, 300.);
    let ty = c.mid(0., TABS_H, 12.5);
    c.write(
        Face::Plain,
        12.5,
        [SEARCH[0] - 16., ty],
        1.,
        &name,
        theme::SOFT,
        1.,
    );
    let (hot, _) = c.hit(SEARCH, Ui::Palette, 4.);
    c.round(SEARCH, 4., if hot { 0x5a5a62 } else { theme::LINE }, 1.);
    c.round(grow(SEARCH, -1.), 3., theme::BG_LOW, 1.);
    c.icon(
        Icon::Search,
        [SEARCH[0] + 13., SEARCH[1] + 11.],
        11.,
        theme::SOFT,
        1.,
    );
    let ty = c.mid(SEARCH[1], SEARCH[3], 12.);
    c.write(
        Face::Plain,
        12.,
        [SEARCH[0] + 26., ty],
        0.,
        "Search or jump to (Ctrl+K)",
        theme::FAINT,
        1.,
    );
    let folder = project(k);
    let in_project = |act: fn(PathBuf) -> Act| folder.clone().map(|f| Ui::Kit(act(f)));
    let has = folder.is_some();
    let running = k.run.is_some();
    let history = super::HISTORY.lock().map(|h| h.len()).unwrap_or(0);
    let selected_recipe = super::recipe_of(&k.sel).is_some();
    let play = (has && !running).then_some(Ui::Play);
    let stop = running.then_some(Ui::StopGame);
    let on = |b: bool| u8::from(b);
    let later = |f: Feature| Some(Ui::Go(Place::Later(f)));
    let x = 4.;
    match k.ribbon {
        Ribbon::Home => {
            let x = group(
                c,
                x,
                "Project",
                vec![
                    ("New", Icon::Plus, Some(Ui::NewProject), 0),
                    ("Open", Icon::Folder, Some(Ui::Go(Place::Projects)), 0),
                    ("Files", Icon::Box, in_project(Act::OpenFolder), 0),
                ],
            );
            let x = group(
                c,
                x,
                "Edit",
                vec![
                    ("Undo", Icon::Undo, (history > 0).then_some(Ui::Undo), 0),
                    (
                        "Redo",
                        Icon::Redo,
                        (!k.redo.is_empty()).then_some(Ui::Redo),
                        0,
                    ),
                    (
                        "History",
                        Icon::History,
                        Some(Ui::History),
                        on(k.history_open),
                    ),
                    (
                        "Duplicate",
                        Icon::Copy,
                        selected_recipe.then_some(Ui::Duplicate),
                        0,
                    ),
                    (
                        "Delete",
                        Icon::Close,
                        selected_recipe.then_some(Ui::DeleteSel),
                        0,
                    ),
                ],
            );
            let x = group(
                c,
                x,
                "Insert",
                vec![
                    ("Attack", Icon::Attack, in_project(Act::NewAttack), 0),
                    ("Spell", Icon::Spell, in_project(Act::NewSpell), 0),
                    ("Item", Icon::Keyblade, in_project(Act::NewItem), 0),
                    ("Text", Icon::Text, in_project(Act::NewText), 0),
                ],
            );
            let x = group(
                c,
                x,
                "Test",
                vec![("Play", Icon::Play, play, 2), ("Stop", Icon::Stop, stop, 0)],
            );
            let x = group(
                c,
                x,
                "Package",
                vec![("Export", Icon::Export, Some(Ui::Go(Place::Share)), 0)],
            );
            group(
                c,
                x,
                "Settings",
                vec![(
                    "Game Settings",
                    Icon::Settings,
                    Some(Ui::Go(Place::Settings)),
                    0,
                )],
            );
        }
        Ribbon::Model => {
            let x = group(
                c,
                x,
                "Weapons",
                vec![
                    ("Change item", Icon::Keyblade, in_project(Act::NewItem), 0),
                    ("All items", Icon::Search, Some(Ui::Browse(Some(4))), 0),
                ],
            );
            let x = group(
                c,
                x,
                "Movesets",
                vec![
                    ("New attack", Icon::Attack, in_project(Act::NewAttack), 0),
                    ("Attacks", Icon::Search, Some(Ui::Browse(Some(0))), 0),
                    ("Animations", Icon::Studio, Some(Ui::Browse(Some(1))), 0),
                ],
            );
            let x = group(
                c,
                x,
                "Characters",
                vec![
                    ("Sora & party", Icon::Outfit, later(Feature::Party), 0),
                    ("Models", Icon::Model, later(Feature::Models), 0),
                    ("Enemies", Icon::Boss, later(Feature::Enemies), 0),
                ],
            );
            group(
                c,
                x,
                "Import",
                vec![("Import 3D", Icon::Export, later(Feature::Import3d), 0)],
            );
        }
        Ribbon::Test => {
            let x = group(
                c,
                x,
                "Play",
                vec![
                    ("Play", Icon::Play, play, 2),
                    (
                        "From title",
                        Icon::Home,
                        (has && !running).then_some(Ui::PlayTitle),
                        0,
                    ),
                    ("Stop", Icon::Stop, stop, 0),
                    (
                        "Reload",
                        Icon::Restore,
                        running.then_some(Ui::ReloadGame),
                        0,
                    ),
                ],
            );
            let x = group(
                c,
                x,
                "Debug",
                vec![
                    ("Check", Icon::Shield, has.then_some(Ui::CheckProject), 0),
                    (
                        "Output",
                        Icon::Log,
                        Some(Ui::Panel(Panel::Output)),
                        on(k.store.show_output),
                    ),
                    ("Copy log", Icon::Copy, Some(Ui::OutCopy), 0),
                ],
            );
            group(
                c,
                x,
                "Game",
                vec![
                    (
                        "Game Settings",
                        Icon::Settings,
                        Some(Ui::Go(Place::Settings)),
                        0,
                    ),
                    ("Find game", Icon::Search, Some(Ui::RerunSetup), 0),
                ],
            );
        }
        Ribbon::View => {
            let s = &k.store;
            let reduced = s.motion == super::workshop::Motion::Reduced;
            let x = group(
                c,
                x,
                "Panels",
                vec![
                    (
                        "Explorer",
                        Icon::List,
                        Some(Ui::Panel(Panel::Explorer)),
                        on(s.show_explorer),
                    ),
                    (
                        "Properties",
                        Icon::Grid,
                        Some(Ui::Panel(Panel::Properties)),
                        on(s.show_properties),
                    ),
                    (
                        "Output",
                        Icon::Log,
                        Some(Ui::Panel(Panel::Output)),
                        on(s.show_output),
                    ),
                    ("Reset", Icon::Restore, Some(Ui::ResetLayout), 0),
                ],
            );
            group(
                c,
                x,
                "Display",
                vec![
                    (
                        "Smaller",
                        Icon::Down,
                        (s.text_scale > 90).then_some(Ui::TextSize(-10)),
                        0,
                    ),
                    (
                        "Larger",
                        Icon::Up,
                        (s.text_scale < 130).then_some(Ui::TextSize(10)),
                        0,
                    ),
                    ("Raw data", Icon::Code, Some(Ui::Raw(!k.raw)), on(k.raw)),
                    (
                        "Less motion",
                        Icon::Eye,
                        Some(Ui::Motion(if reduced {
                            super::workshop::Motion::System
                        } else {
                            super::workshop::Motion::Reduced
                        })),
                        on(reduced),
                    ),
                ],
            );
        }
        Ribbon::Plugins => {
            let x = group(
                c,
                x,
                "Plugins",
                vec![(
                    "Plugins",
                    Icon::Box,
                    Some(Ui::Go(Place::Plugins)),
                    on(k.place == Place::Plugins),
                )],
            );
            group(
                c,
                x,
                "Help",
                vec![
                    (
                        "Tutorials",
                        Icon::Play,
                        Some(Ui::Go(Place::Tutorials)),
                        on(k.place == Place::Tutorials),
                    ),
                    ("Docs", Icon::Text, Some(Ui::Docs), 0),
                    (
                        "About",
                        Icon::Info,
                        Some(Ui::Go(Place::About)),
                        on(k.place == Place::About),
                    ),
                ],
            );
        }
    }
}

/// The sidebar's logo: the game's own, read from the install, with "MOD
/// STUDIO" under it; the name in plain letters where it is not found.
fn logo(k: &Kit, c: &mut Ctx) {
    let r = [10., TOP_H + 8., SIDE_W - 20., 96.];
    match k.art.logo {
        Some((sheet, size)) => c.picture(r, sheet, size),
        None => {
            c.write(
                Face::Bold,
                34.,
                [SIDE_W / 2., TOP_H + 34.],
                0.5,
                "KH2",
                theme::INK,
                1.,
            );
        }
    }
    c.write(
        Face::Bold,
        16.,
        [SIDE_W / 2., TOP_H + 104.],
        0.5,
        "MOD STUDIO",
        theme::SKY,
        1.,
    );
}

fn side_item(c: &mut Ctx, y: f32, h: f32, (icon, word, act, on): (Icon, &str, Ui, bool)) {
    let r = [0., y, SIDE_W - 1., h];
    let (hot, _) = c.hit(r, act, 0.);
    if on {
        c.fill(r, theme::SELECT, 1.);
        c.fill([0., y, 3., h], theme::ACCENT, 1.);
    } else if hot {
        c.fill(r, theme::RAISED, 1.);
    }
    let size = if h > 30. { 14. } else { 13. };
    c.icon(
        icon,
        [22., y + h / 2.],
        size + 2.,
        if on { theme::SKY } else { theme::SOFT },
        1.,
    );
    let word = c.fit(Face::Plain, size, word, SIDE_W - 52.);
    let ty = c.mid(y, h, size);
    c.write(
        Face::Plain,
        size,
        [42., ty],
        0.,
        &word,
        if on { theme::INK } else { theme::SOFT },
        1.,
    );
}

fn sidebar(k: &Kit, c: &mut Ctx) {
    c.fill([0., TOP_H, SIDE_W, STATUS_Y - TOP_H], 0x1f1f21, 1.);
    c.fill([SIDE_W - 1., TOP_H, 1., STATUS_Y - TOP_H], theme::LINE, 1.);
    let folder = project(k);
    if folder.is_none()
        && let Some((sheet, size)) = k.art.sketch
    {
        let h = 200.;
        c.picture_faded([6., STATUS_Y - h - 6., SIDE_W - 12., h], sheet, size, 0.35);
    }
    logo(k, c);
    let items = [
        (
            Icon::Home,
            "Home",
            Ui::Go(Place::Home),
            k.place == Place::Home,
        ),
        (Icon::Plus, "New Project", Ui::NewProject, false),
        (
            Icon::Folder,
            "Open Project",
            Ui::Go(Place::Projects),
            k.place == Place::Projects,
        ),
        (Icon::History, "Recent Projects", Ui::Recent, false),
        (
            Icon::Box,
            "Plugins",
            Ui::Go(Place::Plugins),
            k.place == Place::Plugins,
        ),
        (
            Icon::Settings,
            "Settings",
            Ui::Go(Place::Settings),
            k.place == Place::Settings,
        ),
        (
            Icon::Info,
            "About",
            Ui::Go(Place::About),
            k.place == Place::About,
        ),
    ];
    let mut y = TOP_H + 132.;
    for item in items {
        side_item(c, y, 32., item);
        y += 32.;
    }
    // The open project's parts.
    let Some(folder) = folder else {
        return;
    };
    y += 10.;
    c.fill([12., y, SIDE_W - 24., 1.], theme::LINE, 1.);
    y += 10.;
    c.label([14., y], "Open project");
    y += 18.;
    let name = c.fit(Face::Body, 13.5, &pages::mod_name(&folder), SIDE_W - 28.);
    c.write(Face::Body, 13.5, [14., y], 0., &name, theme::INK, 1.);
    y += 24.;
    let studio = k.place == Place::Studio && k.tool == Tool::Project;
    let part = |kind: &str, make: Act, sel: fn(PathBuf) -> Sel| match pages::recipes(&folder, kind)
        .into_iter()
        .next()
    {
        Some(file) => Ui::Select(sel(file)),
        None => Ui::Kit(make),
    };
    let parts = [
        (
            Icon::Box,
            "Overview",
            Ui::Select(Sel::Mod(folder.clone())),
            studio && k.sel == Sel::Mod(folder.clone()),
        ),
        (
            Icon::Attack,
            "Attacks & movesets",
            part(recipe::ATTACKS, Act::NewAttack(folder.clone()), Sel::Attack),
            studio && matches!(k.sel, Sel::Attack(_) | Sel::Hit(..)),
        ),
        (
            Icon::Spell,
            "Spells",
            part(recipe::SPELLS, Act::NewSpell(folder.clone()), Sel::Spell),
            studio && matches!(k.sel, Sel::Spell(_)),
        ),
        (
            Icon::Keyblade,
            "Items & weapons",
            part(tables::ITEMS, Act::NewItem(folder.clone()), Sel::Item),
            studio && matches!(k.sel, Sel::Item(_)),
        ),
        (
            Icon::Text,
            "Text",
            part(tables::TEXTS, Act::NewText(folder.clone()), Sel::Text),
            studio && matches!(k.sel, Sel::Text(_)),
        ),
        (
            Icon::Export,
            "Package & export",
            Ui::Go(Place::Share),
            k.place == Place::Share,
        ),
    ];
    for item in parts {
        if y + 27. > STATUS_Y {
            break;
        }
        side_item(c, y, 27., item);
        y += 27.;
    }
}

fn status_bar(k: &Kit, c: &mut Ctx) {
    let y = STATUS_Y;
    c.fill([0., y, paint::W, paint::H - y], 0x1d1d1f, 1.);
    c.fill([0., y, paint::W, 1.], theme::LINE, 1.);
    let ty = c.mid(y, paint::H - y, 11.5);
    let mut x = 12.;
    let (icon, ink, words) = if !k.game.attacks.is_empty() {
        (Icon::Check, theme::GOOD, "Game found")
    } else if !k.game_note.is_empty() {
        (
            Icon::Warn,
            theme::WARN,
            "Game not found: lists typed by hand",
        )
    } else {
        (Icon::History, theme::SOFT, "Reading the game...")
    };
    c.icon(icon, [x + 5., y + 10.], 10., ink, 1.);
    x += 16.;
    x += c.write(Face::Plain, 11.5, [x, ty], 0., words, ink, 1.) + 20.;
    let (flash, words) = match k.saved_at {
        Some((at, when)) => (
            (1. - (k.now - at) / 0.8).clamp(0., 1.),
            format!("Auto-saved {}", super::workshop::ago(when)),
        ),
        None => (0., "Changes save as you make them".to_owned()),
    };
    if flash > 0. && !c.reduce {
        let w = c.measure(Face::Plain, 11.5, &words) + 22.;
        c.round([x - 6., y + 2., w, 16.], 4., theme::GOOD, 0.25 * flash);
    }
    c.icon(Icon::Check, [x + 5., y + 10.], 9., theme::SOFT, 1.);
    x += 14.;
    c.write(Face::Plain, 11.5, [x, ty], 0., &words, theme::SOFT, 1.);
    if let Some(run) = &k.run {
        let words = format!("Game running: {}", run.what);
        let words = c.fit(Face::Plain, 11.5, &words, 360.);
        c.write(
            Face::Plain,
            11.5,
            [paint::W / 2. + 60., ty],
            0.,
            &words,
            theme::GOOD,
            1.,
        );
    }
    c.write(
        Face::Plain,
        11.5,
        [paint::W - 12., ty],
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
    let l = Layout::of(k);
    let bottom = l.output.map_or(STATUS_Y, |o| o[1]);
    let right = l.center[0] + l.center[2];
    let r = [right - 376., bottom - 128., 360., 112.];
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
        "Output",
        Some(Icon::Log),
        Btn::Quiet,
        Some(Ui::Panel(Panel::Output)),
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
    let l = Layout::of(k);
    let bottom = l.output.map_or(STATUS_Y, |o| o[1]);
    let y = if k.run.as_ref().is_some_and(|r| r.card) {
        bottom - 190.
    } else {
        bottom - 58.
    };
    let r = [l.center[0] + (l.center[2] - w) / 2., y + lift, w, 44.];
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
        c.round(f, 5., theme::BG_LOW, 1.);
        c.icon(Icon::Search, [f[0] + 14., f[1] + 13.], 12., theme::SOFT, 1.);
        let caret = if (c.now * 2.) as i32 % 2 == 0 {
            "|"
        } else {
            " "
        };
        let (text, ink) = if ch.filter.is_empty() {
            (
                format!("Type a tool, a project, a setting{caret}"),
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
        let (hot, _) = c.hit(rr, Ui::Choice(i), 5.);
        if i == ch.cursor || hot {
            c.round(
                rr,
                5.,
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

fn prompt(c: &mut Ctx, asks: &str, text: &str) {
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
    c.field(f, "", "", "", Some(text), Ui::CloseOverlay, false);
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
            Btn::Primary,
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

/// Reads the pictures the place shows that are not read yet: project
/// covers, the Share page's cover and screenshots.
pub fn load_pictures(k: &mut Kit, images: &mut Assets<Image>, f: &mut Ui2dFrame) {
    let mut wanted: Vec<(PathBuf, data::mod_files::Source, u32)> = Vec::new();
    if matches!(k.place, Place::Projects | Place::Home) {
        for p in &k.projects {
            if let Some(cover) = &p.cover {
                wanted.push((
                    cover.clone(),
                    data::mod_files::Source::File(cover.clone()),
                    256,
                ));
            }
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
    // A few a frame, so a long list does not hold the window up.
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
