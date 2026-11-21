//! Share: a checklist on the left (title, description, cover, screenshots,
//! kinds, version and its note, what the mod needs, who it is for), the mod
//! page exactly as a player would see it on the right, updating as it is
//! typed, and Export at the bottom, gray until the list is done and saying
//! what is left. Export writes one `.kh2mod` (the format the game already
//! reads) into the mods folder's `exported` folder; nothing is uploaded.
//! The page's extra fields live in `mod.json`, which the game reads past.
use super::theme::{self, Btn, Ctx, Icon, grow};
use super::{Field, Kit, Purpose, TOP_H, Ui, actions, pages, side_w, status_y};
use crate::launcher::paint::Face;
use serde_json::Value;
use std::path::Path;

fn page_x() -> f32 {
    side_w() + 28.
}

/// The kinds a shared mod can say it is (its `mod.json` `tags`).
pub const TAGS: [&str; 6] = [
    "Gameplay",
    "Visual",
    "Audio",
    "Text",
    "Boss",
    "Quality-of-life",
];
const LEFT_W: f32 = 560.;
fn preview_x() -> f32 {
    page_x() + LEFT_W + 24.
}

fn text(m: &Value, key: &str) -> String {
    match m.get(key) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

fn list(m: &Value, key: &str) -> Vec<String> {
    m.get(key)
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// The changelog's note for the version there is, if written.
fn note_now(m: &Value) -> Option<String> {
    let version = text(m, "version");
    m.get("changelog")?
        .as_array()?
        .iter()
        .find(|e| e.get("version").and_then(Value::as_str) == Some(version.as_str()))
        .and_then(|e| e.get("note").and_then(Value::as_str))
        .map(str::to_owned)
}

/// What is still to do before Export, first things first.
pub fn left_to_do(k: &Kit, folder: &Path) -> Vec<String> {
    let m = pages::load(&folder.join("mod.json"));
    let mut left = Vec::new();
    if text(&m, "name").trim().is_empty() {
        left.push("Give it a title".into());
    }
    if text(&m, "description").trim().len() < 12 {
        left.push("Write a short description".into());
    }
    let logo = folder.join(m.get("logo").and_then(Value::as_str).unwrap_or("logo.png"));
    if !logo.is_file() || k.pictures.get(&logo).is_some_and(Option::is_none) {
        left.push("Add a cover image".into());
    }
    if list(&m, "tags").is_empty() {
        left.push("Pick at least one tag".into());
    }
    if text(&m, "version").trim().is_empty() {
        left.push("Set a version".into());
    } else if note_now(&m).is_none() {
        left.push("Write a one-line changelog for this version".into());
    }
    left
}

pub fn draw(k: &Kit, c: &mut Ctx) {
    c.write(
        Face::Bold,
        26.,
        [page_x(), TOP_H + 22.],
        0.,
        "Share",
        theme::INK,
        1.,
    );
    let Some(folder) = actions::share_project(k) else {
        let cx = side_w() + (theme::cw() - side_w()) / 2.;
        c.icon(Icon::Share, [cx, 260.], 54., theme::SKY, 0.45);
        c.write(
            Face::Bold,
            18.,
            [cx, 308.],
            0.5,
            "Nothing to share yet",
            theme::INK,
            1.,
        );
        c.write(
            Face::Plain,
            14.,
            [cx, 336.],
            0.5,
            "Make a project first; Share turns it into one file for players.",
            theme::SOFT,
            1.,
        );
        c.button(
            [cx - 90., 370., 180., 36.],
            "Browse templates",
            None,
            Btn::Plain,
            Some(Ui::Go(super::Place::Home)),
        );
        return;
    };
    let m = pages::load(&folder.join("mod.json"));
    let typing = |field: Field| {
        k.typing
            .as_ref()
            .filter(|t| matches!(t.purpose, Purpose::Ws(f) if f == field))
            .map(|t| t.text.clone())
    };
    // What the page shows: what is being typed, else what is saved.
    let live = |field: Field, key: &str| typing(field).unwrap_or_else(|| text(&m, key));
    let name = c.fit(
        Face::Plain,
        14.,
        &format!("Project: {}", pages::stem(&folder)),
        300.,
    );
    c.write(
        Face::Plain,
        14.,
        [page_x() + 96., TOP_H + 32.],
        0.,
        &name,
        theme::SOFT,
        1.,
    );
    c.button(
        [page_x() + 420., TOP_H + 24., 140., 32.],
        "Another project",
        None,
        Btn::Quiet,
        Some(Ui::ShareChooseProject),
    );
    let left = left_to_do(k, &folder);
    // The checklist.
    let panel = [page_x(), TOP_H + 70., LEFT_W, status_y() - TOP_H - 152.];
    c.panel(panel, theme::PANEL);
    let mut y = panel[1] + 16.;
    let px = panel[0] + 18.;
    let fw = LEFT_W - 36.;
    let done = |c: &mut Ctx, y: f32, ok: bool, optional: bool| {
        let (icon, colour) = if ok {
            (Icon::Check, theme::GOOD)
        } else if optional {
            (Icon::Plus, theme::FAINT)
        } else {
            (Icon::Warn, theme::WARN)
        };
        c.icon(icon, [px + 6., y + 9.], 11., colour, 1.);
    };
    let step = |c: &mut Ctx, y: f32, label: &str| {
        c.write(Face::Body, 13., [px + 20., y], 0., label, theme::SOFT, 1.);
    };
    // Title and description.
    done(c, y, !text(&m, "name").trim().is_empty(), false);
    step(c, y, "Title");
    c.field(
        [px + 120., y - 6., fw - 120., 30.],
        "",
        &text(&m, "name"),
        "What players will see",
        typing(Field::ShareTitle).as_deref(),
        Ui::Type(Field::ShareTitle),
        false,
    );
    y += 40.;
    done(c, y, text(&m, "description").trim().len() >= 12, false);
    step(c, y, "Description");
    c.field(
        [px + 120., y - 6., fw - 120., 30.],
        "",
        &text(&m, "description"),
        "One or two sentences on what it changes",
        typing(Field::ShareDescription).as_deref(),
        Ui::Type(Field::ShareDescription),
        false,
    );
    y += 40.;
    done(c, y, !text(&m, "author").trim().is_empty(), true);
    step(c, y, "Author");
    c.field(
        [px + 120., y - 6., 200., 30.],
        "",
        &text(&m, "author"),
        "Your name",
        typing(Field::ShareAuthor).as_deref(),
        Ui::Type(Field::ShareAuthor),
        false,
    );
    y += 44.;
    // Cover and screenshots.
    let logo = folder.join(m.get("logo").and_then(Value::as_str).unwrap_or("logo.png"));
    let cover = k.pictures.get(&logo).copied().flatten();
    done(c, y, cover.is_some(), false);
    step(c, y, "Cover");
    let thumb = [px + 120., y - 6., 48., 48.];
    c.round(thumb, 7., theme::BG, 1.);
    if let Some((sheet, size)) = cover {
        c.picture(grow(thumb, -3.), sheet, size);
    } else {
        c.icon(
            Icon::Image,
            [thumb[0] + 24., thumb[1] + 24.],
            18.,
            theme::FAINT,
            1.,
        );
    }
    c.button(
        [px + 178., y + 2., 150., 30.],
        if cover.is_some() {
            "Change picture"
        } else {
            "Choose picture"
        },
        Some(Icon::Image),
        Btn::Plain,
        Some(Ui::ShareCover),
    );
    c.write(
        Face::Plain,
        12.,
        [px + 338., y + 9.],
        0.,
        "A PNG, square looks best",
        theme::FAINT,
        1.,
    );
    y += 56.;
    let shots = list(&m, "screenshots");
    done(c, y, !shots.is_empty(), true);
    step(c, y, "Screenshots");
    let mut sx = px + 120.;
    for (i, shot) in shots.iter().enumerate().take(4) {
        let r = [sx, y - 6., 60., 34.];
        let (hot, _) = c.hit(r, Ui::ShareShotRemove(i), 6.);
        c.round(r, 6., theme::BG, 1.);
        if let Some((sheet, size)) = k.pictures.get(&folder.join(shot)).copied().flatten() {
            c.picture(grow(r, -2.), sheet, size);
        }
        if hot {
            c.round(r, 6., 0x000000, 0.55);
            c.icon(Icon::Close, [r[0] + 30., r[1] + 17.], 12., theme::INK, 1.);
        }
        sx += 66.;
    }
    if shots.len() < 6 {
        c.button(
            [sx, y - 4., 80., 30.],
            "Add",
            Some(Icon::Plus),
            Btn::Quiet,
            Some(Ui::ShareShots),
        );
    }
    y += 44.;
    // Tags.
    let tags = list(&m, "tags");
    done(c, y, !tags.is_empty(), false);
    step(c, y, "Tags");
    let mut tx = px + 120.;
    let mut ty = y - 4.;
    for tag in TAGS
        .iter()
        .map(|t| (*t).to_owned())
        .chain(tags.iter().filter(|t| !TAGS.contains(&t.as_str())).cloned())
    {
        let w = c.chip_width(&tag);
        if tx + w > px + fw {
            tx = px + 120.;
            ty += 32.;
        }
        let on = tags.contains(&tag);
        c.chip(
            [tx, ty, w, 26.],
            &tag,
            on,
            Some(Ui::ShareTagToggle(tag.clone())),
        );
        tx += w + 6.;
    }
    if tx + 70. > px + fw {
        tx = px + 120.;
        ty += 32.;
    }
    c.chip(
        [tx, ty, 64., 26.],
        "+ tag",
        false,
        Some(Ui::Type(Field::ShareTag)),
    );
    y = ty + 42.;
    // Version and its note.
    let version = text(&m, "version");
    let note = note_now(&m);
    done(c, y, !version.is_empty() && note.is_some(), false);
    step(c, y, "Version");
    c.field(
        [px + 120., y - 6., 90., 30.],
        "",
        &version,
        "1.0",
        typing(Field::ShareVersion).as_deref(),
        Ui::Type(Field::ShareVersion),
        false,
    );
    let label = if note.is_some() {
        "New version"
    } else {
        "Write its note"
    };
    c.button(
        [px + 220., y - 6., 130., 30.],
        label,
        Some(Icon::Plus),
        Btn::Plain,
        Some(Ui::ShareBump),
    );
    let line = note
        .clone()
        .unwrap_or_else(|| "No note for this version yet".into());
    let line = c.fit(Face::Plain, 12.5, &line, fw - 370.);
    c.write(
        Face::Plain,
        12.5,
        [px + 360., y + 1.],
        0.,
        &line,
        if note.is_some() {
            theme::SOFT
        } else {
            theme::WARN
        },
        1.,
    );
    y += 42.;
    // What it needs.
    let deps = list(&m, "dependencies");
    done(c, y, true, true);
    step(c, y, "Needs");
    let mut dx = px + 120.;
    for (i, d) in deps.iter().enumerate().take(3) {
        let w = c.chip_width(&format!("{d}  ×"));
        c.chip(
            [dx, y - 4., w, 26.],
            &format!("{d}  ×"),
            true,
            Some(Ui::ShareDependencyRemove(i)),
        );
        dx += w + 6.;
    }
    c.chip(
        [dx, y - 4., 140., 26.],
        "+ another mod",
        false,
        Some(Ui::Type(Field::ShareDependency)),
    );
    y += 40.;
    // Who it is for.
    let public = m.get("visibility").and_then(Value::as_str) == Some("public");
    done(c, y, true, true);
    step(c, y, "Visibility");
    c.chip(
        [px + 120., y - 4., 104., 26.],
        "Private file",
        !public,
        Some(Ui::ShareVisibility(false)),
    );
    c.chip(
        [px + 230., y - 4., 70., 26.],
        "Public",
        public,
        Some(Ui::ShareVisibility(true)),
    );
    c.write(
        Face::Plain,
        12.,
        [px + 312., y + 1.],
        0.,
        "Both export a file; share links come later",
        theme::FAINT,
        1.,
    );
    // Export.
    let by = status_y() - 70.;
    let ready = left.is_empty();
    c.button(
        [page_x(), by, 170., 42.],
        "Export .kh2mod",
        Some(Icon::Export),
        Btn::Primary,
        ready.then_some(Ui::ShareExport),
    );
    let (icon, colour, words) = if let Some(first) = left.first() {
        (
            Icon::Warn,
            theme::WARN,
            format!(
                "Still to do: {first}{}",
                if left.len() > 1 {
                    format!(" (and {} more)", left.len() - 1)
                } else {
                    String::new()
                }
            ),
        )
    } else {
        (
            Icon::Check,
            theme::GOOD,
            "Ready. Exports one file players drop into their mods folder.".to_owned(),
        )
    };
    c.icon(icon, [page_x() + 190., by + 12.], 12., colour, 1.);
    c.write(
        Face::Body,
        13.5,
        [page_x() + 204., by + 3.],
        0.,
        &words,
        colour,
        1.,
    );
    c.write(
        Face::Plain,
        12.,
        [page_x() + 190., by + 24.],
        0.,
        "Only your changes go in: files that are the game's own are refused.",
        theme::FAINT,
        1.,
    );
    if let Some(file) = &k.exported {
        let name = file
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let words = c.fit(Face::Plain, 12.5, &format!("Last export: {name}"), 300.);
        let at = [page_x() + LEFT_W - 18., status_y() - 106.];
        c.write(
            Face::Plain,
            12.5,
            [at[0] - 140., at[1] - 8.],
            1.,
            &words,
            theme::SOFT,
            1.,
        );
        c.button(
            [at[0] - 130., at[1] - 16., 130., 30.],
            "Show the file",
            Some(Icon::Folder),
            Btn::Quiet,
            Some(Ui::ShareOpenExport),
        );
    }
    preview(
        k,
        c,
        &folder,
        &m,
        &live(Field::ShareTitle, "name"),
        &live(Field::ShareDescription, "description"),
        &live(Field::ShareAuthor, "author"),
        cover,
    );
}

/// The mod's page as a player would see it.
#[allow(clippy::too_many_arguments)]
fn preview(
    k: &Kit,
    c: &mut Ctx,
    folder: &Path,
    m: &Value,
    title: &str,
    description: &str,
    author: &str,
    cover: Option<(usize, [u32; 2])>,
) {
    let r = [
        preview_x(),
        TOP_H + 24.,
        (theme::cw() - preview_x() - 24.).min(720.),
        status_y() - TOP_H - 40.,
    ];
    c.label([r[0], r[1]], "Preview: the mod's page");
    let r = [r[0], r[1] + 22., r[2], r[3] - 22.];
    c.panel(r, theme::BG_LOW);
    let banner = [r[0] + 1., r[1] + 1., r[2] - 2., 170.];
    c.round(banner, theme::CORNER - 1., theme::RAISED, 1.);
    match cover {
        Some((sheet, size)) => c.picture(grow(banner, -10.), sheet, size),
        None => {
            c.icon(
                Icon::Image,
                [banner[0] + banner[2] / 2., banner[1] + 74.],
                40.,
                theme::FAINT,
                1.,
            );
            c.write(
                Face::Plain,
                13.,
                [banner[0] + banner[2] / 2., banner[1] + 110.],
                0.5,
                "Your cover shows here",
                theme::FAINT,
                1.,
            );
        }
    }
    let x = r[0] + 22.;
    let mut y = banner[1] + banner[3] + 16.;
    let title = if title.is_empty() {
        "Untitled mod".to_owned()
    } else {
        title.to_owned()
    };
    y += c.para(Face::Bold, 21., [x, y], r[2] - 44., &title, theme::INK, 2);
    let version = text(m, "version");
    let by = [
        (!author.is_empty()).then(|| format!("By {author}")),
        (!version.is_empty()).then(|| format!("Version {version}")),
    ];
    let by: Vec<String> = by.into_iter().flatten().collect();
    c.write(
        Face::Plain,
        13.5,
        [x, y + 2.],
        0.,
        &by.join("  ·  "),
        theme::SOFT,
        1.,
    );
    y += 26.;
    let mut tx = x;
    for tag in list(m, "tags") {
        let w = c.chip_width(&tag);
        c.chip([tx, y, w, 24.], &tag, false, None);
        tx += w + 6.;
    }
    y += 34.;
    let description = if description.is_empty() {
        "A description of what the mod changes goes here."
    } else {
        description
    };
    y += c.para(
        Face::Plain,
        14.,
        [x, y],
        r[2] - 44.,
        description,
        theme::INK,
        4,
    ) + 10.;
    let shots = list(m, "screenshots");
    if !shots.is_empty() {
        let mut sx = x;
        for shot in shots.iter().take(3) {
            let rr = [sx, y, 112., 64.];
            c.round(rr, 6., theme::RAISED, 1.);
            if let Some((sheet, size)) = k.pictures.get(&folder.join(shot)).copied().flatten() {
                c.picture(grow(rr, -2.), sheet, size);
            }
            sx += 120.;
        }
        y += 76.;
    }
    if let Some(note) = note_now(m) {
        c.write(
            Face::Body,
            13.,
            [x, y],
            0.,
            &format!("What's new in {version}"),
            theme::SOFT,
            1.,
        );
        y += 20.;
        y += c.para(Face::Plain, 13.5, [x, y], r[2] - 44., &note, theme::INK, 2) + 8.;
    }
    let deps = list(m, "dependencies");
    if !deps.is_empty() {
        c.write(
            Face::Plain,
            13.,
            [x, y],
            0.,
            &format!("Needs: {}", deps.join(", ")),
            theme::WARN,
            1.,
        );
    }
    let by = r[1] + r[3] - 46.;
    c.para(
        Face::Plain,
        12.5,
        [x, by],
        r[2] - 48.,
        "Players add the exported .kh2mod to their mods folder; the game's Mods screen turns it on.",
        theme::FAINT,
        2,
    );
}
