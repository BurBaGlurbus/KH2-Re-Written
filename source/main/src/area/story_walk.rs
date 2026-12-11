//! The story walk (`area::story_chain`) over the installed areas: what the
//! F3 Story chain page lists and replays.
use super::*;
use ::area::story_chain::{self, AreaScripts, Walk};
use std::sync::Mutex;

/// Each area's script groups once read (map, btl, evt; a few KB per area).
static SCRIPTS: Mutex<Option<ScriptCache>> = Mutex::new(None);

type ScriptCache = HashMap<(u8, u8), Option<AreaScripts>>;

struct Areas<'a> {
    library: Library,
    language: &'static str,
    program_areas: &'a [Vec<(u16, u16)>],
    treasures: &'a [data::journal_table::Treasure],
    scripts: ScriptCache,
}

impl story_chain::Source for Areas<'_> {
    fn scripts(&mut self, world: u8, area: u8) -> Option<&AreaScripts> {
        if !self.scripts.contains_key(&(world, area)) {
            let read = (|| {
                let code = progress::WORLDS.get(world as usize)?;
                let name = format!("ard/{}/{code}{area:02}.ard", self.language);
                let bytes = self.library.read(&name).ok()?;
                let table = bar::read_bar(&bytes).ok()?;
                Some(["map", "btl", "evt"].map(|n| {
                    table
                        .entries
                        .iter()
                        .find(|e| e.entry_type == 13 && u32::from_le_bytes(e.name_bytes) == tag(n))
                        .and_then(|e| {
                            bytes
                                .get(e.offset as usize..e.offset as usize + e.size as usize)
                                .map(<[u8]>::to_vec)
                        })
                }))
            })();
            self.scripts.insert((world, area), read);
        }
        self.scripts.get(&(world, area)).and_then(Option::as_ref)
    }

    fn program_areas(&self) -> &[Vec<(u16, u16)>] {
        self.program_areas
    }

    fn treasures(&self) -> &[data::journal_table::Treasure] {
        self.treasures
    }

    fn file(&mut self, name: &str) -> Option<Vec<u8>> {
        let name = name.replace("/us/", &format!("/{}/", self.language));
        self.library.read(&name).ok()
    }
}

/// The walk's bound: the story ends in under 800 hops.
const MAX_HOPS: usize = 2000;

impl AreaSource {
    /// The story walk from New Game over this install, with a New Game copy
    /// of the running progress (`Progress::fresh`). `until`: stop before
    /// hop `until` and return the story state on arriving there; None: the
    /// whole walk. None when the world map tables are absent. The walk reads
    /// through its own open indexes, so a menu can ask for it.
    pub fn story_walk(&self, until: Option<usize>) -> Option<(Walk, Progress)> {
        let library = Library::open(&self.source).ok()?;
        let start = self.progress.fresh();
        let tables = self.progress.world_tables()?;
        let cached = SCRIPTS
            .lock()
            .ok()
            .and_then(|mut c| c.take())
            .unwrap_or_default();
        let mut areas = Areas {
            library,
            language: self.language,
            program_areas: &self.program_areas,
            treasures: &self.treasures,
            scripts: cached,
        };
        let out = story_chain::walk(&mut areas, start, tables, MAX_HOPS, until);
        if let Ok(mut c) = SCRIPTS.lock() {
            *c = Some(areas.scripts);
        }
        Some(out)
    }
}
