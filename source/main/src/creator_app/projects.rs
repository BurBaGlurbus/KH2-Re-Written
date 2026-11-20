//! Projects: the user's own mod projects (the ones made in the Studio, in
//! the mods folder), newest first, each with its cover, its name, when it
//! was last edited and what it holds, and Open, Duplicate, Rename and
//! Delete (after a question; the folder is moved aside, not erased). New
//! Project starts one from a template.
use super::theme::{self, Btn, Ctx, Icon};
use super::{Kit, Layout, Ui, workshop};
use crate::launcher::paint::Face;

const CARD_W: f32 = 236.;
const CARD_H: f32 = 196.;
const GAP: f32 = 14.;

fn columns(w: f32) -> usize {
    (((w + GAP) / (CARD_W + GAP)) as usize).max(1)
}

fn grid_top(m: [f32; 4]) -> f32 {
    m[1] + 74.
}

pub fn wheel(k: &mut Kit, by: f32) {
    let m = Layout::of(k).center;
    let cols = columns(m[2] - 40.);
    let rows = k.projects.len().div_ceil(cols) as f32;
    let room = m[1] + m[3] - grid_top(m);
    let most = (rows * (CARD_H + GAP) - room).max(0.);
    k.projects_scroll = (k.projects_scroll - by * 60.).clamp(0., most);
}

pub fn draw(k: &Kit, c: &mut Ctx) {
    let m = Layout::of(k).center;
    let x = m[0] + 20.;
    let w = m[2] - 40.;
    c.write(
        Face::Bold,
        24.,
        [x, m[1] + 18.],
        0.,
        "Projects",
        theme::INK,
        1.,
    );
    let count = match k.projects.len() {
        1 => "1 project".to_owned(),
        n => format!("{n} projects"),
    };
    c.write(
        Face::Plain,
        13.,
        [x + 120., m[1] + 27.],
        0.,
        &format!("{count} · your own mods, newest first"),
        theme::SOFT,
        1.,
    );
    c.button(
        [x + w - 160., m[1] + 16., 160., 36.],
        "New Project",
        Some(Icon::Plus),
        Btn::Primary,
        Some(Ui::NewProject),
    );
    let top = grid_top(m);
    if k.projects.is_empty() {
        c.para(
            Face::Plain,
            14.5,
            [x, top + 10.],
            w.min(560.),
            "No projects yet. A project is one mod you are making: start one with New Project, from a template or from nothing. Projects live in the mods folder; Settings shows where.",
            theme::SOFT,
            4,
        );
        return;
    }
    let cols = columns(w);
    let bottom = m[1] + m[3];
    for (i, p) in k.projects.iter().enumerate() {
        let (col, row) = (i % cols, i / cols);
        let y = top + row as f32 * (CARD_H + GAP) - k.projects_scroll;
        if y + CARD_H < top || y > bottom {
            continue;
        }
        let r = [x + col as f32 * (CARD_W + GAP), y, CARD_W, CARD_H];
        card(k, c, p, r, i, bottom);
    }
}

fn card(k: &Kit, c: &mut Ctx, p: &workshop::Project, r: [f32; 4], i: usize, bottom: f32) {
    let open = Ui::ProjOpen(p.folder.clone());
    let pic = [r[0] + 1., r[1] + 1., r[2] - 2., 96.];
    let (hot, focused) = if pic[1] + pic[3] < bottom {
        c.hit(pic, open.clone(), theme::CORNER)
    } else {
        (false, false)
    };
    let lift = c.ease(&format!("proj{i}"), if hot || focused { 1. } else { 0. });
    c.round(
        r,
        theme::CORNER,
        if hot { theme::SKY } else { theme::LINE },
        1.,
    );
    c.round(
        theme::grow(r, -1.),
        theme::CORNER - 1.,
        theme::mix(theme::PANEL, theme::RAISED, lift * 0.5),
        1.,
    );
    c.round(pic, theme::CORNER - 1., theme::BG_LOW, 1.);
    match p
        .cover
        .as_ref()
        .and_then(|f| k.pictures.get(f).copied().flatten())
    {
        Some((sheet, size)) => c.picture(theme::grow(pic, -8.), sheet, size),
        None => c.icon(
            Icon::Box,
            [pic[0] + pic[2] / 2., pic[1] + pic[3] / 2.],
            34.,
            theme::SOFT,
            1.,
        ),
    }
    let name = c.fit(Face::Bold, 15., &p.name, r[2] - 24.);
    c.write(
        Face::Bold,
        15.,
        [r[0] + 12., r[1] + 104.],
        0.,
        &name,
        theme::INK,
        1.,
    );
    let edited = p.edited.map_or_else(
        || "Not edited yet".to_owned(),
        |t| format!("Edited {}", workshop::ago(t)),
    );
    let parts = match p.parts {
        0 => "empty".to_owned(),
        1 => "1 part".to_owned(),
        n => format!("{n} parts"),
    };
    c.write(
        Face::Plain,
        12.5,
        [r[0] + 12., r[1] + 126.],
        0.,
        &format!("{edited} · {parts}"),
        theme::SOFT,
        1.,
    );
    let by = r[1] + r[3] - 40.;
    if by + 30. > bottom {
        return;
    }
    c.button(
        [r[0] + 10., by, 72., 30.],
        "Open",
        None,
        Btn::Primary,
        Some(open),
    );
    let mut bx = r[0] + r[2] - 10.;
    for (icon, word, act) in [
        (Icon::Close, "Delete", Ui::ProjDelete(p.folder.clone())),
        (Icon::Text, "Rename", Ui::ProjRename(p.folder.clone())),
        (Icon::Copy, "Duplicate", Ui::ProjDuplicate(p.folder.clone())),
    ] {
        bx -= 30.;
        c.icon_button([bx, by, 30., 30.], icon, word, false, Some(act));
        bx -= 4.;
    }
}
