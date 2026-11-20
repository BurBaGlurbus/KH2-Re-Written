//! The landing page, a page of its own rather than an empty editor: a hero
//! with the game's title painting (from the install) over a night-blue
//! sky, New Project and Open Project; the recent projects, the newest
//! with Continue; and quick links to the documentation, the built-in
//! tutorials, the plugins page and the project's community page.
use super::theme::{self, Btn, Ctx, Icon};
use super::{Kit, Layout, Place, Ui, workshop};
use crate::launcher::paint::{self, Face};

/// The project's public page (the repository named in its README).
pub const COMMUNITY: &str = "https://github.com/BurBaGlurbus/KH2-Re-Written";

pub fn draw(k: &Kit, c: &mut Ctx) {
    let m = Layout::of(k).center;
    let pad = 16.;
    let (x, w) = (m[0] + pad, m[2] - 2. * pad);
    let hero_h = (m[3] * 0.42).clamp(180., 250.);
    hero(k, c, [x, m[1] + pad, w, hero_h]);
    let mut y = m[1] + pad + hero_h + 12.;
    let left = m[1] + m[3] - y;
    let block = 26. + 78.;
    if left >= 2. * block + 12. {
        recent(k, c, [x, y, w, block]);
        y += block + 12.;
    }
    quick_links(c, [x, y, w, block]);
}

fn hero(k: &Kit, c: &mut Ctx, r: [f32; 4]) {
    // A night sky: deep blue at the top, lighter toward the horizon.
    let top = paint::rgba(0x0b1630, 1.);
    let low = paint::rgba(0x24407a, 1.);
    c.p.rect(c.f, r, [top, top, low, low], false);
    let mut seed: u32 = 0x2468_ace1;
    let mut next = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1u32 << 24) as f32
    };
    for _ in 0..70 {
        let (sx, sy, a) = (next(), next(), next());
        c.fill(
            [r[0] + sx * r[2], r[1] + sy * r[3] * 0.7, 1.5, 1.5],
            0xdfe8ff,
            0.15 + a * 0.4,
        );
    }
    if let Some((sheet, size)) = k.art.painting {
        let w = r[2] * 0.44;
        c.picture(
            [r[0] + r[2] - w - 8., r[1] + 6., w, r[3] - 12.],
            sheet,
            size,
        );
    }
    let x = r[0] + 28.;
    let mut y = r[1] + 14.;
    c.write(Face::Bold, 22., [x, y], 0., "Welcome to", theme::INK, 1.);
    y += 28.;
    c.write(
        Face::Bold,
        30.,
        [x, y],
        0.,
        "KH2 Mod Studio",
        theme::SKY,
        1.,
    );
    y += 40.;
    c.write(
        Face::Bold,
        16.,
        [x, y],
        0.,
        "Create. Modify. Play.",
        theme::INK,
        1.,
    );
    y += 24.;
    c.para(
        Face::Plain,
        13.,
        [x, y],
        (r[2] * 0.5).max(280.),
        "Make your own Kingdom Hearts II mods and test them in the game with one click.",
        0xdde4f2,
        2,
    );
    let by = r[1] + r[3] - 50.;
    c.button(
        [x, by, 156., 36.],
        "New Project",
        Some(Icon::Plus),
        Btn::Primary,
        Some(Ui::NewProject),
    );
    c.button(
        [x + 166., by, 156., 36.],
        "Open Project",
        Some(Icon::Folder),
        Btn::Plain,
        Some(Ui::Go(Place::Projects)),
    );
}

/// A small card to click: its icon, title, line and an arrow.
fn card(c: &mut Ctx, r: [f32; 4], icon: Icon, title: &str, line: &str, act: Ui, key: &str) {
    let (hot, focused) = c.hit(r, act, theme::CORNER);
    let lift = c.ease(key, if hot || focused { 1. } else { 0. });
    c.round(r, theme::CORNER, theme::LINE, 1.);
    c.round(
        theme::grow(r, -1.),
        theme::CORNER - 1.,
        theme::mix(theme::PANEL, theme::RAISED, lift),
        1.,
    );
    c.icon(icon, [r[0] + 26., r[1] + 26.], 22., theme::SKY, 1.);
    let t = c.fit(Face::Bold, 14.5, title, r[2] - 70.);
    c.write(
        Face::Bold,
        14.5,
        [r[0] + 48., r[1] + 16.],
        0.,
        &t,
        theme::INK,
        1.,
    );
    c.para(
        Face::Plain,
        12.5,
        [r[0] + 16., r[1] + 42.],
        r[2] - 46.,
        line,
        theme::SOFT,
        2,
    );
    c.icon(
        Icon::Right,
        [r[0] + r[2] - 18., r[1] + r[3] - 18.],
        10.,
        theme::SKY,
        1.,
    );
}

fn heading(c: &mut Ctx, r: [f32; 4], title: &str, more: Option<(&str, Ui)>) {
    c.write(Face::Bold, 16., [r[0], r[1]], 0., title, theme::INK, 1.);
    if let Some((words, act)) = more {
        let w = c.measure(Face::Plain, 12.5, words) + 18.;
        let b = [r[0] + r[2] - w, r[1], w, 20.];
        let (hot, _) = c.hit(b, act, 4.);
        c.write(
            Face::Plain,
            12.5,
            [b[0], b[1] + 2.],
            0.,
            words,
            if hot { theme::INK } else { theme::SKY },
            1.,
        );
        c.icon(Icon::Right, [b[0] + w - 6., b[1] + 10.], 8., theme::SKY, 1.);
    }
}

/// The recent projects, newest first, the newest with Continue.
fn recent(k: &Kit, c: &mut Ctx, r: [f32; 4]) {
    heading(
        c,
        r,
        "Recent Projects",
        Some(("All projects", Ui::Go(Place::Projects))),
    );
    let y = r[1] + 24.;
    let h = r[3] - 24.;
    if k.projects.is_empty() {
        c.para(
            Face::Plain,
            13.5,
            [r[0], y + 8.],
            r[2],
            "No projects yet. New Project starts one from a template: an attack, a spell, a Keyblade change or new text.",
            theme::SOFT,
            2,
        );
        return;
    }
    let n = 3usize;
    let gap = 12.;
    let w = (r[2] - gap * (n as f32 - 1.)) / n as f32;
    for (i, p) in k.projects.iter().take(n).enumerate() {
        let cr = [r[0] + i as f32 * (w + gap), y, w, h];
        let line = match p.edited {
            Some(t) => format!("Edited {}", workshop::ago(t)),
            None => String::new(),
        };
        let line = if i == 0 {
            format!("Continue · {line}")
        } else {
            line
        };
        let (hot, focused) = c.hit(cr, Ui::ProjOpen(p.folder.clone()), theme::CORNER);
        let lift = c.ease(&format!("recent{i}"), if hot || focused { 1. } else { 0. });
        c.round(
            cr,
            theme::CORNER,
            if i == 0 { theme::ACCENT } else { theme::LINE },
            1.,
        );
        c.round(
            theme::grow(cr, -1.),
            theme::CORNER - 1.,
            theme::mix(theme::PANEL, theme::RAISED, lift),
            1.,
        );
        let pic = [cr[0] + 10., cr[1] + 10., 52., 52.];
        c.round(pic, 4., theme::BG_LOW, 1.);
        match p
            .cover
            .as_ref()
            .and_then(|f| k.pictures.get(f).copied().flatten())
        {
            Some((sheet, size)) => c.picture(theme::grow(pic, -3.), sheet, size),
            None => c.icon(
                Icon::Box,
                [pic[0] + 26., pic[1] + 26.],
                22.,
                theme::SOFT,
                1.,
            ),
        }
        let name = c.fit(Face::Bold, 14., &p.name, cr[2] - 84.);
        c.write(
            Face::Bold,
            14.,
            [cr[0] + 72., cr[1] + 14.],
            0.,
            &name,
            theme::INK,
            1.,
        );
        let line = c.fit(Face::Plain, 12., &line, cr[2] - 84.);
        c.write(
            Face::Plain,
            12.,
            [cr[0] + 72., cr[1] + 36.],
            0.,
            &line,
            if i == 0 { theme::SKY } else { theme::SOFT },
            1.,
        );
    }
}

fn quick_links(c: &mut Ctx, r: [f32; 4]) {
    heading(
        c,
        r,
        "Quick Links",
        Some(("See more", Ui::Go(Place::Tutorials))),
    );
    let y = r[1] + 24.;
    let h = r[3] - 24.;
    let links = [
        (
            Icon::Text,
            "Documentation",
            "How to make mods and use the tools.",
            Ui::Docs,
        ),
        (
            Icon::Info,
            "Community",
            "The project's page: news, issues, help.",
            Ui::Community,
        ),
        (
            Icon::Play,
            "Tutorials",
            "Step by step guides for KH2 modding.",
            Ui::Go(Place::Tutorials),
        ),
        (
            Icon::Box,
            "Plugins",
            "Tools that extend the Studio.",
            Ui::Go(Place::Plugins),
        ),
    ];
    let n = links.len();
    let gap = 12.;
    let w = (r[2] - gap * (n as f32 - 1.)) / n as f32;
    for (i, (icon, title, line, act)) in links.into_iter().enumerate() {
        card(
            c,
            [r[0] + i as f32 * (w + gap), y, w, h],
            icon,
            title,
            line,
            act,
            &format!("link{i}"),
        );
    }
}
