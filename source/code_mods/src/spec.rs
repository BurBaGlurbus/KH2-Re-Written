//! A code mod's part of `mod.json`: `code`, `api`, `license`, `source`,
//! `permissions`, `needs`, `limits` and `settings` (docs/modding/code-mods-design.md).

use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

/// A host API version, `major.minor` (docs/modding/compatibility.md):
/// a minor version only adds (new functions under new names, new event
/// kinds, new groups); a major version may change or remove what was
/// there. A mod made for `M.n` runs on a game whose API is `M.m` when the
/// game has every function it imports (for `m < n` the Mods screen warns).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ApiVersion {
    pub major: u32,
    pub minor: u32,
}

impl std::fmt::Display for ApiVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

impl ApiVersion {
    pub const fn new(major: u32, minor: u32) -> Self {
        ApiVersion { major, minor }
    }

    /// `"api"` as a mod writes it: a whole number (`1`, the major version:
    /// `1.0`), text (`"1.2"`), or a number with a fraction (`1.2`, read as
    /// its digits).
    pub fn parse(value: &Value) -> Option<ApiVersion> {
        let text = match value {
            Value::Number(n) => n.to_string(),
            Value::String(s) => s.trim().to_owned(),
            _ => return None,
        };
        let (major, minor) = match text.split_once('.') {
            Some((major, minor)) => (major, minor),
            None => (text.as_str(), "0"),
        };
        let number = |part: &str| {
            (!part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
                .then(|| part.parse::<u32>().ok())
                .flatten()
        };
        Some(ApiVersion::new(number(major)?, number(minor)?))
    }

    /// The same as a number (`major << 16 | minor`): what the SDK's
    /// `kh2_api` export gives.
    pub fn packed(self) -> u32 {
        (self.major << 16) | (self.minor & 0xffff)
    }

    pub fn unpacked(n: u32) -> ApiVersion {
        ApiVersion::new(n >> 16, n & 0xffff)
    }

    /// Why a mod made for this version cannot run on `host`; None when it
    /// can. Only another major version refuses: a newer minor of the same
    /// major runs while the game has every function it imports
    /// (`check_imports` names any it lacks), as burba chose (T1076).
    pub fn refused_by(self, host: ApiVersion) -> Option<String> {
        if self.major == 0 {
            return Some(format!(
                "\"api\" {self} is not a host API version (this game has {host})."
            ));
        }
        if self.major > host.major {
            return Some(format!(
                "This mod needs a newer Kingdom Hearts II Re:Written: it was made for host API \
                 {self}, and this build has {host}. Update the game."
            ));
        }
        if self.major < host.major {
            return Some(format!(
                "This mod was made for host API {self}, which this build no longer has (it has \
                 {host}). Ask its author for a version built with the newer SDK."
            ));
        }
        None
    }
}

/// The host API this game offers (docs/modding/compatibility.md). Raise
/// `minor` with each function, event or group added (and give each new
/// function its version in `api::ADDED`); raise `major` only for a change
/// that breaks a mod made before, which the stability rules forbid unless
/// nothing else can be done.
pub const HOST_API: ApiVersion = ApiVersion::new(1, 22);

/// The host API's major version (what `api_version` gives a mod; older code
/// names it so).
pub const API_VERSION: u32 = HOST_API.major;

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
    /// Its own settings pages in the camp menu (`mod.json` `"settings"`).
    Settings,
    /// Read and change the game's progress: munny, items, abilities, the
    /// Drive gauge and story flags (host API 1.3). The Mods screen warns.
    Save,
    /// Bring the game's own enemies into the room (host API 1.3).
    Spawn,
    /// Change who stands in the field: every member of a world's party at
    /// once (host API 1.4).
    Party,
    /// UDP packets to and from other games on the player's own network
    /// (host API 1.6). The Mods screen warns.
    Net,
    /// Start from the title, travel where another player went, and lock
    /// the debug menu (host API 1.6).
    Session,
    /// Show other players' Soras in the room and their Gummi ships on the
    /// world map, from what their games send (host API 1.7).
    Players,
    /// Change the room Sora is in for the visit: solid shapes of the mod's
    /// own, exits shut, people and chests hidden, light and fog (host API
    /// 1.18).
    Room,
    /// The player's Steam: whether it is on and the name there (host API
    /// 1.22).
    Online,
}

impl Group {
    pub const LISTED: [Group; 21] = [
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
        Group::Settings,
        Group::Save,
        Group::Spawn,
        Group::Party,
        Group::Net,
        Group::Session,
        Group::Players,
        Group::Room,
        Group::Online,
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
            Group::Settings => "settings",
            Group::Save => "save",
            Group::Spawn => "spawn",
            Group::Party => "party",
            Group::Net => "net",
            Group::Session => "session",
            Group::Players => "players",
            Group::Room => "room",
            Group::Online => "online",
        }
    }

    /// What the Mods screen says the group lets a mod do.
    pub fn meaning(self) -> &'static str {
        match self {
            Group::Core => "log and hear the game's events",
            Group::Input => "read the keyboard and controller",
            Group::Player => "read Sora's position, health and pose",
            Group::Control => {
                "take over Sora's control, move and pose him, have him use commands, change his speed and abilities, slow the field, open talk windows and shops, and add rows to the command menu"
            }
            Group::Camera => "move and shake the camera",
            Group::Hud => {
                "draw on the screen, play video on it, hide the game's HUD and add a page of its own to the camp menu"
            }
            Group::Sound => "play its own sounds",
            Group::World => {
                "read the room's walls and floors, its people, chests and prizes, its mission and the shops' goods"
            }
            Group::Enemies => "read the room's enemies",
            Group::Needs => "read the files you choose for it",
            Group::Cache => "keep files in its own cache folder and its own data in your saves",
            Group::Attack => {
                "hit the room's enemies, Sora and the party with its own attacks, and change how much damage hits do"
            }
            Group::Models => "show the game's own models and effects in the field",
            Group::Settings => "keep its own settings, which you change in the camp menu",
            Group::Save => {
                "change your munny, items, equipment, abilities, spells, EXP, Drive and summon levels, Drive gauge, story progress, the world map's worlds, the Journal, chests, puzzle pieces and what the shops sell"
            }
            Group::Spawn => {
                "bring the game's own enemies and prize orbs into the room, and move, freeze and direct the room's enemies"
            }
            Group::Party => {
                "keep every party member of a world in the field and set their HP and MP"
            }
            Group::Net => "send and receive packets on your own network (LAN) and a VPN you are on",
            Group::Session => {
                "start the game from the title, take you where another player went, play cutscenes, start missions, and lock the debug menu"
            }
            Group::Players => {
                "show other players' Soras in the room and their Gummi ships on the world map, and duel them"
            }
            Group::Room => {
                "change the room you are in: add solid shapes, shut its exits, hide its people and chests, and change its light and fog"
            }
            Group::Online => "see whether your Steam is on and your name there",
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
    /// Where the game may find it by itself (`"find"`), before it asks.
    pub find: Option<Find>,
}

/// Where a need is in a Steam game's install (`"find"`): the game looks in
/// every Steam library for the app's folder, and takes `path` inside it when
/// every file of `has` is there. A game older than this hint ignores it and
/// asks, as before. [rewrite design: the original has no mods]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Find {
    /// The Steam app id (2552430 is the KINGDOM HEARTS -HD 1.5+2.5 ReMIX-
    /// collection, whose folder this game already knows).
    pub steam_app: u32,
    /// Inside the app's folder, `/` between names (empty: the folder itself).
    pub path: PathBuf,
    /// Files (inside a folder need) that must be there.
    pub has: Vec<PathBuf>,
}

impl Find {
    /// `candidate` is the need: a folder (or file) holding every `has`.
    pub fn fits(&self, candidate: &Path, folder: bool) -> bool {
        if folder {
            candidate.is_dir() && self.has.iter().all(|h| candidate.join(h).is_file())
        } else {
            candidate.is_file()
        }
    }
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
    pub api: ApiVersion,
    /// As written (shown, never checked: the terms are in the docs).
    pub license: String,
    pub source: String,
    /// Bits of [`Group::bit`].
    pub permissions: u32,
    pub needs: Vec<Need>,
    pub limits: Limits,
    /// Its settings pages (`"settings"`; crate::settings).
    pub settings: Vec<crate::settings::Page>,
    /// Host API 1.5: the label of its row on the title screen (`"title_entry"`),
    /// as written; the title spells it from its own letters, or leaves the row
    /// out.
    pub title_entry: Option<String>,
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

/// A need's `"find"` block, when every part of it is usable.
fn find_hint(value: &Value) -> Option<Find> {
    let f = value.as_object()?;
    let steam_app = u32::try_from(f.get("steam_app")?.as_u64()?).ok()?;
    let path = match f.get("path") {
        None | Some(Value::Null) => PathBuf::new(),
        Some(Value::String(p)) if p.is_empty() => PathBuf::new(),
        Some(Value::String(p)) => crate::cache::plain_path(p)?,
        Some(_) => return None,
    };
    let has = match f.get("has") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(list)) if list.len() <= 16 => list
            .iter()
            .map(|h| crate::cache::plain_path(h.as_str()?))
            .collect::<Option<Vec<_>>>()?,
        Some(_) => return None,
    };
    Some(Find {
        steam_app,
        path,
        has,
    })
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
        None | Some(Value::Null) => {
            problems.push(format!(
                "\"api\" must say which host API the mod was made for (this game has {HOST_API}; write \"api\": \"{HOST_API}\")."
            ));
            ApiVersion::new(0, 0)
        }
        Some(v) => match ApiVersion::parse(v) {
            Some(api) => {
                if let Some(why) = api.refused_by(HOST_API) {
                    problems.push(why);
                } else if api > HOST_API {
                    warnings.push(format!(
                        "It was made for host API {api}, newer than this game's {HOST_API}: it \
                         runs while every function it uses is here (updating the game is best)."
                    ));
                }
                if matches!(v, Value::Number(n) if !n.is_u64()) {
                    warnings.push(format!(
                        "\"api\" is best written as text, \"{api}\" (a number like 1.10 reads as 1.1)."
                    ));
                }
                api
            }
            None => {
                problems.push(format!(
                    "\"api\" is {v}; it must be a host API version like \"{HOST_API}\" or {}.",
                    HOST_API.major
                ));
                ApiVersion::new(0, 0)
            }
        },
    };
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
                    let find = match n.get("find") {
                        None | Some(Value::Null) => None,
                        Some(f) => {
                            let found = find_hint(f);
                            if found.is_none() {
                                warnings.push(format!(
                                    "\"needs\" \"{id}\" has a \"find\" this game cannot use (a steam_app number, a plain path and plain \"has\" names); it is asked for instead."
                                ));
                            }
                            found
                        }
                    };
                    needs.push(Need {
                        title: Some(text(n.get("title"), 80))
                            .filter(|t| !t.is_empty())
                            .unwrap_or_else(|| id.clone()),
                        id,
                        folder: kind.eq_ignore_ascii_case("folder"),
                        why: text(n.get("why"), 200),
                        find,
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
    let settings = crate::settings::read(map.get("settings"), &mut problems);
    if !settings.is_empty() && permissions & Group::Settings.bit() == 0 {
        problems.push(
            "It has \"settings\" pages, so its \"permissions\" must list \"settings\".".to_owned(),
        );
    }
    let title_entry = match map.get("title_entry") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) if !s.trim().is_empty() => {
            if permissions & Group::Input.bit() == 0 {
                problems.push(
                    "It has a \"title_entry\", whose menu takes the title's input, so its \
                     \"permissions\" must list \"input\"."
                        .to_owned(),
                );
            }
            Some(text(map.get("title_entry"), 40).trim().to_owned())
        }
        Some(_) => {
            warnings.push(
                "\"title_entry\" must be the row's label, as text; it was left out.".to_owned(),
            );
            None
        }
    };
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
        settings,
        title_entry,
        problems,
    })
}
