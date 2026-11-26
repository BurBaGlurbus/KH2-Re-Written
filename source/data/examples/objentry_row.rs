//! Research tool: prints the raw object entry rows (00objentry.bin) of the
//! named models: id, type, sub type, weapon joint, and bytes +0x48..+0x60.
//!
//! cargo run -p data --release --example objentry_row --locked -- <Steam-root> <manifest> <model>...
use data::{path_lookup::Library, probe_source::ProbeSource};
use std::path::PathBuf;

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() < 3 {
        return Err("usage: objentry_row <Steam-root> <manifest> <model>...".into());
    }
    let source = ProbeSource::bind_session(&PathBuf::from(&args[0]), &PathBuf::from(&args[1]))?;
    source.verify_full_source()?;
    let mut library = Library::open(&source)?;
    let bytes = library.read("00objentry.bin")?;
    let count = u32::from_le_bytes(bytes[4..8].try_into()?) as usize;
    for k in 0..count {
        let e = &bytes[8 + k * 0x60..8 + (k + 1) * 0x60];
        let end = e[8..40].iter().position(|&b| b == 0).unwrap_or(32);
        let model = String::from_utf8_lossy(&e[8..8 + end]).into_owned();
        if !args[2..].contains(&model) {
            continue;
        }
        let id = u32::from_le_bytes(e[0..4].try_into()?);
        let tail: Vec<String> = e[0x48..0x60].iter().map(|b| format!("{b:02x}")).collect();
        println!(
            "{id:#06x} {model} type {} sub {} joint {} +48: {}",
            e[4],
            e[5],
            e[7],
            tail.join(" ")
        );
    }
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
