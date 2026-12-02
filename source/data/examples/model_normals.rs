//! Research tool: for the named object models, counts the type-1 packets
//! with and without a normal array and prints, for the first few packets
//! with one, the header words and the counts of strip nodes, vertices,
//! colours and normals. With `--all` it lists every object model that has a
//! packet with normals. Counts only; nothing is written.
//!
//! cargo run -p data --release --example model_normals --locked -- <Steam-root> <manifest> <model>... | --all
use data::{bar, model_packets, path_lookup::Library, probe_source::ProbeSource};
use std::collections::BTreeSet;
use std::path::PathBuf;

/// (packets, packets with normals) of a model archive's type-4 entries.
fn count(archive: &[u8], detail: bool) -> Option<(usize, usize)> {
    let table = bar::read_bar(archive).ok()?;
    let (mut packets, mut with) = (0usize, 0usize);
    for e in table
        .entries
        .iter()
        .filter(|e| e.entry_type == 4 && e.offset >= 0 && e.size != 0)
    {
        let bytes = archive.get(e.offset as usize..e.offset as usize + e.size as usize)?;
        let Ok(groups) = model_packets::read_packet_groups(bytes) else {
            continue;
        };
        for group in &groups {
            for packet in &group.packets {
                let Some(data) = &packet.vpu_data else {
                    continue;
                };
                packets += 1;
                let Some(words) = data.normal_words else {
                    continue;
                };
                with += 1;
                if detail && with <= 3 {
                    println!(
                        "  group {} header {:?} normal words {:?}: strips {} vertices {} colours {} normals {} matrices {:?}",
                        group.group_ordinal,
                        packet.vpu_header_words,
                        words,
                        data.strips.len(),
                        data.vertex_bits.len(),
                        data.colors.len(),
                        data.normal_bits.len(),
                        data.matrix_counts
                    );
                    let first: Vec<[f32; 4]> = data
                        .normal_bits
                        .iter()
                        .take(4)
                        .map(|n| n.map(f32::from_bits))
                        .collect();
                    println!("    first normals {first:?}");
                    println!(
                        "    first strips {:?}",
                        &data.strips[..data.strips.len().min(6)]
                    );
                    // Normals whose fourth word is not zero, and the matrix
                    // each strip node's vertex belongs to.
                    let marked: Vec<(usize, u32)> = data
                        .normal_bits
                        .iter()
                        .enumerate()
                        .filter(|(_, n)| n[3] != 0)
                        .map(|(i, n)| (i, n[3]))
                        .collect();
                    let matrix_of = |vertex: i32| {
                        let mut end = 0;
                        data.matrix_counts
                            .iter()
                            .position(|&c| {
                                end += c;
                                vertex < end
                            })
                            .unwrap_or(usize::MAX)
                    };
                    let by_node: Vec<usize> = data.strips.iter().map(|s| matrix_of(s[2])).collect();
                    println!("    marked normals {marked:?}");
                    println!("    weight groups {:?}", data.weight_group_counts);
                    println!("    node matrices {by_node:?}");
                }
            }
        }
    }
    Some((packets, with))
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() < 3 {
        return Err("usage: model_normals <Steam-root> <manifest> <model>... | --all".into());
    }
    let source = ProbeSource::bind_session(&PathBuf::from(&args[0]), &PathBuf::from(&args[1]))?;
    source.verify_full_source()?;
    let mut library = Library::open(&source)?;
    if args[2] == "--all" {
        let bytes = library.read("00objentry.bin")?;
        let entries = u32::from_le_bytes(bytes[4..8].try_into()?) as usize;
        let mut models = BTreeSet::new();
        for k in 0..entries {
            let Some(e) = bytes.get(8 + k * 0x60..8 + (k + 1) * 0x60) else {
                break;
            };
            let end = e[8..40].iter().position(|&b| b == 0).unwrap_or(32);
            models.insert(String::from_utf8_lossy(&e[8..8 + end]).into_owned());
        }
        let (mut read, mut lit) = (0usize, 0usize);
        let mut prefixes = std::collections::BTreeMap::<String, usize>::new();
        for model in &models {
            let Ok(archive) = library.read(&format!("obj/{model}.mdlx")) else {
                continue;
            };
            read += 1;
            if let Some((packets, with)) = count(&archive, false)
                && with > 0
            {
                lit += 1;
                *prefixes.entry(model.chars().take(2).collect()).or_default() += 1;
                if lit <= 40 {
                    println!("{model}: {with} of {packets} packets");
                }
            }
        }
        println!("models read {read}, with normals {lit}; by prefix {prefixes:?}");
        return Ok(());
    }
    for model in &args[2..] {
        let Ok(archive) = library.read(&format!("obj/{model}.mdlx")) else {
            println!("{model}: not installed");
            continue;
        };
        println!("{model}:");
        match count(&archive, true) {
            Some((packets, with)) => println!("  {with} of {packets} packets have normals"),
            None => println!("  unreadable"),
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
