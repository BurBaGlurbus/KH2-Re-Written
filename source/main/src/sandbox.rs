//! The 1.0 sandbox the launcher starts: the title with one row, Continue,
//! then the world map with every world open and every field area's enemies
//! placed as the game places them. No story flag is set anywhere: the map's
//! symbols and each area's programs come from the state the installed story
//! tables end with (`Progress::open_sandbox`), and story events stay off.
//! [rewrite design, not a mode of the original]
//!
//! The launcher marks its children with `KH2RW_SANDBOX`; a program started
//! by hand takes `--sandbox` instead.

/// Set on every program of the sandbox chain started by this one.
pub const ENV: &str = "KH2RW_SANDBOX";

static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether this process belongs to the sandbox.
pub fn on() -> bool {
    ON.load(std::sync::atomic::Ordering::Relaxed) || std::env::var_os(ENV).is_some()
}

/// Turns the sandbox on for this process; the programs it starts get `ENV`
/// (`save_files::start_next`, `launcher::spawn`).
pub fn enable() {
    ON.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// `ENV` for a child process, when this one is in the sandbox.
pub fn mark(command: &mut std::process::Command) {
    if on() {
        command.env(ENV, "1");
    }
}

/// Removes `--sandbox` from a program's arguments; true when it was there.
pub fn take_flag(args: &mut Vec<std::path::PathBuf>) -> bool {
    let before = args.len();
    args.retain(|a| a != "--sandbox");
    args.len() != before
}
