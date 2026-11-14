//! worldmap::ObjCamera (FUN_140397b80 / FUN_140397c70) and the blend every
//! worldmap::Camera shares (FUN_14038eb50 / FUN_14038ebc0). Engine
//! coordinates (Y down), one update per 60 Hz tick (`DAT_140717480` = 1).
type V3 = [f32; 3];

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// FUN_140141ae0(out, a, b, t) = `b * (1 − t) + a * t`.
fn mix(a: V3, b: V3, t: f32) -> V3 {
    [0, 1, 2].map(|i| b[i] * (1. - t) + a[i] * t)
}

fn ease(t: f32) -> f32 {
    // sin(t * π * 0.5) (DAT_140623b78, DAT_140623a4c).
    (t.clamp(0., 1.) * std::f32::consts::PI * 0.5).sin()
}

/// Eye and target offsets from the cursor (0x1407490f0 / 0x1407490e0).
pub const EYE: V3 = [0., -2300., -3000.];
pub const TARGET: V3 = [0., -500., 0.];
/// Near The World That Never Was symbol (0x140749110 / 0x140749100).
pub const EH_EYE: V3 = [0., -790., -8580.];
pub const EH_TARGET: V3 = [0., -1760., -3180.];
/// Far south (0x140749120): the eye offset the cursor's depth blends to.
pub const SOUTH_EYE: V3 = [0., -2500., -2000.];
/// +0x88: 65 degrees, times `DAT_1405b15b4` (π / 180).
pub const FOV_DEGREES: f32 = 65.;
/// +0x54: blend length in ticks.
pub const BLEND_TICKS: f32 = 60.;
/// 0x1405c2b88..0x1405c2b94 and `DAT_1405b26e4`.
const SOUTH_RANGE: f32 = 6000.;
const EH_RANGE: f32 = 8000.;
const SOUTH_START: f32 = -8000.;
const SOUTH_LIMIT: f32 = -14000.;
const EH_NEAR: f32 = 5000.;

/// One camera pose (FUN_14019d3d0's eye and target, FUN_14019dde0's fov
/// in radians).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub eye: V3,
    pub target: V3,
    pub fov: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObjCamera {
    /// +0x08 / +0x18 / +0x48: where a blend starts.
    from: Pose,
    /// +0x50 / +0x54.
    elapsed: f32,
    length: f32,
    /// +0x4c bit 0: cleared when another camera slot took over
    /// (FUN_14038ebb0), so the next update blends from the current camera.
    current: bool,
}

impl ObjCamera {
    /// FUN_140397b80: created already current, so it does not blend in.
    pub fn new(now: Pose) -> Self {
        Self {
            from: now,
            elapsed: BLEND_TICKS,
            length: BLEND_TICKS,
            current: true,
        }
    }

    /// FUN_14038ebb0: another camera slot is in use.
    pub fn suspend(&mut self) {
        self.current = false;
    }

    /// FUN_140397c70 then FUN_14038ebc0. `cursor` is the cursor's
    /// position, `eh_symbol` the World That Never Was symbol's position
    /// while that world is open and its record flag bit 1 is clear (else
    /// `None`), `now` the engine camera this tick.
    pub fn update(&mut self, cursor: V3, eh_symbol: Option<V3>, now: Pose) -> Pose {
        let mut p = cursor;
        if p[2] < SOUTH_LIMIT {
            p[2] = SOUTH_LIMIT;
        }
        let (mut eye, target) = match eh_symbol {
            None => (EYE, TARGET),
            Some(s) => {
                let d = (s[0] - p[0]).hypot(s[2] - p[2]);
                let t = ease((d - EH_NEAR) / EH_RANGE);
                (mix(EYE, EH_EYE, t), mix(TARGET, EH_TARGET, t))
            }
        };
        if p[2] < SOUTH_START {
            let t = ease((p[2] - SOUTH_LIMIT) / SOUTH_RANGE);
            eye = mix(eye, SOUTH_EYE, t);
        }
        let mut goal = Pose {
            eye: add(p, eye),
            target: add(p, target),
            fov: FOV_DEGREES.to_radians(),
        };
        // FUN_14038ebc0.
        if !self.current {
            self.from = now;
            // The re-initialisation also takes the engine's current fov.
            goal.fov = now.fov;
            self.elapsed = 0.;
        }
        let mut out = goal;
        if self.elapsed < self.length {
            self.elapsed += 1.;
            if self.elapsed < self.length {
                let s = (self.elapsed / self.length * std::f32::consts::FRAC_PI_2).sin();
                out.eye = mix(goal.eye, self.from.eye, s);
                out.target = mix(goal.target, self.from.target, s);
            }
        }
        self.current = true;
        out
    }
}

/// worldmap::LockOnCamera (camera slot 1): created by FUN_1405635d0 when the
/// cursor locks on, updated by FUN_1405636c0 while its target holds. Its
/// object (0x78 bytes) has no field of view: the engine's stays.
#[derive(Clone, Debug, PartialEq)]
pub struct LockOnCamera {
    from: Pose,
    elapsed: f32,
    /// +0x54 = 30.0.
    length: f32,
    /// +0x4c bit 0, clear at creation: the first update blends from the
    /// camera in use.
    current: bool,
}

impl Default for LockOnCamera {
    fn default() -> Self {
        Self {
            from: Pose {
                eye: [0.; 3],
                target: [0.; 3],
                fov: 0.,
            },
            elapsed: 0.,
            length: crate::cursor::lock_camera::BLEND_TICKS,
            current: false,
        }
    }
}

impl LockOnCamera {
    /// FUN_14038ebb0: a higher camera slot is in use.
    pub fn suspend(&mut self) {
        self.current = false;
    }

    /// FUN_1405636c0 then FUN_14038ebc0: `cursor` the cursor's position,
    /// `target` the held target's centre, `now` the engine camera.
    pub fn update(&mut self, cursor: V3, target: V3, now: Pose) -> Pose {
        let (eye, look) = crate::cursor::lock_camera::goal(cursor, target);
        if !self.current {
            self.from = now;
            self.elapsed = 0.;
        }
        let mut out = Pose {
            eye,
            target: look,
            fov: now.fov,
        };
        if self.elapsed < self.length {
            self.elapsed += 1.;
            if self.elapsed < self.length {
                let s = (self.elapsed / self.length * std::f32::consts::FRAC_PI_2).sin();
                out.eye = mix(eye, self.from.eye, s);
                out.target = mix(look, self.from.target, s);
            }
        }
        self.current = true;
        out
    }
}

/// worldmap::CloseUpCamera offsets per landing menu mode (0x140748718 /
/// 728 / 738): screen x and y and a distance scale. The two-row menu uses
/// the first, the grid the second, the episode list the third.
pub const CLOSE_UP: [[f32; 3]; 3] = [[0., 0., 1.], [-120., 40., 1.3], [200., 0., 1.2]];
/// +0x58 (DAT_140748d70 / d74): 65 degrees, 105 for The World That Never
/// Was symbol.
pub const CLOSE_UP_FOV: f32 = 1.134_464;
pub const CLOSE_UP_FOV_EH: f32 = 1.832_595_7;

/// FUN_140396b80: the close-up of an object whose kind-7 shape has this
/// world centre, radius and height. The view runs along (0, −height,
/// −radius) at that length times the scale; the target moves by the screen
/// offset at `focal` (the current camera's projection distance, +0x40)
/// and the eye keeps the object's x.
pub fn close_up(centre: V3, radius: f32, height: f32, offset: [f32; 3], focal: f32) -> Pose {
    let d = [0., -height, -radius];
    let len = (d[1] * d[1] + d[2] * d[2]).sqrt();
    let n = if len != 0. { d.map(|v| v / len) } else { d };
    let k = len * offset[2] / focal;
    let target = add(centre, [k * offset[0], k * offset[1], 0.]);
    let mut eye = add(target, n.map(|v| v * len * offset[2]));
    eye[0] -= k * offset[0];
    Pose {
        eye,
        target,
        fov: CLOSE_UP_FOV,
    }
}

/// worldmap::EventCamera (FUN_140394150, update FUN_140394460): from the
/// current camera to `target` seen from `target + offset` over `frames`.
/// The eye runs a cubic Bézier whose inner points sit at 0.2 and 0.95 of
/// the straight line (DAT_1405aaa3c / DAT_1405b1c74); the view direction
/// turns linearly from the old one to −offset.
#[derive(Clone, Debug, PartialEq)]
pub struct EventCamera {
    eye: [V3; 4],
    from_direction: V3,
    to_direction: V3,
    time: f32,
    frames: f32,
    fov: f32,
}

impl EventCamera {
    pub fn new(now: Pose, target: V3, offset: V3, frames: f32) -> Self {
        let p3 = add(target, offset);
        let p0 = now.eye;
        Self {
            eye: [p0, mix(p3, p0, 0.2), mix(p3, p0, 0.95), p3],
            from_direction: [0, 1, 2].map(|i| now.target[i] - now.eye[i]),
            to_direction: offset.map(|v| -v),
            time: 0.,
            frames,
            fov: now.fov,
        }
    }

    /// One tick (FUN_140394460 then FUN_14038ebc0 with no blend).
    pub fn update(&mut self) -> Pose {
        if self.time < self.frames {
            self.time = (self.time + 1.).min(self.frames);
        }
        let t = if self.frames > 0. {
            (self.time / self.frames).min(1.)
        } else {
            1.
        };
        let u = 1. - t;
        let [p0, p1, p2, p3] = self.eye;
        let eye = [0, 1, 2].map(|i| {
            u.powf(3.) * p0[i]
                + 3. * u.powf(2.) * t * p1[i]
                + 3. * u * t.powf(2.) * p2[i]
                + t.powf(3.) * p3[i]
        });
        let d = mix(self.to_direction, self.from_direction, t);
        Pose {
            eye,
            target: add(eye, d),
            fov: self.fov,
        }
    }

    pub fn done(&self) -> bool {
        self.time >= self.frames
    }
}
