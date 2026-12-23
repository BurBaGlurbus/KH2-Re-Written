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
//! its tests' output that way). A crash writes `crash log.txt` beside the
//! executable and shows a dialog with its error code (`crash_report`);
//! `KH2RW_CRASH_DIALOG=0` keeps the dialog away, `KH2RW_TEST_CRASH=panic`
//! or `native` crashes on purpose.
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
    // Every run writes `crash log.txt` and shows the crash dialog when it
    // crashes (`crash_report`). The commit comes from the build script's
    // KH2RW_COMMIT; a plain `cargo build` records none.
    crash_report::install(
        crash_report::Build {
            name: "KH2 Re:Written",
            version: env!("CARGO_PKG_VERSION"),
            commit: option_env!("KH2RW_COMMIT"),
        },
        Some(kh2rw::launcher::install::data_dir()),
    );
    let mut args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    // Captures, tours and the chain test run with nobody to click the dialog.
    if kh2rw::host::unattended(&args)
        || kh2rw::save_files::chain_test()
        || std::env::var("KH2RW_CRASH_DIALOG").as_deref() == Ok("0")
    {
        crash_report::set_dialog(false);
    }
    let program = args.first().map(|p| p.to_string_lossy().into_owned());
    // Only the viewers report hashes of what they decode.
    if !matches!(
        program.as_deref(),
        Some("model_inspector" | "image_inspector")
    ) {
        data::report_hash::skip();
    }
    crash_report::set_detail("Program", program.as_deref().unwrap_or("launcher"));
    // A double-clicked launcher that fails has nowhere else to say so.
    crash_report::run(program.is_none(), move || {
        crash_report::test_crash_from_env();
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
    })
}
