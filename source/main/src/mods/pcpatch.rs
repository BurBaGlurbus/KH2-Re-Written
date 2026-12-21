//! `.kh2pcpatch` files (docs/mods.md): the patches KHPCPatchManager makes
//! for the PC release, dropped into the mods folder like a `.kh2mod` and
//! read in place. [rewrite design; the layout is KHPCPatchManager's]
//!
//! A patch is a ZIP archive with one folder per package of the game it
//! changes (`kh2_first`, `kh2_second`, ...). Inside each, `original/<game
//! path>` replaces that file and `remastered/<game path>/<picture name>`
//! one of the HD pictures stored after it (the names the package gives
//! them, such as `US_title_2ld7.png`): the same two kinds of change a
//! `.kh2mod`'s `files/` holds. The package folder only says where the file
//! was; the game finds it by its path. A patch has no name, author or logo
//! of its own, so the Mods screen shows its file name. Folders for another
//! game (`kh1_`, `bbs_`, `recom_`, `kh3d_` and the like) are left out and
//! counted.
use super::{Contents, Entry, Mod, ModFile, NAME_CHARS, clean, own_path};
use data::mod_files::{Source, Target};
use data::zip_archive;
use std::fs;
use std::io;
use std::path::Path;

/// A KHPCPatchManager patch's file extension.
pub const EXTENSION: &str = "kh2pcpatch";

/// The mod a `.kh2pcpatch` holds.
pub(super) fn read(id: String, archive: &Path) -> Entry {
    let listed =
        fs::File::open(archive).and_then(|file| zip_archive::list(&mut io::BufReader::new(file)));
    let entries = match listed {
        Ok(entries) => entries,
        Err(e) => {
            return Entry::Broken {
                id,
                why: format!("This patch could not be read: {e}."),
            };
        }
    };
    let mut contents = Contents::new();
    let (mut other_game, mut unknown) = (0usize, 0usize);
    for entry in entries {
        if entry.name.ends_with('/') {
            continue;
        }
        let Some(path) = own_path(&entry.name) else {
            unknown += 1;
            continue;
        };
        let Some((package, rest)) = path.split_once('/') else {
            unknown += 1;
            continue;
        };
        if !package.to_ascii_lowercase().starts_with("kh2_") {
            other_game += 1;
            continue;
        }
        contents.push((
            rest.to_owned(),
            Source::Packed {
                archive: archive.to_path_buf(),
                entry,
            },
        ));
    }
    let mut files = Vec::new();
    for (path, source) in contents {
        let target = match path.split_once('/') {
            Some((kind, rest)) if kind.eq_ignore_ascii_case("original") => {
                Target::of(rest).filter(|t| matches!(t, Target::Original { .. }))
            }
            Some((kind, _)) if kind.eq_ignore_ascii_case("remastered") => Target::of(&path),
            _ => None,
        };
        match target {
            Some(target) => files.push(ModFile { target, source }),
            None => unknown += 1,
        }
    }
    let mut warnings = Vec::new();
    if other_game > 0 {
        warnings.push(format!(
            "{other_game} of its files are for another game in the collection and are left out."
        ));
    }
    if unknown > 0 {
        warnings.push(format!(
            "{unknown} of its files are outside `original` and `remastered` and are left out."
        ));
    }
    if files.is_empty() && warnings.is_empty() {
        warnings.push("The patch changes no files.".to_owned());
    }
    let shown = Path::new(&id)
        .file_stem()
        .map_or_else(|| id.clone(), |s| s.to_string_lossy().into_owned());
    Entry::Mod(Box::new(Mod {
        name: clean(&shown, NAME_CHARS, false),
        id,
        place: archive.to_path_buf(),
        packed: true,
        openkh: false,
        format: 1,
        author: String::new(),
        version: String::new(),
        description: "A patch for the PC release (.kh2pcpatch, made with KHPCPatchManager)."
            .to_owned(),
        logo: None,
        enabled_by_default: true,
        dependencies: Vec::new(),
        files,
        edits: Vec::new(),
        creations: Vec::new(),
        spells: Vec::new(),
        items: Vec::new(),
        enemies: Vec::new(),
        models: Vec::new(),
        code: None,
        assets: Vec::new(),
        optional: Vec::new(),
        required: Vec::new(),
        never_run: 0,
        warnings,
    }))
}
