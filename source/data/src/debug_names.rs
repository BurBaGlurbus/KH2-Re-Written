//! The developers' name files in the installed `dbg/` folder: the names
//! the original team gave to story (progress) flags, world flags, missions,
//! mission signals, motions, bonus levels, menu flags, party settings and
//! the event jumps of each world (localsets). The game itself never opens
//! them (they fed the team's debug menu); the debug menu and the logs here
//! use them to show names instead of numbers.
//!
//! The layouts were read from the installed bytes (no public document
//! describes them). Each name is a NUL-padded ASCII field.
//!
//! | File | Header | Record |
//! |---|---|---|
//! | `progress-<world>.dbg`, `worldflag.dbg`, `bonuslevel.dbg` | u32 count | u32 id, char[32] |
//! | `motion.bin`, `99motion.dbg` | none | u32 id, char[32] |
//! | `signal.bin` | u32 count | u32 id, u32 kind, char[32] |
//! | `localset-<world>.bin` | u32 count | u32 program, u32 area, char[32] |
//! | `mission-<world>.dbg` | u32 count | char[24], u8[2], u8 world, u8 area (0xff: none), u16[4] |
//! | `menuflag.bin` | u32 count | u8 id, char[31] |
//! | `member.bin` | u32 count | char[32], u32 id |
//! | `testentry.bin` | u32 version, u32 count | 96 bytes: u32 object id, u32 kind, char[32] name, char[32] motion set, ... |
//!
//! A progress flag's id carries its world (`world * 0x400 + n`), as the
//! game's flag numbers do. A mission row's four words name the event
//! program its jump uses (the map, battle and event programs are that one
//! id, as a jump by program id sets them) when its area byte is 0xff.
//! `friend_param.bin` (a table of offsets to float records) is not decoded.
use crate::path_lookup::Library;
use std::collections::HashMap;

/// The world codes in the game's order (world index -> code).
pub const WORLDS: [&str; 19] = [
    "zz", "es", "tt", "di", "hb", "bb", "he", "al", "mu", "po", "lk", "lm", "dc", "wi", "nm", "wm",
    "ca", "tr", "eh",
];

/// One `{id, name}` row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    pub id: u32,
    pub name: String,
}

/// A mission signal: its code, a kind word (0, 1 or 2; not traced) and
/// its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signal {
    pub id: u32,
    pub kind: u32,
    pub name: String,
}

/// An event jump of a world's localset file: the program id and the area
/// it lands in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Jump {
    pub program: u16,
    pub area: u8,
    pub name: String,
}

/// A row of a world's mission list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mission {
    pub name: String,
    /// Bytes 24 and 25 as stored (0 in every installed row).
    pub head: [u8; 2],
    pub world: u8,
    /// None when the row's area byte is 0xff (the row names a program).
    pub area: Option<u8>,
    pub words: [u16; 4],
}

impl Mission {
    /// The program the row's jump uses: its second word, on a row with no
    /// area of its own.
    pub fn program(&self) -> Option<u16> {
        (self.area.is_none() && self.words[1] != 0).then_some(self.words[1])
    }
}

/// A row of `testentry.bin`: the team's test objects.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestEntry {
    pub object: u32,
    pub kind: u32,
    pub name: String,
    pub motion_set: String,
}

/// Every name file the install has; a file that is absent or does not read
/// leaves its part empty.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DebugNames {
    /// Story flags by world index.
    pub progress: Vec<Vec<Named>>,
    pub world_flags: Vec<Named>,
    pub bonus_levels: Vec<Named>,
    pub signals: Vec<Signal>,
    /// Sora's motion ids (`dbg/motion.bin`) and the event motion names
    /// (`99motion.dbg`).
    pub motions: Vec<Named>,
    pub event_motions: Vec<Named>,
    /// Event jumps by world index.
    pub jumps: Vec<Vec<Jump>>,
    /// Missions by world index.
    pub missions: Vec<Vec<Mission>>,
    pub menu_flags: Vec<Named>,
    /// The party settings an area can ask for (`member.bin`).
    pub members: Vec<Named>,
    pub test_entries: Vec<TestEntry>,
    /// Names by id, for the lookups.
    progress_index: HashMap<u32, usize>,
    motion_index: HashMap<u32, usize>,
    signal_index: HashMap<u32, usize>,
}

fn name(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    bytes[..end]
        .iter()
        .map(|&b| {
            if b.is_ascii_graphic() || b == b' ' {
                b as char
            } else {
                '?'
            }
        })
        .collect()
}

fn word(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

/// The rows of a table with a count word, each `size` bytes; a count past
/// the bytes keeps the whole rows there are.
fn rows(bytes: &[u8], header: usize, size: usize) -> impl Iterator<Item = &[u8]> {
    let count = word(bytes, 0).unwrap_or(0) as usize;
    let room = bytes.len().saturating_sub(header) / size;
    (0..count.min(room)).map(move |i| &bytes[header + i * size..header + (i + 1) * size])
}

/// `{u32 id, char[32]}` rows after a count word.
pub fn read_named(bytes: &[u8]) -> Vec<Named> {
    rows(bytes, 4, 36)
        .map(|r| Named {
            id: word(r, 0).unwrap_or(0),
            name: name(&r[4..]),
        })
        .collect()
}

/// `{u32 id, char[32]}` rows with no count: every whole row, up to the
/// first one with an empty name.
pub fn read_motions(bytes: &[u8]) -> Vec<Named> {
    bytes
        .as_chunks::<36>()
        .0
        .iter()
        .map(|r| Named {
            id: word(r, 0).unwrap_or(0),
            name: name(&r[4..]),
        })
        .take_while(|n| !n.name.is_empty())
        .collect()
}

pub fn read_signals(bytes: &[u8]) -> Vec<Signal> {
    rows(bytes, 4, 40)
        .map(|r| Signal {
            id: word(r, 0).unwrap_or(0),
            kind: word(r, 4).unwrap_or(0),
            name: name(&r[8..]),
        })
        .collect()
}

pub fn read_jumps(bytes: &[u8]) -> Vec<Jump> {
    rows(bytes, 4, 40)
        .map(|r| Jump {
            program: word(r, 0).unwrap_or(0) as u16,
            area: word(r, 4).unwrap_or(0) as u8,
            name: name(&r[8..]),
        })
        .collect()
}

pub fn read_missions(bytes: &[u8]) -> Vec<Mission> {
    rows(bytes, 4, 36)
        .map(|r| {
            let h = |at: usize| u16::from_le_bytes([r[at], r[at + 1]]);
            Mission {
                name: name(&r[..24]),
                head: [r[24], r[25]],
                world: r[26],
                area: (r[27] != 0xff).then_some(r[27]),
                words: [h(28), h(30), h(32), h(34)],
            }
        })
        .collect()
}

pub fn read_menu_flags(bytes: &[u8]) -> Vec<Named> {
    rows(bytes, 4, 32)
        .map(|r| Named {
            id: u32::from(r[0]),
            name: name(&r[1..]),
        })
        .collect()
}

pub fn read_members(bytes: &[u8]) -> Vec<Named> {
    rows(bytes, 4, 36)
        .map(|r| Named {
            id: word(r, 32).unwrap_or(0),
            name: name(&r[..32]),
        })
        .filter(|n| !n.name.is_empty())
        .collect()
}

pub fn read_test_entries(bytes: &[u8]) -> Vec<TestEntry> {
    let count = word(bytes, 4).unwrap_or(0) as usize;
    let room = bytes.len().saturating_sub(8) / 96;
    (0..count.min(room))
        .map(|i| &bytes[8 + i * 96..8 + (i + 1) * 96])
        .map(|r| TestEntry {
            object: word(r, 0).unwrap_or(0),
            kind: word(r, 4).unwrap_or(0),
            name: name(&r[8..40]),
            motion_set: name(&r[40..72]),
        })
        .collect()
}

impl DebugNames {
    /// Reads every name file the installed packages hold.
    pub fn read(library: &mut Library) -> Self {
        let mut file = |path: &str| library.read(path).ok();
        let progress = WORLDS
            .iter()
            .map(|w| {
                file(&format!("dbg/progress-{w}.dbg"))
                    .map(|b| read_named(&b))
                    .unwrap_or_default()
            })
            .collect();
        let jumps = WORLDS
            .iter()
            .map(|w| {
                file(&format!("dbg/localset-{w}.bin"))
                    .map(|b| read_jumps(&b))
                    .unwrap_or_default()
            })
            .collect();
        let missions = WORLDS
            .iter()
            .map(|w| {
                file(&format!("dbg/mission-{w}.dbg"))
                    .map(|b| read_missions(&b))
                    .unwrap_or_default()
            })
            .collect();
        let mut names = Self {
            progress,
            world_flags: file("dbg/worldflag.dbg")
                .map(|b| read_named(&b))
                .unwrap_or_default(),
            bonus_levels: file("dbg/bonuslevel.dbg")
                .map(|b| read_named(&b))
                .unwrap_or_default(),
            signals: file("dbg/signal.bin")
                .map(|b| read_signals(&b))
                .unwrap_or_default(),
            motions: file("dbg/motion.bin")
                .map(|b| read_motions(&b))
                .unwrap_or_default(),
            event_motions: file("99motion.dbg")
                .map(|b| read_motions(&b))
                .unwrap_or_default(),
            jumps,
            missions,
            menu_flags: file("dbg/menuflag.bin")
                .map(|b| read_menu_flags(&b))
                .unwrap_or_default(),
            members: file("dbg/member.bin")
                .map(|b| read_members(&b))
                .unwrap_or_default(),
            test_entries: file("dbg/testentry.bin")
                .map(|b| read_test_entries(&b))
                .unwrap_or_default(),
            ..Self::default()
        };
        names.index();
        names
    }

    /// Builds the lookups (after the lists are filled).
    pub fn index(&mut self) {
        self.progress_index = self
            .progress
            .iter()
            .enumerate()
            .flat_map(|(w, list)| {
                list.iter()
                    .enumerate()
                    .map(move |(i, n)| (n.id, w << 16 | i))
            })
            .collect();
        self.motion_index = self
            .motions
            .iter()
            .enumerate()
            .map(|(i, n)| (n.id, i))
            .collect();
        self.signal_index = self
            .signals
            .iter()
            .enumerate()
            .map(|(i, s)| (s.id, i))
            .collect();
    }

    /// Whether any file was read.
    pub fn is_empty(&self) -> bool {
        self.progress.iter().all(Vec::is_empty)
            && self.world_flags.is_empty()
            && self.signals.is_empty()
            && self.motions.is_empty()
    }

    /// The name of story flag `flag`.
    pub fn progress_name(&self, flag: u32) -> Option<&str> {
        let at = *self.progress_index.get(&flag)?;
        Some(&self.progress.get(at >> 16)?.get(at & 0xffff)?.name)
    }

    /// The name of Sora's motion `id` (`dbg/motion.bin`).
    pub fn motion_name(&self, id: u32) -> Option<&str> {
        Some(&self.motions.get(*self.motion_index.get(&id)?)?.name)
    }

    /// The name of mission signal `code`.
    pub fn signal_name(&self, code: u32) -> Option<&str> {
        Some(&self.signals.get(*self.signal_index.get(&code)?)?.name)
    }

    pub fn world_flag_name(&self, id: u32) -> Option<&str> {
        self.world_flags
            .iter()
            .find(|n| n.id == id)
            .map(|n| n.name.as_str())
    }

    /// The jump of world `world` named `name`.
    pub fn jump_named(&self, world: u8, name: &str) -> Option<&Jump> {
        self.jumps
            .get(world as usize)?
            .iter()
            .find(|j| j.name == name)
    }

    /// The name of the event jump that uses program `program` in `world`.
    pub fn jump_name(&self, world: u8, area: u8, program: u16) -> Option<&str> {
        let list = self.jumps.get(world as usize)?;
        list.iter()
            .find(|j| j.program == program && j.area == area)
            .or_else(|| list.iter().find(|j| j.program == program))
            .map(|j| j.name.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(text: &str, size: usize) -> Vec<u8> {
        let mut out = text.as_bytes().to_vec();
        out.resize(size, 0);
        out
    }

    /// Synthetic files in each layout read back their ids, names and
    /// fields, and the lookups find them.
    #[test]
    fn name_files_read() {
        let mut progress = 2u32.to_le_bytes().to_vec();
        for (id, n) in [(0x814u32, "INIT"), (0x800, "START_1")] {
            progress.extend(id.to_le_bytes());
            progress.extend(field(n, 32));
        }
        progress.resize(2048, 0);
        let mut signal = 1u32.to_le_bytes().to_vec();
        signal.extend(7u32.to_le_bytes());
        signal.extend(2u32.to_le_bytes());
        signal.extend(field("MISSION_COMPLETE", 32));
        let mut jumps = 1u32.to_le_bytes().to_vec();
        jumps.extend(57u32.to_le_bytes());
        jumps.extend(10u32.to_le_bytes());
        jumps.extend(field("AL10_MS102", 32));
        let mut missions = 2u32.to_le_bytes().to_vec();
        missions.extend(field("AL00_MS101", 24));
        missions.extend([0, 0, 7, 0xff]);
        for w in [0u16, 57, 57, 57] {
            missions.extend(w.to_le_bytes());
        }
        missions.extend(field("DC02_MS100", 24));
        missions.extend([0, 0, 12, 2]);
        for w in [0u16, 2, 2, 1] {
            missions.extend(w.to_le_bytes());
        }
        let mut motions = Vec::new();
        for (id, n) in [(0u32, "IDLE"), (1, "WALK"), (0, "")] {
            motions.extend(id.to_le_bytes());
            motions.extend(field(n, 32));
        }
        let mut menu = 1u32.to_le_bytes().to_vec();
        menu.push(41);
        menu.extend(field("SHOP_TT_WEAPON", 31));
        let mut members = 2u32.to_le_bytes().to_vec();
        for (id, n) in [(0u32, "NO_FRIEND"), (1, "DEFAULT")] {
            members.extend(field(n, 32));
            members.extend(id.to_le_bytes());
        }
        let mut names = DebugNames {
            progress: vec![Vec::new(), Vec::new(), read_named(&progress)],
            signals: read_signals(&signal),
            jumps: vec![Vec::new(); 7]
                .into_iter()
                .chain([read_jumps(&jumps)])
                .collect(),
            missions: vec![read_missions(&missions)],
            motions: read_motions(&motions),
            menu_flags: read_menu_flags(&menu),
            members: read_members(&members),
            ..DebugNames::default()
        };
        names.index();
        assert_eq!(names.progress_name(0x814), Some("INIT"));
        assert_eq!(names.progress_name(0x800), Some("START_1"));
        assert_eq!(names.progress_name(0x801), None);
        assert_eq!(names.signal_name(7), Some("MISSION_COMPLETE"));
        assert_eq!(names.signals[0].kind, 2);
        assert_eq!(names.motion_name(1), Some("WALK"));
        assert_eq!(names.motions.len(), 2);
        assert_eq!(names.jump_name(7, 10, 57), Some("AL10_MS102"));
        assert_eq!(names.jump_named(7, "AL10_MS102").map(|j| j.area), Some(10));
        let m = &names.missions[0];
        assert_eq!((m[0].world, m[0].area, m[0].program()), (7, None, Some(57)));
        assert_eq!((m[1].area, m[1].program()), (Some(2), None));
        assert_eq!(
            names.menu_flags[0],
            Named {
                id: 41,
                name: "SHOP_TT_WEAPON".into()
            }
        );
        assert_eq!(
            names.members[1],
            Named {
                id: 1,
                name: "DEFAULT".into()
            }
        );
    }
}
