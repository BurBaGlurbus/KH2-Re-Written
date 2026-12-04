//! Research tool: decodes every event script (ARD entries of type 22) of the
//! installed game and counts each opcode: how many records, how many events
//! use it, and how many records this crate still keeps raw. With `--raw <hex>`
//! it also prints every raw record of that opcode (event, size, payload) so
//! its layout can be checked against the executable's handler. `--look`
//! lists every look-at record (0x36) with its actor's name; `--dump <area>:<name>`
//! prints one event's decoded records; `--list <hex>[,<hex>]` prints every
//! decoded record of those opcodes with its event; `--texture-ranges` lists
//! every event whose actors' motions hold range trigger 0x17 (a texture
//! animation in place of the idle one) with how many. Prints to
//! stdout only; nothing is written.
//!
//! cargo run -p data --release --example event_census --locked -- <Steam-root> <manifest> [--raw 1f] [--look] [--dump 02:204] [--list 0b] [--worlds tt,hb]
use data::{
    bar,
    event_script::{self, Command, Load},
    path_lookup::Library,
    probe_source::ProbeSource,
};
use std::{collections::BTreeMap, path::PathBuf};

/// Every two-letter world prefix the area archives use.
const WORLDS: [&str; 22] = [
    "al", "bb", "ca", "dc", "eh", "es", "gm", "hb", "he", "lk", "lm", "mu", "nm", "po", "ps", "tr",
    "tt", "wi", "wm", "zz", "di", "ex",
];

fn opcode_of(record: &[u8]) -> u16 {
    u16::from_le_bytes([record[2], record[3]])
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        return Err(
            "usage: event_census <Steam-root> <manifest> [--raw <hex>] [--worlds a,b]".into(),
        );
    }
    let raw: Option<u16> = args
        .iter()
        .position(|a| a == "--raw")
        .and_then(|i| args.get(i + 1))
        .and_then(|h| u16::from_str_radix(h.trim_start_matches("0x"), 16).ok());
    let look = args.iter().any(|a| a == "--look");
    let texture_ranges = args.iter().any(|a| a == "--texture-ranges");
    // `--list 0b,0c`: the opcodes whose decoded records are printed.
    let list: Vec<u16> = args
        .iter()
        .position(|a| a == "--list")
        .and_then(|i| args.get(i + 1))
        .map(|h| {
            h.split(',')
                .filter_map(|h| u16::from_str_radix(h.trim_start_matches("0x"), 16).ok())
                .collect()
        })
        .unwrap_or_default();
    // `--dump <area>:<name>`: every decoded record of that event.
    let dump: Option<String> = args
        .iter()
        .position(|a| a == "--dump")
        .and_then(|i| args.get(i + 1))
        .cloned();
    let worlds: Vec<String> = args
        .iter()
        .position(|a| a == "--worlds")
        .and_then(|i| args.get(i + 1))
        .map_or_else(
            || WORLDS.iter().map(|w| (*w).to_owned()).collect(),
            |w| w.split(',').map(str::to_owned).collect(),
        );
    let source = ProbeSource::bind_session(&PathBuf::from(&args[0]), &PathBuf::from(&args[1]))?;
    source.verify_full_source()?;
    let mut library = Library::open(&source)?;
    // opcode -> (records, events, raw records)
    let mut counts: BTreeMap<u16, (usize, usize, usize)> = BTreeMap::new();
    // Sub-records of 0x24 ReadAssets still kept raw, by opcode.
    let mut raw_loads: BTreeMap<u16, usize> = BTreeMap::new();
    let (mut events, mut undecodable) = (0usize, 0usize);
    let mut range_motions_read = 0usize;
    // Every range trigger's id in those motions, by records.
    let mut range_kinds: BTreeMap<u8, usize> = BTreeMap::new();
    for world in &worlds {
        for area in 0..100 {
            let name = format!("ard/us/{world}{area:02}.ard");
            if library.find(&name).is_none() {
                continue;
            }
            let ard = library.read(&name)?;
            let table = bar::read_bar(&ard)?;
            for e in &table.entries {
                if e.entry_type != 22 || e.offset <= 0 {
                    continue;
                }
                let bytes = &ard[e.offset as usize..e.offset as usize + e.size as usize];
                let label = String::from_utf8_lossy(&e.name_bytes)
                    .trim_end_matches(['\0', ' '])
                    .to_owned();
                events += 1;
                let decoded = match event_script::read(bytes) {
                    Ok(c) => c,
                    Err(err) => {
                        undecodable += 1;
                        println!("{name} {label}: undecodable ({err})");
                        continue;
                    }
                };
                if dump.as_deref() == Some(format!("{area:02}:{label}").as_str()) {
                    for command in &decoded {
                        println!("{name} {label}: {command:?}");
                    }
                }
                // `--look`: every 0x36 record with its actor's name.
                if look {
                    for command in &decoded {
                        if let Command::LookAt {
                            frame,
                            actor,
                            yaw,
                            pitch,
                            frames,
                            release,
                        } = *command
                        {
                            let who = decoded.iter().find_map(|c| match c {
                                Command::Actor { actor: a, name, .. } if *a == actor => {
                                    Some(name.as_str())
                                }
                                _ => None,
                            });
                            println!(
                                "look {name} {label} frame {frame} actor {actor} {} yaw {yaw} pitch {pitch} frames {frames} release {release}",
                                who.unwrap_or("?")
                            );
                        }
                    }
                }
                if texture_ranges {
                    let (ranges, motions, read) =
                        texture_range_count(&mut library, &decoded, &mut range_kinds);
                    range_motions_read += read;
                    if ranges > 0 {
                        println!("texture-ranges {name} {label}: {ranges} in {motions} motions");
                    }
                }
                // Walk the raw records alongside the decoded ones.
                let mut at = 0;
                let mut seen = std::collections::BTreeSet::new();
                for command in &decoded {
                    let size = u16::from_le_bytes([bytes[at], bytes[at + 1]]) as usize;
                    let record = &bytes[at..at + size];
                    let opcode = opcode_of(record);
                    let entry = counts.entry(opcode).or_default();
                    entry.0 += 1;
                    if seen.insert(opcode) {
                        entry.1 += 1;
                    }
                    if let Command::Loads { loads, .. } = command {
                        for load in loads {
                            if let Load::Other { opcode, .. } = load {
                                *raw_loads.entry(*opcode).or_default() += 1;
                            }
                        }
                    }
                    if list.contains(&opcode) {
                        println!("list {opcode:02x} {name} {label}: {command:?}");
                    }
                    if matches!(command, Command::Other { .. }) {
                        entry.2 += 1;
                        if raw == Some(opcode) {
                            let hex: String =
                                record[4..].iter().map(|b| format!("{b:02x}")).collect();
                            println!("raw {opcode:02x} {name} {label} size {size}: {hex}");
                        }
                    }
                    at += size;
                }
            }
        }
    }
    println!("events {events}, undecodable {undecodable}");
    if texture_ranges {
        println!(
            "texture-ranges: {range_motions_read} motions read; range triggers by id {range_kinds:?}"
        );
    }
    println!("opcode records events raw");
    for (opcode, (records, in_events, raw)) in counts {
        println!("{opcode:02x} {records} {in_events} {raw}");
    }
    println!("raw load sub-records: {raw_loads:?}");
    Ok(())
}

/// Range trigger 0x17 records in the event's motions, and how many of its
/// motions hold one (`anm/us/<dir>/<actor>/<file>.anb`, as the event player
/// reads them), and how many motions were read.
fn texture_range_count(
    library: &mut Library,
    decoded: &[Command],
    kinds: &mut BTreeMap<u8, usize>,
) -> (usize, usize, usize) {
    let mut actors = BTreeMap::new();
    let mut motions = std::collections::BTreeSet::new();
    for command in decoded {
        match command {
            Command::Loads { loads, .. } => {
                for l in loads {
                    match l {
                        Load::Actor { actor, name, .. } => {
                            actors.insert(*actor, name.clone());
                        }
                        Load::Motion { actor, name, .. } => {
                            motions.insert((*actor, name.clone()));
                        }
                        _ => {}
                    }
                }
            }
            Command::Actor { actor, name, .. } => {
                actors.entry(*actor).or_insert_with(|| name.clone());
            }
            Command::Animation { actor, name, .. } => {
                motions.insert((*actor, name.clone()));
            }
            _ => {}
        }
    }
    let (mut ranges, mut with, mut read) = (0, 0, 0);
    for (actor, script) in motions {
        let Some(actor_name) = actors.get(&actor) else {
            continue;
        };
        let Some((dir, file)) = script
            .strip_prefix("anm_")
            .and_then(|rest| rest.split_once('/'))
        else {
            continue;
        };
        let Ok(anb) = library.read(&format!("anm/us/{dir}/{actor_name}/{file}.anb")) else {
            continue;
        };
        read += 1;
        let entries = data::motion_trigger::inspect_anb(&anb).unwrap_or_default();
        let mut n = 0;
        for r in entries.iter().flat_map(|e| e.records.ranges.iter()) {
            *kinds.entry(r.trigger).or_default() += 1;
            n += usize::from(r.trigger == 0x17);
        }
        ranges += n;
        with += usize::from(n > 0);
    }
    (ranges, with, read)
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
