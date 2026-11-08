//! The area's enemies read ahead (T432). The installed game shows an area's
//! enemies with no pause as they appear; the room read and decoded each one's
//! model, motions, script and tables on the frame it was made (0.25 s or more
//! an enemy, the wave's frames 0.3 to 1.6 s). What those reads give is kept
//! here for the bound source, and when an area is entered a worker reads the
//! fighters its spawn points name, so a spawn takes what is ready (and waits
//! for the worker if it is still reading). The bytes and decodes are the same
//! as a read on the spot, so spawn ticks, places and behaviour do not change.
//! [Host] Only the area's own spawn records are read ahead and kept (with the
//! shared tables); anything else (a summoner's call, a made object, the debug
//! gallery's summons) reads as it is made, as before, so what is kept stays
//! one area's worth.
use super::{
    enemy_battle::{self, Clips},
    enemy_catalog::{Entry, Kind},
    enemy_combat::{EnemyBinding, EnemyCombat, ObjectMeshes},
};
use data::{objentry::ObjectEntry, path_lookup::Library, probe_source::ProbeSource};
use player::combat::Difficulty;
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
    thread::JoinHandle,
};

/// An enemy's identity in the source (objentry id, model, motion set).
type KindKey = (u32, String, String);

fn kind_key(entry: &Entry) -> KindKey {
    (
        entry.object_id,
        entry.model_name.clone(),
        entry.animation_name.clone(),
    )
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct CombatKey {
    object: u32,
    enmp_id: u16,
    prize_id: Option<u16>,
    level: u16,
    difficulty: u8,
}

/// The tables every fighter reads.
const SHARED: [&str; 3] = ["00objentry.bin", "00battle.bin", "03system.bin"];

#[derive(Default)]
struct Store {
    /// The source these were read from (its address); another clears them.
    source: usize,
    /// The objentry ids and models of the area's fighters: only theirs are
    /// kept.
    wanted: HashSet<u32>,
    models: HashSet<String>,
    files: HashMap<String, Option<Arc<Vec<u8>>>>,
    objects: Option<Arc<Vec<ObjectEntry>>>,
    kinds: HashMap<KindKey, Arc<Kind>>,
    clips: HashMap<KindKey, Arc<Clips>>,
    combat: HashMap<CombatKey, EnemyCombat>,
    meshes: HashMap<String, Option<Arc<ObjectMeshes>>>,
    target: Option<player::targeting::Params>,
    fx: Option<Arc<Mutex<enemy_battle::FxStore>>>,
}

impl Store {
    fn keeps_file(&self, name: &str) -> bool {
        SHARED.contains(&name)
            || name
                .strip_prefix("obj/")
                .and_then(|n| n.split_once('.'))
                .is_some_and(|(model, _)| self.models.contains(model))
    }
}

static STORE: Mutex<Option<Store>> = Mutex::new(None);
static WORKER: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);

/// The store for `source` (cleared when the source is another one).
fn with<T>(source: &ProbeSource, f: impl FnOnce(&mut Store) -> T) -> T {
    let mut guard = STORE.lock().unwrap_or_else(|e| e.into_inner());
    let id = source as *const ProbeSource as usize;
    let store = guard.get_or_insert_with(Store::default);
    if store.source != id {
        *store = Store {
            source: id,
            ..Store::default()
        };
    }
    f(store)
}

/// A file's original bytes; `None` when no package holds it.
pub fn file(source: &ProbeSource, name: &str) -> Result<Option<Arc<Vec<u8>>>, String> {
    if let Some(found) = with(source, |s| s.files.get(name).cloned()) {
        return Ok(found);
    }
    let mut library = Library::open(source).map_err(|e| e.to_string())?;
    let bytes = match library.find(name) {
        Some(found) => Some(Arc::new(
            library.read_found(&found).map_err(|e| e.to_string())?,
        )),
        None => None,
    };
    with(source, |s| {
        if s.keeps_file(name) {
            s.files.insert(name.to_owned(), bytes.clone());
        }
    });
    Ok(bytes)
}

/// `file` for a file that must be there.
pub fn read(source: &ProbeSource, name: &str) -> Result<Arc<Vec<u8>>, String> {
    file(source, name)?.ok_or_else(|| format!("{name} is not in the installed packages"))
}

/// 00objentry.bin's records.
pub fn objects(source: &ProbeSource) -> Result<Arc<Vec<ObjectEntry>>, String> {
    if let Some(o) = with(source, |s| s.objects.clone()) {
        return Ok(o);
    }
    let objects = Arc::new(
        data::objentry::read(&read(source, "00objentry.bin")?).map_err(|e| e.to_string())?,
    );
    with(source, |s| s.objects = Some(objects.clone()));
    Ok(objects)
}

/// An entry's model and motion set, read once.
pub fn kind(source: &ProbeSource, entry: &Entry) -> Result<Arc<Kind>, String> {
    let key = kind_key(entry);
    if let Some(k) = with(source, |s| s.kinds.get(&key).cloned()) {
        return Ok(k);
    }
    let kind =
        Arc::new(super::enemy_catalog::load_entry_kind(source, entry).map_err(|e| e.to_string())?);
    with(source, |s| {
        if s.wanted.contains(&key.0) {
            s.kinds.insert(key, kind.clone());
        }
    });
    Ok(kind)
}

/// `EnemyCombat::load`, read once for each sheet binding.
pub fn combat(
    source: &ProbeSource,
    entry: &Entry,
    kind: &Kind,
    binding: EnemyBinding,
    level: u16,
    difficulty: Difficulty,
) -> Result<EnemyCombat, String> {
    let key = CombatKey {
        object: entry.object_id,
        enmp_id: binding.enmp_id,
        prize_id: binding.prize_id,
        level,
        difficulty: difficulty as u8,
    };
    if let Some(c) = with(source, |s| s.combat.get(&key).cloned()) {
        return Ok(c);
    }
    let c = EnemyCombat::load(source, entry, kind, binding, level, difficulty)?;
    with(source, |s| {
        if s.wanted.contains(&key.object) {
            s.combat.insert(key, c.clone());
        }
    });
    Ok(c)
}

/// An entry's clips. Their attack windows read only the ATKP table, which is
/// the same whichever sheet `combat` was read with.
pub fn clips(
    source: &ProbeSource,
    entry: &Entry,
    kind: &Kind,
    combat: &EnemyCombat,
) -> Result<Arc<Clips>, String> {
    let key = kind_key(entry);
    if let Some(c) = with(source, |s| s.clips.get(&key).cloned()) {
        return Ok(c);
    }
    let clips = Arc::new(enemy_battle::build_clips(kind, |m| combat.windows(m))?);
    with(source, |s| {
        if s.wanted.contains(&key.0) {
            s.clips.insert(key, clips.clone());
        }
    });
    Ok(clips)
}

/// A model's own collision meshes (`object_meshes`), read once.
pub fn meshes(source: &ProbeSource, model: &str, flags: u16) -> Option<Arc<ObjectMeshes>> {
    let key = format!("{model}/{flags}");
    if let Some(m) = with(source, |s| s.meshes.get(&key).cloned()) {
        return m;
    }
    let archive = file(source, &format!("obj/{model}.a.us")).ok().flatten();
    let m = archive
        .and_then(|a| super::enemy_combat::object_meshes(&a, flags))
        .map(Arc::new);
    with(source, |s| {
        if s.models.contains(model) {
            s.meshes.insert(key, m.clone());
        }
    });
    m
}

/// Sora's PLYR targeting record (`enemy_battle::target_params`), read once.
pub fn target_params(source: &ProbeSource) -> Result<player::targeting::Params, String> {
    if let Some(p) = with(source, |s| s.target) {
        return Ok(p);
    }
    let p = enemy_battle::target_params(source)?;
    with(source, |s| s.target = Some(p));
    Ok(p)
}

/// The object effects every script brain of this source shares (it keeps the
/// area's fighters' PAX; each brain keeps the others it loads).
pub fn fx(source: &ProbeSource) -> Option<Arc<Mutex<enemy_battle::FxStore>>> {
    if let Some(f) = with(source, |s| s.fx.clone()) {
        return Some(f);
    }
    let f = Arc::new(Mutex::new(enemy_battle::FxStore::open(source)?));
    with(source, |s| s.fx = Some(f.clone()));
    Some(f)
}

/// What the room can fight, for reading an area's fighters ahead: each
/// objentry id the room places with its catalog entry.
struct Roster {
    source: Arc<ProbeSource>,
    fighters: Arc<HashMap<u32, Entry>>,
    level: u16,
    difficulty: Difficulty,
}

static ROSTER: Mutex<Option<Roster>> = Mutex::new(None);
/// The area (world, area) whose fighters were last read or sent to be.
static PREPARED: Mutex<Option<(u8, u8)>> = Mutex::new(None);

/// The room's fighters (built once for a source) and its battle level.
pub fn register(
    source: &Arc<ProbeSource>,
    fighters: impl FnOnce() -> HashMap<u32, Entry>,
    level: u16,
    difficulty: Difficulty,
) {
    let mut roster = ROSTER.lock().unwrap_or_else(|e| e.into_inner());
    match roster.as_mut() {
        Some(r) if Arc::ptr_eq(&r.source, source) => {
            r.level = level;
            r.difficulty = difficulty;
        }
        _ => {
            *roster = Some(Roster {
                source: source.clone(),
                fighters: Arc::new(fighters()),
                level,
                difficulty,
            });
        }
    }
}

/// The fighters `area`'s spawn points name, with the source and level.
fn fighters_of(area: &::area::Area) -> Option<(Arc<ProbeSource>, Vec<Entry>, u16, Difficulty)> {
    let roster = ROSTER.lock().unwrap_or_else(|e| e.into_inner());
    let r = roster.as_ref()?;
    let mut ids: Vec<u32> = area
        .objects
        .iter()
        .flat_map(|o| &o.point.entities)
        .map(|e| e.object)
        // A crowd's members turn into real enemies of their own kinds.
        .flat_map(|id| std::iter::once(id).chain(crate::crowds::enemies_of(id)))
        .filter(|id| r.fighters.contains_key(id))
        .collect();
    ids.sort_unstable();
    ids.dedup();
    let entries = ids.iter().map(|id| r.fighters[id].clone()).collect();
    Some((r.source.clone(), entries, r.level, r.difficulty))
}

/// Starts reading `area`'s fighters on a worker, unless they were read for
/// it already (an area load's worker, `area_loaded`). False until the room's
/// fighters are registered.
pub fn prepare(place: (u8, u8), area: &::area::Area) -> bool {
    if *PREPARED.lock().unwrap_or_else(|e| e.into_inner()) == Some(place) {
        return true;
    }
    let Some((source, entries, level, difficulty)) = fighters_of(area) else {
        return false;
    };
    wait();
    *PREPARED.lock().unwrap_or_else(|e| e.into_inner()) = Some(place);
    begin(&source, &entries);
    let worker = std::thread::Builder::new()
        .name("enemy read-ahead".into())
        .spawn(move || read_all(&source, &entries, level, difficulty));
    if let Ok(worker) = worker {
        *WORKER.lock().unwrap_or_else(|e| e.into_inner()) = Some(worker);
    }
    true
}

/// An area load's worker has decoded the next area: its fighters are read
/// there too, while the screen is black (the installed game loads an
/// area's enemies with it).
pub fn area_loaded(place: (u8, u8), area: &::area::Area) {
    let Some((source, entries, level, difficulty)) = fighters_of(area) else {
        return;
    };
    wait();
    begin(&source, &entries);
    read_all(&source, &entries, level, difficulty);
    *PREPARED.lock().unwrap_or_else(|e| e.into_inner()) = Some(place);
}

/// What was read for the last area goes (its actors go with it); what is
/// kept from now is `entries`'.
fn begin(source: &ProbeSource, entries: &[Entry]) {
    let wanted: HashSet<u32> = entries.iter().map(|e| e.object_id).collect();
    let fx = with(source, |s| {
        s.wanted = wanted.clone();
        s.models = entries.iter().map(|e| e.model_name.clone()).collect();
        s.files.retain(|name, _| SHARED.contains(&name.as_str()));
        s.kinds.clear();
        s.clips.clear();
        s.combat.clear();
        s.meshes.clear();
        s.fx.clone()
    });
    if let Some(fx) = fx
        && let Ok(mut fx) = fx.lock()
    {
        fx.keep_only(wanted);
    }
}

/// Waits for the worker reading an area's enemies, if one is running.
pub fn wait() {
    let handle = WORKER.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(h) = handle {
        let _ = h.join();
    }
}

/// Reads what `entries` need to fight, one reader each (an area names a
/// handful of fighters).
fn read_all(source: &ProbeSource, entries: &[Entry], level: u16, difficulty: Difficulty) {
    let _ = target_params(source);
    let _ = objects(source);
    let fx = fx(source);
    std::thread::scope(|scope| {
        for entry in entries {
            let fx = &fx;
            scope.spawn(move || {
                let Ok(kind) = kind(source, entry) else {
                    return;
                };
                let binding = enemy_battle::first_binding(entry);
                if let Ok(c) = combat(source, entry, &kind, binding, level, difficulty) {
                    let _ = clips(source, entry, &kind, &c);
                }
                let _ = super::enemy_script::script_payload(source, &entry.model_name);
                if let Some(fx) = fx
                    && let Ok(mut fx) = fx.lock()
                {
                    fx.pax(entry.object_id);
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_shared_tables_and_the_areas_models_are_kept() {
        let s = Store {
            models: ["M_EX010".to_owned()].into_iter().collect(),
            ..Store::default()
        };
        assert!(s.keeps_file("00battle.bin"));
        assert!(s.keeps_file("obj/M_EX010.mdlx"));
        assert!(s.keeps_file("obj/M_EX010.a.us"));
        assert!(!s.keeps_file("obj/M_EX020.mdlx"));
        assert!(!s.keeps_file("obj/M_EX0100.mdlx"));
        assert!(!s.keeps_file("M_EX010.mdlx"));
    }
}
