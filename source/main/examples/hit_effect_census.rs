//! Private research tool: lists what the hit-effect routines can start in
//! the installed game, so their category tests can be checked against data.
//!
//! cargo run -p main --example hit_effect_census --release --locked -- <Steam-root> <manifest> <out.tsv>
//!
//! Sections: every PAX element whose category names a hit effect (high
//! dword) with the context bits FUN_1403d1b40 / FUN_1403d1960 test (1, 2, 4,
//! 0x100, 0x200); 00effect element 0x12 (the zero-damage spark); the ATKP
//! rows with a hit or damage effect; ENMP rows with a zero resist. The
//! output holds installed data values; keep it outside the repository.
use data::{bar, object_effect, objentry, path_lookup::Library, probe_source::ProbeSource};

fn pax_of(bytes: &[u8]) -> Vec<object_effect::Pax> {
    let Ok(table) = bar::read_bar(bytes) else {
        return Vec::new();
    };
    table
        .entries
        .iter()
        .filter(|e| e.entry_type == 18 && e.size > 0)
        .filter_map(|e| {
            bytes
                .get(e.offset as usize..e.offset as usize + e.size as usize)
                .and_then(|b| object_effect::read_pax(b).ok())
        })
        .collect()
}

fn entry<'a>(bytes: &'a [u8], name: &[u8; 4]) -> Option<&'a [u8]> {
    let table = bar::read_bar(bytes).ok()?;
    let e = table.entries.iter().find(|e| e.name_bytes == *name)?;
    bytes.get(e.offset as usize..e.offset as usize + e.size as usize)
}

fn element_line(name: &str, pax: &str, e: &object_effect::Element) -> String {
    format!(
        "{name}\t{pax}\t{}\t{:#x}\t{}\t{:#x}\t{}\t{}\t{:?}\t{:?}\t{:?}",
        e.id,
        e.category,
        e.effect_number,
        e.flags,
        e.start_wait,
        e.sound,
        e.translation,
        e.rotation,
        e.scale
    )
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let source = ProbeSource::bind_session(
        std::path::Path::new(&args[0]),
        std::path::Path::new(&args[1]),
    )?;
    source.verify_session()?;
    let mut library = Library::open(&source)?;
    let objects = objentry::read(&library.read("00objentry.bin")?)?;
    let mut lines =
        vec!["HIT ELEMENTS container\tpax\tid\tcategory\teffect\tflags\twait\tse\tT\tR\tS".into()];
    let mut seen = std::collections::HashSet::new();
    for o in &objects {
        let name = String::from_utf8_lossy(&o.model_name)
            .trim_end_matches('\0')
            .to_string();
        if name.is_empty() || !seen.insert(name.clone()) {
            continue;
        }
        let Ok(bytes) = library.read(&format!("obj/{name}.a.us")) else {
            continue;
        };
        for pax in pax_of(&bytes) {
            for e in &pax.elements {
                if e.category >> 32 != 0 && e.category & 0x307 != 0 {
                    lines.push(format!(
                        "{}\tobj {:#x} type {}",
                        element_line(&name, &pax.name, e),
                        o.object_id,
                        o.object_type
                    ));
                }
            }
        }
    }
    lines.push(String::new());
    lines.push("SYSTEM 00effect element 0x12".into());
    for pax in pax_of(&library.read("00effect.bar")?) {
        for e in pax.elements.iter().filter(|e| e.id == 0x12) {
            lines.push(element_line("00effect", &pax.name, e));
        }
    }
    let battle = library.read("00battle.bin")?;
    lines.push(String::new());
    lines.push(
        "ATKP step\tsub\tid\tkind\telement\treaction\thitfx\trandom\tdmgfx\tflags\tse".into(),
    );
    if let Some(atkp) = entry(&battle, b"atkp") {
        let count = u32::from_le_bytes(atkp[4..8].try_into()?) as usize;
        for k in 0..count {
            let Some(r) = atkp.get(8 + k * 48..8 + (k + 1) * 48) else {
                break;
            };
            if r[0xb] == 0 && r[0x24] == 0 {
                continue;
            }
            lines.push(format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:#x}\t{}",
                r[0],
                r[1],
                u16::from_le_bytes([r[2], r[3]]),
                r[4],
                r[9],
                r[10],
                r[0xb],
                r[0x2d],
                r[0x24],
                r[0x12],
                i32::from_le_bytes(r[0x1c..0x20].try_into()?)
            ));
        }
    }
    lines.push(String::new());
    lines.push("ENMP zero resist id\tresists".into());
    if let Some(enmp) = entry(&battle, b"enmp") {
        let count = u32::from_le_bytes(enmp[4..8].try_into()?) as usize;
        for k in 0..count {
            let Some(r) = enmp.get(8 + k * 0x5c..8 + (k + 1) * 0x5c) else {
                break;
            };
            let w: Vec<u16> = (0..7)
                .map(|i| u16::from_le_bytes([r[72 + i * 2], r[73 + i * 2]]))
                .collect();
            if w.contains(&0) {
                lines.push(format!("{}\t{w:?}", u16::from_le_bytes([r[0], r[1]])));
            }
        }
    }
    std::fs::write(&args[2], lines.join("\n"))?;
    println!("{} lines", lines.len());
    Ok(())
}
