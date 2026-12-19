//! Environment switches (tour aids, diagnostics) read once per process.
//!
//! Per-tick and per-frame code checks many `KH2RW_*` switches. On Windows each
//! `std::env::var_os` call converts the name to UTF-16 and takes the
//! environment lock, even when the variable is unset. Nothing in the program
//! sets or removes a variable while it runs, so the first read of a name is
//! kept and later reads return the same answer.
use std::ffi::OsStr;
use std::sync::Mutex;

type Cached = (&'static str, Option<&'static OsStr>);

static CACHE: Mutex<Vec<Cached>> = Mutex::new(Vec::new());

/// `std::env::var_os(name)`, read once.
pub fn var_os(name: &'static str) -> Option<&'static OsStr> {
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(&(_, value)) = cache.iter().find(|(n, _)| *n == name) {
        return value;
    }
    let value = std::env::var_os(name).map(|v| &*Box::leak(v.into_boxed_os_str()));
    cache.push((name, value));
    value
}

/// `std::env::var(name).ok()`, read once: `None` when unset or not Unicode.
pub fn var(name: &'static str) -> Option<&'static str> {
    var_os(name).and_then(OsStr::to_str)
}

/// `std::env::var_os(name).is_some()`, read once.
pub fn is_set(name: &'static str) -> bool {
    var_os(name).is_some()
}

/// Puts `value` in place of `name`'s (`None`: unset) for the rest of the
/// run. Only the story drive (`story_drive`, a tour aid) calls it, to switch
/// a job's tour aids on while the job runs.
pub fn set(name: &'static str, value: Option<&str>) {
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let value = value.map(|v| &*Box::leak(std::ffi::OsString::from(v).into_boxed_os_str()));
    match cache.iter_mut().find(|(n, _)| *n == name) {
        Some(c) => c.1 = value,
        None => cache.push((name, value)),
    }
}
