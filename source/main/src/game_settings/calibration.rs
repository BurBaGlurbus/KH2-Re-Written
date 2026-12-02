//! Button Calibration (`SettingMenu::CPadCalibration`, ctor FUN_14051cff0,
//! update FUN_14051de80) on `calibration.l2d` layout 1:
//!
//! - nodes: the dim (1), the window (10) with the title (20, FUN_14051db80),
//!   the counter (30, "%d / %d", FUN_14051dac0), the body (40 -> 41), the
//!   pad picture (60, base 61, one part per function lit by FUN_14051ddb0
//!   from table 0x140783360) and the caution (100 -> 101).
//! - States: 0 make the layout (anim 1) and wait 16 frames, 1 anim 0 and 10
//!   frames, 2 wait for any button on any pad (0x340601 / 0x340701), 3 ask
//!   for each of 22 functions in turn (table 0x1407833d0; 0x340602 /
//!   0x340702, the counter, the function's part lit): a press names it, one
//!   already named shows the caution 0x340604 for 120 frames with se #5,
//!   cancel steps back (and from the first back to state 2); 4 asks to keep
//!   the map (0x340603 / 0x340703, every named part lit): decide saves,
//!   cancel starts over at the first function; 5 anim 2 and 30 frames, then
//!   the page closes. A pad gone for 150 frames (DAT_1405b5578) puts the
//!   layout in anim 3 with the caution 0x340605 and goes back to state 2.
//!
//! The map is kept per pad by its name in the rewrite's settings
//! (`visual::pad_map`), where the exe keeps one per generic pad.
use super::{GameSettings, Input, Press};
use crate::launcher::collection_menu::{Art, CollectionMenu, Cue, Sheet};
use crate::test_room::settings_room::SettingsRes;
use data::l2d_play::DrawText;
use visual::overlay::Ui2dFrame;
use visual::pad_map::{PadMap, Raw};

/// Table 0x1407833d0 from index 1: the PADDATA element each prompt names
/// (the left stick's up, down, left, right, the right stick's, the D-pad,
/// the face buttons, L1, L2, R1, R2, Select and Start).
pub const FUNCTIONS: [u8; 22] = [
    0x46, 0x47, 0x44, 0x45, 0x42, 0x43, 0x40, 0x41, 4, 6, 7, 5, 0xc, 0xd, 0xe, 0xf, 0xa, 8, 0xb, 9,
    0, 3,
];
/// Table 0x140783360 from index 1: the picture part each function lights
/// (Select and Start light 0x54 / 0x55, the entries past the table).
const PARTS: [u16; 22] = [
    0x4b, 0x4a, 0x48, 0x49, 0x4f, 0x4e, 0x4c, 0x4d, 0x43, 0x42, 0x44, 0x45, 0x41, 0x3e, 0x3f, 0x40,
    0x50, 0x51, 0x52, 0x53, 0x54, 0x55,
];
const APPEAR: u8 = 16;
const SETTLE: u8 = 10;
const CLOSE: u8 = 30;
/// DAT_1405b5578: frames without the pad before the page gives up on it.
const LOST: f32 = 150.;
/// The cautions' times (0x42f00000, 0x44160000).
const USED_CAUTION: f32 = 120.;
const LOST_CAUTION: f32 = 600.;
const KEY: u32 = 8800;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Appear(u8),
    Settle(u8),
    Pick,
    Assign,
    Confirm,
    Close(u8),
}

#[derive(Clone, Debug)]
pub(super) struct Calibration {
    phase: Phase,
    /// The function asked for (0-based).
    function: usize,
    pad: Option<usize>,
    name: String,
    named: Vec<Option<Raw>>,
    caution: Option<(u32, &'static str, f32)>,
    gone: f32,
    /// The layout's anim 3 after the pad was lost.
    lost: bool,
    axes: [f32; 6],
    /// [Test] scripted raw presses (`KH2RW_CALIBRATION`).
    script: Vec<(u64, Raw)>,
    script_next: usize,
}

impl Calibration {
    pub fn open() -> Self {
        Self {
            phase: Phase::Appear(APPEAR),
            function: 0,
            pad: None,
            name: String::new(),
            named: vec![None; FUNCTIONS.len()],
            caution: None,
            gone: 0.,
            lost: false,
            axes: [0.; 6],
            script: script(),
            script_next: 0,
        }
    }

    /// The texts the page shows (title, body).
    fn texts(&self) -> ((u32, &'static str), (u32, &'static str)) {
        match self.phase {
            Phase::Assign => (
                (0x340602, "Button Calibration"),
                (0x340702, "Press the button to assign."),
            ),
            Phase::Confirm => (
                (0x340603, "Button Calibration"),
                (0x340703, "Save these settings?"),
            ),
            _ => (
                (0x340601, "Button Calibration"),
                (0x340701, "Press any button on the controller to calibrate."),
            ),
        }
    }

    fn anim(&self) -> usize {
        match self.phase {
            Phase::Appear(_) => 1,
            Phase::Close(_) => 2,
            _ if self.lost => 3,
            _ => 0,
        }
    }

    fn lit(&self) -> Vec<u16> {
        match self.phase {
            Phase::Assign => vec![PARTS[self.function.min(PARTS.len() - 1)]],
            Phase::Confirm => PARTS.to_vec(),
            _ => Vec::new(),
        }
    }
}

/// `KH2RW_CALIBRATION=<tick>:b<code>|a<axis>+|a<axis>-,...` [Test]: raw
/// presses for an unattended run, as from the first pad.
fn script() -> Vec<(u64, Raw)> {
    std::env::var("KH2RW_CALIBRATION")
        .unwrap_or_default()
        .split(',')
        .filter_map(|e| {
            let (t, what) = e.split_once(':')?;
            let t = t.trim().parse().ok()?;
            let what = what.trim();
            let raw = if let Some(code) = what.strip_prefix('b') {
                Raw::Button(code.parse().ok()?)
            } else {
                let rest = what.strip_prefix('a')?;
                let (n, sign) = rest.split_at(rest.len().checked_sub(1)?);
                Raw::Axis(n.parse().ok()?, sign == "+")
            };
            Some((t, raw))
        })
        .collect()
}

/// One frame. True while the page holds the screen.
pub(super) fn tick(
    gs: &mut GameSettings,
    p: &Press,
    input: &Input,
    settings: &mut SettingsRes,
    frames: u8,
    tick: u64,
) -> Option<serde_json::Value> {
    let c = gs.calibration.as_mut()?;
    let dt = f32::from(frames.max(1));
    let mut event = None;
    if let Some((_, _, left)) = c.caution.as_mut() {
        *left -= dt;
        if *left <= 0. {
            c.caution = None;
            c.lost = false;
        }
    }
    // This frame's raw press: the script's, else the chosen pad's (any pad's
    // while none is chosen).
    let scripted = c
        .script
        .get(c.script_next)
        .filter(|(t, _)| *t <= tick)
        .map(|&(_, r)| r);
    if scripted.is_some() {
        c.script_next += 1;
    }
    let scripting = !c.script.is_empty();
    let mut pressed = scripted.map(|r| (0usize, r));
    if !scripting {
        for (k, g) in input.pads.iter().enumerate() {
            if c.pad.is_some_and(|p| p != k) {
                continue;
            }
            if let Some(r) = visual::pad_map::newly_pressed(g, &mut c.axes) {
                pressed = Some((k, r));
                break;
            }
        }
    }
    // State 3/4: the pad gone too long puts the page back to state 2.
    if matches!(c.phase, Phase::Assign | Phase::Confirm)
        && !scripting
        && c.pad.is_some_and(|k| k >= input.pads.len())
    {
        c.gone += dt;
        if c.gone >= LOST {
            c.gone = 0.;
            c.lost = true;
            c.caution = Some((0x340605, "The controller was disconnected.", LOST_CAUTION));
            c.phase = Phase::Pick;
            c.pad = None;
            return Some(serde_json::json!({"event":"calibration_lost","tick":tick}));
        }
    } else {
        c.gone = 0.;
    }
    match c.phase {
        Phase::Appear(n) => c.phase = step(n, frames).map_or(Phase::Settle(SETTLE), Phase::Appear),
        Phase::Settle(n) => c.phase = step(n, frames).map_or(Phase::Pick, Phase::Settle),
        Phase::Pick => {
            if p.back {
                gs.menu.play(Cue::Back);
                c.phase = Phase::Close(CLOSE);
            } else if let Some((k, _)) = pressed {
                gs.menu.play(Cue::Decide);
                c.pad = Some(k);
                c.name = if scripting {
                    "scripted pad".to_owned()
                } else {
                    input.pad_names.get(k).cloned().unwrap_or_default()
                };
                c.named = vec![None; FUNCTIONS.len()];
                c.function = 0;
                c.phase = Phase::Assign;
                event = Some(
                    serde_json::json!({"event":"calibration_pad","tick":tick,"pad":k,"name":c.name}),
                );
            }
        }
        Phase::Assign => {
            if p.back && pressed.is_none() {
                gs.menu.play(Cue::Back);
                if c.function == 0 {
                    c.phase = Phase::Pick;
                    c.pad = None;
                } else {
                    c.function -= 1;
                    c.named[c.function] = None;
                }
            } else if let Some((_, raw)) = pressed {
                if c.named.contains(&Some(raw)) {
                    // FUN_140104d10's bit 12: already named.
                    gs.menu.play(Cue::Refused);
                    c.caution = Some((0x340604, "That button is already assigned.", USED_CAUTION));
                } else {
                    gs.menu.play(Cue::Decide);
                    c.named[c.function] = Some(raw);
                    event = Some(serde_json::json!({"event":"calibration_named","tick":tick,
                        "function":c.function + 1,"element":FUNCTIONS[c.function],"raw":format!("{raw:?}")}));
                    c.function += 1;
                    if c.function >= FUNCTIONS.len() {
                        c.phase = Phase::Confirm;
                    }
                }
            }
        }
        Phase::Confirm => {
            if p.decide {
                gs.menu.play(Cue::Decide);
                let map = PadMap {
                    name: c.name.clone(),
                    inputs: FUNCTIONS
                        .iter()
                        .zip(&c.named)
                        .filter_map(|(&e, r)| r.map(|r| (e, r)))
                        .collect(),
                };
                let maps = &mut settings.current.pad_maps;
                maps.retain(|m| m.name != map.name);
                let count = map.inputs.len();
                maps.push(map);
                settings.save_if_changed();
                event = Some(serde_json::json!({"event":"calibration_saved","tick":tick,
                    "name":c.name,"inputs":count}));
                c.phase = Phase::Close(CLOSE);
            } else if p.back {
                gs.menu.play(Cue::Back);
                c.named = vec![None; FUNCTIONS.len()];
                c.function = 0;
                c.phase = Phase::Assign;
            }
        }
        Phase::Close(n) => match step(n, frames) {
            Some(n) => c.phase = Phase::Close(n),
            None => {
                gs.calibration = None;
                return Some(serde_json::json!({"event":"calibration_closed","tick":tick}));
            }
        },
    }
    event
}

fn step(n: u8, frames: u8) -> Option<u8> {
    let left = n.saturating_sub(frames.max(1));
    (left > 0).then_some(left)
}

/// Draws the page on `calibration.l2d` layout 1.
pub(super) fn draw(menu: &mut CollectionMenu, f: &mut Ui2dFrame, c: &Calibration) {
    let s = Sheet::Calibration;
    let anim = c.anim();
    let n = |id: u16| (1u16, id);
    // The layout's own parents (`l2d_probe calibration.l2d 1`): the dim
    // (1) and the centre (2) at the top; the window (10), the title (20),
    // the counter (30), the body groups (40, 50), the pad picture (60) and
    // the caution group (100) under the centre.
    menu.node(f, KEY + 1, s, n(1), anim, None);
    let (_, centre) = menu.node(f, KEY + 2, s, n(2), anim, None);
    menu.node(f, KEY + 10, s, n(10), anim, centre);
    let (title, _) = menu.node(f, KEY + 20, s, n(20), anim, centre);
    let counter =
        (c.phase == Phase::Assign).then(|| menu.node(f, KEY + 30, s, n(30), anim, centre).0);
    let (_, body_group) = menu.node(f, KEY + 40, s, n(40), anim, centre);
    let (body, _) = menu.node(f, KEY + 41, s, n(41), anim, body_group);
    let (_, picture) = menu.node(f, KEY + 60, s, n(60), anim, centre);
    menu.node(f, KEY + 61, s, n(61), anim, picture);
    for part in c.lit() {
        menu.node(f, KEY + u32::from(part), s, n(part), anim, picture);
    }
    let caution = c.caution.map(|(key, fallback, _)| {
        let (_, group) = menu.node(f, KEY + 100, s, n(100), anim, centre);
        (
            menu.node(f, KEY + 101, s, n(101), anim, group).0,
            key,
            fallback,
        )
    });
    let Some(art) = &menu.art else { return };
    let ((tk, tf), (bk, bf)) = c.texts();
    put(art, f, &title, art.message(tk, tf));
    put(art, f, &body, art.message(bk, bf));
    if let Some(t) = counter {
        put(
            art,
            f,
            &t,
            &format!("{} / {}", c.function + 1, FUNCTIONS.len()),
        );
    }
    if let Some((t, key, fallback)) = caution {
        put(art, f, &t, art.message(key, fallback));
    }
}

fn put(art: &Art, f: &mut Ui2dFrame, texts: &[DrawText], text: &str) {
    let Some(t) = texts.first() else { return };
    let slot = t
        .slot
        .and_then(|i| art.file(Sheet::Calibration).texts.get(i));
    let size = slot.map_or(15., |s| f32::from(s.size));
    let (align, edge) = slot.map_or((0, 0), |s| (s.align, s.edge));
    art.text(f, text, t.at, size, align, t.color, edge);
}
