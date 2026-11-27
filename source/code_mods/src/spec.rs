//! A code mod's part of `mod.json`: `code`, `api`, `license`, `source`,
//! `permissions`, `needs` and `limits` (docs/modding/code-mods-design.md).

use serde_json::{Map, Value};

/// The host API version this game offers.
pub const API_VERSION: u32 = 1;

/// The host API's groups, one bit each. A mod lists the ones it uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Group {
    /// Logging, the tick count, field state, events: every mod has these.
    Core,
    Input,
    Player,
    Control,
    Camera,
    Hud,
    Sound,
    World,
    Enemies,
    Needs,
    Cache,
    /// Attack volumes that strike the room's enemies as Sora's own.
    Attack,
    /// The game's own models drawn in the field.
    Models,
}

impl Group {
    pub const LISTED: [Group; 12] = [
        Group::Input,
        Group::Player,
        Group::Control,
        Group::Camera,
        Group::Hud,
        Group::Sound,
        Group::World,
        Group::Enemies,
        Group::Needs,
        Group::Cache,
        Group::Attack,
        Group::Models,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Group::Core => "core",
            Group::Input => "input",
            Group::Player => "player",
            Group::Control => "control",
            Group::Camera => "camera",
            Group::Hud => "hud",
            Group::Sound => "sound",
            Group::World => "world",
            Group::Enemies => "enemies",
            Group::Needs => "needs",
            Group::Cache => "cache",
            Group::Attack => "attack",
            Group::Models => "models",
        }
    }

    /// What the Mods screen says the group lets a mod do.
    pub fn meaning(self) -> &'static str {
        match self {
            Group::Core => "log and hear the game's events",
            Group::Input => "read the keyboard and controller",
            Group::Player => "read Sora's position, health and pose",
            Group::Control => "take over Sora's control, move and pose him",
            Group::Camera => "move the camera",
            Group::Hud => "draw on the screen and hide the game's HUD",
            Group::Sound => "play its own sounds",
            Group::World => "read the room's walls and floors",
            Group::Enemies => "read the room's enemies",
            Group::Needs => "read the files you choose for it",
            Group::Cache => "keep files in its own cache folder",
            Group::Attack => "hit the room's enemies with its own attacks",
            Group::Models => "show the game's own models in the field",
        }
    }

    pub fn bit(self) -> u32 {
        1 << self as u32
    }

    fn of(name: &str) -> Option<Group> {
        Group::LISTED.into_iter().find(|g| g.name() == name)
    }
}

/// A file the player supplies for the mod (another game's disc image, say).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Need {
    pub id: String,
    pub title: String,
    /// A folder rather than one file.
    pub folder: bool,
    pub why: String,
}

/// What a mod may use. Defaults and ceilings are in the design doc's table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub memory_mb: u32,
    pub tick_ms: u32,
    pub init_s: u32,
    pub cache_mb: u32,
}

impl Limits {
    pub const DEFAULT: Limits = Limits {
        memory_mb: 256,
        tick_ms: 16,
        init_s: 60,
        cache_mb: 512,
    };
    pub const CEILING: Limits = Limits {
        memory_mb: 2048,
        tick_ms: 50,
        init_s: 300,
        cache_mb: 8192,
    };
}

impl Default for Limits {
    fn default() -> Self {
        Limits::DEFAULT
    }
}

/// The largest `mod.wasm` read.
pub const MODULE_LIMIT: u64 = 64 << 20;

/// A code mod's description, read from its `mod.json`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeSpec {
    /// The module's path inside the mod.
    pub code: String,
    pub api: u32,
    /// As written (shown, never checked: the terms are in the docs).
    pub license: String,
    pub source: String,
    /// Bits of [`Group::bit`].
    pub permissions: u32,
    pub needs: Vec<Need>,
    pub limits: Limits,
    /// Why the code cannot run (empty: it can). Its files still load.
    pub problems: Vec<String>,
}

impl CodeSpec {
    pub fn allows(&self, group: Group) -> bool {
        group == Group::Core || self.permissions & group.bit() != 0
    }

    pub fn groups(&self) -> impl Iterator<Item = Group> + '_ {
        Group::LISTED.into_iter().filter(|g| self.allows(*g))
    }
}

fn text(value: Option<&Value>, limit: usize) -> String {
    match value {
        Some(Value::String(s)) => s.chars().filter(|c| !c.is_control()).take(limit).collect(),
        _ => String::new(),
    }
}

fn plain_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 40
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// The code mod `map` describes; None when it has no `"code"`. `warnings`
/// gets what was written wrong but does not stop it.
pub fn read(map: &Map<String, Value>, warnings: &mut Vec<String>) -> Option<CodeSpec> {
    let code = match map.get("code") {
        None | Some(Value::Null) => return None,
        Some(Value::String(s)) => s.trim().to_owned(),
        Some(_) => String::new(),
    };
    let mut problems = Vec::new();
    if code.is_empty() {
        problems.push("\"code\" must name the mod's .wasm file.".to_owned());
    }
    let api = match map.get("api") {
        Some(Value::Number(n)) => n.as_u64().unwrap_or(0) as u32,
        _ => 0,
    };
    if api == 0 {
        problems.push(format!(
            "\"api\" must say which host API the mod was made for (this game has {API_VERSION})."
        ));
    } else if api > API_VERSION {
        problems.push(format!(
            "The mod was made for host API {api}; this game has API {API_VERSION}. A newer game is needed."
        ));
    }
    let mut permissions = 0;
    match map.get("permissions") {
        Some(Value::Array(list)) => {
            for v in list {
                match v.as_str().and_then(Group::of) {
                    Some(g) => permissions |= g.bit(),
                    None => warnings.push(format!(
                        "\"permissions\" has {v}, which is not a group of this game; it was left out."
                    )),
                }
            }
        }
        None | Some(Value::Null) => {}
        Some(_) => warnings.push("\"permissions\" must be a list of group names.".to_owned()),
    }
    let mut needs = Vec::new();
    if let Some(list) = map.get("needs") {
        match list {
            Value::Array(list) => {
                for v in list {
                    let Some(n) = v.as_object() else {
                        warnings.push("Each of \"needs\" must be one { ... } block.".to_owned());
                        continue;
                    };
                    let id = text(n.get("id"), 41);
                    if !plain_id(&id) {
                        warnings.push(format!(
                            "A \"needs\" id must be letters, digits, - or _ (up to 40): \"{id}\" was left out."
                        ));
                        continue;
                    }
                    if needs.iter().any(|x: &Need| x.id == id) {
                        warnings.push(format!("\"needs\" names \"{id}\" twice."));
                        continue;
                    }
                    let kind = text(n.get("kind"), 20);
                    needs.push(Need {
                        title: Some(text(n.get("title"), 80))
                            .filter(|t| !t.is_empty())
                            .unwrap_or_else(|| id.clone()),
                        id,
                        folder: kind.eq_ignore_ascii_case("folder"),
                        why: text(n.get("why"), 200),
                    });
                }
            }
            Value::Null => {}
            _ => warnings.push("\"needs\" must be a list.".to_owned()),
        }
    }
    let mut limits = Limits::DEFAULT;
    if let Some(Value::Object(l)) = map.get("limits") {
        let mut take = |key: &str, slot: &mut u32, ceiling: u32| {
            if let Some(v) = l.get(key) {
                match v.as_u64() {
                    Some(n) if n >= 1 => {
                        if n > ceiling as u64 {
                            warnings.push(format!(
                                "\"limits\".\"{key}\" is {n}; the most a mod may have is {ceiling}, which it gets."
                            ));
                        }
                        *slot = n.min(ceiling as u64) as u32;
                    }
                    _ => warnings.push(format!(
                        "\"limits\".\"{key}\" must be a whole number of 1 or more."
                    )),
                }
            }
        };
        take(
            "memory_mb",
            &mut limits.memory_mb,
            Limits::CEILING.memory_mb,
        );
        take("tick_ms", &mut limits.tick_ms, Limits::CEILING.tick_ms);
        take("init_s", &mut limits.init_s, Limits::CEILING.init_s);
        take("cache_mb", &mut limits.cache_mb, Limits::CEILING.cache_mb);
    }
    if !needs.is_empty() && permissions & Group::Needs.bit() == 0 {
        // A mod that asks for files reads them: the group goes with it.
        permissions |= Group::Needs.bit();
    }
    Some(CodeSpec {
        code,
        api,
        license: text(map.get("license"), 60),
        source: text(map.get("source"), 300),
        permissions,
        needs,
        limits,
        problems,
    })
}
