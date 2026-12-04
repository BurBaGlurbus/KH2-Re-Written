//! Counts what the install's sound banks (`bgm/music<NNN>.win32.scd`,
//! `se/se<NNN>.win32.scd`) hold besides their sounds: how many banks have a
//! layout table (offsets header +0x10) and the other optional tables (+0x14,
//! +0x18), and the layout entries by their type byte (+2). Prints counts only,
//! never names or bytes.
use data::{path_lookup::Library, probe_source::ProbeSource};
use std::collections::BTreeMap;
use std::path::PathBuf;

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

#[derive(Default)]
struct Tally {
    banks: usize,
    with_table: [usize; 3],
    entries: usize,
    by_type: BTreeMap<u8, usize>,
    sizes: BTreeMap<u16, usize>,
    numbers: Vec<u16>,
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    if args.len() != 2 {
        return Err("usage: scd_layout_census <Steam-root> <manifest>".into());
    }
    let source = ProbeSource::bind(&args[0], &args[1])?;
    let mut library = Library::open(&source)?;
    let mut tallies: BTreeMap<&str, Tally> = BTreeMap::new();
    let names = (0..1000)
        .map(|n| format!("bgm/music{n:03}.win32.scd"))
        .chain((0..1000).map(|n| format!("se/se{n:03}.win32.scd")));
    for name in names {
        let family = if name.starts_with("bgm/") {
            "bgm"
        } else {
            "se"
        };
        let Ok(bytes) = library.read(&name) else {
            continue;
        };
        if bytes.get(..8) != Some(b"SEDBSSCF".as_slice()) {
            continue;
        }
        let Some(header) = u16_at(&bytes, 0x0e).map(usize::from) else {
            continue;
        };
        let t = tallies.entry(family).or_default();
        t.banks += 1;
        let sounds = u16_at(&bytes, header).map_or(0, usize::from);
        for (k, off) in [0x10, 0x14, 0x18].into_iter().enumerate() {
            if u32_at(&bytes, header + off).is_some_and(|v| v != 0) {
                t.with_table[k] += 1;
            }
        }
        let Some(layouts) = u32_at(&bytes, header + 0x10).filter(|&v| v != 0) else {
            continue;
        };
        if let Some(n) = u16_at(&bytes, header + 6) {
            t.numbers.push(n);
        }
        for i in 0..sounds {
            let Some(at) = u32_at(&bytes, layouts as usize + i * 4).map(|v| v as usize) else {
                break;
            };
            if at == 0 || at >= bytes.len() {
                continue;
            }
            t.entries += 1;
            if let (Some(size), Some(&kind)) = (u16_at(&bytes, at), bytes.get(at + 2)) {
                *t.by_type.entry(kind).or_default() += 1;
                *t.sizes.entry(size).or_default() += 1;
            }
        }
    }
    for (family, t) in &tallies {
        println!(
            "{family}: {} banks; table +0x10 in {}, +0x14 in {}, +0x18 in {}; {} layout entries",
            t.banks, t.with_table[0], t.with_table[1], t.with_table[2], t.entries
        );
        println!("  by type byte: {:?}", t.by_type);
        println!("  by size: {:?}", t.sizes);
        println!("  bank numbers with layouts: {}", t.numbers.len());
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("scd_layout_census: {e}");
        std::process::exit(1);
    }
}
