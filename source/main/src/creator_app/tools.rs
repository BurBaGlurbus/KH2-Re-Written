//! The Studio's other tools, in the same three panes: the asset browser
//! (the game's attacks, animations, spells, abilities, items and texts,
//! searched, previewed and turned into a recipe of the project), the play
//! log (what the game said, with plain notes), and the model viewer, which
//! is not built yet and says so.
use super::theme::{self, Btn, Ctx, Icon};
use super::{
    Act, Field, Kit, MIDDLE_X, PROPS_X, Purpose, STATUS_Y, STUDIO_Y, Sel, Target, Tool, Ui, draw,
    pages, recipe, tables,
};
use crate::launcher::paint::{self, Face};
use serde_json::{Value, json};

const LIST_X: f32 = super::SIDE_W;
const LIST_W: f32 = MIDDLE_X - super::SIDE_W + 60.;
const ROW: f32 = 30.;
const LIST_TOP: f32 = STUDIO_Y + 126.;
const ROWS: usize = 15;

/// One thing of the game the browser lists.
pub struct Asset {
    pub kind: u8,
    pub name: String,
    pub detail: String,
    pub lines: Vec<String>,
}

const KINDS: [(u8, &str, Icon); 6] = [
    (0, "Attacks", Icon::Attack),
    (1, "Animations", Icon::Studio),
    (2, "Spells", Icon::Spell),
    (3, "Abilities", Icon::Star),
    (4, "Keyblades & items", Icon::Keyblade),
    (5, "Text", Icon::Text),
];

fn kind_icon(kind: u8) -> Icon {
    KINDS
        .iter()
        .find(|(k, ..)| *k == kind)
        .map_or(Icon::Box, |(_, _, i)| *i)
}

/// Everything the browser can show, before the search.
fn all(k: &Kit) -> Vec<Asset> {
    let g = &k.game;
    let mut out = Vec::new();
    for a in &g.attacks {
        out.push(Asset {
            kind: 0,
            name: a.name.clone(),
            detail: format!(
                "{}{}",
                if a.air { "air" } else { "ground" },
                if a.finisher { " finisher" } else { "" }
            ),
            lines: vec![
                format!("Plays animation {}.", a.animation),
                a.ability_name.as_ref().map_or_else(
                    || "Needs no ability.".into(),
                    |n| format!("Needs the ability {n}."),
                ),
                format!(
                    "Its weapon hits {} time{}.",
                    a.hits.len(),
                    if a.hits.len() == 1 { "" } else { "s" }
                ),
            ],
        });
    }
    for n in &g.animations {
        out.push(Asset {
            kind: 1,
            name: format!("animation {}", n.number),
            detail: format!("{} frames", n.frames),
            lines: vec![
                format!("{} frames long ({:.2} s).", n.frames, n.frames as f32 / 60.),
                if n.attacks.is_empty() {
                    "No attack plays it.".into()
                } else {
                    let names: Vec<String> = n
                        .attacks
                        .iter()
                        .filter_map(|id| {
                            g.attacks
                                .iter()
                                .find(|a| a.id == *id)
                                .map(|a| a.name.clone())
                        })
                        .collect();
                    format!("Played by {}.", names.join(", "))
                },
            ],
        });
    }
    for s in &g.spells {
        out.push(Asset {
            kind: 2,
            name: s.name.clone(),
            detail: format!("{} tier {}", s.like, s.tier),
            lines: vec![
                format!(
                    "Costs {} MP.",
                    if s.cost == 255 {
                        "all".to_owned()
                    } else {
                        s.cost.to_string()
                    }
                ),
                format!(
                    "Hits with {} attack row{}.",
                    s.attacks.len(),
                    if s.attacks.len() == 1 { "" } else { "s" }
                ),
            ],
        });
    }
    for a in &g.abilities {
        out.push(Asset {
            kind: 3,
            name: a.name.clone(),
            detail: format!("{}, {} AP", a.kind, a.ap),
            lines: vec![a.help.clone()],
        });
    }
    for i in g
        .items
        .iter()
        .filter(|i| i.row.is_some() && !i.name.is_empty())
    {
        let row = i.row.clone().unwrap_or_default();
        out.push(Asset {
            kind: 4,
            name: i.name.clone(),
            detail: creator::game::item_kind(i.kind).into(),
            lines: vec![
                i.description.clone(),
                format!(
                    "Strength {}, Magic {}, AP {}.",
                    row.get(2).copied().unwrap_or(0),
                    row.get(3).copied().unwrap_or(0),
                    row.get(5).copied().unwrap_or(0)
                ),
            ],
        });
    }
    for (id, text) in &g.texts {
        out.push(Asset {
            kind: 5,
            name: text.lines().next().unwrap_or("").to_owned(),
            detail: format!("text {id}"),
            lines: vec![text.clone()],
        });
    }
    out
}

/// What the search and the kind leave.
pub fn shown(k: &Kit) -> Vec<Asset> {
    let wanted = k.asset_filter.to_lowercase();
    all(k)
        .into_iter()
        .filter(|a| k.asset_kind.is_none_or(|kind| a.kind == kind))
        .filter(|a| {
            wanted.is_empty()
                || a.name.to_lowercase().contains(&wanted)
                || a.detail.to_lowercase().contains(&wanted)
        })
        .collect()
}

pub fn wheel(k: &mut Kit, by: f32) {
    let count = shown(k).len();
    let step = if by > 0. { -3 } else { 3 };
    k.asset_scroll =
        (k.asset_scroll as i32 + step).clamp(0, count.saturating_sub(ROWS) as i32) as usize;
}

pub fn move_asset(k: &mut Kit, by: i32) {
    let count = shown(k).len();
    if count == 0 {
        return;
    }
    k.asset_cursor = (k.asset_cursor as i32 + by).clamp(0, count as i32 - 1) as usize;
    if k.asset_cursor < k.asset_scroll {
        k.asset_scroll = k.asset_cursor;
    }
    if k.asset_cursor >= k.asset_scroll + ROWS {
        k.asset_scroll = k.asset_cursor + 1 - ROWS;
    }
}

/// "Edit in Studio": the asset becomes a recipe of the current project.
pub fn use_asset(k: &mut Kit, i: usize) {
    let assets = shown(k);
    let Some(asset) = assets.get(i) else { return };
    let Some(folder) = super::mod_of(&k.sel) else {
        super::actions::fail(
            k,
            "There is no project to add it to.",
            "Make or open a project first; then the asset becomes a part of it.",
            Some(("New project".into(), Ui::Use(super::Template::Blank))),
        );
        return;
    };
    let starter = |text: String| serde_json::from_str::<Value>(&text).unwrap_or_default();
    let (target, value) = match asset.kind {
        0 | 1 => {
            let mut v = starter(recipe::starter_attack(&format!(
                "{} copy",
                asset.name.chars().take(18).collect::<String>()
            )));
            let pointer = if asset.kind == 0 {
                json!(asset.name)
            } else {
                json!(
                    asset
                        .name
                        .trim_start_matches("animation ")
                        .parse::<u32>()
                        .unwrap_or(0)
                )
            };
            v["animation"] = pointer.clone();
            if asset.kind == 0 {
                v["like"] = pointer.clone();
                v["hits"][0]["like"] = pointer;
            }
            (Target::Create(folder.clone(), recipe::ATTACKS), v)
        }
        2 => {
            let Some(s) = k.game.spells.iter().find(|s| s.name == asset.name) else {
                return;
            };
            let mut v = starter(recipe::starter_spell(&format!(
                "{} copy",
                s.name.chars().take(10).collect::<String>()
            )));
            v["like"] = json!(s.like);
            v["tier"] = json!(s.tier);
            v["cost"] = json!(s.cost.min(250));
            if let Some(map) = v.as_object_mut() {
                map.remove("numbers");
            }
            (Target::Create(folder.clone(), recipe::SPELLS), v)
        }
        3 => {
            super::actions::toast(
                k,
                "An ability is made with an attack's Unlock: add an attack, then turn on Unlock in its properties.",
                None,
            );
            return;
        }
        4 => {
            let Some(item) = k
                .game
                .items
                .iter()
                .find(|it| it.name == asset.name && it.row.is_some())
            else {
                return;
            };
            (
                Target::Create(folder.clone(), tables::ITEMS),
                pages::item_recipe(item),
            )
        }
        _ => {
            let id: u16 = asset
                .detail
                .trim_start_matches("text ")
                .parse()
                .unwrap_or(0);
            let text = asset.lines.first().cloned().unwrap_or_default();
            let value = json!({"name": format!("Text: {}", asset.name.chars().take(24).collect::<String>()), "file": "sys",
                "texts": [{"id": id, "text": text, "was": text}]});
            (Target::Create(folder.clone(), tables::TEXTS), value)
        }
    };
    let kind = match &target {
        Target::Create(_, kind) => *kind,
        _ => recipe::ATTACKS,
    };
    let before = pages::recipes(&folder, kind);
    super::act(k, Act::Choose(target, value));
    if let Some(file) = pages::recipes(&folder, kind)
        .into_iter()
        .find(|f| !before.contains(f))
    {
        let sel = match kind {
            recipe::ATTACKS => Sel::Attack(file),
            recipe::SPELLS => Sel::Spell(file),
            tables::ITEMS => Sel::Item(file),
            _ => Sel::Text(file),
        };
        k.tool = Tool::Project;
        super::select(k, sel);
        super::actions::toast(
            k,
            format!("Added a copy of {} to the project.", asset.name),
            Some(super::Undo::Studio),
        );
    }
}

/// How worrying a line of the game's log is: 0 fine, 1 a warning, 2 an
/// error.
pub fn severity(line: &str) -> u8 {
    let l = line.to_ascii_lowercase();
    if l.contains("panicked")
        || l.contains("error")
        || l.contains("fatal")
        || l.contains("could not go on")
    {
        2
    } else if l.contains("left out")
        || l.contains("warn")
        || l.contains("could not")
        || l.contains("missing")
    {
        1
    } else {
        0
    }
}

/// A plain note on a line of the log, where one helps.
fn note(line: &str) -> Option<&'static str> {
    let l = line.to_ascii_lowercase();
    if l.starts_with("mods on:") {
        Some("These mods were loaded.")
    } else if l.contains("left out") {
        Some("A part of a mod could not be used; the rest of it still loads.")
    } else if l.contains("panicked") || l.contains("could not go on") {
        Some("The game stopped on an error. Copy the log for a bug report.")
    } else if l.contains("creating new window") {
        Some("The game's window opened.")
    } else {
        None
    }
}

pub fn log_lines(k: &Kit) -> Vec<String> {
    match &k.run {
        Some(run) => run
            .log
            .lock()
            .map(|l| l.iter().cloned().collect())
            .unwrap_or_default(),
        None => k.last_log.clone(),
    }
}

pub fn draw(k: &Kit, c: &mut Ctx) {
    draw::strip(k, c);
    match k.tool {
        Tool::Assets => assets(k, c),
        Tool::Log => log(k, c),
        _ => models(c),
    }
}

fn assets(k: &Kit, c: &mut Ctx) {
    let h = STATUS_Y - STUDIO_Y;
    c.fill([LIST_X, STUDIO_Y, LIST_W, h], theme::PANEL, 1.);
    c.fill([LIST_X + LIST_W - 1., STUDIO_Y, 1., h], theme::LINE, 1.);
    let typing = k
        .typing
        .as_ref()
        .filter(|t| matches!(t.purpose, Purpose::Ws(Field::AssetSearch)))
        .map(|t| t.text.as_str());
    c.field(
        [LIST_X + 12., STUDIO_Y + 12., LIST_W - 24., 32.],
        "",
        &k.asset_filter,
        "Search the game's content",
        typing,
        Ui::Type(Field::AssetSearch),
        false,
    );
    let mut x = LIST_X + 12.;
    let mut y = STUDIO_Y + 52.;
    let mut kinds: Vec<(Option<u8>, &str)> = vec![(None, "All")];
    kinds.extend(KINDS.iter().map(|(kind, name, _)| (Some(*kind), *name)));
    for (kind, name) in kinds {
        let w = c.chip_width(name) - 6.;
        if x + w > LIST_X + LIST_W - 10. {
            x = LIST_X + 12.;
            y += 32.;
        }
        c.chip(
            [x, y, w, 26.],
            name,
            k.asset_kind == kind,
            Some(Ui::AssetKind(kind)),
        );
        x += w + 4.;
    }
    let list = shown(k);
    if k.game.attacks.is_empty() {
        let note = if k.game_note.is_empty() {
            "Reading the game's content..."
        } else {
            "The game was not found, so there is nothing to browse. Settings, Find the game again."
        };
        c.para(
            Face::Plain,
            14.,
            [LIST_X + 16., LIST_TOP + 10.],
            LIST_W - 32.,
            note,
            theme::SOFT,
            3,
        );
    } else if list.is_empty() {
        c.para(
            Face::Plain,
            14.,
            [LIST_X + 16., LIST_TOP + 10.],
            LIST_W - 32.,
            "Nothing by that name. Try fewer letters, or All.",
            theme::SOFT,
            3,
        );
    }
    for (line, i) in (k.asset_scroll..(k.asset_scroll + ROWS).min(list.len())).enumerate() {
        let a = &list[i];
        let r = [
            LIST_X + 6.,
            LIST_TOP + line as f32 * ROW,
            LIST_W - 12.,
            ROW - 2.,
        ];
        let (hot, _) = c.hit(r, Ui::AssetPick(i), 7.);
        if i == k.asset_cursor {
            c.round(r, 7., theme::SELECT, 1.);
        } else if hot {
            c.round(r, 7., theme::RAISED, 1.);
        }
        c.icon(
            kind_icon(a.kind),
            [r[0] + 16., r[1] + 14.],
            12.,
            theme::SOFT,
            1.,
        );
        let name = c.fit(Face::Plain, 13.5, &a.name, r[2] * 0.6);
        c.write(
            Face::Plain,
            13.5,
            [r[0] + 32., r[1] + 6.],
            0.,
            &name,
            theme::INK,
            1.,
        );
        let detail = c.fit(Face::Plain, 12., &a.detail, r[2] * 0.3);
        c.write(
            Face::Plain,
            12.,
            [r[0] + r[2] - 8., r[1] + 7.],
            1.,
            &detail,
            theme::FAINT,
            1.,
        );
    }
    c.write(
        Face::Plain,
        12.,
        [LIST_X + 14., STATUS_Y - 22.],
        0.,
        &format!("{} shown · arrows move · Enter adds it", list.len()),
        theme::FAINT,
        1.,
    );
    // The preview and what to do with it.
    let (x, w) = (LIST_X + LIST_W, PROPS_X - LIST_X - LIST_W);
    let Some(a) = list.get(k.asset_cursor) else {
        return;
    };
    c.round([x + 24., STUDIO_Y + 24., 64., 64.], 12., theme::PANEL, 1.);
    c.icon(
        kind_icon(a.kind),
        [x + 56., STUDIO_Y + 56.],
        30.,
        theme::GOLD,
        1.,
    );
    let name = c.fit(Face::Bold, 22., &a.name, w - 130.);
    c.write(
        Face::Bold,
        22.,
        [x + 104., STUDIO_Y + 28.],
        0.,
        &name,
        theme::INK,
        1.,
    );
    let kind = KINDS
        .iter()
        .find(|(kk, ..)| *kk == a.kind)
        .map_or("", |(_, n, _)| *n);
    c.write(
        Face::Plain,
        14.,
        [x + 104., STUDIO_Y + 62.],
        0.,
        &format!("{kind} · {}", a.detail),
        theme::SOFT,
        1.,
    );
    let mut y = STUDIO_Y + 116.;
    for line in &a.lines {
        y += c.para(
            Face::Plain,
            14.5,
            [x + 24., y],
            w - 48.,
            line,
            theme::INK,
            6,
        ) + 6.;
    }
    // The right pane: what it can become.
    let px = PROPS_X;
    c.fill(
        [px, STUDIO_Y, paint::W - px, STATUS_Y - STUDIO_Y],
        theme::PANEL,
        1.,
    );
    c.fill([px, STUDIO_Y, 1., STATUS_Y - STUDIO_Y], theme::LINE, 1.);
    c.label([px + 16., STUDIO_Y + 14.], "Use it");
    let what = match a.kind {
        0 => {
            "A new attack that starts as a copy of this one: its animation, its conditions, its first hit."
        }
        1 => "A new attack that plays this animation, with one hit to place on its timeline.",
        2 => "A new spell that behaves like this one, with its own name, cost and power.",
        3 => "Abilities are made by an attack's Unlock in this version.",
        4 => "A change to this item: its name, description, Strength, Magic, AP and ability.",
        _ => "A text change: new words in place of these, wherever the game shows them.",
    };
    c.para(
        Face::Plain,
        14.,
        [px + 16., STUDIO_Y + 40.],
        paint::W - px - 32.,
        what,
        theme::SOFT,
        4,
    );
    let project = super::mod_of(&k.sel);
    let label = match &project {
        Some(_) => "Edit in Studio",
        None => "Make a project first",
    };
    c.button(
        [px + 16., STUDIO_Y + 130., paint::W - px - 32., 38.],
        label,
        Some(Icon::Plus),
        Btn::Gold,
        (a.kind != 3 && project.is_some()).then_some(Ui::AssetUse(k.asset_cursor)),
    );
    if let Some(p) = project {
        let words = c.fit(
            Face::Plain,
            12.5,
            &format!("Into {}", pages::mod_name(&p)),
            paint::W - px - 32.,
        );
        c.write(
            Face::Plain,
            12.5,
            [px + 16., STUDIO_Y + 176.],
            0.,
            &words,
            theme::FAINT,
            1.,
        );
    }
    c.para(
        Face::Plain,
        12.5,
        [px + 16., STATUS_Y - 70.],
        paint::W - px - 32.,
        "Pictures and models of the game are not shown here yet; their viewer is coming later.",
        theme::FAINT,
        3,
    );
}

fn log(k: &Kit, c: &mut Ctx) {
    let (x, w) = (super::SIDE_W, paint::W - super::SIDE_W);
    let lines = log_lines(k);
    let head = match &k.run {
        Some(run) => format!("The game is running: {}", run.what),
        None if lines.is_empty() => "Nothing yet".to_owned(),
        None => "The last run".to_owned(),
    };
    c.write(
        Face::Bold,
        18.,
        [x + 24., STUDIO_Y + 18.],
        0.,
        &head,
        theme::INK,
        1.,
    );
    let errors = lines.iter().filter(|l| severity(l) == 2).count();
    let warnings = lines.iter().filter(|l| severity(l) == 1).count();
    c.write(
        Face::Plain,
        13.5,
        [x + 24., STUDIO_Y + 46.],
        0.,
        &format!(
            "{} lines · {errors} errors · {warnings} warnings",
            lines.len()
        ),
        theme::SOFT,
        1.,
    );
    let mut bx = paint::W - 24.;
    for (label, icon, act, kind) in [
        ("Play", Icon::Play, Ui::Play, Btn::Gold),
        ("Copy log", Icon::Copy, Ui::CopyLog, Btn::Plain),
    ] {
        bx -= 120.;
        c.button(
            [bx, STUDIO_Y + 18., 110., 34.],
            label,
            Some(icon),
            kind,
            Some(act),
        );
    }
    let r = [x + 16., STUDIO_Y + 76., w - 32., STATUS_Y - STUDIO_Y - 92.];
    c.panel(r, theme::BG_LOW);
    if lines.is_empty() {
        c.para(Face::Plain, 14.5, [r[0] + 20., r[1] + 20.], r[2] - 40., "Press Play to start the game. What it says while it runs shows here, with a plain note on anything that went wrong.", theme::SOFT, 3);
        return;
    }
    let room = ((r[3] - 20.) / 19.) as usize;
    let mut y = r[1] + 12.;
    for line in lines
        .iter()
        .rev()
        .take(room)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
    {
        let colour = match severity(line) {
            2 => theme::BAD,
            1 => theme::WARN,
            _ => theme::SOFT,
        };
        let text = c.fit(Face::Mono, 12., line, r[2] - 340.);
        c.write(Face::Mono, 12., [r[0] + 14., y], 0., &text, colour, 1.);
        if let Some(n) = note(line) {
            let n = c.fit(Face::Plain, 12., n, 300.);
            c.write(
                Face::Plain,
                12.,
                [r[0] + r[2] - 14., y],
                1.,
                &n,
                theme::SKY,
                1.,
            );
        }
        y += 19.;
    }
}

fn models(c: &mut Ctx) {
    let cx = super::SIDE_W + (paint::W - super::SIDE_W) / 2.;
    let y = STUDIO_Y + 120.;
    c.icon(Icon::Model, [cx, y], 60., theme::SKY, 0.5);
    c.write(
        Face::Bold,
        20.,
        [cx, y + 58.],
        0.5,
        "The texture and model viewer is coming later",
        theme::INK,
        1.,
    );
    c.para(
        Face::Plain,
        14.5,
        [cx - 300., y + 94.],
        600.,
        "Spinning a model and dragging a new texture onto it needs the game's model drawing inside this window, which the Workshop does not have yet. Nothing here is half-built: the other tools work, and a mod can still replace a texture as a file under files/.",
        theme::SOFT,
        5,
    );
    c.button(
        [cx - 90., y + 210., 180., 36.],
        "Open the asset browser",
        Some(Icon::Search),
        Btn::Plain,
        Some(Ui::Tool(Tool::Assets)),
    );
}
