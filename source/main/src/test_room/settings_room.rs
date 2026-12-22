//! The Config page's settings in the room (visual::settings): the
//! window, the 3D scene, the mixer and the menu language follow them while
//! the camp is open. They are kept beside the room's configuration.
use super::camp_load::{MENU_MESSAGES, MenuSources, load_camp_source, load_journal};
use super::camp_menu::{CampRes, JournalSheets, upload_camp_sheets};
use super::room_config::{JournalConfig, Locator};
use super::room_load::read_archive;
use super::room_music::MUSIC_KEYS;
use super::room_sound::Audio;
use super::room_state::Hud;
use bevy::prelude::*;
use bevy::window::{MonitorSelection, PresentMode, VideoModeSelection, WindowMode};
use data::probe_source::ProbeSource;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use visual::frame_limit::{FrameLimit, ORIGINAL_FPS};
use visual::hud;
use visual::overlay::Ui2dFrame;
use visual::settings::{LANGUAGES, Settings};
use visual::smoothing::Smoothing;

/// The KH2 package indexes a language's files may sit in.
const INDEXES: [&str; 6] = [
    "Image/dt/kh2_first.hed",
    "Image/dt/kh2_second.hed",
    "Image/dt/kh2_third.hed",
    "Image/dt/kh2_fourth.hed",
    "Image/dt/kh2_fifth.hed",
    "Image/dt/kh2_sixth.hed",
];

/// Language-bearing paths (`{l}` = the language code); a configured file
/// that matches one is swapped for the same path in the new language.
const TEMPLATES: [&str; 10] = [
    "menu/{l}/camp.2ld",
    "msg/{l}/sys.bar",
    "msg/{l}/fontimage.bar",
    "msg/{l}/fontinfo.bar",
    "menu/{l}/jmemo.2ld",
    "msg/{l}/jm.bar",
    "menu/{l}/pause.2ld",
    "menu/{l}/jiminy.bar",
    "msg/{l}/jiminy.bar",
    "menu/{l}/jm_world.2ld",
];

/// World codes of the field command layouts (field2d/<lang>/<world><n>command.2dd).
const WORLDS: [&str; 19] = [
    "al", "bb", "ca", "dc", "di", "eh", "es", "gm", "hb", "he", "lk", "lm", "mu", "nm", "po", "tr",
    "tt", "wi", "wm",
];

/// The files the menus are built from, as configured (for a language swap).
#[derive(Clone)]
pub struct LanguageSources {
    pub camp: Locator,
    pub menu: MenuSources,
    pub journal: Option<JournalConfig>,
    pub battle: Locator,
    pub system: Locator,
}

#[derive(Resource)]
pub struct SettingsRes {
    pub current: Settings,
    saved: Settings,
    /// None: an unattended run, which uses the defaults and saves nothing.
    path: Option<PathBuf>,
    applied: Option<(Settings, bool)>,
    /// Codes of the languages the install has (empty: no swap possible).
    pub languages: Vec<String>,
    /// The language the menus are loaded in.
    loaded: String,
    sources: Option<LanguageSources>,
    /// Every KH2 file's name hash: (index, ordinal).
    names: HashMap<[u8; 16], (&'static str, usize)>,
    source: Arc<ProbeSource>,
}

fn hash(path: &str) -> [u8; 16] {
    data::name_hash::of_path(path)
}

impl SettingsRes {
    /// The saved settings at `path` (or defaults) and the languages the
    /// selected source holds; the configured menus fix the language they
    /// start in.
    pub fn new(
        source: Arc<ProbeSource>,
        path: Option<PathBuf>,
        sources: Option<LanguageSources>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let mut names = HashMap::new();
        if sources.is_some() {
            for index in INDEXES {
                let Ok(checked) = source.open_index(index) else {
                    continue;
                };
                for (i, e) in checked.inventory.entries.iter().enumerate() {
                    names.insert(e.name_hash, (index, i));
                }
            }
        }
        let loaded = sources
            .as_ref()
            .and_then(|s| {
                LANGUAGES
                    .iter()
                    .find(|(c, _)| hash(&format!("msg/{c}/sys.bar")) == s.menu.messages.name_hash)
            })
            .map(|(c, _)| c.to_string());
        let languages: Vec<String> = match &loaded {
            Some(_) => LANGUAGES
                .iter()
                .filter(|(c, _)| {
                    [
                        "msg/{l}/sys.bar",
                        "msg/{l}/fontimage.bar",
                        "msg/{l}/fontinfo.bar",
                        "menu/{l}/camp.2ld",
                    ]
                    .iter()
                    .all(|t| names.contains_key(&hash(&t.replace("{l}", c))))
                })
                .map(|(c, _)| c.to_string())
                .collect(),
            None => Vec::new(),
        };
        let loaded = loaded.unwrap_or_default();
        let mut current = path.as_deref().map(Settings::load).unwrap_or_default();
        if !languages.contains(&current.language) {
            current.language = loaded.clone();
        }
        Ok(Self {
            saved: current.clone(),
            current,
            path,
            applied: None,
            languages,
            loaded,
            sources,
            names,
            source,
        })
    }

    /// The language the menus were loaded in (`fallback` when unknown).
    pub fn loaded_or(&self, fallback: &str) -> String {
        if self.loaded.is_empty() {
            fallback.to_owned()
        } else {
            self.loaded.clone()
        }
    }

    /// The selected source the menus are read from.
    pub fn source(&self) -> &ProbeSource {
        &self.source
    }

    /// The chosen language differs from the one the menus are in.
    pub fn language_pending(&self) -> bool {
        !self.languages.is_empty() && self.current.language != self.loaded
    }

    pub fn save_if_changed(&mut self) {
        if let Some(path) = &self.path
            && self.current != self.saved
        {
            match self.current.save(path) {
                Ok(()) => self.saved = self.current.clone(),
                Err(e) => eprintln!("Settings not saved to {}: {e}", path.display()),
            }
        }
    }

    /// Writes the settings even when unchanged (the first run's save).
    pub fn save_now(&mut self) {
        if let Some(path) = &self.path {
            match self.current.save(path) {
                Ok(()) => self.saved = self.current.clone(),
                Err(e) => eprintln!("Settings not saved to {}: {e}", path.display()),
            }
        }
    }

    /// Whether a settings file is kept and none that reads is there yet:
    /// the first run (as the exe finds no valid config1525.dat).
    pub fn first_run(&self) -> bool {
        self.path.as_deref().is_some_and(|p| !Settings::reads(p))
    }

    /// `l` in language `to` when it is one of a language's files (`extra`
    /// adds paths to try); otherwise `l` unchanged. A file the install
    /// lacks in `to` stays as configured.
    fn relocate(&self, l: &Locator, to: &str, extra: &[String]) -> Locator {
        let mut templates: Vec<String> = TEMPLATES.iter().map(|t| t.to_string()).collect();
        templates.extend(extra.iter().cloned());
        for w in WORLDS {
            for n in 0..10 {
                templates.push(format!("field2d/{{l}}/{w}{n}command.2dd"));
            }
        }
        for t in &templates {
            for (code, _) in LANGUAGES.iter().chain(&[("uk", "")]) {
                if hash(&t.replace("{l}", code)) != l.name_hash {
                    continue;
                }
                let name_hash = hash(&t.replace("{l}", to));
                return match self.names.get(&name_hash) {
                    Some(&(index, ordinal)) => Locator {
                        index: index.to_owned(),
                        ordinal,
                        name_hash,
                    },
                    None => l.clone(),
                };
            }
        }
        l.clone()
    }

    /// Reloads the camp's (and journal's) files, sheets and the field
    /// command menu in the chosen language.
    pub fn switch_language(
        &mut self,
        c: &mut CampRes,
        hud: Option<&mut Hud>,
        frame: &mut Ui2dFrame,
        images: &mut Assets<Image>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let ls = self.sources.as_ref().ok_or("no language sources")?;
        let to = self.current.language.clone();
        let source = &*self.source;
        let m = MenuSources {
            command: self.relocate(&ls.menu.command, &to, &[]),
            font_image: self.relocate(&ls.menu.font_image, &to, &[]),
            font_info: self.relocate(&ls.menu.font_info, &to, &[]),
            messages: self.relocate(&ls.menu.messages, &to, &[]),
        };
        let battle = read_archive(source, &ls.battle)?;
        let system = read_archive(source, &ls.system)?;
        let mut camp = load_camp_source(
            source,
            &self.relocate(&ls.camp, &to, &[]),
            &m,
            &battle,
            &system,
        )?;
        let journal = match &ls.journal {
            Some(j) => {
                let tops = j
                    .tops
                    .iter()
                    .map(|(code, l)| {
                        let extra = [format!("menu/{{l}}/jm_top_{code}.2ld")];
                        (code.clone(), self.relocate(l, &to, &extra))
                    })
                    .collect();
                let j = JournalConfig {
                    book: self.relocate(&j.book, &to, &[]),
                    tables: self.relocate(&j.tables, &to, &[]),
                    messages: self.relocate(&j.messages, &to, &[]),
                    worlds: self.relocate(&j.worlds, &to, &[]),
                    tops,
                    curtain: self.relocate(&j.curtain, &to, &[]),
                    ..j.clone()
                };
                Some(load_journal(source, &j, &m.messages, &system)?)
            }
            None => None,
        };
        let command = match hud.as_ref().and_then(|h| h.menu.as_ref()) {
            Some(_) => Some((
                hud::load(
                    source,
                    &m.command.index,
                    m.command.ordinal,
                    m.command.name_hash,
                    b"comw",
                )?,
                hud::load_system_font(
                    source,
                    (
                        &m.font_image.index,
                        m.font_image.ordinal,
                        m.font_image.name_hash,
                    ),
                    (
                        &m.font_info.index,
                        m.font_info.ordinal,
                        m.font_info.name_hash,
                    ),
                )?,
                hud::load_messages(
                    source,
                    &m.messages.index,
                    m.messages.ordinal,
                    m.messages.name_hash,
                    &MENU_MESSAGES,
                )?,
            )),
            None => None,
        };
        // Everything loaded: swap. Level-ups changed the Status numbers.
        camp.numbers = c.source.numbers;
        let s = &c.journal_sheets;
        let old: Vec<usize> = c
            .art
            .iter()
            .flatten()
            .copied()
            .chain([c.font_sheet, c.icon_sheet])
            .chain(c.journal_source.as_ref().map_or_else(Vec::new, |_| {
                let mut v = vec![s.book, s.curtain];
                v.extend(&s.worlds);
                v.extend(s.tops.values().flatten());
                v.extend(s.photos.values());
                v
            }))
            .chain(c.notice_sheets.values().copied())
            .collect();
        for slot in old {
            images.remove(&frame.sheets[slot].image);
        }
        c.source = camp;
        if journal.is_some() {
            c.journal_source = journal;
        }
        c.art = [None; 4];
        c.journal_sheets = JournalSheets {
            faces: std::mem::take(&mut c.journal_sheets.faces),
            model: c.journal_sheets.model,
            ..Default::default()
        };
        c.notice_sheets.clear();
        c.lang = to.clone();
        upload_camp_sheets(c, frame, images);
        if let (Some(h), Some((sheet, font, labels))) = (hud, command)
            && let Some(ms) = h.menu.as_mut()
        {
            for (item, label) in ms.menu.items.iter_mut().zip(labels) {
                item.label = label;
            }
            ms.sheet = sheet;
            ms.font = font;
            // The world layout is read again in the new language.
            ms.menu.reload(&ms.sheet.sequence);
            ms.layout = None;
            ms.language = to.clone();
            h.forget = true;
            h.updated = true;
        }
        self.loaded = to;
        Ok(())
    }

    /// Back to the loaded language (after a failed swap).
    pub fn keep_loaded_language(&mut self) {
        self.current.language = self.loaded.clone();
    }
}

/// The frame cap while the window is in the background (also minimised).
const UNFOCUSED_FPS: u16 = 30;

/// The frame cap for `s`. In the background the app runs at most
/// `UNFOCUSED_FPS`, except in unattended runs, which must not depend on
/// focus.
/// Multisampling for the scene: the setting's 4×, unless the Resolution
/// setting already draws four samples a pixel (200%), where 4× more would
/// cost four times the shading and memory for no visible change.
fn anti_aliasing(s: &Settings) -> bool {
    s.anti_aliasing && s.scale() < 2.
}

fn frame_limit(s: &Settings, focused: bool, unattended: bool) -> Option<u16> {
    let cap = s.frame_limit();
    if focused || unattended {
        cap
    } else {
        Some(cap.map_or(UNFOCUSED_FPS, |c| c.min(UNFOCUSED_FPS)))
    }
}

/// The window's size settings (Window Size row, Screen Mode, Display
/// Resolution) last put on the window in this run. The window outlives
/// every part (`crate::host`), so a room that starts with the same ones
/// leaves it as it is: resizing it again at each field read as a new
/// program opening.
type WindowSize = (u8, u8, Option<[u32; 2]>);
static WINDOW_APPLIED: std::sync::Mutex<Option<WindowSize>> = std::sync::Mutex::new(None);

fn window_size_of(s: &Settings) -> WindowSize {
    (s.window_size, s.display, s.resolution)
}

/// The window's size in Window mode for `s`: the Game Settings' Display
/// Resolution, else the camp's Window Size.
pub fn windowed_size(s: &Settings) -> [u32; 2] {
    s.resolution
        .unwrap_or(visual::settings::WINDOW_SIZES[s.window_size as usize])
}

/// The host put `s`'s size and mode on the window as it opened.
pub fn note_window(s: &Settings) {
    if let Ok(mut w) = WINDOW_APPLIED.lock() {
        *w = Some(window_size_of(s));
    }
}

/// The window's mode and presentation for `s`.
pub fn window_look(s: &Settings) -> (WindowMode, PresentMode) {
    let mode = match s.display {
        1 => WindowMode::BorderlessFullscreen(MonitorSelection::Current),
        2 => WindowMode::Fullscreen(MonitorSelection::Current, VideoModeSelection::Current),
        _ => WindowMode::Windowed,
    };
    // A cap at or under the original's frame rate cannot need more than a
    // monitor's refresh, so it presents without tearing.
    // (A test faster than real time waits for no refresh.)
    let present = if audio::test_pace::on() {
        PresentMode::AutoNoVsync
    } else if s.vsync || s.frame_limit().is_some_and(|c| c <= ORIGINAL_FPS) {
        PresentMode::AutoVsync
    } else {
        PresentMode::AutoNoVsync
    };
    (mode, present)
}

/// The window's mode for `s` on `monitor`: Fullscreen at the Display
/// Resolution is the monitor's mode of that size with the highest refresh.
pub fn window_mode(s: &Settings, monitor: Option<&bevy::window::Monitor>) -> WindowMode {
    let mode = window_look(s).0;
    if let (WindowMode::Fullscreen(m, _), Some(size), Some(monitor)) = (mode, s.resolution, monitor)
        && let Some(v) = monitor
            .video_modes
            .iter()
            .filter(|v| [v.physical_size.x, v.physical_size.y] == size)
            .max_by_key(|v| v.refresh_rate_millihertz)
    {
        return WindowMode::Fullscreen(m, VideoModeSelection::Specific(*v));
    }
    mode
}

/// The window, the frame rate, the scene camera's multisampling and the
/// mixer's volumes.
pub fn apply_settings(
    mut settings: ResMut<SettingsRes>,
    mut windows: Query<&mut Window>,
    mut limit: ResMut<FrameLimit>,
    mut smoothing: ResMut<Smoothing>,
    mut cameras: Query<(&Camera, &mut Msaa), With<Camera3d>>,
    audio: Res<Audio>,
    monitors: Query<&bevy::window::Monitor, With<bevy::window::PrimaryMonitor>>,
) {
    // Button Calibration's maps, for the device read.
    visual::pad_map::set_maps(&settings.current.pad_maps);
    // The monitor's video modes, for the Game Settings' Display Resolution
    // (CResolution's EnumDisplaySettingsA list).
    let monitor = monitors.single().ok();
    if let Some(m) = monitor {
        visual::settings::set_monitor_modes(
            m.video_modes
                .iter()
                .map(|v| [v.physical_size.x, v.physical_size.y])
                .collect(),
        );
    }
    let focused = windows.single().map(|w| w.focused).unwrap_or(true);
    // (Compared before cloning: this runs every frame.)
    if settings
        .applied
        .as_ref()
        .is_some_and(|(s, f)| *f == focused && *s == settings.current)
    {
        return;
    }
    let s = settings.current.clone();
    let key = (s.clone(), focused);
    visual::overlay::set_wide_fill(s.wide_fill);
    if let Ok(mut w) = windows.single_mut() {
        let present = window_look(&s).1;
        let mode = window_mode(&s, monitor);
        if w.mode != mode {
            w.mode = mode;
        }
        // Window Size at the start, when it changes, or when the window comes back from full
        // screen; a size the player drags to stays until then.
        let was = settings
            .applied
            .as_ref()
            .map(|(a, _)| window_size_of(a))
            .or_else(|| WINDOW_APPLIED.lock().ok().and_then(|w| *w));
        if s.display == 0 && was.is_none_or(|w| w != window_size_of(&s)) {
            let [width, height] = windowed_size(&s);
            w.resolution.set_physical_resolution(width, height);
        }
        note_window(&s);
        if w.present_mode != present {
            w.present_mode = present;
        }
    }
    // A measuring run with a settings file (`KH2RW_SETTINGS_FILE`) keeps
    // its cap behind other windows, as an unattended run does.
    let unattended = settings.path.is_none() || visual::env::is_set("KH2RW_SETTINGS_FILE");
    limit.fps = frame_limit(&s, focused, unattended);
    smoothing.on = s.motion_smoothing;
    // The scene camera (order -2); the menu model and snapshot stay plain.
    for (camera, mut msaa) in &mut cameras {
        let want = if anti_aliasing(&s) {
            Msaa::Sample4
        } else {
            Msaa::Off
        };
        if camera.order == -2 && *msaa != want {
            *msaa = want;
        }
    }
    if let Some(output) = &audio.output
        && let Ok(mut mixer) = output.mixer.lock()
    {
        let quiet = !focused && !s.background_audio;
        let (music, effects, voices) = if quiet {
            (0., 0., 0.)
        } else {
            (s.music_gain(), s.effects_gain(), s.voices_gain())
        };
        mixer.set_gains(music, effects, voices, &MUSIC_KEYS);
    }
    settings.applied = Some(key);
}
