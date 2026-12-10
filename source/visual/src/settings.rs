//! The rebuild's own settings and the PC Game Settings overlay's, shown on
//! the camp's Settings screen (Graphics, Sound, Controls, Other; burba's
//! request, an entry under Config). They are PC conveniences, not the
//! exe's options: the exe's Config rows stay on the Config screen with
//! their save bits. Every value applies while the menu is open.
use serde::{Deserialize, Serialize};

/// Page names; page 0 is the exe's Config, the rest the Settings screen's.
pub const PAGES: [&str; 5] = ["Config", "Graphics", "Sound", "Controls", "Other"];

/// Window sizes offered for windowed play (client pixels).
pub const WINDOW_SIZES: [[u32; 2]; 6] = [
    [1280, 720],
    [1600, 900],
    [1920, 1080],
    [2560, 1080],
    [2560, 1440],
    [3840, 2160],
];

/// The Controls page's row that opens the Game Settings overlay's
/// Keyboard page (Keyboard Layout, Key Configuration).
pub const KEYBOARD_ROW: (usize, usize) = (3, 4);

/// The Controls page's first touch row (`touch_settings::rows`), on a phone.
pub const TOUCH_ROWS: usize = 5;

/// The mouse sensitivity the controls start with (`input::Bindings`).
const DEFAULT_SENSITIVITY: u16 = 20;

/// Render scale steps, percent of the window's size.
pub const RENDER_SCALES: [u16; 6] = [50, 75, 100, 125, 150, 200];

/// Frame caps offered with V-Sync off (frames per second).
pub const FRAME_CAPS: [u16; 7] = [30, 60, 90, 120, 144, 165, 240];

/// The Cutscene Frame Rate row's choices (`Settings::cutscene_rate`): the
/// window's monitor (`CUTSCENE_DISPLAY`), the Frame Rate setting
/// (`CUTSCENE_FRAME_RATE`), or a fixed rate. [rewrite design, as Mythril
/// Studio's "Cutscene frame rate"]
pub const CUTSCENE_RATES: [u16; 7] = [CUTSCENE_DISPLAY, CUTSCENE_FRAME_RATE, 30, 60, 120, 144, 240];
/// Cutscenes at the refresh rate of the window's monitor.
pub const CUTSCENE_DISPLAY: u16 = 0;
/// Cutscenes at the Frame Rate setting.
pub const CUTSCENE_FRAME_RATE: u16 = 1;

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

/// Graphics APIs the renderer can start on, saved by index. Auto lets the
/// GPU library choose (Vulkan first, then DirectX 12). Index 3 was OpenGL,
/// removed by burba's order (T1161 reverted); a file that still holds it
/// reads as Auto.
pub const GRAPHICS_APIS: [&str; 3] = ["Auto", "DirectX 12", "Vulkan"];

/// The `GRAPHICS_APIS` this platform offers: all three on Windows, no
/// DirectX on Linux, Auto alone elsewhere (Android keeps its Vulkan, then
/// OpenGL ES, order).
pub fn graphics_apis() -> &'static [u8] {
    if cfg!(windows) {
        &[0, 1, 2]
    } else if cfg!(target_os = "linux") {
        &[0, 2]
    } else {
        &[0]
    }
}

/// The Graphics page's Cutscene Frame Rate row (after Motion Smoothing).
const CUTSCENE_RATE_ROW: usize = 12;
/// The Graphics page's Graphics API row (after Cutscene Frame Rate), shown
/// where there is a choice.
const GRAPHICS_API_ROW: usize = 13;

/// Display mode: a window, a borderless window over the monitor, or
/// exclusive fullscreen.
pub const DISPLAY_MODES: [&str; 3] = ["Window", "Borderless", "Fullscreen"];

/// CResolution's list when the monitor names no mode (FUN_140517ee0): the
/// 4:3 1600 x 1200 and the 21:9 2560 x 1080 only outside Window mode.
const RESOLUTION_FALLBACK: [([u32; 2], bool); 7] = [
    ([1280, 720], true),
    ([1600, 900], true),
    ([1600, 1200], false),
    ([1920, 1080], true),
    ([2560, 1080], false),
    ([2560, 1440], true),
    ([3840, 2160], true),
];

/// The monitor's video modes, as the window host last read them.
static MONITOR_MODES: std::sync::Mutex<Vec<[u32; 2]>> = std::sync::Mutex::new(Vec::new());

/// The window host hands over the monitor's video modes. True when they
/// changed.
pub fn set_monitor_modes(modes: Vec<[u32; 2]>) -> bool {
    let Ok(mut m) = MONITOR_MODES.lock() else {
        return false;
    };
    let changed = *m != modes;
    *m = modes;
    changed
}

/// CResolution's list (FUN_140517ee0 -> FUN_14011c970): the monitor's
/// modes (EnumDisplaySettingsA) of at least 800 x 600, only 16:9 ones in
/// Window mode (the exe's screen mode 2), each size once, largest first;
/// without any, the fixed list.
pub fn resolution_list(windowed: bool) -> Vec<[u32; 2]> {
    let mut modes: Vec<[u32; 2]> = MONITOR_MODES
        .lock()
        .map(|m| m.clone())
        .unwrap_or_default()
        .into_iter()
        .filter(|&[w, h]| w > 799 && h > 599 && (!windowed || w * 9 == h * 16))
        .collect();
    modes.sort();
    modes.dedup();
    if modes.is_empty() {
        return RESOLUTION_FALLBACK
            .iter()
            .filter(|(_, sixteen_nine)| *sixteen_nine || !windowed)
            .map(|(r, _)| *r)
            .collect();
    }
    modes.reverse();
    modes
}

/// FUN_140517ee0's pick: the size nearest `target`, else 1920 x 1080, else
/// the first.
pub fn nearest_resolution(list: &[[u32; 2]], target: [u32; 2]) -> usize {
    let distance = |r: &[u32; 2]| {
        let dx = r[0] as f32 - target[0] as f32;
        let dy = r[1] as f32 - target[1] as f32;
        (dx * dx + dy * dy).sqrt()
    };
    list.iter()
        .enumerate()
        .min_by(|a, b| distance(a.1).total_cmp(&distance(b.1)))
        .map(|(i, _)| i)
        .or_else(|| list.iter().position(|&r| r == [1920, 1080]))
        .unwrap_or(0)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Index into `DISPLAY_MODES`.
    pub display: u8,
    /// Index into `WINDOW_SIZES`: the window's size in Window mode.
    pub window_size: u8,
    /// The Game Settings' Display Resolution (CResolution): the window's
    /// size in Window mode, the video mode in Fullscreen. None: the
    /// camp's Window Size.
    pub resolution: Option<[u32; 2]>,
    /// Button Calibration's maps, one per generic pad by its name.
    #[serde(default)]
    pub pad_maps: Vec<crate::pad_map::PadMap>,
    /// A window wider than 16:9 shows more of the scene at the sides
    /// (true) or the 16:9 picture with black bars (false).
    pub wide_fill: bool,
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
    /// How fast cutscenes are drawn: a `CUTSCENE_RATES` value.
    pub cutscene_rate: u16,
    /// Index into `GRAPHICS_APIS`, read once at start-up
    /// (`main::early_renderer`): a change applies on the next start.
    pub graphics_api: u8,
    /// 0..=10.
    pub master_volume: u8,
    pub music_volume: u8,
    pub effects_volume: u8,
    /// Voices (bus 3, the Game Settings' fourth Sound row).
    pub voice_volume: u8,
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
    /// The controls' table as they stand (kept up to date by the app, never
    /// saved): what a Controls row change starts `keys` from.
    #[serde(skip)]
    pub bound: Option<SavedKeys>,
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
            window_size: 0,
            resolution: None,
            pad_maps: Vec::new(),
            wide_fill: true,
            vsync: false,
            frame_cap: DEFAULT_FRAME_CAP,
            custom_frame_cap: false,
            custom_cap: 200,
            render_scale: 2,
            anti_aliasing: false,
            brightness: 5,
            motion_smoothing: true,
            cutscene_rate: CUTSCENE_DISPLAY,
            graphics_api: 0,
            master_volume: 10,
            music_volume: 10,
            effects_volume: 10,
            voice_volume: 10,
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
            bound: None,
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
        self.window_size = self.window_size.min(WINDOW_SIZES.len() as u8 - 1);
        if !FRAME_CAPS.contains(&self.frame_cap) {
            self.frame_cap = 0;
        }
        self.custom_cap = self.custom_cap.clamp(CUSTOM_CAP_MIN, CUSTOM_CAP_MAX);
        self.render_scale = self.render_scale.min(RENDER_SCALES.len() as u8 - 1);
        self.brightness = self.brightness.clamp(1, 10);
        self.master_volume = self.master_volume.min(10);
        self.music_volume = self.music_volume.min(10);
        self.effects_volume = self.effects_volume.min(10);
        self.voice_volume = self.voice_volume.min(10);
        self.camera_speed = self.camera_speed.clamp(1, 10);
        self.screen_brightness = self.screen_brightness.clamp(-50, 50);
        self.vision_type = self.vision_type.min(3);
        self.vision_severity = self.vision_severity.clamp(1, 10);
        self.button_icons = self.button_icons.min(3);
        self.keyboard_layout = self.keyboard_layout.min(2);
        if !graphics_apis().contains(&self.graphics_api) {
            self.graphics_api = 0;
        }
        if !CUTSCENE_RATES.contains(&self.cutscene_rate) {
            self.cutscene_rate = CUTSCENE_DISPLAY;
        }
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
            1 => [
                row(
                    "Display",
                    (
                        DISPLAY_MODES.iter().map(|s| s.to_string()).collect(),
                        self.display as usize,
                    ),
                    "Play in a window or fill the screen.",
                ),
                row(
                    "Window Size",
                    (
                        WINDOW_SIZES
                            .iter()
                            .map(|[w, h]| format!("{w}x{h}"))
                            .collect(),
                        self.window_size as usize,
                    ),
                    "The window's size in Window mode.",
                ),
                row(
                    "Wide Screens",
                    (
                        vec!["Fill".into(), "16:9".into()],
                        usize::from(!self.wide_fill),
                    ),
                    "Show more at the sides of an ultrawide screen, or keep 16:9.",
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
                    "Display Brightness",
                    (
                        SCREEN_BRIGHTNESS
                            .step_by(SCREEN_BRIGHTNESS_STEP as usize)
                            .map(|v| v.to_string())
                            .collect(),
                        screen_brightness_choice(self.screen_brightness),
                    ),
                    "The brightness of the whole screen.",
                ),
                row(
                    "Colorblind Filter",
                    (
                        crate::screen_filter::VISION_TYPES
                            .iter()
                            .map(|s| s.to_string())
                            .collect(),
                        self.vision_type as usize,
                    ),
                    "Adjust the colours for a type of colour blindness.",
                ),
                row(
                    "Filter Strength",
                    numbers(1..=10, self.vision_severity),
                    "How strongly the colorblind filter applies.",
                ),
                row(
                    "Motion Smoothing",
                    on_off(self.motion_smoothing),
                    "Draw movement between game ticks above 60 FPS.",
                ),
                row(
                    "Cutscene Frame Rate",
                    (
                        CUTSCENE_RATES
                            .iter()
                            .map(|&r| match r {
                                CUTSCENE_DISPLAY => "Monitor".to_owned(),
                                CUTSCENE_FRAME_RATE => "Frame Rate".to_owned(),
                                n => format!("{n} FPS"),
                            })
                            .collect(),
                        cutscene_rate_choice(self.cutscene_rate),
                    ),
                    "Cutscenes at the monitor's refresh rate, the Frame Rate setting, or a fixed rate.",
                ),
            ]
            .into_iter()
            .chain((graphics_apis().len() > 1).then(|| {
                row(
                    "Graphics API",
                    (
                        graphics_apis()
                            .iter()
                            .map(|&a| GRAPHICS_APIS[a as usize].to_owned())
                            .collect(),
                        graphics_api_choice(self.graphics_api),
                    ),
                    "DirectX 12 or Vulkan. Takes effect when the game next starts.",
                )
            }))
            .collect(),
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
                    "Voice Volume",
                    numbers(0..=10, self.voice_volume),
                    "The volume of spoken lines.",
                ),
                row(
                    "Background Sound",
                    on_off(self.background_audio),
                    "Keep sound on while the window is inactive.",
                ),
            ],
            3 => vec![
                row(
                    "Confirm Button",
                    (
                        vec!["Cross / A".into(), "Circle / B".into()],
                        usize::from(self.swap_confirm()),
                    ),
                    "The controller button that decides.",
                ),
                row(
                    "Button Icons",
                    (
                        ["Auto", "Type 1", "Type 2", "Type 3"]
                            .iter()
                            .map(|s| s.to_string())
                            .collect(),
                        self.button_icons as usize,
                    ),
                    "The button pictures shown in menus and prompts.",
                ),
                row(
                    "Mouse Sensitivity",
                    (
                        // As the Game Settings overlay writes it: 1.0..5.0.
                        (0..=SENSITIVITY_MAX)
                            .map(|n| format!("{:.1}", (f32::from(n) + 10.) / 10.))
                            .collect(),
                        self.sensitivity() as usize,
                    ),
                    "How far the mouse moves the camera.",
                ),
                row(
                    "Camera Speed",
                    numbers(1..=10, self.camera_speed),
                    "How fast the mouse turns the camera.",
                ),
                row(
                    "Keyboard Setup",
                    (vec!["Open".into()], 0),
                    "Keyboard Layout and Key Configuration.",
                ),
            ]
            .into_iter()
            // The phone's own rows, only where touch controls exist.
            .chain(
                crate::touch_settings::available()
                    .then(crate::touch_settings::rows)
                    .into_iter()
                    .flatten()
                    .map(|(label, choices, selected, help)| Row {
                        label,
                        choices,
                        selected,
                        help,
                    }),
            )
            .collect(),
            4 => vec![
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
                self.window_size = bump(self.window_size, 0, WINDOW_SIZES.len() as u8 - 1);
                // The camp's Window Size takes over from the Game
                // Settings' Display Resolution.
                self.resolution = None;
            }
            (1, 2) => self.wide_fill = !self.wide_fill,
            (1, 3) => {
                let n = frame_rate_choices().len();
                self.set_frame_rate_choice(cycle(self.frame_rate_choice(), n));
            }
            (1, 4) => {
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
            (1, 5) => self.render_scale = bump(self.render_scale, 0, RENDER_SCALES.len() as u8 - 1),
            (1, 6) => self.anti_aliasing = !self.anti_aliasing,
            (1, 7) => self.brightness = bump(self.brightness, 1, 10),
            (1, 8) => {
                let at = screen_brightness_choice(self.screen_brightness) as i16;
                let at = if forward { at + 1 } else { at - 1 };
                self.screen_brightness = (SCREEN_BRIGHTNESS.start() + at * SCREEN_BRIGHTNESS_STEP)
                    .clamp(*SCREEN_BRIGHTNESS.start(), *SCREEN_BRIGHTNESS.end());
            }
            (1, 9) => {
                let n = crate::screen_filter::VISION_TYPES.len();
                self.vision_type = cycle(self.vision_type as usize, n) as u8;
            }
            (1, 10) => self.vision_severity = bump(self.vision_severity, 1, 10),
            (1, 11) => self.motion_smoothing = !self.motion_smoothing,
            (1, CUTSCENE_RATE_ROW) => {
                let at = cycle(
                    cutscene_rate_choice(self.cutscene_rate),
                    CUTSCENE_RATES.len(),
                );
                self.cutscene_rate = CUTSCENE_RATES[at];
            }
            (1, GRAPHICS_API_ROW) if graphics_apis().len() > 1 => {
                let apis = graphics_apis();
                let at = cycle(graphics_api_choice(self.graphics_api), apis.len());
                self.graphics_api = apis[at];
            }
            (2, 0) => self.master_volume = bump(self.master_volume, 0, 10),
            (2, 1) => self.music_volume = bump(self.music_volume, 0, 10),
            (2, 2) => self.effects_volume = bump(self.effects_volume, 0, 10),
            (2, 3) => self.voice_volume = bump(self.voice_volume, 0, 10),
            (2, 4) => self.background_audio = !self.background_audio,
            (3, 0) => {
                let swap = !self.swap_confirm();
                if let Some(k) = self.own_keys() {
                    k.swap_confirm = Some(swap);
                }
            }
            (3, 1) => self.button_icons = cycle(self.button_icons as usize, 4) as u8,
            (3, 2) => {
                let v = self.sensitivity();
                let v = if forward {
                    (v + 1).min(SENSITIVITY_MAX)
                } else {
                    v.saturating_sub(1)
                };
                if let Some(k) = self.own_keys() {
                    k.sensitivity = Some(v);
                }
            }
            (3, 3) => self.camera_speed = bump(self.camera_speed, 1, 10),
            (3, r) if r >= TOUCH_ROWS && crate::touch_settings::available() => {
                crate::touch_settings::step(r - TOUCH_ROWS, forward);
            }
            (4, 0) if !languages.is_empty() => {
                let at = languages
                    .iter()
                    .position(|c| *c == self.language)
                    .unwrap_or(0);
                self.language = languages[cycle(at, languages.len())].clone();
            }
            (4, 1) => self.show_hud = !self.show_hud,
            _ => {}
        }
    }

    /// Whether Circle decides (the saved table's, else the controls').
    pub fn swap_confirm(&self) -> bool {
        self.keys
            .as_ref()
            .and_then(|k| k.swap_confirm)
            .or_else(|| self.bound.as_ref().and_then(|k| k.swap_confirm))
            .unwrap_or(false)
    }

    /// Mouse Sensitivity, 0..=`SENSITIVITY_MAX`.
    pub fn sensitivity(&self) -> u16 {
        self.keys
            .as_ref()
            .and_then(|k| k.sensitivity)
            .or_else(|| self.bound.as_ref().and_then(|k| k.sensitivity))
            .unwrap_or(DEFAULT_SENSITIVITY)
            .min(SENSITIVITY_MAX)
    }

    /// The saved key table to change, started from the controls' own
    /// (none until the app has told the settings what they are).
    fn own_keys(&mut self) -> Option<&mut SavedKeys> {
        if self.keys.is_none() {
            self.keys = self.bound.clone();
        }
        self.keys.as_mut()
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

    /// Mixer gains: master × bus, each level v/10 as CSoundMenu sets them
    /// (the table DAT_1405ab960 = 0, 0.1, .., 1.0, a linear amplitude).
    pub fn music_gain(&self) -> f32 {
        gain(self.master_volume) * gain(self.music_volume)
    }

    pub fn effects_gain(&self) -> f32 {
        gain(self.master_volume) * gain(self.effects_volume)
    }

    pub fn voices_gain(&self) -> f32 {
        gain(self.master_volume) * gain(self.voice_volume)
    }

    /// Mouse-look's multiplier: 1 at 5, the PC version's speed.
    pub fn camera_factor(&self) -> f32 {
        self.camera_speed as f32 / 5.
    }
}

/// Mouse Sensitivity's top (config1525.dat +0x24).
pub const SENSITIVITY_MAX: u16 = 40;

/// Display Brightness on the Graphics page, in steps of 5.
const SCREEN_BRIGHTNESS: std::ops::RangeInclusive<i16> = crate::screen_filter::BRIGHTNESS;
const SCREEN_BRIGHTNESS_STEP: i16 = 5;

/// Display Brightness's row choice (the nearest step at or below).
fn screen_brightness_choice(v: i16) -> usize {
    ((v.clamp(*SCREEN_BRIGHTNESS.start(), *SCREEN_BRIGHTNESS.end()) - SCREEN_BRIGHTNESS.start())
        / SCREEN_BRIGHTNESS_STEP) as usize
}

/// The Graphics API row's choice for a saved value (Auto when this
/// platform does not offer it).
fn graphics_api_choice(api: u8) -> usize {
    graphics_apis().iter().position(|&a| a == api).unwrap_or(0)
}

/// `rate`'s place among `CUTSCENE_RATES` (Monitor when it is none of them).
fn cutscene_rate_choice(rate: u16) -> usize {
    CUTSCENE_RATES.iter().position(|&r| r == rate).unwrap_or(0)
}

fn frame_rate_choices() -> Vec<String> {
    ["V-Sync".to_owned(), "Unlimited".to_owned()]
        .into_iter()
        .chain(FRAME_CAPS.iter().map(|c| format!("{c} FPS")))
        .chain(["Custom".to_owned()])
        .collect()
}

fn gain(v: u8) -> f32 {
    f32::from(v.min(10)) / 10.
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

    /// The Graphics API row steps through this platform's choices, the
    /// choice survives a save and load, and a value the platform does not
    /// offer reads as Auto: OpenGL's old index 3 among them.
    #[test]
    fn graphics_api_steps_saves_and_loads() {
        let dir = std::env::temp_dir().join(format!("kh2rw-graphics-api-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("kh2fm-settings.json");
        let mut s = Settings::default();
        assert_eq!(s.graphics_api, 0);
        for &api in graphics_apis().iter().skip(1) {
            s.step(1, GRAPHICS_API_ROW, true, &[]);
            assert_eq!(s.graphics_api, api);
            s.save(&path).unwrap();
            assert_eq!(Settings::load(&path).graphics_api, api);
        }
        if graphics_apis().len() > 1 {
            let row = &s.rows(1, &[])[GRAPHICS_API_ROW];
            assert_eq!(row.label, "Graphics API");
            assert_eq!(row.choices.len(), graphics_apis().len());
            s.step(1, GRAPHICS_API_ROW, true, &[]);
        }
        assert_eq!(s.graphics_api, 0);
        for old in [3, 9] {
            s.graphics_api = old;
            s.save(&path).unwrap();
            assert_eq!(Settings::load(&path).graphics_api, 0);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
