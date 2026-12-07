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

/// OpenKH's object list's description of objentry record `id` with model
/// `model` (bundled; see `data::openkh_names` and NOTICE), in plain ASCII
/// for the menu font: the record's own row first, so `_RTN` / `_BTL`
/// variants keep their own names, else the model's row.
pub fn object_entry_label(id: u32, model: &str) -> Option<String> {
    data::openkh_names::object(id, model).map(data::openkh_names::ascii)
}

/// OpenKH's name for 03system command `id`, for the logs.
pub fn command(id: u16) -> Option<&'static str> {
    data::openkh_names::command(id)
}
