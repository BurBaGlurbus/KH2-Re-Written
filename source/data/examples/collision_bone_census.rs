//! Research tool: counts the collision entries (BAR type 23 of
//! `obj/<model>.mdlx`) of every object entry whose bone is one of
//! FUN_1403b50f0's codes (bit 14: 0x4000 the origin, 0x4001.. the anchors;
//! bit 15: a bone through the object's alias table), by object type, entry
//! kind and code. With a code given (`0x4003`), also the models using it.
//!
//! cargo run -p data --release --example collision_bone_census --locked -- <Steam-root> <manifest> [<code>]
use data::{bar, object_collision, objentry, path_lookup::Library, probe_source::ProbeSource};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if !(2..=3).contains(&args.len()) {
        return Err("usage: collision_bone_census <Steam-root> <manifest> [<code>]".into());
    }
    let wanted = args
        .get(2)
        .map(|c| u16::from_str_radix(c.trim_start_matches("0x"), 16))
        .transpose()?;
    let source = ProbeSource::bind_session(&PathBuf::from(&args[0]), &PathBuf::from(&args[1]))?;
    source.verify_full_source()?;
    let mut library = Library::open(&source)?;
    let objects = objentry::read(&library.read("00objentry.bin")?)?;
    // (object type, kind, code) -> entries
    let mut counts: BTreeMap<(u8, u8, u16), usize> = BTreeMap::new();
    let mut users: BTreeMap<(u8, u8), BTreeSet<String>> = BTreeMap::new();
    let mut seen = BTreeSet::new();
    let (mut models, mut all) = (0usize, 0usize);
    let mut bones: BTreeMap<i16, usize> = BTreeMap::new();
    // FUN_1403b5450's anchor: models with a kind-15 entry, by object type.
    let mut blades: BTreeMap<u8, BTreeSet<String>> = BTreeMap::new();
    // PAX elements of `obj/<model>.a.us` bound to a code: (type, code) -> elements,
    // and the models with a weapon code (0x4003..0x4008).
    let mut fx_codes: BTreeMap<(u8, u16), usize> = BTreeMap::new();
    let mut fx_weapon: BTreeMap<u8, BTreeSet<String>> = BTreeMap::new();
    for o in &objects {
        let model = String::from_utf8_lossy(&o.model_name)
            .trim_end_matches('\0')
            .to_string();
        if model.is_empty() || !seen.insert((o.object_type, model.clone())) {
            continue;
        }
        if let Some(pax) =
            data::object_effect::read_file_pax(&mut library, &format!("obj/{model}.a.us"))
        {
            for e in &pax.elements {
                let code = e.bone as u16;
                if code & 0x4000 == 0 {
                    continue;
                }
                *fx_codes.entry((o.object_type, code)).or_default() += 1;
                if (0x4003..=0x4008).contains(&code) {
                    fx_weapon
                        .entry(o.object_type)
                        .or_default()
                        .insert(format!("{model}#{}:{code:#x}", e.id));
                }
            }
        }
        let Ok(bytes) = library.read(&format!("obj/{model}.mdlx")) else {
            continue;
        };
        let Ok(table) = bar::read_bar(&bytes) else {
            continue;
        };
        for e in table
            .entries
            .iter()
            .filter(|e| e.entry_type == 23 && e.size != 0)
        {
            let Ok(start) = usize::try_from(e.offset) else {
                continue;
            };
            let Some(payload) = bytes.get(start..start + e.size as usize) else {
                continue;
            };
            let Ok(entries) = object_collision::read(payload) else {
                continue;
            };
            models += 1;
            for c in entries {
                all += 1;
                if c.kind == 15 {
                    blades
                        .entry(o.object_type)
                        .or_default()
                        .insert(format!("{model}@{}:{}", c.bone, c.position[0]));
                }
                if c.bone < 0 || c.bone > 0x3fff {
                    *bones.entry(c.bone).or_default() += 1;
                }
                let code = c.bone as u16;
                if code & 0xc000 == 0 || code == 0x4000 {
                    continue;
                }
                let code = if code & 0x4000 != 0 { code } else { 0x8000 };
                *counts.entry((o.object_type, c.kind, code)).or_default() += 1;
                if wanted == Some(code) || (wanted == Some(0x8000) && code == 0x8000) {
                    users
                        .entry((o.object_type, c.kind))
                        .or_default()
                        .insert(model.clone());
                }
            }
        }
    }
    println!("{models} tables, {all} entries; bone values outside 0..0x3fff: {bones:x?}");
    println!("object type, entry kind, bone code: entries");
    for ((t, k, code), n) in &counts {
        println!("  type {t:2} kind {k:2} code {code:#06x}: {n}");
    }
    for ((t, code), n) in &fx_codes {
        println!("  effects: type {t:2} code {code:#06x}: {n}");
    }
    for (t, models) in &fx_weapon {
        let list: Vec<_> = models.iter().map(String::as_str).collect();
        println!(
            "type {t} effects on weapon codes ({}): {}",
            list.len(),
            list.join(" ")
        );
    }
    for (t, models) in &blades {
        let list: Vec<_> = models.iter().map(String::as_str).collect();
        println!("type {t} kind-15 ({}): {}", list.len(), list.join(" "));
    }
    for ((t, k), models) in &users {
        let list: Vec<_> = models.iter().map(String::as_str).collect();
        println!("type {t} kind {k}: {}", list.join(" "));
    }
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
