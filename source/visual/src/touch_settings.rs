//! The phone's own settings [rewrite option, burba's request; T724]: the
//! touch controls' mode, layout, size and opacity, and the touch camera's
//! speeds and inversion. They exist only where touch controls do (Android,
//! or the desktop with `KH2RW_TOUCH_PREVIEW=1`), so the launcher and the
//! camp's Settings screen show their rows only there. One copy lives here
//! for the whole process; the launcher saves it in `launcher.json`.
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// Touch controls exist here: on Android, or previewed on the desktop.
pub fn available() -> bool {
    cfg!(target_os = "android") || crate::env::is_set("KH2RW_TOUCH_PREVIEW")
}

/// The "Touch controls" setting.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TouchMode {
    /// Shown until a pad or keyboard is used; a touch brings them back.
    #[default]
    Auto,
    On,
    Off,
}

impl TouchMode {
    pub const ALL: [TouchMode; 3] = [TouchMode::Auto, TouchMode::On, TouchMode::Off];

    pub fn next(self) -> Self {
        match self {
            Self::Auto => Self::On,
            Self::On => Self::Off,
            Self::Off => Self::Auto,
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            Self::Auto => "AUTO",
            Self::On => "ON",
            Self::Off => "OFF",
        }
    }

    pub fn detail(self) -> &'static str {
        match self {
            Self::Auto => {
                "Shown until a controller or keyboard is used; touch the screen to bring them back"
            }
            Self::On => "Always shown in the game",
            Self::Off => "Hidden; use a controller or keyboard",
        }
    }
}

/// Which on-screen buttons are shown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Layout {
    /// A big stick, Attack, Jump, Action, Guard, Lock, Magic and Menu.
    #[default]
    Easy,
    /// The whole pad: D-pad, face buttons, L1/L2/R1/R2, Select and Start.
    Emulator,
}

/// How the right side of the screen turns the camera.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CameraTouch {
    /// As fast as the finger moves.
    #[default]
    Drag,
    /// A floating right stick: held off centre, it keeps turning.
    Stick,
}

/// Button size steps, percent.
pub const SIZES: [u8; 9] = [60, 70, 80, 90, 100, 110, 120, 135, 150];
/// Button opacity steps, percent.
pub const OPACITIES: [u8; 9] = [20, 30, 40, 50, 60, 70, 80, 90, 100];
/// Camera speed steps, percent.
pub const SPEEDS: [u16; 12] = [25, 50, 75, 100, 125, 150, 175, 200, 250, 300, 400, 500];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TouchSettings {
    pub layout: Layout,
    /// Index into `SIZES`.
    pub size: u8,
    /// Index into `OPACITIES`.
    pub opacity: u8,
    pub camera: CameraTouch,
    /// Indexes into `SPEEDS`: the drag's turn and height speeds, and the
    /// stick's (touch Stick, and a controller's right stick on a phone).
    pub drag_x: u8,
    pub drag_y: u8,
    pub stick: u8,
    pub invert_x: bool,
    pub invert_y: bool,
}

const DEFAULT_SIZE: u8 = 4;
const DEFAULT_OPACITY: u8 = 4;
const DEFAULT_SPEED: u8 = 3;

impl Default for TouchSettings {
    fn default() -> Self {
        Self {
            layout: Layout::Easy,
            size: DEFAULT_SIZE,
            opacity: DEFAULT_OPACITY,
            camera: CameraTouch::Drag,
            drag_x: DEFAULT_SPEED,
            drag_y: DEFAULT_SPEED,
            stick: DEFAULT_SPEED,
            invert_x: false,
            invert_y: false,
        }
    }
}

impl TouchSettings {
    /// Out-of-range indexes (a hand-edited file) back to the nearest step.
    pub fn clamped(mut self) -> Self {
        self.size = self.size.min(SIZES.len() as u8 - 1);
        self.opacity = self.opacity.min(OPACITIES.len() as u8 - 1);
        for s in [&mut self.drag_x, &mut self.drag_y, &mut self.stick] {
            *s = (*s).min(SPEEDS.len() as u8 - 1);
        }
        self
    }

    /// The buttons' scale (1 = the standard size).
    pub fn scale(&self) -> f32 {
        f32::from(SIZES[usize::from(self.size)]) / 100.
    }

    /// The buttons' opacity, 0..1.
    pub fn alpha(&self) -> f32 {
        f32::from(OPACITIES[usize::from(self.opacity)]) / 100.
    }

    fn speed(i: u8) -> f32 {
        f32::from(SPEEDS[usize::from(i).min(SPEEDS.len() - 1)]) / 100.
    }

    /// The drag's multipliers, signed by the inversion (x right, y down).
    pub fn drag_gain(&self) -> (f32, f32) {
        (
            Self::speed(self.drag_x) * if self.invert_x { -1. } else { 1. },
            Self::speed(self.drag_y) * if self.invert_y { -1. } else { 1. },
        )
    }

    /// The stick's multiplier and the inversion's signs (x, y).
    pub fn stick_gain(&self) -> (f32, f32, f32) {
        (
            Self::speed(self.stick),
            if self.invert_x { -1. } else { 1. },
            if self.invert_y { -1. } else { 1. },
        )
    }
}

static MODE: Mutex<TouchMode> = Mutex::new(TouchMode::Auto);
static CURRENT: Mutex<Option<TouchSettings>> = Mutex::new(None);
/// Changed from the camp's Settings screen, not yet saved.
static UNSAVED: AtomicBool = AtomicBool::new(false);

pub fn mode() -> TouchMode {
    *MODE.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn set_mode(mode: TouchMode) {
    *MODE.lock().unwrap_or_else(|e| e.into_inner()) = mode;
}

/// The settings now. Before the launcher sets them (a part started on its
/// own), the defaults, with `KH2RW_TOUCH_LAYOUT=emulator` for the desktop
/// preview of the other layout.
pub fn current() -> TouchSettings {
    CURRENT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .unwrap_or_else(|| TouchSettings {
            layout: if crate::env::var("KH2RW_TOUCH_LAYOUT") == Some("emulator") {
                Layout::Emulator
            } else {
                Layout::Easy
            },
            ..TouchSettings::default()
        })
}

pub fn set(settings: TouchSettings) {
    *CURRENT.lock().unwrap_or_else(|e| e.into_inner()) = Some(settings.clamped());
}

/// True once after a change from the camp's Settings screen.
pub fn take_unsaved() -> bool {
    UNSAVED.swap(false, Ordering::Relaxed)
}

/// The camp Settings screen's touch rows: label, choices, chosen, help.
pub fn rows() -> Vec<(&'static str, Vec<String>, usize, &'static str)> {
    let s = current();
    let pct = |v: &[u8], i: u8| -> (Vec<String>, usize) {
        (v.iter().map(|n| format!("{n}%")).collect(), usize::from(i))
    };
    let speed = |i: u8| -> (Vec<String>, usize) {
        (
            SPEEDS.iter().map(|n| format!("{n}%")).collect(),
            usize::from(i),
        )
    };
    let on_off = |on: bool| (vec!["Off".to_string(), "On".to_string()], usize::from(on));
    let mut out = Vec::new();
    let mut row = |label, (choices, selected): (Vec<String>, usize), help| {
        out.push((label, choices, selected, help));
    };
    row(
        "Touch Controls",
        (
            vec!["Auto".into(), "On".into(), "Off".into()],
            TouchMode::ALL
                .iter()
                .position(|m| *m == mode())
                .unwrap_or(0),
        ),
        "Auto hides them while a controller is used.",
    );
    row(
        "Touch Layout",
        (
            vec!["Easy".into(), "Emulator".into()],
            usize::from(s.layout == Layout::Emulator),
        ),
        "Easy: a few big buttons. Emulator: the whole pad.",
    );
    row(
        "Button Size",
        pct(&SIZES, s.size),
        "The size of the on-screen buttons.",
    );
    row(
        "Button Opacity",
        pct(&OPACITIES, s.opacity),
        "How solid the on-screen buttons look.",
    );
    row(
        "Touch Camera",
        (
            vec!["Drag".into(), "Stick".into()],
            usize::from(s.camera == CameraTouch::Stick),
        ),
        "Drag the right side, or hold it like a stick.",
    );
    row(
        "Drag Speed",
        speed(s.drag_x),
        "How fast a drag turns the camera.",
    );
    row(
        "Drag Vertical Speed",
        speed(s.drag_y),
        "How fast a drag raises or lowers the camera.",
    );
    row(
        "Stick Camera Speed",
        speed(s.stick),
        "The touch stick's and a controller's camera speed.",
    );
    row(
        "Invert Camera X",
        on_off(s.invert_x),
        "Turn the camera the other way.",
    );
    row(
        "Invert Camera Y",
        on_off(s.invert_y),
        "Raise and lower the camera the other way.",
    );
    out
}

/// Left (`forward` false) or Right on touch row `row`; numbers stop at
/// their ends, choices wrap. Marks the change for saving.
pub fn step(row: usize, forward: bool) {
    let mut s = current();
    let bump = |v: u8, n: usize| {
        if forward {
            (v + 1).min(n as u8 - 1)
        } else {
            v.saturating_sub(1)
        }
    };
    match row {
        0 => {
            let m = mode();
            let i = TouchMode::ALL.iter().position(|x| *x == m).unwrap_or(0);
            let n = TouchMode::ALL.len();
            let i = if forward {
                (i + 1) % n
            } else {
                (i + n - 1) % n
            };
            set_mode(TouchMode::ALL[i]);
        }
        1 => {
            s.layout = match s.layout {
                Layout::Easy => Layout::Emulator,
                Layout::Emulator => Layout::Easy,
            }
        }
        2 => s.size = bump(s.size, SIZES.len()),
        3 => s.opacity = bump(s.opacity, OPACITIES.len()),
        4 => {
            s.camera = match s.camera {
                CameraTouch::Drag => CameraTouch::Stick,
                CameraTouch::Stick => CameraTouch::Drag,
            }
        }
        5 => s.drag_x = bump(s.drag_x, SPEEDS.len()),
        6 => s.drag_y = bump(s.drag_y, SPEEDS.len()),
        7 => s.stick = bump(s.stick, SPEEDS.len()),
        8 => s.invert_x = !s.invert_x,
        9 => s.invert_y = !s.invert_y,
        _ => return,
    }
    set(s);
    UNSAVED.store(true, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A settings file from before these options still reads (every field
    /// defaults), and a saved one comes back the same.
    #[test]
    fn old_files_read_and_new_ones_round_trip() {
        let old: TouchSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(old, TouchSettings::default());
        let s = TouchSettings {
            layout: Layout::Emulator,
            size: 7,
            camera: CameraTouch::Stick,
            invert_y: true,
            ..TouchSettings::default()
        };
        let back: TouchSettings =
            serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);
        assert_eq!(TouchSettings::default().scale(), 1.);
        assert_eq!(TouchSettings::default().drag_gain(), (1., 1.));
        let big = TouchSettings {
            size: 200,
            ..TouchSettings::default()
        };
        assert_eq!(big.clamped().size as usize, SIZES.len() - 1);
    }
}
