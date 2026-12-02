//! The JSON-lines logs the unattended runs write (the room's, the title's,
//! the viewers'). One policy for all of them: each record is one line,
//! written in one call (the files are not buffered), and a write that fails
//! is skipped and counted instead of stopping the game.

use std::fs::File;
use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};

/// Records that could not be written, over the whole run.
static FAILED: AtomicU64 = AtomicU64::new(0);

/// Writes `value` and a newline to `file`.
pub fn write(file: &mut File, value: &serde_json::Value) {
    let written = serde_json::to_vec(value).and_then(|mut line| {
        line.push(b'\n');
        file.write_all(&line).map_err(serde_json::Error::io)
    });
    if written.is_err() {
        FAILED.fetch_add(1, Ordering::Relaxed);
    }
}

/// [`write`] when there is a log.
pub fn write_to(log: &mut Option<File>, value: &serde_json::Value) {
    if let Some(file) = log {
        write(file, value);
    }
}

/// How many records were skipped because their write failed.
pub fn failed() -> u64 {
    FAILED.load(Ordering::Relaxed)
}
