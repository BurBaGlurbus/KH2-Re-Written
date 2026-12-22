//! [Test aid] Checkpoints of an unattended story run (`story_drive` with
//! `KH2RW_CHAIN=1`), so that a run goes on from the last one after a fix
//! instead of from New Game.
//!
//! `KH2RW_STORY_CHECKPOINTS=<folder>`: as a room is about to start on a
//! hand-over image, all that room starts from is kept in a folder of its own
//! there: the image (`save.sav`), the room's config (`config.json`), its
//! options as a command line gives them (`args.txt`, one a line) and the
//! drive's own state with the place and step (`state.json`). One is kept at
//! each change of world and after `KH2RW_STORY_CHECKPOINT_EVERY` steps (25)
//! in the same one.
//!
//! `KH2RW_STORY_RESUME=<one of them>`, with `room <root> <manifest>
//! <config.json> --load-image <save.sav>` and the lines of `args.txt`: the
//! run goes on from there. The parts of a run hand over to each other by that
//! same image, so the room starts as it did in the run that kept it. What a
//! run keeps in the process beside it and is not here: the gift notices still
//! to be shown (`story_events::GIFT_NOTICES`).
use crate::host::Request;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The world and step of the last one kept.
static LAST: Mutex<Option<(u8, usize)>> = Mutex::new(None);

fn folder() -> Option<PathBuf> {
    visual::env::var_os("KH2RW_STORY_CHECKPOINTS").map(PathBuf::from)
}

fn every() -> usize {
    visual::env::var("KH2RW_STORY_CHECKPOINT_EVERY")
        .and_then(|v| v.trim().parse().ok())
        .filter(|&n| n > 0)
        .unwrap_or(25)
}

/// The drive's state of the checkpoint this run goes on from.
pub fn resumed() -> Option<serde_json::Value> {
    let from = PathBuf::from(visual::env::var_os("KH2RW_STORY_RESUME")?);
    let read = std::fs::read(from.join("state.json"))
        .map_err(|e| e.to_string())
        .and_then(|b| serde_json::from_slice(&b).map_err(|e| e.to_string()));
    match read {
        Ok(state) => Some(state),
        Err(e) => {
            eprintln!("Story checkpoint {}: {e}", from.display());
            None
        }
    }
}

/// A run going on from a checkpoint has the story on as the run that kept it
/// had: New Game's (`story`), or a chosen story step's. Without it the room
/// is a sandbox's: no story event, every area open. Before the first room is
/// read, once.
pub fn begin() {
    static BEGUN: std::sync::Once = std::sync::Once::new();
    BEGUN.call_once(|| {
        if let Some(state) = resumed() {
            if state["story"].as_bool() == Some(true) {
                crate::story::enable();
            } else {
                super::story_events::choose_story();
            }
        }
    });
}

/// The host starts `next`: a checkpoint when it is a room on a hand-over
/// image and one is due.
pub fn keep(next: &Request) {
    let Some(folder) = folder().filter(|_| super::story_drive::enabled()) else {
        return;
    };
    let Request::Room(_, options) = next else {
        return;
    };
    let (Some([_, _, config]), Some(image)) = (&options.paths, &options.load_image) else {
        return;
    };
    match write(&folder, config, image, options) {
        Ok(Some(kept)) => eprintln!("Story checkpoint kept: {}", kept.display()),
        Ok(None) => {}
        Err(e) => eprintln!("Story checkpoint not kept: {e}"),
    }
}

fn write(
    folder: &Path,
    config: &Path,
    image: &Path,
    options: &super::RoomOptions,
) -> std::io::Result<Option<PathBuf>> {
    use save::slots::field;
    let bytes = std::fs::read(image)?;
    let at = |offset: usize| bytes.get(offset).copied().unwrap_or(0);
    let (world, area, entrance) = (at(field::WORLD), at(field::AREA), at(field::ENTRANCE));
    // (Steps are counted from 1, as the drive logs them.)
    let step = super::story_drive::floor() + 1;
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if last.is_some_and(|(w, s)| w == world && step < s + every()) {
        return Ok(None);
    }
    *last = Some((world, step));
    let to = folder.join(format!("s{step:04}-w{world:02}-a{area:02}"));
    if to.exists() {
        return Ok(None);
    }
    let mut args = Vec::new();
    if let Some((row, mode)) = options.party_notice {
        args.extend([
            "--party-notice".to_owned(),
            format!("{:08x}:{mode}", u32::from_be_bytes(row)),
        ]);
    }
    if options.event_skipped {
        args.push("--event-skipped".into());
    }
    if let Some(resume) = options.story_resume {
        args.extend([
            "--story-resume".to_owned(),
            super::story_events::resume_arg(resume),
        ]);
    }
    let state = serde_json::json!({"step":step,"world":world,"area":area,"entrance":entrance,
        "story":crate::story::on(),"drive":super::story_drive::kept_state()});
    std::fs::create_dir_all(&to)?;
    std::fs::write(to.join("save.sav"), &bytes)?;
    std::fs::copy(config, to.join("config.json"))?;
    let lines: String = args.iter().map(|a| format!("{a}\n")).collect();
    std::fs::write(to.join("args.txt"), lines)?;
    // Last: a folder with it is whole.
    std::fs::write(to.join("state.json"), serde_json::to_vec_pretty(&state)?)?;
    Ok(Some(to))
}
