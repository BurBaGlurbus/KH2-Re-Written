//! One launcher for the rewrite's programs. Started without arguments (a
//! double-click) it is the game: after the first-launch guide and the folder
//! check it starts the title, whose Continue opens the world map
//! (`crate::sandbox`). `kh2fm --tests` opens the developer test list.
//! `kh2fm title|room|talk|play|tt|eh [arguments]` runs one directly with the
//! program's own arguments (none = its launch file; `play` is the room with
//! both the Shadow and Axel, `tt` Twilight Town, `eh` The World That Never
//! Was); `--sandbox` runs it as the game does. The model and image viewers
//! run inside it too: `model_inspector` / `image_inspector` with install,
//! manifest, selection and log paths (and their own options).
//!
//! A Windows-subsystem program, so no console window opens behind the
//! launcher; output still reaches a pipe or redirect (the launcher reads
//! its tests' output that way).
#![cfg_attr(windows, windows_subsystem = "windows")]
use kh2rw::{
    cutscene, gummi_flight, image_inspector, launcher, model_inspector, sandbox, sephiroth,
    test_room, title, world_map,
};
use std::path::PathBuf;
use std::process::ExitCode;

fn run(program: &str, args: Vec<PathBuf>) -> ExitCode {
    match program {
        "title" => title::main(args, false),
        "room" => test_room::main(args, false),
        // The talk room's launch file, unless arguments are given.
        "talk" if args.is_empty() => test_room::main(vec!["talk".into()], false),
        "talk" => test_room::main(args, false),
        "play" if args.is_empty() => match launcher::play_args() {
            Ok(args) => test_room::main(args, false),
            Err(e) => {
                eprintln!("Test room rejected: {e}");
                ExitCode::FAILURE
            }
        },
        "play" => test_room::main(args, false),
        "tt" | "eh" if args.is_empty() => match launcher::field_args(program) {
            Ok(args) => test_room::main(args, false),
            Err(e) => {
                eprintln!("Field world {program} rejected: {e}");
                ExitCode::FAILURE
            }
        },
        "tt" | "eh" => test_room::main(args, false),
        "event" => cutscene::main(args, false),
        "ending" => kh2rw::host::run_program("ending", args),
        "sephiroth" => sephiroth::main(args, false),
        "wm" => world_map::main(args, false),
        "gummi" => gummi_flight::main(args, false),
        "model_inspector" => model_inspector::main(args),
        "image_inspector" => image_inspector::main(args),
        // The developer launcher: the test list after the folder check.
        "--tests" => launcher::main_with(true),
        "--version" => {
            println!("KH2RW {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!(
                "usage: kh2fm [title|room|talk|play|tt|eh|event|ending|sephiroth|wm|gummi|model_inspector|image_inspector|--version] [program arguments]"
            );
            ExitCode::FAILURE
        }
    }
}

fn main() -> ExitCode {
    let mut args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    if args.is_empty() {
        kh2rw::load_timer::trace("process_start launcher");
        return launcher::main();
    }
    let program = args.remove(0);
    kh2rw::load_timer::trace(&format!("process_start {}", program.to_string_lossy()));
    if sandbox::take_flag(&mut args) {
        sandbox::enable();
    }
    run(&program.to_string_lossy(), args)
}
