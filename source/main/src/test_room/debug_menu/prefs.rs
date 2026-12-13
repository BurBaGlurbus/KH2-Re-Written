//! The debug menu's own settings, kept between runs in the data folder
//! (`debug_menu.json` beside the launcher's settings): whether the menu
//! pauses the game, the window's look and place, and the Quick page's
//! pinned rows. An unattended run never reads or writes them (its pages
//! must look the same on every machine).
use super::window::DEFAULT_RECT;
use serde_json::{Value, json};
use std::path::PathBuf;

/// What the Quick page holds on a first run: the rows people reach for.
pub const DEFAULT_PINS: [&str; 14] = [
    "Restore",
    "ToggleInvincible",
    "Setting(OneHit)",
    "ToggleInfiniteMp",
    "Setting(DriveAnyTime)",
    "DefeatAll",
    "SpawnAgain",
    "ClearActors",
    "LevelUp",
    "GameSpeed",
    "FreezeTime",
    "ToggleFreeCamera",
    "ReloadRoom",
    "UnlockAll",
];

/// Window opacity and text size steps, in percent.
pub const OPACITIES: [u8; 6] = [50, 60, 70, 80, 90, 100];
pub const SCALES: [u8; 7] = [70, 80, 90, 100, 115, 130, 150];

#[derive(Clone, Debug, PartialEq)]
pub struct Prefs {
    /// The field stands still while the menu is open.
    pub pause_game: bool,
    pub opacity: u8,
    /// Text and row size, in percent.
    pub scale: u8,
    /// The window opens where it was left, at its size.
    pub remember: bool,
    /// The window's place (HUD layout units) and whether it fills the
    /// screen.
    pub rect: [f32; 4],
    pub maximized: bool,
    /// The menu opens on the page it was closed on (otherwise Quick).
    pub open_last: bool,
    pub sounds: bool,
    /// The Quick page's rows, in order: each row's action, as `Action`'s
    /// debug text (`Action::from_key` reads it back).
    pub pins: Vec<String>,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            pause_game: false,
            opacity: 90,
            scale: 100,
            remember: true,
            rect: DEFAULT_RECT,
            maximized: false,
            open_last: false,
            sounds: true,
            pins: DEFAULT_PINS.iter().map(|s| (*s).to_owned()).collect(),
        }
    }
}

fn path() -> PathBuf {
    crate::launcher::data_dir().join("debug_menu.json")
}

impl Prefs {
    /// The saved settings, or the defaults (a value missing or out of
    /// range keeps its default).
    pub fn load() -> Self {
        let mut p = Self::default();
        let Ok(text) = std::fs::read_to_string(path()) else {
            return p;
        };
        let Ok(v) = serde_json::from_str::<Value>(&text) else {
            return p;
        };
        let flag = |k: &str, d: bool| v.get(k).and_then(Value::as_bool).unwrap_or(d);
        let step = |k: &str, steps: &[u8], d: u8| {
            v.get(k)
                .and_then(Value::as_u64)
                .and_then(|n| u8::try_from(n).ok())
                .filter(|n| steps.contains(n))
                .unwrap_or(d)
        };
        p.pause_game = flag("pause_game", p.pause_game);
        p.opacity = step("opacity", &OPACITIES, p.opacity);
        p.scale = step("scale", &SCALES, p.scale);
        p.remember = flag("remember", p.remember);
        p.maximized = flag("maximized", false) && p.remember;
        p.open_last = flag("open_last", p.open_last);
        p.sounds = flag("sounds", p.sounds);
        if p.remember
            && let Some(r) = v.get("rect").and_then(Value::as_array)
            && r.len() == 4
        {
            let r: Vec<f32> = r
                .iter()
                .filter_map(Value::as_f64)
                .map(|f| f as f32)
                .collect();
            if r.len() == 4 && r.iter().all(|f| f.is_finite()) {
                p.rect = super::window::clamp_rect([r[0], r[1], r[2], r[3]]);
            }
        }
        if let Some(pins) = v.get("pins").and_then(Value::as_array) {
            p.pins = pins
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect();
        }
        p
    }

    /// Writes the settings; a failure is only logged (the menu still works).
    pub fn save(&self) {
        let v = json!({
            "pause_game": self.pause_game,
            "opacity": self.opacity,
            "scale": self.scale,
            "remember": self.remember,
            "rect": self.rect,
            "maximized": self.maximized,
            "open_last": self.open_last,
            "sounds": self.sounds,
            "pins": self.pins,
        });
        let path = path();
        let written = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| {
                std::fs::write(&path, serde_json::to_string_pretty(&v).unwrap_or_default())
            });
        if let Err(e) = written {
            eprintln!("Debug menu: settings not saved to {}: {e}", path.display());
        }
    }

    /// The step after `now` in `steps`, `by` places along, held at the ends.
    pub fn stepped(steps: &[u8], now: u8, by: i32) -> u8 {
        let at = steps.iter().position(|&s| s >= now).unwrap_or(0) as i32;
        steps[(at + by.signum()).clamp(0, steps.len() as i32 - 1) as usize]
    }
}
