//! The PC version's Game Settings overlay (SettingMenu::CSettingMenu,
//! update FUN_1404f94b0).
//!
//! What opens it (FUN_14014eb70, the app's frame): Esc (an edge) or the
//! pad's Square (mask DAT_140782758 = 0x8000, with the keys bound to it),
//! only while the game allows it (DAT_14079cee0, FUN_140101f60): the title
//! menu and the camp's top page set it, any other camp page and the camp's
//! close clear it. Then FUN_140103440 runs the overlay in a loop of its own
//! in place of the game's frame: nothing under it moves on PC. Here the
//! camp under it keeps drawing but takes no press [rewrite]; the title
//! stands still under it (`title_host`). With no valid settings at boot it
//! opens by itself on the keyboard layout question (`first_run`).
//!
//! The exe's KH2 list has six rows (table 0x140782a38): Display, Sound,
//! Gamepad, Keyboard, Before You Stream..., Quit Game. Decide opens a page
//! (se7777 #2), Esc or cancel on the list closes it (#4); opening plays #3,
//! the cursor #1 and a refusal #5. Pages preview a value as it changes and
//! commit on decide; cancel puts the old value back.
//!
//! What the pages hold here:
//! - Display: Screen Mode (the rewrite's window mode, CScreenMode), Frame
//!   Rate (its frame cap: 30, 60, 120 or none, CFrameRate), Refresh Rate
//!   (V-Sync, CVSyncMode), Display Brightness (-50..=50, CBrightness) and
//!   the Colorblind filter and its strength (CColorBlindness); the last
//!   two drive the final copy (`visual::screen_filter`). No Display
//!   Resolution: the rewrite keeps no resolution setting.
//! - Sound: Master Volume, BGM, Sound Effects and Voices, 1..=10 on the
//!   slider edit (CSoundMenu FUN_14050b240; Voices sets bus 3).
//! - Gamepad: Confirm (COkButton: Cross or Circle decides), Button Icons
//!   (CButtonIcon: Auto or Type 1..3).
//! - Keyboard: Keyboard Layout (CKeyboardType), Key Configuration
//!   (CKeyConfig, `visual::key_config`) and Mouse Sensitivity (0..=40 as
//!   the record keeps it, the mouse-look gain `1 + 0.02 v`).
//! - Before You Stream... shows the streaming terms and opens the
//!   official site in the browser (CCautionMenu).
//! - Quit Game asks "Exit the game?" (0x358108) and leaves.
//!
//! Drawn with the collection's own `setting_1525.l2d` (the launcher's
//! `collection_menu`) and its text: the background and title band (layout
//! 100), the main list and the page beside it (`lists`: layouts 150, 700,
//! 200 with 750 / 950 rows, 350, 400, 450) and the light cursor (sequence
//! 101). Display Brightness (550), Colorblind (1020), Keyboard Layout
//! (250 / 850) and Key Configuration (300) are drawn on their own layouts
//! as the exe's page classes draw them (`pages`). Button Calibration is
//! listed but not built (refused). Values live in the rewrite's settings file; a
//! measuring run's config copy (`KH2RW_CONFIG_FILE`) also gets the keys in
//! config1525.dat's layout. The player's own config1525.dat is never
//! written.
use crate::launcher::collection_menu::{self, CollectionMenu, Cue, Sheet};
use crate::launcher::paint::Paint;
use crate::test_room::settings_room::SettingsRes;
use bevy::prelude::*;
use visual::input::{self, Controls, dik_key};
use visual::key_config::{self, KeyConfig, Leave};
use visual::overlay::Ui2dFrame;
use visual::screen_filter::{ScreenFilterSettings, VISION_TYPES};
use visual::settings::{DISPLAY_MODES, SavedKeys, Settings};

mod calibration;
mod choices;
mod first_run;
mod lists;
mod pages;
pub mod title_host;

/// Keys of the sequences this screen plays.
const KEY_CURSOR: u32 = 3000;
const KEY_ASK: u32 = 4000;
/// The question's line width and lines [rewrite: the window's inner width
/// (about 420 after its appear animation) is measured from a capture, not
/// read from the art].
const QUESTION_WIDTH: f32 = 380.;
const QUESTION_LINES: usize = 3;

/// The main list (table 0x140782a38).
const MAIN: [&str; 6] = [
    "Display",
    "Sound",
    "Gamepad",
    "Keyboard",
    "Before You Stream...",
    "Quit Game",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Main,
    Display,
    Sound,
    Gamepad,
    Keyboard,
    Keys,
    /// Before You Stream... (CCautionMenu).
    Caution,
}

/// A yes/no question and what Yes does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ask {
    Quit,
    /// Key Configuration: save the table (true) / leave unsaved.
    SaveKeys,
    /// Leave Key Configuration without saving (a Main cell is unassigned).
    LeaveKeys,
    /// Insert on Key Configuration: the defaults.
    RestoreKeys,
    /// A new keyboard layout over custom keys resets them (0x358105).
    Layout(u8),
    /// Insert on the Sound list (0x35810a).
    RestoreVolumes,
    /// Insert on the Mouse Sensitivity slider (0x358106).
    RestoreSensitivity,
}

impl Ask {
    fn text(self) -> &'static str {
        match self {
            Ask::Quit => "Exit the game? All unsaved game progress will be lost.",
            Ask::SaveKeys => "Save settings?",
            Ask::LeaveKeys => {
                "Exit Key Configuration? Current settings won't be saved as one or more actions in Main are unassigned."
            }
            Ask::RestoreKeys => "Restore settings to the defaults?",
            Ask::Layout(_) => {
                "Change keyboard layout and restore default key configuration settings?"
            }
            Ask::RestoreVolumes => "Restore all settings to the defaults?",
            Ask::RestoreSensitivity => "Restore mouse sensitivity to the default?",
        }
    }

    /// The question's words in the menus' text (set 53, 0x358101..).
    fn key(self) -> u32 {
        match self {
            Ask::Quit => 0x358108,
            Ask::SaveKeys => 0x358102,
            Ask::LeaveKeys => 0x358104,
            Ask::RestoreKeys => 0x358101,
            Ask::Layout(_) => 0x358105,
            Ask::RestoreVolumes => 0x35810a,
            Ask::RestoreSensitivity => 0x358106,
        }
    }
}

/// Key Configuration's capture (FUN_140522410 states 2, 3 and 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// State 2: four frames, then until the decide input is let go.
    Arm(u8),
    /// State 3: waiting for one new key.
    Listen,
    /// State 4: four frames before the table takes input again.
    Settle(u8),
}

/// The 4.0 frames of states 2 and 4.
const CAPTURE_WAIT: u8 = 4;
/// CCautionMenu's 24 frames after it opens the browser.
const CAUTION_WAIT: u8 = 24;

/// The overlay's state.
#[derive(Resource, Default)]
pub struct GameSettings {
    menu: CollectionMenu,
    paint: Option<Paint>,
    open: bool,
    page: Option<Page>,
    cursor: usize,
    main_cursor: usize,
    scroll: usize,
    /// The settings when the page opened (cancel puts them back).
    before: Option<Settings>,
    keys: Option<KeyConfig>,
    /// Key Configuration: the column, and a cell waiting for a key.
    column: usize,
    capture: Option<Stage>,
    ask: Option<(Ask, bool)>,
    /// Quit Game was confirmed: the room leaves.
    pub quit: bool,
    /// The next scripted press (`KH2RW_GAME_SETTINGS`).
    script_next: usize,
    /// A page on its own layout (brightness, colour filter, keyboard
    /// layout), and frames the list waits after one closes.
    sub: Option<pages::Sub>,
    hold: u8,
    /// Key Configuration's warning band.
    band: pages::Band,
    /// The game tick last seen (the pages' waits count game frames).
    last_tick: u64,
    /// The first run's keyboard layout question (CInitialSettingMenu).
    first: Option<first_run::FirstRun>,
    /// Before You Stream...: the address to open in the browser.
    url: Option<String>,
    /// A choice panel (Screen Mode, Frame Rate, Refresh Rate, Confirm) or
    /// a slider edit (the volumes, Mouse Sensitivity) over a page.
    panel: Option<choices::Panel>,
    edit: Option<choices::Edit>,
    /// The held directions' repeat (FUN_1404efe10).
    repeat: Repeat,
    /// Button Calibration (CPadCalibration) while it is up.
    calibration: Option<calibration::Calibration>,
}

/// The overlay's pad word's repeat bits (FUN_1404efe10, per pad block at
/// 0x142b44f20 + 0x28 n): a direction not held keeps its countdown at 20;
/// a press sets the bit with the countdown at 20; held, the countdown runs
/// down a tick at a time and at 0 sets the bit again from 4. So a held
/// direction steps on the press, 20 ticks later, then every 4 ticks
/// (the step constant DAT_140623a80 is 1.0: ticks, not time). Kept for up,
/// down, left and right; Esc, Insert and Delete act only on the press
/// (FUN_1404ed1e0).
#[derive(Default, Clone, Copy, Debug)]
pub(crate) struct Repeat {
    count: [u8; 4],
}

/// FUN_1404efe10's first wait and the wait after each repeat.
const REPEAT_FIRST: u8 = 20;
const REPEAT_NEXT: u8 = 4;

impl Repeat {
    /// One tick: which of up, down, left, right step now by repeat alone
    /// (`held` the directions held, `pressed` those newly pressed).
    fn step(&mut self, held: [bool; 4], pressed: [bool; 4]) -> [bool; 4] {
        let mut out = [false; 4];
        for i in 0..4 {
            if !held[i] || pressed[i] {
                self.count[i] = REPEAT_FIRST;
                continue;
            }
            self.count[i] = self.count[i].saturating_sub(1);
            if self.count[i] == 0 {
                out[i] = true;
                self.count[i] = REPEAT_NEXT;
            }
        }
        out
    }
}

impl GameSettings {
    /// The overlay holds the screen and the field stands still.
    pub fn up(&self) -> bool {
        self.open
    }

    /// The menus' art and the launcher's drawing, for another screen drawn
    /// in the overlay's look (the Mods screen, `crate::mods::screen`); the
    /// art starts reading here when it has not been yet.
    pub(crate) fn look(
        &mut self,
        settings: &SettingsRes,
        game: &dyn Host,
    ) -> (&mut CollectionMenu, &mut Option<Paint>) {
        load_art(self, settings, game);
        (&mut self.menu, &mut self.paint)
    }

    /// The first run: the overlay opens by itself on the keyboard layout
    /// question (CSettingMenu state 3 -> 4 when the first-run flag is up).
    pub(crate) fn first_run(&mut self, settings: &SettingsRes, game: &mut dyn Host) {
        load_art(self, settings, &*game);
        self.open = true;
        self.page = None;
        self.last_tick = game.tick();
        self.menu.new_screen();
        self.first = Some(first_run::FirstRun::new(settings.current.keyboard_layout));
        let tick = game.tick();
        game.event(serde_json::json!({"event":"first_run","tick":tick}));
    }
}

/// One frame's menu presses.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Press {
    pub(crate) up: bool,
    pub(crate) down: bool,
    pub(crate) left: bool,
    pub(crate) right: bool,
    pub(crate) decide: bool,
    /// The decide input is still held (the capture waits for its release).
    decide_held: bool,
    pub(crate) back: bool,
    delete: bool,
    pub(crate) insert: bool,
    /// What opens the overlay: Esc, the pad's Square.
    esc: bool,
    square: bool,
    /// A scripted key for the capture (DirectInput code, 0x1000 + mouse n).
    code: Option<u32>,
    /// The direction above came from the held repeat, not a new press:
    /// the list handler stops at either end on it (FUN_140507100 sets
    /// list+0x18 there, and only a new press moves on).
    pub(crate) repeat: bool,
}

/// `KH2RW_GAME_SETTINGS=<tick>:<press>,...` (presses `open` or `esc`,
/// `square`, `up`, `down`, `left`, `right`, `decide`, `back`, `delete`,
/// `insert`, and `key=<code>` for a key the capture sees as newly pressed,
/// e.g. `key=0x10` for Q): an unattended run's presses on the field's
/// tick.
fn scripted(tick: u64, next: &mut usize) -> Option<Press> {
    static SCRIPT: std::sync::OnceLock<Vec<(u64, String)>> = std::sync::OnceLock::new();
    let script = SCRIPT
        .get_or_init(|| parse_script(&std::env::var("KH2RW_GAME_SETTINGS").unwrap_or_default()));
    // One entry a frame, each once, as soon as its tick has come.
    let what = script.get(*next).filter(|(t, _)| *t <= tick)?;
    *next += 1;
    press_named(&what.1)
}

pub(crate) fn parse_script(text: &str) -> Vec<(u64, String)> {
    text.split(',')
        .filter_map(|p| {
            let (t, what) = p.split_once(':')?;
            Some((t.trim().parse().ok()?, what.trim().to_owned()))
        })
        .collect()
}

pub(crate) fn press_named(what: &str) -> Option<Press> {
    let mut p = Press::default();
    match what {
        "up" => p.up = true,
        "down" => p.down = true,
        "left" => p.left = true,
        "right" => p.right = true,
        "decide" => p.decide = true,
        "back" => p.back = true,
        "delete" => p.delete = true,
        "insert" => p.insert = true,
        "open" | "esc" => {
            p.esc = true;
            p.back = true;
        }
        "square" => p.square = true,
        _ => {
            let code = what.strip_prefix("key=")?;
            let code = match code.strip_prefix("0x") {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => code.parse().ok()?,
            };
            p.code = Some(code);
        }
    }
    Some(p)
}

pub(crate) fn presses(
    keys: &ButtonInput<KeyCode>,
    mouse: &ButtonInput<MouseButton>,
    pads: &[&Gamepad],
    controls: &Controls,
    repeat: &mut Repeat,
) -> Press {
    let k = |c: &[KeyCode]| keys.any_just_pressed(c.iter().copied());
    let mut p = Press {
        up: k(&[KeyCode::ArrowUp, KeyCode::KeyW]),
        down: k(&[KeyCode::ArrowDown, KeyCode::KeyS]),
        left: k(&[KeyCode::ArrowLeft, KeyCode::KeyA]),
        right: k(&[KeyCode::ArrowRight, KeyCode::KeyD]),
        decide: k(&[KeyCode::Enter, KeyCode::NumpadEnter]),
        decide_held: keys.any_pressed([KeyCode::Enter, KeyCode::NumpadEnter]),
        back: k(&[KeyCode::Escape, KeyCode::Backspace]),
        delete: k(&[KeyCode::Delete]),
        insert: k(&[KeyCode::Insert]),
        esc: k(&[KeyCode::Escape]),
        // The keys bound to Square reach the exe's pad word too.
        square: controls.bindings.slots[4]
            .iter()
            .any(|&c| input::just_pressed(c, keys, mouse)),
        code: None,
        repeat: false,
    };
    // Confirm (record +0x1e): Circle decides and Cross cancels when set
    // (COkButton -> FUN_1404ebe90 / FUN_1404ebe20).
    let (ok, no) = if controls.bindings.swap_confirm {
        (GamepadButton::East, GamepadButton::South)
    } else {
        (GamepadButton::South, GamepadButton::East)
    };
    for pad in pads {
        let j = |b| pad.just_pressed(b);
        p.up |= j(GamepadButton::DPadUp);
        p.down |= j(GamepadButton::DPadDown);
        p.left |= j(GamepadButton::DPadLeft);
        p.right |= j(GamepadButton::DPadRight);
        p.decide |= j(ok);
        p.decide_held |= pad.pressed(ok);
        p.back |= j(no);
        p.delete |= j(GamepadButton::Select);
        p.insert |= j(GamepadButton::Start);
        p.square |= j(GamepadButton::West);
    }
    // The held directions (arrows and WASD reach the overlay through the
    // same pad word as the d-pad) and their repeat.
    const DIRS: [([KeyCode; 2], GamepadButton); 4] = [
        ([KeyCode::ArrowUp, KeyCode::KeyW], GamepadButton::DPadUp),
        ([KeyCode::ArrowDown, KeyCode::KeyS], GamepadButton::DPadDown),
        ([KeyCode::ArrowLeft, KeyCode::KeyA], GamepadButton::DPadLeft),
        (
            [KeyCode::ArrowRight, KeyCode::KeyD],
            GamepadButton::DPadRight,
        ),
    ];
    let held = DIRS.map(|(k, b)| keys.any_pressed(k) || pads.iter().any(|pad| pad.pressed(b)));
    let pressed = [p.up, p.down, p.left, p.right];
    let rep = repeat.step(held, pressed);
    if pressed == [false; 4] && rep != [false; 4] {
        [p.up, p.down, p.left, p.right] = rep;
        p.repeat = true;
    }
    p
}
/// A page's rows: label, value (None: a row that opens or acts).
fn rows(page: Page, s: &Settings, keys: Option<&KeyConfig>) -> Vec<(String, Option<String>)> {
    let v = |label: &str, value: String| (label.to_owned(), Some(value));
    match page {
        Page::Main => MAIN.iter().map(|m| (m.to_string(), None)).collect(),
        // Screen Mode, Display Resolution, Frame Rate and Refresh Rate
        // open their panels (`choices`).
        Page::Display => vec![
            v("Screen Mode", DISPLAY_MODES[s.display as usize].into()),
            v(
                "Display Resolution",
                choices::resolution_text(choices::resolution(s)),
            ),
            v("Frame Rate", s.frame_cap.to_string()),
            v(
                "Refresh Rate",
                if s.vsync { "V-Sync" } else { "Free" }.into(),
            ),
            // These two open their pages (`pages`); the strength is on the
            // Colorblind page.
            v("Display Brightness", s.screen_brightness.to_string()),
            v("Colorblind", VISION_TYPES[s.vision_type as usize].into()),
        ],
        Page::Sound => vec![
            v("Master Volume", s.master_volume.to_string()),
            v("BGM", s.music_volume.to_string()),
            v("Sound Effects", s.effects_volume.to_string()),
            v("Voices", s.voice_volume.to_string()),
        ],
        Page::Gamepad => vec![
            ("Confirm".into(), None),
            v(
                "Button Icons",
                match s.button_icons {
                    0 => "Auto".into(),
                    n => format!("Type {n}"),
                },
            ),
            ("Button Calibration".into(), None),
        ],
        Page::Keyboard => vec![
            v(
                "Keyboard Layout",
                key_config::LAYOUTS[s.keyboard_layout as usize].into(),
            ),
            ("Key Configuration".into(), None),
            v("Mouse Sensitivity", s.camera_speed.to_string()),
        ],
        Page::Caution => Vec::new(),
        Page::Keys => key_config::ROWS
            .iter()
            .enumerate()
            .map(|(i, (label, _))| {
                let [main, sub] = keys.map_or([0, 0], |k| k.cells[i]);
                (
                    label.to_string(),
                    Some(format!(
                        "{} / {}",
                        key_config::key_name_in(main, s.keyboard_layout),
                        key_config::key_name_in(sub, s.keyboard_layout)
                    )),
                )
            })
            .collect(),
    }
}

/// Left (-1) or right (+1) on a page row: the new settings, or None at a
/// limit or on a row without a value. Only Button Icons changes on its row
/// (its own page, CButtonIcon, is not built [rewrite]); the exe's other
/// rows open panels or slider edits (`choices`).
fn step(page: Page, row: usize, s: &Settings, d: i32) -> Option<Settings> {
    let mut n = s.clone();
    let bump = |v: i32, lo: i32, hi: i32| (v + d).clamp(lo, hi);
    match (page, row) {
        (Page::Gamepad, 1) => n.button_icons = bump(n.button_icons as i32, 0, 3) as u8,
        _ => return None,
    }
    (n != *s).then_some(n)
}

/// The DirectInput codes newly pressed this frame (key capture).
fn new_codes(keys: &ButtonInput<KeyCode>, mouse: &ButtonInput<MouseButton>) -> Vec<u32> {
    let mut out: Vec<u32> = (1..0x100)
        .filter(|&c| dik_key(c).is_some_and(|k| keys.just_pressed(k)))
        .collect();
    for (n, b) in [
        MouseButton::Left,
        MouseButton::Right,
        MouseButton::Middle,
        MouseButton::Back,
        MouseButton::Forward,
    ]
    .into_iter()
    .enumerate()
    {
        if mouse.just_pressed(b) {
            out.push(0x1000 + n as u32);
        }
    }
    out
}

/// What the overlay needs from the part it opens over: the part's tick
/// (the pages' waits and an unattended run's script count it), whether the
/// run is unattended, the game folder (the menus' art) and its log.
pub trait Host {
    fn tick(&self) -> u64;
    fn unattended(&self) -> bool;
    fn root(&self) -> Option<std::path::PathBuf>;
    fn event(&mut self, value: serde_json::Value);
}

impl Host for crate::test_room::Game {
    fn tick(&self) -> u64 {
        self.tick
    }

    fn unattended(&self) -> bool {
        self.unattended.autoplay.is_some()
    }

    fn root(&self) -> Option<std::path::PathBuf> {
        self.save.args.first().cloned()
    }

    fn event(&mut self, value: serde_json::Value) {
        crate::test_room::Game::event(self, value);
    }
}

/// Opens where the game allows it (the camp's top page), runs the pages,
/// and keeps the settings, the filter and the controls in step.
#[allow(clippy::too_many_arguments)]
pub fn tick(
    mut gs: ResMut<GameSettings>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    pads: Query<(&Gamepad, Option<&Name>)>,
    settings: Option<ResMut<SettingsRes>>,
    mut controls: ResMut<Controls>,
    mut filter: ResMut<ScreenFilterSettings>,
    mut game: ResMut<crate::test_room::Game>,
    mut camp: Option<ResMut<crate::test_room::CampRes>>,
) {
    let Some(mut settings) = settings else { return };
    // The camp's Settings screen asked for the Keyboard page (its Keyboard
    // Setup row): the overlay opens straight on it [rewrite].
    let keyboard = camp
        .as_mut()
        .and_then(|c| c.open.as_mut())
        .is_some_and(|m| std::mem::take(&mut m.keyboard_request));
    if keyboard && !gs.open {
        open(&mut gs, &settings, &mut *game);
        gs.main_cursor = MAIN_KEYBOARD;
        to_page(&mut gs, Page::Keyboard, 0);
    }
    // FUN_14014eb70: Esc or Square, where DAT_14079cee0 allows it.
    let allowed = camp.as_ref().is_some_and(|c| {
        c.open.as_ref().is_some_and(|m| m.top_page_up())
            && c.shop.is_none()
            && c.world_menu.is_none()
            && c.journal.is_none()
            && c.curtain.is_none()
    });
    let input = Input {
        keys: &keys,
        mouse: &mouse,
        pads: pads.iter().map(|(g, _)| g).collect(),
        pad_names: pads
            .iter()
            .map(|(_, n)| n.map(|n| n.as_str().to_owned()).unwrap_or_default())
            .collect(),
    };
    run(
        &mut gs,
        &input,
        &mut settings,
        &mut controls,
        &mut filter,
        &mut *game,
        allowed,
    );
}

/// This frame's devices.
pub(crate) struct Input<'a> {
    pub keys: &'a ButtonInput<KeyCode>,
    pub mouse: &'a ButtonInput<MouseButton>,
    pub pads: Vec<&'a Gamepad>,
    /// The pads' names (Button Calibration keeps its maps by them).
    pub pad_names: Vec<String>,
}

/// One frame of the overlay over any part: opens it when `allowed` and Esc
/// or Square is pressed, then runs what is open. True when it holds the
/// screen after this frame.
pub(crate) fn run(
    gs: &mut GameSettings,
    input: &Input,
    settings: &mut SettingsRes,
    controls: &mut Controls,
    filter: &mut ScreenFilterSettings,
    game: &mut dyn Host,
    allowed: bool,
) -> bool {
    sync(settings, filter);
    sync_controls(settings, controls);
    // An unattended run reads its script once a frame on the part's tick
    // (the part under the overlay keeps counting).
    let p = if game.unattended() {
        scripted(game.tick(), &mut gs.script_next).unwrap_or_default()
    } else {
        presses(
            input.keys,
            input.mouse,
            &input.pads,
            controls,
            &mut gs.repeat,
        )
    };
    if !gs.open {
        if (p.esc || p.square) && allowed {
            open(gs, settings, game);
        }
        return gs.open;
    }
    if gs.first.is_some() {
        first_run::tick(gs, &p, settings, controls, game);
    } else {
        frame(gs, &p, input, settings, controls, game);
    }
    sync(settings, filter);
    gs.open
}

/// Opens the overlay on its main list (state 10: se7777 #3).
fn open(gs: &mut GameSettings, settings: &SettingsRes, game: &mut dyn Host) {
    load_art(gs, settings, &*game);
    gs.open = true;
    gs.last_tick = game.tick();
    gs.page = Some(Page::Main);
    gs.cursor = gs.main_cursor;
    gs.scroll = 0;
    gs.panel = None;
    gs.edit = None;
    gs.menu.new_screen();
    gs.menu.play(Cue::Open);
    let tick = game.tick();
    game.event(serde_json::json!({"event":"game_settings_open","tick":tick}));
}

/// Starts reading the menus' art, with the pages' pictures, the icon font
/// and the menus' text (the extras).
fn load_art(gs: &mut GameSettings, settings: &SettingsRes, game: &dyn Host) {
    if let Some(root) = game.root() {
        gs.menu.extras = true;
        gs.menu.load(&root, Some(&settings.current.language));
    }
}

/// One frame of the open overlay: a question, a page on its own layout,
/// the capture, or the lists.
fn frame(
    gs: &mut GameSettings,
    p: &Press,
    input: &Input,
    settings: &mut SettingsRes,
    controls: &mut Controls,
    game: &mut dyn Host,
) {
    let page = gs.page.unwrap_or(Page::Main);
    let frames = game.tick().saturating_sub(gs.last_tick).min(8) as u8;
    gs.last_tick = game.tick();
    if page == Page::Keys {
        let on = gs.keys.as_ref().is_some_and(KeyConfig::warning);
        for _ in 0..frames {
            gs.band.step(on);
        }
    }
    // A question takes the presses first.
    if let Some((ask, yes)) = gs.ask {
        if p.left || p.right || p.up || p.down {
            gs.ask = Some((ask, !yes));
            gs.menu.play(Cue::Cursor);
        } else if p.back {
            gs.ask = None;
            gs.menu.play(Cue::Back);
        } else if p.decide {
            gs.ask = None;
            gs.menu.play(Cue::Decide);
            if yes {
                answer(gs, ask, settings, controls, game);
            } else if ask == Ask::SaveKeys {
                // No: leave without saving.
                to_page(gs, Page::Keyboard, 1);
            }
        }
        return;
    }
    // Button Calibration holds the screen while it is up.
    if gs.calibration.is_some() {
        let tick = game.tick();
        if let Some(e) = calibration::tick(gs, p, input, settings, frames, tick) {
            game.event(e);
        }
        return;
    }
    // A page on its own layout, then the list's wait after it.
    let was = gs.sub.map(|s| s.kind);
    if pages::tick(gs, p, settings, controls, frames) {
        page_event(game, was, gs, &settings.current);
        return;
    }
    // A choice panel or a slider edit.
    if gs.panel.is_some() || gs.edit.is_some() {
        choices::tick(gs, p, settings, controls, game, frames);
        return;
    }
    if gs.hold > 0 {
        gs.hold = gs.hold.saturating_sub(frames);
        return;
    }
    // Key Configuration's capture.
    if page == Page::Keys
        && let Some(stage) = gs.capture
    {
        let new = match p.code {
            Some(code) => vec![code],
            None if game.unattended() => Vec::new(),
            None => new_codes(input.keys, input.mouse),
        };
        let tick = game.tick();
        if let Some(e) = capture_frame(gs, stage, p, &new, tick) {
            game.event(e);
        }
        return;
    }
    let count = rows(page, &settings.current, gs.keys.as_ref()).len();
    // The list handler wraps from either end (FUN_140507100); a held
    // repeat stops there.
    if (p.up || p.down) && count > 1 {
        if let Some(row) = choices::list_step(gs.cursor, count, p.down, p.repeat) {
            gs.cursor = row;
            gs.menu.play(Cue::Cursor);
        }
    } else if p.insert && page == Page::Sound {
        // CSoundMenu state 3: Insert asks only off the defaults (0x35810a).
        if choices::volumes_off_default(&settings.current) {
            gs.ask = Some((Ask::RestoreVolumes, false));
        }
    } else if p.left || p.right {
        let d = if p.right { 1 } else { -1 };
        if page == Page::Keys {
            let col = if p.right { 1 } else { 0 };
            if col != gs.column {
                gs.column = col;
                gs.menu.play(Cue::Cursor);
            }
        } else if let Some(n) = step(page, gs.cursor, &settings.current, d) {
            // The value previews at once (FUN_14051a3f0 / FUN_140125d00).
            settings.current = n;
            gs.menu.play(Cue::Cursor);
        }
    } else if p.delete && page == Page::Keys {
        // Delete (DIK 0xd3 / the pad's Select): se7777 #1, silent on a
        // locked cell.
        if gs
            .keys
            .as_mut()
            .is_some_and(|k| k.clear(gs.cursor, gs.column))
        {
            gs.menu.play(Cue::Cursor);
            if let Some(e) = key_event("key_config_delete", gs, None, game.tick()) {
                game.event(e);
            }
        }
    } else if p.insert && page == Page::Keys {
        // Insert (DIK 0xd2 / the pad's Start) asks only off the defaults.
        let layout = settings.current.keyboard_layout;
        if gs.keys.as_ref().is_some_and(|k| k.restore_asks(layout)) {
            gs.ask = Some((Ask::RestoreKeys, true));
        }
    } else if p.decide {
        decide(gs, page, settings, controls);
        page_event(game, was, gs, &settings.current);
        if let Some(url) = gs.url.take() {
            open_site(&url, game);
        }
    } else if p.back {
        back(gs, page, settings);
    }
}

/// One frame of the capture: the waits around it, then one new key into
/// the waiting cell (FUN_140521ab0), or the cancel input. A log line when a
/// key went in.
fn capture_frame(
    gs: &mut GameSettings,
    stage: Stage,
    p: &Press,
    new: &[u32],
    tick: u64,
) -> Option<serde_json::Value> {
    let mut event = None;
    gs.capture = match stage {
        Stage::Arm(n) if n > 1 => Some(Stage::Arm(n - 1)),
        Stage::Arm(_) if p.decide_held => Some(Stage::Arm(0)),
        Stage::Arm(_) => Some(Stage::Listen),
        Stage::Settle(n) if n > 1 => Some(Stage::Settle(n - 1)),
        Stage::Settle(_) => None,
        Stage::Listen => match key_config::capture(new, p.back) {
            key_config::Capture::Wait => Some(Stage::Listen),
            key_config::Capture::Cancel => {
                gs.menu.play(Cue::Back);
                Some(Stage::Settle(CAPTURE_WAIT))
            }
            key_config::Capture::Take(code) => {
                let (row, col) = (gs.cursor, gs.column);
                if gs.keys.as_mut().is_some_and(|k| k.assign(row, col, code)) {
                    gs.menu.play(Cue::Decide);
                    event = key_event("key_config_assign", gs, Some(code), tick);
                    Some(Stage::Settle(CAPTURE_WAIT))
                } else {
                    Some(Stage::Listen)
                }
            }
        },
    };
    event
}

/// Before You Stream...'s decide: the site in the player's browser
/// (FUN_140122370 calls ShellExecuteA "open" with the address). An
/// unattended run only logs it.
fn open_site(url: &str, game: &mut dyn Host) {
    let opened = !game.unattended() && url.starts_with("https://") && {
        #[cfg(windows)]
        let child = std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", url])
            .spawn();
        #[cfg(not(windows))]
        let child = std::process::Command::new("xdg-open").arg(url).spawn();
        child.is_ok()
    };
    let tick = game.tick();
    game.event(
        serde_json::json!({"event":"before_you_stream_open","tick":tick,
        "url":url,"opened":opened}),
    );
}

/// A log line when a page on its own layout opens or closes, with the
/// values it holds (unattended checks read it).
fn page_event(game: &mut dyn Host, was: Option<pages::Kind>, gs: &GameSettings, s: &Settings) {
    let now = gs.sub.map(|s| s.kind);
    if now == was {
        return;
    }
    let tick = game.tick();
    game.event(serde_json::json!({"event":"game_settings_page","tick":tick,
        "open":now.map(|k| format!("{k:?}")),"closed":was.map(|k| format!("{k:?}")),
        "brightness":s.screen_brightness,"vision_type":s.vision_type,
        "vision_severity":s.vision_severity,"keyboard_layout":s.keyboard_layout}));
}

/// A log line with the page's table (unattended checks read it).
fn key_event(
    what: &str,
    gs: &GameSettings,
    code: Option<u32>,
    tick: u64,
) -> Option<serde_json::Value> {
    let k = gs.keys.as_ref()?;
    Some(serde_json::json!({"event":what,"tick":tick,"row":gs.cursor,
        "column":gs.column,"code":code,"cells":k.cells,"leave":format!("{:?}",k.leave()),
        "warning":k.warning()}))
}
fn sync(settings: &SettingsRes, filter: &mut ScreenFilterSettings) {
    let f = settings.current.screen_filter();
    if filter.0 != f {
        filter.0 = f;
    }
}

/// The main list's Keyboard row.
const MAIN_KEYBOARD: usize = 3;

/// The camp's Settings screen changes Confirm and Mouse Sensitivity in the
/// saved key table; the controls follow it, and the settings learn the
/// controls' table (`Settings::bound`) to start such a change from.
fn sync_controls(settings: &mut SettingsRes, controls: &mut Controls) {
    if let Some(k) = &settings.current.keys {
        let b = &controls.bindings;
        let swap = k.swap_confirm.filter(|&v| v != b.swap_confirm);
        let sensitivity = k
            .sensitivity
            .map(|v| v.min(40))
            .filter(|&v| v != b.sensitivity);
        if let Some(v) = swap {
            controls.bindings.swap_confirm = v;
        }
        if let Some(v) = sensitivity {
            controls.bindings.sensitivity = v;
        }
    }
    let bound = SavedKeys::of(&controls.bindings);
    if settings.current.bound.as_ref() != Some(&bound) {
        settings.current.bound = Some(bound);
    }
}

fn to_page(gs: &mut GameSettings, page: Page, cursor: usize) {
    gs.page = Some(page);
    gs.cursor = cursor;
    gs.scroll = 0;
    gs.menu.new_screen();
}

/// The choice panel a page row opens (CDisplayMenu cases 0 / 2 / 3 of
/// the exe's rows, CGamePadMenu case 0).
fn panel_of(page: Page, row: usize) -> Option<choices::Choice> {
    use choices::Choice;
    match (page, row) {
        (Page::Display, 0) => Some(Choice::ScreenMode),
        (Page::Display, 1) => Some(Choice::Resolution),
        (Page::Display, 2) => Some(Choice::FrameRate),
        (Page::Display, 3) => Some(Choice::Refresh),
        (Page::Gamepad, 0) => Some(Choice::Confirm),
        _ => None,
    }
}

/// The slider a page row edits (CSoundMenu, CKeyboardMenu case 2).
fn slider_of(page: Page, row: usize) -> Option<choices::Slider> {
    use choices::Slider;
    match (page, row) {
        (Page::Sound, row) => Some(Slider::Volume(row)),
        (Page::Keyboard, 2) => Some(Slider::Sensitivity),
        _ => None,
    }
}

fn decide(gs: &mut GameSettings, page: Page, settings: &mut SettingsRes, controls: &Controls) {
    if let Some(choice) = panel_of(page, gs.cursor) {
        gs.menu.play(Cue::Decide);
        gs.panel = Some(choices::Panel::open(choice, &settings.current, controls));
        // The panel's light is placed without a glide (FUN_140505c30, 1).
        gs.menu.cursor_at_rest();
        return;
    }
    if let Some(slider) = slider_of(page, gs.cursor) {
        gs.menu.play(Cue::Decide);
        gs.edit = Some(choices::Edit::open(slider, &settings.current, controls));
        return;
    }
    match page {
        Page::Main => {
            gs.main_cursor = gs.cursor;
            match lists::page_of(gs.cursor) {
                Some(p) => {
                    gs.menu.play(Cue::Decide);
                    gs.before = Some(settings.current.clone());
                    to_page(gs, p, 0);
                }
                None => {
                    gs.ask = Some((Ask::Quit, false));
                    gs.menu.play(Cue::Decide);
                }
            }
        }
        // CCautionMenu state 3: se7777 #2, the address row's anim 5, the
        // browser opens the site (FUN_140122370: ShellExecuteA "open"), 24
        // frames (0x41c00000) before the page takes input again.
        Page::Caution => {
            gs.menu.play(Cue::Decide);
            gs.hold = CAUTION_WAIT;
            gs.url = Some(lists::caution_address(gs.menu.art.as_ref()));
        }
        // Display Brightness and Colorblind open their pages (CDisplayMenu
        // cases 0x11 / 0x14), Keyboard Layout its panel (CKeyboardMenu
        // case 5).
        Page::Display if matches!(gs.cursor, 4 | 5) => {
            gs.menu.play(Cue::Decide);
            let kind = if gs.cursor == 4 {
                pages::Kind::Brightness
            } else {
                pages::Kind::Filter
            };
            gs.sub = Some(pages::Sub::open(kind, &settings.current));
        }
        Page::Keyboard if gs.cursor == 0 => {
            gs.menu.play(Cue::Decide);
            gs.sub = Some(pages::Sub::open(pages::Kind::Layout, &settings.current));
            // CKeyboardType makes a light cursor of its own (no glide).
            gs.menu.cursor_at_rest();
        }
        Page::Keyboard if gs.cursor == 1 => {
            gs.menu.play(Cue::Decide);
            gs.keys = None;
            to_page(gs, Page::Keys, 0);
            gs.column = 0;
            gs.band = pages::Band::default();
        }
        // CGamePadMenu's Button Calibration row opens CPadCalibration.
        Page::Gamepad if gs.cursor == 2 => {
            gs.menu.play(Cue::Decide);
            gs.calibration = Some(calibration::Calibration::open());
        }
        Page::Keys => {
            let (_, function) = key_config::ROWS[gs.cursor];
            if key_config::locks(function) & (1 << gs.column) != 0 {
                gs.menu.play(Cue::Refused);
            } else {
                gs.menu.play(Cue::Decide);
                gs.capture = Some(Stage::Arm(CAPTURE_WAIT));
            }
        }
        // Decide commits the page and saves (CSaveTask).
        _ => {
            gs.menu.play(Cue::Decide);
            settings.save_if_changed();
            gs.before = None;
            to_page(gs, Page::Main, gs.main_cursor);
        }
    }
}

fn back(gs: &mut GameSettings, page: Page, settings: &mut SettingsRes) {
    match page {
        Page::Main => {
            gs.open = false;
            gs.page = None;
            gs.menu.play(Cue::Back);
        }
        // CCautionMenu state 3: se7777 #4, back to the main list.
        Page::Caution => {
            gs.menu.play(Cue::Back);
            gs.before = None;
            to_page(gs, Page::Main, gs.main_cursor);
        }
        Page::Keys => match gs.keys.as_ref().map_or(Leave::Close, |k| k.leave()) {
            Leave::Close => {
                gs.menu.play(Cue::Back);
                to_page(gs, Page::Keyboard, 1);
            }
            Leave::Save | Leave::SaveUnassigned => gs.ask = Some((Ask::SaveKeys, true)),
            Leave::CannotSave => gs.ask = Some((Ask::LeaveKeys, false)),
        },
        // Cancel puts the page's values back.
        _ => {
            gs.menu.play(Cue::Back);
            if let Some(b) = gs.before.take() {
                settings.current = b;
            }
            to_page(gs, Page::Main, gs.main_cursor);
        }
    }
}

fn answer(
    gs: &mut GameSettings,
    ask: Ask,
    settings: &mut SettingsRes,
    controls: &mut Controls,
    game: &mut dyn Host,
) {
    match ask {
        Ask::Quit => gs.quit = true,
        Ask::SaveKeys => {
            if let Some(k) = gs.keys.take() {
                k.apply(&mut controls.bindings);
                save_keys(settings, controls, game);
            }
            to_page(gs, Page::Keyboard, 1);
        }
        Ask::LeaveKeys => {
            gs.keys = None;
            to_page(gs, Page::Keyboard, 1);
        }
        // Restore (state 9, choice 3): the defaults, saved at once; the page
        // stays.
        Ask::RestoreKeys => {
            let layout = settings.current.keyboard_layout;
            gs.keys = Some(KeyConfig::defaults(layout));
            let defaults = key_config::defaults_for(layout);
            controls.bindings.slots = defaults.slots;
            controls.bindings.camera = defaults.camera;
            save_keys(settings, controls, game);
        }
        // FUN_14051f0c0, then the save (state 6).
        Ask::Layout(layout) => {
            set_layout(layout, settings, controls);
            settings.save_if_changed();
            if gs.before.is_some() {
                gs.before = Some(settings.current.clone());
            }
        }
        Ask::RestoreVolumes => choices::restore_volumes(gs, settings),
        Ask::RestoreSensitivity => choices::restore_sensitivity(gs, settings, controls, game),
    }
}

/// The save (FUN_140506d90 rebuilds the bindings, CSaveTask writes the
/// file): the rewrite's settings, and a measuring run's config copy.
fn save_keys(settings: &mut SettingsRes, controls: &Controls, game: &mut dyn Host) {
    settings.current.keys = Some(SavedKeys::of(&controls.bindings));
    settings.save_if_changed();
    let layout = settings.current.keyboard_layout;
    let copy = crate::pc_controls::save_keys(&controls.bindings, layout);
    if let Err(e) = &copy {
        eprintln!("Key Configuration: {e}");
    }
    let tick = game.tick();
    game.event(serde_json::json!({"event":"key_config_saved","tick":tick,
        "config_copy":matches!(copy, Ok(Some(_))),"slots":controls.bindings.slots,
        "camera":controls.bindings.camera}));
}
/// CKeyboardType: a new layout over custom keys asks first; otherwise it
/// takes effect at once (FUN_14051f0c0).
fn change_layout(
    gs: &mut GameSettings,
    layout: u8,
    settings: &mut SettingsRes,
    controls: &mut Controls,
) {
    let custom = settings.current.keys.as_ref().is_some_and(|_| {
        !KeyConfig::from_bindings(&controls.bindings).is_default(settings.current.keyboard_layout)
    });
    if custom {
        gs.ask = Some((Ask::Layout(layout), false));
    } else {
        // FUN_14051f270 state 1: se7777 #2, the layout, the save.
        gs.menu.play(Cue::Decide);
        set_layout(layout, settings, controls);
        settings.save_if_changed();
    }
}

/// FUN_14051f0c0 + FUN_1405064b0: the layout, and every key back to the
/// defaults with its movement keys.
fn set_layout(layout: u8, settings: &mut SettingsRes, controls: &mut Controls) {
    settings.current.keyboard_layout = layout;
    let defaults = key_config::defaults_for(layout);
    controls.bindings.slots = defaults.slots;
    controls.bindings.camera = defaults.camera;
    settings.current.keys = Some(SavedKeys::of(&controls.bindings));
}

/// Draws the overlay over everything else.
pub fn draw(
    mut gs: ResMut<GameSettings>,
    mut frame: ResMut<Ui2dFrame>,
    mut images: ResMut<Assets<Image>>,
    settings: Option<Res<SettingsRes>>,
    controls: Res<Controls>,
    time: Res<Time>,
) {
    let gs = &mut *gs;
    if !gs.open {
        return;
    }
    let Some(settings) = settings else { return };
    if gs.paint.is_none() {
        match Paint::new(&mut images, &mut frame) {
            Ok(p) => gs.paint = Some(p),
            Err(e) => {
                eprintln!("Game Settings drawing unavailable: {e}");
                gs.open = false;
                return;
            }
        }
    }
    let f = &mut *frame;
    if !gs.menu.ready(&mut images, f) {
        return;
    }
    gs.menu.advance(time.delta_secs().min(0.1));
    // The first run's question alone (the menu's own layouts are not made
    // until it has gone).
    if let Some(m) = gs.first {
        first_run::draw(&mut gs.menu, f, &m);
        if let Some(p) = gs.paint.as_mut() {
            p.flush(&mut images, f);
        }
        return;
    }
    let page = gs.page.unwrap_or(Page::Main);
    let sub = gs.sub;
    // The brightness and colour pages and Key Configuration take the
    // list's place; the list goes first (anim 2, FUN_1404f9280).
    let list_hidden = page == Page::Keys || sub.is_some_and(|s| s.hides_list());
    let list_anim = if sub.is_some_and(|s| s.kind != pages::Kind::Layout) {
        2
    } else {
        1
    };
    let view = lists::View::of(gs, list_anim, &controls);
    let custom =
        !KeyConfig::from_bindings(&controls.bindings).is_default(settings.current.keyboard_layout);
    let menu = &mut gs.menu;
    for id in [101u16, 102] {
        menu.node(
            f,
            collection_menu::KEEP + u32::from(id),
            Sheet::Settings,
            (100, id),
            1,
            None,
        );
    }
    // Layout 100's picture held at the main cursor's row (FUN_1404f9180).
    menu.node_at(
        f,
        collection_menu::KEEP + 103,
        Sheet::Settings,
        (100, 103),
        (4, Some(view.main.min(5) as f32)),
        None,
    );
    let mut cursor_at = None;
    if !list_hidden {
        cursor_at = lists::draw(menu, f, &view, &settings.current, custom);
    }
    if page == Page::Keys
        && let Some(keys) = gs.keys.as_ref()
    {
        gs.scroll = pages::key_top(gs.scroll, gs.cursor);
        let capturing = matches!(gs.capture, Some(Stage::Arm(_) | Stage::Listen));
        pages::draw_keys(
            menu,
            f,
            keys,
            (gs.cursor, gs.column, gs.scroll),
            capturing,
            &gs.band,
            settings.current.keyboard_layout,
        );
    }
    if let Some(sub) = &sub {
        pages::draw(menu, f, sub, &settings.current, &controls);
    }
    if let Some(panel) = &gs.panel {
        choices::draw(menu, f, panel, &settings.current, &controls);
    }
    if let Some(c) = &gs.calibration {
        calibration::draw(menu, f, c);
    }
    let Some(art) = &menu.art else { return };
    let hints = match page {
        Page::Main => Some("Enter  Decide      Esc  Close"),
        // The pages show their own key help.
        _ if list_hidden && page != Page::Keys => None,
        Page::Keys => {
            Some("Enter  Assign      Delete  Unassign      Insert  Defaults      Esc  Back")
        }
        Page::Caution => Some("Enter  Decide      Esc  Back"),
        _ => Some("Left/Right  Change      Enter  Confirm      Esc  Cancel"),
    };
    if let Some(hints) = hints {
        art.text(f, hints, [470., 208.], 12., 6, [1.; 4], 1);
    }
    match gs.ask {
        // The question's light sits on its button (the light sequence 101
        // without the page cursor's glide [rewrite]).
        Some((ask, yes)) => {
            // The menus' own words (set 53), the rewrite's when not read.
            let text = art.message(ask.key(), ask.text()).to_owned();
            if let Some(at) = question(menu, f, &text, yes) {
                menu.sequence(f, KEY_ASK + 1, Sheet::Settings, 101, 0, at, None, [1.; 4]);
            }
        }
        None => {
            // A page's own cursor replaces the list's (FUN_140505820).
            if sub.is_none()
                && let Some(at) = cursor_at
            {
                menu.light_cursor(f, KEY_CURSOR, at);
            }
        }
    }
    if let Some(p) = gs.paint.as_mut() {
        p.flush(&mut images, f);
    }
}

/// The yes/no window (layout 650, FUN_14050fbb0's question): the screen
/// dim (node 0), the window (651), the message (661), Yes (663, left) and
/// No (662), each button's light point (683 / 684). Returns where the
/// light cursor goes.
/// `question` with the light on the chosen button, as the overlay draws
/// its own questions.
pub(crate) fn ask_window(menu: &mut CollectionMenu, f: &mut Ui2dFrame, text: &str, yes: bool) {
    if let Some(at) = question(menu, f, text, yes) {
        menu.sequence(f, KEY_ASK + 1, Sheet::Settings, 101, 0, at, None, [1.; 4]);
    }
}

fn question(
    menu: &mut CollectionMenu,
    f: &mut Ui2dFrame,
    text: &str,
    yes: bool,
) -> Option<[f32; 2]> {
    menu.node(f, KEY_ASK, Sheet::Settings, (650, 0), 1, None);
    let (_, window) = menu.node(f, KEY_ASK + 651, Sheet::Settings, (650, 651), 1, None);
    let (message, _) = menu.node(f, KEY_ASK + 661, Sheet::Settings, (650, 661), 1, window);
    let mut light = None;
    let mut labels = Vec::new();
    for (id, label, on, at) in [(663u16, "Yes", yes, -96.), (662, "No", !yes, 8.)] {
        let anim = if on { 4 } else { 0 };
        let (texts, _) = menu.node(
            f,
            KEY_ASK + u32::from(id),
            Sheet::Settings,
            (650, id),
            anim,
            window,
        );
        if on {
            // 683 / 684 sit at (88, -8) on their button.
            light = Some([at + 88., 46. - 8.]);
        }
        labels.push((texts, label));
    }
    let art = menu.art.as_ref()?;
    let file = art.file(Sheet::Settings);
    let draw = |f: &mut Ui2dFrame, t: &data::l2d_play::DrawText, text: &str, wrap: bool| {
        let slot = t.slot.and_then(|i| file.texts.get(i));
        let mut size = slot.map_or(15., |s| f32::from(s.size));
        let (align, edge) = slot.map_or((3, 0), |s| (s.align, s.edge));
        let mut lines = vec![text.to_owned()];
        if wrap {
            // The window holds three lines (661's placeholder); a longer
            // message is set smaller until it fits [rewrite].
            loop {
                lines = art.wrap(text, size, QUESTION_WIDTH);
                if lines.len() <= QUESTION_LINES || size <= 10. {
                    break;
                }
                size -= 0.5;
            }
        }
        art.text(f, &lines.join("\n"), t.at, size, align, t.color, edge);
    };
    if let Some(t) = message.first() {
        draw(f, t, text, true);
    }
    for (texts, label) in &labels {
        // Yes / No in the menus' words (0x358001 / 0x358002).
        let key = if *label == "Yes" { 0x358001 } else { 0x358002 };
        if let Some(t) = texts.first() {
            draw(f, t, art.message(key, label), false);
        }
    }
    light
}

/// Key Configuration's table comes from the live bindings when its page
/// opens.
pub fn open_keys(
    mut gs: ResMut<GameSettings>,
    controls: Res<Controls>,
    mut game: ResMut<crate::test_room::Game>,
) {
    keys_opened(&mut gs, &controls, &mut *game);
}

/// Key Configuration's table from the live bindings, once its page opens.
pub(crate) fn keys_opened(gs: &mut GameSettings, controls: &Controls, game: &mut dyn Host) {
    if gs.page == Some(Page::Keys) && gs.keys.is_none() {
        gs.keys = Some(KeyConfig::from_bindings(&controls.bindings));
        if let Some(e) = key_event("key_config_open", gs, None, game.tick()) {
            game.event(e);
        }
    }
}
