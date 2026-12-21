//! Creator Kit recipes in a mod (Mythril Studio's docs/creator-kit.md): the files under a
//! mod's `create` folder, read (`creator::recipe`, the same reader the
//! `kh2create` command checks with) into what `data::creations` builds.
//! [rewrite design: the original has no such tool]
//!
//! An attack recipe, `create/attacks/<name>.json`:
//!
//! ```json
//! {
//!   "name": "Sky Breaker",
//!   "for": "sora",
//!   "animation": 165,
//!   "like": 5,
//!   "when": { "air": false, "finisher": false, "distance": [0, 300] },
//!   "hits": [ { "frames": [8, 20], "like": 130, "power": 300 } ]
//! }
//! ```
//!
//! `animation` is the motion it plays a copy of, `like` the existing
//! attack whose conditions it starts from (and ahead of which it is
//! chosen), `when` what differs from those, and each of `hits` a window of
//! frames with the attack row it copies and what differs from that. A
//! recipe holds none of the new numbers; `data::creations` picks them.
//! A recipe with a mistake is left out and the Mods screen says why.
use super::Contents;
use data::creations::{AttackCreation, SpellCreation};

const RECIPE_LIMIT: u64 = 256 << 10;

/// The creations in a mod's `create` folder, in file-name order; a recipe
/// that cannot be read becomes a warning.
pub(super) fn read(
    mod_name: &str,
    contents: &Contents,
    warnings: &mut Vec<String>,
) -> Vec<AttackCreation> {
    read_kind(
        mod_name,
        contents,
        "create/attacks/",
        &|mod_name: &str, file: &str, text: &[u8]| {
            let mut attack = ::creator::recipe::attack(mod_name, file, text)?;
            attack.clip = imported_clip(contents, text)?;
            Ok(attack)
        },
        warnings,
    )
}

/// The animation an attack recipe imports (`creator::recipe::imported_clip`),
/// from the mod's own files.
fn imported_clip(
    contents: &Contents,
    text: &[u8],
) -> Result<Option<data::clip_import::Clip>, ::creator::recipe::Problem> {
    ::creator::recipe::imported_clip(text, &|file: &str| {
        let (_, source) = contents
            .iter()
            .find(|(p, _)| p.eq_ignore_ascii_case(file))?;
        Some(source.read(256 << 20).map_err(|e| e.to_string()))
    })
}

/// The same for the spells of `create/magic`.
pub(super) fn read_spells(
    mod_name: &str,
    contents: &Contents,
    warnings: &mut Vec<String>,
) -> Vec<SpellCreation> {
    read_kind(
        mod_name,
        contents,
        "create/magic/",
        &::creator::recipe::spell,
        warnings,
    )
}

/// The most bytes of a picture file a world's map spot reads.
const PICTURE_LIMIT: u64 = 16 << 20;

/// A mod's worlds (`create/worlds/*.json`, `creator::world`) put on the
/// game's list of worlds, each by its own name: the world gets its number
/// and file code of this run. Then what the game needs of each once its
/// rooms are read: the room a visit starts in, and a room of the game to
/// stand in without the mod.
pub(super) fn register_worlds(contents: &Contents, warnings: &mut Vec<String>) {
    let json = |text: &[u8]| {
        serde_json::from_slice::<serde_json::Value>(
            text.strip_prefix(b"\xef\xbb\xbf").unwrap_or(text),
        )
        .map_err(|e| ::creator::recipe::Problem::new("", &format!("it is not JSON ({e})"), "JSON"))
    };
    let worlds = read_kind(
        "",
        contents,
        &format!("{}/", ::creator::world::WORLDS),
        &|_: &str, _: &str, text: &[u8]| ::creator::world::read(&json(text)?),
        warnings,
    );
    for world in &worlds {
        if ::creator::world::register(world).is_none() {
            warnings.push(format!(
                "The world {} was left out: the game has no world number left ({} worlds are made).",
                world.name,
                data::worlds::MADE_MOST
            ));
        }
    }
    for world in &worlds {
        let facts: Vec<::creator::world::Facts> = world
            .rooms
            .iter()
            .map(|room| {
                let path = format!("create/maps/{}.json", room.map);
                let recipe = contents
                    .iter()
                    .find(|(p, _)| p.eq_ignore_ascii_case(&path))
                    .and_then(|(_, source)| source.read(RECIPE_LIMIT).ok())
                    .and_then(|text| json(&text).ok());
                ::creator::world::facts(&room.map, recipe.as_ref())
            })
            .collect();
        // (A picture of the world's map spot: a PNG of the mod, by its
        // path.)
        let file = |path: &str| {
            contents
                .iter()
                .find(|(p, _)| p.eq_ignore_ascii_case(path))
                .and_then(|(_, source)| source.read(PICTURE_LIMIT).ok())
        };
        ::creator::world::settle(world, &facts, &file);
    }
}

/// The changes a mod's item and text recipes make (`create/items`,
/// `create/text`), as the edits an OpenKH mod's `listpatch` and `kh2msg`
/// would make; a recipe that cannot be read becomes a warning.
pub(super) fn read_edits(
    mod_name: &str,
    contents: &Contents,
    warnings: &mut Vec<String>,
) -> Vec<super::ModEdits> {
    use ::creator::tables;
    use data::mod_files::{BarEdit, Change, Source};
    let made = |name: String, text: String| Source::Made {
        name,
        bytes: std::sync::Arc::new(text.into_bytes()),
    };
    let message_edit = |name: String, file: &str, texts: &[(u16, String)]| super::ModEdits {
        path: format!("msg/us/{file}.bar"),
        change: Change::Bar(vec![BarEdit {
            name: file.to_owned(),
            index: 0,
            entry_type: 2,
            content: Change::Messages(vec![(
                made(name, tables::messages_yaml(texts)),
                "en".to_owned(),
            )]),
        }]),
    };
    let mut out = game_edits(mod_name, contents, warnings);
    for item in read_kind(
        mod_name,
        contents,
        "create/items/",
        &|_: &str, _: &str, text: &[u8]| tables::item(text),
        warnings,
    ) {
        // A new item is a creation (`read_items`), not a change.
        if item.new {
            continue;
        }
        let what = format!("{mod_name}: item recipe {}", item.name);
        if let Some(yaml) = tables::item_yaml(&item) {
            out.push(super::ModEdits {
                path: "03system.bin".to_owned(),
                change: Change::Bar(vec![BarEdit {
                    name: "item".to_owned(),
                    index: 0,
                    entry_type: 2,
                    content: Change::Lists(vec![(made(what.clone(), yaml), "item".to_owned())]),
                }]),
            });
        }
        if !item.texts.is_empty() {
            out.push(message_edit(what, "sys", &item.texts));
        }
    }
    for text in read_kind(
        mod_name,
        contents,
        "create/text/",
        &|_: &str, _: &str, text: &[u8]| tables::text(text),
        warnings,
    ) {
        let what = format!("{mod_name}: text recipe {}", text.name);
        out.push(message_edit(what, &text.file, &text.texts));
    }
    // Enemies, characters and forms, Drives, limits and summons: a copy of
    // one of the game's records with the creator's changes, as the
    // `listpatch` of that table. A mod without these folders reads as
    // before.
    for folder in tables::TABLE_KINDS {
        for change in read_kind(
            mod_name,
            contents,
            &format!("{folder}/"),
            &|_: &str, _: &str, text: &[u8]| tables::table(text),
            warnings,
        ) {
            for change in std::iter::once(&change).chain(&change.also) {
                let what = format!("{mod_name}: {} recipe {}", change.list, change.name);
                // A Feel or Progression recipe that changes nothing yet.
                if !change.yaml.is_empty() {
                    out.push(super::ModEdits {
                        path: change.file.clone(),
                        change: tables::list_edit(change, &what),
                    });
                }
                if !change.texts.is_empty() {
                    out.push(message_edit(what, "sys", &change.texts));
                }
            }
        }
    }
    // Maps: what a map recipe's `area` block adds to its room (Mythril
    // Studio's Area step), as the spawn set, area script, `trsr`, message
    // and table edits an OpenKH mod would make (`creator::area`).
    for (name, area) in read_kind(
        mod_name,
        contents,
        "create/maps/",
        &|_: &str, file: &str, text: &[u8]| {
            let v: serde_json::Value = serde_json::from_slice(text).map_err(|e| {
                ::creator::recipe::Problem::new("", &format!("it is not JSON ({e})"), "JSON")
            })?;
            let name = v
                .get("name")
                .and_then(serde_json::Value::as_str)
                .unwrap_or(file)
                .to_owned();
            Ok((name, ::creator::area::read(&v)?))
        },
        warnings,
    ) {
        let Some(area) = area else { continue };
        let what = format!("{mod_name}: map recipe {name}");
        for (path, change) in area.edits(&what) {
            out.push(super::ModEdits { path, change });
        }
    }
    // Enemies: an attack pattern (Mythril Studio's Pattern step), written
    // into the enemy's own script as the mod is applied
    // (`creator::pattern`).
    for edit in read_kind(
        mod_name,
        contents,
        &format!("{}/", ::creator::tables::ENEMIES),
        &|_: &str, file: &str, text: &[u8]| {
            let v: serde_json::Value = serde_json::from_slice(text).map_err(|e| {
                ::creator::recipe::Problem::new("", &format!("it is not JSON ({e})"), "JSON")
            })?;
            let name = v
                .get("name")
                .and_then(serde_json::Value::as_str)
                .unwrap_or(file)
                .to_owned();
            ::creator::pattern::edit(&v, &format!("{mod_name}: enemy recipe {name}"))
        },
        warnings,
    )
    .into_iter()
    .flatten()
    {
        out.push(super::ModEdits {
            path: edit.0,
            change: edit.1,
        });
    }
    // Missions (Mythril Studio's Mission kind): a copy of a game mission
    // with its record changed, and its information text
    // (`creator::mission`).
    for mission in read_kind(
        mod_name,
        contents,
        &format!("{}/", ::creator::mission::MISSIONS),
        &|_: &str, file: &str, text: &[u8]| {
            let v: serde_json::Value = serde_json::from_slice(text).map_err(|e| {
                ::creator::recipe::Problem::new("", &format!("it is not JSON ({e})"), "JSON")
            })?;
            let name = v
                .get("name")
                .and_then(serde_json::Value::as_str)
                .unwrap_or(file)
                .to_owned();
            let m = ::creator::mission::read(&v)?;
            Ok(m.edits(&format!("{mod_name}: mission recipe {name}")))
        },
        warnings,
    ) {
        for (path, change) in mission {
            out.push(super::ModEdits { path, change });
        }
    }
    // Row recipes (docs/modding/recipes.md): synthesis, puzzle pieces, the
    // Journal's tables and Gummi parts, each a change to rows of one of
    // the game's tables made as the table is read (`creator::game_rows`).
    for folder in ::creator::game_rows::KINDS {
        for (path, change) in read_kind(
            mod_name,
            contents,
            &format!("{folder}/"),
            &|_: &str, file: &str, text: &[u8]| {
                let v = json_of(text)?;
                let rows = ::creator::game_rows::read(folder, &v)?;
                let name = if rows.name.is_empty() {
                    file
                } else {
                    &rows.name
                };
                let kind = folder.trim_start_matches("create/");
                Ok(rows.edit(&format!("{mod_name}: {kind} recipe {name}")))
            },
            warnings,
        ) {
            out.push(super::ModEdits { path, change });
        }
    }
    // Script recipes: an object's AI script replaced by one the mod brings
    // as text, assembled into its model file (`creator::script`).
    for (path, change) in read_kind(
        mod_name,
        contents,
        &format!("{}/", ::creator::script::SCRIPTS),
        &|_: &str, file: &str, text: &[u8]| {
            let v = json_of(text)?;
            let name = v
                .get("name")
                .and_then(serde_json::Value::as_str)
                .unwrap_or(file);
            let script = ::creator::script::read(&v, &|path: &str| {
                let (_, source) = contents
                    .iter()
                    .find(|(p, _)| p.eq_ignore_ascii_case(path))?;
                Some(
                    source
                        .read(::creator::script::TEXT_LIMIT)
                        .map_err(|e| e.to_string()),
                )
            })?;
            Ok(script.edit(&format!("{mod_name}: script recipe {name}")))
        },
        warnings,
    ) {
        out.push(super::ModEdits { path, change });
    }
    out
}

/// A recipe's text as JSON (a byte order mark passed over).
fn json_of(text: &[u8]) -> Result<serde_json::Value, ::creator::recipe::Problem> {
    serde_json::from_slice(text.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(text))
        .map_err(|e| ::creator::recipe::Problem::new("", &format!("it is not JSON ({e})"), "JSON"))
}

/// The largest game cutscene file read.
const GAME_SCENE_LIMIT: u64 = 8 << 20;

/// The game cutscenes of a mod (`create/cutscenes/*.json` of format 2,
/// `creator::recipe::game_cutscene`): each one's event script put in its
/// room's archive in place of the entry of its name (or added), as an
/// OpenKH mod's `binarc` would, and the texts of its subtitles in its
/// world's message file, as a `kh2msg` would. A file with a problem is
/// left out and the Mods screen says why; made scenes (format 1) are the
/// Theater's (`super::scenes`).
fn game_edits(
    mod_name: &str,
    contents: &Contents,
    warnings: &mut Vec<String>,
) -> Vec<super::ModEdits> {
    use ::creator::recipe::game_cutscene as game;
    use data::mod_files::{BarEdit, Change, Source};
    let folder = format!("{}/", ::creator::scene::FOLDER);
    let mut files: Vec<&(String, Source)> = contents
        .iter()
        .filter(|(p, _)| {
            let lower = p.to_ascii_lowercase();
            lower.starts_with(&folder)
                && lower.ends_with(".json")
                && !lower[folder.len()..].contains('/')
        })
        .collect();
    files.sort_by_key(|(p, _)| p.to_lowercase());
    let mut out = Vec::new();
    for (path, source) in files {
        let Ok(text) = source.read(GAME_SCENE_LIMIT) else {
            continue;
        };
        let Ok(v) = serde_json::from_slice::<serde_json::Value>(
            text.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&text),
        ) else {
            continue;
        };
        if !game::is_game(&v) {
            continue;
        }
        if let Some(p) = game::problems(&v).first() {
            warnings.push(format!("{path} was left out: {}.", p.sentence()));
            continue;
        }
        let (Some(target), Ok(script)) = (game::target(&v), game::script(&v)) else {
            continue;
        };
        let what = format!("{mod_name}: cutscene {path}");
        out.push(super::ModEdits {
            path: target.ard_path(),
            change: Change::Bar(vec![BarEdit {
                name: target.name.clone(),
                index: 0,
                entry_type: 22,
                content: Change::Replace(Source::Made {
                    name: what.clone(),
                    bytes: std::sync::Arc::new(script),
                }),
            }]),
        });
        let texts = game::texts(&v);
        if !texts.is_empty() {
            out.push(super::ModEdits {
                path: target.messages_path(),
                change: Change::Bar(vec![BarEdit {
                    name: target.world.clone(),
                    index: 0,
                    entry_type: 2,
                    content: Change::Messages(vec![(
                        Source::Made {
                            name: what,
                            bytes: std::sync::Arc::new(
                                ::creator::tables::messages_yaml(&texts).into_bytes(),
                            ),
                        },
                        "en".to_owned(),
                    )]),
                }]),
            });
        }
        // The scene's own motions (animations made in another program,
        // kept in the mod as game motions): each a new file of the game
        // at the path its Animation records read it from.
        for m in game::motions(&v) {
            match super::find(contents, &m.file) {
                Some(source) => out.push(super::ModEdits {
                    path: m.path.clone(),
                    change: Change::Replace(source.clone()),
                }),
                None => warnings.push(format!(
                    "{path}: its animation {} is not in the mod, so its actor has no motion there.",
                    m.file
                )),
            }
        }
    }
    out
}

/// The item creations of a mod's item recipes: new items, and abilities
/// the mod makes given to the game's items.
pub(super) fn read_items(
    mod_name: &str,
    contents: &Contents,
    warnings: &mut Vec<String>,
) -> Vec<data::creations::ItemCreation> {
    read_kind(
        mod_name,
        contents,
        "create/items/",
        &::creator::tables::item_creation,
        warnings,
    )
    .into_iter()
    .flatten()
    .collect()
}

/// The new enemies of a mod's enemy recipes (`"new": true`): the game's
/// row each is based on (`base`) and its own (its record's `Id`).
pub(super) fn read_enemies(
    mod_name: &str,
    contents: &Contents,
    warnings: &mut Vec<String>,
) -> Vec<(u16, u16)> {
    read_kind(
        mod_name,
        contents,
        "create/enemies/",
        &|_: &str, _: &str, text: &[u8]| ::creator::tables::new_enemy(text),
        warnings,
    )
    .into_iter()
    .flatten()
    .collect()
}

/// The users' own models a mod's item recipes give items (`"model":
/// { "file": "models/x.glb", "scale", "rotate", "offset" }`), each with the
/// item it is for.
pub(super) fn read_models(
    mod_name: &str,
    contents: &Contents,
    warnings: &mut Vec<String>,
) -> Vec<super::ItemModel> {
    let mut out = Vec::new();
    let mut recipes: Vec<(&String, &data::mod_files::Source)> = contents
        .iter()
        .filter(|(path, _)| {
            let lower = path.to_ascii_lowercase();
            (lower.starts_with("create/items/")
                || lower.starts_with("create/characters/")
                || lower.starts_with("create/enemies/"))
                && lower.ends_with(".json")
        })
        .map(|(path, source)| (path, source))
        .collect();
    recipes.sort_by_key(|(path, _)| path.to_lowercase());
    for (path, source) in recipes {
        let Ok(text) = source.read(RECIPE_LIMIT) else {
            continue;
        };
        let Ok(v) = serde_json::from_slice::<serde_json::Value>(&text) else {
            continue;
        };
        // A character's or an enemy's look, on its game model's skeleton.
        let folder = path.split('/').nth(1).unwrap_or("").to_ascii_lowercase();
        if folder != "items" {
            let Some(file) = v
                .get("look")
                .and_then(|l| l.get("file"))
                .and_then(serde_json::Value::as_str)
            else {
                continue;
            };
            let Some(skeleton) = ::creator::look::skeleton_of(&folder, &v) else {
                warnings.push(format!(
                    "{path} gives a look to a character or enemy whose skeleton is not known yet."
                ));
                continue;
            };
            match contents.iter().find(|(p, _)| p.eq_ignore_ascii_case(file)) {
                Some((_, source)) => out.push(super::ItemModel {
                    key: super::ItemKey::Look(skeleton.to_owned()),
                    placement: crate::imported_model::Placement::default(),
                    source: animated(path, &v["look"], file, source, contents, warnings),
                    bones: ::creator::look::bones_by_hand(&v),
                }),
                None => warnings.push(format!(
                    "{path} names the look {file}, which is not in the mod."
                )),
            }
            continue;
        }
        let Some(model) = v.get("model").filter(|m| m.is_object()) else {
            continue;
        };
        let Some(file) = model.get("file").and_then(serde_json::Value::as_str) else {
            continue;
        };
        let Some((_, model_source)) = contents
            .iter()
            .map(|(p, s)| (p, s))
            .find(|(p, _)| p.eq_ignore_ascii_case(file))
        else {
            warnings.push(format!(
                "{path} names the model {file}, which is not in the mod."
            ));
            continue;
        };
        let stem = path
            .rsplit('/')
            .next()
            .unwrap_or(path)
            .trim_end_matches(".json");
        let new = v
            .get("new")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);
        let key = if new {
            super::ItemKey::Made(format!("{mod_name}: {stem}"))
        } else {
            match v.get("item").and_then(serde_json::Value::as_u64) {
                Some(id) => super::ItemKey::Game(id as u16),
                None => continue,
            }
        };
        out.push(super::ItemModel {
            key,
            placement: crate::imported_model::Placement::of(model),
            source: animated(path, model, file, model_source, contents, warnings),
            bones: Vec::new(),
        });
    }
    out
}

/// A model file with its recipe block's texture animation written in
/// (`creator::texture_animation`, the frames read from the mod); the file
/// itself when the block animates nothing or the model cannot be read.
fn animated(
    path: &str,
    block: &serde_json::Value,
    file: &str,
    source: &data::mod_files::Source,
    contents: &Contents,
    warnings: &mut Vec<String>,
) -> data::mod_files::Source {
    if !::creator::texture_animation::animates(block) {
        return source.clone();
    }
    let read = |name: &str| -> Option<Vec<u8>> {
        contents
            .iter()
            .find(|(p, _)| p.eq_ignore_ascii_case(name))
            .and_then(|(_, s)| s.read(16 << 20).ok())
    };
    let mut problems = Vec::new();
    let baked = source
        .read(64 << 20)
        .map_err(|e| e.to_string())
        .and_then(|bytes| ::creator::texture_animation::bake(&bytes, block, &read, &mut problems));
    warnings.extend(problems.into_iter().map(|p| format!("{path}: {p}")));
    match baked {
        Ok(bytes) => data::mod_files::Source::Made {
            name: file.to_owned(),
            bytes: std::sync::Arc::new(bytes),
        },
        Err(why) => {
            warnings.push(format!(
                "{path}: its texture animation was left out: {why}."
            ));
            source.clone()
        }
    }
}

type Reader<'a, T> = dyn Fn(&str, &str, &[u8]) -> Result<T, ::creator::recipe::Problem> + 'a;

fn read_kind<T>(
    mod_name: &str,
    contents: &Contents,
    folder: &str,
    reader: &Reader<'_, T>,
    warnings: &mut Vec<String>,
) -> Vec<T> {
    let mut recipes: Vec<(&String, &data::mod_files::Source)> = contents
        .iter()
        .filter(|(path, _)| {
            let lower = path.to_ascii_lowercase();
            lower.starts_with(folder) && lower.ends_with(".json")
        })
        .map(|(path, source)| (path, source))
        .collect();
    recipes.sort_by_key(|(path, _)| path.to_lowercase());
    let mut out = Vec::new();
    for (path, source) in recipes {
        let file = path.rsplit('/').next().unwrap_or(path);
        let made = source
            .read(RECIPE_LIMIT)
            .map_err(|e| format!("it could not be read: {e}"))
            .and_then(|text| {
                reader(mod_name, file.trim_end_matches(".json"), &text)
                    .map_err(|problem| problem.sentence())
            });
        match made {
            Ok(creation) => out.push(creation),
            Err(why) => warnings.push(format!("{path} was left out: {why}.")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use data::bar::{self, Bar, BarData, BarItem};
    use data::motion_trigger::{self, MotionTriggers, RangeTrigger};

    fn archive(items: Vec<(u16, &[u8; 4], Vec<u8>)>) -> Vec<u8> {
        bar::write_bar(&Bar {
            header_field_8: 0,
            header_field_12: 1,
            items: items
                .into_iter()
                .map(|(entry_type, name, bytes)| BarItem {
                    entry_type,
                    index: 0,
                    name_bytes: *name,
                    data: BarData::Bytes(bytes),
                })
                .collect(),
            layout: None,
        })
    }

    /// A motion set of synthetic bytes with one motion, number 1, whose
    /// triggers hold one hit window for attack row 7.
    fn motion_set() -> Vec<u8> {
        let triggers = motion_trigger::write(&MotionTriggers {
            declared_frame_offset: 14,
            sequential_frame_offset: 14,
            ranges: vec![RangeTrigger {
                start_frame: 3,
                end_frame: 9,
                trigger: 10,
                parameters: vec![7, 2],
            }],
            frames: Vec::new(),
            trailing_bytes: Vec::new(),
        });
        let slot = archive(vec![
            (9, b"A001", vec![1, 2, 3, 4]),
            (16, b"A001", triggers),
        ]);
        let mut items = vec![(17, b"DUMM", Vec::new()); 4];
        items.push((17, b"A001", slot));
        archive(items)
    }

    /// A recipe read from a mod and built on synthetic game files: the new
    /// attack gets the next free numbers, its record goes in ahead of the
    /// one it is modelled on, its damage row is a changed copy, and the
    /// weapon's copy of the motion hits with that row. Its `unlock` becomes
    /// a new ability row with the next free item, bit and messages, in the
    /// member's starting abilities, and the record needs that bit. A spell
    /// recipe becomes a record with the next magic type, a command and a
    /// name of its own, and a copy of the attack row its program uses. A
    /// recipe with a mistake is left out with the reason.
    #[test]
    fn an_attack_recipe_becomes_rows_and_motion_slots() {
        let source = |text: &str| {
            let file = std::env::temp_dir().join(format!(
                "kh2rw-recipe-{}-{}.json",
                std::process::id(),
                text.len()
            ));
            std::fs::write(&file, text).unwrap();
            data::mod_files::Source::File(file)
        };
        let contents: Contents = vec![
            (
                "create/attacks/a.json".into(),
                source(
                    r#"{"name":"Test","animation":1,"like":5,"when":{"finisher":true,"distance":[0,300]},"hits":[{"frames":[2,6],"like":7,"power":500}],"unlock":{"ability":"Sky","help":"Hi.","ap":3}}"#,
                ),
            ),
            (
                "create/attacks/b.json".into(),
                source(r#"{"animation":1,"hits":[]}"#),
            ),
        ];
        let mut warnings = Vec::new();
        let creations = read("Mod", &contents, &mut warnings);
        assert_eq!((creations.len(), warnings.len()), (1, 1));
        assert!(
            warnings[0].starts_with("create/attacks/b.json was left out"),
            "{warnings:?}"
        );
        for (_, s) in &contents {
            if let data::mod_files::Source::File(f) = s {
                let _ = std::fs::remove_file(f);
            }
        }

        // 00battle: an attack table with rows 7 and 9, and two attack sets;
        // set 1 holds records 4 and 5.
        let mut atkp = vec![6, 0, 0, 0, 2, 0, 0, 0];
        for id in [7u16, 9] {
            let mut row = [0u8; 48];
            row[2..4].copy_from_slice(&id.to_le_bytes());
            row[6] = 10;
            atkp.extend(row);
        }
        atkp.extend(b"tail");
        let record = |id: u8| {
            let mut r = [0u8; 0x44];
            r[0] = id;
            r[0x40] = 0x12;
            r
        };
        let mut ptya = vec![2, 0, 0, 0, 2, 0, 0, 0];
        ptya.extend(16u32.to_le_bytes());
        ptya.extend(88u32.to_le_bytes());
        ptya.extend(1u32.to_le_bytes());
        ptya.extend(record(1));
        ptya.extend(2u32.to_le_bytes());
        ptya.extend(record(4));
        ptya.extend(record(5));
        // Starting abilities: one list of member 1, its first place taken.
        let mut plrp = vec![2, 0, 0, 0, 1, 0, 0, 0];
        let mut member = [0u8; 0x80];
        member[2] = 1;
        member[0xc] = 5;
        plrp.extend(member);
        // Spells: one record, magic type 0 at tier 1, cast by command 9
        // and owned through item 0x15.
        let mut magc = vec![1, 0, 0, 0, 1, 0, 0, 0];
        let mut fire = [0u8; 0x38];
        fire[1] = 1;
        fire[0x24] = 0x15;
        fire[0x26] = 9;
        magc.extend(fire);
        let battle = archive(vec![
            (2, b"atkp", atkp),
            (2, b"ptya", ptya),
            (2, b"plrp", plrp),
            (2, b"magc", magc),
        ]);
        // Commands: command 9 casts magic type 0 for 12 MP, named by
        // message 3.
        let mut cmd = vec![2, 0, 0, 0, 1, 0, 0, 0];
        let mut cast = [0u8; 0x30];
        cast[0] = 9;
        cast[2] = 2;
        cast[8..12].copy_from_slice(&0x8003u32.to_le_bytes());
        cast[0x1c] = 12;
        cmd.extend(cast);
        // 03system: an item table of a potion and one action ability
        // (item 5, bit 9, 2 AP, messages 3 and 4), then the stat table.
        let mut items = vec![6, 0, 0, 0, 2, 0, 0, 0];
        let mut potion = [0u8; 0x18];
        potion[0] = 1;
        let mut ability = [0u8; 0x18];
        ability[..12].copy_from_slice(&[5, 0, 0x13, 0, 9, 0, 2, 2, 3, 0x80, 4, 0x80]);
        ability[0x17] = 3;
        items.extend(potion);
        items.extend(ability);
        items.extend(b"stat");
        let system = archive(vec![(2, b"item", items), (2, b"cmd\0", cmd)]);
        let words = |text: &str| data::message_write::encode_text(text).unwrap();
        let sys = archive(vec![(
            2,
            b"sys\0",
            data::message_write::patch_messages(&[], &[(3, words("Guard")), (4, words("Blocks."))])
                .unwrap(),
        )]);
        let set = motion_set();
        // A language the game does not have: no file, or (French here) a
        // file that is not a message list. Both are passed over; the
        // creation still numbers and writes its ability.
        let not_messages = archive(vec![(2, b"font", vec![0; 16])]);
        let installed = |path: &str| -> std::io::Result<Vec<u8>> {
            match path {
                "00battle.bin" => Ok(battle.clone()),
                "03system.bin" => Ok(system.clone()),
                "msg/us/sys.bar" => Ok(sys.clone()),
                "msg/fr/sys.bar" => Ok(not_messages.clone()),
                path if path.starts_with("msg/") => Err(std::io::ErrorKind::NotFound.into()),
                _ => Ok(set.clone()),
            }
        };

        // A spell like Fire at twice the power for 20 MP; the synthetic
        // attack table's row 9 stands for the row Fire's program uses.
        let mut spell = ::creator::recipe::spell(
            "Mod",
            "dark",
            br#"{"name":"Dark","like":"fire","cost":20,"power":200,"numbers":{"duration":60}}"#,
        )
        .unwrap();
        assert_eq!(
            (spell.base, &spell.numbers[..]),
            (0, &[(2usize, 60f32.to_bits())][..])
        );
        spell.attacks = vec![9];
        let made = data::creations::Set::new(creations, vec![spell]);
        let numbers = made.number(&installed).unwrap();
        assert_eq!(
            (
                numbers[0].motion,
                numbers[0].record,
                &numbers[0].attacks[..]
            ),
            (2, 6, &[10u16][..])
        );
        let ability = numbers[0].ability.unwrap();
        assert_eq!(
            (ability.item, ability.bit, ability.name, ability.help),
            (6, 10, 5, 6)
        );

        let new =
            bar::parse_bar(&made.apply("00battle.bin", &battle, &installed).unwrap()).unwrap();
        let bytes = |i: usize| match &new.items[i].data {
            BarData::Bytes(b) => b.clone(),
            _ => panic!("an entry lost its bytes"),
        };
        let (atkp, ptya) = (bytes(0), bytes(1));
        // Four rows now; the attack's is row 7's copy with its own id and
        // power, the spell's row 9's with the next id and twice the power.
        assert_eq!(atkp[4], 4);
        assert_eq!(
            (
                &atkp[8 + 144 + 2..8 + 144 + 4],
                &atkp[8 + 144 + 6..8 + 144 + 8]
            ),
            (&[11u8, 0][..], &[20u8, 0][..])
        );
        // The spell: magic type 1, command 10, named by message 7 (the
        // ability took 5 and 6); its record is the copied one, owned with
        // no item.
        let spell = &made.number_spells(&installed).unwrap()[0];
        assert_eq!(
            (
                spell.magic_type,
                spell.command,
                spell.name,
                &spell.attacks[..]
            ),
            (1, 10, 7, &[(9u16, 11u16)][..])
        );
        let magc = bytes(3);
        assert_eq!(
            (
                magc[4],
                magc[8 + 0x38],
                magc[8 + 0x38 + 0x24],
                magc[8 + 0x38 + 0x26]
            ),
            (2, 1, 0, 10)
        );
        assert_eq!(
            (&atkp[8 + 96 + 2..8 + 96 + 4], &atkp[8 + 96 + 6..8 + 96 + 8]),
            (&[10u8, 0][..], &[0xf4u8, 1][..])
        );
        assert!(atkp.ends_with(b"tail"));
        // Set 1 holds three records: the new one first of the two it sits
        // ahead of, playing motion 2, a finisher, needing the new ability.
        let at = u32::from_le_bytes(ptya[12..16].try_into().unwrap()) as usize;
        assert_eq!(ptya[at], 3);
        let ids: Vec<u8> = (0..3).map(|i| ptya[at + 4 + i * 0x44]).collect();
        assert_eq!(ids, [4, 6, 5]);
        let new_record = &ptya[at + 4 + 0x44..at + 4 + 2 * 0x44];
        assert_eq!(
            (new_record[8], new_record[4] & 4, new_record[0x40]),
            (2, 4, 10)
        );
        // The member's starting abilities: the new item in the next place.
        assert_eq!(bytes(2)[8 + 0xc..8 + 0x10], [5, 0, 6, 0]);
        // The item table: three rows, the new ability after the one it is
        // modelled on with its own id, bit, cost and messages; the stat
        // table still follows.
        let new =
            bar::parse_bar(&made.apply("03system.bin", &system, &installed).unwrap()).unwrap();
        let BarData::Bytes(items) = &new.items[0].data else {
            panic!("the item table lost its bytes")
        };
        assert_eq!(
            (items[4], &items[8 + 0x30..8 + 0x30 + 12]),
            (3, &[6u8, 0, 0x13, 0, 10, 0, 2, 3, 5, 0x80, 6, 0x80][..])
        );
        assert!(items.ends_with(b"stat"));
        // The command table: the spell's command casts magic type 1 for
        // 20 MP under its own name.
        let BarData::Bytes(cmd) = &new.items[1].data else {
            panic!("the command table lost its bytes")
        };
        let row = &cmd[8 + 0x30..8 + 0x60];
        assert_eq!(
            (cmd[4], row[0], row[4], &row[8..12], row[0x1c]),
            (2, 10, 1, &[7u8, 0x80, 0, 0][..], 20)
        );
        // The messages: the name and the help text under the new ids.
        let new = bar::parse_bar(&made.apply("msg/us/sys.bar", &sys, &installed).unwrap()).unwrap();
        let BarData::Bytes(list) = &new.items[0].data else {
            panic!("the message list lost its bytes")
        };
        let ids: Vec<i32> = data::message::read_messages(list)
            .unwrap()
            .entries
            .iter()
            .map(|m| m.id)
            .collect();
        assert_eq!(ids, [3, 4, 5, 6, 7]);
        assert_eq!(
            f32::from_le_bytes(new_record[0x24..0x28].try_into().unwrap()),
            300.
        );

        // The weapon's set: motion 2 is there, hitting on frames 2 to 6 with row 10.
        let weapon =
            bar::parse_bar(&made.apply("obj/W_EX010.mset", &set, &installed).unwrap()).unwrap();
        assert_eq!(weapon.items.len(), 12);
        let BarData::Bytes(slot) = &weapon.items[8].data else {
            panic!("the new slot is empty")
        };
        let triggers = motion_trigger::inspect_anb(slot).unwrap();
        let hit = &triggers[0].records.ranges[0];
        assert_eq!(
            (
                hit.start_frame,
                hit.end_frame,
                hit.trigger,
                &hit.parameters[..]
            ),
            (2, 6, 10, &[10i16, 2][..])
        );
        // The body's set gets the same motion, its own triggers untouched.
        let body =
            bar::parse_bar(&made.apply("obj/P_EX100.mset", &set, &installed).unwrap()).unwrap();
        assert_eq!(
            body.items[8].data,
            bar::parse_bar(&set).unwrap().items[4].data
        );
    }
}
