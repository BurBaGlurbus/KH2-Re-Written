//! The developers' names from the installed `dbg/` folder
//! (`data::debug_names`), read once per process when the first area source
//! opens, for the debug menu and the logs. Empty until then, and on an
//! install without the files.
use data::debug_names::DebugNames;
use data::path_lookup::Library;
use std::sync::OnceLock;

static NAMES: OnceLock<DebugNames> = OnceLock::new();

/// Reads the names from `library` the first time it is called.
pub fn load(library: &mut Library) {
    if NAMES.get().is_none() {
        let names = DebugNames::read(library);
        if names.is_empty() {
            eprintln!("dbg/ name files: none in this install");
        }
        let _ = NAMES.set(names);
    }
}

/// The names, once read.
pub fn names() -> Option<&'static DebugNames> {
    NAMES.get()
}

/// Story flag `flag`'s name, if the files have one.
pub fn progress(flag: u32) -> Option<&'static str> {
    names()?.progress_name(flag)
}

/// Mission signal `code`'s name.
pub fn signal(code: i32) -> Option<&'static str> {
    names()?.signal_name(u32::try_from(code).ok()?)
}

/// Sora's motion `id`'s name.
pub fn motion(id: u16) -> Option<&'static str> {
    names()?.motion_name(u32::from(id))
}

/// The event jump that uses `program` in `world`'s `area`.
pub fn jump(world: u8, area: u8, program: i16) -> Option<&'static str> {
    names()?.jump_name(world, area, u16::try_from(program).ok()?)
}

/// The OpenKH object list's description of model `model` (bundled; see
/// `data/src/openkh_objects.tsv` and NOTICE).
pub fn object_label(model: &str) -> Option<&'static str> {
    static LIST: OnceLock<std::collections::HashMap<&'static str, &'static str>> = OnceLock::new();
    LIST.get_or_init(|| {
        let mut map = std::collections::HashMap::new();
        for line in include_str!("../../data/src/openkh_objects.tsv").lines() {
            if line.starts_with('#') {
                continue;
            }
            let mut parts = line.splitn(3, '\t');
            let (_, Some(file), Some(label)) = (parts.next(), parts.next(), parts.next()) else {
                continue;
            };
            map.entry(file).or_insert(label);
        }
        map
    })
    .get(model)
    .copied()
}
