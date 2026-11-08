//! Research tool: prints every installed area's mission registrations (ARD
//! script op 0x15: mission number and name) with the script group and
//! program that registers them. The mission number is the key the exe's
//! minigame starter FUN_1403fc530 is called with from the area load
//! (FUN_1403a3fa0 -> FUN_1403a2c30 stores it at the context's +0). Prints
//! numbers and names only; nothing is written.
//!
//! cargo run -p data --release --example ard_missions --locked -- <Steam-root> <manifest> [language]
use data::{ard, bar, path_lookup::Library, probe_source::ProbeSource};
use std::path::PathBuf;

const WORLDS: [&str; 19] = [
    "zz", "es", "tt", "di", "hb", "bb", "he", "al", "mu", "po", "lk", "lm", "dc", "wi", "nm", "wm",
    "ca", "tr", "eh",
];

fn name(words: &[u32]) -> String {
    let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

fn missions(commands: &[ard::Command], out: &mut Vec<(u32, String)>) {
    for c in commands {
        match c.op {
            0x15 if !c.args.is_empty() => out.push((c.args[0], name(&c.args[1..]))),
            0x1c => {
                if let Ok(nested) = c.nested() {
                    missions(&nested, out);
                }
            }
            _ => {}
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        return Err("usage: ard_missions <Steam-root> <manifest> [language]".into());
    }
    let language = args.get(2).map_or("us", String::as_str);
    let source = ProbeSource::bind_session(&PathBuf::from(&args[0]), &PathBuf::from(&args[1]))?;
    source.verify_full_source()?;
    let mut library = Library::open(&source)?;
    for (w, code) in WORLDS.iter().enumerate() {
        for area in 0..64u8 {
            let path = format!("ard/{language}/{code}{area:02}.ard");
            let Ok(bytes) = library.read(&path) else {
                continue;
            };
            let Ok(table) = bar::read_bar(&bytes) else {
                continue;
            };
            for e in table.entries.iter().filter(|e| e.entry_type == 13) {
                let group = String::from_utf8_lossy(&e.name_bytes)
                    .trim_end_matches('\0')
                    .to_string();
                let Some(script) = usize::try_from(e.offset)
                    .ok()
                    .and_then(|o| bytes.get(o..o + e.size as usize))
                else {
                    continue;
                };
                for program in ard::program_ids(script).unwrap_or_default() {
                    let Ok(Some(commands)) = ard::program(script, program) else {
                        continue;
                    };
                    let mut found = Vec::new();
                    missions(&commands, &mut found);
                    for (id, mission) in found {
                        println!(
                            "{code}{area:02} world {w} area {area} {group} program {program}: mission {id} ({id:#x}) {mission}"
                        );
                    }
                }
            }
        }
    }
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("ard_missions: {error}");
        std::process::exit(1);
    }
}
