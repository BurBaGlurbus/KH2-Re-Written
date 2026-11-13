//! The rebuild's own settings, shown as extra pages of the camp's Config
//! screen (Graphics, Sound, Other) after the exe's page. They are PC
//! conveniences, not the exe's options: the exe's Config rows stay on page 0
//! with their save bits. Every value applies while the menu is open.
use serde::{Deserialize, Serialize};

/// Page names; page 0 is the exe's Config.
pub const PAGES: [&str; 4] = ["Game", "Graphics", "Sound", "Other"];

/// Render scale steps, percent of the window's size.
pub const RENDER_SCALES: [u16; 6] = [50, 75, 100, 125, 150, 200];

/// Frame caps offered with V-Sync off (frames per second).
pub const FRAME_CAPS: [u16; 7] = [30, 60, 90, 120, 144, 165, 240];

/// The Custom cap's range and step on the Graphics page.
pub const CUSTOM_CAP_MIN: u16 = 30;
pub const CUSTOM_CAP_MAX: u16 = 500;
const CUSTOM_CAP_STEP: u16 = 5;

/// Text languages an install may hold (`msg/<code>/sys.bar`): code and the
/// name shown. The caller offers the ones the selected source has.
pub const LANGUAGES: [(&str, &str); 6] = [
    ("us", "English"),
    ("fr", "Francais"),
    ("gr", "Deutsch"),
    ("it", "Italiano"),
    ("sp", "Espanol"),
    ("jp", "Japanese"),
];

/// Display mode: a window, a borderless window over the monitor, or
/// exclusive fullscreen.
pub const DISPLAY_MODES: [&str; 3] = ["Window", "Borderless", "Fullscreen"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Index into `DISPLAY_MODES`.
    pub display: u8,
    pub vsync: bool,
    /// With V-Sync off: a `FRAME_CAPS` value, or 0 for no limit.
    pub frame_cap: u16,
    /// With V-Sync off: limit to `custom_cap` instead of `frame_cap`.
    pub custom_frame_cap: bool,
    /// `CUSTOM_CAP_MIN..=CUSTOM_CAP_MAX` frames per second.
    pub custom_cap: u16,
    /// Index into `RENDER_SCALES`.
    pub render_scale: u8,
    /// 4x multisampling on the 3D scene.
    pub anti_aliasing: bool,
    /// 1..=10, 5 unchanged.
    pub brightness: u8,
    /// Draw movement between the 60 Hz ticks (`smoothing`).
    pub motion_smoothing: bool,
    /// 0..=10.
    pub master_volume: u8,
    pub music_volume: u8,
    pub effects_volume: u8,
    /// Keep sound playing while the window is not focused.
    pub background_audio: bool,
    /// A `LANGUAGES` code.
    pub language: String,
    pub show_hud: bool,
    /// Mouse camera turn speed, 1..=10, 5 the PC version's.
    pub camera_speed: u8,
    /// Which frame rate default the file has seen: a file from before the
    /// original's pacing became the default moves to it once.
    #[serde(default)]
    pub pacing: u8,
    /// The Game Settings overlay (the PC version's own, issue #188), kept
    /// here rather than in the collection's config1525.dat: Display
    /// Brightness -50..=50 (record +0x0c).
    pub screen_brightness: i16,
    /// Colorblind filter 0 off, 1..=3 (+0x10) and its strength 1..=10
    /// (+0x12).
    pub vision_type: u8,
    pub vision_severity: u8,
    /// Button Icons: 0 Auto (+0x00), else Type 1..=3 (+0x1c).
    pub button_icons: u8,
    /// Keyboard Layout 0 QWERTY, 1 AZERTY, 2 QWERTZ (+0x20).
    pub keyboard_layout: u8,
    /// Key Configuration (+0x28..): None keeps the bindings the controls
    /// were read with.
    pub keys: Option<SavedKeys>,
}

/// A saved key table: the 21 slots (main, sub) and the camera codes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedKeys {
    pub slots: Vec<[u32; 2]>,
    pub camera: [u32; 4],
    /// The Gamepad page's Confirm (record +0x1e: Circle decides) and the
    /// Keyboard page's Mouse Sensitivity (+0x24, 0..=40); None keeps what
    /// the controls were read with.
    #[serde(default)]
    pub swap_confirm: Option<bool>,
    #[serde(default)]
    pub sensitivity: Option<u16>,
}

impl SavedKeys {
    pub fn of(b: &crate::input::Bindings) -> Self {
        Self {
            slots: b.slots.to_vec(),
            camera: b.camera,
            swap_confirm: Some(b.swap_confirm),
            sensitivity: Some(b.sensitivity),
        }
    }

    /// Writes the table into `b` (a short table leaves the rest).
    pub fn apply(&self, b: &mut crate::input::Bindings) {
        for (slot, saved) in b.slots.iter_mut().zip(&self.slots) {
            *slot = *saved;
        }
        b.camera = self.camera;
        if let Some(swap) = self.swap_confirm {
            b.swap_confirm = swap;
        }
        if let Some(n) = self.sensitivity {
            b.sensitivity = n.min(40);
        }
    }
}

/// The current pacing.
const PACING: u8 = 1;
/// The default frame cap, as the original: one tick per frame.
const DEFAULT_FRAME_CAP: u16 = 60;

impl Default for Settings {
    fn default() -> Self {
        Self {
            display: 0,
            vsync: false,
            frame_cap: DEFAULT_FRAME_CAP,
            custom_frame_cap: false,
            custom_cap: 200,
            render_scale: 2,
            anti_aliasing: false,
            brightness: 5,
            motion_smoothing: true,
            master_volume: 10,
            music_volume: 10,
            effects_volume: 10,
            background_audio: true,
            language: "us".into(),
            show_hud: true,
            camera_speed: 5,
            pacing: PACING,
            screen_brightness: 0,
            vision_type: 0,
            vision_severity: 1,
            button_icons: 0,
            keyboard_layout: 0,
            keys: None,
        }
    }
}

/// One settings row as shown: label, choice labels, the chosen one, help.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub label: &'static str,
    pub choices: Vec<String>,
    pub selected: usize,
    pub help: &'static str,
}

fn on_off(on: bool) -> (Vec<String>, usize) {
    (vec!["On".into(), "Off".into()], usize::from(!on))
}

fn numbers(range: std::ops::RangeInclusive<u8>, value: u8) -> (Vec<String>, usize) {
    let start = *range.start();
    (
        range.map(|n| n.to_string()).collect(),
        value.saturating_sub(start) as usize,
    )
}

impl Settings {
    /// Reads `path`; a missing or unreadable file gives the defaults.
    pub fn load(path: &std::path::Path) -> Self {
        std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice::<Settings>(&b).ok())
            .map(Settings::clamped)
            .unwrap_or_default()
    }

    /// Whether `path` holds settings that read (a missing or broken file
    /// does not).
    pub fn reads(path: &std::path::Path) -> bool {
        std::fs::read(path)
            .ok()
            .is_some_and(|b| serde_json::from_slice::<Settings>(&b).is_ok())
    }

    pub fn save(&self, path: &std::path::Path) -> std::io::Result<()> {
        let json = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(path, json)
    }

    fn clamped(mut self) -> Self {
        if self.pacing < PACING {
            self.vsync = false;
            self.frame_cap = DEFAULT_FRAME_CAP;
            self.custom_frame_cap = false;
            self.pacing = PACING;
        }
        self.display = self.display.min(DISPLAY_MODES.len() as u8 - 1);
        if !FRAME_CAPS.contains(&self.frame_cap) {
            self.frame_cap = 0;
        }
        self.custom_cap = self.custom_cap.clamp(CUSTOM_CAP_MIN, CUSTOM_CAP_MAX);
        self.render_scale = self.render_scale.min(RENDER_SCALES.len() as u8 - 1);
        self.brightness = self.brightness.clamp(1, 10);
        self.master_volume = self.master_volume.min(10);
        self.music_volume = self.music_volume.min(10);
        self.effects_volume = self.effects_volume.min(10);
        self.camera_speed = self.camera_speed.clamp(1, 10);
        self.screen_brightness = self.screen_brightness.clamp(-50, 50);
        self.vision_type = self.vision_type.min(3);
        self.vision_severity = self.vision_severity.clamp(1, 10);
        self.button_icons = self.button_icons.min(3);
        self.keyboard_layout = self.keyboard_layout.min(2);
        self
    }

    /// The final copy's brightness and colour filter.
    pub fn screen_filter(&self) -> crate::screen_filter::ScreenFilter {
        crate::screen_filter::ScreenFilter {
            brightness: self.screen_brightness,
            vision: self.vision_type,
            severity: self.vision_severity,
        }
    }

    /// The rows of page `page` (1..PAGES.len()); `languages` are the codes
    /// the install has.
    pub fn rows(&self, page: usize, languages: &[String]) -> Vec<Row> {
        let row = |label, (choices, selected), help| Row {
            label,
            choices,
            selected,
            help,
        };
        match page {
            1 => vec![
                row(
                    "Display",
                    (
                        DISPLAY_MODES.iter().map(|s| s.to_string()).collect(),
                        self.display as usize,
                    ),
                    "Play in a window or fill the screen.",
                ),
                row(
                    "Frame Rate",
                    (frame_rate_choices(), self.frame_rate_choice()),
                    "V-Sync, no limit, or a frame cap without V-Sync.",
                ),
                row(
                    "Custom Limit",
                    (
                        (CUSTOM_CAP_MIN..=CUSTOM_CAP_MAX)
                            .step_by(CUSTOM_CAP_STEP as usize)
                            .map(|n| format!("{n} FPS"))
                            .collect(),
                        ((self.custom_cap - CUSTOM_CAP_MIN) / CUSTOM_CAP_STEP) as usize,
                    ),
                    "The frame cap that Frame Rate Custom uses.",
                ),
                row(
                    "Resolution",
                    (
                        RENDER_SCALES.iter().map(|s| format!("{s}%")).collect(),
                        self.render_scale as usize,
                    ),
                    "The 3D scene's size against the window.",
                ),
                row(
                    "Anti-Aliasing",
                    on_off(self.anti_aliasing),
                    "Smooth the jagged edges of 3D models.",
                ),
                row(
                    "Brightness",
                    numbers(1..=10, self.brightness),
                    "Make the 3D scene darker or brighter.",
                ),
                row(
                    "Motion Smoothing",
                    on_off(self.motion_smoothing),
                    "Draw movement between game ticks above 60 FPS.",
                ),
            ],
            2 => vec![
                row(
                    "Master Volume",
                    numbers(0..=10, self.master_volume),
                    "The volume of all sound.",
                ),
                row(
                    "Music Volume",
                    numbers(0..=10, self.music_volume),
                    "The volume of the music.",
                ),
                row(
                    "Effects Volume",
                    numbers(0..=10, self.effects_volume),
                    "The volume of sound effects.",
                ),
                row(
                    "Background Sound",
                    on_off(self.background_audio),
                    "Keep sound on while the window is inactive.",
                ),
            ],
            3 => vec![
                row(
                    "Text Language",
                    (
                        languages.iter().map(|c| language_name(c)).collect(),
                        languages
                            .iter()
                            .position(|c| *c == self.language)
                            .unwrap_or(0),
                    ),
                    "The language of the menus and commands.",
                ),
                row(
                    "HUD",
                    (
                        vec!["Show".into(), "Hide".into()],
                        usize::from(!self.show_hud),
                    ),
                    "Show the gauges and command menu in the field.",
                ),
                row(
                    "Camera Speed",
                    numbers(1..=10, self.camera_speed),
                    "How fast the mouse turns the camera.",
                ),
            ],
            _ => Vec::new(),
        }
    }

    /// Left (`forward` false) or Right on row `row` of page `page`; wraps
    /// like the exe's Config choices.
    pub fn step(&mut self, page: usize, row: usize, forward: bool, languages: &[String]) {
        let cycle = |v: usize, n: usize| {
            if forward {
                (v + 1) % n
            } else {
                (v + n - 1) % n
            }
        };
        // Numbers stop at their ends instead of wrapping.
        let bump = |v: u8, lo: u8, hi: u8| {
            if forward {
                v.saturating_add(1).min(hi)
            } else {
                v.saturating_sub(1).max(lo)
            }
        };
        match (page, row) {
            (1, 0) => self.display = cycle(self.display as usize, DISPLAY_MODES.len()) as u8,
            (1, 1) => {
                let n = frame_rate_choices().len();
                self.set_frame_rate_choice(cycle(self.frame_rate_choice(), n));
            }
            (1, 2) => {
                // Snapped to the step, so a hand-edited value lines up.
                let at = (self.custom_cap - CUSTOM_CAP_MIN) / CUSTOM_CAP_STEP;
                let last = (CUSTOM_CAP_MAX - CUSTOM_CAP_MIN) / CUSTOM_CAP_STEP;
                let at = if forward {
                    (at + 1).min(last)
                } else {
                    at.saturating_sub(1)
                };
                self.custom_cap = CUSTOM_CAP_MIN + at * CUSTOM_CAP_STEP;
            }
            (1, 3) => self.render_scale = bump(self.render_scale, 0, RENDER_SCALES.len() as u8 - 1),
            (1, 4) => self.anti_aliasing = !self.anti_aliasing,
            (1, 5) => self.brightness = bump(self.brightness, 1, 10),
            (1, 6) => self.motion_smoothing = !self.motion_smoothing,
            (2, 0) => self.master_volume = bump(self.master_volume, 0, 10),
            (2, 1) => self.music_volume = bump(self.music_volume, 0, 10),
            (2, 2) => self.effects_volume = bump(self.effects_volume, 0, 10),
            (2, 3) => self.background_audio = !self.background_audio,
            (3, 0) if !languages.is_empty() => {
                let at = languages
                    .iter()
                    .position(|c| *c == self.language)
                    .unwrap_or(0);
                self.language = languages[cycle(at, languages.len())].clone();
            }
            (3, 1) => self.show_hud = !self.show_hud,
            (3, 2) => self.camera_speed = bump(self.camera_speed, 1, 10),
            _ => {}
        }
    }

    /// The Frame Rate row's choice: V-Sync, Unlimited, each `FRAME_CAPS`
    /// value, Custom.
    fn frame_rate_choice(&self) -> usize {
        if self.vsync {
            0
        } else if self.custom_frame_cap {
            FRAME_CAPS.len() + 2
        } else {
            FRAME_CAPS
                .iter()
                .position(|&c| c == self.frame_cap)
                .map_or(1, |i| i + 2)
        }
    }

    fn set_frame_rate_choice(&mut self, choice: usize) {
        self.vsync = choice == 0;
        self.custom_frame_cap = choice == FRAME_CAPS.len() + 2;
        self.frame_cap = choice
            .checked_sub(2)
            .and_then(|i| FRAME_CAPS.get(i))
            .copied()
            .unwrap_or(0);
    }

    /// The frame cap to hold, in frames per second (None: V-Sync paces the
    /// frames, or there is no limit).
    pub fn frame_limit(&self) -> Option<u16> {
        if self.vsync {
            None
        } else if self.custom_frame_cap {
            Some(self.custom_cap)
        } else {
            (self.frame_cap != 0).then_some(self.frame_cap)
        }
    }

    /// Render scale as a factor of the window size.
    pub fn scale(&self) -> f32 {
        RENDER_SCALES[self.render_scale as usize] as f32 / 100.
    }

    /// The scene's colour multiplier: 0.6..=1.5, 1 at 5.
    pub fn brightness_factor(&self) -> f32 {
        0.5 + self.brightness as f32 * 0.1
    }

    /// Mixer gains (master × bus); volumes are squared so each step is a
    /// similar loudness change.
    pub fn music_gain(&self) -> f32 {
        gain(self.master_volume) * gain(self.music_volume)
    }

    pub fn effects_gain(&self) -> f32 {
        gain(self.master_volume) * gain(self.effects_volume)
    }

    /// Mouse-look's multiplier: 1 at 5, the PC version's speed.
    pub fn camera_factor(&self) -> f32 {
        self.camera_speed as f32 / 5.
    }
}

fn frame_rate_choices() -> Vec<String> {
    ["V-Sync".to_owned(), "Unlimited".to_owned()]
        .into_iter()
        .chain(FRAME_CAPS.iter().map(|c| format!("{c} FPS")))
        .chain(["Custom".to_owned()])
        .collect()
}

fn gain(v: u8) -> f32 {
    let x = v as f32 / 10.;
    x * x
}

/// The shown name of a language code (the code itself when unknown).
pub fn language_name(code: &str) -> String {
    LANGUAGES
        .iter()
        .find(|(c, _)| *c == code)
        .map_or_else(|| code.to_owned(), |(_, n)| (*n).to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn langs() -> Vec<String> {
        vec!["us".into(), "fr".into(), "gr".into()]
    }

    #[test]
    fn rows_show_the_current_values() {
        let s = Settings::default();
        let g = s.rows(1, &langs());
        assert_eq!(g[0].choices, ["Window", "Borderless", "Fullscreen"]);
        assert_eq!(g[1].choices[g[1].selected], "60 FPS");
        assert_eq!(g[2].choices[g[2].selected], "200 FPS");
        assert_eq!(g[3].choices[g[3].selected], "100%");
        assert_eq!(g[5].choices[g[5].selected], "5");
        assert_eq!(g[6].choices[g[6].selected], "On");
        let a = s.rows(2, &langs());
        assert_eq!(a[0].choices[a[0].selected], "10");
        let o = s.rows(3, &langs());
        assert_eq!(o[0].choices, ["English", "Francais", "Deutsch"]);
        assert_eq!(o[0].selected, 0);
        assert!(s.rows(0, &langs()).is_empty());
    }

    #[test]
    fn steps_cycle_choices_and_stop_numbers() {
        let mut s = Settings::default();
        let l = langs();
        s.step(1, 0, false, &l);
        assert_eq!(s.display, 2);
        s.step(1, 1, true, &l);
        assert!(!s.vsync);
        for _ in 0..20 {
            s.step(1, 3, true, &l);
            s.step(2, 0, true, &l);
            s.step(1, 5, false, &l);
        }
        assert_eq!(s.render_scale, 5);
        assert_eq!(s.master_volume, 10);
        assert_eq!(s.brightness, 1);
        s.step(3, 0, false, &l);
        assert_eq!(s.language, "gr");
        s.step(3, 0, true, &l);
        assert_eq!(s.language, "us");
    }

    #[test]
    fn derived_values() {
        let mut s = Settings::default();
        assert_eq!(s.scale(), 1.);
        assert_eq!(s.brightness_factor(), 1.);
        assert_eq!(s.music_gain(), 1.);
        assert_eq!(s.camera_factor(), 1.);
        s.master_volume = 5;
        s.effects_volume = 0;
        assert_eq!(s.music_gain(), 0.25);
        assert_eq!(s.effects_gain(), 0.);
    }

    #[test]
    fn loading_clamps_and_fills_defaults() {
        let s: Settings = serde_json::from_str(r#"{"brightness":40,"display":9}"#).unwrap();
        let s = s.clamped();
        assert_eq!(s.brightness, 10);
        assert_eq!(s.display, 2);
        assert_eq!(s.frame_limit(), Some(60));
        assert_eq!(s.language, "us");
    }

    #[test]
    fn frame_rate_choices_map_to_limits() {
        let mut s = Settings {
            vsync: true,
            ..Settings::default()
        };
        let l = langs();
        assert_eq!(s.frame_limit(), None);
        s.step(1, 1, true, &l);
        assert!(!s.vsync);
        assert_eq!(s.frame_limit(), None, "Unlimited");
        let mut caps = Vec::new();
        for _ in 0..FRAME_CAPS.len() + 1 {
            s.step(1, 1, true, &l);
            caps.push(s.frame_limit());
        }
        assert_eq!(
            caps,
            [30, 60, 90, 120, 144, 165, 240, 200].map(Some),
            "the presets, then Custom at its default 200"
        );
        for _ in 0..200 {
            s.step(1, 2, true, &l);
        }
        assert_eq!(s.frame_limit(), Some(CUSTOM_CAP_MAX));
        for _ in 0..200 {
            s.step(1, 2, false, &l);
        }
        assert_eq!(s.frame_limit(), Some(CUSTOM_CAP_MIN));
        s.step(1, 1, true, &l);
        assert!(s.vsync, "wraps back to V-Sync");
        s.step(1, 1, false, &l);
        assert_eq!(s.frame_limit(), Some(CUSTOM_CAP_MIN), "and back to Custom");
    }

    #[test]
    fn loading_keeps_old_files_and_validates_caps() {
        let old: Settings = serde_json::from_str(r#"{"vsync":false,"frame_cap":0}"#).unwrap();
        let old = old.clamped();
        assert_eq!(old.frame_limit(), Some(60), "an old file moves to 60 once");
        let unlimited: Settings =
            serde_json::from_str(r#"{"vsync":false,"frame_cap":0,"pacing":1}"#).unwrap();
        assert_eq!(
            unlimited.clamped().frame_limit(),
            None,
            "after that the choice stays"
        );
        let vsync: Settings = serde_json::from_str(r#"{"vsync":true,"pacing":1}"#).unwrap();
        assert_eq!(vsync.clamped().frame_limit(), None);
        let s: Settings =
            serde_json::from_str(r#"{"vsync":false,"frame_cap":77,"custom_cap":9000,"pacing":1}"#)
                .unwrap();
        let s = s.clamped();
        assert_eq!(s.frame_cap, 0);
        assert_eq!(s.custom_cap, CUSTOM_CAP_MAX);
        let s: Settings = serde_json::from_str(
            r#"{"vsync":false,"custom_frame_cap":true,"custom_cap":2,"pacing":1}"#,
        )
        .unwrap();
        assert_eq!(s.clamped().frame_limit(), Some(CUSTOM_CAP_MIN));
    }
}
