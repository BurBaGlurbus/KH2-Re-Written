//! Field follow camera (mode 0) and lock-on camera (mode 2), from the installed
//! PC executable's camera update: the per-mode table (field of view, radius,
//! lock radius, radius limits, height curve), the yaw follow that swings
//! behind a moving player, the radius return, and the spring that eases the
//! current eye and look-at points toward their targets. The lock-on mode
//! translates FUN_140176c70 (mode 2 update), FUN_140176ec0 (look point,
//! screen-edge tests and yaw), FUN_140176710 (screen flags), FUN_140176bc0
//! (zoom), FUN_140176a70 (bearing), FUN_140164520 (yaw ease and eye target),
//! FUN_140164290 (radius return) and FUN_140176e40 (eye collision); the
//! spring is FUN_140165700 / FUN_140165bd0.
//!
//! First-person mode (mode 1, toggled with Select) translates FUN_140165e30
//! (its update and exit), the entry in FUN_140165110 and the mode-1 collision of
//! FUN_140165700.
//!
//! Positions here are in the game's own world space: Y points down, so
//! "above the player" is negative Y. One `tick` is one 60 Hz frame (the
//! game's frame-time scale of 1). Camera collision uses the map's camera
//! collision mesh: the eye is pulled to the first hit on the segment from the
//! look-at point, 5 units off the surface.

pub type Vec3 = [f32; 3];

/// One row of the camera mode table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mode {
    /// Horizontal field of view in radians across a 640-unit-wide screen.
    pub fov: f32,
    pub radius: f32,
    pub lock_radius: f32,
    pub radius_min: f32,
    pub radius_max: f32,
    /// Eye height grows with the square of (radius - radius_min) times this.
    pub up_curve: f32,
}

/// Mode 0 (default/outdoor) row as stored in the executable's table.
pub const OUTDOOR: Mode = Mode {
    fov: 1.5,
    radius: 420.,
    lock_radius: 380.,
    radius_min: 250.,
    radius_max: 500.,
    up_curve: 0.008,
};

/// The other rows of the field camera's table (DAT_140718c00, 24 bytes a
/// row, copied into the camera by FUN_140165a70). The image stores 0 for
/// their field of view; the start-up initializer FUN_140003e40 writes π/3
/// (DAT_140718bd8 / +0xbdc / +0xbe0) into rows 1 to 3.
pub const ROWS: [Mode; 4] = [
    OUTDOOR,
    Mode {
        fov: std::f32::consts::FRAC_PI_3,
        radius: 600.,
        lock_radius: 520.,
        radius_min: 400.,
        radius_max: 700.,
        up_curve: 0.005,
    },
    Mode {
        fov: std::f32::consts::FRAC_PI_3,
        radius: 600.,
        lock_radius: 520.,
        radius_min: 400.,
        radius_max: 633.,
        up_curve: 0.005,
    },
    Mode {
        fov: std::f32::consts::FRAC_PI_3,
        radius: 600.,
        lock_radius: 520.,
        radius_min: 400.,
        radius_max: 700.,
        up_curve: 0.005,
    },
];

/// The row a room's player camera starts from (FUN_1403aa850 /
/// FUN_1403aaa80, run as the player is made): the area program's camera
/// kind (op 0x13, DAT_142a0f7d0) picks it. Kind 0 takes row 1 when the
/// room's arif flag word has bit 1 (FUN_1403a5ad0) and row 0 otherwise;
/// kind 2 takes row 2; kind 1 takes row 0 and then mode 5 (FUN_140175960,
/// see `Special::Hub`); kind 3 takes row 0 and then mode 8 (FUN_140177c40),
/// which reloads row 3 (`Special::Behind`). Other kinds leave the camera's
/// row as it was (`None`).
pub fn area_row(kind: u32, arif_bit1: bool) -> Option<Mode> {
    match kind {
        0 => Some(ROWS[arif_bit1 as usize]),
        1 => Some(ROWS[0]),
        2 => Some(ROWS[2]),
        3 => Some(ROWS[3]),
        _ => None,
    }
}

/// The camera modes a room's camera kind starts in place of the field
/// camera (mode 0).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Special {
    #[default]
    None,
    /// Mode 5 (FUN_140175a40), camera kind 1 (the 100 Acre Wood's hub,
    /// po00): a fixed-direction view over the camera floor under the
    /// player, or with Select a fixed overview of the page. `fade` counts the
    /// 24 frames of the switch's cross-fade, during which Select is ignored
    /// (DAT_140abcc98).
    Hub { overview: bool, fade: f32 },
    /// Mode 8 (FUN_140177c90), camera kind 3 (missions 0x32..0x34, the
    /// Light Cycle race): the eye straight behind the player's facing.
    Behind,
    /// Mode 6 (FUN_140177600), the ledge hang (`YS::ACTION_HANG`, action 2):
    /// its enter (FUN_14040efa0) starts the mode for the lead player (obj
    /// +0x6c8 bit 7) and its leave (FUN_14040ef20) ends it. `first` is
    /// DAT_140abe580 (the first frame finds the anchor); `anchor` is
    /// DAT_14071a558, the look point for the whole hang.
    Hang { first: bool, anchor: Vec3 },
}

/// Mode 6: the eye sits this far below the look point less the radius curve
/// (FUN_1401772c0 subtracts DAT_1405b22f8 = -220; mode 0 uses 150).
pub const HANG_EYE_DROP: f32 = 220.;
/// Mode 6: the eye-target clip pushes off a hit polygon this far
/// (FUN_140164940 with its last argument 1: DAT_140623bcc).
pub const HANG_PUSH: f32 = 30.;

/// Mode 5: the floor probe starts this far above the player
/// (0x140623be4) and ends this far below (0x1405b22e4).
pub const HUB_PROBE: [f32; 2] = [100., 10000.];
/// Mode 5: the look point sits this far above the floor (0x1405b1d94).
pub const HUB_LOOK_HEIGHT: f32 = 150.;
/// Mode 5: the look point closes min(d, 200) / 200 of its distance a frame
/// (0x140585efc).
pub const HUB_LOOK_REACH: f32 = 200.;
/// Mode 5: the eye's offset from the look point (0x14071a180) and the view's
/// field of view (0x14071a178).
pub const HUB_EYE: Vec3 = [600., -500., 0.];
pub const HUB_FOV: f32 = std::f32::consts::FRAC_PI_3;
/// Mode 5's overview: look point (0x14071a190), eye (0x14071a1a0) and field
/// of view (1.5, an immediate).
pub const HUB_OVERVIEW: [Vec3; 2] = [[51., -1492., 0.], [256., -1777., 0.]];
pub const HUB_OVERVIEW_FOV: f32 = 1.5;
/// Mode 5: the switch's cross-fade (FUN_140163040(12.0, 1) doubles 12).
pub const HUB_FADE_FRAMES: f32 = 24.;

/// Look-at point height above the player's position.
pub const LOOK_AT_HEIGHT: f32 = 170.;
/// Eye target sits this far below the look-at point before the radius curve.
pub const EYE_DROP: f32 = 150.;
/// Yaw easing toward the yaw target, radians per frame.
pub const YAW_EASE: f32 = 0.174_532_9;
/// Behind-the-player follow speed, radians per frame, and its per-unit
/// change with the player's speed parameter (relative to 8).
pub const FOLLOW_SPEED: f32 = 0.004_363_32;
pub const FOLLOW_SPEED_PER_UNIT: f32 = 0.000_174_533;
pub const SPEED_REFERENCE: f32 = 8.;
/// Stick "toward the camera" component at or above which follow pauses.
pub const FOLLOW_STICK_LIMIT: f32 = 0.9;
/// Radius return toward the mode radius, units per frame.
pub const RADIUS_RETURN: f32 = 0.5;
/// Manual rotation, radians per frame at full input (default setting).
pub const MANUAL_TURN: f32 = 0.052_359_88;
/// Camera mode 9 (FUN_140178760 / FUN_140178810, Chicken Little's limit):
/// the eye stands this far above the player (DAT_140abe728, the 100 the
/// limit passes) and looks along (0, 0, 100) (0x1405b2310).
pub const AIM_LIFT: f32 = 100.;
const AIM_REACH: f32 = 100.;
/// FUN_140178580: the aim point stays this far inside half the view
/// (0x1405b2300, 10 degrees).
const AIM_MARGIN: f32 = 0.174_532_92;
/// Mode 9's pitch range (DAT_14071aa80, DAT_14071aa84).
const AIM_PITCH: [f32; 2] = [-std::f32::consts::FRAC_PI_6, 1.221_730_5];
/// Manual zoom, units per frame at full input.
pub const MANUAL_ZOOM: f32 = 8.;
/// Spring gains (default camera setting) and their per-unit speed change.
pub const SPRING_GAIN: f32 = 0.07;
pub const SPRING_GAIN_PER_UNIT: f32 = 0.0006;
pub const LOOK_AT_EXTRA_GAIN: f32 = 0.03;
pub const SPRING: f32 = 2.5;
pub const DAMPING: f32 = 0.5;
pub const REST_LENGTH: f32 = 1.;
/// Distance the eye is kept off a camera collision surface.
pub const COLLISION_OFFSET: f32 = 5.;

/// Lock-on look point: the fraction of the way from the player's upper body
/// toward the target's camera anchor (0x140623a28).
pub const LOCK_LOOK_BLEND: f32 = 0.3;
/// Height of the player's head point used for the off-screen test and the
/// far-and-above test (0x1405b22e8, Y down).
pub const HEAD_HEIGHT: f32 = 100.;
/// The look point stays on the player when the head is farther than this from
/// it (0x140623bf8) ...
pub const FAR_LOOK_DISTANCE: f32 = 300.;
/// ... and its direction points down more steeply than this (0x140623a4c).
pub const FAR_LOOK_SLOPE: f32 = 0.5;
/// Radius lost per frame for each tested point below the screen (0x140623b18).
pub const EDGE_ZOOM: f32 = 2.;
/// Yaw bias when the target leaves the left or right edge: 20 degrees
/// (0x1405b22ec / 0x1405b22f0).
pub const EDGE_YAW: f32 = 0.349_065_85;
/// The screen test's layout-unit bounds: x, y (0x14071a478) and depth
/// (near 1, far 4,000,000 as truncated from 0x1405b2bf0 / 0x1405b2bf4).
pub const SCREEN_X: [f32; 2] = [32., 480.];
pub const SCREEN_Y: [f32; 2] = [8., 408.];
pub const SCREEN_DEPTH: [f32; 2] = [1., 4_000_000.];
/// Screen test flags (FUN_140176710).
pub const OFF_TOP: u32 = 1;
pub const OFF_BOTTOM: u32 = 2;
pub const OFF_LEFT: u32 = 4;
pub const OFF_RIGHT: u32 = 8;
pub const OFF_NEAR: u32 = 0x10;
pub const OFF_FAR: u32 = 0x20;

/// First person: how far ahead of the head the look point sits (`0x1405b1da8`
/// as the vector (0, 0, 350)).
pub const FIRST_PERSON_REACH: f32 = 350.;
/// First person: the pitch's limit, 70 degrees (`DAT_140718bf8` / `bfc`).
pub const FIRST_PERSON_PITCH_LIMIT: f32 = 1.221_730_5;
/// Frames Sora takes to fade out on entering first person and back in on
/// leaving it (`DAT_140623bcc`).
pub const FIRST_PERSON_FADE_FRAMES: f32 = 30.;

/// A camera segment hit: the point, the polygon's unit normal facing the
/// segment's start and its surface nibble (5 marks the re-cast surface type).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayHit {
    pub point: Vec3,
    pub normal: Vec3,
    pub surface: u32,
}

/// First hit on the segment `from` -> `to` (see `triangle_hit`, or the COCT
/// query for a map's camera collision).
pub type Cast<'a> = &'a dyn Fn(Vec3, Vec3) -> Option<RayHit>;

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Nearest intersection of a segment with a triangle soup.
pub fn triangle_hit(triangles: &[[Vec3; 3]], from: Vec3, to: Vec3) -> Option<RayHit> {
    let dir = sub(to, from);
    let mut best: Option<(f32, Vec3)> = None;
    for [a, b, c] in triangles {
        let (e1, e2) = (sub(*b, *a), sub(*c, *a));
        let p = cross(dir, e2);
        let det = dot(e1, p);
        if det.abs() < 1e-8 {
            continue;
        }
        let inv = 1. / det;
        let t0 = sub(from, *a);
        let u = dot(t0, p) * inv;
        if !(0. ..=1.).contains(&u) {
            continue;
        }
        let q = cross(t0, e1);
        let v = dot(dir, q) * inv;
        if v < 0. || u + v > 1. {
            continue;
        }
        let t = dot(e2, q) * inv;
        if (0. ..=1.).contains(&t) && best.is_none_or(|(bt, _)| t < bt) {
            best = Some((t, cross(e1, e2)));
        }
    }
    let (t, n) = best?;
    let len = dot(n, n).sqrt();
    let mut n = n.map(|c| c / len);
    if dot(n, dir) > 0. {
        n = n.map(|c| -c);
    }
    Some(RayHit {
        point: [0, 1, 2].map(|k| from[k] + dir[k] * t),
        normal: n,
        surface: 0,
    })
}

/// A dynamic camera-collision sphere: one live kind-18 shape of an actor in
/// game world space (the 0x28-byte record FUN_1403c9c00 builds: the shape's
/// position through the actor or bone matrix, its stored height subtracted
/// from Y, and its radius).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sphere {
    pub centre: Vec3,
    pub radius: f32,
}

/// The executable's sphere list holds at most 0x40 entries (FUN_140167c20).
pub const MAX_SPHERES: usize = 0x40;

fn length(a: Vec3) -> f32 {
    dot(a, a).sqrt()
}

/// FUN_140179200: where the segment `start` -> `end` enters the sphere. The
/// line's closest approach to the centre must be within the radius; when that
/// closest point lies beyond an end of the segment, that end must be inside
/// the sphere. The entry point is the closest point minus the half-chord
/// along the segment.
fn sphere_entry(sphere: Sphere, start: Vec3, end: Vec3) -> Option<Vec3> {
    let mid = [0, 1, 2].map(|i| (start[i] + end[i]) * 0.5);
    let half = sub(end, mid);
    let centre = sub(sphere.centre, mid);
    let length_squared = dot(half, half);
    if length_squared < f32::MIN_POSITIVE {
        return None;
    }
    let along = dot(half, centre);
    let radius_squared = sphere.radius * sphere.radius;
    let miss_squared = dot(centre, centre) - (along * along) / length_squared;
    if radius_squared < miss_squared {
        return None;
    }
    let scaled = half.map(|c| c * along * (1. / length_squared));
    let closest = [0, 1, 2].map(|i| mid[i] + scaled[i]);
    if !(-length_squared <= along && along <= length_squared) {
        let nearer = if along > length_squared { end } else { start };
        let off = sub(sphere.centre, nearer);
        if radius_squared < dot(off, off) {
            return None;
        }
    }
    let chord = ((radius_squared - miss_squared) / length_squared)
        .abs()
        .sqrt();
    Some([0, 1, 2].map(|i| closest[i] - half[i] * chord))
}

/// FUN_140167a50: the segment's entry point into the sphere list. A sphere
/// that contains `start` is skipped, and the executable's loop does not step
/// to the next entry after a skip, so every later iteration meets the same
/// skipped sphere. Each accepted entry point becomes the end of the segment
/// the later spheres are tested against, while the reach it is compared with
/// stays the original length.
pub fn sphere_hit(spheres: &[Sphere], start: Vec3, end: Vec3) -> Option<Vec3> {
    let reach = length(sub(end, start));
    let mut end = end;
    let mut hit = None;
    for sphere in spheres.iter().take(MAX_SPHERES) {
        if length(sub(sphere.centre, start)) <= sphere.radius {
            break;
        }
        if let Some(point) = sphere_entry(*sphere, start, end)
            && length(sub(point, start)) < reach
        {
            hit = Some(point);
            // The scan works on a copy of the segment whose end becomes the
            // entry point, so later spheres only count inside it.
            end = point;
        }
    }
    hit
}

/// [Log] How many camera clips a dynamic sphere has cut since start.
pub static SPHERE_CUTS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// FUN_140164940 with the default push-off: the segment `from` -> `to` is
/// first cut at the dynamic spheres (empty when no actor has any), then cast
/// against the camera collision; on a hit the end moves to the hit point plus
/// the polygon normal times 5. A surface-5 polygon re-casts from `from` to the
/// end's horizontal position at the hit's height (the end offset by the
/// previous target `prev`), and the re-cast point replaces the hit. A sphere
/// cut with no polygon behind it ends exactly on the sphere. Returns the
/// clipped end.
pub fn clip_with(prev: Vec3, from: Vec3, to: Vec3, cast: Cast, spheres: &[Sphere]) -> Option<Vec3> {
    clip_push(prev, from, to, cast, spheres, COLLISION_OFFSET)
}

/// FUN_140164940 with its push-off: `push` for a plain hit (5, or 30 when the
/// last argument is 1, as mode 6 calls it); a surface-5 re-cast always
/// pushes 5.
pub fn clip_push(
    prev: Vec3,
    from: Vec3,
    to: Vec3,
    cast: Cast,
    spheres: &[Sphere],
    push: f32,
) -> Option<Vec3> {
    let cut = sphere_hit(spheres, from, to);
    if cut.is_some() {
        SPHERE_CUTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    let to = cut.unwrap_or(to);
    let Some(hit) = cast(from, to) else {
        return cut;
    };
    let mut end = hit.point;
    let mut push = push;
    if hit.surface == 5 {
        let delta = sub(to, prev);
        let probe = [delta[0] + prev[0], hit.point[1], delta[2] + prev[2]];
        end = cast(from, probe).map_or(probe, |second| second.point);
        push = COLLISION_OFFSET;
    }
    Some([0, 1, 2].map(|k| end[k] + hit.normal[k] * push))
}

/// `clip_with` against the camera collision alone.
pub fn clip(prev: Vec3, from: Vec3, to: Vec3, cast: Cast) -> Option<Vec3> {
    clip_with(prev, from, to, cast, &[])
}

/// Per-frame inputs. Stick axes follow the pad convention: x right, y
/// toward the player (down on the stick); `magnitude` is the stick's
/// analog strength.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CameraInput {
    /// Native mode-2 camera anchor, in Y-down world coordinates.
    pub lock_target: Option<Vec3>,
    /// Native mode 3 (`camera_watch`, FUN_140176310 / FUN_140176380): a
    /// script's watched object's anchor; the lock-on routine runs on it with
    /// the look-at blend 1.0 instead of 0.3. Mode 2 has precedence here [I].
    pub watch_target: Option<Vec3>,
    pub player_position: Vec3,
    /// Player facing as a horizontal direction in world space.
    pub player_forward: Vec3,
    /// The player's horizontal position changed this frame.
    pub moved: bool,
    pub stick: [f32; 2],
    pub magnitude: f32,
    /// Manual rotation (-1..1, positive increases yaw).
    pub turn: f32,
    /// Manual zoom (-1..1, positive moves away).
    pub zoom: f32,
    /// The right stick's analog magnitude (pad +0x2c); any deflection stops
    /// the automatic swing behind the player.
    pub right_stick: f32,
    /// Swing directly behind the player and restore the mode radius.
    pub recenter: bool,
    /// The follow target's zoom lock (FUN_1403babf0: flag 0x8 of its current
    /// action, which obj+0xc names; see `player_class::action::zoom_locked`).
    /// While set, manual zoom is ignored unless `zoom_override` is (mode 6
    /// ignores the override).
    pub zoom_locked: bool,
    /// Pad bit 32 (R2) held: zoom stays allowed through the lock, and the
    /// field camera's automatic swing is paused.
    pub zoom_override: bool,
    /// The player's speed parameter (PRTY run speed in this test room).
    pub speed: f32,
    /// Select was pressed this frame (logical pad bit 22).
    pub select: bool,
    /// R3 was pressed this frame (logical pad bit 17): first person levels
    /// its pitch.
    pub reset_pitch: bool,
    /// The right stick's vertical deflection times its magnitude (pad
    /// `+0x24` x `+0x2c`, up is negative), zero unless a camera up/down bit
    /// (0xc0000) is held.
    pub look: f32,
    /// FUN_1403ba300: the player is in a state that allows first person (a
    /// physics mode with flag bit 7: ground, air; not Quick Run or a glide).
    pub first_person_ok: bool,
    /// Camera mode 9's aim point while it runs (Chicken Little's limit),
    /// in Y-down world coordinates.
    pub aim: Option<Vec3>,
    /// Mode 9 turns to the aim point this frame (a target was locked,
    /// FUN_140178560).
    pub aim_recenter: bool,
    /// The head's height above the player's root (PRTY word 12).
    pub head_lift: f32,
    /// Mode 6's anchor source (FUN_1403b58c0): the follow object's first
    /// live kind-0x11 collision shape's centre, else its target point. `None`
    /// takes the player's position.
    pub hang_point: Option<Vec3>,
    /// Mode 6's follow-object gate is shut (class vt+0x78, FUN_1403a8e90 for
    /// Sora): FUN_140177600 then returns at once and the camera holds.
    pub follow_closed: bool,
}

impl CameraInput {
    /// The test every zoom routine makes (FUN_140165110, FUN_140176c70, ...):
    /// zoom unless the lock is set and the override is not held.
    fn zoom_allowed(&self) -> bool {
        !self.zoom_locked || self.zoom_override
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FollowCamera {
    pub mode: Mode,
    pub yaw: f32,
    pub yaw_target: f32,
    pub radius: f32,
    pub eye: Vec3,
    pub look_at: Vec3,
    eye_target: Vec3,
    eye_target_prev: Vec3,
    look_at_target: Vec3,
    look_at_target_prev: Vec3,
    /// Camera mode 1: the eye sits at Sora's head and looks along his facing.
    pub first_person: bool,
    /// First person's look pitch (+0xc8), positive looks up.
    pub pitch: f32,
    /// Camera mode 9 runs; `aim_yaw` is its heading (+0xc4).
    pub aiming: bool,
    pub aim_yaw: f32,
    /// Mode 5 or 8, started by the room's camera kind.
    pub special: Special,
}

/// The executable's angle wrap into [-pi, pi].
pub fn wrap(a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    if a > 0. {
        (a + PI) % TAU - PI
    } else {
        PI - (PI - a) % TAU
    }
}

/// Moves `from` toward `to` by at most `step` along the shorter arc.
fn approach(from: f32, to: f32, step: f32) -> f32 {
    let d = wrap(to - from);
    wrap(from + d.clamp(-step, step))
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn normalize_or(a: Vec3, fallback: Vec3) -> Vec3 {
    let length = dot(a, a).sqrt();
    if length > 0. && length.is_finite() {
        a.map(|c| c / length)
    } else {
        fallback
    }
}

fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Eases `current` toward `target`: a spring on the distance with damping
/// against the target's own motion (`target_prev` is last frame's target).
pub fn spring(current: Vec3, target: Vec3, target_prev: Vec3, gain: f32) -> Vec3 {
    spring_with(
        current,
        target,
        target_prev,
        gain,
        [SPRING, DAMPING, REST_LENGTH],
    )
}

/// FUN_140165bd0 with explicit constants `[spring, damping, rest length]`
/// (the camera uses 2.5, 0.5, 1; the HUD slot stack 1.2, 0.5, 0.1).
pub fn spring_with(
    current: Vec3,
    target: Vec3,
    target_prev: Vec3,
    gain: f32,
    [spring_k, damping, rest]: [f32; 3],
) -> Vec3 {
    let d = sub(current, target);
    let length = dot(d, d).sqrt();
    if length == 0. {
        return current;
    }
    let v = sub(target_prev, target).map(|c| c * gain);
    let f = dot(d, v);
    let scale = ((f / length) * damping + (rest - length) * spring_k) * gain / length;
    let out = [
        current[0] + d[0] * scale,
        current[1] + d[1] * scale,
        current[2] + d[2] * scale,
    ];
    out.map(|c| if c.is_nan() { 0. } else { c })
}

/// Yaw that places the eye behind a player facing `forward`.
pub fn behind(forward: Vec3) -> f32 {
    (-forward[0]).atan2(-forward[2])
}

impl FollowCamera {
    /// A camera snapped behind the player at the mode radius.
    pub fn new(mode: Mode, input: &CameraInput) -> Self {
        let yaw = behind(input.player_forward);
        let mut camera = Self {
            mode,
            yaw,
            yaw_target: yaw,
            radius: mode.radius,
            eye: [0.; 3],
            look_at: [0.; 3],
            eye_target: [0.; 3],
            eye_target_prev: [0.; 3],
            look_at_target: [0.; 3],
            look_at_target_prev: [0.; 3],
            first_person: false,
            pitch: 0.,
            aiming: false,
            aim_yaw: 0.,
            special: Special::None,
        };
        camera.place_targets(input.player_position, true);
        camera
    }

    /// The second half of FUN_1403aa850 / FUN_1403aaa80: camera kind 1
    /// enters mode 5 (FUN_140175960, the overview off), kind 3 mode 8
    /// (FUN_140177c40, row 3, which `area_row` already gave).
    pub fn enter_area_kind(&mut self, kind: u32) {
        self.special = match kind {
            1 => Special::Hub {
                overview: false,
                fade: 0.,
            },
            3 => Special::Behind,
            _ => Special::None,
        };
    }

    /// Mode 6's entry (FUN_1401774f0, from ACTION_HANG's enter FUN_14040efa0
    /// for the lead player): first person ends (FUN_140164870), the mode
    /// becomes 6 from any other, and the next frame finds the anchor. The
    /// radius and yaw stay as they were.
    pub fn enter_hang(&mut self) {
        self.first_person = false;
        self.special = Special::Hang {
            first: true,
            anchor: self.look_at_target,
        };
    }

    /// ACTION_HANG's leave (FUN_14040ef20): mode 6 ends for the field camera
    /// or, with a lock held, mode 2 (FUN_1401656f0).
    pub fn leave_hang(&mut self) {
        if matches!(self.special, Special::Hang { .. }) {
            self.special = Special::None;
        }
    }

    /// The camera mode number this state stands for, for logs: 1 first
    /// person, 9 the aim view, 5 / 8 / 6 the special modes, else 0. The
    /// lock-on and watch modes (2, 3) come from each tick's input and are not
    /// told apart here.
    pub fn mode_number(&self) -> u8 {
        if self.first_person {
            1
        } else if self.aiming {
            9
        } else {
            match self.special {
                Special::None => 0,
                Special::Hub { .. } => 5,
                Special::Behind => 8,
                Special::Hang { .. } => 6,
            }
        }
    }

    /// Mode 5's cross-fade: the old view's opacity over the new (0..1), from
    /// DAT_140abcc50 = 128 / 24 × the frames left, out of 128.
    pub fn hub_fade(&self) -> f32 {
        match self.special {
            Special::Hub { fade, .. } if fade > 0. => {
                ((128. / HUB_FADE_FRAMES * fade) as i32).clamp(0, 128) as f32 / 128.
            }
            _ => 0.,
        }
    }

    /// Mode 5 (FUN_140175a40): Select (while the player is under control and
    /// no fade runs) toggles the overview. The follow view probes the camera
    /// floor straight under the player (FUN_140171210), moves the look point
    /// toward 150 above it by min(d, 200) / 200 of the way, and puts the eye
    /// at a fixed offset. Everything is snapped (FUN_140164d70): no spring,
    /// no collision (FUN_140165700 has no mode-5 case), no frame scaling.
    fn tick_hub(&mut self, input: &CameraInput, cast: Cast) {
        let Special::Hub {
            mut overview,
            mut fade,
        } = self.special
        else {
            return;
        };
        // FUN_1401635a0: the fade's frames run down.
        fade = (fade - 1.).max(0.);
        if input.first_person_ok && input.select && fade <= 0. {
            overview = !overview;
            fade = HUB_FADE_FRAMES;
        }
        let (look, eye, fov) = if overview {
            (HUB_OVERVIEW[0], HUB_OVERVIEW[1], HUB_OVERVIEW_FOV)
        } else {
            let p = input.player_position;
            let from = [p[0], p[1] - HUB_PROBE[0], p[2]];
            let to = [p[0], p[1] + HUB_PROBE[1], p[2]];
            let ground = cast(from, to).map_or(p, |h| h.point);
            let target = [ground[0], ground[1] - HUB_LOOK_HEIGHT, ground[2]];
            let d = sub(target, self.look_at);
            let k = dot(d, d).sqrt().clamp(0., HUB_LOOK_REACH) / HUB_LOOK_REACH;
            let look = [0, 1, 2].map(|i| self.look_at[i] + d[i] * k);
            let eye = [0, 1, 2].map(|i| look[i] + HUB_EYE[i]);
            (look, eye, HUB_FOV)
        };
        self.mode.fov = fov;
        self.look_at = look;
        self.look_at_target = look;
        self.look_at_target_prev = look;
        self.eye = eye;
        self.eye_target = eye;
        self.eye_target_prev = eye;
        self.special = Special::Hub { overview, fade };
    }

    /// Mode 8 (FUN_140177c90): while the player is under control, R3 resets
    /// the radius (FUN_140165090) or the zoom runs without mode 0's zoom-lock
    /// test (FUN_1401654d0), and the yaw is set straight behind the facing.
    /// The look target is 170 above the player; the eye target is placed and
    /// clipped as mode 0's (FUN_140164520, FUN_140164910), then the common
    /// spring and mode 0's collision (FUN_140165700). No manual turn, swing,
    /// radius return or first person.
    fn tick_behind(&mut self, input: &CameraInput, gain: f32, cast: Cast, spheres: &[Sphere]) {
        let mode = self.mode;
        if input.first_person_ok {
            if input.recenter {
                self.radius = mode.radius;
            } else if input.zoom > 0. {
                self.radius = (self.radius + input.zoom * MANUAL_ZOOM).min(mode.radius_max);
            } else if input.zoom < 0. {
                self.radius = (self.radius + input.zoom * MANUAL_ZOOM).max(mode.radius_min);
            }
            self.yaw = behind(input.player_forward);
            self.yaw_target = self.yaw;
        }
        let p = input.player_position;
        self.look_at_target = [p[0], p[1] - LOOK_AT_HEIGHT, p[2]];
        self.place_eye_target(self.look_at_target);
        if let Some(end) = clip_with(
            self.eye_target_prev,
            self.look_at_target,
            self.eye_target,
            cast,
            spheres,
        ) {
            self.eye_target = end;
        }
        self.spring_to_targets(gain);
        if let Some(eye) = clip_with(self.eye_target_prev, self.look_at, self.eye, cast, spheres) {
            self.eye = eye;
            self.eye_target = eye;
        }
    }

    /// Mode 6 (FUN_140177600). The first frame casts the camera ray from the
    /// player to the hang point (FUN_1403b58c0) and keeps the hit, or the
    /// point, as the anchor; the yaw target goes behind the facing, and the
    /// targets stay as they were. After that: R3 puts the yaw target behind,
    /// the radius back to the row's and the eye on its target; otherwise the
    /// right stick turns (3 degrees a frame at full tilt, the yaw target
    /// with it). The zoom runs unless the zoom lock holds (no R2 override
    /// here). The eye target is placed from the anchor (FUN_1401772c0) and
    /// clipped with the 30 push-off; on a hit the frame's radius and yaw
    /// target go back and it is placed and clipped once more. Then the common
    /// spring and mode 0's collision (FUN_140165700). The update first asks
    /// the follow object's gate (class vt+0x78, FUN_1403a8e90 for Sora) and
    /// does nothing while it is shut ([`CameraInput::follow_closed`]).
    fn tick_hang(&mut self, input: &CameraInput, gain: f32, cast: Cast, spheres: &[Sphere]) {
        if input.follow_closed {
            return;
        }
        let Special::Hang { first, anchor } = self.special else {
            return;
        };
        if first {
            let point = input.hang_point.unwrap_or(input.player_position);
            let anchor = cast(input.player_position, point).map_or(point, |h| h.point);
            self.yaw_target = behind(input.player_forward);
            self.special = Special::Hang {
                first: false,
                anchor,
            };
        } else {
            let (radius, yaw_target) = (self.radius, self.yaw_target);
            let mode = self.mode;
            if input.recenter {
                self.yaw_target = behind(input.player_forward);
                self.radius = mode.radius;
                self.eye = self.eye_target;
            } else if input.turn != 0. {
                self.yaw = wrap(self.yaw + MANUAL_TURN * input.turn);
                self.yaw_target = self.yaw;
            }
            // FUN_1401654d0 behind FUN_1403babf0 alone.
            if !input.zoom_locked {
                if input.zoom < 0. {
                    self.radius = (self.radius + input.zoom * MANUAL_ZOOM).max(mode.radius_min);
                } else if input.zoom > 0. {
                    self.radius = (self.radius + input.zoom * MANUAL_ZOOM).min(mode.radius_max);
                }
            }
            self.place_hang_eye(anchor);
            let clip = |c: &Self| {
                clip_push(
                    c.eye_target_prev,
                    c.look_at_target,
                    c.eye_target,
                    cast,
                    spheres,
                    HANG_PUSH,
                )
            };
            if let Some(end) = clip(self) {
                self.eye_target = end;
                self.radius = radius;
                self.yaw_target = yaw_target;
                self.place_hang_eye(anchor);
                if let Some(end) = clip(self) {
                    self.eye_target = end;
                }
            }
        }
        self.spring_to_targets(gain);
        if let Some(eye) = clip_with(self.eye_target_prev, self.look_at, self.eye, cast, spheres) {
            self.eye = eye;
            self.eye_target = eye;
        }
    }

    /// FUN_1401772c0: the look target is the anchor; the yaw eases toward its
    /// target by 10 degrees a frame (DAT_14071a594); the eye target is the
    /// radius back along the yaw, 220 below the anchor less the radius curve.
    fn place_hang_eye(&mut self, anchor: Vec3) {
        self.look_at_target = anchor;
        let d = self.radius - self.mode.radius_min;
        self.yaw = approach(self.yaw, self.yaw_target, YAW_EASE);
        let (s, c) = self.yaw.sin_cos();
        self.eye_target = [
            anchor[0] + self.radius * s,
            anchor[1] + HANG_EYE_DROP - d * d * self.mode.up_curve,
            anchor[2] + self.radius * c,
        ];
    }

    /// Vertical field of view for a 640x480 screen at the mode's horizontal
    /// field of view.
    pub fn vertical_fov(&self) -> f32 {
        let focal = 320. / (self.mode.fov * 0.5).tan();
        2. * (240. / focal).atan()
    }

    fn place_targets(&mut self, player: Vec3, snap: bool) {
        self.look_at_target = [player[0], player[1] - LOOK_AT_HEIGHT, player[2]];
        self.yaw = if snap {
            self.yaw_target
        } else {
            approach(self.yaw, self.yaw_target, YAW_EASE)
        };
        self.place_eye_target(self.look_at_target);
        if snap {
            self.eye = self.eye_target;
            self.look_at = self.look_at_target;
            self.eye_target_prev = self.eye_target;
            self.look_at_target_prev = self.look_at_target;
        }
    }

    /// FUN_140164520's eye target: the radius back along the yaw from the
    /// anchor, 150 below it less the radius curve.
    fn place_eye_target(&mut self, at: Vec3) {
        let d = self.radius - self.mode.radius_min;
        let (s, c) = self.yaw.sin_cos();
        self.eye_target = [
            at[0] + self.radius * s,
            at[1] + EYE_DROP - d * d * self.mode.up_curve,
            at[2] + self.radius * c,
        ];
    }

    /// A world point on the 512x416 layout screen and its clip-space depth, from the
    /// camera as last applied (eye, look-at, field of view): the view and
    /// projection matrices (FUN_14019cfc0 / FUN_14019ce40) then FUN_140166a20,
    /// which divides X and Y by depth and re-centres them. The focal scales
    /// follow the 640x480 virtual screen: 0.8 wide, 0.8667 high.
    pub fn project(&self, point: Vec3) -> Vec3 {
        let forward = normalize_or(sub(self.look_at, self.eye), [0., 0., 1.]);
        let down = normalize_or(
            sub([0., 1., 0.], forward.map(|c| c * forward[1])),
            [0., 1., 0.],
        );
        let right = cross(down, forward);
        let offset = sub(point, self.eye);
        let (x, y, z) = (dot(offset, right), dot(offset, down), dot(offset, forward));
        let focal = 320. / (self.mode.fov * 0.5).tan();
        let (x, y) = if z != 0. {
            (x * (1. / z), y * (1. / z))
        } else {
            (x, y)
        };
        // The depth FUN_140166a20 returns is the clip-space Z, which it never
        // divides by W: (f + n) / (f - n) * z - 2 f n / (f - n) with the
        // projection's near 1 and far 4,000,000 (FUN_14019c820).
        let (near, far) = (SCREEN_DEPTH[0], SCREEN_DEPTH[1]);
        let depth = (far + near) / (far - near) * z - 2. * far * near / (far - near);
        [
            x * focal * 0.8 + 256.,
            y * focal * 0.866_666_7 + 208.,
            depth,
        ]
    }

    /// FUN_140176710: which screen edges a world point is beyond.
    pub fn screen_flags(&self, point: Vec3) -> u32 {
        let [x, y, z] = self.project(point);
        let mut flags = 0;
        if x < SCREEN_X[0] {
            flags |= OFF_LEFT;
        }
        if SCREEN_X[1] < x {
            flags |= OFF_RIGHT;
        }
        if y < SCREEN_Y[0] {
            flags |= OFF_TOP;
        }
        if SCREEN_Y[1] < y {
            flags |= OFF_BOTTOM;
        }
        if z < SCREEN_DEPTH[0] {
            flags |= OFF_NEAR;
        }
        if SCREEN_DEPTH[1] < z {
            flags |= OFF_FAR;
        }
        flags
    }

    /// FUN_140164290: the radius moves toward the mode's lock radius by one
    /// frame's step, within the radius limits.
    fn return_to_lock_radius(&mut self) {
        let mode = self.mode;
        if (self.radius - mode.lock_radius).abs() >= 1. {
            if self.radius <= mode.lock_radius {
                self.radius += 1.;
                if self.radius >= mode.radius_max {
                    self.radius = mode.radius_max;
                }
            } else {
                self.radius -= 1.;
                if self.radius <= mode.radius_min {
                    self.radius = mode.radius_min;
                }
            }
        }
    }

    /// FUN_140166430 / FUN_140166450: clamp to the mode's radius limits.
    fn clamp_radius(&mut self) {
        if self.radius <= self.mode.radius_min {
            self.radius = self.mode.radius_min;
        }
        if self.mode.radius_max <= self.radius {
            self.radius = self.mode.radius_max;
        }
    }

    /// One frame. `cast` returns the first camera-collision hit on a segment
    /// (see `triangle_hit`).
    pub fn tick(&mut self, input: &CameraInput, cast: Cast) {
        self.tick_with(input, cast, &[]);
    }

    /// `tick` with the dynamic camera-collision spheres of this frame.
    pub fn tick_with(&mut self, input: &CameraInput, cast: Cast, spheres: &[Sphere]) {
        self.look_at_target_prev = self.look_at_target;
        self.eye_target_prev = self.eye_target;
        let speed_offset = input.speed - SPEED_REFERENCE;
        // At 60 Hz the gain is halved; the look-at point adds its extra gain
        // afterwards.
        let gain = (SPRING_GAIN + speed_offset * SPRING_GAIN_PER_UNIT) * 0.5;
        match input.aim {
            Some(aim) => {
                // FUN_140178760: the other modes end (FUN_140164870), the
                // view turns to the aim point (FUN_1401784a0).
                if !self.aiming {
                    self.first_person = false;
                    // Mode 9 replaces 5 or 8; its exit goes to mode 0.
                    self.special = Special::None;
                    self.aiming = true;
                    self.point_at(input.player_position, aim);
                }
                self.tick_aim(input, aim);
                return;
            }
            // FUN_1401787e0 -> FUN_1401656f0: back to the field camera [I:
            // as first person leaves it].
            None if self.aiming => {
                self.aiming = false;
                self.yaw_target = behind(input.player_forward);
                self.yaw = self.yaw_target;
                self.place_targets(input.player_position, false);
            }
            None => {}
        }
        match self.special {
            // Lock-on (FUN_140176910, mode 2) and a watch (FUN_140176310, mode
            // 3) end mode 5; their exits go to mode 0 (FUN_1401656f0), and
            // only the next player in the room brings mode 5 back.
            Special::Hub { .. } if input.lock_target.is_some() || input.watch_target.is_some() => {
                self.special = Special::None;
                self.mode = ROWS[0];
            }
            Special::Hub { .. } => {
                self.tick_hub(input, cast);
                return;
            }
            // Lock-on keeps mode 8 (only the lock flag changes); a watch
            // replaces it.
            Special::Behind if input.watch_target.is_some() => self.special = Special::None,
            Special::Behind => {
                self.tick_behind(input, gain, cast, spheres);
                return;
            }
            // Lock-on keeps mode 6 too (FUN_140176910 spares 6 and 8); a
            // watch (FUN_140176310) replaces it.
            Special::Hang { .. } if input.watch_target.is_some() => self.special = Special::None,
            Special::Hang { .. } => {
                self.tick_hang(input, gain, cast, spheres);
                return;
            }
            Special::None => {}
        }
        if self.first_person {
            if input.lock_target.is_none() && input.watch_target.is_none() {
                self.tick_first_person(input, gain, cast);
                return;
            }
            // FUN_140164870: another camera mode drops first person.
            self.first_person = false;
        }
        let lock = input
            .lock_target
            .map(|a| (a, LOCK_LOOK_BLEND))
            .or(input.watch_target.map(|a| (a, 1.)));
        if let Some((anchor, blend)) = lock {
            self.tick_lock(input, anchor, blend, cast, spheres);
            let feet_up = [
                input.player_position[0],
                input.player_position[1] - LOOK_AT_HEIGHT,
                input.player_position[2],
            ];
            self.spring_to_targets(gain);
            // FUN_140176e40: mode 2 clips only the eye, from the player's
            // upper body, and does not feed the clip back to the target.
            if let Some(eye) = clip_with(self.eye_target_prev, feet_up, self.eye, cast, spheres) {
                self.eye = eye;
            }
            return;
        }
        let mode = self.mode;
        // FUN_140165110: Select, while the player can look around, enters mode
        // 1 and skips the follow and manual turns for this frame; the first
        // person update starts on the next.
        let entering = input.select && input.first_person_ok;
        let masked = CameraInput {
            turn: 0.,
            zoom: 0.,
            recenter: false,
            moved: false,
            ..*input
        };
        let input = if entering { &masked } else { input };
        let mut snap = false;
        // FUN_140165110 tests the recenter press (pad bit 17) first; the
        // manual turn is its else branch.
        if input.recenter {
            self.radius = mode.radius;
            self.yaw_target = behind(input.player_forward);
            self.eye = self.eye_target;
            snap = input.magnitude != 0.;
        } else if input.turn != 0. {
            self.yaw = wrap(self.yaw + input.turn * MANUAL_TURN);
            self.yaw_target = self.yaw;
        }
        let zoom = if input.zoom_allowed() { input.zoom } else { 0. };
        if zoom > 0. {
            self.radius = (self.radius + zoom * MANUAL_ZOOM).min(mode.radius_max);
        } else if zoom < 0. {
            self.radius = (self.radius + zoom * MANUAL_ZOOM).max(mode.radius_min);
        }
        if !snap
            && input.moved
            && input.magnitude != 0.
            // The follow branch also needs the right stick idle (pad +0x2c,
            // the magnitude behind both turn and zoom), whether or not the
            // zoom lock discards the zoom.
            && input.right_stick == 0.
            // cam+0x42 (FUN_140178ae0): pad bit 32 (R2) xor a config bit turns
            // the swing off. The shipped setting must be the one that lets it
            // run without R2 held, so holding R2 pauses it.
            && !input.zoom_override
            && input.turn == 0.
            && input.zoom == 0.
            && input.stick[1] < FOLLOW_STICK_LIMIT
        {
            let step = 2.
                * (input.stick[0].abs() + 1.)
                * (input.stick[1].abs() + 1.)
                * input.magnitude
                * (speed_offset * FOLLOW_SPEED_PER_UNIT + FOLLOW_SPEED);
            self.yaw = approach(self.yaw, behind(input.player_forward), step);
            self.yaw_target = self.yaw;
            if (self.radius - mode.radius).abs() >= 1. {
                self.radius = if self.radius <= mode.radius {
                    (self.radius + RADIUS_RETURN).min(mode.radius_max)
                } else {
                    (self.radius - RADIUS_RETURN).max(mode.radius_min)
                };
            }
        }
        self.place_targets(input.player_position, snap);
        if let Some(end) = clip_with(
            self.eye_target_prev,
            self.look_at_target,
            self.eye_target,
            cast,
            spheres,
        ) {
            self.eye_target = end;
        }
        self.spring_to_targets(gain);
        if let Some(eye) = clip_with(self.eye_target_prev, self.look_at, self.eye, cast, spheres) {
            self.eye = eye;
            self.eye_target = eye;
        }
        if entering {
            self.first_person = true;
            self.pitch = 0.;
        }
    }

    /// Mode 1 (FUN_140165e30): the eye target is the head, the look target 350
    /// units ahead of it along the player's facing, tilted by the pitch; the
    /// right stick tilts it (clamped to 70 degrees) and R3 levels it. Select,
    /// or a state that no longer allows it, leaves: the yaw snaps behind the
    /// player and the field camera's targets return (FUN_140164520), eased by
    /// the spring.
    fn tick_first_person(&mut self, input: &CameraInput, gain: f32, cast: Cast) {
        if !input.first_person_ok || input.select {
            self.first_person = false;
            self.yaw_target = behind(input.player_forward);
            self.yaw = self.yaw_target;
            self.place_targets(input.player_position, false);
            self.spring_to_targets(gain);
            if let Some(eye) = clip(self.eye_target_prev, self.look_at, self.eye, cast) {
                self.eye = eye;
                self.eye_target = eye;
            }
            return;
        }
        use std::f32::consts::PI;
        if input.reset_pitch {
            self.pitch = 0.;
        }
        let player = input.player_position;
        let head = [player[0], player[1] - input.head_lift, player[2]];
        self.eye_target = head;
        // The yaw base is the player's facing: behind him, turned half way
        // round (+0xc4 = +0x5c + pi).
        self.yaw = behind(input.player_forward);
        self.yaw_target = self.yaw;
        let facing = self.yaw + PI;
        self.pitch = wrap(self.pitch - input.look * MANUAL_TURN);
        self.pitch = self
            .pitch
            .clamp(-FIRST_PERSON_PITCH_LIMIT, FIRST_PERSON_PITCH_LIMIT);
        // (0, 0, 350) turned by the pitch about X then the facing about Y.
        let (sp, cp) = self.pitch.sin_cos();
        let (sf, cf) = facing.sin_cos();
        let ahead = [
            FIRST_PERSON_REACH * cp * sf,
            -FIRST_PERSON_REACH * sp,
            FIRST_PERSON_REACH * cp * cf,
        ];
        self.look_at_target = [0, 1, 2].map(|k| head[k] + ahead[k]);
        self.spring_to_targets(gain);
        // FUN_140165700 case 1: the look point stops at the first surface on
        // the segment from it to the eye.
        if let Some(hit) = cast(self.look_at, self.eye) {
            self.look_at = hit.point;
        }
    }

    /// FUN_1401784a0: heading and pitch from the eye's place (the player
    /// raised by [`AIM_LIFT`]) to the aim point.
    fn point_at(&mut self, player: Vec3, aim: Vec3) {
        let v = sub(aim, player);
        self.aim_yaw = v[0].atan2(v[2]);
        self.pitch = -(v[1] + AIM_LIFT).atan2(v[0].hypot(v[2]));
    }

    /// Mode 9 (FUN_140178810): the eye is the player raised by
    /// [`AIM_LIFT`]; R3 turns the view to the aim point, else the right
    /// stick's left / right bits turn the heading 3 degrees a frame and its
    /// up / down bits tilt the pitch; FUN_140178580 keeps the aim point
    /// within the view less 10 degrees and the pitch within -30..70 degrees;
    /// the look point is (0, 0, 100) turned by the pitch and the heading.
    /// The eye and look point are set, not eased. [I] The pad bits map to
    /// the field camera's turn and first person's look the way they do
    /// with the inversion options off; the view's collision is not run.
    fn tick_aim(&mut self, input: &CameraInput, aim: Vec3) {
        use std::f32::consts::PI;
        let player = input.player_position;
        let eye = [player[0], player[1] - AIM_LIFT, player[2]];
        if input.reset_pitch || input.aim_recenter {
            self.point_at(player, aim);
        } else {
            if input.turn > 0. {
                self.aim_yaw = wrap(self.aim_yaw + MANUAL_TURN);
            } else if input.turn < 0. {
                self.aim_yaw = wrap(self.aim_yaw - MANUAL_TURN);
            }
            self.pitch = wrap(self.pitch - input.look * MANUAL_TURN);
        }
        self.yaw = wrap(self.aim_yaw - PI);
        self.yaw_target = self.yaw;
        // FUN_140178580 with the projection's horizontal and vertical
        // angles (FUN_14019ce90).
        let v = sub(aim, player);
        let toward = v[0].atan2(v[2]);
        let w = self.mode.fov * 0.5 - AIM_MARGIN;
        let d = wrap(self.aim_yaw - toward);
        if d < -w {
            self.aim_yaw = wrap(toward - w);
        } else if w < d {
            self.aim_yaw = wrap(toward + w);
        }
        let rise = -(v[1] + AIM_LIFT).atan2(v[0].hypot(v[2]));
        let w = self.vertical_fov() * 0.5 - AIM_MARGIN;
        let d = wrap(self.pitch - rise);
        if d < -w {
            self.pitch = wrap(rise - w);
        } else if w < d {
            self.pitch = wrap(rise + w);
        }
        self.pitch = self.pitch.clamp(AIM_PITCH[0], AIM_PITCH[1]);
        let (sp, cp) = self.pitch.sin_cos();
        let (sf, cf) = self.aim_yaw.sin_cos();
        let ahead = [AIM_REACH * cp * sf, -AIM_REACH * sp, AIM_REACH * cp * cf];
        let look = [0, 1, 2].map(|k| eye[k] + ahead[k]);
        self.eye_target = eye;
        self.eye = eye;
        self.look_at_target = look;
        self.look_at = look;
    }

    /// FUN_140165700: the current look-at and eye ease toward their targets.
    fn spring_to_targets(&mut self, gain: f32) {
        self.look_at = spring(
            self.look_at,
            self.look_at_target,
            self.look_at_target_prev,
            gain + LOOK_AT_EXTRA_GAIN,
        );
        self.eye = spring(self.eye, self.eye_target, self.eye_target_prev, gain);
    }

    /// Mode 2 (FUN_140176c70): the look point blends toward the locked
    /// target's camera anchor, the radius and yaw react to the target and the
    /// player leaving the screen, and the eye target stays on the player.
    fn tick_lock(
        &mut self,
        input: &CameraInput,
        anchor: Vec3,
        blend: f32,
        cast: Cast,
        spheres: &[Sphere],
    ) {
        let player = input.player_position;
        let feet_up = [player[0], player[1] - LOOK_AT_HEIGHT, player[2]];
        // FUN_140176ec0 with k = 0.3 (mode 2) or 1.0 (mode 3).
        let old_look_target = self.look_at_target;
        let toward = sub(anchor, feet_up).map(|c| blend * c);
        let look = [0, 1, 2].map(|i| toward[i] + feet_up[i]);
        let head = [player[0], player[1] - HEAD_HEIGHT, player[2]];
        let target_flags = self.screen_flags(anchor);
        let head_flags = self.screen_flags(head);
        let target_low = target_flags & (OFF_TOP | OFF_BOTTOM) == OFF_BOTTOM;
        let head_low = head_flags & (OFF_TOP | OFF_BOTTOM) == OFF_BOTTOM;
        if target_low {
            self.radius -= EDGE_ZOOM;
        }
        if head_low {
            self.radius -= EDGE_ZOOM;
        }
        self.clamp_radius();
        let to_head = sub(head, look);
        let distance = dot(to_head, to_head).sqrt();
        let slope = if distance != 0. {
            to_head[1] * (1. / distance)
        } else {
            to_head[1]
        };
        // The bearing from the old look target to the player (FUN_140176a70).
        let bearing = (player[0] - old_look_target[0]).atan2(player[2] - old_look_target[2]);
        if distance > FAR_LOOK_DISTANCE && slope > FAR_LOOK_SLOPE {
            self.look_at_target = feet_up;
        } else {
            if !target_low && !head_low {
                self.return_to_lock_radius();
            }
            self.look_at_target = look;
            let flags = if target_flags != 0 {
                target_flags
            } else {
                head_flags
            };
            if flags != 0 {
                let edge = if flags & OFF_LEFT != 0 {
                    EDGE_YAW
                } else if flags & OFF_RIGHT != 0 {
                    -EDGE_YAW
                } else {
                    0.
                };
                self.yaw_target = wrap(edge + bearing);
            }
        }
        if input.turn != 0. {
            self.yaw = wrap(self.yaw + MANUAL_TURN * input.turn);
            self.yaw_target = self.yaw;
        }
        // FUN_140176bc0: zoom with the right stick, one step per frame,
        // unless the follow target's zoom lock holds it.
        let zoom = if input.zoom_allowed() { input.zoom } else { 0. };
        if zoom < 0. {
            self.radius += zoom * MANUAL_ZOOM;
            if self.radius <= self.mode.radius_min {
                self.radius = self.mode.radius_min;
            }
        } else if zoom > 0. {
            self.radius += zoom * MANUAL_ZOOM;
            if self.mode.radius_max <= self.radius {
                self.radius = self.mode.radius_max;
            }
        }
        if input.recenter {
            self.yaw_target = bearing;
            self.radius = self.mode.lock_radius;
        }
        // FUN_140164520 with the player's upper body as the anchor, then the
        // eye-target collision from that point (FUN_140164910).
        let look_target = self.look_at_target;
        self.yaw = approach(self.yaw, self.yaw_target, YAW_EASE);
        self.place_eye_target(feet_up);
        if let Some(end) = clip_with(
            self.eye_target_prev,
            feet_up,
            self.eye_target,
            cast,
            spheres,
        ) {
            self.eye_target = end;
        }
        self.look_at_target = look_target;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(position: Vec3, forward: Vec3) -> CameraInput {
        CameraInput {
            player_position: position,
            player_forward: forward,
            speed: 8.,
            ..Default::default()
        }
    }

    fn locked(position: Vec3, forward: Vec3, anchor: Vec3) -> (FollowCamera, CameraInput) {
        let mut step = input(position, forward);
        let camera = FollowCamera::new(OUTDOOR, &step);
        step.lock_target = Some(anchor);
        (camera, step)
    }

    #[test]
    fn lock_looks_between_actors_but_keeps_the_eye_on_the_player_anchor() {
        let (mut camera, step) = locked([0.; 3], [0., 0., 1.], [100., -50., 200.]);
        camera.tick(&step, &|_, _| None);
        // On screen: the radius returns toward the lock radius one unit a frame.
        assert_eq!(camera.radius, 419.);
        for (got, want) in camera.look_at_target.into_iter().zip([30., -134., 60.]) {
            assert!((got - want).abs() < 1e-3);
        }
        assert!(camera.eye_target[0].abs() < 0.001);
        assert!((camera.eye_target[2] + 419.).abs() < 0.001);
        for _ in 0..60 {
            camera.tick(&step, &|_, _| None);
        }
        assert_eq!(camera.radius, 380.);
    }

    #[test]
    fn a_distant_target_far_above_the_player_keeps_the_player_look_anchor() {
        // Head to look point farther than 300 and pointing down: the target is
        // high above, so the look point stays on the player's upper body.
        let (mut camera, step) = locked([0.; 3], [0., 0., 1.], [0., -1500., 100.]);
        camera.tick(&step, &|_, _| None);
        assert_eq!(camera.look_at_target, [0., -170., 0.]);
        // A target far below does not trigger the rule.
        let (mut camera, step) = locked([0.; 3], [0., 0., 1.], [0., 600., 100.]);
        camera.tick(&step, &|_, _| None);
        assert_ne!(camera.look_at_target, [0., -170., 0.]);
    }

    fn first_person_input(forward: Vec3) -> CameraInput {
        CameraInput {
            first_person_ok: true,
            head_lift: 150.,
            ..input([10., 0., 20.], forward)
        }
    }

    #[test]
    fn the_hub_camera_rides_the_floor_and_select_shows_the_overview() {
        let step = CameraInput {
            first_person_ok: true,
            ..input([0., 0., 0.], [0., 0., 1.])
        };
        let mut camera = FollowCamera::new(ROWS[0], &step);
        camera.enter_area_kind(1);
        // A floor 50 below the player: the look point heads for 100 above
        // the player, min(d, 200) / 200 of the way.
        let floor = |a: Vec3, b: Vec3| {
            (a[1] < 50. && b[1] > 50.).then_some(RayHit {
                point: [a[0], 50., a[2]],
                normal: [0., -1., 0.],
                surface: 0,
            })
        };
        camera.look_at = [0., -100., 0.];
        camera.tick(&step, &floor);
        assert_eq!(camera.look_at, [0., -100., 0.]);
        assert_eq!(camera.eye, [600., -600., 0.]);
        assert_eq!(camera.mode.fov, HUB_FOV);
        camera.look_at = [0., 0., 0.];
        camera.tick(&step, &floor);
        // d = 100: half the way.
        assert_eq!(camera.look_at, [0., -50., 0.]);
        // Select: the overview, then 24 frames before Select works again.
        let select = CameraInput {
            select: true,
            ..step
        };
        camera.tick(&select, &floor);
        assert_eq!(
            (camera.look_at, camera.eye),
            (HUB_OVERVIEW[0], HUB_OVERVIEW[1])
        );
        assert_eq!(camera.mode.fov, HUB_OVERVIEW_FOV);
        assert_eq!(camera.hub_fade(), 1.);
        camera.tick(&select, &floor);
        assert_eq!(camera.look_at, HUB_OVERVIEW[0]);
        for _ in 0..22 {
            camera.tick(&step, &floor);
        }
        camera.tick(&select, &floor);
        assert_eq!(camera.mode.fov, HUB_FOV);
        // Lock-on ends mode 5 for the room.
        let lock = CameraInput {
            lock_target: Some([0., 0., 300.]),
            ..step
        };
        camera.tick(&lock, &floor);
        assert_eq!(camera.special, Special::None);
        assert_eq!(camera.mode, ROWS[0]);
    }

    #[test]
    fn the_race_camera_stays_behind_and_keeps_its_mode_on_lock_on() {
        assert_eq!(area_row(3, false), Some(ROWS[3]));
        let mut step = CameraInput {
            first_person_ok: true,
            ..input([0., 0., 0.], [1., 0., 0.])
        };
        let mut camera = FollowCamera::new(ROWS[3], &step);
        camera.enter_area_kind(3);
        // The facing turns: the yaw follows at once, with no ease.
        step.player_forward = [0., 0., 1.];
        step.turn = 1.;
        step.lock_target = Some([0., 0., 500.]);
        step.zoom_locked = true;
        step.zoom = 1.;
        camera.tick(&step, &|_, _| None);
        assert_eq!(camera.special, Special::Behind);
        assert_eq!(camera.yaw, behind([0., 0., 1.]));
        // The zoom ignores the lock: 600 + 8.
        assert_eq!(camera.radius, 608.);
        assert_eq!(camera.look_at_target, [0., -170., 0.]);
        // R3 resets the radius.
        step.recenter = true;
        camera.tick(&step, &|_, _| None);
        assert_eq!(camera.radius, 600.);
    }

    #[test]
    fn select_enters_first_person_only_where_the_player_may_look_around() {
        let mut step = first_person_input([0., 0., 1.]);
        let mut camera = FollowCamera::new(OUTDOOR, &step);
        step.select = true;
        step.first_person_ok = false;
        camera.tick(&step, &|_, _| None);
        assert!(!camera.first_person);
        step.first_person_ok = true;
        camera.tick(&step, &|_, _| None);
        assert!(camera.first_person);
        assert_eq!(camera.pitch, 0.);
    }

    #[test]
    fn mode_nine_looks_from_above_the_player_and_keeps_the_aim_in_view() {
        let mut step = input([0.; 3], [0., 0., 1.]);
        let mut camera = FollowCamera::new(OUTDOOR, &step);
        // An aim point 300 ahead at the eye's height: straight ahead.
        step.aim = Some([0., -AIM_LIFT, 300.]);
        camera.tick(&step, &|_, _| None);
        assert!(camera.aiming);
        assert_eq!(camera.eye, [0., -AIM_LIFT, 0.]);
        assert!(camera.aim_yaw.abs() < 1e-6 && camera.pitch.abs() < 1e-6);
        assert!((camera.look_at[2] - AIM_REACH).abs() < 1e-3);
        // Turning right stops where the aim point is 10 degrees inside the
        // view's half width.
        step.turn = 1.;
        for _ in 0..200 {
            camera.tick(&step, &|_, _| None);
        }
        let edge = OUTDOOR.fov * 0.5 - AIM_MARGIN;
        assert!((camera.aim_yaw - edge).abs() < 1e-4, "{}", camera.aim_yaw);
        // R3 turns back to the aim point.
        step.turn = 0.;
        step.reset_pitch = true;
        camera.tick(&step, &|_, _| None);
        assert!(camera.aim_yaw.abs() < 1e-6);
        // Without an aim point the field camera returns behind the player.
        step.aim = None;
        step.reset_pitch = false;
        camera.tick(&step, &|_, _| None);
        assert!(!camera.aiming);
    }

    #[test]
    fn first_person_puts_the_eye_target_at_the_head_and_looks_along_the_facing() {
        let mut step = first_person_input([0., 0., 1.]);
        let mut camera = FollowCamera::new(OUTDOOR, &step);
        step.select = true;
        camera.tick(&step, &|_, _| None);
        step.select = false;
        for _ in 0..400 {
            camera.tick(&step, &|_, _| None);
        }
        // The eye settles at the head (the spring rests one unit from its
        // target), the look point 350 ahead of it.
        assert!(camera.first_person);
        for (got, want) in camera.eye.into_iter().zip([10., -150., 20.]) {
            assert!((got - want).abs() < 1.5, "{:?}", camera.eye);
        }
        // The player faces +Z in the camera's space, so the look point is
        // 350 further along it.
        for (got, want) in camera.look_at.into_iter().zip([10., -150., 370.]) {
            assert!((got - want).abs() < 1.5, "{:?}", camera.look_at);
        }
    }

    #[test]
    fn first_person_pitch_follows_the_stick_and_stops_at_seventy_degrees() {
        let mut step = first_person_input([1., 0., 0.]);
        let mut camera = FollowCamera::new(OUTDOOR, &step);
        step.select = true;
        camera.tick(&step, &|_, _| None);
        step.select = false;
        // Stick up (negative) tilts up: positive pitch, the look target rises
        // (negative Y).
        step.look = -1.;
        camera.tick(&step, &|_, _| None);
        assert!((camera.pitch - MANUAL_TURN).abs() < 1e-6);
        assert!(camera.look_at_target[1] < -150.);
        for _ in 0..100 {
            camera.tick(&step, &|_, _| None);
        }
        assert!((camera.pitch - FIRST_PERSON_PITCH_LIMIT).abs() < 1e-6);
        // R3 levels it again.
        step.look = 0.;
        step.reset_pitch = true;
        camera.tick(&step, &|_, _| None);
        assert_eq!(camera.pitch, 0.);
        assert!((camera.look_at_target[1] + 150.).abs() < 1e-3);
    }

    #[test]
    fn first_person_look_point_stops_at_a_wall_and_select_leaves() {
        let mut step = first_person_input([0., 0., 1.]);
        let mut camera = FollowCamera::new(OUTDOOR, &step);
        step.select = true;
        camera.tick(&step, &|_, _| None);
        step.select = false;
        let wall = |_: Vec3, _: Vec3| {
            Some(RayHit {
                point: [10., -150., 100.],
                normal: [0., 0., -1.],
                surface: 0,
            })
        };
        camera.tick(&step, &wall);
        assert_eq!(camera.look_at, [10., -150., 100.]);
        // Select, or a state that forbids it, leaves and puts the follow
        // camera's yaw behind the player.
        step.select = true;
        camera.tick(&step, &|_, _| None);
        assert!(!camera.first_person);
        assert!(wrap(camera.yaw - behind([0., 0., 1.])).abs() < 1e-5);
        let mut camera = FollowCamera::new(OUTDOOR, &step);
        camera.first_person = true;
        step.select = false;
        step.first_person_ok = false;
        camera.tick(&step, &|_, _| None);
        assert!(!camera.first_person);
    }

    #[test]
    fn projection_matches_the_virtual_screen() {
        let camera = FollowCamera::new(OUTDOOR, &input([0.; 3], [0., 0., 1.]));
        // The look-at point is on the optical axis: the layout centre.
        let [x, y, z] = camera.project(camera.look_at);
        assert!((x - 256.).abs() < 1e-2 && (y - 208.).abs() < 1e-2);
        assert!(z > 0.);
        // 1.5 radians span the 512-wide layout: the edge is at tan(0.75).
        let forward = normalize_or(sub(camera.look_at, camera.eye), [0., 0., 1.]);
        let down = normalize_or(
            sub([0., 1., 0.], forward.map(|c| c * forward[1])),
            [0., 1., 0.],
        );
        let right = cross(down, forward);
        let edge = camera.project(
            [0, 1, 2].map(|i| camera.eye[i] + forward[i] * 500. + right[i] * 500. * 0.931_596_3),
        );
        assert!((edge[0] - 512.).abs() < 0.1, "{edge:?}");
        assert!((edge[1] - 208.).abs() < 0.1, "{edge:?}");
        // The depth is clip-space Z: view depth 3 maps to about 1, so the
        // near flag trips below a view depth of about 3.
        let at = |depth: f32| camera.project([0, 1, 2].map(|i| camera.eye[i] + forward[i] * depth));
        assert!((at(3.)[2] - 1.).abs() < 1e-2);
        assert_eq!(
            camera.screen_flags([0, 1, 2].map(|i| camera.eye[i] + forward[i] * 2.5)) & OFF_NEAR,
            OFF_NEAR
        );
        assert_eq!(
            camera.screen_flags([0, 1, 2].map(|i| camera.eye[i] + forward[i] * 3.5)) & OFF_NEAR,
            0
        );
        assert_eq!(camera.screen_flags(camera.look_at), 0);
        assert_eq!(camera.screen_flags([5000., -170., 0.]), OFF_RIGHT);
        assert_eq!(camera.screen_flags([-5000., -170., 0.]), OFF_LEFT);
        assert_eq!(
            camera.screen_flags([0., -170., -2000.]) & OFF_NEAR,
            OFF_NEAR
        );
    }

    #[test]
    fn a_target_beyond_a_side_edge_swings_the_yaw_target_with_a_bias() {
        let (mut camera, step) = locked([0.; 3], [0., 0., 1.], [3000., -100., 0.]);
        let flags = camera.screen_flags([3000., -100., 0.]);
        assert_eq!(flags, OFF_RIGHT);
        let look_before = camera.look_at_target;
        camera.tick(&step, &|_, _| None);
        // Bearing from the old look target to the player, 20 degrees off.
        let bearing = (0. - look_before[0]).atan2(0. - look_before[2]);
        assert!((camera.yaw_target - wrap(bearing - EDGE_YAW)).abs() < 1e-5);
        // The yaw follows by at most 0.1745 a frame.
        assert!(
            (wrap(camera.yaw - camera.yaw_target)).abs() >= 0. && camera.yaw != camera.yaw_target
        );
    }

    #[test]
    fn a_target_below_the_screen_zooms_in_two_units_a_frame_down_to_the_minimum() {
        // Straight below the optical axis, near the player: off the bottom.
        let (mut camera, step) = locked([0.; 3], [0., 0., 1.], [0., 3000., -300.]);
        assert_eq!(camera.screen_flags([0., 3000., -300.]) & 3, OFF_BOTTOM);
        camera.tick(&step, &|_, _| None);
        assert_eq!(camera.radius, 418.);
        for _ in 0..200 {
            camera.tick(&step, &|_, _| None);
            assert!((OUTDOOR.radius_min..=OUTDOOR.radius_max).contains(&camera.radius));
        }
    }

    #[test]
    fn lock_accepts_manual_turn_zoom_and_recenter() {
        let (mut camera, mut step) = locked([0.; 3], [0., 0., 1.], [0., -50., 300.]);
        step.turn = 1.;
        let yaw = camera.yaw;
        camera.tick(&step, &|_, _| None);
        assert!((camera.yaw - wrap(yaw + MANUAL_TURN)).abs() < 1e-6);
        assert_eq!(camera.yaw_target, camera.yaw);
        step.turn = 0.;
        step.zoom = -1.;
        camera.radius = 420.;
        camera.tick(&step, &|_, _| None);
        assert_eq!(camera.radius, 420. - 1. - MANUAL_ZOOM);
        step.zoom = 0.;
        step.recenter = true;
        camera.tick(&step, &|_, _| None);
        assert_eq!(camera.radius, 380.);
    }

    #[test]
    fn lock_clips_the_eye_from_the_players_upper_body_without_moving_its_target() {
        let wall = [[
            [-1000., -1000., -100.],
            [1000., -1000., -100.],
            [0., 1000., -100.],
        ]];
        let (mut camera, step) = locked([0.; 3], [0., 0., 1.], [0., -50., 400.]);
        camera.tick(&step, &|a, b| triangle_hit(&wall, a, b));
        assert!((camera.eye[2] - (-95.)).abs() < 1e-3);
        // The eye target was clipped from the same point, 5 units off the
        // wall; the post-spring clip never rewrites it.
        assert!((camera.eye_target[2] - (-95.)).abs() < 1e-3);
        camera.eye_target[2] = -300.;
        camera.tick(&step, &|_, _| None);
        assert!((camera.eye_target[2] + 419.).abs() < 1.5);
    }

    #[test]
    fn snapped_camera_sits_behind_and_above() {
        let camera = FollowCamera::new(OUTDOOR, &input([0., 0., 0.], [0., 0., 1.]));
        // Facing +Z puts the eye at -Z, 420 back; Y is down, so above is
        // negative: look-at 170 up, eye 20 + 170^2 * 0.008 up.
        assert!((camera.eye[2] + 420.).abs() < 1e-3);
        assert!(camera.eye[0].abs() < 1e-3);
        assert!((camera.look_at[1] + 170.).abs() < 1e-3);
        assert!((camera.eye[1] + (20. + 170. * 170. * 0.008)).abs() < 1e-2);
        assert!((camera.vertical_fov() - 1.2197).abs() < 1e-3);
    }

    #[test]
    fn wrap_matches_the_executable_branches() {
        use std::f32::consts::PI;
        assert!((wrap(PI + 0.5) - (-PI + 0.5)).abs() < 1e-5);
        assert!((wrap(-PI - 0.5) - (PI - 0.5)).abs() < 1e-5);
        assert_eq!(wrap(0.25), 0.25);
        assert!((approach(3.0, -3.0, 0.1) - 3.1).abs() < 1e-5);
    }

    #[test]
    fn spring_eases_toward_a_still_target() {
        let out = spring([100., 0., 0.], [0., 0., 0.], [0., 0., 0.], 0.035);
        // (1 - 100) * 2.5 * 0.035 = -8.6625 along the offset.
        assert!((out[0] - (100. - 8.6625)).abs() < 1e-3);
        assert_eq!(
            spring([1., 2., 3.], [1., 2., 3.], [0.; 3], 0.5),
            [1., 2., 3.]
        );
    }

    #[test]
    fn a_surface_five_hit_is_recast_at_the_hit_height_toward_the_clipped_end() {
        let second = std::cell::Cell::new(None);
        let cast = |from: Vec3, to: Vec3| {
            if to[1] == -50. {
                Some(RayHit {
                    point: [0., -100., -50.],
                    normal: [0., 0., 1.],
                    surface: 5,
                })
            } else {
                second.set(Some((from, to)));
                Some(RayHit {
                    point: [3., -100., -80.],
                    normal: [1., 0., 0.],
                    surface: 0,
                })
            }
        };
        // Previous target (1, -40, 2) and new end (10, -50, -300).
        let end = clip([1., -40., 2.], [0., -170., 0.], [10., -50., -300.], &cast).unwrap();
        // The re-cast runs from the origin to the end's X and Z at the hit's Y.
        assert_eq!(second.get(), Some(([0., -170., 0.], [10., -100., -300.])));
        // The re-cast point replaces the hit; the first polygon's normal pushes it.
        assert_eq!(end, [3. + 0., -100., -80. + 5.]);
        // Other surfaces use the first hit directly.
        let plain = |_: Vec3, _: Vec3| {
            Some(RayHit {
                point: [0., -10., -50.],
                normal: [0., 0., 1.],
                surface: 3,
            })
        };
        assert_eq!(
            clip([0.; 3], [0.; 3], [0., 0., -300.], &plain),
            Some([0., -10., -45.])
        );
    }

    fn ball(z: f32, radius: f32) -> Sphere {
        Sphere {
            centre: [0., 0., z],
            radius,
        }
    }

    #[test]
    fn a_segment_enters_a_sphere_at_its_near_surface() {
        let hit = sphere_hit(&[ball(-100., 20.)], [0.; 3], [0., 0., -300.]).unwrap();
        assert!((hit[2] + 80.).abs() < 1e-3 && hit[0].abs() < 1e-3);
        // Off the line by more than the radius, and beyond the end.
        let aside = Sphere {
            centre: [50., 0., -100.],
            radius: 20.,
        };
        assert_eq!(sphere_hit(&[aside], [0.; 3], [0., 0., -300.]), None);
        assert_eq!(
            sphere_hit(&[ball(-400., 20.)], [0.; 3], [0., 0., -300.]),
            None
        );
        // The segment ends inside the sphere: the closest point is past the
        // end, the end is within the radius, and the entry is still found.
        let ending = sphere_hit(&[ball(-310., 20.)], [0.; 3], [0., 0., -300.]).unwrap();
        assert!((ending[2] + 290.).abs() < 1e-3);
        // A zero-length segment never hits.
        assert_eq!(sphere_hit(&[ball(0., 20.)], [0.; 3], [0.; 3]), None);
    }

    #[test]
    fn a_sphere_holding_the_start_stops_the_scan_and_the_nearest_entry_wins() {
        let start = [0.; 3];
        let end = [0., 0., -300.];
        // The first sphere contains the start: the executable never steps past
        // it, so the second sphere is not tested.
        assert_eq!(
            sphere_hit(&[ball(-10., 20.), ball(-100., 20.)], start, end),
            None
        );
        // Each accepted entry shortens the segment the later spheres are
        // tested against, so the nearer entry wins in either list order.
        for order in [
            [ball(-100., 20.), ball(-200., 20.)],
            [ball(-200., 20.), ball(-100., 20.)],
        ] {
            let hit = sphere_hit(&order, start, end).unwrap();
            assert!((hit[2] + 80.).abs() < 1e-3);
        }
        // At most 0x40 spheres are read.
        let mut many = vec![ball(-5000., 1.); MAX_SPHERES];
        many.push(ball(-100., 20.));
        assert_eq!(sphere_hit(&many, start, end), None);
    }

    #[test]
    fn a_sphere_cut_ends_the_clip_with_or_without_a_polygon_behind() {
        let start = [0.; 3];
        let end = [0., 0., -300.];
        let sphere = [ball(-100., 20.)];
        // No polygon: the end sits exactly on the sphere.
        let none = |_: Vec3, _: Vec3| None;
        let cut = clip_with([0.; 3], start, end, &none, &sphere).unwrap();
        assert!((cut[2] + 80.).abs() < 1e-3);
        // A polygon behind the sphere is out of reach of the shortened segment.
        let behind = |from: Vec3, to: Vec3| {
            (to[2] <= -250.).then_some(RayHit {
                point: [from[0], from[1], -250.],
                normal: [0., 0., 1.],
                surface: 0,
            })
        };
        let cut = clip_with([0.; 3], start, end, &behind, &sphere).unwrap();
        assert!((cut[2] + 80.).abs() < 1e-3);
        // A polygon in front of the sphere wins and is pushed off by 5.
        let front = |_: Vec3, _: Vec3| {
            Some(RayHit {
                point: [0., 0., -40.],
                normal: [0., 0., 1.],
                surface: 0,
            })
        };
        let cut = clip_with([0.; 3], start, end, &front, &sphere).unwrap();
        assert_eq!(cut, [0., 0., -35.]);
        // Without spheres the plain clip is unchanged.
        assert_eq!(clip([0.; 3], start, end, &none), None);
    }

    #[test]
    fn the_eye_stops_at_a_dynamic_sphere_behind_the_player() {
        let mut camera = FollowCamera::new(OUTDOOR, &input([0., 0., 0.], [0., 0., 1.]));
        // The follow camera sits behind +Z facing, so a sphere on the way
        // from the look point to the eye target cuts the eye target short.
        let eye_target = camera.eye_target;
        let look = camera.look_at_target;
        let toward = sub(eye_target, look);
        let centre = [0, 1, 2].map(|i| look[i] + toward[i] * 0.5);
        let sphere = [Sphere {
            centre,
            radius: 20.,
        }];
        camera.tick_with(&input([0., 0., 0.], [0., 0., 1.]), &|_, _| None, &sphere);
        let reach = length(sub(camera.eye_target, look));
        assert!(reach < length(toward) * 0.6, "eye target cut at the sphere");
    }

    #[test]
    fn zoom_obeys_the_follow_targets_lock_unless_the_override_is_held() {
        // The radius after one frame; the lock camera also drifts toward its
        // own radius, so a gated zoom must equal no zoom at all.
        let radius = |zoom: f32, locked: bool, held: bool, lock: bool| {
            let mut step = input([0.; 3], [0., 0., 1.]);
            step.zoom = zoom;
            step.zoom_locked = locked;
            step.zoom_override = held;
            if lock {
                step.lock_target = Some([100., -50., 200.]);
            }
            let mut camera = FollowCamera::new(OUTDOOR, &step);
            camera.tick(&step, &|_, _| None);
            camera.radius
        };
        for lock in [false, true] {
            let rest = radius(0., false, false, lock);
            assert_eq!(radius(-1., true, false, lock), rest);
            assert!(radius(-1., true, true, lock) < rest);
            assert!(radius(-1., false, false, lock) < rest);
        }
    }

    #[test]
    fn follow_needs_the_right_stick_idle_and_recenter_beats_a_manual_turn() {
        let mut moving = input([0., 0., 0.], [1., 0., 0.]);
        moving.moved = true;
        moving.magnitude = 1.;
        let yaw_after = |step: &CameraInput| {
            let mut camera = FollowCamera::new(OUTDOOR, &input([0., 0., 0.], [0., 0., 1.]));
            camera.tick(step, &|_, _| None);
            camera.yaw
        };
        let start = FollowCamera::new(OUTDOOR, &input([0., 0., 0.], [0., 0., 1.])).yaw;
        let idle = yaw_after(&moving);
        let mut deflected = moving;
        deflected.right_stick = 0.5;
        assert_ne!(
            idle,
            FollowCamera::new(OUTDOOR, &input([0., 0., 0.], [0., 0., 1.])).yaw
        );
        // Any right-stick deflection, even vertical zoom, stops the swing.
        assert!(wrap(yaw_after(&deflected) - start).abs() < 1e-5);
        let mut zooming = moving;
        zooming.zoom = 0.5;
        assert!(wrap(yaw_after(&zooming) - start).abs() < 1e-5);
        let mut held = moving;
        held.zoom_override = true;
        assert!(wrap(yaw_after(&held) - start).abs() < 1e-5);
        // Recenter and turn together: the recenter wins, so the yaw target is
        // behind the player and the manual turn is not applied.
        let mut both = input([0., 0., 0.], [1., 0., 0.]);
        both.recenter = true;
        both.turn = 1.;
        let mut camera = FollowCamera::new(OUTDOOR, &input([0., 0., 0.], [0., 0., 1.]));
        camera.tick(&both, &|_, _| None);
        assert!((camera.yaw_target - behind([1., 0., 0.])).abs() < 1e-5);
    }

    #[test]
    fn wall_between_look_at_and_eye_pulls_the_eye_in() {
        // A wall at z = -100 across the path behind a player facing +Z.
        let wall = [[
            [-1000., -1000., -100.],
            [1000., -1000., -100.],
            [0., 1000., -100.],
        ]];
        let mut camera = FollowCamera::new(OUTDOOR, &input([0., 0., 0.], [0., 0., 1.]));
        camera.tick(&input([0., 0., 0.], [0., 0., 1.]), &|a, b| {
            triangle_hit(&wall, a, b)
        });
        assert!((camera.eye[2] - (-95.)).abs() < 1e-3);
        assert!(triangle_hit(&wall, [0., 0., 0.], [0., 0., -50.]).is_none());
    }

    #[test]
    fn follow_swings_behind_a_moving_player_and_pauses_when_running_at_it() {
        let mut camera = FollowCamera::new(OUTDOOR, &input([0., 0., 0.], [0., 0., 1.]));
        let mut step = input([0., 0., 0.], [1., 0., 0.]);
        step.moved = true;
        step.magnitude = 1.;
        camera.tick(&step, &|_, _| None);
        // Behind +Z is -pi; behind +X is -pi/2. Full stick, no tilt turns
        // 2 * 1 * 1 * 1 * FOLLOW_SPEED per frame toward it.
        let expected = -std::f32::consts::PI + 2. * FOLLOW_SPEED;
        assert!((camera.yaw - expected).abs() < 1e-5);
        let before = camera.yaw;
        step.stick = [0., 1.];
        camera.tick(&step, &|_, _| None);
        assert_eq!(camera.yaw, before);
    }
    #[test]
    fn a_shut_follow_gate_holds_the_hang_camera() {
        // FUN_140177600 returns at once while the follow object's gate is
        // shut (an area change, the system tutorial window, ...): no anchor,
        // no turn, no spring.
        let mut step = input([0., 0., 0.], [0., 0., 1.]);
        let mut camera = FollowCamera::new(OUTDOOR, &step);
        camera.enter_hang();
        step.hang_point = Some([0., -150., 40.]);
        step.follow_closed = true;
        step.turn = 1.;
        let (eye, look, yaw) = (camera.eye, camera.look_at, camera.yaw);
        let entered = camera.special;
        camera.tick(&step, &|_, _| None);
        assert_eq!(camera.special, entered);
        assert_eq!((camera.eye, camera.look_at, camera.yaw), (eye, look, yaw));
        // Open again, the first frame finds its anchor.
        step.follow_closed = false;
        camera.tick(&step, &|_, _| None);
        assert!(matches!(camera.special, Special::Hang { first: false, .. }));
    }

    #[test]
    fn the_hang_camera_finds_its_anchor_then_turns_and_zooms_from_it() {
        let mut step = input([0., 0., 0.], [0., 0., 1.]);
        let mut camera = FollowCamera::new(OUTDOOR, &step);
        camera.first_person = true;
        camera.yaw = 0.5;
        camera.radius = 300.;
        camera.enter_hang();
        assert!(!camera.first_person);
        // The first frame: the ray from the player to the hang point hits a
        // ceiling at y = -100; the targets do not move yet.
        step.hang_point = Some([0., -150., 40.]);
        let before = camera.look_at_target;
        let ceiling = |a: Vec3, b: Vec3| {
            (b[1] < -100.).then_some(RayHit {
                point: [a[0], -100., b[2] * 100. / 150.],
                normal: [0., 1., 0.],
                surface: 0,
            })
        };
        camera.tick(&step, &ceiling);
        let anchor = [0., -100., 40. * 100. / 150.];
        assert_eq!(
            camera.special,
            Special::Hang {
                first: false,
                anchor
            }
        );
        assert_eq!(camera.look_at_target, before);
        assert_eq!(camera.yaw_target, behind([0., 0., 1.]));
        assert_eq!((camera.yaw, camera.radius), (0.5, 300.));
        // Then: a turn sets the yaw and its target; the zoom lock holds the
        // zoom even with R2 held; the eye is 220 below the anchor less the
        // curve.
        step.hang_point = None;
        step.turn = 1.;
        step.zoom = 1.;
        step.zoom_locked = true;
        step.zoom_override = true;
        camera.tick(&step, &|_, _| None);
        assert_eq!(camera.yaw, wrap(0.5 + MANUAL_TURN));
        assert_eq!(camera.yaw_target, camera.yaw);
        assert_eq!(camera.radius, 300.);
        assert_eq!(camera.look_at_target, anchor);
        let (s, c) = camera.yaw.sin_cos();
        let target = [
            anchor[0] + 300. * s,
            anchor[1] + HANG_EYE_DROP - 50. * 50. * OUTDOOR.up_curve,
            anchor[2] + 300. * c,
        ];
        assert_eq!(camera.eye_target, target);
        // Unlocked, the zoom moves out by 8.
        step.turn = 0.;
        step.zoom_locked = false;
        camera.tick(&step, &|_, _| None);
        assert_eq!(camera.radius, 308.);
    }

    #[test]
    fn a_hang_eye_that_hits_a_wall_is_pushed_off_30_and_keeps_the_frames_radius() {
        let step = input([0., 0., 0.], [0., 0., 1.]);
        let mut camera = FollowCamera::new(OUTDOOR, &step);
        camera.enter_hang();
        camera.tick(&step, &|_, _| None);
        let Special::Hang { anchor, .. } = camera.special else {
            panic!("{:?}", camera.special);
        };
        assert_eq!(anchor, [0., 0., 0.]);
        // A wall at z = -100 behind the player; zooming out pushes into it.
        let wall = [[
            [-1000., -1000., -100.],
            [1000., -1000., -100.],
            [0., 1000., -100.],
        ]];
        let cast = |a, b| triangle_hit(&wall, a, b);
        let zoom = CameraInput { zoom: 1., ..step };
        let radius = camera.radius;
        camera.tick(&zoom, &cast);
        // The zoom was undone by the hit. The eye target was clipped 30 off
        // the wall; the post-spring clip then puts the eye 5 off it (mode 0's
        // case of FUN_140165700) and the target with it.
        assert_eq!(camera.radius, radius);
        assert!((camera.eye[2] - (-95.)).abs() < 1e-3, "{:?}", camera.eye);
        assert_eq!(camera.eye_target, camera.eye);
        let direct = clip_push(
            [0.; 3],
            [0., 0., 0.],
            [0., 0., -400.],
            &cast,
            &[],
            HANG_PUSH,
        );
        assert_eq!(direct, Some([0., 0., -70.]));
    }

    #[test]
    fn lock_on_keeps_the_hang_camera_and_a_watch_or_the_leave_ends_it() {
        let step = input([0., 0., 0.], [0., 0., 1.]);
        let mut camera = FollowCamera::new(OUTDOOR, &step);
        camera.enter_hang();
        let lock = CameraInput {
            lock_target: Some([0., 0., 300.]),
            ..step
        };
        camera.tick(&lock, &|_, _| None);
        camera.tick(&lock, &|_, _| None);
        assert!(matches!(camera.special, Special::Hang { first: false, .. }));
        camera.leave_hang();
        assert_eq!(camera.special, Special::None);
        camera.enter_hang();
        let watch = CameraInput {
            watch_target: Some([0., 0., 300.]),
            ..step
        };
        camera.tick(&watch, &|_, _| None);
        assert_eq!(camera.special, Special::None);
    }

    #[test]
    fn area_kind_picks_the_table_row() {
        assert_eq!(area_row(0, false), Some(OUTDOOR));
        assert_eq!(area_row(0, true), Some(ROWS[1]));
        assert_eq!(area_row(2, false).map(|m| m.radius_max), Some(633.));
        assert_eq!(area_row(2, true), Some(ROWS[2]));
        assert_eq!(area_row(1, true), Some(OUTDOOR));
        // Mode 8's entry (FUN_140177c40) reloads row 3.
        assert_eq!(area_row(3, true), Some(ROWS[3]));
        assert_eq!(area_row(4, false), None);
        assert_eq!(ROWS[1].fov.to_bits(), 0x3f86_0a92);
    }
}
