//! Code mods: WebAssembly programs carried in a `.kh2mod` and run in a
//! sandbox (docs/modding/code-mods-design.md). A mod sees only the host API
//! (`api`, version `HOST_API`; docs/modding/compatibility.md): the tick's
//! snapshot in, requests out. It has no file system, no clock and no other
//! program, and no network but its own LAN's (`net`, host API 1.6); a trap, an overrun of its time
//! or its memory turns it off for the session and the game goes on.
//!
//! The game makes a [`Snapshot`] each field tick, hands it to
//! [`Runtime::tick`], and applies each running mod's [`Requests`]. Nothing
//! here knows the engine. [rewrite design: the original has no mods]
//!
//! The sandbox itself (Wasmtime) is the `runtime` feature, on by default.
//! Without it the crate keeps the host API's types and tables and reads a
//! mod's `mod.json`, and [`Runtime::start`] turns every mod off: Mythril
//! Studio uses the game's library this way, since it makes mods and never
//! runs a code mod (code mods are made apart from it, docs/modding).
#![cfg_attr(not(feature = "runtime"), allow(dead_code, unused_imports))]

mod api;
mod cache;
pub mod collision;
mod decode;
pub mod duel;
pub mod frame;
#[cfg(feature = "runtime")]
mod music_stream;
#[cfg(feature = "runtime")]
pub mod net;
pub mod online;
pub mod players;
pub mod save_data;
pub mod session;
pub mod settings;
mod spec;

pub use api::{ADDED, FUNCTIONS, GAME_SOUNDS, group_of, since};
pub use collision::Collision;
pub use frame::{Requests, Snapshot};
pub use spec::{
    API_VERSION, ApiVersion, CodeSpec, Find, Group, HOST_API, Limits, MODULE_LIMIT, Need, read,
};

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
#[cfg(feature = "runtime")]
use wasmtime::{Config, Engine, Linker, Module, Store, StoreLimits, StoreLimitsBuilder, TypedFunc};

/// A bad argument.
pub const ERR_ARG: i32 = -1;
/// Nothing to give now (no field, no player).
pub const ERR_NONE: i32 = -2;
/// Past a limit.
pub const ERR_LIMIT: i32 = -3;
/// Not there (a file, a texture, a need not chosen).
pub const ERR_MISSING: i32 = -4;
/// Reading or writing a file failed.
pub const ERR_IO: i32 = -5;

/// A mod's streamed sound: stereo 48 kHz frames, filled by the mod each
/// tick and drained by the mixer.
#[derive(Default)]
pub struct Stream {
    samples: VecDeque<f32>,
    /// Host API 1.19 (`music_stream`): the mod's streamed music, decoded a
    /// little ahead, and whether it is held (`music_pause`).
    music: VecDeque<f32>,
    music_held: bool,
}

impl Stream {
    pub fn queued(&self) -> usize {
        self.samples.len() / 2
    }
    #[cfg(feature = "runtime")]
    fn room(&self) -> usize {
        api::STREAM_FRAMES.saturating_sub(self.queued())
    }
    #[cfg(feature = "runtime")]
    fn push(&mut self, samples: impl Iterator<Item = f32>) {
        self.samples
            .extend(samples.map(|s| if s.is_finite() { s.clamp(-1., 1.) } else { 0. }));
    }
    /// Adds what is queued to `out` (interleaved stereo); silence after.
    pub fn mix_into(&mut self, out: &mut [f32]) {
        for o in out.iter_mut() {
            match self.samples.pop_front() {
                Some(s) => *o += s,
                None => break,
            }
        }
    }
    /// Adds the streamed music queued to `out` (interleaved stereo), for
    /// the mixer's music level; nothing while it is held.
    pub fn mix_music_into(&mut self, out: &mut [f32]) {
        if self.music_held {
            return;
        }
        for o in out.iter_mut() {
            match self.music.pop_front() {
                Some(s) => *o += s,
                None => break,
            }
        }
    }
}

/// A code mod's state inside its store.
#[cfg(feature = "runtime")]
pub struct Host {
    limits: StoreLimits,
    name: String,
    snapshot: Arc<Snapshot>,
    events: VecDeque<frame::Event>,
    req: Requests,
    cache: cache::Cache,
    needs: Vec<(Need, Option<PathBuf>)>,
    open_needs: HashMap<PathBuf, std::fs::File>,
    bindings: Vec<(String, Option<i32>, Option<i32>)>,
    /// Host API 1.20: each binding's two rows on the mod's "Controls"
    /// settings page (the page and the first row).
    bind_rows: Vec<(usize, usize)>,
    textures: HashMap<u32, (u32, u32)>,
    next_texture: u32,
    /// The mod's meshes (`mesh_create`) and how many vertices each has.
    meshes: HashMap<u32, usize>,
    next_mesh: u32,
    sounds: u32,
    sound_samples: usize,
    next_voice: u32,
    /// Host API 1.14 (`sound_follow`): the voices that follow something,
    /// the oldest first.
    follows: VecDeque<api::Follow>,
    stream: Arc<Mutex<Stream>>,
    seed: u64,
    /// Lines logged in the current second of ticks, and that second.
    log_count: (u64, u32),
    /// `tick_budget`: the next tick's time (ms), and the tick it was asked.
    next_budget: Option<u32>,
    long_tick_at: Option<u64>,
    init_ms: u64,
    /// Its settings' values, shared with its slot (the camp menu sets them).
    settings: Arc<Mutex<settings::Values>>,
    /// Its LAN sockets (`net`, host API 1.6).
    net: net::Sockets,
    /// This tick may be given `LATE_MS` more once; and whether it was.
    late_allowed: bool,
    went_late: bool,
    /// When the call into the mod under way began, and the time it has:
    /// the watchdog's count is checked against the clock (`out_of_time`).
    call_started: Instant,
    call_allowed: Duration,
    /// This mod among every mod started in the process (never 0, never
    /// used twice): whose a shared ask is (`session`, `players`).
    owner: u64,
    /// Its own packed files (`ModStart::assets`), the most bytes one may
    /// hold to be read, and the one read last, kept whole (a packed file
    /// is unpacked once, not once a part).
    assets: Vec<(String, data::mod_files::Source)>,
    asset_limit: u64,
    open_asset: Option<(usize, Arc<Vec<u8>>)>,
    /// Host API 1.14: the paths of the models it loaded from its assets
    /// (`model_asset`; a model's number is its place here plus one), and
    /// of its fonts with each one's measure (`font_asset`).
    model_assets: Vec<String>,
    fonts: Vec<(String, Arc<frame::FontMeasureFn>)>,
    font_load: Option<frame::FontLoad>,
    /// The mod's id (`mod.json`): whose its save data is (host API 1.15).
    id: String,
    /// Host API 1.15: the numbers its next talk window, information line
    /// and cutscene take, and the talk window it has waiting or open (0:
    /// none; `TALK_CLOSED` ends it).
    next_talk: u32,
    next_info: u32,
    next_scene: u32,
    talk_open: u32,
    /// Host API 1.19: its place among the mods (the game's slot), and what
    /// the 1.19 functions keep (`api::State19`).
    slot: usize,
    v19: api::State19,
}

#[cfg(feature = "runtime")]
impl Host {
    fn log(&mut self, level: i32, text: &str) {
        let second = self.snapshot.tick / 60;
        if self.log_count.0 != second {
            self.log_count = (second, 0);
        }
        self.log_count.1 += 1;
        if self.log_count.1 > api::LOG_PER_SECOND {
            if self.log_count.1 == api::LOG_PER_SECOND + 1 {
                eprintln!("[mod {}] (more lines this second left out)", self.name);
            }
            return;
        }
        let kind = match level {
            0 => "debug",
            1 => "info",
            2 => "warning",
            _ => "error",
        };
        let text: String = text.chars().take(api::LOG_CHARS).collect();
        eprintln!("[mod {}] {kind}: {text}", self.name);
    }

    /// The chosen file for need `id` (or `id/<path>` inside a folder need).
    fn need_path(&self, id: &str) -> Result<PathBuf, i32> {
        let (head, rest) = match id.split_once('/') {
            Some((h, r)) => (h, Some(r)),
            None => (id, None),
        };
        let Some((need, chosen)) = self.needs.iter().find(|(n, _)| n.id == head) else {
            return Err(ERR_ARG);
        };
        let Some(chosen) = chosen else {
            return Err(ERR_MISSING);
        };
        match (need.folder, rest) {
            (false, None) => Ok(chosen.clone()),
            (true, Some(rest)) => cache::plain_path(rest)
                .map(|p| chosen.join(p))
                .ok_or(ERR_ARG),
            _ => Err(ERR_ARG),
        }
    }

    /// The mod's own file at `written`, a path under its `assets/` folder:
    /// its place in `assets`. The path is only looked up among the files
    /// the game listed there as it read the mod, so no file outside the
    /// folder can be named. -1 for a path that is not a plain one, -4 for a
    /// file the mod does not have.
    fn asset_index(&self, written: &str) -> Result<usize, i32> {
        let path = api::asset_path(written).ok_or(ERR_ARG)?;
        let at = |same: &dyn Fn(&str) -> bool| self.assets.iter().position(|(p, _)| same(p));
        at(&|p| p == path)
            .or_else(|| at(&|p| p.eq_ignore_ascii_case(&path)))
            .ok_or(ERR_MISSING)
    }

    /// How many bytes its asset `index` holds (None: it cannot be told).
    fn asset_len(&self, index: usize) -> Option<u64> {
        use data::mod_files::Source;
        match &self.assets.get(index)?.1 {
            Source::File(file) => std::fs::metadata(file)
                .ok()
                .filter(|m| m.is_file())
                .map(|m| m.len()),
            Source::Packed { entry, .. } => Some(entry.size),
            Source::Made { bytes, .. } => Some(bytes.len() as u64),
            Source::Installed(_) => None,
        }
    }

    /// The bytes of its asset `index` when it holds at most `limit` (and at
    /// most the mod's own asset limit): -3 when it holds more, -5 when it
    /// cannot be read.
    fn asset_bytes(&mut self, index: usize, limit: u64) -> Result<Arc<Vec<u8>>, i32> {
        let limit = limit.min(self.asset_limit);
        if let Some((open, bytes)) = &self.open_asset
            && *open == index
        {
            return if bytes.len() as u64 > limit {
                Err(ERR_LIMIT)
            } else {
                Ok(bytes.clone())
            };
        }
        match self.asset_len(index) {
            Some(len) if len > limit => return Err(ERR_LIMIT),
            Some(_) => {}
            None => return Err(ERR_IO),
        }
        self.assets[index]
            .1
            .read(limit)
            .map(Arc::new)
            .map_err(|_| ERR_IO)
    }
}

/// Where a mod is.
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    /// Compiling, or in `kh2_init`.
    Starting,
    Running {
        /// Mean and worst time of a tick over the last second, ms.
        mean_ms: f32,
        worst_ms: f32,
    },
    /// Turned off for the session, and why.
    Off(String),
}

/// What the game hands the runtime for one enabled code mod.
pub struct ModStart {
    pub id: String,
    pub name: String,
    pub wasm: Vec<u8>,
    pub spec: CodeSpec,
    /// Its private cache folder.
    pub cache: PathBuf,
    /// Each need's chosen file or folder (None: not chosen yet).
    pub needs: Vec<(Need, Option<PathBuf>)>,
    /// The file its settings' values are kept in (None: not kept).
    pub settings_file: Option<PathBuf>,
    /// Its own packed files under `assets/` (host API 1.13), each by its
    /// path from there with `/` between the parts.
    pub assets: Vec<(String, data::mod_files::Source)>,
    /// The game's text measure (`hud_text_size`), so a mod can lay its
    /// texts out in `kh2_init`, before its first tick's snapshot.
    pub measure: Option<frame::Measure>,
    /// The game's font reader (`font_asset`, host API 1.14); None where
    /// the game cannot draw a mod's text.
    pub font_load: Option<frame::FontLoad>,
}

#[cfg(feature = "runtime")]
struct Running {
    store: Store<Host>,
    tick: TypedFunc<(), ()>,
    stop: Option<TypedFunc<(), ()>>,
    tick_ms: u32,
    times: VecDeque<f32>,
    /// Every tick's count, summed time and worst time (ms), for the log.
    total: (u64, f64, f32),
    /// The ticks (by `total`'s count) that ran past their time lately.
    late: VecDeque<u64>,
    /// It may show other players (`players`): they go when it turns off.
    players: bool,
}

enum State {
    #[cfg(feature = "runtime")]
    Starting(mpsc::Receiver<Result<Running, String>>),
    #[cfg(feature = "runtime")]
    Running(Box<Running>),
    Off,
}

pub struct Slot {
    pub id: String,
    pub name: String,
    pub status: Status,
    pub stream: Arc<Mutex<Stream>>,
    /// Its settings pages and values (the camp menu's rows for it).
    pub settings: Arc<Mutex<settings::Values>>,
    /// The host API its `mod.json` names: from 1.3 it is ticked off the
    /// field too (`tick_off_field`).
    pub api: ApiVersion,
    /// Its title row's label (host API 1.5, `"title_entry"`).
    pub title_entry: Option<String>,
    state: State,
}

/// The host API from which a mod is ticked on every screen, not only the
/// field: a mod made for an older one never asked to be.
pub const EVERY_SCREEN: ApiVersion = ApiVersion::new(1, 3);

/// Every enabled code mod, for the session.
pub struct Runtime {
    pub slots: Vec<Slot>,
}

#[cfg(feature = "runtime")]
/// Epochs per second: the watchdog advances one each millisecond.
const EPOCHS_PER_MS: u64 = 1;
#[cfg(feature = "runtime")]
/// `kh2_stop`'s time.
const STOP_MS: u64 = 100;
/// A tick past its time is given `LATE_MS` more, once, if fewer than
/// `LATE_STRIKES` of its last `LATE_WINDOW` ticks needed it (the system can
/// take the game's thread away for a moment); an endless loop still stops
/// on its first tick. [rewrite design]
#[cfg(feature = "runtime")]
const LATE_MS: u64 = 250;
#[cfg(feature = "runtime")]
const LATE_STRIKES: usize = 3;
#[cfg(feature = "runtime")]
const LATE_WINDOW: u64 = 600;

#[cfg(feature = "runtime")]
fn engine() -> &'static Engine {
    static ENGINE: std::sync::OnceLock<Engine> = std::sync::OnceLock::new();
    ENGINE.get_or_init(|| {
        let mut config = Config::new();
        config.epoch_interruption(true);
        let engine = Engine::new(&config).expect("the code mod engine's settings are valid");
        // The watchdog: advances the epoch by the milliseconds passed, so a
        // coarse sleep still counts real time.
        let watched = engine.clone();
        std::thread::Builder::new()
            .name("code-mod watchdog".into())
            .spawn(move || {
                let start = Instant::now();
                let mut counted = 0u64;
                loop {
                    std::thread::sleep(Duration::from_millis(1));
                    let now = start.elapsed().as_millis() as u64 * EPOCHS_PER_MS;
                    while counted < now {
                        watched.increment_epoch();
                        counted += 1;
                    }
                }
            })
            .expect("the code mod watchdog starts");
        engine
    })
}

#[cfg(feature = "runtime")]
/// Why a module cannot run with the permissions it lists (checked before
/// it is instantiated).
pub fn check_imports(module: &Module, spec: &CodeSpec) -> Result<(), String> {
    // Every function the host lacks, named at once (a mod built for a
    // newer game often uses several).
    let missing: Vec<&str> = module
        .imports()
        .filter(|i| i.module() == "kh2" && api::group_of(i.name()).is_none())
        .map(|i| i.name())
        .collect();
    if let Some(first) = missing.first() {
        let more = match missing.len() {
            1 => String::new(),
            n => format!(" (and {} more: {})", n - 1, missing[1..].join(", ")),
        };
        return Err(format!(
            "It uses the host function \"{first}\"{more}, which this game's host API {HOST_API} \
             does not have. The mod was made for a newer Kingdom Hearts II Re:Written (update \
             the game), or the name is misspelt."
        ));
    }
    for import in module.imports() {
        let (m, name) = (import.module(), import.name());
        if WASM_BINDGEN.contains(&m) && import.ty().func().is_some() {
            continue;
        }
        if m != "kh2" {
            return Err(format!(
                "It imports \"{m}.{name}\": a code mod may only use this game's \"kh2\" functions \
                 (build it for wasm32-unknown-unknown, with no WASI)."
            ));
        }
        match api::group_of(name) {
            None => {
                return Err(format!(
                    "It uses \"{name}\", which host API {HOST_API} does not have."
                ));
            }
            Some(g) if !spec.allows(g) => {
                return Err(format!(
                    "It uses \"{name}\" of the \"{}\" group, which its mod.json \"permissions\" does not list.",
                    g.name()
                ));
            }
            Some(_) => {}
        }
    }
    Ok(())
}

#[cfg(feature = "runtime")]
/// wasm-bindgen's placeholder modules: a crate that links wasm-bindgen
/// (Bevy on wasm32 does) leaves imports from these that its own tool would
/// have replaced. A code mod gets a function for each that only traps.
const WASM_BINDGEN: [&str; 2] = ["__wbindgen_placeholder__", "__wbindgen_externref_xform__"];

#[cfg(feature = "runtime")]
/// The trap-on-call functions for `module`'s wasm-bindgen imports.
fn link_wasm_bindgen(linker: &mut Linker<Host>, module: &Module) -> wasmtime::Result<()> {
    for import in module.imports() {
        let (m, name) = (import.module(), import.name());
        if !WASM_BINDGEN.contains(&m) {
            continue;
        }
        if let Some(ty) = import.ty().func() {
            let called =
                format!("it called \"{m}.{name}\" (wasm-bindgen), which code mods do not have");
            linker.func_new(m, name, ty.clone(), move |_, _, _| {
                Err(wasmtime::Error::msg(called.clone()))
            })?;
        }
    }
    Ok(())
}

#[cfg(feature = "runtime")]
/// A trap's message, first line and the mod's own frames.
fn describe(e: &wasmtime::Error) -> String {
    if let Some(trap) = e.downcast_ref::<wasmtime::Trap>() {
        if *trap == wasmtime::Trap::Interrupt {
            return "it ran past its time".to_owned();
        }
        if *trap == wasmtime::Trap::UnreachableCodeReached {
            return "it stopped itself (a panic or abort in the mod)".to_owned();
        }
    }
    let text = format!("{e:?}");
    text.lines().take(8).collect::<Vec<_>>().join(" / ")
}

#[cfg(feature = "runtime")]
/// A mod's module compiled, checked, linked and instantiated, its `kh2_init`
/// not yet run: the store, the instance and its tick and stop.
fn prepare(
    start: ModStart,
    stream: Arc<Mutex<Stream>>,
    settings: Arc<Mutex<settings::Values>>,
) -> Result<Prepared, String> {
    let ModStart {
        id,
        name,
        wasm,
        spec,
        cache,
        needs,
        assets,
        measure,
        font_load,
        ..
    } = start;
    if let Some(problem) = spec.problems.first() {
        return Err(problem.clone());
    }
    let engine = engine();
    let module = Module::new(engine, &wasm)
        .map_err(|e| format!("Its code is not valid WebAssembly: {}", describe(&e)))?;
    check_imports(&module, &spec)?;
    let mut linker = Linker::new(engine);
    api::link(&mut linker).map_err(|e| format!("host API: {e}"))?;
    link_wasm_bindgen(&mut linker, &module).map_err(|e| format!("host API: {e}"))?;
    let limits = StoreLimitsBuilder::new()
        .memory_size(spec.limits.memory_mb as usize * (1 << 20))
        .memories(1)
        .tables(4)
        .table_elements(1 << 20)
        .instances(1)
        .trap_on_grow_failure(true)
        .build();
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64)
        ^ (wasm.len() as u64).rotate_left(17);
    let host = Host {
        limits,
        name: name.clone(),
        snapshot: Arc::new(Snapshot {
            measure,
            ..Snapshot::default()
        }),
        events: VecDeque::new(),
        req: Requests::default(),
        cache: cache::Cache::new(cache, spec.limits.cache_mb as u64 * (1 << 20)),
        needs,
        open_needs: HashMap::new(),
        bindings: Vec::new(),
        bind_rows: Vec::new(),
        textures: HashMap::new(),
        next_texture: 1,
        meshes: HashMap::new(),
        next_mesh: 1,
        sounds: 0,
        sound_samples: 0,
        next_voice: 0,
        follows: VecDeque::new(),
        stream,
        seed,
        log_count: (0, 0),
        next_budget: None,
        long_tick_at: None,
        init_ms: spec.limits.init_s as u64 * 1000,
        settings,
        net: net::Sockets::default(),
        late_allowed: false,
        went_late: false,
        call_started: Instant::now(),
        call_allowed: Duration::from_secs(spec.limits.init_s as u64),
        owner: {
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
            NEXT.fetch_add(1, Ordering::Relaxed)
        },
        assets,
        asset_limit: api::ASSET_BYTES.min(spec.limits.memory_mb as u64 * (1 << 20)),
        open_asset: None,
        model_assets: Vec::new(),
        fonts: Vec::new(),
        font_load,
        id,
        next_talk: 1,
        next_info: 1,
        next_scene: 1,
        talk_open: 0,
        slot: 0,
        v19: Default::default(),
    };
    let mut store = Store::new(engine, host);
    store.limiter(|h| &mut h.limits);
    store.epoch_deadline_callback(|mut s| {
        let h = s.data_mut();
        // The watchdog counts the milliseconds it slept through in one
        // burst, so a call that began just before a burst reaches its
        // deadline at once: the clock says whether its time is really up.
        let spent = h.call_started.elapsed();
        if spent < h.call_allowed {
            let left = (h.call_allowed - spent).as_millis() as u64;
            return Ok(wasmtime::UpdateDeadline::Continue(
                (left + 1) * EPOCHS_PER_MS,
            ));
        }
        Ok(if h.late_allowed && !h.went_late {
            h.went_late = true;
            h.call_allowed += Duration::from_millis(LATE_MS);
            wasmtime::UpdateDeadline::Continue(LATE_MS * EPOCHS_PER_MS)
        } else {
            wasmtime::UpdateDeadline::Interrupt
        })
    });
    store.data_mut().call_started = Instant::now();
    store.set_epoch_deadline(spec.limits.init_s as u64 * 1000 * EPOCHS_PER_MS);
    check_signatures(&linker, &mut store, &module)?;
    let instance = linker
        .instantiate(&mut store, &module)
        .map_err(|e| format!("It could not start: {}", describe(&e)))?;
    if instance.get_memory(&mut store, "memory").is_none() {
        return Err("It exports no \"memory\".".to_owned());
    }
    // The API its SDK was built for, when the SDK says (`kh2_api`, which
    // the SDK's `export_mod!` adds): checked as the mod.json's `"api"` is,
    // so only another major version refuses it.
    if let Ok(built) = instance.get_typed_func::<(), i32>(&mut store, "kh2_api") {
        let built = built
            .call(&mut store, ())
            .map_err(|e| format!("kh2_api: {}", describe(&e)))?;
        let built = ApiVersion::unpacked(built as u32);
        if let Some(why) = built.refused_by(HOST_API) {
            return Err(format!(
                "Its code was built with the SDK for host API {built}. {why}"
            ));
        }
    }
    let tick = instance
        .get_typed_func::<(), ()>(&mut store, "kh2_tick")
        .map_err(|_| {
            "It has no \"kh2_tick\" function (taking and returning nothing).".to_owned()
        })?;
    let stop = instance
        .get_typed_func::<(), ()>(&mut store, "kh2_stop")
        .ok();
    Ok((store, instance, tick, stop))
}

/// Each `kh2` function the module imports, against the host's own: one
/// taking or giving other values is named (a mod built for another major
/// version of the API), not left to the linker's message.
#[cfg(feature = "runtime")]
fn check_signatures(
    linker: &Linker<Host>,
    store: &mut Store<Host>,
    module: &Module,
) -> Result<(), String> {
    for import in module.imports() {
        let (m, name) = (import.module(), import.name());
        let (true, Some(wanted)) = (m == "kh2", import.ty().func().cloned()) else {
            continue;
        };
        let Some(func) = linker
            .get(&mut *store, m, name)
            .ok()
            .and_then(|e| e.into_func())
        else {
            continue;
        };
        let have = func.ty(&*store);
        if !wasmtime::FuncType::eq(&wanted, &have) {
            return Err(format!(
                "It uses the host function \"{name}\" as {wanted}, but this game's host API \
                 {HOST_API} has it as {have}. Rebuild the mod with the SDK for host API \
                 {HOST_API}."
            ));
        }
    }
    Ok(())
}

/// What `check` found of a code mod: whether it would start, what it
/// imports, and the API its SDK says it was built for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked {
    pub imports: usize,
    pub built_for: Option<ApiVersion>,
    /// Host functions it uses that came in after the API its `mod.json`
    /// names, with their version: the mod should name that version, or a
    /// game between the two refuses it only when it links.
    pub newer_than_asked: Vec<(String, ApiVersion)>,
}

#[cfg(feature = "runtime")]
/// Compiles and links a code mod's module as the game does, without
/// running its `kh2_init` or a tick: why it would not start, else what was
/// found (a compatibility check; `main`'s `mod_compat_check`).
pub fn check(wasm: &[u8], spec: &CodeSpec) -> Result<Checked, String> {
    let start = ModStart {
        id: "check".into(),
        name: "check".into(),
        wasm: wasm.to_vec(),
        spec: spec.clone(),
        cache: std::env::temp_dir().join("kh2rw-mod-check-cache"),
        needs: Vec::new(),
        settings_file: None,
        assets: Vec::new(),
        measure: None,
        font_load: None,
    };
    let values = Arc::new(Mutex::new(settings::Values::new(spec.settings.clone())));
    let (mut store, instance, ..) =
        prepare(start, Arc::new(Mutex::new(Stream::default())), values)?;
    let built_for = instance
        .get_typed_func::<(), i32>(&mut store, "kh2_api")
        .ok()
        .and_then(|f| f.call(&mut store, ()).ok())
        .map(|n| ApiVersion::unpacked(n as u32));
    let (imports, newer_than_asked) = match Module::new(engine(), wasm) {
        Ok(m) => (
            m.imports().len(),
            m.imports()
                .filter(|i| i.module() == "kh2")
                .filter_map(|i| Some((i.name().to_owned(), since(i.name())?)))
                .filter(|(_, v)| *v > spec.api)
                .collect(),
        ),
        Err(_) => (0, Vec::new()),
    };
    Ok(Checked {
        imports,
        built_for,
        newer_than_asked,
    })
}

#[cfg(feature = "runtime")]
type Prepared = (
    Store<Host>,
    wasmtime::Instance,
    TypedFunc<(), ()>,
    Option<TypedFunc<(), ()>>,
);

#[cfg(feature = "runtime")]
fn load(
    start: ModStart,
    stream: Arc<Mutex<Stream>>,
    settings: Arc<Mutex<settings::Values>>,
) -> Result<Running, String> {
    let tick_ms = start.spec.limits.tick_ms;
    let players = start.spec.allows(spec::Group::Players);
    let (mut store, instance, tick, stop) = prepare(start, stream, settings)?;
    if let Ok(init) = instance.get_typed_func::<(), i32>(&mut store, "kh2_init") {
        match init.call(&mut store, ()) {
            Ok(0) => {}
            Ok(code) => return Err(format!("Its kh2_init said it cannot run (code {code}).")),
            Err(e) => return Err(format!("kh2_init: {}", describe(&e))),
        }
    }
    Ok(Running {
        store,
        tick,
        stop,
        tick_ms,
        times: VecDeque::new(),
        total: (0, 0., 0.),
        late: VecDeque::new(),
        players,
    })
}

#[cfg(feature = "runtime")]
impl Runtime {
    /// Starts each mod on a worker thread (compile, check, `kh2_init`).
    pub fn start(mods: Vec<ModStart>) -> Runtime {
        let slots = mods
            .into_iter()
            .map(|m| {
                let (id, name, api) = (m.id.clone(), m.name.clone(), m.spec.api);
                let title_entry = m.spec.title_entry.clone();
                let stream = Arc::new(Mutex::new(Stream::default()));
                let pages = m.spec.settings.clone();
                let values = match &m.settings_file {
                    Some(file) => settings::Values::kept(pages, file.clone()),
                    None => settings::Values::new(pages),
                };
                let settings = Arc::new(Mutex::new(values));
                let (send, receive) = mpsc::channel();
                let (given, shared) = (stream.clone(), settings.clone());
                let spawned = std::thread::Builder::new()
                    .name(format!("code mod {name}"))
                    .spawn(move || {
                        let _ = send.send(load(m, given, shared));
                    });
                let (state, status) = match spawned {
                    Ok(_) => (State::Starting(receive), Status::Starting),
                    Err(e) => (
                        State::Off,
                        Status::Off(format!("Its thread could not start: {e}")),
                    ),
                };
                Slot {
                    id,
                    name,
                    status,
                    stream,
                    settings,
                    api,
                    title_entry,
                    state,
                }
            })
            .collect();
        Runtime { slots }
    }

    /// Picks up mods whose start has finished.
    pub fn poll(&mut self) {
        for slot in &mut self.slots {
            if let State::Starting(r) = &slot.state {
                match r.try_recv() {
                    Ok(Ok(running)) => {
                        eprintln!("Code mod \"{}\" is running.", slot.name);
                        slot.state = State::Running(Box::new(running));
                        slot.status = Status::Running {
                            mean_ms: 0.,
                            worst_ms: 0.,
                        };
                    }
                    Ok(Err(why)) => {
                        eprintln!("Code mod \"{}\" is off: {why}", slot.name);
                        slot.state = State::Off;
                        slot.status = Status::Off(why);
                    }
                    Err(mpsc::TryRecvError::Empty) => {}
                    Err(mpsc::TryRecvError::Disconnected) => {
                        slot.state = State::Off;
                        slot.status = Status::Off("Its start stopped unexpectedly.".into());
                    }
                }
            }
        }
    }

    /// One field tick of every running mod.
    pub fn tick(&mut self, snapshot: &Arc<Snapshot>) {
        self.tick_where(snapshot, |_| true);
    }

    /// One tick off the field (the title, the world map, ...): of the
    /// running mods made for host API 1.3 or later (`EVERY_SCREEN`).
    pub fn tick_off_field(&mut self, snapshot: &Arc<Snapshot>) {
        // Off the field there is no Sora of this game to send, and no
        // field place (host API 1.7).
        players::set_mine(None);
        session::set_here(None);
        self.tick_where(snapshot, |s| s.api >= EVERY_SCREEN);
    }

    fn tick_where(&mut self, snapshot: &Arc<Snapshot>, ticked: impl Fn(&Slot) -> bool) {
        self.poll();
        // The mods this tick turned off: their `Host::owner`, and whether
        // each could show other players.
        let mut stopped: Vec<(u64, bool)> = Vec::new();
        for (index, slot) in self.slots.iter_mut().enumerate() {
            if !ticked(slot) {
                continue;
            }
            let State::Running(run) = &mut slot.state else {
                continue;
            };
            let host = run.store.data_mut();
            host.slot = index;
            host.snapshot = snapshot.clone();
            host.events.extend(snapshot.events.iter().copied());
            while host.events.len() > 256 {
                host.events.pop_front();
            }
            host.req.begin_tick();
            api::begin_1_19(host);
            api::follow_sounds(host);
            host.net.begin_tick();
            let count = run.total.0;
            run.late.retain(|&t| t + LATE_WINDOW > count);
            host.late_allowed = run.late.len() < LATE_STRIKES;
            host.went_late = false;
            let ms = host.next_budget.take().unwrap_or(run.tick_ms);
            host.call_allowed = Duration::from_millis(ms as u64);
            host.call_started = Instant::now();
            run.store.set_epoch_deadline(ms as u64 * EPOCHS_PER_MS + 1);
            let t = Instant::now();
            let result = run.tick.call(&mut run.store, ());
            let ms = t.elapsed().as_secs_f32() * 1000.;
            // What `settings_set` changed this tick goes to its file once.
            if let Ok(mut s) = run.store.data().settings.lock() {
                s.keep();
            }
            match result {
                Ok(()) => {
                    if run.store.data().went_late {
                        run.late.push_back(run.total.0);
                        eprintln!(
                            "Code mod \"{}\" ran past its time at tick {} ({ms:.1} ms); it was given more this once.",
                            slot.name, snapshot.tick
                        );
                    }
                    run.total = (
                        run.total.0 + 1,
                        run.total.1 + ms as f64,
                        run.total.2.max(ms),
                    );
                    run.times.push_back(ms);
                    if run.times.len() > 60 {
                        run.times.pop_front();
                    }
                    let n = run.times.len() as f32;
                    slot.status = Status::Running {
                        mean_ms: run.times.iter().sum::<f32>() / n,
                        worst_ms: run.times.iter().copied().fold(0., f32::max),
                    };
                }
                Err(e) => {
                    let why = format!("kh2_tick at tick {}: {}", snapshot.tick, describe(&e));
                    eprintln!("Code mod \"{}\" turned off: {why}", slot.name);
                    stopped.push((run.store.data().owner, run.players));
                    slot.status = Status::Off(why);
                    slot.state = State::Off;
                }
            }
        }
        for (owner, players) in stopped {
            self.mod_stopped(owner, players);
        }
    }

    /// What one mod asked of the whole game ends when it is turned off:
    /// a debug menu it locked opens, and the other players and the duel go
    /// when it was the last to change them or no running mod that may show
    /// them is left. Another running mod's asks stay.
    fn mod_stopped(&mut self, owner: u64, players: bool) {
        session::stopped(owner);
        let left = self
            .slots
            .iter()
            .any(|s| matches!(&s.state, State::Running(r) if r.players));
        if players && (players::owner() == owner || !left) {
            players::reset();
            duel::reset();
        }
    }

    /// An event for one mod alone (its title row was chosen), taken with
    /// its next tick's.
    pub fn send_event(&mut self, slot: usize, event: frame::Event) {
        if let Some(State::Running(run)) = self.slots.get_mut(slot).map(|s| &mut s.state) {
            let host = run.store.data_mut();
            // Its talk window is gone: it may open another.
            if event.kind == frame::event::TALK_CLOSED && event.a as u32 == host.talk_open {
                host.talk_open = 0;
            }
            let events = &mut host.events;
            events.push_back(event);
            while events.len() > 256 {
                events.pop_front();
            }
        }
    }

    /// A need's file or folder chosen while the mod runs (asked for from
    /// its title row): its next read of the need uses it.
    /// [rewrite design: the original has no mods]
    pub fn set_need(&mut self, slot: usize, id: &str, path: PathBuf) {
        if let Some(State::Running(run)) = self.slots.get_mut(slot).map(|s| &mut s.state) {
            let host = run.store.data_mut();
            if let Some((_, chosen)) = host.needs.iter_mut().find(|(n, _)| n.id == id) {
                *chosen = Some(path);
                host.open_needs.clear();
            }
        }
    }

    /// Each running mod's requests, in list order, with its slot index.
    pub fn requests(&mut self) -> impl Iterator<Item = (usize, &mut Requests)> {
        self.slots
            .iter_mut()
            .enumerate()
            .filter_map(|(i, s)| match &mut s.state {
                State::Running(r) => Some((i, &mut r.store.data_mut().req)),
                _ => None,
            })
    }

    pub fn running(&self, slot: usize) -> bool {
        matches!(
            self.slots.get(slot).map(|s| &s.state),
            Some(State::Running(_))
        )
    }

    /// `kh2_stop` of every running mod, once (the game is closing).
    pub fn stop(&mut self) {
        static STOPPED: AtomicBool = AtomicBool::new(false);
        if STOPPED.swap(true, Ordering::SeqCst) {
            return;
        }
        self.end();
    }

    /// Ends every running mod now (its `kh2_stop`, then off), whether or
    /// not the game is closing: a reload of the mods (Shift+R) ends the old
    /// runtime before it starts the new one. [rewrite design]
    pub fn end(&mut self) {
        // What the mods asked of the whole game (`session`) ends with them.
        session::reset();
        players::reset();
        duel::reset();
        for slot in &mut self.slots {
            if let State::Running(run) = &slot.state {
                let (n, sum, worst) = run.total;
                eprintln!(
                    "Code mod \"{}\": {n} ticks, {:.2} ms a tick, worst {worst:.2} ms.",
                    slot.name,
                    sum / n.max(1) as f64
                );
            }
            if let State::Running(run) = &mut slot.state
                && let Some(stop) = run.stop.clone()
            {
                let host = run.store.data_mut();
                // (What it sends to say goodbye is not of its last tick.)
                host.net.begin_tick();
                host.call_allowed = Duration::from_millis(STOP_MS);
                host.call_started = Instant::now();
                run.store.set_epoch_deadline(STOP_MS * EPOCHS_PER_MS);
                if let Err(e) = stop.call(&mut run.store, ()) {
                    eprintln!("Code mod \"{}\": kh2_stop: {}", slot.name, describe(&e));
                }
            }
            slot.state = State::Off;
        }
    }
}

/// Without the sandbox (the `runtime` feature off): no mod runs, and each is
/// said to be off, with why. Its settings pages are still kept.
#[cfg(not(feature = "runtime"))]
impl Runtime {
    pub fn start(mods: Vec<ModStart>) -> Runtime {
        let slots = mods
            .into_iter()
            .map(|m| {
                let pages = m.spec.settings.clone();
                let values = match &m.settings_file {
                    Some(file) => settings::Values::kept(pages, file.clone()),
                    None => settings::Values::new(pages),
                };
                Slot {
                    id: m.id,
                    name: m.name,
                    status: Status::Off(
                        "This build has no code-mod engine (code mods run in the game).".into(),
                    ),
                    stream: Arc::new(Mutex::new(Stream::default())),
                    settings: Arc::new(Mutex::new(values)),
                    api: m.spec.api,
                    title_entry: m.spec.title_entry.clone(),
                    state: State::Off,
                }
            })
            .collect();
        Runtime { slots }
    }

    pub fn poll(&mut self) {}

    pub fn tick(&mut self, _snapshot: &Arc<Snapshot>) {}

    pub fn tick_off_field(&mut self, _snapshot: &Arc<Snapshot>) {}

    pub fn send_event(&mut self, _slot: usize, _event: frame::Event) {}

    pub fn set_need(&mut self, _slot: usize, _id: &str, _path: PathBuf) {}

    pub fn requests(&mut self) -> impl Iterator<Item = (usize, &mut Requests)> {
        std::iter::empty()
    }

    pub fn running(&self, _slot: usize) -> bool {
        false
    }

    pub fn stop(&mut self) {}

    pub fn end(&mut self) {}
}

#[cfg(all(test, feature = "runtime"))]
mod tests;
