//! Research tool: the reaction-command inventory of the installed game. Prints
//! the 03system `cmd` records (id, dispatcher case, priority, mark, decider,
//! chain state, flags and the name from `msg/us/sys.bar`), then for every
//! objentry model the commands its own data grants: the REACTION shapes of its
//! collision table (BAR type 23, kind 5: the argument is the command,
//! FUN_140407de0), its capture slots, and the motion ranges that switch a
//! REACTION group or command on (4, 6: FUN_14040d810) or carry a command
//! (range 20: the manager's record 1, FUN_1403b2850; 25: the partner's
//! command; 26: the state a follow-up chains from, FUN_1403ba070). Prints
//! names and numbers only.
//!
//! cargo run -p data --release --example reaction_inventory --locked -- <Steam-root> <manifest>
use data::{
    bar, command_table, motion_trigger, object_collision, objentry, path_lookup::Library,
    probe_source::ProbeSource,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

fn text(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    bytes[..end]
        .iter()
        .map(|&b| match b {
            0x01 => ' ',
            0x21..=0x2a => char::from(b'0' + (b - 0x21)),
            0x2e..=0x47 => char::from(b'A' + (b - 0x2e)),
            0x9a..=0xb3 => char::from(b'a' + (b - 0x9a)),
            0x48 => '!',
            0x49 => '?',
            0x4f => '.',
            0x66 => '-',
            0xec => '\'',
            _ => '*',
        })
        .collect()
}

fn messages(archive: &[u8]) -> BTreeMap<u32, String> {
    let mut out = BTreeMap::new();
    let Ok(table) = bar::read_bar(archive) else {
        return out;
    };
    let Some(e) = table.entries.iter().find(|e| e.entry_type == 2) else {
        return out;
    };
    let d = &archive[e.offset as usize..e.offset as usize + e.size as usize];
    let count = u32::from_le_bytes(d[4..8].try_into().unwrap()) as usize;
    for k in 0..count {
        let at = 8 + k * 8;
        let id = u32::from_le_bytes(d[at..at + 4].try_into().unwrap());
        let off = u32::from_le_bytes(d[at + 4..at + 8].try_into().unwrap()) as usize;
        if let Some(b) = d.get(off..) {
            out.insert(id, text(b));
        }
    }
    out
}

fn entry<'a>(bytes: &'a [u8], table: &bar::BarInventory, kind: u16) -> Option<&'a [u8]> {
    let e = table.entries.iter().find(|e| e.entry_type == kind)?;
    bytes.get(e.offset as usize..e.offset as usize + e.size as usize)
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() < 2 {
        return Err("usage: reaction_inventory <Steam-root> <manifest>".into());
    }
    let source = ProbeSource::bind_session(&PathBuf::from(&args[0]), &PathBuf::from(&args[1]))?;
    source.verify_full_source()?;
    let mut library = Library::open(&source)?;
    let names = messages(&library.read("msg/us/sys.bar")?);
    let system = library.read("03system.bin")?;
    let table = bar::read_bar(&system)?;
    let cmd = table
        .entries
        .iter()
        .find(|e| e.name_bytes == *b"cmd\0")
        .ok_or("cmd table absent")?;
    let commands =
        command_table::read(&system[cmd.offset as usize..cmd.offset as usize + cmd.size as usize])?;
    for c in &commands {
        let r = &c.reaction;
        println!(
            "cmd {} exec {} arg {} pri {:#x} mark {} decider {} chain {} action {} camera {} dist {} flags {:#x} group {} name {:#x} \"{}\"",
            c.id,
            c.execute,
            c.argument,
            r.priority,
            r.mark,
            c.decider,
            c.chain,
            r.action,
            r.camera,
            r.distance,
            c.flags,
            c.group,
            c.name,
            names
                .get(&(c.name & 0x7fff))
                .map(String::as_str)
                .unwrap_or("")
        );
    }
    let objects = objentry::read(&library.read("00objentry.bin")?)?;
    let mut seen = BTreeSet::new();
    for o in &objects {
        let model = String::from_utf8_lossy(&o.model_name).into_owned();
        let mset = String::from_utf8_lossy(&o.animation_name).into_owned();
        if model.is_empty() || !seen.insert((model.clone(), mset.clone())) {
            continue;
        }
        let mut lines = Vec::new();
        if let Ok(bytes) = library.read(&format!("obj/{model}.mdlx"))
            && let Ok(t) = bar::read_bar(&bytes)
            && let Some(p) = entry(&bytes, &t, 23)
            && let Ok(shapes) = object_collision::read(p)
        {
            let groups = object_collision::default_groups(p).unwrap_or(0);
            for s in shapes
                .iter()
                .filter(|s| s.kind == object_collision::REACTION)
            {
                lines.push(format!(
                    "  shape cmd {} group {} on {} bone {} at {:?} r {} h {}",
                    s.argument,
                    s.group,
                    groups & (1 << (s.group as u32 & 31)) != 0,
                    s.bone,
                    s.position,
                    s.radius,
                    s.height
                ));
            }
        }
        if !mset.is_empty()
            && let Ok(bytes) = library.read(&format!("obj/{mset}"))
            && let Ok(t) = bar::read_bar(&bytes)
        {
            for (slot, e) in t.entries.iter().enumerate() {
                let Some(anb) = bytes
                    .get(e.offset as usize..e.offset as usize + e.size as usize)
                    .filter(|b| !b.is_empty())
                else {
                    continue;
                };
                // A capture slot (FUN_1403c65e0): a nested archive whose
                // first entry names the captured rig (0010 is Sora's).
                if let Ok(inner) = bar::read_bar(anb)
                    && let Some(first) = inner.entries.first()
                    && first.name_bytes.iter().all(u8::is_ascii_digit)
                {
                    let rig = String::from_utf8_lossy(&first.name_bytes).into_owned();
                    let mut ranges = Vec::new();
                    for e in &inner.entries {
                        let Some(sub) = anb
                            .get(e.offset as usize..e.offset as usize + e.size as usize)
                            .filter(|b| !b.is_empty())
                        else {
                            continue;
                        };
                        for r in motion_trigger::inspect_anb(sub)
                            .into_iter()
                            .flatten()
                            .flat_map(|f| f.records.ranges)
                            .filter(|r| matches!(r.trigger, 10 | 20 | 25 | 26 | 0x21))
                        {
                            ranges.push(format!(
                                "{}:{}..{}{:?}",
                                r.trigger, r.start_frame, r.end_frame, r.parameters
                            ));
                        }
                    }
                    lines.push(format!(
                        "  capture slot {slot} rig {rig} ranges {}",
                        ranges.join(" ")
                    ));
                    continue;
                }
                let Ok(found) = motion_trigger::inspect_anb(anb) else {
                    continue;
                };
                for r in found.iter().flat_map(|f| f.records.ranges.iter()) {
                    if matches!(r.trigger, 4 | 6 | 20 | 25 | 26) {
                        lines.push(format!(
                            "  motion slot {slot} range {} {}..{} {:?}",
                            r.trigger, r.start_frame, r.end_frame, r.parameters
                        ));
                    }
                }
            }
        }
        if !lines.is_empty() {
            println!(
                "obj {} type {} model {model} mset {mset}",
                o.object_id, o.object_type
            );
            for l in lines {
                println!("{l}");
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
