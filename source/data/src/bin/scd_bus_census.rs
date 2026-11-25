//! Counts the sounds of the install's music and sound-effect banks
//! (`bgm/music<NNN>.win32.scd`, `se/se<NNN>.win32.scd`), by the bus their header names (SoundBasicDesc +1), with how
//! many are music (attribute bit 5) and the range of bank numbers on each
//! bus. Prints counts only, never names or bytes.
use data::{path_lookup::Library, probe_source::ProbeSource, scd};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Default)]
struct Tally {
    sounds: usize,
    music: usize,
    banks: std::collections::BTreeSet<u16>,
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    if args.len() != 2 {
        return Err("usage: scd_bus_census <Steam-root> <manifest>".into());
    }
    let source = ProbeSource::bind(&args[0], &args[1])?;
    let mut library = Library::open(&source)?;
    let mut by_bus: BTreeMap<(&str, u8), Tally> = BTreeMap::new();
    let (mut files, mut banks) = (0usize, 0usize);
    let names = (0..1000)
        .map(|n| format!("bgm/music{n:03}.win32.scd"))
        .chain((0..1000).map(|n| format!("se/se{n:03}.win32.scd")));
    for name in names {
        files += 1;
        let family = if name.starts_with("bgm/") {
            "bgm"
        } else {
            "se"
        };
        let Ok(bytes) = library.read(&name) else {
            continue;
        };
        let Ok(bank) = scd::read(&bytes) else {
            continue;
        };
        banks += 1;
        for no in 0..bank.sound_count() {
            if let Ok(Some(s)) = bank.sound(no) {
                let t = by_bus.entry((family, s.bus)).or_default();
                t.sounds += 1;
                t.music += usize::from(s.music());
                t.banks.insert(bank.number);
            }
        }
    }
    println!("{files} names tried, {banks} sound banks");
    for ((family, bus), t) in &by_bus {
        let first = t.banks.iter().next().copied().unwrap_or(0);
        let last = t.banks.iter().last().copied().unwrap_or(0);
        println!(
            "{family} bus {bus}: {} sounds ({} music) in {} banks, numbers {first}..={last}",
            t.sounds,
            t.music,
            t.banks.len()
        );
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("scd_bus_census: {e}");
        std::process::exit(1);
    }
}
