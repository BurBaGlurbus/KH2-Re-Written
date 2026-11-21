//! The Creator Kit window's properties as rows: what is listed for a mod,
//! an attack, a hit and a spell, and the recipe files (plain JSON) the rows
//! read and change.
use super::{Act, GameData, Kind, Opt, Row, Seg, Sel, Target};
use creator::recipe;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

/// A recipe or `mod.json` as its `{ ... }` block (an empty one when the
/// file is missing or is not one).
/// Recipes read lately, by file, with the size and time they were read at:
/// a page draws from its recipe every frame it shows, and reading and
/// parsing it again is skipped while the file is unchanged.
type Loaded = std::collections::HashMap<std::path::PathBuf, (u64, std::time::SystemTime, Value)>;
static LOADED: std::sync::Mutex<Option<Loaded>> = std::sync::Mutex::new(None);

pub fn load(file: &Path) -> Value {
    let stamp = std::fs::metadata(file)
        .ok()
        .and_then(|m| Some((m.len(), m.modified().ok()?)));
    if let Some((len, at)) = stamp
        && let Ok(cache) = LOADED.lock()
        && let Some((l, t, v)) = cache.as_ref().and_then(|c| c.get(file))
        && *l == len
        && *t == at
    {
        return v.clone();
    }
    let v = read(file);
    if let Some((len, at)) = stamp
        && let Ok(mut cache) = LOADED.lock()
    {
        let cache = cache.get_or_insert_with(Default::default);
        if cache.len() > 64 {
            cache.clear();
        }
        cache.insert(file.to_path_buf(), (len, at, v.clone()));
    }
    v
}

/// A recipe about to be written is read again next time.
pub fn forget(file: &Path) {
    if let Ok(mut cache) = LOADED.lock()
        && let Some(c) = cache.as_mut()
    {
        c.remove(file);
    }
}

fn read(file: &Path) -> Value {
    std::fs::read(file)
        .ok()
        .and_then(|bytes| {
            let bytes = bytes
                .strip_prefix(b"\xEF\xBB\xBF")
                .unwrap_or(&bytes)
                .to_vec();
            serde_json::from_slice::<Value>(&bytes).ok()
        })
        .filter(Value::is_object)
        .unwrap_or_else(|| Value::Object(Map::new()))
}

/// The order a recipe's keys are written in, as the guide shows them; a
/// key not listed follows in alphabetical order.
const KEY_ORDER: [&str; 24] = [
    "name",
    "author",
    "version",
    "description",
    "logo",
    "for",
    "frames",
    "animation",
    "like",
    "tier",
    "speed",
    "cost",
    "power",
    "element",
    "when",
    "air",
    "finisher",
    "distance",
    "numbers",
    "hits",
    "unlock",
    "ability",
    "help",
    "ap",
];

/// A value on one line: `{ "frames": [8, 30], "like": "ground-5" }`.
fn inline(value: &Value) -> String {
    match value {
        Value::Array(items) => {
            let items: Vec<String> = items.iter().map(inline).collect();
            format!("[{}]", items.join(", "))
        }
        Value::Object(map) if map.is_empty() => "{}".to_owned(),
        Value::Object(map) => {
            let fields: Vec<String> = ordered(map)
                .into_iter()
                .map(|(key, value)| format!("{}: {}", Value::String(key.clone()), inline(value)))
                .collect();
            format!("{{ {} }}", fields.join(", "))
        }
        scalar => scalar.to_string(),
    }
}

fn ordered(map: &Map<String, Value>) -> Vec<(&String, &Value)> {
    let place = |key: &str| {
        KEY_ORDER
            .iter()
            .position(|k| *k == key)
            .unwrap_or(usize::MAX)
    };
    let mut fields: Vec<(&String, &Value)> = map.iter().collect();
    fields.sort_by(|a, b| place(a.0).cmp(&place(b.0)).then(a.0.cmp(b.0)));
    fields
}

/// A recipe as a person would write it: one key a line in the guide's
/// order, a short block or list on its key's line, a list of blocks one
/// block a line.
pub fn written(value: &Value) -> String {
    let Some(map) = value.as_object() else {
        return inline(value) + "\n";
    };
    let mut lines = Vec::new();
    for (key, value) in ordered(map) {
        let name = Value::String(key.clone()).to_string();
        let blocks = value
            .as_array()
            .filter(|items| items.iter().any(Value::is_object));
        lines.push(match blocks {
            Some(items) => {
                let items: Vec<String> =
                    items.iter().map(|i| format!("    {}", inline(i))).collect();
                format!("  {name}: [\n{}\n  ]", items.join(",\n"))
            }
            None => format!("  {name}: {}", inline(value)),
        });
    }
    format!("{{\n{}\n}}\n", lines.join(",\n"))
}

/// Writes a recipe or `mod.json`; what it held before goes into the
/// Studio's history first, so the change can be undone.
pub fn save(file: &Path, value: &Value) -> Result<(), String> {
    super::remember(file);
    let done = std::fs::write(file, written(value)).map_err(|e| format!("{}: {e}", file.display()));
    forget(file);
    done
}

/// A recipe's name: the one it gives, else its file's.
pub fn title(file: &Path) -> String {
    let name = shown(load(file).get("name"));
    if name.is_empty() { stem(file) } else { name }
}

pub fn get<'a>(value: &'a Value, path: &[Seg]) -> Option<&'a Value> {
    path.iter().try_fold(value, |at, seg| match seg {
        Seg::Key(key) => at.get(*key),
        Seg::At(index) => at.get(*index),
    })
}

/// Puts `new` at `path` (taking the key away when there is none), making
/// the blocks on the way. A `when` block left empty is taken away too.
pub fn set(value: &mut Value, path: &[Seg], new: Option<Value>) {
    let Some((last, before)) = path.split_last() else {
        return;
    };
    let mut at = &mut *value;
    for seg in before {
        at = match seg {
            Seg::Key(key) => {
                let Some(map) = at.as_object_mut() else {
                    return;
                };
                map.entry(*key).or_insert_with(|| json!({}))
            }
            Seg::At(index) => match at.get_mut(*index) {
                Some(next) => next,
                None => return,
            },
        };
    }
    match (last, new) {
        (Seg::Key(key), Some(new)) => {
            if let Some(map) = at.as_object_mut() {
                map.insert((*key).to_owned(), new);
            }
        }
        (Seg::Key(key), None) => {
            if let Some(map) = at.as_object_mut() {
                map.remove(*key);
            }
        }
        (Seg::At(index), Some(new)) => {
            if let Some(slot) = at.get_mut(*index) {
                *slot = new;
            }
        }
        (Seg::At(index), None) => {
            if let Some(list) = at.as_array_mut()
                && *index < list.len()
            {
                list.remove(*index);
            }
        }
    }
    if let Some(map) = value.as_object_mut()
        && map
            .get("when")
            .is_some_and(|w| w.as_object().is_some_and(Map::is_empty))
    {
        map.remove("when");
    }
}

/// A number as a person writes it: no trailing zeros.
pub fn number(value: f64) -> String {
    if value.fract() == 0. {
        format!("{value:.0}")
    } else {
        let text = format!("{value:.2}");
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    }
}

/// A value as a row shows it.
pub fn shown(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Number(n)) => number(n.as_f64().unwrap_or(0.)),
        Some(Value::Bool(b)) => if *b { "yes" } else { "no" }.to_owned(),
        _ => String::new(),
    }
}

pub fn head(label: &str) -> Row {
    Row {
        label: label.to_owned(),
        value: String::new(),
        help: String::new(),
        kind: Kind::Head,
    }
}

fn row(label: &str, value: impl Into<String>, help: impl Into<String>, kind: Kind) -> Row {
    Row {
        label: label.to_owned(),
        value: value.into(),
        help: help.into(),
        kind,
    }
}

fn key(file: &Path, path: &[Seg]) -> Target {
    Target::Key(file.to_path_buf(), path.to_vec())
}

/// The recipe files of one kind in a mod folder, in name order.
pub fn recipes(folder: &Path, kind: &str) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder.join(kind))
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
}

pub fn stem(file: &Path) -> String {
    file.file_stem()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// The mod a recipe file belongs to (`<mod>/create/<kind>/<file>`).
pub fn mod_of(file: &Path) -> PathBuf {
    file.ancestors().nth(3).unwrap_or(file).to_path_buf()
}

pub fn mod_name(folder: &Path) -> String {
    shown(load(&folder.join("mod.json")).get("name"))
}

/// The folder mods of the mods folder, each with its name, in name order.
pub fn mod_folders(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut found: Vec<(String, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join("mod.json").is_file())
        .map(|p| {
            let name = mod_name(&p);
            let name = if name.is_empty() { stem(&p) } else { name };
            (name, p)
        })
        .collect();
    found.sort_by_key(|(name, _)| name.to_lowercase());
    found
}

/// Whether a recipe file reads right as written.
pub fn reads_right(file: &Path, kind: &str) -> bool {
    let text = std::fs::read(file).unwrap_or_default();
    let name = mod_name(&mod_of(file));
    match kind {
        recipe::ATTACKS => recipe::attack(&name, &stem(file), &text).is_ok(),
        recipe::SPELLS => recipe::spell(&name, &stem(file), &text).is_ok(),
        creator::tables::ITEMS => creator::tables::item(&text).is_ok(),
        creator::tables::TEXTS => creator::tables::text(&text).is_ok(),
        kind if creator::tables::TABLE_KINDS.contains(&kind) => {
            creator::tables::table(&text).is_ok()
        }
        _ => super::flow::plain_problem(&text).is_none(),
    }
}

/// A mod: what the game's Mods screen shows of it.
pub fn one_mod(folder: &Path) -> Vec<Row> {
    let file = folder.join("mod.json");
    let about = load(&file);
    vec![
        head("ON THE GAME'S MODS SCREEN"),
        row(
            "Name",
            shown(about.get("name")),
            "The mod's name on the game's Mods screen.",
            Kind::Text(key(&file, &[Seg::Key("name")]), 40, false),
        ),
        row(
            "Author",
            shown(about.get("author")),
            "Who made it.",
            Kind::Text(key(&file, &[Seg::Key("author")]), 40, false),
        ),
        row(
            "Version",
            shown(about.get("version")),
            "The mod's version, as you number it.",
            Kind::Text(key(&file, &[Seg::Key("version")]), 12, false),
        ),
        row(
            "Description",
            shown(about.get("description")),
            "One or two sentences on what the mod adds.",
            Kind::Text(key(&file, &[Seg::Key("description")]), 200, false),
        ),
    ]
}

/// An attack's line in a pick-list.
fn attack_detail(a: &creator::game::AttackInfo) -> String {
    format!(
        "{}{}, chosen {}{}",
        if a.air { "air" } else { "ground" },
        if a.finisher { " finisher" } else { "" },
        a.chosen,
        a.ability_name
            .as_ref()
            .map_or_else(String::new, |n| format!(", needs {n}"))
    )
}

/// The animation a recipe names, when the game's lists have it.
pub fn animation_of<'a>(
    pointer: Option<&Value>,
    game: &'a GameData,
) -> Option<&'a creator::game::AnimationInfo> {
    let number = match pointer? {
        Value::String(name) => {
            game.attacks
                .iter()
                .find(|a| a.name.eq_ignore_ascii_case(name))?
                .animation
        }
        other => other.as_u64()? as u16,
    };
    game.animations.iter().find(|a| a.number == number)
}

/// How long the animation a recipe names is, when the game's lists say.
fn animation_frames(pointer: Option<&Value>, game: &GameData) -> Option<u32> {
    animation_of(pointer, game).map(|a| a.frames)
}

/// The selection in words, for the middle of the window: its name, and a
/// few lines on what it is.
pub fn summary(sel: &Sel, game: &GameData, mods_dir: &Path) -> (String, Vec<String>) {
    match sel {
        Sel::None => (
            "Studio".into(),
            vec![
                "Make new attacks, spells, Keyblade changes and text changes without writing files by hand.".into(),
                format!("Your projects are kept in {}.", mods_dir.display()),
            ],
        ),
        Sel::Item(file) => {
            let v = load(file);
            let game_of = |key: &str| shown(v.get("game").and_then(|g| g.get(key)));
            let mut lines = vec![format!(
                "Changes the game's {} \"{}\".",
                game_of("kind").to_lowercase(),
                game_of("name")
            )];
            let stats = v.get("stats").and_then(Value::as_object);
            let changed: Vec<String> = stats
                .into_iter()
                .flatten()
                .map(|(k, n)| format!("{k} {}", shown(Some(n))))
                .collect();
            lines.push(if changed.is_empty() {
                "Its numbers are the game's own.".into()
            } else {
                format!("Numbers: {}.", changed.join(", "))
            });
            (title(file), lines)
        }
        Sel::Made(file) => {
            let make = super::flow::make_of(file);
            (
                title(file),
                vec![make.map_or_else(String::new, |m| {
                    format!("{}: {}.", m.title(), m.made_as())
                })],
            )
        }
        Sel::Text(file) => {
            let v = load(file);
            let n = v.get("texts").and_then(Value::as_array).map_or(0, Vec::len);
            (
                title(file),
                vec![
                    format!(
                        "Changes {n} of the game's texts (English, in the menus' message file)."
                    ),
                    "Each one keeps the game's own words beside it, one Delete away.".into(),
                ],
            )
        }
        Sel::Mod(folder) => {
            let (attacks, spells) = (
                recipes(folder, recipe::ATTACKS).len(),
                recipes(folder, recipe::SPELLS).len(),
            );
            let count = |n: usize, one: &str| match n {
                1 => format!("1 {one}"),
                n => format!("{n} {one}s"),
            };
            let name = mod_name(folder);
            (
                if name.is_empty() { stem(folder) } else { name },
                vec![
                    format!(
                        "A mod with {} and {}.",
                        count(attacks, "attack"),
                        count(spells, "spell")
                    ),
                    format!(
                        "Kept in the mods folder as \"{}\".",
                        stem(folder)
                    ),
                    "Play starts the game in a test room with only this project turned on."
                        .into(),
                ],
            )
        }
        Sel::Attack(file) | Sel::Hit(file, _) => {
            let v = load(file);
            let mut lines = Vec::new();
            let frames = animation_frames(v.get("animation"), game)
                .map_or_else(String::new, |f| format!(", {f} frames long"));
            lines.push(format!(
                "Plays a copy of the animation {}{frames}.",
                shown(v.get("animation"))
            ));
            let like = shown(v.get("like"));
            let detail = game
                .attacks
                .iter()
                .find(|a| a.name.eq_ignore_ascii_case(&like))
                .map_or_else(String::new, |a| format!(" ({})", attack_detail(a)));
            lines.push(format!(
                "Behaves like {like}{detail}, and is tried just before it."
            ));
            lines.push(match v.get("unlock").filter(|u| u.is_object()) {
                Some(unlock) => format!(
                    "Needs the new ability {} (AP {}).",
                    shown(unlock.get("ability")),
                    shown(unlock.get("ap").or(Some(&json!(1))))
                ),
                None => "Needs no ability: it is used by everyone with the mod on.".into(),
            });
            (title(file), lines)
        }
        Sel::Spell(file) => {
            let v = load(file);
            let like = shown(v.get("like"));
            let tier = v.get("tier").and_then(Value::as_u64).unwrap_or(1) as u8;
            let copied = game
                .spells
                .iter()
                .find(|s| s.like.eq_ignore_ascii_case(&like) && s.tier == tier);
            let mut lines = vec![match copied {
                Some(s) => format!(
                    "A new entry of the Magic menu that behaves and looks like {} ({like} tier {tier}).",
                    s.name
                ),
                None => format!(
                    "A new entry of the Magic menu that behaves and looks like {like} tier {tier}."
                ),
            }];
            let cost = match (v.get("cost"), copied) {
                (Some(cost), _) => shown(Some(cost)),
                (None, Some(s)) if s.cost == 255 => "all".to_owned(),
                (None, Some(s)) => s.cost.to_string(),
                (None, None) => "the copied spell's".to_owned(),
            };
            lines.push(format!(
                "Costs {cost} MP and hits at {}% of that spell's power.",
                shown(v.get("power").or(Some(&json!(100))))
            ));
            (title(file), lines)
        }
    }
}

pub fn tri(target: Target, at: Option<&Value>, label: &str, words: [&str; 2], help: &str) -> Row {
    row(
        label,
        match at.and_then(Value::as_bool) {
            None => "as copied",
            Some(true) => words[0],
            Some(false) => words[1],
        },
        help,
        Kind::Tri(target),
    )
}

/// One attack recipe.
pub fn attack(file: &Path, game: &GameData) -> Vec<Row> {
    let v = load(file);
    let mut animations: Vec<Opt> = Vec::new();
    let mut likes: Vec<Opt> = Vec::new();
    for a in &game.attacks {
        let frames = game
            .animations
            .iter()
            .find(|n| n.number == a.animation)
            .map_or_else(String::new, |n| format!(", {} frames long", n.frames));
        animations.push(Opt {
            label: a.name.clone(),
            detail: format!("that attack's animation{frames}"),
            value: json!(a.name),
        });
        likes.push(Opt {
            label: a.name.clone(),
            detail: attack_detail(a),
            value: json!(a.name),
        });
    }
    for n in game.animations.iter().filter(|n| n.attacks.is_empty()) {
        animations.push(Opt {
            label: format!("animation {}", n.number),
            detail: format!("{} frames long, not an attack's", n.frames),
            value: json!(n.number),
        });
    }
    let frames = animation_frames(v.get("animation"), game);
    let pick_or_type = |title: &str, options: Vec<Opt>, target: Target| {
        if options.is_empty() {
            Kind::Text(target, 40, true)
        } else {
            Kind::Pick {
                title: title.to_owned(),
                options,
                target,
            }
        }
    };
    let mut rows = vec![
        row(
            "Name",
            shown(v.get("name")),
            "The attack's name, for messages.",
            Kind::Text(key(file, &[Seg::Key("name")]), 24, false),
        ),
        row(
            "Animation",
            format!(
                "{}{}",
                shown(v.get("animation")),
                frames.map_or_else(String::new, |f| format!("  ({f} frames)"))
            ),
            "The animation it plays a copy of: another attack's, or any animation by number.",
            pick_or_type("ANIMATION", animations, key(file, &[Seg::Key("animation")])),
        ),
        row(
            "Behaves like",
            shown(v.get("like")),
            "The attack it starts as a copy of. The new attack is tried just before that one, so where both fit the new one is used.",
            pick_or_type("BEHAVES LIKE", likes, key(file, &[Seg::Key("like")])),
        ),
        row(
            "Speed",
            match v.get("speed").and_then(Value::as_f64) {
                Some(speed) => format!("{} x the game's", number(speed)),
                None => "the game's".to_owned(),
            },
            "How fast the animation plays. Left and Right change it; Delete goes back to the game's speed. The hit frames move with it.",
            Kind::Number {
                target: key(file, &[Seg::Key("speed")]),
                step: 0.05,
                range: [0.25, 4.],
                whole: false,
                base: 1.,
                clear: true,
                parent: None,
            },
        ),
        tri(
            key(file, &[Seg::Key("when"), Seg::Key("air")]),
            get(&v, &[Seg::Key("when"), Seg::Key("air")]),
            "In the air",
            ["in the air", "on the ground"],
            "Whether it is an air attack. Left and Right change it.",
        ),
        tri(
            key(file, &[Seg::Key("when"), Seg::Key("finisher")]),
            get(&v, &[Seg::Key("when"), Seg::Key("finisher")]),
            "Combo finisher",
            ["a combo's last hit", "before the last hit"],
            "Whether it ends a combo. Left and Right change it.",
        ),
    ];
    for (i, label) in ["Nearest target", "Farthest target"]
        .into_iter()
        .enumerate()
    {
        let path = [Seg::Key("when"), Seg::Key("distance"), Seg::At(i)];
        rows.push(row(
            label,
            match get(&v, &path) {
                Some(d) => shown(Some(d)),
                None => "as copied".to_owned(),
            },
            "How near and how far the target may be for this attack to be used. Delete goes back to the copied attack's.",
            Kind::Number {
                target: key(file, &path),
                step: 10.,
                range: [0., 5000.],
                whole: true,
                base: [0., 300.][i],
                clear: true,
                parent: Some((
                    vec![Seg::Key("when"), Seg::Key("distance")],
                    json!([0, 300]),
                )),
            },
        ));
    }
    rows.push(head("WHEN THE WEAPON HITS"));
    let hits = v
        .get("hits")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    for (i, hit) in hits.iter().enumerate() {
        let frame = |k: usize| shown(get(hit, &[Seg::Key("frames"), Seg::At(k)]));
        rows.push(row(
            &format!("Hit {}", i + 1),
            format!(
                "{} to {}, like {}",
                frame(0),
                frame(1),
                shown(hit.get("like")),
            ),
            "Open this hit: when it lands, what it copies and how strong it is.",
            Kind::Go(Sel::Hit(file.to_path_buf(), i)),
        ));
    }
    rows.push(row(
        "+ Add a hit",
        "",
        "Adds another window of frames in which the weapon hits (up to eight).",
        Kind::Do(Act::AddHit(file.to_path_buf())),
    ));
    rows.push(head("ABILITY"));
    let unlock = v.get("unlock").filter(|u| u.is_object());
    rows.push(row(
        "New ability",
        if unlock.is_some() { "yes" } else { "no" },
        "Yes: the mod adds an ability to the Abilities menu, and the attack is only used while the player has it turned on. No: the attack is always used.",
        Kind::Do(Act::ToggleUnlock(file.to_path_buf())),
    ));
    if let Some(unlock) = unlock {
        rows.push(row(
            "Ability name",
            shown(unlock.get("ability")),
            "Its name in the Abilities menu. Attacks of one mod with the same ability name share one ability.",
            Kind::Text(key(file, &[Seg::Key("unlock"), Seg::Key("ability")]), 24, false),
        ));
        rows.push(row(
            "Help text",
            shown(unlock.get("help")),
            "The line the Abilities menu shows for it.",
            Kind::Text(
                key(file, &[Seg::Key("unlock"), Seg::Key("help")]),
                120,
                false,
            ),
        ));
        rows.push(row(
            "AP cost",
            shown(unlock.get("ap").or(Some(&json!(1)))),
            "What it costs to turn on.",
            Kind::Number {
                target: key(file, &[Seg::Key("unlock"), Seg::Key("ap")]),
                step: 1.,
                range: [0., 99.],
                whole: true,
                base: 1.,
                clear: false,
                parent: None,
            },
        ));
    }
    rows.push(head(""));
    rows.push(row(
        "Delete this attack",
        "",
        "Takes the attack out of the mod. Press it twice.",
        Kind::Do(Act::DeleteFile(file.to_path_buf())),
    ));
    rows
}

/// One hit window of an attack recipe.
pub fn hit(file: &Path, index: usize, game: &GameData) -> Vec<Row> {
    let v = load(file);
    let at = [Seg::Key("hits"), Seg::At(index)];
    let Some(hit) = get(&v, &at) else {
        return vec![head("This hit is gone.")];
    };
    let path =
        |more: &[Seg]| -> Vec<Seg> { at.iter().copied().chain(more.iter().copied()).collect() };
    let long = animation_frames(v.get("animation"), game).map_or_else(String::new, |f| {
        format!(" The animation is {f} frames long.")
    });
    let mut options = Vec::new();
    for a in &game.attacks {
        for (k, h) in a.hits.iter().enumerate() {
            options.push(Opt {
                label: if k == 0 {
                    a.name.clone()
                } else {
                    format!("{}#{}", a.name, k + 1)
                },
                detail: format!(
                    "hits on frames {} to {}{}",
                    h.frames[0],
                    h.frames[1],
                    h.power.map_or_else(String::new, |p| format!(", power {p}"))
                ),
                value: json!(if k == 0 {
                    a.name.clone()
                } else {
                    format!("{}#{}", a.name, k + 1)
                }),
            });
        }
    }
    // The power of the hit it copies, where the lists give it.
    let copied = hit.get("like").and_then(Value::as_str).and_then(|like| {
        let (name, which) = match like.rsplit_once('#') {
            Some((name, which)) => (name, which.parse::<usize>().ok()?),
            None => (like, 1),
        };
        game.attacks
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(name))?
            .hits
            .get(which.checked_sub(1)?)?
            .power
    });
    let frames = |k: usize, label: &str| {
        row(
            label,
            shown(get(hit, &[Seg::Key("frames"), Seg::At(k)])),
            format!(
                "Counted in sixtieths of a second from the start of the animation, as the game has it.{long}"
            ),
            Kind::Number {
                target: key(file, &path(&[Seg::Key("frames"), Seg::At(k)])),
                step: 1.,
                range: [0., 30_000.],
                whole: true,
                base: 0.,
                clear: false,
                parent: None,
            },
        )
    };
    let like = key(file, &path(&[Seg::Key("like")]));
    let mut rows = vec![
        frames(0, "First frame"),
        frames(1, "Last frame"),
        row(
            "Copies the hit of",
            shown(hit.get("like")),
            "The existing hit it copies: its knockback, its effect and everything not set here.",
            if options.is_empty() {
                Kind::Text(like, 40, true)
            } else {
                Kind::Pick {
                    title: "COPIES THE HIT OF".into(),
                    options,
                    target: like,
                }
            },
        ),
        row(
            "Power",
            match hit.get("power") {
                Some(power) => shown(Some(power)),
                None => match copied {
                    Some(power) => format!("as copied ({power})"),
                    None => "as copied".to_owned(),
                },
            },
            "How strong the hit is. Delete goes back to the copied hit's.",
            Kind::Number {
                target: key(file, &path(&[Seg::Key("power")])),
                step: 10.,
                range: [0., 65_535.],
                whole: true,
                base: f64::from(copied.unwrap_or(100)),
                clear: true,
                parent: None,
            },
        ),
    ];
    if v.get("hits")
        .and_then(Value::as_array)
        .is_some_and(|h| h.len() > 1)
    {
        rows.push(head(""));
        rows.push(row(
            "Delete this hit",
            "",
            "Takes this hit out of the attack.",
            Kind::Do(Act::DeleteHit(file.to_path_buf(), index)),
        ));
    }
    rows
}

/// One spell recipe.
pub fn spell(file: &Path, game: &GameData) -> Vec<Row> {
    let v = load(file);
    let like = v.get("like").and_then(Value::as_str).unwrap_or("");
    let tier = v.get("tier").and_then(Value::as_u64).unwrap_or(1) as u8;
    let copied = game
        .spells
        .iter()
        .find(|s| s.like.eq_ignore_ascii_case(like) && s.tier == tier);
    let options: Vec<Opt> = game
        .spells
        .iter()
        .map(|s| Opt {
            label: s.name.clone(),
            detail: format!(
                "{} tier {}, MP {}",
                s.like,
                s.tier,
                if s.cost == 255 {
                    "all".to_owned()
                } else {
                    s.cost.to_string()
                }
            ),
            value: json!({"like": s.like, "tier": s.tier}),
        })
        .collect();
    let mut rows = vec![
        row(
            "Name",
            shown(v.get("name")),
            "The spell's name in the Magic menu, up to 16 characters.",
            Kind::Text(key(file, &[Seg::Key("name")]), 16, false),
        ),
        row(
            "Behaves and looks like",
            match copied {
                Some(s) => format!("{} ({like} tier {tier})", s.name),
                None => format!("{like} tier {tier}"),
            },
            "The game's spell it copies: how it behaves, its animation and its effects.",
            if options.is_empty() {
                Kind::Text(key(file, &[Seg::Key("like")]), 12, false)
            } else {
                Kind::Pick {
                    title: "BEHAVES AND LOOKS LIKE".into(),
                    options,
                    target: Target::Merge(file.to_path_buf()),
                }
            },
        ),
        row(
            "MP cost",
            match (v.get("cost"), copied) {
                (Some(cost), _) => shown(Some(cost)),
                (None, Some(s)) if s.cost == 255 => "as copied (all MP)".to_owned(),
                (None, Some(s)) => format!("as copied ({})", s.cost),
                (None, None) => "as copied".to_owned(),
            },
            "What a cast costs. 255 uses all MP, as Cure does. Delete goes back to the copied spell's.",
            Kind::Number {
                target: key(file, &[Seg::Key("cost")]),
                step: 1.,
                range: [0., 255.],
                whole: true,
                base: copied.map_or(10., |s| f64::from(s.cost)),
                clear: true,
                parent: None,
            },
        ),
        row(
            "Power",
            match v.get("power") {
                Some(power) => format!("{}% of the copied", shown(Some(power))),
                None => "as copied".to_owned(),
            },
            "Its damage (or healing) against the copied spell's: 200 is twice as strong. Delete goes back to 100.",
            Kind::Number {
                target: key(file, &[Seg::Key("power")]),
                step: 10.,
                range: [0., 1000.],
                whole: true,
                base: 100.,
                clear: true,
                parent: None,
            },
        ),
    ];
    let behaviour = recipe::BEHAVIOURS
        .iter()
        .find(|b| b.name.eq_ignore_ascii_case(like));
    if let Some(behaviour) = behaviour.filter(|b| !b.numbers.is_empty()) {
        rows.push(head("HOW IT RUNS"));
        for &(name, _, meaning) in behaviour.numbers {
            let games = copied
                .and_then(|s| s.numbers.iter().find(|n| n.0 == name))
                .map(|n| f64::from(n.1));
            let path = [Seg::Key("numbers"), Seg::Key(name)];
            let base = games.unwrap_or(0.);
            rows.push(row(
                name,
                match (get(&v, &path), games) {
                    (Some(own), Some(games)) => {
                        format!("{}  (game: {})", shown(Some(own)), number(games))
                    }
                    (Some(own), None) => shown(Some(own)),
                    (None, Some(games)) => format!("as copied ({})", number(games)),
                    (None, None) => "as copied".to_owned(),
                },
                format!("This is {meaning}. Delete goes back to the copied spell's."),
                Kind::Number {
                    target: key(file, &path),
                    step: if base >= 100. { 10. } else { 1. },
                    range: [0., 100_000.],
                    whole: true,
                    base,
                    clear: true,
                    parent: None,
                },
            ));
        }
    }
    rows.push(head(""));
    rows.push(row(
        "Delete this spell",
        "",
        "Takes the spell out of the mod. Press it twice.",
        Kind::Do(Act::DeleteFile(file.to_path_buf())),
    ));
    rows
}

/// A new item recipe for one of the game's items: its own values written
/// in (`game`), so the recipe changes only what is set later.
pub fn item_recipe(item: &creator::game::ItemInfo) -> Value {
    json!({
        "name": item.name,
        "item": item.id,
        "description": item.description,
        "stats": {},
        "game": {
            "kind": creator::game::item_kind(item.kind),
            "name": item.name,
            "description": item.description,
            "stat": item.row.as_ref().map_or(0, |r| r[0]),
            "name_text": item.name_text,
            "description_text": item.description_text,
            "row": item.row.clone().unwrap_or_default(),
        }
    })
}

/// The game's own value of a number an item recipe can change.
pub fn item_base(v: &Value, field: &str) -> Option<i64> {
    let at = creator::tables::STAT_FIELDS
        .iter()
        .position(|f| *f == field)?;
    v.get("game")?.get("row")?.get(at)?.as_i64()
}

/// One item recipe: the Keyblade and item editor.
pub fn item(file: &Path, game: &GameData) -> Vec<Row> {
    let v = load(file);
    let mut items: Vec<Opt> = game
        .items
        .iter()
        .filter(|i| i.row.is_some() && !i.name.is_empty())
        .map(|i| Opt {
            label: i.name.clone(),
            detail: creator::game::item_kind(i.kind).to_owned(),
            value: item_recipe(i),
        })
        .collect();
    items.sort_by_key(|o| (o.detail != "Keyblade", o.label.clone()));
    let was = |key: &str| shown(v.get("game").and_then(|g| g.get(key)));
    let mut rows = vec![head("THE ITEM")];
    rows.push(row(
        "Item",
        format!("{} ({})", was("name"), was("kind")),
        "Which of the game's items this changes. Picking another starts over from that item's own values.",
        if items.is_empty() {
            Kind::Head
        } else {
            Kind::Pick {
                title: "WHICH ITEM".into(),
                options: items,
                target: Target::Whole(file.to_path_buf()),
            }
        },
    ));
    rows.push(row(
        "Name",
        shown(v.get("name")),
        format!("The name in the menus. The game's own: {}.", was("name")),
        Kind::Text(key(file, &[Seg::Key("name")]), 40, false),
    ));
    rows.push(row(
        "Description",
        shown(v.get("description")),
        format!(
            "The line under it in the menus. The game's own: {}",
            was("description")
        ),
        Kind::Text(key(file, &[Seg::Key("description")]), 200, false),
    ));
    rows.push(head("NUMBERS"));
    let numbers = [
        (
            "Strength",
            "strength",
            "Attack",
            "How hard it hits: added to Sora's Strength while it is equipped.",
        ),
        (
            "Magic",
            "magic",
            "Magic",
            "Added to Sora's Magic while it is equipped: spells hit harder.",
        ),
        (
            "AP",
            "ap",
            "AbilityPoints",
            "Ability points it adds while equipped.",
        ),
    ];
    for (label, name, field, help) in numbers {
        let base = item_base(&v, field).unwrap_or(0);
        let now = v
            .get("stats")
            .and_then(|s| s.get(name))
            .and_then(Value::as_i64);
        let value = match now {
            Some(n) if n != base => format!("{n}  (game: {base})"),
            _ => format!("{base}"),
        };
        rows.push(row(
            label,
            value,
            format!("{help} Left and Right change it; Delete puts back the game's {base}."),
            Kind::Number {
                target: key(file, &[Seg::Key("stats"), Seg::Key(name)]),
                step: 1.,
                range: [0., 255.],
                whole: true,
                base: base as f64,
                clear: true,
                parent: None,
            },
        ));
    }
    let base_ability = item_base(&v, "Ability").unwrap_or(0);
    let ability_now = v
        .get("stats")
        .and_then(|s| s.get("ability"))
        .and_then(Value::as_i64)
        .unwrap_or(base_ability);
    let name_of = |id: i64| {
        if id == 0 {
            "none".to_owned()
        } else {
            game.abilities
                .iter()
                .find(|a| i64::from(a.id) == id)
                .map_or_else(|| format!("ability {id}"), |a| a.name.clone())
        }
    };
    let mut abilities: Vec<Opt> = vec![Opt {
        label: "No ability".into(),
        detail: String::new(),
        value: json!(0),
    }];
    abilities.extend(game.abilities.iter().map(|a| Opt {
        label: a.name.clone(),
        detail: format!("{} ability, {} AP", a.kind, a.ap),
        value: json!(a.id),
    }));
    rows.push(row(
        "Ability",
        if ability_now == base_ability {
            name_of(ability_now)
        } else {
            format!(
                "{}  (game: {})",
                name_of(ability_now),
                name_of(base_ability)
            )
        },
        "The ability it gives while equipped.",
        Kind::Pick {
            title: "ABILITY".into(),
            options: abilities,
            target: key(file, &[Seg::Key("stats"), Seg::Key("ability")]),
        },
    ));
    rows.push(head("THE RECIPE"));
    rows.push(row(
        "Delete this change",
        "",
        "Press twice: the item goes back to the game's own.",
        Kind::Do(Act::DeleteFile(file.to_path_buf())),
    ));
    rows
}

/// One text recipe: the text and menu editor.
pub fn text(file: &Path, _game: &GameData) -> Vec<Row> {
    let v = load(file);
    let mut rows = vec![
        head("TEXT CHANGES"),
        row(
            "Name",
            shown(v.get("name")),
            "What this set of changes is called in the Studio.",
            Kind::Text(key(file, &[Seg::Key("name")]), 40, false),
        ),
    ];
    let texts = v
        .get("texts")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    for (i, t) in texts.iter().enumerate() {
        let was = shown(t.get("was"));
        let label: String = if was.is_empty() {
            format!("Text {}", shown(t.get("id")))
        } else {
            was.chars().take(18).collect()
        };
        rows.push(row(
            &label,
            shown(t.get("text")),
            format!(
                "The game's own: \"{was}\" (text {}). Enter to type the new words; Delete puts back the game's own.",
                shown(t.get("id"))
            ),
            Kind::Text(
                key(file, &[Seg::Key("texts"), Seg::At(i), Seg::Key("text")]),
                400,
                false,
            ),
        ));
    }
    rows.push(row(
        "+ Change another text",
        "",
        "Search all of the game's text, and pick the one to change.",
        Kind::Do(Act::AddText(file.to_path_buf())),
    ));
    rows.push(head("THE RECIPE"));
    rows.push(row(
        "Delete these changes",
        "",
        "Press twice: every text here goes back to the game's own.",
        Kind::Do(Act::DeleteFile(file.to_path_buf())),
    ));
    rows
}
