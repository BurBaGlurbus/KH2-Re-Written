//! Research probe: opens one installed movie through the cipher and Media
//! Foundation, prints its format, plays `--seconds` of it headless (the
//! sound drained as the mixer would) and writes the last picture as a PNG
//! into a new private folder.
//!
//! With `--fast` the sound is drained as fast as the decoder goes (no
//! waiting), to reach a late picture quickly.
//!
//! cargo run -p main --release --example movie_probe --locked -- <Steam-root> <manifest> <name> <new-output-dir> [--seconds 3] [--fast]
use std::path::PathBuf;

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 4 {
        return Err(
            "usage: movie_probe <Steam-root> <manifest> <name> <new-output-dir> [--seconds 3]"
                .into(),
        );
    }
    let seconds: f64 = args
        .iter()
        .position(|a| a == "--seconds")
        .and_then(|i| args.get(i + 1))
        .map_or(Ok(3.), |s| s.parse())?;
    let source = data::probe_source::ProbeSource::bind_session(
        &PathBuf::from(&args[0]),
        &PathBuf::from(&args[1]),
    )?;
    source.verify_session()?;
    let out = source.output_path(&PathBuf::from(&args[3]))?;
    std::fs::create_dir(&out)?;
    let movie = kh2rw::movie_player::open(&source, &args[2])?;
    println!("format {:?}", movie.format);
    let fast = args.iter().any(|a| a == "--fast");
    let mut sound = movie.sound();
    let mut buffer = vec![0f32; 2 * 480];
    let mut last = None;
    let mut pictures = 0;
    let started = std::time::Instant::now();
    while movie.clock() < seconds && !movie.finished() {
        if !fast && started.elapsed().as_secs_f64() > seconds * 4. + 10. {
            return Err(format!("decoder stalled at {:.2} s", movie.clock()).into());
        }
        // 10 ms of sound per step, as the output callback would take it.
        sound(&mut buffer);
        if let Some(frame) = movie.picture() {
            pictures += 1;
            last = Some(frame);
        }
        if !fast {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
    println!(
        "clock {:.2} s, pictures {pictures}, error {:?}",
        movie.clock(),
        movie.error()
    );
    let frame = last.ok_or("no picture decoded")?;
    let mut rgba = frame.bgra;
    for px in rgba.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    let image = image::RgbaImage::from_raw(movie.format.width, movie.format.height, rgba)
        .ok_or("picture size")?;
    let path = out.join(format!("{}-{:.1}s.png", args[2], frame.time));
    image.save(&path)?;
    println!("wrote {}", path.display());
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
