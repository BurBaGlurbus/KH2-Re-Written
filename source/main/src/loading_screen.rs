//! What shows while the next part decodes (`crate::host`): the original's
//! load presentation [loading-20261106 spec].
//!
//! - The screen is black. A world-level jump (FUN_140152990 mode 1: another
//!   world, the world map, a landing) fades to black over 30 frames before
//!   it (each part does its own), and fades in over 32 after it: 2 opaque
//!   frames, then 30 to clear (dk::Fade n = 15), drawn here when a part
//!   goes in.
//! - While the screen is held black, a small Kingdom Hearts heart spins in
//!   the bottom-right corner (FUN_14014e380, flagged by FUN_140156f10 on
//!   each held-black frame). Its timer counts held frames up to 120 and
//!   falls by 8 a frame otherwise; its alpha is (T - 60) / 60, so it shows
//!   from the 61st held frame and is opaque at the 120th. A short load is
//!   plain black.
//! - The heart is `menu/us/pause.2ld` image 1: 16 frames of 32 x 32 in a
//!   4 x 4 grid, read from the install (its remaster page `pause_2ld1`).
//!   Each frame shows for 4 frames of the global counter (64 a turn), drawn
//!   32 x 32 layout units with its bottom-right corner 1 unit in from the
//!   screen's, at twice its texel colour (the PC shader's vertex colour).
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::RenderLayers,
    image::{Image, ImageSampler},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};
use visual::overlay::{HEIGHT, LAYER, WIDE_WIDTH};

/// The heart's timer cap, the frames before it shows and its ramp.
const T_MAX: f32 = 120.;
const T_SHOW: f32 = 60.;
const T_FALL: f32 = 8.;
/// The heart's size and its inset from the corner (layout units).
const SIZE: f32 = 32.;
const INSET: f32 = 1.;
/// Frames of the global counter per heart frame, and frames in a turn.
const FRAME_TICKS: u64 = 4;
const FRAMES: u64 = 16;
/// The arrival fade: opaque frames, then frames to clear.
const ARRIVAL_HOLD: f32 = 2.;
const ARRIVAL_RAMP: f32 = 30.;
/// Above every 2D layer a part draws.
const Z: f32 = 900.;

/// The heart's pixels: RGBA, the page's side, texels per original texel.
pub struct Heart {
    pub rgba: Vec<u8>,
    pub side: u32,
    pub scale: f32,
}

/// Decoded on a part's load thread, the first time one can (`take_heart`).
static HEART: Mutex<Option<Heart>> = Mutex::new(None);
static HEART_TRIED: AtomicBool = AtomicBool::new(false);
/// A part holding its own screen black while it loads (the room's area
/// change waiting on its worker).
static HELD: AtomicBool = AtomicBool::new(false);

/// A part's screen is held black for a load (or no longer).
pub fn hold(black: bool) {
    HELD.store(black, Ordering::Relaxed);
}

/// Reads the heart from the install the first time a load has a source
/// (`root`, `manifest`); later loads find it ready. A failure leaves the
/// loading screen black.
pub fn read_heart(root: &std::path::Path, manifest: &std::path::Path) {
    if !root.is_dir() || !manifest.is_file() || HEART_TRIED.swap(true, Ordering::Relaxed) {
        return;
    }
    let read = || -> Result<Heart, Box<dyn std::error::Error>> {
        // A session of its own, verified as every part's is.
        let source = data::probe_source::ProbeSource::bind_session(root, manifest)?;
        source.verify_session()?;
        let library = data::path_lookup::Library::open(&source)?;
        let found = library
            .find("menu/us/pause.2ld")
            .ok_or("pause.2ld is not in the installed packages")?;
        let menu = visual::menu_screen::load(&source, found.index, found.ordinal, found.name_hash)?;
        let (texture, scale) = menu.texture_for(1, 1).ok_or("no pause_2ld1 page")?;
        if texture.size[0] != texture.size[1] {
            return Err("pause_2ld1 is not square".into());
        }
        Ok(Heart {
            rgba: doubled(&texture.rgba),
            side: texture.size[0],
            scale,
        })
    };
    match read() {
        Ok(heart) => {
            if let Ok(mut h) = HEART.lock() {
                *h = Some(heart);
            }
        }
        Err(e) => eprintln!("Loading heart unavailable: {e}"),
    }
}

/// Colour at twice the texel value, clamped (the PC shader's ×2 vertex
/// colour on 0xff), applied once to the pixels.
fn doubled(rgba: &[u8]) -> Vec<u8> {
    rgba.as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| {
            let d = |c: u8| c.saturating_mul(2);
            [d(p[0]), d(p[1]), d(p[2]), p[3]]
        })
        .collect()
}

/// The heart's alpha for timer `t` (0 hidden).
pub fn heart_alpha(t: f32) -> f32 {
    ((t - T_SHOW) / (T_MAX - T_SHOW)).clamp(0., 1.)
}

/// The timer after `frames` 60 Hz frames, held black or not.
pub fn step_timer(t: f32, frames: f32, held: bool) -> f32 {
    if held {
        (t + frames).min(T_MAX)
    } else {
        (t - T_FALL * frames).max(0.)
    }
}

/// The heart frame the global counter shows (row-major in the 4 x 4 grid).
pub fn heart_frame(counter: u64) -> u64 {
    (counter / FRAME_TICKS) % FRAMES
}

/// The arrival fade's black for frames since a part went in.
pub fn arrival_alpha(frames: f32) -> f32 {
    (1. - (frames - ARRIVAL_HOLD) / ARRIVAL_RAMP).clamp(0., 1.)
}

#[derive(Component)]
struct HeartSprite;
#[derive(Component)]
struct ArrivalFade;

#[derive(Resource, Default)]
struct LoadingScreen {
    timer: f32,
    /// 60 Hz frames since the run started (the global counter).
    clock: f64,
    /// Frames since the last part went in (None: no arrival to fade).
    arrival: Option<f32>,
    was_loading: bool,
    image: Option<Handle<Image>>,
    /// A grid cell's side and half a texel of the original, in page texels.
    cell: f32,
    half: f32,
}

pub struct LoadingScreenPlugin;

impl Plugin for LoadingScreenPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LoadingScreen>()
            .add_systems(Startup, spawn)
            .add_systems(PostUpdate, present);
    }
}

fn spawn(mut commands: Commands) {
    let layer = RenderLayers::layer(LAYER);
    commands.spawn((
        HeartSprite,
        Sprite::default(),
        Transform::from_xyz(
            WIDE_WIDTH / 2. - INSET - SIZE / 2.,
            -(HEIGHT / 2. - INSET - SIZE / 2.),
            Z + 1.,
        ),
        Visibility::Hidden,
        layer.clone(),
    ));
    commands.spawn((
        ArrivalFade,
        Sprite::from_color(Color::BLACK, Vec2::new(WIDE_WIDTH + 2., HEIGHT + 2.)),
        Transform::from_xyz(0., 0., Z),
        Visibility::Hidden,
        layer,
    ));
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn present(
    mut commands: Commands,
    mut shot: Local<bool>,
    host: Option<Res<crate::host::HostView>>,
    time: Res<Time<Real>>,
    mut screen: ResMut<LoadingScreen>,
    mut images: ResMut<Assets<Image>>,
    mut hearts: Query<(&mut Sprite, &mut Visibility), (With<HeartSprite>, Without<ArrivalFade>)>,
    mut fades: Query<(&mut Sprite, &mut Visibility), (With<ArrivalFade>, Without<HeartSprite>)>,
) {
    let frames = (time.delta_secs() * 60.).min(30.);
    screen.clock += f64::from(frames);
    let loading = host.is_some_and(|h| h.loading);
    let held = loading || HELD.load(Ordering::Relaxed);
    screen.timer = step_timer(screen.timer, frames, held);
    // A part has just gone in: its arrival fades from black.
    if screen.was_loading && !loading {
        screen.arrival = Some(0.);
    }
    screen.was_loading = loading;
    if screen.image.is_none()
        && let Some(heart) = HEART.lock().ok().and_then(|mut h| h.take())
    {
        let mut image = Image::new(
            Extent3d {
                width: heart.side,
                height: heart.side,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            heart.rgba,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD,
        );
        image.sampler = ImageSampler::linear();
        screen.image = Some(images.add(image));
        crate::load_timer::trace("heart ready");
        // The grid's cell and its half-texel start (FUN_14014e380 samples
        // from +0.5 to +32.5 of the 128-texel page).
        if let Ok((mut sprite, _)) = hearts.single_mut() {
            sprite.custom_size = Some(Vec2::splat(SIZE));
            sprite.image = screen.image.clone().unwrap_or_default();
        }
        screen.cell = (heart.side / 4) as f32;
        screen.half = 0.5 * heart.scale;
    }
    if let Ok((mut sprite, mut visibility)) = hearts.single_mut() {
        let alpha = heart_alpha(screen.timer);
        let shown = alpha > 0. && screen.image.is_some();
        visibility.set_if_neq(if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if shown {
            let (cell, half) = (screen.cell, screen.half);
            let frame = heart_frame(screen.clock as u64);
            let (col, row) = ((frame % 4) as f32, (frame / 4) as f32);
            let min = Vec2::new(col * cell + half, row * cell + half);
            sprite.rect = Some(Rect::from_corners(min, min + Vec2::splat(cell)));
            sprite.color = Color::srgba(1., 1., 1., alpha);
        }
        // Developer check: `KH2RW_LOADING_SHOT=<png>` saves one picture of a
        // part's load once the heart is fully shown.
        if loading
            && alpha >= 1.
            && !*shot
            && let Some(path) = std::env::var_os("KH2RW_LOADING_SHOT")
        {
            *shot = true;
            crate::load_timer::trace("loading shot");
            commands
                .spawn(bevy::render::view::screenshot::Screenshot::primary_window())
                .observe(bevy::render::view::screenshot::save_to_disk(
                    std::path::PathBuf::from(path),
                ));
        }
    }
    if let Ok((mut sprite, mut visibility)) = fades.single_mut() {
        let black = if loading {
            0.
        } else {
            screen.arrival.map_or(0., arrival_alpha)
        };
        if let Some(a) = screen.arrival.as_mut() {
            *a += frames;
            if *a > ARRIVAL_HOLD + ARRIVAL_RAMP {
                screen.arrival = None;
            }
        }
        visibility.set_if_neq(if black > 0. {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        sprite.color = Color::srgba(0., 0., 0., black);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_heart_waits_sixty_held_frames_and_is_opaque_at_120() {
        let mut t = 0.;
        for _ in 0..60 {
            t = step_timer(t, 1., true);
        }
        assert_eq!(heart_alpha(t), 0.);
        t = step_timer(t, 1., true);
        assert!(heart_alpha(t) > 0.);
        for _ in 0..100 {
            t = step_timer(t, 1., true);
        }
        assert_eq!(t, 120.);
        assert_eq!(heart_alpha(t), 1.);
        // Gone 8 frames after the hold ends.
        for _ in 0..7 {
            t = step_timer(t, 1., false);
        }
        assert!(heart_alpha(t) > 0.);
        t = step_timer(t, 1., false);
        assert_eq!(heart_alpha(t), 0.);
    }

    #[test]
    fn the_heart_turns_once_in_64_frames() {
        assert_eq!(heart_frame(0), 0);
        assert_eq!(heart_frame(3), 0);
        assert_eq!(heart_frame(4), 1);
        assert_eq!(heart_frame(63), 15);
        assert_eq!(heart_frame(64), 0);
    }

    #[test]
    fn the_arrival_holds_two_frames_then_clears_in_thirty() {
        assert_eq!(arrival_alpha(0.), 1.);
        assert_eq!(arrival_alpha(2.), 1.);
        assert!((arrival_alpha(17.) - 0.5).abs() < 1e-6);
        assert_eq!(arrival_alpha(32.), 0.);
    }

    #[test]
    fn the_colour_doubles_and_clamps() {
        assert_eq!(doubled(&[10, 128, 200, 77]), vec![20, 255, 255, 77]);
    }
}
