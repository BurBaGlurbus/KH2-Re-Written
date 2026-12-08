//! Research tool: the story as the installed data lays it out
//! (`area::story_chain`): every hop from New Game to the ending, how each was
//! reached, and a summary of the signals the walk raised and the flags it set
//! itself (what the field must raise for the story to go on).
//!
//! cargo run -p area --release --example story_census --locked -- <Steam-root> <manifest> [max hops]
//!
//! Research modes, each alone:
//! - `--entries tt10`: every program's entries, op 0x19 flags, missions and world scripts of one area;
//! - `--setters 0x835,0x8002007a`: who sets a flag (00progress op 12/7, op 0x19, entry flags), who writes a
//!   program (`0x8000_0000 | world << 16 | program`: op 1 records) and which entries jump to one
//!   (`world << 16 | program`);
//! - `--dump-ard tt10 <dir>` or `--dump-ard msn/us/<name>.bar <dir>`: every BAR entry to a file;
//! - `--dump-file <path> <out>`: one installed file as it is;
//! - `--zz`: what world 0's flags write into the program table.
use area::progress::{self, Progress};
use area::script::{self, Location, ScriptRandom};
use area::story_chain::{self, AreaScripts, Reach};
use area::world_state::WorldTables;
use data::{bar, debug_names::DebugNames, path_lookup::Library, probe_source::ProbeSource};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Arc;

struct Flags<'a>(&'a Progress);
impl script::Game for Flags<'_> {
    fn flag_set(&self, flag: u32) -> bool {
        self.0.test(flag)
    }
}

fn tag(s: &str) -> u32 {
    let mut b = [0u8; 4];
    b[..s.len()].copy_from_slice(s.as_bytes());
    u32::from_le_bytes(b)
}

fn name4(v: u32) -> String {
    let b = v.to_le_bytes();
    let end = b.iter().position(|&c| c == 0).unwrap_or(4);
    String::from_utf8_lossy(&b[..end]).into_owned()
}

fn place_name(w: u8, a: u8) -> String {
    format!(
        "{}{:02}",
        progress::WORLDS.get(w as usize).unwrap_or(&"??"),
        a
    )
}

struct World {
    library: Library,
    ards: HashMap<(u8, u8), Option<AreaScripts>>,
    program_areas: Vec<Vec<(u16, u16)>>,
    names: DebugNames,
}

impl story_chain::Source for World {
    fn scripts(&mut self, world: u8, area: u8) -> Option<&AreaScripts> {
        if !self.ards.contains_key(&(world, area)) {
            let loaded = (|| {
                let code = progress::WORLDS.get(world as usize)?;
                let bytes = self
                    .library
                    .read(&format!("ard/us/{code}{area:02}.ard"))
                    .ok()?;
                let table = bar::read_bar(&bytes).ok()?;
                Some(["map", "btl", "evt"].map(|n| {
                    table
                        .entries
                        .iter()
                        .find(|e| e.entry_type == 13 && u32::from_le_bytes(e.name_bytes) == tag(n))
                        .and_then(|e| {
                            bytes
                                .get(e.offset as usize..e.offset as usize + e.size as usize)
                                .map(<[u8]>::to_vec)
                        })
                }))
            })();
            self.ards.insert((world, area), loaded);
        }
        self.ards.get(&(world, area)).and_then(Option::as_ref)
    }

    fn program_areas(&self) -> &[Vec<(u16, u16)>] {
        &self.program_areas
    }
}

/// Who names each wanted flag: 00progress op 12 (set) and op 7 (clear),
/// and every area program's op 0x19 (set on load) and entry flags.
fn setters(scripts: &[Option<Vec<u8>>], library: &mut Library, want: &[u32]) {
    for (world, script) in scripts.iter().enumerate() {
        let Some(script) = script else { continue };
        let read = |at: usize| {
            script
                .get(at..at + 2)
                .map(|b| u16::from_le_bytes([b[0], b[1]]))
        };
        let Some(first) = read(0) else { continue };
        for slot in 0..first as usize / 2 {
            let Some(mut at) = read(slot * 2).map(usize::from) else {
                continue;
            };
            if at == 0 {
                continue;
            }
            while let Some(&op) = script.get(at) {
                if op == 0 {
                    break;
                }
                let Some(&n) = script.get(at + 1) else { break };
                if op == 1 {
                    // Program writes: `{area, map, btl, evt}` records; a wanted
                    // `0x8000_0000 | world << 16 | program`.
                    for r in 0..n as usize / 4 {
                        let v: Vec<u16> = (0..4)
                            .filter_map(|k| read(at + 2 + (r * 4 + k) * 2))
                            .collect();
                        if v.len() == 4
                            && v[1..].iter().any(|&p| {
                                p != 0xffff
                                    && want.contains(
                                        &(0x8000_0000 | (world as u32) << 16 | u32::from(p)),
                                    )
                            })
                        {
                            println!(
                                "program write {}={:?} in flag {:#06x}'s script",
                                place_name(world as u8, v[0] as u8),
                                &v[1..],
                                world * 0x400 + slot
                            );
                        }
                    }
                }
                if op == 12 || op == 7 {
                    for k in 0..n as usize {
                        if let Some(f) = read(at + 2 + k * 2)
                            && want.contains(&u32::from(f))
                        {
                            println!(
                                "{f:#06x}: 00progress op {op} in flag {:#06x}'s script",
                                world * 0x400 + slot
                            );
                        }
                    }
                }
                at += n as usize * 2 + 2;
            }
        }
    }
    for (world, code) in progress::WORLDS.iter().enumerate() {
        for area in 0..64u8 {
            let Ok(bytes) = library.read(&format!("ard/us/{code}{area:02}.ard")) else {
                continue;
            };
            let Ok(table) = bar::read_bar(&bytes) else {
                continue;
            };
            for e in table.entries.iter().filter(|e| e.entry_type == 13) {
                let Some(d) = bytes.get(e.offset as usize..e.offset as usize + e.size as usize)
                else {
                    continue;
                };
                for id in data::ard::program_ids(d).unwrap_or_default() {
                    let Ok(Some(commands)) = data::ard::program(d, id) else {
                        continue;
                    };
                    let mut stack = commands;
                    while let Some(c) = stack.pop() {
                        if c.op == 0x1c {
                            stack.extend(c.nested().unwrap_or_default());
                        }
                        let named: Vec<u32> = match c.op {
                            0x19 => c.args.iter().map(|&a| a & 0xffff).collect(),
                            _ => Vec::new(),
                        };
                        for f in named.into_iter().filter(|f| want.contains(f)) {
                            println!(
                                "{f:#06x}: {} {} program {id} op 0x19 (set on load)",
                                place_name(world as u8, area),
                                name4(u32::from_le_bytes(e.name_bytes))
                            );
                        }
                        if c.op == 0x0c {
                            // sub-op 2 is the entry's flag
                            let a = &c.args;
                            let mut k = 1;
                            while k < a.len() {
                                let sub = a[k] & 0xffff;
                                let v = a[k] >> 16;
                                match sub {
                                    0 => k += 2,
                                    1 => {
                                        // A jump by program id (kind 2) to a wanted
                                        // `world << 16 | program`.
                                        let j: Vec<i16> = a[k + 1..(k + 4).min(a.len())]
                                            .iter()
                                            .flat_map(|&x| {
                                                [x as u16 as i16, (x >> 16) as u16 as i16]
                                            })
                                            .collect();
                                        if j.len() == 6
                                            && j[0] == 2
                                            && want.contains(&(0x10000 * j[1] as u32 + j[4] as u32))
                                        {
                                            println!(
                                                "jump to {}:{}: {} {} program {id} entry signal {}",
                                                j[1],
                                                j[4],
                                                place_name(world as u8, area),
                                                name4(u32::from_le_bytes(e.name_bytes)),
                                                a[0] as u16 as i16
                                            );
                                        }
                                        k += 4
                                    }
                                    6 => k += (v as usize) + 1,
                                    _ => {
                                        if sub == 2 && want.contains(&v) {
                                            println!(
                                                "{v:#06x}: {} {} program {id} entry signal {} (set when fired)",
                                                place_name(world as u8, area),
                                                name4(u32::from_le_bytes(e.name_bytes)),
                                                a[0] as u16 as i16
                                            );
                                        }
                                        k += 1;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        return Err("usage: story_census <Steam-root> <manifest> [max hops]".into());
    }
    let max_hops: usize = args.get(2).and_then(|a| a.parse().ok()).unwrap_or(2000);
    let source = ProbeSource::bind_session(&PathBuf::from(&args[0]), &PathBuf::from(&args[1]))?;
    source.verify_full_source()?;
    let mut library = Library::open(&source)?;
    let names = DebugNames::read(&mut library);
    let progress_bytes = library.read("00progress.bin")?;
    let table = bar::read_bar(&progress_bytes)?;
    let scripts = progress::WORLDS
        .iter()
        .map(|code| {
            let mut name = [0u8; 4];
            name[..2].copy_from_slice(code.as_bytes());
            table
                .entries
                .iter()
                .find(|e| e.name_bytes == name)
                .and_then(|e| {
                    progress_bytes
                        .get(e.offset as usize..e.offset as usize + e.size as usize)
                        .map(<[u8]>::to_vec)
                })
        })
        .collect::<Vec<Option<Vec<u8>>>>();
    let raw_scripts: Vec<Option<Vec<u8>>> = scripts.clone();
    let mut progress = Progress::new(scripts);
    if let Some(e) = table.entries.iter().find(|e| e.name_bytes[..3] == *b"dsa")
        && let Some(b) = progress_bytes.get(e.offset as usize..e.offset as usize + e.size as usize)
    {
        progress.set_dsa(b);
    }
    let landing = library.read("70landing.bar")?;
    let points = library.read("00worldpoint.bin")?;
    let tables = Arc::new(WorldTables::read(&progress_bytes, &landing, &points)?);
    progress.set_world_tables(tables.clone());
    progress.start_world_events();
    let program_areas = library
        .read("07localset.bin")
        .ok()
        .and_then(|b| data::world_map::read_program_areas(&b).ok())
        .unwrap_or_default();
    let mut w = World {
        library,
        ards: HashMap::new(),
        program_areas,
        names,
    };
    if let Some(i) = args.iter().position(|a| a == "--entries") {
        // Every program's entries of one area ("tt10"), its own op 0x19 flags
        // and missions, as each program alone gives them.
        let code = &args[i + 1];
        let world = progress::world_index(&code[..2]).ok_or("world code")?;
        let area: u8 = code[2..].parse()?;
        let scripts = story_chain::Source::scripts(&mut w, world, area)
            .ok_or("no ARD")?
            .clone();
        for (g, script) in scripts.iter().enumerate() {
            let Some(script) = script else { continue };
            for id in data::ard::program_ids(script).unwrap_or_default() {
                let mut refs: [Option<&[u8]>; 3] = [None; 3];
                refs[g] = Some(script);
                let mut programs = [-1i16; 3];
                programs[g] = id;
                let loc = Location {
                    world,
                    area,
                    entrance: 0,
                    programs,
                };
                let Ok(s) = script::run(
                    &loc,
                    refs,
                    &mut ScriptRandom::default(),
                    &mut Flags(&progress),
                ) else {
                    continue;
                };
                if s.events.is_empty()
                    && s.set_flags.is_empty()
                    && s.missions.is_empty()
                    && s.world_scripts.is_empty()
                {
                    continue;
                }
                println!(
                    "{} {} program {id}: set {:x?} missions {:?} world scripts {:?}",
                    code,
                    ["map", "btl", "evt"][g],
                    s.set_flags,
                    s.missions,
                    s.world_scripts
                );
                for e in &s.events {
                    println!(
                        "    signal {:#x} arg {} flag {:#x} {} event {} jump {:?} gifts {:?}",
                        e.signal,
                        e.spawn_id,
                        e.flag.unwrap_or(-1),
                        e.flag
                            .filter(|&f| f >= 0)
                            .and_then(|f| w.names.progress_name(f as u32))
                            .unwrap_or(""),
                        e.event
                            .map_or("-".into(), |(n, m)| format!("{}(mode {m})", name4(n))),
                        e.jump,
                        e.gifts
                    );
                }
            }
        }
        return Ok(());
    }
    if let Some(i) = args.iter().position(|a| a == "--dump-file") {
        // One installed file as it is.
        std::fs::write(&args[i + 2], w.library.read(&args[i + 1])?)?;
        return Ok(());
    }
    if let Some(i) = args.iter().position(|a| a == "--dump-ard") {
        // Every BAR entry of one ARD as `<dir>/<index>-<type>-<name>.bin`.
        // A name with a '/' is a whole path ("msn/us/TT10_WORK_TIMBER.bar").
        let path = if args[i + 1].contains('/') {
            args[i + 1].clone()
        } else {
            format!("ard/us/{}.ard", args[i + 1])
        };
        let bytes = w.library.read(&path)?;
        let dir = PathBuf::from(&args[i + 2]);
        for (k, e) in bar::read_bar(&bytes)?.entries.iter().enumerate() {
            if let Some(d) = bytes.get(e.offset as usize..e.offset as usize + e.size as usize) {
                let n = name4(u32::from_le_bytes(e.name_bytes));
                std::fs::write(dir.join(format!("{k:02}-{}-{n}.bin", e.entry_type)), d)?;
            }
        }
        return Ok(());
    }
    if let Some(i) = args.iter().position(|a| a == "--dump-scripts") {
        // Every object model's scripts (BAR type 3) as `<dir>/<model>.bin`.
        let dir = PathBuf::from(&args[i + 1]);
        let objentry = w.library.read("00objentry.bin")?;
        let count = u32::from_le_bytes(objentry[4..8].try_into()?) as usize;
        let mut seen = std::collections::HashSet::new();
        for k in 0..count {
            let Some(row) = objentry.get(8 + k * 0x60..8 + (k + 1) * 0x60) else {
                break;
            };
            let end = row[8..40].iter().position(|&b| b == 0).unwrap_or(32);
            let model = String::from_utf8_lossy(&row[8..8 + end]).into_owned();
            if model.is_empty() || !seen.insert(model.clone()) {
                continue;
            }
            let Ok(bytes) = w.library.read(&format!("obj/{model}.mdlx")) else {
                continue;
            };
            let Ok(b) = bar::read_bar(&bytes) else {
                continue;
            };
            for e in b.entries.iter().filter(|e| e.entry_type == 3) {
                if let Some(d) = bytes.get(e.offset as usize..e.offset as usize + e.size as usize) {
                    std::fs::write(dir.join(format!("{model}.bin")), d)?;
                }
            }
        }
        return Ok(());
    }
    if let Some(i) = args.iter().position(|a| a == "--setters") {
        let want: Vec<u32> = args[i + 1]
            .split(',')
            .filter_map(|t| u32::from_str_radix(t.trim_start_matches("0x"), 16).ok())
            .collect();
        setters(&raw_scripts, &mut w.library, &want);
        // 00progress `link` records (FUN_1403f0ea0, run after every flag):
        // a story flag set once `need` of its conditions hold.
        for link in tables.links.iter().filter(|l| l.result.kind == 1) {
            let f = u32::from(link.result.id);
            if want.contains(&f) {
                let held: Vec<String> = link
                    .conditions
                    .iter()
                    .filter(|c| c.kind != 0)
                    .map(|c| format!("{}:{:#06x}", c.kind, c.id))
                    .collect();
                println!(
                    "{f:#06x}: 00progress link, {} of {}",
                    link.need,
                    held.join(" ")
                );
            }
        }
        return Ok(());
    }
    if args.iter().any(|a| a == "--zz") {
        // World 0's flags: what each writes into the program table.
        for flag in 0..0x400u32 {
            let mut trial = progress.clone();
            let before = trial.programs.clone();
            trial.set(flag);
            let changed: Vec<String> = before
                .iter()
                .zip(&trial.programs)
                .enumerate()
                .filter(|(_, (a, b))| a != b)
                .map(|(i, (_, b))| format!("{}={b:?}", place_name((i / 64) as u8, (i % 64) as u8)))
                .collect();
            if !changed.is_empty() || !trial.skipped.is_empty() {
                println!(
                    "zz flag {flag:#x}: {} {:?}",
                    changed.join(" "),
                    trial.skipped
                );
            }
        }
        println!("ranges {:x?}", progress.story_ranges());
        return Ok(());
    }
    let started = std::time::Instant::now();
    let (walk, end) = story_chain::walk(&mut w, progress, &tables, max_hops, None);
    let took = started.elapsed();
    let mut raised: BTreeMap<i32, Vec<String>> = BTreeMap::new();
    let mut set_itself = Vec::new();
    let mut worlds: Vec<u8> = Vec::new();
    for (n, h) in walk.hops.iter().enumerate() {
        if !worlds.contains(&h.world) {
            worlds.push(h.world);
        }
        let flag_name = h
            .flag
            .filter(|&f| f >= 0)
            .and_then(|f| w.names.progress_name(f as u32))
            .unwrap_or("");
        let named = |f: u32| format!("{f:#06x} {}", w.names.progress_name(f).unwrap_or(""));
        let how = match &h.reach {
            Reach::Arrival(0) => "arrival".to_string(),
            Reach::Arrival(s) => format!("signal {s:#x}"),
            Reach::Walk => "walk".into(),
            Reach::Raised(s, arg) => {
                raised.entry(*s).or_default().push(format!(
                    "{} p{:?} flag {:#x}",
                    place_name(h.world, h.area),
                    h.programs,
                    h.flag.unwrap_or(-1)
                ));
                let m: Vec<String> = h.missions.iter().map(|(i, n)| format!("{i}:{n}")).collect();
                format!(
                    "RAISED signal {s:#x} arg {arg}{}",
                    if m.is_empty() {
                        String::new()
                    } else {
                        format!(" missions {m:?}")
                    }
                )
            }
            Reach::ScriptFlag(f) => {
                set_itself.push(named(*f));
                format!("SCRIPT FLAG {}", named(*f))
            }
            Reach::WorldMap => "WORLD MAP".into(),
            Reach::LandingFlag(f) => {
                set_itself.push(format!("{} (landing)", named(*f)));
                format!("WORLD MAP, LANDING FLAG {}", named(*f))
            }
        };
        let prog = w
            .names
            .jump_name(h.world, h.area, h.programs[2].max(0) as u16)
            .unwrap_or("");
        println!(
            "{:4} {:5} p{:?} {:<18} {how}: flag {:#06x} {flag_name} event {} -> {}",
            n + 1,
            place_name(h.world, h.area),
            h.programs,
            prog,
            h.flag.unwrap_or(-1),
            h.event_name().map_or("-".into(), |e| format!(
                "{e}(mode {})",
                h.event.map_or(0, |x| x.1)
            )),
            h.jump.map_or("in place".to_string(), |j| format!("{j:?}"))
        );
    }
    let events = walk.hops.iter().filter(|h| h.event.is_some()).count();
    println!(
        "\nstopped after {} hops: {}; events {events}; worlds {worlds:?}; walk {:.1} s",
        walk.hops.len(),
        walk.stop,
        took.as_secs_f32()
    );
    let set: usize = end
        .story_ranges()
        .iter()
        .map(|&(a, b)| (a..=b).filter(|&f| end.test(f)).count())
        .sum();
    let all: usize = end
        .story_ranges()
        .iter()
        .map(|&(a, b)| (b - a + 1) as usize)
        .sum();
    println!("story flags set {set} of {all}");
    let mut ops: BTreeMap<u8, usize> = BTreeMap::new();
    for (op, _) in &end.skipped {
        *ops.entry(*op).or_default() += 1;
    }
    println!("flag-script ops not carried out: {ops:?}");
    println!(
        "\nflags the walk set itself ({}): {}",
        set_itself.len(),
        set_itself.join(", ")
    );
    println!("\nsignals the walk raised itself:");
    for (sig, at) in &raised {
        let n = w.names.signal_name(*sig as u32).unwrap_or("");
        println!("  {sig:#x} {n}: {} times; {}", at.len(), at.join("; "));
    }
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
