//! What the host is asked to start: a part of the game and its options, as
//! typed values. A command line is read into one only where the game meets
//! the outside (`Request::from_command_line`: `kh2fm <program>`, Android's
//! start, a developer's launch file, a chain test's added arguments); parts
//! hand over to each other with typed values.
//!
//! Options hold paths and plain values only: every file a part reads (a save
//! image, a launch file, a config) is still read in that part's `prepare`,
//! on the load worker, so load timing and error messages stay where they
//! were.
use std::path::{Path, PathBuf};

use crate::cutscene::EventOptions;
use crate::ending::EndingOptions;
use crate::gummi_flight::GummiOptions;
use crate::launcher::LauncherOptions;
use crate::title::TitleOptions;
use crate::world_map::WorldMapOptions;

/// Which room program starts a field: `room`, `talk`, `play`, `tt` or `eh`.
/// They differ only when started with no arguments (each its own launch
/// file).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomKind {
    Room,
    Talk,
    Play,
    Tt,
    Eh,
}

impl RoomKind {
    pub fn program(self) -> &'static str {
        match self {
            Self::Room => "room",
            Self::Talk => "talk",
            Self::Play => "play",
            Self::Tt => "tt",
            Self::Eh => "eh",
        }
    }

    fn of_program(program: &str) -> Option<Self> {
        Some(match program {
            "room" => Self::Room,
            "talk" => Self::Talk,
            "play" => Self::Play,
            "tt" => Self::Tt,
            "eh" => Self::Eh,
            _ => return None,
        })
    }
}

/// A part's arguments as a command line gave them, for a part whose options
/// are not typed yet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PartArgs(pub Vec<PathBuf>);

/// A part to start, with its options.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    Launcher(LauncherOptions),
    Title(TitleOptions),
    WorldMap(WorldMapOptions),
    Event(EventOptions),
    Ending(EndingOptions),
    Gummi(GummiOptions),
    Room(RoomKind, PartArgs),
}

impl Request {
    /// The part's program name, as `kh2fm <program>` names it.
    pub fn program(&self) -> &'static str {
        match self {
            Self::Launcher(_) => "launcher",
            Self::Title(_) => "title",
            Self::WorldMap(_) => "wm",
            Self::Event(_) => "event",
            Self::Ending(_) => "ending",
            Self::Gummi(_) => "gummi",
            Self::Room(kind, _) => kind.program(),
        }
    }

    /// The one reader of a part's command line (`kh2fm <program> <args>`):
    /// the program's name, then its arguments. Only where a command line
    /// really comes in: the process's own arguments, Android's start, a
    /// developer's launch file, a chain test's added arguments.
    pub fn from_command_line(program: &str, args: Vec<PathBuf>) -> Result<Self, String> {
        Ok(match program {
            "launcher" => Self::Launcher(LauncherOptions::from_args(&args)),
            "title" => Self::Title(TitleOptions::from_args(&args)?),
            "wm" => Self::WorldMap(WorldMapOptions::from_args(&args)?),
            "event" => Self::Event(EventOptions::from_args(&args)?),
            "ending" => Self::Ending(EndingOptions::from_args(&args)?),
            "gummi" => Self::Gummi(GummiOptions::from_args(&args)?),
            other => match RoomKind::of_program(other) {
                Some(kind) => Self::Room(kind, PartArgs(args)),
                None => return Err(format!("{other} is not a part of the game")),
            },
        })
    }

    /// A hand-over still written as a command line (the program first).
    pub(crate) fn from_strings(mut args: Vec<String>) -> Option<Self> {
        if args.is_empty() {
            return None;
        }
        let program = args.remove(0);
        Self::from_command_line(&program, args.into_iter().map(PathBuf::from).collect())
            .inspect_err(|e| eprintln!("The next part could not start: {e}"))
            .ok()
    }

    /// Options added to this request as a command line gives them (a chain
    /// test's `KH2RW_CHAIN_ARGS_<PROGRAM>`).
    pub fn add_args(&mut self, extra: &[PathBuf]) -> Result<(), String> {
        if extra.is_empty() {
            return Ok(());
        }
        match self {
            Self::Launcher(o) => {
                let mut more = LauncherOptions::from_args(extra);
                more.tests |= o.tests;
                more.problem = more.problem.or_else(|| o.problem.take());
                *o = more;
            }
            Self::Title(o) => o.add_flags(extra)?,
            Self::Event(o) => o.add_flags(extra)?,
            Self::Ending(o) => o.add_flags(extra)?,
            Self::WorldMap(o) => o.add_flags(extra)?,
            Self::Gummi(o) => o.add_flags(extra)?,
            Self::Room(_, a) => a.0.extend(extra.iter().cloned()),
        }
        Ok(())
    }

    /// An unattended run (captures, tours): its window stays behind the
    /// owner's and leaves the keyboard alone.
    pub fn unattended(&self) -> bool {
        match self {
            Self::Launcher(_) => false,
            Self::Title(o) => o.unattended(),
            Self::Event(o) => o.unattended(),
            Self::Ending(o) => o.unattended(),
            Self::WorldMap(o) => o.unattended(),
            Self::Gummi(o) => o.unattended(),
            Self::Room(_, a) => super::unattended(&a.0),
        }
    }

    /// The Steam root and manifest the part binds, when its request names
    /// them (a part started from its launch file does not).
    pub fn source_paths(&self) -> Option<(PathBuf, PathBuf)> {
        match self {
            Self::Launcher(_) => None,
            Self::Title(o) => o.paths.as_ref().map(|[r, m, _]| (r.clone(), m.clone())),
            Self::Event(o) => Some((o.root.clone(), o.manifest.clone())),
            Self::Ending(o) => Some((o.root.clone(), o.manifest.clone())),
            Self::WorldMap(o) => Some((o.root.clone(), o.manifest.clone())),
            Self::Gummi(o) => Some((o.root.clone(), o.manifest.clone())),
            Self::Room(_, a) => (a.0.len() >= 2).then(|| (a.0[0].clone(), a.0[1].clone())),
        }
    }

    /// The part's config file, beside which the player's settings are kept
    /// (`early_renderer::saved_settings`).
    pub fn config_path(&self) -> Option<&Path> {
        match self {
            Self::Launcher(_) => None,
            Self::Title(o) => o.paths.as_ref().map(|[_, _, c]| c.as_path()),
            Self::Event(_) | Self::Ending(_) | Self::WorldMap(_) | Self::Gummi(_) => None,
            Self::Room(_, a) => {
                a.0.get(2)
                    .filter(|c| !c.to_string_lossy().starts_with("--"))
                    .map(PathBuf::as_path)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(args: &[&str]) -> Vec<PathBuf> {
        args.iter().map(PathBuf::from).collect()
    }

    /// A room, an event that goes back to the title and a title read from
    /// command lines come out as those parts, with what their flags said.
    #[test]
    fn command_lines_read_into_their_parts() {
        let room = Request::from_command_line(
            "room",
            line(&[
                "steam",
                "manifest.json",
                "room.json",
                "--load-image",
                "a.sav",
            ]),
        )
        .unwrap();
        assert_eq!(room.program(), "room");
        assert_eq!(room.config_path(), Some(Path::new("room.json")));
        let event = Request::from_command_line(
            "event",
            line(&[
                "steam",
                "manifest.json",
                "--event",
                "es:0:994",
                "--demo",
                "--then-title",
                "title.json",
            ]),
        )
        .unwrap();
        assert_eq!(event.program(), "event");
        let title = Request::from_command_line(
            "title",
            line(&["steam", "manifest.json", "title.json", "--autoplay", "caps"]),
        )
        .unwrap();
        assert_eq!(title.program(), "title");
        assert!(title.unattended());
        assert!(Request::from_command_line("nothing", Vec::new()).is_err());
    }
}
