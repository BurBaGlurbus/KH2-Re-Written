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
//! - `--zz`: what world 0's flags write into the program table;
//! - `--flag-table <out.tsv>`: one row per story flag and per world flag:
//!   the walk's step that sets it, and every setter the data and the exe
//!   have (flag scripts, entries, set-on-load, links, script traps 0:14 and
//!   0:19 in object, mission and area scripts, the exe's own rules).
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
    treasures: Vec<data::journal_table::Treasure>,
    names: DebugNames,
    /// The walk's objects, kept between the flag table's walks.
    objects: story_chain::Objects,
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

    fn treasures(&self) -> &[data::journal_table::Treasure] {
        &self.treasures
    }

    fn file(&mut self, name: &str) -> Option<Vec<u8>> {
        self.library.read(name).ok()
    }

    fn take_objects(&mut self) -> story_chain::Objects {
        std::mem::take(&mut self.objects)
    }

    fn keep_objects(&mut self, objects: story_chain::Objects) {
        self.objects = objects;
    }
}

/// Who names each wanted flag: 00progress op 12 (set) and op 7 (clear),
/// and every area program's op 0x19 (set on load) and entry flags. Each find
/// goes to `out(key, kind, line)`: the flag (or the wanted program key), a
/// short kind and the line `--setters` prints.
fn setters(
    scripts: &[Option<Vec<u8>>],
    library: &mut Library,
    want: &dyn Fn(u32) -> bool,
    out: &mut dyn FnMut(u32, String, String),
) {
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
                        if v.len() != 4 {
                            continue;
                        }
                        for &p in &v[1..] {
                            let key = 0x8000_0000 | (world as u32) << 16 | u32::from(p);
                            if p != 0xffff && want(key) {
                                out(
                                    key,
                                    "program".into(),
                                    format!(
                                        "program write {}={:?} in flag {:#06x}'s script",
                                        place_name(world as u8, v[0] as u8),
                                        &v[1..],
                                        world * 0x400 + slot
                                    ),
                                );
                            }
                        }
                    }
                }
                if op == 12 || op == 7 {
                    for k in 0..n as usize {
                        if let Some(f) = read(at + 2 + k * 2)
                            && want(u32::from(f))
                        {
                            out(
                                u32::from(f),
                                format!("op{op}<{:#06x}", world * 0x400 + slot),
                                format!(
                                    "{f:#06x}: 00progress op {op} in flag {:#06x}'s script",
                                    world * 0x400 + slot
                                ),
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
                        let group = name4(u32::from_le_bytes(e.name_bytes));
                        let place = place_name(world as u8, area);
                        for f in named.into_iter().filter(|&f| want(f)) {
                            out(
                                f,
                                format!("load:{place} {group} {id}"),
                                format!(
                                    "{f:#06x}: {place} {group} program {id} op 0x19 (set on load)"
                                ),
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
                                            && want(0x10000 * j[1] as u32 + j[4] as u32)
                                        {
                                            out(
                                                0x10000 * j[1] as u32 + j[4] as u32,
                                                "jump".into(),
                                                format!(
                                                    "jump to {}:{}: {place} {group} program {id} entry signal {}",
                                                    j[1], j[4], a[0] as u16 as i16
                                                ),
                                            );
                                        }
                                        k += 4
                                    }
                                    6 => k += (v as usize) + 1,
                                    _ => {
                                        if sub == 2 && want(v) {
                                            let signal = a[0] as u16 as i16;
                                            out(
                                                v,
                                                format!("entry:{place} {group} {id} {signal:#x}"),
                                                format!(
                                                    "{v:#06x}: {place} {group} program {id} entry signal {signal} (set when fired)"
                                                ),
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

/// The flags the exe sets by its own rules, not from data.
const EXE_RULES: [(u32, &str); 16] = [
    (0x2408, "exe:torn page (FUN_14039aa80)"),
    (0x2410, "exe:torn page (FUN_14039aa80)"),
    (0x2418, "exe:torn page (FUN_14039aa80)"),
    (0x2420, "exe:torn page (FUN_14039aa80)"),
    (0x2427, "exe:torn page (FUN_14039aa80)"),
    (0x2c26, "exe:atlantica (FUN_14039a9c0)"),
    (0x2c27, "exe:atlantica (FUN_14039a9c0)"),
    (0x2c28, "exe:atlantica (FUN_14039a9c0)"),
    (0x2c2d, "exe:atlantica (FUN_14039a9c0)"),
    (0x1807, "exe:0x102b rule (FUN_14039afc0)"),
    (0x4848, "exe:ending (FUN_14039ac40)"),
    (0x4849, "exe:ending (FUN_14039ac40)"),
    (0x4040, "exe:ship stage (FUN_1403a5330)"),
    (0x4042, "exe:ship stage (FUN_1403a5330)"),
    (0x4043, "exe:ship stage (FUN_1403a5330)"),
    (0x4049, "exe:ship stage (FUN_1403a5330)"),
];

/// `--flag-table`: see the module comment.
fn flag_table(
    w: &mut World,
    raw_scripts: &[Option<Vec<u8>>],
    progress: &Progress,
    tables: &WorldTables,
    out_path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let ranges = progress.story_ranges();
    let story = |f: u32| ranges.iter().any(|&(a, b)| (a..=b).contains(&f));
    let mut by: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    let mut world_by: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    setters(raw_scripts, &mut w.library, &story, &mut |f, kind, _| {
        by.entry(f).or_default().push(kind)
    });
    for link in &tables.links {
        let held: Vec<String> = link
            .conditions
            .iter()
            .filter(|c| c.kind != 0)
            .map(|c| format!("{}:{:#x}", c.kind, c.id))
            .collect();
        let kind = format!("link {} of [{}]", link.need, held.join(" "));
        match link.result.kind {
            1 => by.entry(u32::from(link.result.id)).or_default().push(kind),
            2 => world_by
                .entry(u32::from(link.result.id))
                .or_default()
                .push(kind),
            _ => {}
        }
    }
    for e in &tables.events {
        if e.trigger != 0 && e.trigger != 0xffff {
            world_by
                .entry(u32::from(e.id))
                .or_default()
                .push(format!("trigger {:#06x}", e.trigger));
        }
    }
    for (f, rule) in EXE_RULES {
        by.entry(f).or_default().push(rule.into());
    }
    // Scripts: every object model's (objentry), every mission's (the
    // missions' names list and the walk's), every area BAR's type-3 entry.
    let mut scripts: Vec<(String, Vec<u8>)> = Vec::new();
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
        if let Ok(bytes) = w.library.read(&format!("obj/{model}.mdlx"))
            && let Ok(b) = bar::read_bar(&bytes)
        {
            for e in b.entries.iter().filter(|e| e.entry_type == 3) {
                if let Some(d) = bytes.get(e.offset as usize..e.offset as usize + e.size as usize) {
                    scripts.push((format!("obj:{model}"), d.to_vec()));
                }
            }
        }
    }
    let mut missions: Vec<String> = w
        .names
        .missions
        .iter()
        .flatten()
        .map(|m| m.name.clone())
        .collect();
    let (walk, _) = story_chain::walk_detours(w, progress.clone(), tables, 2000);
    missions.extend(
        walk.hops
            .iter()
            .flat_map(|h| h.missions.iter().map(|m| m.1.clone())),
    );
    missions.sort();
    missions.dedup();
    let mut mission_files = 0;
    for name in &missions {
        let Ok(bytes) = w.library.read(&format!("msn/us/{name}.bar")) else {
            continue;
        };
        mission_files += 1;
        if let Ok(b) = bar::read_bar(&bytes) {
            for e in b.entries.iter().filter(|e| e.entry_type == 3) {
                if let Some(d) = bytes.get(e.offset as usize..e.offset as usize + e.size as usize) {
                    scripts.push((format!("msn:{name}"), d.to_vec()));
                }
            }
        }
    }
    for (world, code) in progress::WORLDS.iter().enumerate() {
        for area in 0..64u8 {
            let Ok(bytes) = w.library.read(&format!("ard/us/{code}{area:02}.ard")) else {
                continue;
            };
            let Ok(b) = bar::read_bar(&bytes) else {
                continue;
            };
            for e in b.entries.iter().filter(|e| e.entry_type == 3) {
                if let Some(d) = bytes.get(e.offset as usize..e.offset as usize + e.size as usize) {
                    scripts.push((format!("ard:{}", place_name(world as u8, area)), d.to_vec()));
                }
            }
        }
    }
    let mut computed: BTreeMap<String, usize> = BTreeMap::new();
    for (who, bytes) in &scripts {
        for (trap, value) in story_chain::script_flag_traps(bytes) {
            let table = if trap == 14 { &mut by } else { &mut world_by };
            match value {
                Some(v) => {
                    let v = if trap == 14 { v & 0xffff } else { v };
                    let kind = format!("{who} 0:{trap}");
                    let list = table.entry(v).or_default();
                    if !list.contains(&kind) {
                        list.push(kind);
                    }
                }
                None => *computed.entry(format!("{who} 0:{trap}")).or_default() += 1,
            }
        }
        // A flag its start trigger keeps in the work for a computed 0:14.
        for v in story_chain::work_flags(bytes) {
            let kind = format!("{who} 0:14 work");
            let list = by.entry(v & 0xffff).or_default();
            if !list.contains(&kind) {
                list.push(kind);
            }
        }
    }
    // The walk's step that sets each flag: the state before each hop, from
    // New Game (step 0) to the end.
    let mut story_step: HashMap<u32, usize> = HashMap::new();
    let mut world_step: HashMap<u32, usize> = HashMap::new();
    for n in 0..=walk.hops.len() {
        let until = (n < walk.hops.len()).then_some(n);
        let (_, state) = story_chain::walk(w, progress.clone(), tables, 2000, until);
        for &(a, b) in &ranges {
            for f in a..=b {
                if state.test(f) {
                    story_step.entry(f).or_insert(n);
                }
            }
        }
        for named in &w.names.world_flags {
            if state.world.event_seen(named.id) {
                world_step.entry(named.id).or_insert(n);
            }
        }
    }
    let step = |s: Option<&usize>| s.map_or("-".to_string(), |&n| n.to_string());
    // A flag the walk passed by: another outcome of a hop (`b<hop>`).
    let mut branch: HashMap<u32, &story_chain::Branch> = HashMap::new();
    for b in &walk.branches {
        branch.entry(b.flag).or_insert(b);
    }
    // Set and cleared again by its own script within one hop.
    for &(hop, f) in &walk.pulsed {
        story_step.entry(f).or_insert(hop + 1);
    }
    // A flag a room offers when the player steps back in (`r<hop>`).
    let mut detour: HashMap<u32, &story_chain::Branch> = HashMap::new();
    for b in &walk.detours {
        detour.entry(b.flag).or_insert(b);
    }
    // A flag open when the exe's order rule's two flags end the other way
    // round (`o<hop>`): the rule's own flag and its world's entries then.
    let mut order: HashMap<u32, (usize, String)> = HashMap::new();
    for &(hop, f) in &walk.order_flags {
        order.insert(f, (hop, "order rule".into()));
    }
    for b in &walk.other_order {
        order.entry(b.flag).or_insert((
            b.hop,
            format!(
                "{} {:?} {:#x}",
                place_name(b.world, b.area),
                b.programs,
                b.signal
            ),
        ));
    }
    let mut text = String::from("kind\tid\tworld\tstep\tname\tsetters\n");
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for &(a, b) in &ranges {
        for f in a..=b {
            let setters = by.get(&f).cloned().unwrap_or_default();
            // (Op 7 clears.)
            let class = if story_step.contains_key(&f) {
                "walk"
            } else if branch.contains_key(&f) {
                "branch of the walk"
            } else if detour.contains_key(&f) {
                "room revisit"
            } else if order.contains_key(&f) {
                "other order"
            } else if setters.iter().all(|s| s.starts_with("op7")) {
                "no setter"
            } else {
                "setter off the walk"
            };
            *counts.entry(format!("story {class}")).or_default() += 1;
            text += &format!(
                "story\t{f:#06x}\t{}\t{}\t{}\t{}\n",
                progress::WORLDS.get((f >> 10) as usize).unwrap_or(&"??"),
                match (story_step.get(&f), branch.get(&f), detour.get(&f)) {
                    (None, Some(b), _) => format!("b{} {:#x}", b.hop, b.signal),
                    (None, None, Some(b)) => format!(
                        "r{} {} {:?} {:#x}",
                        b.hop,
                        place_name(b.world, b.area),
                        b.programs,
                        b.signal
                    ),
                    (None, None, None) if order.contains_key(&f) => {
                        let (hop, at) = &order[&f];
                        format!("o{hop} {at}")
                    }
                    (s, _, _) => step(s),
                },
                w.names.progress_name(f).unwrap_or(""),
                setters.join("; ")
            );
        }
    }
    for named in &w.names.world_flags {
        let setters = world_by.get(&named.id).cloned().unwrap_or_default();
        let class = if world_step.contains_key(&named.id) {
            "walk"
        } else if setters.is_empty() {
            "no setter"
        } else {
            "setter off the walk"
        };
        *counts.entry(format!("world {class}")).or_default() += 1;
        text += &format!(
            "world\t{}\t-\t{}\t{}\t{}\n",
            named.id,
            step(world_step.get(&named.id)),
            named.name,
            setters.join("; ")
        );
    }
    std::fs::write(out_path, text)?;
    println!(
        "{} scripts ({} mission files); walk {} hops",
        scripts.len(),
        mission_files,
        walk.hops.len()
    );
    for (class, n) in &counts {
        println!("{class}: {n}");
    }
    println!("traps with a computed value: {computed:?}");
    Ok(())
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
    let treasures = library
        .read("03system.bin")
        .ok()
        .and_then(|sys| {
            let table = bar::read_bar(&sys).ok()?;
            let e = table.entries.iter().find(|e| e.name_bytes == *b"trsr")?;
            let bytes = sys.get(e.offset as usize..e.offset as usize + e.size as usize)?;
            data::journal_table::read_treasures(bytes).ok()
        })
        .unwrap_or_default();
    let mut w = World {
        library,
        ards: HashMap::new(),
        program_areas,
        treasures,
        names,
        objects: Default::default(),
    };
    // --world-events: every world event (id, kind, priority, trigger flag,
    // map event, script ops) and every link whose result is a world event.
    if args.iter().any(|a| a == "--world-events") {
        for e in &tables.events {
            let ops: Vec<String> = e
                .script
                .iter()
                .map(|o| format!("{}{:?}", o.op, o.args))
                .collect();
            println!(
                "event {:#04x} kind {} prio {} trigger {:#06x} map {} script {}",
                e.id,
                e.kind,
                e.priority,
                e.trigger,
                e.event,
                ops.join(" ")
            );
        }
        for l in &tables.links {
            let c: Vec<String> = l
                .conditions
                .iter()
                .filter(|c| c.kind != 0)
                .map(|c| format!("{}:{:#x}", c.kind, c.id))
                .collect();
            println!(
                "link {}:{:#x} need {} of {}",
                l.result.kind,
                l.result.id,
                l.need,
                c.join(" ")
            );
        }
        return Ok(());
    }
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
        setters(
            &raw_scripts,
            &mut w.library,
            &|f| want.contains(&f),
            &mut |_, _, line| println!("{line}"),
        );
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
    if let Some(i) = args.iter().position(|a| a == "--flag-table") {
        let out = args.get(i + 1).ok_or("--flag-table <out.tsv>")?.clone();
        return flag_table(&mut w, &raw_scripts, &progress, &tables, &out);
    }
    // `--program-writers <place> <slot> <program>`: the story flags whose
    // flag script writes that program into a place's slot (0 map, 1
    // battle, 2 event), each set alone on the New Game state.
    if let Some(i) = args.iter().position(|a| a == "--program-writers") {
        let (place, slot, program) = (
            args.get(i + 1).ok_or("<place>")?.clone(),
            args.get(i + 2).ok_or("<slot>")?.parse::<usize>()?,
            args.get(i + 3).ok_or("<program>")?.parse::<i16>()?,
        );
        for &(a, b) in &progress.story_ranges() {
            for flag in a..=b {
                let mut trial = progress.clone();
                trial.set(flag);
                for (n, (was, now)) in progress.programs.iter().zip(&trial.programs).enumerate() {
                    let name = place_name((n / 64) as u8, (n % 64) as u8);
                    if name == place && was[slot] != now[slot] && now[slot] == program {
                        println!(
                            "{flag:#06x} {}: {name} {was:?} -> {now:?}",
                            w.names.progress_name(flag).unwrap_or("")
                        );
                    }
                }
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
            Reach::Object(f) => format!("OBJECT sets {}", named(*f)),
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
        "\nstopped after {} hops (the ending after {}): {}; events {events}; worlds {worlds:?}; walk {:.1} s",
        walk.hops.len(),
        walk.ending.map_or("-".into(), |n| n.to_string()),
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
