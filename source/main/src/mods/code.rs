//! Code mods (docs/modding/): a `.kh2mod` whose `mod.json` names a
//! WebAssembly program. Read here with the rest of the mod; started with the
//! data mods at the game's start (`start`); run each field tick by
//! `test_room::mod_hooks`. The sandbox and host API are the `code_mods`
//! package. Lua and DLLs in mods stay never-run.

use super::{Contents, Entry, State, find};
use code_mods::{CodeSpec, ModStart, Runtime, Status};
use data::mod_files::Source;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// A mod's program and what its `mod.json` says of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeMod {
    pub spec: CodeSpec,
    /// The `.wasm` file (None: not in the mod; `spec.problems` says so).
    pub module: Option<Source>,
}

/// The code part of a mod's `mod.json`, when it has one.
pub fn read(
    map: &serde_json::Map<String, serde_json::Value>,
    contents: &Contents,
    warnings: &mut Vec<String>,
) -> Option<Box<CodeMod>> {
    let mut spec = code_mods::read(map, warnings)?;
    let module = (!spec.code.is_empty())
        .then(|| super::own_path(&spec.code))
        .flatten()
        .and_then(|path| find(contents, &path).cloned());
    if module.is_none() && spec.problems.is_empty() {
        spec.problems
            .push(format!("Its code \"{}\" is not in the mod.", spec.code));
    }
    Some(Box::new(CodeMod { spec, module }))
}

static RUNTIME: Mutex<Option<Runtime>> = Mutex::new(None);
/// How many times the mods were started again (`restart`): what still
/// sounds of the mods from before then is ended by the presentation.
static RESTARTS: AtomicU32 = AtomicU32::new(0);

pub fn restarts() -> u32 {
    RESTARTS.load(Ordering::Relaxed)
}
static STARTED: OnceLock<()> = OnceLock::new();

/// The folder code mods keep their caches in, in the data folder.
pub const CACHE_FOLDER: &str = "mod-cache";

pub fn cache_root() -> PathBuf {
    super::state_dir().join(CACHE_FOLDER)
}

/// The folder in a code mod's cache whose files stand as the mod's own
/// (host API 1.8, `super::with_made_files`): its `made` folder.
pub const MADE_FOLDER: &str = "made";

/// The made folder of the mod `id`.
pub fn made_dir(id: &str) -> PathBuf {
    cache_root().join(folder_name(id)).join(MADE_FOLDER)
}

/// The folder code mods' settings values are kept in, in the data folder
/// (`<mod folder name>.json` each).
pub const SETTINGS_FOLDER: &str = "mod-settings";

pub fn settings_file(id: &str) -> PathBuf {
    super::state_dir()
        .join(SETTINGS_FOLDER)
        .join(format!("{}.json", folder_name(id)))
}

/// Each started code mod not turned off that has settings pages: its id
/// and its values (the camp menu's rows; set there, read by the mod).
pub fn settings() -> Vec<(String, Arc<Mutex<code_mods::settings::Values>>)> {
    with(|rt| {
        rt.poll();
        rt.slots
            .iter()
            .filter(|s| !matches!(s.status, Status::Off(_)))
            .filter(|s| s.settings.lock().is_ok_and(|v| !v.pages.is_empty()))
            .map(|s| (s.id.clone(), s.settings.clone()))
            .collect()
    })
    .unwrap_or_default()
}

/// A key option the camp menu waits on (`"kind": "key"`, host API 1.3):
/// the mod, page and option, and whether a tick has passed since it began
/// (so the press that chose the row is not taken as the key).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyCapture {
    pub mod_id: String,
    pub page: usize,
    pub option: usize,
    pub armed: bool,
}

static CAPTURE: Mutex<Option<KeyCapture>> = Mutex::new(None);
/// A capture ended since the camp last looked (its rows show the new key).
static CAPTURED: AtomicBool = AtomicBool::new(false);

/// The camp menu waits for the next key or pad press for this option.
pub fn start_key_capture(mod_id: &str, page: usize, option: usize) {
    if let Ok(mut c) = CAPTURE.lock() {
        *c = Some(KeyCapture {
            mod_id: mod_id.to_owned(),
            page,
            option,
            armed: false,
        });
    }
}

/// The option the camp waits on, if any.
pub fn key_capture() -> Option<KeyCapture> {
    CAPTURE.lock().ok()?.clone()
}

/// The field tick's presses for a waiting key option: the first arms it,
/// later ones end it (Escape keeps the old key; any other key, mouse
/// button or pad button is set). `keys` are the API's key bits, `pad` its
/// button bits, both pressed this tick.
pub fn feed_key_capture(keys: u128, pad: u32) {
    let Ok(mut c) = CAPTURE.lock() else { return };
    let Some(cap) = c.as_mut() else { return };
    if !cap.armed {
        cap.armed = true;
        return;
    }
    const ESCAPE: u32 = 55;
    let value = if keys & (1 << ESCAPE) != 0 {
        None
    } else if keys != 0 {
        Some(keys.trailing_zeros() as i32)
    } else if pad != 0 {
        Some(code_mods::settings::PAD + pad.trailing_zeros() as i32)
    } else {
        return;
    };
    if let Some(v) = value
        && let Some((_, values)) = settings().into_iter().find(|(id, _)| *id == cap.mod_id)
        && let Ok(mut values) = values.lock()
    {
        values.set(cap.page, cap.option, v);
    }
    *c = None;
    CAPTURED.store(true, Ordering::Relaxed);
}

/// A capture ended and the camp has not yet looked (its press is still
/// the key's, not the camp's).
pub fn key_captured_pending() -> bool {
    CAPTURED.load(Ordering::Relaxed)
}

/// A capture ended since the last call.
pub fn take_key_captured() -> bool {
    CAPTURED.swap(false, Ordering::Relaxed)
}

/// The game's item names (abilities are items) for the mods, read once
/// from the install's English text when the field first runs (host API
/// 1.3: `item_name`, `item_find`); every screen's snapshot then has them.
static ITEM_NAMES: OnceLock<Arc<Vec<code_mods::frame::ItemName>>> = OnceLock::new();
static ITEM_NAMES_ASKED: AtomicBool = AtomicBool::new(false);

/// The item names when read (empty before).
pub fn item_names() -> Arc<Vec<code_mods::frame::ItemName>> {
    ITEM_NAMES.get().cloned().unwrap_or_default()
}

/// Whether the item names should be read now (once, while code mods run);
/// the reader then hands them to `set_item_names`.
pub fn ask_item_names() -> bool {
    RUNNING.load(Ordering::Relaxed) && !ITEM_NAMES_ASKED.swap(true, Ordering::Relaxed)
}

pub fn set_item_names(names: Vec<code_mods::frame::ItemName>) {
    let _ = ITEM_NAMES.set(Arc::new(names));
}

/// A hit as the field's battle code lands it, for the mods' `HIT` events
/// (host API 1.3): damage, struck, striker (`code_mods::frame::event::who`
/// or an enemy id), where, and whether it was guarded.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitNote {
    pub damage: i32,
    pub target: i32,
    pub attacker: i32,
    pub at: [f32; 3],
    pub guarded: bool,
}

static HITS: Mutex<Vec<HitNote>> = Mutex::new(Vec::new());
/// Code mods were started: only then are hits noted.
static RUNNING: AtomicBool = AtomicBool::new(false);
/// The most hits kept between two mod ticks.
const HITS_KEPT: usize = 256;

/// Notes a hit for the code mods (nothing when none run).
pub fn note_hit(hit: HitNote) {
    if !RUNNING.load(Ordering::Relaxed) {
        return;
    }
    if let Ok(mut h) = HITS.lock()
        && h.len() < HITS_KEPT
    {
        h.push(hit);
    }
}

static NOTES: Mutex<Vec<(u32, i32, i32)>> = Mutex::new(Vec::new());

/// Notes something the game did for the code mods' events (host API 1.17:
/// a prize taken, an item obtained, the game over): the event's kind and
/// its a and b. Nothing when no mod runs.
pub fn note(kind: u32, a: i32, b: i32) {
    if !RUNNING.load(Ordering::Relaxed) {
        return;
    }
    if let Ok(mut n) = NOTES.lock()
        && n.len() < HITS_KEPT
    {
        n.push((kind, a, b));
    }
}

/// A save was loaded into the field since the mods last looked (host API
/// 1.17: its munny, EXP and abilities are no `MUNNY_CHANGED`, `EXP_GAINED`
/// or `ABILITY_LEARNED`).
static PROGRESS_LOADED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn progress_loaded() {
    PROGRESS_LOADED.store(true, Ordering::Relaxed);
}

pub fn take_progress_loaded() -> bool {
    PROGRESS_LOADED.swap(false, Ordering::Relaxed)
}

/// What was noted since the last call.
pub fn take_notes() -> Vec<(u32, i32, i32)> {
    NOTES
        .lock()
        .map(|mut n| std::mem::take(&mut *n))
        .unwrap_or_default()
}

/// The hits noted since the last call.
pub fn take_hits() -> Vec<HitNote> {
    HITS.lock()
        .map(|mut h| std::mem::take(&mut *h))
        .unwrap_or_default()
}

/// A mod id as a folder name.
fn folder_name(id: &str) -> String {
    id.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
        .trim_start_matches('.')
        .to_owned()
}

/// Starts every enabled code mod (each compiles and runs its `kh2_init` on
/// a worker thread; the game does not wait).
pub fn start(entries: &[Entry], state: &State) {
    if STARTED.set(()).is_err() {
        return;
    }
    launch(entries, state);
}

/// The mods folder read again (Shift+R, `super::hot_reload`): the running
/// code mods end (`kh2_stop`) and every enabled one starts afresh from its
/// `mod.wasm` and settings, each in a new sandbox. Returns how many start.
/// [rewrite design]
pub fn restart(entries: &[Entry], state: &State) -> usize {
    let _ = STARTED.set(());
    RESTARTS.fetch_add(1, Ordering::Relaxed);
    if let Ok(mut rt) = RUNTIME.lock()
        && let Some(mut old) = rt.take()
    {
        old.end();
    }
    RUNNING.store(false, Ordering::Relaxed);
    launch(entries, state)
}

/// Starts the enabled code mods of `entries`; how many.
fn launch(entries: &[Entry], state: &State) -> usize {
    let (player, enemies, duel) = crate::test_room::mod_players_formats();
    code_mods::players::set_version(player, enemies, duel);
    let mut starts = Vec::new();
    for e in entries {
        let Entry::Mod(m) = e else { continue };
        let Some(code) = m.code.as_ref().filter(|_| state.on(m)) else {
            continue;
        };
        let mut spec = code.spec.clone();
        let wasm = match &code.module {
            Some(source) => match source.read(code_mods::MODULE_LIMIT) {
                Ok(bytes) => bytes,
                Err(e) => {
                    spec.problems
                        .push(format!("Its code could not be read: {e}."));
                    Vec::new()
                }
            },
            None => Vec::new(),
        };
        let chosen = state.needs.get(&m.id);
        let needs = spec
            .needs
            .iter()
            .map(|n| (n.clone(), chosen.and_then(|c| c.get(&n.id)).cloned()))
            .collect();
        starts.push(ModStart {
            id: m.id.clone(),
            name: m.name.clone(),
            wasm,
            spec,
            cache: cache_root().join(folder_name(&m.id)),
            needs,
            settings_file: Some(settings_file(&m.id)),
            assets: m.assets.clone(),
            measure: Some(crate::test_room::mod_text_measure()),
            font_load: Some(crate::test_room::mod_font_load()),
        });
    }
    if starts.is_empty() {
        return 0;
    }
    let count = starts.len();
    eprintln!(
        "Code mods starting: {}.",
        starts
            .iter()
            .map(|s| s.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    );
    say_local_offset();
    if let Ok(mut rt) = RUNTIME.lock() {
        *rt = Some(Runtime::start(starts));
        RUNNING.store(true, Ordering::Relaxed);
    }
    count
}

/// Runs `f` on the code mods, when any were started.
pub fn with<R>(f: impl FnOnce(&mut Runtime) -> R) -> Option<R> {
    let mut rt = RUNTIME.lock().ok()?;
    rt.as_mut().map(f)
}

/// Each started code mod's id and status (the Mods screen).
pub fn statuses() -> Vec<(String, Status)> {
    with(|rt| {
        rt.poll();
        rt.slots
            .iter()
            .map(|s| (s.id.clone(), s.status.clone()))
            .collect()
    })
    .unwrap_or_default()
}

/// The started code mods still in their start (compiling, in `kh2_init`),
/// by name, and those turned off with why (the preload panel).
pub fn start_progress() -> (Vec<String>, Vec<(String, String)>) {
    with(|rt| {
        rt.poll();
        let mut starting = Vec::new();
        let mut off = Vec::new();
        for s in &rt.slots {
            match &s.status {
                Status::Starting => starting.push(s.name.clone()),
                Status::Off(why) => off.push((s.name.clone(), why.clone())),
                Status::Running { .. } => {}
            }
        }
        (starting, off)
    })
    .unwrap_or_default()
}

/// What the running code mods ask of Sora's input this tick (read by the
/// field's simulate, which runs after them).
static LOCK: AtomicBool = AtomicBool::new(false);
static BLOCK: AtomicU32 = AtomicU32::new(0);

pub fn set_gate(lock: bool, block: u32) {
    LOCK.store(lock, Ordering::Relaxed);
    BLOCK.store(block, Ordering::Relaxed);
}

/// Control locked, and the `code_mods::frame::block` buttons blocked.
pub fn gate() -> (bool, u32) {
    (LOCK.load(Ordering::Relaxed), BLOCK.load(Ordering::Relaxed))
}

pub fn blocked(bit: u32) -> bool {
    let (lock, block) = gate();
    lock || block & bit != 0
}

/// Host API 1.22 (`text_capture`): a mod's text box takes the keyboard and
/// the pads' buttons (`super::text_box`). Asked again on every tick, and over
/// when none came for this long, so a mod or a field that stands still never
/// keeps the player's keys. (At the debug menu's slowest a tick is a sixth of
/// a second.)
const TEXT_HOLD: Duration = Duration::from_millis(500);
/// When a tick last asked, and the frames begun since.
static TEXT: Mutex<Option<(Instant, u32)>> = Mutex::new(None);

pub fn set_takes_text(on: bool) {
    if let Ok(mut asked) = TEXT.lock() {
        *asked = on.then(|| (Instant::now(), 0));
    }
}

/// Whether a mod takes text this frame (asked once a frame, before its ticks:
/// one long frame alone does not end it).
pub fn takes_text() -> bool {
    let Ok(mut asked) = TEXT.lock() else {
        return false;
    };
    asked.as_mut().is_some_and(|(at, frames)| {
        *frames = frames.saturating_add(1);
        *frames == 1 || at.elapsed() < TEXT_HOLD
    })
}

/// The parts of the game's HUD code mods have hidden
/// (`code_mods::frame::hud` bits), and whether Sora's Keyblade is hidden.
static HIDE_HUD: AtomicU32 = AtomicU32::new(0);
static HIDE_WEAPON: AtomicBool = AtomicBool::new(false);

pub fn set_hidden(hud: u32, weapon: bool) {
    HIDE_HUD.store(hud, Ordering::Relaxed);
    HIDE_WEAPON.store(weapon, Ordering::Relaxed);
}

/// Some of the `code_mods::frame::hud` bits `parts` are hidden.
pub fn hides_hud(parts: u32) -> bool {
    HIDE_HUD.load(Ordering::Relaxed) & parts != 0
}

pub fn hides_weapon() -> bool {
    HIDE_WEAPON.load(Ordering::Relaxed)
}

/// Host API 1.19: what the presentations and the field's HUD know that the
/// mods' ticks read: the player's language and volumes (master, music,
/// sound effects, voices; each 0 to 10), the mods' voices still sounding
/// (slot, the voice's low 12 bits), and where the game's HUD parts are
/// drawn (`code_mods::frame::hud_part`).
type PlayerSettings = (Arc<str>, [u8; 4]);
static PLAYER_SETTINGS: Mutex<Option<PlayerSettings>> = Mutex::new(None);
/// The mods' voices that still sound: each its mod and voice number.
type Playing = Arc<Vec<(usize, u16)>>;
static PLAYING: Mutex<Option<Playing>> = Mutex::new(None);
type HudParts = [Option<[f32; 4]>; code_mods::frame::hud_part::COUNT];
static HUD_PARTS: Mutex<HudParts> = Mutex::new([None; code_mods::frame::hud_part::COUNT]);

pub fn set_player_settings(language: &str, volumes: [u8; 4]) {
    if let Ok(mut s) = PLAYER_SETTINGS.lock()
        && s.as_ref()
            .is_none_or(|(l, v)| &**l != language || *v != volumes)
    {
        *s = Some((language.into(), volumes));
    }
}

/// The language is empty until a presentation has seen the settings.
pub fn player_settings() -> (Arc<str>, [u8; 4]) {
    PLAYER_SETTINGS
        .lock()
        .ok()
        .and_then(|s| s.clone())
        .unwrap_or_else(|| ("".into(), [0; 4]))
}

pub fn set_playing(voices: &[(usize, u16)]) {
    if let Ok(mut p) = PLAYING.lock()
        && p.as_ref().is_none_or(|had| had.as_slice() != voices)
    {
        *p = Some(Arc::new(voices.to_vec()));
    }
}

pub fn playing() -> Arc<Vec<(usize, u16)>> {
    PLAYING
        .lock()
        .ok()
        .and_then(|p| p.clone())
        .unwrap_or_default()
}

/// Whether code mods run (the field's HUD measures its parts only then).
pub fn running() -> bool {
    RUNNING.load(Ordering::Relaxed)
}

pub fn set_hud_parts(parts: HudParts) {
    if let Ok(mut p) = HUD_PARTS.lock() {
        *p = parts;
    }
}

pub fn hud_parts() -> HudParts {
    HUD_PARTS.lock().map_or([None; 7], |p| *p)
}

/// A code mod decides who stands in the field (`party_manage`, host API
/// 1.4). [rewrite design: the original has no mods]
static PARTY_MANAGED: AtomicBool = AtomicBool::new(false);

pub fn set_party_managed(on: bool) {
    PARTY_MANAGED.store(on, Ordering::Relaxed);
}

pub fn party_managed() -> bool {
    PARTY_MANAGED.load(Ordering::Relaxed)
}

/// Host API 1.10: a code mod's own command in the second deck's Party row
/// (`deck_party`). [rewrite design: the original has no mods]
static DECK_PARTY: Mutex<Option<Arc<code_mods::frame::DeckParty>>> = Mutex::new(None);

pub fn set_deck_party(deck: Option<Arc<code_mods::frame::DeckParty>>) {
    if let Ok(mut d) = DECK_PARTY.lock() {
        *d = deck;
    }
}

pub fn deck_party() -> Option<Arc<code_mods::frame::DeckParty>> {
    DECK_PARTY.lock().ok().and_then(|d| d.clone())
}

/// Host API 1.15: something told to one mod alone, taken with its next
/// tick's events wherever the game is (the field or another screen).
pub fn tell(slot: usize, kind: u32, a: i32, b: i32, c: i32) {
    with(|rt| {
        rt.send_event(
            slot,
            code_mods::frame::Event {
                kind,
                a,
                b,
                c,
                ..Default::default()
            },
        )
    });
}

/// The same told to every mod.
pub fn tell_all(kind: u32, a: i32, b: i32, c: i32) {
    with(|rt| {
        for slot in 0..rt.slots.len() {
            rt.send_event(
                slot,
                code_mods::frame::Event {
                    kind,
                    a,
                    b,
                    c,
                    ..Default::default()
                },
            );
        }
    });
}

/// The talk window a mod has up (`talk_show`): its slot and the window's
/// number. Kept here and not with the room, so a room that ends under the
/// window still tells the mod it is gone (`talk_lost`).
static TALK_OPEN: Mutex<Option<(usize, u32)>> = Mutex::new(None);

pub fn set_talk_open(open: Option<(usize, u32)>) {
    if let Ok(mut t) = TALK_OPEN.lock() {
        *t = open;
    }
}

/// A room starts: the window a mod had up in the room before went with
/// it, and the mod is told so (`TALK_CLOSED`, dropped).
pub fn talk_lost() {
    let lost = TALK_OPEN.lock().ok().and_then(|mut t| t.take());
    if let Some((slot, id)) = lost {
        tell(slot, code_mods::frame::event::TALK_CLOSED, id as i32, -2, 0);
    }
}

/// One of the game's own scenes as the `CUTSCENE` event names it: its
/// world, area and event name (none: a mod's made scene).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SceneName(Option<(u8, u8, [u8; 4])>);

impl SceneName {
    /// A mod's made scene.
    pub const MADE: SceneName = SceneName(None);

    /// The game's event `event` (`206`, `261a`) of a room.
    pub fn game(world: u8, area: u8, event: &str) -> Self {
        let mut name = [0; 4];
        for (n, b) in name.iter_mut().zip(event.bytes()) {
            *n = b;
        }
        Self(Some((world, area, name)))
    }

    /// `<world code>:<area>:<name>`, as the story's own starts name an
    /// event (a field track after `@` left aside).
    pub fn of_spec(event: &str) -> Self {
        let mut parts = event.split('@').next().unwrap_or(event).split(':');
        let world = parts
            .next()
            .and_then(|code| ::area::progress::WORLDS.iter().position(|w| *w == code));
        let area = parts.next().and_then(|n| n.parse::<u8>().ok());
        match (world, area, parts.next()) {
            (Some(w), Some(a), Some(name)) => Self::game(w as u8, a, name),
            _ => Self::MADE,
        }
    }

    fn event(self, state: i32, ask: i32) -> code_mods::frame::Event {
        let (world, area, name) = self.0.unwrap_or_default();
        code_mods::frame::Event {
            kind: code_mods::frame::event::CUTSCENE,
            a: state,
            b: ask,
            c: i32::from_le_bytes(name),
            x: f32::from(world),
            y: f32::from(area),
            ..Default::default()
        }
    }
}

/// The cutscene playing: the mod that asked for it with its ask's number
/// (none: the game's own or a made scene's own start), and the scene.
type ScenePlaying = (Option<(usize, u32)>, SceneName);

static SCENE: Mutex<Option<ScenePlaying>> = Mutex::new(None);

fn tell_scene(state: i32, (asker, scene): ScenePlaying) {
    with(|rt| {
        for slot in 0..rt.slots.len() {
            let ask = asker.filter(|a| a.0 == slot).map_or(0, |a| a.1 as i32);
            rt.send_event(slot, scene.event(state, ask));
        }
    });
}

/// A cutscene takes the game from the field: every mod is told.
pub fn scene_began(asker: Option<(usize, u32)>, scene: SceneName) {
    if !RUNNING.load(Ordering::Relaxed) {
        return;
    }
    if let Ok(mut s) = SCENE.lock() {
        *s = Some((asker, scene));
    }
    tell_scene(1, (asker, scene));
}

/// The field is back (a room's first tick): the cutscene that played,
/// if one did, has ended.
pub fn scene_ended() {
    let played = SCENE.lock().ok().and_then(|mut s| s.take());
    if let Some(played) = played {
        tell_scene(0, played);
    }
}

/// A mod's cutscene could not start: it alone is told.
pub fn scene_refused(slot: usize, id: u32, scene: SceneName) {
    with(|rt| rt.send_event(slot, scene.event(2, id as i32)));
}

/// The game is closing: each running mod's `kh2_stop`.
pub fn stop() {
    with(|rt| rt.stop());
}

/// Host API 1.5: the title row a code mod adds (`"title_entry"`), and the
/// title held for that mod's menu from the row's choice until its
/// `title_release`. [rewrite design: the original has no mods]
#[derive(Default)]
struct TitleRow {
    /// The slot holding the title.
    holder: Option<usize>,
    /// When the title was last given back (its input waits a moment, so
    /// the press that closed the mod's menu is not the title's too).
    released: Option<std::time::Instant>,
    /// The row's mod misses a file or folder: File Explorer's picker asks
    /// for it before the mod's menu opens.
    asking: Option<Asking>,
}

/// A title row's need being asked for. [rewrite design]
struct Asking {
    slot: usize,
    need: super::ModNeed,
    picker: crate::launcher::folder_dialog::Picker,
    /// Asked again: the last choice was not what the mod asked for.
    again: bool,
}

static TITLE_ROW: Mutex<TitleRow> = Mutex::new(TitleRow {
    holder: None,
    released: None,
    asking: None,
});

/// How long the title's input waits after a mod gives it back.
const TITLE_SETTLE: std::time::Duration = std::time::Duration::from_millis(150);

/// The first started mod with a title row it may have (one not turned
/// off): its slot and the label as written.
pub fn title_entry() -> Option<(usize, String)> {
    with(|rt| {
        rt.poll();
        rt.slots.iter().enumerate().find_map(|(i, s)| {
            let label = s.title_entry.clone()?;
            (!matches!(s.status, Status::Off(_))).then_some((i, label))
        })
    })
    .flatten()
}

/// The title row was chosen: the mod is told (event `TITLE_ENTRY`) and
/// holds the title. False when it is not running (still starting, or off).
pub fn hold_title(slot: usize) -> bool {
    let running = with(|rt| {
        rt.poll();
        if !rt.running(slot) {
            return false;
        }
        rt.send_event(
            slot,
            code_mods::frame::Event {
                kind: code_mods::frame::event::TITLE_ENTRY,
                a: 1,
                ..Default::default()
            },
        );
        true
    })
    .unwrap_or(false);
    if running && let Ok(mut t) = TITLE_ROW.lock() {
        t.holder = Some(slot);
    }
    running
}

/// The title row was chosen: its mod's files are looked for (`game`: the
/// game's folder) and handed to it; one still missing is asked for in File
/// Explorer's picker first (`ask`: not in an unattended run), and the menu
/// opens once it is chosen. True while the title is held for it.
pub fn choose_title_row(slot: usize, game: Option<&Path>, ask: bool) -> bool {
    if TITLE_ROW.lock().is_ok_and(|t| t.asking.is_some()) {
        return true;
    }
    match missing_need(slot, game) {
        Some(n) if ask && crate::launcher::folder_dialog::AVAILABLE => {
            ask_need(slot, n, false);
            true
        }
        _ => hold_title(slot),
    }
}

/// The first need of the slot's mod with nothing usable chosen, after the
/// game looked for each where the mod says (`super::find_needs`); the ones
/// it has are handed to the running mod.
fn missing_need(slot: usize, game: Option<&Path>) -> Option<super::ModNeed> {
    let id = with(|rt| rt.slots.get(slot).map(|s| s.id.clone())).flatten()?;
    super::find_needs(game);
    let mut missing = None;
    for n in super::current_needs()
        .into_iter()
        .filter(|n| n.mod_id == id)
    {
        let usable = n
            .chosen
            .as_deref()
            .and_then(|p| super::fit_need(&n.need, p));
        match usable {
            Some(p) => {
                with(|rt| rt.set_need(slot, &n.need.id, p));
            }
            None if missing.is_none() => missing = Some(n),
            None => {}
        }
    }
    missing
}

/// Opens the picker for `n`, where its game's Steam folders are.
fn ask_need(slot: usize, n: super::ModNeed, again: bool) {
    use crate::launcher::{folder_dialog, install};
    let title = if again {
        format!("That is not it. {}", n.need.why)
    } else {
        format!("{} needs {}. {}", n.mod_name, n.need.title, n.need.why)
    };
    // A Steam game's need opens on Steam's games folder.
    let steam = || {
        install::steam_libraries()
            .into_iter()
            .map(|l| l.join("steamapps").join("common"))
            .find(|c| c.is_dir())
    };
    let start = n
        .need
        .find
        .as_ref()
        .and_then(|_| steam())
        .or_else(|| n.chosen.clone());
    let picker = if n.need.folder {
        folder_dialog::open(&title, start.as_deref())
    } else {
        folder_dialog::open_file_named(&title, start.as_deref(), "All files", &["*"])
    };
    if let Ok(mut t) = TITLE_ROW.lock() {
        t.asking = Some(Asking {
            slot,
            need: n,
            picker,
            again,
        });
    }
}

/// The picker's answer: the choice saved and handed to the mod, then the
/// next missing one asked for or the menu opened; closed without one, the
/// title takes its input back.
fn asked_answer() {
    let done = {
        let Ok(mut t) = TITLE_ROW.lock() else { return };
        let Some(answer) = t.asking.as_ref().and_then(|a| a.picker.take()) else {
            return;
        };
        t.asking.take().map(|a| (a, answer))
    };
    let Some((a, answer)) = done else { return };
    let Some(chosen) = answer else {
        if let Ok(mut t) = TITLE_ROW.lock() {
            t.released = Some(std::time::Instant::now());
        }
        return;
    };
    let Some(path) = super::fit_need(&a.need.need, &chosen) else {
        if a.again {
            if let Ok(mut t) = TITLE_ROW.lock() {
                t.released = Some(std::time::Instant::now());
            }
        } else {
            ask_need(a.slot, a.need, true);
        }
        return;
    };
    if let Err(e) = super::answer_need(&a.need.mod_id, &a.need.need.id, Some(path.clone())) {
        eprintln!("The mod's file was not saved: {e}");
    }
    with(|rt| rt.set_need(a.slot, &a.need.need.id, path));
    match missing_need(a.slot, None) {
        Some(n) => ask_need(a.slot, n, false),
        None => {
            hold_title(a.slot);
        }
    }
}

/// After a tick off the field: the holder's `title_release`, or the holder
/// turned off, gives the title back.
pub fn title_after_tick(released: &[usize]) {
    asked_answer();
    let Ok(mut t) = TITLE_ROW.lock() else { return };
    let Some(slot) = t.holder else { return };
    let gone = with(|rt| !rt.running(slot)).unwrap_or(true);
    if gone || released.contains(&slot) {
        t.holder = None;
        t.released = Some(std::time::Instant::now());
    }
}

/// The holder asked the title to leave as Continue does (host API 1.6
/// `title_continue`): the title is given back to leave at once.
pub fn release_title() {
    if let Ok(mut t) = TITLE_ROW.lock() {
        t.holder = None;
        t.released = None;
    }
}

/// A mod's menu holds the title, or gave it back a moment ago: the title
/// takes no input (and Esc neither opens Game Settings nor quits).
pub fn title_held() -> bool {
    TITLE_ROW.lock().is_ok_and(|t| {
        t.holder.is_some()
            || t.asking.is_some()
            || t.released.is_some_and(|r| r.elapsed() < TITLE_SETTLE)
    })
}

/// Tells the mods' clock how far the PC's local time is ahead of UTC
/// (`clock_now`, host API 1.20): known on Windows, where the system is
/// asked; elsewhere the mods get UTC alone.
pub fn say_local_offset() {
    let minutes = cfg!(windows).then(|| (crash_report::utc_offset_seconds() / 60) as i32);
    code_mods::frame::set_local_offset(minutes);
}
