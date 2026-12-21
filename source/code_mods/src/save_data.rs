//! Each mod's own bytes kept with the player's save (host API 1.15,
//! `save_data_*`): the store of the game in progress, one entry a mod, by
//! the mod's id. The game fills it as a save is loaded, empties it for a
//! new game and writes it out beside a save as one is made; a mod reads
//! and replaces its own entry and no other. Entries of mods that are not
//! running stay as they were loaded, so a save made without a mod keeps
//! what that mod stored. [rewrite design: the original has no mods]

use std::collections::BTreeMap;
use std::sync::Mutex;

/// The most bytes one mod keeps with a save.
pub const LIMIT: usize = 64 << 10;

struct Store {
    data: BTreeMap<String, Vec<u8>>,
    /// Counts the writes and the replacements, for the game to see a change.
    changes: u64,
}

static STORE: Mutex<Store> = Mutex::new(Store {
    data: BTreeMap::new(),
    changes: 0,
});

fn with<R>(f: impl FnOnce(&mut Store) -> R) -> R {
    let mut store = STORE.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut store)
}

/// How many bytes mod `id` keeps.
pub fn len(id: &str) -> usize {
    with(|s| s.data.get(id).map_or(0, Vec::len))
}

/// At most `most` of mod `id`'s bytes from `offset` on.
pub fn read(id: &str, offset: usize, most: usize) -> Vec<u8> {
    with(|s| {
        let bytes = s.data.get(id).map_or(&[][..], Vec::as_slice);
        let from = offset.min(bytes.len());
        bytes[from..(from + most).min(bytes.len())].to_vec()
    })
}

/// Mod `id`'s bytes replaced (none: its entry goes). False past `LIMIT`.
pub fn write(id: &str, bytes: Vec<u8>) -> bool {
    if bytes.len() > LIMIT {
        return false;
    }
    with(|s| {
        if bytes.is_empty() {
            s.data.remove(id);
        } else {
            s.data.insert(id.to_owned(), bytes);
        }
        s.changes += 1;
    });
    true
}

/// Every mod's bytes, for the game to keep with a save.
pub fn all() -> BTreeMap<String, Vec<u8>> {
    with(|s| s.data.clone())
}

/// The store of a save just loaded (or an empty one for a new game).
/// Entries past `LIMIT` are left out.
pub fn replace(data: BTreeMap<String, Vec<u8>>) {
    with(|s| {
        s.data = data
            .into_iter()
            .filter(|(_, b)| !b.is_empty() && b.len() <= LIMIT)
            .collect();
        s.changes += 1;
    });
}

/// Goes up with every write and replacement.
pub fn changes() -> u64 {
    with(|s| s.changes)
}
