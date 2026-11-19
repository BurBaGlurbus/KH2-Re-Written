//! The first run, three steps with one decision each: find the game
//! (Steam installs found by themselves, or Browse), check its files are the
//! original ones (the launcher's own check; the Workshop never writes
//! them), and pick a start: a first mod from a template, or the Library.
use super::theme::{self, Btn, Ctx, Icon};
use super::{Kit, Place, Setup, Ui};
use crate::launcher::install;
use crate::launcher::paint::{self, Face};
use std::path::PathBuf;
use std::sync::atomic::Ordering;

pub fn start() -> Setup {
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

/// Step 2: the launcher's check of the chosen folder, in the background.
pub fn check(k: &mut Kit) {
    let Some(folder) = k.setup.chosen.clone() else {
        return;
    };
    let dir = install::data_dir();
    let hint = install::load_settings(&dir).manifest;
    k.setup.result = None;
    k.setup.job = Some(crate::launcher::start_check(folder, dir, hint));
}

pub fn tick(k: &mut Kit) {
    let Some(job) = &k.setup.job else {
        return;
    };
    let done = job.done.lock().ok().and_then(|mut d| d.take());
    if let Some(result) = done {
        k.setup.job = None;
        k.setup.result = Some(match result {
            Ok(bound) => {
                // The launcher keeps the folder it checked, as it does for
                // its own check.
                let dir = install::data_dir();
                let mut settings = install::load_settings(&dir);
                settings.game_folder = Some(bound.folder.clone());
                settings.manifest = Some(bound.manifest.clone());
                let _ = install::save_settings(&dir, &settings);
                Ok(bound
                    .build_id
                    .map_or_else(|| bound.identity.clone(), |b| format!("Steam build {b}")))
            }
            Err(why) => Err(why),
        });
    }
}

pub fn finish(k: &mut Kit) {
    k.store.first_run_done = true;
    let _ = k.store.save(&k.state_dir);
    k.place = Place::Home;
}

pub fn draw(k: &Kit, c: &mut Ctx) {
    let r = [(paint::W - 760.) / 2., 92., 760., 520.];
    c.floating(r);
    c.write(
        Face::Bold,
        13.,
        [r[0] + 32., r[1] + 26.],
        0.,
        "MYTHRIL WORKSHOP · FIRST SETUP",
        theme::SKY,
        1.,
    );
    // The three steps.
    let names = ["Find your game", "Check it's clean", "Pick a start"];
    for (i, name) in names.iter().enumerate() {
        let x = r[0] + 32. + i as f32 * 236.;
        let now = k.setup.step as usize;
        let (fill, ink) = if i < now {
            (theme::GOOD, theme::BG)
        } else if i == now {
            (theme::SKY, theme::BG)
        } else {
            (theme::LINE, theme::SOFT)
        };
        c.round([x, r[1] + 58., 26., 26.], 13., fill, 1.);
        if i < now {
            c.icon(Icon::Check, [x + 13., r[1] + 71.], 12., ink, 1.);
        } else {
            c.write(
                Face::Bold,
                13.,
                [x + 13., r[1] + 62.],
                0.5,
                &format!("{}", i + 1),
                ink,
                1.,
            );
        }
        c.write(
            Face::Body,
            14.,
            [x + 36., r[1] + 62.],
            0.,
            name,
            if i == now { theme::INK } else { theme::SOFT },
            1.,
        );
        if i < 2 {
            c.fill([x + 180., r[1] + 71., 40., 1.], theme::LINE, 1.);
        }
    }
    let y = r[1] + 116.;
    let x = r[0] + 32.;
    let w = r[2] - 64.;
    match k.setup.step {
        0 => {
            c.write(
                Face::Bold,
                22.,
                [x, y],
                0.,
                "Where is the game?",
                theme::INK,
                1.,
            );
            c.para(Face::Plain, 14.5, [x, y + 36.], w, "The Workshop builds mods for Kingdom Hearts II Final Mix from KINGDOM HEARTS HD 1.5+2.5 ReMIX on Steam. It looked for it by itself.", theme::SOFT, 2);
            let mut ry = y + 96.;
            if k.setup.found.is_empty() {
                c.icon(Icon::Warn, [x + 10., ry + 14.], 14., theme::WARN, 1.);
                c.write(
                    Face::Plain,
                    14.5,
                    [x + 28., ry + 4.],
                    0.,
                    "Not found on its own. Choose its folder with Browse.",
                    theme::WARN,
                    1.,
                );
                ry += 44.;
            }
            for (i, folder) in k.setup.found.iter().enumerate().take(4) {
                let rr = [x, ry, w, 44.];
                let on = k.setup.chosen.as_ref() == Some(folder);
                let (hot, _) = c.hit(rr, Ui::SetupUse(i), 9.);
                c.round(
                    rr,
                    9.,
                    if on { theme::SKY } else { theme::LINE },
                    if on { 0.8 } else { 1. },
                );
                c.round(
                    super::theme::grow(rr, -1.),
                    8.,
                    if on {
                        theme::SELECT
                    } else if hot {
                        theme::RAISED
                    } else {
                        theme::PANEL
                    },
                    1.,
                );
                c.icon(
                    if on { Icon::Check } else { Icon::Folder },
                    [rr[0] + 22., rr[1] + 22.],
                    14.,
                    if on { theme::GOOD } else { theme::SOFT },
                    1.,
                );
                let words = c.fit(
                    Face::Plain,
                    14.,
                    &crate::launcher::plain(folder),
                    rr[2] - 60.,
                );
                c.write(
                    Face::Plain,
                    14.,
                    [rr[0] + 44., rr[1] + 12.],
                    0.,
                    &words,
                    theme::INK,
                    1.,
                );
                ry += 52.;
            }
            c.button(
                [x, ry + 6., 130., 36.],
                "Browse...",
                Some(Icon::Folder),
                Btn::Plain,
                Some(Ui::SetupBrowse),
            );
            let by = r[1] + r[3] - 64.;
            c.button(
                [r[0] + r[2] - 162., by, 130., 40.],
                "Next",
                Some(Icon::Right),
                Btn::Gold,
                k.setup.chosen.is_some().then_some(Ui::SetupNext),
            );
        }
        1 => {
            c.write(
                Face::Bold,
                22.,
                [x, y],
                0.,
                "Is it the original game?",
                theme::INK,
                1.,
            );
            c.para(Face::Plain, 14.5, [x, y + 36.], w, "A quick check reads the game's files and compares them with the build this program knows. The Workshop never writes to them: mods are read in their place, and only while they are on.", theme::SOFT, 3);
            let ry = y + 120.;
            match (&k.setup.job, &k.setup.result) {
                (Some(job), _) => {
                    let total = job.total.load(Ordering::Relaxed).max(1);
                    let done = job.progress.load(Ordering::Relaxed).min(total);
                    let scanning = job.scanning.load(Ordering::Relaxed);
                    c.write(
                        Face::Body,
                        15.,
                        [x, ry],
                        0.,
                        if scanning {
                            "Reading every file once (a minute or two the first time)..."
                        } else {
                            "Checking..."
                        },
                        theme::INK,
                        1.,
                    );
                    // A bar only once there is something long to show.
                    if scanning {
                        let bar = [x, ry + 32., w, 10.];
                        c.round(bar, 5., theme::LINE, 1.);
                        c.round(
                            [
                                bar[0],
                                bar[1],
                                (bar[2] * done as f32 / total as f32).max(10.),
                                bar[3],
                            ],
                            5.,
                            theme::SKY,
                            1.,
                        );
                    }
                }
                (None, Some(Ok(build))) => {
                    c.icon(Icon::Check, [x + 12., ry + 12.], 18., theme::GOOD, 1.);
                    c.write(
                        Face::Bold,
                        16.,
                        [x + 32., ry],
                        0.,
                        "The game's files are the original ones.",
                        theme::GOOD,
                        1.,
                    );
                    c.write(
                        Face::Plain,
                        14.,
                        [x + 32., ry + 26.],
                        0.,
                        build,
                        theme::SOFT,
                        1.,
                    );
                }
                (None, Some(Err(why))) => {
                    c.icon(Icon::Warn, [x + 12., ry + 12.], 18., theme::WARN, 1.);
                    c.write(
                        Face::Bold,
                        16.,
                        [x + 32., ry],
                        0.,
                        "The check did not pass.",
                        theme::WARN,
                        1.,
                    );
                    c.para(
                        Face::Plain,
                        14.,
                        [x + 32., ry + 26.],
                        w - 40.,
                        why,
                        theme::SOFT,
                        3,
                    );
                    c.button(
                        [x + 32., ry + 90., 130., 34.],
                        "Try again",
                        Some(Icon::Restore),
                        Btn::Plain,
                        Some(Ui::SetupCheck),
                    );
                }
                (None, None) => {
                    c.button(
                        [x, ry, 180., 40.],
                        "Check the files",
                        Some(Icon::Shield),
                        Btn::Gold,
                        Some(Ui::SetupCheck),
                    );
                }
            }
            let by = r[1] + r[3] - 64.;
            c.button(
                [x, by, 100., 40.],
                "Back",
                None,
                Btn::Quiet,
                Some(Ui::SetupBack),
            );
            let passed = matches!(k.setup.result, Some(Ok(_)));
            if !passed && k.setup.job.is_none() && k.setup.result.is_some() {
                c.button(
                    [r[0] + r[2] - 332., by, 160., 40.],
                    "Go on without it",
                    None,
                    Btn::Quiet,
                    Some(Ui::SetupNext),
                );
            }
            c.button(
                [r[0] + r[2] - 162., by, 130., 40.],
                "Next",
                Some(Icon::Right),
                Btn::Gold,
                passed.then_some(Ui::SetupNext),
            );
        }
        _ => {
            c.write(
                Face::Bold,
                22.,
                [x, y],
                0.,
                "What would you like to do first?",
                theme::INK,
                1.,
            );
            let cards = [
                (
                    Icon::Star,
                    "Make my first mod",
                    "Opens a template: a new attack you can change and play in a test room.",
                    Ui::SetupFirstMod,
                ),
                (
                    Icon::Library,
                    "Manage mods I already have",
                    "Opens the Library: turn mods on and off, order them, settle conflicts.",
                    Ui::SetupLibrary,
                ),
            ];
            for (i, (icon, title, line, act)) in cards.into_iter().enumerate() {
                let rr = [x + i as f32 * (w / 2. + 8.), y + 56., w / 2. - 8., 200.];
                let (hot, focused) = c.hit(rr, act, theme::CORNER);
                let lift = c.ease(&format!("start{i}"), if hot || focused { 1. } else { 0. });
                let rr = [rr[0], rr[1] - lift * 3., rr[2], rr[3]];
                c.panel(rr, theme::mix(theme::PANEL, theme::RAISED, lift));
                c.icon(
                    icon,
                    [rr[0] + 40., rr[1] + 44.],
                    30.,
                    if i == 0 { theme::GOLD } else { theme::SKY },
                    1.,
                );
                c.write(
                    Face::Bold,
                    18.,
                    [rr[0] + 24., rr[1] + 84.],
                    0.,
                    title,
                    theme::INK,
                    1.,
                );
                c.para(
                    Face::Plain,
                    14.,
                    [rr[0] + 24., rr[1] + 116.],
                    rr[2] - 48.,
                    line,
                    theme::SOFT,
                    3,
                );
            }
            let by = r[1] + r[3] - 64.;
            c.button(
                [x, by, 100., 40.],
                "Back",
                None,
                Btn::Quiet,
                Some(Ui::SetupBack),
            );
        }
    }
    c.write(Face::Plain, 12., [paint::W / 2., r[1] + r[3] + 18.], 0.5, "Mythril Workshop (working title) · an unofficial fan project, not affiliated with Square Enix or Disney", theme::FAINT, 1.);
}
