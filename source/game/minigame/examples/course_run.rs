//! Research tool: reads the installed `minigame/al_14.bar` and
//! `minigame/eh_22.bar` through the shared course reader and runs both
//! courses with the stick at rest: the Ruins escape to its end signal
//! (0x15) and every section of the final ride forward. Prints tick counts
//! and positions only; nothing is written.
//!
//! cargo run -p minigame --release --example course_run --locked -- <Steam-root> <manifest>
use data::{path_lookup::Library, probe_source::ProbeSource};
use minigame::agrabah::escape::{Body, Escape, Event, Input};
use minigame::course::data::{read_mpop, read_tiaf};
use minigame::sidecar::ride::{Ride, RideEvent, RideInput};
use minigame::{Game, data_entries};
use std::path::PathBuf;

fn entries(library: &mut Library, game: Game) -> Result<(Vec<u8>, Vec<u8>), String> {
    let path = game.data_path().ok_or("no data file")?;
    let bytes = library.read(&path).map_err(|e| format!("{path}: {e}"))?;
    let list = data_entries(&bytes).map_err(|e| format!("{path}: {e}"))?;
    let course: Vec<_> = list.iter().filter(|(t, _)| *t == 0x2a).collect();
    if course.len() < 2 {
        return Err(format!("{path}: fewer than two type-0x2a entries"));
    }
    Ok((course[0].1.to_vec(), course[1].1.to_vec()))
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        return Err("usage: course_run <Steam-root> <manifest>".into());
    }
    let source = ProbeSource::bind_session(&PathBuf::from(&args[0]), &PathBuf::from(&args[1]))?;
    source.verify_full_source()?;
    let mut library = Library::open(&source)?;

    let (mpop, tiaf) = entries(&mut library, Game::AlEscape)?;
    let (mpop, tiaf) = (read_mpop(&mpop)?, read_tiaf(&tiaf)?);
    println!(
        "al_14: {} sections, {} nodes",
        mpop.sections.len(),
        tiaf.nodes.len()
    );
    let mut escape = Escape::new(mpop, tiaf).map_err(|e| format!("{e:?}"))?;
    let (mut sora, mut carpet) = (Body::at([0.; 3]), Body::at([0.; 3]));
    let input = Input {
        stick: [0.; 2],
        dt: 1.,
    };
    let mut ended = None;
    for tick in 0..20_000u64 {
        for e in escape.step(input, &mut sora, &mut carpet) {
            match e {
                Event::SectionChanged(s) => println!("  tick {tick}: section {s}"),
                Event::Signal(0x15) if ended.is_none() => ended = Some(tick),
                Event::Signal(_) => {}
            }
        }
        if ended.is_some() {
            break;
        }
    }
    println!(
        "  end signal 0x15 at tick {ended:?}; Sora {:?}, carpet {:?}",
        sora.pos, carpet.pos
    );

    let (mpop, tiaf) = entries(&mut library, Game::EhSidecar)?;
    let mut ride = Ride::new(&mpop, &tiaf)?;
    println!("eh_22: {} sections", ride.sections.len());
    let mut pos = [0.; 3];
    for section in 0..ride.sections.len() as i32 {
        ride.request_play(section, true);
        let mut ticks = 0u64;
        loop {
            let events = ride.step(&RideInput {
                player_pos: pos,
                ..RideInput::default()
            });
            ticks += 1;
            let mut done = false;
            for e in events {
                match e {
                    RideEvent::Teleport(p) => pos = p,
                    RideEvent::PlayerPose { pos: p, .. } => pos = p,
                    RideEvent::SectionDone { .. } => done = true,
                    _ => {}
                }
            }
            if done || ticks > 20_000 {
                break;
            }
        }
        println!("  section {section}: {ticks} ticks, Sora at {pos:?}");
    }
    // Hunny Slider's course (po_07: #1 MPOP, #2 TIAFPBIN): its records and
    // the node tree's ids and subs.
    let po7 = library.read("minigame/po_07.bar")?;
    let t42: Vec<_> = data_entries(&po7)?
        .into_iter()
        .filter(|(t, _)| *t == 0x2a)
        .map(|(_, b)| b.to_vec())
        .collect();
    if let (Some(m), Some(t)) = (t42.get(1), t42.get(2)) {
        let (mpop, tiaf) = (read_mpop(m)?, read_tiaf(t)?);
        for s in &mpop.sections {
            println!(
                "po_07 section {}..{} node {} extras {}",
                s.start,
                s.end,
                s.node_id,
                s.extras.len()
            );
        }
        let mut ids: Vec<(u8, u8, u8, usize)> = tiaf
            .nodes
            .iter()
            .map(|n| (n.id, n.sub, n.parent, n.keys.len()))
            .collect();
        ids.truncate(40);
        println!("po_07 nodes {}: {ids:?}", tiaf.nodes.len());
        for (i, n) in tiaf.nodes.iter().enumerate().take(5) {
            for k in [0usize, 150, 300, 600, 1000] {
                if let Some(k) = n.keys.get(k) {
                    println!(
                        "po_07 raw node#{i} key t {} pos {:?} rot {:?}",
                        k.time, k.pos, k.rot
                    );
                }
            }
        }
        // Where each record's Sora frame (sub 2) and camera (sub 1) are at
        // the record's start and end.
        let mut cache = minigame::course::path::NodeCache::new(&tiaf);
        for s in &mpop.sections {
            for t in [s.start as f32, s.end as f32] {
                cache.evaluate(&tiaf, t);
                let p = |sub| cache.world(&tiaf, s.node_id, sub).map(|m| (m[3], m[2]));
                println!(
                    "po_07 node {} at {t}: sora {:?} camera {:?}",
                    s.node_id,
                    p(2),
                    p(1)
                );
            }
        }
    }
    // A Blustery Rescue's camera path (po_06 #1 TIAFPBIN): each node's
    // id, key count and first / last keys.
    let po6 = library.read("minigame/po_06.bar")?;
    if let Some((_, t)) = data_entries(&po6)?
        .into_iter()
        .filter(|(t, _)| *t == 0x2a)
        .nth(1)
    {
        let tiaf = read_tiaf(t)?;
        for n in &tiaf.nodes {
            let (f, l) = (n.keys.first(), n.keys.last());
            println!(
                "po_06 node {} sub {} parent {} flags {} start {} keys {}: first {:?} last {:?}",
                n.id,
                n.sub,
                n.parent,
                n.flags,
                n.start_time,
                n.keys.len(),
                f,
                l
            );
        }
    }
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("course_run: {error}");
        std::process::exit(1);
    }
}
