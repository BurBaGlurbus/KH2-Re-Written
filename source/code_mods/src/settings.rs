//! A code mod's settings pages (`mod.json` `"settings"`): pages of options
//! the player changes in the camp menu's Abilities screen, and their values,
//! kept per mod in the state folder. A mod reads a value with
//! `settings_get` / `settings_text` by `"<page>.<option>"`.
//! [rewrite design: the original has no mods]

use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

/// The most pages a mod may have, options on a page, and choices of an
/// option.
pub const PAGES: usize = 8;
pub const OPTIONS: usize = 32;
pub const CHOICES: usize = 32;
/// The longest page or option id.
pub const ID_LEN: usize = 24;
/// The longest title, help text and choice value kept.
const TITLE_LEN: usize = 40;
const HELP_LEN: usize = 200;
const VALUE_LEN: usize = 64;

/// One of a choice option's choices: what the menu shows, and the text
/// `settings_text` gives (None: the title).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub title: String,
    pub value: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// 0 off, 1 on.
    Toggle,
    /// The chosen one's index.
    Choice(Vec<Choice>),
    /// A whole number from `min` to `max` (`min` ≥ 0) in steps of `step`.
    Number { min: i32, max: i32, step: i32 },
    /// A key or button the player sets by pressing it (host API 1.3): a key
    /// code of the API (1 to 93, keys and mouse buttons), `PAD` + a pad
    /// button (0 to 15), or 0 for none.
    Key,
}

/// A pad button's value in a `Kind::Key` option: `PAD` + its number.
pub const PAD: i32 = 100;
/// The id of the page the game makes for a mod's named actions (`bind`,
/// host API 1.20); a mod's own page cannot have it (`~` is not a letter
/// an id takes). Further pages add a number.
pub const BIND_PAGE: &str = "~controls";

/// The API's key codes' names (code 1 first), as a key option shows them
/// and `mod.json` writes its default.
const KEY_NAMES: [&str; 93] = [
    "A",
    "B",
    "C",
    "D",
    "E",
    "F",
    "G",
    "H",
    "I",
    "J",
    "K",
    "L",
    "M",
    "N",
    "O",
    "P",
    "Q",
    "R",
    "S",
    "T",
    "U",
    "V",
    "W",
    "X",
    "Y",
    "Z",
    "0",
    "1",
    "2",
    "3",
    "4",
    "5",
    "6",
    "7",
    "8",
    "9",
    "F1",
    "F2",
    "F3",
    "F4",
    "F5",
    "F6",
    "F7",
    "F8",
    "F9",
    "F10",
    "F11",
    "F12",
    "Up",
    "Down",
    "Left",
    "Right",
    "Space",
    "Enter",
    "Escape",
    "Tab",
    "Backspace",
    "Left Shift",
    "Right Shift",
    "Left Ctrl",
    "Right Ctrl",
    "Left Alt",
    "Right Alt",
    "Insert",
    "Delete",
    "Home",
    "End",
    "Page Up",
    "Page Down",
    "Minus",
    "Equal",
    "Left Bracket",
    "Right Bracket",
    "Semicolon",
    "Quote",
    "Comma",
    "Period",
    "Slash",
    "Backslash",
    "Backquote",
    "Num 0",
    "Num 1",
    "Num 2",
    "Num 3",
    "Num 4",
    "Num 5",
    "Num 6",
    "Num 7",
    "Num 8",
    "Num 9",
    "Mouse Left",
    "Mouse Right",
    "Mouse Middle",
];

/// The pad's buttons' names (Xbox names, as the API's).
const BUTTON_NAMES: [&str; 16] = [
    "South", "East", "West", "North", "L1", "R1", "L2", "R2", "Select", "Start", "L3", "R3", "Up",
    "Down", "Left", "Right",
];

/// A key option's value as the menu shows it ("J", "Space", "Pad South";
/// "None" for 0).
pub fn key_name(v: i32) -> String {
    match v {
        1..=93 => KEY_NAMES[v as usize - 1].to_owned(),
        _ if (PAD..PAD + 16).contains(&v) => format!("Pad {}", BUTTON_NAMES[(v - PAD) as usize]),
        _ => "None".to_owned(),
    }
}

/// A key option's value from its name (`key_name`'s, spaces and case
/// ignored, "pad " before a button); None for a name that is none of them.
pub fn key_code(name: &str) -> Option<i32> {
    let plain = |s: &str| s.replace(' ', "").to_ascii_lowercase();
    let want = plain(name);
    if want == "none" {
        return Some(0);
    }
    if let Some(i) = KEY_NAMES.iter().position(|k| plain(k) == want) {
        return Some(i as i32 + 1);
    }
    let button = want.strip_prefix("pad")?;
    BUTTON_NAMES
        .iter()
        .position(|b| plain(b) == button)
        .map(|i| PAD + i as i32)
}

impl Kind {
    /// `v` is a value this option can hold.
    pub fn holds(&self, v: i32) -> bool {
        match self {
            Kind::Toggle => (0..=1).contains(&v),
            Kind::Choice(c) => (0..c.len() as i32).contains(&v),
            Kind::Number { min, max, .. } => (*min..=*max).contains(&v),
            Kind::Key => (0..=93).contains(&v) || (PAD..PAD + 16).contains(&v),
        }
    }

    /// `v` brought into range.
    pub fn clamp(&self, v: i32) -> i32 {
        match self {
            Kind::Toggle => v.clamp(0, 1),
            Kind::Choice(c) => v.clamp(0, c.len() as i32 - 1),
            Kind::Number { min, max, .. } => v.clamp(*min, *max),
            Kind::Key if self.holds(v) => v,
            Kind::Key => 0,
        }
    }

    /// One step from `v`: a toggle flips, a choice wraps, a number moves by
    /// its step and stops at its ends.
    pub fn step(&self, v: i32, forward: bool) -> i32 {
        match self {
            Kind::Toggle => 1 - v.clamp(0, 1),
            Kind::Choice(c) => {
                let n = c.len() as i32;
                (v + if forward { 1 } else { n - 1 }).rem_euclid(n)
            }
            Kind::Number { step, .. } => {
                self.clamp(v.saturating_add(if forward { *step } else { -*step }))
            }
            // Set by a press (the camp waits for one), not by steps.
            Kind::Key => v,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setting {
    pub id: String,
    pub title: String,
    pub kind: Kind,
    pub default: i32,
}

impl Setting {
    /// What the menu shows for `v`: On / Off, the choice's title, the number.
    pub fn shown(&self, v: i32) -> String {
        match &self.kind {
            Kind::Toggle => if v != 0 { "On" } else { "Off" }.to_owned(),
            Kind::Choice(c) => c
                .get(v.max(0) as usize)
                .map(|c| c.title.clone())
                .unwrap_or_default(),
            Kind::Number { .. } => v.to_string(),
            Kind::Key => key_name(v),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    pub id: String,
    pub title: String,
    pub help: String,
    pub options: Vec<Setting>,
}

fn settings_id(id: &str) -> bool {
    (1..=ID_LEN).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn text(value: Option<&Value>, limit: usize) -> String {
    match value {
        Some(Value::String(s)) => s.chars().filter(|c| !c.is_control()).take(limit).collect(),
        _ => String::new(),
    }
}

fn whole(value: Option<&Value>) -> Option<i32> {
    let v = value?.as_i64()?;
    i32::try_from(v).ok()
}

/// `"settings"` of a `mod.json`: its pages, with `problems` for what is
/// written wrong (a mod with any does not run: its code would ask for
/// options the game does not have).
pub fn read(value: Option<&Value>, problems: &mut Vec<String>) -> Vec<Page> {
    let list = match value {
        None | Some(Value::Null) => return Vec::new(),
        Some(Value::Array(list)) => list,
        Some(_) => {
            problems.push("\"settings\" must be a list of pages.".to_owned());
            return Vec::new();
        }
    };
    if list.len() > PAGES {
        problems.push(format!(
            "\"settings\" has {} pages; a mod may have at most {PAGES}.",
            list.len()
        ));
    }
    let mut pages: Vec<Page> = Vec::new();
    for v in list.iter().take(PAGES) {
        let Some(p) = v.as_object() else {
            problems.push("Each of \"settings\" must be one { ... } page.".to_owned());
            continue;
        };
        let id = text(p.get("id"), ID_LEN + 1);
        if !settings_id(&id) {
            problems.push(format!(
                "A settings page id must be 1 to {ID_LEN} of a-z, 0-9 and _: \"{id}\" is not."
            ));
            continue;
        }
        if pages.iter().any(|x| x.id == id) {
            problems.push(format!("\"settings\" has the page \"{id}\" twice."));
            continue;
        }
        let title = Some(text(p.get("title"), TITLE_LEN))
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| id.clone());
        let options = match p.get("options") {
            Some(Value::Array(o)) => read_options(&id, o, problems),
            _ => {
                problems.push(format!(
                    "The settings page \"{id}\" must have \"options\", a list."
                ));
                Vec::new()
            }
        };
        pages.push(Page {
            title,
            help: text(p.get("help"), HELP_LEN),
            options,
            id,
        });
    }
    pages
}

fn read_options(page: &str, list: &[Value], problems: &mut Vec<String>) -> Vec<Setting> {
    if list.len() > OPTIONS {
        problems.push(format!(
            "The settings page \"{page}\" has {} options; a page may have at most {OPTIONS}.",
            list.len()
        ));
    }
    let mut out: Vec<Setting> = Vec::new();
    for v in list.iter().take(OPTIONS) {
        let Some(o) = v.as_object() else {
            problems.push(format!(
                "Each option of the settings page \"{page}\" must be one {{ ... }} block."
            ));
            continue;
        };
        let id = text(o.get("id"), ID_LEN + 1);
        let at = format!("{page}.{id}");
        if !settings_id(&id) {
            problems.push(format!(
                "A setting id must be 1 to {ID_LEN} of a-z, 0-9 and _: \"{at}\" is not."
            ));
            continue;
        }
        if out.iter().any(|x| x.id == id) {
            problems.push(format!("The setting \"{at}\" is there twice."));
            continue;
        }
        let Some(kind) = read_kind(&at, o, problems) else {
            continue;
        };
        let default = match o.get("default") {
            None | Some(Value::Null) => match &kind {
                Kind::Number { min, .. } => *min,
                _ => 0,
            },
            Some(Value::Bool(b)) if kind == Kind::Toggle => *b as i32,
            Some(Value::String(s)) if kind == Kind::Key => match key_code(s) {
                Some(v) => v,
                None => {
                    problems.push(format!(
                        "\"{at}\" \"default\" \"{s}\" is not a key or pad button name                          (\"J\", \"Space\", \"Pad South\", ...)."
                    ));
                    continue;
                }
            },
            d => match whole(d) {
                Some(n) => kind.clamp(n),
                None => {
                    problems.push(format!("\"{at}\" \"default\" must be a whole number."));
                    continue;
                }
            },
        };
        out.push(Setting {
            title: Some(text(o.get("title"), TITLE_LEN))
                .filter(|t| !t.trim().is_empty())
                .unwrap_or_else(|| id.clone()),
            id,
            kind,
            default,
        });
    }
    out
}

fn read_kind(at: &str, o: &Map<String, Value>, problems: &mut Vec<String>) -> Option<Kind> {
    match o.get("kind").and_then(Value::as_str) {
        Some("toggle") => Some(Kind::Toggle),
        Some("key") => Some(Kind::Key),
        Some("choice") => {
            let Some(Value::Array(list)) = o.get("choices") else {
                problems.push(format!(
                    "The choice \"{at}\" must have \"choices\", a list."
                ));
                return None;
            };
            if list.is_empty() || list.len() > CHOICES {
                problems.push(format!(
                    "The choice \"{at}\" must have 1 to {CHOICES} \"choices\" ({} given).",
                    list.len()
                ));
                return None;
            }
            let mut choices = Vec::new();
            for c in list {
                let choice = match c {
                    Value::String(_) => Choice {
                        title: text(Some(c), TITLE_LEN),
                        value: None,
                    },
                    Value::Object(m) => {
                        let value = m.get("value").map(|v| text(Some(v), VALUE_LEN));
                        let title = Some(text(m.get("title"), TITLE_LEN))
                            .filter(|t| !t.trim().is_empty())
                            .or_else(|| value.clone())
                            .unwrap_or_default();
                        Choice { title, value }
                    }
                    _ => {
                        problems.push(format!(
                            "Each of \"{at}\" \"choices\" must be text or {{\"title\", \"value\"}}."
                        ));
                        return None;
                    }
                };
                choices.push(choice);
            }
            Some(Kind::Choice(choices))
        }
        Some("number") => {
            let (Some(min), Some(max)) = (whole(o.get("min")), whole(o.get("max"))) else {
                problems.push(format!(
                    "The number \"{at}\" must have \"min\" and \"max\", whole numbers."
                ));
                return None;
            };
            let step = match o.get("step") {
                None | Some(Value::Null) => Some(1),
                s => whole(s),
            };
            // A "min" below 0 is allowed from host API 1.13: such a
            // value is read with `settings_value` (`settings_get` answers
            // -1 for "no such setting", so it cannot tell that value apart).
            if max < min || step.is_none_or(|s| s < 1) {
                problems.push(format!(
                    "The number \"{at}\" needs \"min\" <= \"max\" and a \"step\" of 1 or more."
                ));
                return None;
            }
            Some(Kind::Number {
                min,
                max,
                step: step.unwrap_or(1),
            })
        }
        k => {
            problems.push(format!(
                "\"{at}\" \"kind\" must be \"toggle\", \"choice\", \"number\" or \"key\" ({}).",
                k.map_or("none given".to_owned(), |k| format!("\"{k}\""))
            ));
            None
        }
    }
}

/// A mod's setting values, each page's options in order, and the file they
/// are kept in (None: not kept, as in a check).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Values {
    pub pages: Vec<Page>,
    values: Vec<Vec<i32>>,
    file: Option<PathBuf>,
    /// A value changed by `set_later` is not in the file yet.
    unsaved: bool,
}

impl Values {
    /// Every option at its default.
    pub fn new(pages: Vec<Page>) -> Values {
        let values = pages
            .iter()
            .map(|p| p.options.iter().map(|o| o.default).collect())
            .collect();
        Values {
            pages,
            values,
            file: None,
            unsaved: false,
        }
    }

    /// Defaults, then what `file` keeps (a value for an option the mod no
    /// longer has, or one out of its range, is left at the default); later
    /// changes are written there.
    pub fn kept(pages: Vec<Page>, file: PathBuf) -> Values {
        let mut v = Values::new(pages);
        if let Ok(text) = std::fs::read_to_string(&file) {
            v.load_json(&text);
        }
        v.file = Some(file);
        v
    }

    /// Host API 1.20: two key rows for one of the mod's named actions
    /// (`bind`) on a "Controls" page the game makes for it, so the player
    /// can change them in the camp menu: the action's first input under its
    /// name and its second on a row named "or" below it, each a key, a
    /// mouse button or a pad button (`first` and
    /// `second` are what the mod asked for; what the file keeps for the
    /// rows wins). Returns the page and the first row's place.
    pub fn add_bind(&mut self, name: &str, first: i32, second: i32) -> (usize, usize) {
        let page = match self
            .pages
            .iter()
            .position(|p| p.id.starts_with(BIND_PAGE) && p.options.len() + 2 <= OPTIONS)
        {
            Some(p) => p,
            None => {
                let n = self
                    .pages
                    .iter()
                    .filter(|p| p.id.starts_with(BIND_PAGE))
                    .count();
                let (id, title) = if n == 0 {
                    (BIND_PAGE.to_owned(), "Controls".to_owned())
                } else {
                    (
                        format!("{BIND_PAGE}{}", n + 1),
                        format!("Controls {}", n + 1),
                    )
                };
                self.pages.push(Page {
                    id,
                    title,
                    help: "Pick an action and press a key. Escape keeps it.".to_owned(),
                    options: Vec::new(),
                });
                self.values.push(Vec::new());
                self.pages.len() - 1
            }
        };
        // The rows' ids come from the name, so a mod that adds or reorders
        // its actions keeps what the player chose for each.
        let slug: String = name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '_'
                }
            })
            .take(ID_LEN)
            .collect();
        let taken = |id: &str| {
            self.pages
                .iter()
                .filter(|p| p.id.starts_with(BIND_PAGE))
                .any(|p| p.options.iter().any(|o| o.id == id))
        };
        let mut id = slug.clone();
        let mut n = 2;
        while taken(&format!("{id}.a")) {
            id = format!("{slug}{n}");
            n += 1;
        }
        let title = if name.is_empty() { "Action" } else { name };
        let rows = [
            (format!("{id}.a"), title.to_owned(), first),
            (format!("{id}.b"), "or".to_owned(), second),
        ];
        let at = self.pages[page].options.len();
        let kept = self
            .file
            .as_ref()
            .and_then(|f| std::fs::read_to_string(f).ok())
            .and_then(|text| serde_json::from_str::<Value>(&text).ok());
        for (id, title, default) in rows {
            let default = Kind::Key.clamp(default);
            let addr = format!("{}.{id}", self.pages[page].id);
            let value = kept
                .as_ref()
                .and_then(|k| whole(k.get(&addr)))
                .filter(|v| Kind::Key.holds(*v))
                .unwrap_or(default);
            self.pages[page].options.push(Setting {
                id,
                title,
                kind: Kind::Key,
                default,
            });
            self.values[page].push(value);
        }
        (page, at)
    }

    pub fn file(&self) -> Option<&Path> {
        self.file.as_deref()
    }

    /// `"<page>.<option>"`'s page and option index.
    pub fn find(&self, addr: &str) -> Option<(usize, usize)> {
        let (page, option) = addr.split_once('.')?;
        let p = self.pages.iter().position(|p| p.id == page)?;
        let o = self.pages[p].options.iter().position(|o| o.id == option)?;
        Some((p, o))
    }

    /// The option's kind.
    pub fn kind(&self, page: usize, option: usize) -> Option<&Kind> {
        Some(&self.pages.get(page)?.options.get(option)?.kind)
    }

    pub fn value(&self, page: usize, option: usize) -> Option<i32> {
        self.values.get(page)?.get(option).copied()
    }

    /// `settings_get`: the value, None when there is no such option.
    pub fn get(&self, addr: &str) -> Option<i32> {
        let (p, o) = self.find(addr)?;
        self.value(p, o)
    }

    /// `settings_text`: a choice's value text (its title when it has none);
    /// None when it is not a choice or not there.
    pub fn text(&self, addr: &str) -> Option<String> {
        let (p, o) = self.find(addr)?;
        let Kind::Choice(choices) = &self.pages[p].options[o].kind else {
            return None;
        };
        let c = choices.get(self.value(p, o)?.max(0) as usize)?;
        Some(c.value.clone().unwrap_or_else(|| c.title.clone()))
    }

    /// Sets an option (brought into range); true when it changed, and then
    /// the file is written.
    pub fn set(&mut self, page: usize, option: usize, v: i32) -> bool {
        let Some(kind) = self
            .pages
            .get(page)
            .and_then(|p| p.options.get(option))
            .map(|o| &o.kind)
        else {
            return false;
        };
        let v = kind.clamp(v);
        let slot = &mut self.values[page][option];
        if *slot == v {
            return false;
        }
        *slot = v;
        if let Err(e) = self.save() {
            eprintln!("Mod settings could not be kept: {e}");
        }
        true
    }

    /// Sets an option (brought into range) and leaves the file for
    /// [`Values::keep`]: a mod that sets its options every tick writes the
    /// file once a tick, not once a call. True when it changed.
    pub fn set_later(&mut self, page: usize, option: usize, v: i32) -> bool {
        let Some(kind) = self
            .pages
            .get(page)
            .and_then(|p| p.options.get(option))
            .map(|o| &o.kind)
        else {
            return false;
        };
        let v = kind.clamp(v);
        let slot = &mut self.values[page][option];
        if *slot == v {
            return false;
        }
        *slot = v;
        self.unsaved = true;
        true
    }

    /// Writes the file if `set_later` changed a value since the last write.
    pub fn keep(&mut self) {
        if std::mem::take(&mut self.unsaved)
            && let Err(e) = self.save()
        {
            eprintln!("Mod settings could not be kept: {e}");
        }
    }

    /// One step of an option (`Kind::step`); its new value.
    pub fn step(&mut self, page: usize, option: usize, forward: bool) -> Option<i32> {
        let o = self.pages.get(page)?.options.get(option)?;
        let next = o.kind.step(self.value(page, option)?, forward);
        self.set(page, option, next);
        self.value(page, option)
    }

    /// The values as the file keeps them: `{"<page>.<option>": value}`.
    pub fn to_json(&self) -> String {
        let mut m = Map::new();
        for (p, page) in self.pages.iter().enumerate() {
            for (o, opt) in page.options.iter().enumerate() {
                m.insert(
                    format!("{}.{}", page.id, opt.id),
                    Value::from(self.values[p][o]),
                );
            }
        }
        serde_json::to_string_pretty(&Value::Object(m)).unwrap_or_default()
    }

    /// Takes the kept values that still fit; the rest stay as they are.
    pub fn load_json(&mut self, text: &str) {
        let Ok(Value::Object(m)) = serde_json::from_str::<Value>(text) else {
            return;
        };
        for (addr, v) in &m {
            let (Some((p, o)), Some(v)) = (self.find(addr), whole(Some(v))) else {
                continue;
            };
            if self.pages[p].options[o].kind.holds(v) {
                self.values[p][o] = v;
            }
        }
    }

    fn save(&self) -> std::io::Result<()> {
        let Some(file) = &self.file else {
            return Ok(());
        };
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = file.with_extension("json.tmp");
        std::fs::write(&tmp, self.to_json())?;
        std::fs::rename(&tmp, file)
    }
}
