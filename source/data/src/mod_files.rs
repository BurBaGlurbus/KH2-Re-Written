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
    /// Text a Creator Kit recipe made when the mod was read (an item or text
    /// recipe of Mythril Studio, written as the list an OpenKH mod
    /// would hold): a name for messages, and the bytes.
    Made { name: String, bytes: Arc<Vec<u8>> },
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
            Source::Made { bytes, .. } => {
                if bytes.len() as u64 > limit {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        "the recipe's text is over the limit for this file",
                    ));
                }
                Ok(bytes.to_vec())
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
            Source::Made { name, .. } => name.clone(),
        }
    }
}

/// The most a file in a mod's whole stored record may hold when only its
/// pictures are wanted.
const MOD_RECORD_FILE_LIMIT: u32 = 512 << 20;

/// The most one HD picture of a mod may hold. The game's own are at most
/// 32 MiB; mods bring 4096 x 4096 uncompressed ones (64 MiB, more with
/// their smaller levels).
pub const PICTURE_LIMIT: u32 = 160 << 20;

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

/// Runs `read`, a reader of the file whose path hashes to `name_hash`
/// (`what` names the part read, for the note). When it fails and an
/// enabled mod changes that file or its HD pictures, it is run again with
/// every mod set aside on this thread: the game's own file is read, and a
/// note says so, once a file. A mod's file the game cannot use then costs
/// that mod's change, not the screen that asked for the file.
pub fn or_installed<T, E: std::fmt::Display>(
    name_hash: &[u8; 16],
    what: &str,
    read: impl Fn() -> Result<T, E>,
) -> Result<T, E> {
    or_installed_any(std::slice::from_ref(name_hash), what, read)
}

/// Whether this thread is reading with every mod set aside (`or_installed`'s
/// second read): what a reader keeps between reads is not to be used then.
pub fn set_aside() -> bool {
    AS_INSTALLED.get()
}

/// `or_installed` for a reader of several files: the second read is made
/// when an enabled mod changes any of them. A file a mod adds has no
/// installed copy to read; a reader of that alone keeps its failure.
pub fn or_installed_any<T, E: std::fmt::Display>(
    name_hashes: &[[u8; 16]],
    what: &str,
    read: impl Fn() -> Result<T, E>,
) -> Result<T, E> {
    let first = read();
    let Err(error) = &first else {
        return first;
    };
    let Some(active) = active() else {
        return first;
    };
    let Some(name_hash) = name_hashes
        .iter()
        .find(|hash| (provides(hash) || has_pictures(hash)) && !is_added(hash))
    else {
        return first;
    };
    let path = active
        .paths
        .get(name_hash)
        .cloned()
        .unwrap_or_else(|| "a file".to_owned());
    // (A read that fails on the game's own file too is not the mod's
    // trouble: the first failure stands, and nothing is said of the mod.)
    let second = as_installed(read);
    if second.is_ok() {
        left_out(
            "Mod file skipped (the game's own is used)",
            format!("{path} ({what})"),
            error,
        );
        return second;
    }
    first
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
    /// Mythril Studio's Area step (`creator::area`): it is an area's script
    /// entry; the commands these texts give (OpenKH's areadatascript text
    /// with no `Program` line) put at the end of every program in it
    /// (`area_script_write::append`).
    AreaAppend(Vec<Source>),
    /// `bdscript`: an enemy script assembled, whole, from this text
    /// (`bdscript_write`).
    Bdscript(Source),
    /// A script recipe of the Creator Kit (`creator::script`): it is an
    /// object's model file; its script replaced, whole, by the one this
    /// text assembles to (`bdscript_write::replace_in_model`).
    ModelScript(Source),
    /// Mythril Studio's enemy attack pattern (`enemy_pattern`): it is an
    /// enemy's model file; the pattern this JSON gives written into its
    /// script.
    EnemyPattern(Source),
    /// Mythril Studio's made enemy (`enemy_pattern::Made`): it is the object
    /// table; the record of the game's object this JSON names (`like`)
    /// copied under the made enemy's own id (`object`).
    MadeEnemy(Source),
    /// What a made room says about story flags (`made_story::Room`), for
    /// the running game: its file is left as it is.
    MadeStory {
        world: u8,
        area: u8,
        room: std::sync::Arc<crate::made_story::Room>,
    },
    /// Mythril Studio's Mission kind (`mission_write`): it is a mission file;
    /// this JSON's `mission` block written into its record. A mission file
    /// the game does not have starts as a copy of the block's `base`.
    Mission(Source),
    /// `imgd`, `imgz`, `fac`: pictures made from the mod's PNG (or IMGD)
    /// files (`imgd_write`).
    Pictures(PictureMethod, Vec<PictureSource>),
    /// The Creator Kit's part in the game file at this path: new rows and
    /// motion slots for what the enabled mods create (`creations`).
    Creations(Creations, String),
    /// An OpenKH mod's `raw/<path>`: the file's whole record as a package
    /// stores it (the asset header, its HD pictures' headers and every
    /// payload, as OpenKH's EgsTools writes a `raw` file into the package
    /// unchanged). It stands for the file and all of its HD pictures, over
    /// every other mod's change to that file (`raw_record`).
    Record(Source),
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

/// The enabled mods' creations (`creations::Set`), shared by the files
/// they change.
#[derive(Clone)]
pub struct Creations(pub Arc<crate::creations::Set>);

impl PartialEq for Creations {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Creations {}

impl std::fmt::Debug for Creations {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Creations({} attacks)", self.0.attacks.len())
    }
}

/// `old` (the file or entry as it is; nothing for a new one) with `change`
/// made, each of the mod's files read at most `limit` bytes.
pub fn apply_change(old: &[u8], change: &Change, limit: u64) -> std::io::Result<Vec<u8>> {
    match change {
        Change::Creations(set, path) => set.0.apply(path, old, &|file| {
            crate::probe_source::read_installed(file, u32::try_from(limit).unwrap_or(u32::MAX))
        }),
        Change::Replace(source) => source.read(limit),
        Change::Record(source) => Ok(decode_record(
            &source.read(RECORD_LIMIT)?,
            u32::try_from(limit).unwrap_or(u32::MAX),
        )?
        .0),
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
                    if ["jp", "je", "tr"].contains(&language.as_str()) {
                        return Err(invalid(format!(
                            "{name}: Japanese and Turkish message text is not written by this game"
                        )));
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
        Change::AreaAppend(texts) => {
            let mut script = old.to_vec();
            for text in texts {
                let name = text.describe();
                let source = String::from_utf8_lossy(&text.read(limit)?).into_owned();
                script = crate::area_script_write::append(&script, &source)
                    .map_err(|e| std::io::Error::new(e.kind(), format!("{name}: {e}")))?;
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
        Change::ModelScript(text) => {
            let name = text.describe();
            let source = String::from_utf8_lossy(&text.read(limit)?).into_owned();
            crate::bdscript_write::assemble(&source)
                .and_then(|script| crate::bdscript_write::replace_in_model(old, script))
                .map_err(|e| std::io::Error::new(e.kind(), format!("{name}: {e}")))
        }
        Change::EnemyPattern(text) => {
            let name = text.describe();
            let invalid = |m: String| std::io::Error::new(std::io::ErrorKind::InvalidData, m);
            let v: serde_json::Value = serde_json::from_slice(&text.read(limit)?)
                .map_err(|e| invalid(format!("{name}: {e}")))?;
            let pattern =
                crate::enemy_pattern::read(&v).map_err(|e| invalid(format!("{name}: {e}")))?;
            crate::enemy_pattern::patch_model(old, &pattern)
                .map_err(|e| std::io::Error::new(e.kind(), format!("{name}: {e}")))
        }
        Change::MadeEnemy(text) => {
            let name = text.describe();
            let invalid = |m: String| std::io::Error::new(std::io::ErrorKind::InvalidData, m);
            let v: serde_json::Value = serde_json::from_slice(&text.read(limit)?)
                .map_err(|e| invalid(format!("{name}: {e}")))?;
            let made =
                crate::enemy_pattern::read_made(&v).map_err(|e| invalid(format!("{name}: {e}")))?;
            crate::enemy_pattern::objects_with(old, &made)
                .map_err(|e| std::io::Error::new(e.kind(), format!("{name}: {e}")))
        }
        Change::MadeStory { .. } => Ok(old.to_vec()),
        Change::Mission(text) => {
            let name = text.describe();
            let invalid = |m: String| std::io::Error::new(std::io::ErrorKind::InvalidData, m);
            let v: serde_json::Value = serde_json::from_slice(&text.read(limit)?)
                .map_err(|e| invalid(format!("{name}: {e}")))?;
            let base;
            let file = if old.is_empty() {
                let from =
                    crate::mission_write::base(&v).map_err(|e| invalid(format!("{name}: {e}")))?;
                base = crate::probe_source::read_installed(
                    &format!("msn/us/{from}.bar"),
                    u32::try_from(limit).unwrap_or(u32::MAX),
                )?;
                base.as_slice()
            } else {
                old
            };
            crate::mission_write::patch_file(file, &v)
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
    /// The same pictures under every shorter file path their own path
    /// could mean: a picture can sit in folders after its file
    /// (`remastered/limit/us/trinity.bar/se/limit/x.scd` belongs to
    /// `limit/us/trinity.bar` under the name `se/limit/x.scd`), and only the
    /// installed game says where the file's path ends.
    nested: HashMap<([u8; 16], String), Source>,
    /// The path each digest stands for.
    paths: HashMap<[u8; 16], String>,
    /// Changes made to a file as it is read, by the MD5 of its path, in the
    /// order they are made (each mod's on top of the ones before).
    edits: HashMap<[u8; 16], Vec<(String, Change)>>,
    /// Whole stored records (`Change::Record`) by the MD5 of the file's
    /// path: the last one added stands.
    records: HashMap<[u8; 16], Source>,
    /// Paths a mod changes only when the installed game has the file (an
    /// OpenKH asset's `required: true`): never a file the mods add.
    required: std::collections::HashSet<[u8; 16]>,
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
        self.paths
            .entry(hash)
            .or_insert_with(|| target.path().to_owned());
        if let Target::Remastered { path, name } = target {
            let parts: Vec<&str> = path.split('/').collect();
            for split in 1..parts.len() {
                let owner = parts[..split].join("/");
                let inner = format!("{}/{name}", parts[split..].join("/")).to_ascii_lowercase();
                let owner_hash = crate::path_lookup::md5(owner.as_bytes());
                self.paths.entry(owner_hash).or_insert(owner);
                self.nested
                    .entry((owner_hash, inner))
                    .or_insert_with(|| file.clone());
            }
        }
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

    /// Adds `change` to the file at `path`, after the ones already there. A
    /// whole record (`Change::Record`) takes the file's place instead, over
    /// any added before it.
    pub fn add_change(&mut self, path: &str, change: Change) {
        self.paths
            .entry(crate::path_lookup::md5(path.as_bytes()))
            .or_insert_with(|| path.to_owned());
        if let Change::Record(source) = change {
            self.records
                .insert(crate::path_lookup::md5(path.as_bytes()), source);
            return;
        }
        self.edits
            .entry(crate::path_lookup::md5(path.as_bytes()))
            .or_default()
            .push((path.to_owned(), change));
    }

    /// Marks `path` as changed only when the installed game has it (OpenKH's
    /// `required: true`): no mod's file or change for it is ever a file
    /// added to the game.
    pub fn require_installed(&mut self, path: &str) {
        self.required
            .insert(crate::path_lookup::md5(path.as_bytes()));
    }

    /// How many files are replaced or edited.
    pub fn len(&self) -> usize {
        self.originals.len() + self.remastered.len() + self.edits.len() + self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The HD pictures the mods have for the file whose path hashes to
    /// `name_hash`: each one's name from that file (lowercase, `/` between
    /// folders) and its source, in the order a mod tool lists them.
    fn pictures_for(&self, name_hash: &[u8; 16]) -> Vec<(String, &Source)> {
        let mut found: Vec<(String, &Source)> = self
            .remastered
            .iter()
            .chain(&self.nested)
            .filter(|((hash, _), _)| hash == name_hash)
            .map(|((_, name), source)| (name.clone(), source))
            .collect();
        // As the tools' folder listing gives them: a folder's files by
        // name (capitals aside), then its folders' files.
        found.sort_by_cached_key(|(name, _)| {
            let (folder, file) = name.rsplit_once('/').unwrap_or(("", name));
            (
                name.matches('/').count(),
                folder.to_ascii_uppercase(),
                file.to_ascii_uppercase(),
            )
        });
        // (OpenKH's own fix: pictures named `-N` in number order, `.dds`
        // before `.png`, when there are more than ten.)
        let has =
            |found: &[(String, &Source)], name: &str| found.iter().position(|(n, _)| n == name);
        if has(&found, "-10.dds").is_some() || has(&found, "-10.png").is_some() {
            let (mut dds, mut png) = (Vec::new(), Vec::new());
            for i in 0..found.len() {
                if has(&found, &format!("-{i}.dds")).is_some() {
                    dds.push(format!("-{i}.dds"));
                } else if has(&found, &format!("-{i}.png")).is_some() {
                    png.push(format!("-{i}.png"));
                }
            }
            let mut ordered = Vec::with_capacity(found.len());
            for name in dds.iter().chain(&png) {
                if let Some(at) = has(&found, name) {
                    ordered.push(found.remove(at));
                }
            }
            ordered.extend(found);
            found = ordered;
        }
        found
    }
}

static ACTIVE: RwLock<Option<Arc<ModFiles>>> = RwLock::new(None);
/// Files already warned about (one line each, not one a read).
static WARNED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Every part of a mod left out since the last `take_left_out`, newest
/// last: what a checker, or a screen that tells the player, reads.
static LEFT_OUT: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Tells that a mod's file or change was left out: a line on the log, once
/// for each `name`, and a line kept for `take_left_out` every time.
fn left_out(what: &str, name: String, error: &dyn std::fmt::Display) {
    if let Ok(mut kept) = LEFT_OUT.lock()
        && kept.len() < 10_000
    {
        kept.push(format!("{name}: {error}"));
    }
    if let Ok(mut warned) = WARNED.lock()
        && !warned.contains(&name)
    {
        eprintln!("{what}: {name}: {error}");
        warned.push(name);
    }
}

/// The parts of mods left out since the last call (a file that could not be
/// read, a change that could not be made, a file the game's own stood in
/// for), each as `what: why`.
pub fn take_left_out() -> Vec<String> {
    LEFT_OUT
        .lock()
        .map(|mut kept| std::mem::take(&mut *kept))
        .unwrap_or_default()
}

/// Counts the tables set (`set`), so what was worked out for one table is
/// not used for the next.
static GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The paths the current table brings that no installed package has, by
/// digest (`set_added`), with the table's count.
type Added = (u64, Arc<std::collections::HashSet<[u8; 16]>>);
static ADDED: RwLock<Option<Added>> = RwLock::new(None);

/// The files every read of this process uses from now on; None or an empty
/// table: the installed game's own.
pub fn set(files: Option<ModFiles>) {
    let files = files.filter(|f| !f.is_empty()).map(Arc::new);
    if let Ok(mut active) = ACTIVE.write() {
        *active = files;
        GENERATION.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
}

/// The table's count and every path it brings a file or changes for, by
/// digest; None with no mods on.
pub(crate) fn provided() -> Option<(u64, Vec<[u8; 16]>)> {
    let active = active()?;
    let mut hashes: Vec<[u8; 16]> = active
        .originals
        .keys()
        .chain(active.edits.keys())
        .chain(active.records.keys())
        .filter(|hash| !active.required.contains(*hash))
        .copied()
        .collect();
    hashes.sort_unstable();
    hashes.dedup();
    Some((GENERATION.load(std::sync::atomic::Ordering::SeqCst), hashes))
}

/// Which of the table's paths no installed package has (the index opener
/// works this out, `ProbeSource::open_index`).
pub(crate) fn set_added(generation: u64, added: std::collections::HashSet<[u8; 16]>) {
    if let Ok(mut slot) = ADDED.write() {
        *slot = Some((generation, Arc::new(added)));
    }
}

/// Whether the file whose path hashes to `name_hash` is one an enabled mod
/// adds to the game: no package has it, and it is read from the mod alone.
pub fn is_added(name_hash: &[u8; 16]) -> bool {
    if AS_INSTALLED.get() {
        return false;
    }
    listed_added(name_hash)
}

/// Whether the file whose path hashes to `name_hash` is listed as one an
/// enabled mod adds, mods set aside or not. Its record in the first index
/// sits on another file's bytes (`ProbeSource::open_index`), so with mods
/// set aside it is not there at all, rather than that other file.
pub fn listed_added(name_hash: &[u8; 16]) -> bool {
    let generation = GENERATION.load(std::sync::atomic::Ordering::SeqCst);
    ADDED.read().is_ok_and(|slot| {
        slot.as_ref()
            .is_some_and(|(of, added)| *of == generation && added.contains(name_hash))
    })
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
            left_out(
                "Mod file skipped (the game's own is used)",
                file.describe(),
                &e,
            );
            None
        }
    }
}

/// Whether an enabled mod replaces the whole file whose path hashes to
/// `name_hash`.
pub fn replaces(name_hash: &[u8; 16]) -> bool {
    active().is_some_and(|a| a.originals.contains_key(name_hash))
}

/// The file whose path hashes to `name_hash` when the installed game has
/// none and an enabled mod brings it: the mod's file, or the file its
/// changes build from nothing (an OpenKH `binarc` of a new archive), with
/// every change made. A mod's new model, motion set, sound or archive is
/// read this way.
pub fn added(name_hash: &[u8; 16], limit: u32) -> Option<Vec<u8>> {
    let has_changes = active()?.edits.contains_key(name_hash);
    match original(name_hash, limit) {
        Some(bytes) => Some(edited(name_hash, &bytes, limit).unwrap_or(bytes)),
        None if has_changes => edited(name_hash, &[], limit),
        None => None,
    }
}

/// Whether an enabled mod brings a file for a path, whole or by changes.
pub fn provides(name_hash: &[u8; 16]) -> bool {
    active().is_some_and(|a| {
        a.originals.contains_key(name_hash)
            || a.edits.contains_key(name_hash)
            || a.records.contains_key(name_hash)
    })
}

/// Whether an enabled mod may add the file for a path the installed game
/// lacks: it brings one, and does not keep it to an installed file
/// (`ModFiles::require_installed`).
pub fn adds(name_hash: &[u8; 16]) -> bool {
    provides(name_hash) && active().is_some_and(|a| !a.required.contains(name_hash))
}

/// The most a whole stored record of a mod (`Change::Record`) may hold:
/// the file and every HD picture of it.
const RECORD_LIMIT: u64 = 1 << 30;

/// A stored package record's file and HD pictures (`Change::Record`),
/// decoded as the installed packages are, with no mod applied to them. The
/// file is at most `limit` bytes.
pub fn decode_record(
    record: &[u8],
    limit: u32,
) -> std::io::Result<(Vec<u8>, Vec<crate::replacement_payload::ReplacementSample>)> {
    as_installed(|| {
        let entry = crate::HedEntry {
            name_hash: [0; 16],
            package_offset: 0,
            stored_length: u32::try_from(record.len()).map_err(|_| {
                std::io::Error::new(std::io::ErrorKind::InvalidData, "the record is over 4 GB")
            })?,
            original_length: 0,
        };
        let mut reader = std::io::Cursor::new(record);
        let file =
            crate::original_payload::read_original_limited(&mut reader, &entry, limit)?.bytes;
        let pictures = crate::replacement_payload::read_all_replacements(&mut reader, &entry)?;
        Ok((file, pictures))
    })
}

/// The enabled mods' whole stored record for the file whose path hashes to
/// `name_hash`, decoded: its bytes (at most `limit`) and HD pictures. None
/// when no mod brings one; a warning and None when it cannot be read.
fn raw_record(
    name_hash: &[u8; 16],
    limit: u32,
) -> Option<(Vec<u8>, Vec<crate::replacement_payload::ReplacementSample>)> {
    let active = active()?;
    let source = active.records.get(name_hash)?;
    match source
        .read(RECORD_LIMIT)
        .and_then(|bytes| decode_record(&bytes, limit))
    {
        Ok(decoded) => Some(decoded),
        Err(e) => {
            left_out(
                "Mod file skipped (the game's own is used)",
                source.describe(),
                &e,
            );
            None
        }
    }
}

/// The enabled mods' bytes for the file whose path hashes to `name_hash`.
/// A whole stored record (`Change::Record`) stands over any other mod's
/// file for it, as OpenKH's EgsTools writes a `raw` file over the rest.
pub fn original(name_hash: &[u8; 16], limit: u32) -> Option<Vec<u8>> {
    let active = active()?;
    if active.records.contains_key(name_hash) {
        return raw_record(name_hash, limit).map(|(bytes, _)| bytes);
    }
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
        // (An entry of no size is an empty slot, whatever lies where it
        // points: the game's motion sets fill unused slots that way.)
        if size == 0 {
            continue;
        }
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
    // (A whole stored record is the file as it ends up: OpenKH writes it
    // over everything the other methods made.)
    if active.records.contains_key(name_hash) {
        return None;
    }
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
                left_out("Mod change skipped", format!("edits to {path}"), &e);
            }
        }
    }
    out
}

/// Whether an enabled mod has HD pictures for the file whose path hashes
/// to `name_hash`.
pub fn has_pictures(name_hash: &[u8; 16]) -> bool {
    active().is_some_and(|a| {
        a.records.contains_key(name_hash)
            || a.remastered
                .keys()
                .chain(a.nested.keys())
                .any(|(hash, _)| hash == name_hash)
    })
}

/// The HD pictures a patched package would hold for the file whose path
/// hashes to `name_hash`, as the PC mod tools build it (OpenKH's
/// EgsTools.ReplaceRemasteredAssets; KHPCPatchManager uses the same code).
/// `installed` are the file's own pictures (none for a file a mod adds);
/// `new_file` is the file as the mods leave it, when they change it.
///
/// A file the mods leave alone keeps its pictures, each replaced by the
/// mod's picture of the same name. A changed file is scanned for where its
/// pictures are (`hd_asset_scan`): the list is cut or grown to that count
/// (new ones named `-N.dds`), the mod's pictures fill it in the tools'
/// listing order when there are enough of them (by name otherwise), and
/// each takes the offset the scan found for its place, which is how the
/// game finds it.
pub fn patched_pictures(
    name_hash: &[u8; 16],
    new_file: Option<&[u8]>,
    installed: Vec<crate::replacement_payload::ReplacementSample>,
    limit: u32,
) -> Vec<crate::replacement_payload::ReplacementSample> {
    use crate::replacement_payload::{ReplacementMetadata, ReplacementSample};
    let Some(active) = active() else {
        return installed;
    };
    // A whole stored record brings the file's pictures as they are, in
    // place of the installed ones and of any other mod's.
    if active.records.contains_key(name_hash) {
        return raw_record(name_hash, MOD_RECORD_FILE_LIMIT).map_or(installed, |(_, p)| p);
    }
    let pictures = active.pictures_for(name_hash);
    if pictures.is_empty() {
        return installed;
    }
    let record_name = |sample: &ReplacementSample| -> String {
        let name = &sample.metadata.name_bytes;
        let end = name.iter().position(|&b| b == 0).unwrap_or(name.len());
        String::from_utf8_lossy(&name[..end])
            .to_ascii_lowercase()
            .replace('\\', "/")
    };
    // A mod's picture by a record's name: the whole name, or its last part
    // when the mod keeps it beside the others.
    let find = |name: &str| -> Option<&Source> {
        let last = name.rsplit('/').next().unwrap_or(name);
        pictures
            .iter()
            .find(|(n, _)| n == name)
            .or_else(|| pictures.iter().find(|(n, _)| n == last))
            .map(|(_, source)| *source)
    };
    let scan =
        new_file.and_then(|bytes| crate::hd_asset_scan::scan(active.paths.get(name_hash)?, bytes));
    let mut headers: Vec<(String, Option<usize>)> = installed
        .iter()
        .enumerate()
        .map(|(i, sample)| (record_name(sample), Some(i)))
        .collect();
    if let Some(scan) = &scan {
        headers.truncate(scan.count);
        while headers.len() < scan.count.min(4096) {
            headers.push((format!("-{}.dds", headers.len()), None));
        }
    }
    let by_listing = scan.is_some() && pictures.len() >= headers.len();
    let mut out = Vec::with_capacity(headers.len());
    for (i, (header_name, old)) in headers.iter().enumerate() {
        let filename = if by_listing {
            pictures[i].0.clone()
        } else {
            header_name.clone()
        };
        let old_metadata = old.map(|k| &installed[k].metadata);
        let old_offset = old_metadata.map_or(0, |m| m.original_asset_offset);
        let offset = scan
            .as_ref()
            .and_then(|scan| scan.offsets.get(i).copied())
            .unwrap_or(old_offset);
        let mut name_bytes = [0u8; 32];
        for (to, from) in name_bytes.iter_mut().zip(filename.bytes()) {
            *to = from;
        }
        let modded = find(&filename).and_then(|source| {
            let mut bytes = read(source, u64::from(limit))?;
            bytes.truncate(png_end(&bytes).unwrap_or(bytes.len()));
            Some(bytes)
        });
        // Else the installed picture of that name, as it is.
        let kept = || {
            installed
                .iter()
                .find(|sample| record_name(sample) == filename)
        };
        let (bytes, declared, padding, source_metadata) = match modded {
            Some(bytes) => {
                let declared = bytes.len() as u32;
                (bytes, declared, false, old_metadata)
            }
            None => match kept() {
                Some(sample) => (
                    sample.bytes.clone(),
                    sample.metadata.declared_decompressed_length,
                    sample.metadata.uncompressed_padding_retained,
                    Some(&sample.metadata),
                ),
                None => (Vec::new(), 0, false, old_metadata),
            },
        };
        out.push(ReplacementSample {
            metadata: ReplacementMetadata {
                ordinal: i as u32,
                name_bytes,
                declared_offset: source_metadata.map_or(0, |m| m.declared_offset),
                original_asset_offset: offset,
                declared_decompressed_length: declared,
                compression_tag: source_metadata.map_or(-1, |m| m.compression_tag),
                package_offset: source_metadata.map_or(0, |m| m.package_offset),
                padded_stored_length: source_metadata
                    .map_or(bytes.len() as u64, |m| m.padded_stored_length),
                compressed_bytes_consumed: source_metadata
                    .and_then(|m| m.compressed_bytes_consumed),
                uncompressed_padding_retained: padding,
            },
            bytes,
        });
    }
    out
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
