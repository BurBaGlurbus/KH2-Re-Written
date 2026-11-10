//! The PC version's Game Settings overlay (SettingMenu::CSettingMenu,
//! update FUN_1404f94b0), opened with Esc over the field as on PC.
//!
//! The exe's KH2 list has six rows (table 0x140782a38): Display, Sound,
//! Gamepad, Keyboard, Before You Stream..., Quit Game. Decide opens a page
//! (se7777 #2), Esc or cancel on the list closes it (#4); opening plays #3,
//! the cursor #1 and a refusal #5. Pages preview a value as it changes and
//! commit on decide; cancel puts the old value back.
//!
//! What the pages hold here:
//! - Display: the rewrite's window mode and V-Sync, Display Brightness
//!   (-50..=50, CBrightness) and the Colorblind filter and its strength
//!   (CColorBlindness); the last two drive the final copy
//!   (`visual::screen_filter`).
//! - Sound: master, music and effect volumes (the rewrite's own; it has no
//!   voice bus).
//! - Gamepad: Button Icons (CButtonIcon: Auto or Type 1..3).
//! - Keyboard: Keyboard Layout (CKeyboardType), Key Configuration
//!   (CKeyConfig, `visual::key_config`) and the mouse camera speed.
//! - Quit Game asks "Exit the game?" (0x358108) and leaves.
//!
//! Drawn with the collection's own `setting_1525.l2d` (the launcher's
//! `collection_menu`): the background and title band (layout 100), the frame
//! and panel (layout 150), row buttons (sequence 210) and the light cursor
//! (sequence 101). The exe gives each option its own layout (550, 1020,
//! 250, 300); here every page is the row list with the value beside the row
//! [rewrite layout]. Button Calibration and Before You Stream... are listed
//! but not built (refused). Values live in the rewrite's settings file, not
//! in the collection's config1525.dat.
use crate::launcher::collection_menu::{self, CollectionMenu, Cue, Sheet};
use crate::launcher::paint::Paint;
use crate::test_room::settings_room::SettingsRes;
use bevy::prelude::*;
use visual::input::{Controls, dik_key};
use visual::key_config::{self, KeyConfig, Leave};
use visual::overlay::Ui2dFrame;
use visual::screen_filter::{ScreenFilterSettings, VISION_TYPES};
use visual::settings::{DISPLAY_MODES, SavedKeys, Settings};

/// The settings menu's row anchors (layout 150, nodes 161..167) and pitch.
const ROW_X: f32 = -430.;
const ROW_Y: f32 = -147.;
const ROW_STEP: f32 = 145. / 6.;
/// Rows on screen before the list scrolls.
const ROWS_SHOWN: usize = 13;
/// The light cursor beside a row (0x1401675b0).
const LIGHT_AT: [f32; 2] = [196., -10.];
/// Sequence 210's text slot size.
const TEXT_SIZE: f32 = 14.;
/// Keys of the sequences this screen plays.
const KEY_ROWS: u32 = 1000;
const KEY_NODES: u32 = 2000;
const KEY_CURSOR: u32 = 3000;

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
        }
    }
}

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
    capturing: bool,
    ask: Option<(Ask, bool)>,
    /// Quit Game was confirmed: the room leaves.
    pub quit: bool,
    /// The next scripted press (`KH2RW_GAME_SETTINGS`).
    script_next: usize,
}

impl GameSettings {
    /// The overlay holds the screen and the field stands still.
    pub fn up(&self) -> bool {
        self.open
    }
}

/// One frame's menu presses.
#[derive(Default, Clone, Copy)]
struct Press {
    up: bool,
    down: bool,
    left: bool,
    right: bool,
    decide: bool,
    back: bool,
    delete: bool,
    insert: bool,
}

/// `KH2RW_GAME_SETTINGS=<tick>:<press>,...` (presses `open`, `up`, `down`,
/// `left`, `right`, `decide`, `back`): an unattended run's presses on the
/// field's tick.
fn scripted(tick: u64, next: &mut usize) -> Option<Press> {
    static SCRIPT: std::sync::OnceLock<Vec<(u64, String)>> = std::sync::OnceLock::new();
    let script = SCRIPT.get_or_init(|| {
        std::env::var("KH2RW_GAME_SETTINGS")
            .unwrap_or_default()
            .split(',')
            .filter_map(|p| {
                let (t, what) = p.split_once(':')?;
                Some((t.trim().parse().ok()?, what.trim().to_owned()))
            })
            .collect()
    });
    // One entry a frame, each once, as soon as its tick has come.
    let what = script.get(*next).filter(|(t, _)| *t <= tick)?;
    *next += 1;
    let mut p = Press::default();
    match what.1.as_str() {
        "up" => p.up = true,
        "down" => p.down = true,
        "left" => p.left = true,
        "right" => p.right = true,
        "decide" => p.decide = true,
        "back" | "open" => p.back = true,
        _ => return None,
    }
    Some(p)
}

fn presses(keys: &ButtonInput<KeyCode>, pads: &Query<&Gamepad>) -> Press {
    let k = |c: &[KeyCode]| keys.any_just_pressed(c.iter().copied());
    let mut p = Press {
        up: k(&[KeyCode::ArrowUp, KeyCode::KeyW]),
        down: k(&[KeyCode::ArrowDown, KeyCode::KeyS]),
        left: k(&[KeyCode::ArrowLeft, KeyCode::KeyA]),
        right: k(&[KeyCode::ArrowRight, KeyCode::KeyD]),
        decide: k(&[KeyCode::Enter, KeyCode::NumpadEnter]),
        back: k(&[KeyCode::Escape, KeyCode::Backspace]),
        delete: k(&[KeyCode::Delete]),
        insert: k(&[KeyCode::Insert]),
    };
    for pad in pads {
        let j = |b| pad.just_pressed(b);
        p.up |= j(GamepadButton::DPadUp);
        p.down |= j(GamepadButton::DPadDown);
        p.left |= j(GamepadButton::DPadLeft);
        p.right |= j(GamepadButton::DPadRight);
        p.decide |= j(GamepadButton::South);
        p.back |= j(GamepadButton::East);
        p.delete |= j(GamepadButton::Select);
        p.insert |= j(GamepadButton::Start);
    }
    p
}

/// A page's rows: label, value (None: a row that opens or acts).
fn rows(page: Page, s: &Settings, keys: Option<&KeyConfig>) -> Vec<(String, Option<String>)> {
    let v = |label: &str, value: String| (label.to_owned(), Some(value));
    match page {
        Page::Main => MAIN.iter().map(|m| (m.to_string(), None)).collect(),
        Page::Display => vec![
            v("Screen Mode", DISPLAY_MODES[s.display as usize].into()),
            v(
                "Refresh Rate",
                if s.vsync { "V-Sync" } else { "Free" }.into(),
            ),
            v("Display Brightness", s.screen_brightness.to_string()),
            v("Colorblind", VISION_TYPES[s.vision_type as usize].into()),
            v(
                "Filter Strength",
                if s.vision_type == 0 {
                    "-".into()
                } else {
                    s.vision_severity.to_string()
                },
            ),
        ],
        Page::Sound => vec![
            v("Master Volume", s.master_volume.to_string()),
            v("BGM", s.music_volume.to_string()),
            v("Sound Effects", s.effects_volume.to_string()),
        ],
        Page::Gamepad => vec![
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
        Page::Keys => key_config::ROWS
            .iter()
            .enumerate()
            .map(|(i, (label, _))| {
                let [main, sub] = keys.map_or([0, 0], |k| k.cells[i]);
                (
                    label.to_string(),
                    Some(format!(
                        "{} / {}",
                        key_config::key_name(main),
                        key_config::key_name(sub)
                    )),
                )
            })
            .collect(),
    }
}

/// Left (-1) or right (+1) on a page row: the new settings, or None at a
/// limit or on a row without a value.
fn step(page: Page, row: usize, s: &Settings, d: i32) -> Option<Settings> {
    let mut n = s.clone();
    let bump = |v: i32, lo: i32, hi: i32| (v + d).clamp(lo, hi);
    match (page, row) {
        (Page::Display, 0) => n.display = bump(n.display as i32, 0, 2) as u8,
        (Page::Display, 1) => n.vsync = d > 0,
        (Page::Display, 2) => {
            n.screen_brightness = bump(n.screen_brightness as i32, -50, 50) as i16
        }
        (Page::Display, 3) => n.vision_type = bump(n.vision_type as i32, 0, 3) as u8,
        // The strength row is inert while the filter is off.
        (Page::Display, 4) if n.vision_type > 0 => {
            n.vision_severity = bump(n.vision_severity as i32, 1, 10) as u8
        }
        (Page::Sound, 0) => n.master_volume = bump(n.master_volume as i32, 0, 10) as u8,
        (Page::Sound, 1) => n.music_volume = bump(n.music_volume as i32, 0, 10) as u8,
        (Page::Sound, 2) => n.effects_volume = bump(n.effects_volume as i32, 0, 10) as u8,
        (Page::Gamepad, 0) => n.button_icons = bump(n.button_icons as i32, 0, 3) as u8,
        (Page::Keyboard, 2) => n.camera_speed = bump(n.camera_speed as i32, 1, 10) as u8,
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

/// Opens on Esc, runs the pages, and keeps the settings, the filter and
/// the controls in step.
#[allow(clippy::too_many_arguments)]
pub fn tick(
    mut gs: ResMut<GameSettings>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    pads: Query<&Gamepad>,
    settings: Option<ResMut<SettingsRes>>,
    mut controls: ResMut<Controls>,
    mut filter: ResMut<ScreenFilterSettings>,
    mut game: ResMut<crate::test_room::Game>,
    camp: Option<Res<crate::test_room::CampRes>>,
) {
    let Some(mut settings) = settings else { return };
    let gs = &mut *gs;
    sync(&settings, &mut filter);
    // An unattended run reads its script once per field tick, and the
    // tick goes on while the overlay holds the field (captures count it).
    let unattended = game.autoplay.is_some();
    if unattended && gs.open && !game.capture_pending {
        game.tick += 1;
    }
    let script = if unattended {
        scripted(game.tick, &mut gs.script_next)
    } else {
        None
    };
    let p = if unattended {
        script.unwrap_or_default()
    } else {
        presses(&keys, &pads)
    };
    if !gs.open {
        // Esc over the field, as the PC version's; not over the camp.
        let menu_up = camp.as_ref().is_some_and(|c| c.menu_up());
        let esc = match script {
            Some(s) => s.back,
            None => keys.just_pressed(KeyCode::Escape) && game.autoplay.is_none(),
        };
        if esc && !menu_up {
            if let Some(root) = game.save.args.first() {
                gs.menu.load(root, Some(&settings.current.language));
            }
            gs.open = true;
            gs.page = Some(Page::Main);
            gs.cursor = gs.main_cursor;
            gs.scroll = 0;
            gs.menu.new_screen();
            gs.menu.play(Cue::Open);
        }
        return;
    }
    let page = gs.page.unwrap_or(Page::Main);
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
                answer(gs, ask, &mut settings, &mut controls);
            } else if ask == Ask::SaveKeys {
                // No: leave without saving.
                to_page(gs, Page::Keyboard, 1);
            }
        }
        sync(&settings, &mut filter);
        return;
    }
    // Key Configuration's capture: one newly pressed key.
    if page == Page::Keys && gs.capturing {
        let new = new_codes(&keys, &mouse);
        if new.contains(&0x01) {
            gs.capturing = false;
            gs.menu.play(Cue::Back);
        } else if let Some(code) = key_config::captured(&new)
            && let Some(k) = gs.keys.as_mut()
        {
            k.assign(gs.cursor, gs.column, code);
            gs.capturing = false;
            gs.menu.play(Cue::Decide);
        }
        return;
    }
    let count = rows(page, &settings.current, gs.keys.as_ref()).len();
    if p.up && gs.cursor > 0 {
        gs.cursor -= 1;
        gs.menu.play(Cue::Cursor);
    } else if p.down && gs.cursor + 1 < count {
        gs.cursor += 1;
        gs.menu.play(Cue::Cursor);
    } else if p.left || p.right {
        let d = if p.right { 1 } else { -1 };
        if page == Page::Keys {
            let col = if p.right { 1 } else { 0 };
            if col != gs.column {
                gs.column = col;
                gs.menu.play(Cue::Cursor);
            }
        } else if page == Page::Keyboard && gs.cursor == 0 {
            let layout = (settings.current.keyboard_layout as i32 + d).clamp(0, 2) as u8;
            if layout != settings.current.keyboard_layout {
                change_layout(gs, layout, &mut settings, &mut controls);
            }
        } else if let Some(n) = step(page, gs.cursor, &settings.current, d) {
            // The value previews at once (FUN_14051a3f0 / FUN_140125d00).
            settings.current = n;
            gs.menu.play(Cue::Cursor);
        }
    } else if p.delete && page == Page::Keys {
        if let Some(k) = gs.keys.as_mut()
            && k.clear(gs.cursor, gs.column)
        {
            gs.menu.play(Cue::Cursor);
        } else {
            gs.menu.play(Cue::Refused);
        }
    } else if p.insert && page == Page::Keys {
        let layout = settings.current.keyboard_layout;
        if gs.keys.as_ref().is_some_and(|k| !k.is_default(layout)) {
            gs.ask = Some((Ask::RestoreKeys, true));
        }
    } else if p.decide {
        decide(gs, page, &mut settings);
    } else if p.back {
        back(gs, page, &mut settings);
    }
    sync(&settings, &mut filter);
}

fn sync(settings: &SettingsRes, filter: &mut ScreenFilterSettings) {
    let f = settings.current.screen_filter();
    if filter.0 != f {
        filter.0 = f;
    }
}

fn to_page(gs: &mut GameSettings, page: Page, cursor: usize) {
    gs.page = Some(page);
    gs.cursor = cursor;
    gs.scroll = 0;
    gs.menu.new_screen();
}

fn decide(gs: &mut GameSettings, page: Page, settings: &mut SettingsRes) {
    match page {
        Page::Main => {
            gs.main_cursor = gs.cursor;
            let next = match gs.cursor {
                0 => Some(Page::Display),
                1 => Some(Page::Sound),
                2 => Some(Page::Gamepad),
                3 => Some(Page::Keyboard),
                5 => {
                    gs.ask = Some((Ask::Quit, false));
                    gs.menu.play(Cue::Decide);
                    return;
                }
                _ => None,
            };
            match next {
                Some(p) => {
                    gs.menu.play(Cue::Decide);
                    gs.before = Some(settings.current.clone());
                    to_page(gs, p, 0);
                }
                // Before You Stream... is not built.
                None => gs.menu.play(Cue::Refused),
            }
        }
        Page::Keyboard if gs.cursor == 1 => {
            gs.menu.play(Cue::Decide);
            gs.keys = None;
            to_page(gs, Page::Keys, 0);
            gs.column = 0;
        }
        Page::Gamepad if gs.cursor == 1 => gs.menu.play(Cue::Refused),
        Page::Keys => {
            let (_, function) = key_config::ROWS[gs.cursor];
            if key_config::locks(function) & (1 << gs.column) != 0 {
                gs.menu.play(Cue::Refused);
            } else {
                gs.menu.play(Cue::Decide);
                gs.capturing = true;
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

fn answer(gs: &mut GameSettings, ask: Ask, settings: &mut SettingsRes, controls: &mut Controls) {
    match ask {
        Ask::Quit => gs.quit = true,
        Ask::SaveKeys => {
            if let Some(k) = gs.keys.take() {
                k.apply(&mut controls.bindings);
                settings.current.keys = Some(SavedKeys::of(&controls.bindings));
                settings.save_if_changed();
            }
            to_page(gs, Page::Keyboard, 1);
        }
        Ask::LeaveKeys => {
            gs.keys = None;
            to_page(gs, Page::Keyboard, 1);
        }
        Ask::RestoreKeys => {
            let layout = settings.current.keyboard_layout;
            gs.keys = Some(KeyConfig::defaults(layout));
        }
        Ask::Layout(layout) => set_layout(layout, settings, controls),
    }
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
        gs.menu.play(Cue::Cursor);
        set_layout(layout, settings, controls);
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
    let page = gs.page.unwrap_or(Page::Main);
    let menu = &mut gs.menu;
    for id in [101u16, 102, 103] {
        menu.node(
            f,
            collection_menu::KEEP + u32::from(id),
            Sheet::Settings,
            (100, id),
            1,
            None,
        );
    }
    let (_, frame_block) = menu.node(f, KEY_NODES + 151, Sheet::Settings, (150, 151), 1, None);
    let (_, panel) = menu.node(f, KEY_NODES + 152, Sheet::Settings, (150, 152), 1, None);
    menu.node(f, KEY_NODES + 181, Sheet::Settings, (150, 181), 0, panel);
    let fade = panel.map_or(1., |b| b.c[3].clamp(0., 1.));
    let all = rows(page, &settings.current, gs.keys.as_ref());
    if gs.cursor < gs.scroll {
        gs.scroll = gs.cursor;
    } else if gs.cursor >= gs.scroll + ROWS_SHOWN {
        gs.scroll = gs.cursor + 1 - ROWS_SHOWN;
    }
    let mut cursor_at = None;
    for (k, (label, value)) in all.iter().enumerate().skip(gs.scroll).take(ROWS_SHOWN) {
        let slot = k - gs.scroll;
        let anchor = [ROW_X, ROW_Y + slot as f32 * ROW_STEP];
        let on = k == gs.cursor;
        let refused = matches!((page, k), (Page::Main, 4) | (Page::Gamepad, 1));
        let anim = match (refused, on) {
            (true, _) => 3,
            (false, true) => 4,
            (false, false) => 0,
        };
        let (texts, _) = menu.sequence(
            f,
            KEY_ROWS + slot as u32,
            Sheet::Settings,
            210,
            anim,
            anchor,
            frame_block,
            [1.; 4],
        );
        let Some(art) = &menu.art else { return };
        if let Some(t) = texts.first() {
            art.text(f, label, t.at, TEXT_SIZE, 0, t.color, 1);
        }
        if let Some(value) = value {
            let at = [anchor[0] + 230., anchor[1] - 8.];
            let gold = [1., 0.85, 0.45, fade];
            let white = [1., 1., 1., fade];
            let shown = if page == Page::Keys && on {
                let [main, sub] = gs.keys.as_ref().map_or([0, 0], |c| c.cells[k]);
                let pick = |n: u32, col: usize| {
                    let name = key_config::key_name(n);
                    if col == gs.column {
                        if gs.capturing {
                            "[ ... ]".to_owned()
                        } else {
                            format!("[{name}]")
                        }
                    } else {
                        name
                    }
                };
                format!("{} / {}", pick(main, 0), pick(sub, 1))
            } else {
                value.clone()
            };
            art.text(
                f,
                &shown,
                at,
                TEXT_SIZE,
                0,
                if on { gold } else { white },
                1,
            );
        }
        if on {
            cursor_at = Some(anchor);
        }
    }
    let Some(art) = &menu.art else { return };
    let white = [1., 1., 1., fade];
    let title = match page {
        Page::Main => "GAME SETTINGS",
        Page::Display => "Display",
        Page::Sound => "Sound",
        Page::Gamepad => "Gamepad",
        Page::Keyboard => "Keyboard",
        Page::Keys => "Key Configuration",
    };
    art.text(f, title, [ROW_X, -175.], 15., 0, white, 1);
    let hints = match page {
        Page::Main => "Enter  Decide      Esc  Close",
        Page::Keys => "Enter  Assign      Delete  Unassign      Insert  Defaults      Esc  Back",
        _ => "Left/Right  Change      Enter  Confirm      Esc  Cancel",
    };
    art.text(f, hints, [470., 208.], 12., 6, [1.; 4], 1);
    if let Some((ask, yes)) = gs.ask {
        let lines = art.wrap(ask.text(), 15., 560.);
        for (n, line) in lines.iter().enumerate() {
            art.text(f, line, [200., -60. + n as f32 * 21.], 15., 3, white, 1);
        }
        let gold = [1., 0.85, 0.45, 1.];
        let y = -60. + lines.len() as f32 * 21. + 20.;
        art.text(
            f,
            "Yes",
            [140., y],
            15.,
            3,
            if yes { gold } else { white },
            1,
        );
        art.text(
            f,
            "No",
            [260., y],
            15.,
            3,
            if yes { white } else { gold },
            1,
        );
    }
    if let Some([x, y]) = cursor_at {
        menu.light_cursor(f, KEY_CURSOR, [x + LIGHT_AT[0], y + LIGHT_AT[1]]);
    }
    if let Some(p) = gs.paint.as_mut() {
        p.flush(&mut images, f);
    }
}

/// Key Configuration's table comes from the live bindings when its page
/// opens.
pub fn open_keys(mut gs: ResMut<GameSettings>, controls: Res<Controls>) {
    if gs.page == Some(Page::Keys) && gs.keys.is_none() {
        gs.keys = Some(KeyConfig::from_bindings(&controls.bindings));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_step_within_the_exes_ranges() {
        let s = Settings::default();
        let n = step(Page::Display, 2, &s, -1).unwrap();
        assert_eq!(n.screen_brightness, -1);
        let mut low = s.clone();
        low.screen_brightness = -50;
        assert!(step(Page::Display, 2, &low, -1).is_none());
        // The strength row is inert with the filter off.
        assert!(step(Page::Display, 4, &s, 1).is_none());
        let on = step(Page::Display, 3, &s, 1).unwrap();
        assert_eq!(on.vision_type, 1);
        assert_eq!(step(Page::Display, 4, &on, 1).unwrap().vision_severity, 2);
        assert_eq!(step(Page::Gamepad, 0, &s, 1).unwrap().button_icons, 1);
    }

    #[test]
    fn the_main_list_is_the_kh2_builds() {
        let r = rows(Page::Main, &Settings::default(), None);
        assert_eq!(r.len(), 6);
        assert_eq!(r[5].0, "Quit Game");
        let k = KeyConfig::from_bindings(&visual::input::Bindings::default());
        let r = rows(Page::Keys, &Settings::default(), Some(&k));
        assert_eq!(r[1].1.as_deref(), Some("Space / Backspace"));
    }
}
