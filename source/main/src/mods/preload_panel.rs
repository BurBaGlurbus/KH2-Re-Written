//! "Preloading mods": a small panel in the corner while any code mod is
//! still in its start (compiling, `kh2_init` on its worker thread), naming
//! each, with a short line for a mod whose start failed. Drawn over the
//! title (`title_draw`) and over the field (`test_room::mod_hooks`, through
//! the mods' HUD). It takes no input: the screen under it stays usable.
//! [rewrite design: the original has no mods]

use super::code;
use crate::launcher::paint::{Face, Paint, rgba};
use bevy::prelude::*;
use visual::overlay::Ui2dFrame;

/// How long the failures stay once every start has ended, seconds.
const FAILED_FOR: f32 = 6.;
const WIDTH: f32 = 440.;
const MARGIN: f32 = 24.;
const PAD: f32 = 14.;
const TITLE: f32 = 22.;
const ROW: f32 = 26.;
const TEXT: f32 = 18.;
const BACK: u32 = 0x000000C8;
const WHITE: u32 = 0xFFFFFFFF;
const DIM: u32 = 0xC8C8C8FF;
const FAILED: u32 = 0xFF9090FF;

/// One piece of the panel in the 1280 x 720 canvas.
pub enum Piece {
    /// Left, top, width, height; colour 0xRRGGBBAA.
    Rect([f32; 4], u32),
    /// Left x, top y, size, colour, text.
    Text([f32; 2], f32, u32, String),
}

/// What the panel has seen: a start (so its end can be told), when every
/// start ended and the failures then.
#[derive(Default)]
pub struct PanelState {
    seen: bool,
    ended: Option<f32>,
    failed: Vec<String>,
}

fn shorten(text: &str, chars: usize) -> String {
    if text.chars().count() <= chars {
        return text.to_owned();
    }
    let mut s: String = text.chars().take(chars.saturating_sub(1)).collect();
    s.push('…');
    s
}

/// This frame's panel, its right edge at canvas x `right`; empty when it
/// is not shown. `now` is in seconds.
pub fn pieces(st: &mut PanelState, now: f32, right: f32) -> Vec<Piece> {
    let (starting, off) = code::start_progress();
    if !starting.is_empty() {
        st.seen = true;
        st.ended = None;
    } else if st.seen && st.ended.is_none() {
        st.ended = Some(now);
        st.failed = off
            .iter()
            .map(|(name, why)| shorten(&format!("{name} could not start: {why}"), 58))
            .collect();
    }
    let failed: &[String] = match st.ended {
        Some(at) if now - at < FAILED_FOR => &st.failed,
        _ => &[],
    };
    if starting.is_empty() && failed.is_empty() {
        return Vec::new();
    }
    let rows = starting.len() + failed.len();
    let height = PAD * 2. + TITLE + 8. + ROW * rows as f32;
    let (x, y) = (right - MARGIN - WIDTH, 720. - MARGIN - height);
    let mut out = vec![Piece::Rect([x, y, WIDTH, height], BACK)];
    let title = if starting.is_empty() {
        "Mods"
    } else {
        "Preloading mods"
    };
    out.push(Piece::Text(
        [x + PAD, y + PAD],
        TITLE,
        WHITE,
        title.to_owned(),
    ));
    // Three squares lit one after another while anything is starting.
    if !starting.is_empty() {
        let lit = (now * 3.) as usize % 3;
        for i in 0..3 {
            let a = if i == lit { 0xFF } else { 0x50 };
            let s = 8.;
            out.push(Piece::Rect(
                [
                    x + WIDTH - PAD - 3. * (s + 6.) + i as f32 * (s + 6.),
                    y + PAD + (TITLE - s) / 2. + 2.,
                    s,
                    s,
                ],
                0xFFFFFF00 | a,
            ));
        }
    }
    let mut row_y = y + PAD + TITLE + 8.;
    for name in &starting {
        out.push(Piece::Text([x + PAD, row_y], TEXT, DIM, shorten(name, 40)));
        row_y += ROW;
    }
    for line in failed {
        out.push(Piece::Text([x + PAD, row_y], TEXT, FAILED, line.clone()));
        row_y += ROW;
    }
    out
}

fn colour(c: u32) -> [f32; 4] {
    rgba(c >> 8, (c & 0xff) as f32 / 255.)
}

/// The title screen's panel (after its menus, so it lies over them).
pub fn title_draw(
    mut st: Local<PanelState>,
    mut paint: Local<Option<Paint>>,
    mut broken: Local<bool>,
    time: Res<Time>,
    mut frame: ResMut<Ui2dFrame>,
    mut images: ResMut<Assets<Image>>,
) {
    let right = 640. + 640. * frame.widen.max(1.);
    let pieces = pieces(&mut st, time.elapsed_secs(), right);
    if pieces.is_empty() || *broken {
        return;
    }
    if paint.is_none() {
        match Paint::new(&mut images, &mut frame) {
            Ok(p) => *paint = Some(p),
            Err(e) => {
                eprintln!("The mods' preload panel cannot be drawn: {e}");
                *broken = true;
                return;
            }
        }
    }
    let Some(p) = paint.as_mut() else { return };
    for piece in &pieces {
        match piece {
            Piece::Rect(r, c) => p.rect(&mut frame, *r, [colour(*c); 4], false),
            Piece::Text(at, size, c, text) => {
                let c = colour(*c);
                p.text(&mut frame, Face::Body, *size, *at, 0., text, [c, c], 0.);
            }
        }
    }
    p.flush(&mut images, &mut frame);
}
