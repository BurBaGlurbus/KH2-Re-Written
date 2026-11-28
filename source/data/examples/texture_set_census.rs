//! Research tool: lists the object models whose texture entry is a container
//! of several sets (`model_texture::sets`: first word -1), with the count of
//! sets. Prints model names and counts only; nothing is written.
//!
//! cargo run -p data --release --example texture_set_census --locked -- <Steam-root> <manifest>
use data::{bar, model_texture, path_lookup::Library, probe_source::ProbeSource};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        return Err("usage: texture_set_census <Steam-root> <manifest>".into());
    }
    let source = ProbeSource::bind_session(&PathBuf::from(&args[0]), &PathBuf::from(&args[1]))?;
    source.verify_full_source()?;
    let mut library = Library::open(&source)?;
    let bytes = library.read("00objentry.bin")?;
    let count = u32::from_le_bytes(bytes[4..8].try_into()?) as usize;
    let mut models = BTreeSet::new();
    for k in 0..count {
        let Some(e) = bytes.get(8 + k * 0x60..8 + (k + 1) * 0x60) else {
            break;
        };
        let end = e[8..40].iter().position(|&b| b == 0).unwrap_or(32);
        models.insert(String::from_utf8_lossy(&e[8..8 + end]).into_owned());
    }
    let (mut read, mut containers) = (0usize, 0usize);
    for model in &models {
        let Ok(archive) = library.read(&format!("obj/{model}.mdlx")) else {
            continue;
        };
        read += 1;
        let Ok(table) = bar::read_bar(&archive) else {
            continue;
        };
        for e in table
            .entries
            .iter()
            .filter(|e| e.entry_type == 7 && e.offset >= 0 && e.size != 0)
        {
            let Some(payload) = archive.get(e.offset as usize..e.offset as usize + e.size as usize)
            else {
                continue;
            };
            if let Ok(Some(sets)) = model_texture::sets(payload) {
                containers += 1;
                println!("{model} {}", sets.len());
            }
        }
    }
    println!("models read {read}, with a texture container {containers}");
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
