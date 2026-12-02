//! Checks every mod in a mods folder against the installed game, with no
//! play: each file a mod replaces, each change it makes inside a file and
//! each HD picture is read through the same package hooks the game uses and
//! then through the game's own readers (BAR tables, models, model textures,
//! motions and their triggers, pictures, sequences, layouts, AI scripts,
//! spawn sets, area scripts, events, effects). A reader that takes the
//! installed file but refuses the mod's is a gap in this game, whatever the
//! mod: the report groups those by reader and message, so one line stands
//! for every mod with the same trouble. Prints names, counts and messages
//! only, never file bytes.
//!
//! Each file is then loaded as the game loads it (`loads`): a model with
//! its textures and HD pictures bound, a motion set posed on the model
//! beside it, an object's effects, face and sounds, HUD and menu sheets,
//! sound banks, the object list. A load the game makes of its own file and
//! cannot make of the mod's is a gap too.
//!
//! cargo run -p main --release --example mod_check --locked -- <Steam-root> <manifest> <mods folder> [--all]
//!
//! `--all` also lists the readers that refuse both the installed file and
//! the mod's (what the game does not read yet either way).
use data::mod_files::{self, ModFiles, Source, Target};
use data::path_lookup::Library;
use data::probe_source::ProbeSource;
use kh2rw::mods::{self, Entry, Mod, State};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;

/// A big file's bound (the largest installed files are under this).
const LIMIT: u32 = 512 << 20;

/// What one part of a file is to its reader: where it is (entry type, name
/// and which of that name), and whether it read.
type Parts = BTreeMap<(u16, String, usize), Result<(), String>>;

fn guarded(read: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(read)) {
        Ok(result) => result,
        Err(_) => Err("the reader PANICKED (this would crash the game)".to_owned()),
    }
}

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// What one load of a file came to: a count worth telling (HD pictures
/// that bound nothing, motions that fit another skeleton), or why it
/// failed.
type Load = Result<usize, String>;

/// `path` loaded as the game loads a file of its kind, with whichever mods
/// are set: each load by name. Empty for a kind with no loader tried, or a
/// path nothing has.
/// (`library`: one opened with those mods set, so it lists what they add.)
fn loads(
    source: &ProbeSource,
    library: &std::cell::RefCell<Library>,
    path: &str,
) -> BTreeMap<&'static str, Load> {
    use data::model_inspection::read_model_at;
    let mut out = BTreeMap::new();
    let caught = |load: &dyn Fn() -> Load| -> Load {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(load)) {
            Ok(result) => result,
            Err(_) => Err("the loader PANICKED (this would crash the game)".to_owned()),
        }
    };
    let Some(found) = library.borrow().find(path) else {
        return out;
    };
    let at = (found.index, found.ordinal, found.name_hash);
    let lower = path.to_ascii_lowercase();
    let read = std::cell::OnceCell::new();
    let archive = || -> Result<&Vec<u8>, String> {
        read.get_or_init(|| library.borrow_mut().read_limited(path, LIMIT).map_err(text))
            .as_ref()
            .map_err(Clone::clone)
    };
    if lower.ends_with(".mdlx") {
        out.insert(
            "model, as the game loads it",
            caught(&|| {
                // (An archive with no model in it, the game's or a mod's
                // way of taking an object out of sight, has none to load.)
                let holds_model = data::bar::read_bar(archive()?).is_ok_and(|t| {
                    t.entries
                        .iter()
                        .any(|e| e.entry_type == 4 && e.offset >= 0 && e.size != 0)
                });
                if !holds_model {
                    return Ok(0);
                }
                let models = read_model_at(source, at.0, at.1, at.2).map_err(text)?;
                // (An object archive with no model has nothing to load.)
                let Some(textures) = models.first().and_then(|m| m.textures.as_ref()) else {
                    return Ok(0);
                };
                Ok(textures.links.unmatched_replacement_ordinals.len())
            }),
        );
    }
    if lower.ends_with(".mset") && archive().is_ok_and(|b| b.starts_with(b"BAR\x01")) {
        // The model beside the set, when there is one, poses each motion.
        let model = format!("{}.mdlx", &path[..path.len() - 5]);
        let bones = library
            .borrow()
            .find(&model)
            .and_then(|f| read_model_at(source, f.index, f.ordinal, f.name_hash).ok())
            .and_then(|mut models| (!models.is_empty()).then(|| models.remove(0).skinning.bones));
        out.insert(
            "motion set, each motion posed on its model",
            caught(&|| {
                let bytes = archive()?;
                let table = data::bar::read_bar(bytes).map_err(text)?;
                let mut other_skeleton = 0;
                for (slot, entry) in table.entries.iter().enumerate() {
                    if entry.offset <= 0 || entry.size == 0 {
                        continue;
                    }
                    let Some(anb) = bytes
                        .get(entry.offset as usize..entry.offset as usize + entry.size as usize)
                        .filter(|b| b.starts_with(b"BAR\x01"))
                    else {
                        continue;
                    };
                    let holds_motion = data::bar::read_bar(anb)
                        .is_ok_and(|t| t.entries.iter().any(|e| e.entry_type == 9 && e.size > 0));
                    if !holds_motion {
                        continue;
                    }
                    let motion = data::motion::read_anb(anb, slot)
                        .map_err(|e| format!("a motion does not read: {e}"))?
                        .motion;
                    let Some(bones) = bones.as_ref().filter(|_| motion.raw.is_none()) else {
                        continue;
                    };
                    if motion.bone_count != bones.len() {
                        other_skeleton += 1;
                    }
                    let (start, ..) = motion.frame_window().map_err(text)?;
                    data::motion_eval::evaluate_shared(bones, &motion, start, bones.len())
                        .map_err(|e| format!("a motion does not pose its model: {e}"))?;
                }
                Ok(other_skeleton)
            }),
        );
    }
    if lower.contains(".a.") {
        let table = archive().and_then(|b| data::bar::read_bar(b).map_err(text));
        let has = |kind: u16, name: Option<&[u8; 4]>| {
            table.as_ref().is_ok_and(|t| {
                t.entries.iter().any(|e| {
                    e.entry_type == kind && e.size > 0 && name.is_none_or(|n| &e.name_bytes == n)
                })
            })
        };
        if has(18, None) {
            out.insert(
                "effects, with their HD pages",
                caught(&|| {
                    visual::effects::load_pax(source, at.0, at.1, at.2)
                        .map(|_| 0)
                        .map_err(text)
                }),
            );
        }
        if has(24, Some(b"face")) && has(25, Some(b"face")) {
            out.insert(
                "face picture",
                caught(&|| {
                    visual::hud::load(source, at.0, at.1, at.2, b"face")
                        .map(|_| 0)
                        .map_err(text)
                }),
            );
        }
        out.insert(
            "sounds kept with the file",
            caught(&|| {
                let kept = library
                    .borrow_mut()
                    .read_map_replacements(path)
                    .map_err(text)?;
                for sample in kept.iter().filter(|r| {
                    r.metadata.name_bytes.starts_with(b"se/")
                        || r.metadata.name_bytes.starts_with(b"voice/")
                }) {
                    data::scd::read(&sample.bytes).map_err(text)?;
                }
                Ok(0)
            }),
        );
    }
    if lower.ends_with(".scd") {
        out.insert(
            "sound bank",
            caught(&|| {
                visual::sound::load_bank(source, at.0, at.1, at.2, None)
                    .map(|_| 0)
                    .map_err(text)
            }),
        );
    }
    if lower.ends_with(".2dd") {
        out.insert(
            "HUD sheets, with their HD pictures",
            caught(&|| {
                let bytes = archive()?;
                let table = data::bar::read_bar(bytes).map_err(text)?;
                let mut seen: HashMap<[u8; 4], usize> = HashMap::new();
                for entry in table.entries.iter().filter(|e| e.entry_type == 25) {
                    let nth = seen.entry(entry.name_bytes).or_default();
                    let name = entry.name_bytes;
                    visual::hud::load_nth(source, at.0, at.1, at.2, &name, Some(*nth))
                        .map_err(|e| format!("sheet {}: {e}", String::from_utf8_lossy(&name)))?;
                    *nth += 1;
                }
                Ok(0)
            }),
        );
    }
    if lower.ends_with(".2ld") {
        out.insert(
            "menu, with its HD pictures",
            caught(&|| {
                visual::menu_screen::load(source, at.0, at.1, at.2)
                    .map(|_| 0)
                    .map_err(text)
            }),
        );
    }
    if lower.starts_with("msg/") && lower.ends_with(".bar") && !lower.contains("font") {
        out.insert(
            "messages",
            caught(&|| {
                let bytes = archive()?;
                let table = data::bar::read_bar(bytes).map_err(text)?;
                for entry in table
                    .entries
                    .iter()
                    .filter(|e| e.entry_type == 2 && e.size > 0)
                {
                    let at = entry.offset as usize;
                    let messages = bytes
                        .get(at..at + entry.size as usize)
                        .ok_or("a message entry runs past the file")?;
                    data::message::read_messages(messages).map_err(text)?;
                }
                Ok(0)
            }),
        );
    }
    if lower.ends_with(".imd") {
        out.insert(
            "picture, as a menu loads it",
            caught(&|| {
                visual::menu_screen::load_imgd(source, at.0, path)
                    .map(|_| 0)
                    .map_err(text)
            }),
        );
    }
    if lower.ends_with("00objentry.bin") {
        out.insert(
            "object list",
            caught(&|| data::objentry::read(archive()?).map(|_| 0).map_err(text)),
        );
    }
    out
}

/// One BAR entry through its reader, by its type; None when no reader is
/// tried for that type.
fn read_entry(kind: u16, bytes: &[u8]) -> Option<(&'static str, Result<(), String>)> {
    let done =
        |name: &'static str, read: &dyn Fn() -> Result<(), String>| Some((name, guarded(read)));
    if bytes.is_empty() {
        return None;
    }
    if bytes.starts_with(b"BAR\x01") {
        let holds_motion = data::bar::read_bar(bytes)
            .is_ok_and(|t| t.entries.iter().any(|e| e.entry_type == 9 && e.size > 0));
        if holds_motion {
            return done("motion", &|| {
                data::motion::read_anb(bytes, 0).map(|_| ()).map_err(text)
            });
        }
        return done("inner archive", &|| {
            data::bar::read_bar(bytes).map(|_| ()).map_err(text)
        });
    }
    match kind {
        3 => done("AI script", &|| {
            data::bdscript::Program::read(bytes)
                .map(|_| ())
                .map_err(text)
        }),
        // (A map's model, type 2 at its header, has its own reader.)
        4 if bytes.get(0x90..0x94) == Some(&[2, 0, 0, 0]) => done("map model", &|| {
            data::room_geometry::read(bytes).map(|_| ()).map_err(text)
        }),
        4 => done("model", &|| {
            data::model_geometry::read_geometry(bytes)
                .map(|_| ())
                .map_err(text)
        }),
        7 => done("model texture", &|| {
            data::model_texture_pixels::decode_images(bytes)
                .map(|_| ())
                .map_err(text)
        }),
        9 => done("motion", &|| {
            data::motion::read_interpolated(bytes)
                .map(|_| ())
                .map_err(text)
        }),
        12 => done("spawn set", &|| {
            data::ard::spawn_set(bytes)
                .map(|_| ())
                .map_err(|e| e.0.to_owned())
        }),
        13 => done("area script", &|| {
            data::ard::program_ids(bytes)
                .map(|_| ())
                .map_err(|e| e.0.to_owned())
        }),
        16 => done("motion triggers", &|| {
            data::motion_trigger::read(bytes).map(|_| ()).map_err(text)
        }),
        18 => done("effect", &|| {
            data::object_effect::read_pax(bytes)
                .map(|_| ())
                .map_err(text)
        }),
        22 => done("event", &|| {
            data::event_script::read(bytes).map(|_| ()).map_err(text)
        }),
        24 => done("picture", &|| {
            data::image_structure::read_imgd_header(bytes)
                .map(|_| ())
                .map_err(text)
        }),
        25 => done("sequence", &|| {
            data::sprite_sequence::read(bytes).map(|_| ()).map_err(text)
        }),
        28 => done("layout", &|| {
            data::menu_layout::read_layd(bytes)
                .map(|_| ())
                .map_err(text)
        }),
        29 => done("picture pack", &|| {
            for picture in data::menu_layout::read_imgz(bytes).map_err(text)? {
                data::image_structure::read_imgd_header(picture).map_err(text)?;
            }
            Ok(())
        }),
        _ => None,
    }
}

/// Every part of `bytes` a reader is tried on.
fn parts(bytes: &[u8]) -> Parts {
    let mut out = Parts::new();
    if !bytes.starts_with(b"BAR\x01") {
        return out;
    }
    let table = match guarded(|| data::bar::read_bar(bytes).map(|_| ()).map_err(text)) {
        Ok(()) => data::bar::read_bar(bytes).expect("read a moment ago"),
        Err(e) => {
            out.insert((0, "archive".to_owned(), 0), Err(e));
            return out;
        }
    };
    out.insert((0, "archive".to_owned(), 0), Ok(()));
    let mut seen: HashMap<(u16, [u8; 4]), usize> = HashMap::new();
    for entry in &table.entries {
        let nth = seen
            .entry((entry.entry_type, entry.name_bytes))
            .or_default();
        let this = *nth;
        *nth += 1;
        if entry.offset < 0 {
            continue;
        }
        let Some(slice) =
            bytes.get(entry.offset as usize..entry.offset as usize + entry.size as usize)
        else {
            continue;
        };
        if let Some((reader, result)) = read_entry(entry.entry_type, slice) {
            let name = String::from_utf8_lossy(&entry.name_bytes)
                .trim_end_matches('\0')
                .to_owned();
            out.insert((entry.entry_type, format!("{reader} {name}"), this), result);
        }
    }
    out
}

/// What the check found, grouped: a line of the report and the files it
/// was seen in.
#[derive(Default)]
struct Report {
    groups: BTreeMap<String, BTreeSet<String>>,
}

impl Report {
    fn add(&mut self, line: String, file: &str) {
        self.groups.entry(line).or_default().insert(file.to_owned());
    }

    fn print(&self, heading: &str) {
        if self.groups.is_empty() {
            return;
        }
        println!("  {heading}");
        let mut lines: Vec<_> = self.groups.iter().collect();
        lines.sort_by_key(|(_, files)| std::cmp::Reverse(files.len()));
        for (line, files) in lines {
            let examples: Vec<&str> = files.iter().take(3).map(String::as_str).collect();
            println!(
                "    {} file(s): {line}   e.g. {}",
                files.len(),
                examples.join(", ")
            );
        }
    }
}

fn only(m: &Mod, with_edits: bool) -> ModFiles {
    let mut one = m.clone();
    if !with_edits {
        one.edits.clear();
    }
    let mut state = State::default();
    state.enabled.insert(one.id.clone(), true);
    mods::active_files(&[Entry::Mod(Box::new(one))], &state).0
}

fn reader_of(part: &str) -> &str {
    part.rsplit_once(' ').map_or(part, |(reader, _)| reader)
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 3 {
        return Err("usage: mod_check <Steam-root> <manifest> <mods folder> [--all]".into());
    }
    let all = args.iter().any(|a| a == "--all");
    let source = ProbeSource::bind_session(&PathBuf::from(&args[0]), &PathBuf::from(&args[1]))?;
    source.verify_full_source()?;
    let known = mods::known_files(&source).ok_or("the package indexes could not be opened")?;
    let mut library = Library::open(&source)?;
    let mut everything = Report::default();
    let mut telling = Report::default();
    // What the Mods screen would say about each mod, with the numbers and
    // examples taken out so the same note from many mods is one line.
    let mut notes = Report::default();
    let general = |note: &str| -> String {
        let note = note.split(", e.g.").next().unwrap_or(note);
        let mut out = String::new();
        let mut in_number = false;
        for c in note.chars() {
            if c.is_ascii_digit() {
                if !in_number {
                    out.push('N');
                }
                in_number = true;
            } else {
                in_number = false;
                out.push(c);
            }
        }
        out
    };
    let (mut mods_seen, mut mods_clean) = (0usize, 0usize);
    let mut mods_by_gap: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for entry in mods::scan(&PathBuf::from(&args[2])) {
        use std::io::Write;
        let _ = std::io::stdout().flush();
        let m = match entry {
            Entry::Broken { id, why } => {
                println!("{id}: NOT A MOD HERE: {why}");
                notes.add(format!("not a mod here: {}", general(&why)), &id);
                continue;
            }
            Entry::Mod(m) => m,
        };
        mods_seen += 1;
        for warning in &m.warnings {
            notes.add(general(warning), &m.name);
        }
        println!(
            "{} ({}): {} files, {} changes inside files",
            m.name,
            m.id,
            m.files.len(),
            m.edits.len()
        );
        for warning in &m.warnings {
            println!("  note: {warning}");
        }
        let (mut gaps, mut both, mut fine) = (Report::default(), Report::default(), 0usize);
        let mut unchecked: BTreeMap<String, usize> = BTreeMap::new();
        let in_game = |path: &str| known.contains(&data::path_lookup::md5(path.as_bytes()));

        // Whole files: the mod's against the installed one, part by part.
        // A file the game does not have is the mod's own (read through the
        // same hooks); an HD picture belongs to the file its path starts
        // with.
        let mut originals: BTreeSet<String> = BTreeSet::new();
        let mut pictures: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut added = BTreeSet::new();
        let mut homeless = 0usize;
        let brought: BTreeSet<&str> = m
            .files
            .iter()
            .filter(|f| matches!(f.target, Target::Original { .. }))
            .map(|f| f.target.path())
            .chain(m.edits.iter().map(|e| e.path.as_str()))
            .collect();
        for f in &m.files {
            match &f.target {
                Target::Original { path } => {
                    if !in_game(path) {
                        added.insert(path.clone());
                    }
                    originals.insert(path.clone());
                }
                Target::Remastered { path, name } => {
                    let parts: Vec<&str> = path.split('/').collect();
                    let owner = (1..=parts.len()).rev().find_map(|n| {
                        let file = parts[..n].join("/");
                        (in_game(&file) || brought.contains(file.as_str())).then_some((file, n))
                    });
                    match owner {
                        Some((file, n)) => {
                            let inner: Vec<&str> =
                                parts[n..].iter().copied().chain([name.as_str()]).collect();
                            pictures.entry(file).or_default().push(inner.join("/"));
                        }
                        None => homeless += 1,
                    }
                }
            }
        }
        for e in &m.edits {
            if !in_game(&e.path) {
                added.insert(e.path.clone());
            }
            originals.insert(e.path.clone());
        }
        let mut absent = 0usize;
        let mut passed_over: BTreeSet<&String> = BTreeSet::new();
        for path in &originals {
            // A copy of one of the game's own files (`type: internal`) that
            // this install does not have (another region's): OpenKH passes
            // it over.
            let absent_copy = m.files.iter().any(|f| {
                f.target.path() == path
                    && matches!(&f.target, Target::Original { .. })
                    && matches!(&f.source, Source::Installed(from) if !in_game(from))
            });
            // Changes inside a file this install does not have, with no
            // whole file from the mod to make them in: OpenKH passes those
            // over too (`needToCopyOriginalFile` finds nothing to change).
            let nothing_to_change = !in_game(path)
                && !m
                    .files
                    .iter()
                    .any(|f| matches!(&f.target, Target::Original { path: p } if p == path));
            if absent_copy || nothing_to_change {
                absent += 1;
                passed_over.insert(path);
                continue;
            }
            mod_files::set(None);
            let installed = library.read_limited(path, LIMIT).map_err(|e| e.to_string());
            // The mod's whole-file replacement, then each change inside it,
            // one by one so a change that cannot be made is named.
            mod_files::set(Some(only(&m, false)));
            let mut modded = library.read_limited(path, LIMIT).map_err(|e| e.to_string());
            for e in m.edits.iter().filter(|e| e.path == *path) {
                if let Ok(bytes) = &modded {
                    match guarded(|| {
                        mod_files::apply_change(bytes, &e.change, u64::from(LIMIT))
                            .map(|_| ())
                            .map_err(text)
                    }) {
                        Ok(()) => {
                            modded = mod_files::apply_change(bytes, &e.change, u64::from(LIMIT))
                                .map_err(text);
                        }
                        Err(why) => gaps.add(format!("a change could not be made: {why}"), path),
                    }
                }
            }
            let modded = match modded {
                Ok(bytes) => bytes,
                Err(e) => {
                    gaps.add(format!("the file could not be read: {e}"), path);
                    continue;
                }
            };
            let after = parts(&modded);
            if after.is_empty() {
                let kind = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
                *unchecked.entry(kind).or_default() += 1;
                continue;
            }
            let before = installed.map(|b| parts(&b)).unwrap_or_default();
            let mut clean = true;
            for (key, result) in &after {
                let Err(why) = result else { continue };
                match before.get(key) {
                    Some(Err(_)) => both.add(format!("{}: {why}", reader_of(&key.1)), path),
                    Some(Ok(())) => {
                        clean = false;
                        gaps.add(format!("{}: {why}", reader_of(&key.1)), path);
                    }
                    None => {
                        clean = false;
                        gaps.add(
                            format!(
                                "{} (a part the installed file lacks): {why}",
                                reader_of(&key.1)
                            ),
                            path,
                        );
                    }
                }
            }
            fine += usize::from(clean);
        }

        // HD pictures: each one decoded as the game decodes it, and each
        // name looked for among the file's own pictures.
        mod_files::set(Some(only(&m, true)));
        let (mut hd_ok, mut hd_total) = (0usize, 0usize);
        let (mut spare, mut sounds) = (0usize, 0usize);
        for (path, names) in &pictures {
            let records = match library.read_map_replacements(path) {
                Ok(r) => r,
                Err(e) => {
                    // (A file whose installed pictures do not read either
                    // is not the mod's trouble.)
                    mod_files::set(None);
                    let installed_reads = library.read_map_replacements(path).is_ok();
                    mod_files::set(Some(only(&m, true)));
                    let line = format!("its HD pictures could not be read: {e}");
                    if installed_reads {
                        gaps.add(line, path);
                    } else {
                        both.add(line, path);
                    }
                    continue;
                }
            };
            let record_names: Vec<String> = records
                .iter()
                .map(|r| {
                    let end = r
                        .metadata
                        .name_bytes
                        .iter()
                        .position(|&b| b == 0)
                        .unwrap_or(32);
                    String::from_utf8_lossy(&r.metadata.name_bytes[..end]).to_ascii_lowercase()
                })
                .collect();
            for name in names {
                let lower = name.to_ascii_lowercase();
                let found = record_names.iter().position(|r| {
                    *r == lower || r.rsplit(['/', '\\']).next() == Some(lower.as_str())
                });
                // A file takes as many pictures as it has places, the first
                // ones in the tools' listing order; a mod's spare copies
                // (every language's names in one folder) go unused in the
                // real game too.
                let Some(at) = found else {
                    spare += 1;
                    continue;
                };
                let r = &records[at];
                // A sound stored with the file is not a picture.
                if !(r.bytes.starts_with(&[0x89, 0x50, 0x4e, 0x47]) || r.bytes.starts_with(b"DDS "))
                {
                    sounds += 1;
                    continue;
                }
                hd_total += 1;
                // (As the game reads one: a single picture, else the first
                // level of a picture with smaller copies of itself.)
                match guarded(|| {
                    let length = r.metadata.declared_decompressed_length as usize;
                    data::hd_image::decode_hd_image(&r.bytes, length)
                        .map(|_| ())
                        .or_else(|first| {
                            data::hd_image::decode_bc3_mip_chain(&r.bytes, length)
                                .map(|_| ())
                                .map_err(|_| first)
                        })
                        .map_err(text)
                }) {
                    Ok(()) => hd_ok += 1,
                    Err(why) => gaps.add(format!("HD picture: {why}"), &format!("{path}/{name}")),
                }
            }
        }
        // Each file loaded as the game loads it, with the mod whole; then
        // the installed file the same way wherever the mod's failed or had
        // something to tell, to know whose trouble it is.
        // (What was passed over above, as OpenKH passes it over, is passed
        // over here.)
        let touched: BTreeSet<&String> = originals
            .iter()
            .chain(pictures.keys())
            .filter(|path| !passed_over.contains(*path))
            .collect();
        data::motion::release_motion_sets();
        mod_files::take_left_out();
        let mut with_mod: Vec<(&String, BTreeMap<&'static str, Load>)> = Vec::new();
        let modded = std::cell::RefCell::new(Library::open(&source)?);
        for path in &touched {
            let mut results = loads(&source, &modded, path);
            // A load that went through on the game's own file, the mod's
            // set aside, did not load the mod's.
            let stood_in = mod_files::take_left_out();
            if let Some(why) = stood_in.first() {
                results.insert("the mod's file (the game's own stood in)", Err(why.clone()));
            }
            if !results.is_empty() {
                with_mod.push((*path, results));
            }
        }
        mod_files::set(None);
        data::motion::release_motion_sets();
        let plain = std::cell::RefCell::new(Library::open(&source)?);
        let (mut loaded, mut load_total) = (0usize, 0usize);
        let mut told = Report::default();
        for (path, results) in &with_mod {
            let telling = results.values().any(|r| !matches!(r, Ok(0)));
            let installed = if telling {
                loads(&source, &plain, path)
            } else {
                BTreeMap::new()
            };
            for (what, result) in results {
                load_total += 1;
                match (result, installed.get(what)) {
                    (Ok(0), _) => loaded += 1,
                    (Ok(n), before) => {
                        loaded += 1;
                        // (Only what the mod makes worse than the game has it.)
                        // (HD pictures the game keeps for its own model
                        // rightly bind nothing on a mod's new one.)
                        let about_pictures = what.starts_with("model");
                        if !matches!(before, Some(Ok(b)) if b >= n)
                            && (!about_pictures || pictures.contains_key(*path))
                        {
                            let line = if about_pictures {
                                "HD pictures that bind to no texture of the model"
                            } else {
                                "motions made for another skeleton than the model beside them (posed with what fits)"
                            };
                            told.add(line.to_owned(), &format!("{path} ({n})"));
                        }
                    }
                    // (The stand-in has no installed side to compare.)
                    (Err(why), None) if what.starts_with("the mod's file") => {
                        gaps.add(format!("{what}: {}", general(why)), path)
                    }
                    (Err(why), Some(Err(_))) => both.add(format!("{what}: {why}"), path),
                    (Err(why), Some(Ok(_))) => gaps.add(format!("{what}: {why}"), path),
                    (Err(why), None) => gaps.add(
                        format!("{what} (a file the installed game lacks): {why}"),
                        path,
                    ),
                }
            }
        }

        println!(
            "  {} of {} replaced or changed files read cleanly; {hd_ok} of {hd_total} HD pictures decode; {loaded} of {load_total} loads as the game makes them work",
            fine,
            originals.len() - unchecked.values().sum::<usize>()
        );
        if !unchecked.is_empty() {
            let kinds: Vec<String> = unchecked.iter().map(|(k, n)| format!("{n} .{k}")).collect();
            println!("  not checked (no reader tried): {}", kinds.join(", "));
        }
        if !added.is_empty() {
            let examples: Vec<&str> = added.iter().take(3).map(String::as_str).collect();
            println!(
                "  {} file(s) new to the game (read when something points at them): e.g. {}",
                added.len(),
                examples.join(", ")
            );
        }
        if absent > 0 {
            println!(
                "  {absent} copies of, or changes to, game files this install does not have (another region's; passed over)"
            );
        }
        if sounds > 0 {
            println!("  {sounds} HD sound(s) stored with files (not checked)");
        }
        if spare > 0 {
            println!(
                "  {spare} spare HD picture(s) beyond their files' places (unused in the original game too)"
            );
        }
        if homeless > 0 {
            println!("  {homeless} HD picture(s) belong to no file of the game or the mod");
        }
        told.print("to know (the mod loads; this is how):");
        for (line, files) in &told.groups {
            for file in files {
                telling.add(line.clone(), &format!("{}: {file}", m.name));
            }
        }
        gaps.print("GAPS (the installed file reads, the mod's does not):");
        if all {
            both.print("not read either way:");
        }
        mods_clean += usize::from(gaps.groups.is_empty());
        for (line, files) in gaps.groups {
            mods_by_gap
                .entry(line.clone())
                .or_default()
                .insert(m.name.clone());
            for file in files {
                everything.add(line.clone(), &format!("{}: {file}", m.name));
            }
        }
    }
    println!();
    println!("{mods_seen} mods read; {mods_clean} with every checked file reading.");
    notes.print("NOTES the Mods screen would show, by kind (count = mods):");
    telling.print("TO KNOW, across all mods (count = files):");
    if everything.groups.is_empty() {
        println!("No gaps: every checked file of every mod reads.");
    } else {
        everything.print("ALL MODS, by kind of gap:");
        println!("  mods with each kind of gap:");
        for (line, names) in &mods_by_gap {
            let examples: Vec<&str> = names.iter().take(4).map(String::as_str).collect();
            println!(
                "    {} mod(s): {line}   e.g. {}",
                names.len(),
                examples.join(", ")
            );
        }
    }
    Ok(())
}

fn main() {
    // A reader's panic is caught and reported; its own message is not needed.
    std::panic::set_hook(Box::new(|_| {}));
    if let Err(error) = run() {
        eprintln!("mod_check: {error}");
        std::process::exit(1);
    }
}
