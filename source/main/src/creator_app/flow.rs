//! The universal creation flow (docs/creator-kit.md): one linear path for
//! every kind of thing a mod can hold. Choose a kind, then walk the same
//! steps for each one (Basics, Stats, Effects, Animation, Hitboxes where
//! they apply, Test, Publish), each a short page with "Show more" for every
//! detailed control. Play stays one click away on every step. Each step
//! says plainly whether what it sets reaches the game.
//! [rewrite design: the original has no such tool]
use super::theme::{self, Btn, Ctx, Icon, grow};
use super::{
    Act, Field, GameData, Kind, Kit, Layout, Opt, Purpose, Rect, Row, Seg, Sel, Target, Ui, inside,
    pages, recipe, tables,
};
use crate::launcher::paint::Face;
use creator::game::TableRow;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

/// Room replacements (`create/maps/<name>.json`: the room and the file put
/// in the mod's `files` for it).
pub const MAPS: &str = "create/maps";
/// Music and sound replacements, the same way.
pub const SOUNDS: &str = "create/sounds";
/// Cutscene plans: nothing of them reaches the game yet.
pub const CUTSCENES: &str = "create/cutscenes";

/// The kinds of thing a mod can make.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Make {
    Item,
    Keyblade,
    Ability,
    Magic,
    Enemy,
    Character,
    Drive,
    Limit,
    Summon,
    Map,
    Cutscene,
    Sound,
    Text,
}

/// Every kind, in the type picker's order.
pub const ALL: [Make; 13] = [
    Make::Item,
    Make::Keyblade,
    Make::Ability,
    Make::Magic,
    Make::Enemy,
    Make::Character,
    Make::Drive,
    Make::Limit,
    Make::Summon,
    Make::Map,
    Make::Sound,
    Make::Cutscene,
    Make::Text,
];

/// The steps every kind shares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Basics,
    Stats,
    Effects,
    Animation,
    Hitboxes,
    /// The move builder: stage, timeline, presets and inspector in one
    /// (an ability's or a spell's animation, hits, effects, sounds...).
    Move,
    Test,
    Publish,
}

impl Step {
    pub fn word(self) -> &'static str {
        match self {
            Step::Basics => "Basics",
            Step::Stats => "Stats",
            Step::Effects => "Effects",
            Step::Animation => "Animation",
            Step::Hitboxes => "Hitboxes",
            Step::Move => "Move",
            Step::Test => "Test",
            Step::Publish => "Publish",
        }
    }
}

/// Whether what a step sets reaches the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// Seen working in the game in a test.
    Game,
    /// The game's loader makes it into the game's files and the Studio's
    /// check builds it against the install; not watched in play yet.
    Untried,
    /// Kept in the project, not in the game yet: why.
    Not(&'static str),
    /// Nothing of this kind is set at this step: why.
    Unused(&'static str),
}

/// The flow open on one thing of the project.
#[derive(Clone, Debug, PartialEq)]
pub struct Flow {
    pub make: Make,
    pub file: PathBuf,
    /// The place in `make.steps()`.
    pub step: usize,
    /// "Show more" is open.
    pub more: bool,
}

impl Flow {
    pub fn step(&self) -> Step {
        let steps = self.make.steps();
        steps[self.step.min(steps.len() - 1)]
    }
}

impl Make {
    pub fn title(self) -> &'static str {
        match self {
            Make::Item => "Items & potions",
            Make::Keyblade => "Keyblades",
            Make::Ability => "Abilities",
            Make::Magic => "Magic",
            Make::Enemy => "Enemies & bosses",
            Make::Character => "Characters & forms",
            Make::Drive => "Drives",
            Make::Limit => "Limits",
            Make::Summon => "Summons",
            Make::Map => "Maps",
            Make::Cutscene => "Cutscenes",
            Make::Sound => "Music & sound effects",
            Make::Text => "Menus & text",
        }
    }

    /// One thing of the kind, in words.
    pub fn one(self) -> &'static str {
        match self {
            Make::Item => "item",
            Make::Keyblade => "Keyblade",
            Make::Ability => "ability",
            Make::Magic => "spell",
            Make::Enemy => "enemy",
            Make::Character => "character",
            Make::Drive => "Drive form",
            Make::Limit => "limit",
            Make::Summon => "summon",
            Make::Map => "map",
            Make::Cutscene => "cutscene",
            Make::Sound => "sound",
            Make::Text => "text change",
        }
    }

    /// The line on its card in the type picker.
    pub fn line(self) -> &'static str {
        match self {
            Make::Item => "Name, description, icon, numbers and a potion's effect",
            Make::Keyblade => "Name, model, Strength, Magic and the ability it gives",
            Make::Ability => "A new ability with its own move: when, how hard, animation, hits",
            Make::Magic => "A new spell: cost, power, tiers, reach, effect, animation, voice",
            Make::Enemy => "HP, level, weaknesses, EXP and drops",
            Make::Character => "Starting HP, MP, Strength, Magic, Defense, slots",
            Make::Drive => "Each level's EXP and the ability it gives",
            Make::Limit => "Name and MP cost of a team attack",
            Make::Summon => "Name and cost of a summon's command",
            Make::Map => "Put your own map file in place of a room",
            Make::Sound => "Put your own track or sound bank in place of one",
            Make::Cutscene => "Plan a scene: the Studio cannot write one yet",
            Make::Text => "Any word of the menus, names and help",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Make::Item => Icon::Box,
            Make::Keyblade => Icon::Keyblade,
            Make::Ability => Icon::Star,
            Make::Magic => Icon::Spell,
            Make::Enemy => Icon::Boss,
            Make::Character => Icon::Outfit,
            Make::Drive => Icon::Shield,
            Make::Limit => Icon::Attack,
            Make::Summon => Icon::Profile,
            Make::Map => Icon::Map,
            Make::Cutscene => Icon::Image,
            Make::Sound => Icon::Audio,
            Make::Text => Icon::Text,
        }
    }

    /// The recipe folder of the kind.
    pub fn folder(self) -> &'static str {
        match self {
            Make::Item | Make::Keyblade => tables::ITEMS,
            Make::Ability => recipe::ATTACKS,
            Make::Magic => recipe::SPELLS,
            Make::Enemy => tables::ENEMIES,
            Make::Character => tables::CHARACTERS,
            Make::Drive => tables::DRIVES,
            Make::Limit => tables::LIMITS,
            Make::Summon => tables::SUMMONS,
            Make::Map => MAPS,
            Make::Cutscene => CUTSCENES,
            Make::Sound => SOUNDS,
            Make::Text => tables::TEXTS,
        }
    }

    /// What making one does to the game, in words.
    pub fn made_as(self) -> &'static str {
        match self {
            Make::Ability => "A new ability and its move, added to the game",
            Make::Magic => "A new spell, added to the Magic menu",
            Make::Item | Make::Keyblade => {
                "A new item of its own, or a change to one of the game's"
            }
            Make::Enemy => "A new enemy of its own, or a change to one of the game's",
            Make::Character => "Changes a character's starting record",
            Make::Drive => "Changes a Drive form's levels",
            Make::Limit => "Changes a limit's command: its name and cost",
            Make::Summon => "Changes the command of a summon's team attack: its name and cost",
            Make::Map | Make::Sound => "Your file in place of the game's, through the mod's files",
            Make::Cutscene => "A plan kept in the project; nothing of it reaches the game yet",
            Make::Text => "Changes the game's own words",
        }
    }

    /// The card's mark: how much of it reaches the game.
    pub fn badge(self) -> (&'static str, u32) {
        match self {
            Make::Ability | Make::Magic => ("New, works in game", theme::GOOD),
            Make::Cutscene => ("Plan only", theme::FAINT),
            Make::Map | Make::Sound => ("Your file", theme::SKY),
            _ => ("Changes the game's", theme::SKY),
        }
    }

    /// Its steps; an ability and a spell are built in one Move step (the
    /// move builder) in place of Effects, Animation and Hitboxes.
    pub fn steps(self) -> Vec<Step> {
        if matches!(self, Make::Ability | Make::Magic) {
            return vec![
                Step::Basics,
                Step::Stats,
                Step::Move,
                Step::Test,
                Step::Publish,
            ];
        }
        vec![
            Step::Basics,
            Step::Stats,
            Step::Effects,
            Step::Animation,
            Step::Test,
            Step::Publish,
        ]
    }

    /// Whether what `step` sets reaches the game, from what has been tried
    /// (docs/creator-kit.md, the task records).
    pub fn reach(self, step: Step) -> Reach {
        use Make::*;
        use Step::*;
        match (self, step) {
            (_, Test | Publish) => Reach::Game,
            // T754: each track says for itself (the builder's badges).
            (Ability | Magic, Move) => Reach::Game,
            (_, Move) => Reach::Unused("only abilities and spells are built as moves"),
            // T736-T740: made, chosen and hitting in the test rooms.
            (Ability, _) => Reach::Game,
            // T749: a created spell cast with Thunder's pose, Blizzard's
            // effect file and its tier 3 cost.
            (Magic, Basics | Stats | Effects | Animation) => Reach::Game,
            (Magic, Hitboxes) => Reach::Untried,
            // T749: a new Keyblade equipped in the test room with its own
            // Strength and an ability a mod's attack makes.
            (Keyblade, Basics | Stats | Effects) => Reach::Game,
            (Item, Basics | Stats | Effects) => Reach::Untried,
            (Item, Animation) => Reach::Not(
                "an item has no animation or sound of its own in the game's tables; using one plays the game's",
            ),
            (Keyblade, Animation) => Reach::Not(
                "a Keyblade swings with Sora's own animations; new swings are made as Abilities",
            ),
            // T748: a Shadow's HP and Sora's starting HP and MP, seen in
            // the test room's log with a mod made of these recipes.
            (Enemy | Character, Basics | Stats) => Reach::Game,
            // T749: Comet started at the recipe's cost in the party limit
            // tour.
            (Limit, Stats) => Reach::Game,
            // T749: Limit Form taken at a recipe's Drive cost of 1.
            (Drive, Stats) => Reach::Game,
            (Drive | Limit | Summon, Basics | Stats) => Reach::Untried,
            (Enemy | Drive, Effects) => Reach::Untried,
            (Character, Effects) => Reach::Untried,
            (Limit | Summon, Effects) => Reach::Not(
                "its damage is in the attack rows its program hits with, and which rows each one uses is not mapped yet",
            ),
            (Enemy, Animation) => Reach::Not(
                "an enemy's moves are its AI script and motion files, which the Studio does not write yet",
            ),
            (Character, Animation) => Reach::Not(
                "a character's moves are its motion files, which the Studio does not write yet; a look of your own is imported on Basics",
            ),
            (Drive, Animation) => Reach::Not(
                "a form's moves are its own motion set, which the Studio does not write yet",
            ),
            (Limit | Summon, Animation) => {
                Reach::Not("a limit's or summon's animation is part of its own program")
            }
            (Map | Sound, Basics) => Reach::Untried,
            (Map, _) => Reach::Unused("a map is one file made in another program"),
            (Sound, _) => Reach::Unused("a sound is one file made in another program"),
            (Cutscene, _) => Reach::Not(
                "the Studio has no writer for the game's event scripts yet; this keeps your plan with the project",
            ),
            // T749: "Attack" read "Strike" in the command menu.
            (Text, Basics) => Reach::Game,
            (Text, _) => Reach::Unused("a text change has no numbers, effects or animation"),
            (_, Hitboxes) => Reach::Unused("nothing of this kind hits"),
        }
    }
}

/// The kind of a recipe file, from its folder (and, for items, whether the
/// game's own item is a Keyblade).
pub fn make_of(file: &Path) -> Option<Make> {
    let folder = file.parent()?.file_name()?.to_str()?.to_owned();
    let kind = format!("create/{folder}");
    if kind == tables::ITEMS {
        let v = pages::load(file);
        let keyblade = v
            .get("game")
            .and_then(|g| g.get("kind"))
            .and_then(Value::as_str)
            .is_some_and(|k| k.eq_ignore_ascii_case("keyblade"));
        return Some(if keyblade { Make::Keyblade } else { Make::Item });
    }
    ALL.iter()
        .copied()
        .filter(|m| *m != Make::Keyblade)
        .find(|m| m.folder() == kind)
}

/// The recipe kind (folder) of a file, as the Studio's checks name it.
pub fn kind_of(file: &Path) -> Option<&'static str> {
    make_of(file).map(Make::folder)
}

/// The selection a thing is shown as.
pub fn sel_of(make: Make, file: PathBuf) -> Sel {
    match make {
        Make::Ability => Sel::Attack(file),
        Make::Magic => Sel::Spell(file),
        Make::Item | Make::Keyblade => Sel::Item(file),
        Make::Text => Sel::Text(file),
        _ => Sel::Made(file),
    }
}

/// Every thing of a project, kind by kind.
pub fn things(folder: &Path) -> Vec<(Make, PathBuf)> {
    let mut seen: Vec<&str> = Vec::new();
    let mut out = Vec::new();
    for make in ALL {
        let kind = make.folder();
        if seen.contains(&kind) {
            continue;
        }
        seen.push(kind);
        for file in pages::recipes(folder, kind) {
            if let Some(make) = make_of(&file) {
                out.push((make, file));
            }
        }
    }
    out
}

/// A plan or replacement recipe as written: a block with a name.
pub fn plain_problem(text: &[u8]) -> Option<String> {
    let text = text.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(text);
    match serde_json::from_slice::<Value>(text) {
        Ok(Value::Object(map)) if map.get("name").and_then(Value::as_str).is_some() => None,
        Ok(_) => Some("The recipe needs a \"name\".".into()),
        Err(e) => Some(format!("The recipe is not JSON as written ({e}).")),
    }
}

/// A free name for a new thing: "New Ability", then "New Ability 2"...
fn free_name(folder: &Path, kind: &str, base: &str) -> String {
    let taken = |name: &str| {
        folder
            .join(kind)
            .join(format!("{}.json", creator::kit::slug(name)))
            .exists()
    };
    (1..)
        .map(|n| {
            if n == 1 {
                base.to_owned()
            } else {
                format!("{base} {n}")
            }
        })
        .find(|name| !taken(name))
        .unwrap_or_else(|| base.to_owned())
}

/// A table recipe that starts as a copy of `row`.
fn table_recipe(name: &str, list: &str, row: &TableRow) -> Value {
    let mut v = json!({
        "name": name,
        "list": list,
        "records": [row.record],
        "game": [row.record],
    });
    if let Some((id, text)) = &row.text {
        v["texts"] = json!([{ "id": id, "text": text, "was": text }]);
    }
    v
}

/// Makes an enemy recipe a new enemy: based on its record's row, with a
/// row of its own after the game's highest and the project's other new
/// enemies' (`keep`: the row it already has).
fn new_enemy_row(v: &mut Value, folder: &Path, game: &GameData, keep: Option<i64>) {
    let base = v
        .get("game")
        .and_then(|g| g.get(0))
        .and_then(|r| r.get("Id"))
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let taken: Vec<i64> = pages::recipes(folder, tables::ENEMIES)
        .iter()
        .filter_map(|f| {
            pages::get(
                &pages::load(f),
                &[Seg::Key("records"), Seg::At(0), Seg::Key("Id")],
            )?
            .as_i64()
        })
        .chain(
            game.tables
                .enemies
                .iter()
                .filter_map(|r| r.record.get("Id")?.as_i64()),
        )
        .collect();
    let id = keep.unwrap_or_else(|| {
        let first = taken.iter().copied().max().unwrap_or(0) + 1;
        (first..).find(|n| !taken.contains(n)).unwrap_or(first)
    });
    v["new"] = json!(true);
    v["base"] = json!(base);
    v["records"][0]["Id"] = json!(id);
}

/// A Drive recipe for one form of the game's Drive table.
fn drive_recipe(game: &GameData, name: &str, form: &str, levels: &[Map<String, Value>]) -> Value {
    let mut v = json!({
        "name": name,
        "list": "fmlv",
        "records": { form: levels },
        "game": { form: levels },
    });
    // The form's command, whose cost is the Drive gauge it takes.
    if let Some((_, command)) = game.tables.form_commands.iter().find(|(f, _)| f == form) {
        v["also"] = json!([{
            "list": "cmd",
            "records": [command.record],
            "game": [command.record],
        }]);
    }
    v
}

/// The game's own record of an item, for the item editor's Show more.
fn item_entry(game: &GameData, id: u16) -> Option<Value> {
    game.tables
        .items
        .iter()
        .find(|r| r.get("Id").and_then(Value::as_u64) == Some(u64::from(id)))
        .map(|r| Value::Object(r.clone()))
}

/// A new item recipe for one of the game's items, with its whole record.
pub fn item_value(game: &GameData, item: &creator::game::ItemInfo) -> Value {
    let mut v = pages::item_recipe(item);
    if let Some(entry) = item_entry(game, item.id) {
        v["game"]["entry"] = entry;
        v["entry"] = json!({});
    }
    v
}

/// The game's item a new item starts from: its kind (`creator::game::
/// item_kind`), the item wanted first (another of the kind when the game
/// has none of that name), and what the new one is called.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemStart {
    pub kind: u8,
    pub like: &'static str,
    pub title: &'static str,
}

/// The first thing of a kind, made from a sensible original of the game
/// so a beginner changes only what they mean to (an item from the game's
/// item `start` names: a Potion, the Kingdom Key, an armor...). The new
/// file, or why not.
pub fn starter_like(
    make: Make,
    folder: &Path,
    game: &GameData,
    start: Option<ItemStart>,
) -> Result<Value, String> {
    let missing = || "the game's lists are not read yet (or the game was not found)".to_owned();
    let kind = make.folder();
    let t = &game.tables;
    Ok(match make {
        Make::Ability => {
            let name = free_name(folder, kind, "New Ability");
            let mut v: Value =
                serde_json::from_str(&recipe::starter_attack(&name)).map_err(|e| e.to_string())?;
            v["unlock"] = json!({ "ability": name, "help": "A new move of your own.", "ap": 2 });
            // A move that does something at once on Play: the Keyblade's
            // whoosh as its hit lands (bank 500 is loaded wherever Sora is).
            v["sounds"] = json!([{ "file": super::builder::KEYBLADE_BANK, "bank": 500,
                "sound": 53, "frames": [15, 45] }]);
            v
        }
        Make::Magic => {
            let name = free_name(folder, kind, "New Spell");
            let name: String = name.chars().take(16).collect();
            serde_json::from_str(&recipe::starter_spell(&name)).map_err(|e| e.to_string())?
        }
        Make::Item | Make::Keyblade => {
            let (item_kind, wanted) = match start {
                Some(s) => (s.kind, s.like),
                None if make == Make::Keyblade => (2, "Kingdom Key"),
                None => (0, "Potion"),
            };
            let named = |i: &&creator::game::ItemInfo| !i.name.is_empty();
            let of_kind = |i: &&creator::game::ItemInfo| i.kind == item_kind;
            // The item named, else one of its kind (one with numbers first:
            // equipment has them).
            let item = game
                .items
                .iter()
                .find(|i| of_kind(i) && i.name == wanted)
                .or_else(|| {
                    game.items
                        .iter()
                        .filter(named)
                        .find(|i| of_kind(i) && i.row.is_some())
                })
                .or_else(|| game.items.iter().filter(named).find(of_kind))
                .ok_or_else(missing)?;
            let mut v = item_value(game, item);
            v["new"] = json!(true);
            let base = match start {
                Some(s) => s.title.to_owned(),
                None => format!("New {}", make.one()),
            };
            v["name"] = json!(free_name(folder, kind, &base));
            v
        }
        Make::Text => json!({
            "name": free_name(folder, kind, "Text changes"),
            "file": "sys",
            "texts": [],
        }),
        Make::Enemy => {
            let row = t
                .enemies
                .iter()
                .find(|r| r.record.get("Id").and_then(Value::as_i64) == Some(34))
                .or_else(|| t.enemies.first())
                .ok_or_else(missing)?;
            let mut v = table_recipe(
                &free_name(folder, kind, &format!("New {}", row.label)),
                "enmp",
                row,
            );
            new_enemy_row(&mut v, folder, game, None);
            v
        }
        Make::Character => {
            let row = t.characters.first().ok_or_else(missing)?;
            table_recipe(
                &free_name(folder, kind, &format!("{} changes", row.label)),
                "plrp",
                row,
            )
        }
        Make::Drive => {
            let (form, levels) = t
                .forms
                .iter()
                .find(|(f, _)| f == "Valor")
                .or_else(|| t.forms.first())
                .ok_or_else(missing)?;
            drive_recipe(
                game,
                &free_name(folder, kind, &format!("{form} levels")),
                form,
                levels,
            )
        }
        Make::Limit | Make::Summon => {
            let rows = if make == Make::Limit {
                &t.limits
            } else {
                &t.summons
            };
            let row = rows.first().ok_or_else(missing)?;
            table_recipe(&free_name(folder, kind, &row.label), "cmd", row)
        }
        Make::Map => {
            let room = t.maps.first().ok_or_else(missing)?;
            json!({ "name": free_name(folder, kind, "New map"), "replaces": room })
        }
        Make::Sound => {
            let track = t.music.first().or(t.sounds.first()).ok_or_else(missing)?;
            json!({ "name": free_name(folder, kind, "New music"), "replaces": track })
        }
        Make::Cutscene => json!({
            "name": free_name(folder, kind, "New cutscene"),
            "where": "",
            "notes": "",
        }),
    })
}

// ---------------------------------------------------------------------------
// The rows of a step.

pub(super) fn row(
    label: &str,
    value: impl Into<String>,
    help: impl Into<String>,
    kind: Kind,
) -> Row {
    Row {
        label: label.to_owned(),
        value: value.into(),
        help: help.into(),
        kind,
    }
}

pub(super) fn head(label: &str) -> Row {
    row(label, "", "", Kind::Head)
}

pub(super) fn key(file: &Path, path: &[Seg]) -> Target {
    Target::Key(file.to_path_buf(), path.to_vec())
}

fn number(target: Target, step: f64, range: [f64; 2], base: f64) -> Kind {
    Kind::Number {
        target,
        step,
        range,
        whole: true,
        base,
        clear: false,
        parent: None,
    }
}

/// The row labelled `label` of an editor's rows.
pub(super) fn take(rows: &[Row], label: &str) -> Option<Row> {
    rows.iter().find(|r| r.label == label).cloned()
}

pub(super) fn takes(rows: &[Row], labels: &[&str]) -> Vec<Row> {
    labels.iter().filter_map(|l| take(rows, l)).collect()
}

fn relabel(mut row: Row, label: String) -> Row {
    row.label = label;
    row
}

/// The game's own value and the recipe's for one field of a table record.
fn table_value(v: &Value, path: &[Seg]) -> (Option<i64>, Option<i64>) {
    let at = |root: &str| {
        let mut full = vec![Seg::Key(match root {
            "records" => "records",
            _ => "game",
        })];
        full.extend_from_slice(path);
        pages::get(v, &full).and_then(Value::as_i64)
    };
    (at("records"), at("game"))
}

/// A number of a table record: the recipe's value, and the game's beside it
/// when they differ.
fn table_number(
    file: &Path,
    v: &Value,
    label: &str,
    path: Vec<Seg>,
    range: [f64; 2],
    step: f64,
    help: &str,
) -> Row {
    let (now, was) = table_value(v, &path);
    let value = match (now, was) {
        (Some(n), Some(w)) if n != w => format!("{n}  (game: {w})"),
        (Some(n), _) => n.to_string(),
        _ => "not set".into(),
    };
    let mut full = vec![Seg::Key("records")];
    full.extend(path);
    row(
        label,
        value,
        format!("{help} Left and Right change it."),
        number(
            key(file, &full),
            step,
            range,
            now.or(was).unwrap_or(0) as f64,
        ),
    )
}

/// The options of one of the game's tables to start a recipe from.
fn table_options(rows: &[TableRow], list: &str, name: &str) -> Vec<Opt> {
    rows.iter()
        .map(|r| Opt {
            label: r.label.clone(),
            detail: r.detail.clone(),
            value: {
                let mut v = table_recipe(name, list, r);
                if name.is_empty() {
                    v["name"] = json!(r.label);
                }
                v
            },
        })
        .collect()
}

fn ability_options(game: &GameData, none: bool) -> Vec<Opt> {
    let mut out = Vec::new();
    if none {
        out.push(Opt {
            label: "No ability".into(),
            detail: String::new(),
            value: json!(0),
        });
    }
    out.extend(game.abilities.iter().map(|a| Opt {
        label: a.name.clone(),
        detail: format!("{} ability, {} AP", a.kind, a.ap),
        value: json!(a.id),
    }));
    out
}

fn ability_name(game: &GameData, id: i64) -> String {
    if id == 0 {
        return "none".into();
    }
    game.abilities
        .iter()
        .find(|a| i64::from(a.id) == id)
        .map(|a| a.name.clone())
        .or_else(|| {
            game.items
                .iter()
                .find(|i| i64::from(i.id) == id)
                .map(|i| i.name.clone())
        })
        .unwrap_or_else(|| format!("item {id}"))
}

/// The rows of one step of one thing: the simple ones, and those "Show
/// more" adds.
pub fn step_rows(make: Make, step: Step, file: &Path, game: &GameData) -> (Vec<Row>, Vec<Row>) {
    let v = pages::load(file);
    let delete = row(
        &format!("Delete this {}", make.one()),
        "",
        "Takes it out of the project. Press it twice.",
        Kind::Do(Act::DeleteFile(file.to_path_buf())),
    );
    let raw = row(
        "Open the recipe file",
        "",
        "Opens the recipe as text in your editor: every field, as the game reads it.",
        Kind::Do(Act::OpenFolder(file.to_path_buf())),
    );
    match make {
        Make::Ability => ability_rows(step, file, &v, game, delete, raw),
        Make::Magic => magic_rows(step, file, &v, game, delete, raw),
        Make::Item | Make::Keyblade => item_rows(make, step, file, &v, game, delete, raw),
        Make::Text => match step {
            Step::Basics => {
                let all = pages::text(file, game);
                let simple: Vec<Row> = all
                    .iter()
                    .filter(|r| r.kind != Kind::Head && !r.label.starts_with("Delete"))
                    .cloned()
                    .collect();
                (simple, vec![delete, raw])
            }
            _ => (Vec::new(), Vec::new()),
        },
        Make::Enemy | Make::Character => {
            let (mut simple, mut more) = if make == Make::Enemy {
                enemy_rows(step, file, &v, game, delete, raw)
            } else {
                character_rows(step, file, &v, game, delete, raw)
            };
            if step == Step::Basics {
                look_rows(make, file, &v, &mut simple, &mut more);
            }
            (simple, more)
        }
        Make::Drive => drive_rows(step, file, &v, game, delete, raw),
        Make::Limit | Make::Summon => command_rows(make, step, file, &v, game, delete, raw),
        Make::Map | Make::Sound => replace_rows(make, step, file, &v, game, delete, raw),
        Make::Cutscene => match step {
            Step::Basics => (
                vec![
                    row(
                        "Name",
                        pages::shown(v.get("name")),
                        "What the plan is called in the Studio.",
                        Kind::Text(key(file, &[Seg::Key("name")]), 40, false),
                    ),
                    row(
                        "Where it plays",
                        pages::shown(v.get("where")),
                        "The world and room you mean it for, in your own words.",
                        Kind::Text(key(file, &[Seg::Key("where")]), 80, false),
                    ),
                    row(
                        "What happens",
                        pages::shown(v.get("notes")),
                        "The scene in a few lines: who is there, what is said and done.",
                        Kind::Text(key(file, &[Seg::Key("notes")]), 400, false),
                    ),
                ],
                vec![delete, raw],
            ),
            _ => (Vec::new(), Vec::new()),
        },
    }
}

fn name_row(file: &Path, v: &Value, most: usize, help: &str) -> Row {
    row(
        "Name",
        pages::shown(v.get("name")),
        help,
        Kind::Text(key(file, &[Seg::Key("name")]), most, false),
    )
}

fn ability_rows(
    step: Step,
    file: &Path,
    v: &Value,
    game: &GameData,
    delete: Row,
    raw: Row,
) -> (Vec<Row>, Vec<Row>) {
    let all = pages::attack(file, game);
    let hits = v.get("hits").and_then(Value::as_array).map_or(0, Vec::len);
    let per_hit = |labels: &[&str]| -> Vec<Row> {
        (0..hits)
            .flat_map(|i| {
                let rows = pages::hit(file, i, game);
                labels
                    .iter()
                    .filter_map(|l| take(&rows, l))
                    .map(|r| {
                        let label = format!("Hit {} · {}", i + 1, r.label.to_lowercase());
                        relabel(r, label)
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    };
    match step {
        Step::Basics => {
            let mut simple = takes(&all, &["Ability name", "Help text", "AP cost"]);
            simple.insert(
                0,
                relabel(
                    take(&all, "Name").unwrap_or_else(|| name_row(file, v, 24, "")),
                    "Move's name".into(),
                ),
            );
            let mut more = takes(&all, &["New ability"]);
            more.push(delete);
            more.push(raw);
            (simple, more)
        }
        Step::Stats => (
            takes(&all, &["In the air", "Combo finisher"]),
            takes(&all, &["Nearest target", "Farthest target", "Behaves like"]),
        ),
        Step::Effects => (per_hit(&["Power"]), per_hit(&["Copies the hit of"])),
        Step::Animation => {
            let (mut simple, mut more) = (takes(&all, &["Animation", "Speed"]), Vec::new());
            animation_rows(file, v, &mut simple, &mut more);
            more.push(raw);
            (simple, more)
        }
        Step::Hitboxes => {
            let mut simple = per_hit(&["First frame", "Last frame"]);
            simple.extend(takes(&all, &["+ Add a hit"]));
            (simple, per_hit(&["Delete this hit"]))
        }
        Step::Move | Step::Test | Step::Publish => (Vec::new(), Vec::new()),
    }
}

fn magic_rows(
    step: Step,
    file: &Path,
    v: &Value,
    game: &GameData,
    delete: Row,
    raw: Row,
) -> (Vec<Row>, Vec<Row>) {
    let all = pages::spell(file, game);
    // The numbers under "How it runs": the ones of reach and size are its
    // hitbox; the rest are timing and motion.
    let numbers: Vec<Row> = all
        .iter()
        .skip_while(|r| r.label != "HOW IT RUNS")
        .skip(1)
        .take_while(|r| r.kind != Kind::Head)
        .cloned()
        .collect();
    let is_shape = |r: &Row| {
        ["radius", "reach", "height", "grow"]
            .iter()
            .any(|w| r.label.to_lowercase().contains(w))
    };
    match step {
        Step::Basics => (
            takes(&all, &["Name", "Behaves and looks like"]),
            vec![delete, raw],
        ),
        Step::Stats => {
            // Level scaling: its own cost and power at each tier.
            let like = v.get("like").and_then(Value::as_str).unwrap_or("fire");
            let tiers = v
                .get("tiers")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let mut more = Vec::new();
            if tiers.is_empty() {
                let available: Vec<Value> = game
                    .spells
                    .iter()
                    .filter(|s| s.like.eq_ignore_ascii_case(like))
                    .map(|s| json!({ "tier": s.tier }))
                    .collect();
                more.push(row(
                    "+ Grow in tiers",
                    "",
                    "Gives it a tier for each of the copied spell's (like Fire, Fira, Firaga), each with its own MP cost and power. It casts the tier the copied spell has reached.",
                    Kind::Do(Act::Choose(
                        key(file, &[Seg::Key("tiers")]),
                        Value::Array(available),
                    )),
                ));
            } else {
                for (i, t) in tiers.iter().enumerate() {
                    let tier = t.get("tier").and_then(Value::as_u64).unwrap_or(1);
                    let shown = |k: &str| {
                        t.get(k)
                            .map_or_else(|| "as the spell's".to_owned(), |n| pages::shown(Some(n)))
                    };
                    more.push(row(
                        &format!("Tier {tier} MP cost"),
                        shown("cost"),
                        "What a cast of this tier costs.",
                        number(
                            key(file, &[Seg::Key("tiers"), Seg::At(i), Seg::Key("cost")]),
                            1.,
                            [0., 255.],
                            v.get("cost").and_then(Value::as_f64).unwrap_or(10.),
                        ),
                    ));
                    more.push(row(
                        &format!("Tier {tier} power"),
                        shown("power"),
                        "This tier's damage against the copied tier's, in percent.",
                        number(
                            key(file, &[Seg::Key("tiers"), Seg::At(i), Seg::Key("power")]),
                            10.,
                            [0., 1000.],
                            v.get("power").and_then(Value::as_f64).unwrap_or(100.),
                        ),
                    ));
                }
                more.push(row(
                    "One tier only",
                    "",
                    "Takes the tiers away: one tier, with the cost and power above.",
                    Kind::Do(Act::Choose(key(file, &[Seg::Key("tiers")]), Value::Null)),
                ));
            }
            (takes(&all, &["MP cost", "Power"]), more)
        }
        Step::Effects | Step::Animation => {
            // Another spell's effect file, cast animations or voice.
            let pick = |label: &str, field: &'static str, help: &str| {
                let options: Vec<Opt> = game
                    .spells
                    .iter()
                    .map(|s| Opt {
                        label: s.name.clone(),
                        detail: format!("{} tier {}", s.like, s.tier),
                        value: json!({ "like": s.like, "tier": s.tier }),
                    })
                    .collect();
                let now = v.get(field).filter(|b| b.is_object());
                let shown = now.map_or_else(
                    || "the copied spell's".to_owned(),
                    |b| {
                        let like = b.get("like").and_then(Value::as_str).unwrap_or("");
                        let tier = b.get("tier").and_then(Value::as_u64).unwrap_or(1) as u8;
                        game.spells
                            .iter()
                            .find(|s| s.like.eq_ignore_ascii_case(like) && s.tier == tier)
                            .map_or_else(
                                || format!("{like} tier {tier}"),
                                |s| format!("{}'s", s.name),
                            )
                    },
                );
                row(
                    label,
                    shown,
                    help,
                    Kind::Pick {
                        title: label.to_uppercase(),
                        options,
                        target: key(file, &[Seg::Key(field)]),
                    },
                )
            };
            if step == Step::Effects {
                (
                    vec![pick(
                        "Visual effect",
                        "looks_like",
                        "The effect file it plays: any of the game's spells'. Its program asks the file for its effects by number, so an effect made for another program may look different.",
                    )],
                    vec![raw],
                )
            } else {
                (
                    vec![
                        pick(
                            "Cast animation",
                            "moves_like",
                            "The animations Sora casts it with (on the ground, as a finisher, in the air): any of the game's spells'.",
                        ),
                        pick(
                            "Voice",
                            "sounds_like",
                            "The lines Sora says as he casts it: any of the game's spells'.",
                        ),
                    ],
                    Vec::new(),
                )
            }
        }
        Step::Hitboxes => (
            numbers.iter().filter(|r| is_shape(r)).cloned().collect(),
            numbers.iter().filter(|r| !is_shape(r)).cloned().collect(),
        ),
        _ => (Vec::new(), Vec::new()),
    }
}

#[allow(clippy::too_many_arguments)]
fn item_rows(
    make: Make,
    step: Step,
    file: &Path,
    v: &Value,
    game: &GameData,
    delete: Row,
    raw: Row,
) -> (Vec<Row>, Vec<Row>) {
    let all = pages::item(file, game);
    let equipment = v
        .get("game")
        .and_then(|g| g.get("row"))
        .and_then(Value::as_array)
        .is_some_and(|r| !r.is_empty());
    let has_entry = v.get("game").and_then(|g| g.get("entry")).is_some();
    let entry = |field: &'static str| -> (i64, Option<i64>) {
        let was = v
            .get("game")
            .and_then(|g| g.get("entry"))
            .and_then(|e| e.get(field))
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let now = v
            .get("entry")
            .and_then(|e| e.get(field))
            .and_then(Value::as_i64);
        (was, now)
    };
    let entry_number = |label: &str, field: &'static str, most: f64, help: &str| {
        let (was, now) = entry(field);
        row(
            label,
            match now {
                Some(n) if n != was => format!("{n}  (game: {was})"),
                _ => was.to_string(),
            },
            format!("{help} Left and Right change it."),
            number(
                key(file, &[Seg::Key("entry"), Seg::Key(field)]),
                1.,
                [0., most],
                now.unwrap_or(was) as f64,
            ),
        )
    };
    // Another item's look, by picking that item: the value shown is the
    // first item (this one first) that looks that way.
    let own_kind = v
        .get("game")
        .and_then(|g| g.get("kind"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let own_id = v.get("item").and_then(Value::as_u64);
    let look_of = |label: &str, fields: &[&'static str], same_kind: bool, help: &str| {
        let now: Map<String, Value> = fields
            .iter()
            .map(|f| {
                let (was, now) = entry(f);
                ((*f).to_owned(), json!(now.unwrap_or(was)))
            })
            .collect();
        let mut options: Vec<Opt> = game
            .tables
            .items
            .iter()
            .filter_map(|r| {
                let id = r.get("Id").and_then(Value::as_u64)? as u16;
                let item = game
                    .items
                    .iter()
                    .find(|i| i.id == id && !i.name.is_empty())?;
                let kind = creator::game::item_kind(item.kind);
                if same_kind && !kind.eq_ignore_ascii_case(&own_kind) {
                    return None;
                }
                let mut value = Map::new();
                for f in fields {
                    value.insert((*f).to_owned(), r.get(*f).cloned().unwrap_or(json!(0)));
                }
                Some(Opt {
                    label: item.name.clone(),
                    detail: kind.to_owned(),
                    value: Value::Object(value),
                })
            })
            .collect();
        // This item first, so its own look is the one named.
        if let Some(at) = options.iter().position(|o| {
            game.items
                .iter()
                .any(|i| Some(u64::from(i.id)) == own_id && i.name == o.label)
        }) {
            let own = options.remove(at);
            options.insert(0, own);
        }
        let shown = options
            .iter()
            .find(|o| o.value.as_object() == Some(&now))
            .map_or_else(
                || {
                    now.values()
                        .map(|n| n.to_string())
                        .collect::<Vec<_>>()
                        .join(" ")
                },
                |o| format!("{}'s", o.label),
            );
        row(
            label,
            shown,
            help,
            Kind::Pick {
                title: label.to_uppercase(),
                options,
                target: Target::MergeAt(file.to_path_buf(), vec![Seg::Key("entry")]),
            },
        )
    };
    let new = v.get("new").and_then(Value::as_bool).unwrap_or(false);
    let base_name = v
        .get("game")
        .and_then(|g| g.get("name"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    // The item it starts from: another starts over from that one's values,
    // keeping a new item's own name and description.
    let mut bases: Vec<Opt> = game
        .items
        .iter()
        .filter(|i| !i.name.is_empty() && (i.row.is_some() || i.kind <= 1))
        .filter(|i| {
            let keyblade = creator::game::item_kind(i.kind).eq_ignore_ascii_case("keyblade");
            keyblade == (make == Make::Keyblade)
        })
        .map(|i| {
            let mut value = item_value(game, i);
            value["new"] = json!(new);
            if new {
                for k in ["name", "description"] {
                    if let Some(own) = v.get(k) {
                        value[k] = own.clone();
                    }
                }
            }
            Opt {
                label: i.name.clone(),
                detail: creator::game::item_kind(i.kind).to_owned(),
                value,
            }
        })
        .collect();
    bases.sort_by(|a, b| a.label.cmp(&b.label));
    let which = row(
        "Starts from",
        base_name.clone(),
        "The game's item it starts as a copy of: its numbers, look and use. Picking another starts over from that one's.",
        Kind::Pick {
            title: "STARTS FROM".into(),
            options: bases,
            target: Target::Whole(file.to_path_buf()),
        },
    );
    let made_as = row(
        "Made as",
        if new {
            "a new item of its own".to_owned()
        } else {
            format!("a change to {base_name}")
        },
        "A new item is added to the game's item table with its own number and its own count in the save (the save has 34 places no item of the game uses, for all mods together). A change alters the game's own item everywhere it is.",
        Kind::Pick {
            title: "MADE AS".into(),
            options: vec![
                Opt {
                    label: "A new item of its own".into(),
                    detail: "added to the game".into(),
                    value: json!({ "new": true }),
                },
                Opt {
                    label: format!("A change to {base_name}"),
                    detail: "the game's own item".into(),
                    value: json!({ "new": false }),
                },
            ],
            target: Target::Merge(file.to_path_buf()),
        },
    );
    match step {
        Step::Basics => {
            let mut simple = takes(&all, &["Name", "Description"]);
            simple.insert(0, which);
            let mut more = vec![made_as];
            if make == Make::Keyblade {
                simple.push(model_row(file, v));
                more.extend(placement_rows(file, v));
            }
            if has_entry {
                if make == Make::Keyblade {
                    simple.push(look_of(
                        "Game model",
                        &["Flag1", "Rank"],
                        true,
                        "Which Keyblade's model it shows: pick a Keyblade to use its model (the weapon entry an item points at).",
                    ));
                }
                more.push(look_of(
                    "Icon",
                    &["Icon2"],
                    false,
                    "The small mark before its name in the menus (item +0x17): pick an item to use its mark.",
                ));
                more.push(look_of(
                    "Treasure box",
                    &["Icon1"],
                    false,
                    "The treasure box it drops as (item +0x16): pick an item to use its box.",
                ));
                more.push(look_of(
                    "Picture",
                    &["Picture"],
                    false,
                    "The picture the menus show of it (itempic): pick an item to use its picture.",
                ));
            } else {
                more.push(row(
                    "Icon, picture and model",
                    "pick the item again",
                    "This recipe was made before the Studio kept the item's whole record. Pick the item again under Starts from to change its icon, picture or model.",
                    Kind::Head,
                ));
            }
            more.push(delete);
            more.push(raw);
            (simple, more)
        }
        Step::Stats => {
            if equipment {
                let simple = if make == Make::Keyblade {
                    takes(&all, &["Strength", "Magic"])
                } else {
                    takes(&all, &["Strength", "Magic", "AP"])
                };
                let more = if make == Make::Keyblade {
                    takes(&all, &["AP"])
                } else {
                    Vec::new()
                };
                (simple, more)
            } else if has_entry {
                (
                    vec![entry_number(
                        "Effect amount",
                        "Flag1",
                        255.,
                        "How much using it does: for a potion, how much it heals (the item's amount the game's item use reads).",
                    )],
                    vec![
                        entry_number(
                            "Effect amount, x256",
                            "Rank",
                            255.,
                            "The high byte of the same amount, for amounts over 255.",
                        ),
                        entry_number(
                            "Price to buy",
                            "ShopBuy",
                            65535.,
                            "What a shop asks for it.",
                        ),
                        entry_number(
                            "Price to sell",
                            "ShopSell",
                            65535.,
                            "What a shop pays for it.",
                        ),
                    ],
                )
            } else {
                (Vec::new(), Vec::new())
            }
        }
        Step::Effects => {
            if equipment {
                // The game's abilities and the ones this project's attacks
                // make, by name.
                let folder = pages::mod_of(file);
                let made: Vec<String> = pages::recipes(&folder, recipe::ATTACKS)
                    .iter()
                    .filter_map(|f| {
                        pages::load(f)
                            .get("unlock")?
                            .get("ability")?
                            .as_str()
                            .map(str::to_owned)
                    })
                    .collect();
                let mut options: Vec<Opt> = made
                    .iter()
                    .map(|name| Opt {
                        label: name.clone(),
                        detail: "made in this mod".into(),
                        value: json!({ "made": name }),
                    })
                    .collect();
                options.extend(ability_options(game, true));
                let base = pages::item_base(v, "Ability").unwrap_or(0);
                let now = v
                    .get("ability_made")
                    .and_then(Value::as_str)
                    .map(|n| format!("{n} (made in this mod)"))
                    .unwrap_or_else(|| {
                        let id = v
                            .get("stats")
                            .and_then(|s| s.get("ability"))
                            .and_then(Value::as_i64)
                            .unwrap_or(base);
                        ability_name(game, id)
                    });
                let given = row(
                    "Ability",
                    now,
                    "The ability it gives while equipped: one of the game's, or one an Ability of this project makes (it gets its number as the game loads the mod).",
                    Kind::Pick {
                        title: "ABILITY".into(),
                        options,
                        target: Target::Ability(file.to_path_buf()),
                    },
                );
                let mut more = Vec::new();
                if make == Make::Keyblade {
                    more.push(row(
                        "+ Make a custom ability",
                        "",
                        "Starts a new Ability in this project; pick it here afterwards and the Keyblade gives it.",
                        Kind::Do(Act::Make(Make::Ability)),
                    ));
                }
                (vec![given], more)
            } else if has_entry {
                (
                    Vec::new(),
                    vec![entry_number(
                        "Command it runs",
                        "Command",
                        65535.,
                        "The command using it runs (a number of the game's command table).",
                    )],
                )
            } else {
                (Vec::new(), Vec::new())
            }
        }
        _ => (Vec::new(), Vec::new()),
    }
}

/// The record of a table recipe whose first record is `records[0]`.
fn first_record_label(v: &Value, game_rows: &[TableRow]) -> String {
    let id = |r: &Value| (r.get("Id").cloned(), r.get("Character").cloned());
    let now = v.get("game").and_then(|g| g.get(0)).map(id);
    game_rows
        .iter()
        .find(|r| Some(id(&Value::Object(r.record.clone()))) == now)
        .map_or_else(|| "the game's record".to_owned(), |r| r.label.clone())
}

fn enemy_rows(
    step: Step,
    file: &Path,
    v: &Value,
    game: &GameData,
    delete: Row,
    raw: Row,
) -> (Vec<Row>, Vec<Row>) {
    let rec = |field: &'static str| vec![Seg::At(0), Seg::Key(field)];
    match step {
        Step::Basics => {
            let new = v.get("new").and_then(Value::as_bool).unwrap_or(false);
            let own = pages::get(v, &[Seg::Key("records"), Seg::At(0), Seg::Key("Id")])
                .and_then(Value::as_i64);
            let folder = pages::mod_of(file);
            // Another base starts over from its numbers, a new enemy
            // keeping its own row and name.
            let mut options = table_options(&game.tables.enemies, "enmp", "");
            for o in &mut options {
                if new {
                    o.value["name"] = v.get("name").cloned().unwrap_or(json!("New enemy"));
                    new_enemy_row(&mut o.value, &folder, game, own);
                }
            }
            let mut made = v.clone();
            new_enemy_row(&mut made, &folder, game, None);
            let mut changed = v.clone();
            if let Some(map) = changed.as_object_mut() {
                map.remove("new");
                map.remove("base");
            }
            if let Some(base) = v.get("base").cloned() {
                changed["records"][0]["Id"] = base;
            }
            let made_as = row(
                "Made as",
                if new {
                    format!("a new enemy of its own (row {})", own.unwrap_or(0))
                } else {
                    "a change to the game's enemy".to_owned()
                },
                "A new enemy has a row of its own in the game's enemy table, with the model, moves and AI of the enemy it is based on. The game's scripts bind their own enemies' rows, so it fights where a test of the mod puts it (the test room's Shadow for a Shadow-based enemy, an enemy summoned from the debug menu for others). A change alters the game's enemy everywhere it appears.",
                Kind::Pick {
                    title: "MADE AS".into(),
                    options: vec![
                        Opt {
                            label: "A new enemy of its own".into(),
                            detail: "its own row".into(),
                            value: made,
                        },
                        Opt {
                            label: "A change to the game's enemy".into(),
                            detail: "everywhere it appears".into(),
                            value: changed,
                        },
                    ],
                    target: Target::Whole(file.to_path_buf()),
                },
            );
            (
                vec![
                    name_row(file, v, 40, "What this enemy is called in the Studio."),
                    row(
                        if new { "Based on" } else { "Enemy" },
                        first_record_label(v, &game.tables.enemies),
                        "The game's enemy whose model, moves and AI it has, and whose numbers it starts from. Picking another starts over from that one's numbers.",
                        Kind::Pick {
                            title: "BASED ON".into(),
                            options,
                            target: Target::Whole(file.to_path_buf()),
                        },
                    ),
                ],
                vec![made_as, delete, raw],
            )
        }
        Step::Stats => {
            let mut more = vec![
                table_number(
                    file,
                    v,
                    "Damage cap",
                    rec("MaxDamage"),
                    [0., 65535.],
                    100.,
                    "The most one hit can take, per 10000 of its HP.",
                ),
                table_number(
                    file,
                    v,
                    "Least damage",
                    rec("MinDamage"),
                    [0., 65535.],
                    10.,
                    "The least one hit takes, per 10000 of its HP.",
                ),
                table_number(
                    file,
                    v,
                    "Bonus level",
                    rec("BonusLevel"),
                    [0., 65535.],
                    1.,
                    "The bonus row its defeat grants.",
                ),
            ];
            for pool in 1..4 {
                more.push(table_number(
                    file,
                    v,
                    &format!("HP pool {}", pool + 1),
                    vec![Seg::At(0), Seg::Key("Health"), Seg::At(pool)],
                    [0., 65535.],
                    10.,
                    "Another HP bar, for an enemy with several (percent of its level's HP).",
                ));
            }
            (
                vec![
                    table_number(
                        file,
                        v,
                        "HP",
                        vec![Seg::At(0), Seg::Key("Health"), Seg::At(0)],
                        [0., 65535.],
                        10.,
                        "Its HP as percent of the HP its level gives (100 is the game's usual).",
                    ),
                    table_number(
                        file,
                        v,
                        "Level",
                        rec("Level"),
                        [0., 99.],
                        1.,
                        "Its level; 0 takes the world's battle level.",
                    ),
                    table_number(
                        file,
                        v,
                        "EXP",
                        rec("Experience"),
                        [0., 65535.],
                        1.,
                        "How many times its level's EXP a defeat gives.",
                    ),
                ],
                more,
            )
        }
        Step::Effects => {
            let weak = |label: &str, field: &'static str| {
                table_number(
                    file,
                    v,
                    label,
                    rec(field),
                    [0., 1000.],
                    10.,
                    "Percent of a hit of this kind it takes: 100 normal, 0 immune, 200 double.",
                )
            };
            (
                vec![
                    weak("Physical", "PhysicalWeakness"),
                    weak("Fire", "FireWeakness"),
                    weak("Blizzard", "IceWeakness"),
                    weak("Thunder", "ThunderWeakness"),
                ],
                vec![
                    weak("Dark", "DarkWeakness"),
                    weak("Light", "LightWeakness"),
                    weak("Everything else", "GeneralWeakness"),
                    table_number(
                        file,
                        v,
                        "Drops (prize table)",
                        rec("Prize"),
                        [0., 65535.],
                        1.,
                        "The prize table its defeat scatters (orbs and items); 0 drops nothing.",
                    ),
                ],
            )
        }
        _ => (Vec::new(), Vec::new()),
    }
}

fn character_rows(
    step: Step,
    file: &Path,
    v: &Value,
    game: &GameData,
    delete: Row,
    raw: Row,
) -> (Vec<Row>, Vec<Row>) {
    let rec = |field: &'static str| vec![Seg::At(0), Seg::Key(field)];
    match step {
        Step::Basics => (
            vec![
                name_row(file, v, 40, "What this change is called in the Studio."),
                row(
                    "Character",
                    first_record_label(v, &game.tables.characters),
                    "Whose starting record this changes. Picking another starts over from that record.",
                    Kind::Pick {
                        title: "WHICH CHARACTER".into(),
                        options: table_options(&game.tables.characters, "plrp", ""),
                        target: Target::Whole(file.to_path_buf()),
                    },
                ),
            ],
            vec![delete, raw],
        ),
        Step::Stats => (
            vec![
                table_number(file, v, "HP", rec("Hp"), [1., 255.], 5., "HP at the start."),
                table_number(file, v, "MP", rec("Mp"), [0., 255.], 5., "MP at the start."),
                table_number(
                    file,
                    v,
                    "Strength",
                    rec("Strength"),
                    [0., 255.],
                    1.,
                    "Strength at the start.",
                ),
                table_number(
                    file,
                    v,
                    "Magic",
                    rec("Magic"),
                    [0., 255.],
                    1.,
                    "Magic at the start.",
                ),
                table_number(
                    file,
                    v,
                    "Defense",
                    rec("Defense"),
                    [0., 255.],
                    1.,
                    "Defense at the start.",
                ),
                table_number(
                    file,
                    v,
                    "AP",
                    rec("Ap"),
                    [0., 255.],
                    1.,
                    "Ability points at the start.",
                ),
            ],
            vec![
                table_number(
                    file,
                    v,
                    "Armor slots",
                    rec("ArmorSlotMax"),
                    [0., 8.],
                    1.,
                    "How many armor slots.",
                ),
                table_number(
                    file,
                    v,
                    "Accessory slots",
                    rec("AccessorySlotMax"),
                    [0., 8.],
                    1.,
                    "How many accessory slots.",
                ),
                table_number(
                    file,
                    v,
                    "Item slots",
                    rec("ItemSlotMax"),
                    [0., 8.],
                    1.,
                    "How many item slots.",
                ),
            ],
        ),
        Step::Effects => {
            let list = pages::get(v, &[Seg::Key("records"), Seg::At(0), Seg::Key("Items")])
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let mut options = ability_options(game, true);
            options.extend(
                game.items
                    .iter()
                    .filter(|i| !i.name.is_empty() && i.kind != data::creations::ABILITY_KIND)
                    .map(|i| Opt {
                        label: i.name.clone(),
                        detail: creator::game::item_kind(i.kind).to_owned(),
                        value: json!(i.id),
                    }),
            );
            let mut simple = Vec::new();
            let mut first_empty = true;
            for (i, item) in list.iter().enumerate() {
                let id = item.as_i64().unwrap_or(0);
                if id == 0 {
                    if !first_empty {
                        continue;
                    }
                    first_empty = false;
                }
                simple.push(row(
                    &format!("Starts with {}", i + 1),
                    if id == 0 {
                        "+ add".into()
                    } else {
                        ability_name(game, id)
                    },
                    "An ability or item it has from the start.",
                    Kind::Pick {
                        title: "STARTS WITH".into(),
                        options: options.clone(),
                        target: key(
                            file,
                            &[
                                Seg::Key("records"),
                                Seg::At(0),
                                Seg::Key("Items"),
                                Seg::At(i),
                            ],
                        ),
                    },
                ));
            }
            let (more, simple) = if simple.len() > 6 {
                let rest = simple.split_off(6);
                (rest, simple)
            } else {
                (Vec::new(), simple)
            };
            (simple, more)
        }
        _ => (Vec::new(), Vec::new()),
    }
}

/// The form of a Drive recipe, by the name the table uses.
fn drive_form(v: &Value) -> Option<&'static str> {
    let records = v.get("records")?.as_object()?;
    let name = records.keys().next()?;
    creator::game::FORMS.iter().copied().find(|f| f == name)
}

fn drive_rows(
    step: Step,
    file: &Path,
    v: &Value,
    game: &GameData,
    delete: Row,
    raw: Row,
) -> (Vec<Row>, Vec<Row>) {
    let form = drive_form(v);
    let levels = form
        .and_then(|f| v.get("records")?.get(f)?.as_array().cloned())
        .unwrap_or_default();
    let level_number =
        |i: usize, label: String, field: &'static str, most: f64, step: f64, help: &str| {
            let form = form.unwrap_or("Valor");
            table_number_at(
                file,
                v,
                &label,
                vec![Seg::Key(form), Seg::At(i), Seg::Key(field)],
                [0., most],
                step,
                help,
            )
        };
    match step {
        Step::Basics => {
            let options = game
                .tables
                .forms
                .iter()
                .map(|(f, levels)| Opt {
                    label: f.clone(),
                    detail: format!("{} levels", levels.len()),
                    value: drive_recipe(game, &format!("{f} levels"), f, levels),
                })
                .collect();
            (
                vec![
                    name_row(file, v, 40, "What this change is called in the Studio."),
                    row(
                        "Form",
                        form.unwrap_or("?"),
                        "Which Drive form's levels this changes (Summon is the summons' levels). Picking another starts over from that form's own.",
                        Kind::Pick {
                            title: "WHICH FORM".into(),
                            options,
                            target: Target::Whole(file.to_path_buf()),
                        },
                    ),
                ],
                vec![delete, raw],
            )
        }
        Step::Stats => (
            {
                let path = [
                    Seg::Key("also"),
                    Seg::At(0),
                    Seg::Key("records"),
                    Seg::At(0),
                    Seg::Key("Cost"),
                ];
                let now = pages::get(v, &path).and_then(Value::as_i64);
                let was = pages::get(
                    v,
                    &[
                        Seg::Key("also"),
                        Seg::At(0),
                        Seg::Key("game"),
                        Seg::At(0),
                        Seg::Key("Cost"),
                    ],
                )
                .and_then(Value::as_i64);
                let mut rows: Vec<Row> = Vec::new();
                if let Some(now) = now {
                    rows.push(row(
                        "Drive cost",
                        match was {
                            Some(w) if w != now => format!("{now}  (game: {w})"),
                            _ => now.to_string(),
                        },
                        "How much of the Drive gauge the form takes (its command's cost). Left and Right change it.",
                        number(key(file, &path), 1., [0., 9.], now as f64),
                    ));
                }
                rows.extend((0..levels.len()).map(|i| {
                    level_number(
                        i,
                        format!("Level {} EXP", i + 1),
                        "Experience",
                        1_000_000.,
                        10.,
                        "The form EXP this level needs.",
                    )
                }));
                rows
            },
            (0..levels.len())
                .map(|i| {
                    level_number(
                        i,
                        format!("Level {} growth", i + 1),
                        "GrowthAbilityLevel",
                        255.,
                        1.,
                        "The level of the growth ability this form level gives.",
                    )
                })
                .collect(),
        ),
        Step::Effects => (
            (0..levels.len())
                .map(|i| {
                    let path = [
                        Seg::Key("records"),
                        Seg::Key(form.unwrap_or("Valor")),
                        Seg::At(i),
                        Seg::Key("Ability"),
                    ];
                    let id = pages::get(v, &path).and_then(Value::as_i64).unwrap_or(0);
                    row(
                        &format!("Level {} ability", i + 1),
                        ability_name(game, id),
                        "The ability reaching this level gives.",
                        Kind::Pick {
                            title: format!("LEVEL {} ABILITY", i + 1),
                            options: ability_options(game, true),
                            target: key(file, &path),
                        },
                    )
                })
                .collect(),
            Vec::new(),
        ),
        _ => (Vec::new(), Vec::new()),
    }
}

/// A number of a table recipe at any path under `records`.
fn table_number_at(
    file: &Path,
    v: &Value,
    label: &str,
    path: Vec<Seg>,
    range: [f64; 2],
    step: f64,
    help: &str,
) -> Row {
    table_number(file, v, label, path, range, step, help)
}

#[allow(clippy::too_many_arguments)]
fn command_rows(
    make: Make,
    step: Step,
    file: &Path,
    v: &Value,
    game: &GameData,
    delete: Row,
    raw: Row,
) -> (Vec<Row>, Vec<Row>) {
    let rows = if make == Make::Limit {
        &game.tables.limits
    } else {
        &game.tables.summons
    };
    let rec = |field: &'static str| vec![Seg::At(0), Seg::Key(field)];
    match step {
        Step::Basics => {
            let mut simple = Vec::new();
            if v.get("texts").and_then(|t| t.get(0)).is_some() {
                let was = pages::shown(pages::get(
                    v,
                    &[Seg::Key("texts"), Seg::At(0), Seg::Key("was")],
                ));
                simple.push(row(
                    "Name",
                    pages::shown(pages::get(
                        v,
                        &[Seg::Key("texts"), Seg::At(0), Seg::Key("text")],
                    )),
                    format!("Its name in the command menu. The game's own: {was}."),
                    Kind::Text(
                        key(file, &[Seg::Key("texts"), Seg::At(0), Seg::Key("text")]),
                        40,
                        false,
                    ),
                ));
            }
            simple.push(row(
                if make == Make::Limit {
                    "Limit"
                } else {
                    "Summon"
                },
                first_record_label(v, rows),
                "Which one this changes. Picking another starts over from its own.",
                Kind::Pick {
                    title: format!("WHICH {}", make.one().to_uppercase()),
                    options: table_options(rows, "cmd", ""),
                    target: Target::Whole(file.to_path_buf()),
                },
            ));
            (simple, vec![delete, raw])
        }
        Step::Stats => (
            vec![table_number(
                file,
                v,
                "Cost",
                rec("Cost"),
                [0., 255.],
                1.,
                "What it costs to use (MP for a limit, as the command table has it).",
            )],
            vec![
                table_number(
                    file,
                    v,
                    "Time",
                    rec("Time"),
                    [0., 65535.],
                    30.,
                    "A limit's gauge time, in 60ths of a second.",
                ),
                table_number(
                    file,
                    v,
                    "Priority",
                    rec("Priority"),
                    [0., 255.],
                    1.,
                    "Its place among commands offered at once.",
                ),
            ],
        ),
        _ => (Vec::new(), Vec::new()),
    }
}

/// A room's file in words.
fn room_words(path: &str) -> String {
    let stem = path.trim_start_matches("map/").trim_end_matches(".map");
    let (code, room) = stem.split_at(stem.len().min(2));
    creator::game::WORLDS
        .iter()
        .find(|(c, _)| *c == code)
        .map_or_else(|| path.to_owned(), |(_, w)| format!("{w}, room {room}"))
}

/// A music or sound file in words.
fn sound_words(path: &str) -> String {
    if let Some(n) = path
        .strip_prefix("bgm/music")
        .and_then(|r| r.strip_suffix(".win32.scd"))
    {
        format!("Music {n}")
    } else if let Some(n) = path
        .strip_prefix("se/se")
        .and_then(|r| r.strip_suffix(".win32.scd"))
    {
        format!("Sound bank {n}")
    } else {
        path.to_owned()
    }
}

#[allow(clippy::too_many_arguments)]
fn replace_rows(
    make: Make,
    step: Step,
    file: &Path,
    v: &Value,
    game: &GameData,
    delete: Row,
    raw: Row,
) -> (Vec<Row>, Vec<Row>) {
    if step != Step::Basics {
        return (Vec::new(), Vec::new());
    }
    let replaces = pages::shown(v.get("replaces"));
    let (paths, words): (Vec<String>, fn(&str) -> String) = if make == Make::Map {
        (game.tables.maps.clone(), room_words)
    } else {
        (
            game.tables
                .music
                .iter()
                .chain(&game.tables.sounds)
                .cloned()
                .collect(),
            sound_words,
        )
    };
    let options = paths
        .iter()
        .map(|p| Opt {
            label: words(p),
            detail: p.clone(),
            value: json!(p),
        })
        .collect();
    let own = v.get("file").and_then(Value::as_str);
    let expected = format!("{}/{replaces}", crate::mods::FILES);
    let own_words = match own {
        None => "none yet".to_owned(),
        Some(f) if f != expected => "chosen for another one: choose it again".to_owned(),
        Some(f) => f.rsplit('/').next().unwrap_or(f).to_owned(),
    };
    (
        vec![
            name_row(file, v, 40, "What this is called in the Studio."),
            row(
                "Replaces",
                words(&replaces),
                "The game's file yours takes the place of.",
                Kind::Pick {
                    title: "REPLACES".into(),
                    options,
                    target: key(file, &[Seg::Key("replaces")]),
                },
            ),
            row(
                "Your file",
                own_words,
                if make == Make::Map {
                    "Choose your .map file, made in another program. The Studio copies it into the project under the game's own path."
                } else {
                    "Choose your .scd file (the PC version's sound format), made in another program. The Studio copies it into the project under the game's own path."
                },
                Kind::Do(Act::PickFile(file.to_path_buf())),
            ),
        ],
        vec![
            row(
                "Game's path",
                replaces.clone(),
                "Where the game keeps the file yours replaces.",
                Kind::Head,
            ),
            delete,
            raw,
        ],
    )
}

/// The rows the flow shows now: the step's simple rows, with the more rows
/// under a heading when "Show more" is open.
pub fn rows(k: &Kit) -> Vec<Row> {
    let Some(f) = &k.flow else {
        return Vec::new();
    };
    let step = f.step();
    // Test and Publish draw their own buttons and fields.
    if matches!(step, Step::Test | Step::Publish) {
        return Vec::new();
    }
    if step == Step::Move {
        return super::builder::rows(k);
    }
    let (mut simple, more) = step_rows(f.make, step, &f.file, &k.game);
    if f.more && !more.is_empty() {
        simple.push(head("MORE"));
        simple.extend(more);
    }
    simple
}

/// How many "Show more" rows the step has.
pub fn more_count(k: &Kit) -> usize {
    k.flow.as_ref().map_or(0, |f| {
        if matches!(f.step(), Step::Test | Step::Publish | Step::Move) {
            0
        } else {
            step_rows(f.make, f.step(), &f.file, &k.game).1.len()
        }
    })
}

// ---------------------------------------------------------------------------
// Making and moving.

/// Opens the flow on a thing, at a step.
pub fn open(k: &mut Kit, make: Make, file: PathBuf, step: usize) {
    // An ability or a spell opens in the Ability Builder (its Move step);
    // its name and numbers are the builder's own settings.
    let step = match make.steps().iter().position(|s| *s == Step::Move) {
        Some(at) if step == 0 => at,
        _ => step,
    };
    k.picker = false;
    k.flow = Some(Flow {
        make,
        file: file.clone(),
        step,
        more: false,
    });
    k.place = super::Place::Studio;
    k.tool = super::Tool::Project;
    super::select(k, sel_of(make, file));
}

/// A new thing of a kind in the open project, made from its starter and
/// opened at Basics.
pub fn create(k: &mut Kit, make: Make) {
    create_like(k, make, None);
}

/// A new thing of a kind, an item made from the game's item `start` names.
pub fn create_like(k: &mut Kit, make: Make, start: Option<ItemStart>) {
    let Some(folder) = super::current_project(k) else {
        super::actions::fail(
            k,
            "There is no project to add to.",
            "Make or open a project first.",
            Some(("New Project".into(), Ui::NewProject)),
        );
        return;
    };
    let value = match starter_like(make, &folder, &k.game, start) {
        Ok(value) => value,
        Err(why) => {
            super::actions::fail(
                k,
                &format!("A new {} could not be made.", make.one()),
                why,
                None,
            );
            return;
        }
    };
    let kind = make.folder();
    let before = pages::recipes(&folder, kind);
    let done = super::put(&Target::Create(folder.clone(), kind), Some(value));
    let made = pages::recipes(&folder, kind)
        .into_iter()
        .find(|f| !before.contains(f));
    match (done, made) {
        (Ok(()), Some(file)) => {
            let name = pages::title(&file);
            super::output::say(
                k,
                super::output::Level::Info,
                super::output::From::Studio,
                format!("Made {name} ({}).", make.title()),
            );
            open(k, make, file, 0);
        }
        (Err(why), _) => super::actions::fail(k, "It could not be saved.", why, None),
        (Ok(()), None) => {}
    }
}

/// To a step of the open flow.
pub fn go(k: &mut Kit, step: usize) {
    let Some(f) = k.flow.as_mut() else {
        return;
    };
    let last = f.make.steps().len() - 1;
    f.step = step.min(last);
    f.more = false;
    k.cursor = 0;
    k.scroll = 0;
    if f.step() == Step::Publish {
        k.share_project = super::mod_of(&k.sel);
    }
    super::refresh(k);
}

/// Back to the list of the project's things.
pub fn leave(k: &mut Kit) {
    k.flow = None;
    k.picker = false;
    k.things_open = false;
    if let Some(folder) = super::current_project(k) {
        super::select(k, Sel::Mod(folder));
    }
}

/// The chosen file copied into the project in place of the game's.
pub fn chosen_file(k: &mut Kit, file: &Path, chosen: &Path) {
    let v = pages::load(file);
    let Some(replaces) = v.get("replaces").and_then(Value::as_str).map(str::to_owned) else {
        return;
    };
    let wanted = if replaces.ends_with(".map") {
        "map"
    } else {
        "scd"
    };
    let right = chosen
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(wanted));
    if !right {
        super::actions::fail(
            k,
            "That is not the right kind of file.",
            format!("{replaces} can only be replaced by a .{wanted} file."),
            None,
        );
        return;
    }
    let folder = pages::mod_of(file);
    let relative = format!("{}/{replaces}", crate::mods::FILES);
    let target = folder.join(&relative);
    if let Some(dir) = target.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    super::remember(&target);
    match std::fs::copy(chosen, &target) {
        Ok(_) => {
            let done = super::put(&key(file, &[Seg::Key("file")]), Some(json!(relative)));
            super::say(k, done.map(|()| "Your file is in the project.".to_owned()));
            super::refresh(k);
        }
        Err(e) => super::actions::fail(k, "The file could not be copied.", e.to_string(), None),
    }
}

// ---------------------------------------------------------------------------
// Drawing.

/// A row's height on a step page.
pub const ROW_H: f32 = 44.;
/// Room under the chosen row for its help.
const HELP_H: f32 = 40.;

/// Where the parts of a flow page are: the content's rectangle, the first
/// row's top, and how many rows fit.
pub struct Page {
    pub area: Rect,
    pub rows_top: f32,
    pub rows: usize,
    /// A row's height, the room kept under the chosen row for its help, and
    /// where the Show more line goes (none: there is none).
    pub row_h: f32,
    pub help_h: f32,
    pub more_y: Option<f32>,
}

pub const HEAD_H: f32 = 132.;
pub const FOOT_H: f32 = 64.;

pub fn page(k: &Kit) -> Page {
    let m = Layout::of(k).center;
    let area = [m[0], m[1] + HEAD_H, m[2], m[3] - HEAD_H - FOOT_H];
    let bottom = area[1] + area[3];
    let Some(t) = timeline_box(k) else {
        // The Show more line and the check under the rows, and the chosen
        // row's help under it.
        let top = match preview_rect(k) {
            Some(r) if stacked(k) => r[1] + r[3] + 14.,
            _ => area[1] + 84.,
        };
        let room = bottom - top - 76. - HELP_H;
        return Page {
            area,
            rows_top: top,
            rows: (room / ROW_H).max(1.) as usize,
            row_h: ROW_H,
            help_h: HELP_H,
            more_y: Some(bottom - 70.),
        };
    };
    // Under the timeline (the Hitboxes step): lower rows, the help only
    // where three rows still fit with it, Show more only when there is
    // more, and the rest scrolled.
    let top = t[1] + t[3] + 10.;
    let more = more_count(k) > 0;
    let room = bottom - top - if more { 70. } else { 30. };
    let row_h = 38.;
    let help_h = if room >= 3. * row_h + HELP_H {
        HELP_H
    } else {
        0.
    };
    Page {
        area,
        rows_top: top,
        rows: ((room - help_h) / row_h).max(1.) as usize,
        row_h,
        help_h,
        more_y: more.then_some(bottom - 66.),
    }
}

/// The timeline's place on an ability's Hitboxes step (the centre's frame
/// the timeline is laid out in: its top is `CARD_H` above the bars).
pub fn timeline_box(k: &Kit) -> Option<Rect> {
    let f = k.flow.as_ref()?;
    if f.make != Make::Ability || f.step() != Step::Hitboxes || k.store.classic {
        return None;
    }
    let m = Layout::of(k).center;
    let v = pages::load(&f.file);
    let hits = v.get("hits").and_then(Value::as_array).map_or(0, Vec::len);
    // The tracks `timeline` lays out: the animation, the copied
    // animation's own windows where there is room, then the hits.
    let mut tracks = hits;
    if let Some(a) = pages::animation_of(v.get("animation"), &k.game) {
        tracks += 1;
        for (windows, room) in [(&a.hits, 9), (&a.combo, 7), (&a.free, 6)] {
            if !windows.is_empty() && hits < room {
                tracks += 1;
            }
        }
    }
    let (top, right) = match preview_rect(k) {
        Some(r) if stacked(k) => (r[1] + r[3] + 12., m[0] + m[2] - 12.),
        Some(r) => (m[1] + HEAD_H + 62., r[0] - 14.),
        None => (m[1] + HEAD_H + 62., m[0] + m[2] - 12.),
    };
    Some([
        m[0] + 12.,
        top,
        right - m[0] - 12.,
        58. + tracks.max(1) as f32 * super::TRACK_STEP + 24.,
    ])
}

/// The centre's frame the timeline code lays itself out in, so its own
/// drawing and dragging land in `timeline_box`.
pub fn timeline_frame(k: &Kit) -> Option<Rect> {
    timeline_box(k).map(|b| [b[0], b[1] - super::CARD_H, b[2], b[3] + super::CARD_H])
}

pub fn draw(k: &Kit, c: &mut Ctx) {
    let m = Layout::of(k).center;
    c.fill(m, theme::BG, 1.);
    match &k.flow {
        Some(f) => flow_page(k, c, f, m),
        None if k.picker => picker(k, c, m),
        None => match super::current_project(k) {
            Some(folder) if k.things_open => list(k, c, m, &folder),
            Some(folder) => super::room_view::draw(k, c, m, &folder),
            None => nothing_open(c, m),
        },
    }
}

fn nothing_open(c: &mut Ctx, m: Rect) {
    let cx = m[0] + m[2] / 2.;
    c.icon(Icon::Studio, [cx, m[1] + 150.], 48., theme::SKY, 0.5);
    c.write(
        Face::Bold,
        20.,
        [cx, m[1] + 196.],
        0.5,
        "No project open",
        theme::INK,
        1.,
    );
    c.write(
        Face::Plain,
        14.,
        [cx, m[1] + 226.],
        0.5,
        "Make a project, then choose what to make in it.",
        theme::SOFT,
        1.,
    );
    c.button(
        [cx - 80., m[1] + 260., 160., 38.],
        "New Project",
        Some(Icon::Plus),
        Btn::Primary,
        Some(Ui::NewProject),
    );
}

/// The type picker's cards: their least width and height, and the gap.
const PICK_CARD_W: f32 = 300.;
const PICK_CARD_H: f32 = 128.;
const PICK_GAP: f32 = 20.;

/// The picker's grid in the centre `m`: the cards' left and top, their
/// width, columns, and how many rows fit.
pub fn picker_grid(m: Rect) -> (f32, f32, f32, usize, usize) {
    let x = m[0] + 32.;
    let avail = m[2] - 64.;
    let cols = (((avail + PICK_GAP) / (PICK_CARD_W + PICK_GAP)) as usize).clamp(1, 4);
    let w = ((avail - PICK_GAP * (cols as f32 - 1.)) / cols as f32)
        .floor()
        .min(440.);
    let top = m[1] + 112.;
    let fit = (((m[1] + m[3] - 16. - top + PICK_GAP) / (PICK_CARD_H + PICK_GAP)) as usize).max(1);
    (x, top, w, cols, fit)
}

/// How far the picker can scroll, in rows.
pub fn picker_rows_hidden(k: &Kit) -> usize {
    let (_, _, _, cols, fit) = picker_grid(Layout::of(k).center);
    ALL.len().div_ceil(cols).saturating_sub(fit)
}

/// "What do you want to make?": a card for every kind, as many across as
/// fit at a comfortable width, scrolled a row at a time when they do not
/// all fit.
fn picker(k: &Kit, c: &mut Ctx, m: Rect) {
    let (x, top, w, cols, fit) = picker_grid(m);
    c.write(
        Face::Bold,
        24.,
        [x, m[1] + 24.],
        0.,
        "What do you want to make?",
        theme::INK,
        1.,
    );
    c.para(
        Face::Plain,
        14.,
        [x, m[1] + 62.],
        m[2] - 64. - 180.,
        "Every kind walks the same steps: Basics, Stats, Effects, Animation, Hitboxes where it hits, Test, Publish.",
        theme::SOFT,
        2,
    );
    if super::current_project(k).is_some_and(|p| !things(&p).is_empty()) {
        c.button(
            [m[0] + m[2] - 32. - 140., m[1] + 24., 140., 34.],
            "Back to list",
            Some(Icon::List),
            Btn::Quiet,
            Some(Ui::FlowList),
        );
    }
    let first = k.picker_scroll.min(picker_rows_hidden(k));
    for (i, make) in ALL.iter().enumerate() {
        let (col, line) = (i % cols, i / cols);
        if line < first || line >= first + fit {
            continue;
        }
        let y = top + (line - first) as f32 * (PICK_CARD_H + PICK_GAP);
        let r = [x + col as f32 * (w + PICK_GAP), y, w, PICK_CARD_H];
        let (hot, focused) = c.hit(r, Ui::FlowNew(*make), theme::CORNER);
        let lift = c.ease(&format!("kind{i}"), if hot || focused { 1. } else { 0. });
        c.round(
            r,
            theme::CORNER,
            theme::mix(theme::LINE, 0x55555c, lift),
            1.,
        );
        c.round(
            grow(r, -1.),
            theme::CORNER - 1.,
            theme::mix(theme::PANEL, theme::RAISED, lift),
            1.,
        );
        let tile = [r[0] + 20., r[1] + 20., 44., 44.];
        c.round(tile, 8., theme::BG_LOW, 1.);
        c.icon(
            make.icon(),
            [tile[0] + 22., tile[1] + 22.],
            22.,
            theme::SKY,
            1.,
        );
        let tx = tile[0] + tile[2] + 14.;
        let title = c.fit(Face::Bold, 16.5, make.title(), r[0] + r[2] - tx - 16.);
        c.write(
            Face::Bold,
            16.5,
            [tx, r[1] + 19.],
            0.,
            &title,
            theme::INK,
            1.,
        );
        let (badge, colour) = make.badge();
        c.round([tx, r[1] + 48., 7., 7.], 3.5, colour, 1.);
        let badge = c.fit(Face::Plain, 12.5, badge, r[0] + r[2] - tx - 30.);
        c.write(
            Face::Plain,
            12.5,
            [tx + 13., r[1] + 42.],
            0.,
            &badge,
            colour,
            1.,
        );
        c.para(
            Face::Plain,
            13.5,
            [r[0] + 20., r[1] + 76.],
            r[2] - 40.,
            make.line(),
            theme::SOFT,
            2,
        );
    }
    let hidden = picker_rows_hidden(k);
    if hidden > 0 {
        let words = if first < hidden {
            "More kinds below: scroll"
        } else {
            "Scroll up for the first kinds"
        };
        c.write(
            Face::Plain,
            12.5,
            [m[0] + m[2] - 32., m[1] + m[3] - 22.],
            1.,
            words,
            theme::FAINT,
            1.,
        );
    }
}

/// The project's things, each opening its own flow, and Add another.
fn list(k: &Kit, c: &mut Ctx, m: Rect, folder: &Path) {
    let x = m[0] + 24.;
    let name = c.fit(Face::Bold, 22., &pages::mod_name(folder), m[2] - 420.);
    c.write(Face::Bold, 22., [x, m[1] + 18.], 0., &name, theme::INK, 1.);
    c.write(
        Face::Plain,
        13.5,
        [x, m[1] + 52.],
        0.,
        "Things in this mod",
        theme::SOFT,
        1.,
    );
    let right = m[0] + m[2] - 24.;
    play_buttons(k, c, right, m[1] + 16.);
    c.button(
        [right - 380., m[1] + 16., 150., 34.],
        "Add another",
        Some(Icon::Plus),
        Btn::Plain,
        Some(Ui::FlowPick),
    );
    let all = things(folder);
    let first = k.list_scroll.min(all.len().saturating_sub(1));
    let mut y = m[1] + 84.;
    let bottom = m[1] + m[3] - 20.;
    let count = all.len();
    for (n, (make, file)) in all.into_iter().enumerate().skip(first) {
        if y + 48. > bottom {
            let more = count - n;
            c.write(
                Face::Plain,
                12.,
                [m[0] + m[2] - 24., bottom - 4.],
                1.,
                &format!("{more} more below: scroll"),
                theme::FAINT,
                1.,
            );
            break;
        }
        let r = [x, y, m[2] - 48., 46.];
        let (hot, _) = c.hit(r, Ui::FlowOpen(file.clone()), theme::CORNER);
        c.panel(r, if hot { theme::RAISED } else { theme::PANEL });
        c.icon(make.icon(), [r[0] + 24., r[1] + 23.], 16., theme::SKY, 1.);
        let title = c.fit(Face::Body, 15., &pages::title(&file), r[2] * 0.45);
        c.write(
            Face::Body,
            15.,
            [r[0] + 46., c.mid(r[1], r[3], 15.)],
            0.,
            &title,
            theme::INK,
            1.,
        );
        c.write(
            Face::Plain,
            13.,
            [r[0] + r[2] * 0.52, c.mid(r[1], r[3], 13.)],
            0.,
            make.title(),
            theme::SOFT,
            1.,
        );
        let good = reads_right(make, &file);
        let (icon, colour, words) = if good {
            (Icon::Check, theme::GOOD, "Reads right")
        } else {
            (Icon::Warn, theme::WARN, "Needs a fix")
        };
        c.icon(icon, [r[0] + r[2] - 110., r[1] + 23.], 11., colour, 1.);
        c.write(
            Face::Plain,
            12.5,
            [r[0] + r[2] - 98., c.mid(r[1], r[3], 12.5)],
            0.,
            words,
            colour,
            1.,
        );
        y += 54.;
    }
}

/// Whether a thing's recipe reads right as written.
pub fn reads_right(make: Make, file: &Path) -> bool {
    match make {
        Make::Ability => pages::reads_right(file, recipe::ATTACKS),
        Make::Magic => pages::reads_right(file, recipe::SPELLS),
        Make::Item | Make::Keyblade => pages::reads_right(file, tables::ITEMS),
        Make::Text => pages::reads_right(file, tables::TEXTS),
        Make::Map | Make::Sound | Make::Cutscene => {
            plain_problem(&std::fs::read(file).unwrap_or_default()).is_none()
        }
        _ => tables::table(&std::fs::read(file).unwrap_or_default()).is_ok(),
    }
}

/// Play (or Stop while the game runs), right-aligned at `right`.
fn play_buttons(k: &Kit, c: &mut Ctx, right: f32, y: f32) {
    if k.run.is_some() {
        c.button(
            [right - 100., y, 100., 34.],
            "Stop",
            Some(Icon::Stop),
            Btn::Plain,
            Some(Ui::StopGame),
        );
        c.button(
            [right - 222., y, 114., 34.],
            "Reload",
            Some(Icon::Restore),
            Btn::Quiet,
            Some(Ui::ReloadGame),
        );
    } else {
        c.button(
            [right - 100., y, 100., 34.],
            "Play",
            Some(Icon::Play),
            Btn::Primary,
            Some(Ui::Play),
        );
    }
}

fn reach_words(reach: Reach) -> (Icon, u32, String) {
    match reach {
        Reach::Game => (Icon::Check, theme::GOOD, "Works in the game".into()),
        Reach::Untried => (
            Icon::Info,
            theme::SKY,
            "Goes into the game's files; not watched in play yet".into(),
        ),
        Reach::Not(why) => (
            Icon::Warn,
            theme::WARN,
            format!("Not in the game yet: {why}."),
        ),
        Reach::Unused(why) => (
            Icon::Info,
            theme::FAINT,
            format!("Nothing to set here: {why}."),
        ),
    }
}

fn step_words(make: Make, step: Step) -> &'static str {
    match step {
        Step::Basics => "What it is and what it is called.",
        Step::Stats => match make {
            Make::Ability => {
                "When it is used: on the ground or in the air, and how far the target is."
            }
            _ => "Its numbers.",
        },
        Step::Effects => match make {
            Make::Ability => {
                "How hard each hit lands, and the hit it copies (knockback, element, effect)."
            }
            Make::Enemy => "What hurts it, and what it drops.",
            Make::Character => "What it has from the start.",
            Make::Drive => "The ability each level gives.",
            Make::Keyblade | Make::Item => "What it gives or does.",
            _ => "What it does.",
        },
        Step::Animation => match make {
            Make::Ability => "The animation it plays and how fast.",
            _ => "How it moves.",
        },
        Step::Hitboxes => match make {
            Make::Ability => "When the weapon hits: drag the blue bars, or set the frames below.",
            _ => "How far it reaches and how big it is.",
        },
        Step::Move => "Build it on the stage and the timeline.",
        Step::Test => "Play it in the game with only this project on.",
        Step::Publish => "Make one file players can put in their mods folder.",
    }
}

fn flow_page(k: &Kit, c: &mut Ctx, f: &Flow, m: Rect) {
    let x = m[0] + 32.;
    let right = m[0] + m[2] - 32.;
    let steps = f.make.steps();
    let step = f.step();
    // The thing and its kind.
    let title = c.fit(Face::Bold, 26., &pages::title(&f.file), m[2] - 480.);
    c.write(Face::Bold, 26., [x, m[1] + 16.], 0., &title, theme::INK, 1.);
    let what = c.fit(
        Face::Plain,
        12.5,
        &format!("{} · {}", f.make.title(), f.make.made_as()),
        m[2] - 420.,
    );
    c.write(
        Face::Plain,
        13.,
        [x, m[1] + 52.],
        0.,
        &what,
        theme::FAINT,
        1.,
    );
    play_buttons(k, c, right, m[1] + 18.);
    c.button(
        [right - 340., m[1] + 18., 106., 34.],
        "All things",
        Some(Icon::List),
        Btn::Quiet,
        Some(Ui::FlowList),
    );
    // The step bar.
    let mut sx = x;
    let sy = m[1] + 82.;
    for (i, s) in steps.iter().enumerate() {
        let word = format!("{}  {}", i + 1, s.word());
        let w = c.measure(Face::Body, 14., &word) + 34.;
        let r = [sx, sy, w, 34.];
        let (hot, _) = c.hit(r, Ui::FlowStep(i), 17.);
        let on = i == f.step;
        let fill = if on {
            theme::SELECT
        } else if hot {
            theme::RAISED
        } else {
            theme::PANEL
        };
        c.round(
            r,
            17.,
            if on { theme::SKY } else { theme::LINE },
            if on { 0.9 } else { 1. },
        );
        c.round(grow(r, -1.), 16., fill, 1.);
        let ink = if on {
            theme::INK
        } else if i < f.step {
            theme::SOFT
        } else {
            theme::FAINT
        };
        c.write(
            Face::Body,
            14.,
            [r[0] + w / 2., c.mid(r[1], r[3], 14.)],
            0.5,
            &word,
            ink,
            1.,
        );
        sx += w;
        if i + 1 < steps.len() {
            c.icon(Icon::Right, [sx + 12., sy + 17.], 8., theme::FAINT, 1.);
            sx += 24.;
        }
    }
    c.fill([m[0], m[1] + HEAD_H - 1., m[2], 1.], theme::LINE, 1.);
    if step == Step::Move {
        super::builder::draw(k, c);
        foot(k, c, f, m);
        return;
    }
    // The step's heading and whether it reaches the game.
    let p = page(k);
    let a = p.area;
    c.write(
        Face::Bold,
        17.,
        [x, a[1] + 12.],
        0.,
        step.word(),
        theme::INK,
        1.,
    );
    let sw = c.measure(Face::Bold, 17., step.word());
    c.write(
        Face::Plain,
        13.5,
        [x + sw + 14., a[1] + 15.],
        0.,
        step_words(f.make, step),
        theme::SOFT,
        1.,
    );
    if !matches!(step, Step::Test | Step::Publish) {
        let (icon, colour, words) = reach_words(f.make.reach(step));
        c.icon(icon, [x + 7., a[1] + 48.], 11., colour, 1.);
        let room = rows_right(k, a) - x - 24.;
        c.para(
            Face::Plain,
            12.,
            [x + 20., a[1] + 40.],
            room,
            &words,
            colour,
            2,
        );
    }
    match step {
        Step::Test => test_page(k, c, f, &p),
        Step::Publish => publish_page(k, c, &p),
        _ => {
            if let Some(b) = timeline_box(k) {
                c.panel(b, theme::BG_LOW);
                super::draw::timeline_view(k, c);
                // The preview's frame on the timeline.
                if let Some(t) = super::timeline(k)
                    && k.preview.ticks > 0.
                {
                    let x = t.x(k.preview.tick.min(t.frames));
                    c.fill(
                        [
                            x - 1.,
                            t.track_top - 14.,
                            2.,
                            b[1] + b[3] - t.track_top - 10.,
                        ],
                        theme::SKY,
                        0.9,
                    );
                }
            }
            rows_page(k, c, f, &p);
            draw_preview(k, c);
        }
    }
    foot(k, c, f, m);
}

/// Back and Next along the bottom of a step.
fn foot(k: &Kit, c: &mut Ctx, f: &Flow, m: Rect) {
    let _ = k;
    let x = m[0] + 32.;
    let right = m[0] + m[2] - 32.;
    let steps = f.make.steps();
    let step = f.step();
    // Back and Next.
    let fy = m[1] + m[3] - FOOT_H + 10.;
    c.fill([m[0], fy - 10., m[2], 1.], theme::LINE, 1.);
    c.button(
        [x, fy, 110., 36.],
        "Back",
        None,
        Btn::Plain,
        (f.step > 0).then_some(Ui::FlowStep(f.step.saturating_sub(1))),
    );
    let note = format!("Step {} of {} · {}", f.step + 1, steps.len(), step.word());
    c.write(
        Face::Plain,
        12.5,
        [m[0] + m[2] / 2., c.mid(fy, 36., 12.5)],
        0.5,
        &note,
        theme::FAINT,
        1.,
    );
    if f.step + 1 < steps.len() {
        let next = format!("Next: {}", steps[f.step + 1].word());
        let w = c.measure(Face::Body, 14., &next) + 40.;
        c.button(
            [right - w, fy, w, 36.],
            &next,
            None,
            Btn::Primary,
            Some(Ui::FlowStep(f.step + 1)),
        );
    } else {
        c.button(
            [right - 150., fy, 150., 36.],
            "Done",
            Some(Icon::Check),
            Btn::Plain,
            Some(Ui::FlowList),
        );
    }
}

/// A step's rows as a short form: label, value, and its control.
fn rows_page(k: &Kit, c: &mut Ctx, f: &Flow, p: &Page) {
    let a = p.area;
    let x = a[0] + 32.;
    let w = rows_right(k, a) - x;
    let value_x = x + (w * 0.36).clamp(170., 280.).round();
    let first = k.scroll.min(k.rows.len());
    let mouse = c.mouse;
    if k.rows.is_empty() {
        let words = match f.make.reach(f.step()) {
            Reach::Not(_) | Reach::Unused(_) => "Nothing to set on this step. Next goes on.",
            _ => "Nothing to set here yet.",
        };
        c.write(
            Face::Plain,
            14.,
            [x, p.rows_top + 6.],
            0.,
            words,
            theme::SOFT,
            1.,
        );
    }
    let help_h = p.help_h;
    for (line, i) in (first..k.rows.len()).take(p.rows).enumerate() {
        let r = &k.rows[i];
        let below = first <= k.cursor && k.cursor < i;
        let y = p.rows_top + line as f32 * p.row_h + if below { help_h } else { 0. };
        let rr = [x, y, w, p.row_h - 4.];
        if r.kind == Kind::Head {
            if r.value.is_empty() {
                c.label([x + 4., y + 12.], &r.label);
            } else {
                c.write(
                    Face::Plain,
                    13.5,
                    [x + 12., c.mid(y, p.row_h - 4., 13.5)],
                    0.,
                    &r.label,
                    theme::SOFT,
                    1.,
                );
                c.write(
                    Face::Body,
                    13.5,
                    [value_x, c.mid(y, p.row_h - 4., 13.5)],
                    0.,
                    &r.value,
                    theme::FAINT,
                    1.,
                );
            }
            continue;
        }
        let on = i == k.cursor;
        if on && !r.help.is_empty() && help_h > 0. {
            c.para(
                Face::Plain,
                13.,
                [x + 14., y + p.row_h - 1.],
                w - 28.,
                &r.help,
                theme::SOFT,
                2,
            );
        }
        let (hot, _) = c.hit(rr, Ui::Row(i), 6.);
        if help_h == 0. && !r.help.is_empty() {
            // No room for the help under the row: it shows on the mouse.
            c.cuts.push((rr, r.help.clone()));
        }
        if on {
            c.round(rr, 6., theme::SELECT, 1.);
            c.fill([rr[0], rr[1] + 6., 3., rr[3] - 12.], theme::SKY, 1.);
        } else if hot || mouse.is_some_and(|mm| inside(rr, mm)) {
            c.round(rr, 6., theme::RAISED, 1.);
        } else {
            c.round(rr, 6., theme::PANEL, 1.);
        }
        // The field a dragged Explorer line can be dropped on.
        if super::carry::target(k) == Some(r.label.as_str()) {
            super::carry::mark_target(c, rr, true);
        }
        let ty = c.mid(y, p.row_h - 4., 15.);
        let action = matches!(r.kind, Kind::Do(_)) && r.value.is_empty();
        let label = c.fit(Face::Plain, 15., &r.label, value_x - x - 24.);
        c.write(
            Face::Plain,
            15.,
            [x + 14., ty],
            0.,
            &label,
            if action { theme::SKY } else { theme::SOFT },
            1.,
        );
        let typing = k
            .typing
            .as_ref()
            .filter(|t| on && t.purpose.asks().is_none() && !matches!(t.purpose, Purpose::Ws(_)));
        let value = match typing {
            Some(t) => format!(
                "{}{}",
                t.text,
                if (k.now * 2.) as i32 % 2 == 0 {
                    "|"
                } else {
                    " "
                }
            ),
            None => r.value.clone(),
        };
        let numberish = matches!(r.kind, Kind::Number { .. } | Kind::Tri(_));
        let room = w - (value_x - x) - if numberish { 90. } else { 40. };
        if typing.is_some() {
            let value = c.fit(Face::Body, 14., &value, room);
            c.write(Face::Body, 14., [value_x, ty], 0., &value, theme::SKY, 1.);
        } else {
            c.fit_lines(
                Face::Body,
                15.,
                [value_x, y],
                room,
                p.row_h - 4.,
                &value,
                theme::INK,
            );
        }
        let end = x + w;
        match r.kind {
            Kind::Number { .. } | Kind::Tri(_) => {
                for (n, (word, by)) in [("-", -1), ("+", 1)].into_iter().enumerate() {
                    let b = [end - 72. + n as f32 * 36., y + 3., 30., p.row_h - 10.];
                    let (hot, _) = c.hit(b, Ui::RowStep(i, by), 5.);
                    c.round(b, 5., if hot { 0x46464c } else { theme::RAISED }, 1.);
                    c.write(
                        Face::Bold,
                        15.,
                        [b[0] + 15., c.mid(b[1], b[3], 15.)],
                        0.5,
                        word,
                        theme::INK,
                        1.,
                    );
                }
            }
            Kind::Pick { .. } => c.icon(
                Icon::Down,
                [end - 18., y + (p.row_h - 4.) / 2.],
                9.,
                theme::SOFT,
                1.,
            ),
            Kind::Do(_) if !r.value.is_empty() => c.icon(
                Icon::Folder,
                [end - 18., y + (p.row_h - 4.) / 2.],
                12.,
                theme::SOFT,
                1.,
            ),
            Kind::Text(..) => c.icon(
                Icon::Code,
                [end - 18., y + (p.row_h - 4.) / 2.],
                11.,
                theme::FAINT,
                1.,
            ),
            _ => {}
        }
    }
    let shown_end = first + p.rows;
    let bottom = a[1] + a[3];
    // A scroll bar beside rows that do not all fit.
    if k.rows.len() > p.rows {
        let track = [
            x + w + 8.,
            p.rows_top,
            4.,
            p.rows as f32 * p.row_h + help_h - 4.,
        ];
        c.round(track, 2., theme::LINE, 1.);
        let n = k.rows.len() as f32;
        let thumb_h = (track[3] * p.rows as f32 / n).max(18.);
        let at = track[1] + (track[3] - thumb_h) * first as f32 / (n - p.rows as f32).max(1.);
        c.round([track[0], at, 4., thumb_h], 2., theme::SOFT, 1.);
    }
    if shown_end < k.rows.len() {
        c.write(
            Face::Plain,
            13.,
            [x + w, p.more_y.map_or(bottom - 26., |y| y + 8.)],
            1.,
            "More below: scroll",
            theme::FAINT,
            1.,
        );
    }
    // Show more.
    let more = more_count(k);
    if let (true, Some(more_y)) = (more > 0, p.more_y) {
        let words = if f.more {
            "Show less".to_owned()
        } else {
            format!("Show more ({more})")
        };
        c.button(
            [x, more_y, 180., 34.],
            &words,
            Some(if f.more { Icon::Up } else { Icon::Down }),
            Btn::Quiet,
            Some(Ui::FlowMore),
        );
    }
    // The check.
    let (icon, colour, line) = match (&k.problem, k.checking) {
        (Some(problem), _) => (Icon::Warn, theme::WARN, format!("Needs a fix: {problem}")),
        (None, true) => (
            Icon::History,
            theme::SOFT,
            "Checking against the game...".to_owned(),
        ),
        (None, false) => {
            let against = k
                .flow
                .as_ref()
                .and_then(|f| kind_of(&f.file))
                .is_some_and(|kind| {
                    kind == recipe::ATTACKS
                        || kind == tables::ITEMS
                        || kind == recipe::SPELLS
                        || tables::TABLE_KINDS.contains(&kind)
                });
            let line = if against && !k.game.attacks.is_empty() {
                "Ready: the installed game's files take it"
            } else {
                "Reads right"
            };
            (Icon::Check, theme::GOOD, line.to_owned())
        }
    };
    c.icon(icon, [x + 7., bottom - 12.], 10., colour, 1.);
    let line = c.fit(Face::Plain, 12., &line, w - 30.);
    c.write(
        Face::Plain,
        12.,
        [x + 20., bottom - 20.],
        0.,
        &line,
        colour,
        1.,
    );
}

/// What to look for in the game, kind by kind.
fn test_words(make: Make, file: &Path) -> String {
    match make {
        Make::Ability => "Play opens the test room with your ability turned on. Attack the Shadow: your move is tried just before the one it behaves like.".into(),
        Make::Magic => "Play opens the test room. Open Magic in the command menu: your spell is listed after the game's six.".into(),
        Make::Keyblade => "Play opens the test room. A new Keyblade is in Sora's Weapons list: equip it and swing.".into(),
        Make::Item => "Play opens the test room with nine of a new item in stock. Open Items in the menu to see and use it.".into(),
        Make::Enemy => {
            let v = pages::load(file);
            let shadow = pages::get(&v, &[Seg::Key("game"), Seg::At(0), Seg::Key("Id")])
                .and_then(Value::as_i64)
                == Some(34);
            if shadow {
                "Play opens the test room, whose enemy is a Shadow: fight it to feel your change.".into()
            } else {
                "The test room's enemy is a Shadow. Your enemy is changed wherever it appears in the game; Play from title to meet it.".into()
            }
        }
        Make::Character => "Play opens the test room. Sora's own starting record shows in the HP and MP gauges.".into(),
        Make::Drive => "Play opens the test room; Drive into the form and gain EXP to reach the changed levels.".into(),
        Make::Limit | Make::Summon => "Play opens the test room; the command shows its name and cost where the game offers it.".into(),
        Make::Map => "Play from title and walk to the room you replaced.".into(),
        Make::Sound => "Play from title and go where the track or sound plays.".into(),
        Make::Cutscene => "Nothing of a cutscene plan reaches the game yet, so there is nothing to see in play.".into(),
        Make::Text => "Play opens the test room. Open the menus to read your words.".into(),
    }
}

fn test_page(k: &Kit, c: &mut Ctx, f: &Flow, p: &Page) {
    let a = p.area;
    let x = a[0] + 24.;
    let w = a[2] - 48.;
    let y = a[1] + 72.;
    c.para(
        Face::Plain,
        14.5,
        [x, y],
        w,
        &test_words(f.make, &f.file),
        theme::INK,
        3,
    );
    let by = y + 54.;
    if k.run.is_some() {
        c.button(
            [x, by, 150., 40.],
            "Stop",
            Some(Icon::Stop),
            Btn::Plain,
            Some(Ui::StopGame),
        );
        c.button(
            [x + 160., by, 170., 40.],
            "Reload changes",
            Some(Icon::Restore),
            Btn::Plain,
            Some(Ui::ReloadGame),
        );
    } else {
        c.button(
            [x, by, 150., 40.],
            "Play",
            Some(Icon::Play),
            Btn::Primary,
            Some(Ui::Play),
        );
        c.button(
            [x + 160., by, 170., 40.],
            "Play from title",
            Some(Icon::Home),
            Btn::Plain,
            Some(Ui::PlayTitle),
        );
    }
    c.button(
        [x + 340., by, 190., 40.],
        "Check the project",
        Some(Icon::Shield),
        Btn::Quiet,
        Some(Ui::CheckProject),
    );
    // The thing's own check.
    let (icon, colour, line) = match (&k.problem, k.checking) {
        (Some(problem), _) => (
            Icon::Warn,
            theme::WARN,
            format!("Needs a fix first: {problem}"),
        ),
        (None, true) => (
            Icon::History,
            theme::SOFT,
            "Checking against the game...".to_owned(),
        ),
        (None, false) => (Icon::Check, theme::GOOD, "This one reads right.".to_owned()),
    };
    c.icon(icon, [x + 7., by + 66.], 11., colour, 1.);
    c.para(
        Face::Plain,
        13.5,
        [x + 22., by + 58.],
        w - 30.,
        &line,
        colour,
        2,
    );
    // The log.
    let ly = by + 100.;
    c.label([x, ly], "Log");
    let log = [x, ly + 20., w, a[1] + a[3] - ly - 30.];
    c.panel(log, theme::BG_LOW);
    let lines: Vec<&super::output::Line> = k.output.lines.iter().rev().take(40).collect();
    let fits = ((log[3] - 16.) / 17.).max(0.) as usize;
    let shown: Vec<&&super::output::Line> = lines.iter().take(fits).collect();
    for (n, line) in shown.iter().rev().enumerate() {
        let colour = match line.level {
            super::output::Level::Error => theme::BAD,
            super::output::Level::Warn => theme::WARN,
            super::output::Level::Good => theme::GOOD,
            _ => theme::SOFT,
        };
        let text = format!("{}  {}", line.from.word(), line.text);
        let text = c.fit(Face::Mono, 11.5, &text, log[2] - 24.);
        c.write(
            Face::Mono,
            11.5,
            [log[0] + 12., log[1] + 8. + n as f32 * 17.],
            0.,
            &text,
            colour,
            1.,
        );
    }
    c.button(
        [log[0] + log[2] - 210., ly - 6., 100., 24.],
        "Copy log",
        None,
        Btn::Quiet,
        Some(Ui::OutCopy),
    );
    c.button(
        [log[0] + log[2] - 104., ly - 6., 104., 24.],
        "Full Output",
        None,
        Btn::Quiet,
        Some(Ui::Panel(super::Panel::Output)),
    );
}

fn publish_page(k: &Kit, c: &mut Ctx, p: &Page) {
    let a = p.area;
    let x = a[0] + 24.;
    let Some(folder) = super::mod_of(&k.sel) else {
        return;
    };
    let m = pages::load(&folder.join("mod.json"));
    let text = |key: &str| m.get(key).and_then(Value::as_str).unwrap_or("").to_owned();
    let typing = |field: Field| {
        k.typing
            .as_ref()
            .filter(|t| matches!(t.purpose, Purpose::Ws(f) if f == field))
            .map(|t| t.text.clone())
    };
    let left = super::share::left_to_do(k, &folder);
    let mut y = a[1] + 76.;
    let lx = x + 130.;
    let fw = (a[2] * 0.56).min(560.);
    let mark = |c: &mut Ctx, y: f32, ok: bool| {
        let (icon, colour) = if ok {
            (Icon::Check, theme::GOOD)
        } else {
            (Icon::Warn, theme::WARN)
        };
        c.icon(icon, [x + 6., y + 9.], 11., colour, 1.);
    };
    let field = |c: &mut Ctx, y: f32, label: &str, key: &str, hint: &str, f: Field, ok: bool| {
        mark(c, y, ok);
        c.write(Face::Body, 13.5, [x + 20., y], 0., label, theme::SOFT, 1.);
        c.field(
            [lx, y - 7., fw, 30.],
            "",
            &text(key),
            hint,
            typing(f).as_deref(),
            Ui::Type(f),
            false,
        );
    };
    field(
        c,
        y,
        "Title",
        "name",
        "What players will see",
        Field::ShareTitle,
        !text("name").trim().is_empty(),
    );
    y += 40.;
    field(
        c,
        y,
        "Description",
        "description",
        "One or two sentences on what it changes",
        Field::ShareDescription,
        text("description").trim().len() >= 12,
    );
    y += 40.;
    let logo = folder.join(m.get("logo").and_then(Value::as_str).unwrap_or("logo.png"));
    let cover = k.pictures.get(&logo).copied().flatten();
    mark(
        c,
        y,
        logo.is_file() && !k.pictures.get(&logo).is_some_and(Option::is_none),
    );
    c.write(Face::Body, 13.5, [x + 20., y], 0., "Cover", theme::SOFT, 1.);
    if let Some((sheet, size)) = cover {
        c.picture([lx, y - 8., 54., 32.], sheet, size);
    }
    c.button(
        [lx + 64., y - 7., 150., 30.],
        "Choose picture",
        Some(Icon::Image),
        Btn::Plain,
        Some(Ui::ShareCover),
    );
    y += 40.;
    let tags: Vec<String> = m
        .get("tags")
        .and_then(Value::as_array)
        .map(|t| {
            t.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    mark(c, y, !tags.is_empty());
    c.write(Face::Body, 13.5, [x + 20., y], 0., "Tags", theme::SOFT, 1.);
    let mut tx = lx;
    for tag in super::share::TAGS {
        let w = c.chip_width(tag);
        c.chip(
            [tx, y - 5., w, 26.],
            tag,
            tags.iter().any(|t| t == tag),
            Some(Ui::ShareTagToggle(tag.to_owned())),
        );
        tx += w + 6.;
    }
    y += 40.;
    let version = text("version");
    let has_note = !left.iter().any(|l| l.contains("changelog"));
    field(
        c,
        y,
        "Version",
        "version",
        "1.0",
        Field::ShareVersion,
        !version.is_empty() && has_note,
    );
    c.button(
        [lx + fw + 10., y - 7., 150., 30.],
        if has_note {
            "New version"
        } else {
            "Write its note"
        },
        Some(Icon::Plus),
        Btn::Plain,
        Some(Ui::ShareBump),
    );
    y += 56.;
    let ready = left.is_empty();
    c.button(
        [x, y, 180., 42.],
        "Export .kh2mod",
        Some(Icon::Export),
        Btn::Primary,
        ready.then_some(Ui::ShareExport),
    );
    let (icon, colour, words) = match left.first() {
        Some(first) => (Icon::Warn, theme::WARN, format!("Still to do: {first}")),
        None => (
            Icon::Check,
            theme::GOOD,
            "Ready: the file goes to the mods folder's exported folder.".to_owned(),
        ),
    };
    c.icon(icon, [x + 200., y + 21.], 11., colour, 1.);
    c.write(
        Face::Plain,
        13.5,
        [x + 214., c.mid(y, 42., 13.5)],
        0.,
        &words,
        colour,
        1.,
    );
    if let Some(done) = &k.exported {
        let words = format!("Last export: {}", done.display());
        let words = c.fit(Face::Plain, 12., &words, a[2] - 60.);
        c.write(Face::Plain, 12., [x, y + 54.], 0., &words, theme::FAINT, 1.);
    }
    c.button(
        [x, a[1] + a[3] - 40., 240., 30.],
        "Show more: the full page",
        Some(Icon::Down),
        Btn::Quiet,
        Some(Ui::Go(super::Place::Share)),
    );
}

// ---------------------------------------------------------------------------
// The live preview beside the step's rows.

/// Where the preview sits on a step page (right of the rows), when the
/// thing has something to show.
pub fn preview_rect(k: &Kit) -> Option<Rect> {
    let f = k.flow.as_ref()?;
    if matches!(f.step(), Step::Test | Step::Publish | Step::Move)
        || k.store.classic
        || k.preview.want == super::preview::Want::Nothing
    {
        return None;
    }
    let m = Layout::of(k).center;
    let (left, right, avail) = preview_span(m);
    if stacked(k) {
        // Over the rows, under the step's heading and its reach line.
        let h = ((m[3] - HEAD_H - FOOT_H) * 0.4).clamp(240., 440.).round();
        return Some([left, m[1] + HEAD_H + 74., right - left, h]);
    }
    let top = m[1] + HEAD_H + 16.;
    let w = match k.store.preview_share {
        // The rows take a comfortable width (no wider than reads well) and
        // the preview the rest.
        0 => {
            let rows = if f.step() == Step::Hitboxes {
                0.6
            } else {
                0.54
            };
            let form = (avail * rows).clamp(400f32.min(avail * 0.6), 940.);
            preview_width(avail, 1. - form / avail)
        }
        n => preview_width(avail, n as f32 / 100.),
    };
    // Not much taller than wide: in a tall window the picture keeps a
    // shape the model fills.
    let h = (m[3] - HEAD_H - FOOT_H - 28.).min((w * 1.3).max(320.));
    Some([right - w, top, w, h])
}

/// A narrow, tall centre (a portrait window): the preview goes over the
/// rows instead of beside them.
pub fn stacked(k: &Kit) -> bool {
    let m = Layout::of(k).center;
    m[2] - 64. < 760. && m[3] >= 860.
}

/// The gap between a step page's rows and its preview (the edge dragged
/// to share the width between them runs down its middle).
pub const PREVIEW_GAP: f32 = 28.;

/// The rows' left, the preview's right, and the width the two share.
fn preview_span(m: Rect) -> (f32, f32, f32) {
    let (left, right) = (m[0] + 32., m[0] + m[2] - 32.);
    (left, right, right - left - PREVIEW_GAP)
}

/// The preview's width for a share of `avail`: the rows keep at least 400
/// and the preview at least 280 (when there is room for both).
fn preview_width(avail: f32, share: f32) -> f32 {
    let most = (avail - 400.).max(avail * 0.4);
    (avail * share).clamp(280f32.min(most), most).round()
}

/// The share (in %) that puts the edge between the rows and the preview
/// at `x`.
pub fn preview_share_at(k: &Kit, x: f32) -> Option<u32> {
    k.flow.as_ref()?;
    let (_, right, avail) = preview_span(Layout::of(k).center);
    let w = right - x - PREVIEW_GAP / 2.;
    Some(((w / avail.max(1.)) * 100.).round().clamp(20., 75.) as u32)
}

/// The preview's picture and its scrub bar inside `preview_rect`.
pub fn picture_rect(r: Rect) -> Rect {
    [r[0], r[1], r[2], r[3] - 46.]
}

pub fn scrub_rect(r: Rect) -> Rect {
    [r[0] + 44., r[1] + r[3] - 30., r[2] - 120., 18.]
}

/// The right edge of the rows: left of the preview when there is one.
pub fn rows_right(k: &Kit, area: Rect) -> f32 {
    match preview_rect(k) {
        Some(r) if !stacked(k) => r[0] - PREVIEW_GAP,
        _ => area[0] + (area[2] - 32.).min(32. + 860.),
    }
}

/// An imported model's file and placement written in a recipe's `model`.
pub fn imported_of(file: &Path, v: &Value) -> Option<super::preview::Imported> {
    let m = v.get("model")?;
    let name = m.get("file")?.as_str()?;
    let three = |key: &str| -> [f32; 3] {
        let a = m.get(key).and_then(Value::as_array);
        std::array::from_fn(|i| {
            a.and_then(|a| a.get(i))
                .and_then(Value::as_f64)
                .unwrap_or(0.) as f32
        })
    };
    Some(super::preview::Imported {
        file: pages::mod_of(file).join(name),
        scale: m.get("scale").and_then(Value::as_f64).unwrap_or(100.) as f32,
        rotate: three("rotate"),
        offset: three("offset"),
    })
}

/// The game model whose skeleton a character's or an enemy's look goes on:
/// the party's three, and the enemies the rewrite's code names a model
/// for.
pub fn look_model(make: Make, v: &Value) -> Option<&'static str> {
    match make {
        Make::Character => {
            let who = pages::get(v, &[Seg::Key("records"), Seg::At(0), Seg::Key("Character")])
                .and_then(Value::as_u64)?;
            match who {
                1 => Some("P_EX100"),
                2 => Some("P_EX020"),
                3 => Some("P_EX030"),
                _ => None,
            }
        }
        Make::Enemy => {
            let base = v.get("base").and_then(Value::as_u64).or_else(|| {
                pages::get(v, &[Seg::Key("game"), Seg::At(0), Seg::Key("Id")])
                    .and_then(Value::as_u64)
            });
            match base {
                Some(34) => Some("M_EX020"),
                _ => None,
            }
        }
        _ => None,
    }
}

/// The joints a look's recipe puts on bones by hand.
fn look_bones(v: &Value) -> Vec<(String, usize)> {
    v.get("look")
        .and_then(|l| l.get("bones"))
        .and_then(Value::as_object)
        .map(|b| {
            b.iter()
                .filter_map(|(n, v)| Some((n.clone(), v.as_u64()? as usize)))
                .collect()
        })
        .unwrap_or_default()
}

/// The user's look a character or enemy recipe imports, for the preview.
pub fn look_of(file: &Path, v: &Value) -> Option<super::preview::LookWant> {
    let name = v.get("look")?.get("file")?.as_str()?;
    Some(super::preview::LookWant {
        file: pages::mod_of(file).join(name),
        bones: look_bones(v),
    })
}

type LookFound = Option<(Vec<creator::look::Joint>, usize)>;

/// How a look's joints land on a game model's bones (`creator::look`),
/// read once per file, size and fix-ups; with the skeleton's bone count.
fn look_report(model: &str, path: &Path, by_hand: &[(String, usize)]) -> LookFound {
    type Key = (String, PathBuf, u64, Vec<(String, usize)>);
    static CACHE: std::sync::LazyLock<std::sync::Mutex<Vec<(Key, LookFound)>>> =
        std::sync::LazyLock::new(Default::default);
    let size = std::fs::metadata(path).ok()?.len();
    let key = (model.to_owned(), path.to_path_buf(), size, by_hand.to_vec());
    let mut cache = CACHE.lock().ok()?;
    if let Some((_, found)) = cache.iter().find(|(k, _)| *k == key) {
        return found.clone();
    }
    let found = (|| {
        let game = creator::game::Game::find().ok()?;
        let bytes = game.read(&format!("obj/{model}.mdlx")).ok()?;
        let (_, rest) = data::clip_import::skeleton_of_file(&bytes).ok()?;
        let user = creator::import::read_gltf(&std::fs::read(path).ok()?).ok()?;
        let bind = creator::look::bind(&user, &rest, by_hand);
        Some((bind.joints, rest.len()))
    })();
    cache.push((key, found.clone()));
    found
}

/// A character's or an enemy's own look: import, the rig to make it on,
/// and (Show more) which joint lands on which bone, each one changeable.
fn look_rows(make: Make, file: &Path, v: &Value, simple: &mut Vec<Row>, more: &mut Vec<Row>) {
    let model = look_model(make, v);
    let who = match model {
        Some("P_EX100") => "Sora",
        Some("P_EX020") => "Donald",
        Some("P_EX030") => "Goofy",
        Some("M_EX020") => "the Shadow",
        _ => "it",
    };
    let block = v.get("look").filter(|b| b.is_object());
    let now = block
        .and_then(|b| b.get("file"))
        .and_then(Value::as_str)
        .map_or_else(
            || "none: the game's model".to_owned(),
            |f| f.rsplit('/').next().unwrap_or(f).to_owned(),
        );
    simple.push(row(
        "Your own look",
        now,
        format!(
            "Import a skinned model (.glb, .gltf, .fbx or .blend; the last two need Blender) drawn in place of {who}'s model and moved by {who}'s own animations. Make it on {who}'s rig (Show more): joints named bone_000, bone_001, ... land on those bones; others land on the bone at their place."
        ),
        Kind::Do(Act::ImportLook(file.to_path_buf())),
    ));
    let Some(model) = model else {
        more.push(row(
            "Skeleton",
            "not known yet",
            "The Studio knows the skeletons of Sora, Donald, Goofy and the Shadow; a look for this one cannot be shown yet.",
            Kind::Head,
        ));
        return;
    };
    more.push(row(
        &format!("Get {who}'s rig for Blender"),
        "",
        "Writes the skeleton as a .glb (bone_000, bone_001, ...). Import it in Blender, model and skin your look on its bones, export a .glb or save the .blend, and import that here.",
        Kind::Do(Act::ExportRigOf(model.to_owned())),
    ));
    let Some(path) = block
        .and_then(|b| b.get("file"))
        .and_then(Value::as_str)
        .map(|f| pages::mod_of(file).join(f))
    else {
        return;
    };
    let by_hand = look_bones(v);
    let Some((joints, bones)) = look_report(model, &path, &by_hand) else {
        simple.push(row(
            "Look file",
            "cannot be read",
            "The file the recipe names is missing from the mod, is not a glTF, or the game's model could not be read.",
            Kind::Head,
        ));
        return;
    };
    use creator::look::How;
    let count = |how: How| joints.iter().filter(|j| j.how == how).count();
    more.push(row(
        "Joints on bones",
        format!(
            "{} by name, {} by place, {} by hand, {} with their parent",
            count(How::ByName),
            count(How::ByPlace),
            count(How::ByHand),
            count(How::WithParent)
        ),
        "How each joint of your look found its bone. Pick another bone for any joint below.",
        Kind::Head,
    ));
    // The joints not put on by name first: they are the ones to check.
    let mut order: Vec<&creator::look::Joint> =
        joints.iter().filter(|j| j.how != How::ByName).collect();
    order.extend(joints.iter().filter(|j| j.how == How::ByName));
    let hand: serde_json::Map<String, Value> =
        by_hand.iter().map(|(n, b)| (n.clone(), json!(b))).collect();
    for j in order.into_iter().take(24) {
        let mut automatic = hand.clone();
        automatic.remove(&j.name);
        let mut options = vec![Opt {
            label: "Automatic".into(),
            detail: "by name, else by place".into(),
            value: Value::Object(automatic),
        }];
        options.extend((0..bones).map(|b| {
            let mut map = hand.clone();
            map.insert(j.name.clone(), json!(b));
            Opt {
                label: format!("bone {b:03}"),
                detail: String::new(),
                value: Value::Object(map),
            }
        }));
        more.push(row(
            &format!("  {}", j.name),
            format!("bone {:03}, {}", j.bone, j.how.words()),
            "The bone this joint moves with. Automatic puts it on by its name, else by its place.",
            Kind::Pick {
                title: format!("BONE FOR {}", j.name.to_uppercase()),
                options,
                target: key(file, &[Seg::Key("look"), Seg::Key("bones")]),
            },
        ));
    }
    more.push(row(
        "Use the game's model again",
        "",
        "Takes your look off (the file stays in the mod's models folder).",
        Kind::Do(Act::Choose(key(file, &[Seg::Key("look")]), Value::Null)),
    ));
}

/// The user's animation an attack recipe imports, for the preview.
pub fn clip_of(file: &Path, v: &Value) -> Option<super::preview::ClipWant> {
    let block = v.get("imported_animation")?;
    let name = block.get("file")?.as_str()?;
    Some(super::preview::ClipWant {
        file: pages::mod_of(file).join(name),
        name: block.get("clip").and_then(Value::as_str).map(str::to_owned),
        map: block
            .get("bones")
            .and_then(Value::as_object)
            .map(|b| {
                b.iter()
                    .filter_map(|(n, v)| Some((n.clone(), v.as_u64()? as usize)))
                    .collect()
            })
            .unwrap_or_default(),
    })
}

/// What the preview shows for the open thing: Sora playing an ability's
/// animation with the Keyblade, a spell's cast pose, a Keyblade, a
/// character, an enemy; an imported model as placed.
pub fn preview_want(k: &Kit) -> super::preview::Want {
    use super::preview::Want;
    let Some(f) = &k.flow else {
        return Want::Nothing;
    };
    let v = pages::load(&f.file);
    let sora = |motion: Option<u16>| Want::Model {
        model: "P_EX100".into(),
        motion: motion.map(|m| ("obj/P_EX100.mset".to_owned(), m)),
        weapon: Some("W_EX010".into()),
        imported_weapon: None,
        clip: None,
        effect: None,
        look: None,
        mix: None,
    };
    let model = |name: &str| Want::Model {
        model: name.to_owned(),
        motion: None,
        weapon: None,
        imported_weapon: None,
        clip: None,
        effect: None,
        look: None,
        mix: None,
    };
    match f.make {
        Make::Ability => {
            let number = pages::animation_of(v.get("animation"), &k.game).map(|a| a.number);
            let mut want = sora(number);
            // An animation of one of Sora's other bodies: from its set.
            if let (Want::Model { motion, .. }, Some((b, number))) =
                (&mut want, super::builder::borrowed_of(k, &v))
            {
                *motion = Some((b.set.clone(), number));
            }
            if let (Want::Model { clip, .. }, Some(c)) = (&mut want, clip_of(&f.file, &v)) {
                *clip = Some(c);
            }
            // The move's own mix of animations.
            if let (
                Want::Model {
                    mix, clip: None, ..
                },
                Some(map),
            ) = (&mut want, v.as_object())
                && let Ok(layers) = creator::recipe::layers(map)
                && !layers.is_empty()
            {
                *mix = Some(layers);
            }
            want
        }
        Make::Magic => {
            let from = v.get("moves_like").filter(|m| m.is_object()).unwrap_or(&v);
            let like = from.get("like").and_then(Value::as_str).unwrap_or("fire");
            let tier = from.get("tier").and_then(Value::as_u64).unwrap_or(1) as u8;
            let base = recipe::BEHAVIOURS
                .iter()
                .find(|b| b.name.eq_ignore_ascii_case(like))
                .map_or(0, |b| b.magic_type);
            let motion = k
                .game
                .tables
                .spell_motions
                .iter()
                .find(|(t, l, _)| *t == base && *l == tier)
                .and_then(|(_, _, m)| u16::try_from(*m).ok());
            // The effect it looks like (its own spell's when not set).
            let looks = v.get("looks_like").filter(|m| m.is_object()).unwrap_or(&v);
            let look_like = looks.get("like").and_then(Value::as_str).unwrap_or(like);
            let look_tier = looks.get("tier").and_then(Value::as_u64).unwrap_or(1) as u8;
            let look_type = recipe::BEHAVIOURS
                .iter()
                .find(|b| b.name.eq_ignore_ascii_case(look_like))
                .map_or(base, |b| b.magic_type);
            let effect = k
                .game
                .tables
                .spell_files
                .iter()
                .find(|(t, l, _)| *t == look_type && *l == look_tier)
                .map(|(_, _, f)| {
                    if f.contains('/') {
                        f.clone()
                    } else {
                        format!("magic/{f}")
                    }
                });
            let mut want = sora(motion);
            if let Want::Model { effect: e, .. } = &mut want {
                *e = effect;
            }
            want
        }
        Make::Keyblade => {
            if let Some(user) = imported_of(&f.file, &v) {
                return Want::Model {
                    model: "P_EX100".into(),
                    motion: None,
                    weapon: None,
                    imported_weapon: Some(user),
                    clip: None,
                    effect: None,
                    look: None,
                    mix: None,
                };
            }
            let field = |key: &str| {
                v.get("entry")
                    .and_then(|e| e.get(key))
                    .or_else(|| {
                        v.get("game")
                            .and_then(|g| g.get("entry"))
                            .and_then(|e| e.get(key))
                    })
                    .and_then(Value::as_u64)
                    .unwrap_or(0)
            };
            let amount = (field("Flag1") + field("Rank") * 256) as u16;
            k.game
                .tables
                .weapon_models
                .iter()
                .find(|(a, _)| *a == amount)
                .map_or(Want::Nothing, |(_, name)| model(name))
        }
        Make::Character | Make::Enemy => {
            let Some(name) = look_model(f.make, &v) else {
                return Want::Nothing;
            };
            let mut want = if name == "P_EX100" {
                sora(None)
            } else {
                model(name)
            };
            // A look of the user's own plays the model's first motion, so
            // its skin is seen following the bones.
            if let (Want::Model { motion, look, .. }, Some(l)) = (&mut want, look_of(&f.file, &v)) {
                *motion = Some((format!("obj/{name}.mset"), 0));
                *look = Some(l);
            }
            want
        }
        _ => imported_of(&f.file, &v).map_or(Want::Nothing, Want::Imported),
    }
}

/// The preview: the picture, its play button and scrub bar with the hit
/// windows, and what it is doing.
pub fn draw_preview(k: &Kit, c: &mut Ctx) {
    let Some(r) = preview_rect(k) else {
        return;
    };
    draw_preview_in(k, c, r);
}

/// The preview drawn in `r` (a step page's, or the asset browser's).
pub fn draw_preview_in(k: &Kit, c: &mut Ctx, r: Rect) {
    let pic = picture_rect(r);
    c.panel(pic, theme::BG_LOW);
    let v = &k.preview;
    if let (Some(sheet), true) = (v.sheet, v.status.is_empty()) {
        c.picture(grow(pic, -1.), sheet, v.size);
        super::preview::shown_at(grow(pic, -1.), c.px);
    } else {
        let words = if v.status.is_empty() {
            "Reading the model..."
        } else {
            v.status.as_str()
        };
        c.para(
            Face::Plain,
            13.,
            [pic[0] + 16., pic[1] + 16.],
            pic[2] - 32.,
            words,
            theme::SOFT,
            4,
        );
    }
    // A hit landing now.
    if let Some(i) = v.marks.iter().position(|m| (m[0]..=m[1]).contains(&v.tick)) {
        c.round([pic[0], pic[1], pic[2], 3.], 1., theme::BAD, 1.);
        c.round(
            [pic[0], pic[1] + pic[3] - 3., pic[2], 3.],
            1.,
            theme::BAD,
            1.,
        );
        c.round(
            [pic[0] + 8., pic[1] + 8., 104., 24.],
            5.,
            theme::BG_LOW,
            0.9,
        );
        c.write(
            Face::Bold,
            13.,
            [pic[0] + 16., pic[1] + 11.],
            0.,
            &format!("Hit {} lands", i + 1),
            theme::BAD,
            1.,
        );
    }
    c.write(
        Face::Plain,
        11.5,
        [pic[0] + pic[2] - 10., pic[1] + pic[3] - 20.],
        1.,
        "Drag to turn · wheel to zoom",
        theme::FAINT,
        1.,
    );
    if v.ticks <= 0. {
        return;
    }
    let by = r[1] + r[3] - 36.;
    c.icon_button(
        [r[0], by, 32., 30.],
        if v.playing { Icon::Stop } else { Icon::Play },
        if v.playing { "Pause" } else { "Play" },
        false,
        Some(Ui::PreviewPlay),
    );
    let bar = scrub_rect(r);
    c.round(bar, 9., theme::LINE, 1.);
    let x = |t: f32| bar[0] + (t / v.ticks).clamp(0., 1.) * bar[2];
    for m in &v.marks {
        c.round(
            [
                x(m[0]),
                bar[1] + 4.,
                (x(m[1]) - x(m[0])).max(3.),
                bar[3] - 8.,
            ],
            3.,
            theme::BAD,
            0.85,
        );
    }
    c.round(
        [x(v.tick) - 2., bar[1] - 3., 4., bar[3] + 6.],
        2.,
        theme::SKY,
        1.,
    );
    c.write(
        Face::Plain,
        12.,
        [r[0] + r[2], by + 7.],
        1.,
        &format!("{:.0} / {:.0}", v.tick, v.ticks),
        theme::SOFT,
        1.,
    );
}

/// The row that imports a user's own model for an item recipe.
fn model_row(file: &Path, v: &Value) -> Row {
    let now = v
        .get("model")
        .and_then(|m| m.get("file"))
        .and_then(Value::as_str)
        .map_or_else(
            || "none: the game's model".to_owned(),
            |f| f.rsplit('/').next().unwrap_or(f).to_owned(),
        );
    row(
        "Your own model",
        now,
        "Import a model of your own (.glb, .gltf, .obj, .fbx or .blend; the last three need Blender). It is copied into the mod and drawn in Sora's hand in place of the game's model.",
        Kind::Do(Act::ImportModel(file.to_path_buf())),
    )
}

/// The size, turn and offset of a user's model (Show more).
fn placement_rows(file: &Path, v: &Value) -> Vec<Row> {
    let Some(m) = v.get("model").filter(|m| m.is_object()) else {
        return Vec::new();
    };
    let num = |path: &[Seg]| -> f64 {
        pages::get(m, &path[1..])
            .and_then(Value::as_f64)
            .unwrap_or(0.)
    };
    let mut rows = vec![row(
        "Model size",
        pages::number(num(&[Seg::Key("model"), Seg::Key("scale")]).max(0.)),
        "How big your model is drawn: 100 turns metres of a 3D program into the game's units.",
        Kind::Number {
            target: key(file, &[Seg::Key("model"), Seg::Key("scale")]),
            step: 5.,
            range: [1., 2000.],
            whole: false,
            base: 100.,
            clear: false,
            parent: None,
        },
    )];
    for (block, label, step, range) in [
        ("rotate", "Turn", 15., [-180., 180.]),
        ("offset", "Move", 2., [-300., 300.]),
    ] {
        for (i, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
            let path = [Seg::Key("model"), Seg::Key(block), Seg::At(i)];
            rows.push(row(
                &format!("{label} {axis}"),
                pages::number(num(&path)),
                if block == "rotate" {
                    "Turns your model about this axis, in degrees, in the hand."
                } else {
                    "Moves your model along this axis, in the game's units, in the hand."
                },
                Kind::Number {
                    target: key(file, &path),
                    step,
                    range,
                    whole: false,
                    base: 0.,
                    clear: false,
                    parent: Some((vec![Seg::Key("model"), Seg::Key(block)], json!([0, 0, 0]))),
                },
            ));
        }
    }
    rows.push(row(
        "Use the game's model again",
        "",
        "Takes your model off this item (the file stays in the mod's models folder).",
        Kind::Do(Act::Choose(key(file, &[Seg::Key("model")]), Value::Null)),
    ));
    rows
}

/// A user's model file read (through Blender when it is not glTF), copied
/// into the mod's `models` folder as `.glb` or `.gltf`, and named in the
/// recipe at `file`.
pub fn import_model(k: &mut Kit, file: &Path, chosen: &Path) {
    let ext = chosen
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let bytes = match ext.as_str() {
        "glb" | "gltf" => std::fs::read(chosen).map_err(|e| e.to_string()),
        _ => match super::blender_path() {
            Some(blender) => creator::import::through_blender(&blender, chosen),
            None => Err(format!(
                ".{ext} files need Blender (blender.org) installed; or export a .glb from your 3D program"
            )),
        },
    };
    let checked = bytes.and_then(|b| creator::import::read_gltf(&b).map(|m| (b, m)));
    let (bytes, model) = match checked {
        Ok(found) => found,
        Err(why) => {
            super::actions::fail(k, "The model could not be imported.", why, None);
            return;
        }
    };
    let folder = pages::mod_of(file);
    let stem = chosen.file_stem().map_or_else(
        || "model".to_owned(),
        |s| creator::kit::slug(&s.to_string_lossy()),
    );
    let out_ext = if ext == "gltf" { "gltf" } else { "glb" };
    let relative = format!("models/{stem}.{out_ext}");
    let target = folder.join(&relative);
    let _ = std::fs::create_dir_all(folder.join("models"));
    super::remember(&target);
    if let Err(e) = std::fs::write(&target, &bytes) {
        super::actions::fail(
            k,
            "The model could not be saved in the mod.",
            e.to_string(),
            None,
        );
        return;
    }
    let block = json!({ "file": relative, "scale": 100, "rotate": [0, 0, 0], "offset": [0, 0, 0] });
    let done = super::put(&key(file, &[Seg::Key("model")]), Some(block));
    super::say(
        k,
        done.map(|()| {
            format!(
                "Imported {} parts, {} triangles, {} pictures.",
                model.parts.len(),
                model.triangles(),
                model.images.len()
            )
        }),
    );
    super::output::say(
        k,
        super::output::Level::Good,
        super::output::From::Studio,
        format!("Imported {} into {relative}.", chosen.display()),
    );
    super::refresh(k);
}

/// A user's skinned model as a character's or an enemy's look: read
/// (through Blender when it is not glTF), copied into the mod's `models`
/// folder and named in the recipe's `look` block. Its joints go on the
/// game skeleton's bones by name, then by place (`creator::look`).
pub fn import_look(k: &mut Kit, file: &Path, chosen: &Path) {
    let ext = chosen
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let bytes = match ext.as_str() {
        "glb" | "gltf" => std::fs::read(chosen).map_err(|e| e.to_string()),
        _ => match super::blender_path() {
            Some(blender) => creator::import::through_blender(&blender, chosen),
            None => Err(format!(
                ".{ext} files need Blender (blender.org) installed; or export a .glb from your 3D program"
            )),
        },
    };
    let checked = bytes.and_then(|b| {
        let m = creator::import::read_gltf(&b)?;
        if m.parts.is_empty() {
            return Err("the file holds no mesh".to_owned());
        }
        Ok((b, m))
    });
    let (bytes, model) = match checked {
        Ok(found) => found,
        Err(why) => {
            super::actions::fail(k, "The look could not be imported.", why, None);
            return;
        }
    };
    let folder = pages::mod_of(file);
    let stem = chosen.file_stem().map_or_else(
        || "look".to_owned(),
        |s| creator::kit::slug(&s.to_string_lossy()),
    );
    let out_ext = if ext == "gltf" { "gltf" } else { "glb" };
    let relative = format!("models/{stem}.{out_ext}");
    let target = folder.join(&relative);
    let _ = std::fs::create_dir_all(folder.join("models"));
    super::remember(&target);
    if let Err(e) = std::fs::write(&target, &bytes) {
        super::actions::fail(
            k,
            "The look could not be saved in the mod.",
            e.to_string(),
            None,
        );
        return;
    }
    let done = super::put(
        &key(file, &[Seg::Key("look")]),
        Some(json!({ "file": relative })),
    );
    let skinned = if model.joints.is_empty() {
        "no skeleton: it is carried whole by the root bone".to_owned()
    } else {
        format!("{} joints", model.joints.len())
    };
    super::say(
        k,
        done.map(|()| {
            format!(
                "Imported {} parts, {} triangles; {skinned}.",
                model.parts.len(),
                model.triangles()
            )
        }),
    );
    super::output::say(
        k,
        super::output::Level::Good,
        super::output::From::Studio,
        format!("Imported {} into {relative}.", chosen.display()),
    );
    super::refresh(k);
}

/// What a user's animation file holds: its clips' names and its joints'
/// names, read once per file size.
fn clip_info(path: &Path) -> Option<(Vec<String>, Vec<String>)> {
    type Cache = std::sync::Mutex<Vec<(PathBuf, u64, Option<(Vec<String>, Vec<String>)>)>>;
    static CACHE: std::sync::LazyLock<Cache> = std::sync::LazyLock::new(Default::default);
    let size = std::fs::metadata(path).ok()?.len();
    let mut cache = CACHE.lock().ok()?;
    if let Some((_, _, found)) = cache.iter().find(|(p, s, _)| p == path && *s == size) {
        return found.clone();
    }
    let found = std::fs::read(path)
        .ok()
        .and_then(|b| creator::import::read_gltf(&b).ok())
        .map(|m| {
            (
                m.clips.iter().map(|c| c.name.clone()).collect(),
                m.nodes.iter().map(|n| n.name.clone()).collect(),
            )
        });
    cache.push((path.to_path_buf(), size, found.clone()));
    found
}

/// The rows of an attack's own animation: import, the clip, Sora's rig,
/// and (Show more) which joints land on which of Sora's bones.
fn animation_rows(file: &Path, v: &Value, simple: &mut Vec<Row>, more: &mut Vec<Row>) {
    let block = v.get("imported_animation").filter(|b| b.is_object());
    let now = block
        .and_then(|b| b.get("file"))
        .and_then(Value::as_str)
        .map_or_else(
            || "none: the game's animation".to_owned(),
            |f| f.rsplit('/').next().unwrap_or(f).to_owned(),
        );
    simple.push(row(
        "Your own animation",
        now,
        "Import an animation (.glb, .gltf, .fbx or .blend; the last two need Blender). Make it on Sora's rig (Show more) so each joint lands on his bone. It plays in place of the game's animation; the Keyblade stays in Sora's hand as the copied swing holds it at its start, and the hits keep their frames (Hitboxes).",
        Kind::Do(Act::ImportAnimation(file.to_path_buf())),
    ));
    more.push(row(
        "Get Sora's rig for Blender",
        "",
        "Writes Sora's skeleton as a .glb (bone_000, bone_001, ...). Import it in Blender, animate the bones, export a .glb or save the .blend, and import that here.",
        Kind::Do(Act::ExportRig),
    ));
    let Some(block) = block else { return };
    let Some(path) = block
        .get("file")
        .and_then(Value::as_str)
        .map(|f| pages::mod_of(file).join(f))
    else {
        return;
    };
    let Some((clips, joints)) = clip_info(&path) else {
        simple.push(row(
            "Animation file",
            "cannot be read",
            "The file the recipe names is missing from the mod or is not a glTF.",
            Kind::Head,
        ));
        return;
    };
    let chosen = block
        .get("clip")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .or_else(|| clips.first().cloned())
        .unwrap_or_default();
    simple.push(row(
        "Clip",
        chosen,
        "Which animation of the file plays.",
        Kind::Pick {
            title: "CLIP".into(),
            options: clips
                .iter()
                .map(|c| Opt {
                    label: c.clone(),
                    detail: String::new(),
                    value: json!(c),
                })
                .collect(),
            target: key(file, &[Seg::Key("imported_animation"), Seg::Key("clip")]),
        },
    ));
    let by_hand: Vec<(String, u64)> = block
        .get("bones")
        .and_then(Value::as_object)
        .map(|b| {
            b.iter()
                .filter_map(|(n, v)| Some((n.clone(), v.as_u64()?)))
                .collect()
        })
        .unwrap_or_default();
    let on_bone = |name: &str| {
        by_hand
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, b)| (*b as usize, "by hand"))
            .or_else(|| data::clip_import::bone_of(name).map(|b| (b, "by name")))
    };
    let matched = joints.iter().filter(|j| on_bone(j).is_some()).count();
    more.push(row(
        "Joints on Sora's bones",
        format!("{matched} of {}", joints.len()),
        "Joints named bone_000, bone_001, ... land on that bone of Sora. Others can be put on a bone by hand in the recipe's text: \"imported_animation\": { \"bones\": { \"JointName\": 12 } }.",
        Kind::Head,
    ));
    for j in joints.iter().filter(|j| on_bone(j).is_none()).take(12) {
        more.push(row(
            &format!("  {j}"),
            "not on a bone",
            "This joint moves nothing in the game; give it a bone in the recipe's text.",
            Kind::Head,
        ));
    }
    more.push(row(
        "Use the game's animation again",
        "",
        "Takes your animation off this attack (the file stays in the mod's animations folder).",
        Kind::Do(Act::Choose(
            key(file, &[Seg::Key("imported_animation")]),
            Value::Null,
        )),
    ));
}

/// A user's animation file read (through Blender when it is not glTF),
/// checked to have a clip, copied into the mod's `animations` folder as
/// `.glb` or `.gltf`, and named in the recipe at `file`.
pub fn import_animation(k: &mut Kit, file: &Path, chosen: &Path) {
    let ext = chosen
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let bytes = match ext.as_str() {
        "glb" | "gltf" => std::fs::read(chosen).map_err(|e| e.to_string()),
        _ => match super::blender_path() {
            Some(blender) => creator::import::through_blender(&blender, chosen),
            None => Err(format!(
                ".{ext} files need Blender (blender.org) installed; or export a .glb from your 3D program"
            )),
        },
    };
    let checked = bytes.and_then(|b| {
        let m = creator::import::read_gltf(&b)?;
        if m.clips.is_empty() {
            return Err("the file holds no animation".to_owned());
        }
        Ok((b, m))
    });
    let (bytes, model) = match checked {
        Ok(found) => found,
        Err(why) => {
            super::actions::fail(k, "The animation could not be imported.", why, None);
            return;
        }
    };
    let folder = pages::mod_of(file);
    let stem = chosen.file_stem().map_or_else(
        || "animation".to_owned(),
        |s| creator::kit::slug(&s.to_string_lossy()),
    );
    let out_ext = if ext == "gltf" { "gltf" } else { "glb" };
    let relative = format!("animations/{stem}.{out_ext}");
    let target = folder.join(&relative);
    let _ = std::fs::create_dir_all(folder.join("animations"));
    super::remember(&target);
    if let Err(e) = std::fs::write(&target, &bytes) {
        super::actions::fail(
            k,
            "The animation could not be saved in the mod.",
            e.to_string(),
            None,
        );
        return;
    }
    let first = &model.clips[0];
    let driven = model
        .nodes
        .iter()
        .filter(|n| data::clip_import::bone_of(&n.name).is_some())
        .count();
    let block = json!({ "file": relative, "clip": first.name });
    let done = super::put(&key(file, &[Seg::Key("imported_animation")]), Some(block));
    super::say(
        k,
        done.map(|()| {
            format!(
                "Imported {} clips ({:.1} s first); {driven} of {} joints are on Sora's bones.",
                model.clips.len(),
                first.duration,
                model.nodes.len()
            )
        }),
    );
    super::output::say(
        k,
        super::output::Level::Good,
        super::output::From::Studio,
        format!("Imported {} into {relative}.", chosen.display()),
    );
    super::refresh(k);
}

/// A game model's rig for 3D programs (Sora's is `sora_rig.glb`), written
/// beside the Studio's settings.
pub fn export_rig(k: &mut Kit, name: &str) {
    let made = (|| -> Result<PathBuf, String> {
        let game = creator::game::Game::find()?;
        let model = game
            .read(&format!("obj/{name}.mdlx"))
            .map_err(|e| e.to_string())?;
        let (parents, rest) =
            data::clip_import::skeleton_of_file(&model).map_err(|e| e.to_string())?;
        let folder = creator::game::settings_folder()
            .ok_or("no settings folder")?
            .join("rigs");
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let out = folder.join(if name == "P_EX100" {
            "sora_rig.glb".to_owned()
        } else {
            format!("{}_rig.glb", name.to_lowercase())
        });
        std::fs::write(&out, creator::import::rig_glb(&parents, &rest))
            .map_err(|e| e.to_string())?;
        Ok(out)
    })();
    match made {
        Ok(out) => {
            super::output::say(
                k,
                super::output::Level::Good,
                super::output::From::Studio,
                format!(
                    "The rig of {name} is at {}. Import it in Blender (File > Import > glTF).",
                    out.display()
                ),
            );
            super::say(k, Ok(format!("Wrote the rig to {}.", out.display())));
            #[cfg(windows)]
            let _ = std::process::Command::new("explorer")
                .arg("/select,")
                .arg(&out)
                .spawn();
        }
        Err(why) => super::actions::fail(k, "The rig could not be written.", why, None),
    }
}
