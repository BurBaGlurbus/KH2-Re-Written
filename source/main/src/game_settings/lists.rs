//! The overlay's lists drawn as CSettingMenu and its page classes draw
//! them on `setting_1525.l2d`:
//!
//! - the main list (FUN_1404f94b0 state 0xc): layout 150's
//!   frame and panel with the description (node 182, FUN_1404f8960), and
//!   six layout-700 rows at its nodes 161..166 (text 701: 0x320002..7;
//!   anim 4 on the cursor and 0 otherwise, 5 and 3 while a page has the
//!   input, FUN_1404f7eb0);
//! - beside it the page of the main cursor's row, shown while that row is
//!   chosen (FUN_1404f9180) and dimmed (rows anim 3, FUN_140508850) until
//!   it is opened: layout 200 with its rows at nodes 211..215, one
//!   layout-750 row (label 752 above the value 751) or layout-950 row
//!   (label 952, value and slider 962) each (CDisplayMenu FUN_140507c40,
//!   CSoundMenu FUN_14050a180, CGamePadMenu FUN_14050bba0 with layout 400,
//!   CKeyboardMenu FUN_14050dae0 with layout 350); an open page's rows are
//!   4 on the cursor and 0 otherwise, 5 and 3 while one of its own pages
//!   is up (FUN_140507ef0);
//! - Before You Stream... (CCautionMenu FUN_1405098a0 / FUN_140509f50):
//!   layout 450 in anim 3, its title and body (461: 0x350000, 0x350100)
//!   and the site's address (462: 0x350201; anim 4 while open, 5 as it
//!   opens the browser).
//!
//! The words are the menus' own (`<lang>/ctd/ct00100.ctd`). The rewrite's
//! rows are fewer than the exe's: Display has no Display Resolution (the
//! rewrite keeps no resolution: its window takes any size and fullscreen
//! keeps the desktop's mode) and Sound no Voices (the rewrite's mixer has
//! no voice bus); its rows take the first anchors [rewrite]. Gamepad's
//! Confirm is a layout-800 row with the decide button's glyph. The rows
//! open their panels and slider edits (`choices`).
use super::{GameSettings, Page};
use crate::launcher::collection_menu::{Art, CollectionMenu, Sheet};
use data::l2d_play::{Block, DrawText};
use visual::key_config;
use visual::overlay::Ui2dFrame;
use visual::settings::Settings;

/// Sequence keys of the lists (below `collection_menu::KEEP`, apart from
/// the pages' and the first run's).
const KEY_MAIN: u32 = 9000;
const KEY_PAGE: u32 = 9200;
const KEY_ROW: u32 = 9300;
const KEY_CAUTION: u32 = 9700;
/// The main rows' anchors (DAT_140782a28) and the page rows'
/// (DAT_1407831a0 and its siblings).
const MAIN_ANCHORS: [u16; 6] = [161, 162, 163, 164, 165, 166];
const PAGE_ANCHORS: [u16; 5] = [211, 212, 213, 214, 215];
/// The main list's light beside a row (DAT_1405fc9e0, DAT_140623c88).
const MAIN_LIGHT: [f32; 2] = [196., -10.];
/// The main rows' words and help (table 0x140782a38).
const MAIN_TEXT: [(u32, &str); 6] = [
    (0x320002, "Display"),
    (0x320003, "Sound"),
    (0x320004, "Gamepad"),
    (0x320005, "Keyboard"),
    (0x320006, "Before You Stream..."),
    (0x320007, "Quit Game"),
];
/// The volume and strength sliders' frames per step (DAT_1405fe2d0) and
/// their end (DAT_1405fe2d4).
const SLIDER_STEP: f32 = 27.555_555;
const SLIDER_END: f32 = 248.;
/// The keyboard picture's frame per layout (DAT_140783238).
const KEYBOARD_FRAME: [f32; 3] = [4., 3., 5.];

/// A page row: which row layout, its label and help, its value.
struct Row {
    slider: bool,
    label: (u32, &'static str),
    help: (u32, &'static str),
    value: String,
    /// A slider's frame (layout 950's node 962).
    frame: f32,
    /// Confirm's row (layout 800): the value is this icon glyph.
    glyph: Option<u16>,
}

fn row(label: (u32, &'static str), help: (u32, &'static str), value: String) -> Row {
    Row {
        slider: false,
        label,
        help,
        value,
        frame: 0.,
        glyph: None,
    }
}

/// A volume slider row (FUN_14050ada0: `(v - 1) * 27.555555`, the end
/// frame out of 1..=10; the rewrite's 0 stands at the start [rewrite]).
fn volume(label: (u32, &'static str), help: (u32, &'static str), v: u8) -> Row {
    Row {
        slider: true,
        label,
        help,
        value: v.to_string(),
        frame: if v <= 10 {
            f32::from(v.saturating_sub(1)) * SLIDER_STEP
        } else {
            SLIDER_END
        },
        glyph: None,
    }
}

/// The main row a page belongs to.
#[cfg(test)]
fn main_row(page: Page) -> Option<usize> {
    match page {
        Page::Main => None,
        Page::Display => Some(0),
        Page::Sound => Some(1),
        Page::Gamepad => Some(2),
        Page::Keyboard | Page::Keys => Some(3),
        Page::Caution => Some(4),
    }
}

/// The page under main row `row`.
pub(super) fn page_of(row: usize) -> Option<Page> {
    [
        Page::Display,
        Page::Sound,
        Page::Gamepad,
        Page::Keyboard,
        Page::Caution,
    ]
    .get(row)
    .copied()
}

/// The words of message `key`.
fn msg(art: Option<&Art>, (key, fallback): (u32, &str)) -> String {
    art.map_or(fallback, |a| a.message(key, fallback))
        .to_owned()
}

/// What the pages show that lives in the controls rather than the
/// settings: Mouse Sensitivity (the slider's value while it is edited)
/// and Confirm.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Live {
    pub sensitivity: u16,
    pub swap_confirm: bool,
}

/// The rows of a layout-200 page, in the menus' words.
fn page_rows(art: Option<&Art>, page: Page, s: &Settings, custom: bool, live: Live) -> Vec<Row> {
    let m = |k: (u32, &'static str)| msg(art, k);
    match page {
        Page::Display => {
            // FUN_140508b20: the screen mode's name, On / Off, "%d", the
            // filter's name with "%s　【%d】" while one is on.
            let mode = [
                (0x330203, "Windowed"),
                (0x330202, "Borderless Fullscreen"),
                (0x330201, "Fullscreen"),
            ][usize::from(s.display.min(2))];
            let sync = if s.vsync {
                (0x330b01, "On")
            } else {
                (0x330b02, "Off")
            };
            let names = [
                (0x330c01, "Off"),
                (0x330c02, "Type 1 (Protanopia)"),
                (0x330c03, "Type 2 (Deuteranopia)"),
                (0x330c04, "Type 3 (Tritanopia)"),
            ];
            let kind = usize::from(s.vision_type.min(3));
            let filter = if kind == 0 {
                m(names[0])
            } else {
                format!(
                    "{}\u{3000}\u{3010}{}\u{3011}",
                    m(names[kind]),
                    s.vision_severity
                )
            };
            // Frame Rate: the record's choice (DAT_140783178); a cap the
            // camp's Graphics page set that is none of them shows its
            // number [rewrite].
            let rate = if s.custom_frame_cap {
                s.custom_cap.to_string()
            } else {
                match super::choices::FRAME_RATES
                    .iter()
                    .position(|&c| c == s.frame_cap)
                {
                    Some(i) => m(super::choices::frame_rate_label(i)),
                    None => s.frame_cap.to_string(),
                }
            };
            vec![
                row(
                    (0x330001, "Screen Mode"),
                    (0x330101, "Set screen display mode."),
                    m(mode),
                ),
                row(
                    (0x330003, "Frame Rate"),
                    (0x330103, "Set frame rate limit."),
                    rate,
                ),
                row(
                    (0x330004, "Refresh Rate"),
                    (0x330104, "Set frame rate and refresh rate sync on/off."),
                    m(sync),
                ),
                row(
                    (0x330005, "Display Brightness"),
                    (0x330105, "Set display brightness."),
                    s.screen_brightness.to_string(),
                ),
                row(
                    (0x330006, "Colorblind"),
                    (0x330106, "Set color filters and strength."),
                    filter,
                ),
            ]
        }
        Page::Sound => vec![
            volume(
                (0x338001, "Master Volume"),
                (0x338101, "Adjust the overall volume."),
                s.master_volume,
            ),
            volume(
                (0x338002, "BGM"),
                (0x338102, "Adjust the volume of background music."),
                s.music_volume,
            ),
            volume(
                (0x338003, "Sound Effects"),
                (0x338103, "Adjust the volume of sound effects."),
                s.effects_volume,
            ),
        ],
        Page::Gamepad => {
            // FUN_14050ccf0: Auto, or the type's name; Button Calibration
            // Not Set / Set (nothing is mapped here).
            let icons = match s.button_icons {
                0 => "Auto".to_owned(),
                n => m([
                    (0x340201, "Type 1"),
                    (0x340202, "Type 2"),
                    (0x340203, "Type 3"),
                ][usize::from(n.clamp(1, 3) - 1)]),
            };
            vec![
                // Confirm (layout 800): its label and the decide button's
                // glyph for the icon type (FUN_14050ccf0 -> FUN_14051b910).
                Row {
                    glyph: Some(super::choices::confirm_glyph(
                        s.button_icons,
                        live.swap_confirm,
                    )),
                    ..row(
                        (0x340001, "Confirm"),
                        (0x340101, "Set a button to the action Confirm."),
                        String::new(),
                    )
                },
                row(
                    (0x340002, "Button Icons"),
                    (0x340102, "Set a type for gamepad button icons."),
                    icons,
                ),
                row(
                    (0x340003, "Button Calibration"),
                    (0x340103, "Map gamepad buttons."),
                    m((0x340301, "Not Set")),
                ),
            ]
        }
        Page::Keyboard | Page::Keys => {
            // FUN_14050ea40: the layout's name, Default / Custom, the
            // sensitivity "%.1F" of (v + 10) / 10 on the slider at v * 6.2.
            let layout = usize::from(s.keyboard_layout.min(2));
            vec![
                row(
                    (0x348001, "Keyboard Layout"),
                    (0x348101, "Set keyboard layout."),
                    m([
                        (0x348201, key_config::LAYOUTS[0]),
                        (0x348202, key_config::LAYOUTS[1]),
                        (0x348203, key_config::LAYOUTS[2]),
                    ][layout]),
                ),
                row(
                    (0x348002, "Key Configuration"),
                    (0x348102, "Map keyboard keys."),
                    m(if custom {
                        (0x348402, "Custom")
                    } else {
                        (0x348401, "Default")
                    }),
                ),
                Row {
                    frame: super::choices::sensitivity_frame(live.sensitivity),
                    value: super::choices::sensitivity_text(live.sensitivity),
                    ..volume(
                        (0x348003, "Mouse Sensitivity"),
                        (0x348103, "Adjust camera sensitivity when using the mouse."),
                        0,
                    )
                },
            ]
        }
        Page::Main | Page::Caution => Vec::new(),
    }
}

/// A text slot's text in its own style.
fn slot_text(art: &Art, f: &mut Ui2dFrame, t: &DrawText, text: &str) {
    let slot = t.slot.and_then(|i| art.file(Sheet::Settings).texts.get(i));
    let size = slot.map_or(15., |s| f32::from(s.size));
    let (align, edge) = slot.map_or((0, 0), |s| (s.align, s.edge));
    art.text(f, text, t.at, size, align, t.color, edge);
}

/// The text anchor of a node's `k`-th slot.
fn slot(art: &Art, texts: &[DrawText], (layout, node): (u16, u16), k: usize) -> Option<DrawText> {
    let file = art.file(Sheet::Settings);
    let (_, n) = file.node(layout, node)?;
    let want = usize::try_from(n.first_text).ok()? + k;
    texts
        .iter()
        .find(|t| t.slot == Some(want))
        .cloned()
        .or_else(|| (k == 0).then(|| texts.first().cloned()).flatten())
}

/// What the lists show this frame.
pub(super) struct View {
    /// The main list's cursor row and whether a page has the input.
    pub main: usize,
    pub page_open: bool,
    /// The open page's cursor and whether one of its own pages is up.
    pub cursor: usize,
    pub sub_up: bool,
    /// Before You Stream... has just opened the browser (anim 5).
    pub caution_sent: bool,
    /// Layout 150's anim: 1, or 2 as a page takes the list's place.
    pub frame_anim: usize,
    pub live: Live,
    /// The open panel or slider: its help goes in the description
    /// (FUN_1404f8960).
    pub panel: Option<super::choices::Panel>,
    pub edit: Option<super::choices::Edit>,
}

impl View {
    pub fn of(gs: &GameSettings, frame_anim: usize, controls: &visual::input::Controls) -> Self {
        let page = gs.page.unwrap_or(Page::Main);
        let open = page != Page::Main;
        let sensitivity = match gs.edit {
            Some(e) if e.slider == super::choices::Slider::Sensitivity => e.value,
            _ => controls.bindings.sensitivity,
        };
        Self {
            main: if open { gs.main_cursor } else { gs.cursor },
            page_open: open,
            cursor: gs.cursor,
            // A page, panel or slider of the page's own has the input.
            sub_up: gs.sub.is_some() || gs.panel.is_some() || gs.edit.is_some(),
            caution_sent: page == Page::Caution && gs.hold > 0,
            frame_anim,
            live: Live {
                sensitivity,
                swap_confirm: controls.bindings.swap_confirm,
            },
            panel: gs.panel,
            edit: gs.edit,
        }
    }
}

/// Draws the main list and the page beside it; where the light cursor
/// goes, and the description's text.
pub(super) fn draw(
    menu: &mut CollectionMenu,
    f: &mut Ui2dFrame,
    v: &View,
    s: &Settings,
    custom: bool,
) -> Option<[f32; 2]> {
    let sheet = Sheet::Settings;
    let (_, frame) = menu.node(f, KEY_MAIN + 151, sheet, (150, 151), v.frame_anim, None);
    let (_, panel) = menu.node(f, KEY_MAIN + 152, sheet, (150, 152), v.frame_anim, None);
    menu.node(f, KEY_MAIN + 181, sheet, (150, 181), 0, panel);
    let (description, _) = menu.node(f, KEY_MAIN + 182, sheet, (150, 182), 0, panel);
    let mut light = None;
    let mut labels = Vec::new();
    for (row, &anchor) in MAIN_ANCHORS.iter().enumerate() {
        let (_, at) = menu.node(
            f,
            KEY_MAIN + u32::from(anchor),
            sheet,
            (150, anchor),
            1,
            frame,
        );
        let on = row == v.main;
        let anim = match (v.page_open, on) {
            (false, true) => 4,
            (false, false) => 0,
            (true, true) => 5,
            (true, false) => 3,
        };
        let (texts, _) = menu.node(
            f,
            KEY_MAIN + 20 + row as u32 * 2,
            sheet,
            (700, 701),
            anim,
            at,
        );
        labels.push(texts);
        if on
            && !v.page_open
            && let Some(b) = at
        {
            light = Some([b.p[0] + MAIN_LIGHT[0], b.p[1] + MAIN_LIGHT[1]]);
        }
    }
    let art = menu.art.as_ref();
    let mut help = msg(art, (0x320102 + v.main as u32, ""));
    // The page of the main cursor's row.
    match page_of(v.main) {
        Some(Page::Caution) => {
            let at = draw_caution(menu, f, v);
            if v.page_open {
                // State 1: the help 0x350101 and the light on the address.
                help = msg(
                    menu.art.as_ref(),
                    (0x350101, "Open a browser to view the official site."),
                );
                light = light.or(at);
            }
        }
        Some(page) => {
            if let Some((at, h)) = draw_page(menu, f, page, v, s, custom) {
                light = light.or(at);
                if v.page_open {
                    help = h;
                }
            }
            // A panel's or slider's own help (0x330e01.., 0x338105, ..).
            let own = match (v.panel, v.edit) {
                (Some(p), _) => Some(p.choice.help(p.row, s.button_icons)),
                (_, Some(e)) => Some(e.help()),
                _ => None,
            };
            if let Some(key) = own {
                help = msg(menu.art.as_ref(), key);
            }
        }
        None => {}
    }
    let Some(art) = &menu.art else { return light };
    for (row, texts) in labels.iter().enumerate() {
        if let Some(t) = texts.first() {
            slot_text(art, f, t, &msg(Some(art), MAIN_TEXT[row]));
        }
    }
    if let Some(t) = description.first() {
        // Confirm's help names its button with an icon glyph (0x340401..).
        if help.chars().any(|c| ('\u{e000}'..='\u{f8ff}').contains(&c)) {
            super::first_run::rich_text(art, f, Sheet::Settings, t, &help);
        } else {
            slot_text(art, f, t, &help);
        }
    }
    light
}

/// A layout-200 page: its picture layout (Gamepad 400, Keyboard 350), the
/// rows; the light cursor's place on the chosen row (when the page has
/// the input) and that row's help.
fn draw_page(
    menu: &mut CollectionMenu,
    f: &mut Ui2dFrame,
    page: Page,
    v: &View,
    s: &Settings,
    custom: bool,
) -> Option<(Option<[f32; 2]>, String)> {
    let sheet = Sheet::Settings;
    let rows = page_rows(menu.art.as_ref(), page, s, custom, v.live);
    match page {
        // CGamePadMenu makes layout 400 in anim 4, CKeyboardMenu layout 350
        // in anim 4 with its picture held at the layout (FUN_14050ea40).
        Page::Gamepad => {
            let (_, b) = menu.node(f, KEY_PAGE + 401, sheet, (400, 401), 4, None);
            menu.node(f, KEY_PAGE + 411, sheet, (400, 411), 4, b);
        }
        Page::Keyboard | Page::Keys => {
            let (_, b) = menu.node(f, KEY_PAGE + 351, sheet, (350, 351), 4, None);
            let at = KEYBOARD_FRAME[usize::from(s.keyboard_layout.min(2))];
            menu.node_at(f, KEY_PAGE + 361, sheet, (350, 361), (4, Some(at)), b);
        }
        _ => {}
    }
    // Layout 200 (made in anim 0); the scroll bar (216 / 217) stays hidden
    // with five rows or fewer (FUN_140507c40).
    let (_, base) = menu.node(f, KEY_PAGE + 203, sheet, (200, 203), 0, None);
    let mut light = None;
    let mut help = String::new();
    let mut words = Vec::new();
    for (k, r) in rows.iter().enumerate().take(PAGE_ANCHORS.len()) {
        let anchor = PAGE_ANCHORS[k];
        let (_, at) = menu.node(
            f,
            KEY_PAGE + u32::from(anchor),
            sheet,
            (200, anchor),
            0,
            base,
        );
        let on = v.page_open && k == v.cursor;
        let anim = match (v.page_open, v.sub_up, on) {
            (false, _, _) => 3,
            (true, false, true) => 4,
            (true, false, false) => 0,
            (true, true, true) => 5,
            (true, true, false) => 3,
        };
        let key = KEY_ROW + k as u32 * 8;
        let (layout, value, point, label) = if r.slider {
            (950, 962, 961, 952)
        } else if r.glyph.is_some() {
            (800, 801, 811, 802)
        } else {
            (750, 751, 761, 752)
        };
        let (_, boxed) = if r.slider {
            menu.node(f, key, sheet, (950, 951), anim, at)
        } else {
            (Vec::new(), None)
        };
        let (value_texts, value_block) = if r.slider {
            menu.node_at(
                f,
                key + 1,
                sheet,
                (layout, value),
                (anim, Some(r.frame)),
                boxed,
            )
        } else {
            menu.node(f, key + 1, sheet, (layout, value), anim, at)
        };
        let (_, point_block) = menu.node(
            f,
            key + 2,
            sheet,
            (layout, point),
            anim,
            if r.slider { boxed } else { value_block },
        );
        let (label_texts, _) = menu.node(f, key + 3, sheet, (layout, label), anim, at);
        words.push((value_texts, label_texts, layout, value, label));
        if on {
            light = point_block.map(|b: Block| b.p);
            help = msg(menu.art.as_ref(), r.help);
        }
    }
    let art = menu.art.as_ref()?;
    for ((value_texts, label_texts, layout, value, label), r) in words.iter().zip(&rows) {
        if let Some(t) = slot(art, label_texts, (*layout, *label), 0) {
            slot_text(art, f, &t, &msg(Some(art), r.label));
        }
        if let Some(t) = slot(art, value_texts, (*layout, *value), 0) {
            match r.glyph {
                Some(code) => super::choices::slot_icon(art, f, &t, code),
                None => slot_text(art, f, &t, &r.value),
            }
        }
    }
    Some((if v.sub_up { None } else { light }, help))
}

/// Before You Stream... on layout 450; the light point on the address row
/// (node 471, where FUN_1405098a0 puts the light cursor).
fn draw_caution(menu: &mut CollectionMenu, f: &mut Ui2dFrame, v: &View) -> Option<[f32; 2]> {
    let sheet = Sheet::Settings;
    let k = |id: u16| KEY_CAUTION + u32::from(id);
    let (_, root) = menu.node(f, k(451), sheet, (450, 451), 3, None);
    let (body, _) = menu.node(f, k(461), sheet, (450, 461), 3, root);
    let anim = match (v.page_open, v.caution_sent) {
        (false, _) => 3,
        (true, false) => 4,
        (true, true) => 5,
    };
    let (address, row) = menu.node(f, k(462), sheet, (450, 462), anim, root);
    let (_, point) = menu.node(f, k(471), sheet, (450, 471), 3, row);
    let light = point.map(|b| b.p);
    let Some(art) = &menu.art else { return light };
    if let Some(t) = slot(art, &body, (450, 461), 1) {
        slot_text(
            art,
            f,
            &t,
            &msg(Some(art), (0x350000, "Before You Stream...")),
        );
    }
    if let Some(t) = slot(art, &body, (450, 461), 0) {
        slot_text(art, f, &t, &msg(Some(art), (0x350100, "")));
    }
    if let Some(t) = address.first() {
        slot_text(art, f, t, &caution_address(Some(art)));
    }
    light
}

/// The site's address (0x350201 for the 1.5+2.5 games, FUN_1405098a0).
pub(super) fn caution_address(art: Option<&Art>) -> String {
    msg(art, (0x350201, "https://www.kingdomhearts.com/1525/us/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_follow_the_main_rows() {
        for row in 0..5 {
            let page = page_of(row).unwrap();
            assert_eq!(main_row(page), Some(row));
        }
        assert_eq!(page_of(5), None, "Quit Game has no page");
        assert_eq!(main_row(Page::Keys), Some(3));
    }

    #[test]
    fn sliders_take_the_volume_steps() {
        let r = volume((0, ""), (0, ""), 1);
        assert_eq!(r.frame, 0.);
        let r = volume((0, ""), (0, ""), 10);
        assert!((r.frame - SLIDER_END).abs() < 0.01);
        let r = volume((0, ""), (0, ""), 0);
        assert_eq!(r.frame, 0.);
    }

    #[test]
    fn the_display_rows_name_their_values() {
        let s = Settings {
            vision_type: 2,
            vision_severity: 4,
            ..Settings::default()
        };
        let live = Live {
            sensitivity: 25,
            swap_confirm: true,
        };
        let rows = page_rows(None, Page::Display, &s, false, live);
        assert_eq!(rows.len(), 5);
        assert_eq!(rows[1].value, "60", "Frame Rate");
        assert_eq!(
            rows[4].value,
            "Type 2 (Deuteranopia)\u{3000}\u{3010}4\u{3011}"
        );
        let rows = page_rows(None, Page::Sound, &s, false, live);
        assert!(rows.iter().all(|r| r.slider));
        let rows = page_rows(None, Page::Gamepad, &s, false, live);
        assert_eq!(rows[0].glyph, Some(0xe3f3), "Circle decides");
        let rows = page_rows(None, Page::Keyboard, &s, false, live);
        assert_eq!(rows[2].value, "3.5");
        assert!((rows[2].frame - 155.).abs() < 0.01);
    }
}
