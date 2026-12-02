//! Prints the command records (03system.bin `cmd`) with the given ids, or a
//! range `first..=last`: their fields only, no names or other bytes.
use data::{bar, path_lookup::Library, probe_source::ProbeSource};
use std::path::PathBuf;

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 4 {
        return Err("usage: command_probe <Steam-root> <manifest> <first id> <last id>".into());
    }
    let source = ProbeSource::bind(&PathBuf::from(&args[0]), &PathBuf::from(&args[1]))?;
    let mut library = Library::open(&source)?;
    let parse = |s: &std::ffi::OsString| {
        let s = s.to_string_lossy();
        u16::from_str_radix(s.trim_start_matches("0x"), 16)
    };
    let (first, last) = (parse(&args[2])?, parse(&args[3])?);
    let system = library.read("03system.bin")?;
    let table = bar::read_bar(&system)?;
    let entry = table
        .entries
        .iter()
        .find(|e| e.name_bytes == *b"cmd\0")
        .ok_or("no cmd entry")?;
    let bytes = &system[entry.offset as usize..entry.offset as usize + entry.size as usize];
    for c in data::command_table::read(bytes)? {
        if (first..=last).contains(&c.id) {
            println!("{c:?}");
        }
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("command_probe: {e}");
        std::process::exit(1);
    }
}
