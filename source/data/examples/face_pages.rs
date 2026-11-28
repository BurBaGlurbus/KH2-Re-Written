//! Research tool: for the named object models, prints each texture image's
//! kind and size, each texture animation patch (its page, rectangle, count
//! of images and animations) and what every environment binds. Sizes and
//! counts only; nothing is written.
//!
//! cargo run -p data --release --example face_pages --locked -- <Steam-root> <manifest> <model>...
use data::model_inspection_textures::ImageIdentity;
use data::{model_inspection, path_lookup::Library, probe_source::ProbeSource};
use std::path::PathBuf;

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() < 3 {
        return Err("usage: face_pages <Steam-root> <manifest> <model>...".into());
    }
    let source = ProbeSource::bind_session(&PathBuf::from(&args[0]), &PathBuf::from(&args[1]))?;
    source.verify_full_source()?;
    let library = Library::open(&source)?;
    for model in &args[2..] {
        let Some(found) = library.find(&format!("obj/{model}.mdlx")) else {
            println!("{model}: not installed");
            continue;
        };
        let models =
            model_inspection::read_model_at(&source, found.index, found.ordinal, found.name_hash)?;
        let Some(set) = models.first().and_then(|m| m.textures.as_ref()) else {
            println!("{model}: no textures");
            continue;
        };
        println!("{model}:");
        for (i, image) in set.images.iter().enumerate() {
            let level = &image.levels[0];
            let kind = match image.identity {
                ImageIdentity::Original {
                    environment_ordinal,
                } => format!("original of environment {environment_ordinal}"),
                ImageIdentity::Replacement {
                    replacement_ordinal,
                } => format!("replacement {replacement_ordinal}"),
            };
            println!("  image {i}: {kind}, {}x{}", level.width, level.height);
        }
        for (k, play) in set.play.iter().enumerate() {
            let p = &play.patch;
            println!(
                "  patch {k}: environment {}, at {},{} size {}x{}, {} images, {} animations, default {:?}",
                p.environment,
                p.x,
                p.y,
                p.width,
                p.height,
                p.images.len(),
                p.animations.len(),
                p.default_animation
            );
            if let Some(records) = p.default_animation.and_then(|a| p.animations.get(a)) {
                let line: Vec<String> = records
                    .iter()
                    .map(|r| {
                        format!(
                            "{}:{}..{}:{}{}",
                            r.control,
                            r.min_ticks,
                            r.max_ticks,
                            r.image,
                            if r.control == 2 {
                                format!(" jump {}", r.jump)
                            } else {
                                String::new()
                            }
                        )
                    })
                    .collect();
                println!(
                    "    default records (control:min..max:image): {}",
                    line.join(", ")
                );
            }
        }
        for (k, play) in set.play.iter().enumerate() {
            let p = &play.patch;
            let numbers: Vec<String> = (p.min_id..=p.max_id)
                .filter_map(|n| {
                    let a = p.animation_for(n)?;
                    let r = p.animations[a].first()?;
                    Some(format!(
                        "{n}>{a}({}:{}..{}:{})",
                        r.control, r.min_ticks, r.max_ticks, r.image
                    ))
                })
                .collect();
            println!(
                "  patch {k} numbers (number>animation(first record)): {}",
                numbers.join(" ")
            );
        }
        let environments: std::collections::BTreeSet<usize> = set
            .images
            .iter()
            .filter_map(|i| match i.identity {
                ImageIdentity::Original {
                    environment_ordinal,
                } => Some(environment_ordinal),
                ImageIdentity::Replacement { .. } => None,
            })
            .collect();
        for e in environments {
            match set.bind_hd_or_original(e) {
                Ok(b) => println!(
                    "  environment {e} binds image {:?} ({:?})",
                    b.image_index,
                    serde_json::to_string(&b.status).unwrap_or_default()
                ),
                Err(error) => println!("  environment {e} does not bind: {error}"),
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
