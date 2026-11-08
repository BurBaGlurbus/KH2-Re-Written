//! Research tool: copies installed files (and, for BARs, each entry) into a
//! private folder outside the checkout so their bytes can be studied next to
//! the exe. Refuses an output folder inside the current directory, so game
//! bytes never land in the repository.
//!
//! cargo run -p data --release --example file_dump --locked -- <Steam-root> <manifest> <out dir> <path>...
use data::{bar, path_lookup::Library, probe_source::ProbeSource};
use std::path::PathBuf;

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() < 4 {
        return Err("usage: file_dump <Steam-root> <manifest> <out dir> <path>...".into());
    }
    let out = PathBuf::from(&args[2]);
    std::fs::create_dir_all(&out)?;
    let out = out.canonicalize()?;
    if out.starts_with(std::env::current_dir()?.canonicalize()?) {
        return Err("the output folder must be outside the checkout".into());
    }
    let source = ProbeSource::bind_session(&PathBuf::from(&args[0]), &PathBuf::from(&args[1]))?;
    source.verify_full_source()?;
    let mut library = Library::open(&source)?;
    for path in &args[3..] {
        let bytes = library.read(path)?;
        let stem = path.replace(['/', '\\'], "_");
        std::fs::write(out.join(&stem), &bytes)?;
        println!("{path}: {} bytes", bytes.len());
        if let Ok(table) = bar::read_bar(&bytes) {
            for (i, e) in table.entries.iter().enumerate() {
                let name = String::from_utf8_lossy(&e.name_bytes)
                    .trim_end_matches('\0')
                    .to_string();
                let start = e.offset as usize;
                let end = start + e.size as usize;
                let Some(entry) = bytes.get(start..end) else {
                    continue;
                };
                let file = format!("{stem}.{i:02}.{}.{name}", e.entry_type);
                std::fs::write(out.join(&file), entry)?;
                println!("  {file} {} bytes", entry.len());
            }
        }
    }
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("file_dump: {error}");
        std::process::exit(1);
    }
}
