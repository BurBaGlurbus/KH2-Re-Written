//! Research probe: every field gimmick (an `F_` model) placed in the areas'
//! spawn sets (`ard/us/<world><area>.ard`, BAR type 12), with the areas it
//! stands in. Prints counts only; with a model named, also the spawn sets
//! (`<area>/<set name>`) that place it. A name ending in `*` is a prefix (any
//! model, not only `F_`), and a fourth argument keeps one area (`hb22`).
use data::{ard, bar, objentry, path_lookup::Library, probe_source::ProbeSource};
use std::collections::BTreeMap;
use std::path::PathBuf;

const WORLDS: [&str; 19] = [
    "al", "bb", "ca", "dc", "di", "eh", "es", "gm", "hb", "he", "lk", "lm", "mu", "nm", "po", "tr",
    "tt", "wi", "wm",
];

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    if !(2..=4).contains(&args.len()) {
        return Err("usage: gimmick_census <Steam-root> <manifest> [<model>[*] [<area>]]".into());
    }
    let wanted = args.get(2).map(|m| m.to_string_lossy().into_owned());
    let only = args.get(3).map(|m| m.to_string_lossy().into_owned());
    let matches = |model: &str| match wanted.as_deref() {
        Some(w) => match w.strip_suffix('*') {
            Some(prefix) => model.starts_with(prefix),
            None => model == w,
        },
        None => false,
    };
    let mut sets: Vec<String> = Vec::new();
    // For the named model: (point kind, point flags, spawn type) -> count.
    let mut shapes: BTreeMap<(u8, u8, u8), usize> = BTreeMap::new();
    let source = ProbeSource::bind_session(&args[0], &args[1])?;
    source.verify_session()?;
    let mut library = Library::open(&source)?;
    let objects = objentry::read(&library.read("00objentry.bin")?)?;
    // model -> (object type, placements, areas)
    let mut found: BTreeMap<String, (u8, usize, Vec<String>)> = BTreeMap::new();
    for world in WORLDS {
        for area in 0..64 {
            let name = format!("ard/us/{world}{area:02}.ard");
            let Ok(bytes) = library.read(&name) else {
                continue;
            };
            let Ok(table) = bar::read_bar(&bytes) else {
                continue;
            };
            for entry in &table.entries {
                if entry.entry_type != 12 || entry.offset < 0 {
                    continue;
                }
                let start = entry.offset as usize;
                let Some(body) = bytes.get(start..start + entry.size as usize) else {
                    continue;
                };
                let Ok(set) = ard::spawn_set(body) else {
                    continue;
                };
                for point in &set.points {
                    for e in &point.entities {
                        let Some(o) = objects.iter().find(|o| o.object_id == e.object) else {
                            continue;
                        };
                        let model = String::from_utf8_lossy(&o.model_name)
                            .trim_end_matches('\0')
                            .to_string();
                        if !model.starts_with("F_") && !matches(&model) {
                            continue;
                        }
                        let row =
                            found
                                .entry(model.clone())
                                .or_insert((o.object_type, 0, Vec::new()));
                        row.1 += 1;
                        let here = format!("{world}{area:02}");
                        if matches(&model) && only.as_deref().is_none_or(|a| a == here) {
                            let set = String::from_utf8_lossy(&entry.name_bytes)
                                .trim_end_matches('\0')
                                .to_string();
                            *shapes
                                .entry((point.kind, point.flags, e.spawn_type))
                                .or_default() += 1;
                            let at = format!("{here}/{set}");
                            if !sets.contains(&at) {
                                sets.push(at);
                            }
                        }
                        if !row.2.contains(&here) {
                            row.2.push(here);
                        }
                    }
                }
            }
        }
    }
    let mut rows: Vec<_> = found.into_iter().collect();
    rows.sort_by(|a, b| b.1.1.cmp(&a.1.1).then(a.0.cmp(&b.0)));
    for (model, (kind, count, areas)) in rows {
        println!(
            "{model} type {kind} placed {count} in {}: {}",
            areas.len(),
            areas.join(" ")
        );
    }
    if let Some(model) = wanted {
        println!("{model} spawn sets: {}", sets.join(" "));
        println!("{model} (point kind, point flags, spawn type) counts: {shapes:?}");
        // The area programs (type 13 `map` / `btl` / `evt`) that name
        // those sets, by the set's tag in a command's words.
        let mut named = Vec::new();
        for at in &sets {
            let Some((here, set)) = at.split_once('/') else {
                continue;
            };
            let Ok(bytes) = library.read(&format!("ard/us/{here}.ard")) else {
                continue;
            };
            let Ok(table) = bar::read_bar(&bytes) else {
                continue;
            };
            let want = ard::tag(set);
            for entry in table.entries.iter().filter(|e| e.entry_type == 13) {
                let start = entry.offset.max(0) as usize;
                let Some(body) = bytes.get(start..start + entry.size as usize) else {
                    continue;
                };
                let group = String::from_utf8_lossy(&entry.name_bytes)
                    .trim_end_matches('\0')
                    .to_string();
                for id in ard::program_ids(body).unwrap_or_default() {
                    let Ok(Some(commands)) = ard::program(body, id) else {
                        continue;
                    };
                    let nested = commands
                        .iter()
                        .flat_map(|c| c.nested().unwrap_or_default())
                        .collect::<Vec<_>>();
                    if commands
                        .iter()
                        .chain(&nested)
                        .any(|c| c.args.contains(&want))
                    {
                        named.push(format!("{here} {group} {id} -> {set}"));
                    }
                }
            }
        }
        println!("{model} programs: {}", named.join("; "));
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("gimmick_census: {e}");
        std::process::exit(1);
    }
}
