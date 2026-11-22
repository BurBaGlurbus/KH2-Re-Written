//! Research tool: lists the remastered pictures stored after one installed
//! file (their names, sizes and declared lengths), e.g. to see how a 2LD's
//! pictures are named. Prints to stdout only.
//!
//! cargo run -p data --release --example replacement_names --locked -- <Steam-root> <manifest> <name>...
use data::{path_lookup::Library, probe_source::ProbeSource};
use std::path::PathBuf;

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() < 3 {
        return Err("usage: replacement_names <Steam-root> <manifest> <name>...".into());
    }
    let source = ProbeSource::bind_session(&PathBuf::from(&args[0]), &PathBuf::from(&args[1]))?;
    source.verify_full_source()?;
    let mut library = Library::open(&source)?;
    for name in &args[2..] {
        let found = library
            .find(name)
            .ok_or(format!("{name} is not installed"))?;
        println!("{name}: {} ordinal {}", found.index, found.ordinal);
        for (k, r) in library.read_replacements(name)?.iter().enumerate() {
            let end = r
                .metadata
                .name_bytes
                .iter()
                .position(|&b| b == 0)
                .unwrap_or(32);
            println!(
                "  {k}: {} ({} bytes, for the asset at {:#x})",
                String::from_utf8_lossy(&r.metadata.name_bytes[..end]),
                r.metadata.declared_decompressed_length,
                r.metadata.original_asset_offset
            );
        }
    }
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
