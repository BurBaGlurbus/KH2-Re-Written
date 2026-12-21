//! Shift+R: the mods folder read again while the game runs, and what can
//! change live applied at once (docs/modding/README.md, "Reloading mods").
//! [rewrite design: the original has no mods]
//!
//! What is applied live:
//! - a mod's replacement files and edits of the game's files (`files/`, an
//!   OpenKH mod's assets, a `.kh2pcpatch`, the Creator Kit's text, maps
//!   and other table recipes): the file table is built again, so every
//!   later read takes the new bytes. In the field the room is entered again
//!   (its entrance 0) so its map, objects and sounds read them; what was
//!   read once and kept (Sora's and the party's models, the HUD, menus)
//!   shows the change after the next part change or a restart;
//! - mods turned on or off (on the Mods screen, or by `mods.json`), new
//!   mods dropped in and mods taken out, for the same parts;
//! - code mods: when any code mod's `mod.wasm`, `mod.json` or a file of
//!   its `assets/` folder changed, or one was turned on or off, the running
//!   ones end (`kh2_stop`) and every enabled one starts again in a new
//!   sandbox, its settings and its assets read again.
//!
//! What waits for a restart, said on screen and in the log: what the game
//! builds once as it starts from the Creator Kit (created attacks and
//! spells, new items and abilities, new enemies, item models, made
//! cutscenes and made rooms' enemies and story flags), and a code mod whose
//! files (`needs`) the game has not asked for yet. Their old state stays
//! until then. A mod whose `mod.json` can no longer be read is kept as it
//! was applied.
use super::{Entry, Mod, State};
use bevy::prelude::*;
use data::mod_files::Change;
use std::fmt::Write as _;
use std::hash::Hasher as _;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// What the game applied of one mod, as compared between two reads of the
/// mods folder. Only digests: the reads are kept apart in `Applied`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub id: String,
    pub name: String,
    pub on: bool,
    /// Its part of the file table: files, edits, kept-to-installed paths,
    /// optional parts turned on, and every file's size and time.
    pub table: u64,
    pub has_table: bool,
    /// What the game builds from it once as it starts.
    pub baked: u64,
    pub has_baked: bool,
    /// Its code mod: spec and module.
    pub code: Option<u64>,
    /// A file its code needs that was neither chosen nor skipped.
    pub needs_open: bool,
    /// Why its `mod.json` cannot be read now.
    pub broken: Option<String>,
}

/// What a reload does.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Plan {
    /// The file table is built again.
    pub table: bool,
    /// The code mods start again.
    pub code: bool,
    /// (mod name, what changed) applied now.
    pub applied: Vec<(String, String)>,
    /// (mod name, why) that waits for a restart.
    pub restart: Vec<(String, String)>,
    /// (mod name, what is wrong).
    pub problems: Vec<(String, String)>,
    /// Mods kept as they were applied (now unreadable), by id.
    pub held: Vec<String>,
    /// Code mods kept as they run (or off) until a restart, by id.
    pub code_held: Vec<String>,
}

const BAKED_NEW: &str = "its new moves, items, enemies or cutscenes are built as the game starts";
const BAKED_GONE: &str = "what it added (moves, items, enemies, cutscenes) stays until a restart";
const BAKED_CHANGED: &str =
    "its changed moves, items, enemies or cutscenes are built as the game starts";
const NEEDS: &str = "the game asks for the files its code needs as it starts";

/// Decides a reload: `start` as the game started (what it built once),
/// `current` as applied now, `new` as just read. Pure, for the test.
pub fn plan(start: &[Look], current: &[Look], new: &[Look]) -> Plan {
    let mut p = Plan::default();
    let find = |ls: &[Look], id: &str| ls.iter().position(|l| l.id == id);
    let mut ids: Vec<&str> = new.iter().map(|l| l.id.as_str()).collect();
    for l in current {
        if !ids.contains(&l.id.as_str()) {
            ids.push(&l.id);
        }
    }
    for id in ids {
        let cur = find(current, id)
            .map(|i| &current[i])
            .filter(|l| l.on && l.broken.is_none());
        let n = find(new, id).map(|i| &new[i]);
        if let Some(why) = n.and_then(|n| n.broken.as_ref()) {
            match cur {
                Some(c) => {
                    p.held.push(id.to_owned());
                    p.problems.push((
                        c.name.clone(),
                        format!("{why} (kept as it was until it reads again)"),
                    ));
                }
                None => p.problems.push((id.to_owned(), format!("left out: {why}"))),
            }
            continue;
        }
        let now = n.filter(|l| l.on);
        let name = now
            .or(cur)
            .or(n)
            .map_or_else(|| id.to_owned(), |l| l.name.clone());
        let mut said = |what: &str| p.applied.push((name.clone(), what.to_owned()));
        match (cur, now) {
            (None, Some(n)) if n.has_table => {
                p.table = true;
                said("its files are in");
            }
            (Some(c), None) if c.has_table => {
                p.table = true;
                said("its files are out");
            }
            (Some(c), Some(n)) if c.table != n.table || c.has_table != n.has_table => {
                p.table = true;
                said("its files changed");
            }
            _ => {}
        }
        let (was, is) = (cur.and_then(|c| c.code), now.and_then(|n| n.code));
        if was != is {
            if now.is_some_and(|n| n.code.is_some() && n.needs_open) {
                p.code_held.push(id.to_owned());
                p.restart.push((name.clone(), NEEDS.into()));
            } else {
                p.code = true;
                p.applied.push((
                    name.clone(),
                    match (was, is) {
                        (None, Some(_)) => "its code started",
                        (Some(_), None) => "its code stopped",
                        _ => "its code started again",
                    }
                    .into(),
                ));
            }
        }
        let started = find(start, id)
            .map(|i| &start[i])
            .filter(|s| s.on && s.has_baked && s.broken.is_none())
            .map(|s| s.baked);
        let building = now.filter(|n| n.has_baked).map(|n| n.baked);
        if started != building {
            p.restart.push((
                name,
                match (started, building) {
                    (None, Some(_)) => BAKED_NEW,
                    (Some(_), None) => BAKED_GONE,
                    _ => BAKED_CHANGED,
                }
                .into(),
            ));
        }
    }
    // The list order decides which mod keeps a file two replace.
    let order = |ls: &[Look]| -> Vec<String> {
        ls.iter()
            .filter(|l| l.on && l.has_table && l.broken.is_none() && !p.held.contains(&l.id))
            .map(|l| l.id.clone())
            .collect()
    };
    if !p.table && order(current) != order(new) {
        p.table = true;
        p.applied
            .push(("Mod order".into(), "changed which mod's files win".into()));
    }
    p
}

/// A read of the mods folder as the game applied it.
#[derive(Clone, Default)]
struct Applied {
    entries: Vec<Entry>,
    state: State,
    looks: Vec<Look>,
}

/// As the game started (what it builds once is never applied again) and as
/// applied now.
static START: Mutex<Option<Applied>> = Mutex::new(None);
static CURRENT: Mutex<Option<Applied>> = Mutex::new(None);

/// A reload changed the files the field's room was built from.
static ROOM: AtomicBool = AtomicBool::new(false);

/// Keeps what the game applied as it started (`super::apply_at_start`);
/// the files' sizes and times are read on a thread of their own.
pub fn remember(entries: &[Entry], state: &State) {
    let (entries, state) = (entries.to_vec(), state.clone());
    let _ = std::thread::Builder::new()
        .name("mods remembered".into())
        .spawn(move || {
            let looks = looks(&entries, &state);
            let applied = Applied {
                entries,
                state,
                looks,
            };
            if let Ok(mut start) = START.lock() {
                *start = Some(applied.clone());
            }
            if let Ok(mut current) = CURRENT.lock()
                && current.is_none()
            {
                *current = Some(applied);
            }
        });
}

/// After a reload that changed the file table in the field: the room is
/// entered again (entrance 0, as the debug menu's Warp does) so its map,
/// objects and sounds read the new files. A room already changing reads
/// them anyway.
pub fn field_room(area: Option<ResMut<crate::test_room::AreaRes>>) {
    if !ROOM.swap(false, Ordering::Relaxed) {
        return;
    }
    let Some(mut area) = area else { return };
    if area.transition.is_some() || area.pending.is_some() {
        return;
    }
    let (world, room) = (area.current.world, area.current.area);
    crate::test_room::debug_menu::warp_to(&mut area, (world, room, 0));
}

/// A digest of what is written into it.
struct Digest(std::collections::hash_map::DefaultHasher);

impl Digest {
    fn new() -> Self {
        Self(Default::default())
    }

    fn of(value: &impl std::fmt::Debug) -> u64 {
        let mut d = Self::new();
        let _ = write!(d, "{value:?}");
        d.0.finish()
    }
}

impl std::fmt::Write for Digest {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.0.write(s.as_bytes());
        Ok(())
    }
}

/// A file's size and time, so a file changed in place is seen.
fn stamp(path: &Path) -> Option<(u64, std::time::SystemTime)> {
    let m = std::fs::metadata(path).ok()?;
    Some((m.len(), m.modified().ok()?))
}

/// Every file of a mod as (its path in the mod, its stamp): a folder walked,
/// a `.kh2mod` or patch by its entries (each with its CRC).
fn files_of(m: &Mod) -> Vec<(String, String)> {
    if m.packed {
        let Ok(list) = std::fs::File::open(&m.place)
            .and_then(|f| data::zip_archive::list(&mut std::io::BufReader::new(f)))
        else {
            return vec![(String::new(), format!("{:?}", stamp(&m.place)))];
        };
        return list
            .into_iter()
            .map(|e| (e.name.clone(), format!("{e:?}")))
            .collect();
    }
    let mut out = Vec::new();
    super::walk(&m.place, "", super::MAX_DEPTH, &mut out);
    out.into_iter()
        .map(|(path, source)| {
            let at = match &source {
                data::mod_files::Source::File(file) => format!("{:?}", stamp(file)),
                other => format!("{other:?}"),
            };
            (path, at)
        })
        .collect()
}

/// A Creator Kit edit the game reads only as it starts (a made enemy's
/// object or a made room's story flags, `super::active_files`).
fn made(change: &Change) -> bool {
    matches!(change, Change::MadeEnemy(_) | Change::MadeStory { .. })
}

/// The paths in a mod read only as the game starts, or by the parts
/// compared on their own (`mod.json`, the code).
fn table_file(path: &str, code: Option<&str>) -> bool {
    let lower = path.to_ascii_lowercase();
    let baked = [
        "create/attacks/",
        "create/magic/",
        "create/items/",
        "create/enemies/",
        "create/cutscenes/",
    ];
    !baked.iter().any(|b| lower.contains(b))
        && !lower.ends_with(super::MANIFEST)
        && code.is_none_or(|c| !lower.ends_with(&c.to_ascii_lowercase()))
}

/// How the game applied one entry of the mods folder.
fn look(entry: &Entry, state: &State) -> Look {
    let m = match entry {
        Entry::Mod(m) => m,
        Entry::Broken { id, why } => {
            return Look {
                id: id.clone(),
                name: id.clone(),
                broken: Some(why.clone()),
                ..Default::default()
            };
        }
    };
    let on = state.on(m);
    let files = files_of(m);
    let code_path = m.code.as_ref().map(|c| c.spec.code.as_str());
    // Its own new files (`assets/`). A mod with recipes may name them
    // there, so they stay part of what its files are; with none, only its
    // code reads them, and a changed one starts the code again without the
    // room being entered again.
    let asset = |path: &str| {
        path.split_once('/')
            .is_some_and(|(first, _)| first.eq_ignore_ascii_case(super::ASSETS))
    };
    // An OpenKH mod's `mod.yml` may take its sources from a folder named
    // `assets` too: its edits read them, so they stay table files.
    let recipes = !m.edits.is_empty()
        || files
            .iter()
            .any(|(p, _)| p.to_ascii_lowercase().starts_with("create/"));
    let parts: Vec<_> = state.parts_on(m).collect();
    let edits: Vec<_> = m.edits.iter().filter(|e| !made(&e.change)).collect();
    let mut t = Digest::new();
    // (The mods it needs too: they settle whose changes stand.)
    let _ = write!(
        t,
        "{:?}{edits:?}{:?}{parts:?}{:?}",
        m.files, m.required, m.dependencies
    );
    for (path, at) in files
        .iter()
        .filter(|(p, _)| table_file(p, code_path) && (recipes || !asset(p)))
    {
        let _ = write!(t, "{path}{at}");
    }
    let made_edits: Vec<_> = m.edits.iter().filter(|e| made(&e.change)).collect();
    let scenes: Vec<_> = files
        .iter()
        .filter(|(p, _)| p.to_ascii_lowercase().contains("create/cutscenes/"))
        .collect();
    let mut b = Digest::new();
    let _ = write!(
        b,
        "{:?}{:?}{:?}{:?}{:?}{made_edits:?}{scenes:?}",
        m.creations, m.spells, m.items, m.enemies, m.models
    );
    let needs_open = m.code.as_ref().is_some_and(|c| {
        c.spec
            .needs
            .iter()
            .any(|n| state.chosen(&m.id, &n.id).is_none() && !state.skipped(&m.id, &n.id))
    });
    let code = m.code.as_ref().map(|c| {
        let module = files
            .iter()
            .find(|(p, _)| Some(p.as_str()) == code_path)
            .map(|(_, at)| at.clone());
        // By the mod's own list, which holds them whatever folder the
        // packed mod sits in.
        let assets: Vec<_> = m
            .assets
            .iter()
            .map(|(path, source)| {
                let at = match source {
                    data::mod_files::Source::File(file) => format!("{:?}", stamp(file)),
                    other => format!("{other:?}"),
                };
                (path, at)
            })
            .collect();
        // (The mods it needs settle which code starts first.)
        Digest::of(&(
            format!("{:?}", c.spec),
            module,
            format!("{:?}", c.module),
            format!("{assets:?}"),
            format!("{:?}", m.dependencies),
        ))
    });
    Look {
        id: m.id.clone(),
        name: m.name.clone(),
        on,
        table: t.0.finish(),
        has_table: !m.files.is_empty()
            || !edits.is_empty()
            || !m.required.is_empty()
            || !parts.is_empty(),
        baked: b.0.finish(),
        has_baked: !(m.creations.is_empty()
            && m.spells.is_empty()
            && m.items.is_empty()
            && m.enemies.is_empty()
            && m.models.is_empty()
            && made_edits.is_empty()
            && scenes.is_empty()),
        code,
        needs_open,
        broken: None,
    }
}

fn looks(entries: &[Entry], state: &State) -> Vec<Look> {
    entries.iter().map(|e| look(e, state)).collect()
}

/// What a reload did, for the screen and the log.
#[derive(Debug, Default)]
pub struct Outcome {
    pub plan: Plan,
    /// Code mods started again.
    pub started: usize,
    /// The field's room is entered again.
    pub room: bool,
}

impl Outcome {
    /// The on-screen lines: the first says what was applied.
    pub fn lines(&self) -> Vec<String> {
        let p = &self.plan;
        let n = p.applied.len();
        let mut out = vec![match (n, p.restart.is_empty() && p.problems.is_empty()) {
            (0, true) => "Mods reloaded: nothing changed".to_owned(),
            (_, true) => format!(
                "Mods reloaded: {n} change{} applied",
                if n == 1 { "" } else { "s" }
            ),
            _ => format!(
                "Mods reloaded. {n} change{} applied.",
                if n == 1 { "" } else { "s" }
            ),
        }];
        if !p.restart.is_empty() {
            let mut names: Vec<&str> = p.restart.iter().map(|(m, _)| m.as_str()).collect();
            names.dedup();
            out.push(format!("Restart the game to load: {}", names.join(", ")));
            let mut whys: Vec<&str> = p.restart.iter().map(|(_, w)| w.as_str()).collect();
            whys.sort_unstable();
            whys.dedup();
            for why in whys {
                out.push(format!("({why})"));
            }
        }
        for (name, what) in &p.problems {
            out.push(format!("{name}: {what}"));
        }
        out
    }
}

/// Reads the mods folder again and applies what can change live. Code
/// mods held back for the launcher's questions are left to them.
pub fn reload() -> Outcome {
    // A code mod turned on since: its files found where it says to look.
    super::find_needs(None);
    let entries = super::scan(&super::mods_dir());
    let state = super::load_state(&super::state_dir());
    let new = looks(&entries, &state);
    let start = START
        .lock()
        .ok()
        .and_then(|s| s.clone())
        .unwrap_or_default();
    let current = CURRENT
        .lock()
        .ok()
        .and_then(|c| c.clone())
        .unwrap_or_else(|| start.clone());
    let mut plan = plan(&start.looks, &current.looks, &new);
    if plan.code && super::code_mods_wait() {
        plan.code = false;
        plan.restart.push((
            "Code mods".into(),
            "they start once the launcher's questions are answered".into(),
        ));
    }

    // What is applied: the new read, but a mod now unreadable as it was,
    // and a held code mod's code as it runs.
    let mut eff_state = state.clone();
    let mut eff: Vec<Entry> = Vec::with_capacity(entries.len());
    let applied_mod = |id: &str| {
        current.entries.iter().find_map(|e| match e {
            Entry::Mod(m) if m.id == id && current.state.on(m) => Some(m.clone()),
            _ => None,
        })
    };
    for e in &entries {
        let id = e.id();
        if plan.held.iter().any(|h| h == id)
            && let Some(m) = applied_mod(id)
        {
            eff_state.enabled.insert(id.to_owned(), true);
            match current.state.options.get(id) {
                Some(o) => eff_state.options.insert(id.to_owned(), o.clone()),
                None => eff_state.options.remove(id),
            };
            eff.push(Entry::Mod(m));
            continue;
        }
        let mut e = e.clone();
        if let Entry::Mod(m) = &mut e
            && plan.code_held.iter().any(|h| h == id)
        {
            m.code = applied_mod(id).and_then(|a| a.code);
        }
        eff.push(e);
    }
    let mut eff_looks = new.clone();
    for l in &mut eff_looks {
        if plan.held.contains(&l.id)
            && let Some(c) = current.looks.iter().find(|c| c.id == l.id)
        {
            *l = c.clone();
        } else if plan.code_held.contains(&l.id) {
            l.code = current
                .looks
                .iter()
                .find(|c| c.id == l.id && c.on)
                .and_then(|c| c.code);
        }
    }

    let mut out = Outcome::default();
    if plan.table {
        // Made enemies' objects and made rooms' story flags as the game
        // started: the lists built from them are not built again. Carried
        // by stand-ins of the mods that had them.
        let mut table: Vec<Entry> = eff
            .iter()
            .map(|e| match e {
                Entry::Mod(m) => {
                    let mut m = m.clone();
                    m.edits.retain(|e| !made(&e.change));
                    Entry::Mod(m)
                }
                other => other.clone(),
            })
            .collect();
        let mut table_state = eff_state.clone();
        for e in &start.entries {
            let Entry::Mod(m) = e else { continue };
            if !start.state.on(m) || !m.edits.iter().any(|e| made(&e.change)) {
                continue;
            }
            let mut carrier = m.clone();
            carrier.id = format!("{}\u{0}made", m.id);
            carrier.files.clear();
            carrier.optional.clear();
            carrier.required.clear();
            carrier.dependencies.clear();
            carrier.code = None;
            carrier.edits.retain(|e| made(&e.change));
            table_state.enabled.insert(carrier.id.clone(), true);
            table.push(Entry::Mod(carrier));
        }
        let (mut files, _) = super::replacement_files(&table, &table_state);
        // What the mods create, as numbered at the start.
        if let Some(set) = super::CREATED.get() {
            let set = data::mod_files::Creations(set.clone());
            for path in set.0.files() {
                files.add_change(&path, Change::Creations(set.clone(), path.clone()));
            }
        }
        let count = files.len();
        data::mod_files::set(Some(files));
        eprintln!("Mods reloaded: the file table holds {count} replaced files.");
    }
    if plan.code {
        out.started = super::code::restart(&eff, &eff_state);
    }
    if let Ok(mut c) = CURRENT.lock() {
        *c = Some(Applied {
            entries: eff,
            state: eff_state,
            looks: eff_looks,
        });
    }
    out.plan = plan;
    out
}

/// The reload's notice: its lines and how long it stays.
#[derive(Resource, Default)]
pub struct Notice {
    lines: Vec<String>,
    /// Real seconds left.
    left: f32,
    paint: Option<crate::launcher::paint::Paint>,
    paint_failed: bool,
}

/// A test hook: the reload Shift+R does, that many real seconds after the
/// program began (an unattended run takes no keys).
pub const RELOAD_AT_ENV: &str = "KH2RW_MODS_RELOAD_AT";

/// Shift+R, anywhere the game runs: the mods folder read again
/// (`reload`). Not while a text field takes the letters (the debug menu's
/// search), a key is being bound (Game Settings, a code mod's key option)
/// or the next part loads. [rewrite design]
#[allow(clippy::too_many_arguments)]
pub fn hotkey(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time<Real>>,
    mut notice: ResMut<Notice>,
    view: Option<Res<crate::host::HostView>>,
    menu: Option<Res<crate::test_room::debug_menu::DebugMenu>>,
    settings: Option<Res<crate::game_settings::GameSettings>>,
    field: Option<Res<crate::test_room::mod_hooks::ModHooks>>,
) {
    notice.left = (notice.left - time.delta_secs()).max(0.);
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    // A test run's reload with no key: `KH2RW_MODS_RELOAD_AT=<seconds>`
    // (real time since the program began), once.
    let scripted = visual::env::var(RELOAD_AT_ENV)
        .and_then(|at| at.parse::<f32>().ok())
        .is_some_and(|at| {
            let now = time.elapsed_secs();
            now >= at && now - time.delta_secs() < at
        });
    if !(shift && keys.just_pressed(KeyCode::KeyR)) && !scripted {
        return;
    }
    let typing = menu
        .as_ref()
        .is_some_and(|m| m.open && m.focused && m.takes_key(KeyCode::KeyR));
    let binding = settings.as_ref().is_some_and(|s| s.up()) || super::code::key_capture().is_some();
    if typing || binding {
        return;
    }
    if view.as_ref().is_some_and(|v| v.loading) {
        show(
            &mut notice,
            vec!["Mods reload: wait for the load to finish".into()],
        );
        return;
    }
    let mut outcome = reload();
    if outcome.plan.table && field.is_some() {
        ROOM.store(true, Ordering::Relaxed);
        outcome.room = true;
    }
    log(&outcome);
    show(&mut notice, outcome.lines());
}

impl Notice {
    /// Shows `lines` (the first in white, the rest in gold) at the bottom
    /// of the screen for a few seconds; other features use the same notice
    /// (`crate::save_import`).
    pub fn show(&mut self, lines: Vec<String>) {
        show(self, lines);
    }
}

fn show(notice: &mut Notice, lines: Vec<String>) {
    // Long enough to read what waits for a restart.
    notice.left = if lines.len() > 1 { 8. } else { 3. };
    notice.lines = lines;
}

fn log(o: &Outcome) {
    let p = &o.plan;
    eprintln!(
        "Mods reloaded (Shift+R): {} applied, {} wait for a restart, {} problem{}.",
        p.applied.len(),
        p.restart.len(),
        p.problems.len(),
        if p.problems.len() == 1 { "" } else { "s" }
    );
    for (name, what) in &p.applied {
        eprintln!("  applied: {name}: {what}");
    }
    for (name, why) in &p.restart {
        eprintln!("  restart to load: {name}: {why}");
    }
    for (name, what) in &p.problems {
        eprintln!("  problem: {name}: {what}");
    }
    if o.started > 0 {
        eprintln!("  code mods started again: {}", o.started);
    }
    if o.room {
        eprintln!("  the room is entered again to read the new files");
    }
}

/// The notice at the bottom of the screen, over everything, in the system
/// font the launcher uses (`launcher::paint`).
pub fn present(
    mut notice: ResMut<Notice>,
    frame: Option<ResMut<visual::overlay::Ui2dFrame>>,
    mut images: ResMut<Assets<Image>>,
) {
    use crate::launcher::paint::{Face, H, Paint, W, rgba};
    if notice.left <= 0. || notice.lines.is_empty() {
        return;
    }
    let Some(mut frame) = frame else { return };
    let n = &mut *notice;
    if n.paint.is_none() && !n.paint_failed {
        match Paint::new(&mut images, &mut frame) {
            Ok(p) => n.paint = Some(p),
            Err(e) => {
                eprintln!("The mods reload notice cannot be drawn: {e}");
                n.paint_failed = true;
            }
        }
    }
    let Some(paint) = n.paint.as_mut() else {
        return;
    };
    const SIZE: f32 = 20.;
    const LINE: f32 = 28.;
    let fade = n.left.min(0.5) / 0.5;
    let width = n
        .lines
        .iter()
        .map(|l| paint.measure(Face::Body, SIZE, l))
        .fold(0., f32::max)
        .min(W - 80.);
    let height = LINE * n.lines.len() as f32 + 16.;
    let (x, y) = ((W - width) / 2. - 16., H - 48. - height);
    let back = rgba(0x000000, 0.7 * fade);
    paint.rect(&mut frame, [x, y, width + 32., height], [back; 4], false);
    for (i, line) in n.lines.iter().enumerate() {
        let colour = if i == 0 {
            rgba(0xffffff, fade)
        } else {
            rgba(0xe9c45f, fade)
        };
        let text = paint.fit(Face::Body, SIZE, line, W - 80.);
        paint.text(
            &mut frame,
            Face::Body,
            SIZE,
            [W / 2., y + 8. + LINE * i as f32],
            0.5,
            &text,
            [colour, colour],
            0.,
        );
    }
    paint.flush(&mut images, &mut frame);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mod_look(id: &str) -> Look {
        Look {
            id: id.into(),
            name: id.to_uppercase(),
            on: true,
            table: 1,
            has_table: true,
            ..Default::default()
        }
    }

    /// A changed file applies live; a new mod's files apply and its Creator
    /// Kit moves wait for a restart; a changed code mod starts again, one
    /// with a file to ask for waits; a removed mod's files go; an unreadable
    /// mod is kept as it was; nothing changed is nothing to do.
    #[test]
    fn reload_plan_applies_live_and_names_restarts() {
        let start = vec![
            mod_look("a"),
            Look {
                code: Some(7),
                has_table: false,
                ..mod_look("code")
            },
            mod_look("gone"),
            mod_look("typo"),
        ];
        assert_eq!(plan(&start, &start, &start), Plan::default());

        let mut new = start.clone();
        new[0].table = 2;
        new[1].code = Some(8);
        new.remove(2);
        new[2].broken = Some("mod.json: a comma too many".into());
        new.push(Look {
            has_baked: true,
            baked: 3,
            ..mod_look("moves")
        });
        new.push(Look {
            code: Some(1),
            needs_open: true,
            has_table: false,
            ..mod_look("asks")
        });
        let p = plan(&start, &start, &new);
        assert!(p.table && p.code);
        assert_eq!(
            p.applied,
            [
                ("A".to_owned(), "its files changed".to_owned()),
                ("CODE".into(), "its code started again".into()),
                ("MOVES".into(), "its files are in".into()),
                ("GONE".into(), "its files are out".into()),
            ]
        );
        assert_eq!(
            p.restart,
            [
                ("MOVES".to_owned(), BAKED_NEW.to_owned()),
                ("ASKS".into(), NEEDS.into()),
            ]
        );
        assert_eq!(
            (p.held.as_slice(), p.code_held.as_slice()),
            (&["typo".to_owned()][..], &["asks".to_owned()][..])
        );
        assert_eq!(p.problems.len(), 1);
    }
}
