//! Research tool: lists the objects whose `.a.us` archive holds collision
//! meshes (BAR type 0x26, read by FUN_1403da940 -> FUN_14040a2b0): the model,
//! its objentry type, whether the meshes push bodies from the start
//! (objentry +0x48 bit 6), and each mesh's bone code and polygon count.
//! Prints names and numbers only.
//!
//! cargo run -p data --release --example collision_objects --locked -- <Steam-root> <manifest>
use data::{
    bar, object_collision_meshes, objentry, path_lookup::Library, probe_source::ProbeSource,
};
use std::path::PathBuf;

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() < 2 {
        return Err("usage: collision_objects <Steam-root> <manifest>".into());
    }
    let source = ProbeSource::bind_session(&PathBuf::from(&args[0]), &PathBuf::from(&args[1]))?;
    source.verify_full_source()?;
    let mut library = Library::open(&source)?;
    let bytes = library.read("00objentry.bin")?;
    let objects = objentry::read(&bytes)?;
    let mut seen = std::collections::BTreeSet::new();
    for o in &objects {
        let model = String::from_utf8_lossy(&o.model_name).into_owned();
        if model.is_empty() || !seen.insert(model.clone()) {
            continue;
        }
        let name = format!("obj/{model}.a.us");
        if library.find(&name).is_none() {
            continue;
        }
        let Ok(archive) = library.read(&name) else {
            continue;
        };
        let Ok(table) = bar::read_bar(&archive) else {
            continue;
        };
        for e in table
            .entries
            .iter()
            .filter(|e| e.entry_type == object_collision_meshes::ENTRY_TYPE && e.size > 8)
        {
            let Some(d) = archive.get(e.offset as usize..e.offset as usize + e.size as usize)
            else {
                continue;
            };
            match object_collision_meshes::read(d) {
                Ok(meshes) => println!(
                    "{model} type {} solid {} meshes {}: {}",
                    o.object_type,
                    o.flags >> 6 & 1,
                    meshes.len(),
                    meshes
                        .iter()
                        .map(|m| format!("{:#x}/{}", m.bone, m.collision.polygons.len()))
                        .collect::<Vec<_>>()
                        .join(" ")
                ),
                Err(err) => println!("{model}: unread ({err})"),
            }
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
