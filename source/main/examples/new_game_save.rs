//! Test aid: writes the image New Game builds (`kh2rw::story::new_game`) to
//! a new file, so the field can be started from it unattended
//! (`room … --load-image <file>` with `KH2RW_STORY_EVENTS=1`).
//!
//! cargo run -p main --release --example new_game_save --locked -- <new .sav> [difficulty 0..3]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(path) = args.first() else {
        eprintln!("usage: new_game_save <new .sav> [difficulty 0..3]");
        std::process::exit(1);
    };
    let difficulty = args.get(1).and_then(|d| d.parse().ok()).unwrap_or(1);
    let image = kh2rw::story::new_game(kh2rw::story::Choice {
        difficulty,
        vibration: true,
    });
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .and_then(|mut f| std::io::Write::write_all(&mut f, image.bytes()));
    if let Err(e) = written {
        eprintln!("{path}: {e}");
        std::process::exit(1);
    }
}
