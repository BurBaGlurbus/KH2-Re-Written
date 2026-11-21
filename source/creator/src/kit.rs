//! What the Creator Kit does with a mod folder, for its command
//! (`kh2create`) and its window (the game package's `creator_app`): making
//! one, adding starter recipes, checking it against the installed game,
//! packing it, and starting the game with it.
use crate::game::Game;
use crate::recipe::{self, Problem};
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};

/// The template's logo: generated art, no game picture.
const LOGO: &[u8] = include_bytes!("../../../docs/mod-template/logo.png");

/// A name as a file name: lowercase letters, digits and dashes.
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.trim().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-').to_owned();
    if out.is_empty() { "new".into() } else { out }
}

pub fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if path.exists() {
        return Err(format!("{} is already there", path.display()));
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn new(folder: &Path, name: Option<&str>) -> Result<String, String> {
    if folder.exists() && fs::read_dir(folder).is_ok_and(|mut d| d.next().is_some()) {
        return Err(format!(
            "{} is there already and not empty",
            folder.display()
        ));
    }
    let name = name.map(str::to_owned).unwrap_or_else(|| {
        folder
            .file_name()
            .map_or_else(|| "My Mod".into(), |n| n.to_string_lossy().into_owned())
    });
    let manifest = serde_json::to_string_pretty(&json!({
        "name": name,
        "author": "Your name",
        "version": "1.0",
        "description": "One or two sentences on what this mod adds.",
        "logo": "logo.png",
    }))
    .unwrap_or_default();
    write_new(&folder.join("mod.json"), (manifest + "\n").as_bytes())?;
    write_new(&folder.join("logo.png"), LOGO)?;
    write_new(
        &folder.join("CREATING.md"),
        crate::guide::CREATING.as_bytes(),
    )?;
    write_new(
        &folder.join("create/schemas/attack.schema.json"),
        recipe::ATTACK_SCHEMA.as_bytes(),
    )?;
    write_new(
        &folder.join("create/schemas/spell.schema.json"),
        recipe::SPELL_SCHEMA.as_bytes(),
    )?;
    write_new(
        &folder.join("create/attacks/example-attack.json"),
        recipe::starter_attack("Example Attack").as_bytes(),
    )?;
    Ok(format!(
        "Made {}. Read CREATING.md in it, then try: kh2create check {}",
        folder.display(),
        folder.display()
    ))
}

/// Writes a starter recipe (`text`) named `name` into the mod's folder of
/// that kind of recipe (`kind`).
pub fn add(folder: &Path, kind: &str, name: &str, text: &str) -> Result<String, String> {
    if !folder.join("mod.json").is_file() {
        return Err(format!(
            "{} is not a mod folder (no mod.json); make one with: kh2create new <folder>",
            folder.display()
        ));
    }
    let file = folder.join(kind).join(format!("{}.json", slug(name)));
    write_new(&file, text.as_bytes())?;
    Ok(format!(
        "Wrote {}. Edit it, then run: kh2create check",
        file.display()
    ))
}

/// The recipes of one kind (`kind`: their folder) in a mod folder: each
/// file's path from the folder and its text.
pub fn recipes(folder: &Path, kind: &str) -> Vec<(String, Vec<u8>)> {
    let dir = folder.join(kind);
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("json"))
        })
        .collect();
    files.sort();
    files
        .into_iter()
        .filter_map(|p| {
            let name = p.file_name()?.to_string_lossy().into_owned();
            Some((format!("{kind}/{name}"), fs::read(&p).ok()?))
        })
        .collect()
}

/// What `check` found: the creations that read, and every problem with its
/// file.
pub struct Checked {
    pub creations: Vec<String>,
    pub problems: Vec<(String, Problem)>,
    /// Whether the installed game was found to check against.
    pub against_game: Result<(), String>,
}

pub fn check(folder: &Path) -> Checked {
    let mut problems: Vec<(String, Problem)> = Vec::new();
    let whole = |problem: &str, expected: &str| Problem {
        field: String::new(),
        problem: problem.to_owned(),
        expected: expected.to_owned(),
    };
    let mod_name = match fs::read(folder.join("mod.json")) {
        Err(_) => {
            problems.push((
                "mod.json".into(),
                whole(
                    "the file is missing",
                    "a mod.json (make a mod with: kh2create new <folder>)",
                ),
            ));
            String::new()
        }
        Ok(text) => {
            let text = text.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&text).to_vec();
            match serde_json::from_slice::<serde_json::Value>(&text) {
                Ok(v) => match v
                    .get("name")
                    .and_then(|n| n.as_str())
                    .filter(|n| !n.trim().is_empty())
                {
                    Some(name) => name.trim().to_owned(),
                    None => {
                        problems.push((
                            "mod.json".into(),
                            Problem {
                                field: "name".into(),
                                problem: "is missing".into(),
                                expected: "the mod's name in quotes".into(),
                            },
                        ));
                        String::new()
                    }
                },
                Err(e) => {
                    problems.push((
                        "mod.json".into(),
                        whole(
                            &format!("the file is not valid JSON: {e}"),
                            "one { ... } block",
                        ),
                    ));
                    String::new()
                }
            }
        }
    };
    // Each recipe that reads, as a set of its own and by name.
    let mut made: Vec<(String, data::creations::Set, String, Vec<u8>)> = Vec::new();
    let stem = |file: &str| {
        file.rsplit('/')
            .next()
            .unwrap_or(file)
            .trim_end_matches(".json")
            .to_owned()
    };
    for (file, text) in recipes(folder, recipe::ATTACKS) {
        match attack_in(Some(folder), &mod_name, &stem(&file), &text) {
            Ok(creation) => {
                let name = creation.name.clone();
                let set = data::creations::Set::new(vec![creation], Vec::new());
                made.push((file, set, name, text));
            }
            Err(problem) => problems.push((file, problem)),
        }
    }
    for (file, text) in recipes(folder, recipe::SPELLS) {
        match recipe::spell(&mod_name, &stem(&file), &text) {
            Ok(creation) => {
                let name = creation.name.clone();
                let set = data::creations::Set::new(Vec::new(), vec![creation]);
                made.push((file, set, name, text));
            }
            Err(problem) => problems.push((file, problem)),
        }
    }
    // Item recipes that make new items or give made abilities: built with
    // the mod's attacks, whose abilities they may name.
    let mut item_made: Vec<(String, data::creations::ItemCreation)> = Vec::new();
    for (file, text) in recipes(folder, crate::tables::ITEMS) {
        match crate::tables::item_creation(&mod_name, &stem(&file), &text) {
            Ok(Some(creation)) => item_made.push((file, creation)),
            Ok(None) => {}
            Err(problem) => problems.push((file, problem)),
        }
    }
    let mod_attacks: Vec<data::creations::AttackCreation> = recipes(folder, recipe::ATTACKS)
        .iter()
        .filter_map(|(file, text)| recipe::attack(&mod_name, &stem(file), text).ok())
        .collect();
    // Table recipes (enemies, characters, Drives, limits, summons).
    let mut tables_made: Vec<(String, Vec<u8>)> = Vec::new();
    for kind in crate::tables::TABLE_KINDS {
        for (file, text) in recipes(folder, kind) {
            match crate::tables::table(&text) {
                Ok(_) => tables_made.push((file, text)),
                Err(problem) => problems.push((file, problem)),
            }
        }
    }
    // Against the installed game: every recipe built alone, so a problem
    // names its file.
    let against_game = match Game::find() {
        Err(why) => Err(why),
        Ok(game) => {
            let read = |path: &str| game.read(path);
            for (file, text) in &tables_made {
                if let Some(problem) = table_problem(text, Some(&read)) {
                    problems.push((file.clone(), problem));
                }
            }
            for (file, creation) in &item_made {
                let set = data::creations::Set::with_items(
                    mod_attacks.clone(),
                    Vec::new(),
                    vec![creation.clone()],
                );
                if let Some(problem) = set_problem(&set, &read) {
                    problems.push((file.clone(), problem));
                }
            }
            for (file, set, name, text) in &made {
                if let Some(problem) = built_problem(set, name, text, &read) {
                    problems.push((file.clone(), problem));
                }
            }
            Ok(())
        }
    };
    Checked {
        creations: made
            .into_iter()
            .map(|(file, _, name, _)| format!("{file}: {name}"))
            .collect(),
        problems,
        against_game,
    }
}

/// Every file of a mod folder by its path from there (hidden ones and
/// earlier packs left out).
fn walk(folder: &Path, prefix: &str, out: &mut Vec<(String, PathBuf)>) {
    let mut entries: Vec<_> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || name.to_ascii_lowercase().ends_with(".kh2mod") {
            continue;
        }
        let path = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => walk(&entry.path(), &path, out),
            Ok(kind) if kind.is_file() => out.push((path, entry.path())),
            _ => {}
        }
    }
}

pub fn pack(folder: &Path, out: Option<&Path>) -> Result<String, String> {
    if !folder.join("mod.json").is_file() {
        return Err(format!(
            "{} is not a mod folder (no mod.json)",
            folder.display()
        ));
    }
    let folder = fs::canonicalize(folder).map_err(|e| e.to_string())?;
    let name = folder
        .file_name()
        .map_or_else(|| "mod".into(), |n| n.to_string_lossy().into_owned());
    let target = out.map(Path::to_path_buf).unwrap_or_else(|| {
        folder
            .parent()
            .unwrap_or(Path::new("."))
            .join(format!("{name}.kh2mod"))
    });
    let mut files = Vec::new();
    walk(&folder, "", &mut files);
    let part = target.with_extension("kh2mod.part");
    let write = || -> std::io::Result<()> {
        let mut archive =
            data::zip_archive::Writer::new(std::io::BufWriter::new(fs::File::create(&part)?));
        for (path, file) in &files {
            archive.add(path, &fs::read(file)?)?;
        }
        archive.finish()?;
        fs::rename(&part, &target)
    };
    match write() {
        Ok(()) => Ok(format!(
            "Wrote {} ({} files). Put it in the game's mods folder.",
            target.display().to_string().trim_start_matches(r"\?\"),
            files.len()
        )),
        Err(e) => {
            let _ = fs::remove_file(&part);
            Err(format!("{}: {e}", target.display()))
        }
    }
}

/// The game's program: beside this one, under the name Cargo builds it with
/// or the launcher's product name.
pub fn game_program() -> Result<PathBuf, String> {
    let here = std::env::current_exe().map_err(|e| e.to_string())?;
    let folder = here.parent().unwrap_or(Path::new("."));
    ["KH2RW.exe", "KH2RW", "KH2RW Launcher.exe"]
        .iter()
        .map(|name| folder.join(name))
        .find(|path| path.is_file())
        .ok_or_else(|| {
            format!(
                "the game's program (KH2RW) is not beside kh2create in {}",
                folder.display()
            )
        })
}

fn copy_folder(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// Starts the game with a copy of the mod as its only mod, turned on, and
/// the abilities it creates turned on, and returns at once. `game_args` go
/// to the game as they are.
pub fn start_game(
    folder: &Path,
    game_args: &[std::ffi::OsString],
) -> Result<std::process::Child, String> {
    let program = game_program()?;
    let mods = std::env::temp_dir().join("kh2create-preview");
    let _ = fs::remove_dir_all(&mods);
    copy_folder(folder, &mods.join("mod")).map_err(|e| format!("{}: {e}", mods.display()))?;
    let mut game = std::process::Command::new(&program);
    game.args(game_args)
        .env("KH2RW_MODS_DIR", &mods)
        .env("KH2RW_EQUIP_CREATED", "1");
    if let Some(home) = program.parent() {
        game.current_dir(home);
    }
    game.spawn()
        .map_err(|e| format!("{}: {e}", program.display()))
}

/// Checks the mod, then starts the game with it (`start_game`).
/// `game_args` (after `--`) are for an unattended run; the command then
/// waits for the game.
pub fn preview(folder: &Path, game_args: &[String]) -> Result<String, String> {
    let found = check(folder);
    if let Some((file, problem)) = found.problems.first() {
        return Err(format!(
            "the mod has problems, the first in {file}: {} (run: kh2create check)",
            problem.sentence()
        ));
    }
    let args: Vec<std::ffi::OsString> = game_args.iter().map(Into::into).collect();
    let mut running = start_game(folder, &args)?;
    if game_args.is_empty() {
        return Ok(
            "The game is starting with only this mod on. Its new abilities are turned on in the test rooms; \
             in a game continued from a save, turn them on under Abilities in the menu."
                .into(),
        );
    }
    match running.wait() {
        Ok(status) if status.success() => Ok("The game ran and closed.".into()),
        Ok(status) => Err(format!("the game closed with {status}")),
        Err(e) => Err(e.to_string()),
    }
}

/// A game file's bytes by its path.
pub type Read<'a> = dyn Fn(&str) -> std::io::Result<Vec<u8>> + 'a;

/// A table recipe as written, then (with the game) made into the game's
/// table the way the game makes it: the table must take it, and it must
/// change the table's own entry rather than add one beside it.
fn table_problem(text: &[u8], read: Option<&Read>) -> Option<Problem> {
    let change = match crate::tables::table(text) {
        Ok(change) => change,
        Err(problem) => return Some(problem),
    };
    let read = read?;
    std::iter::once(change.clone())
        .chain(change.also.iter().cloned())
        .find_map(|c| one_table_problem(&c, read))
}

fn one_table_problem(change: &crate::tables::TableChange, read: &Read) -> Option<Problem> {
    let wrong = |problem: String| {
        Some(Problem {
            field: String::new(),
            problem,
            expected: "a record the installed game's table takes".into(),
        })
    };
    let old = match read(&change.file) {
        Ok(old) => old,
        Err(e) => {
            return wrong(format!(
                "the game's file {} could not be read: {e}",
                change.file
            ));
        }
    };
    let edit = crate::tables::list_edit(change, &change.name);
    let new = match data::mod_files::apply_change(&old, &edit, 1 << 20) {
        Ok(new) => new,
        Err(e) => return wrong(format!("the game's {} does not take it: {e}", change.list)),
    };
    let entries = |bytes: &[u8]| data::bar::parse_bar(bytes).map(|b| b.items.len()).ok();
    if entries(&old) != entries(&new) {
        return wrong(format!(
            "the game's file has no list {} of the kind the Studio writes",
            change.list
        ));
    }
    None
}

/// An item recipe as written, then (with the game) its record and numbers
/// made into the game's item table the way the game makes them.
fn item_problem(text: &[u8], read: Option<&Read>) -> Option<Problem> {
    let change = match crate::tables::item(text) {
        Ok(change) => change,
        Err(problem) => return Some(problem),
    };
    let creation = match crate::tables::item_creation("mod", "recipe", text) {
        Ok(creation) => creation,
        Err(problem) => return Some(problem),
    };
    if let Some(mut creation) = creation.filter(|c| c.new) {
        // Alone, an ability another recipe makes cannot be found; the whole
        // mod's check (`check`) finds it.
        if matches!(
            creation.ability,
            Some(data::creations::GivenAbility::Made(_))
        ) {
            creation.ability = None;
        }
        let read = read?;
        let set = data::creations::Set::with_items(Vec::new(), Vec::new(), vec![creation]);
        return set_problem(&set, read);
    }
    let yaml = crate::tables::item_yaml(&change)?;
    let as_table = crate::tables::TableChange {
        name: change.name.clone(),
        file: "03system.bin".into(),
        list: "item".into(),
        yaml,
        texts: Vec::new(),
        also: Vec::new(),
    };
    let read = read?;
    let old = match read(&as_table.file) {
        Ok(old) => old,
        Err(e) => {
            return Some(Problem {
                field: String::new(),
                problem: format!("the game's file {} could not be read: {e}", as_table.file),
                expected: "the installed game's files".into(),
            });
        }
    };
    let edit = crate::tables::list_edit(&as_table, &as_table.name);
    let size = |bytes: &[u8]| {
        data::bar::parse_bar(bytes)
            .map(|b| {
                b.items
                    .iter()
                    .map(|i| match &i.data {
                        data::bar::BarData::Bytes(b) => b.len(),
                        _ => 0,
                    })
                    .collect::<Vec<_>>()
            })
            .ok()
    };
    match data::mod_files::apply_change(&old, &edit, 1 << 20) {
        // Every entry keeps its size: the item's own row was changed in
        // place, nothing was added.
        Ok(new) if size(&old) == size(&new) => None,
        Ok(_) => Some(Problem {
            field: "entry".into(),
            problem: "would add a row to the game's item table instead of changing the item's own"
                .into(),
            expected: "the item's own record, as the Studio writes it".into(),
        }),
        Err(e) => Some(Problem {
            field: String::new(),
            problem: format!("the game's item table does not take it: {e}"),
            expected: "numbers the item's fields hold".into(),
        }),
    }
}

/// Why a set of creations does not build against the game's files, if it
/// does not.
fn set_problem(set: &data::creations::Set, read: &Read) -> Option<Problem> {
    for path in set.files() {
        let old = match read(&path) {
            Ok(old) => old,
            Err(_) if path.starts_with("msg/") => continue,
            Err(e) => {
                return Some(Problem {
                    field: String::new(),
                    problem: format!("the game's file {path} could not be read: {e}"),
                    expected: "the installed game's files".into(),
                });
            }
        };
        if let Err(e) = set.apply(&path, &old, read) {
            let text = e.to_string();
            let text = text.split_once(": ").map_or(text.as_str(), |(_, t)| t);
            return Some(Problem {
                field: String::new(),
                problem: text.to_owned(),
                expected: "items, abilities and numbers the installed game has".into(),
            });
        }
    }
    None
}

/// What is wrong with one recipe (`kind`: `recipe::ATTACKS`,
/// `recipe::SPELLS` or one of `tables::TABLE_KINDS`): its first mistake as
/// written, else, with the game's files (`read`), why it does not build
/// against them. A language's message file the game does not have is
/// passed over. `folder`: the mod's folder, for an attack's imported
/// animation.
pub fn recipe_problem(
    kind: &str,
    mod_name: &str,
    stem: &str,
    text: &[u8],
    folder: Option<&Path>,
    read: Option<&Read>,
) -> Option<Problem> {
    if crate::tables::TABLE_KINDS.contains(&kind) {
        return table_problem(text, read);
    }
    if kind == crate::tables::ITEMS {
        return item_problem(text, read);
    }
    let (set, name) = if kind == recipe::ATTACKS {
        match attack_in(folder, mod_name, stem, text) {
            Ok(a) => {
                let name = a.name.clone();
                (data::creations::Set::new(vec![a], Vec::new()), name)
            }
            Err(problem) => return Some(problem),
        }
    } else {
        match recipe::spell(mod_name, stem, text) {
            Ok(s) => {
                let name = s.name.clone();
                (data::creations::Set::new(Vec::new(), vec![s]), name)
            }
            Err(problem) => return Some(problem),
        }
    };
    built_problem(&set, &name, text, read?)
}

/// An attack recipe as the game reads it from a mod's folder: with the
/// animation it imports, when it imports one.
pub fn attack_in(
    folder: Option<&Path>,
    mod_name: &str,
    stem: &str,
    text: &[u8],
) -> Result<data::creations::AttackCreation, Problem> {
    let mut attack = recipe::attack(mod_name, stem, text)?;
    if let Some(folder) = folder {
        attack.clip = recipe::imported_clip(text, &|file: &str| {
            let path = folder.join(file);
            path.is_file()
                .then(|| fs::read(&path).map_err(|e| e.to_string()))
        })?;
    }
    Ok(attack)
}

/// Why a recipe's creations (`set`, named `name`) do not build against the
/// game's files, or why a part of its timeline cannot play: the part named
/// where it is known (`text`: the recipe, to find it).
pub fn built_problem(
    set: &data::creations::Set,
    name: &str,
    text: &[u8],
    read: &Read,
) -> Option<Problem> {
    let text = text.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(text);
    let value: serde_json::Value = serde_json::from_slice(text).unwrap_or_default();
    for path in set.files() {
        let old = match read(&path) {
            Ok(old) => old,
            Err(_) if path.starts_with("msg/") => continue,
            Err(e) => {
                return Some(Problem {
                    field: String::new(),
                    problem: format!("the game's file {path} could not be read: {e}"),
                    expected: "the installed game's files".into(),
                });
            }
        };
        if let Err(e) = set.apply(&path, &old, read) {
            let text = e.to_string();
            let text = text.strip_prefix(&format!("{name}: ")).unwrap_or(&text);
            return Some(game_problem(text, &value));
        }
    }
    timeline_problem(&value, read)
}

/// A building error as a problem with the part of the recipe it is about,
/// where the error says which.
fn game_problem(text: &str, recipe: &serde_json::Value) -> Problem {
    use serde_json::Value;
    let hits = recipe.get("hits").and_then(Value::as_array);
    // The hit whose `like` the error names.
    let hit_like = |wanted: &dyn Fn(&Value) -> bool| {
        hits.and_then(|h| {
            h.iter()
                .position(|hit| hit.get("like").is_some_and(wanted))
                .map(|i| format!("hits[{i}].like"))
        })
    };
    let quoted = text.split('"').nth(1).unwrap_or("").to_owned();
    let base_is = |s: &str| {
        s.split('#')
            .next()
            .is_some_and(|b| b.trim().eq_ignore_ascii_case(&quoted))
    };
    let field = if text.starts_with("the game has no attack named") {
        let named = |v: &Value| {
            v.as_str()
                .is_some_and(|s| s.trim().eq_ignore_ascii_case(&quoted))
        };
        if recipe.get("animation").is_some_and(named) {
            "animation".to_owned()
        } else if recipe.get("like").is_some_and(named) {
            "like".to_owned()
        } else {
            hit_like(&|v: &Value| v.as_str().is_some_and(base_is)).unwrap_or_default()
        }
    } else if text.starts_with("the attack \"") && text.contains("hits of its own") {
        hit_like(&|v: &Value| v.as_str().is_some_and(|s| s.contains('#') && base_is(s)))
            .unwrap_or_default()
    } else if let Some(row) = text.strip_prefix("the game has no attack row ") {
        let row: u64 = row.trim().parse().unwrap_or(u64::MAX);
        hit_like(&|v: &Value| v.as_u64() == Some(row)).unwrap_or_else(|| "hits".into())
    } else if text.starts_with("the game has no attack ") {
        "like".to_owned()
    } else if (text.starts_with("motion ") && text.contains("is empty"))
        || text.starts_with("the motion set has no motion")
        || text.starts_with("the animation ")
        || text.starts_with("the weapon has no motion")
    {
        "animation".to_owned()
    } else if text.contains("speed cannot be changed") {
        "speed".to_owned()
    } else if text.contains("more triggers than a motion holds") {
        "sounds".to_owned()
    } else if recipe
        .get("imported_animation")
        .is_some_and(Value::is_object)
    {
        // (What is left for an attack with its own animation is the
        // animation's: its joints, frames or skeleton.)
        "imported_animation".to_owned()
    } else {
        String::new()
    };
    Problem {
        field,
        problem: text.to_owned(),
        expected:
            "names or numbers the installed game has (see: kh2create list attacks, kh2create list spells)"
                .into(),
    }
}

/// A timeline part the game's files cannot play: an effect file that is
/// not the game's or has no such part, a sound past the end of its bank.
fn timeline_problem(recipe: &serde_json::Value, read: &Read) -> Option<Problem> {
    use serde_json::Value;
    let list = |key: &str| {
        recipe
            .get(key)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    for (i, e) in list("effects").iter().enumerate() {
        let Some(file) = e.get("file").and_then(Value::as_str) else {
            continue;
        };
        let parts = read(file.trim()).ok().and_then(|bytes| {
            let table = data::bar::read_bar(&bytes).ok()?;
            let entry = table
                .entries
                .iter()
                .find(|e| e.entry_type == 18 && e.size > 0)?;
            let at = entry.offset as usize;
            let pax =
                data::object_effect::read_pax(bytes.get(at..at + entry.size as usize)?).ok()?;
            Some(pax.elements.len())
        });
        match (parts, e.get("element").and_then(Value::as_u64)) {
            (None, _) => {
                return Some(Problem::new(
                    &format!("effects[{i}].file"),
                    &format!("names {file}, which is not one of the game's effect files"),
                    "an effect file of the installed game (see the Studio's Effects tab)",
                ));
            }
            (Some(count), Some(n)) if n as usize >= count => {
                return Some(Problem::new(
                    &format!("effects[{i}].element"),
                    &format!("is part {n}, but the file has {count} parts"),
                    &format!("a part from 0 to {}", count.saturating_sub(1)),
                ));
            }
            _ => {}
        }
    }
    for (i, s) in list("sounds").iter().enumerate() {
        // (A bank kept inside an object's archive is read by the Studio.)
        let Some(file) = s
            .get("file")
            .and_then(Value::as_str)
            .filter(|f| !f.contains('#'))
        else {
            continue;
        };
        let Ok(bytes) = read(file) else { continue };
        let Ok(bank) = data::scd::read(&bytes) else {
            continue;
        };
        let count = bank.sound_count();
        if let Some(n) = s.get("sound").and_then(Value::as_u64)
            && n as usize >= count
        {
            return Some(Problem::new(
                &format!("sounds[{i}].sound"),
                &format!("is sound {n}, but its bank has {count} sounds"),
                &format!("a sound from 0 to {}", count.saturating_sub(1)),
            ));
        }
    }
    None
}
