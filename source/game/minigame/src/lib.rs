//! Minigames: the exe's `Ti::MiniGame` base (vtable 0x1406019e8, constructor
//! FUN_140549390, destructor FUN_140549470) and the games built on it.
//!
//! How the exe starts one: an area's battle program registers a mission
//! with ARD op 0x15 (`area::script`, `AreaSetup::missions`). The area load
//! FUN_1403a3fa0 makes the mission context with FUN_1403a2c30, which keeps
//! the mission number at its +0, and FUN_1403a3fd0 ends by calling the
//! starter FUN_1403fc530 with that number. The starter makes the game whose
//! case matches ([`start_for_mission`]); the game's constructor reads
//! `minigame/<name>.bar` (format string `minigame/%s.bar`, FUN_1405497d0)
//! and puts itself in the one global slot `DAT_142b59840`, so at most one
//! minigame runs at a time ([`Base`]).
//!
//! Which mission is which (ARD op 0x15 in the installed areas, listed by
//! the `ard_missions` example of the `data` package):
//!
//! | Area | Mission | Name | Game, start argument |
//! | --- | --- | --- | --- |
//! | po06 | 0x3a / 3 / 0xff | PO06_MS100 / MS101 / MS101_FREE | `MGOarashi`, 0 / 1 / 2 |
//! | po07 | 0x3b / 4 / 0x100 | PO07_MS200 / MS201 / MS201_FREE | `MGHachimitsu`, 0 / 1 / 2 |
//! | po08 | 0x3c / 5 / 0x101 / 0x15d | PO08_MS300 / MS301 / MS301_FREE / TEST_PO08_MS300 | `MGJump`, 0 / 1 / 2 / 2 |
//! | al14 | 0xe2 / 0x16f | AL14_MS202 / AL14_MS202_FREE | `MG_ALEscape`, 0 |
//! | eh22 | 0x10f / 0x136 | EH22_MS111 / TEST_EH22_MS111 | `MG_EHSidecar`, 0 |
//! | tr02 | 0x32..0x34 | TR02_MS102A / B / FREE | the Light Cycle (FUN_14040c4e0, not a `Ti::MiniGame`) |
//! | wm00 | 0xc | WORLDMAP | the world map (FUN_14038cf20, not a `Ti::MiniGame`) |
//!
//! The start argument follows the mission: 0 for the `MS?00` mission, 1 for
//! the story `MS?01` and 2 for the `_FREE` replay.
pub mod agrabah;
pub mod course;
pub mod pooh;
pub mod sidecar;
/// The games FUN_1403fc530 can start.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Game {
    /// `Ti::MGOarashi` (vtable 0x140601610), 100 Acre Wood po06, `po_06.bar`.
    Oarashi,
    /// `Ti::MGHachimitsu` (vtable 0x140601708), po07, `po_07.bar`.
    Hachimitsu,
    /// `Ti::MGJump` (vtable 0x140601850), po08, `po_08.bar`.
    Jump,
    /// `Ti::MG_ALEscape` (vtable 0x140601968), Agrabah al14, `al_14.bar`.
    AlEscape,
    /// `Ti::MG_EHSidecar` (vtable 0x140603f78), eh22, `eh_22.bar`.
    EhSidecar,
    /// Space Paranoids' Light Cycle (FUN_14040c4e0); not a `Ti::MiniGame`.
    LightCycle,
    /// The world map's mission (FUN_14038cf20); not a `Ti::MiniGame`.
    WorldMap,
}

impl Game {
    /// The name the constructor passes to FUN_1405497d0, when the game is a
    /// `Ti::MiniGame`: `po_06` (FUN_1405423a0), `po_07` (FUN_140543f70),
    /// `po_08` (FUN_140546e60), `al_14` (FUN_140548510), `eh_22`
    /// (FUN_140553b80).
    pub fn data_name(self) -> Option<&'static str> {
        match self {
            Self::Oarashi => Some("po_06"),
            Self::Hachimitsu => Some("po_07"),
            Self::Jump => Some("po_08"),
            Self::AlEscape => Some("al_14"),
            Self::EhSidecar => Some("eh_22"),
            Self::LightCycle | Self::WorldMap => None,
        }
    }

    /// The installed path of the game's data (`minigame/%s.bar`).
    pub fn data_path(self) -> Option<String> {
        self.data_name().map(|n| format!("minigame/{n}.bar"))
    }

    /// The kind each constructor hands FUN_140549390 (`+0x4c`, read back by
    /// FUN_140549a70, which answers 6 when no minigame runs).
    pub fn kind(self) -> Option<u32> {
        match self {
            Self::Oarashi => Some(0),
            Self::Hachimitsu => Some(1),
            Self::Jump => Some(2),
            Self::AlEscape => Some(4),
            Self::EhSidecar => Some(5),
            Self::LightCycle | Self::WorldMap => None,
        }
    }

    /// The size of the slot table FUN_140552170 makes for the game
    /// (FUN_140549390's fourth argument; 0x40-byte records at
    /// `DAT_142b599c0`, count `DAT_140789610`): 0x800 for po_06 and po_07,
    /// 0xa0 for po_08. The escape and the ride pass none.
    pub fn slots(self) -> usize {
        match self {
            Self::Oarashi | Self::Hachimitsu => 0x800,
            Self::Jump => 0xa0,
            _ => 0,
        }
    }
}

/// What FUN_1403fc530 starts for a mission.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Start {
    pub game: Game,
    /// The start routine's first argument (0 `MS?00`, 1 story, 2 replay).
    pub variant: u8,
}

/// FUN_1403fc530: the game the area load starts for a mission number.
pub fn start_for_mission(mission: u32) -> Option<Start> {
    let (game, variant) = match mission {
        // FUN_1405433f0 (MGOarashi), FUN_140545880 (MGHachimitsu),
        // FUN_140547bd0 (MGJump).
        3 => (Game::Oarashi, 1),
        4 => (Game::Hachimitsu, 1),
        5 => (Game::Jump, 1),
        0x3a => (Game::Oarashi, 0),
        0x3b => (Game::Hachimitsu, 0),
        0x3c => (Game::Jump, 0),
        0xff => (Game::Oarashi, 2),
        0x100 => (Game::Hachimitsu, 2),
        0x101 | 0x15d => (Game::Jump, 2),
        // FUN_140548e60(0).
        0xe2 | 0x16f => (Game::AlEscape, 0),
        // FUN_140554690(0).
        0x10f | 0x136 => (Game::EhSidecar, 0),
        // FUN_14040c4e0.
        0x32..=0x34 => (Game::LightCycle, 0),
        // FUN_14038cf20.
        0xc => (Game::WorldMap, 0),
        _ => return None,
    };
    Some(Start { game, variant })
}

/// The state FUN_140549390 gives every minigame.
#[derive(Clone, Debug, PartialEq)]
pub struct Base {
    pub game: Game,
    /// `+0x4c`.
    pub kind: u32,
    /// `+0x50`: the start routine's first argument.
    pub variant: u8,
    /// `+0x54`: set at the end of the game's constructor, cleared by the
    /// destructor. FUN_140549640 answers it.
    pub running: bool,
    /// `+0x8`: set by the base's camera task FUN_140549240 once the game is
    /// running; the games read it as their "the field has drawn a frame"
    /// latch.
    pub ticked: bool,
    /// The slot table FUN_140552170 makes (`DAT_142b599c0`).
    pub slots: usize,
}

impl Base {
    /// FUN_140549390 plus the end of the game's constructor (`+0x54 = 1`).
    pub fn new(start: Start) -> Option<Self> {
        let kind = start.game.kind()?;
        Some(Self {
            game: start.game,
            kind,
            variant: start.variant,
            running: true,
            ticked: false,
            slots: start.game.slots(),
        })
    }

    /// FUN_140549240, the base's task at priority 0x753a: copies the
    /// camera into the game's view box, then latches `+8` while running.
    pub fn camera_task(&mut self) {
        if self.running {
            self.ticked = true;
        }
    }
}

/// The BAR entries of a minigame's data file: every one is type 0x2a and
/// named after the file (`al_1`, `po_0`, ...); po_08 also carries a type-10
/// image page.
pub fn data_entries(bytes: &[u8]) -> std::io::Result<Vec<(u16, &[u8])>> {
    let table = data::bar::read_bar(bytes)?;
    let mut out = Vec::with_capacity(table.entries.len());
    for e in &table.entries {
        let start = usize::try_from(e.offset).map_err(|_| std::io::ErrorKind::InvalidData)?;
        let data = bytes
            .get(start..start + e.size as usize)
            .ok_or(std::io::ErrorKind::UnexpectedEof)?;
        out.push((e.entry_type, data));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starter_matches_the_exe_switch() {
        assert_eq!(
            start_for_mission(0x3a),
            Some(Start {
                game: Game::Oarashi,
                variant: 0
            })
        );
        assert_eq!(start_for_mission(4).map(|s| s.variant), Some(1));
        assert_eq!(start_for_mission(0x101).map(|s| s.game), Some(Game::Jump));
        assert_eq!(start_for_mission(0x15d).map(|s| s.variant), Some(2));
        assert_eq!(
            start_for_mission(0x16f).map(|s| s.game),
            Some(Game::AlEscape)
        );
        assert_eq!(
            start_for_mission(0x136).map(|s| s.game),
            Some(Game::EhSidecar)
        );
        assert_eq!(
            start_for_mission(0x33).map(|s| s.game),
            Some(Game::LightCycle)
        );
        assert_eq!(start_for_mission(0x110), None);
        assert_eq!(start_for_mission(0), None);
    }

    #[test]
    fn kinds_and_paths() {
        assert_eq!(Game::AlEscape.kind(), Some(4));
        assert_eq!(Game::EhSidecar.kind(), Some(5));
        assert_eq!(
            Game::Jump.data_path().as_deref(),
            Some("minigame/po_08.bar")
        );
        assert_eq!(Game::LightCycle.data_path(), None);
        let base = Base::new(start_for_mission(0xe2).unwrap()).unwrap();
        assert!(base.running && !base.ticked && base.slots == 0);
    }
}
