//! The Home window, a page of its own over the whole window: the KH2 logo
//! from the install, three big choices (Create blank project, Open project,
//! Settings) and the recent projects beside them, newest first. It comes in
//! with a short rise and fade; a project opens into its test room.
use super::theme::{self, Ctx, Icon};
use super::{Kit, Place, Template, Ui, workshop};
use crate::launcher::paint::Face;

/// The project's public page (the repository named in its README).
pub const COMMUNITY: &str = "https://github.com/BurBaGlurbus/KH2-Re-Written";

/// Recent projects shown at most.
const RECENT: usize = 7;

pub fn draw(k: &Kit, c: &mut Ctx) {
    let (cw, ch) = (theme::cw(), theme::ch());
    c.fill([0., 0., cw, ch], theme::BG, 1.);
    let enter = c.presence("home-page", k.place == Place::Home, 0.4, 0.15);
    // Two columns when there is room, else one under the other.
    let wide = cw >= 860.;
    let w = if wide {
        (cw - 64.).min(940.)
    } else {
        (cw - 32.).min(520.)
    };
    let x = ((cw - w) / 2.).round();
    let top = if wide {
        (ch * 0.16).clamp(28., 150.)
    } else {
        24.
    };
    let rise = |i: f32| (1. - enter) * (14. + i * 8.);
    // The logo and the name.
    let ly = top + rise(0.);
    match k.art.logo {
        Some((sheet, size)) => {
            let h = 64.;
            let lw = h * size[0] as f32 / size[1].max(1) as f32;
            c.picture([x, ly, lw.min(w * 0.6), h], sheet, size);
        }
        None => {
            c.write(Face::Bold, 34., [x, ly + 8.], 0., "KH2", theme::INK, enter);
        }
    }
    c.write(
        Face::Bold,
        15.,
        [x + 2., ly + 74.],
        0.,
        "MYTHRIL STUDIO",
        theme::SKY,
        enter,
    );
    let y0 = ly + 116.;
    let left_w = if wide { 300. } else { w };
    let buttons = [
        (
            "Create blank project",
            "Starts in the test room",
            Icon::Plus,
            Ui::Use(Template::Blank),
            true,
        ),
        (
            "Open project",
            "A .msp project file on this PC",
            Icon::Folder,
            Ui::OpenProjectBrowse,
            false,
        ),
        (
            "Settings",
            "Folders, look and feel",
            Icon::Settings,
            Ui::Go(Place::Settings),
            false,
        ),
    ];
    let mut by = y0;
    for (i, (title, line, icon, act, primary)) in buttons.into_iter().enumerate() {
        let r = [x, by + rise(i as f32 + 1.), left_w, 64.];
        big_button(c, r, (title, line, icon), act, primary, &format!("home{i}"));
        by += 76.;
    }
    // The recent projects.
    let (rx, ry, rw) = if wide {
        (x + left_w + 40., y0, w - left_w - 40.)
    } else {
        (x, by + 16., w)
    };
    recent(k, c, [rx, ry + rise(2.), rw, ch - ry - 70.]);
    // A line of help links at the bottom.
    let links = [
        ("Tutorials", Ui::Go(Place::Tutorials)),
        ("Documentation", Ui::Docs),
        ("Community", Ui::Community),
    ];
    let mut lx = x;
    let lyb = ch - 40.;
    for (word, act) in links {
        let lw = c.measure(Face::Plain, 13., word) + 16.;
        let r = [lx - 8., lyb - 4., lw, 24.];
        let (hot, _) = c.hit(r, act, 4.);
        c.write(
            Face::Plain,
            13.,
            [lx, lyb],
            0.,
            word,
            if hot { theme::INK } else { theme::SOFT },
            enter,
        );
        lx += lw + 10.;
    }
    // The game's files being read ahead, at the bottom right.
    if let Some((_, words)) = super::actions::preloading(k) {
        c.write(
            Face::Plain,
            12.5,
            [x + w, lyb],
            1.,
            &words,
            theme::FAINT,
            enter,
        );
    }
    // Everything fades in with the rise.
    if enter < 1. {
        c.fill([0., 0., cw, ch], theme::BG, 1. - enter);
    }
}

/// One of the three big choices: an icon in a tile, a title and a line.
fn big_button(
    c: &mut Ctx,
    r: [f32; 4],
    (title, line, icon): (&str, &str, Icon),
    act: Ui,
    primary: bool,
    key: &str,
) {
    let (hot, focused) = c.hit(r, act, 10.);
    let lift = c.ease(key, if hot || focused { 1. } else { 0. });
    let r = c.pressed(r, hot, key);
    let (edge, fill) = if primary {
        (
            theme::mix(theme::ACCENT, theme::ACCENT_HI, lift),
            theme::mix(theme::ACCENT, theme::ACCENT_HI, lift),
        )
    } else {
        (theme::LINE, theme::mix(theme::PANEL, theme::RAISED, lift))
    };
    c.round(r, 10., edge, 1.);
    c.round(theme::grow(r, -1.), 9., fill, 1.);
    let tile = [r[0] + 12., r[1] + 12., 40., 40.];
    c.round(tile, 8., if primary { 0x1d5ccc } else { theme::BG_LOW }, 1.);
    c.icon(
        icon,
        [tile[0] + 20., tile[1] + 20.],
        18.,
        if primary {
            theme::ACCENT_INK
        } else {
            theme::SKY
        },
        1.,
    );
    let tx = r[0] + 66.;
    let words = c.fit(Face::Bold, 15.5, title, r[2] - 90.);
    c.write(
        Face::Bold,
        15.5,
        [tx, r[1] + 13.],
        0.,
        &words,
        if primary {
            theme::ACCENT_INK
        } else {
            theme::INK
        },
        1.,
    );
    let words = c.fit(Face::Plain, 12.5, line, r[2] - 90.);
    c.write(
        Face::Plain,
        12.5,
        [tx, r[1] + 36.],
        0.,
        &words,
        if primary { 0xdce8ff } else { theme::SOFT },
        1.,
    );
    c.icon(
        Icon::Right,
        [r[0] + r[2] - 18. + lift * 3., r[1] + r[3] / 2.],
        10.,
        if primary {
            theme::ACCENT_INK
        } else {
            theme::FAINT
        },
        1.,
    );
}

/// The recent projects, newest first: a row each to open it.
fn recent(k: &Kit, c: &mut Ctx, r: [f32; 4]) {
    c.write(
        Face::Bold,
        15.,
        [r[0], r[1]],
        0.,
        "Recent projects",
        theme::INK,
        1.,
    );
    if !k.projects.is_empty() {
        let words = "All projects";
        let w = c.measure(Face::Plain, 12.5, words) + 18.;
        let b = [r[0] + r[2] - w, r[1], w, 20.];
        let (hot, _) = c.hit(b, Ui::Go(Place::Projects), 4.);
        c.write(
            Face::Plain,
            12.5,
            [b[0], b[1] + 2.],
            0.,
            words,
            if hot { theme::INK } else { theme::SKY },
            1.,
        );
    }
    let mut y = r[1] + 30.;
    if k.recent.is_empty() {
        c.para(
            Face::Plain,
            13.5,
            [r[0], y + 4.],
            r[2],
            "No projects yet. Create blank project makes one and opens it in the test room.",
            theme::SOFT,
            3,
        );
        return;
    }
    let row_h = 52.;
    let most = (((r[3] - 30.) / (row_h + 6.)).floor().max(1.) as usize).min(RECENT);
    for (i, p) in k.recent.iter().take(most).enumerate() {
        let rr = [r[0], y, r[2], row_h];
        let (hot, focused) = c.hit(rr, Ui::ProjOpen(p.folder.clone()), 8.);
        let lift = c.ease(
            &format!("home-recent{i}"),
            if hot || focused { 1. } else { 0. },
        );
        c.round(rr, 8., theme::mix(theme::BG, theme::RAISED, lift), 1.);
        let pic = [rr[0] + 8., rr[1] + 8., 36., 36.];
        c.round(pic, 6., theme::BG_LOW, 1.);
        match p
            .cover
            .as_ref()
            .and_then(|f| k.pictures.get(f).copied().flatten())
        {
            Some((sheet, size)) => c.picture(theme::grow(pic, -2.), sheet, size),
            None => c.icon(
                Icon::Box,
                [pic[0] + 18., pic[1] + 18.],
                16.,
                theme::SOFT,
                1.,
            ),
        }
        let name = c.fit(Face::Body, 14., &p.name, rr[2] - 70.);
        c.write(
            Face::Body,
            14.,
            [rr[0] + 56., rr[1] + 8.],
            0.,
            &name,
            theme::INK,
            1.,
        );
        let line = match p.edited {
            Some(t) => format!("Edited {}", workshop::ago(t)),
            None => String::new(),
        };
        c.write(
            Face::Plain,
            12.,
            [rr[0] + 56., rr[1] + 29.],
            0.,
            &line,
            theme::FAINT,
            1.,
        );
        y += row_h + 6.;
    }
}
