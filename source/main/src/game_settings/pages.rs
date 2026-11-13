//! The Game Settings pages that have layouts of their own in
//! `setting_1525.l2d`, drawn and run as the exe's page classes do:
//!
//! - Display Brightness (CBrightness, update FUN_14051a4c0): layout 550,
//!   its picture (node 551, pack 2), the window (552), the help and key
//!   help (561) and the slider (562, sequence 121 held at
//!   `(value + 50) * 2.4554455`, FUN_14051a3f0).
//! - Colorblind (CColorBlindness, FUN_14051ae30): layout 1020, its picture
//!   (1021, pack 3), the window (1022), the help (1023), the Filters row
//!   (1024), the Strength row (1025), its slider (1026 held at
//!   `(strength - 1) * 27.555555`, FUN_14051ad60) and the arrows (1027 /
//!   1028, FUN_14051ace0); the rows' looks per FUN_14051ac20.
//! - Keyboard Layout (CKeyboardType, FUN_14051f270): layout 250 with three
//!   layout-850 rows at its nodes 261..263, the check (862) on the stored
//!   layout, the light cursor at a row + (265, -5).
//! - Key Configuration (CKeyConfig, FUN_140520ab0 / FUN_140520d50): layout
//!   300 with ten layout-1000 rows at its nodes 311..320, the key caps from
//!   the icon font (FUN_1404ebfe0), the keyboard and mouse pictures held at
//!   the chosen row's key caps (FUN_140521440), the scroll knob (sequence
//!   113, FUN_140507600) and the warning band (layout 500).
//!
//! The brightness and colour pages take the place of the list (the exe
//! hides layout 150 and the Display page's own while they are up, case
//! 0x11 / 0x14 of FUN_140508ec0); the layout panel sits beside the
//! Keyboard list. Not built: the held-key repeat of left / right
//! (FUN_1404efd10), the full-screen layer (layout 600) and the button guide
//! (CButttonGuide); the key help shows the keyboard's caps only [rewrite].
use super::{GameSettings, Press};
use crate::launcher::collection_menu::{Art, CollectionMenu, Cue, Sheet};
use crate::test_room::settings_room::SettingsRes;
use data::l2d_play::DrawText;
use visual::input::Controls;
use visual::key_config::{self, KeyConfig};
use visual::overlay::Ui2dFrame;
use visual::sprite_player;

/// DAT_1405ff5a0: the brightness slider's frames per step.
const BRIGHT_FRAMES: f32 = 2.455_445_5;
/// DAT_1405fe2d0: the strength slider's frames per step.
const STRENGTH_FRAMES: f32 = 27.555_555;
/// CBrightness and CColorBlindness count 15 frames (0x41700000) before
/// they make their layout, while the list goes.
const OPEN_WAIT: u8 = 15;
/// The window's appear and disappear (node 552, sequence 11 anims 1 and
/// 2, 20 frames each): CBrightness waits for it both ways.
const WINDOW_FRAMES: u8 = 20;
/// CColorBlindness: 7 frames (DAT_1405d7724) after its layout is made, 15
/// (0x41700000) to close.
const FILTER_APPEAR: u8 = 7;
const FILTER_CLOSE: u8 = 15;
/// CDisplayMenu after a page closes (case 0x13 / 0x16): 15 frames before
/// the list takes input again.
pub(super) const LIST_SETTLE: u8 = 15;
/// CKeyConfig's ten rows on screen (FUN_140507560(list, 10, rows)).
const KEY_ROWS_SHOWN: usize = 10;
/// The key-cap pictures' "no key" frames (FUN_140520d50's 0x4d and 6).
const NO_KEY: u8 = 0x4d;
const NO_BUTTON: u8 = 6;
/// The warning band's appear / disappear (layout 500, sequence 17: 15
/// frames; FUN_140521ab0 counts +0x140 to +/-15).
const BAND_FRAMES: u8 = 15;

/// Sequence keys of these pages (below `collection_menu::KEEP`).
const KEY_PAGE: u32 = 5000;
const KEY_ROW: u32 = 6000;
const KEY_PANEL: u32 = 7000;

/// The colour-vision types' names (table 0x1407832c0: 0x330c01..0x330c04).
const VISION_NAMES: [&str; 4] = [
    "Off",
    "Type 1 (Protanopia)",
    "Type 2 (Deuteranopia)",
    "Type 3 (Tritanopia)",
];
/// FUN_140520ab0's keyboard picture per layout (table 0x140783464).
const KEYBOARD_PICTURE: [u8; 3] = [1, 0, 2];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Brightness,
    Filter,
    Layout,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Phase {
    /// The list is going: frames before the page's layout is made.
    Wait(u8),
    /// The page's appear: frames before it takes input.
    Appear(u8),
    Up,
    /// Its disappear: frames before the list comes back.
    Close(u8),
}

/// A page over the overlay's lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Sub {
    pub kind: Kind,
    pub phase: Phase,
    /// Colorblind: 0 the Filters row, 1 Strength; Keyboard Layout: the row.
    pub row: usize,
    /// The values when the page opened: brightness, type, strength.
    pub before: (i16, u8, u8),
}

impl Sub {
    pub fn open(kind: Kind, s: &visual::settings::Settings) -> Self {
        let (phase, row) = match kind {
            Kind::Layout => (Phase::Up, usize::from(s.keyboard_layout.min(2))),
            _ => (Phase::Wait(OPEN_WAIT), 0),
        };
        Self {
            kind,
            phase,
            row,
            before: (s.screen_brightness, s.vision_type, s.vision_severity),
        }
    }

    /// The brightness and colour pages hide the list once it has gone.
    pub fn hides_list(&self) -> bool {
        self.kind != Kind::Layout && !matches!(self.phase, Phase::Wait(_))
    }

    /// The layout anim of the page's own nodes: 1 appearing, 0 up, 2
    /// closing; None while it is not made yet.
    fn anim(&self) -> Option<usize> {
        match self.phase {
            Phase::Wait(_) => None,
            Phase::Appear(_) => Some(1),
            Phase::Up => Some(match self.kind {
                // CKeyboardType never sets anim 0: its appear holds.
                Kind::Layout => 1,
                _ => 0,
            }),
            Phase::Close(_) => Some(2),
        }
    }
}

/// The warning band's state: shown, and frames left of its appear or
/// disappear.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Band {
    pub on: bool,
    pub frames: u8,
}

impl Band {
    /// One frame with the table's warning now `on` (FUN_140521ab0 starts
    /// anim 1 or 2 when it changes, FUN_140522410 counts it out).
    pub fn step(&mut self, on: bool) {
        if on != self.on {
            *self = Band {
                on,
                frames: BAND_FRAMES,
            };
        } else {
            self.frames = self.frames.saturating_sub(1);
        }
    }

    /// Layout 500's anim, None when hidden.
    fn anim(&self) -> Option<usize> {
        match (self.on, self.frames) {
            (true, 0) => Some(0),
            (true, _) => Some(1),
            (false, 0) => None,
            (false, _) => Some(2),
        }
    }
}

/// CBrightness's left / right (state 2): one step, clamped to -50..=50;
/// the sound only when the value moved.
pub(super) fn brightness_step(value: i16, d: i16) -> (i16, bool) {
    let n = (value + d).clamp(-50, 50);
    (n, n == value + d)
}

/// CColorBlindness's left / right on `row` (state 2): the type 0..=3 on
/// row 0; the strength 1..=10 on row 1 while a filter is on. The new
/// values and whether the sound plays; None when the press does nothing.
pub(super) fn filter_step(row: usize, kind: u8, strength: u8, d: i8) -> Option<(u8, u8, bool)> {
    if row == 0 {
        let n = (kind as i8 + d).clamp(0, 3);
        Some((n as u8, strength, n == kind as i8 + d))
    } else if kind < 1 {
        None
    } else {
        let n = (strength as i8 + d).clamp(1, 10);
        Some((kind, n as u8, n == strength as i8 + d))
    }
}

/// One frame of an open page. True when the page took the frame.
pub(super) fn tick(
    gs: &mut GameSettings,
    p: &Press,
    settings: &mut SettingsRes,
    controls: &mut Controls,
    frames: u8,
) -> bool {
    let Some(mut sub) = gs.sub else {
        return false;
    };
    if sub.phase == Phase::Up {
        input(gs, &mut sub, p, settings, controls);
        if gs.sub.is_some() {
            gs.sub = Some(sub);
        }
        return true;
    }
    // The waits count game frames (the exe subtracts each frame's delta).
    for _ in 0..frames {
        let Some(next) = sub.step() else {
            gs.sub = None;
            gs.hold = LIST_SETTLE;
            return true;
        };
        sub.phase = next;
        if next == Phase::Up {
            break;
        }
    }
    gs.sub = Some(sub);
    true
}

impl Sub {
    /// One frame of a wait; None when the page has closed.
    fn step(&self) -> Option<Phase> {
        let appear = match self.kind {
            Kind::Brightness => WINDOW_FRAMES,
            _ => FILTER_APPEAR,
        };
        Some(match self.phase {
            Phase::Wait(n) if n > 1 => Phase::Wait(n - 1),
            Phase::Wait(_) => Phase::Appear(appear),
            Phase::Appear(n) if n > 1 => Phase::Appear(n - 1),
            Phase::Appear(_) | Phase::Up => Phase::Up,
            Phase::Close(n) if n > 1 => Phase::Close(n - 1),
            Phase::Close(_) => return None,
        })
    }
}

fn input(
    gs: &mut GameSettings,
    sub: &mut Sub,
    p: &Press,
    settings: &mut SettingsRes,
    controls: &mut Controls,
) {
    let s = &mut settings.current;
    let d = if p.right {
        1
    } else if p.left {
        -1
    } else {
        0
    };
    match sub.kind {
        Kind::Brightness => {
            if d != 0 {
                // The value previews at once (FUN_14051a3f0 -> FUN_1405061a0).
                let (n, moved) = brightness_step(s.screen_brightness, d);
                s.screen_brightness = n;
                if moved {
                    gs.menu.play(Cue::Cursor);
                }
            } else if p.back {
                gs.menu.play(Cue::Back);
                s.screen_brightness = sub.before.0;
                sub.phase = Phase::Close(WINDOW_FRAMES);
            } else if p.decide {
                gs.menu.play(Cue::Decide);
                settings.save_if_changed();
                committed(gs, settings);
                sub.phase = Phase::Close(WINDOW_FRAMES);
            }
        }
        Kind::Filter => {
            if p.up || p.down {
                let row = usize::from(p.down);
                if row != sub.row {
                    sub.row = row;
                    gs.menu.play(Cue::Cursor);
                }
            } else if d != 0 {
                if let Some((kind, strength, sound)) =
                    filter_step(sub.row, s.vision_type, s.vision_severity, d as i8)
                {
                    // Previewed at once (LAB_1405061f0 -> FUN_140125d00).
                    s.vision_type = kind;
                    s.vision_severity = strength;
                    if sound {
                        gs.menu.play(Cue::Cursor);
                    }
                }
            } else if p.back {
                gs.menu.play(Cue::Back);
                (s.vision_type, s.vision_severity) = (sub.before.1, sub.before.2);
                sub.phase = Phase::Close(FILTER_CLOSE);
            } else if p.decide {
                gs.menu.play(Cue::Decide);
                settings.save_if_changed();
                committed(gs, settings);
                sub.phase = Phase::Close(FILTER_CLOSE);
            }
        }
        Kind::Layout => {
            if p.up && sub.row > 0 {
                sub.row -= 1;
                gs.menu.play(Cue::Cursor);
            } else if p.down && sub.row < 2 {
                sub.row += 1;
                gs.menu.play(Cue::Cursor);
            } else if p.back {
                gs.menu.play(Cue::Back);
                gs.sub = None;
            } else if p.decide && sub.row != usize::from(s.keyboard_layout) {
                // The same layout again does nothing (no sound).
                super::change_layout(gs, sub.row as u8, settings, controls);
                if gs.ask.is_none() {
                    committed(gs, settings);
                }
            }
        }
    }
}

/// A page's values are saved: the list's cancel keeps them.
fn committed(gs: &mut GameSettings, settings: &SettingsRes) {
    if gs.before.is_some() {
        gs.before = Some(settings.current.clone());
    }
}

/// A text slot's text with the slot's size, alignment and edge.
fn slot_text(art: &Art, f: &mut Ui2dFrame, t: &DrawText, text: &str, color: Option<[f32; 4]>) {
    let slot = t.slot.and_then(|i| art.file(Sheet::Settings).texts.get(i));
    let size = slot.map_or(15., |s| f32::from(s.size));
    let (align, edge) = slot.map_or((0, 0), |s| (s.align, s.edge));
    art.text(f, text, t.at, size, align, color.unwrap_or(t.color), edge);
}

/// A text slot holding one icon glyph (a key cap, the decide key).
fn slot_icon(art: &Art, f: &mut Ui2dFrame, t: &DrawText, code: u16) {
    let slot = t.slot.and_then(|i| art.file(Sheet::Settings).texts.get(i));
    let size = slot.map_or(15., |s| f32::from(s.size));
    let align = slot.map_or(0, |s| s.align);
    art.icon(f, code, t.at, size, align, t.color);
}

/// The warning colour E022 (0xb41419ff, doubled and clamped).
const WARNING: [f32; 4] = [1., 50. / 255., 40. / 255., 1.];

/// The key help of 561 / 1023: text, decide key, "OK", cancel key,
/// "Cancel" (0x330501 or 0x330d01, 0x330504, 0x330502, 0x330505,
/// 0x330503). The keys are E3D0 / E3D1: in keyboard mode the Main keys of
/// Confirm and Cancel (DAT_140782820 / 822, FUN_140503aa0).
fn key_help(art: &Art, f: &mut Ui2dFrame, texts: &[DrawText], help: &str, controls: &Controls) {
    let caps = sprite_player::key_caps(&controls.bindings);
    for t in texts {
        match t.layer {
            0 => slot_text(art, f, t, help, None),
            1 => slot_icon(art, f, t, caps[0]),
            2 => slot_text(art, f, t, "OK", None),
            3 => slot_icon(art, f, t, caps[1]),
            4 => slot_text(art, f, t, "Cancel", None),
            _ => {}
        }
    }
}

/// Draws the open page.
pub(super) fn draw(
    menu: &mut CollectionMenu,
    f: &mut Ui2dFrame,
    sub: &Sub,
    s: &visual::settings::Settings,
    controls: &Controls,
) {
    let Some(anim) = sub.anim() else { return };
    match sub.kind {
        Kind::Brightness => {
            menu.node(f, KEY_PAGE + 551, Sheet::Settings, (550, 551), anim, None);
            let (_, window) = menu.node(f, KEY_PAGE + 552, Sheet::Settings, (550, 552), anim, None);
            let (help, _) = menu.node(f, KEY_PAGE + 561, Sheet::Settings, (550, 561), anim, window);
            let frame = f32::from(s.screen_brightness + 50) * BRIGHT_FRAMES;
            let (value, _) = menu.node_at(
                f,
                KEY_PAGE + 562,
                Sheet::Settings,
                (550, 562),
                (5, Some(frame)),
                window,
            );
            let Some(art) = &menu.art else { return };
            key_help(art, f, &help, "Set display brightness.", controls);
            if let Some(t) = value.first() {
                slot_text(art, f, t, &s.screen_brightness.to_string(), None);
            }
        }
        Kind::Filter => {
            let kind = s.vision_type.min(3);
            menu.node(
                f,
                KEY_PAGE + 1021,
                Sheet::Settings,
                (1020, 1021),
                anim,
                None,
            );
            let (_, window) = menu.node(
                f,
                KEY_PAGE + 1022,
                Sheet::Settings,
                (1020, 1022),
                anim,
                None,
            );
            let (help, _) = menu.node(
                f,
                KEY_PAGE + 1023,
                Sheet::Settings,
                (1020, 1023),
                anim,
                window,
            );
            // FUN_14051ac20: the chosen row's look.
            let (filters_look, strength_look) = if sub.row == 0 {
                ((4, Some(0.)), (if kind == 0 { 5 } else { 0 }, None))
            } else {
                ((0, None), (4, Some(if kind == 0 { 1. } else { 0. })))
            };
            let (filters, _) = menu.node_at(
                f,
                KEY_PAGE + 1024,
                Sheet::Settings,
                (1020, 1024),
                filters_look,
                window,
            );
            let (strength, strength_block) = menu.node_at(
                f,
                KEY_PAGE + 1025,
                Sheet::Settings,
                (1020, 1025),
                strength_look,
                window,
            );
            // FUN_14051ad60: the slider, greyed (anim 7) with the filter off.
            let frame = f32::from(s.vision_severity.clamp(1, 10) - 1) * STRENGTH_FRAMES;
            let (number, _) = menu.node_at(
                f,
                KEY_PAGE + 1026,
                Sheet::Settings,
                (1020, 1026),
                (if kind == 0 { 7 } else { 5 }, Some(frame)),
                strength_block,
            );
            // FUN_14051ace0: the arrows where the type can still move.
            if kind > 0 {
                menu.node(
                    f,
                    KEY_PAGE + 1027,
                    Sheet::Settings,
                    (1020, 1027),
                    anim,
                    window,
                );
            }
            if kind < 3 {
                menu.node(
                    f,
                    KEY_PAGE + 1028,
                    Sheet::Settings,
                    (1020, 1028),
                    anim,
                    window,
                );
            }
            let Some(art) = &menu.art else { return };
            key_help(
                art,
                f,
                &help,
                "Set color filters.\nAdjust the slider to change the strength.",
                controls,
            );
            for t in &filters {
                let text = if t.layer == 0 {
                    "Filters"
                } else {
                    VISION_NAMES[usize::from(kind)]
                };
                slot_text(art, f, t, text, None);
            }
            if let Some(t) = strength.first() {
                slot_text(art, f, t, "Strength", None);
            }
            if let Some(t) = number.first() {
                slot_text(art, f, t, &s.vision_severity.to_string(), None);
            }
        }
        Kind::Layout => {
            let (_, panel) = menu.node(f, KEY_PAGE + 251, Sheet::Settings, (250, 251), anim, None);
            // 252 shows; its 269 / 270 are hidden (FUN_14051f270 state 0).
            menu.node(f, KEY_PAGE + 252, Sheet::Settings, (250, 252), anim, None);
            let mut light = None;
            for (row, anchor) in [261u16, 262, 263].into_iter().enumerate() {
                let (_, at) = menu.node(
                    f,
                    KEY_PAGE + u32::from(anchor),
                    Sheet::Settings,
                    (250, anchor),
                    anim,
                    panel,
                );
                let key = KEY_PANEL + row as u32 * 8;
                let on = row == sub.row;
                let (texts, button) = menu.node(
                    f,
                    key,
                    Sheet::Settings,
                    (850, 851),
                    if on { 4 } else { 0 },
                    at,
                );
                if row == usize::from(s.keyboard_layout) {
                    menu.node(f, key + 2, Sheet::Settings, (850, 862), 0, button);
                }
                if let Some(art) = &menu.art
                    && let Some(t) = texts.first()
                {
                    slot_text(art, f, t, key_config::LAYOUTS[row], None);
                }
                if on && let Some(b) = at {
                    // The light cursor at the row + (265, -5) (DAT_1405ff070,
                    // DAT_140623c80).
                    light = Some([b.p[0] + 265., b.p[1] - 5.]);
                }
            }
            if let Some(at) = light {
                menu.light_cursor(f, super::KEY_CURSOR, at);
            }
        }
    }
}

/// Where Key Configuration's list starts so that `cursor` shows.
pub(super) fn key_top(top: usize, cursor: usize) -> usize {
    if cursor < top {
        cursor
    } else if cursor >= top + KEY_ROWS_SHOWN {
        cursor + 1 - KEY_ROWS_SHOWN
    } else {
        top
    }
    .min(key_config::ROWS.len() - KEY_ROWS_SHOWN)
}

/// FUN_140520d50's frames for a row: the row's own (0, 1 a Main
/// unassigned, 2 both locked) and its Main and Sub cells'.
pub(super) fn row_frames(bits: u8, chosen: Option<usize>) -> (u8, u8, u8) {
    let row = if bits & 3 == 3 {
        2
    } else if bits & 0x30 != 0 {
        1
    } else if bits & 0xc != 0 {
        2
    } else {
        0
    };
    let unassigned = bits & 0x10 != 0;
    let (main, sub) = match chosen {
        Some(1) => (if unassigned { 9 } else { 3 }, 2),
        Some(_) => (if unassigned { 8 } else { 1 }, 4),
        None => (if unassigned { 9 } else { 0 }, 0),
    };
    (row, main, sub)
}

/// FUN_140520d50's key pictures for a key: the keyboard's frame (a key
/// cap under 100) and the mouse's (a cap of 100 or more, less 100).
pub(super) fn picture_frames(code: u32, layout: u8) -> (u8, u8) {
    match key_config::key_cap(code, layout) {
        Some(c) if c >= 100 => (NO_KEY, c - 100),
        Some(c) => (c, NO_BUTTON),
        None => (NO_KEY, NO_BUTTON),
    }
}

/// Key Configuration on layout 300.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_keys(
    menu: &mut CollectionMenu,
    f: &mut Ui2dFrame,
    keys: &KeyConfig,
    (cursor, column, top): (usize, usize, usize),
    capturing: bool,
    band: &Band,
    layout: u8,
) {
    let s = Sheet::Settings;
    let k = |id: u16| KEY_PAGE + 300 + u32::from(id);
    let cap = usize::from(capturing);
    let (_, back) = menu.node(f, k(340), s, (300, 340), 1, None);
    let (help, _) = menu.node(f, k(331), s, (300, 331), 1, back);
    let (_, frame) = menu.node(f, k(302), s, (300, 302), 1, None);
    let mut heads = Vec::new();
    for id in [338u16, 339, 337] {
        heads.push(menu.node(f, k(id), s, (300, id), 1, frame).0);
    }
    let (_, inner) = menu.node(f, k(0), s, (300, 0), 1, frame);
    menu.node(f, k(329), s, (300, 329), 1, inner);
    let (_, board) = menu.node(f, k(303), s, (300, 303), 4 + cap, inner);
    menu.node_at(
        f,
        k(332),
        s,
        (300, 332),
        (
            1,
            Some(f32::from(KEYBOARD_PICTURE[usize::from(layout.min(2))])),
        ),
        inner,
    );
    let [main, sub] = keys.cells[cursor.min(key_config::ROWS.len() - 1)];
    let (main_key, main_button) = picture_frames(main, layout);
    let (sub_key, sub_button) = picture_frames(sub, layout);
    for (id, frame_at) in [
        (333u16, main_key),
        (334, main_button),
        (341, sub_key),
        (342, sub_button),
    ] {
        menu.node_at(
            f,
            k(id),
            s,
            (300, id),
            (4 + cap, Some(f32::from(frame_at))),
            board,
        );
    }
    // The scroll bar (node 335; 336 hidden) and its knob, sequence 113 held
    // at shown / rows x 248, placed at top / rows x 248 (FUN_140507600).
    let rows = key_config::ROWS.len() as f32;
    let (_, bar) = menu.node(f, k(335), s, (300, 335), 1, frame);
    menu.sequence_at(
        f,
        k(336),
        s,
        113,
        (0, Some(KEY_ROWS_SHOWN as f32 / rows * 248.)),
        [0., top as f32 / rows * 248.],
        bar,
        [1.; 4],
    );
    // Node 1002's place in a row (the light cursor's, FUN_140520ab0).
    let light_at = menu.art.as_ref().and_then(|a| {
        let file = a.file(s);
        let layout = file.layout(1000)?;
        let (i, _) = file.node(1000, 1002)?;
        Some(file.node_position(layout, i))
    });
    let mut light = None;
    let mut rows_drawn = Vec::new();
    for (slot, anchor) in (311u16..=320).enumerate() {
        let row = top + slot;
        if row >= key_config::ROWS.len() {
            break;
        }
        let (_, at) = menu.node(f, k(anchor), s, (300, anchor), 1, frame);
        let bits = keys.row_bits(row);
        let chosen = row == cursor;
        let (row_frame, main_frame, sub_frame) = row_frames(bits, chosen.then_some(column));
        let anim = if chosen {
            4
        } else if capturing {
            3
        } else {
            0
        };
        let key = KEY_ROW + slot as u32 * 16;
        let (label, _) = menu.node_at(
            f,
            key,
            s,
            (1000, 1001),
            (anim, Some(f32::from(row_frame))),
            at,
        );
        // A waiting cell blinks (state 5 / 7 for a Main, 6 for a Sub).
        let mark = |col: usize| {
            if chosen && capturing && col == column {
                Some(match col {
                    0 if bits & 0x10 != 0 => 7,
                    0 => 5,
                    _ => 6,
                })
            } else {
                None
            }
        };
        let look = |col: usize, frame_at: u8| match mark(col) {
            Some(a) => (a, None),
            None => (anim, Some(f32::from(frame_at))),
        };
        let (main_text, _) = menu.node_at(f, key + 3, s, (1000, 1003), look(0, main_frame), at);
        let (sub_text, _) = menu.node_at(f, key + 4, s, (1000, 1004), look(1, sub_frame), at);
        if bits & 1 != 0 {
            menu.node(f, key + 5, s, (1000, 1005), anim, at);
        }
        if bits & 2 != 0 {
            menu.node(f, key + 6, s, (1000, 1006), anim, at);
        }
        if chosen && let (Some(b), Some([x, y])) = (at, light_at) {
            light = Some([b.p[0] + x, b.p[1] + y]);
        }
        rows_drawn.push((row, label, main_text, sub_text));
    }
    if let Some(at) = light {
        menu.light_cursor(f, super::KEY_CURSOR, at);
    }
    // The warning band (layout 500, 0x348305).
    let band_text = band.anim().map(|a| {
        let (_, b) = menu.node(f, KEY_PAGE + 501, s, (500, 501), a, None);
        menu.node(f, KEY_PAGE + 511, s, (500, 511), a, b).0
    });
    let Some(art) = &menu.art else { return };
    for (texts, label) in heads
        .iter()
        .zip(["Main", "Sub", "Title: KINGDOM HEARTS II FINAL MIX"])
    {
        if let Some(t) = texts.first() {
            slot_text(art, f, t, label, None);
        }
    }
    for (row, label, main_text, sub_text) in &rows_drawn {
        if let Some(t) = label.first() {
            slot_text(art, f, t, key_config::ROWS[*row].0, None);
        }
        let [m, sb] = keys.cells[*row];
        for (texts, code) in [(main_text, m), (sub_text, sb)] {
            if let Some(t) = texts.first() {
                slot_icon(art, f, t, sprite_player::key_id(code));
            }
        }
    }
    // The help (FUN_140520d50 / FUN_140521a70): 0x348306 while a cell
    // waits, 0x348307 on a locked row, else 0x348302; the E022 parts in the
    // warning colour.
    if let Some(t) = help.first() {
        let bits = keys.row_bits(cursor);
        if capturing {
            slot_text(art, f, t, "Select a key to assign an action.", None);
        } else if bits & 3 == 3 {
            slot_text(
                art,
                f,
                t,
                "This action cannot be assigned to a different key.",
                Some(WARNING),
            );
        } else {
            two_lines(
                art,
                f,
                t,
                "Select an action to assign.",
                "Settings will be reflected once they're saved.",
            );
        }
    }
    if let Some(texts) = band_text
        && let Some(t) = texts.first()
    {
        slot_text(
            art,
            f,
            t,
            "Key configurations have been changed.",
            Some(WARNING),
        );
    }
}

/// A two-line help whose second line is in the warning colour.
fn two_lines(art: &Art, f: &mut Ui2dFrame, t: &DrawText, first: &str, second: &str) {
    let slot = t.slot.and_then(|i| art.file(Sheet::Settings).texts.get(i));
    let size = slot.map_or(15., |s| f32::from(s.size));
    let (align, edge) = slot.map_or((0, 0), |s| (s.align, s.edge));
    art.text(f, first, t.at, size, align, t.color, edge);
    // The line pitch: the font's line height and the slots' 6-unit gap.
    let below = [t.at[0], t.at[1] + art.line_height(size) + 6.];
    art.text(f, second, below, size, align, WARNING, edge);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brightness_steps_clamp_without_the_sound() {
        assert_eq!(brightness_step(0, 1), (1, true));
        assert_eq!(brightness_step(50, 1), (50, false));
        assert_eq!(brightness_step(-50, -1), (-50, false));
        // The slider's frame spans the 248-frame sequence.
        assert!(((100. * BRIGHT_FRAMES) - 245.54).abs() < 0.01);
        assert!(((9. * STRENGTH_FRAMES) - 248.).abs() < 0.01);
    }

    #[test]
    fn the_strength_waits_for_a_filter() {
        assert_eq!(filter_step(0, 0, 1, 1), Some((1, 1, true)));
        assert_eq!(filter_step(0, 3, 1, 1), Some((3, 1, false)));
        assert_eq!(filter_step(1, 0, 1, 1), None);
        assert_eq!(filter_step(1, 2, 10, 1), Some((2, 10, false)));
        assert_eq!(filter_step(1, 2, 4, -1), Some((2, 3, true)));
    }

    #[test]
    fn the_rows_frames_follow_their_bits_and_the_column() {
        // A plain row, chosen on Main / Sub, and not chosen.
        assert_eq!(row_frames(0, Some(0)), (0, 1, 4));
        assert_eq!(row_frames(0, Some(1)), (0, 3, 2));
        assert_eq!(row_frames(0, None), (0, 0, 0));
        // A Main unassigned (0x10), a camera row (both locked).
        assert_eq!(row_frames(0x10, None), (1, 9, 0));
        assert_eq!(row_frames(0x10, Some(0)), (1, 8, 4));
        assert_eq!(row_frames(3, None), (2, 0, 0));
    }

    #[test]
    fn the_pictures_take_keys_or_mouse_buttons() {
        // Q on QWERTY, the left mouse button, nothing.
        assert_eq!(picture_frames(0x10, 0), (0x17, NO_BUTTON));
        assert_eq!(picture_frames(0x1000, 0), (NO_KEY, 0));
        assert_eq!(picture_frames(0, 0), (NO_KEY, NO_BUTTON));
    }

    #[test]
    fn the_key_list_keeps_the_cursor_in_view() {
        assert_eq!(key_top(0, 9), 0);
        assert_eq!(key_top(0, 10), 1);
        assert_eq!(key_top(5, 2), 2);
        assert_eq!(key_top(0, 24), 15);
    }

    #[test]
    fn the_band_appears_holds_and_goes() {
        let mut b = Band::default();
        assert_eq!(b.anim(), None);
        b.step(true);
        assert_eq!(b.anim(), Some(1));
        for _ in 0..BAND_FRAMES {
            b.step(true);
        }
        assert_eq!(b.anim(), Some(0));
        b.step(false);
        assert_eq!(b.anim(), Some(2));
        for _ in 0..BAND_FRAMES {
            b.step(false);
        }
        assert_eq!(b.anim(), None);
    }

    #[test]
    fn a_page_waits_appears_and_closes_in_frames() {
        let s = visual::settings::Settings::default();
        let mut b = Sub::open(Kind::Brightness, &s);
        let mut n = 0;
        while b.phase != Phase::Up {
            b.phase = b.step().unwrap();
            n += 1;
        }
        // 15 frames while the list goes, the window's 20.
        assert_eq!(n, OPEN_WAIT + WINDOW_FRAMES);
        b.phase = Phase::Close(2);
        b.phase = b.step().unwrap();
        assert!(b.step().is_none());
    }

    #[test]
    fn pages_hide_the_list_once_it_has_gone() {
        let s = visual::settings::Settings::default();
        let mut b = Sub::open(Kind::Brightness, &s);
        assert!(!b.hides_list());
        b.phase = Phase::Up;
        assert!(b.hides_list());
        assert_eq!(b.anim(), Some(0));
        let l = Sub::open(Kind::Layout, &s);
        assert!(!l.hides_list());
        assert_eq!(l.anim(), Some(1));
    }
}
