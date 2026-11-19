//! The Creator Kit's window (docs/creator-kit.md): its own program, for
//! making a mod's attacks and spells without writing the recipe files by
//! hand. It lists the mods of the game's mods folder, a mod's creations,
//! and each creation's fields with pick-lists read from the installed game;
//! every change is written to the recipe file at once and checked, as
//! written and against the game. It draws as the launcher does, with the
//! system's fonts and no game picture, and runs nothing from a mod.
//! [rewrite design: the original has no such tool]
mod pages;

use crate::launcher::paint::{self, Face, Paint, rgba};
use crate::launcher::{ACCENT, ACCENT_DEEP, GOLD, MUTED, TEXT};
use bevy::app::AppExit;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use creator::game::{AnimationInfo, AttackInfo, Game, SpellInfo};
use creator::{kit, recipe};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};
use visual::overlay::Ui2dFrame;

/// A step into a recipe's block: a key, or a place in a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seg {
    Key(&'static str),
    At(usize),
}

/// Where a row's value goes: one place in a file, or (a pick of several
/// values at once) keys laid over the file's block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Key(PathBuf, Vec<Seg>),
    Merge(PathBuf),
}

impl Target {
    fn file(&self) -> &Path {
        match self {
            Target::Key(file, _) | Target::Merge(file) => file,
        }
    }
}

/// One choice of a pick-list.
#[derive(Clone, Debug, PartialEq)]
pub struct Opt {
    pub label: String,
    pub detail: String,
    pub value: Value,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Page {
    Mods,
    Mod(PathBuf),
    Attack(PathBuf),
    Hit(PathBuf, usize),
    Spell(PathBuf),
    Pick {
        title: String,
        options: Vec<Opt>,
        target: Target,
        filter: String,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    NewMod,
    NewAttack(PathBuf),
    NewSpell(PathBuf),
    Preview(PathBuf),
    Pack(PathBuf),
    OpenFolder(PathBuf),
    AddHit(PathBuf),
    DeleteHit(PathBuf, usize),
    DeleteFile(PathBuf),
    ToggleUnlock(PathBuf),
    /// A pick-list's choice.
    Choose(Target, Value),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// A heading; the cursor passes over it.
    Head,
    Go(Page),
    Do(Act),
    /// Typed text of at most so many characters; with the flag, text that
    /// is a whole number is kept as a number.
    Text(Target, usize, bool),
    Number {
        target: Target,
        step: f64,
        range: [f64; 2],
        whole: bool,
        /// The value Left and Right start from when the file has none.
        base: f64,
        /// Delete takes the value out of the file.
        clear: bool,
        /// A list the value sits in, made with this content when missing.
        parent: Option<(Vec<Seg>, Value)>,
    },
    /// Not set, yes or no.
    Tri(Target),
    Pick {
        title: String,
        options: Vec<Opt>,
        target: Target,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub label: String,
    pub value: String,
    pub help: String,
    pub kind: Kind,
}

/// What the installed game has to build from.
#[derive(Default)]
pub struct GameData {
    pub attacks: Vec<AttackInfo>,
    pub animations: Vec<AnimationInfo>,
    pub spells: Vec<SpellInfo>,
}

/// What is being typed, and for what.
struct Typing {
    text: String,
    most: usize,
    purpose: Purpose,
}

enum Purpose {
    Field(Target, bool),
    Number(usize),
    NewMod,
    NewAttack(PathBuf),
    NewSpell(PathBuf),
}

/// A recipe for the worker to check against the game: its number (the
/// newest asked wins), kind, mod name, file stem and text.
type CheckJob = (u64, &'static str, String, String, Vec<u8>);

enum FromWorker {
    Game(Result<GameData, String>),
    Checked(u64, Option<String>),
}

#[derive(Resource)]
struct Kit {
    mods_dir: PathBuf,
    /// The pages opened, the shown one last, each with its cursor.
    pages: Vec<(Page, usize)>,
    rows: Vec<Row>,
    scroll: usize,
    typing: Option<Typing>,
    /// What the last action said.
    said: String,
    /// The game's lists, or why there are none (yet).
    game: GameData,
    game_note: String,
    to_worker: Mutex<Sender<CheckJob>>,
    from_worker: Mutex<Receiver<FromWorker>>,
    /// The shown recipe's check: its number, and the problem found.
    asked: u64,
    problem: Option<String>,
    checking: bool,
    /// A delete pressed once.
    armed: Option<PathBuf>,
    now: f32,
    repeat: Option<(i32, i32, f32)>,
    mouse: Option<Vec2>,
    paint: Option<Paint>,
    /// [Test] Keys played by themselves (`KH2RW_CREATOR_KEYS`), and when
    /// the next is due.
    script: Vec<String>,
    script_at: f32,
    shots: u32,
}

const ROW_X: f32 = 80.;
const ROW_W: f32 = 1120.;
const ROW_TOP: f32 = 104.;
const ROW_H: f32 = 34.;
const ROW_STEP: f32 = 38.;
const ROWS: usize = 11;
const VALUE_X: f32 = 470.;
const HELP_Y: f32 = 540.;

fn cursor(k: &Kit) -> usize {
    k.pages.last().map_or(0, |p| p.1)
}

fn page(k: &Kit) -> &Page {
    &k.pages.last().expect("a page is always open").0
}

/// The recipe file a page edits, and its kind.
fn recipe_of(page: &Page) -> Option<(&Path, &'static str)> {
    match page {
        Page::Attack(file) | Page::Hit(file, _) => Some((file, recipe::ATTACKS)),
        Page::Spell(file) => Some((file, recipe::SPELLS)),
        Page::Pick { target, .. } => {
            let file = target.file();
            let kind = file.parent()?.file_name()?.to_str()?;
            match kind {
                "attacks" => Some((file, recipe::ATTACKS)),
                "magic" => Some((file, recipe::SPELLS)),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Builds the shown page's rows again, keeps the cursor on a row it can
/// rest on, and asks for the shown recipe to be checked.
fn refresh(k: &mut Kit) {
    k.rows = match page(k) {
        Page::Mods => pages::mods(&k.mods_dir),
        Page::Mod(folder) => pages::one_mod(folder),
        Page::Attack(file) => pages::attack(file, &k.game),
        Page::Hit(file, index) => pages::hit(file, *index, &k.game),
        Page::Spell(file) => pages::spell(file, &k.game),
        Page::Pick {
            options,
            target,
            filter,
            ..
        } => {
            let wanted = filter.to_lowercase();
            options
                .iter()
                .filter(|o| {
                    wanted.is_empty()
                        || o.label.to_lowercase().contains(&wanted)
                        || o.detail.to_lowercase().contains(&wanted)
                })
                .map(|o| Row {
                    label: o.label.clone(),
                    value: o.detail.clone(),
                    help: String::new(),
                    kind: Kind::Do(Act::Choose(target.clone(), o.value.clone())),
                })
                .collect()
        }
    };
    let last = k.rows.len().saturating_sub(1);
    let mut at = cursor(k).min(last);
    if k.rows.get(at).is_some_and(|r| r.kind == Kind::Head) {
        at = (at..=last)
            .chain((0..at).rev())
            .find(|&i| k.rows[i].kind != Kind::Head)
            .unwrap_or(at);
    }
    if let Some(p) = k.pages.last_mut() {
        p.1 = at;
    }
    keep_visible(k);
    check(k);
}

fn keep_visible(k: &mut Kit) {
    let at = cursor(k);
    // A heading just above the cursor stays in view with it.
    let first = if at > 0 && k.rows[at - 1].kind == Kind::Head {
        at - 1
    } else {
        at
    };
    if first < k.scroll {
        k.scroll = first;
    }
    if at >= k.scroll + ROWS {
        k.scroll = at + 1 - ROWS;
    }
    k.scroll = k.scroll.min(k.rows.len().saturating_sub(ROWS));
}

/// The shown recipe as written; when that is right, the worker builds it
/// against the game.
fn check(k: &mut Kit) {
    k.asked += 1;
    k.checking = false;
    k.problem = None;
    let Some((file, kind)) = recipe_of(page(k)) else {
        return;
    };
    let text = std::fs::read(file).unwrap_or_default();
    let name = pages::mod_name(&pages::mod_of(file));
    let stem = pages::stem(file);
    let written = if kind == recipe::ATTACKS {
        recipe::attack(&name, &stem, &text).err()
    } else {
        recipe::spell(&name, &stem, &text).err()
    };
    if let Some(problem) = written {
        k.problem = Some(problem.sentence());
        return;
    }
    if let Ok(to) = k.to_worker.lock()
        && to.send((k.asked, kind, name, stem, text)).is_ok()
    {
        k.checking = true;
    }
}

/// The worker: reads the game's lists once, then checks recipes against
/// the game as they are asked for, the newest only.
fn worker(jobs: Receiver<CheckJob>, out: Sender<FromWorker>) {
    let game = match Game::find() {
        Ok(game) => game,
        Err(why) => {
            let _ = out.send(FromWorker::Game(Err(why)));
            // Recipes are still checked as written; nothing more here.
            for (asked, ..) in jobs {
                let _ = out.send(FromWorker::Checked(asked, None));
            }
            return;
        }
    };
    let character = &recipe::CHARACTERS[0];
    let lists = (|| -> std::io::Result<GameData> {
        Ok(GameData {
            attacks: creator::game::attacks(&game, character)?,
            animations: creator::game::animations(&game, character)?,
            spells: creator::game::spells(&game)?,
        })
    })();
    let _ = out.send(FromWorker::Game(lists.map_err(|e| e.to_string())));
    // The game's files, read once each.
    let files: Mutex<std::collections::HashMap<String, Vec<u8>>> = Mutex::default();
    let read = |path: &str| -> std::io::Result<Vec<u8>> {
        if let Some(bytes) = files.lock().ok().and_then(|f| f.get(path).cloned()) {
            return Ok(bytes);
        }
        let bytes = game.read(path)?;
        if let Ok(mut f) = files.lock() {
            f.insert(path.to_owned(), bytes.clone());
        }
        Ok(bytes)
    };
    while let Ok(mut job) = jobs.recv() {
        while let Ok(newer) = jobs.try_recv() {
            job = newer;
        }
        let (asked, kind, name, stem, text) = job;
        let found = kit::recipe_problem(kind, &name, &stem, &text, Some(&read));
        let _ = out.send(FromWorker::Checked(asked, found.map(|p| p.sentence())));
    }
}

/// Writes one value into a recipe file.
fn put(target: &Target, value: Option<Value>) -> Result<(), String> {
    let mut block = pages::load(target.file());
    match target {
        Target::Key(_, path) => pages::set(&mut block, path, value),
        Target::Merge(_) => {
            if let (Some(map), Some(Value::Object(new))) = (block.as_object_mut(), value) {
                for (key, value) in new {
                    map.insert(key, value);
                }
                // The numbers named belong to the spell it was like.
                map.remove("numbers");
            }
        }
    }
    pages::save(target.file(), &block)
}

fn say(k: &mut Kit, result: Result<String, String>) {
    k.said = result.unwrap_or_else(|why| format!("That did not work: {why}"));
}

/// A new recipe of `kind` named `name` in the mod, opened.
fn add_recipe(k: &mut Kit, folder: &Path, kind: &'static str, name: &str) {
    let name = name.trim();
    if name.is_empty() {
        return;
    }
    let starter = if kind == recipe::ATTACKS {
        recipe::starter_attack(name)
    } else {
        recipe::starter_spell(name)
    };
    match kit::add(folder, kind, name, &starter) {
        Ok(_) => {
            let file = folder.join(kind).join(format!("{}.json", kit::slug(name)));
            k.said = format!("Made {name}.");
            let page = if kind == recipe::ATTACKS {
                Page::Attack(file)
            } else {
                Page::Spell(file)
            };
            k.pages.push((page, 0));
        }
        Err(why) => k.said = format!("That did not work: {why}"),
    }
}

fn act(k: &mut Kit, act: Act) {
    if !matches!(&act, Act::DeleteFile(file) if k.armed.as_ref() == Some(file)) {
        k.armed = None;
    }
    match act {
        Act::NewMod => start_typing(k, "", 40, Purpose::NewMod),
        Act::NewAttack(folder) => start_typing(k, "", 24, Purpose::NewAttack(folder)),
        Act::NewSpell(folder) => start_typing(k, "", 16, Purpose::NewSpell(folder)),
        Act::Preview(folder) => {
            let result = kit::preview(&folder, &[]);
            say(k, result);
        }
        Act::Pack(folder) => {
            let result = kit::pack(&folder, None);
            say(k, result);
        }
        Act::OpenFolder(folder) => {
            let program = if cfg!(windows) {
                "explorer"
            } else {
                "xdg-open"
            };
            let opened = std::process::Command::new(program).arg(&folder).spawn();
            say(
                k,
                opened
                    .map(|_| format!("Opened {}.", folder.display()))
                    .map_err(|e| e.to_string()),
            );
        }
        Act::AddHit(file) => {
            let mut block = pages::load(&file);
            let like = block.get("like").cloned().unwrap_or(json!(0));
            let hits = block
                .as_object_mut()
                .map(|map| map.entry("hits").or_insert_with(|| json!([])));
            if let Some(Value::Array(hits)) = hits {
                if hits.len() >= 8 {
                    k.said = "An attack has at most eight hits.".into();
                    return;
                }
                let new = hits
                    .last()
                    .cloned()
                    .unwrap_or_else(|| json!({"frames": [10, 20], "like": like}));
                hits.push(new);
                let index = hits.len() - 1;
                let saved = pages::save(&file, &block);
                say(k, saved.map(|()| format!("Added hit {}.", index + 1)));
                k.pages.push((Page::Hit(file, index), 0));
            }
        }
        Act::DeleteHit(file, index) => {
            let done = put(
                &Target::Key(file, vec![Seg::Key("hits"), Seg::At(index)]),
                None,
            );
            say(k, done.map(|()| format!("Hit {} is gone.", index + 1)));
            k.pages.pop();
        }
        Act::DeleteFile(file) => {
            if k.armed.as_ref() == Some(&file) {
                let done = std::fs::remove_file(&file).map_err(|e| e.to_string());
                say(k, done.map(|()| "Deleted.".to_owned()));
                k.armed = None;
                k.pages.pop();
            } else {
                k.said = "Press it once more to delete. Anything else keeps it.".into();
                k.armed = Some(file);
            }
        }
        Act::ToggleUnlock(file) => {
            let block = pages::load(&file);
            let target = Target::Key(file, vec![Seg::Key("unlock")]);
            let new = match block.get("unlock") {
                Some(_) => None,
                None => {
                    let name = block
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or("New Ability");
                    Some(json!({"ability": name, "help": "", "ap": 1}))
                }
            };
            let done = put(&target, new);
            say(k, done.map(|()| String::new()));
        }
        Act::Choose(target, value) => {
            let done = put(&target, Some(value));
            say(k, done.map(|()| String::new()));
            k.pages.pop();
        }
    }
    refresh(k);
}

fn start_typing(k: &mut Kit, text: &str, most: usize, purpose: Purpose) {
    k.typing = Some(Typing {
        text: text.to_owned(),
        most,
        purpose,
    });
}

/// Enter, or a click, on the row under the cursor.
fn decide(k: &mut Kit) {
    let Some(row) = k.rows.get(cursor(k)).cloned() else {
        return;
    };
    match row.kind {
        Kind::Head => {}
        Kind::Go(page) => {
            k.armed = None;
            k.said.clear();
            k.pages.push((page, 0));
            k.scroll = 0;
            refresh(k);
        }
        Kind::Do(action) => act(k, action),
        Kind::Text(target, most, numbers) => {
            let now = match &target {
                Target::Key(file, path) => pages::get(&pages::load(file), path)
                    .map(|v| match v {
                        Value::String(text) => text.clone(),
                        other => other.to_string(),
                    })
                    .unwrap_or_default(),
                Target::Merge(_) => String::new(),
            };
            start_typing(k, &now, most, Purpose::Field(target, numbers));
        }
        Kind::Number { .. } => start_typing(k, "", 12, Purpose::Number(cursor(k))),
        Kind::Tri(_) => step(k, 1),
        Kind::Pick {
            title,
            options,
            target,
        } => {
            k.pages.push((
                Page::Pick {
                    title,
                    options,
                    target,
                    filter: String::new(),
                },
                0,
            ));
            k.scroll = 0;
            refresh(k);
        }
    }
}

/// A number row's value set to `wanted` (held to its range).
fn set_number(k: &mut Kit, at: usize, wanted: f64) {
    let Some(Kind::Number {
        target,
        range,
        whole,
        parent,
        ..
    }) = k.rows.get(at).map(|r| r.kind.clone())
    else {
        return;
    };
    let value = wanted.clamp(range[0], range[1]);
    let value = if whole {
        json!(value.round() as i64)
    } else {
        json!((value * 100.).round() / 100.)
    };
    let mut done = Ok(());
    if let (Some((path, content)), Target::Key(file, _)) = (parent, &target)
        && pages::get(&pages::load(file), &path).is_none()
    {
        done = put(&Target::Key(file.clone(), path), Some(content));
    }
    let done = done.and_then(|()| put(&target, Some(value)));
    say(k, done.map(|()| String::new()));
    refresh(k);
}

/// Left (-1) or Right (+1) on the row under the cursor.
fn step(k: &mut Kit, by: i32) {
    let at = cursor(k);
    match k.rows.get(at).map(|r| r.kind.clone()) {
        Some(Kind::Number {
            target, step, base, ..
        }) => {
            let now = match &target {
                Target::Key(file, path) => {
                    pages::get(&pages::load(file), path).and_then(Value::as_f64)
                }
                Target::Merge(_) => None,
            };
            set_number(k, at, now.unwrap_or(base) + step * f64::from(by));
        }
        Some(Kind::Tri(target)) => {
            let Target::Key(file, path) = &target else {
                return;
            };
            let now = pages::get(&pages::load(file), path).and_then(Value::as_bool);
            let order = [None, Some(true), Some(false)];
            let place = order.iter().position(|o| *o == now).unwrap_or(0) as i32;
            let next = order[(place + by).rem_euclid(3) as usize];
            let done = put(&target, next.map(Value::Bool));
            say(k, done.map(|()| String::new()));
            refresh(k);
        }
        _ => {}
    }
}

/// Delete on the row under the cursor: back to what the game has.
fn clear(k: &mut Kit) {
    match k.rows.get(cursor(k)).map(|r| r.kind.clone()) {
        Some(Kind::Number {
            target,
            clear: true,
            parent,
            ..
        }) => {
            // A value in a list goes with its list.
            let target = match (parent, &target) {
                (Some((path, _)), Target::Key(file, _)) => Target::Key(file.clone(), path),
                _ => target,
            };
            let done = put(&target, None);
            say(k, done.map(|()| String::new()));
            refresh(k);
        }
        Some(Kind::Tri(target)) => {
            let done = put(&target, None);
            say(k, done.map(|()| String::new()));
            refresh(k);
        }
        _ => {}
    }
}

fn back(k: &mut Kit) {
    k.armed = None;
    if k.pages.len() > 1 {
        k.pages.pop();
        k.said.clear();
        k.scroll = 0;
        refresh(k);
    }
}

fn move_cursor(k: &mut Kit, by: i32) {
    let count = k.rows.len() as i32;
    if count == 0 {
        return;
    }
    let mut at = cursor(k) as i32;
    for _ in 0..count {
        at = (at + by).clamp(0, count - 1);
        if k.rows[at as usize].kind != Kind::Head {
            if let Some(p) = k.pages.last_mut() {
                p.1 = at as usize;
            }
            break;
        }
        if at == 0 || at == count - 1 {
            break;
        }
    }
    keep_visible(k);
}

/// What was typed is done: Enter keeps it.
fn typed(k: &mut Kit) {
    let Some(typing) = k.typing.take() else {
        return;
    };
    let text = typing.text.trim().to_owned();
    match typing.purpose {
        Purpose::Field(target, numbers) => {
            let value = match text.parse::<u32>() {
                Ok(n) if numbers => json!(n),
                _ => json!(text),
            };
            let done = put(&target, Some(value));
            say(k, done.map(|()| String::new()));
        }
        Purpose::Number(at) => {
            if let Ok(value) = text.replace(',', ".").parse::<f64>() {
                set_number(k, at, value);
            } else if !text.is_empty() {
                k.said = format!("\"{text}\" is not a number.");
            }
        }
        Purpose::NewMod => {
            if !text.is_empty() {
                let folder = k.mods_dir.join(kit::slug(&text));
                let made = kit::new(&folder, Some(&text));
                let good = made.is_ok();
                say(k, made.map(|_| format!("Made the mod {text}.")));
                if good {
                    k.pages.push((Page::Mod(folder), 0));
                }
            }
        }
        Purpose::NewAttack(folder) => add_recipe(k, &folder, recipe::ATTACKS, &text),
        Purpose::NewSpell(folder) => add_recipe(k, &folder, recipe::SPELLS, &text),
    }
    k.scroll = 0;
    refresh(k);
}

/// One key of the unattended script (`KH2RW_CREATOR_KEYS`): `up`, `down`,
/// `left`, `right`, `enter`, `esc`, `del`, `type:<text>`, `shot:<file>`.
fn scripted(k: &mut Kit, key: &str, commands: &mut Commands) {
    match key.split_once(':') {
        Some(("type", text)) => {
            if let Some(t) = k.typing.as_mut() {
                t.text.push_str(text);
            } else if let Some(Page::Pick { filter, .. }) = k.pages.last_mut().map(|p| &mut p.0) {
                filter.push_str(text);
                refresh(k);
            }
        }
        Some(("shot", file)) => {
            k.shots += 1;
            commands
                .spawn(bevy::render::view::screenshot::Screenshot::primary_window())
                .observe(bevy::render::view::screenshot::save_to_disk(PathBuf::from(
                    file,
                )));
        }
        _ => match key {
            "up" => move_cursor(k, -1),
            "down" => move_cursor(k, 1),
            "left" => step(k, -1),
            "right" => step(k, 1),
            "del" => clear(k),
            "esc" if k.typing.is_some() => k.typing = None,
            "esc" => back(k),
            "enter" if k.typing.is_some() => typed(k),
            "enter" => decide(k),
            _ => {}
        },
    }
}

#[allow(clippy::too_many_arguments)]
fn update(
    mut k: ResMut<Kit>,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut key_events: MessageReader<KeyboardInput>,
    mut wheel: MessageReader<MouseWheel>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    let k = &mut *k;
    k.now += time.delta_secs().min(0.1);
    // The worker's answers.
    let answers: Vec<FromWorker> = k
        .from_worker
        .lock()
        .map(|from| from.try_iter().collect())
        .unwrap_or_default();
    for answer in answers {
        match answer {
            FromWorker::Game(Ok(lists)) => {
                k.game = lists;
                k.game_note.clear();
                refresh(k);
            }
            FromWorker::Game(Err(why)) => {
                k.game_note = format!(
                    "The game's lists are missing ({why}), so names and numbers are typed by hand."
                );
            }
            FromWorker::Checked(asked, problem) if asked == k.asked => {
                k.checking = false;
                k.problem = problem;
            }
            FromWorker::Checked(..) => {}
        }
    }
    // [Test] The script plays a key every quarter second, once the game's
    // lists are in (or known to be missing), and closes the window after.
    // The owner's own keys and mouse are left alone meanwhile.
    if !k.script.is_empty() {
        let waiting = k.game.attacks.is_empty() && k.game_note.is_empty() && k.now < 20.;
        if k.now >= k.script_at && !waiting && !k.checking {
            let key = k.script.remove(0);
            if key == "quit" {
                exit.write(AppExit::Success);
                return;
            }
            scripted(k, &key, &mut commands);
            k.script_at = k.now + 0.25;
            // After the last key the window stays a moment (a picture asked
            // for is written), then closes.
            if k.script.is_empty() {
                k.script_at = k.now + 1.5;
                k.script.push("quit".into());
            }
        }
        return;
    }
    let typed_chars: Vec<char> = key_events
        .read()
        .filter(|e| e.state == ButtonState::Pressed)
        .filter_map(|e| match &e.logical_key {
            Key::Character(text) => Some(text.chars().collect::<Vec<_>>()),
            Key::Space => Some(vec![' ']),
            _ => None,
        })
        .flatten()
        .filter(|c| !c.is_control())
        .collect();
    let enter = keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]);
    // Typing takes the keyboard.
    if let Some(typing) = k.typing.as_mut() {
        for c in typed_chars {
            if typing.text.chars().count() < typing.most {
                typing.text.push(c);
            }
        }
        if keys.just_pressed(KeyCode::Backspace) {
            typing.text.pop();
        }
        if keys.just_pressed(KeyCode::Escape) {
            k.typing = None;
        } else if enter {
            typed(k);
        }
        return;
    }
    // A pick-list narrows as its name is typed.
    if let Some(Page::Pick { filter, .. }) = k.pages.last_mut().map(|p| &mut p.0) {
        let before = filter.len();
        filter.extend(typed_chars.iter().filter(|c| **c != ' ' || before > 0));
        if keys.just_pressed(KeyCode::Backspace) && !filter.is_empty() {
            filter.pop();
        }
        if filter.len() != before {
            if let Some(p) = k.pages.last_mut() {
                p.1 = 0;
            }
            k.scroll = 0;
            refresh(k);
            return;
        }
    }
    // Up and Down, Left and Right: once, then repeating while held.
    let held = (
        keys.pressed(KeyCode::ArrowDown) as i32 - keys.pressed(KeyCode::ArrowUp) as i32,
        keys.pressed(KeyCode::ArrowRight) as i32 - keys.pressed(KeyCode::ArrowLeft) as i32,
    );
    let moved = match (held, k.repeat) {
        ((0, 0), _) => {
            k.repeat = None;
            (0, 0)
        }
        (h, Some((y, x, at))) if (y, x) == h => {
            if k.now >= at {
                k.repeat = Some((y, x, k.now + 0.06));
                h
            } else {
                (0, 0)
            }
        }
        (h, _) => {
            k.repeat = Some((h.0, h.1, k.now + 0.35));
            h
        }
    };
    let mut lines = 0.;
    for w in wheel.read() {
        lines += match w.unit {
            MouseScrollUnit::Line => w.y,
            MouseScrollUnit::Pixel => w.y / 40.,
        };
    }
    let page_keys =
        keys.just_pressed(KeyCode::PageDown) as i32 - keys.just_pressed(KeyCode::PageUp) as i32;
    let by = moved.0 + page_keys * ROWS as i32
        - if lines > 0. {
            1
        } else if lines < 0. {
            -1
        } else {
            0
        };
    if by != 0 {
        for _ in 0..by.abs() {
            move_cursor(k, by.signum());
        }
    }
    if moved.1 != 0 {
        step(k, moved.1);
    }
    // The mouse: moving it picks the row under it, a click decides, the
    // right button goes back.
    let mut clicked = false;
    if let Ok(window) = windows.single() {
        let pos = window.physical_cursor_position();
        let moved_mouse = k.mouse.is_some() && pos.is_some() && pos != k.mouse;
        k.mouse = pos;
        if let Some(pos) = pos
            && let Some(picture) = visual::overlay::picture_rect(window.physical_size())
        {
            let at = pos - picture.min.as_vec2();
            let size = picture.size().as_vec2();
            let (x, y) = (at.x * paint::W / size.x, at.y * paint::H / size.y);
            let row = ((y - ROW_TOP) / ROW_STEP).floor();
            let over = ((ROW_X..=ROW_X + ROW_W).contains(&x) && (0. ..ROWS as f32).contains(&row))
                .then(|| k.scroll + row as usize)
                .filter(|&i| k.rows.get(i).is_some_and(|r| r.kind != Kind::Head));
            if let Some(i) = over {
                if (moved_mouse || mouse.just_pressed(MouseButton::Left))
                    && let Some(p) = k.pages.last_mut()
                {
                    p.1 = i;
                }
                clicked = mouse.just_pressed(MouseButton::Left);
            }
        }
    }
    if keys.just_pressed(KeyCode::Delete) {
        clear(k);
    }
    if keys.just_pressed(KeyCode::Escape) || mouse.just_pressed(MouseButton::Right) {
        back(k);
    } else if enter || clicked {
        decide(k);
    }
}

fn draw(mut k: ResMut<Kit>, mut frame: ResMut<Ui2dFrame>, mut images: ResMut<Assets<Image>>) {
    let k = &mut *k;
    if k.paint.is_none() {
        match Paint::new(&mut images, &mut frame) {
            Ok(p) => k.paint = Some(p),
            Err(e) => {
                eprintln!("Creator Kit drawing unavailable: {e}");
                return;
            }
        }
    }
    let mut paint = k.paint.take().expect("paint");
    let (p, f) = (&mut paint, &mut *frame);
    let (top, bottom) = (rgba(0x0b0f1a, 1.), rgba(0x05070c, 1.));
    p.rect(
        f,
        [0., 0., paint::W, paint::H],
        [top, top, bottom, bottom],
        false,
    );
    // The heading: where this page is.
    let heading = match page(k) {
        Page::Mods => "CREATOR KIT".to_owned(),
        Page::Mod(folder) => pages::mod_name(folder).to_uppercase(),
        Page::Attack(file) => format!("ATTACK: {}", pages::title(file).to_uppercase()),
        Page::Hit(file, index) => format!(
            "ATTACK: {} - HIT {}",
            pages::title(file).to_uppercase(),
            index + 1
        ),
        Page::Spell(file) => format!("SPELL: {}", pages::title(file).to_uppercase()),
        Page::Pick { title, filter, .. } if filter.is_empty() => {
            format!("{title} - type to search")
        }
        Page::Pick { title, filter, .. } => format!("{title} - \"{filter}\""),
    };
    let heading = p.fit(Face::Heading, 24., &heading, 1000.);
    let wide = (p.measure(Face::Heading, 24., &heading) + 150.).max(420.);
    p.plate(
        f,
        [0., 34., wide, 40.],
        8.,
        0.,
        [rgba(ACCENT_DEEP, 1.); 4],
        false,
    );
    p.text(
        f,
        Face::Heading,
        24.,
        [ROW_X, 40.],
        0.,
        &heading,
        [rgba(TEXT, 1.); 2],
        0.,
    );
    // The rows.
    let at = cursor(k);
    for (shown, i) in (k.scroll..(k.scroll + ROWS).min(k.rows.len())).enumerate() {
        let row = &k.rows[i];
        let y = ROW_TOP + shown as f32 * ROW_STEP;
        if row.kind == Kind::Head {
            p.text(
                f,
                Face::Body,
                15.,
                [ROW_X + 4., y + 14.],
                0.,
                &row.label,
                [rgba(MUTED, 1.); 2],
                0.,
            );
            continue;
        }
        let on = i == at;
        if on {
            p.plate(
                f,
                [ROW_X, y, ROW_W, ROW_H],
                6.,
                0.,
                [rgba(ACCENT, 1.); 4],
                false,
            );
            p.plate(
                f,
                [ROW_X + 2., y + 2., ROW_W - 4., ROW_H - 4.],
                5.,
                0.,
                [rgba(ACCENT_DEEP, 1.); 4],
                false,
            );
        }
        let ink = if on { TEXT } else { 0xe8e2d0 };
        let label = p.fit(Face::Body, 19., &row.label, VALUE_X - ROW_X - 40.);
        p.text(
            f,
            Face::Body,
            19.,
            [ROW_X + 22., y + 4.],
            0.,
            &label,
            [rgba(ink, 1.); 2],
            0.,
        );
        // The value, or what is being typed into this row.
        let typing = k.typing.as_ref().filter(|_| on);
        let value = match typing {
            Some(t) => format!(
                "{}{}",
                t.text,
                if (k.now * 2.) as i32 % 2 == 0 {
                    "_"
                } else {
                    " "
                }
            ),
            None => row.value.clone(),
        };
        let value = p.fit(Face::Body, 19., &value, ROW_X + ROW_W - VALUE_X - 20.);
        p.text(
            f,
            Face::Body,
            19.,
            [VALUE_X, y + 4.],
            0.,
            &value,
            [rgba(if typing.is_some() || on { GOLD } else { MUTED }, 1.); 2],
            0.,
        );
    }
    if k.scroll > 0 {
        p.text(
            f,
            Face::Body,
            15.,
            [ROW_X + ROW_W, ROW_TOP - 20.],
            1.,
            "more above",
            [rgba(MUTED, 1.); 2],
            0.,
        );
    }
    if k.scroll + ROWS < k.rows.len() {
        p.text(
            f,
            Face::Body,
            15.,
            [ROW_X + ROW_W, ROW_TOP + ROWS as f32 * ROW_STEP],
            1.,
            "more below",
            [rgba(MUTED, 1.); 2],
            0.,
        );
    }
    // Below the rows: the row's help, the recipe's check, what was said.
    let mut y = HELP_Y;
    let help = k.rows.get(at).map_or("", |r| r.help.as_str());
    for line in crate::launcher::wrap(p, Face::Body, 17., help, ROW_W)
        .into_iter()
        .take(2)
    {
        p.text(
            f,
            Face::Body,
            17.,
            [ROW_X, y],
            0.,
            &line,
            [rgba(0xe8e2d0, 1.); 2],
            0.,
        );
        y += 23.;
    }
    y = HELP_Y + 54.;
    if recipe_of(page(k)).is_some() && !matches!(page(k), Page::Pick { .. }) {
        let (line, ink) = match (&k.problem, k.checking) {
            (Some(problem), _) => (format!("Mistake: {problem}"), 0xf0a070),
            (None, true) => ("Checking against the game...".to_owned(), MUTED),
            (None, false) if k.game.attacks.is_empty() => (
                "Reads right. Not checked against the game.".to_owned(),
                MUTED,
            ),
            (None, false) => ("Good: the game takes it.".to_owned(), 0x8fd08f),
        };
        for line in crate::launcher::wrap(p, Face::Body, 17., &line, ROW_W)
            .into_iter()
            .take(2)
        {
            p.text(
                f,
                Face::Body,
                17.,
                [ROW_X, y],
                0.,
                &line,
                [rgba(ink, 1.); 2],
                0.,
            );
            y += 23.;
        }
    }
    let said = if k.said.is_empty() {
        k.game_note.clone()
    } else {
        k.said.clone()
    };
    if let Some(line) = crate::launcher::wrap(p, Face::Body, 17., &said, ROW_W).first() {
        p.text(
            f,
            Face::Body,
            17.,
            [ROW_X, 650.],
            0.,
            line,
            [rgba(GOLD, 1.); 2],
            0.,
        );
    }
    let hints = if k.typing.is_some() {
        "Type, then Enter to keep it  |  Esc to leave it as it was"
    } else {
        match page(k) {
            Page::Pick { .. } => {
                "Up / Down or the mouse to choose  |  Enter to take it  |  Esc to go back"
            }
            Page::Mods => "Up / Down or the mouse to choose  |  Enter to open",
            _ => {
                "Up / Down to choose  |  Enter to open or type  |  Left / Right to change  |  Delete: as the game has it  |  Esc to go back"
            }
        }
    };
    p.text(
        f,
        Face::Body,
        15.,
        [ROW_X, 688.],
        0.,
        hints,
        [rgba(MUTED, 1.); 2],
        0.,
    );
    p.flush(&mut images, f);
    k.paint = Some(paint);
}

/// The window's close button ends the program.
fn close(
    mut closed: MessageReader<bevy::window::WindowCloseRequested>,
    mut exit: MessageWriter<AppExit>,
) {
    if closed.read().count() > 0 {
        exit.write(AppExit::Success);
    }
}

fn part() -> crate::host::Part {
    let mods_dir = crate::mods::mods_dir();
    let _ = std::fs::create_dir_all(&mods_dir);
    let (to_worker, jobs) = channel();
    let (answers, from_worker) = channel();
    std::thread::Builder::new()
        .name("creator kit".into())
        .spawn(move || worker(jobs, answers))
        .expect("the creator kit's worker thread");
    let script: Vec<String> = std::env::var("KH2RW_CREATOR_KEYS")
        .map(|keys| keys.split(',').map(str::to_owned).collect())
        .unwrap_or_default();
    let mut kit = Kit {
        mods_dir,
        pages: vec![(Page::Mods, 0)],
        rows: Vec::new(),
        scroll: 0,
        typing: None,
        said: String::new(),
        game: GameData::default(),
        game_note: String::new(),
        to_worker: Mutex::new(to_worker),
        from_worker: Mutex::new(from_worker),
        asked: 0,
        problem: None,
        checking: false,
        armed: None,
        now: 0.,
        repeat: None,
        mouse: None,
        paint: None,
        script,
        script_at: 1.,
        shots: 0,
    };
    refresh(&mut kit);
    crate::host::Part::new(
        format!(
            "Kingdom Hearts II Re:Written Creator Kit {}",
            env!("CARGO_PKG_VERSION")
        ),
        move |app| {
            app.insert_resource(kit)
                .insert_resource(ClearColor(Color::BLACK))
                .insert_resource(visual::frame_limit::FrameLimit::new(
                    visual::frame_limit::ORIGINAL_FPS,
                ))
                .add_systems(Update, ((update, draw).chain(), close));
        },
    )
}

fn no_other_part(request: crate::host::Request) -> crate::host::Prepared {
    Err(format!(
        "{} is not a part of the Creator Kit",
        request.program
    ))
}

/// The Creator Kit's window. With `KH2RW_CREATOR_KEYS` it plays those keys
/// by itself behind the owner's windows and closes.
pub fn main() -> std::process::ExitCode {
    let unattended = std::env::var_os("KH2RW_CREATOR_KEYS").is_some();
    crate::host::exit_code(crate::host::run_prepared(
        part(),
        "creator",
        crate::host::Boot {
            visible: true,
            unattended,
            prepare: no_other_part,
        },
        |_| {},
    ))
}
