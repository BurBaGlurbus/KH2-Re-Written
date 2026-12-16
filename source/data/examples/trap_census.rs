//! Research tool: counts the script traps (`syscall` table:index) that the
//! installed game's object and mission scripts call. It reads every record
//! of the selected source, takes each BAR's type 3 entries (bdscript) and
//! sweeps their code linearly, so act callbacks passed as numbers count too.
//! Prints only `table:index`, the number of scripts calling it and the total
//! calls, plus the script names with `--names`; nothing is written.
//!
//! cargo run -p data --release --example trap_census --locked -- <Steam-root> <manifest> [--names] [t:i ...]
use data::{bar, bdscript::Program, path_lookup::Library, probe_source::ProbeSource};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

fn sweep(bytes: &[u8]) -> Vec<(u16, u16)> {
    let Ok(p) = Program::read(bytes) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut at = p.code_start;
    while (16 + 2 * at as usize) + 2 <= bytes.len() {
        match p.instruction(at) {
            Ok(i) => {
                if let Some(t) = i.trap() {
                    out.push(t);
                }
                at += i.words;
            }
            Err(_) => at += 1,
        }
    }
    out
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() < 2 {
        return Err("usage: trap_census <Steam-root> <manifest> [--names] [t:i ...]".into());
    }
    let names = args.iter().any(|a| a == "--names");
    let wanted: BTreeSet<(u16, u16)> = args[2..]
        .iter()
        .filter_map(|a| a.to_str())
        .filter_map(|a| {
            let (t, i) = a.split_once(':')?;
            Some((t.parse().ok()?, i.parse().ok()?))
        })
        .collect();
    let source = ProbeSource::bind_session(&PathBuf::from(&args[0]), &PathBuf::from(&args[1]))?;
    source.verify_full_source()?;
    let mut library = Library::open(&source)?;
    // (table, index) -> (scripts, calls, script names).
    let mut found: BTreeMap<(u16, u16), (u32, u32, BTreeSet<String>)> = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for f in library.all() {
        let Ok(head) = library.read_found_prefix(&f, 4) else {
            continue;
        };
        if head.get(..4) != Some(b"BAR\x01") {
            continue;
        }
        let Ok(bytes) = library.read_found(&f) else {
            continue;
        };
        let Ok(table) = bar::read_bar(&bytes) else {
            continue;
        };
        for e in table.entries.iter().filter(|e| e.entry_type == 3) {
            let Some(body) = bytes.get(e.offset as usize..e.offset as usize + e.size as usize)
            else {
                continue;
            };
            // The same script stored in several packages counts once.
            if !seen.insert(body.to_vec()) {
                continue;
            }
            let name = String::from_utf8_lossy(body.get(..16).unwrap_or(&[]))
                .trim_end_matches('\0')
                .to_string();
            let calls = sweep(body);
            let mut once = BTreeSet::new();
            for t in calls {
                if !wanted.is_empty() && !wanted.contains(&t) {
                    continue;
                }
                let r = found.entry(t).or_default();
                r.1 += 1;
                if once.insert(t) {
                    r.0 += 1;
                    r.2.insert(name.clone());
                }
            }
        }
    }
    let mut rows: Vec<_> = found.into_iter().collect();
    rows.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(a.0.cmp(&b.0)));
    for ((t, i), (scripts, calls, who)) in rows {
        if names {
            let who: Vec<_> = who.into_iter().collect();
            println!("{t}:{i}\t{scripts}\t{calls}\t{}", who.join(" "));
        } else {
            println!("{t}:{i}\t{scripts}\t{calls}");
        }
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("trap_census: {e}");
        std::process::exit(1);
    }
}
