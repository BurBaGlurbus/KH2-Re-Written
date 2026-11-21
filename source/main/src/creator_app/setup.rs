//! The quickstart, three questions with one answer each: where the game is
//! (Steam installs found by themselves, or Browse; Next runs the launcher's
//! own check of its files, which the Studio never writes), where projects
//! are saved, and where exported projects go. Each step slides in from the
//! side it comes from; the Home page follows.
use super::theme::{self, Btn, Ctx, Icon};
use super::{Kit, Place, Setup, Ui, workshop};
use crate::launcher::install;
use crate::launcher::paint::Face;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

/// The steps, in order.
const STEPS: [&str; 3] = ["Your game", "Projects", "Exports"];

pub fn start(store: &workshop::Store, current: &Path) -> Setup {
    // The first time, the folders offered are in Documents; after that (and
    // in a test's own mods folder) the ones in use.
    let first = !store.quickstart_done && std::env::var_os(crate::mods::DIR_ENV).is_none();
    let (projects, exports) = match workshop::default_folders().filter(|_| first) {
        Some(folders) => folders,
        None => (
            current.to_path_buf(),
            store
                .exports_dir
                .clone()
                .unwrap_or_else(|| current.join(crate::mods::EXPORTED)),
        ),
    };
    let dir = install::data_dir();
    let settings = install::load_settings(&dir);
    let mut found: Vec<PathBuf> = settings.game_folder.iter().cloned().collect();
    for folder in install::detect_installs() {
        if !found.contains(&folder) {
            found.push(folder);
        }
    }
    Setup {
        step: 0,
        chosen: found.first().cloned(),
        found,
        job: None,
        result: None,
        go_on: false,
        projects,
        exports,
    }
}

pub fn use_found(k: &mut Kit, i: usize) {
    if let Some(folder) = k.setup.found.get(i).cloned() {
        k.setup.chosen = Some(folder);
        k.setup.result = None;
    }
}

/// A folder chosen with Browse: the game's own folder under it, if any.
pub fn chosen(k: &mut Kit, folder: PathBuf) {
    match install::find_game_below(&folder) {
        Some(game) => {
            if !k.setup.found.contains(&game) {
                k.setup.found.insert(0, game.clone());
            }
            k.setup.chosen = Some(game);
            k.setup.result = None;
        }
        None => super::actions::fail(
            k,
            "The game is not in that folder.",
            format!(
                "{} holds no KINGDOM HEARTS II FINAL MIX program. Choose the folder of KINGDOM HEARTS HD 1.5+2.5 ReMIX (in Steam: right-click it, Manage, Browse local files).",
                folder.display()
            ),
            Some(("Browse again".into(), Ui::SetupBrowse)),
        ),
    }
}

/// The launcher's check of the chosen folder, in the background.
pub fn check(k: &mut Kit) {
    let Some(folder) = k.setup.chosen.clone() else {
        return;
    };
    let dir = install::data_dir();
    let hint = install::load_settings(&dir).manifest;
    k.setup.result = None;
    k.setup.job = Some(crate::launcher::start_check(folder, dir, hint));
}

/// Next: from the game step it checks the files first, reads them ahead
/// and goes on (a second press goes on while they are still being read);
/// from the last step it finishes.
pub fn next(k: &mut Kit) {
    if k.setup.step == 0 {
        match &k.setup.result {
            Some(Ok(_)) => {
                k.setup.go_on = false;
                k.setup.step = 1;
            }
            _ if k.setup.job.is_some() => {}
            _ => {
                k.setup.go_on = true;
                check(k);
            }
        }
        return;
    }
    if k.setup.step >= 2 {
        finish(k);
    } else {
        k.setup.step += 1;
    }
}

pub fn tick(k: &mut Kit) {
    let done = k
        .setup
        .job
        .as_ref()
        .and_then(|job| job.done.lock().ok().and_then(|mut d| d.take()));
    if let Some(result) = done {
        k.setup.job = None;
        let mut checked = None;
        k.setup.result = Some(match result {
            Ok(bound) => {
                // The launcher keeps the folder it checked, as it does for
                // its own check.
                let dir = install::data_dir();
                let mut settings = install::load_settings(&dir);
                settings.game_folder = Some(bound.folder.clone());
                settings.manifest = Some(bound.manifest.clone());
                let _ = install::save_settings(&dir, &settings);
                checked = Some(bound.folder.clone());
                Ok(bound
                    .build_id
                    .map_or_else(|| bound.identity.clone(), |b| format!("Steam build {b}")))
            }
            Err(why) => Err(why),
        });
        // The checked game's files are read ahead (the launcher's preload).
        if let Some(folder) = checked {
            super::actions::start_preload(k, &folder);
        }
    }
    // Next was pressed on the game step: on once the files are checked and
    // read ahead.
    if k.setup.step == 0 && k.setup.go_on && k.setup.job.is_none() {
        match &k.setup.result {
            Some(Ok(_)) if super::actions::preloading(k).is_none() => {
                k.setup.go_on = false;
                k.setup.step = 1;
            }
            Some(Err(_)) => k.setup.go_on = false,
            _ => {}
        }
    }
}

/// A folder chosen for projects (`exports` false) or for exports.
pub fn folder_chosen(k: &mut Kit, exports: bool, folder: PathBuf) {
    if exports {
        k.setup.exports = folder;
    } else {
        // Exports kept in the projects folder follow it there.
        let old = k.setup.projects.join(crate::mods::EXPORTED);
        if k.setup.exports == old {
            k.setup.exports = folder.join(crate::mods::EXPORTED);
        }
        k.setup.projects = folder;
    }
}

pub fn finish(k: &mut Kit) {
    let projects = k.setup.projects.clone();
    let exports = k.setup.exports.clone();
    let _ = std::fs::create_dir_all(&projects);
    k.store.first_run_done = true;
    k.store.quickstart_done = true;
    k.store.exports_dir = (exports != projects.join(crate::mods::EXPORTED)).then_some(exports);
    super::actions::use_projects_folder(k, projects);
    let _ = k.store.save(&k.state_dir);
    k.place = Place::Home;
}

/// The card at this window size.
fn card() -> [f32; 4] {
    let w = (theme::cw() - 48.).clamp(320., 720.);
    let h = (theme::ch() - 120.).clamp(420., 500.);
    [
        ((theme::cw() - w) / 2.).round(),
        ((theme::ch() - h) / 2. - 10.).max(16.).round(),
        w,
        h,
    ]
}

pub fn draw(k: &Kit, c: &mut Ctx) {
    let r0 = card();
    // The card rises into place as the Studio opens.
    let enter = c.presence("setup-card", true, 0.42, 0.2);
    let r = [r0[0], r0[1] + (1. - enter) * 18., r0[2], r0[3]];
    c.floating_alpha(r, enter);
    c.write(
        Face::Bold,
        12.5,
        [r[0] + 32., r[1] + 26.],
        0.,
        "MYTHRIL STUDIO · QUICKSTART",
        theme::SKY,
        enter,
    );
    // The game's files being read ahead, on every step.
    if let Some((done, words)) = super::actions::preloading(k) {
        c.write(
            Face::Plain,
            12.,
            [r[0] + r[2] - 32., r[1] + 26.],
            1.,
            &words,
            theme::FAINT,
            enter,
        );
        let bar = [r[0] + r[2] - 32. - 150., r[1] + 46., 150., 3.];
        c.round(bar, 1.5, theme::LINE, enter);
        c.round(
            [bar[0], bar[1], (bar[2] * done).max(3.), bar[3]],
            1.5,
            theme::SKY,
            enter,
        );
    }
    let now = k.setup.step as usize;
    // Where the steps are on their way to: 0, 1 or 2, eased.
    let at = c.tween("setup-step", now as f32, 0.34);
    steps(c, r, now, at, enter);
    // The step's page slides in from the side it comes from, and fades.
    let away = now as f32 - at;
    let body = [
        r[0] + 32. + away * 46.,
        r[1] + 112.,
        r[2] - 64.,
        r[3] - 112. - 76.,
    ];
    match now {
        0 => game_step(k, c, body),
        1 => folder_step(
            c,
            body,
            "Where should projects be saved?",
            "Each project is a folder of its own in here. You can change it later in Settings.",
            &k.setup.projects,
            Ui::SetupProjectsBrowse,
        ),
        _ => folder_step(
            c,
            body,
            "Where should exported projects go?",
            "Export makes one .kh2mod file of a project, ready to share or to drop into a mods folder. It is written here.",
            &k.setup.exports,
            Ui::SetupExportsBrowse,
        ),
    }
    let fade = (away.abs() * 1.6).min(1.);
    let cover = 1. - (1. - fade) * enter;
    if cover > 0.01 {
        c.fill(
            [r[0] + 2., body[1] - 6., r[2] - 4., body[3] + 12.],
            theme::RAISED,
            cover,
        );
    }
    // Back and Next along the bottom.
    let by = r[1] + r[3] - 62.;
    if now > 0 {
        c.button(
            [r[0] + 24., by, 100., 40.],
            "Back",
            None,
            Btn::Quiet,
            Some(Ui::SetupBack),
        );
    }
    let checking = k.setup.job.is_some();
    let (word, act) = match now {
        0 if checking => ("Checking...", None),
        0 => ("Next", k.setup.chosen.is_some().then_some(Ui::SetupNext)),
        1 => ("Next", Some(Ui::SetupNext)),
        _ => ("Finish", Some(Ui::SetupNext)),
    };
    c.button(
        [r[0] + r[2] - 162., by, 138., 40.],
        word,
        (!checking).then_some(if now == 2 { Icon::Check } else { Icon::Right }),
        Btn::Primary,
        act,
    );
    if now == 0 && !checking && matches!(k.setup.result, Some(Err(_))) {
        c.button(
            [r[0] + r[2] - 344., by, 174., 40.],
            "Go on without it",
            None,
            Btn::Quiet,
            Some(Ui::SetupSkipCheck),
        );
    }
    c.write(
        Face::Plain,
        12.,
        [theme::cw() / 2., r[1] + r[3] + 18.],
        0.5,
        "Mythril Studio · an unofficial fan project, not affiliated with Square Enix or Disney",
        theme::FAINT,
        enter,
    );
}

/// The three steps across the top, the line between two filling as the
/// first is passed.
fn steps(c: &mut Ctx, r: [f32; 4], now: usize, at: f32, alpha: f32) {
    let left = r[0] + 32.;
    let gap = (r[2] - 64.) / STEPS.len() as f32;
    let y = r[1] + 58.;
    for (i, name) in STEPS.iter().enumerate() {
        let x = left + i as f32 * gap;
        let passed = (at - i as f32).clamp(0., 1.);
        let current = 1. - (at - i as f32).abs().min(1.);
        let fill = if passed >= 1. {
            theme::GOOD
        } else {
            theme::mix(theme::LINE, theme::SKY, current)
        };
        c.round([x, y, 26., 26.], 13., fill, alpha);
        let ink = if passed >= 1. || current > 0.5 {
            theme::BG
        } else {
            theme::SOFT
        };
        if i < now {
            c.icon(Icon::Check, [x + 13., y + 13.], 12., ink, alpha);
        } else {
            c.write(
                Face::Bold,
                13.,
                [x + 13., y + 4.],
                0.5,
                &format!("{}", i + 1),
                ink,
                alpha,
            );
        }
        c.write(
            Face::Body,
            14.,
            [x + 36., y + 4.],
            0.,
            name,
            if i == now { theme::INK } else { theme::SOFT },
            alpha,
        );
        if i + 1 < STEPS.len() {
            let words = c.measure(Face::Body, 14., name);
            let x0 = x + 36. + words + 12.;
            let x1 = x + gap - 12.;
            if x1 > x0 + 8. {
                c.fill([x0, y + 12., x1 - x0, 2.], theme::LINE, alpha);
                if passed > 0. {
                    c.fill([x0, y + 12., (x1 - x0) * passed, 2.], theme::GOOD, alpha);
                }
            }
        }
    }
}

/// A path in a card: a folder icon and the path, a mark when picked.
fn path_card(c: &mut Ctx, r: [f32; 4], path: &str, on: bool, act: Ui, key: &str) {
    let (hot, _) = c.hit(r, act, 9.);
    let lift = c.ease(key, if hot { 1. } else { 0. });
    c.round(
        r,
        9.,
        if on { theme::SKY } else { theme::LINE },
        if on { 0.8 } else { 1. },
    );
    c.round(
        theme::grow(r, -1.),
        8.,
        if on {
            theme::SELECT
        } else {
            theme::mix(theme::PANEL, theme::RAISED, lift)
        },
        1.,
    );
    c.icon(
        if on { Icon::Check } else { Icon::Folder },
        [r[0] + 22., r[1] + r[3] / 2.],
        14.,
        if on { theme::GOOD } else { theme::SOFT },
        1.,
    );
    let words = c.fit(Face::Plain, 14., path, r[2] - 60.);
    let ty = c.mid(r[1], r[3], 14.);
    c.write(
        Face::Plain,
        14.,
        [r[0] + 44., ty],
        0.,
        &words,
        theme::INK,
        1.,
    );
}

fn game_step(k: &Kit, c: &mut Ctx, b: [f32; 4]) {
    let (x, y, w) = (b[0], b[1], b[2]);
    c.write(
        Face::Bold,
        22.,
        [x, y],
        0.,
        "Where is your game?",
        theme::INK,
        1.,
    );
    c.para(
        Face::Plain,
        14.5,
        [x, y + 36.],
        w,
        "KINGDOM HEARTS HD 1.5+2.5 ReMIX on Steam. Mythril Studio looked for it by itself: pick it, or Browse to its folder.",
        theme::SOFT,
        2,
    );
    let mut ry = y + 92.;
    if k.setup.found.is_empty() {
        c.icon(Icon::Warn, [x + 10., ry + 12.], 14., theme::WARN, 1.);
        c.write(
            Face::Plain,
            14.5,
            [x + 28., ry + 2.],
            0.,
            "Not found by itself. Choose its folder with Browse.",
            theme::WARN,
            1.,
        );
        ry += 38.;
    }
    for (i, folder) in k.setup.found.iter().enumerate().take(3) {
        let on = k.setup.chosen.as_ref() == Some(folder);
        path_card(
            c,
            [x, ry, w, 44.],
            &crate::launcher::plain(folder),
            on,
            Ui::SetupUse(i),
            &format!("setup-found{i}"),
        );
        ry += 52.;
    }
    c.button(
        [x, ry + 2., 130., 34.],
        "Browse...",
        Some(Icon::Folder),
        Btn::Plain,
        Some(Ui::SetupBrowse),
    );
    // The check, beside Browse.
    let sx = x + 146.;
    let sy = ry + 10.;
    let room = (w - 170.).max(60.);
    match (&k.setup.job, &k.setup.result) {
        (Some(job), _) => {
            let total = job.total.load(Ordering::Relaxed).max(1);
            let done = job.progress.load(Ordering::Relaxed).min(total);
            let scanning = job.scanning.load(Ordering::Relaxed);
            spinner(c, [sx + 8., sy + 8.]);
            c.write(
                Face::Plain,
                14.,
                [sx + 24., sy],
                0.,
                if scanning {
                    "Reading the game's files once (a minute or two)..."
                } else {
                    "Checking the game's files..."
                },
                theme::SOFT,
                1.,
            );
            if scanning {
                let bar = [sx + 24., sy + 24., room, 6.];
                c.round(bar, 3., theme::LINE, 1.);
                c.round(
                    [
                        bar[0],
                        bar[1],
                        (bar[2] * done as f32 / total as f32).max(6.),
                        bar[3],
                    ],
                    3.,
                    theme::SKY,
                    1.,
                );
            }
        }
        (None, Some(Ok(_))) if k.setup.go_on && super::actions::preloading(k).is_some() => {
            spinner(c, [sx + 8., sy + 8.]);
            c.para(
                Face::Plain,
                14.,
                [sx + 24., sy],
                room,
                "The files are the original ones. Reading them ahead so building is quick (Next goes on now).",
                theme::SOFT,
                2,
            );
        }
        (None, Some(Ok(build))) => {
            c.icon(Icon::Check, [sx + 8., sy + 8.], 14., theme::GOOD, 1.);
            let words = c.fit(
                Face::Plain,
                14.,
                &format!("The original game's files ({build})"),
                room,
            );
            c.write(
                Face::Plain,
                14.,
                [sx + 24., sy],
                0.,
                &words,
                theme::GOOD,
                1.,
            );
        }
        (None, Some(Err(why))) => {
            c.icon(Icon::Warn, [sx + 8., sy + 8.], 14., theme::WARN, 1.);
            c.para(
                Face::Plain,
                13.5,
                [sx + 24., sy],
                room,
                &format!("The check did not pass: {why}"),
                theme::WARN,
                3,
            );
        }
        (None, None) => {}
    }
}

/// A ring of dots turning while something works (one still dot with
/// reduced motion).
fn spinner(c: &mut Ctx, [x, y]: [f32; 2]) {
    if c.reduce {
        c.round([x - 4., y - 4., 8., 8.], 4., theme::SKY, 1.);
        return;
    }
    let turn = c.now * 5.;
    for i in 0..8 {
        let a = turn + i as f32 * std::f32::consts::TAU / 8.;
        let alpha = 0.15 + 0.85 * (i as f32 / 7.);
        c.round(
            [x + a.cos() * 6. - 1.5, y + a.sin() * 6. - 1.5, 3., 3.],
            1.5,
            theme::SKY,
            alpha,
        );
    }
    c.busy = true;
}

fn folder_step(c: &mut Ctx, b: [f32; 4], title: &str, help: &str, path: &Path, browse: Ui) {
    let (x, y, w) = (b[0], b[1], b[2]);
    c.write(Face::Bold, 22., [x, y], 0., title, theme::INK, 1.);
    c.para(Face::Plain, 14.5, [x, y + 36.], w, help, theme::SOFT, 2);
    let ry = y + 92.;
    path_card(
        c,
        [x, ry, w, 48.],
        &crate::launcher::plain(path),
        true,
        browse.clone(),
        &format!("setup-path{title}"),
    );
    c.button(
        [x, ry + 60., 150., 34.],
        "Change...",
        Some(Icon::Folder),
        Btn::Plain,
        Some(browse),
    );
}
