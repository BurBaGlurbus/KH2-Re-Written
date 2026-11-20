//! Files from the player's enabled mods, read in place of the installed
//! game's own (docs/mods.md). [rewrite design: the original has no mods]
//!
//! A mod replaces a file the game already has, named by the path the game
//! itself uses (`obj/P_EX100.mdlx`): the installed packages index their
//! files by the MD5 of that path, so a replacement is found by the same
//! digest when the package reader is asked for the entry. A remastered
//! picture stored after a file (the PC textures drawn over its PS2 images)
//! is replaced by its own name under that file's path.
//!
//! A mod's file is a file on disk (a mod kept as a folder) or one file of
//! a `.kh2mod` archive, read straight out of it (`zip_archive`).
//!
//! An OpenKH mod may also change single entries inside one of the game's
//! BAR archives (its `binarc` method): those edits are applied to the
//! file's bytes, the installed ones or a mod's replacement, as it is read.
//!
//! The installed source is still bound and verified as always; nothing of
//! it is written. A replacement that cannot be read is skipped with a
//! warning and the game's own bytes are used. With no table set (the
//! default, and every unattended run) the readers behave exactly as before.
use crate::bar::{self, Bar, BarData, BarItem};
use crate::zip_archive;
use std::collections::HashMap;
use std::io::Read;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};

/// Where mod files start inside a mod's `files` folder for remastered
/// pictures: `remastered/<the file's path>/<the picture's name>`.
pub const REMASTERED: &str = "remastered";

/// Where one file of a mod is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// A file of a mod kept as a folder.
    File(PathBuf),
    /// One file inside a `.kh2mod` archive.
    Packed {
        archive: PathBuf,
        entry: zip_archive::Entry,
    },
    /// One of the installed game's own files, by its path, as installed
    /// (an OpenKH mod's `type: internal` source: one game file in another's
    /// place).
    Installed(String),
}

impl Source {
    /// The file's bytes when it is at most `limit` bytes.
    pub fn read(&self, limit: u64) -> std::io::Result<Vec<u8>> {
        match self {
            Source::File(file) => {
                let handle = std::fs::File::open(file)?;
                let len = handle.metadata()?.len();
                if len > limit {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        format!("{len} bytes is over the {limit} byte limit for this file"),
                    ));
                }
                let mut bytes = Vec::with_capacity(len as usize);
                handle.take(limit + 1).read_to_end(&mut bytes)?;
                if bytes.len() as u64 > limit {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        "the file grew past its limit while it was read",
                    ));
                }
                Ok(bytes)
            }
            Source::Packed { archive, entry } => {
                let mut file = std::io::BufReader::new(std::fs::File::open(archive)?);
                zip_archive::read(&mut file, entry, limit)
            }
            Source::Installed(path) => {
                crate::probe_source::read_installed(path, u32::try_from(limit).unwrap_or(u32::MAX))
            }
        }
    }

    /// The file, for a message.
    pub fn describe(&self) -> String {
        match self {
            Source::File(file) => file.display().to_string(),
            Source::Packed { archive, entry } => {
                format!("{} in {}", entry.name, archive.display())
            }
            Source::Installed(path) => format!("the game's own {path}"),
        }
    }
}

thread_local! {
    /// This thread is reading the installed game's own bytes for a mod: no
    /// mod's file or edit applies to that read.
    static AS_INSTALLED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Runs `read` with every mod set aside on this thread.
pub(crate) fn as_installed<T>(read: impl FnOnce() -> T) -> T {
    let before = AS_INSTALLED.replace(true);
    let out = read();
    AS_INSTALLED.set(before);
    out
}

/// One change to a BAR archive's entries: the entry named `name` of type
/// `entry_type` (or, with no name, the entry at `index`) is changed, and is
/// added at the end when the archive has none such (OpenKH's PatchBinarc).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarEdit {
    pub name: String,
    pub index: usize,
    pub entry_type: u16,
    pub content: Change,
}

/// What a mod does to a file, or to one entry of a BAR file: OpenKH's
/// asset methods.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// `copy`: a file of the mod, whole.
    Replace(Source),
    /// `binarc`: it is a BAR; these edits inside it.
    Bar(Vec<BarEdit>),
    /// `kh2msg`: it is a message file; the messages of these lists (each a
    /// YAML list of `id` and texts by language, and the language to take)
    /// replaced or added.
    Messages(Vec<(Source, String)>),
    /// `listpatch`: it is one of the game's tables; these YAML lists (each
    /// with its list type) merged in (`game_lists`).
    Lists(Vec<(Source, String)>),
    /// `areadatascript`: it is an area's script entry; the programs these
    /// texts describe put in place of the ones with their ids, or added
    /// (`area_script_write`).
    Scripts(Vec<Source>),
    /// `bdscript`: an enemy script assembled, whole, from this text
    /// (`bdscript_write`).
    Bdscript(Source),
    /// `imgd`, `imgz`, `fac`: pictures made from the mod's PNG (or IMGD)
    /// files (`imgd_write`).
    Pictures(PictureMethod, Vec<PictureSource>),
}

/// Which picture method a `Change::Pictures` is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PictureMethod {
    /// The entry is one picture, from the first source.
    Imgd,
    /// The entry is an IMGZ pack; each source replaces or adds a picture.
    Imgz,
    /// The entry is the sources' pictures on 0x800-byte steps.
    Fac,
}

/// One picture source of a picture method: the mod's file, whether to
/// swizzle it (`isSwizzled`), and its place in an IMGZ pack (`index`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureSource {
    pub file: Source,
    pub swizzled: bool,
    pub index: i64,
}

/// `old` (the file or entry as it is; nothing for a new one) with `change`
/// made, each of the mod's files read at most `limit` bytes.
pub fn apply_change(old: &[u8], change: &Change, limit: u64) -> std::io::Result<Vec<u8>> {
    match change {
        Change::Replace(source) => source.read(limit),
        Change::Bar(edits) => apply_edits(old, edits, limit),
        Change::Messages(lists) => {
            let invalid = |m: String| std::io::Error::new(std::io::ErrorKind::InvalidData, m);
            let mut changes = Vec::new();
            for (list, language) in lists {
                let name = list.describe();
                let text = String::from_utf8_lossy(&list.read(limit)?).into_owned();
                let parsed = crate::yaml_subset::parse(&text)
                    .map_err(|e| invalid(format!("{name}: {e}")))?;
                for message in parsed.as_array().map(Vec::as_slice).unwrap_or_default() {
                    let field = |key: &str| message.get(key).and_then(|v| v.as_str());
                    let id = field("id")
                        .and_then(crate::message_write::message_id)
                        .ok_or_else(|| {
                            invalid(format!("{name}: a message has no id from 0 to 65535"))
                        })?;
                    // A message with no text in this language is left alone.
                    if message.get(language.as_str()).is_none() {
                        continue;
                    }
                    let encoded = crate::message_write::encode_text(field(language).unwrap_or(""))
                        .map_err(|e| invalid(format!("{name}: message {id}: {e}")))?;
                    changes.push((id, encoded));
                }
            }
            crate::message_write::patch_messages(old, &changes)
        }
        Change::Lists(lists) => {
            let invalid = |m: String| std::io::Error::new(std::io::ErrorKind::InvalidData, m);
            let mut table = old.to_vec();
            for (list, kind) in lists {
                let name = list.describe();
                let text = String::from_utf8_lossy(&list.read(limit)?).into_owned();
                let parsed = crate::yaml_subset::parse(&text)
                    .map_err(|e| invalid(format!("{name}: {e}")))?;
                table = crate::game_lists::patch(kind, &table, &parsed)
                    .map_err(|e| invalid(format!("{name}: {e}")))?;
            }
            Ok(table)
        }
        Change::Scripts(texts) => {
            let mut script = old.to_vec();
            for text in texts {
                let name = text.describe();
                let source = String::from_utf8_lossy(&text.read(limit)?).into_owned();
                let programs = crate::area_script_write::compile(&source)
                    .map_err(|e| std::io::Error::new(e.kind(), format!("{name}: {e}")))?;
                script = crate::area_script_write::patch(&script, &programs)?;
            }
            Ok(script)
        }
        Change::Pictures(method, sources) => {
            use crate::imgd_write;
            let mut pictures = Vec::new();
            for source in sources {
                let name = source.file.describe();
                let picture = imgd_write::from_source(&source.file.read(limit)?, source.swizzled)
                    .map_err(|e| std::io::Error::new(e.kind(), format!("{name}: {e}")))?;
                pictures.push((source.index, picture));
            }
            match method {
                PictureMethod::Imgd => {
                    pictures.into_iter().next().map(|(_, p)| p).ok_or_else(|| {
                        std::io::Error::new(std::io::ErrorKind::InvalidData, "imgd with no source")
                    })
                }
                PictureMethod::Imgz => Ok(imgd_write::patch_imgz(old, &pictures)),
                PictureMethod::Fac => Ok(imgd_write::fac(
                    &pictures.into_iter().map(|(_, p)| p).collect::<Vec<_>>(),
                )),
            }
        }
        Change::Bdscript(text) => {
            let name = text.describe();
            let source = String::from_utf8_lossy(&text.read(limit)?).into_owned();
            crate::bdscript_write::assemble(&source)
                .map_err(|e| std::io::Error::new(e.kind(), format!("{name}: {e}")))
        }
    }
}

/// The number of a BAR entry type by OpenKH's name for it (any capitals),
/// or written as a number. The names follow OpenKH's `Bar.EntryType`
/// (OpenKh.Kh2/Bar.cs, commit 41ac7b5fc542e92aa56b6b9b89973360877a5d96;
/// Apache-2.0, see NOTICE).
pub fn bar_entry_type(name: &str) -> Option<u16> {
    #[rustfmt::skip]
    const TYPES: [(&str, u16); 46] = [
        ("Dummy", 0), ("Binary", 1), ("List", 2), ("Bdx", 3), ("Model", 4),
        ("DrawOctalTree", 5), ("CollisionOctalTree", 6), ("ModelTexture", 7),
        ("Dpx", 8), ("Motion", 9), ("Tim2", 10), ("CameraOctalTree", 11),
        ("AreaDataSpawn", 12), ("AreaDataScript", 13), ("FogColor", 14),
        ("ColorOctalTree", 15), ("MotionTriggers", 16), ("Anb", 17), ("Pax", 18),
        ("MapCollision2", 19), ("Motionset", 20), ("BgObjPlacement", 21),
        ("Event", 22), ("ModelCollision", 23), ("Imgd", 24), ("Seqd", 25),
        ("Layout", 28), ("Imgz", 29), ("AnimationMap", 30), ("Seb", 31),
        ("Wd", 32), ("Unknown33", 33), ("IopVoice", 34), ("RawBitmap", 36),
        ("MemoryCard", 37), ("WrappedCollisionData", 38), ("Unknown39", 39),
        ("Unknown40", 40), ("Unknown41", 41), ("Minigame", 42), ("JimiData", 43),
        ("Progress", 44), ("Synthesis", 45), ("BarUnknown", 46),
        ("Vibration", 47), ("Vag", 48),
    ];
    let name = name.trim();
    if let Ok(number) = name.parse::<u16>() {
        return Some(number);
    }
    TYPES
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(name))
        .map(|(_, id)| *id)
}

/// `bytes` (a BAR archive, or nothing: a new one) with `edits` made, each
/// replacement at most `limit` bytes.
pub fn apply_edits(bytes: &[u8], edits: &[BarEdit], limit: u64) -> std::io::Result<Vec<u8>> {
    let mut archive = if bytes.is_empty() {
        Bar {
            header_field_8: 0,
            header_field_12: 0,
            items: Vec::new(),
            layout: None,
        }
    } else {
        bar::parse_bar(bytes)?
    };
    for edit in edits {
        let name = edit.name.as_bytes();
        let at = if name.is_empty() {
            (edit.index < archive.items.len()).then_some(edit.index)
        } else {
            archive.items.iter().position(|item| {
                let end = item.name_bytes.iter().position(|&b| b == 0).unwrap_or(4);
                item.entry_type == edit.entry_type && &item.name_bytes[..end] == name
            })
        };
        let old = match at.map(|i| &archive.items[i].data) {
            Some(BarData::Bytes(old)) => old.as_slice(),
            _ => &[],
        };
        let content = apply_change(old, &edit.content, limit)?;
        match at {
            Some(i) => archive.items[i].data = BarData::Bytes(content),
            None => {
                let mut name_bytes = [0; 4];
                let n = name.len().min(4);
                name_bytes[..n].copy_from_slice(&name[..n]);
                archive.items.push(BarItem {
                    entry_type: edit.entry_type,
                    index: 0,
                    name_bytes,
                    data: BarData::Bytes(content),
                });
            }
        }
    }
    // Entries changed size: the recorded layout no longer holds them.
    archive.layout = None;
    Ok(bar::write_bar(&archive))
}

/// The enabled mods' files, by what they replace.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ModFiles {
    /// A file's bytes, by the MD5 of its path.
    originals: HashMap<[u8; 16], Source>,
    /// A remastered picture, by the MD5 of its file's path and its own name
    /// (lowercase).
    remastered: HashMap<([u8; 16], String), Source>,
    /// Changes made to a file as it is read, by the MD5 of its path, in the
    /// order they are made (each mod's on top of the ones before).
    edits: HashMap<[u8; 16], Vec<(String, Change)>>,
}

/// What a mod file replaces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// The file at this path.
    Original { path: String },
    /// The remastered picture `name` stored after the file at `path`.
    Remastered { path: String, name: String },
}

impl Target {
    /// What `relative` (a path under a mod's `files` folder, `/` between its
    /// parts) replaces; None for a path that names nothing (empty, or
    /// `remastered/` without a file path and a picture name).
    pub fn of(relative: &str) -> Option<Self> {
        let parts: Vec<&str> = relative.split('/').filter(|p| !p.is_empty()).collect();
        match parts.as_slice() {
            [] => None,
            [first, middle @ .., name] if first.eq_ignore_ascii_case(REMASTERED) => {
                if middle.is_empty() {
                    return None;
                }
                Some(Self::Remastered {
                    path: middle.join("/"),
                    name: (*name).to_owned(),
                })
            }
            parts => Some(Self::Original {
                path: parts.join("/"),
            }),
        }
    }

    /// The path of the installed file this is about.
    pub fn path(&self) -> &str {
        match self {
            Self::Original { path } | Self::Remastered { path, .. } => path,
        }
    }

    /// The package index's key for that file.
    pub fn name_hash(&self) -> [u8; 16] {
        crate::path_lookup::md5(self.path().as_bytes())
    }
}

impl ModFiles {
    /// Adds `file` for `target` unless an earlier mod already replaces it
    /// (the first mod in the list wins); false when it was already taken.
    pub fn add(&mut self, target: &Target, file: Source) -> bool {
        let hash = target.name_hash();
        match target {
            Target::Original { .. } => match self.originals.entry(hash) {
                std::collections::hash_map::Entry::Occupied(_) => false,
                std::collections::hash_map::Entry::Vacant(v) => {
                    v.insert(file);
                    true
                }
            },
            Target::Remastered { name, .. } => {
                match self.remastered.entry((hash, name.to_ascii_lowercase())) {
                    std::collections::hash_map::Entry::Occupied(_) => false,
                    std::collections::hash_map::Entry::Vacant(v) => {
                        v.insert(file);
                        true
                    }
                }
            }
        }
    }

    /// Adds `change` to the file at `path`, after the ones already there.
    pub fn add_change(&mut self, path: &str, change: Change) {
        self.edits
            .entry(crate::path_lookup::md5(path.as_bytes()))
            .or_default()
            .push((path.to_owned(), change));
    }

    /// How many files are replaced or edited.
    pub fn len(&self) -> usize {
        self.originals.len() + self.remastered.len() + self.edits.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

static ACTIVE: RwLock<Option<Arc<ModFiles>>> = RwLock::new(None);
/// Files already warned about (one line each, not one a read).
static WARNED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The files every read of this process uses from now on; None or an empty
/// table: the installed game's own.
pub fn set(files: Option<ModFiles>) {
    let files = files.filter(|f| !f.is_empty()).map(Arc::new);
    if let Ok(mut active) = ACTIVE.write() {
        *active = files;
    }
}

/// How many files the table set replaces.
pub fn active_count() -> usize {
    active().map_or(0, |a| a.len())
}

fn active() -> Option<Arc<ModFiles>> {
    if AS_INSTALLED.get() {
        return None;
    }
    ACTIVE.read().ok()?.clone()
}

/// `file`'s bytes when it reads and is at most `limit` bytes; a warning
/// (once a file) and None otherwise.
fn read(file: &Source, limit: u64) -> Option<Vec<u8>> {
    match file.read(limit) {
        Ok(bytes) => Some(bytes),
        Err(e) => {
            let name = file.describe();
            if let Ok(mut warned) = WARNED.lock()
                && !warned.contains(&name)
            {
                eprintln!("Mod file skipped (the game's own is used): {name}: {e}");
                warned.push(name);
            }
            None
        }
    }
}

/// The enabled mods' bytes for the file whose path hashes to `name_hash`.
/// Whether an enabled mod replaces the whole file whose path hashes to
/// `name_hash`.
pub fn replaces(name_hash: &[u8; 16]) -> bool {
    active().is_some_and(|a| a.originals.contains_key(name_hash))
}

pub fn original(name_hash: &[u8; 16], limit: u32) -> Option<Vec<u8>> {
    let active = active()?;
    let mut bytes = read(active.originals.get(name_hash)?, u64::from(limit))?;
    widen_nested_bars(&mut bytes);
    Some(bytes)
}

/// A mod's BAR whose entries are BARs reaching past their own size gets
/// those entries' sizes widened to cover what they point at, when the bytes
/// are there. Motion sets made with modding tools keep each animation's
/// trigger list just after the animation's own BAR; the game, reading the
/// file as one block, finds it there, so a reader handed only the entry's
/// declared bytes must be handed those too.
fn widen_nested_bars(bytes: &mut [u8]) {
    let word = |b: &[u8], at: usize| {
        b.get(at..at + 4)
            .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
    };
    if !bytes.starts_with(b"BAR\x01") {
        return;
    }
    let Some(count) = word(bytes, 4).filter(|c| *c < 0x10000) else {
        return;
    };
    for i in 0..count as usize {
        let record = 16 + i * 16;
        let (Some(offset), Some(size)) = (word(bytes, record + 8), word(bytes, record + 12)) else {
            return;
        };
        let (offset, size) = (offset as usize, size as usize);
        let Some(inner) = bytes.get(offset..).filter(|b| b.starts_with(b"BAR\x01")) else {
            continue;
        };
        let Some(inner_count) = word(inner, 4).filter(|c| *c < 0x1000) else {
            continue;
        };
        let mut end = size;
        for j in 0..inner_count as usize {
            let (Some(at), Some(length)) =
                (word(inner, 16 + j * 16 + 8), word(inner, 16 + j * 16 + 12))
            else {
                break;
            };
            if at != u32::MAX {
                end = end.max(at as usize + length as usize);
            }
        }
        if end > size && offset + end <= bytes.len() {
            bytes[record + 12..record + 16].copy_from_slice(&(end as u32).to_le_bytes());
        }
    }
}

/// `bytes` (the file whose path hashes to `name_hash`, as read) with the
/// enabled mods' edits inside it made; None when there are none. A set of
/// edits that cannot be made, or leaves the file over `limit` bytes, is
/// left out with a warning.
pub fn edited(name_hash: &[u8; 16], bytes: &[u8], limit: u32) -> Option<Vec<u8>> {
    let active = active()?;
    let sets = active.edits.get(name_hash)?;
    let mut out: Option<Vec<u8>> = None;
    for (path, change) in sets {
        let result = apply_change(out.as_deref().unwrap_or(bytes), change, u64::from(limit))
            .and_then(|new| {
                if new.len() as u64 > u64::from(limit) {
                    Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        "the edited file is over its size limit",
                    ))
                } else {
                    Ok(new)
                }
            });
        match result {
            Ok(new) => out = Some(new),
            Err(e) => {
                let name = format!("edits to {path}");
                if let Ok(mut warned) = WARNED.lock()
                    && !warned.contains(&name)
                {
                    eprintln!("Mod change skipped: {name}: {e}");
                    warned.push(name);
                }
            }
        }
    }
    out
}

/// The enabled mods' bytes for the remastered picture `name` (a package
/// record's 32 name bytes) of the file whose path hashes to `name_hash`.
pub fn remastered(name_hash: &[u8; 16], name: &[u8; 32], limit: u32) -> Option<Vec<u8>> {
    let active = active()?;
    if active.remastered.is_empty() {
        return None;
    }
    let end = name.iter().position(|&b| b == 0).unwrap_or(name.len());
    let name = std::str::from_utf8(&name[..end]).ok()?.to_ascii_lowercase();
    // A record's name may carry folders of its own; a mod names the picture
    // by the whole name or by its last part.
    let last = name.rsplit(['/', '\\']).next().unwrap_or(&name).to_owned();
    let file = active
        .remastered
        .get(&(*name_hash, name))
        .or_else(|| active.remastered.get(&(*name_hash, last)))?;
    let mut bytes = read(file, u64::from(limit))?;
    bytes.truncate(png_end(&bytes).unwrap_or(bytes.len()));
    Some(bytes)
}

/// Where a PNG's `IEND` chunk ends, when `bytes` is a PNG with one.
/// Patches made with KHPCPatchManager pad their pictures (with 0xCD bytes,
/// to a multiple of 16), as the package stores them; the picture is what
/// comes before.
fn png_end(bytes: &[u8]) -> Option<usize> {
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return None;
    }
    let mut at = 8usize;
    while at + 8 <= bytes.len() {
        let length = u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        let end = at.checked_add(12)?.checked_add(length)?;
        if &bytes[at + 4..at + 8] == b"IEND" {
            return (end <= bytes.len()).then_some(end);
        }
        at = end;
    }
    None
}
