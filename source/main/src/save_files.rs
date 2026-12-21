//! The file menu's host side shared by the programs that open it: the
//! `save.2ld` art, the texts, and a backend over the save container (the
//! rewrite's own file; the original's file is only ever read).

use data::{path_lookup::Library, probe_source::ProbeSource};
use save::{
    container::Container,
    data::SaveData,
    menu::{Backend, Input},
    slots::{self, Slot},
    store,
};
use std::path::{Path, PathBuf};
use visual::{
    file_menu::{self, Texts},
    hud,
    menu_screen::{self, Menu2ld},
};

/// The image one program hands the next (the title's Load to the room, the
/// room to the world map and back): a save file of its own under the data
/// folder, kept beside the container.
pub fn handoff_path() -> PathBuf {
    saves_dir(&crate::launcher::data_dir()).join("handoff.sav")
}

/// `KH2RW_SAVE_DIR=<folder>` [test aid]: the rewrite's save container and
/// hand-over image live there instead of the data folder's `saves`, and a
/// container that is not there yet starts empty (the original game's file
/// is not read). Unattended chains use it to keep their saves apart.
pub const SAVE_DIR: &str = "KH2RW_SAVE_DIR";

fn test_save_dir() -> Option<PathBuf> {
    std::env::var_os(SAVE_DIR)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

fn saves_dir(data_dir: &Path) -> PathBuf {
    test_save_dir().unwrap_or_else(|| data_dir.join("saves"))
}

/// The backend of an unattended run's file menu: the `SAVE_DIR` store when
/// one is named (saves there persist from part to part), else a supplied
/// file (`KH2RW_TEST_SAVE`) or generated saves, both kept in memory.
pub fn unattended_backend(root: &Path) -> Result<FileBackend, Box<dyn std::error::Error>> {
    if test_save_dir().is_some() {
        return FileBackend::open(&crate::launcher::data_dir(), root);
    }
    match std::env::var_os("KH2RW_TEST_SAVE") {
        Some(path) => FileBackend::from_test_file(Path::new(&path)),
        None => Ok(FileBackend::in_memory(synthetic_container())),
    }
}

/// A test of the chain between programs: with `KH2RW_CHAIN=1` an unattended
/// run hands over as a person's would.
pub fn chain_test() -> bool {
    visual::env::is_set("KH2RW_CHAIN")
}

/// [Test aid] The paths (Steam root, manifest, room config) the last room
/// of a chain test was started on, for a part that starts a room without a
/// config of its own (the clear loaded again: `crate::ending`, `chain_flow`).
static CHAIN_ROOM: std::sync::Mutex<Option<[PathBuf; 3]>> = std::sync::Mutex::new(None);

/// Keeps `paths` as the chain test's room paths (`chain_room`).
pub fn keep_chain_room(paths: &[PathBuf]) {
    if chain_test()
        && let [root, manifest, config, ..] = paths
        && let Ok(mut kept) = CHAIN_ROOM.lock()
    {
        *kept = Some([root.clone(), manifest.clone(), config.clone()]);
    }
}

/// The room config `keep_chain_room` kept.
pub fn chain_room() -> Option<PathBuf> {
    CHAIN_ROOM
        .lock()
        .ok()
        .and_then(|kept| kept.as_ref().map(|[_, _, config]| config.clone()))
}

/// [Test aid] The title config a story chain test goes on to after the
/// ending's Save (`KH2RW_CHAIN_TITLE`, with `KH2RW_CHAIN` and
/// `KH2RW_STORY_DRIVE`): the run then saves the clear in the save menu and
/// loads it from the title's Load list, as a person does.
pub fn chain_title() -> Option<PathBuf> {
    (chain_test() && visual::env::is_set("KH2RW_STORY_DRIVE"))
        .then(|| visual::env::var_os("KH2RW_CHAIN_TITLE").map(PathBuf::from))
        .flatten()
}

/// [Test aid] A story chain test's hand-overs where the launcher's flow is
/// not set (the run was started on a room): what `launcher::game_flow`
/// starts for the same actions. "Title" is the title on `chain_title`'s
/// config; "Load" is the last room's sources at the loaded file's place.
pub fn chain_flow(action: &str) -> Option<crate::host::Request> {
    let title = chain_title()?;
    let [root, manifest, config] = CHAIN_ROOM.lock().ok()?.clone()?;
    match action {
        "Title" => Some(crate::host::Request::Title(
            crate::title::TitleOptions::new(root, manifest, title),
        )),
        "Load" => Some(crate::host::Request::Room(
            crate::host::RoomKind::Room,
            crate::test_room::RoomOptions::on_save([root, manifest, config], handoff_path()),
        )),
        _ => None,
    }
}

/// What such a test adds to the next run of `program`
/// (`KH2RW_CHAIN_ARGS_<PROGRAM>`, split on `|`). `{n}` in them is how many
/// runs of that program came before in this process, so a room a mod's
/// travel starts gets capture and log paths of its own. [Test aid]
pub fn chain_args(program: &str) -> Vec<String> {
    use std::sync::Mutex;
    static RUNS: Mutex<Vec<(String, u32)>> = Mutex::new(Vec::new());
    let name = format!("KH2RW_CHAIN_ARGS_{}", program.to_uppercase());
    let Ok(v) = std::env::var(name) else {
        return Vec::new();
    };
    let n = RUNS.lock().map_or(0, |mut runs| {
        match runs.iter_mut().find(|(p, _)| p == program) {
            Some((_, n)) => {
                *n += 1;
                *n
            }
            None => {
                runs.push((program.to_owned(), 0));
                0
            }
        }
    });
    v.split('|')
        .map(|a| a.replace("{n}", &n.to_string()))
        .collect()
}

/// Set on a program the launcher started.
pub const UNDER_LAUNCHER: &str = "KH2RW_UNDER_LAUNCHER";
/// The line that asks the launcher for the next program, followed by its
/// arguments as a JSON list.
pub const NEXT_PROGRAM: &str = "kh2fm-next ";

/// Starts the next part of a chain (room to map to field, event to room) in
/// this window (`crate::host`), where every part runs. True when it was
/// asked for.
pub fn start_part(next: crate::host::Request) -> bool {
    if crate::host::active() {
        crate::host::request(next);
        return true;
    }
    eprintln!(
        "The next part ({}) could not start outside the game's window.",
        next.program()
    );
    false
}

/// The image a landing decoded ahead starts from (`world_landing`), apart
/// from `handoff_path` so that nothing else reads it.
pub fn ahead_handoff_path() -> PathBuf {
    saves_dir(&crate::launcher::data_dir()).join("handoff-ahead.sav")
}

/// Writes `bytes` to a new file beside `path` and renames it over `path`,
/// so a reader on another thread or program sees the old file or the new
/// one, never a half-written or empty one (a part decoding ahead reads the
/// hand-over image while the part before it still runs).
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    if let Some(dir) = path.parent()
        && !dir.as_os_str().is_empty()
    {
        std::fs::create_dir_all(dir)?;
    }
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(format!(".{}-{n}.tmp", std::process::id()));
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, bytes)?;
    // (Windows refuses the rename for a moment while another program, an
    // indexer or a virus scanner, holds the old file without sharing.)
    let mut tries = 0;
    loop {
        match std::fs::rename(&tmp, path) {
            Ok(()) => return Ok(()),
            Err(e) if tries >= 40 => {
                let _ = std::fs::remove_file(&tmp);
                return Err(e);
            }
            Err(_) => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
    }
}

pub fn write_image(path: &std::path::Path, image: &SaveData) -> std::io::Result<()> {
    write_atomic(path, image.bytes())
}

/// The world the handed-over image is in.
pub fn handoff_world() -> Option<u8> {
    let bytes = std::fs::read(handoff_path()).ok()?;
    bytes.get(slots::field::WORLD).copied()
}

pub fn write_handoff(image: &SaveData) -> std::io::Result<()> {
    write_atomic(&handoff_path(), image.bytes())
}

/// Where Sora stands in a made world, as a save keeps it: the world by its
/// own name (`data::worlds`), which holds from run to run while the world's
/// number does not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MadePlace {
    pub world: String,
    pub area: u8,
    pub entrance: u8,
}

/// The saves made in made worlds, by slot, kept beside the container
/// (`made-worlds.json`). The save itself stays in the game's own format and
/// holds a room of the game (the made world's way back): without the mod,
/// or without this file, the save opens there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MadePlaces {
    slots: std::collections::BTreeMap<usize, MadePlace>,
    /// The made worlds' story flags each save holds, by slot, as
    /// `data::made_story::state` writes them (each world by its own name).
    flags: std::collections::BTreeMap<usize, serde_json::Value>,
}

/// The made worlds' story flags of the running game (`data::made_story`),
/// kept beside the hand-over image as one program hands the game to the
/// next. [rewrite design: the save's own format has no room for them]
pub fn made_flags_path() -> PathBuf {
    saves_dir(&crate::launcher::data_dir()).join("made-flags.json")
}

/// Writes the flags set now beside the hand-over image.
pub fn keep_made_flags() {
    let path = made_flags_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(text) = serde_json::to_vec_pretty(&data::made_story::state()) {
        let _ = std::fs::write(path, text);
    }
}

/// Once as a program starts: the made worlds' flags the program before it
/// handed on, when it was started with a hand-over image of a game under
/// way. Any other start (the title, New Game's image, a room started by
/// itself) has none set.
pub fn start_made_flags() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let args: Vec<String> = std::env::args().collect();
        let under_way = args
            .iter()
            .position(|a| a == "--load-image")
            .and_then(|i| args.get(i + 1))
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| SaveData::from_bytes(&bytes).ok())
            .is_some_and(|image| !crate::test_room::game_save::is_new_game_image(&image));
        let path = made_flags_path();
        if under_way {
            if let Some(v) = std::fs::read(&path)
                .ok()
                .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
            {
                data::made_story::restore(&v);
            }
        } else if path.is_file() {
            data::made_story::restore(&serde_json::Value::Null);
            keep_made_flags();
        }
        // `KH2RW_MADE_FLAGS=<world>:<flag>[,...]` [test aid]: these flags
        // are set as the program starts (and not written anywhere).
        if let Ok(list) = std::env::var("KH2RW_MADE_FLAGS") {
            for text in list.split(',') {
                if let Ok(flag) = data::made_story::set_flag(text.trim(), "") {
                    data::made_story::raise(&flag);
                }
            }
        }
    });
}

/// Sets a made world's flag and keeps it for the next program. True when
/// it was not set before.
pub fn raise_made_flag(flag: &data::made_story::Flag) -> bool {
    let new = data::made_story::raise(flag);
    if new {
        keep_made_flags();
    }
    new
}

/// The made places' file name beside the container.
pub const MADE_PLACES_FILE: &str = "made-worlds.json";

impl MadePlaces {
    pub fn read(path: &Path) -> Self {
        let mut out = Self::default();
        let Some(v) = std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        else {
            return out;
        };
        for (slot, place) in v
            .get("slots")
            .and_then(|s| s.as_object())
            .into_iter()
            .flatten()
        {
            let n = |key: &str| place.get(key)?.as_u64().and_then(|n| u8::try_from(n).ok());
            if let (Ok(slot), Some(world), Some(area), Some(entrance)) = (
                slot.parse::<usize>(),
                place.get("world").and_then(|w| w.as_str()),
                n("area"),
                n("entrance"),
            ) {
                out.slots.insert(
                    slot,
                    MadePlace {
                        world: world.to_owned(),
                        area,
                        entrance,
                    },
                );
            }
        }
        for (slot, flags) in v
            .get("flags")
            .and_then(|s| s.as_object())
            .into_iter()
            .flatten()
        {
            if let Ok(slot) = slot.parse::<usize>()
                && flags.as_object().is_some_and(|o| !o.is_empty())
            {
                out.flags.insert(slot, flags.clone());
            }
        }
        out
    }

    pub fn write(&self, path: &Path) -> std::io::Result<()> {
        let slots: serde_json::Map<String, serde_json::Value> = self
            .slots
            .iter()
            .map(|(slot, p)| {
                (
                    slot.to_string(),
                    serde_json::json!({ "world": p.world, "area": p.area, "entrance": p.entrance }),
                )
            })
            .collect();
        let mut file = serde_json::json!({ "slots": slots });
        if !self.flags.is_empty() {
            let flags: serde_json::Map<String, serde_json::Value> = self
                .flags
                .iter()
                .map(|(slot, f)| (slot.to_string(), f.clone()))
                .collect();
            file["flags"] = serde_json::Value::Object(flags);
        }
        let text = serde_json::to_vec_pretty(&file)?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, text)
    }
}

/// The code mods' own data each save holds (host API 1.15,
/// `code_mods::save_data`), by slot and mod id, in a file of its own
/// beside the saves: a slot's file is the original's exact image and has
/// no room for it. A save loaded without this file, or without a mod,
/// opens as it always did.
/// [rewrite design: the original has no mods]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModData {
    slots: std::collections::BTreeMap<usize, ModBytes>,
}

/// One save's data: each mod's bytes by the mod's id.
type ModBytes = std::collections::BTreeMap<String, Vec<u8>>;

/// The mods' data file's name beside the saves.
pub const MOD_DATA_FILE: &str = "mod-data.json";

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    let t = text.as_bytes();
    if !t.len().is_multiple_of(2) {
        return None;
    }
    t.chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
        .collect()
}

impl ModData {
    pub fn read(path: &Path) -> Self {
        let mut out = Self::default();
        let Some(v) = std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        else {
            return out;
        };
        for (slot, mods) in v
            .get("slots")
            .and_then(|s| s.as_object())
            .into_iter()
            .flatten()
        {
            let (Ok(slot), Some(mods)) = (slot.parse::<usize>(), mods.as_object()) else {
                continue;
            };
            let bytes: ModBytes = mods
                .iter()
                .filter_map(|(id, text)| Some((id.clone(), unhex(text.as_str()?)?)))
                .filter(|(_, b)| !b.is_empty() && b.len() <= code_mods::save_data::LIMIT)
                .collect();
            if !bytes.is_empty() {
                out.slots.insert(slot, bytes);
            }
        }
        out
    }

    pub fn write(&self, path: &Path) -> std::io::Result<()> {
        let slots: serde_json::Map<String, serde_json::Value> = self
            .slots
            .iter()
            .map(|(slot, mods)| {
                let mods: serde_json::Map<String, serde_json::Value> = mods
                    .iter()
                    .map(|(id, bytes)| (id.clone(), serde_json::Value::String(hex(bytes))))
                    .collect();
                (slot.to_string(), serde_json::Value::Object(mods))
            })
            .collect();
        let text = serde_json::to_vec(&serde_json::json!({ "slots": slots }))?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        write_atomic(path, &text)
    }

    /// The store of the game in progress kept as `slot`'s (none left:
    /// the slot's entry goes). True when the slot's data changed.
    fn keep(&mut self, slot: usize, now: ModBytes) -> bool {
        if now.is_empty() {
            self.slots.remove(&slot).is_some()
        } else {
            self.slots.insert(slot, now.clone()) != Some(now)
        }
    }
}

/// A room of the game to stand in when nothing else is known: Twilight
/// Town's start.
pub fn safe_place() -> (u8, u8, u8) {
    let (area, entrance) = crate::launcher::field_start("tt").unwrap_or((2, 0));
    (data::worlds::LIKE, area, entrance)
}

/// The image as a slot keeps it, and its made place when Sora stands in a
/// made world: the image then holds the world's way back (a room of the
/// game one of its exits leads to, else Twilight Town's start).
pub fn image_for_slot(data: &SaveData) -> (SaveData, Option<MadePlace>) {
    let world = data.u8_at(slots::field::WORLD);
    let Some(made) = data::worlds::made(world) else {
        return (data.clone(), None);
    };
    let place = MadePlace {
        world: made.id,
        area: data.u8_at(slots::field::AREA),
        entrance: data.u8_at(slots::field::ENTRANCE),
    };
    let (w, a, e) = made.back.unwrap_or_else(safe_place);
    let mut image = data.clone();
    image.set_u8(slots::field::WORLD, w);
    image.set_u8(slots::field::AREA, a);
    image.set_u8(slots::field::ENTRANCE, e);
    image.seal();
    (image, Some(place))
}

/// A slot's image as the running game reads it: in its made world, by the
/// number the world has in this run, when the world is on the list.
pub fn image_from_slot(mut image: SaveData, place: Option<&MadePlace>) -> SaveData {
    if let Some(place) = place
        && let Some(world) =
            data::worlds::index(&place.world).filter(|w| !data::worlds::of_game(*w))
    {
        image.set_u8(slots::field::WORLD, world);
        image.set_u8(slots::field::AREA, place.area);
        image.set_u8(slots::field::ENTRANCE, place.entrance);
        image.seal();
    }
    image
}

/// Bumped whenever saves are added to the folder from outside the menu
/// (a file dropped on the window, `crate::save_import`): an open backend
/// reads the folder again before its menu next opens (`refresh`).
static FOLDER_CHANGES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Marks the save folder as changed from outside the menu.
pub fn note_folder_changed() {
    FOLDER_CHANGES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

/// The rewrite's save folder: the data folder's `saves`, or `SAVE_DIR`.
pub fn save_folder() -> PathBuf {
    saves_dir(&crate::launcher::data_dir())
}

/// The save container the rewrite kept before its saves were one file
/// per slot: read once, its slots written as `KH2RW_NN` files, then
/// renamed with `.migrated` so it stays as a copy.
const LEGACY_CONTAINER: &str = save::store::FILE_NAME;
/// Written once the original game's saves were taken into a folder that
/// had none, so slots deleted later do not come back.
const STEAM_TAKEN: &str = "steam-saves-taken.txt";

/// The slots in the folder's `KH2RW_NN` files, as a container in memory
/// (the menu's model; it is never written as a file).
fn read_slot_files(dir: &Path) -> Container {
    use save::slot_files;
    let mut c = Container::empty(&save::cipher::key_from_steam_id(0));
    for slot in 0..slots::SLOT_COUNT {
        let path = dir.join(slot_files::file_name(slot));
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let modified = std::fs::metadata(&path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs() as i64);
        let name = save::slot_name(slot);
        let stored = match slot_files::read_file(&bytes) {
            Ok((data, _)) => c.write(&name, data.bytes(), modified),
            // Shown as damaged, as the original shows a corrupt slot.
            Err(_) if bytes.len() == save::container::SLOT_BYTES => {
                c.write(&name, &bytes, modified)
            }
            Err(e) => {
                eprintln!("{} is no save: {e}", path.display());
                continue;
            }
        };
        if let Err(e) = stored {
            eprintln!("{}: {e}", path.display());
        }
    }
    c
}

/// Whether the folder holds any `KH2RW_NN` file.
fn has_slot_files(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|entries| {
        entries.filter_map(Result::ok).any(|e| {
            e.file_name()
                .to_str()
                .and_then(save::slot_files::slot_of)
                .is_some()
        })
    })
}

/// Gives `path` the modification time `secs` (`time_t`), so a slot taken
/// from another file keeps the time it was saved: the Load list opens on
/// the newest save.
pub fn set_file_time(path: &Path, secs: i64) {
    let Ok(secs) = u64::try_from(secs) else {
        return;
    };
    if secs == 0 {
        return;
    }
    let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs);
    if let Err(e) = std::fs::File::options()
        .write(true)
        .open(path)
        .and_then(|f| f.set_modified(time))
    {
        eprintln!("{}: the save's time was not kept: {e}", path.display());
    }
}

/// Writes the named slots of a container file as `KH2RW_NN` files, leaving
/// a slot that already has its file alone. The slots written.
fn take_container_slots(dir: &Path, png: &[u8]) -> Result<Vec<usize>, String> {
    use save::slot_files;
    let (found, _) = slot_files::read_container(png).map_err(|e| e.to_string())?;
    let mut written = Vec::new();
    for s in found
        .iter()
        .filter(|s| s.origin == slot_files::Origin::Named)
    {
        let path = dir.join(slot_files::file_name(s.slot));
        if path.exists() {
            continue;
        }
        write_atomic(&path, s.data.bytes()).map_err(|e| format!("{}: {e}", path.display()))?;
        set_file_time(&path, s.modified);
        written.push(s.slot);
    }
    Ok(written)
}

/// Before the folder is read: the old single container's slots become
/// `KH2RW_NN` files (once; the container is kept, renamed), and a folder
/// with no saves at all takes the original game's saves of the Steam
/// account that played last (read, never written; once).
fn prepare_folder(dir: &Path, original: Option<&Path>) {
    let legacy = dir.join(LEGACY_CONTAINER);
    if legacy.is_file() {
        match std::fs::read(&legacy)
            .map_err(|e| e.to_string())
            .and_then(|png| take_container_slots(dir, &png))
        {
            Ok(written) => {
                eprintln!(
                    "Saves moved from {} to KH2RW_NN files: {}",
                    legacy.display(),
                    slot_numbers(&written)
                );
                let mut kept = legacy.clone().into_os_string();
                kept.push(".migrated");
                if let Err(e) = std::fs::rename(&legacy, &kept) {
                    eprintln!("{} could not be renamed: {e}", legacy.display());
                }
            }
            Err(e) => eprintln!("{}: the old saves could not be read: {e}", legacy.display()),
        }
    }
    let taken = dir.join(STEAM_TAKEN);
    if let Some(original) = original.filter(|p| p.is_file())
        && !has_slot_files(dir)
        && !taken.exists()
    {
        match std::fs::read(original)
            .map_err(|e| e.to_string())
            .and_then(|png| take_container_slots(dir, &png))
        {
            Ok(written) => {
                eprintln!(
                    "The original game's saves in {} became KH2RW_NN files: {}",
                    original.display(),
                    slot_numbers(&written)
                );
                let _ = std::fs::write(&taken, original.to_string_lossy().as_bytes());
            }
            Err(e) => eprintln!("{}: {e}", original.display()),
        }
    }
}

/// Slot numbers as the menu shows them: "01, 05, 12" (or "none").
pub fn slot_numbers(slots: &[usize]) -> String {
    if slots.is_empty() {
        return "none".into();
    }
    slots
        .iter()
        .map(|s| format!("{:02}", s + 1))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Readies the save folder `dir` before anything reads or adds slots: the
/// old single container moved to `KH2RW_NN` files, and the original game's
/// saves taken into a folder with none (`prepare_folder`). An import calls
/// it first, so a slot the old container held is a file (and is kept as a
/// backup) before a dropped save takes its number.
pub fn prepare_save_folder(dir: &Path) {
    let original = test_save_dir().is_none().then(original_container).flatten();
    prepare_folder(dir, original.as_deref());
}

/// The original game's save container of the Steam account that has one
/// (the first by id), if there is one.
fn original_container() -> Option<PathBuf> {
    let folder = store::original_folder(&crate::launcher::install::game_documents())?;
    store::steam_ids(&folder)
        .first()
        .map(|id| folder.join(id.to_string()).join(store::FILE_NAME))
}

/// The save files the menu works on: one `KH2RW_NN` file per slot in the
/// save folder (`save::slot_files`), written after each change.
pub struct FileBackend {
    /// The slots as the menu reads them (in memory only).
    container: Container,
    /// The folder of `KH2RW_NN` files; none: kept in memory only.
    dir: Option<PathBuf>,
    /// `FOLDER_CHANGES` when the folder was last read.
    read_at: u64,
    /// What Save writes: the host's picture of the running game.
    snapshot: Option<SaveData>,
    /// The saves made in made worlds, and their file (none: kept in
    /// memory with the container).
    made: MadePlaces,
    made_file: Option<PathBuf>,
    /// The code mods' own data of each save, and its file (none: kept in
    /// memory with the container).
    mod_data: ModData,
    mod_data_file: Option<PathBuf>,
}

impl FileBackend {
    /// A container kept in memory only (unattended runs use generated data).
    pub fn in_memory(container: Container) -> Self {
        Self {
            container,
            dir: None,
            read_at: 0,
            snapshot: None,
            made: MadePlaces::default(),
            made_file: None,
            mod_data: ModData::default(),
            mod_data_file: None,
        }
    }

    /// A save container file of any account, read without its Steam id and
    /// kept in memory (unattended checks with a supplied file).
    pub fn from_test_file(path: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        let png = std::fs::read(path)?;
        Ok(Self::in_memory(Container::open_any(&png)?))
    }

    /// The rewrite's own saves: the `KH2RW_NN` files of the data folder's
    /// `saves` (or `SAVE_DIR`'s, where an old container a test put there is
    /// taken in the same way). A folder with no saves yet starts from the
    /// original game's file of the same Steam account (read, never
    /// written).
    pub fn open(data_dir: &Path, _root: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        let dir = test_save_dir().unwrap_or_else(|| data_dir.join("saves"));
        prepare_save_folder(&dir);
        let made_file = dir.join(MADE_PLACES_FILE);
        let mod_data_file = dir.join(MOD_DATA_FILE);
        Ok(Self {
            mod_data: ModData::read(&mod_data_file),
            mod_data_file: Some(mod_data_file),
            container: read_slot_files(&dir),
            dir: Some(dir),
            read_at: FOLDER_CHANGES.load(std::sync::atomic::Ordering::Relaxed),
            snapshot: None,
            made: MadePlaces::read(&made_file),
            made_file: Some(made_file),
        })
    }

    /// Reads the folder again when saves were added to it from outside
    /// the menu since it was last read (`note_folder_changed`). Called as
    /// a menu opens.
    pub fn refresh(&mut self) {
        let now = FOLDER_CHANGES.load(std::sync::atomic::Ordering::Relaxed);
        if now == self.read_at {
            return;
        }
        self.read_at = now;
        if let Some(dir) = &self.dir {
            self.container = read_slot_files(dir);
        }
    }

    /// The state the next Save writes (the host captures it when the menu
    /// opens).
    pub fn set_snapshot(&mut self, data: SaveData) {
        self.snapshot = Some(data);
    }

    /// Writes `slot`'s file as the container now holds it (none: removed).
    fn persist(&self, slot: usize) -> bool {
        let Some(dir) = &self.dir else {
            return true;
        };
        let path = dir.join(save::slot_files::file_name(slot));
        let result = match self.container.read(&save::slot_name(slot)) {
            Some((_, bytes)) => write_atomic(&path, bytes),
            None => match std::fs::remove_file(&path) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                other => other,
            },
        };
        result
            .inspect_err(|e| eprintln!("{}: {e}", path.display()))
            .is_ok()
    }

    fn persist_made(&self) -> bool {
        self.made_file
            .as_ref()
            .is_none_or(|f| self.made.write(f).is_ok())
    }

    fn persist_mod_data(&self) -> bool {
        self.mod_data_file.as_ref().is_none_or(|f| {
            self.mod_data
                .write(f)
                .inspect_err(|e| eprintln!("{}: {e}", f.display()))
                .is_ok()
        })
    }
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

impl Backend for FileBackend {
    fn slots(&self) -> Vec<Slot> {
        // (A save made in a made world holds the world's way back: its
        // card shows the made room, when the world is there in this run.)
        let mut list = slots::list(&self.container);
        for (slot, place) in &self.made.slots {
            if let Some(Slot::Valid { summary, .. }) = list.get_mut(*slot)
                && let Some(world) =
                    data::worlds::index(&place.world).filter(|w| data::worlds::is_made(*w))
            {
                summary.world = world;
                summary.area = place.area;
            }
        }
        list
    }

    fn load(&mut self, slot: usize) -> Option<SaveData> {
        let image = slots::load(&self.container, slot)?;
        // The made worlds' story flags the save holds, in place of those
        // set now (a container kept in memory leaves the running game's).
        if self.made_file.is_some() {
            data::made_story::restore(
                self.made
                    .flags
                    .get(&slot)
                    .unwrap_or(&serde_json::Value::Null),
            );
            keep_made_flags();
        }
        // The code mods' own data the save holds, in place of the game in
        // progress's (host API 1.15); every mod is told a save was loaded.
        code_mods::save_data::replace(self.mod_data.slots.get(&slot).cloned().unwrap_or_default());
        crate::mods::code::tell_all(code_mods::frame::event::SAVE_LOADED, slot as i32, 0, 0);
        Some(image_from_slot(image, self.made.slots.get(&slot)))
    }

    fn save(&mut self, slot: usize, data: &SaveData) -> bool {
        let (image, place) = image_for_slot(data);
        if slots::store(&mut self.container, slot, &image, now()).is_err() {
            return false;
        }
        let mut changed = match place {
            Some(place) => self.made.slots.insert(slot, place.clone()) != Some(place),
            None => self.made.slots.remove(&slot).is_some(),
        };
        // The made worlds' story flags set now go with the save.
        let flags = data::made_story::state();
        changed |= if flags.as_object().is_some_and(|o| !o.is_empty()) {
            self.made.flags.insert(slot, flags.clone()) != Some(flags)
        } else {
            self.made.flags.remove(&slot).is_some()
        };
        // The code mods' own data goes with the save too.
        let mods = self.mod_data.keep(slot, code_mods::save_data::all());
        self.persist(slot)
            && (!changed || self.persist_made())
            && (!mods || self.persist_mod_data())
    }

    fn delete(&mut self, slot: usize) -> bool {
        slots::delete(&mut self.container, slot);
        let changed =
            self.made.slots.remove(&slot).is_some() | self.made.flags.remove(&slot).is_some();
        let mods = self.mod_data.slots.remove(&slot).is_some();
        self.persist(slot)
            && (!changed || self.persist_made())
            && (!mods || self.persist_mod_data())
    }

    fn capture(&mut self) -> SaveData {
        self.snapshot.clone().unwrap_or_else(SaveData::blank)
    }
}

/// Generated saves for unattended runs: a few worlds, levels and
/// backgrounds, one damaged file.
pub fn synthetic_container() -> Container {
    use save::slots::field;
    let mut c = Container::empty(&save::cipher::key_from_steam_id(1));
    /// slot, world, area, level, frames, munny, difficulty, background.
    type Row = (usize, u8, u8, u8, u32, u32, u32, u8);
    let rows: [Row; 6] = [
        (0, 2, 8, 12, 216_000 * 3 + 3600 * 25, 12_345, 1, 0),
        (1, 4, 3, 40, 216_000 * 21, 880_000, 2, 3),
        (2, 6, 1, 55, 216_000 * 40 + 3600 * 5, 999_999, 3, 5),
        (4, 14, 2, 25, 216_000 * 9, 5_000, 0, 6),
        (5, 18, 4, 99, 216_000 * 98 + 3600 * 59, 0, 1, 7),
        (8, 15, 0, 7, 3600 * 3, 120, 1, 2),
    ];
    for (slot, world, area, level, frames, munny, difficulty, background) in rows {
        let mut d = SaveData::blank();
        d.set_u8(field::WORLD, world);
        d.set_u8(field::AREA, area);
        d.set_u8(field::PARTY + field::RECORD_LEVEL, level);
        d.set_u32(field::PLAY_FRAMES, frames);
        d.set_u32(field::MUNNY, munny);
        d.set_u32(field::DIFFICULTY, difficulty);
        d.set_u8(field::BACKGROUND, background);
        d.seal();
        let _ = slots::store(&mut c, slot, &d, 1_700_000_000 + slot as i64 * 1000);
    }
    let mut broken = SaveData::blank();
    broken.set_u32(field::MUNNY, 7);
    let _ = c.write(&save::slot_name(3), broken.bytes(), 1_700_000_500);
    c
}

/// The art, texts and backend of one open file menu.
pub struct Files {
    pub menu: Menu2ld,
    layout_index: usize,
    other_layout: Option<data::menu_layout::Layout>,
    pub sheets: Vec<usize>,
    pub texts: Texts,
    pub backend: FileBackend,
    pub ui: Option<file_menu::FileMenu>,
    pub last_slot: Option<usize>,
    /// The made worlds' own card icons among `sheets` (after the menu's).
    pub made_icons: Vec<file_menu::MadeIcon>,
}

impl Files {
    /// Both save.2ld layouts use the same pictures. Keep the other layout
    /// across visits without replacing the backend, snapshot or last slot.
    pub fn select_point_layout(
        &mut self,
        source: &ProbeSource,
        world_point: bool,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let wanted = usize::from(world_point);
        if wanted == self.layout_index {
            return Ok(());
        }
        let layout = match self.other_layout.take() {
            Some(layout) => layout,
            None => {
                let archive = Library::open(source)?.read("menu/us/save.2ld")?;
                let table = data::bar::read_bar(&archive)?;
                let e = table
                    .entries
                    .iter()
                    .filter(|e| e.entry_type == menu_screen::LAYD)
                    .nth(wanted)
                    .ok_or("save point layout absent")?;
                let bytes = archive
                    .get(e.offset as usize..)
                    .and_then(|b| b.get(..e.size as usize))
                    .ok_or("invalid save point layout")?;
                data::menu_layout::read_layd(bytes)?
            }
        };
        self.other_layout = Some(std::mem::replace(&mut self.menu.layout, layout));
        self.layout_index = wanted;
        Ok(())
    }

    /// The made worlds' own card icons (`data::worlds::Own`), each ready to
    /// be a sheet after the menu's own: the world, where the icon it stands
    /// for lies on the menu's icon sheet, the picture at that icon's size
    /// and how many of its pixels one of the sheet's is. Asked before the
    /// menu's pictures are taken for their sheets.
    pub fn made_icon_pictures(&self) -> Vec<(u8, [i32; 2], data::worlds::Picture, f32)> {
        // (The icons are the menu's image 2.)
        let scale = self
            .menu
            .texture_for(2, 2)
            .map_or(1, |(_, scale)| (scale.round() as u32).clamp(1, 8));
        data::worlds::all_made()
            .into_iter()
            .filter_map(|made| {
                let own = made.own.save.as_ref()?;
                let [left, top, right, bottom] =
                    file_menu::icon_rect(&self.menu.layout, made.index)?;
                let size = [
                    u32::try_from(right - left).ok()? * scale,
                    u32::try_from(bottom - top).ok()? * scale,
                ];
                Some((made.index, [left, top], own.framed(size)?, scale as f32))
            })
            .collect()
    }

    /// Loads `menu/us/save.2ld`, the menu texts and the place names.
    pub fn load(
        source: &ProbeSource,
        sys: (&str, usize, [u8; 16]),
        backend: FileBackend,
        layout: usize,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let mut library = Library::open(source)?;
        let found = library
            .find("menu/us/save.2ld")
            .ok_or("menu/us/save.2ld is not installed")?;
        let menu =
            menu_screen::load_layout(source, found.index, found.ordinal, found.name_hash, layout)?;
        let ids = file_menu::message_ids();
        let loaded = hud::load_messages_optional(source, sys.0, sys.1, sys.2, &ids)?;
        let mut texts = Texts::default();
        for (id, m) in ids.iter().zip(loaded) {
            if let Some(m) = m {
                texts.messages.insert(id & 0x7fff, m);
            }
        }
        let place = library.read("msg/us/place.bin")?;
        let table = data::bar::read_bar(&place)?;
        let mut keys = Vec::new();
        let mut place_ids = Vec::new();
        for (world, code) in data::worlds::codes().iter().enumerate() {
            let Some(e) = table
                .entries
                .iter()
                .find(|e| e.entry_type == 2 && e.name_bytes[..2] == *code.as_bytes())
            else {
                continue;
            };
            let rows = &place[e.offset as usize..e.offset as usize + e.size as usize];
            for (area, r) in rows.as_chunks::<4>().0.iter().enumerate() {
                keys.push((world as u8, area as u8));
                place_ids.push(u16::from_le_bytes([r[0], r[1]]) as u32);
            }
        }
        place_ids.push(0x82b8);
        let loaded = hud::load_messages_optional(source, sys.0, sys.1, sys.2, &place_ids)?;
        for (&key, t) in keys.iter().zip(&loaded) {
            if let Some(t) = t {
                texts.places.insert(key, t.clone());
            }
        }
        texts.unknown_place = loaded.last().cloned().flatten().unwrap_or_default();
        Ok(Self {
            menu,
            layout_index: layout,
            other_layout: None,
            sheets: Vec::new(),
            texts,
            backend,
            ui: None,
            last_slot: None,
            made_icons: Vec::new(),
        })
    }
}

/// The presses a file menu reads from one frame's logical pad bits (pad
/// mode 7, as on the title): up and down repeat, the rest are presses.
pub fn inputs(pressed: u64, repeat: u64) -> Vec<Input> {
    let mut out = Vec::new();
    if repeat & 0x10 != 0 {
        out.push(Input::Up);
    }
    if repeat & 0x20 != 0 {
        out.push(Input::Down);
    }
    for (bit, input) in [
        (0x40, Input::Left),
        (0x80, Input::Right),
        (0x8000, Input::PageUp),
        (0x4000, Input::PageDown),
        (0x4, Input::Decide),
        (0x8, Input::Back),
        (0x1000, Input::Delete),
        // Square: the Load list's "Import save" [rewrite design].
        (0x800, Input::Import),
    ] {
        if pressed & bit != 0 {
            out.push(input);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use slots::field::{AREA, ENTRANCE, WORLD};

    fn place(d: &SaveData) -> (u8, u8, u8) {
        (d.u8_at(WORLD), d.u8_at(AREA), d.u8_at(ENTRANCE))
    }

    /// A save made in a made world keeps a room of the game in the save
    /// itself and finds the world again by its own name; a save in a room
    /// of the game is written and read as it always was.
    #[test]
    fn a_save_in_a_made_world_keeps_a_game_room() {
        let world = data::worlds::register("save_test_world", "Save Test").unwrap();
        data::worlds::set(world, |m| m.back = Some((4, 10, 2)));
        let key = save::cipher::key_from_steam_id(1);
        let mut backend = FileBackend::in_memory(Container::empty(&key));

        // A room of the game: the same bytes in and out, no made place.
        let mut image = SaveData::blank();
        image.set_u8(WORLD, 2);
        image.set_u8(AREA, 5);
        image.set_u8(ENTRANCE, 1);
        image.seal();
        assert!(backend.save(0, &image));
        assert_eq!(backend.load(0).unwrap().bytes(), image.bytes());
        assert!(backend.made.slots.is_empty());

        // A room of the made world.
        image.set_u8(WORLD, world);
        image.set_u8(AREA, 3);
        image.set_u8(ENTRANCE, 7);
        image.seal();
        assert!(backend.save(1, &image));
        // In the container: the way back, a valid image of the game's.
        let kept = slots::load(&backend.container, 1).unwrap();
        assert_eq!(place(&kept), (4, 10, 2));
        assert_eq!(
            backend.made.slots.get(&1),
            Some(&MadePlace {
                world: "save_test_world".into(),
                area: 3,
                entrance: 7
            })
        );
        // Loaded with the world there: in the world.
        assert_eq!(backend.load(1).unwrap().bytes(), image.bytes());
        // Loaded without it (its name is not on the list): the room of the game.
        let gone = MadePlace {
            world: "not_there".into(),
            area: 3,
            entrance: 7,
        };
        assert_eq!(
            place(&image_from_slot(kept.clone(), Some(&gone))),
            (4, 10, 2)
        );

        // The made places' file reads back as written.
        let file =
            std::env::temp_dir().join(format!("kh2rw-made-places-{}.json", std::process::id()));
        backend.made.write(&file).unwrap();
        assert_eq!(MadePlaces::read(&file), backend.made);
        let _ = std::fs::remove_file(&file);

        // Saving over the slot from a room of the game forgets the made place.
        image.set_u8(WORLD, 2);
        image.seal();
        assert!(backend.save(1, &image));
        assert!(backend.made.slots.is_empty());
    }

    /// A code mod's own data goes with the save made and comes back with
    /// the save loaded; a save made with none holds none, and the data's
    /// file reads back as written.
    #[test]
    fn a_save_keeps_each_mods_own_data() {
        let key = save::cipher::key_from_steam_id(1);
        let mut backend = FileBackend::in_memory(Container::empty(&key));
        let mut image = SaveData::blank();
        image.seal();
        code_mods::save_data::replace(Default::default());
        assert!(code_mods::save_data::write("save_test_mod", vec![1, 2, 3]));
        assert!(backend.save(0, &image));
        // The game goes on and the mod stores something else; slot 1 is
        // saved with nothing stored.
        code_mods::save_data::replace(Default::default());
        assert!(backend.save(1, &image));
        assert!(code_mods::save_data::write("save_test_mod", vec![9]));
        // Loading brings each save's own back.
        assert!(backend.load(0).is_some());
        assert_eq!(
            code_mods::save_data::read("save_test_mod", 0, 16),
            [1, 2, 3]
        );
        assert!(backend.load(1).is_some());
        assert_eq!(code_mods::save_data::len("save_test_mod"), 0);

        let file = std::env::temp_dir().join(format!("kh2rw-mod-data-{}.json", std::process::id()));
        backend.mod_data.write(&file).unwrap();
        assert_eq!(ModData::read(&file), backend.mod_data);
        let _ = std::fs::remove_file(&file);

        // A deleted save's data goes with it.
        assert!(backend.delete(0));
        assert!(backend.mod_data.slots.is_empty());
    }
}
