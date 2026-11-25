//! Touch in the field (`crate::touch_controls`, T724): tapping the command
//! deck's rows and the reaction slot, tapping to go on with talk, and
//! tapping the camp menu's rows. A tap on a row moves the cursor there; a
//! tap on the row under the cursor decides it, as a second press would.
//! Added only where touch controls exist.

use super::camp_menu::CampRes;
use super::field_npcs;
use super::room_state::{Game, Hud};
use crate::touch_controls::TouchControls;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use visual::pause_menu::Dir;

/// A layout-space band [left, top, right, bottom] as a window rectangle.
fn band(window: &Window, b: [f32; 4]) -> Option<Rect> {
    crate::touch_controls::from_layout(
        window,
        Rect::from_corners(Vec2::new(b[0], b[1]), Vec2::new(b[2], b[3])),
    )
}

/// The camp list's cursor walking to a tapped row, one press at a time,
/// through the menu's own input (so its sounds, scrolling and help line
/// follow): the row and the presses left.
#[derive(Default)]
pub struct CampWalk(Option<(usize, u32)>);

#[allow(clippy::too_many_arguments)]
pub fn field_touch(
    touch: Option<ResMut<TouchControls>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut game: ResMut<Game>,
    mut hud: Option<ResMut<Hud>>,
    camp: Option<Res<CampRes>>,
    talk: Option<Res<field_npcs::Talk>>,
    game_settings: Option<Res<crate::game_settings::GameSettings>>,
    mut walk: Local<CampWalk>,
) {
    let (Some(mut touch), Ok(window)) = (touch, windows.single()) else {
        return;
    };
    if !touch.shown {
        walk.0 = None;
        return;
    }
    // The Game Settings overlay: OK, Back and swipes.
    if game_settings.is_some_and(|g| g.up()) {
        touch.hold_menu();
        return;
    }
    if let Some(c) = camp.as_deref()
        && c.menu_up()
    {
        touch.hold_menu();
        if let Some(menu) = c.open.as_ref() {
            camp_rows(&mut touch, window, menu, &c.source.menu.layout, &mut walk);
        }
        return;
    }
    walk.0 = None;
    // Talk: a tap anywhere goes on (the decide press, 0x40c).
    let talking = game.talking || talk.as_ref().is_some_and(|t| t.current.is_some());
    if talking {
        touch.hold_menu();
        if touch.take_any_tap().is_some() {
            game.input_queues.advance_queued = true;
        }
        return;
    }
    if game.menu_asks.menu_held {
        return;
    }
    let Some(m) = hud.as_deref_mut().and_then(|h| h.menu.as_mut()) else {
        return;
    };
    let menu = &mut m.menu;
    let rows = menu.touch_rows();
    let rect = |b: [f32; 4]| band(window, b);
    // The reaction slot: a tap is Triangle.
    if let Some(r) = rows.reaction.and_then(rect) {
        touch.zone(r);
        if touch.take_tap(r).is_some() {
            game.input_queues.rc_queued = true;
            game.input_queues.flow_queued = true;
        }
    }
    // A face-button list (the L1 shortcuts) has no cursor to tap.
    if menu.list.is_some() {
        return;
    }
    let deck: Vec<Rect> = rows.deck.iter().filter_map(|&b| rect(b)).collect();
    let sub: Option<Vec<Rect>> = rows
        .sub
        .as_ref()
        .map(|s| s.iter().filter_map(|&b| rect(b)).collect());
    for r in deck.iter().chain(sub.iter().flatten()) {
        touch.zone(*r);
    }
    let tapped = |touch: &mut TouchControls, rects: &[Rect]| {
        rects
            .iter()
            .position(|r| touch.taps().iter().any(|t| r.contains(*t)))
            .inspect(|&i| {
                touch.take_tap(rects[i]);
            })
    };
    if let (Some(sub_rects), Some(s)) = (sub.as_ref(), menu.sub.as_mut()) {
        if let Some(i) = tapped(&mut touch, sub_rects) {
            if s.cursor == i {
                game.input_queues.attack_queued = true;
            } else {
                s.cursor = i;
            }
        } else if tapped(&mut touch, &deck).is_some() {
            // A tap back on the deck closes the submenu.
            game.input_queues.back_queued = true;
        }
        return;
    }
    if !menu.locked
        && let Some(i) = tapped(&mut touch, &deck)
    {
        if menu.cursor == i {
            game.input_queues.attack_queued = true;
        } else {
            menu.cursor = i;
        }
    }
}

/// The camp's rows: a tap picks the nearest row, a tap on the cursor's row
/// decides (or, on a Config or Settings row, steps its value to the side
/// tapped).
fn camp_rows(
    touch: &mut TouchControls,
    window: &Window,
    menu: &visual::pause_menu::Camp,
    layout: &data::menu_layout::Layout,
    walk: &mut CampWalk,
) {
    let Some(list) = menu.touch_list(layout) else {
        walk.0 = None;
        return;
    };
    let press = |touch: &mut TouchControls, d: Dir| {
        touch.press(match d {
            Dir::Up => GamepadButton::DPadUp,
            Dir::Down => GamepadButton::DPadDown,
            Dir::Left => GamepadButton::DPadLeft,
            Dir::Right => GamepadButton::DPadRight,
        })
    };
    // Walking to a tapped row.
    if let Some((target, left)) = walk.0 {
        if list.cursor == target || left == 0 {
            walk.0 = None;
        } else if touch.idle() {
            press(
                touch,
                if target > list.cursor {
                    list.next
                } else {
                    list.prev
                },
            );
            walk.0 = Some((target, left - 1));
        }
        return;
    }
    let Some(tap) = touch.take_any_tap() else {
        return;
    };
    let Some(p) = crate::touch_controls::to_layout(window, tap) else {
        return;
    };
    let across = matches!(list.prev, Dir::Left | Dir::Right);
    // Rows' spacing, for how near a tap must be.
    let shown: Vec<(usize, [f32; 2])> = list
        .anchors
        .iter()
        .enumerate()
        .filter_map(|(i, a)| a.map(|a| (i, a)))
        .collect();
    let axis = usize::from(!across);
    let pitch = shown
        .windows(2)
        .map(|w| (w[1].1[axis] - w[0].1[axis]).abs())
        .filter(|d| *d > 1.)
        .fold(f32::MAX, f32::min);
    let pitch = if pitch == f32::MAX { 26. } else { pitch };
    // The lights sit at a row's right end, `ROW_CENTRE` above its middle
    // (measured on the top page and the Settings rows, T724): a row is
    // the band of its height across the menu.
    let near = shown
        .iter()
        .map(|&(i, a)| (i, Vec2::new(p.x - a[0], p.y - (a[1] + ROW_CENTRE))))
        .filter(|(_, d)| {
            if across {
                d.y.abs() < 60. && d.x.abs() <= pitch * 0.6
            } else {
                // A Settings row's light can sit at its far right.
                d.x.abs() <= 450. && d.y.abs() <= (pitch * 0.5).max(8.)
            }
        })
        .min_by(|a, b| a.1[axis].abs().total_cmp(&b.1[axis].abs()));
    let Some(&(row, _)) = near.as_ref() else {
        return;
    };
    if row != list.cursor {
        walk.0 = Some((row, list.anchors.len() as u32 + 2));
    } else if list.config && p.x >= CHOICES_LEFT {
        // A Config or Settings row: its value steps to the side tapped.
        press(
            touch,
            if p.x < CHOICES_MIDDLE {
                Dir::Left
            } else {
                Dir::Right
            },
        );
    } else {
        touch.press(GamepadButton::South);
    }
}

/// Layout units from a row's light down to the row's middle.
const ROW_CENTRE: f32 = 8.5;
/// Where a Config or Settings row's choices start and their middle, in
/// layout x (measured on the Settings screen, T724).
const CHOICES_LEFT: f32 = 146.;
const CHOICES_MIDDLE: f32 = 319.;
