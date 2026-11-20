//! Checks `imgd_write::rgba` (a PS2 picture's own pixels, drawn when no HD
//! picture is kept for it) on installed files: each IMGD is decoded and set
//! against the installed HD picture made from it, sampled down to the
//! IMGD's size. Prints the mean difference a channel (0..255) over the
//! pixels both show; a decode with the wrong palette or pixel order gives
//! tens, a right one a few. Names and numbers only.
//!
//! cargo run -p data --release --example imgd_pixels_check --locked -- <Steam-root> <manifest> <path>...
use data::{bar, hd_image, imgd_write, path_lookup::Library, probe_source::ProbeSource};
use std::path::PathBuf;

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() < 3 {
        return Err("usage: imgd_pixels_check <Steam-root> <manifest> <path>...".into());
    }
    let source = ProbeSource::bind_session(&PathBuf::from(&args[0]), &PathBuf::from(&args[1]))?;
    source.verify_full_source()?;
    let mut library = Library::open(&source)?;
    for path in &args[2..] {
        let file = match library.read(path) {
            Ok(file) => file,
            Err(e) => {
                println!("{path}: {e}");
                continue;
            }
        };
        let hd = library.read_map_replacements(path)?;
        // Each IMGD with where it starts in the file.
        let pictures: Vec<(usize, &[u8])> = if file.starts_with(b"IMGD") {
            vec![(0, &file[..])]
        } else {
            bar::read_bar(&file)?
                .entries
                .iter()
                .filter(|e| e.entry_type == 24 && e.size > 0)
                .map(|e| {
                    let at = e.offset as usize;
                    (at, &file[at..at + e.size as usize])
                })
                .collect()
        };
        for (at, imgd) in pictures {
            let (w, h, own) = match imgd_write::rgba(imgd) {
                Ok(p) => p,
                Err(e) => {
                    println!("{path} @{at:#x}: {e}");
                    continue;
                }
            };
            let made_from = hd.iter().find(|r| {
                let offset = (r.metadata.original_asset_offset as u32 & 0x0fff_ffff) as usize;
                (at..at + imgd.len()).contains(&offset)
            });
            let Some(sample) = made_from.or(hd.last()) else {
                println!("{path} @{at:#x}: {w}x{h}, no HD picture");
                continue;
            };
            let big = hd_image::decode_hd_image(
                &sample.bytes,
                sample.metadata.declared_decompressed_length as usize,
            )?;
            let (mut total, mut seen) = (0u64, 0u64);
            for y in 0..h {
                for x in 0..w {
                    let a = &own[((y * w + x) * 4) as usize..][..4];
                    let (bx, by) = (
                        (x * big.width + big.width / 2) / w,
                        (y * big.height + big.height / 2) / h,
                    );
                    let b = &big.pixels_rgba[((by * big.width + bx) * 4) as usize..][..4];
                    if a[3] > 64 && b[3] > 64 {
                        seen += 3;
                        total += (0..3).map(|c| u64::from(a[c].abs_diff(b[c]))).sum::<u64>();
                    }
                }
            }
            let format = u16::from_le_bytes([imgd[0x26], imgd[0x27]]);
            println!(
                "{path} @{at:#x}: format {format:#x}, {w}x{h} against {}x{}: mean difference {:.1} over {} pixels",
                big.width,
                big.height,
                total as f64 / seen.max(1) as f64,
                seen / 3
            );
        }
    }
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("imgd_pixels_check: {error}");
        std::process::exit(1);
    }
}
