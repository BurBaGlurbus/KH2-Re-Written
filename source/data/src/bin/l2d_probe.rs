//! Lists one layout's nodes of an `.l2d` in the settings menu's package
//! (`Image/SettingMenu.hed/.pkg`, `<lang>/l2d/<name>`): each node's id,
//! pack, sequence, parent, place and text slots' message ids. Prints
//! numbers only, never image bytes or text.
use std::fs::File;
use std::path::PathBuf;

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 4 {
        return Err("usage: l2d_probe <Steam-root> <lang, e.g. uk> <file.l2d> <layout id>".into());
    }
    let root = PathBuf::from(&args[0]);
    let lang = args[1].to_string_lossy().into_owned();
    let name = args[2].to_string_lossy().into_owned();
    let layout_id: u16 = args[3].to_string_lossy().parse()?;
    let hed = std::fs::read(root.join("Image/SettingMenu.hed"))?;
    let mut pkg = File::open(root.join("Image/SettingMenu.pkg"))?;
    let len = pkg.metadata()?.len();
    let inventory = data::read_hed(&hed, len)?;
    let hash = data::name_hash::of_path(&format!("{lang}/l2d/{name}"));
    let entry = inventory
        .entries
        .iter()
        .find(|e| e.name_hash == hash)
        .ok_or("not in the package")?;
    let bytes = data::original_payload::read_original_limited(&mut pkg, entry, 80 << 20)?.bytes;
    let file = data::l2d::read(&bytes)?;
    println!(
        "layouts: {:?}",
        file.layouts.iter().map(|l| l.id).collect::<Vec<_>>()
    );
    let layout = file.layout(layout_id).ok_or("no such layout")?;
    let first = layout.first_node.max(0) as usize;
    for (k, n) in file
        .nodes
        .iter()
        .skip(first)
        .take(layout.nodes.max(0) as usize)
        .enumerate()
    {
        let messages: Vec<i32> = file
            .texts
            .iter()
            .skip(n.first_text.max(0) as usize)
            .take(n.text_count.max(0) as usize)
            .map(|t| t.message)
            .collect();
        println!(
            "{k:3} node {:4} (0x{:x}) pack {} seq {} parent {} at ({}, {}) texts {:?}",
            n.id, n.id, n.pack, n.sequence, n.parent, n.x, n.y, messages
        );
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("l2d_probe: {e}");
        std::process::exit(1);
    }
}
