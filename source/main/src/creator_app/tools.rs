//! The KH2 asset Explorer, in the centre: the game's attacks, animations
//! and movesets, spells, abilities, items, texts, models (characters,
//! enemies, weapons, objects), effects, sounds and voices, music, maps and
//! pictures, read from the install once a run, searched, shown in the
//! live preview and turned into a part of the open project; and the
//! project's own imports. The game's log
//! goes to the Output panel; how worrying each of its lines is is judged
//! here.
use super::flow::Make;
use super::theme::{self, Btn, Ctx, Icon};
use super::{Act, Field, Kit, Layout, Purpose, Seg, Sel, Target, Tool, Ui, pages, recipe, tables};
use crate::launcher::paint::Face;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Mutex;

const ROW: f32 = 30.;

/// The kinds column's width.
const KINDS_W: f32 = 200.;

/// The list's left, width and first row, and how many rows it shows.
pub fn list_geometry(k: &Kit) -> (f32, f32, f32, usize) {
    let m = Layout::of(k).center;
    let x = m[0] + KINDS_W;
    let room = m[2] - KINDS_W;
    let w = match k.store.assets_list_w {
        0 => (room * 0.36).clamp(300., 520.).round(),
        n => n as f32,
    }
    .clamp(260f32.min(room * 0.5), (room - 360.).max(room * 0.5));
    let top = m[1] + 94.;
    let rows = ((m[1] + m[3] - top - 40.) / ROW).max(1.) as usize;
    (x, w, top, rows)
}

/// One thing of the game the browser lists.
#[derive(Clone)]
pub struct Asset {
    pub kind: u8,
    pub name: String,
    /// The file's own name, shown smaller after a friendly name (empty:
    /// the name is the file's).
    pub tag: String,
    pub detail: String,
    pub lines: Vec<String>,
    /// The install's file it is (Show more), when it is one.
    pub file: String,
    /// What the live preview shows for it.
    pub preview: Option<super::preview::Want>,
}

const KINDS: [(u8, &str, Icon); 15] = [
    (14, "My imports", Icon::Plus),
    (6, "Characters", Icon::Star),
    (7, "Enemies", Icon::Attack),
    (8, "Weapons", Icon::Keyblade),
    (9, "Objects", Icon::Box),
    (1, "Animations", Icon::Studio),
    (0, "Attacks", Icon::Attack),
    (2, "Spells", Icon::Spell),
    (10, "Effects", Icon::Spell),
    (11, "Sounds & voices", Icon::Text),
    (12, "Music", Icon::Text),
    (13, "Maps", Icon::Box),
    (15, "Pictures", Icon::Box),
    (3, "Abilities", Icon::Star),
    (4, "Keyblades & items", Icon::Keyblade),
];

/// Text is listed after the rest (its own chip).
const TEXT: (u8, &str, Icon) = (5, "Text", Icon::Text);

pub fn kind_icon(kind: u8) -> Icon {
    KINDS
        .iter()
        .chain([&TEXT])
        .find(|(k, ..)| *k == kind)
        .map_or(Icon::Box, |(_, _, i)| *i)
}

fn kind_name(kind: u8) -> &'static str {
    KINDS
        .iter()
        .chain([&TEXT])
        .find(|(k, ..)| *k == kind)
        .map_or("", |(_, n, _)| *n)
}

/// A game model's preview: standing, with its first motion when it has a
/// set.
fn model_want(model: &str, set: Option<&str>) -> super::preview::Want {
    super::preview::Want::Model {
        model: model.to_owned(),
        motion: set.map(|s| (format!("obj/{s}"), 0)),
        weapon: None,
        imported_weapon: None,
        clip: None,
        effect: None,
        look: None,
        mix: None,
    }
}

/// The models, movesets, effects, sounds, music, maps and pictures of
/// the install, and the open project's own imports.
fn files(k: &Kit, out: &mut Vec<Asset>) {
    let t = &k.game.tables;
    let mut seen: Vec<&str> = Vec::new();
    for (id, kind, model, set) in &t.objects {
        if model.is_empty() || seen.contains(&model.as_str()) {
            continue;
        }
        seen.push(model);
        let group = match model.get(..2).unwrap_or("") {
            "P_" | "N_" | "H_" => 6,
            "M_" | "B_" | "E_" => 7,
            "W_" => 8,
            _ => 9,
        };
        let set = (!set.is_empty()).then_some(set.as_str());
        // What the game's tables say it is (journal, party, weapon items).
        let named = t
            .model_names
            .iter()
            .find(|(m, _)| m == model)
            .map(|(_, n)| n.clone());
        out.push(Asset {
            kind: group,
            tag: if named.is_some() {
                model.clone()
            } else {
                String::new()
            },
            name: named.clone().unwrap_or_else(|| model.clone()),
            detail: format!("object {id}"),
            lines: vec![format!(
                "Object {id} of type {kind}{}.",
                set.map_or_else(String::new, |s| format!(", moves from {s}"))
            )],
            file: format!("obj/{model}.mdlx"),
            preview: Some(model_want(model, set)),
        });
        if let Some(s) = set
            && group != 8
        {
            out.push(Asset {
                kind: 1,
                tag: if named.is_some() {
                    s.to_owned()
                } else {
                    String::new()
                },
                name: format!("{} moveset", named.as_deref().unwrap_or(model)),
                detail: "moveset".into(),
                lines: vec![format!(
                    "Every motion {model} plays; the preview plays its first."
                )],
                file: format!("obj/{s}"),
                preview: Some(model_want(model, Some(s))),
            });
        }
    }
    let plain = |kind: u8, list: &[String], what: &str, out: &mut Vec<Asset>| {
        for path in list {
            let name = path
                .rsplit('/')
                .next()
                .unwrap_or(path)
                .split('.')
                .next()
                .unwrap_or(path)
                .to_owned();
            out.push(Asset {
                kind,
                tag: String::new(),
                name,
                detail: what.to_owned(),
                lines: vec![format!("{what} of the game.")],
                file: path.clone(),
                preview: None,
            });
        }
    };
    for e in &t.effects {
        let path = if e.contains('/') {
            e.clone()
        } else {
            format!("magic/{e}")
        };
        let spell = t
            .spell_files
            .iter()
            .find(|(_, _, f)| f == e)
            .and_then(|(ty, tier, _)| {
                let like = recipe::BEHAVIOURS
                    .iter()
                    .find(|b| b.magic_type == *ty)?
                    .name;
                k.game
                    .spells
                    .iter()
                    .find(|s| s.like.eq_ignore_ascii_case(like) && s.tier == *tier)
            });
        let stem = path.rsplit('/').next().unwrap_or(&path).to_owned();
        out.push(Asset {
            kind: 10,
            tag: String::new(),
            name: spell.map_or_else(|| stem.clone(), |s| format!("{} effect", s.name)),
            detail: stem.clone(),
            lines: vec![match spell {
                Some(s) => format!("The effects {} plays ({} tier {}).", s.name, s.like, s.tier),
                None => "A spell effect file of the game.".into(),
            }],
            file: path.clone(),
            preview: Some(super::preview::Want::Model {
                model: "P_EX100".into(),
                motion: None,
                weapon: Some("W_EX010".into()),
                imported_weapon: None,
                clip: None,
                effect: Some(path),
                look: None,
                mix: None,
            }),
        });
    }
    plain(11, &t.sounds, "Sound bank", out);
    plain(11, &t.voices, "Battle voices", out);
    plain(12, &t.music, "Music", out);
    plain(13, &t.maps, "Map", out);
    plain(15, &t.pictures, "Item picture", out);
    // The project's own imports.
    if let Some(folder) = super::mod_of(&k.sel).or_else(|| super::current_project(k)) {
        for (sub, what) in [("models", "Your model"), ("animations", "Your animation")] {
            let Ok(dir) = std::fs::read_dir(folder.join(sub)) else {
                continue;
            };
            for e in dir.flatten() {
                let path = e.path();
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let preview = if sub == "models" {
                    super::preview::Want::Imported(super::preview::Imported {
                        file: path.clone(),
                        scale: 100.,
                        rotate: [0.; 3],
                        offset: [0.; 3],
                    })
                } else {
                    super::preview::Want::Model {
                        model: "P_EX100".into(),
                        motion: None,
                        weapon: None,
                        imported_weapon: None,
                        clip: Some(super::preview::ClipWant {
                            file: path.clone(),
                            name: None,
                            map: Vec::new(),
                        }),
                        effect: None,
                        look: None,
                        mix: None,
                    }
                };
                out.push(Asset {
                    kind: 14,
                    tag: String::new(),
                    name,
                    detail: what.to_owned(),
                    lines: vec![format!(
                        "{what}, imported into this project ({sub} folder)."
                    )],
                    file: format!(
                        "{sub}/{}",
                        path.file_name().unwrap_or_default().to_string_lossy()
                    ),
                    preview: Some(preview),
                });
            }
        }
    }
}

impl Asset {
    /// The model's (or file's) own name.
    pub fn model(&self) -> &str {
        if self.tag.is_empty() {
            &self.name
        } else {
            &self.tag
        }
    }
}

/// A list of assets, shared rather than copied.
pub type Assets = std::sync::Arc<Vec<Asset>>;

/// What a list was made from: the game's lists, the project (its imports,
/// looked at again every few seconds), and for the search's list its words
/// and kind.
type AllKey = (usize, usize, usize, Option<PathBuf>, u64);
type ShownKey = (AllKey, String, Option<u8>);

/// The lists last made: the Explorer draws every frame it shows, and
/// making them (thousands of entries) is not redone for each.
static ALL: Mutex<Option<(AllKey, Assets)>> = Mutex::new(None);
static SHOWN: Mutex<Option<(ShownKey, Assets)>> = Mutex::new(None);

fn all_key(k: &Kit) -> AllKey {
    (
        k.game.attacks.len(),
        k.game.texts.len(),
        k.game.tables.objects.len(),
        super::mod_of(&k.sel).or_else(|| super::current_project(k)),
        (k.now / 3.) as u64,
    )
}

/// Everything the browser can show, before the search.
fn all(k: &Kit) -> Assets {
    let key = all_key(k);
    if let Ok(cache) = ALL.lock()
        && let Some((was, list)) = cache.as_ref()
        && *was == key
    {
        return list.clone();
    }
    let list = std::sync::Arc::new(make_all(k));
    if let Ok(mut cache) = ALL.lock() {
        *cache = Some((key, list.clone()));
    }
    list
}

fn make_all(k: &Kit) -> Vec<Asset> {
    let g = &k.game;
    let mut out = Vec::new();
    for a in &g.attacks {
        out.push(Asset {
            kind: 0,
            tag: String::new(),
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
            file: String::new(),
            preview: Some(sora_motion(a.animation)),
        });
    }
    for n in &g.animations {
        out.push(Asset {
            kind: 1,
            tag: String::new(),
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
            file: "obj/P_EX100.mset".into(),
            preview: Some(sora_motion(n.number)),
        });
    }
    for s in &g.spells {
        out.push(Asset {
            kind: 2,
            tag: String::new(),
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
            file: String::new(),
            preview: None,
        });
    }
    for a in &g.abilities {
        out.push(Asset {
            kind: 3,
            tag: String::new(),
            name: a.name.clone(),
            detail: format!("{}, {} AP", a.kind, a.ap),
            lines: vec![a.help.clone()],
            file: String::new(),
            preview: None,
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
            tag: String::new(),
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
            file: String::new(),
            preview: None,
        });
    }
    for (id, text) in &g.texts {
        out.push(Asset {
            kind: 5,
            tag: String::new(),
            name: {
                let words = text
                    .lines()
                    .map(str::trim)
                    .find(|l| l.chars().filter(char::is_ascii_alphabetic).count() >= 2)
                    .unwrap_or("(no words: a code or a symbol)");
                words.chars().take(80).collect()
            },
            detail: format!("text {id}"),
            lines: vec![text.clone()],
            file: String::new(),
            preview: None,
        });
    }
    files(k, &mut out);
    out
}

/// Sora playing a motion of his set, with the Kingdom Key.
fn sora_motion(number: impl TryInto<u16>) -> super::preview::Want {
    super::preview::Want::Model {
        model: "P_EX100".into(),
        motion: number
            .try_into()
            .ok()
            .map(|n| ("obj/P_EX100.mset".to_owned(), n)),
        weapon: Some("W_EX010".into()),
        imported_weapon: None,
        clip: None,
        effect: None,
        look: None,
        mix: None,
    }
}

/// What the live preview shows for the Explorer's chosen line.
pub fn picked(k: &Kit) -> Option<super::preview::Want> {
    shown(k).get(k.asset_cursor)?.preview.clone()
}

/// What the search and the kind leave.
pub fn shown(k: &Kit) -> Assets {
    let key = (all_key(k), k.asset_filter.clone(), k.asset_kind);
    if let Ok(cache) = SHOWN.lock()
        && let Some((was, list)) = cache.as_ref()
        && *was == key
    {
        return list.clone();
    }
    let wanted = k.asset_filter.to_lowercase();
    let list: Vec<Asset> = all(k)
        .iter()
        .filter(|a| k.asset_kind.is_none_or(|kind| a.kind == kind))
        .filter(|a| {
            wanted.is_empty()
                || a.name.to_lowercase().contains(&wanted)
                || a.detail.to_lowercase().contains(&wanted)
                || a.tag.to_lowercase().contains(&wanted)
                || a.file.to_lowercase().contains(&wanted)
        })
        .cloned()
        .collect();
    let list = std::sync::Arc::new(list);
    if let Ok(mut cache) = SHOWN.lock() {
        *cache = Some((key, list.clone()));
    }
    list
}

pub fn wheel(k: &mut Kit, by: f32) {
    let rows = list_geometry(k).3;
    let count = shown(k).len();
    let step = if by > 0. { -3 } else { 3 };
    k.asset_scroll =
        (k.asset_scroll as i32 + step).clamp(0, count.saturating_sub(rows) as i32) as usize;
}

pub fn move_asset(k: &mut Kit, by: i32) {
    let rows = list_geometry(k).3;
    let count = shown(k).len();
    if count == 0 {
        return;
    }
    k.asset_cursor = (k.asset_cursor as i32 + by).clamp(0, count as i32 - 1) as usize;
    if k.asset_cursor < k.asset_scroll {
        k.asset_scroll = k.asset_cursor;
    }
    if k.asset_cursor >= k.asset_scroll + rows {
        k.asset_scroll = k.asset_cursor + 1 - rows;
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
        0 => {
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
        1 | 6..=15 => {
            use_file(k, asset);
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

/// The file last played, the next sound of it, and what was said.
static PLAYED: std::sync::Mutex<(String, usize, String)> =
    std::sync::Mutex::new((String::new(), 0, String::new()));

/// Plays the line's sound: the bank's next sound each press (music up to
/// half a minute), decoded from the install and played by Windows.
pub fn play(k: &mut Kit, i: usize) {
    let Some(a) = shown(k)
        .get(i)
        .filter(|a| matches!(a.kind, 11 | 12))
        .map(|a| a.file.clone())
    else {
        return;
    };
    let index = match PLAYED.lock() {
        Ok(mut p) => {
            if p.0 != a {
                *p = (a.clone(), 0, String::new());
            }
            p.1 += 1;
            p.1 - 1
        }
        Err(_) => 0,
    };
    std::thread::spawn(move || {
        let said = (|| -> Result<String, String> {
            let game = creator::game::Game::find()?;
            let bytes = game.read(&a).map_err(|e| e.to_string())?;
            let bank = data::scd::read(&bytes).map_err(|e| e.to_string())?;
            let count = bank.audio_count();
            if count == 0 {
                return Err("the bank holds no sound".into());
            }
            // The next sound from `index` that has samples (some slots are
            // empty; music is Vorbis).
            let (n, pcm) = (0..count)
                .map(|step| (index + step) % count)
                .find_map(|n| {
                    let pcm = match bank.decode(n) {
                        Ok(Some(pcm)) => Some(pcm),
                        _ => bank
                            .vorbis(n)
                            .ok()
                            .flatten()
                            .and_then(|v| data::scd::decode_vorbis(&v).ok()),
                    }?;
                    (!pcm.samples.is_empty()).then_some((n, pcm))
                })
                .ok_or("none of its sounds could be decoded")?;
            if let Ok(mut p) = PLAYED.lock() {
                p.1 = n + 1;
            }
            let channels = pcm.channels.max(1) as usize;
            let keep = (pcm.rate as usize * 30 * channels).min(pcm.samples.len());
            let wav = wave_file(&pcm.samples[..keep], pcm.channels.max(1), pcm.rate);
            let file = std::env::temp_dir().join("kh2-mod-studio-sound.wav");
            std::fs::write(&file, wav).map_err(|e| e.to_string())?;
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                let line = format!(
                    "(New-Object Media.SoundPlayer '{}').PlaySync()",
                    file.display()
                );
                let _ = std::process::Command::new("powershell")
                    .args(["-NoProfile", "-Command", &line])
                    .creation_flags(0x0800_0000)
                    .spawn();
            }
            Ok(format!(
                "Playing sound {} of {count}; Play again for the next",
                n + 1
            ))
        })();
        if let Ok(mut p) = PLAYED.lock() {
            p.2 = said.unwrap_or_else(|why| format!("Cannot play it: {why}"));
        }
    });
}

/// A 16-bit WAV file of samples.
fn wave_file(samples: &[i16], channels: u16, rate: u32) -> Vec<u8> {
    let data = samples.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + data as usize);
    out.extend(b"RIFF");
    out.extend((36 + data).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(channels.to_le_bytes());
    out.extend(rate.to_le_bytes());
    out.extend((rate * u32::from(channels) * 2).to_le_bytes());
    out.extend((channels * 2).to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(data.to_le_bytes());
    for s in samples {
        out.extend(s.to_le_bytes());
    }
    out
}

/// A recipe value to set: where, and what.
pub type Setting = (Vec<Seg>, Value);

/// What "Use in this mod" does with an asset: the kind of thing it goes
/// into and the recipe's values it sets; Err is why it cannot.
pub fn plan(k: &Kit, a: &Asset) -> Result<(Make, Vec<Setting>), String> {
    let path = |keys: &[&'static str]| keys.iter().map(|x| Seg::Key(x)).collect::<Vec<_>>();
    let open = k.flow.as_ref().map(|f| f.make);
    match a.kind {
        1 if a.detail != "moveset" => {
            let n: u32 = a.name.trim_start_matches("animation ").parse().map_err(|_| "no number")?;
            Ok((Make::Ability, vec![(path(&["animation"]), json!(n))]))
        }
        1 => Err("Sora plays only his own moveset's animations; pick one under Animations named \"animation N\".".into()),
        10 => {
            let t = &k.game.tables;
            let stem = a.file.rsplit('/').next().unwrap_or(&a.file);
            let (ty, tier, _) = t
                .spell_files
                .iter()
                .find(|(_, _, f)| f.rsplit('/').next() == Some(stem))
                .ok_or("this file belongs to no spell record")?;
            let like = recipe::BEHAVIOURS
                .iter()
                .find(|b| b.magic_type == *ty)
                .ok_or("its spell is not one of the six")?
                .name;
            Ok((Make::Magic, vec![(path(&["looks_like"]), json!({"like": like, "tier": tier}))]))
        }
        8 => {
            let amount = k
                .game
                .tables
                .weapon_models
                .iter()
                .find(|(_, m)| *m == a.model())
                .map(|(n, _)| *n)
                .ok_or("only models in Sora's Keyblade list can be a Keyblade's look; import a model for others")?;
            Ok((
                Make::Keyblade,
                vec![
                    (path(&["entry", "Flag1"]), json!(amount & 0xff)),
                    (path(&["entry", "Rank"]), json!(amount >> 8)),
                ],
            ))
        }
        11 | 12 => Ok((Make::Sound, vec![(path(&["replaces"]), json!(a.file))])),
        13 => Ok((Make::Map, vec![(path(&["replaces"]), json!(a.file))])),
        // A model of the project's own: an open character's or enemy's
        // look, else a Keyblade's model.
        14 if a.detail == "Your model" && matches!(open, Some(Make::Character | Make::Enemy)) => Ok((
            open.unwrap_or(Make::Character),
            vec![(path(&["look"]), json!({"file": a.file}))],
        )),
        14 if a.detail == "Your model" => Ok((
            Make::Keyblade,
            vec![(path(&["model"]), json!({"file": a.file, "scale": 100, "rotate": [0, 0, 0], "offset": [0, 0, 0]}))],
        )),
        14 => {
            let clip = match &a.preview {
                Some(super::preview::Want::Model { clip: Some(c), .. }) => c.name.clone(),
                _ => None,
            };
            let mut block = json!({"file": a.file});
            if let Some(c) = clip {
                block["clip"] = json!(c);
            }
            Ok((Make::Ability, vec![(path(&["imported_animation"]), block)]))
        }
        6 | 7 | 9 => Err(match open {
            Some(Make::Enemy | Make::Character) => "A game model cannot be a look; import a skinned model of your own (Basics, Your own look).".into(),
            _ => "A character, enemy or object model has no recipe field that takes it yet; a character's or enemy's own look is imported on its Basics step.".into(),
        }),
        15 => Err("Item pictures come with their items; an item recipe changes the picture through the item it is.".into()),
        _ => Err("Nothing takes this yet.".into()),
    }
}

/// The button's words: into the open thing of that kind, or a new one.
pub fn use_label(k: &Kit, a: &Asset) -> (String, Option<String>) {
    match plan(k, a) {
        Ok((make, _)) => match k.flow.as_ref().filter(|f| f.make == make) {
            Some(_) => (format!("Use in this {}", make.one().to_lowercase()), None),
            None => (format!("New {} with this", make.one().to_lowercase()), None),
        },
        Err(why) => ("Cannot use it here".into(), Some(why)),
    }
}

/// A model, moveset, effect, sound, music, map, picture or import "used":
/// it fills the field of the open thing that takes it, else a new thing of
/// that kind is made with it.
pub fn use_file(k: &mut Kit, asset: &Asset) {
    let (make, values) = match plan(k, asset) {
        Ok(p) => p,
        Err(why) => {
            super::actions::toast(k, why, None);
            return;
        }
    };
    let made = k.flow.as_ref().is_none_or(|f| f.make != make);
    if made {
        if super::mod_of(&k.sel)
            .or_else(|| super::current_project(k))
            .is_none()
        {
            super::actions::toast(k, "Make or open a project first.", None);
            return;
        }
        super::actions::run(k, Ui::FlowNew(make));
    }
    let Some(file) = k
        .flow
        .as_ref()
        .filter(|f| f.make == make)
        .map(|f| f.file.clone())
    else {
        return;
    };
    for (path, value) in values {
        let _ = super::put(&Target::Key(file.clone(), path), Some(value));
    }
    k.tool = Tool::Project;
    super::refresh(k);
    super::actions::toast(
        k,
        if made {
            format!(
                "Made a new {} with {}.",
                make.one().to_lowercase(),
                asset.name
            )
        } else {
            format!(
                "{} is now in this {}.",
                asset.name,
                make.one().to_lowercase()
            )
        },
        Some(super::Undo::Studio),
    );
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

pub fn draw(k: &Kit, c: &mut Ctx) {
    let m = Layout::of(k).center;
    let (list_x, list_w, list_top, rows) = list_geometry(k);
    let (top, bottom) = (m[1], m[1] + m[3]);
    let h = bottom - top;
    // The kinds, one a line, each with its icon and count.
    c.fill([m[0], top, KINDS_W, h], theme::BG_LOW, 1.);
    c.fill([m[0] + KINDS_W - 1., top, 1., h], theme::LINE, 1.);
    c.label([m[0] + 18., top + 18.], "Game assets");
    let everything = all(k);
    let count = |kind: Option<u8>| {
        everything
            .iter()
            .filter(|a| kind.is_none_or(|kk| a.kind == kk))
            .count()
    };
    let mut kinds: Vec<(Option<u8>, &str, Icon)> = vec![(None, "All", Icon::Grid)];
    kinds.extend(
        KINDS
            .iter()
            .chain([&TEXT])
            .map(|(kind, name, icon)| (Some(*kind), *name, *icon)),
    );
    let line_h = ((h - 56.) / kinds.len() as f32).clamp(22., 34.);
    for (n, (kind, name, icon)) in kinds.into_iter().enumerate() {
        let r = [
            m[0] + 8.,
            top + 44. + n as f32 * line_h,
            KINDS_W - 16.,
            line_h - 2.,
        ];
        let (hot, _) = c.hit(r, Ui::AssetKind(kind), 6.);
        let on = k.asset_kind == kind;
        if on {
            c.round(r, 6., theme::SELECT, 1.);
        } else if hot {
            c.round(r, 6., theme::RAISED, 1.);
        }
        let mid = r[1] + r[3] / 2.;
        let ink = if on { theme::SKY } else { theme::SOFT };
        c.icon(icon, [r[0] + 16., mid], 12., ink, 1.);
        let ty = c.mid(r[1], r[3], 13.5);
        let name = c.fit(Face::Plain, 13.5, name, r[2] - 72.);
        c.write(
            Face::Plain,
            13.5,
            [r[0] + 32., ty],
            0.,
            &name,
            theme::INK,
            1.,
        );
        c.write(
            Face::Plain,
            12.,
            [r[0] + r[2] - 10., c.mid(r[1], r[3], 12.)],
            1.,
            &count(kind).to_string(),
            theme::FAINT,
            1.,
        );
    }
    // The search and the list, in two columns: the name and what it is.
    c.fill([list_x, top, list_w, h], theme::PANEL, 1.);
    c.fill([list_x + list_w - 1., top, 1., h], theme::LINE, 1.);
    let typing = k
        .typing
        .as_ref()
        .filter(|t| matches!(t.purpose, Purpose::Ws(Field::AssetSearch)))
        .map(|t| t.text.as_str());
    c.field(
        [list_x + 16., top + 16., list_w - 32., 32.],
        "",
        &k.asset_filter,
        "Search names and files",
        typing,
        Ui::Type(Field::AssetSearch),
        false,
    );
    let inner = [list_x + 10., list_w - 20.];
    let detail_w = (inner[1] * 0.34).clamp(80., 220.);
    let name_w = inner[1] - detail_w - 44.;
    let head_y = list_top - 26.;
    c.label([inner[0] + 32., head_y + 4.], "Name");
    c.write(
        Face::Body,
        11.5,
        [inner[0] + inner[1] - 10., head_y + 4.],
        1.,
        "WHAT IT IS",
        theme::FAINT,
        1.,
    );
    c.fill([list_x, list_top - 5., list_w, 1.], theme::LINE, 1.);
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
            [list_x + 16., list_top + 10.],
            list_w - 32.,
            note,
            theme::SOFT,
            3,
        );
    } else if list.is_empty() {
        let note = if k.asset_kind == Some(14) {
            "Nothing imported yet. A Keyblade's Basics step imports a model; an ability's Animation step imports an animation."
        } else {
            "Nothing by that name. Try fewer letters, or All."
        };
        c.para(
            Face::Plain,
            14.,
            [list_x + 16., list_top + 10.],
            list_w - 32.,
            note,
            theme::SOFT,
            4,
        );
    }
    for (line, i) in (k.asset_scroll..(k.asset_scroll + rows).min(list.len())).enumerate() {
        let a = &list[i];
        let r = [inner[0], list_top + line as f32 * ROW, inner[1], ROW - 2.];
        let (hot, _) = c.hit(r, Ui::AssetPick(i), 6.);
        if i == k.asset_cursor {
            c.round(r, 6., theme::SELECT, 1.);
        } else if hot {
            c.round(r, 6., theme::RAISED, 1.);
        }
        c.icon(
            kind_icon(a.kind),
            [r[0] + 16., r[1] + r[3] / 2.],
            12.,
            theme::SOFT,
            1.,
        );
        let ty = c.mid(r[1], r[3], 13.5);
        let name = c.fit(Face::Plain, 13.5, &a.name, name_w);
        c.write(
            Face::Plain,
            13.5,
            [r[0] + 32., ty],
            0.,
            &name,
            theme::INK,
            1.,
        );
        // The file's own name, smaller, after a friendly name.
        let used = c.measure(Face::Plain, 13.5, &name);
        let room = name_w - used - 10.;
        if !a.tag.is_empty() && room > 40. {
            let tag = c.fit(Face::Plain, 11.5, &a.tag, room);
            c.write(
                Face::Plain,
                11.5,
                [r[0] + 32. + used + 8., c.mid(r[1], r[3], 11.5)],
                0.,
                &tag,
                theme::FAINT,
                1.,
            );
        }
        let detail = c.fit(Face::Plain, 12.5, &a.detail, detail_w);
        c.write(
            Face::Plain,
            12.5,
            [r[0] + r[2] - 10., c.mid(r[1], r[3], 12.5)],
            1.,
            &detail,
            theme::FAINT,
            1.,
        );
    }
    let shown_words = if list.len() > rows {
        let last = (k.asset_scroll + rows).min(list.len());
        format!(
            "{}-{} of {} · arrows move · Enter uses it",
            k.asset_scroll + 1,
            last,
            list.len()
        )
    } else {
        format!("{} shown · arrows move · Enter uses it", list.len())
    };
    let shown_words = c.fit(Face::Plain, 12., &shown_words, list_w - 32.);
    c.write(
        Face::Plain,
        12.,
        [list_x + 16., bottom - 26.],
        0.,
        &shown_words,
        theme::FAINT,
        1.,
    );
    // The chosen one: a large preview, then what it is and what to do.
    let (x, w) = (list_x + list_w, m[0] + m[2] - list_x - list_w);
    let Some(a) = list.get(k.asset_cursor) else {
        return;
    };
    let pad = if w > 560. { 32. } else { 20. };
    let (px, pw) = (x + pad, w - 2. * pad);
    let mut y = top + 20.;
    if a.preview.is_some() {
        let ph = (h * 0.62).min(pw * 0.9).max(240f32.min(h * 0.5)).round();
        super::flow::draw_preview_in(k, c, [px, y, pw, ph]);
        y += ph + 20.;
    } else {
        let tile = [px, y, 64., 64.];
        c.round(tile, 10., theme::PANEL, 1.);
        c.icon(
            kind_icon(a.kind),
            [tile[0] + 32., tile[1] + 32.],
            30.,
            theme::SKY,
            1.,
        );
        y += 84.;
    }
    let name = c.fit(Face::Bold, 21., &a.name, pw);
    c.write(Face::Bold, 21., [px, y], 0., &name, theme::INK, 1.);
    let what = c.fit(
        Face::Plain,
        13.5,
        &if a.tag.is_empty() {
            format!("{} · {}", kind_name(a.kind), a.detail)
        } else {
            format!("{} · {} · {}", kind_name(a.kind), a.tag, a.detail)
        },
        pw,
    );
    c.write(Face::Plain, 13.5, [px, y + 32.], 0., &what, theme::SKY, 1.);
    y += 62.;
    let project = super::mod_of(&k.sel).or_else(|| super::current_project(k));
    let files = matches!(a.kind, 6..=15) || (a.kind == 1 && a.detail == "moveset");
    let (label, usable, why) = match (a.kind, &project) {
        (3, _) => ("Made by an attack's Unlock".to_owned(), false, None),
        (_, None) => ("Make a project first".to_owned(), false, None),
        _ if files => {
            let (label, why) = use_label(k, a);
            (label, why.is_none(), why)
        }
        (1, _) => {
            let (label, _) = use_label(k, a);
            (label, true, None)
        }
        _ => ("Add to project".to_owned(), true, None),
    };
    // What to do, under the name; the lines about it below.
    let bw = (c.measure(Face::Body, 14., &label) + 64.).clamp(200., pw.min(360.));
    c.button(
        [px, y, bw, 38.],
        &label,
        Some(Icon::Plus),
        Btn::Primary,
        usable.then_some(Ui::AssetUse(k.asset_cursor)),
    );
    if usable && super::carry::to_button(k) {
        super::carry::mark_target(c, theme::grow([px, y, bw, 38.], 3.), false);
    }
    let mut bx = px + bw + 12.;
    if matches!(a.kind, 11 | 12) {
        c.button(
            [bx, y, 120., 38.],
            "Play",
            Some(Icon::Play),
            Btn::Plain,
            Some(Ui::AssetPlay(k.asset_cursor)),
        );
        bx += 132.;
    }
    if let Some(p) = project {
        let words = c.fit(
            Face::Plain,
            12.5,
            &format!("Into {}", pages::mod_name(&p)),
            (px + pw - bx).max(0.),
        );
        c.write(
            Face::Plain,
            12.5,
            [bx, c.mid(y, 38., 12.5)],
            0.,
            &words,
            theme::FAINT,
            1.,
        );
    }
    y += 52.;
    if let Some(why) = why {
        y += c.para(Face::Plain, 13., [px, y], pw, &why, theme::WARN, 3) + 10.;
    }
    if matches!(a.kind, 11 | 12) {
        let next = PLAYED
            .lock()
            .ok()
            .filter(|p| p.0 == a.file)
            .map_or_else(|| "Play plays its first sound".to_owned(), |p| p.2.clone());
        let next = c.fit(Face::Plain, 12.5, &next, pw);
        c.write(Face::Plain, 12.5, [px, y], 0., &next, theme::FAINT, 1.);
        y += 24.;
    }
    c.fill([px, y, pw, 1.], theme::LINE, 1.);
    y += 14.;
    for line in &a.lines {
        if y > bottom - 60. {
            break;
        }
        y += c.para(Face::Plain, 13.5, [px, y], pw, line, theme::INK, 3) + 6.;
    }
    if !a.file.is_empty() && y < bottom - 40. {
        let file = c.fit(Face::Mono, 12., &a.file, pw - 40.);
        c.write(Face::Plain, 12., [px, y + 2.], 0., "File", theme::FAINT, 1.);
        c.write(
            Face::Mono,
            12.,
            [px + 36., y + 2.],
            0.,
            &file,
            theme::SOFT,
            1.,
        );
    }
}
