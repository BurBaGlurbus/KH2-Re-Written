//! Android (docs/ANDROID.md): the app's own folders in place of a home
//! folder; a phone's touch screen and Back key as the pointer and Escape the
//! launcher reads (the game's touch controls are `crate::touch_controls`);
//! and a Bluetooth pad, read straight from Android's input events, since
//! winit passes its buttons on as keys and drops its sticks and triggers.
//! The `android` package's `android_main` calls [`run`].
use crate::touch_controls::{DEVICE, TouchControls};
use bevy::android::android_activity::input::{Axis, InputEvent, KeyAction, Keycode, Source};
use bevy::{
    input::{
        InputSystems,
        mouse::{MouseScrollUnit, MouseWheel},
        touch::{TouchInput, TouchPhase},
    },
    prelude::*,
    window::{AppLifecycle, PrimaryWindow},
};
use std::path::PathBuf;
use std::sync::Mutex;
use validation::host::AppFolders;

/// Runs the game from the launcher, in this process, until it exits.
/// `data` holds settings, manifests and saves; `games` is where the player
/// copies the collection's folder (both `crate::app_storage::settle`'s
/// choice: the shared `KH2RW` folder, or the app's own folders). `notice`
/// is shown before the launcher's first screen.
pub fn run(
    data: PathBuf,
    games: PathBuf,
    notice: Option<crate::launcher::StorageNotice>,
) -> AppExit {
    if let Some(notice) = notice {
        crate::launcher::set_storage_notice(notice);
    }
    crate::launcher::install::set_data_dir(data.join(crate::app_storage::DATA_FOLDER));
    validation::host::set_app_folders(AppFolders { data, games });
    bevy::android::android_activity::set_input_observer(observe_pad);
    crate::sandbox::enable();
    crate::host::run(
        crate::host::Request::Launcher(crate::launcher::LauncherOptions::default()),
        crate::host::Boot {
            visible: true,
            unattended: false,
            prepare: crate::host::prepare,
        },
    )
}

/// Added to the host's app on Android.
pub struct AndroidPlugin;

impl Plugin for AndroidPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PreUpdate,
            (touch_as_pointer, back_as_escape, safe_area).after(InputSystems),
        )
        .add_systems(Update, leave_on_background);
    }
}

/// The first finger down points; others are ignored until it lifts. A
/// finger lifted without moving far is a click of the mouse's left button
/// there (pressed on the lift, released next frame), so the launcher's rows
/// take taps; one dragged up or down scrolls, as the mouse wheel does, one
/// step per 7% of the screen's height. winit on Android reports only
/// touches.
#[derive(Default)]
pub struct Pointer {
    finger: Option<u64>,
    start: Vec2,
    dragged: bool,
    scrolled: f32,
    release: bool,
}

fn touch_as_pointer(
    mut touches: MessageReader<TouchInput>,
    mut windows: Query<(Entity, &mut Window), With<PrimaryWindow>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut wheel: MessageWriter<MouseWheel>,
    mut p: Local<Pointer>,
    controls: Option<Res<TouchControls>>,
) {
    let Ok((entity, mut window)) = windows.single_mut() else {
        return;
    };
    if std::mem::take(&mut p.release) {
        mouse.release(MouseButton::Left);
    }
    // The game's touch controls take the screen.
    if controls.is_some_and(|c| c.shown) {
        touches.clear();
        p.finger = None;
        return;
    }
    let step = window.height() * 0.07;
    for touch in touches.read() {
        if p.finger.is_some_and(|id| id != touch.id) {
            continue;
        }
        // Without change detection: winit cannot move a pointer on a phone,
        // and the window code would ask it to.
        window
            .bypass_change_detection()
            .set_cursor_position(Some(touch.position));
        match touch.phase {
            TouchPhase::Started if p.finger.is_none() => {
                p.finger = Some(touch.id);
                p.start = touch.position;
                p.dragged = false;
                p.scrolled = 0.;
            }
            TouchPhase::Moved => {
                if touch.position.distance(p.start) > step * 0.5 {
                    p.dragged = true;
                }
                if p.dragged {
                    // A finger going down brings the rows above into view.
                    let steps = ((touch.position.y - p.start.y) / step - p.scrolled).trunc();
                    if steps != 0. {
                        wheel.write(MouseWheel {
                            unit: MouseScrollUnit::Line,
                            x: 0.,
                            y: steps,
                            window: entity,
                            phase: TouchPhase::Moved,
                        });
                        p.scrolled += steps;
                    }
                }
            }
            TouchPhase::Ended => {
                if !p.dragged {
                    mouse.press(MouseButton::Left);
                    p.release = true;
                }
                p.finger = None;
            }
            TouchPhase::Canceled => p.finger = None,
            _ => {}
        }
    }
}

/// The part of the window clear of the phone's bars (the activity's
/// content rectangle), with a margin at the sides for rounded corners and
/// the grip: where the touch controls stay (`touch_controls::SAFE`).
fn safe_area(windows: Query<&Window, With<PrimaryWindow>>) {
    let (Ok(window), Some(app)) = (windows.single(), bevy::android::ANDROID_APP.get()) else {
        return;
    };
    let (w, h) = (
        window.physical_width() as f32,
        window.physical_height() as f32,
    );
    let r = app.content_rect();
    let content = r.right > r.left && r.bottom > r.top;
    let [mut left, mut top, mut right, mut bottom] = if content {
        [
            r.left as f32,
            r.top as f32,
            w - r.right as f32,
            h - r.bottom as f32,
        ]
    } else {
        [0.; 4]
    };
    left = left.max(w * 0.02);
    right = right.max(w * 0.02);
    top = top.max(0.);
    bottom = bottom.max(h * 0.01);
    if let Ok(mut safe) = crate::touch_controls::SAFE.lock() {
        *safe = [left, top, right, bottom];
    }
}

/// Android's Back key goes back, as Escape does.
fn back_as_escape(mut keys: ResMut<ButtonInput<KeyCode>>) {
    if keys.just_pressed(KeyCode::BrowserBack) {
        keys.press(KeyCode::Escape);
    }
    if keys.just_released(KeyCode::BrowserBack) {
        keys.release(KeyCode::Escape);
    }
}

/// For now the game closes when it leaves the screen: nothing yet rebuilds
/// its window surface or pauses its sound on return. Saves are only written
/// when the player saves.
fn leave_on_background(
    mut lifecycle: MessageReader<AppLifecycle>,
    mut exit: MessageWriter<AppExit>,
) {
    for state in lifecycle.read() {
        info!("lifecycle: {state:?}");
        if matches!(state, AppLifecycle::WillSuspend | AppLifecycle::Suspended) {
            exit.write(AppExit::Success);
        }
    }
}

/// A pad's held keys, D-pad hat and analog triggers, kept apart so one
/// does not clear the other; [`DEVICE`] gets their sum.
struct PadKeys {
    keys: [bool; 16],
    hat: [bool; 4],
    triggers: [f32; 2],
}

static PAD_KEYS: Mutex<PadKeys> = Mutex::new(PadKeys {
    keys: [false; 16],
    hat: [false; 4],
    triggers: [0.; 2],
});

/// The input event's source is a gamepad or joystick (its class bits).
fn from_pad(source: Source) -> bool {
    let bits: u32 = source.into();
    bits & 0x0000_0400 == 0x0000_0400 || bits & 0x0100_0010 == 0x0100_0010
}

/// The virtual pad's button index for an Android pad key (the layout every
/// Android pad reports: A south, B east, X west, Y north).
fn pad_button(key: Keycode) -> Option<usize> {
    Some(match key {
        Keycode::ButtonA => 0,
        Keycode::ButtonB => 1,
        Keycode::ButtonX => 2,
        Keycode::ButtonY => 3,
        Keycode::ButtonL1 => 4,
        Keycode::ButtonR1 => 5,
        Keycode::ButtonL2 => 6,
        Keycode::ButtonR2 => 7,
        Keycode::ButtonSelect | Keycode::Back => 8,
        Keycode::ButtonStart | Keycode::ButtonMode => 9,
        Keycode::ButtonThumbl => 10,
        Keycode::ButtonThumbr => 11,
        Keycode::DpadUp => 12,
        Keycode::DpadDown => 13,
        Keycode::DpadLeft => 14,
        Keycode::DpadRight => 15,
        _ => return None,
    })
}

/// Android's input hook (the patched android-activity): pad keys and stick
/// motion go to [`DEVICE`] and are kept from winit; everything else (the
/// touch screen, a keyboard, the phone's own Back key) goes on as before.
fn observe_pad(event: &InputEvent<'_>) -> bool {
    let (Ok(mut keys), Ok(mut device)) = (PAD_KEYS.lock(), DEVICE.lock()) else {
        return false;
    };
    match event {
        InputEvent::KeyEvent(key) => {
            if !from_pad(key.source()) {
                return false;
            }
            let Some(button) = pad_button(key.key_code()) else {
                return false;
            };
            match key.action() {
                KeyAction::Down => keys.keys[button] = true,
                KeyAction::Up => keys.keys[button] = false,
                _ => {}
            }
        }
        InputEvent::MotionEvent(motion) => {
            let bits: u32 = motion.source().into();
            if bits & 0x0100_0010 != 0x0100_0010 || motion.pointer_count() == 0 {
                return false;
            }
            let p = motion.pointer_at_index(0);
            let axis = |a: Axis| p.axis_value(a);
            // Android's Y grows down; the pad's (Bevy's) grows up.
            device.axes = [
                axis(Axis::X),
                -axis(Axis::Y),
                axis(Axis::Z),
                -axis(Axis::Rz),
            ];
            keys.triggers = [
                axis(Axis::Ltrigger).max(axis(Axis::Brake)),
                axis(Axis::Rtrigger).max(axis(Axis::Gas)),
            ];
            let (hx, hy) = (axis(Axis::HatX), axis(Axis::HatY));
            keys.hat = [hy < -0.5, hy > 0.5, hx < -0.5, hx > 0.5];
        }
        _ => return false,
    }
    for (i, value) in device.buttons.iter_mut().enumerate() {
        let hat = (12..16).contains(&i) && keys.hat[i - 12];
        let trigger = match i {
            6 => keys.triggers[0],
            7 => keys.triggers[1],
            _ => 0.,
        };
        *value = if keys.keys[i] || hat { 1. } else { trigger };
    }
    device.inputs += 1;
    if device.name.is_none() {
        device.name = Some("Controller".into());
    }
    true
}
