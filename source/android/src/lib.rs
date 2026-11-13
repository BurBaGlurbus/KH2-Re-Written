//! The Android app, milestone 1 of `docs/ANDROID.md`: a full-screen Bevy
//! window that shows the app version, the folder the KH2 install would be read
//! from, and the last touch or key. It reads no game data. It closes when the
//! app goes to the background or Back is pressed.
#![cfg(target_os = "android")]

use bevy::{
    android::{ANDROID_APP, android_activity::AndroidApp},
    app::AppExit,
    asset::RenderAssetUsages,
    image::Image,
    input::{ButtonState, keyboard::KeyboardInput, touch::TouchInput},
    prelude::*,
    render::{
        render_resource::{Extent3d, TextureDimension, TextureFormat},
        renderer::RenderAdapterInfo,
    },
    window::{AppLifecycle, PrimaryWindow},
    winit::{UpdateMode, WinitSettings},
};
use std::{path::PathBuf, time::Duration};

/// The collection's folder, copied as a whole into the app's external files
/// folder (`/Android/data/<package>/files/`), as on Linux.
const INSTALL_FOLDER: &str = "KINGDOM HEARTS -HD 1.5+2.5 ReMIX-";
/// The one file whose presence is shown; nothing is opened.
const GAME_EXE: &str = "KINGDOM HEARTS II FINAL MIX.exe";
/// Text height in logical pixels.
const TEXT_SIZE: f32 = 18.;

/// Called by the activity glue (android-activity's NativeActivity) on its own
/// thread once the activity starts.
#[allow(unsafe_code)] // an exported, unmangled name is how the glue finds it
#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    let folders = Folders {
        install: app.external_data_path().map(|p| p.join(INSTALL_FOLDER)),
        saves: app.internal_data_path(),
    };
    let _ = ANDROID_APP.set(app);
    let code = run(folders);
    // Leave the process: Android may keep it and start the activity again,
    // and a second run would find ANDROID_APP still holding this activity.
    std::process::exit(code);
}

struct Folders {
    install: Option<PathBuf>,
    saves: Option<PathBuf>,
}

#[derive(Resource)]
struct Status {
    lines: Vec<String>,
    touches: u32,
    last_touch: String,
    last_key: String,
    gpu: String,
}

#[derive(Resource)]
struct Font(Option<fontdue::Font>);

#[derive(Component)]
struct StatusText;

fn run(folders: Folders) -> i32 {
    let install = match &folders.install {
        Some(path) => format!(
            "{} ({})",
            path.display(),
            if path.join(GAME_EXE).is_file() {
                "game file present"
            } else {
                "not copied yet"
            }
        ),
        None => "unknown (no external files folder)".into(),
    };
    let saves = folders
        .saves
        .as_ref()
        .map_or("unknown".into(), |p| p.display().to_string());
    let status = Status {
        lines: vec![
            format!(
                "KH2 Re:Written for Android {} - test build",
                env!("CARGO_PKG_VERSION")
            ),
            "This build reads no game data.".into(),
            "The KH2 install would be read from:".into(),
            format!("  {install}"),
            format!("Saves would go to: {saves}"),
        ],
        touches: 0,
        last_touch: "none".into(),
        last_key: "none".into(),
        gpu: "starting".into(),
    };
    let exit = App::new()
        .insert_resource(ClearColor(Color::srgb(0.025, 0.04, 0.075)))
        // Draw only when something happens, or once a second, to save battery.
        .insert_resource(WinitSettings {
            focused_mode: UpdateMode::reactive(Duration::from_secs(1)),
            unfocused_mode: UpdateMode::reactive_low_power(Duration::from_secs(5)),
        })
        .insert_resource(status)
        .insert_resource(Font(load_system_font()))
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "KH2 Re:Written".into(),
                ..default()
            }),
            ..default()
        }))
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (read_input, leave_on_background, draw_status).chain(),
        )
        .run();
    match exit {
        AppExit::Success => 0,
        AppExit::Error(code) => code.get().into(),
    }
}

/// Android's own fonts; the app ships none.
fn load_system_font() -> Option<fontdue::Font> {
    let named = [
        "Roboto-Regular.ttf",
        "RobotoStatic-Regular.ttf",
        "NotoSans-Regular.ttf",
        "DroidSans.ttf",
    ]
    .map(|name| PathBuf::from("/system/fonts").join(name));
    let any = std::fs::read_dir("/system/fonts")
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == "ttf"));
    named.into_iter().chain(any).find_map(|path| {
        let bytes = std::fs::read(&path).ok()?;
        let font = fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default()).ok()?;
        info!("font: {}", path.display());
        Some(font)
    })
}

fn setup(mut commands: Commands, status: Res<Status>, font: Res<Font>) {
    for line in &status.lines {
        info!("{line}");
    }
    if font.0.is_none() {
        warn!("no system font found; the screen shows only its colour");
    }
    commands.spawn(Camera2d);
    commands.spawn((Sprite::default(), Transform::default(), StatusText));
}

fn read_input(
    mut touches: MessageReader<TouchInput>,
    mut keys: MessageReader<KeyboardInput>,
    adapter: Option<Res<RenderAdapterInfo>>,
    mut status: ResMut<Status>,
    mut exit: MessageWriter<AppExit>,
) {
    if status.gpu == "starting"
        && let Some(adapter) = adapter
    {
        status.gpu = format!("{} ({:?})", adapter.name, adapter.backend);
        info!("GPU: {}", status.gpu);
    }
    for touch in touches.read() {
        let text = format!(
            "{:?} finger {} at {:.0}, {:.0}",
            touch.phase, touch.id, touch.position.x, touch.position.y
        );
        if touch.phase != bevy::input::touch::TouchPhase::Moved {
            info!("touch: {text}");
        }
        if touch.phase == bevy::input::touch::TouchPhase::Started {
            status.touches += 1;
        }
        status.last_touch = text;
    }
    for key in keys.read() {
        let text = format!("{:?} {:?} {:?}", key.key_code, key.logical_key, key.state);
        info!("key: {text}");
        status.last_key = text;
        if key.state == ButtonState::Pressed
            && matches!(key.key_code, KeyCode::BrowserBack | KeyCode::Escape)
        {
            info!("Back pressed; closing");
            exit.write(AppExit::Success);
        }
    }
}

fn leave_on_background(
    mut lifecycle: MessageReader<AppLifecycle>,
    mut exit: MessageWriter<AppExit>,
) {
    for state in lifecycle.read() {
        info!("lifecycle: {state:?}");
        if matches!(state, AppLifecycle::WillSuspend | AppLifecycle::Suspended) {
            info!("sent to the background; closing");
            exit.write(AppExit::Success);
        }
    }
}

/// Lays the status lines out with fontdue into one image, redrawn only when
/// the text or the window changes.
fn draw_status(
    status: Res<Status>,
    font: Res<Font>,
    windows: Query<Ref<Window>, With<PrimaryWindow>>,
    mut text: Query<(&mut Sprite, &mut Transform), With<StatusText>>,
    mut images: ResMut<Assets<Image>>,
    mut last: Local<Vec<String>>,
) {
    let (Some(font), Ok(window), Ok((mut sprite, mut transform))) =
        (&font.0, windows.single(), text.single_mut())
    else {
        return;
    };
    let mut lines = status.lines.clone();
    lines.push(format!("GPU: {}", status.gpu));
    lines.push(format!(
        "Touches: {}; last: {}",
        status.touches, status.last_touch
    ));
    lines.push(format!("Last key or pad button: {}", status.last_key));
    lines.push("Press Back or leave the app to close it.".into());
    if *last == lines && !window.is_changed() {
        return;
    }
    *last = lines.clone();
    let scale = window.scale_factor();
    let px = TEXT_SIZE * scale;
    let line_height = (px * 1.4).ceil() as usize;
    let width = window.physical_width().max(1) as usize;
    let height = line_height * lines.len() + line_height / 2;
    let mut rgba = vec![0u8; width * height * 4];
    for (row, line) in lines.iter().enumerate() {
        let baseline = (row + 1) * line_height;
        let mut x = px * 0.6;
        for ch in line.chars() {
            let (metrics, coverage) = font.rasterize(ch, px);
            let left = x as i64 + i64::from(metrics.xmin);
            let top = baseline as i64 - i64::from(metrics.ymin) - metrics.height as i64;
            for gy in 0..metrics.height {
                for gx in 0..metrics.width {
                    let (px_x, px_y) = (left + gx as i64, top + gy as i64);
                    if px_x < 0 || px_y < 0 || px_x as usize >= width || px_y as usize >= height {
                        continue;
                    }
                    let at = (px_y as usize * width + px_x as usize) * 4;
                    let alpha = coverage[gy * metrics.width + gx].max(rgba[at + 3]);
                    rgba[at..at + 4].copy_from_slice(&[255, 255, 255, alpha]);
                }
            }
            x += metrics.advance_width;
        }
    }
    sprite.image = images.add(Image::new(
        Extent3d {
            width: width as u32,
            height: height as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        rgba,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    ));
    let size = Vec2::new(width as f32, height as f32) / scale;
    sprite.custom_size = Some(size);
    // Top-left corner of the window; the 2D camera's origin is its centre.
    transform.translation = Vec3::new(
        (size.x - window.width()) / 2.,
        (window.height() - size.y) / 2.,
        0.,
    );
}
