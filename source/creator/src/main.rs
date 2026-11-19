//! `kh2create`: the Creator Kit's command (docs/creator-kit.md). It makes
//! mod folders and recipes, checks them (against the installed game when
//! it can find it), lists what the game has to build from, and packs a mod
//! into a `.kh2mod`. It has no window and runs nothing from a mod.
use creator::game::{self, Game};
use creator::recipe::{self, Problem};
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const HELP: &str = "kh2create - make things for Kingdom Hearts II Re:Written

  kh2create new <folder> [--name <mod name>]   make a new mod folder with an example and a guide
  kh2create add attack <name> [folder]         add a starter attack recipe
  kh2create add spell <name> [folder]          add a starter spell recipe
  kh2create check [folder] [--json]            check every recipe; exit code 1 when something is wrong
  kh2create list attacks [--json]              list the game's existing attacks to build from
  kh2create list animations [--json]           list the animations an attack can play
  kh2create list abilities [--json]            list the game's abilities
  kh2create list spells [--json]               list the game's spells and the numbers a new one can change
  kh2create preview [folder]                   start the game with only this mod on and its new abilities turned on
  kh2create pack [folder] [--out <file>]       write the mod as one .kh2mod file

The folder defaults to the current one. The manual is CREATING.md in every mod `new` makes.";

/// The template's logo: generated art, no game picture.
const LOGO: &[u8] = include_bytes!("../../../docs/mod-template/logo.png");

/// A name as a file name: lowercase letters, digits and dashes.
fn slug(name: &str) -> String {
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

fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if path.exists() {
        return Err(format!("{} is already there", path.display()));
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

fn new(folder: &Path, name: Option<&str>) -> Result<String, String> {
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
        creator::guide::CREATING.as_bytes(),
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
fn add(folder: &Path, kind: &str, name: &str, text: &str) -> Result<String, String> {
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
fn recipes(folder: &Path, kind: &str) -> Vec<(String, Vec<u8>)> {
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
struct Checked {
    creations: Vec<String>,
    problems: Vec<(String, Problem)>,
    /// Whether the installed game was found to check against.
    against_game: Result<(), String>,
}

fn check(folder: &Path) -> Checked {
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
    let mut made: Vec<(String, data::creations::Set, String)> = Vec::new();
    let stem = |file: &str| {
        file.rsplit('/')
            .next()
            .unwrap_or(file)
            .trim_end_matches(".json")
            .to_owned()
    };
    for (file, text) in recipes(folder, recipe::ATTACKS) {
        match recipe::attack(&mod_name, &stem(&file), &text) {
            Ok(creation) => {
                let name = creation.name.clone();
                let set = data::creations::Set::new(vec![creation], Vec::new());
                made.push((file, set, name));
            }
            Err(problem) => problems.push((file, problem)),
        }
    }
    for (file, text) in recipes(folder, recipe::SPELLS) {
        match recipe::spell(&mod_name, &stem(&file), &text) {
            Ok(creation) => {
                let name = creation.name.clone();
                let set = data::creations::Set::new(Vec::new(), vec![creation]);
                made.push((file, set, name));
            }
            Err(problem) => problems.push((file, problem)),
        }
    }
    // Against the installed game: every recipe built alone, so a problem
    // names its file.
    let against_game = match Game::find() {
        Err(why) => Err(why),
        Ok(game) => {
            for (file, set, name) in &made {
                let read = |path: &str| game.read(path);
                for path in set.files() {
                    // (A language the installed game does not have.)
                    if path.starts_with("msg/") && read(&path).is_err() {
                        continue;
                    }
                    let built = read(&path).and_then(|old| set.apply(&path, &old, &read));
                    if let Err(e) = built {
                        let text = e.to_string();
                        let text = text.strip_prefix(&format!("{name}: ")).unwrap_or(&text);
                        problems.push((
                            file.clone(),
                            Problem {
                                field: String::new(),
                                problem: text.to_owned(),
                                expected:
                                    "numbers the installed game has (see: kh2create list attacks, kh2create list spells)"
                                        .into(),
                            },
                        ));
                        break;
                    }
                }
            }
            Ok(())
        }
    };
    Checked {
        creations: made
            .into_iter()
            .map(|(file, _, name)| format!("{file}: {name}"))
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

fn pack(folder: &Path, out: Option<&Path>) -> Result<String, String> {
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
            target.display(),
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
fn game_program() -> Result<PathBuf, String> {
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
/// the abilities it creates turned on. `game_args` (after `--`) go to the
/// game as they are, for an unattended run; the command then waits for it.
fn preview(folder: &Path, game_args: &[String]) -> Result<String, String> {
    let found = check(folder);
    if let Some((file, problem)) = found.problems.first() {
        return Err(format!(
            "the mod has problems, the first in {file}: {} (run: kh2create check)",
            problem.sentence()
        ));
    }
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
    let mut running = game
        .spawn()
        .map_err(|e| format!("{}: {e}", program.display()))?;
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

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    // Everything after `--` is the game's own.
    let game_args = match args.iter().position(|a| a == "--") {
        Some(at) => args.split_off(at).split_off(1),
        None => Vec::new(),
    };
    let as_json = args.iter().any(|a| a == "--json");
    args.retain(|a| a != "--json");
    let mut option = |name: &str| -> Option<String> {
        let at = args.iter().position(|a| a == name)?;
        let value = args.get(at + 1).cloned();
        args.drain(at..(at + 2).min(args.len()));
        value
    };
    let (name, out) = (option("--name"), option("--out"));
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let folder = |at: usize| PathBuf::from(words.get(at).copied().unwrap_or("."));
    let said = match words.as_slice() {
        ["new", path] => new(Path::new(path), name.as_deref()),
        ["add", "attack", attack, ..] => add(
            &folder(3),
            recipe::ATTACKS,
            attack,
            &recipe::starter_attack(attack),
        ),
        ["add", "spell", spell, ..] => add(
            &folder(3),
            recipe::SPELLS,
            spell,
            &recipe::starter_spell(spell),
        ),
        ["list", "animations"] => match Game::find()
            .and_then(|g| game::animations(&g, &recipe::CHARACTERS[0]).map_err(|e| e.to_string()))
        {
            Ok(list) => {
                if as_json {
                    println!(
                        "{}",
                        json!({"character": "sora", "animations": list.iter().map(game::AnimationInfo::json).collect::<Vec<_>>()})
                    );
                } else {
                    println!(
                        "Sora's animations an attack can play (lengths in sixtieths of a second):"
                    );
                    for a in &list {
                        println!("{}", a.line());
                    }
                }
                return ExitCode::SUCCESS;
            }
            Err(e) => Err(e),
        },
        ["list", "spells"] => {
            match Game::find().and_then(|g| game::spells(&g).map_err(|e| e.to_string())) {
                Ok(list) => {
                    if as_json {
                        println!(
                            "{}",
                            json!({"spells": list.iter().map(game::SpellInfo::json).collect::<Vec<_>>()})
                        );
                    } else {
                        println!("The game's spells a new one can be like:");
                        for s in &list {
                            println!("{}", s.lines());
                        }
                    }
                    return ExitCode::SUCCESS;
                }
                Err(e) => Err(e),
            }
        }
        ["pack", ..] => pack(&folder(1), out.as_deref().map(Path::new)),
        ["preview", ..] => preview(&folder(1), &game_args),
        ["check", ..] => {
            let found = check(&folder(1));
            let good = found.problems.is_empty();
            if as_json {
                println!(
                    "{}",
                    json!({
                        "ok": good,
                        "creations": found.creations,
                        "checked_against_game": found.against_game.is_ok(),
                        "game_note": found.against_game.as_ref().err(),
                        "problems": found.problems.iter().map(|(file, p)| {
                            let mut v = p.json();
                            v["file"] = json!(file);
                            v
                        }).collect::<Vec<_>>(),
                    })
                );
            } else {
                for c in &found.creations {
                    println!("read  {c}");
                }
                for (file, p) in &found.problems {
                    println!("WRONG {file}: {}", p.sentence());
                }
                if let Err(why) = &found.against_game {
                    println!("note  not checked against the game: {why}");
                }
                println!(
                    "{}",
                    if good {
                        "The mod is good."
                    } else {
                        "The mod has problems; fix them and check again."
                    }
                );
            }
            return ExitCode::from(u8::from(!good));
        }
        ["list", "attacks"] => match Game::find().and_then(|g| {
            let mut list = game::attacks(&g, &recipe::CHARACTERS[0]).map_err(|e| e.to_string())?;
            // The abilities by name, where the game's messages give one.
            let abilities = game::abilities(&g).unwrap_or_default();
            for a in &mut list {
                a.ability_name = abilities
                    .iter()
                    .find(|b| a.ability != 0 && b.bit == a.ability && !b.name.is_empty())
                    .map(|b| b.name.clone());
            }
            Ok(list)
        }) {
            Ok(list) => {
                if as_json {
                    println!(
                        "{}",
                        json!({"character": "sora", "attacks": list.iter().map(game::AttackInfo::json).collect::<Vec<_>>()})
                    );
                } else {
                    println!("Sora's attacks, in the order the game tries them:");
                    for a in &list {
                        println!("{}", a.line());
                    }
                }
                return ExitCode::SUCCESS;
            }
            Err(e) => Err(e),
        },
        ["list", "abilities"] => {
            match Game::find().and_then(|g| game::abilities(&g).map_err(|e| e.to_string())) {
                Ok(list) => {
                    if as_json {
                        println!(
                            "{}",
                            json!({"abilities": list.iter().map(game::AbilityInfo::json).collect::<Vec<_>>()})
                        );
                    } else {
                        println!("The game's abilities:");
                        for a in &list {
                            println!("{}", a.line());
                        }
                    }
                    return ExitCode::SUCCESS;
                }
                Err(e) => Err(e),
            }
        }
        _ => {
            println!("{HELP}");
            return ExitCode::from(u8::from(!words.is_empty() && words != ["help"]));
        }
    };
    match said {
        Ok(text) => {
            if as_json {
                println!("{}", json!({"ok": true, "message": text}));
            } else {
                println!("{text}");
            }
            ExitCode::SUCCESS
        }
        Err(why) => {
            if as_json {
                println!("{}", json!({"ok": false, "problem": why}));
            } else {
                eprintln!("kh2create: {why}");
            }
            ExitCode::FAILURE
        }
    }
}
