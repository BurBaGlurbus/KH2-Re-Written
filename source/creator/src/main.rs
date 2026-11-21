//! `kh2create`: the Creator Kit's command (docs/creator-kit.md). It makes
//! mod folders and recipes, checks them (against the installed game when
//! it can find it), lists what the game has to build from, and packs a mod
//! into a `.kh2mod`. It has no window and runs nothing from a mod.
use creator::game::{self, Game};
use creator::kit::{add, check, new, pack, preview};
use creator::recipe;
use serde_json::json;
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
  kh2create import <file> [--json]             read a model or animation (.glb .gltf; .obj .fbx .blend through Blender)

The folder defaults to the current one. The manual is CREATING.md in every mod `new` makes.";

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
        ["import", file] => match creator::import::read_file(Path::new(file), None) {
            Ok(m) => {
                let (lo, hi) = m.bounds();
                let summary = json!({
                    "parts": m.parts.len(), "triangles": m.triangles(),
                    "images": m.images.len(), "nodes": m.nodes.len(),
                    "joints": m.joints.len(), "bounds": [lo, hi],
                    "clips": m.clips.iter().map(|c| json!({"name": c.name,
                        "seconds": c.duration, "channels": c.channels.len()})).collect::<Vec<_>>(),
                });
                Ok(if as_json {
                    summary.to_string()
                } else {
                    format!("{summary:#}")
                })
            }
            Err(e) => Err(e),
        },
        ["rig", out, which @ ..] => Game::find().and_then(|g| {
            // Sora's, or the game model named (`rig out.glb M_EX020`).
            let name = which.first().copied().unwrap_or("P_EX100");
            let model = g
                .read(&format!("obj/{name}.mdlx"))
                .map_err(|e| e.to_string())?;
            let (parents, rest) =
                data::clip_import::skeleton_of_file(&model).map_err(|e| e.to_string())?;
            std::fs::write(out, creator::import::rig_glb(&parents, &rest))
                .map_err(|e| e.to_string())?;
            Ok(format!(
                "Wrote the rig of {name} ({} bones) to {out}.",
                parents.len()
            ))
        }),
        ["clip", file, rest @ ..] => {
            let index: usize = rest.first().and_then(|i| i.parse().ok()).unwrap_or(0);
            creator::import::read_file(Path::new(file), None)
                .and_then(|m| creator::import::clip(&m, index))
                .and_then(|c| clip_summary(&c))
        }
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
        ["list", "attacks"] => match Game::find()
            .and_then(|g| game::attacks(&g, &recipe::CHARACTERS[0]).map_err(|e| e.to_string()))
        {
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

/// What an imported clip does on Sora's skeleton: its frames, how many
/// bones it drives, and how far the bones move from the rest pose.
fn clip_summary(c: &data::clip_import::Clip) -> Result<String, String> {
    let g = Game::find()?;
    let model = g.read("obj/P_EX100.mdlx").map_err(|e| e.to_string())?;
    let (parents, rest) = data::clip_import::skeleton_of_file(&model).map_err(|e| e.to_string())?;
    let driven = data::clip_import::drivers(c, parents.len())
        .iter()
        .filter(|d| d.is_some())
        .count();
    let frames = data::clip_import::on_skeleton(c, &parents, &rest).map_err(|e| e.to_string())?;
    let payload = data::clip_import::raw_motion(&frames).map_err(|e| e.to_string())?;
    let moved: Vec<f32> = frames
        .iter()
        .map(|f| {
            f.iter()
                .zip(&rest)
                .map(|(a, b)| {
                    a.iter()
                        .zip(b)
                        .map(|(x, y)| (x - y).abs())
                        .fold(0., f32::max)
                })
                .fold(0., f32::max)
        })
        .collect();
    Ok(
        json!({"name": c.name, "frames": frames.len(), "joints": c.joints.len(),
        "bones": parents.len(), "driven": driven, "bytes": payload.len(),
        "first_moved": moved.first(), "most_moved": moved.iter().copied().fold(0., f32::max)})
        .to_string(),
    )
}
