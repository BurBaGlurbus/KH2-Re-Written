//! On-screen touch controls and the phone's own pad (docs/ANDROID.md): a
//! floating stick, the face and shoulder buttons, a D-pad, Start and Select,
//! and a camera drag. They and a Bluetooth pad (`crate::android`'s input hook
//! fills [`DEVICE`]) feed one virtual gamepad, which the game reads as it
//! reads any pad (`visual::input::read_devices`), so no game code changes.
//!
//! Present on Android, or on the desktop with `KH2RW_TOUCH_PREVIEW=1`, where
//! the mouse's left button is one finger. The launcher keeps taps as clicks;
//! an event shows only Start, the D-pad, Cross and Circle (its skip menu).
use bevy::{
    asset::RenderAssetUsages,
    camera::{CameraOutputMode, visibility::RenderLayers},
    core_pipeline::tonemapping::Tonemapping,
    input::{
        InputSystems,
        gamepad::{
            GamepadConnection, GamepadConnectionEvent, RawGamepadAxisChangedEvent,
            RawGamepadButtonChangedEvent, RawGamepadEvent,
        },
        touch::{TouchInput, TouchPhase},
    },
    prelude::*,
    render::render_resource::{BlendState, Extent3d, TextureDimension, TextureFormat},
    window::PrimaryWindow,
};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, Ordering};

/// The launcher's "Touch controls" setting.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TouchMode {
    /// Shown until a pad or keyboard is used; a touch brings them back.
    #[default]
    Auto,
    On,
    Off,
}

impl TouchMode {
    pub fn next(self) -> Self {
        match self {
            Self::Auto => Self::On,
            Self::On => Self::Off,
            Self::Off => Self::Auto,
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            Self::Auto => "AUTO",
            Self::On => "ON",
            Self::Off => "OFF",
        }
    }

    pub fn detail(self) -> &'static str {
        match self {
            Self::Auto => {
                "Shown until a controller or keyboard is used; touch the screen to bring them back"
            }
            Self::On => "Always shown in the game",
            Self::Off => "Hidden; use a controller or keyboard",
        }
    }
}

static MODE: AtomicU8 = AtomicU8::new(0);

pub fn set_mode(mode: TouchMode) {
    MODE.store(mode as u8, Ordering::Relaxed);
}

pub fn mode() -> TouchMode {
    match MODE.load(Ordering::Relaxed) {
        1 => TouchMode::On,
        2 => TouchMode::Off,
        _ => TouchMode::Auto,
    }
}

/// Touch controls exist here: on Android, or previewed on the desktop.
pub fn available() -> bool {
    cfg!(target_os = "android") || std::env::var_os("KH2RW_TOUCH_PREVIEW").is_some()
}

/// Marks the touch controls' pad (it has no motors to rumble).
#[derive(Component)]
pub struct VirtualPad;

/// The virtual pad's buttons, by index.
pub const BUTTONS: [GamepadButton; 16] = [
    GamepadButton::South,
    GamepadButton::East,
    GamepadButton::West,
    GamepadButton::North,
    GamepadButton::LeftTrigger,
    GamepadButton::RightTrigger,
    GamepadButton::LeftTrigger2,
    GamepadButton::RightTrigger2,
    GamepadButton::Select,
    GamepadButton::Start,
    GamepadButton::LeftThumb,
    GamepadButton::RightThumb,
    GamepadButton::DPadUp,
    GamepadButton::DPadDown,
    GamepadButton::DPadLeft,
    GamepadButton::DPadRight,
];
const CROSS: usize = 0;
const CIRCLE: usize = 1;
const SQUARE: usize = 2;
const TRIANGLE: usize = 3;
const L1: usize = 4;
const R1: usize = 5;
const L2: usize = 6;
const R2: usize = 7;
const SELECT: usize = 8;
const START: usize = 9;
const UP: usize = 12;
const DOWN: usize = 13;
const LEFT: usize = 14;
const RIGHT: usize = 15;

/// The sticks, in Bevy's sense (Y up).
const AXES: [GamepadAxis; 4] = [
    GamepadAxis::LeftStickX,
    GamepadAxis::LeftStickY,
    GamepadAxis::RightStickX,
    GamepadAxis::RightStickY,
];

/// A real pad's state now (Android's input hook writes it).
#[derive(Debug, Clone, PartialEq)]
pub struct DevicePad {
    pub name: Option<String>,
    /// Each button's value, by [`BUTTONS`] index (triggers 0..1).
    pub buttons: [f32; 16],
    /// Left X, left Y, right X, right Y; Y up.
    pub axes: [f32; 4],
    /// Bumped on every input, so a pad in use can be told apart from one
    /// lying connected.
    pub inputs: u64,
}

pub static DEVICE: Mutex<DevicePad> = Mutex::new(DevicePad {
    name: None,
    buttons: [0.; 16],
    axes: [0.; 4],
    inputs: 0,
});

pub struct TouchControlsPlugin;

impl Plugin for TouchControlsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TouchControls>()
            .add_systems(Startup, (spawn_pad, spawn_drawing))
            .add_systems(
                PreUpdate,
                (read_touches, feed_pad).chain().before(InputSystems),
            )
            .add_systems(PostUpdate, draw);
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Role {
    Button(usize),
    Stick,
    Camera,
    None,
}

#[derive(Clone, Copy, Debug)]
struct Finger {
    id: u64,
    role: Role,
    start: Vec2,
    at: Vec2,
    /// Movement since the last frame (the camera's drag).
    moved: Vec2,
}

/// The touch side of the virtual pad, and whether it is on screen.
#[derive(Resource, Default)]
pub struct TouchControls {
    /// Drawn and taking touches this frame.
    pub shown: bool,
    /// A pad or keyboard was used after the last touch (`TouchMode::Auto`).
    device_active: bool,
    seen_inputs: u64,
    fingers: Vec<Finger>,
    buttons: [bool; 16],
    left: Vec2,
    right: Vec2,
    /// The pad entity and what it was last sent.
    pad: Option<Entity>,
    sent_buttons: [f32; 16],
    sent_axes: [f32; 4],
    sent_name: Option<String>,
}

/// What the current part shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Set {
    Full,
    /// An event: Start (its skip menu), the D-pad, Cross and Circle.
    Event,
}

#[derive(Clone, Copy, Debug)]
struct Control {
    button: usize,
    centre: Vec2,
    radius: f32,
}

/// The controls in window pixels (top-left origin) for a `w` x `h` window,
/// sized for a thumb on a landscape phone.
fn layout(w: f32, h: f32, set: Set) -> Vec<Control> {
    let u = h / 100.;
    let face = Vec2::new(w - 22. * u, h - 28. * u);
    let dpad = Vec2::new(17. * u, 40. * u);
    let c = |button, centre: Vec2, r: f32| Control {
        button,
        centre,
        radius: r * u,
    };
    let mut all = vec![
        c(TRIANGLE, face + Vec2::new(0., -13. * u), 8.),
        c(CROSS, face + Vec2::new(0., 13. * u), 8.),
        c(SQUARE, face + Vec2::new(-13. * u, 0.), 8.),
        c(CIRCLE, face + Vec2::new(13. * u, 0.), 8.),
        c(UP, dpad + Vec2::new(0., -8. * u), 5.),
        c(DOWN, dpad + Vec2::new(0., 8. * u), 5.),
        c(LEFT, dpad + Vec2::new(-8. * u, 0.), 5.),
        c(RIGHT, dpad + Vec2::new(8. * u, 0.), 5.),
        c(START, Vec2::new(w / 2. + 12. * u, 7. * u), 5.),
        c(SELECT, Vec2::new(w / 2. - 12. * u, 7. * u), 5.),
        c(L1, Vec2::new(10. * u, 11. * u), 7.),
        c(L2, Vec2::new(26. * u, 8. * u), 6.),
        c(R1, Vec2::new(w - 10. * u, 11. * u), 7.),
        c(R2, Vec2::new(w - 26. * u, 8. * u), 6.),
    ];
    if set == Set::Event {
        all.retain(|c| matches!(c.button, START | CROSS | CIRCLE | UP | DOWN | LEFT | RIGHT));
    }
    all
}

/// The stick's base radius and where it rests, in window pixels.
fn stick_rest(w: f32, h: f32) -> (Vec2, f32) {
    let _ = w;
    let u = h / 100.;
    (Vec2::new(24. * u, h - 26. * u), 15. * u)
}

fn hit(controls: &[Control], at: Vec2) -> Option<usize> {
    // A little past each circle, nearest first, so a thumb between two
    // buttons gets the closer one.
    controls
        .iter()
        .filter(|c| c.centre.distance(at) <= c.radius * 1.35)
        .min_by(|a, b| a.centre.distance(at).total_cmp(&b.centre.distance(at)))
        .map(|c| c.button)
}

fn current_set(view: Option<&crate::host::HostView>) -> Option<Set> {
    let view = view?;
    if view.loading {
        return None;
    }
    match view.program.as_str() {
        "launcher" | "" => None,
        "event" | "ending" => Some(Set::Event),
        _ => Some(Set::Full),
    }
}

/// Starts each finger on the control under it and turns them into the touch
/// side of the pad. Runs before Bevy's input step, so the pad's state is
/// this frame's.
#[allow(clippy::too_many_arguments)]
fn read_touches(
    mut touches: MessageReader<TouchInput>,
    windows: Query<&Window, With<PrimaryWindow>>,
    view: Option<Res<crate::host::HostView>>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<TouchControls>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let (w, h) = (window.width(), window.height());
    let set = current_set(view.as_deref());
    // A pad or keyboard in use hides them in Auto; a touch brings them back.
    let inputs = DEVICE.lock().map(|d| d.inputs).unwrap_or(0);
    if inputs != state.seen_inputs {
        state.seen_inputs = inputs;
        state.device_active = true;
    }
    // A keyboard on a phone too (not Back, which is the phone's own key; a
    // desktop preview's keyboard does not count).
    if cfg!(target_os = "android")
        && keys
            .get_just_pressed()
            .any(|k| !matches!(k, KeyCode::BrowserBack | KeyCode::Escape))
    {
        state.device_active = true;
    }
    let mut events: Vec<(u64, TouchPhase, Vec2)> = touches
        .read()
        .map(|t| (t.id, t.phase, t.position))
        .collect();
    if !cfg!(target_os = "android")
        && let Some(at) = window.cursor_position()
    {
        // The desktop preview: the mouse's left button is one finger.
        const MOUSE: u64 = u64::MAX;
        if mouse.just_pressed(MouseButton::Left) {
            events.push((MOUSE, TouchPhase::Started, at));
        } else if mouse.just_released(MouseButton::Left) {
            events.push((MOUSE, TouchPhase::Ended, at));
        } else if mouse.pressed(MouseButton::Left) {
            events.push((MOUSE, TouchPhase::Moved, at));
        }
    }
    if events.iter().any(|e| e.1 == TouchPhase::Started) {
        state.device_active = false;
    }
    let shown = match (set, mode()) {
        (None, _) | (_, TouchMode::Off) => false,
        (Some(_), TouchMode::On) => true,
        (Some(_), TouchMode::Auto) => !state.device_active,
    };
    state.shown = shown;
    let Some(set) = set.filter(|_| shown) else {
        state.fingers.clear();
        state.buttons = [false; 16];
        state.left = Vec2::ZERO;
        state.right = Vec2::ZERO;
        return;
    };
    let controls = layout(w, h, set);
    for finger in &mut state.fingers {
        finger.moved = Vec2::ZERO;
    }
    for (id, phase, at) in events {
        match phase {
            TouchPhase::Started => {
                state.fingers.retain(|f| f.id != id);
                let role = match hit(&controls, at) {
                    Some(button) => Role::Button(button),
                    None if set == Set::Event => Role::None,
                    None if at.x < w * 0.45 && at.y > h * 0.5 => Role::Stick,
                    None if at.x >= w * 0.45 && at.y > h * 0.18 => Role::Camera,
                    None => Role::None,
                };
                state.fingers.push(Finger {
                    id,
                    role,
                    start: at,
                    at,
                    moved: Vec2::ZERO,
                });
            }
            TouchPhase::Moved => {
                if let Some(f) = state.fingers.iter_mut().find(|f| f.id == id) {
                    f.moved += at - f.at;
                    f.at = at;
                    // A finger sliding off a D-pad arrow onto the next one
                    // presses that one instead.
                    if let Role::Button(b) = f.role
                        && (UP..=RIGHT).contains(&b)
                        && let Some(next) = hit(&controls, at).filter(|n| (UP..=RIGHT).contains(n))
                    {
                        f.role = Role::Button(next);
                    }
                }
            }
            TouchPhase::Ended | TouchPhase::Canceled => {
                state.fingers.retain(|f| f.id != id);
            }
        }
    }
    let u = h / 100.;
    let (_, reach) = stick_rest(w, h);
    let mut buttons = [false; 16];
    let (mut left, mut right) = (Vec2::ZERO, Vec2::ZERO);
    for f in &mut state.fingers {
        match f.role {
            Role::Button(b) => buttons[b] = true,
            Role::Stick => {
                // A floating stick: its base follows the thumb past the rim.
                let off = f.at - f.start;
                if off.length() > reach {
                    f.start = f.at - off.normalize() * reach;
                }
                let d = (f.at - f.start) / reach;
                left = Vec2::new(d.x, -d.y).clamp_length_max(1.);
            }
            Role::Camera => {
                // A drag turns the camera as fast as the finger moves.
                let d = f.moved / (2.5 * u);
                right = Vec2::new(d.x, -d.y).clamp_length_max(1.);
            }
            Role::None => {}
        }
    }
    state.buttons = buttons;
    state.left = left;
    // Eased, so a jittery drag turns smoothly.
    state.right = state.right.lerp(right, 0.5);
    if state.right.length() < 0.02 {
        state.right = Vec2::ZERO;
    }
}

/// The virtual pad, made at start so it is the first pad the game finds and
/// stays across parts (the host keeps gamepads).
fn spawn_pad(
    mut commands: Commands,
    mut state: ResMut<TouchControls>,
    mut raw: MessageWriter<RawGamepadEvent>,
    mut connections: MessageWriter<GamepadConnectionEvent>,
) {
    let entity = commands.spawn(VirtualPad).id();
    let event = GamepadConnectionEvent::new(
        entity,
        GamepadConnection::Connected {
            name: "Touch controls".into(),
            vendor_id: None,
            product_id: None,
        },
    );
    raw.write(event.clone().into());
    connections.write(event);
    state.pad = Some(entity);
}

/// Touch and the real pad, merged: a button is down if either holds it, a
/// stick follows whichever is pushed further. Only changes are sent.
fn feed_pad(
    mut state: ResMut<TouchControls>,
    mut names: Query<&mut Name>,
    mut raw: MessageWriter<RawGamepadEvent>,
    mut buttons_out: MessageWriter<RawGamepadButtonChangedEvent>,
    mut axes_out: MessageWriter<RawGamepadAxisChangedEvent>,
) {
    let Some(pad) = state.pad else { return };
    let device = DEVICE.lock().map(|d| d.clone()).ok();
    // The prompts' glyphs follow the pad's name (PlayStation or Xbox).
    let name = device.as_ref().and_then(|d| d.name.clone());
    if name.is_some()
        && name != state.sent_name
        && let Ok(mut current) = names.get_mut(pad)
    {
        *current = Name::new(name.clone().unwrap_or_default());
        state.sent_name = name;
    }
    let (dev_buttons, dev_axes) = device.map_or(([0.; 16], [0.; 4]), |d| (d.buttons, d.axes));
    for i in 0..16 {
        let value = dev_buttons[i].max(if state.buttons[i] { 1. } else { 0. });
        if value != state.sent_buttons[i] {
            state.sent_buttons[i] = value;
            let e = RawGamepadButtonChangedEvent::new(pad, BUTTONS[i], value);
            raw.write(e.into());
            buttons_out.write(e);
        }
    }
    let touch = [state.left.x, state.left.y, state.right.x, state.right.y];
    for (i, axis) in AXES.into_iter().enumerate() {
        let stick = i / 2;
        let t = Vec2::new(touch[stick * 2], touch[stick * 2 + 1]);
        let d = Vec2::new(dev_axes[stick * 2], dev_axes[stick * 2 + 1]);
        let pick = if t.length_squared() > d.length_squared() {
            t
        } else {
            d
        };
        let value = pick[i % 2];
        if value != state.sent_axes[i] {
            state.sent_axes[i] = value;
            let e = RawGamepadAxisChangedEvent::new(pad, axis, value);
            raw.write(e.into());
            axes_out.write(e);
        }
    }
}

/// The only layer the controls' camera draws.
const LAYER: usize = 29;
/// Texture side for the drawn shapes.
const SIDE: u32 = 96;

#[derive(Component)]
struct TouchCamera;

/// One drawn piece: a control's disc, its symbol, the stick's base or knob.
#[derive(Component, Clone, Copy)]
enum Piece {
    Disc(usize),
    Symbol(usize),
    StickBase,
    StickKnob,
}

/// A white shape from its coverage at each texel centre (-1..1 square).
fn shape(coverage: impl Fn(Vec2) -> f32) -> Image {
    let mut rgba = Vec::with_capacity((SIDE * SIDE * 4) as usize);
    let px = 2. / SIDE as f32;
    for y in 0..SIDE {
        for x in 0..SIDE {
            let p = Vec2::new((x as f32 + 0.5) * px - 1., 1. - (y as f32 + 0.5) * px);
            let a = coverage(p).clamp(0., 1.);
            rgba.extend([255, 255, 255, (a * 255.) as u8]);
        }
    }
    Image::new(
        Extent3d {
            width: SIDE,
            height: SIDE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        rgba,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Coverage of a band `width` wide around distance `d` = 0, antialiased
/// over one texel.
fn stroke(d: f32, width: f32) -> f32 {
    let px = 2. / SIDE as f32;
    (width / 2. - d.abs()) / px + 0.5
}

fn fill(d: f32) -> f32 {
    let px = 2. / SIDE as f32;
    -d / px + 0.5
}

fn segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared()).clamp(0., 1.);
    p.distance(a + ab * t)
}

/// A label's white text, or None without a font.
fn label(font: &fontdue::Font, text: &str) -> Option<Image> {
    let size = 40.;
    let glyphs: Vec<_> = text.chars().map(|c| font.rasterize(c, size)).collect();
    let width = glyphs
        .iter()
        .map(|(m, _)| m.advance_width.ceil() as u32)
        .sum::<u32>()
        + 4;
    let height = (size * 1.3) as u32;
    let baseline = (size * 1.0) as i32;
    let mut rgba = vec![0u8; (width * height * 4) as usize];
    let mut x = 2.;
    for (m, coverage) in &glyphs {
        let left = x as i32 + m.xmin;
        let top = baseline - m.ymin - m.height as i32;
        for gy in 0..m.height {
            for gx in 0..m.width {
                let (px, py) = (left + gx as i32, top + gy as i32);
                if px < 0 || py < 0 || px as u32 >= width || py as u32 >= height {
                    continue;
                }
                let at = ((py as u32 * width + px as u32) * 4) as usize;
                rgba[at..at + 4].copy_from_slice(&[255, 255, 255, coverage[gy * m.width + gx]]);
            }
        }
        x += m.advance_width;
    }
    (width > 4).then(|| {
        Image::new(
            Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            rgba,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD,
        )
    })
}

/// Each symbol's image and its width over height.
#[derive(Resource)]
struct Look {
    disc: Handle<Image>,
    ring: Handle<Image>,
    /// Each control's symbol image, its width over height, and whether it
    /// is text (drawn smaller than a shape).
    symbols: Vec<Option<(Handle<Image>, f32, bool)>>,
}

fn spawn_drawing(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    commands.spawn((
        TouchCamera,
        Camera2d,
        Camera {
            order: 1000,
            clear_color: ClearColorConfig::Custom(Color::NONE),
            output_mode: CameraOutputMode::Write {
                blend_state: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                clear_color: ClearColorConfig::None,
            },
            ..default()
        },
        Msaa::Off,
        Tonemapping::None,
        RenderLayers::layer(LAYER),
    ));
    let disc = images.add(shape(|p| fill(p.length() - 0.96)));
    let ring = images.add(shape(|p| stroke(p.length() - 0.9, 0.08)));
    let w = 0.12;
    let cross = shape(|p| {
        let s = 0.42;
        stroke(segment(p, Vec2::new(-s, -s), Vec2::new(s, s)), w)
            .max(stroke(segment(p, Vec2::new(-s, s), Vec2::new(s, -s)), w))
    });
    let circle = shape(|p| stroke(p.length() - 0.45, w));
    let triangle = shape(|p| {
        let [a, b, c] = [
            Vec2::new(0., 0.5),
            Vec2::new(-0.47, -0.32),
            Vec2::new(0.47, -0.32),
        ];
        stroke(
            segment(p, a, b).min(segment(p, b, c)).min(segment(p, c, a)),
            w,
        )
    });
    let square = shape(|p| {
        let s = 0.4;
        let d = (p.abs() - Vec2::splat(s)).max_element();
        stroke(d, w)
    });
    // One arrow, turned for each D-pad direction when drawn.
    let arrow = images.add(shape(|p| {
        let [a, b, c] = [
            Vec2::new(0., 0.45),
            Vec2::new(-0.42, -0.3),
            Vec2::new(0.42, -0.3),
        ];
        // Inside all three edges.
        let edge = |p: Vec2, a: Vec2, b: Vec2| {
            let n = (b - a).perp().normalize();
            -(p - a).dot(n)
        };
        fill(edge(p, a, b).max(edge(p, b, c)).max(edge(p, c, a)))
    }));
    let mut symbols: Vec<Option<(Handle<Image>, f32, bool)>> = vec![None; 16];
    symbols[CROSS] = Some((images.add(cross), 1., false));
    symbols[CIRCLE] = Some((images.add(circle), 1., false));
    symbols[TRIANGLE] = Some((images.add(triangle), 1., false));
    symbols[SQUARE] = Some((images.add(square), 1., false));
    for symbol in &mut symbols[UP..=RIGHT] {
        *symbol = Some((arrow.clone(), 1., false));
    }
    let font = crate::launcher::paint::load_font(crate::launcher::paint::Face::Body);
    let mut text = |t: &str| {
        let image = font.as_ref().and_then(|f| label(f, t))?;
        let ratio = image.width() as f32 / image.height() as f32;
        Some((images.add(image), ratio, true))
    };
    symbols[L1] = text("L1");
    symbols[L2] = text("L2");
    symbols[R1] = text("R1");
    symbols[R2] = text("R2");
    symbols[START] = text("START");
    symbols[SELECT] = text("SELECT");
    let layer = RenderLayers::layer(LAYER);
    for b in 0..16 {
        for piece in [Piece::Disc(b), Piece::Symbol(b)] {
            commands.spawn((
                piece,
                Sprite::default(),
                Transform::default(),
                Visibility::Hidden,
                layer.clone(),
            ));
        }
    }
    for piece in [Piece::StickBase, Piece::StickKnob] {
        commands.spawn((
            piece,
            Sprite::default(),
            Transform::default(),
            Visibility::Hidden,
            layer.clone(),
        ));
    }
    commands.insert_resource(Look {
        disc,
        ring,
        symbols,
    });
}

/// Places the pieces for this frame; nothing is drawn while hidden.
fn draw(
    state: Res<TouchControls>,
    look: Option<Res<Look>>,
    view: Option<Res<crate::host::HostView>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut pieces: Query<(&Piece, &mut Sprite, &mut Transform, &mut Visibility)>,
) {
    let (Some(look), Ok(window)) = (look, windows.single()) else {
        return;
    };
    let (w, h) = (window.width(), window.height());
    let set = current_set(view.as_deref()).filter(|_| state.shown);
    let controls = set.map(|s| layout(w, h, s)).unwrap_or_default();
    let to_world = |p: Vec2| Vec3::new(p.x - w / 2., h / 2. - p.y, 0.);
    let (rest, reach) = stick_rest(w, h);
    let stick = state.fingers.iter().find(|f| f.role == Role::Stick);
    for (piece, mut sprite, mut transform, mut visibility) in &mut pieces {
        let shown = match *piece {
            Piece::Disc(b) | Piece::Symbol(b) => {
                let Some(c) = controls.iter().find(|c| c.button == b) else {
                    visibility.set_if_neq(Visibility::Hidden);
                    continue;
                };
                let held = state.buttons[b];
                transform.translation = to_world(c.centre);
                transform.rotation = Quat::from_rotation_z(match b {
                    DOWN => std::f32::consts::PI,
                    LEFT => std::f32::consts::FRAC_PI_2,
                    RIGHT => -std::f32::consts::FRAC_PI_2,
                    _ => 0.,
                });
                if let Piece::Disc(_) = piece {
                    sprite.image = look.disc.clone();
                    sprite.custom_size = Some(Vec2::splat(c.radius * 2.));
                    sprite.color = Color::srgba(0.05, 0.07, 0.12, if held { 0.55 } else { 0.32 });
                    true
                } else if let Some((image, ratio, text)) = &look.symbols[b] {
                    sprite.image = image.clone();
                    let height = if *text {
                        c.radius * 0.7
                    } else {
                        c.radius * 1.25
                    };
                    let width = (height * ratio).min(c.radius * 1.6);
                    sprite.custom_size = Some(Vec2::new(width, width / ratio));
                    sprite.color = Color::srgba(1., 1., 1., if held { 0.95 } else { 0.6 });
                    true
                } else {
                    false
                }
            }
            Piece::StickBase | Piece::StickKnob if set == Some(Set::Full) => {
                let (base, knob) = match stick {
                    Some(f) => (f.start, f.start + (f.at - f.start).clamp_length_max(reach)),
                    None => (rest, rest),
                };
                let base_piece = matches!(piece, Piece::StickBase);
                transform.translation = to_world(if base_piece { base } else { knob });
                transform.rotation = Quat::IDENTITY;
                sprite.image = if base_piece {
                    look.ring.clone()
                } else {
                    look.disc.clone()
                };
                let size = if base_piece { reach * 2. } else { reach * 0.95 };
                sprite.custom_size = Some(Vec2::splat(size));
                sprite.color = if base_piece {
                    Color::srgba(1., 1., 1., 0.35)
                } else {
                    Color::srgba(1., 1., 1., if stick.is_some() { 0.5 } else { 0.28 })
                };
                true
            }
            Piece::StickBase | Piece::StickKnob => false,
        };
        visibility.set_if_neq(if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_fits_a_phone_and_keeps_controls_apart() {
        for (w, h) in [(891., 411.), (1280., 720.), (800., 600.)] {
            let controls = layout(w, h, Set::Full);
            for c in &controls {
                assert!(c.centre.x - c.radius >= 0. && c.centre.x + c.radius <= w);
                assert!(c.centre.y - c.radius >= 0. && c.centre.y + c.radius <= h);
            }
            for (i, a) in controls.iter().enumerate() {
                for b in &controls[i + 1..] {
                    assert!(
                        a.centre.distance(b.centre) >= a.radius + b.radius - 0.5,
                        "{:?} and {:?} overlap at {w}x{h}",
                        a.button,
                        b.button
                    );
                }
            }
        }
    }

    #[test]
    fn event_set_keeps_only_skip_menu_controls() {
        let buttons: Vec<usize> = layout(891., 411., Set::Event)
            .iter()
            .map(|c| c.button)
            .collect();
        assert!(buttons.contains(&START) && buttons.contains(&CROSS));
        assert!(!buttons.contains(&R1) && !buttons.contains(&SQUARE));
    }

    #[test]
    fn hit_picks_the_nearest_control() {
        let controls = layout(891., 411., Set::Full);
        let cross = controls.iter().find(|c| c.button == CROSS).unwrap();
        assert_eq!(hit(&controls, cross.centre), Some(CROSS));
        assert_eq!(hit(&controls, Vec2::new(445., 250.)), None);
    }

    #[test]
    fn modes_cycle_and_serialise() {
        assert_eq!(TouchMode::Auto.next().next().next(), TouchMode::Auto);
        let json = serde_json::to_string(&TouchMode::Off).unwrap();
        assert_eq!(
            serde_json::from_str::<TouchMode>(&json).unwrap(),
            TouchMode::Off
        );
    }
}
