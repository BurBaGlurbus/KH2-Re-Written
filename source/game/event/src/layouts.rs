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

#[cfg(test)]
mod tests {
    use super::*;

    fn loads(start: i16, names: &[&str]) -> Command {
        Command::Loads {
            start,
            end: 0,
            field_06: 0,
            loads: names.iter().map(|n| Load::Layout((*n).into())).collect(),
        }
    }

    fn layout(frame: i16, sequence: i16, name: Option<&str>) -> Command {
        Command::Layout {
            frame,
            sequence,
            name: name.map(Into::into),
        }
    }

    #[test]
    fn a_short_record_plays_the_last_preloaded_layout() {
        let commands = [
            loads(-32768, &["tt_telop"]),
            layout(327, 1, None),
            layout(400, 0, Some("tt_100s_1")),
            // A named record does not change the preloaded name.
            layout(500, 2, None),
        ];
        assert_eq!(
            cues(&commands),
            vec![
                LayoutCue {
                    frame: 327,
                    name: "tt_telop".into(),
                    scene: 1
                },
                LayoutCue {
                    frame: 400,
                    name: "tt_100s_1".into(),
                    scene: 0
                },
                LayoutCue {
                    frame: 500,
                    name: "tt_telop".into(),
                    scene: 2
                },
            ]
        );
        assert_eq!(files(&commands), ["tt_telop", "tt_100s_1"]);
    }

    #[test]
    fn a_later_page_preload_counts_from_its_start() {
        let commands = [
            loads(-32768, &["a"]),
            loads(300, &["b"]),
            layout(100, 0, None),
            layout(300, 0, None),
        ];
        let names: Vec<_> = cues(&commands).into_iter().map(|c| c.name).collect();
        assert_eq!(names, ["a", "b"]);
    }

    #[test]
    fn a_short_record_without_a_preload_is_left_out() {
        assert!(cues(&[layout(0, 0, None)]).is_empty());
        assert_eq!(
            paths("tt_telop", "us"),
            ["event/layout/us/tt_telop.2ld", "event/layout/tt_telop.2ld"]
        );
    }
}
