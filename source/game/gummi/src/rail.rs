//! A Gummi flight's rail and the camera that follows it.
//!
//! The stage moves along its rail at one unit a frame (FUN_1401e8a30 adds
//! the frame time to its progress while it plays). Rail points are two units
//! apart (DAT_140aea110 = 1.0 × 2.0, set at start-up), so a point is one
//! 30 Hz frame of the original. Between two points the position is lerped
//! and the rotation slerped (FUN_1401e8790). The goal is 180 units before
//! the last point (FUN_1401e8c80).
//!
//! The camera (FUN_1401e2c40) looks at the rail point from 240 units behind,
//! turned about the rail's Y axis toward the field's mode ([`Field`]); in
//! mode 0, which the stages start in, the eye also trails along the rail's
//! own path. Matrices are the engine's row-vector ones, Y down.

/// One rail point, as the stage file holds it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub position: [f32; 3],
    /// Radians about X, Y and Z.
    pub rotation: [f32; 3],
    /// The distance along the rail so far.
    pub distance: f32,
}

/// A row-vector matrix (the translation is row 3).
pub type Matrix = [[f32; 4]; 4];

pub const IDENTITY: Matrix = [
    [1., 0., 0., 0.],
    [0., 1., 0., 0.],
    [0., 0., 1., 0.],
    [0., 0., 0., 1.],
];

/// Rail units between two points (DAT_140aea110).
pub const SPACING: f32 = 2.;
/// The goal lies this far before the rail's end (DAT_140623bec).
pub const GOAL_BEFORE_END: f32 = 180.;

/// The camera's distance behind the rail point (DAT_1405b4b20), the spring
/// toward it at 60 Hz (DAT_1406239e4) and the horizontal field of view
/// (DAT_140623ab0).
pub const CAMERA_DISTANCE: f32 = 240.;
pub const FOV: f32 = std::f32::consts::FRAC_PI_2;
/// Mode 0's trailing point: this far back along the rail (DAT_140623be8),
/// then this far further along the chord (DAT_140623be4).
const TRAIL_BACK: f32 = 140.;
const TRAIL_CHORD: f32 = 100.;

fn multiply(a: &Matrix, b: &Matrix) -> Matrix {
    std::array::from_fn(|r| std::array::from_fn(|c| (0..4).map(|k| a[r][k] * b[k][c]).sum()))
}

fn axis_rotation(axis: usize, angle: f32) -> Matrix {
    let (s, c) = angle.sin_cos();
    let mut m = IDENTITY;
    match axis {
        0 => {
            m[1] = [0., c, s, 0.];
            m[2] = [0., -s, c, 0.];
        }
        1 => {
            m[0] = [c, 0., -s, 0.];
            m[2] = [s, 0., c, 0.];
        }
        _ => {
            m[0] = [c, s, 0., 0.];
            m[1] = [-s, c, 0., 0.];
        }
    }
    m
}

/// FUN_1401aae60: X, then Y, then Z; a zero angle leaves its axis out.
pub fn rotate_xyz(r: [f32; 3]) -> Matrix {
    let mut m = IDENTITY;
    for (axis, &a) in r.iter().enumerate() {
        if a != 0. {
            m = multiply(&m, &axis_rotation(axis, a));
        }
    }
    m
}

/// FUN_1403b6f20: an angle into (-π, π].
pub fn wrap(a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    let mut a = a % TAU;
    if a > PI {
        a -= TAU;
    } else if a <= -PI {
        a += TAU;
    }
    a
}

/// A rotation matrix's quaternion (x, y, z, w).
fn quaternion(m: &Matrix) -> [f32; 4] {
    let trace = m[0][0] + m[1][1] + m[2][2];
    if trace > 0. {
        let s = (trace + 1.).sqrt() * 2.;
        [
            (m[1][2] - m[2][1]) / s,
            (m[2][0] - m[0][2]) / s,
            (m[0][1] - m[1][0]) / s,
            0.25 * s,
        ]
    } else if m[0][0] > m[1][1] && m[0][0] > m[2][2] {
        let s = (1. + m[0][0] - m[1][1] - m[2][2]).sqrt() * 2.;
        [
            0.25 * s,
            (m[1][0] + m[0][1]) / s,
            (m[2][0] + m[0][2]) / s,
            (m[1][2] - m[2][1]) / s,
        ]
    } else if m[1][1] > m[2][2] {
        let s = (1. + m[1][1] - m[0][0] - m[2][2]).sqrt() * 2.;
        [
            (m[1][0] + m[0][1]) / s,
            0.25 * s,
            (m[2][1] + m[1][2]) / s,
            (m[2][0] - m[0][2]) / s,
        ]
    } else {
        let s = (1. + m[2][2] - m[0][0] - m[1][1]).sqrt() * 2.;
        [
            (m[2][0] + m[0][2]) / s,
            (m[2][1] + m[1][2]) / s,
            0.25 * s,
            (m[0][1] - m[1][0]) / s,
        ]
    }
}

fn from_quaternion([x, y, z, w]: [f32; 4]) -> Matrix {
    [
        [
            1. - 2. * (y * y + z * z),
            2. * (x * y + z * w),
            2. * (x * z - y * w),
            0.,
        ],
        [
            2. * (x * y - z * w),
            1. - 2. * (x * x + z * z),
            2. * (y * z + x * w),
            0.,
        ],
        [
            2. * (x * z + y * w),
            2. * (y * z - x * w),
            1. - 2. * (x * x + y * y),
            0.,
        ],
        [0., 0., 0., 1.],
    ]
}

/// The shorter-arc spherical blend of two unit quaternions.
fn slerp(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    let mut dot: f32 = (0..4).map(|k| a[k] * b[k]).sum();
    let mut b = b;
    if dot < 0. {
        dot = -dot;
        b = b.map(|v| -v);
    }
    let (wa, wb) = if dot > 0.9995 {
        (1. - t, t)
    } else {
        let angle = dot.clamp(-1., 1.).acos();
        let s = angle.sin();
        (((1. - t) * angle).sin() / s, (t * angle).sin() / s)
    };
    let q: [f32; 4] = std::array::from_fn(|k| a[k] * wa + b[k] * wb);
    let n = q.iter().map(|v| v * v).sum::<f32>().sqrt();
    q.map(|v| v / n)
}

/// Where the rail is at a progress: its matrix (rotation, then the
/// position in row 3) and the distance there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub matrix: Matrix,
    pub position: [f32; 3],
    pub distance: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rail {
    pub points: Vec<Point>,
}

impl Rail {
    /// FUN_1401e8790: the frame between point `i` and the next, `t` of the
    /// way.
    fn between(&self, i: usize, t: f32) -> Option<Frame> {
        let (a, b) = (self.points.get(i)?, self.points.get(i + 1)?);
        let position: [f32; 3] =
            std::array::from_fn(|k| (b.position[k] - a.position[k]) * t + a.position[k]);
        let mut matrix = rotate_xyz(a.rotation.map(wrap));
        if t != 0. && a.rotation != b.rotation {
            let to = rotate_xyz(b.rotation.map(wrap));
            matrix = from_quaternion(slerp(quaternion(&matrix), quaternion(&to), t));
        }
        matrix[3] = [position[0], position[1], position[2], 1.];
        Some(Frame {
            matrix,
            position,
            distance: (b.distance - a.distance) * t + a.distance,
        })
    }

    /// FUN_1401e8a30's sample: `None` once the progress reaches the last
    /// point (the stage's state 5).
    pub fn at(&self, progress: f32) -> Option<Frame> {
        let i = (progress / SPACING) as usize;
        if self.points.len() <= i + 1 {
            return None;
        }
        self.between(i, (progress - i as f32 * SPACING) / SPACING)
    }

    /// FUN_1401e8c80: the stage has reached its goal.
    pub fn at_goal(&self, progress: f32) -> bool {
        let index = (progress / SPACING) as i64 + 1;
        self.points.len() as i64 - (GOAL_BEFORE_END / SPACING) as i64 <= index
    }

    /// FUN_1401e8610: the position at a distance along the rail (a binary
    /// search on the points' distances, lerped).
    pub fn position_at_distance(&self, distance: f32) -> Option<[f32; 3]> {
        let n = self.points.len();
        if n == 0 {
            return None;
        }
        let (mut lo, mut hi) = (0usize, n);
        while lo < hi {
            let mid = (lo + hi) / 2;
            if distance < self.points[mid].distance {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        if lo == n + 1 || lo == 0 || lo >= n {
            return None;
        }
        let (a, b) = (&self.points[lo - 1], &self.points[lo]);
        let span = b.distance - a.distance;
        let t = if span != 0. {
            (distance - a.distance) / span
        } else {
            0.
        };
        Some(std::array::from_fn(|k| {
            (b.position[k] - a.position[k]) * t + a.position[k]
        }))
    }
}

/// What the camera shows: eye, look-at point, up vector (engine space) and
/// the horizontal field of view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub eye: [f32; 3],
    pub look: [f32; 3],
    pub up: [f32; 3],
    pub fov: f32,
}

/// The field (DAT_140aea1a0, FUN_1401e8ed0): the plane the ship moves in,
/// turned about the rail's Y axis by one of four modes. Mode 0 faces along
/// the rail; the player turns it (FUN_1401fefc0, [`Field::next`] and the
/// others), and its turn follows the mode (FUN_1401e94a0, [`Field::update`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Field {
    /// +0x94: the mode, 0..3.
    pub mode: u8,
    /// +0x98: the mode asked for, taken at the next update (-1 none).
    pub request: Option<u8>,
    /// +0x90: the turn about the rail's Y axis.
    pub turn: f32,
    /// +0x9c: bit 0 turning, bit 2 the last change went backwards, bit 3
    /// a scripted turn (slower, the pad's change locked out), bit 4 changes
    /// locked.
    pub flags: u32,
}

impl Field {
    /// The turn mode `mode` faces (FUN_1401e94a0's and FUN_1401e2c40's
    /// switch: 0, DAT_1405b2e48, DAT_140623b78, DAT_140623ab0).
    pub fn angle(mode: u8) -> f32 {
        use std::f32::consts::{FRAC_PI_2, PI};
        match mode {
            1 => -FRAC_PI_2,
            2 => PI,
            3 => FRAC_PI_2,
            _ => 0.,
        }
    }

    /// FUN_1401e9ae0: still turning to its mode.
    pub fn turning(&self) -> bool {
        self.flags & 1 != 0
    }

    /// FUN_1401e9af0: the last change went backwards.
    pub fn reversed(&self) -> bool {
        self.flags & 4 != 0
    }

    /// FUN_1401e9a80: a scripted turn; the pad cannot change the mode.
    pub fn scripted(&self) -> bool {
        self.flags & 8 != 0
    }

    fn ask(&mut self, mode: u8) {
        if self.flags & 0x10 == 0 {
            self.request = Some(mode);
        }
    }

    /// FUN_1401ea120: the next mode.
    pub fn next(&mut self) {
        self.flags &= !4;
        self.ask((self.mode + 1) % 4);
    }

    /// FUN_1401ea150: the mode before.
    pub fn previous(&mut self) {
        self.flags |= 4;
        self.ask((self.mode + 3) % 4);
    }

    /// FUN_1401ea0d0(field, true): the opposite mode, marked backwards.
    pub fn opposite(&mut self) {
        self.opposite_way(true);
    }

    /// FUN_1401ea0d0: the opposite mode, marked backwards or not.
    pub fn opposite_way(&mut self, backwards: bool) {
        if backwards {
            self.flags |= 4;
        } else {
            self.flags &= !4;
        }
        self.ask((self.mode + 2) % 4);
    }

    /// The mode a stage cue's kind names (FUN_1401ee3f0, FUN_1401ee780's
    /// alert switch): 0 behind, 1 the front (mode 2), 2 and 3 the sides
    /// (modes 1 and 3).
    pub fn cue_mode(kind: u8) -> Option<u8> {
        match kind {
            0 => Some(0),
            1 => Some(2),
            2 => Some(1),
            3 => Some(3),
            _ => None,
        }
    }

    /// The turn from the mode to `target`: 1 the next, 2 the opposite, 3
    /// the one before, 0 none.
    pub fn turn_to(&self, target: u8) -> u8 {
        (target + 4 - self.mode) % 4
    }

    /// gb::CAMERAC's run (FUN_1401ee3f0) with a living ship: the turn to
    /// the cue's mode (the opposite one marked backwards unless `sub`),
    /// then the scripted flag (FUN_1401e9ef0). Nothing clears that flag but
    /// the field's reset, so the pad cannot turn the view for the rest of
    /// the flight.
    pub fn scripted_turn(&mut self, kind: u8, sub: u8) {
        if let Some(target) = Self::cue_mode(kind) {
            match self.turn_to(target) {
                1 => self.next(),
                2 => self.opposite_way(sub == 0),
                3 => self.previous(),
                _ => {}
            }
        }
        self.flags |= 8;
    }

    /// FUN_1401e94a0, once a frame: a request becomes the mode (bit 1
    /// marks the change), then the turn moves a fifth (a tenth while
    /// scripted) of the way to the mode's angle; within one degree it
    /// lands there and bit 0 clears.
    pub fn update(&mut self) {
        const DEGREE: f32 = 0.017_453_292; // DAT_1405b15b4
        match self.request.take() {
            Some(mode) => {
                self.mode = mode;
                self.flags |= 2;
            }
            None => self.flags &= !2,
        }
        let rate = if self.scripted() { 0.1 } else { 0.2 };
        let target = Self::angle(self.mode);
        let error = wrap(target - self.turn);
        self.turn = wrap(self.turn + error * rate);
        if DEGREE <= error.abs() {
            self.flags |= 1;
        } else {
            self.turn = target;
            self.flags &= !1;
        }
    }

    /// A field-plane vector in the rail's own space: `v` turned by the
    /// field (FUN_1401e94a0 builds the field's matrix as the turn, then the
    /// rail's matrix, in the engine's row-vector order).
    pub fn to_rail(&self, v: [f32; 3]) -> [f32; 3] {
        let m = axis_rotation(1, self.turn);
        std::array::from_fn(|c| (0..3).map(|k| v[k] * m[k][c]).sum())
    }
}

/// The flight camera's state (DAT_140729504 + 4 onwards).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// +4: the distance behind the rail point.
    pub distance: f32,
    /// +8: the camera's turn about the rail's Y axis (FUN_1401aad20),
    /// following the field's mode: modes 1 to 3 view the ship from a side
    /// or the front.
    pub turn: f32,
    /// +0xc: the trailing offset is taken again this frame.
    pub retake: bool,
    /// +0x10: the trailing offset added to the eye.
    pub offset: [f32; 3],
    /// The ship destroyed or coming back (FUN_1401ffdd0 / FUN_1401ffe50):
    /// the field's turn and the distance hold.
    pub held: bool,
}

impl Default for Camera {
    /// FUN_1401e2580.
    fn default() -> Self {
        Camera {
            distance: CAMERA_DISTANCE,
            turn: 0.,
            retake: false,
            offset: [0.; 3],
            held: false,
        }
    }
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|k| a[k] - b[k])
}

impl Camera {
    /// FUN_1401e2c40; `dt` is the frame time (1.0 at 60 Hz).
    pub fn update(&mut self, rail: &Rail, frame: &Frame, field: &Field, dt: f32) -> View {
        use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};
        const DEGREE: f32 = 0.017_453_292;
        // The camera turns toward the field mode's angle, and its distance
        // goes to 240 (200 in mode 2, DAT_140585efc).
        let error = wrap(Field::angle(field.mode) - self.turn);
        let distance = if field.mode == 2 {
            200.
        } else {
            CAMERA_DISTANCE
        };
        let (threshold, rate) = if dt < 2. { (0.25, 0.05) } else { (0.5, 0.1) };
        // Both hold while the ship is destroyed or coming back.
        if !self.held {
            if threshold * DEGREE <= error.abs() {
                // A scripted turn steps 3 a frame (DAT_1405a9cb8) the way
                // its change went; the pad's, 6 the short way.
                let speed = if field.scripted() { 3. } else { 6. };
                let step = dt * speed * DEGREE * (error.abs() / FRAC_PI_4).min(1.);
                let backwards = if field.scripted() {
                    !field.reversed()
                } else {
                    error < 0.
                };
                let step = if backwards { -step } else { step };
                self.turn = wrap(self.turn + step);
                self.retake = true;
            } else {
                self.turn = wrap(self.turn + wrap(error) * 0.1);
            }
            self.distance += (distance - self.distance) * rate;
        }
        // FUN_14013f850(M, out, turn): turn · M.
        let r = multiply(&axis_rotation(1, self.turn), &frame.matrix);
        let up = [-r[1][0], -r[1][1], -r[1][2]];
        let look = [r[3][0], r[3][1], r[3][2]];
        let mut eye: [f32; 3] = std::array::from_fn(|k| r[3][k] - self.distance * r[2][k]);
        if field.mode != 0 {
            // Off mode 0 the eye does not trail; the offset is taken again
            // on the next frame.
            self.retake = true;
            return View {
                eye,
                look,
                up,
                fov: FOV,
            };
        }
        // Mode 0: the eye trails along the rail's own path.
        let back = rail
            .position_at_distance((frame.distance - TRAIL_BACK).max(0.))
            .unwrap_or(frame.position);
        let chord = sub(frame.position, back);
        let length = chord.iter().map(|v| v * v).sum::<f32>().sqrt();
        let dir = if length != 0. {
            chord.map(|v| v / length)
        } else {
            chord
        };
        let target: [f32; 3] = std::array::from_fn(|k| back[k] - TRAIL_CHORD * dir[k]);
        let settled = error.abs().clamp(0., FRAC_PI_2);
        if 2. <= dt || self.retake {
            self.offset = sub(target, eye);
            self.retake = false;
        } else {
            // The offset holds this frame and is taken again on the next
            // (at 60 Hz it follows every other frame).
            self.retake = true;
        }
        let k = 1. - settled / FRAC_PI_2;
        for (e, o) in eye.iter_mut().zip(self.offset) {
            *e += o * k;
        }
        View {
            eye,
            look,
            up,
            fov: FOV,
        }
    }
}

/// The camera after the ship is destroyed (mode 4 of DAT_140729500, set by
/// FUN_1401e26c0): each frame, after the rail camera (FUN_1401e2c40),
/// FUN_1401e2810 turns the eye about the look point and moves it out.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Orbit {
    /// DAT_140729554 +0 / +4 / +8: the turn about the rail's Y axis, then
    /// its Z axis, and the distance added.
    pub yaw: f32,
    pub pitch: f32,
    pub grow: f32,
    /// +0xc / +0x10 / +0x14: their rates a frame.
    pub yaw_rate: f32,
    pub pitch_rate: f32,
    pub grow_rate: f32,
}

/// DAT_140585efc and DAT_1405b4d44: past these the distance's and the Z
/// turn's rates fall by DAT_1405aaa40 each frame.
const ORBIT_GROW_LIMIT: f32 = 200.;
const ORBIT_PITCH_LIMIT: f32 = 0.872_664_6;
const ORBIT_SLOW: f32 = 0.9;

impl Orbit {
    /// FUN_1401e3940: four draws of the shared generator (DAT_140783ca0):
    /// the Y rate 1..1.5 degrees, the Z rate 0.1..0.5 degrees, then each
    /// one's sign (a negative draw turns it over).
    pub fn new(mut draw: impl FnMut() -> u32) -> Self {
        let unit = |d: u32| d as f32 * 2.328_306_4e-10;
        let mut yaw_rate = unit(draw()) * 0.008_726_647 + 0.017_453_292;
        let mut pitch_rate = unit(draw()) * 0.006_981_317 + 0.001_745_329_2;
        if (draw() as i32) < 0 {
            yaw_rate = -yaw_rate;
        }
        if (draw() as i32) < 0 {
            pitch_rate = -pitch_rate;
        }
        Orbit {
            yaw_rate,
            pitch_rate,
            grow_rate: 1.,
            ..Orbit::default()
        }
    }

    /// FUN_1401e2810 on this frame's view: the eye's offset from the look
    /// point, in the rail's frame (FUN_1401e8300), turned by the turns as
    /// they were (Y, then Z), at its length plus the new distance added
    /// (FUN_1401e8140 back to the stage). The turns and the distance move
    /// on by their rates first.
    pub fn apply(&mut self, frame: &Frame, view: &mut View, dt: f32) {
        let m = multiply(&axis_rotation(1, self.yaw), &axis_rotation(2, self.pitch));
        self.yaw = wrap(dt * self.yaw_rate + self.yaw);
        self.pitch = wrap(dt * self.pitch_rate + self.pitch);
        self.grow += self.grow_rate * dt;
        if ORBIT_GROW_LIMIT < self.grow {
            self.grow_rate *= ORBIT_SLOW;
        }
        if ORBIT_PITCH_LIMIT < self.pitch.abs() {
            self.pitch_rate *= ORBIT_SLOW;
        }
        turn_eye(frame, view, &m, self.grow);
    }
}

/// The eye's offset from the look point, in the rail's frame (FUN_1401e8300),
/// turned by `m` and set to its length plus `grow` (FUN_14013fcc0), back to
/// the stage (FUN_1401e8140).
fn turn_eye(frame: &Frame, view: &mut View, m: &Matrix, grow: f32) {
    let r = &frame.matrix;
    let d = sub(view.eye, view.look);
    let mut local: [f32; 3] =
        std::array::from_fn(|k| d[0] * r[k][0] + d[1] * r[k][1] + d[2] * r[k][2]);
    let length = local.iter().map(|v| v * v).sum::<f32>().sqrt();
    if length != 0. {
        local = local.map(|v| v / length);
    }
    let local = local.map(|v| v * (length + grow));
    let turned: [f32; 3] = std::array::from_fn(|c| (0..3).map(|k| local[k] * m[k][c]).sum());
    view.eye =
        std::array::from_fn(|c| view.look[c] + (0..3).map(|k| turned[k] * r[k][c]).sum::<f32>());
}

/// The camera of the flight's opening (mode 2 of DAT_140729500, set by
/// FUN_1401e2750): each frame, after the rail camera, FUN_1401e3340 turns the
/// eye about the look point from half a turn round and 60 degrees up or down
/// back to the rail's view, and brings it in from 180 nearer.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Approach {
    /// DAT_140729524 +0 / +4 / +8: the turns (Y, then Z) and the distance
    /// taken off.
    pub yaw: f32,
    pub pitch: f32,
    pub near: f32,
    /// +0xc / +0x10 / +0x14: their rates a frame.
    pub yaw_rate: f32,
    pub pitch_rate: f32,
    pub near_rate: f32,
}

/// DAT_1405b4d44 / DAT_1405b4d40: inside these the turns' rates fall by
/// DAT_1405b1c74 each frame.
const APPROACH_YAW_SLOW: f32 = 0.872_664_6;
const APPROACH_PITCH_SLOW: f32 = 0.698_131_7;
const APPROACH_SLOW: f32 = 0.95;

impl Approach {
    /// FUN_1401e3b00: π and π/3, each turned over by a negative draw of the
    /// shared generator (DAT_140783ca0), at 0.7 and 0.15 degrees a frame;
    /// 180 taken off, coming back 1 a frame.
    pub fn new(mut draw: impl FnMut() -> u32) -> Self {
        let mut yaw = std::f32::consts::PI;
        if (draw() as i32) < 0 {
            yaw = -yaw;
        }
        let mut pitch = std::f32::consts::FRAC_PI_3;
        if (draw() as i32) < 0 {
            pitch = -pitch;
        }
        Approach {
            yaw,
            pitch,
            near: 180.,
            yaw_rate: 0.012_217_305,
            pitch_rate: 0.002_617_994,
            near_rate: 1.,
        }
    }

    /// FUN_1401e3340 on this frame's view: the turns as they were, the
    /// distance as it now is. The turns move toward 0 and stop there.
    pub fn apply(&mut self, frame: &Frame, view: &mut View, dt: f32) {
        let m = multiply(&axis_rotation(1, self.yaw), &axis_rotation(2, self.pitch));
        let toward = |a: f32, rate: f32| {
            if a > 0. {
                (a - dt * rate).max(0.)
            } else {
                (a + dt * rate).min(0.)
            }
        };
        self.yaw = toward(self.yaw, self.yaw_rate);
        if self.yaw.abs() < APPROACH_YAW_SLOW {
            self.yaw_rate *= APPROACH_SLOW;
        }
        self.pitch = toward(self.pitch, self.pitch_rate);
        if self.pitch.abs() < APPROACH_PITCH_SLOW {
            self.pitch_rate *= APPROACH_SLOW;
        }
        self.yaw = wrap(self.yaw);
        self.pitch = wrap(self.pitch);
        self.near = (self.near - dt * self.near_rate).max(0.);
        turn_eye(frame, view, &m, -self.near);
    }
}
