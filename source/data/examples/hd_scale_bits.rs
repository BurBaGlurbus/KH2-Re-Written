//! Research tool: for the named object models, prints each HD picture's
//! offset flag bits (the top byte), its size, and the size of the original
//! texture it binds to, to see whether the top byte follows the HD scale.
//! Sizes and bits only; nothing is written.
//!
//! cargo run -p data --release --example hd_scale_bits --locked -- <Steam-root> <manifest> <model>...
use data::model_inspection_textures::ImageIdentity;
use data::model_texture_routing::TargetKind;
use data::{model_inspection, path_lookup::Library, probe_source::ProbeSource};
use std::collections::BTreeMap;
use std::path::PathBuf;

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() < 3 {
        return Err("usage: hd_scale_bits <Steam-root> <manifest> <model>...".into());
    }
    let source = ProbeSource::bind_session(&PathBuf::from(&args[0]), &PathBuf::from(&args[1]))?;
    source.verify_full_source()?;
    let mut library = Library::open(&source)?;
    let mut summary: BTreeMap<(u32, String), usize> = BTreeMap::new();
    for model in &args[2..] {
        let path = format!("obj/{model}.mdlx");
        let Some(found) = library.find(&path) else {
            println!("{model}: not installed");
            continue;
        };
        let replacements = library.read_replacements(&path)?;
        let models =
            model_inspection::read_model_at(&source, found.index, found.ordinal, found.name_hash)?;
        let Some(set) = models.first().and_then(|m| m.textures.as_ref()) else {
            println!("{model}: no textures");
            continue;
        };
        let original = |env: usize| {
            set.images.iter().find_map(|i| match i.identity {
                ImageIdentity::Original {
                    environment_ordinal,
                } if environment_ordinal == env => Some((i.levels[0].width, i.levels[0].height)),
                _ => None,
            })
        };
        let hd = |ordinal: u32| {
            set.images.iter().find_map(|i| match i.identity {
                ImageIdentity::Replacement {
                    replacement_ordinal,
                } if replacement_ordinal == ordinal => {
                    Some((i.levels[0].width, i.levels[0].height))
                }
                _ => None,
            })
        };
        println!("{model}:");
        for target in &set.links.ordered_targets {
            let kind = match target.kind {
                TargetKind::Base => "base".to_owned(),
                TargetKind::Texa { footer_ordinal } => format!("texa {footer_ordinal}"),
            };
            for &ordinal in &target.matching_replacement_ordinals {
                let Some(r) = replacements.iter().find(|r| r.metadata.ordinal == ordinal) else {
                    continue;
                };
                let top = (r.metadata.original_asset_offset as u32) >> 24;
                let ps2 = original(target.environment_ordinal);
                let hd = hd(ordinal);
                let scale = match (ps2, hd) {
                    (Some((pw, ph)), Some((hw, hh))) if pw > 0 && ph > 0 => {
                        format!("x{}/x{}", hw as f32 / pw as f32, hh as f32 / ph as f32)
                    }
                    _ => "?".to_owned(),
                };
                println!(
                    "  {kind} env {} replacement {ordinal}: top 0x{top:02x}, ps2 {ps2:?}, hd {hd:?}, {scale}",
                    target.environment_ordinal
                );
                *summary.entry((top, scale)).or_default() += 1;
            }
        }
    }
    println!("top byte, scale -> count");
    for ((top, scale), n) in summary {
        println!("  0x{top:02x} {scale}: {n}");
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
