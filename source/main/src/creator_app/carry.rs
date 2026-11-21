//! Dragging and dropping: a line of the asset Explorer carried onto the
//! step field that takes it (the same as its "Use in this ..." button),
//! and a model or animation file dragged onto the window from Windows,
//! which starts an import. [rewrite design: the original has no such tool]
use super::flow::{self, Make, Step};
use super::theme::{self, Ctx, Icon};
use super::tools::{self, Asset};
use super::{Kit, Layout, Mouse, Place, Seg, Tool, Ui, inside};
use crate::launcher::paint::Face;
use std::path::{Path, PathBuf};

/// An Explorer line held by the mouse.
pub struct Carry {
    pub asset: Asset,
    /// Where it was taken.
    pub from: [f32; 2],
    /// It moved far enough to be a drag (before that a press is a click).
    pub live: bool,
    /// The step row (by its label) that takes it on the open thing's page.
    pub target: Option<String>,
    /// Why nothing takes it.
    pub why: Option<String>,
    /// The Explorer was shown when it was taken: a drop on nothing goes
    /// back to it.
    pub from_assets: bool,
}

/// How far the mouse moves (design pixels) before a press becomes a drag.
const START: f32 = 6.;

/// The row of a step page that a recipe value is set in, by the value's
/// first key (`tools::plan`).
fn field_label(key: &str) -> Option<&'static str> {
    Some(match key {
        "model" => "Your own model",
        "imported_animation" => "Your own animation",
        "animation" => "Animation",
        "looks_like" => "Visual effect",
        "entry" => "Game model",
        "replaces" => "Replaces",
        "look" => "Your own look",
        _ => return None,
    })
}

/// A press on the Explorer's line `i`: it is carried once the mouse moves.
pub fn take(k: &mut Kit, i: usize, at: [f32; 2]) {
    if let Some(asset) = tools::shown(k).get(i) {
        k.carry = Some(Carry {
            asset: asset.clone(),
            from: at,
            live: false,
            target: None,
            why: None,
            from_assets: k.tool == Tool::Assets,
        });
    }
}

/// The mouse while a line is held; true when it took the mouse.
pub fn pointer(k: &mut Kit, m: Mouse) -> bool {
    let Some(c) = k.carry.as_ref() else {
        return false;
    };
    let at = m.at.unwrap_or(c.from);
    if !c.live {
        let far = (at[0] - c.from[0]).hypot(at[1] - c.from[1]) > START;
        if m.down && !m.released && far {
            begin(k);
            return true;
        }
        if !m.down || m.released {
            k.carry = None;
        }
        return false;
    }
    if m.right {
        cancel(k);
    } else if !m.down || m.released {
        drop_at(k, at);
    }
    true
}

/// The drag starts: the open thing's step with the field that takes it
/// comes up (the Explorer's own button takes it otherwise).
pub fn begin(k: &mut Kit) {
    let Some(asset) = k.carry.as_ref().map(|c| c.asset.clone()) else {
        return;
    };
    let plan = tools::plan(k, &asset);
    let mut target = None;
    let mut why = None;
    match plan {
        Err(w) => why = Some(w),
        Ok((make, values)) => {
            let label = values.first().and_then(|(path, _)| match path.first() {
                Some(Seg::Key(key)) => field_label(key),
                _ => None,
            });
            let open = k
                .flow
                .as_ref()
                .filter(|f| f.make == make)
                .map(|f| f.file.clone());
            if let (Some(file), Some(label)) = (open, label) {
                for (n, step) in make.steps().into_iter().enumerate() {
                    let (simple, more) = flow::step_rows(make, step, &file, &k.game);
                    let in_more = !simple.iter().any(|r| r.label == label)
                        && more.iter().any(|r| r.label == label);
                    if in_more || simple.iter().any(|r| r.label == label) {
                        k.place = Place::Studio;
                        k.tool = Tool::Project;
                        flow::go(k, n);
                        if in_more && let Some(f) = k.flow.as_mut() {
                            f.more = true;
                        }
                        super::refresh(k);
                        target = Some(label.to_owned());
                        break;
                    }
                }
            }
        }
    }
    if let Some(c) = k.carry.as_mut() {
        c.live = true;
        c.target = target;
        c.why = why;
    }
}

/// The row label a carried line can be dropped on, while one is carried.
pub fn target(k: &Kit) -> Option<&str> {
    k.carry
        .as_ref()
        .filter(|c| c.live)
        .and_then(|c| c.target.as_deref())
}

/// A carried line the Explorer's own button takes (nothing open takes it).
pub fn to_button(k: &Kit) -> bool {
    k.carry
        .as_ref()
        .is_some_and(|c| c.live && c.why.is_none() && c.target.is_none())
}

/// Whether something is being dragged now.
pub fn live(k: &Kit) -> bool {
    k.carry.as_ref().is_some_and(|c| c.live)
}

/// Esc or the right button: put back.
pub fn cancel(k: &mut Kit) {
    if let Some(c) = k.carry.take()
        && c.live
        && c.from_assets
    {
        k.tool = Tool::Assets;
    }
}

/// Let go at `at`: on the field (or the button) that takes it, it is used
/// there; elsewhere it is put back.
pub fn drop_at(k: &mut Kit, at: [f32; 2]) {
    let Some(c) = k.carry.take() else {
        return;
    };
    if !c.live {
        return;
    }
    let over = k
        .regions
        .iter()
        .rev()
        .find(|(r, _)| inside(*r, at))
        .map(|(_, ui)| ui.clone());
    let taken = match over {
        Some(Ui::Row(i)) => c
            .target
            .as_ref()
            .is_some_and(|t| k.rows.get(i).is_some_and(|r| r.label == *t)),
        Some(Ui::AssetUse(_)) => c.why.is_none(),
        _ => false,
    };
    if taken {
        tools::use_file(k, &c.asset);
        return;
    }
    if c.from_assets {
        k.tool = Tool::Assets;
    }
    let words = match (&c.why, &c.target) {
        (Some(why), _) => why.clone(),
        (None, Some(t)) => format!("Drop it on {t} to use it."),
        (None, None) => "Drop it on the blue button to use it.".to_owned(),
    };
    super::actions::toast(k, words, None);
}

/// [Test] The middle of the first place a carried line can be dropped.
pub fn target_point(k: &Kit) -> Option<[f32; 2]> {
    let label = target(k);
    k.regions
        .iter()
        .find(|(_, ui)| match ui {
            Ui::Row(i) => label.is_some_and(|t| k.rows.get(*i).is_some_and(|r| r.label == t)),
            Ui::AssetUse(_) => to_button(k),
            _ => false,
        })
        .map(|(r, _)| [r[0] + r[2] * 0.6, r[1] + r[3] / 2.])
}

// ---------------------------------------------------------------------------
// Files from Windows.

/// What a model file holds, when it can be told without Blender: whether
/// it has meshes and whether it has animations.
fn sniff(path: &Path) -> Option<(bool, bool)> {
    let ext = extension(path);
    if !matches!(ext.as_str(), "glb" | "gltf") {
        return None;
    }
    let m = std::fs::read(path)
        .ok()
        .and_then(|b| creator::import::read_gltf(&b).ok())?;
    Some((!m.parts.is_empty(), !m.clips.is_empty()))
}

fn extension(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// The kinds of thing a file can be imported into, and the words of each.
const IMPORTS: [(Make, &str, &str); 4] = [
    (
        Make::Keyblade,
        "A Keyblade's model",
        "Drawn in Sora's hand in place of the game's",
    ),
    (
        Make::Ability,
        "An ability's animation",
        "Sora plays it in place of the game's animation",
    ),
    (
        Make::Character,
        "A character's look",
        "A skinned model drawn on the character's skeleton",
    ),
    (
        Make::Enemy,
        "An enemy's look",
        "A skinned model drawn on the enemy's skeleton",
    ),
];

/// Whether a file of these contents suits `make`.
fn suits(make: Make, sniffed: Option<(bool, bool)>) -> bool {
    match (make, sniffed) {
        (_, None) => true,
        (Make::Ability, Some((_, clips))) => clips,
        (_, Some((meshes, _))) => meshes,
    }
}

/// What a dropped file would be imported as now (none: the owner is
/// asked).
fn guess(k: &Kit, path: &Path) -> Option<Make> {
    let sniffed = sniff(path);
    if let Some(open) = k.flow.as_ref().map(|f| f.make)
        && IMPORTS.iter().any(|(m, ..)| *m == open)
        && suits(open, sniffed)
    {
        return Some(open);
    }
    match sniffed {
        Some((true, false)) => Some(Make::Keyblade),
        Some((false, true)) => Some(Make::Ability),
        _ => None,
    }
}

/// Whether the Studio takes files of this kind.
fn importable(path: &Path) -> bool {
    let ext = extension(path);
    creator::import::KINDS.iter().any(|(e, _)| *e == ext)
}

/// A file dropped on the window.
pub fn dropped_file(k: &mut Kit, path: PathBuf) {
    k.file_over = None;
    if !importable(&path) {
        super::actions::toast(
            k,
            "Mythril Studio imports models and animations: .glb, .gltf, .fbx, .blend or .obj.",
            None,
        );
        return;
    }
    if super::current_project(k).is_none() {
        super::actions::fail(
            k,
            "There is no project to import into.",
            "Make or open a project first; then drop the file again.",
            Some(("New Project".into(), Ui::NewProject)),
        );
        return;
    }
    if let Some(make) = guess(k, &path) {
        import_as(k, path, make);
        return;
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let sniffed = sniff(&path);
    let choices = IMPORTS
        .iter()
        .filter(|(make, ..)| suits(*make, sniffed))
        .map(|(make, label, detail)| super::Choice {
            label: (*label).to_owned(),
            detail: (*detail).to_owned(),
            icon: make.icon(),
            act: Ui::DropImport(path.clone(), *make),
        })
        .collect();
    super::actions::open_chooser(k, &format!("Import {name} as"), choices, false, None);
}

/// The file imported into the open thing of `make` (a new one when the
/// open thing is another kind), at the step that shows it.
pub fn import_as(k: &mut Kit, path: PathBuf, make: Make) {
    if k.flow.as_ref().is_none_or(|f| f.make != make) {
        super::actions::run(k, Ui::FlowNew(make));
    }
    let Some(file) = k
        .flow
        .as_ref()
        .filter(|f| f.make == make)
        .map(|f| f.file.clone())
    else {
        return;
    };
    let step = match make {
        Make::Ability => Step::Animation,
        _ => Step::Basics,
    };
    if let Some(n) = make.steps().iter().position(|s| *s == step) {
        flow::go(k, n);
    }
    match make {
        Make::Ability => flow::import_animation(k, &file, &path),
        Make::Character | Make::Enemy => flow::import_look(k, &file, &path),
        _ => flow::import_model(k, &file, &path),
    }
}

// ---------------------------------------------------------------------------
// Drawing.

/// A rectangle's edge, `width` thick.
fn outline(c: &mut Ctx, r: super::Rect, width: f32, colour: u32) {
    c.fill([r[0], r[1], r[2], width], colour, 1.);
    c.fill([r[0], r[1] + r[3] - width, r[2], width], colour, 1.);
    c.fill([r[0], r[1], width, r[3]], colour, 1.);
    c.fill([r[0] + r[2] - width, r[1], width, r[3]], colour, 1.);
}

/// A field that takes what is carried: its edge, stronger with the mouse
/// over it (and, under a row's words, filled).
pub fn mark_target(c: &mut Ctx, r: super::Rect, fill: bool) {
    let over = c.mouse.is_some_and(|m| inside(r, m));
    if over && fill {
        c.round(r, 6., theme::SELECT, 1.);
    }
    outline(c, r, if over { 2. } else { 1.5 }, theme::SKY);
}

/// What is carried, at the mouse; a line saying where it goes; and a
/// file from Windows held over the window.
pub fn draw(k: &Kit, c: &mut Ctx) {
    if let Some(path) = &k.file_over {
        let m = Layout::of(k).center;
        c.fill(m, theme::BG, 0.82);
        let r = [m[0] + 40., m[1] + 40., m[2] - 80., m[3] - 80.];
        outline(c, r, 2., theme::SKY);
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let (title, line) = if !importable(path) {
            (
                format!("{name} cannot be imported"),
                "Models and animations only: .glb, .gltf, .fbx, .blend or .obj.".to_owned(),
            )
        } else {
            let into = match guess(k, path) {
                Some(make) => IMPORTS
                    .iter()
                    .find(|(m, ..)| *m == make)
                    .map_or("", |(_, label, _)| *label)
                    .to_owned(),
                None => "You choose what it becomes".to_owned(),
            };
            (format!("Drop to import {name}"), into)
        };
        let mid = r[0] + r[2] / 2.;
        let y = r[1] + r[3] / 2.;
        c.icon(Icon::Plus, [mid, y - 46.], 22., theme::SKY, 1.);
        let title = c.fit(Face::Bold, 22., &title, r[2] - 40.);
        c.write(Face::Bold, 22., [mid, y - 14.], 0.5, &title, theme::INK, 1.);
        let line = c.fit(Face::Plain, 15., &line, r[2] - 40.);
        c.write(
            Face::Plain,
            15.,
            [mid, y + 22.],
            0.5,
            &line,
            theme::SOFT,
            1.,
        );
        return;
    }
    let Some(carry) = k.carry.as_ref().filter(|c| c.live) else {
        return;
    };
    // Where it goes, along the top of the centre.
    let m = Layout::of(k).center;
    let words = match (&carry.why, &carry.target) {
        (Some(_), _) => "Nothing here takes it · Esc puts it back".to_owned(),
        (None, Some(t)) => format!("Drop on {t} to use it · Esc puts it back"),
        (None, None) => "Drop on the blue button to use it · Esc puts it back".to_owned(),
    };
    let w = c.measure(Face::Plain, 13., &words) + 36.;
    let bar = [m[0] + (m[2] - w) / 2., m[1] + 8., w, 28.];
    c.round(bar, 14., theme::RAISED, 1.);
    c.write(
        Face::Plain,
        13.,
        [bar[0] + w / 2., c.mid(bar[1], bar[3], 13.)],
        0.5,
        &words,
        if carry.why.is_some() {
            theme::WARN
        } else {
            theme::INK
        },
        1.,
    );
    // The line itself, by the mouse.
    let Some(at) = c.mouse else {
        return;
    };
    let name = c.fit(Face::Plain, 13.5, &carry.asset.name, 260.);
    let w = c.measure(Face::Plain, 13.5, &name) + 48.;
    let chip = [at[0] + 14., at[1] + 10., w, 32.];
    c.round(chip, 6., theme::PANEL, 0.96);
    outline(
        c,
        chip,
        1.,
        if carry.why.is_some() {
            theme::WARN
        } else {
            theme::SKY
        },
    );
    c.icon(
        tools::kind_icon(carry.asset.kind),
        [chip[0] + 18., chip[1] + 16.],
        12.,
        theme::SKY,
        1.,
    );
    c.write(
        Face::Plain,
        13.5,
        [chip[0] + 34., c.mid(chip[1], chip[3], 13.5)],
        0.,
        &name,
        theme::INK,
        1.,
    );
}
