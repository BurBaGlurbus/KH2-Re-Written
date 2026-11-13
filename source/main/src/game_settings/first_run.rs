//! The first run's question (SettingMenu::CInitialSettingMenu, ctor
//! FUN_1405111d0, update FUN_1405122e0): with no valid settings at boot
//! the exe's overlay opens by itself (the widget's first-run flag,
//! DAT_1407828b0) and asks the keyboard layout before anything else runs.
//! Here the rewrite's own settings file stands for config1525.dat: none
//! (or one that does not read) is a first run.
//!
//! Drawn on `initialsetting.l2d` as the class draws it: layout 1 (made in
//! anim 0, its root node 1 in anim 1) with the title band (node 2,
//! 0x328001), the key help (node 3, 0x328301 with the key icons swapped as
//! FUN_140511480 swaps them), the panel (node 10: 0x328003, or 0x328004 on
//! the question), the heading (node 35, 0x328002), the three rows (nodes
//! 21 / 23 / 25: 0x348201..3; anim 4 on the cursor, 0 otherwise, 7 when
//! decided), the keyboard picture (node 40 held at {1, 0, 2}[row],
//! DAT_140783260), the light cursor (sequence 111 at the row's light point
//! 27 / 28 / 29, FUN_140511d90) and the finger (sequence 104 at 22 / 24 /
//! 26, DAT_140783268). The question page (FUN_140511c50(1)): the rows and
//! the heading hide, Yes / No show (nodes 31 / 33: 0x358001 / 0x358002,
//! light points 38 / 39, finger 32 / 34) with the chosen layout (node 36)
//! under its heading (node 37); No is chosen first. The root plays anim 5
//! to leave a page and anim 6 to show the next (20 frames each).
//!
//! Yes: se7777 #2, the layout is stored, 7 frames, the whole layout's anim
//! 2 (20 frames), then layout 2's message (node 60: 0x358206 "Creating
//! system data...") while the settings are saved, 60 frames, the keys go
//! to the layout's defaults unless they are custom (FUN_1405064b0), the
//! message's anim 2 and 20 frames, and the overlay closes. No: se7777 #4,
//! 7 frames, back to the rows. Neither page takes a cancel.
use super::{GameSettings, Host, Press};
use crate::launcher::collection_menu::{Art, CollectionMenu, Cue, Sheet};
use crate::test_room::settings_room::SettingsRes;
use data::l2d_play::DrawText;
use visual::input::Controls;
use visual::key_config::KeyConfig;
use visual::overlay::Ui2dFrame;

/// The waits of FUN_1405122e0: 7 frames after a decide (0x40e00000), the
/// root's page anims 5 / 6 and the close anim 2 (20 frames in the art),
/// the message's 60 frames (0x42700000) and its 20-frame close
/// (0x41a00000).
const DECIDED: u8 = 7;
const ROOT: u8 = 20;
const MESSAGE: u8 = 60;
const MESSAGE_CLOSE: u8 = 20;

/// The rows' and buttons' nodes (DAT_140783258), their light points and
/// finger anchors (DAT_140783268).
const ROWS: [u16; 3] = [21, 23, 25];
const ROW_LIGHTS: [u16; 3] = [27, 28, 29];
const ROW_FINGERS: [u16; 3] = [22, 24, 26];
const BUTTONS: [u16; 2] = [31, 33];
const BUTTON_LIGHTS: [u16; 2] = [38, 39];
const BUTTON_FINGERS: [u16; 2] = [32, 34];
/// The keyboard picture's frame per layout (DAT_140783260).
const PICTURE: [f32; 3] = [1., 0., 2.];
/// The icons FUN_140511480 swaps in the key help: the text's (another set
/// for the language index 4) for the overlay's own.
const HELP_ICONS: [(char, char); 6] = [
    ('\u{e466}', '\u{e403}'),
    ('\u{e462}', '\u{e404}'),
    ('\u{e450}', '\u{e405}'),
    ('\u{e453}', '\u{e406}'),
    ('\u{e485}', '\u{e3f2}'),
    ('\u{e49c}', '\u{e3f3}'),
];

/// Sequence keys of this menu (below `collection_menu::KEEP`).
const KEY_LAYOUT: u32 = 8000;
const KEY_MESSAGE: u32 = 8500;
const KEY_LIGHT: u32 = 8600;
const KEY_FINGER: u32 = 8700;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// States 0..2: the art is read.
    Load,
    /// State 3: the rows.
    Rows,
    /// State 0xb: a row decided, frames before the root leaves.
    Decided(u8),
    /// States 0xc / 0xd: the root leaves the rows, then shows the question.
    ToQuestion(u8),
    Showing(u8),
    /// State 0xe: Yes / No.
    Question,
    /// State 0xf: No, frames before the root leaves; 0x10 / 0x11 back.
    No(u8),
    ToRows(u8),
    Returning(u8),
    /// State 4: Yes, frames before the layout closes; 5 its close.
    Yes(u8),
    Closing(u8),
    /// States 6 / 7: the message while the settings are saved.
    Saving(u8),
    /// State 8: the message's close.
    Done(u8),
}

/// The first run's menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct FirstRun {
    state: State,
    /// The layout row (0 QWERTY, 1 AZERTY, 2 QWERTZ).
    row: usize,
    /// The question's choice (Yes 0, No 1).
    button: usize,
    /// The root node's anim.
    root: usize,
}

impl FirstRun {
    /// The list starts on the stored layout (FUN_140507560 with
    /// record+0x20).
    pub fn new(layout: u8) -> Self {
        Self {
            state: State::Load,
            row: usize::from(layout.min(2)),
            button: 1,
            root: 1,
        }
    }

    /// The question page shows (FUN_140511c50(1)).
    fn question(&self) -> bool {
        matches!(
            self.state,
            State::Showing(_) | State::Question | State::No(_) | State::Yes(_) | State::Closing(_)
        ) || matches!(self.state, State::ToRows(_))
    }

    /// The node anim of a row / button: 7 decided, 4 on the cursor.
    fn pick_anim(&self, on: bool, decided: bool) -> usize {
        match (decided, on) {
            (true, true) => 7,
            (_, true) => 4,
            _ => 0,
        }
    }
}

/// One frame of the first run's menu.
pub(super) fn tick(
    gs: &mut GameSettings,
    p: &Press,
    settings: &mut SettingsRes,
    controls: &mut Controls,
    game: &mut dyn Host,
) {
    let Some(mut m) = gs.first else { return };
    let frames = game.tick().saturating_sub(gs.last_tick).min(8) as u8;
    gs.last_tick = game.tick();
    // A wait counts game frames: the frames left, or None when it is over.
    let wait = |n: u8| (frames == 0 || n > frames).then(|| n.saturating_sub(frames));
    m.state = match m.state {
        State::Load if gs.menu.art.is_some() => {
            let tick = game.tick();
            game.event(serde_json::json!({"event":"first_run_open","tick":tick}));
            State::Rows
        }
        State::Load => State::Load,
        State::Rows => {
            // The list handler (FUN_140507100): up / down, wrapping.
            if p.up || p.down {
                m.row = super::choices::wrap(m.row, ROWS.len(), p.down);
                gs.menu.play(Cue::Cursor);
            }
            if p.decide {
                gs.menu.play(Cue::Decide);
                State::Decided(DECIDED)
            } else {
                State::Rows
            }
        }
        State::Decided(n) if let Some(n) = wait(n) => State::Decided(n),
        State::Decided(_) => {
            m.root = 5;
            State::ToQuestion(ROOT)
        }
        State::ToQuestion(n) if let Some(n) = wait(n) => State::ToQuestion(n),
        State::ToQuestion(_) => {
            // The question starts on No (FUN_140507560(list, 2, 2, 1)).
            m.root = 6;
            m.button = 1;
            State::Showing(ROOT)
        }
        State::Showing(n) if let Some(n) = wait(n) => State::Showing(n),
        State::Showing(_) => State::Question,
        State::Question => {
            // FUN_140507560(list, 2, 2, 1, horizontal): left / right move
            // and wrap, so either press goes to the other button; up / down
            // do nothing (FUN_140507100).
            if p.left || p.right {
                m.button = super::choices::wrap(m.button, BUTTONS.len(), p.right);
                gs.menu.play(Cue::Cursor);
            }
            match (p.decide, m.button) {
                (true, 0) => {
                    // State 0xe Yes: the layout is stored (record+0x20).
                    gs.menu.play(Cue::Decide);
                    choose(settings, controls, m.row as u8);
                    State::Yes(DECIDED)
                }
                (true, _) => {
                    gs.menu.play(Cue::Back);
                    State::No(DECIDED)
                }
                _ => State::Question,
            }
        }
        State::No(n) if let Some(n) = wait(n) => State::No(n),
        State::No(_) => {
            m.root = 5;
            State::ToRows(ROOT)
        }
        State::ToRows(n) if let Some(n) = wait(n) => State::ToRows(n),
        State::ToRows(_) => {
            m.root = 6;
            State::Returning(ROOT)
        }
        State::Returning(n) if let Some(n) = wait(n) => State::Returning(n),
        State::Returning(_) => State::Rows,
        State::Yes(n) if let Some(n) = wait(n) => State::Yes(n),
        State::Yes(_) => State::Closing(ROOT),
        State::Closing(n) if let Some(n) = wait(n) => State::Closing(n),
        State::Closing(_) => {
            // State 6: the message window and the save (FUN_1404f8790(1)).
            settings.save_now();
            let tick = game.tick();
            let s = &settings.current;
            game.event(serde_json::json!({"event":"first_run_saved","tick":tick,
                "keyboard_layout":s.keyboard_layout,"keys":s.keys.is_some()}));
            State::Saving(MESSAGE)
        }
        State::Saving(n) if let Some(n) = wait(n) => State::Saving(n),
        State::Saving(_) => State::Done(MESSAGE_CLOSE),
        State::Done(n) if let Some(n) = wait(n) => State::Done(n),
        State::Done(_) => {
            // States 9 / 10: the menu goes and the overlay closes
            // (FUN_1404ed810 clears the first-run flag).
            gs.first = None;
            gs.open = false;
            gs.page = None;
            gs.menu.new_screen();
            let tick = game.tick();
            game.event(serde_json::json!({"event":"first_run_closed","tick":tick}));
            return;
        }
    };
    gs.first = Some(m);
}

/// The chosen layout: stored, and the keys moved to its defaults unless
/// they are custom (state 7: record+0x22 == 0 -> FUN_1405064b0).
fn choose(settings: &mut SettingsRes, controls: &mut Controls, layout: u8) {
    let custom =
        !KeyConfig::from_bindings(&controls.bindings).is_default(settings.current.keyboard_layout);
    if custom {
        settings.current.keyboard_layout = layout;
    } else {
        super::set_layout(layout, settings, controls);
    }
}

/// A text slot's text in its own style.
fn slot_text(art: &Art, f: &mut Ui2dFrame, t: &DrawText, text: &str) {
    let slot = t.slot.and_then(|i| art.file(Sheet::Initial).texts.get(i));
    let size = slot.map_or(12., |s| f32::from(s.size));
    let (align, edge) = slot.map_or((3, 1), |s| (s.align, s.edge));
    art.text(f, text, t.at, size, align, t.color, edge);
}

/// A line of text with icon-font glyphs (the private-use codes) in it,
/// aligned as its slot in `sheet` says.
pub(super) fn rich_text(art: &Art, f: &mut Ui2dFrame, sheet: Sheet, t: &DrawText, text: &str) {
    let slot = t.slot.and_then(|i| art.file(sheet).texts.get(i));
    let size = slot.map_or(11., |s| f32::from(s.size));
    let (align, edge) = slot.map_or((4, 1), |s| (s.align, s.edge));
    let icon = art.line_height(size);
    let parts = split_icons(text);
    let width: f32 = parts
        .iter()
        .map(|p| match p {
            Part::Text(s) => art.measure(s, size),
            Part::Icon(_) => icon,
        })
        .sum();
    let (h, _) = data::l2d_play::alignment(align);
    let mut x = t.at[0] - width * f32::from(h) / 2.;
    // Each piece keeps the slot's vertical alignment, left-aligned (the
    // align byte is horizontal * 3 + vertical, `l2d_play::alignment`).
    let left = align % 3;
    for p in parts {
        match p {
            Part::Text(s) => {
                art.text(f, &s, [x, t.at[1]], size, left, t.color, edge);
                x += art.measure(&s, size);
            }
            Part::Icon(c) => {
                art.icon(f, c, [x, t.at[1]], size, left, t.color);
                x += icon;
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Part {
    Text(String),
    Icon(u16),
}

/// Text and icon-font glyphs (U+E000..U+F8FF) apart.
fn split_icons(text: &str) -> Vec<Part> {
    let mut out = Vec::new();
    let mut run = String::new();
    for c in text.chars() {
        if ('\u{e000}'..='\u{f8ff}').contains(&c) {
            if !run.is_empty() {
                out.push(Part::Text(std::mem::take(&mut run)));
            }
            out.push(Part::Icon(c as u16));
        } else {
            run.push(c);
        }
    }
    if !run.is_empty() {
        out.push(Part::Text(run));
    }
    out
}

/// The key help with the icons swapped (FUN_140511480).
fn key_help(text: &str) -> String {
    text.chars()
        .map(|c| {
            HELP_ICONS
                .iter()
                .find(|(from, _)| *from == c)
                .map_or(c, |&(_, to)| to)
        })
        .collect()
}

/// Draws the first run's menu.
pub(super) fn draw(menu: &mut CollectionMenu, f: &mut Ui2dFrame, m: &FirstRun) {
    let s = Sheet::Initial;
    let k = |id: u16| KEY_LAYOUT + u32::from(id);
    let closing = matches!(m.state, State::Closing(_));
    let gone = matches!(m.state, State::Saving(_) | State::Done(_));
    if !gone {
        let all = if closing { 2 } else { 0 };
        let question = m.question();
        let (_, root) = menu.node(f, k(1), s, (1, 1), if closing { 2 } else { m.root }, None);
        let (panel, _) = menu.node(f, k(10), s, (1, 10), all, root);
        let (_, rows) = menu.node(f, k(20), s, (1, 20), all, root);
        let mut texts: Vec<(Vec<DrawText>, String)> = Vec::new();
        let mut light = None;
        let mut finger = None;
        let decided = matches!(m.state, State::Decided(_) | State::Yes(_) | State::No(_));
        if !question {
            let (heading, _) = menu.node(f, k(35), s, (1, 35), all, rows);
            texts.push((heading, msg(menu, 0x328002, "Keyboard Layout")));
            for (r, &node) in ROWS.iter().enumerate() {
                let on = r == m.row;
                let anim = if closing { 2 } else { m.pick_anim(on, decided) };
                let (label, row) = menu.node(f, k(node), s, (1, node), anim, rows);
                let (_, at) = menu.node(f, k(ROW_LIGHTS[r]), s, (1, ROW_LIGHTS[r]), all, row);
                let (_, hand) = menu.node(f, k(ROW_FINGERS[r]), s, (1, ROW_FINGERS[r]), all, row);
                texts.push((label, layout_name(menu, r)));
                if on {
                    light = at.map(|b| b.p);
                    finger = hand.map(|b| b.p);
                }
            }
        }
        let (_, group) = menu.node(f, k(30), s, (1, 30), all, root);
        if question {
            for (b, &node) in BUTTONS.iter().enumerate() {
                let on = b == m.button;
                let anim = if closing { 2 } else { m.pick_anim(on, decided) };
                let (label, button) = menu.node(f, k(node), s, (1, node), anim, group);
                let (_, at) = menu.node(
                    f,
                    k(BUTTON_LIGHTS[b]),
                    s,
                    (1, BUTTON_LIGHTS[b]),
                    all,
                    button,
                );
                let (_, hand) = menu.node(
                    f,
                    k(BUTTON_FINGERS[b]),
                    s,
                    (1, BUTTON_FINGERS[b]),
                    all,
                    button,
                );
                let (key, fallback) = [(0x358001, "Yes"), (0x358002, "No")][b];
                texts.push((label, msg(menu, key, fallback)));
                if on {
                    light = at.map(|b| b.p);
                    finger = hand.map(|b| b.p);
                }
            }
            let (chosen, _) = menu.node(f, k(36), s, (1, 36), all, group);
            texts.push((chosen, layout_name(menu, m.row)));
            let (heading, _) = menu.node(f, k(37), s, (1, 37), all, group);
            texts.push((heading, msg(menu, 0x328002, "Keyboard Layout")));
        }
        menu.node_at(f, k(40), s, (1, 40), (all, Some(PICTURE[m.row])), root);
        let (band, _) = menu.node(f, k(2), s, (1, 2), all, None);
        texts.push((band, msg(menu, 0x328001, "GAME SETTINGS")));
        let (help, _) = menu.node(f, k(3), s, (1, 3), all, None);
        let help_text = if question {
            msg(menu, 0x328004, "Begin with these settings?")
        } else {
            msg(menu, 0x328003, "Set keyboard layout.")
        };
        // The cursors stay up while the root changes pages: the light is
        // attached to the page's group (node 20, or 30 on the question,
        // FUN_140511d90) and the finger to the chosen row's or button's
        // node, so both ride the root's anim 5 out; when the next page
        // shows (anim 6) the light glides from where it stood to the new
        // choice (FUN_140505c30 without the snap) and the finger moves to
        // it (FUN_1405119b0 / FUN_1405118a0).
        if !closing {
            // Attached, the light rides the page out exactly (no glide).
            if matches!(m.state, State::ToQuestion(_) | State::ToRows(_)) {
                menu.cursor_at_rest();
            }
            if let Some(at) = light {
                menu.light_cursor_of(f, KEY_LIGHT, (s, 111), at);
            }
            if let Some(at) = finger {
                menu.sequence(f, KEY_FINGER, s, 104, 0, at, None, [1.; 4]);
            }
        }
        let keys = key_help(&msg(menu, 0x328301, ""));
        let Some(art) = &menu.art else { return };
        if let Some(t) = panel.iter().find(|t| t.layer == 0) {
            slot_text(art, f, t, &help_text);
        }
        for (anchors, text) in &texts {
            if let Some(t) = anchors.first() {
                slot_text(art, f, t, text);
            }
        }
        if let Some(t) = help.first() {
            rich_text(art, f, s, t, &keys);
        }
    }
    if gone {
        let anim = if matches!(m.state, State::Done(_)) {
            2
        } else {
            1
        };
        let (_, window) = menu.node(f, KEY_MESSAGE + 4, s, (2, 4), anim, None);
        menu.node(f, KEY_MESSAGE + 50, s, (2, 50), anim, window);
        let (text, _) = menu.node(f, KEY_MESSAGE + 60, s, (2, 60), anim, window);
        let words = msg(
            menu,
            0x358206,
            "Creating system data...\nDon't turn off your PC at this time.",
        );
        if let (Some(art), Some(t)) = (&menu.art, text.first()) {
            slot_text(art, f, t, &words);
        }
    }
}

/// Message `key` of the menus' text.
fn msg(menu: &CollectionMenu, key: u32, fallback: &str) -> String {
    menu.art
        .as_ref()
        .map_or(fallback, |a| a.message(key, fallback))
        .to_owned()
}

/// A layout's name (0x348201..3).
fn layout_name(menu: &CollectionMenu, row: usize) -> String {
    msg(
        menu,
        0x348201 + row as u32,
        visual::key_config::LAYOUTS[row.min(2)],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(m: &mut FirstRun, frames: u32) {
        // The waits alone (no presses).
        for _ in 0..frames {
            m.state = match m.state {
                State::Decided(n) if n > 1 => State::Decided(n - 1),
                State::Decided(_) => State::ToQuestion(ROOT),
                State::ToQuestion(n) if n > 1 => State::ToQuestion(n - 1),
                State::ToQuestion(_) => State::Showing(ROOT),
                State::Showing(n) if n > 1 => State::Showing(n - 1),
                State::Showing(_) => State::Question,
                other => other,
            };
        }
    }

    #[test]
    fn the_question_follows_a_decided_row_after_its_waits() {
        let mut m = FirstRun::new(1);
        assert_eq!(m.row, 1);
        assert_eq!(m.button, 1, "No is chosen first");
        m.state = State::Decided(DECIDED);
        run(&mut m, u32::from(DECIDED + 2 * ROOT) - 1);
        assert_ne!(m.state, State::Question);
        run(&mut m, 1);
        assert_eq!(m.state, State::Question);
        assert!(m.question());
    }

    #[test]
    fn the_light_glides_while_the_root_changes_pages() {
        // Not hidden in the page change: drawn in ToQuestion / ToRows.
        let mut m = FirstRun::new(0);
        m.state = State::ToQuestion(ROOT);
        assert!(!m.question(), "the rows (and their light) ride anim 5 out");
        m.state = State::ToRows(ROOT);
        assert!(m.question(), "the buttons ride it out on the way back");
    }

    #[test]
    fn rows_and_buttons_take_their_looks() {
        let m = FirstRun::new(0);
        assert_eq!(m.pick_anim(true, false), 4);
        assert_eq!(m.pick_anim(true, true), 7);
        assert_eq!(m.pick_anim(false, true), 0);
        assert!(!m.question());
    }

    #[test]
    fn the_key_help_takes_the_overlays_icons() {
        let help = "\u{e466} Up  \u{e485} Confirm";
        assert_eq!(key_help(help), "\u{e403} Up  \u{e3f2} Confirm");
        assert_eq!(
            split_icons("\u{e403} Up  x"),
            vec![Part::Icon(0xe403), Part::Text(" Up  x".into())]
        );
    }
}
