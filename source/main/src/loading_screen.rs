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
    atomic::{AtomicBool, AtomicU32, Ordering},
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

/// A part's screen is held black for a load (or no longer). Held, the
/// black covers everything the part draws, its HUD too: a field whose
/// arrival hands the screen to an event is never seen
/// (`story_events::tick`).
pub fn hold(black: bool) {
    HELD.store(black, Ordering::Relaxed);
}

/// Whether a part holds its screen black.
pub fn held() -> bool {
    HELD.load(Ordering::Relaxed)
}

/// The black of the hand-over's fade-out (`crate::host`), as f32 bits.
static LEAVING: AtomicU32 = AtomicU32::new(0);

/// The hand-over's fade-out: 0 clear, 1 black.
pub fn set_leaving(black: f32) {
    LEAVING.store(black.clamp(0., 1.).to_bits(), Ordering::Relaxed);
}

fn leaving() -> f32 {
    f32::from_bits(LEAVING.load(Ordering::Relaxed))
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
            .add_systems(PostUpdate, (present, frame_shots).chain());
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
    frame: Res<visual::overlay::Ui2dFrame>,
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
        sprite.custom_size = Some(Vec2::new(frame.view_width() + 2., HEIGHT + 2.));
        let black = if held {
            1.
        } else {
            screen.arrival.map_or(0., arrival_alpha).max(leaving())
        };
        // A part's first frames are slow (its pipelines build): the fade
        // advances two frames at most per frame drawn, so it is seen whole.
        if !held && let Some(a) = screen.arrival.as_mut() {
            *a += frames.min(2.);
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

/// Developer check: `KH2RW_FRAME_SHOTS=<new dir>[:<every>]` saves the window
/// every `every` frames (default 4) across every part, named by frame and
/// part, and logs each frame's part, load and black (`frames.txt`): what
/// the player sees around a hand-over (a field before an event, a fade-out).
fn frame_shots(
    mut commands: Commands,
    mut frame: Local<u64>,
    host: Option<Res<crate::host::HostView>>,
    fades: Query<&Sprite, With<ArrivalFade>>,
) {
    let Some(v) = std::env::var_os("KH2RW_FRAME_SHOTS") else {
        return;
    };
    let v = v.to_string_lossy().into_owned();
    // (A drive letter's colon is not the separator.)
    let (dir, every) = match v.rsplit_once(':') {
        Some((d, n)) if n.chars().all(|c| c.is_ascii_digit()) && !n.is_empty() => {
            (d.to_owned(), n.parse().unwrap_or(4u64).max(1))
        }
        _ => (v, 4),
    };
    let n = *frame;
    *frame += 1;
    let (program, loading) =
        host.map_or((String::new(), false), |h| (h.program.clone(), h.loading));
    let black = fades.single().map_or(0., |s| s.color.alpha());
    let dir = std::path::PathBuf::from(dir);
    let line = format!(
        "{n} {program} loading={loading} held={} black={black:.3}\n",
        held()
    );
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("frames.txt"))
    {
        let _ = std::io::Write::write_all(&mut f, line.as_bytes());
    }
    if n.is_multiple_of(every) && !loading {
        let name = format!("{n:06}-{program}.png");
        commands
            .spawn(bevy::render::view::screenshot::Screenshot::primary_window())
            .observe(bevy::render::view::screenshot::save_to_disk(dir.join(name)));
    }
}
