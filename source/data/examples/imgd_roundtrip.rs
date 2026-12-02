//! Research tool: checks `data::imgd_write` on the installed pictures. Give
//! it private folders of BAR entries written by the `file_dump` example;
//! every IMGD (type 24, and each picture of a type-29 IMGZ pack) is read as
//! OpenKH's image classes hand a picture over and written again as the
//! patcher would write a PNG of it, and the bytes compared with the
//! installed ones. Prints names, sizes and offsets only.
//!
//! cargo run -p data --release --example imgd_roundtrip --locked -- <folder>...
use data::imgd_write;
use std::path::PathBuf;

fn main() {
    let mut files: Vec<PathBuf> = std::env::args()
        .skip(1)
        .flat_map(|dir| std::fs::read_dir(dir).into_iter().flatten().flatten())
        .map(|e| e.path())
        .filter(|p| {
            let name = p.to_string_lossy().into_owned();
            matches!(name.rsplit('.').nth(1), Some("24" | "29"))
        })
        .collect();
    files.sort();
    let (mut same, mut failed) = (0, 0);
    for path in &files {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let bytes = std::fs::read(path).expect("dumped entry");
        let pictures = if bytes.starts_with(b"IMGZ") {
            imgd_write::imgz_pictures(&bytes)
        } else {
            vec![bytes]
        };
        for (i, old) in pictures.iter().enumerate() {
            let new = imgd_write::picture(old).map(|(p, swizzled)| imgd_write::imgd(&p, swizzled));
            match new {
                Ok(new) if new == *old => same += 1,
                Ok(new) => {
                    failed += 1;
                    let at = old.iter().zip(&new).position(|(a, b)| a != b);
                    println!(
                        "{name} #{i}: DIFFERENT, {} bytes in, {} out, first difference at {at:?}",
                        old.len(),
                        new.len()
                    );
                }
                Err(e) => {
                    failed += 1;
                    println!("{name} #{i}: {e}");
                }
            }
        }
    }
    println!("{same} same, {failed} not");
    std::process::exit(i32::from(failed > 0));
}
