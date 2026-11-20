//! Research tool: checks `data::hd_asset_scan` on installed files. For each
//! path given (or read one a line from a list file after `--list`), the
//! installed file is scanned for where its pictures are, and the result is
//! compared with the offsets the installed package itself stores with the
//! file's HD pictures: the scan is the rule the PC mod tools use to place a
//! mod's HD pictures, so on the game's own files it should give back the
//! game's own offsets. A picture's number is the one in its name (`-3.dds`,
//! `US_title_2ld3.png`); the flag bits above an offset's low 29 are left
//! out of the comparison. Prints names, counts and offsets only.
//!
//! cargo run -p data --release --example hd_scan_check --locked -- <Steam-root> <manifest> [--list <file>] <path>...
use data::{path_lookup::Library, probe_source::ProbeSource};
use std::path::PathBuf;

fn number(name: &str) -> Option<usize> {
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    let digits: String = stem
        .chars()
        .rev()
        .take_while(char::is_ascii_digit)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    digits.parse().ok()
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() < 3 {
        return Err(
            "usage: hd_scan_check <Steam-root> <manifest> [--list <file>] <path>...".into(),
        );
    }
    let mut paths = Vec::new();
    let mut rest = args[2..].iter();
    while let Some(arg) = rest.next() {
        if arg == "--list" {
            let file = rest.next().ok_or("--list needs a file")?;
            paths.extend(std::fs::read_to_string(file)?.lines().map(str::to_owned));
        } else {
            paths.push(arg.clone());
        }
    }
    let source = ProbeSource::bind_session(&PathBuf::from(&args[0]), &PathBuf::from(&args[1]))?;
    source.verify_full_source()?;
    let mut library = Library::open(&source)?;
    let (mut files, mut exact, mut pictures, mut placed) = (0, 0, 0usize, 0usize);
    for path in paths.iter().map(|p| p.trim()).filter(|p| !p.is_empty()) {
        if library.find(path).is_none() {
            continue;
        }
        let Ok(records) = library.read_map_replacements(path) else {
            println!("{path}: its HD pictures could not be read");
            continue;
        };
        if records.is_empty() {
            continue;
        }
        let bytes = library.read_limited(path, 512 << 20)?;
        files += 1;
        let Some(scan) = data::hd_asset_scan::scan(path, &bytes) else {
            println!("{path}: no scan ({} installed pictures)", records.len());
            continue;
        };
        let mut wrong = Vec::new();
        for r in &records {
            let end = r
                .metadata
                .name_bytes
                .iter()
                .position(|&b| b == 0)
                .unwrap_or(32);
            let name = String::from_utf8_lossy(&r.metadata.name_bytes[..end]).into_owned();
            // A sound is found by its name, not by an offset.
            if r.metadata.original_asset_offset == -1 {
                continue;
            }
            pictures += 1;
            let expected = number(&name).and_then(|n| scan.offsets.get(n).copied());
            // (The installed offsets carry flag bits the tools do not write.)
            let same = |a: i32, b: i32| (a ^ b) & 0x1fff_ffff == 0;
            if expected.is_some_and(|e| same(e, r.metadata.original_asset_offset)) {
                placed += 1;
            } else {
                wrong.push(format!(
                    "{name} is at {:#x}, scan says {}",
                    r.metadata.original_asset_offset,
                    expected.map_or("nothing".to_owned(), |o| format!("{o:#x}"))
                ));
            }
        }
        if wrong.is_empty() && scan.count == records.len() {
            exact += 1;
        } else {
            println!(
                "{path}: {} installed, scan counts {}; {} differ: {}",
                records.len(),
                scan.count,
                wrong.len(),
                wrong.iter().take(3).cloned().collect::<Vec<_>>().join("; ")
            );
        }
    }
    println!(
        "{exact} of {files} files scan to exactly the installed offsets; {placed} of {pictures} pictures"
    );
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("hd_scan_check: {error}");
        std::process::exit(1);
    }
}
