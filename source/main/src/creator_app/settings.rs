//! Settings (Game Settings on the ribbon): motion, text size, sound,
//! Advanced mode, the game and mods folders, the panels, and the keys.
use super::theme::{self, Btn, Ctx, Icon};
use super::workshop::Motion;
use super::{Kit, TOP_H, Ui, side_w, status_y};
use crate::launcher::paint::Face;

fn page_x() -> f32 {
    side_w() + 32.
}

fn section(c: &mut Ctx, r: [f32; 4], title: &str) {
    c.panel(r, theme::PANEL);
    c.label([r[0] + 18., r[1] + 14.], title);
}

pub fn draw(k: &Kit, c: &mut Ctx) {
    c.write(
        Face::Bold,
        26.,
        [page_x(), TOP_H + 22.],
        0.,
        "Settings",
        theme::INK,
        1.,
    );
    let col = (theme::cw() - page_x() - 32. - 16.) / 2.;
    let left = page_x();
    let right = page_x() + col + 16.;
    // Look and feel.
    let r = [left, TOP_H + 72., col, 214.];
    section(c, r, "Look and feel");
    let (x, mut y) = (r[0] + 18., r[1] + 42.);
    c.write(Face::Body, 14., [x, y + 4.], 0., "Motion", theme::INK, 1.);
    let mut cx = x + 120.;
    for (label, m) in [
        ("Follow Windows", Motion::System),
        ("Reduce", Motion::Reduced),
        ("Full", Motion::Full),
    ] {
        let w = c.chip_width(label);
        c.chip(
            [cx, y, w, 28.],
            label,
            k.store.motion == m,
            Some(Ui::Motion(m)),
        );
        cx += w + 6.;
    }
    y += 44.;
    c.write(
        Face::Body,
        14.,
        [x, y + 4.],
        0.,
        "Text size",
        theme::INK,
        1.,
    );
    c.icon_button(
        [x + 120., y, 30., 28.],
        Icon::Down,
        "Smaller",
        false,
        (k.store.text_scale > 90).then_some(Ui::TextSize(-10)),
    );
    c.write(
        Face::Body,
        14.,
        [x + 180., y + 4.],
        0.5,
        &format!("{}%", k.store.text_scale),
        theme::INK,
        1.,
    );
    c.icon_button(
        [x + 210., y, 30., 28.],
        Icon::Up,
        "Larger",
        false,
        (k.store.text_scale < 130).then_some(Ui::TextSize(10)),
    );
    y += 44.;
    c.write(Face::Body, 14., [x, y + 3.], 0., "Sound", theme::INK, 1.);
    c.toggle(
        [x + 120., y, 44., 24.],
        k.store.sound,
        Ui::Sound(!k.store.sound),
        "sound",
    );
    c.para(
        Face::Plain,
        12.5,
        [x + 176., y - 2.],
        col - 200.,
        "A soft chime on export, a tick on switches. Off by default.",
        theme::SOFT,
        2,
    );
    y += 40.;
    c.write(Face::Body, 14., [x, y + 3.], 0., "Advanced", theme::INK, 1.);
    c.toggle(
        [x + 120., y, 44., 24.],
        k.store.advanced,
        Ui::Advanced(!k.store.advanced),
        "advanced",
    );
    c.write(
        Face::Plain,
        13.,
        [x + 176., y + 4.],
        0.,
        "Show raw data: a recipe's own text in the Studio.",
        theme::SOFT,
        1.,
    );
    // The game and the mods.
    let r = [right, TOP_H + 72., col, 214.];
    section(c, r, "Game and mods");
    let (x, y) = (r[0] + 18., r[1] + 42.);
    let dir = crate::launcher::install::data_dir();
    let game = crate::launcher::install::load_settings(&dir)
        .game_folder
        .map_or_else(
            || "Not found yet".to_owned(),
            |f| crate::launcher::plain(&f),
        );
    c.write(
        Face::Plain,
        12.5,
        [x, y],
        0.,
        "Game folder",
        theme::FAINT,
        1.,
    );
    c.fit_lines(
        Face::Plain,
        13.5,
        [x, y + 14.],
        r[2] - 36.,
        28.,
        &game,
        theme::INK,
    );
    c.write(
        Face::Plain,
        12.5,
        [x, y + 46.],
        0.,
        "Mods folder",
        theme::FAINT,
        1.,
    );
    c.fit_lines(
        Face::Plain,
        13.5,
        [x, y + 60.],
        r[2] - 36.,
        28.,
        &k.mods_dir.display().to_string(),
        theme::INK,
    );
    c.button(
        [x, y + 98., 168., 34.],
        "Find the game again",
        Some(Icon::Search),
        Btn::Plain,
        Some(Ui::RerunSetup),
    );
    c.button(
        [x + 178., y + 98., 168., 34.],
        "Open mods folder",
        Some(Icon::Folder),
        Btn::Plain,
        Some(Ui::OpenModsFolder),
    );
    // The panels.
    let r = [left, TOP_H + 300., col, 150.];
    section(c, r, "Panels");
    let (x, y) = (r[0] + 18., r[1] + 42.);
    c.para(Face::Plain, 13.5, [x, y], r[2] - 36., "The Explorer, Properties and Output can be closed with their X and brought back from the View tab. Reset puts all three back.", theme::SOFT, 3);
    c.button(
        [x, y + 62., 150., 34.],
        "Reset layout",
        Some(Icon::Restore),
        Btn::Plain,
        Some(Ui::ResetLayout),
    );
    // Keys.
    let r = [right, TOP_H + 300., col, 150.];
    section(c, r, "Keys");
    let keys = [
        ("Ctrl+K", "Search and go anywhere"),
        ("F5", "Play"),
        ("Ctrl+Z / Ctrl+Y", "Undo / redo in the Studio"),
        ("Ctrl+1 to 4", "Home, Projects, Editor, Export"),
        ("Tab, Enter, Esc", "Move, press, leave"),
    ];
    for (i, (key, what)) in keys.iter().enumerate() {
        let y = r[1] + 40. + i as f32 * 21.;
        c.write(Face::Mono, 12.5, [r[0] + 18., y], 0., key, theme::SKY, 1.);
        c.write(
            Face::Plain,
            13.,
            [r[0] + 170., y],
            0.,
            what,
            theme::SOFT,
            1.,
        );
    }
    c.write(
        Face::Plain,
        12.,
        [page_x(), status_y() - 24.],
        0.,
        "Mythril Studio · an unofficial fan project, not affiliated with Square Enix or Disney. About has more.",
        theme::FAINT,
        1.,
    );
}
