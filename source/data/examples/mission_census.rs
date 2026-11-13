//! Research tool: finds every mission BAR (`msn/us/<WWNN>_MS<NNN>.bar`) and
//! prints its entries and its record's sub-records of kind 6 (gauges) and
//! 7 (counters), so the HUD widgets a mission makes can be traced. Prints
//! numbers only; nothing is written. With a third argument, the output of
//! `ard_missions`, it reads the missions the areas name instead (the
//! Coliseum's and the lettered ones too).
//!
//! cargo run -p data --release --example mission_census --locked -- <Steam-root> <manifest> [ard_missions output]
use data::{bar, path_lookup::Library, probe_source::ProbeSource};
use std::path::PathBuf;

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() < 2 {
        return Err("usage: mission_census <Steam-root> <manifest>".into());
    }
    let source = ProbeSource::bind_session(&PathBuf::from(&args[0]), &PathBuf::from(&args[1]))?;
    source.verify_full_source()?;
    let mut library = Library::open(&source)?;
    let mut names = Vec::new();
    if let Some(list) = args.get(2) {
        // The last word of each line of `ard_missions`' output.
        for line in std::fs::read_to_string(list)?.lines() {
            if let Some(n) = line.split_whitespace().last()
                && line.contains("mission ")
                && !names.contains(&format!("msn/us/{n}.bar"))
            {
                names.push(format!("msn/us/{n}.bar"));
            }
        }
    } else {
        let worlds = [
            "AL", "BB", "CA", "DC", "EH", "ES", "EX", "GM", "HB", "HE", "LK", "LM", "MI", "MU",
            "NM", "PO", "TR", "TT", "WI", "ZZ", "TZ", "WM", "ZE", "SP", "FN",
        ];
        for world in worlds {
            for area in 0..100 {
                for n in 0..1000 {
                    names.push(format!("msn/us/{world}{area:02}_MS{n:03}.bar"));
                }
            }
        }
    }
    {
        {
            for name in names {
                if library.find(&name).is_none() {
                    continue;
                }
                let bytes = library.read(&name)?;
                let table = bar::read_bar(&bytes)?;
                let entries: Vec<String> = table
                    .entries
                    .iter()
                    .map(|e| {
                        format!(
                            "{}:{}:{}",
                            e.entry_type,
                            String::from_utf8_lossy(&e.name_bytes).trim_end_matches('\0'),
                            e.size
                        )
                    })
                    .collect();
                let mut subs = Vec::new();
                if let Some(e) = table.entries.iter().find(|e| e.entry_type == 2) {
                    let rec = &bytes[e.offset as usize..e.offset as usize + e.size as usize];
                    let u16_at =
                        |o: usize| rec.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
                    let mut at = 0x1c;
                    while let (Some(kind), Some(count)) = (u16_at(at), u16_at(at + 2)) {
                        if kind == 0 {
                            break;
                        }
                        let body = rec.get(at + 4..at + 4 + 4 * count as usize).unwrap_or(&[]);
                        subs.push(format!(
                            "k{kind}[{}]",
                            body.iter().map(|b| format!("{b:02x}")).collect::<String>()
                        ));
                        at += 4 + 4 * count as usize;
                    }
                }
                println!("{name} | {} | {}", entries.join(" "), subs.join(" "));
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
