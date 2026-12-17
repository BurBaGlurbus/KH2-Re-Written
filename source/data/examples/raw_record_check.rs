//! Research tool: decodes an OpenKH mod's `raw/` file (a whole stored
//! package record) as the game reads one, and prints its file's size and
//! each HD picture's name, size and whether it decodes. Nothing is written.
//!
//! cargo run -p data --release --example raw_record_check --locked -- <raw file>
fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("usage: raw_record_check <raw file>");
    let bytes = std::fs::read(&path).expect("read the raw file");
    match data::mod_files::decode_record(&bytes, 512 << 20) {
        Ok((file, pictures)) => {
            println!("file: {} bytes, {} HD pictures", file.len(), pictures.len());
            for p in pictures {
                let m = &p.metadata;
                let end = m.name_bytes.iter().position(|&b| b == 0).unwrap_or(32);
                let name = String::from_utf8_lossy(&m.name_bytes[..end]);
                let decoded = data::hd_image::decode_hd_image(
                    &p.bytes,
                    m.declared_decompressed_length as usize,
                );
                println!(
                    "  {name}: offset 0x{:08x}, {} bytes, {}",
                    m.original_asset_offset as u32,
                    p.bytes.len(),
                    match decoded {
                        Ok(image) => format!("decodes {}x{}", image.width, image.height),
                        Err(e) => format!("does not decode: {e}"),
                    }
                );
            }
        }
        Err(e) => {
            eprintln!("{path}: {e}");
            std::process::exit(1);
        }
    }
}
