//! The Home window, a page of its own over the whole window, filled edge to
//! edge: Mythril Studio's logo large at the top with the help links beside
//! it, three big choices (Create blank project, Open project, Settings) down
//! the left, and the recent projects as a grid of cards over the rest,
//! newest first. It comes in with a short rise and fade; a project opens
//! into its test room.
use super::theme::{self, Ctx, Icon};
use super::{Kit, Place, Template, Ui, workshop};
use crate::launcher::paint::Face;

/// The project's public page (the repository named in its README).
pub const COMMUNITY: &str = "https://github.com/BurBaGlurbus/KH2-Re-Written";

/// Recent projects shown at most.
const RECENT: usize = 12;

pub fn draw(k: &Kit, c: &mut Ctx) {
    let (cw, ch) = (theme::cw(), theme::ch());
    c.fill([0., 0., cw, ch], theme::BG, 1.);
    let enter = c.presence("home-page", k.place == Place::Home, 0.4, 0.15);
    let rise = |i: f32| (1. - enter) * (14. + i * 8.);
    // The page's edges: a margin that grows with the window.
    let margin = (cw * 0.05).clamp(20., 96.);
    let x = margin.round();
    let w = (cw - 2. * margin).round();
    let wide = cw >= 900.;
    let top = (ch * 0.05).clamp(16., 64.);
    // The logo, large, and the help links on the right of its band.
    let logo_h = (ch * 0.22).clamp(96., 230.);
    let ly = top + rise(0.);
    match k.art.logo {
        Some((sheet, size)) => {
            let lw = logo_h * size[0] as f32 / size[1].max(1) as f32;
            c.picture(
                [x - logo_h * 0.04, ly, lw.min(w * 0.7), logo_h],
                sheet,
                size,
            );
        }
        None => {
            c.write(
                Face::Bold,
                28.,
                [x, ly + logo_h / 2. - 14.],
                0.,
                "MYTHRIL STUDIO",
                theme::SKY,
                enter,
            );
        }
    }
    help_links(k, c, [x, ly, w, logo_h], wide, enter);
    let y0 = ly + logo_h + (ch * 0.03).clamp(12., 36.);
    let bottom = ch - margin.min(40.);
    // The three choices: a column on the left, or a row across when narrow.
    let left_w = if wide {
        (w * 0.32).clamp(300., 460.)
    } else {
        w
    };
    let button_h = (ch * 0.11).clamp(72., 112.);
    let gap = (button_h * 0.18).round();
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
        let r = [x, by + rise(i as f32 + 1.), left_w, button_h];
        big_button(c, r, (title, line, icon), act, primary, &format!("home{i}"));
        by += button_h + gap;
    }
    // Under them, new projects started from a template, as tiles filling
    // the column.
    if wide {
        starts(c, [x, by + 6. + rise(4.), left_w, bottom - by - 6.]);
    }
    // The recent projects over the rest.
    let area = if wide {
        let rx = x + left_w + (w * 0.03).clamp(24., 48.);
        [rx, y0 + rise(2.), x + w - rx, bottom - y0]
    } else {
        [x, by + 8. + rise(2.), w, bottom - by - 8.]
    };
    recent(k, c, area);
    // Everything fades in with the rise.
    if enter < 1. {
        c.fill([0., 0., cw, ch], theme::BG, 1. - enter);
    }
}

/// "Start from": a project begun as an attack, a spell, a Keyblade tweak or
/// menu text, two tiles a row, as tall as the room under the choices lets.
fn starts(c: &mut Ctx, r: [f32; 4]) {
    if r[3] < 120. {
        return;
    }
    c.write(
        Face::Bold,
        18.,
        [r[0], r[1]],
        0.,
        "Start from",
        theme::INK,
        1.,
    );
    let tiles = [
        (
            "Attack",
            "A new move for Sora",
            Icon::Attack,
            Template::Attack,
        ),
        ("Spell", "A new Magic entry", Icon::Spell, Template::Spell),
        (
            "Keyblade tweak",
            "Numbers, ability, name",
            Icon::Keyblade,
            Template::Keyblade,
        ),
        (
            "Menu text",
            "New words anywhere",
            Icon::Text,
            Template::Text,
        ),
    ];
    let gap = 12.;
    let y = r[1] + 36.;
    let tw = ((r[2] - gap) / 2.).floor();
    let th = ((r[3] - 36. - gap) / 2.).clamp(64., 130.);
    for (i, (title, line, icon, template)) in tiles.into_iter().enumerate() {
        let (col, row) = ((i % 2) as f32, (i / 2) as f32);
        let rr = [r[0] + col * (tw + gap), y + row * (th + gap), tw, th];
        let (hot, focused) = c.hit(rr, Ui::Use(template), 10.);
        let lift = c.ease(
            &format!("home-start{i}"),
            if hot || focused { 1. } else { 0. },
        );
        c.round(rr, 12., theme::mix(theme::LINE, 0x5a5a62, lift), 1.);
        c.round(
            theme::grow(rr, -1.),
            11.,
            theme::mix(theme::PANEL, theme::RAISED, lift),
            1.,
        );
        // Tall tiles: the icon above the words; short ones: beside them.
        let (icon_at, size, tx, title_y) = if th >= 96. {
            let size = (th * 0.2).clamp(16., 24.);
            (
                [rr[0] + 16. + size / 2., rr[1] + 16. + size / 2.],
                size,
                rr[0] + 16.,
                rr[1] + rr[3] - 46.,
            )
        } else {
            (
                [rr[0] + 24., rr[1] + rr[3] / 2.],
                16.,
                rr[0] + 44.,
                rr[1] + rr[3] / 2. - 20.,
            )
        };
        c.icon(icon, icon_at, size, theme::SKY, 1.);
        let room = rr[0] + rr[2] - tx - 12.;
        let name = c.fit(Face::Bold, 15., title, room);
        c.write(Face::Bold, 15., [tx, title_y], 0., &name, theme::INK, 1.);
        let words = c.fit(Face::Plain, 12.5, line, room);
        c.write(
            Face::Plain,
            12.5,
            [tx, title_y + 22.],
            0.,
            &words,
            theme::SOFT,
            1.,
        );
    }
}

/// Tutorials, Documentation and Community as buttons at the right of the
/// logo's band (under the logo when narrow), and the game's files being
/// read ahead under them.
fn help_links(k: &Kit, c: &mut Ctx, band: [f32; 4], wide: bool, enter: f32) {
    let links = [
        ("Tutorials", Icon::Play, Ui::Go(Place::Tutorials)),
        ("Documentation", Icon::Text, Ui::Docs),
        ("Community", Icon::Info, Ui::Community),
    ];
    let size = 14.;
    let h = 38.;
    let widths: Vec<f32> = links
        .iter()
        .map(|(word, ..)| c.measure(Face::Body, size, word) + 52.)
        .collect();
    let total: f32 = widths.iter().sum::<f32>() + 10. * (links.len() as f32 - 1.);
    let (mut bx, by) = if wide {
        (band[0] + band[2] - total, band[1] + band[3] / 2. - h / 2.)
    } else {
        (band[0] + band[2] - total, band[1] + band[3] - h)
    };
    for ((word, icon, act), bw) in links.into_iter().zip(widths) {
        let r = [bx, by, bw, h];
        let (hot, _) = c.hit(r, act, 8.);
        let lift = c.ease(&format!("home-link-{word}"), if hot { 1. } else { 0. });
        c.round(r, 8., theme::LINE, enter);
        c.round(
            theme::grow(r, -1.),
            7.,
            theme::mix(theme::PANEL, theme::RAISED, lift),
            enter,
        );
        c.icon(icon, [r[0] + 20., r[1] + h / 2.], 13., theme::SKY, enter);
        let ty = c.mid(r[1], h, size);
        c.write(
            Face::Body,
            size,
            [r[0] + 36., ty],
            0.,
            word,
            theme::INK,
            enter,
        );
        bx += bw + 10.;
    }
    if let Some((_, words)) = super::actions::preloading(k) {
        c.write(
            Face::Plain,
            12.5,
            [band[0] + band[2], by + h + 14.],
            1.,
            &words,
            theme::FAINT,
            enter,
        );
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
    c.round(r, 12., edge, 1.);
    c.round(theme::grow(r, -1.), 11., fill, 1.);
    let t = (r[3] * 0.6).round();
    let tile = [r[0] + (r[3] - t) / 2., r[1] + (r[3] - t) / 2., t, t];
    c.round(
        tile,
        10.,
        if primary { 0x1d5ccc } else { theme::BG_LOW },
        1.,
    );
    c.icon(
        icon,
        [tile[0] + t / 2., tile[1] + t / 2.],
        (t * 0.42).round(),
        if primary {
            theme::ACCENT_INK
        } else {
            theme::SKY
        },
        1.,
    );
    let tx = tile[0] + t + (r[3] * 0.22).round();
    let title_size = (r[3] * 0.2).clamp(16., 22.);
    let line_size = (r[3] * 0.14).clamp(12.5, 15.);
    let words = c.fit(Face::Bold, title_size, title, r[0] + r[2] - tx - 36.);
    let block = title_size + 8. + line_size;
    let ty = r[1] + (r[3] - block) / 2.;
    c.write(
        Face::Bold,
        title_size,
        [tx, ty],
        0.,
        &words,
        if primary {
            theme::ACCENT_INK
        } else {
            theme::INK
        },
        1.,
    );
    let words = c.fit(Face::Plain, line_size, line, r[0] + r[2] - tx - 36.);
    c.write(
        Face::Plain,
        line_size,
        [tx, ty + title_size + 8.],
        0.,
        &words,
        if primary { 0xdce8ff } else { theme::SOFT },
        1.,
    );
    c.icon(
        Icon::Right,
        [r[0] + r[2] - 22. + lift * 3., r[1] + r[3] / 2.],
        12.,
        if primary {
            theme::ACCENT_INK
        } else {
            theme::FAINT
        },
        1.,
    );
}

/// The recent projects, newest first, as a grid of cards filling `r`: a
/// cover (the project's own picture, else an icon), its name, when it was
/// last edited and how many parts it holds.
fn recent(k: &Kit, c: &mut Ctx, r: [f32; 4]) {
    c.write(
        Face::Bold,
        18.,
        [r[0], r[1]],
        0.,
        "Recent projects",
        theme::INK,
        1.,
    );
    if !k.projects.is_empty() {
        let words = "All projects";
        let w = c.measure(Face::Body, 14., words) + 18.;
        let b = [r[0] + r[2] - w, r[1], w, 24.];
        let (hot, _) = c.hit(b, Ui::Go(Place::Projects), 4.);
        c.write(
            Face::Body,
            14.,
            [b[0] + 9., b[1] + 3.],
            0.,
            words,
            if hot { theme::INK } else { theme::SKY },
            1.,
        );
    }
    let y = r[1] + 40.;
    let room_h = r[3] - 40.;
    if k.recent.is_empty() {
        let pane = [r[0], y, r[2], room_h.clamp(120., 260.)];
        c.round(pane, 12., theme::LINE, 1.);
        c.round(theme::grow(pane, -1.), 11., theme::PANEL, 1.);
        c.icon(
            Icon::Box,
            [pane[0] + pane[2] / 2., pane[1] + pane[3] / 2. - 30.],
            30.,
            theme::FAINT,
            1.,
        );
        c.write(
            Face::Body,
            15.,
            [pane[0] + pane[2] / 2., pane[1] + pane[3] / 2. + 6.],
            0.5,
            "No projects yet",
            theme::INK,
            1.,
        );
        c.write(
            Face::Plain,
            13.5,
            [pane[0] + pane[2] / 2., pane[1] + pane[3] / 2. + 30.],
            0.5,
            "Create blank project makes one and opens it in the test room.",
            theme::SOFT,
            1.,
        );
        return;
    }
    // Columns of about 240 px, rows as many as fit.
    let gap = 16.;
    let cols = ((r[2] + gap) / (240. + gap)).floor().clamp(1., 6.);
    let card_w = ((r[2] - gap * (cols - 1.)) / cols).floor();
    // As many rows as fit at 150 px at least; they share the height (no
    // taller than they are wide).
    let rows = ((room_h + gap) / (150. + gap)).floor().max(1.);
    let card_h = ((room_h - gap * (rows - 1.)) / rows).clamp(150., card_w.max(150.));
    let most = ((cols * rows) as usize).min(RECENT);
    let shown = k.recent.len().min(most);
    if shown < most {
        let i = shown as f32;
        let rr = [
            r[0] + (i % cols) * (card_w + gap),
            y + (i / cols).floor() * (card_h + gap),
            card_w,
            card_h,
        ];
        let (hot, focused) = c.hit(rr, Ui::Use(Template::Blank), 10.);
        let lift = c.ease("home-recent-new", if hot || focused { 1. } else { 0. });
        c.round(rr, 12., theme::mix(theme::LINE, 0x5a5a62, lift), 1.);
        c.round(
            theme::grow(rr, -1.),
            11.,
            theme::mix(theme::BG, theme::PANEL, lift),
            1.,
        );
        c.icon(
            Icon::Plus,
            [rr[0] + rr[2] / 2., rr[1] + rr[3] / 2. - 14.],
            24.,
            theme::SKY,
            1.,
        );
        c.write(
            Face::Body,
            14.,
            [rr[0] + rr[2] / 2., rr[1] + rr[3] / 2. + 14.],
            0.5,
            "New project",
            theme::SOFT,
            1.,
        );
    }
    for (i, p) in k.recent.iter().take(most).enumerate() {
        let (col, row) = ((i as f32) % cols, (i as f32 / cols).floor());
        let rr = [
            r[0] + col * (card_w + gap),
            y + row * (card_h + gap),
            card_w,
            card_h,
        ];
        let (hot, focused) = c.hit(rr, Ui::ProjOpen(p.folder.clone()), 10.);
        let lift = c.ease(
            &format!("home-recent{i}"),
            if hot || focused { 1. } else { 0. },
        );
        c.round(rr, 12., theme::mix(theme::LINE, 0x5a5a62, lift), 1.);
        c.round(
            theme::grow(rr, -1.),
            11.,
            theme::mix(theme::PANEL, theme::RAISED, lift),
            1.,
        );
        let text_h = 58.;
        let pic = [rr[0] + 8., rr[1] + 8., rr[2] - 16., rr[3] - text_h - 8.];
        c.round(pic, 8., theme::BG_LOW, 1.);
        match p
            .cover
            .as_ref()
            .and_then(|f| k.pictures.get(f).copied().flatten())
        {
            Some((sheet, size)) => {
                // The cover kept in its shape, centred in its place.
                let s = (pic[2] / size[0].max(1) as f32).min(pic[3] / size[1].max(1) as f32);
                let (pw, ph) = (size[0] as f32 * s, size[1] as f32 * s);
                c.picture(
                    [
                        pic[0] + (pic[2] - pw) / 2.,
                        pic[1] + (pic[3] - ph) / 2.,
                        pw,
                        ph,
                    ],
                    sheet,
                    size,
                );
            }
            None => c.icon(
                Icon::Box,
                [pic[0] + pic[2] / 2., pic[1] + pic[3] / 2.],
                (pic[3] * 0.28).clamp(16., 36.),
                theme::SOFT,
                1.,
            ),
        }
        let tx = rr[0] + 14.;
        let ty = rr[1] + rr[3] - text_h + 8.;
        let name = c.fit(Face::Bold, 15., &p.name, rr[2] - 28.);
        c.write(Face::Bold, 15., [tx, ty], 0., &name, theme::INK, 1.);
        let mut line = match p.edited {
            Some(t) => format!("Edited {}", workshop::ago(t)),
            None => String::new(),
        };
        if p.parts > 0 {
            if !line.is_empty() {
                line.push_str(" \u{b7} ");
            }
            line.push_str(&match p.parts {
                1 => "1 part".to_owned(),
                n => format!("{n} parts"),
            });
        }
        let line = c.fit(Face::Plain, 12.5, &line, rr[2] - 28.);
        c.write(
            Face::Plain,
            12.5,
            [tx, ty + 24.],
            0.,
            &line,
            theme::FAINT,
            1.,
        );
    }
}
