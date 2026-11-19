//! The Creator Kit's window as its own program (`kh2rw::creator_app`,
//! docs/creator-kit.md). A Windows-subsystem program, so no console window
//! opens behind it.
#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() -> std::process::ExitCode {
    kh2rw::creator_app::main()
}
