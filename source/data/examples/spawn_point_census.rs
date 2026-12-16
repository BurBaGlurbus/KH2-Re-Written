//! Research tool: every installed area's battle-zone points (kind 6) and its
//! entities of objentry type 0x10 (`MINIGAME`), for #217, and of type 22
//! (prize objects).
//!
//! A kind-6 point prints each zone's u16 +0x2c (only 1 is tested) and its
//! entities' spawn types. A type-0x10 entity prints its object id, the
//! objentry sub type (+5) and whether FUN_140551d20's list makes it.
//!
//! cargo run -p data --release --example spawn_point_census --locked -- <Steam-root> <manifest>
use data::{ard, bar, objentry, path_lookup::Library, probe_source::ProbeSource};
use std::path::PathBuf;

const WORLDS: [&str; 19] = [
    "al", "bb", "ca", "dc", "di", "eh", "es", "gm", "hb", "he", "lk", "lm", "mu", "nm", "po", "tr",
    "tt", "wi", "wm",
];

/// FUN_140551d20: a type-0x10 object is made when it is not 0x61e and its
/// sub type is one of these.
fn minigame_made(id: u32, sub_type: u8) -> bool {
    id != 0x61e
        && matches!(
            sub_type,
            0 | 1 | 2 | 5 | 6 | 0xf | 0x10 | 0x11 | 0x19 | 0x1b | 200 | 0xc9
        )
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        return Err("usage: spawn_point_census <Steam-root> <manifest>".into());
    }
    let source = ProbeSource::bind_session(&PathBuf::from(&args[0]), &PathBuf::from(&args[1]))?;
    source.verify_full_source()?;
    let mut library = Library::open(&source)?;
    let objects = objentry::read(&library.read("00objentry.bin")?)?;
    for world in WORLDS {
        for n in 0..64 {
            let path = format!("ard/us/{world}{n:02}.ard");
            if library.find(&path).is_none() {
                continue;
            }
            let bytes = library.read(&path)?;
            let table = bar::read_bar(&bytes)?;
            for e in table.entries.iter().filter(|e| e.entry_type == 12) {
                let Some(raw) = bytes.get(e.offset as usize..e.offset as usize + e.size as usize)
                else {
                    continue;
                };
                let Ok(set) = ard::spawn_set(raw) else {
                    continue;
                };
                let name = String::from_utf8_lossy(&e.name_bytes)
                    .trim_end_matches('\0')
                    .to_string();
                for p in &set.points {
                    if p.kind == 6 {
                        let zones: Vec<u16> = p
                            .activators
                            .iter()
                            .map(|a| u16::from_le_bytes([a.raw[0x2c], a.raw[0x2d]]))
                            .collect();
                        // (object, objentry type, spawn type, serial).
                        let types: Vec<(u32, Option<u8>, u8, u16)> = p
                            .entities
                            .iter()
                            .map(|e| {
                                let kind = objects
                                    .iter()
                                    .find(|o| o.object_id == e.object)
                                    .map(|o| o.object_type);
                                (e.object, kind, e.spawn_type, e.serial)
                            })
                            .collect();
                        println!(
                            "{world}{n:02} {name} kind6 point {} zones+0x2c {zones:?} entities {types:?}",
                            p.id
                        );
                    }
                    for en in &p.entities {
                        let Some(o) = objects.iter().find(|o| o.object_id == en.object) else {
                            continue;
                        };
                        // Prize objects (type 22): which rooms hold the pools
                        // (`PRIZE_MU`, `PRIZE_HE` ...) their spawners need.
                        if o.object_type == 22 {
                            println!(
                                "{world}{n:02} {name} prize point {} obj {:#x} {} sub {}",
                                p.id,
                                en.object,
                                String::from_utf8_lossy(&o.model_name).trim_end_matches('\0'),
                                o.sub_type
                            );
                        }
                        if o.object_type == 0x10 {
                            println!(
                                "{world}{n:02} {name} minigame point {} kind {} obj {:#x} {} sub {} spawn {} made {}",
                                p.id,
                                p.kind,
                                en.object,
                                String::from_utf8_lossy(&o.model_name).trim_end_matches('\0'),
                                o.sub_type,
                                en.spawn_type,
                                minigame_made(en.object, o.sub_type)
                            );
                        }
                    }
                }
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
