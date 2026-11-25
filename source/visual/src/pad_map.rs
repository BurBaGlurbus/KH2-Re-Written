//! Button Calibration's maps (CPadCalibration): for a pad by its name, the
//! physical button or stick direction behind each PADDATA element the
//! player named, used in place of the standard mapping when that pad is
//! read (the exe keeps one such map per generic pad and applies it as it
//! reads the device, FUN_140104d10 / FUN_140506610).
//!
//! PADDATA elements: 0..=15 the button bits (`controller::button`), 0x40 /
//! 0x41 the right stick's X -/+, 0x42 / 0x43 its Y -/+ (up / down), 0x44 /
//! 0x45 the left stick's X -/+, 0x46 / 0x47 its Y -/+.
use bevy::input::gamepad::{Gamepad, GamepadAxis, GamepadButton};
use serde::{Deserialize, Serialize};

/// A physical input: a button by its code, or one direction of an axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Raw {
    Button(u16),
    Axis(u8, bool),
}

/// One pad's map: its name and the element each raw input stands for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PadMap {
    pub name: String,
    pub inputs: Vec<(u8, Raw)>,
}

/// A pad button's code (a stable number for the settings file).
pub fn button_code(b: GamepadButton) -> u16 {
    use GamepadButton as B;
    match b {
        B::South => 0,
        B::East => 1,
        B::North => 2,
        B::West => 3,
        B::C => 4,
        B::Z => 5,
        B::LeftTrigger => 6,
        B::LeftTrigger2 => 7,
        B::RightTrigger => 8,
        B::RightTrigger2 => 9,
        B::Select => 10,
        B::Start => 11,
        B::Mode => 12,
        B::LeftThumb => 13,
        B::RightThumb => 14,
        B::DPadUp => 15,
        B::DPadDown => 16,
        B::DPadLeft => 17,
        B::DPadRight => 18,
        B::Other(n) => 0x100 + u16::from(n),
    }
}

fn code_button(code: u16) -> GamepadButton {
    use GamepadButton as B;
    match code {
        0 => B::South,
        1 => B::East,
        2 => B::North,
        3 => B::West,
        4 => B::C,
        5 => B::Z,
        6 => B::LeftTrigger,
        7 => B::LeftTrigger2,
        8 => B::RightTrigger,
        9 => B::RightTrigger2,
        10 => B::Select,
        11 => B::Start,
        12 => B::Mode,
        13 => B::LeftThumb,
        14 => B::RightThumb,
        15 => B::DPadUp,
        16 => B::DPadDown,
        17 => B::DPadLeft,
        18 => B::DPadRight,
        n => B::Other((n.saturating_sub(0x100)).min(255) as u8),
    }
}

const AXES: [GamepadAxis; 6] = [
    GamepadAxis::LeftStickX,
    GamepadAxis::LeftStickY,
    GamepadAxis::LeftZ,
    GamepadAxis::RightStickX,
    GamepadAxis::RightStickY,
    GamepadAxis::RightZ,
];

/// An axis counts as pressed past this deflection when it is named.
pub const AXIS_PRESS: f32 = 0.6;

/// How far a raw input is held (0..=1).
pub fn value(g: &Gamepad, raw: Raw) -> f32 {
    match raw {
        Raw::Button(code) => {
            let b = code_button(code);
            g.get(b)
                .unwrap_or(if g.pressed(b) { 1. } else { 0. })
                .max(if g.pressed(b) { 1. } else { 0. })
        }
        Raw::Axis(axis, positive) => {
            let v = AXES
                .get(usize::from(axis))
                .and_then(|&a| g.get(a))
                .unwrap_or(0.);
            if positive { v.max(0.) } else { (-v).max(0.) }
        }
    }
}

/// The raw input a calibration takes from this frame: a newly pressed
/// button, else an axis pushed past `AXIS_PRESS` that was not before
/// (`was` holds the axes as they stood last frame).
pub fn newly_pressed(g: &Gamepad, was: &mut [f32; 6]) -> Option<Raw> {
    let button = g
        .get_just_pressed()
        .next()
        .map(|&b| Raw::Button(button_code(b)));
    let mut axis = None;
    for (k, &a) in AXES.iter().enumerate() {
        let v = g.get(a).unwrap_or(0.);
        if axis.is_none() && v.abs() > AXIS_PRESS && was[k].abs() <= AXIS_PRESS {
            axis = Some(Raw::Axis(k as u8, v > 0.));
        }
        was[k] = v;
    }
    button.or(axis)
}

/// Whether anything on the pad is held (a button, or an axis past the
/// press point).
pub fn any_held(g: &Gamepad) -> bool {
    g.get_pressed().next().is_some()
        || AXES
            .iter()
            .any(|&a| g.get(a).unwrap_or(0.).abs() > AXIS_PRESS)
}

/// PADDATA from a map: the buttons it names, and the sticks from their
/// four directions each (Y grows down).
pub fn read(g: &Gamepad, map: &PadMap) -> (u16, [u8; 2], [u8; 2]) {
    let mut buttons = 0u16;
    let mut dir = [0f32; 8];
    for &(element, raw) in &map.inputs {
        let v = value(g, raw);
        match element {
            0..=15 if v > 0.5 => buttons |= 1 << element,
            0x40..=0x47 => {
                let d = usize::from(element - 0x40);
                dir[d] = dir[d].max(v);
            }
            _ => {}
        }
    }
    let byte = |neg: f32, pos: f32| ((pos - neg) * 127. + 128.).round().clamp(0., 255.) as u8;
    let right = [byte(dir[0], dir[1]), byte(dir[2], dir[3])];
    let left = [byte(dir[4], dir[5]), byte(dir[6], dir[7])];
    (buttons, left, right)
}

/// The maps the settings keep, for the device read (`input::read_devices`).
static MAPS: std::sync::Mutex<Vec<PadMap>> = std::sync::Mutex::new(Vec::new());

pub fn set_maps(maps: &[PadMap]) {
    if let Ok(mut m) = MAPS.lock()
        && *m != maps
    {
        *m = maps.to_vec();
    }
}

/// The map kept for a pad of this name.
pub fn map_for(name: &str) -> Option<PadMap> {
    MAPS.lock()
        .ok()
        .and_then(|m| m.iter().find(|p| p.name == name).cloned())
}
