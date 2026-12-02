//! The Display and Gamepad pages' choice panels and the Sound and Keyboard
//! pages' slider edits, as the exe's page classes run them.
//!
//! Choice panels (layout 250 beside the list, as CKeyboardType's):
//! - Screen Mode (CScreenMode, update FUN_140516a70): Fullscreen,
//!   Borderless Fullscreen, Windowed (0x330201..3), help 0x330e01.
//! - Display Resolution (CResolution, update FUN_140518290): the monitor's
//!   sizes as "%d x %d" (FUN_1405177c0, `visual::settings::resolution_list`)
//!   on eight rows at nodes 261..268 (DAT_140783288) that scroll with the
//!   cursor, help 0x330e02; a new size applies at once and asks the
//!   countdown question, as Screen Mode does (states 3..5).
//! - Frame Rate (CFrameRate, FUN_140519130): 30, 60, 120, Unlocked
//!   (0x330401 / 2 / 4 / 5; FUN_1405064f0 sets 30, 60, 120 or no limit),
//!   help 0x330e03.
//! - Refresh Rate (CVSyncMode, FUN_140519cc0): On, Off (0x330b01 / 2),
//!   help 0x330e04.
//! - Confirm (COkButton, FUN_14051bac0): the two face buttons' glyphs for
//!   the icon type (PTR_DAT_1407832d0) on layout-900 rows, help per type
//!   and row (DAT_140783310: 0x340401..6); record +0x1e, Circle decides
//!   when 1 (FUN_1404ebe90 / FUN_1404ebe20 swap the decide and cancel
//!   masks).
//!
//! Each makes layout 250 in anim 1 with the rows (layout 850, or 900 for
//! Confirm) at its nodes 261.., anim 4 on the cursor, the check (862 /
//! 912) on the stored choice, its own light cursor (sequence 101) at the
//! row + (265, -5) placed without a glide, and the description (node 182)
//! set to its help. Up / down move with the list handler (FUN_140507100,
//! wrapping at the ends). Decide on the stored choice does nothing;
//! another plays se7777 #2, stores and applies it and saves, and the panel
//! stays. Cancel plays #4 and closes it at once.
//!
//! Slider edits (CSoundMenu FUN_14050b240 states 5..7, CKeyboardMenu
//! FUN_14050ee50 states 0xb..0x12): decide on a row plays #2; the rows go
//! to anim 5 (chosen) / 3, the light cursor hides and the description
//! shows 0x338105 / 0x348104. Left / right step the value with #1 only
//! when it moved: a volume 1..=10 (FUN_14050b0b0) heard at once
//! (FUN_14050ab80), the mouse sensitivity 0..=40 shown as
//! `(v + 10) / 10` with "%.1F" and the slider at `v * 6.2` (FUN_14050ea40),
//! taking effect on decide. Decide (#2) keeps and saves a changed value;
//! cancel (#4) puts the old one back; both return to the list. Insert on
//! a volume puts that volume to 10 and saves at once; on the sensitivity
//! it asks "Restore mouse sensitivity to the default?" (0x358106) and Yes
//! sets 20 and saves; the edit stays either way.
//!
//! Screen Mode applies a new mode at once and asks whether to keep it on
//! the countdown question (`Countdown`, `win_count.l2d`); No or the time
//! running out puts the old mode back. Not built: held-key repeat on
//! left / right (FUN_1404efd10) [rewrite].
use super::{Ask, GameSettings, Host, KEY_CURSOR, Press};
use crate::launcher::collection_menu::{Art, CollectionMenu, Cue, Sheet};
use crate::test_room::settings_room::SettingsRes;
use data::l2d_play::DrawText;
use visual::input::Controls;
use visual::overlay::Ui2dFrame;
use visual::settings::Settings;

/// Sequence keys of the panels (below `collection_menu::KEEP`, apart from
/// the lists' and the pages').
const KEY_PANEL: u32 = 7500;
/// The panel's row anchors (DAT_1407832a8: nodes 0x105..).
const ANCHORS: [u16; 4] = [261, 262, 263, 264];
/// CResolution's eight row anchors (DAT_140783288: nodes 0x105..0x10c).
const RESOLUTION_ANCHORS: [u16; 8] = [261, 262, 263, 264, 265, 266, 267, 268];
/// The panel's light beside a row (DAT_1405ff070, DAT_140623c80).
const LIGHT: [f32; 2] = [265., -5.];

/// Frame Rate's rows: the caps FUN_1405064f0 sets (0: no limit).
pub(super) const FRAME_RATES: [u16; 4] = [30, 60, 120, 0];
/// The volumes' range (FUN_14050b0b0: 1 up to the default, +0xcc = 10).
const VOLUME_MAX: u8 = 10;
/// The mouse sensitivity's range and default (CKeyboardMenu: 0x28, +0xc4
/// = 0x14).
pub(super) const SENSITIVITY_MAX: u16 = 40;
pub(super) const SENSITIVITY_DEFAULT: u16 = 20;

/// The Confirm glyphs per icon type (PTR_DAT_1407832d0: types 0 and 1
/// share theirs).
const CONFIRM_GLYPHS: [[u16; 2]; 4] = [
    [0xe3f2, 0xe3f3],
    [0xe3f2, 0xe3f3],
    [0xe412, 0xe413],
    [0xe432, 0xe433],
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Choice {
    ScreenMode,
    Resolution,
    FrameRate,
    Refresh,
    Confirm,
}

/// An open choice panel and its cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Panel {
    pub choice: Choice,
    pub row: usize,
    /// The first list row shown (Display Resolution's eight rows scroll).
    pub top: usize,
    /// Screen Mode's countdown question while it is up, and the mode it
    /// puts back (the rewrite's `display`).
    pub count: Option<Countdown>,
}

/// CResolutionConfirmMenu (ctor FUN_1405274a0, update FUN_140527cd0) on
/// `win_count.l2d` layout 1: "Apply new resolution settings?" (0x35810b)
/// with Yes / No (0x358001 / 2) side by side, No first, and the seconds
/// left ("%d" of `(frames + 59) / 60`). se7777 #3 as it opens; 16 frames
/// (DAT_140623bc4) before it takes input; 15 x 60 frames to answer (left /
/// right move and wrap, decide plays #2; no cancel); the time running out
/// answers No. Then the layout's anim 2 and 30 frames (DAT_140623bcc)
/// before it goes. Yes keeps the new mode and saves; No puts the old one
/// back (CScreenMode states 3..8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Countdown {
    pub phase: CountPhase,
    /// Frames left to answer.
    pub left: u32,
    /// The cursor on Yes.
    pub yes: bool,
    /// The mode before (put back on No).
    pub before: u8,
    /// Display Resolution's size before, when the question is its.
    pub before_resolution: Option<Option<[u32; 2]>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CountPhase {
    Appear(u8),
    Up,
    /// Closing, with the answer.
    Close(u8, bool),
}

const COUNT_APPEAR: u8 = 16;
const COUNT_FRAMES: u32 = 15 * 60;
const COUNT_CLOSE: u8 = 30;

impl Countdown {
    fn new(before: u8) -> Self {
        Self {
            phase: CountPhase::Appear(COUNT_APPEAR),
            left: COUNT_FRAMES,
            yes: false,
            before,
            before_resolution: None,
        }
    }

    /// The seconds shown (FUN_140527c40).
    pub fn seconds(&self) -> u32 {
        self.left.div_ceil(60)
    }

    /// `frames` of waiting; Some(answer) once the window has gone.
    fn wait(&mut self, frames: u8) -> Option<bool> {
        for _ in 0..frames {
            match self.phase {
                CountPhase::Appear(n) if n > 1 => self.phase = CountPhase::Appear(n - 1),
                CountPhase::Appear(_) => self.phase = CountPhase::Up,
                CountPhase::Up => {
                    self.left = self.left.saturating_sub(1);
                    if self.left == 0 {
                        // The time runs out: state 3, read as No.
                        self.phase = CountPhase::Close(COUNT_CLOSE, false);
                    }
                }
                CountPhase::Close(n, yes) if n > 1 => self.phase = CountPhase::Close(n - 1, yes),
                CountPhase::Close(_, yes) => return Some(yes),
            }
        }
        None
    }
}

/// What a slider edit changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Slider {
    /// Sound row 0 master, 1 BGM, 2 effects.
    Volume(usize),
    Sensitivity,
}

/// An open slider edit: the value shown and the one kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Edit {
    pub slider: Slider,
    pub value: u16,
    pub saved: u16,
}

impl Choice {
    pub fn rows(self, s: &Settings) -> usize {
        match self {
            Choice::ScreenMode => 3,
            Choice::Resolution => resolutions(s).len().max(1),
            Choice::FrameRate => 4,
            Choice::Refresh | Choice::Confirm => 2,
        }
    }

    /// The stored choice (the check); None when the setting is none of
    /// the rows (a frame cap the camp's Graphics page set).
    pub fn stored(self, s: &Settings, controls: &Controls) -> Option<usize> {
        match self {
            // The exe's order: Fullscreen, Borderless, Windowed.
            Choice::ScreenMode => Some(2 - usize::from(s.display.min(2))),
            Choice::Resolution => {
                let list = resolutions(s);
                Some(visual::settings::nearest_resolution(&list, resolution(s)))
            }
            Choice::FrameRate if s.custom_frame_cap => None,
            Choice::FrameRate => FRAME_RATES.iter().position(|&c| c == s.frame_cap),
            Choice::Refresh => Some(usize::from(!s.vsync)),
            Choice::Confirm => Some(usize::from(controls.bindings.swap_confirm)),
        }
    }

    /// Stores and applies row `row` (the record and its apply call).
    fn store(self, row: usize, s: &mut Settings, controls: &mut Controls) {
        match self {
            Choice::ScreenMode => s.display = 2 - row.min(2) as u8,
            Choice::Resolution => {
                if let Some(&r) = resolutions(s).get(row) {
                    s.resolution = Some(r);
                }
            }
            Choice::FrameRate => {
                s.frame_cap = FRAME_RATES[row.min(3)];
                s.custom_frame_cap = false;
            }
            Choice::Refresh => s.vsync = row == 0,
            Choice::Confirm => {
                controls.bindings.swap_confirm = row == 1;
                s.keys = Some(visual::settings::SavedKeys::of(&controls.bindings));
            }
        }
    }

    /// The help shown in the description while the panel is up.
    pub fn help(self, row: usize, icons: u8) -> (u32, &'static str) {
        match self {
            Choice::ScreenMode => (0x330e01, "Set screen display mode."),
            Choice::Resolution => (0x330e02, "Set display resolution."),
            Choice::FrameRate => (0x330e03, "Set frame rate limit."),
            Choice::Refresh => (0x330e04, "Set frame rate and refresh rate sync on/off."),
            Choice::Confirm => {
                let t = usize::from(icons.min(3));
                // DAT_140783310: types 0 and 1 share 0x340401 / 2.
                let base = 0x340401 + 2 * t.saturating_sub(1) as u32;
                (
                    base + row.min(1) as u32,
                    "Set a button to the action Confirm.",
                )
            }
        }
    }

    /// A row's words (None for Confirm's glyph rows).
    fn label(self, row: usize) -> Option<(u32, &'static str)> {
        Some(match self {
            Choice::ScreenMode => [
                (0x330201, "Fullscreen"),
                (0x330202, "Borderless Fullscreen"),
                (0x330203, "Windowed"),
            ][row.min(2)],
            Choice::FrameRate => frame_rate_label(row),
            Choice::Refresh => [(0x330b01, "On"), (0x330b02, "Off")][row.min(1)],
            Choice::Confirm | Choice::Resolution => return None,
        })
    }

    /// A row's own words (Display Resolution's "%d x %d").
    fn text(self, row: usize, s: &Settings) -> Option<String> {
        match self {
            Choice::Resolution => resolutions(s).get(row).map(|r| resolution_text(*r)),
            _ => None,
        }
    }

    /// The rows the panel shows at once.
    fn shown(self) -> usize {
        match self {
            Choice::Resolution => RESOLUTION_ANCHORS.len(),
            _ => ANCHORS.len(),
        }
    }
}

/// Display Resolution's list for the screen mode (Window: 16:9 only).
pub(super) fn resolutions(s: &Settings) -> Vec<[u32; 2]> {
    visual::settings::resolution_list(s.display == 0)
}

/// The size Display Resolution stands on: the chosen one, else the camp's
/// Window Size.
pub(super) fn resolution(s: &Settings) -> [u32; 2] {
    let sizes = visual::settings::WINDOW_SIZES;
    s.resolution
        .unwrap_or(sizes[usize::from(s.window_size).min(sizes.len() - 1)])
}

/// FUN_1405177c0's "%d x %d".
pub(super) fn resolution_text(r: [u32; 2]) -> String {
    format!("{} x {}", r[0], r[1])
}

/// The scroll that keeps row `row` among `shown` rows from `top`.
fn scroll_to(top: usize, row: usize, shown: usize) -> usize {
    if row < top {
        row
    } else if row >= top + shown {
        row + 1 - shown
    } else {
        top
    }
}

/// Frame Rate's words for row `row` (DAT_140783178).
pub(super) fn frame_rate_label(row: usize) -> (u32, &'static str) {
    [
        (0x330401, "30"),
        (0x330402, "60"),
        (0x330404, "120"),
        (0x330405, "Unlocked"),
    ][row.min(3)]
}

/// The Confirm glyph of `swap` for the icon type (FUN_14051b910).
pub(super) fn confirm_glyph(icons: u8, swap: bool) -> u16 {
    CONFIRM_GLYPHS[usize::from(icons.min(3))][usize::from(swap)]
}

/// [`wrap`] as the list handler takes a step: a step from the held repeat
/// that would wrap stays at the end (FUN_140507100 sets list+0x18 at either
/// end, after which only a new press moves); None when it does not move.
pub(crate) fn list_step(row: usize, count: usize, down: bool, repeat: bool) -> Option<usize> {
    let at_end = if down { row + 1 >= count } else { row == 0 };
    (!(repeat && at_end)).then(|| wrap(row, count, down))
}

/// The list handler's step (FUN_140507100): one row up or down, wrapping
/// from either end to the other.
pub(super) fn wrap(row: usize, count: usize, down: bool) -> usize {
    if count < 2 {
        0
    } else if down {
        (row + 1) % count
    } else {
        (row + count - 1) % count
    }
}

impl Panel {
    /// The panel opens on the stored choice (FUN_140507560 with the
    /// record's value); a cap that is none of the rows starts on 60.
    pub fn open(choice: Choice, s: &Settings, controls: &Controls) -> Self {
        let row = choice
            .stored(s, controls)
            .unwrap_or(1)
            .min(choice.rows(s) - 1);
        Self {
            choice,
            row,
            top: scroll_to(0, row, choice.shown()),
            count: None,
        }
    }
}

impl Edit {
    pub fn open(slider: Slider, s: &Settings, controls: &Controls) -> Self {
        let value = match slider {
            Slider::Volume(row) => u16::from(volume(s, row)),
            Slider::Sensitivity => controls.bindings.sensitivity.min(SENSITIVITY_MAX),
        };
        Self {
            slider,
            value,
            saved: value,
        }
    }

    /// The help shown while the slider has the input.
    pub fn help(&self) -> (u32, &'static str) {
        match self.slider {
            Slider::Volume(_) => (0x338105, "Adjust the slider to change the volume."),
            Slider::Sensitivity => (0x348104, "Adjust the slider to change the sensitivity."),
        }
    }
}

/// CSoundMenu's rows: record +0x14, +0x16, +0x18 and +0x1a (config file
/// 0x28..0x2e).
fn volume(s: &Settings, row: usize) -> u8 {
    match row {
        0 => s.master_volume,
        1 => s.music_volume,
        2 => s.effects_volume,
        _ => s.voice_volume,
    }
}

fn set_volume(s: &mut Settings, row: usize, v: u8) {
    match row {
        0 => s.master_volume = v,
        1 => s.music_volume = v,
        2 => s.effects_volume = v,
        _ => s.voice_volume = v,
    }
}

/// A volume's left / right (FUN_14050b0b0): one step within 1..=10;
/// None at an end (no sound). The rewrite's own 0 (the camp's Sound page)
/// only goes up.
pub(super) fn volume_step(v: u8, d: i8) -> Option<u8> {
    let n = i16::from(v) + i16::from(d);
    (1..=i16::from(VOLUME_MAX)).contains(&n).then_some(n as u8)
}

/// The sensitivity's left / right (FUN_14050ee50 state 0xc): 0..=40; None
/// at an end (no sound).
pub(super) fn sensitivity_step(v: u16, d: i8) -> Option<u16> {
    let n = i32::from(v) + i32::from(d);
    (0..=i32::from(SENSITIVITY_MAX))
        .contains(&n)
        .then_some(n as u16)
}

/// The sensitivity as the exe shows it ("%.1F" of `(v + 10) / 10`).
pub(super) fn sensitivity_text(v: u16) -> String {
    format!("{:.1}", (f32::from(v) + 10.) / 10.)
}

/// The sensitivity slider's frame (DAT_1405fe6cc = 6.2 per step).
pub(super) fn sensitivity_frame(v: u16) -> f32 {
    f32::from(v.min(SENSITIVITY_MAX)) * 6.2
}

/// One frame of an open panel or edit; a log line when a value changed.
pub(super) fn tick(
    gs: &mut GameSettings,
    p: &Press,
    settings: &mut SettingsRes,
    controls: &mut Controls,
    game: &mut dyn Host,
    frames: u8,
) {
    if let Some(mut panel) = gs.panel {
        if let Some(mut count) = panel.count {
            // CScreenMode states 3..6: the countdown question has the input.
            if count.phase == CountPhase::Up {
                if p.left || p.right {
                    count.yes = !count.yes;
                    gs.menu.play(Cue::Cursor);
                } else if p.decide {
                    gs.menu.play(Cue::Decide);
                    count.phase = CountPhase::Close(COUNT_CLOSE, count.yes);
                }
            }
            let answer = count.wait(frames);
            panel.count = Some(count);
            if let Some(yes) = answer {
                panel.count = None;
                if yes {
                    // State 7: the new mode is saved.
                    settings.save_if_changed();
                    committed(gs, settings);
                } else if let Some(before) = count.before_resolution {
                    // CResolution state 5: the old size back.
                    settings.current.resolution = before;
                    panel.row = Choice::Resolution
                        .stored(&settings.current, controls)
                        .unwrap_or(panel.row);
                    panel.top = scroll_to(panel.top, panel.row, panel.choice.shown());
                } else {
                    // State 5 -> 6: the old mode back, applied; the check
                    // and the cursor follow it.
                    settings.current.display = count.before;
                    panel.row = Choice::ScreenMode
                        .stored(&settings.current, controls)
                        .unwrap_or(panel.row);
                }
                gs.menu.cursor_at_rest();
                let tick = game.tick();
                game.event(serde_json::json!({"event":"screen_mode_answer","tick":tick,
                    "yes":yes,"display":settings.current.display,
                    "resolution":settings.current.resolution}));
            }
            gs.panel = Some(panel);
            return;
        }
        if p.up || p.down {
            let rows = panel.choice.rows(&settings.current);
            if let Some(row) = list_step(panel.row, rows, p.down, p.repeat) {
                panel.row = row;
                panel.top = scroll_to(panel.top, row, panel.choice.shown());
                gs.menu.play(Cue::Cursor);
            }
            gs.panel = Some(panel);
        } else if p.back {
            gs.menu.play(Cue::Back);
            gs.panel = None;
        } else if p.decide && panel.choice.stored(&settings.current, controls) != Some(panel.row) {
            gs.menu.play(Cue::Decide);
            let before = settings.current.display;
            let before_resolution = settings.current.resolution;
            panel
                .choice
                .store(panel.row, &mut settings.current, controls);
            match panel.choice {
                Choice::Confirm => super::save_keys(settings, controls, game),
                // CScreenMode state 1: the new mode applies at once and the
                // countdown question asks whether to keep it (se7777 #3).
                Choice::ScreenMode if gs.menu.art.as_ref().is_some_and(|a| a.count.is_some()) => {
                    gs.menu.play(Cue::Open);
                    gs.menu.cursor_at_rest();
                    panel.count = Some(Countdown::new(before));
                }
                // CResolution state 3: the new size applies at once and the
                // countdown question asks whether to keep it.
                Choice::Resolution if gs.menu.art.as_ref().is_some_and(|a| a.count.is_some()) => {
                    gs.menu.play(Cue::Open);
                    gs.menu.cursor_at_rest();
                    panel.count = Some(Countdown {
                        before_resolution: Some(before_resolution),
                        ..Countdown::new(before)
                    });
                }
                _ => settings.save_if_changed(),
            }
            if panel.count.is_none() {
                committed(gs, settings);
            }
            gs.panel = Some(panel);
            value_event(game, "game_settings_choice", &settings.current, controls);
        }
        return;
    }
    let Some(mut edit) = gs.edit else { return };
    let d = if p.right {
        1
    } else if p.left {
        -1
    } else {
        0
    };
    if d != 0 {
        let moved = match edit.slider {
            Slider::Volume(row) => {
                volume_step(edit.value as u8, d).inspect(|&n| {
                    // Heard at once (FUN_14050ab80).
                    set_volume(&mut settings.current, row, n);
                    edit.value = u16::from(n);
                })
            }
            .is_some(),
            Slider::Sensitivity => sensitivity_step(edit.value, d)
                .inspect(|&n| edit.value = n)
                .is_some(),
        };
        if moved {
            gs.menu.play(Cue::Cursor);
        }
        gs.edit = Some(edit);
    } else if p.decide {
        gs.menu.play(Cue::Decide);
        if edit.value != edit.saved {
            keep(edit, settings, controls, game);
            value_event(game, "game_settings_slider", &settings.current, controls);
        }
        gs.edit = None;
        committed(gs, settings);
    } else if p.back {
        gs.menu.play(Cue::Back);
        if let Slider::Volume(row) = edit.slider {
            set_volume(&mut settings.current, row, edit.saved as u8);
        }
        gs.edit = None;
    } else if p.insert {
        match edit.slider {
            // CSoundMenu state 6, Insert: the default, kept at once.
            Slider::Volume(row) if edit.value != u16::from(VOLUME_MAX) => {
                edit.value = u16::from(VOLUME_MAX);
                edit.saved = edit.value;
                set_volume(&mut settings.current, row, VOLUME_MAX);
                settings.save_if_changed();
                committed(gs, settings);
                gs.menu.play(Cue::Cursor);
                gs.edit = Some(edit);
            }
            // CKeyboardMenu state 0xc -> 0x10: asked first.
            Slider::Sensitivity if edit.value != SENSITIVITY_DEFAULT => {
                gs.ask = Some((Ask::RestoreSensitivity, false));
            }
            _ => {}
        }
    }
}

/// A slider's value kept and saved (the record, then CSaveTask).
fn keep(edit: Edit, settings: &mut SettingsRes, controls: &mut Controls, game: &mut dyn Host) {
    match edit.slider {
        Slider::Volume(_) => settings.save_if_changed(),
        Slider::Sensitivity => {
            controls.bindings.sensitivity = edit.value.min(SENSITIVITY_MAX);
            super::save_keys(settings, controls, game);
        }
    }
}

/// Yes on "Restore mouse sensitivity to the default?" (CKeyboardMenu
/// state 0x12): 20, kept and saved; the edit stays.
pub(super) fn restore_sensitivity(
    gs: &mut GameSettings,
    settings: &mut SettingsRes,
    controls: &mut Controls,
    game: &mut dyn Host,
) {
    if let Some(edit) = gs.edit.as_mut() {
        edit.value = SENSITIVITY_DEFAULT;
        edit.saved = SENSITIVITY_DEFAULT;
    }
    controls.bindings.sensitivity = SENSITIVITY_DEFAULT;
    super::save_keys(settings, controls, game);
    committed(gs, settings);
}

/// Insert on the Sound list asks when any volume is off its default
/// (FUN_14050b240 state 3, 0x35810a).
pub(super) fn volumes_off_default(s: &Settings) -> bool {
    [
        s.master_volume,
        s.music_volume,
        s.effects_volume,
        s.voice_volume,
    ]
    .iter()
    .any(|&v| v != VOLUME_MAX)
}

/// Yes on "Restore all settings to the defaults?" (state 10): every
/// volume to 10, saved.
pub(super) fn restore_volumes(gs: &mut GameSettings, settings: &mut SettingsRes) {
    for row in 0..4 {
        set_volume(&mut settings.current, row, VOLUME_MAX);
    }
    settings.save_if_changed();
    committed(gs, settings);
}

/// A page's values are saved: the list's cancel keeps them.
fn committed(gs: &mut GameSettings, settings: &SettingsRes) {
    if gs.before.is_some() {
        gs.before = Some(settings.current.clone());
    }
}

fn value_event(game: &mut dyn Host, what: &str, s: &Settings, controls: &Controls) {
    let tick = game.tick();
    game.event(serde_json::json!({"event":what,"tick":tick,
        "display":s.display,"resolution":s.resolution,"frame_cap":s.frame_cap,"vsync":s.vsync,
        "master":s.master_volume,"music":s.music_volume,"effects":s.effects_volume,"voices":s.voice_volume,
        "swap_confirm":controls.bindings.swap_confirm,
        "sensitivity":controls.bindings.sensitivity}));
}

/// A text slot's text in its own style.
fn slot_text(art: &Art, f: &mut Ui2dFrame, t: &DrawText, text: &str) {
    let slot = t.slot.and_then(|i| art.file(Sheet::Settings).texts.get(i));
    let size = slot.map_or(15., |s| f32::from(s.size));
    let (align, edge) = slot.map_or((0, 0), |s| (s.align, s.edge));
    art.text(f, text, t.at, size, align, t.color, edge);
}

/// A text slot holding one icon glyph.
pub(super) fn slot_icon(art: &Art, f: &mut Ui2dFrame, t: &DrawText, code: u16) {
    let slot = t.slot.and_then(|i| art.file(Sheet::Settings).texts.get(i));
    let size = slot.map_or(15., |s| f32::from(s.size));
    let align = slot.map_or(0, |s| s.align);
    art.icon(f, code, t.at, size, align, t.color);
}

/// Draws an open panel: layout 250 in anim 1 (its 269 / 270 hidden), the
/// rows, the check and the panel's light cursor.
pub(super) fn draw(
    menu: &mut CollectionMenu,
    f: &mut Ui2dFrame,
    panel: &Panel,
    s: &Settings,
    controls: &Controls,
) {
    let sheet = Sheet::Settings;
    let (_, frame) = menu.node(f, KEY_PANEL + 251, sheet, (250, 251), 1, None);
    menu.node(f, KEY_PANEL + 252, sheet, (250, 252), 1, None);
    let stored = panel.choice.stored(s, controls);
    // Confirm's rows are layout 900 (text 901, check 912).
    let (layout, text, check) = if panel.choice == Choice::Confirm {
        (900u16, 901u16, 912u16)
    } else {
        (850, 851, 862)
    };
    let mut light = None;
    let mut words = Vec::new();
    let anchors: &[u16] = if panel.choice == Choice::Resolution {
        &RESOLUTION_ANCHORS
    } else {
        &ANCHORS
    };
    let rows = panel.choice.rows(s);
    for (slot, &anchor) in anchors.iter().enumerate() {
        let row = panel.top + slot;
        if row >= rows {
            break;
        }
        let (_, at) = menu.node(
            f,
            KEY_PANEL + u32::from(anchor),
            sheet,
            (250, anchor),
            1,
            frame,
        );
        let key = KEY_PANEL + 300 + slot as u32 * 8;
        let on = row == panel.row;
        let (texts, button) = menu.node(f, key, sheet, (layout, text), if on { 4 } else { 0 }, at);
        if stored == Some(row) {
            menu.node(f, key + 2, sheet, (layout, check), 0, button);
        }
        words.push((row, texts));
        if on && let Some(b) = at {
            light = Some([b.p[0] + LIGHT[0], b.p[1] + LIGHT[1]]);
        }
    }
    // The panel's light hides while the countdown question is up.
    if let Some(at) = light
        && panel.count.is_none()
    {
        menu.light_cursor(f, KEY_CURSOR, at);
    }
    if let Some(art) = &menu.art {
        for (row, texts) in &words {
            let Some(t) = texts.first() else { continue };
            if let Some(text) = panel.choice.text(*row, s) {
                slot_text(art, f, t, &text);
                continue;
            }
            match panel.choice.label(*row) {
                Some((key, fallback)) => slot_text(art, f, t, art.message(key, fallback)),
                None => slot_icon(art, f, t, confirm_glyph(s.button_icons, *row == 1)),
            }
        }
    }
    if let Some(count) = &panel.count {
        draw_countdown(menu, f, count);
    }
}

/// Sequence keys of the countdown question.
const KEY_COUNT: u32 = 7900;

/// CResolutionConfirmMenu on `win_count.l2d` layout 1: the dim (node 0),
/// the window (1) and its panel (10), Yes (11) and No (13) with their
/// finger points (12 / 14) and light points (17 / 18), the message (15)
/// and the seconds (16); the finger (sequence 12) and the light (sequence
/// 111) on the chosen button (FUN_1405276d0, FUN_1405279a0).
fn draw_countdown(menu: &mut CollectionMenu, f: &mut Ui2dFrame, count: &Countdown) {
    let s = Sheet::Count;
    let all = match count.phase {
        CountPhase::Appear(_) => 1,
        CountPhase::Up => 0,
        CountPhase::Close(..) => 2,
    };
    let k = |id: u16| KEY_COUNT + u32::from(id);
    menu.node(f, k(0), s, (1, 0), all, None);
    let (_, window) = menu.node(f, k(1), s, (1, 1), all, None);
    let (_, panel) = menu.node(f, k(10), s, (1, 10), all, window);
    let (message, _) = menu.node(f, k(15), s, (1, 15), all, panel);
    let (seconds, _) = menu.node(f, k(16), s, (1, 16), all, panel);
    let mut light = None;
    let mut finger = None;
    let mut labels = Vec::new();
    for (yes, button, hand, point) in [(true, 11u16, 12u16, 17u16), (false, 13, 14, 18)] {
        let on = yes == count.yes;
        let (texts, b) = menu.node(f, k(button), s, (1, button), if on { 4 } else { 0 }, panel);
        let (_, h) = menu.node(f, k(hand), s, (1, hand), all, b);
        let (_, l) = menu.node(f, k(point), s, (1, point), all, b);
        if on {
            finger = h.map(|b| b.p);
            light = l.map(|b| b.p);
        }
        labels.push((texts, yes));
    }
    if let Some(at) = light {
        menu.light_cursor_of(f, KEY_CURSOR, (s, 111), at);
    }
    if let Some(at) = finger {
        menu.sequence(f, k(100), s, 12, 0, at, None, [1.; 4]);
    }
    let Some(art) = &menu.art else { return };
    let text = |f: &mut Ui2dFrame, t: &DrawText, words: &str| {
        let slot = t.slot.and_then(|i| art.file(s).texts.get(i));
        let size = slot.map_or(15., |x| f32::from(x.size));
        let (align, edge) = slot.map_or((3, 0), |x| (x.align, x.edge));
        art.text(f, words, t.at, size, align, t.color, edge);
    };
    if let Some(t) = message.first() {
        let words = art.message(
            0x35810b,
            "Apply new resolution settings?\nIn 15 seconds, the new settings will be disregarded.",
        );
        text(f, t, words);
    }
    if let Some(t) = seconds.first() {
        text(f, t, &count.seconds().to_string());
    }
    for (texts, yes) in &labels {
        if let Some(t) = texts.first() {
            let words = if *yes {
                art.message(0x358001, "Yes")
            } else {
                art.message(0x358002, "No")
            };
            text(f, t, words);
        }
    }
}
