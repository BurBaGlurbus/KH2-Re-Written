//! Event 2D layouts (opcode 0x3D SeqLayout, preload 0x3E), translated from
//! the PC executable (Steam build 15194255). Twilight Town's day and place
//! cards (`tt_telop`) and the story recaps' pages (`<world>_<id>s_<n>`) are
//! played this way.
//!
//! - 0x3E, a ReadAssets sub-record (FUN_1402dae90): builds the path
//!   `event/layout/<lang>/<name>.2ld` (else `event/layout/<name>.2ld` when
//!   that is not installed), preloads it, and keeps `name` as the last
//!   preloaded one (DAT_140b65f60).
//! - 0x3D with a name (FUN_1402daf40 -> FUN_1402dae30): the same path from
//!   the record's own name. An 8-byte record (FUN_1402daf90) uses the last
//!   preloaded name instead; a named 0x3D does not change that one.
//! - Both play scene `sequence` of the file once (FUN_140167720 ->
//!   FUN_1401677d0 -> FUN_1402ec3b0: a Tz::Layout with no next scene, so it
//!   deletes itself when the scene ends) at draw priority 0x12c0. Both are
//!   skipped while the player seeks (FUN_1402cfba0).

use data::event_script::{Command, Load};

/// One 0x3D record resolved to its file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayoutCue {
    pub frame: i32,
    /// The layout's name (no folder, no extension).
    pub name: String,
    /// The scene (layout group) to play.
    pub scene: usize,
}

/// The path the exe builds for a layout name (format strings at
/// 0x1405b90b0 / 0x1405b90c8), with and without the language folder.
pub fn paths(name: &str, language: &str) -> [String; 2] {
    [
        format!("event/layout/{language}/{name}.2ld"),
        format!("event/layout/{name}.2ld"),
    ]
}

/// Every 0x3D record in script order with the name it plays. An 8-byte
/// record takes the last 0x3E preloaded by then: a ReadAssets page's
/// preloads count from the page's start frame [I: the page may be read
/// ahead of its start; in the installed events each such event preloads
/// one layout only]. A record with no preload before it is left out.
pub fn cues(commands: &[Command]) -> Vec<LayoutCue> {
    let mut preloads: Vec<(i32, String)> = Vec::new();
    for c in commands {
        if let Command::Loads { start, loads, .. } = c {
            for l in loads {
                if let Load::Layout(name) = l {
                    preloads.push((i32::from(*start), name.clone()));
                }
            }
        }
    }
    commands
        .iter()
        .filter_map(|c| match c {
            Command::Layout {
                frame,
                sequence,
                name,
            } => {
                let frame = i32::from(*frame);
                let name = match name {
                    Some(n) => n.clone(),
                    None => preloads
                        .iter()
                        .rev()
                        .find(|(at, _)| *at <= frame)
                        .map(|(_, n)| n.clone())?,
                };
                Some(LayoutCue {
                    frame,
                    name,
                    scene: usize::try_from(*sequence).ok()?,
                })
            }
            _ => None,
        })
        .collect()
}

/// The layout files an event needs: its preloads and every cue's name,
/// each once, in first-use order.
pub fn files(commands: &[Command]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |n: &str| {
        if !out.iter().any(|o| o == n) {
            out.push(n.to_owned());
        }
    };
    for c in commands {
        if let Command::Loads { loads, .. } = c {
            for l in loads {
                if let Load::Layout(name) = l {
                    add(name);
                }
            }
        }
    }
    for cue in cues(commands) {
        add(&cue.name);
    }
    out
}
