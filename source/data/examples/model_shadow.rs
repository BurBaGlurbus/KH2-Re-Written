//! Research tool: prints each model block of the named object models (the
//! body, type 3, and the linked shadow model, type 4, that FUN_1401c2680
//! finds at the model header's +0xc), with group, packet and triangle counts.
//!
//! cargo run -p data --release --example model_shadow --locked -- <Steam-root> <manifest> <model name>...
use data::{
    bar, model_geometry, model_packets, model_skeleton, path_lookup::Library,
    probe_source::ProbeSource,
};
use std::path::PathBuf;

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() < 3 {
        return Err("usage: model_shadow <Steam-root> <manifest> <model name>...".into());
    }
    let source = ProbeSource::bind_session(&PathBuf::from(&args[0]), &PathBuf::from(&args[1]))?;
    source.verify_full_source()?;
    let mut library = Library::open(&source)?;
    for name in &args[2..] {
        let bytes = match library.read(&format!("obj/{name}.mdlx")) {
            Ok(b) => b,
            Err(e) => {
                println!("{name}: {e}");
                continue;
            }
        };
        let inventory = bar::read_bar(&bytes)?;
        for entry in inventory.entries.iter().filter(|e| e.entry_type == 4) {
            let payload = &bytes[entry.offset as usize..][..entry.size as usize];
            let structure = model_skeleton::read_model_structure(payload)?;
            let groups = model_packets::read_packet_groups(payload)?;
            println!(
                "{name} entry {:?}",
                String::from_utf8_lossy(&entry.name_bytes)
            );
            for block in &structure.blocks {
                let packets: usize = groups
                    .iter()
                    .filter(|g| g.block_offset == block.offset)
                    .map(|g| g.packets.len())
                    .sum();
                println!(
                    "  block @{:#x} words {:x?} bones {} groups {} packets {}",
                    block.offset,
                    block.header_words,
                    block.bones.len(),
                    block.group_headers.len(),
                    packets
                );
                for (i, g) in block.group_headers.iter().enumerate() {
                    println!("    group {i} header {:x?}", g);
                }
                if block.header_words[0] == 4 {
                    for g in groups.iter().filter(|g| g.block_offset == block.offset) {
                        for (k, p) in g.packets.iter().enumerate() {
                            let d = p.vpu_data.as_ref();
                            println!(
                                "      packet {k} vpu {:x?} data {:?}",
                                &p.vpu_header_words[..8],
                                d.map(|d| (
                                    d.vertex_bits.len(),
                                    d.strips.len(),
                                    d.matrix_counts.len(),
                                    d.weighted_indices.len()
                                ))
                            );
                        }
                        println!("      matrices {:?}", g.matrix_entries);
                        if std::env::var_os("DUMP").is_some()
                            && let Some(p) = g.packets.first()
                        {
                            let code = &payload[block.offset + p.code_offset..][..p.code_length];
                            let memory = data::vif::unpack_first_run(code)?.memory;
                            for (q, row) in memory.as_chunks::<16>().0.iter().enumerate().take(200)
                            {
                                let w: [u32; 4] = std::array::from_fn(|i| {
                                    u32::from_le_bytes(row[i * 4..i * 4 + 4].try_into().unwrap())
                                });
                                let f = w.map(f32::from_bits);
                                println!("        {q:3x}: {w:08x?} {f:?}");
                            }
                        }
                    }
                }
            }
            match model_geometry::read_shadow_geometry(payload) {
                Ok(Some(g)) => {
                    let tris: usize = g.parts.iter().map(|p| p.triangles.len()).sum();
                    let verts: usize = g.parts.iter().map(|p| p.assignments.len()).sum();
                    let weighted = g
                        .parts
                        .iter()
                        .flat_map(|p| &p.assignments)
                        .filter(|a| a.len() > 1)
                        .count();
                    println!(
                        "  shadow: {} parts, {verts} vertices ({weighted} weighted), {tris} triangles",
                        g.parts.len()
                    );
                }
                Ok(None) => println!("  shadow: none"),
                Err(e) => println!("  shadow: {e}"),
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
