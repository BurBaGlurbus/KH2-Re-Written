//! 100 Acre Wood minigames (issue #172): A Blustery Rescue (`Ti::MGOarashi`),
//! Hunny Slider (`Ti::MGHachimitsu`) and Balloon Bounce (`Ti::MGJump`).
//!
//! Translated from the KH2FM Steam executable: the mission-level rules (timers,
//! counters, the mission scripts' clear and fail, scoring and the save record). The
//! games' own objects (Pooh, Piglet, the pods, the gophers, the balloons) and the
//! `ACTION_PO_*` bodies are not translated yet.
//!
//! Layers: [`formats`] reads the minigame BAR entries and the mission record,
//! [`mission`] is the mission timer / counters / signal script and the save record rule,
//! [`games`] holds one state machine per minigame.

pub mod formats;
pub mod games;
pub mod mission;
pub mod objects;

/// The three minigames the starter routes to an MG class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Game {
    /// `Ti::MGOarashi`, po_06, journal "A Blustery Rescue".
    BlusteryRescue,
    /// `Ti::MGHachimitsu`, po_07, journal "Hunny Slider".
    HunnySlider,
    /// `Ti::MGJump`, po_08, journal "Balloon Bounce".
    BalloonBounce,
}

/// The start routine's first argument (MGOarashi +0x70, MGHachimitsu +0x9c, MGJump +0x98).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// 0: the `MS?00` mission (keys 0x3a/0x3b/0x3c); its BAR is not installed.
    First,
    /// 1: the story mission `MS?01` (keys 3/4/5).
    Story,
    /// 2: the `_FREE` replay (keys 0xff/0x100/0x101/0x15d); the only mode that scores
    /// Hunny Slider and Balloon Bounce and the only one that writes the record.
    Free,
}

impl Mode {
    pub fn arg(self) -> u32 {
        match self {
            Mode::First => 0,
            Mode::Story => 1,
            Mode::Free => 2,
        }
    }
}

impl Game {
    /// MiniGame base +0x4c (FUN_140549390's second argument).
    pub fn kind(self) -> u32 {
        match self {
            Game::BlusteryRescue => 0,
            Game::HunnySlider => 1,
            Game::BalloonBounce => 2,
        }
    }

    /// The BAR the ctor opens (`minigame/<name>.bar`, FUN_1405497d0).
    pub fn data_name(self) -> &'static str {
        match self {
            Game::BlusteryRescue => "po_06",
            Game::HunnySlider => "po_07",
            Game::BalloonBounce => "po_08",
        }
    }

    /// The minigame record the FREE mission script passes to `score_get`.
    pub fn record(self) -> u16 {
        match self {
            Game::BlusteryRescue => 17,
            Game::HunnySlider => 18,
            Game::BalloonBounce => 19,
        }
    }

    /// The type-42 entry index of the MGIF list the ctor takes for `mode`
    /// (FUN_1405423a0 `arg+2`, FUN_140543f70 `arg+3`, FUN_140546e60 `1+2*arg`).
    pub fn mgif_entry(self, mode: Mode) -> u32 {
        let a = mode.arg();
        match self {
            Game::BlusteryRescue => a + 2,
            Game::HunnySlider => a + 3,
            Game::BalloonBounce => 1 + 2 * a,
        }
    }

    /// Balloon Bounce's MSQ2 entry (`2+2*arg`); the others have none.
    pub fn msq2_entry(self, mode: Mode) -> Option<u32> {
        (self == Game::BalloonBounce).then(|| 2 + 2 * mode.arg())
    }
}

// FUN_1403fc530: the minigame starter (`crate::start_for_mission`) for the three
// 100 Acre Wood games. Every call passes 0 as the second argument (EDX cleared,
// 1403fc56f..1403fc5e4).
pub fn start_for_mission(mission: u32) -> Option<(Game, Mode)> {
    let start = crate::start_for_mission(mission)?;
    let game = match start.game {
        crate::Game::Oarashi => Game::BlusteryRescue,
        crate::Game::Hachimitsu => Game::HunnySlider,
        crate::Game::Jump => Game::BalloonBounce,
        _ => return None,
    };
    let mode = match start.variant {
        0 => Mode::First,
        1 => Mode::Story,
        _ => Mode::Free,
    };
    Some((game, mode))
}

/// Prize points by prize kind (FUN_140543730 / FUN_140545b40 / FUN_140547ce0).
pub const PRIZE_POINTS: [i32; 3] = [10, 5, 1];

/// What a step reports to the host.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A counter took a value (counter number, value).
    Counter {
        number: u8,
        value: i32,
    },
    /// A counter's warning switched (e.g. the FREE "new best" flash).
    CounterWarning {
        number: u8,
        on: bool,
    },
    /// A counter is hidden (FREE with no record yet: the best counter).
    CounterHidden(u8),
    /// The signal handed to the mission script (FUN_1403aabe0).
    Signal {
        signal: i32,
        arg: i32,
    },
    MissionComplete,
    MissionFailed,
    /// The save record was rewritten (save + 0x3db4 + 8 * record).
    RecordWritten {
        record: u16,
        state: u8,
        value: u32,
    },
    /// The combo counter moved (Balloon Bounce, FUN_1405472a0 / FUN_140548010).
    Combo(i32),
    /// Hunny Slider moved to MPOP record `index`.
    Course(usize),
    /// A Hunny Slider segment fired on crossing its start.
    Segment {
        kind: u8,
        arg: u8,
        frames: i32,
    },
    /// Balloon Bounce launched Pooh.
    Launch(games::Launch),
    /// The pickup bonus motion of object 0x65e (Hunny Slider, all pods taken).
    AllPodsMotion(u8),
}
