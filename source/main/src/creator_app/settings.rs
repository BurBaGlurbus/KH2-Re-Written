//! Settings: motion, text size, sound, Advanced mode, the game and mods
//! folders, the safety net, the keys, and what this program is.
use super::theme::{self, Btn, Ctx, Icon};
use super::workshop::Motion;
use super::{Kit, SIDE_W, STATUS_Y, TOP_H, Ui};
use crate::launcher::paint::{self, Face};

const X: f32 = SIDE_W + 32.;

fn section(c: &mut Ctx, r: [f32; 4], title: &str) {
    c.panel(r, theme::PANEL);
    c.label([r[0] + 18., r[1] + 14.], title);
}

pub fn draw(k: &Kit, c: &mut Ctx) {
    c.write(
        Face::Bold,
        26.,
        [X, TOP_H + 22.],
        0.,
        "Settings",
        theme::INK,
        1.,
    );
    let col = (paint::W - X - 32. - 16.) / 2.;
    let left = X;
    let right = X + col + 16.;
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
    c.write(
        Face::Plain,
        13.,
        [x + 176., y + 4.],
        0.,
        "A soft chime on export, a tick on switches. Off by default.",
        theme::SOFT,
        1.,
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
    let game = c.fit(Face::Plain, 13.5, &game, r[2] - 36.);
    c.write(Face::Plain, 13.5, [x, y + 17.], 0., &game, theme::INK, 1.);
    c.write(
        Face::Plain,
        12.5,
        [x, y + 46.],
        0.,
        "Mods folder",
        theme::FAINT,
        1.,
    );
    let mods = c.fit(
        Face::Plain,
        13.5,
        &k.mods_dir.display().to_string(),
        r[2] - 36.,
    );
    c.write(Face::Plain, 13.5, [x, y + 63.], 0., &mods, theme::INK, 1.);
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
    // The safety net.
    let r = [left, TOP_H + 300., col, 150.];
    section(c, r, "Safety net");
    let (x, y) = (r[0] + 18., r[1] + 42.);
    c.para(Face::Plain, 13.5, [x, y], r[2] - 36., "A restore point is made before every change in the Library. Verify checks the game and every mod; Repair puts the mod list back in order. The game's own files are never written.", theme::SOFT, 3);
    c.button(
        [x, y + 62., 150., 34.],
        "Restore points",
        Some(Icon::Restore),
        Btn::Plain,
        Some(Ui::Points),
    );
    c.button(
        [x + 160., y + 62., 160., 34.],
        "Verify & repair",
        Some(Icon::Shield),
        Btn::Plain,
        Some(Ui::Verify),
    );
    // Keys.
    let r = [right, TOP_H + 300., col, 150.];
    section(c, r, "Keys");
    let keys = [
        ("Ctrl+K", "Search and go anywhere"),
        ("F5", "Play"),
        ("Ctrl+Z / Ctrl+Y", "Undo / redo in the Studio"),
        ("Ctrl+1 to 4", "Home, Library, Studio, Share"),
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
    // About.
    let r = [
        left,
        TOP_H + 466.,
        paint::W - X - 32.,
        STATUS_Y - TOP_H - 482.,
    ];
    section(c, r, "About");
    let lines = [
        format!("Mythril Workshop {} · \"Mythril Workshop\" is a working title, not checked yet against other tools' names.", env!("CARGO_PKG_VERSION")),
        "An unofficial fan project, not affiliated with Square Enix or Disney. No logos, art or fonts of theirs are used in this program.".to_owned(),
        "Mods made here hold only your changes, never the game's files. Everything works offline: sharing means exporting a .kh2mod file.".to_owned(),
        "Builds mods for the original game through this project's own mod loader, on Windows first.".to_owned(),
    ];
    let mut y = r[1] + 40.;
    for line in lines {
        y += c.para(
            Face::Plain,
            13.5,
            [r[0] + 18., y],
            r[2] - 36.,
            &line,
            theme::SOFT,
            2,
        ) + 2.;
    }
}
