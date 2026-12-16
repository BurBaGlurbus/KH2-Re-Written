//! Research tool: prints the BAR entries (type, name, size) of installed files.
//! Prints names and sizes only; nothing is written.
//!
//! cargo run -p data --release --example bar_list --locked -- <Steam-root> <manifest> <path>...
use data::{bar, path_lookup::Library, probe_source::ProbeSource};
use std::path::PathBuf;

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() < 3 {
        return Err("usage: bar_list <Steam-root> <manifest> <path>...".into());
    }
    let source = ProbeSource::bind_session(&PathBuf::from(&args[0]), &PathBuf::from(&args[1]))?;
    source.verify_full_source()?;
    let mut library = Library::open(&source)?;
    for path in &args[2..] {
        // A name the packages do not hold is skipped, so a list of guesses
        // (every area of every world) can be passed.
        if library.find(path).is_none() {
            continue;
        }
        let bytes = library.read(path)?;
        println!("{path}: {} bytes", bytes.len());
        if let Ok(table) = bar::read_bar(&bytes) {
            for e in &table.entries {
                println!(
                    "  type {:3} {:4} {:8} @{}",
                    e.entry_type,
                    String::from_utf8_lossy(&e.name_bytes).trim_end_matches('\0'),
                    e.size,
                    e.offset
                );
            }
        }
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
