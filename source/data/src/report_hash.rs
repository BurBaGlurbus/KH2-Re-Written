//! The SHA-256 fields the readers put beside what they decode (a packet's
//! code, a texture's pixels). Only reports print them: the viewers and the
//! research programs. The game turns them off as it starts (`skip`), so a
//! load does not hash everything it decodes for nobody; the fields are then
//! empty. The checks of the installed files never go through here.
use sha2::{Digest, Sha256};
use std::sync::atomic::{AtomicBool, Ordering};

static SKIPPED: AtomicBool = AtomicBool::new(false);

/// No report is made by this process: `of` gives "" from now on.
pub fn skip() {
    SKIPPED.store(true, Ordering::Relaxed);
}

/// The hash of `bytes` in hex, or "" once skipped.
pub fn of(bytes: &[u8]) -> String {
    if SKIPPED.load(Ordering::Relaxed) {
        return String::new();
    }
    format!("{:x}", Sha256::digest(bytes))
}
