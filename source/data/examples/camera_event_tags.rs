//! Research tool: lists the callback Tags (event op 0x51, tag below 100) of
//! the camera events the field starts through FUN_1403ad2d0: the type-22
//! entries of `00battle.bin` (game over, the dead boss, the clears), of every
//! object's `obj/<model>.a.us` (its named camera events: chests, Mickey,
//! object cameras), of the area archives and of the mission BARs
//! (`msn/us/<WWNN>_MS<NNN>.bar`: the start, dead-boss and clear overlays).
//! Each line is `<file> #<index> <entry> tag <n> frame <f>`; at the end the
//! count of each tag.
//! Prints numbers and names only; nothing is written.
//!
//! cargo run -p data --release --example camera_event_tags --locked -- <Steam-root> <manifest>
use data::{
    bar,
    event_script::{self, Command},
    objentry,
    path_lookup::Library,
    probe_source::ProbeSource,
};
use std::{collections::BTreeMap, path::PathBuf};

/// Every two-letter world prefix the area archives use.
const WORLDS: [&str; 22] = [
    "al", "bb", "ca", "dc", "eh", "es", "gm", "hb", "he", "lk", "lm", "mu", "nm", "po", "ps", "tr",
    "tt", "wi", "wm", "zz", "di", "ex",
];

fn tags_of(
    file: &str,
    bytes: &[u8],
    counts: &mut BTreeMap<i32, usize>,
) -> Result<(), Box<dyn std::error::Error>> {
    let Ok(table) = bar::read_bar(bytes) else {
        return Ok(());
    };
    for (index, e) in table.entries.iter().enumerate() {
        if e.entry_type != 22 {
            continue;
        }
        let (Ok(at), Ok(size)) = (usize::try_from(e.offset), usize::try_from(e.size)) else {
            continue;
        };
        let Some(script) = bytes.get(at..at + size) else {
            continue;
        };
        let name = String::from_utf8_lossy(&e.name_bytes)
            .trim_end_matches('\0')
            .to_string();
        let Ok(commands) = event_script::read(script) else {
            println!("{file} #{index} {name} undecodable");
            continue;
        };
        for c in commands {
            if let Command::Tag { frame, tag, .. } = c
                && tag < 100
            {
                println!("{file} #{index} {name} tag {tag} frame {frame}");
                *counts.entry(tag).or_default() += 1;
            }
        }
    }
    Ok(())
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 2 {
        return Err("usage: camera_event_tags <Steam-root> <manifest>".into());
    }
    let source = ProbeSource::bind_session(&PathBuf::from(&args[0]), &PathBuf::from(&args[1]))?;
    source.verify_full_source()?;
    let mut library = Library::open(&source)?;
    let mut counts = BTreeMap::new();
    let battle = library.read("00battle.bin")?;
    tags_of("00battle.bin", &battle, &mut counts)?;
    let objects = objentry::read(&library.read("00objentry.bin")?)?;
    let mut models: Vec<String> = objects
        .iter()
        .map(|o| {
            String::from_utf8_lossy(&o.model_name)
                .trim_end_matches('\0')
                .to_string()
        })
        .filter(|m| !m.is_empty())
        .collect();
    models.sort();
    models.dedup();
    for model in models {
        let name = format!("obj/{model}.a.us");
        if library.find(&name).is_none() {
            continue;
        }
        let bytes = library.read(&name)?;
        tags_of(&name, &bytes, &mut counts)?;
    }
    for world in WORLDS {
        for area in 0..100 {
            let name = format!("ard/us/{world}{area:02}.ard");
            if library.find(&name).is_none() {
                continue;
            }
            let bytes = library.read(&name)?;
            tags_of(&name, &bytes, &mut counts)?;
        }
    }
    let worlds = [
        "AL", "BB", "CA", "DC", "EH", "ES", "EX", "GM", "HB", "HE", "LK", "LM", "MI", "MU", "NM",
        "PO", "TR", "TT", "WI", "ZZ", "TZ", "WM", "ZE", "SP", "FN",
    ];
    for world in worlds {
        for area in 0..100 {
            for n in 0..1000 {
                let name = format!("msn/us/{world}{area:02}_MS{n:03}.bar");
                if library.find(&name).is_none() {
                    continue;
                }
                let bytes = library.read(&name)?;
                tags_of(&name, &bytes, &mut counts)?;
            }
        }
    }
    for (tag, n) in counts {
        println!("tag {tag}: {n}");
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
