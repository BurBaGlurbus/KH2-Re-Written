//! Reading installed files by path name. A HED record's key is the MD5
//! digest of the file's path (for example `map/tt08.map`), so a name the
//! game builds at run time can be looked up directly instead of carrying an
//! ordinal and digest in a private selection file.
use crate::{original_payload, probe_source::CheckedIndex, probe_source::ProbeSource};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// The six KH2 indexes, in package order.
pub const INDEXES: [&str; 6] = [
    "Image/dt/kh2_first.hed",
    "Image/dt/kh2_second.hed",
    "Image/dt/kh2_third.hed",
    "Image/dt/kh2_fourth.hed",
    "Image/dt/kh2_fifth.hed",
    "Image/dt/kh2_sixth.hed",
];

pub use crate::name_hash::md5;

/// The `index` of a file the installed game does not have and an enabled
/// mod brings (`mod_files::added`): no package holds it.
pub const MODS: &str = "a mod";

/// An index path found on disk, kept for the life of the program (a found
/// index is named as `Found::index`, like the six fixed ones). Each name is
/// kept once.
fn intern(name: String) -> &'static str {
    static NAMES: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    let mut names = NAMES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(known) = names.iter().find(|n| **n == name) {
        return known;
    }
    let kept: &'static str = Box::leak(name.into_boxed_str());
    names.push(kept);
    kept
}

/// The six checked indexes of one bound source, opened once.
pub struct Library {
    indexes: Vec<(&'static str, CheckedIndex)>,
}

/// Where a name was found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub index: &'static str,
    pub ordinal: usize,
    pub name_hash: [u8; 16],
}

impl Library {
    pub fn open(source: &ProbeSource) -> Result<Self> {
        let indexes = INDEXES
            .iter()
            .map(|&name| Ok((name, source.open_index(name)?)))
            .collect::<Result<Vec<_>>>()?;
        Ok(Self { indexes })
    }

    /// The indexes of a source of any game of the collection
    /// (`ProbeSource::bind_game`), in the order it reads them. A KH2
    /// source opens as `open`.
    pub fn open_game(source: &ProbeSource) -> Result<Self> {
        if source.game().id == validation::KH2.id {
            return Self::open(source);
        }
        let indexes = source
            .indexes()
            .into_iter()
            .map(|name| {
                let name = intern(name);
                Ok((name, source.open_index_installed(name)?))
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self { indexes })
    }

    /// The package record of a found name (its sizes), None for a mod's.
    pub fn entry(&self, found: &Found) -> Option<&crate::HedEntry> {
        let (_, checked) = self.indexes.iter().find(|(i, _)| *i == found.index)?;
        checked
            .inventory
            .entries
            .get(found.ordinal)
            .filter(|e| e.name_hash == found.name_hash)
    }

    /// The first `want` bytes of a found file, decoding no more of it than
    /// they need (`original_payload::read_original_prefix`).
    pub fn read_found_prefix(&mut self, found: &Found, want: usize) -> Result<Vec<u8>> {
        let (_, checked) = self
            .indexes
            .iter_mut()
            .find(|(i, _)| *i == found.index)
            .ok_or("index not open")?;
        let entry = checked
            .inventory
            .entries
            .get(found.ordinal)
            .ok_or("entry outside index")?;
        if entry.name_hash != found.name_hash {
            return Err("entry identity mismatch".into());
        }
        Ok(original_payload::read_original_prefix(
            &mut checked.reader,
            entry,
            want,
        )?)
    }

    /// Every index holding `name`, in package order.
    pub fn find_all(&self, name: &str) -> Vec<Found> {
        let hash = md5(name.as_bytes());
        let found: Vec<Found> = self
            .indexes
            .iter()
            .filter_map(|(index, checked)| {
                // (The index's own map: shared by every library over it.)
                let ordinal = checked.inventory.first_ordinal(&hash)?;
                Some(Found {
                    index,
                    ordinal,
                    name_hash: hash,
                })
            })
            .collect();
        // A file no package has, brought by an enabled mod.
        if found.is_empty() && crate::mod_files::adds(&hash) {
            return vec![Found {
                index: MODS,
                ordinal: 0,
                name_hash: hash,
            }];
        }
        found
    }

    /// Every record of every index, in package order.
    pub fn all(&self) -> Vec<Found> {
        self.indexes
            .iter()
            .flat_map(|(index, checked)| {
                checked
                    .inventory
                    .entries
                    .iter()
                    .enumerate()
                    .map(|(ordinal, e)| Found {
                        index,
                        ordinal,
                        name_hash: e.name_hash,
                    })
            })
            .collect()
    }

    /// The copy of `name` the program reads: the last package holding it
    /// (later packages carry the patched copies; repeated names checked so
    /// far are byte-identical) [inference].
    pub fn find(&self, name: &str) -> Option<Found> {
        self.find_all(name).pop()
    }

    /// The original (pre-remaster) bytes of `name`.
    pub fn read(&mut self, name: &str) -> Result<Vec<u8>> {
        let found = self
            .find(name)
            .ok_or_else(|| format!("{name} is not in the installed packages"))?;
        self.read_found(&found)
    }

    /// `read` for an entry that may exceed the 32 MiB inspection limit, up
    /// to `limit` bytes.
    pub fn read_limited(&mut self, name: &str, limit: u32) -> Result<Vec<u8>> {
        let found = self
            .find(name)
            .ok_or_else(|| format!("{name} is not in the installed packages"))?;
        self.read_found_limited(&found, limit)
    }

    pub fn read_found(&mut self, found: &Found) -> Result<Vec<u8>> {
        self.read_found_limited(found, crate::original_payload::MAX_ORIGINAL_BYTES)
    }

    pub fn read_found_limited(&mut self, found: &Found, limit: u32) -> Result<Vec<u8>> {
        if found.index == MODS {
            return crate::mod_files::added(&found.name_hash, limit)
                .ok_or_else(|| "the mod's file could not be read".into());
        }
        let (_, checked) = self
            .indexes
            .iter_mut()
            .find(|(i, _)| *i == found.index)
            .ok_or("index not open")?;
        let entry = checked
            .inventory
            .entries
            .get(found.ordinal)
            .ok_or("entry outside index")?;
        if entry.name_hash != found.name_hash {
            return Err("entry identity mismatch".into());
        }
        Ok(original_payload::read_original_limited(&mut checked.reader, entry, limit)?.bytes)
    }

    /// The remastered assets stored after `name`'s original bytes (the PC
    /// textures that replace its PS2 images), in their declared order.
    pub fn read_replacements(
        &mut self,
        name: &str,
    ) -> Result<Vec<crate::replacement_payload::ReplacementSample>> {
        self.read_replacements_with(name, crate::replacement_payload::read_all_replacements)
    }

    /// `read_replacements` of a field map (`read_map_replacements` bounds).
    pub fn read_map_replacements(
        &mut self,
        name: &str,
    ) -> Result<Vec<crate::replacement_payload::ReplacementSample>> {
        self.read_replacements_with(name, crate::replacement_payload::read_map_replacements)
    }

    /// `read_replacements` of one found copy (a name held by several
    /// packages: the copy the caller chose); none for a mod's file.
    pub fn read_replacements_found(
        &mut self,
        found: &Found,
    ) -> Result<Vec<crate::replacement_payload::ReplacementSample>> {
        if found.index == MODS {
            return Ok(Vec::new());
        }
        let (_, checked) = self
            .indexes
            .iter_mut()
            .find(|(i, _)| *i == found.index)
            .ok_or("index not open")?;
        let entry = checked
            .inventory
            .entries
            .get(found.ordinal)
            .ok_or("entry outside index")?;
        if entry.name_hash != found.name_hash {
            return Err("entry identity mismatch".into());
        }
        Ok(crate::replacement_payload::read_all_replacements(&mut checked.reader, entry)?)
    }

    /// The installed remaster picture `picture` of the installed file
    /// `name` (`read_named_replacement`); None when the game has no such
    /// file or picture.
    pub fn read_replacement_named(&mut self, name: &str, picture: &str) -> Result<Option<Vec<u8>>> {
        let Some(found) = self.find(name).filter(|found| found.index != MODS) else {
            return Ok(None);
        };
        let (_, checked) = self
            .indexes
            .iter_mut()
            .find(|(i, _)| *i == found.index)
            .ok_or("index not open")?;
        let entry = checked
            .inventory
            .entries
            .get(found.ordinal)
            .ok_or("entry outside index")?;
        Ok(crate::replacement_payload::read_named_replacement(
            &mut checked.reader,
            entry,
            picture,
        )?)
    }

    fn read_replacements_with(
        &mut self,
        name: &str,
        read: fn(
            &mut crate::probe_source::SourceReader,
            &crate::HedEntry,
        ) -> std::io::Result<Vec<crate::replacement_payload::ReplacementSample>>,
    ) -> Result<Vec<crate::replacement_payload::ReplacementSample>> {
        let found = self
            .find(name)
            .ok_or_else(|| format!("{name} is not in the installed packages"))?;
        if found.index == MODS {
            // A mod's new file: its HD pictures are the mod's own, placed
            // as a mod tool places them.
            let limit = crate::original_payload::MAX_ORIGINAL_BYTES;
            let file = crate::mod_files::added(&found.name_hash, limit);
            return Ok(crate::mod_files::patched_pictures(
                &found.name_hash,
                file.as_deref(),
                Vec::new(),
                crate::mod_files::PICTURE_LIMIT,
            ));
        }
        let (_, checked) = self
            .indexes
            .iter_mut()
            .find(|(i, _)| *i == found.index)
            .ok_or("index not open")?;
        let entry = checked
            .inventory
            .entries
            .get(found.ordinal)
            .ok_or("entry outside index")?;
        Ok(read(&mut checked.reader, entry)?)
    }
}
