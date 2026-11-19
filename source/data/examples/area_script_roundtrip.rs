//! Research tool: checks `data::area_script_write` on the installed area
//! scripts. Give it a private folder of type-13 script entries written by
//! the `file_dump` example; each is read as OpenKH's text, compiled again
//! and put back in place of its own programs, and the bytes compared.
//! Prints names, sizes and offsets only.
//!
//! cargo run -p data --release --example area_script_roundtrip --locked -- <folder of dumped entries>
use std::path::PathBuf;

fn main() {
    let Some(dir) = std::env::args().nth(1).map(PathBuf::from) else {
        eprintln!("usage: area_script_roundtrip <folder of dumped entries>");
        std::process::exit(1);
    };
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        // `<file>.<index>.<type>.<name>`: type 13.
        .filter(|p| {
            let name = p.to_string_lossy().into_owned();
            name.rsplit('.').nth(1) == Some("13")
        })
        .collect();
    files.sort();
    let (mut same, mut failed) = (0, 0);
    for path in &files {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let old = std::fs::read(path).expect("dumped entry");
        let result = data::area_script_write::decompile(&old)
            .and_then(|text| data::area_script_write::compile(&text))
            .and_then(|programs| data::area_script_write::patch(&old, &programs));
        match result {
            Ok(new) if new == old => same += 1,
            Ok(new) => {
                failed += 1;
                let at = old.iter().zip(&new).position(|(a, b)| a != b);
                println!(
                    "{name}: DIFFERENT, {} bytes in, {} out, first difference at {at:?}",
                    old.len(),
                    new.len()
                );
            }
            Err(e) => {
                failed += 1;
                println!("{name}: {e}");
            }
        }
    }
    println!("{same} same, {failed} not");
    std::process::exit(i32::from(failed > 0));
}
