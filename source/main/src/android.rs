//! Android (docs/ANDROID.md, milestone 2): the app's own folders in place of
//! a home folder, and a phone's touch screen and Back key as the pointer and
//! Escape the launcher and menus already read. The `android` package's
//! `android_main` calls [`run`].
use bevy::{
    input::{
        InputSystems,
        touch::{TouchInput, TouchPhase},
    },
    prelude::*,
    window::{AppLifecycle, PrimaryWindow},
};
use std::path::PathBuf;
use validation::host::AppFolders;

/// Runs the game from the launcher, in this process, until it exits.
/// `data` is the app's internal files folder; `games` its external files
/// folder, where the player copies the collection's folder.
pub fn run(data: PathBuf, games: PathBuf) -> AppExit {
    crate::launcher::install::set_data_dir(data.join("KH2FinalRewrite"));
    validation::host::set_app_folders(AppFolders { data, games });
    crate::sandbox::enable();
    crate::host::run(
        crate::host::Request::new("launcher", Vec::new()),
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
            (touch_as_pointer, back_as_escape).after(InputSystems),
        )
        .add_systems(Update, leave_on_background);
    }
}

/// The first finger down is the mouse's left button at that point; others
/// are ignored until it lifts. winit on Android reports only touches.
fn touch_as_pointer(
    mut touches: MessageReader<TouchInput>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut finger: Local<Option<u64>>,
) {
    let Ok(mut window) = windows.single_mut() else {
        return;
    };
    for touch in touches.read() {
        if finger.is_some_and(|id| id != touch.id) {
            continue;
        }
        // Without change detection: winit cannot move a pointer on a phone,
        // and the window code would ask it to.
        window
            .bypass_change_detection()
            .set_cursor_position(Some(touch.position));
        match touch.phase {
            TouchPhase::Started if finger.is_none() => {
                *finger = Some(touch.id);
                mouse.press(MouseButton::Left);
            }
            TouchPhase::Ended | TouchPhase::Canceled => {
                *finger = None;
                mouse.release(MouseButton::Left);
            }
            _ => {}
        }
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
