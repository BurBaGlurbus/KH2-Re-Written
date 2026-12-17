//! Code mods (docs/modding/): a `.kh2mod` whose `mod.json` names a
//! WebAssembly program. Read here with the rest of the mod; started with the
//! data mods at the game's start (`start`); run each field tick by
//! `test_room::mod_hooks`. The sandbox and host API are the `code_mods`
//! package. Lua and DLLs in mods stay never-run.

use super::{Contents, Entry, State, find};
use code_mods::{CodeSpec, ModStart, Runtime, Status};
use data::mod_files::Source;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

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
static STARTED: OnceLock<()> = OnceLock::new();

/// The folder code mods keep their caches in, in the data folder.
pub const CACHE_FOLDER: &str = "mod-cache";

pub fn cache_root() -> PathBuf {
    super::state_dir().join(CACHE_FOLDER)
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

/// A code mod decides who stands in the field (`party_manage`, host API
/// 1.4). [rewrite design: the original has no mods]
static PARTY_MANAGED: AtomicBool = AtomicBool::new(false);

pub fn set_party_managed(on: bool) {
    PARTY_MANAGED.store(on, Ordering::Relaxed);
}

pub fn party_managed() -> bool {
    PARTY_MANAGED.load(Ordering::Relaxed)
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
}

static TITLE_ROW: Mutex<TitleRow> = Mutex::new(TitleRow {
    holder: None,
    released: None,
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

/// After a tick off the field: the holder's `title_release`, or the holder
/// turned off, gives the title back.
pub fn title_after_tick(released: &[usize]) {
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
    TITLE_ROW
        .lock()
        .is_ok_and(|t| t.holder.is_some() || t.released.is_some_and(|r| r.elapsed() < TITLE_SETTLE))
}
