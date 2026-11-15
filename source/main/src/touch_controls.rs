//! On-screen touch controls and the phone's own pad (docs/ANDROID.md). Two
//! layouts (`visual::touch_settings::Layout`): Easy, a big stick and a few
//! big labelled buttons, and Emulator, the whole pad. They and a Bluetooth
//! pad (`crate::android`'s input hook fills [`DEVICE`]) feed one virtual
//! gamepad, which the game reads as it reads any pad
//! (`visual::input::read_devices`).
//!
//! Menus take taps: a part's own touch code (`test_room::room_touch`, the
//! title) marks a menu open with [`TouchControls::hold_menu`], marks where
//! its rows are with [`TouchControls::zone`], and takes this frame's taps.
//! While a menu is open only OK, Back, Menu and Prev/Next page (L2/R2) are
//! shown, and a swipe steps the D-pad. The right side turns the camera by
//! a drag or as a stick, at the settings' speeds; in the field a drag is
//! the PC version's mouse-look ([`TouchControls::take_look`]).
//!
//! Present on Android, or on the desktop with `KH2RW_TOUCH_PREVIEW=1`, where
//! the mouse's left button is one finger. The launcher keeps taps as clicks.
//! `KH2RW_TOUCH_ZONES=1` also draws the tap zones.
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
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use visual::touch_settings as settings;
pub use visual::touch_settings::{CameraTouch, Layout, TouchMode, TouchSettings};

pub fn set_mode(mode: TouchMode) {
    settings::set_mode(mode);
}

pub fn mode() -> TouchMode {
    settings::mode()
}

/// Touch controls exist here: on Android, or previewed on the desktop.
pub fn available() -> bool {
    settings::available()
}

/// Physical-pixel insets (left, top, right, bottom) the controls keep clear
/// of: the phone's bars and rounded corners (`crate::android` fills it).
pub static SAFE: Mutex<[f32; 4]> = Mutex::new([0.; 4]);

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
            .add_systems(
                PostUpdate,
                (
                    draw,
                    save_from_menu,
                    follow_window.after(bevy::camera::CameraUpdateSystems),
                ),
            );
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Role {
    Button(usize),
    Stick,
    Camera,
    /// On a tap zone, or the screen outside the controls: a tap if short
    /// and still.
    Tap,
    /// In a menu: a tap, or a swipe that steps the D-pad.
    Swipe,
}

#[derive(Clone, Copy, Debug)]
struct Finger {
    id: u64,
    role: Role,
    start: Vec2,
    at: Vec2,
    /// Movement since the last frame (the camera's drag).
    moved: Vec2,
    /// When it touched (seconds) and how far it has gone from there.
    born: f32,
    travel: f32,
    /// A swipe's movement not yet stepped, and its axis once chosen
    /// (0 across, 1 up and down).
    swiped: Vec2,
    axis: Option<usize>,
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
    /// The field camera's mouse-look counts this frame (x right, y down),
    /// and whether the field took them last frame.
    look: Vec2,
    look_taken: bool,
    /// This frame's taps (window pixels, top-left origin) not yet taken.
    taps: Vec<Vec2>,
    /// Tap zones and the menu flag: this frame's (from the last frame's
    /// parts) and the next.
    zones: Vec<Rect>,
    zones_next: Vec<Rect>,
    menu: bool,
    menu_next: bool,
    /// Short presses asked for by the menus' touch code: the queue, and the
    /// one under way with its time left (held above 0, then a gap).
    pulses: VecDeque<usize>,
    pulse: Option<(usize, f32)>,
    /// The pad entity and what it was last sent.
    pad: Option<Entity>,
    sent_buttons: [f32; 16],
    sent_axes: [f32; 4],
    sent_name: Option<String>,
}

impl TouchControls {
    /// This frame's taps not yet taken, in window pixels.
    pub fn taps(&self) -> &[Vec2] {
        &self.taps
    }

    /// Takes the first tap inside `r` (window pixels).
    pub fn take_tap(&mut self, r: Rect) -> Option<Vec2> {
        let i = self.taps.iter().position(|t| r.contains(*t))?;
        Some(self.taps.remove(i))
    }

    /// Takes the first tap anywhere.
    pub fn take_any_tap(&mut self) -> Option<Vec2> {
        (!self.taps.is_empty()).then(|| self.taps.remove(0))
    }

    /// A finger starting in `r` (window pixels) next frame is a tap, not
    /// the stick or the camera.
    pub fn zone(&mut self, r: Rect) {
        self.zones_next.push(r);
    }

    /// A menu holds the screen this frame: next frame only OK, Back and
    /// Menu are shown and a swipe steps the D-pad.
    pub fn hold_menu(&mut self) {
        self.menu_next = true;
    }

    /// Presses `button` briefly through the virtual pad.
    pub fn press(&mut self, button: GamepadButton) {
        if let Some(i) = BUTTONS.iter().position(|b| *b == button)
            && self.pulses.len() < 8
        {
            self.pulses.push_back(i);
        }
    }

    /// No press is waiting or under way.
    pub fn idle(&self) -> bool {
        self.pulse.is_none() && self.pulses.is_empty()
    }

    /// The field's camera takes this frame's drag as mouse-look counts (the
    /// right stick then does not also turn it).
    pub fn take_look(&mut self) -> Vec2 {
        self.look_taken = true;
        std::mem::take(&mut self.look)
    }
}

/// A window point (logical pixels) in the 2D layout's space (512 x 416 in
/// the 16:9 picture, x from 256 at its centre; `visual::overlay`).
pub fn to_layout(window: &Window, at: Vec2) -> Option<Vec2> {
    let picture = visual::overlay::picture_rect(window.physical_size())?;
    let s = picture.height() as f32 / visual::overlay::HEIGHT;
    let p = at * window.scale_factor();
    let centre = (picture.min.as_vec2() + picture.max.as_vec2()) / 2.;
    Some(Vec2::new(
        256. + (p.x - centre.x) / s,
        (p.y - picture.min.y as f32) / s,
    ))
}

/// A layout-space rectangle in window pixels (the inverse of
/// [`to_layout`]).
pub fn from_layout(window: &Window, r: Rect) -> Option<Rect> {
    let picture = visual::overlay::picture_rect(window.physical_size())?;
    let s = picture.height() as f32 / visual::overlay::HEIGHT;
    let centre = (picture.min.as_vec2() + picture.max.as_vec2()) / 2.;
    let f = window.scale_factor();
    let point =
        |p: Vec2| Vec2::new(centre.x + (p.x - 256.) * s, picture.min.y as f32 + p.y * s) / f;
    Some(Rect::from_corners(point(r.min), point(r.max)))
}

/// What the current part shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Set {
    Full,
    /// An event: Start (its skip menu), the D-pad, Cross and Circle.
    Event,
    /// A menu: OK, Back, Menu, and Prev / Next page.
    Menu,
}

#[derive(Clone, Copy, Debug)]
struct Control {
    button: usize,
    centre: Vec2,
    radius: f32,
}

/// The part of the window the controls use and its unit (1% of its
/// height, times the size setting).
#[derive(Clone, Copy, Debug)]
struct Area {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    /// 1% of the usable height.
    u: f32,
    /// `u` times the size setting.
    k: f32,
}

fn area(w: f32, h: f32, safe: [f32; 4], s: &TouchSettings) -> Area {
    let (x0, y0) = (safe[0].min(w * 0.2), safe[1].min(h * 0.2));
    let (x1, y1) = (w - safe[2].min(w * 0.2), h - safe[3].min(h * 0.2));
    let u = (y1 - y0) / 100.;
    Area {
        x0,
        y0,
        x1,
        y1,
        u,
        k: u * s.scale(),
    }
}

/// The controls in window pixels (top-left origin) for a `w` x `h` window,
/// sized for a thumb on a landscape phone.
fn layout(w: f32, h: f32, set: Set, s: &TouchSettings, safe: [f32; 4]) -> Vec<Control> {
    let a = area(w, h, safe, s);
    let (u, k) = (a.u, a.k);
    let c = |button, centre: Vec2, r: f32| Control {
        button,
        centre,
        radius: r * k,
    };
    let corner = Vec2::new(a.x1, a.y1);
    let mid = (a.x0 + a.x1) / 2.;
    let dpad = Vec2::new(a.x0 + 17. * k, a.y0 + 40. * u);
    let dpad_set = |v: &mut Vec<Control>| {
        v.extend([
            c(UP, dpad + Vec2::new(0., -8. * k), 5.),
            c(DOWN, dpad + Vec2::new(0., 8. * k), 5.),
            c(LEFT, dpad + Vec2::new(-8. * k, 0.), 5.),
            c(RIGHT, dpad + Vec2::new(8. * k, 0.), 5.),
        ]);
    };
    match (set, s.layout) {
        (Set::Menu, _) => vec![
            c(CROSS, corner + Vec2::new(-13., -14.) * k, 8.5),
            c(CIRCLE, corner + Vec2::new(-34., -9.) * k, 7.),
            c(START, Vec2::new(a.x1 - 9. * k, a.y0 + 9. * k), 5.5),
            // The pages of a screen that has them (Settings: L2 / R2).
            c(L2, Vec2::new(a.x0 + 9. * k, a.y0 + 9. * k), 5.5),
            c(R2, Vec2::new(a.x1 - 24. * k, a.y0 + 9. * k), 5.5),
        ],
        (Set::Event, Layout::Easy) => {
            let mut v = vec![
                c(CROSS, corner + Vec2::new(-14., -15.) * k, 9.),
                c(CIRCLE, corner + Vec2::new(-36., -10.) * k, 7.),
                c(START, Vec2::new(mid, a.y0 + 8. * k), 6.),
            ];
            dpad_set(&mut v);
            v
        }
        (Set::Full, Layout::Easy) => {
            // A big Attack in the corner and the rest in an arc round it.
            let attack = corner + Vec2::new(-21., -23.) * k;
            let arc = |deg: f32| {
                let r = deg.to_radians();
                attack + Vec2::new(r.cos(), -r.sin()) * 25. * k
            };
            vec![
                c(CROSS, attack, 13.),
                c(CIRCLE, arc(180.), 9.),
                c(TRIANGLE, arc(135.), 8.),
                c(SQUARE, arc(92.), 8.),
                c(R1, Vec2::new(a.x1 - 11. * k, a.y0 + 13. * k), 7.5),
                c(L1, Vec2::new(a.x0 + 11. * k, a.y0 + 13. * k), 7.5),
                c(START, Vec2::new(mid, a.y0 + 8. * k), 6.),
            ]
        }
        (set, Layout::Emulator) => {
            let face = corner + Vec2::new(-22., -28.) * k;
            let mut all = vec![
                c(TRIANGLE, face + Vec2::new(0., -13. * k), 8.),
                c(CROSS, face + Vec2::new(0., 13. * k), 8.),
                c(SQUARE, face + Vec2::new(-13. * k, 0.), 8.),
                c(CIRCLE, face + Vec2::new(13. * k, 0.), 8.),
                c(START, Vec2::new(mid + 12. * k, a.y0 + 7. * k), 5.),
                c(SELECT, Vec2::new(mid - 12. * k, a.y0 + 7. * k), 5.),
                c(L1, Vec2::new(a.x0 + 10. * k, a.y0 + 11. * k), 7.),
                c(L2, Vec2::new(a.x0 + 26. * k, a.y0 + 8. * k), 6.),
                c(R1, Vec2::new(a.x1 - 10. * k, a.y0 + 11. * k), 7.),
                c(R2, Vec2::new(a.x1 - 26. * k, a.y0 + 8. * k), 6.),
            ];
            dpad_set(&mut all);
            if set == Set::Event {
                all.retain(|c| {
                    matches!(c.button, START | CROSS | CIRCLE | UP | DOWN | LEFT | RIGHT)
                });
            }
            all
        }
    }
}

/// The word on a button, where the layout uses words (Easy, and every
/// menu); None draws the pad's symbol.
fn word(set: Set, layout: Layout, button: usize) -> Option<&'static str> {
    match (set, layout) {
        (Set::Menu, _) => match button {
            CROSS => Some("OK"),
            CIRCLE => Some("Back"),
            START => Some("Menu"),
            L2 => Some("Prev"),
            R2 => Some("Next"),
            _ => None,
        },
        (Set::Event, Layout::Easy) => match button {
            CROSS => Some("OK"),
            CIRCLE => Some("Back"),
            START => Some("Skip"),
            _ => None,
        },
        (Set::Full, Layout::Easy) => match button {
            CROSS => Some("Attack"),
            CIRCLE => Some("Jump"),
            TRIANGLE => Some("Action"),
            SQUARE => Some("Guard"),
            R1 => Some("Lock"),
            L1 => Some("Magic"),
            START => Some("Menu"),
            _ => None,
        },
        _ => None,
    }
}

const WORDS: [&str; 12] = [
    "OK", "Back", "Menu", "Skip", "Attack", "Jump", "Action", "Guard", "Lock", "Magic", "Prev",
    "Next",
];

/// Where the move stick rests and its base radius, in window pixels. It
/// floats: a thumb anywhere in the lower left starts it there.
fn stick_rest(w: f32, h: f32, s: &TouchSettings, safe: [f32; 4]) -> (Vec2, f32) {
    let a = area(w, h, safe, s);
    match s.layout {
        // Above the command deck, which takes taps (on a screen wider than
        // 16:9 the deck moves in from the edge with the picture); the
        // Emulator's right of its D-pad.
        Layout::Easy => (Vec2::new(a.x0 + 34. * a.k, a.y1 - 58. * a.k), 17. * a.k),
        Layout::Emulator => (Vec2::new(a.x0 + 52. * a.k, a.y1 - 58. * a.k), 15. * a.k),
    }
}

/// The right stick's reach (Touch Camera: Stick).
fn camera_reach(w: f32, h: f32, s: &TouchSettings, safe: [f32; 4]) -> f32 {
    13. * area(w, h, safe, s).k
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

/// Where a finger that is on no button goes.
fn role_at(set: Set, zones: &[Rect], at: Vec2, w: f32, h: f32) -> Role {
    if zones.iter().any(|z| z.contains(at)) {
        return Role::Tap;
    }
    // The left side below the shoulder buttons moves.
    let stick_top = 0.22;
    match set {
        Set::Menu => Role::Swipe,
        Set::Event => Role::Tap,
        Set::Full if at.x < w * 0.45 && at.y > h * stick_top => Role::Stick,
        Set::Full if at.x >= w * 0.45 && at.y > h * 0.18 => Role::Camera,
        Set::Full => Role::Tap,
    }
}

fn current_set(view: Option<&crate::host::HostView>, menu: bool) -> Option<Set> {
    let view = view?;
    if view.loading {
        return None;
    }
    match view.program.as_str() {
        "launcher" | "" => None,
        _ if menu => Some(Set::Menu),
        "event" | "ending" => Some(Set::Event),
        _ => Some(Set::Full),
    }
}

/// A short press: held, then let go, so the game sees each one.
const PULSE_HOLD: f32 = 0.045;
const PULSE_GAP: f32 = 0.04;
/// A tap: up within this long, having moved less than `TAP_MOVE` units.
const TAP_TIME: f32 = 0.5;
const TAP_MOVE: f32 = 4.;
/// A swipe steps the D-pad once per this many units.
const SWIPE_STEP: f32 = 7.;

fn safe_insets() -> [f32; 4] {
    *SAFE.lock().unwrap_or_else(|e| e.into_inner())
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
    time: Res<Time<Real>>,
    mut state: ResMut<TouchControls>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let (w, h) = (window.width(), window.height());
    let s = settings::current();
    let safe = safe_insets().map(|v| v / window.scale_factor());
    let now = time.elapsed_secs();
    // The parts' last frame: a menu, its zones; and whether the field took
    // the camera's drag.
    state.menu = std::mem::take(&mut state.menu_next);
    state.zones = std::mem::take(&mut state.zones_next);
    let field_look = std::mem::take(&mut state.look_taken);
    state.look = Vec2::ZERO;
    state.taps.clear();
    let set = current_set(view.as_deref(), state.menu);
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
        state.pulses.clear();
        state.pulse = None;
        return;
    };
    let controls = layout(w, h, set, &s, safe);
    let u = area(w, h, safe, &s).u;
    for finger in &mut state.fingers {
        finger.moved = Vec2::ZERO;
    }
    let mut steps = Vec::new();
    for (id, phase, at) in events {
        match phase {
            TouchPhase::Started => {
                state.fingers.retain(|f| f.id != id);
                let role = match hit(&controls, at) {
                    Some(button) => Role::Button(button),
                    None => role_at(set, &state.zones, at, w, h),
                };
                state.fingers.push(Finger {
                    id,
                    role,
                    start: at,
                    at,
                    moved: Vec2::ZERO,
                    born: now,
                    travel: 0.,
                    swiped: Vec2::ZERO,
                    axis: None,
                });
            }
            TouchPhase::Moved => {
                if let Some(f) = state.fingers.iter_mut().find(|f| f.id == id) {
                    f.moved += at - f.at;
                    f.at = at;
                    f.travel = f.travel.max(at.distance(f.start) / u);
                    // A finger sliding off a D-pad arrow onto the next one
                    // presses that one instead.
                    if let Role::Button(b) = f.role
                        && (UP..=RIGHT).contains(&b)
                        && let Some(next) = hit(&controls, at).filter(|n| (UP..=RIGHT).contains(n))
                    {
                        f.role = Role::Button(next);
                    }
                    if f.role == Role::Swipe && f.travel >= TAP_MOVE {
                        steps.extend(swipe_steps(f, u));
                    }
                }
            }
            TouchPhase::Ended | TouchPhase::Canceled => {
                if let Some(f) = state.fingers.iter().find(|f| f.id == id)
                    && matches!(f.role, Role::Tap | Role::Swipe)
                    && phase == TouchPhase::Ended
                    && f.travel < TAP_MOVE
                    && now - f.born < TAP_TIME
                {
                    state.taps.push(at);
                }
                state.fingers.retain(|f| f.id != id);
            }
        }
    }
    for b in steps {
        if state.pulses.len() < 4 {
            state.pulses.push_back(b);
        }
    }
    // The menus' presses, one at a time.
    let dt = time.delta_secs();
    if let Some((_, t)) = &mut state.pulse {
        *t -= dt;
        if *t <= -PULSE_GAP {
            state.pulse = None;
        }
    }
    if state.pulse.is_none()
        && let Some(b) = state.pulses.pop_front()
    {
        state.pulse = Some((b, PULSE_HOLD));
    }
    let (_, reach) = stick_rest(w, h, &s, safe);
    let camera_reach = camera_reach(w, h, &s, safe);
    let mut buttons = [false; 16];
    if let Some((b, t)) = state.pulse
        && t > 0.
    {
        buttons[b] = true;
    }
    let (mut left, mut right) = (Vec2::ZERO, Vec2::ZERO);
    let mut look = Vec2::ZERO;
    let mut drag = false;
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
            Role::Camera if s.camera == CameraTouch::Stick => {
                let off = f.at - f.start;
                if off.length() > camera_reach {
                    f.start = f.at - off.normalize() * camera_reach;
                }
                let d = (f.at - f.start) / camera_reach;
                let (g, sx, sy) = s.stick_gain();
                right = (Vec2::new(d.x * sx, -d.y * sy) * g).clamp_length_max(1.);
            }
            Role::Camera => {
                drag = true;
                let (gx, gy) = s.drag_gain();
                let d = Vec2::new(f.moved.x * gx, f.moved.y * gy) / u;
                if field_look {
                    // The PC version's mouse-look: about 12 counts a unit.
                    look += d * 12.;
                } else {
                    // Elsewhere a drag turns as fast as the finger moves.
                    right = (Vec2::new(d.x, -d.y) / 2.5).clamp_length_max(1.);
                }
            }
            Role::Tap | Role::Swipe => {}
        }
    }
    state.buttons = buttons;
    state.left = left;
    state.look = look;
    if drag {
        // Eased, so a jittery drag turns smoothly.
        state.right = state.right.lerp(right, 0.5);
        if state.right.length() < 0.02 {
            state.right = Vec2::ZERO;
        }
    } else {
        state.right = right;
    }
}

/// The D-pad steps a swipe has made: one per `SWIPE_STEP` units on the axis
/// it took first. A finger going up scrolls the list up, which moves the
/// cursor down, as lists scroll on a phone; across, right is Right.
fn swipe_steps(f: &mut Finger, u: f32) -> Vec<usize> {
    f.swiped += f.moved / u;
    let axis = *f
        .axis
        .get_or_insert(if f.swiped.x.abs() > f.swiped.y.abs() {
            0
        } else {
            1
        });
    let mut out = Vec::new();
    loop {
        let v = f.swiped[axis];
        if v.abs() < SWIPE_STEP {
            break;
        }
        out.push(match (axis, v > 0.) {
            (0, true) => RIGHT,
            (0, false) => LEFT,
            (_, true) => UP,
            (_, false) => DOWN,
        });
        f.swiped[axis] -= SWIPE_STEP * v.signum();
    }
    out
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
/// stick follows whichever is pushed further. Only changes are sent. A
/// phone's controller turns the camera at the Stick Camera Speed and with
/// the inversion.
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
    let (dev_buttons, mut dev_axes) = device.map_or(([0.; 16], [0.; 4]), |d| (d.buttons, d.axes));
    if cfg!(target_os = "android") {
        let (g, sx, sy) = settings::current().stick_gain();
        let r = (Vec2::new(dev_axes[2] * sx, dev_axes[3] * sy) * g).clamp_length_max(1.);
        dev_axes[2] = r.x;
        dev_axes[3] = r.y;
    }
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

/// A change on the camp's Settings screen goes into `launcher.json` with the
/// launcher's other settings.
fn save_from_menu() {
    if !settings::take_unsaved() {
        return;
    }
    let dir = crate::launcher::install::data_dir();
    let mut saved = crate::launcher::install::load_settings(&dir);
    saved.touch_controls = settings::mode();
    saved.touch = settings::current();
    if let Err(e) = crate::launcher::install::save_settings(&dir, &saved) {
        eprintln!("Touch settings not saved: {e}");
    }
}

/// The only layer the controls' camera draws.
const LAYER: usize = 29;
/// Texture side for the drawn shapes.
const SIDE: u32 = 96;
/// Tap zones drawn with `KH2RW_TOUCH_ZONES`.
const ZONE_PIECES: usize = 16;

#[derive(Component)]
struct TouchCamera;

/// One drawn piece: a control's disc, its symbol, a stick's base or knob,
/// a tap zone.
#[derive(Component, Clone, Copy)]
enum Piece {
    Disc(usize),
    Symbol(usize),
    StickBase,
    StickKnob,
    CameraBase,
    CameraKnob,
    Zone(usize),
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

/// The drawn shapes and labels.
#[derive(Resource)]
struct Look {
    disc: Handle<Image>,
    ring: Handle<Image>,
    /// Each control's symbol image, its width over height, and whether it
    /// is text (drawn smaller than a shape).
    symbols: Vec<Option<(Handle<Image>, f32, bool)>>,
    /// The words some layouts use, with their width over height.
    words: HashMap<&'static str, (Handle<Image>, f32)>,
}

fn spawn_drawing(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    commands.spawn((
        TouchCamera,
        // Laid out in window pixels, over the bars too.
        visual::overlay::FullWindow,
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
        Some((images.add(image), ratio))
    };
    for (i, t) in [
        (L1, "L1"),
        (L2, "L2"),
        (R1, "R1"),
        (R2, "R2"),
        (START, "START"),
        (SELECT, "SELECT"),
    ] {
        symbols[i] = text(t).map(|(h, r)| (h, r, true));
    }
    let words = WORDS.iter().filter_map(|&t| Some((t, text(t)?))).collect();
    let layer = RenderLayers::layer(LAYER);
    let pieces = (0..16)
        .flat_map(|b| [Piece::Disc(b), Piece::Symbol(b)])
        .chain([
            Piece::StickBase,
            Piece::StickKnob,
            Piece::CameraBase,
            Piece::CameraKnob,
        ])
        .chain((0..ZONE_PIECES).map(Piece::Zone));
    for piece in pieces {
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
        words,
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
    let s = settings::current();
    let safe = safe_insets().map(|v| v / window.scale_factor());
    let set = current_set(view.as_deref(), state.menu).filter(|_| state.shown);
    let controls = set
        .map(|set| layout(w, h, set, &s, safe))
        .unwrap_or_default();
    let to_world = |p: Vec2| Vec3::new(p.x - w / 2., h / 2. - p.y, 0.);
    let (rest, reach) = stick_rest(w, h, &s, safe);
    let camera_reach = camera_reach(w, h, &s, safe);
    let stick = state.fingers.iter().find(|f| f.role == Role::Stick);
    let camera = state
        .fingers
        .iter()
        .find(|f| f.role == Role::Camera && s.camera == CameraTouch::Stick);
    // The opacity setting scales the look the controls had (60%).
    let alpha = s.alpha() / 0.6;
    let zones = visual::env::is_set("KH2RW_TOUCH_ZONES");
    for (piece, mut sprite, mut transform, mut visibility) in &mut pieces {
        let shown = match *piece {
            Piece::Disc(b) | Piece::Symbol(b) => {
                let Some(c) = controls.iter().find(|c| c.button == b) else {
                    visibility.set_if_neq(Visibility::Hidden);
                    continue;
                };
                let held = state.buttons[b];
                transform.translation = to_world(c.centre);
                let word = set
                    .and_then(|set| word(set, s.layout, b))
                    .and_then(|t| look.words.get(t));
                transform.rotation = Quat::from_rotation_z(match b {
                    DOWN => std::f32::consts::PI,
                    LEFT => std::f32::consts::FRAC_PI_2,
                    RIGHT => -std::f32::consts::FRAC_PI_2,
                    _ => 0.,
                });
                if let Piece::Disc(_) = piece {
                    sprite.image = look.disc.clone();
                    sprite.custom_size = Some(Vec2::splat(c.radius * 2.));
                    let a = if held { 0.55 } else { 0.32 } * alpha;
                    sprite.color = Color::srgba(0.05, 0.07, 0.12, a.min(0.9));
                    true
                } else if let Some((image, ratio, text)) = word
                    .map(|(i, r)| (i, *r, true))
                    .or_else(|| look.symbols[b].as_ref().map(|(i, r, t)| (i, *r, *t)))
                {
                    sprite.image = image.clone();
                    let height = if text {
                        c.radius * 0.7
                    } else {
                        c.radius * 1.25
                    };
                    let width = (height * ratio).min(c.radius * 1.6);
                    sprite.custom_size = Some(Vec2::new(width, width / ratio));
                    let a = if held { 0.95 } else { 0.6 } * alpha;
                    sprite.color = Color::srgba(1., 1., 1., a.min(1.));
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
                stick_piece(
                    &mut sprite,
                    &mut transform,
                    &look,
                    to_world(if base_piece { base } else { knob }),
                    base_piece,
                    reach,
                    stick.is_some(),
                    alpha,
                );
                true
            }
            Piece::CameraBase | Piece::CameraKnob if set == Some(Set::Full) && camera.is_some() => {
                let f = camera.expect("checked");
                let base_piece = matches!(piece, Piece::CameraBase);
                let at = if base_piece {
                    f.start
                } else {
                    f.start + (f.at - f.start).clamp_length_max(camera_reach)
                };
                stick_piece(
                    &mut sprite,
                    &mut transform,
                    &look,
                    to_world(at),
                    base_piece,
                    camera_reach,
                    true,
                    alpha,
                );
                true
            }
            Piece::Zone(i) if zones && set.is_some() => {
                if let Some(z) = state.zones.get(i) {
                    transform.translation = to_world(z.center()).with_z(-1.);
                    transform.rotation = Quat::IDENTITY;
                    sprite.image = Handle::default();
                    sprite.custom_size = Some(z.size());
                    sprite.color = Color::srgba(1., 0.3, 0.2, 0.25);
                    true
                } else {
                    false
                }
            }
            _ => false,
        };
        visibility.set_if_neq(if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// The controls' camera sits out a frame its size disagrees with the
/// window's other 2D cameras. Bevy shares one depth buffer among them,
/// sized by the first; after a window resize the menus' camera (changed by
/// `letterbox`) takes the new size a frame before this one, and the
/// mismatch stopped the renderer (T724: a 1280x720 window set to 2560x1080
/// by the settings; a phone's window changes size as it turns).
fn follow_window(
    mut cameras: Query<
        (&mut Camera, &bevy::camera::RenderTarget, Has<TouchCamera>),
        With<Camera2d>,
    >,
) {
    let window =
        |t: &bevy::camera::RenderTarget| matches!(t, bevy::camera::RenderTarget::Window(_));
    let mut own = None;
    let mut others = Vec::new();
    for (camera, target, touch) in &cameras {
        if touch {
            own = camera.physical_target_size();
        } else if camera.is_active && window(target) {
            others.push(camera.physical_target_size());
        }
    }
    let agree = own.is_some() && others.iter().all(|s| *s == own);
    for (mut camera, _, touch) in &mut cameras {
        if touch && camera.is_active != agree {
            camera.is_active = agree;
        }
    }
}

/// A stick's ring (`base`) or knob.
#[allow(clippy::too_many_arguments)]
fn stick_piece(
    sprite: &mut Sprite,
    transform: &mut Transform,
    look: &Look,
    at: Vec3,
    base: bool,
    reach: f32,
    held: bool,
    alpha: f32,
) {
    transform.translation = at;
    transform.rotation = Quat::IDENTITY;
    sprite.image = if base {
        look.ring.clone()
    } else {
        look.disc.clone()
    };
    sprite.custom_size = Some(Vec2::splat(if base { reach * 2. } else { reach * 0.95 }));
    let a = if base {
        0.35
    } else if held {
        0.5
    } else {
        0.28
    };
    sprite.color = Color::srgba(1., 1., 1., (a * alpha).min(1.));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On a 1080 x 2340 phone held sideways, at every button size, both
    /// layouts keep their buttons on screen and apart, and a tap at a
    /// button's centre hits that button.
    #[test]
    fn layouts_fit_a_phone_and_hit_their_buttons() {
        let (w, h) = (2340. / 2.625, 1080. / 2.625);
        for layout_kind in [Layout::Easy, Layout::Emulator] {
            for size in 0..visual::touch_settings::SIZES.len() as u8 {
                let s = TouchSettings {
                    layout: layout_kind,
                    size,
                    ..TouchSettings::default()
                };
                for set in [Set::Full, Set::Event, Set::Menu] {
                    let controls = layout(w, h, set, &s, [0.; 4]);
                    for c in &controls {
                        assert!(
                            c.centre.x - c.radius >= 0. && c.centre.x + c.radius <= w,
                            "{layout_kind:?} {size} {set:?} {}",
                            c.button
                        );
                        assert!(c.centre.y - c.radius >= 0. && c.centre.y + c.radius <= h);
                        assert_eq!(hit(&controls, c.centre), Some(c.button));
                        for d in &controls {
                            if d.button != c.button {
                                assert!(c.centre.distance(d.centre) > c.radius.max(d.radius));
                            }
                        }
                    }
                }
            }
        }
    }
}
