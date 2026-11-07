//! A Gummi flight's rail and the camera that follows it.
//!
//! The stage moves along its rail at one unit a frame (FUN_1401e8a30 adds
//! the frame time to its progress while it plays). Rail points are two units
//! apart (DAT_140aea110 = 1.0 × 2.0, set at start-up), so a point is one
//! 30 Hz frame of the original. Between two points the position is lerped
//! and the rotation slerped (FUN_1401e8790). The goal is 180 units before
//! the last point (FUN_1401e8c80).
//!
//! The camera (FUN_1401e2c40, mode 0 of the field, which is the only one
//! the stages start in) looks at the rail point from 240 units behind along
//! the rail's own path. Matrices are the engine's row-vector ones, Y down.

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

/// The flight camera's state (DAT_140729504 + 4 onwards).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// +4: the distance behind the rail point.
    pub distance: f32,
    /// +8: the field's turn about the rail's Y axis (FUN_1401aad20): the
    /// field modes 1 to 3 view the ship from a side or the front.
    pub turn: f32,
    /// +0xc: the trailing offset is taken again this frame.
    pub retake: bool,
    /// +0x10: the trailing offset added to the eye.
    pub offset: [f32; 3],
}

impl Default for Camera {
    /// FUN_1401e2580.
    fn default() -> Self {
        Camera {
            distance: CAMERA_DISTANCE,
            turn: 0.,
            retake: false,
            offset: [0.; 3],
        }
    }
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|k| a[k] - b[k])
}

impl Camera {
    /// FUN_1401e2c40 for field mode 0 (no turn) with the ship alive;
    /// `dt` is the frame time (1.0 at 60 Hz).
    pub fn update(&mut self, rail: &Rail, frame: &Frame, dt: f32) -> View {
        use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};
        const DEGREE: f32 = 0.017_453_292;
        // The field turns toward its mode's angle (0 here).
        let error = wrap(0. - self.turn);
        let (threshold, rate) = if dt < 2. { (0.25, 0.05) } else { (0.5, 0.1) };
        if threshold * DEGREE <= error.abs() {
            let step = dt * 6. * DEGREE * (error.abs() / FRAC_PI_4).min(1.);
            let step = if error < 0. { -step } else { step };
            self.turn = wrap(self.turn + step);
            self.retake = true;
        } else {
            self.turn = wrap(self.turn + wrap(error) * 0.1);
        }
        self.distance += (CAMERA_DISTANCE - self.distance) * rate;
        // FUN_14013f850(M, out, turn): turn · M.
        let r = multiply(&axis_rotation(1, self.turn), &frame.matrix);
        let up = [-r[1][0], -r[1][1], -r[1][2]];
        let look = [r[3][0], r[3][1], r[3][2]];
        let mut eye: [f32; 3] = std::array::from_fn(|k| r[3][k] - self.distance * r[2][k]);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn straight(n: usize) -> Rail {
        Rail {
            points: (0..n)
                .map(|i| Point {
                    position: [0., 0., 10. * i as f32],
                    rotation: [0.; 3],
                    distance: 10. * i as f32,
                })
                .collect(),
        }
    }

    #[test]
    fn the_rail_steps_one_point_every_two_units_and_ends_at_its_goal() {
        let rail = straight(200);
        let f = rail.at(3.).unwrap();
        assert_eq!(f.position, [0., 0., 15.]);
        assert_eq!(f.distance, 15.);
        // 200 points: the goal is 90 points before the end.
        assert!(!rail.at_goal(2. * 108.));
        assert!(rail.at_goal(2. * 109.));
        assert!(rail.at(2. * 199.).is_none());
    }

    #[test]
    fn a_rotation_between_points_is_slerped() {
        let mut rail = straight(3);
        rail.points[1].rotation = [0., std::f32::consts::FRAC_PI_2, 0.];
        let f = rail.at(1.).unwrap();
        let half = rotate_xyz([0., std::f32::consts::FRAC_PI_4, 0.]);
        for (row, want) in f.matrix.iter().zip(&half).take(3) {
            for (v, w) in row.iter().zip(want).take(3) {
                assert!((v - w).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn the_camera_trails_240_behind_on_a_straight_rail() {
        let rail = straight(100);
        let mut cam = Camera::default();
        let mut view = cam.update(&rail, &rail.at(100.).unwrap(), 1.);
        for p in 101..110 {
            view = cam.update(&rail, &rail.at(p as f32).unwrap(), 1.);
        }
        let look = rail.at(109.).unwrap().position;
        assert_eq!(view.look, look);
        assert!(
            (view.eye[2] - (look[2] - 240.)).abs() < 1.5,
            "{:?}",
            view.eye
        );
        assert_eq!(view.up, [0., -1., 0.]);
    }

    #[test]
    fn distances_map_to_positions() {
        let rail = straight(10);
        assert_eq!(rail.position_at_distance(25.), Some([0., 0., 25.]));
        assert_eq!(rail.position_at_distance(-1.), None);
    }
}
