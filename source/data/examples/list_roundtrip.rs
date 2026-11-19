//! Research tool: checks `data::game_lists` on the installed tables. Give
//! it a private folder of BAR entries written by the `file_dump` example
//! (`00battle.bin`, `03system.bin` and the like); for every list kind it
//! knows, it reads the entry of that name, writes it back with no change
//! and says whether the bytes came back the same. Prints names, sizes and
//! offsets only.
//!
//! cargo run -p data --release --example list_roundtrip --locked -- <folder of dumped entries>
use std::path::PathBuf;

fn main() {
    let Some(dir) = std::env::args().nth(1).map(PathBuf::from) else {
        eprintln!("usage: list_roundtrip <folder of dumped entries>");
        std::process::exit(1);
    };
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .collect();
    files.sort();
    let mut failed = 0;
    for kind in data::game_lists::KINDS {
        let found = files.iter().find(|p| {
            p.extension()
                .is_some_and(|e| e.to_string_lossy().eq_ignore_ascii_case(kind))
        });
        let Some(path) = found else {
            println!("{kind}: no dumped entry");
            continue;
        };
        let old = std::fs::read(path).expect("dumped entry");
        match data::game_lists::patch(kind, &old, &serde_json::Value::Null) {
            Ok(new) if new == old => println!("{kind}: same, {} bytes", old.len()),
            Ok(new) => {
                failed += 1;
                let at = old.iter().zip(&new).position(|(a, b)| a != b);
                println!(
                    "{kind}: DIFFERENT, {} bytes in, {} out, first difference at {at:?}",
                    old.len(),
                    new.len()
                );
            }
            Err(e) => {
                failed += 1;
                println!("{kind}: could not be read: {e}");
            }
        }
    }
    std::process::exit(i32::from(failed > 0));
}
