//! What the event's motion records do to an actor between its placements:
//! straight moves (0x47), paths (0x1D/0x1E/0x1F), turns (0x29), alpha fades
//! (0x0E), scale (0x28) and mirroring (0x3A), and the cache clear (0x40)
//! that takes every actor off until its next animation.
//!
//! The executable runs these as tasks that write the entity every update
//! (FUN_1402d6af0, FUN_1402d7850, FUN_1402d06a0, FUN_1402d0380,
//! FUN_1402d05f0); here the same values are worked out for any event frame
//! from the records that started at or before it. Times in frames: the
//! tasks run `frames * 2` ticks of the 60 Hz update, which is `frames`
//! event frames.
use crate::event_camera;
use data::event_script::{CameraKey, Command, SplinePoint};
use std::f32::consts::PI;

/// One timed change to an actor's position or heading, in script order.
#[derive(Clone, Debug, PartialEq)]
enum Step {
    /// 0x02: placed (position as stored, heading `ry` degrees).
    Place {
        frame: i32,
        position: [f32; 3],
        ry: f32,
    },
    /// 0x47: from `from` to `to` over `frames`, heading `ry` at once.
    Move {
        frame: i32,
        from: [f32; 3],
        to: [f32; 3],
        ry: f32,
        frames: i32,
    },
    /// 0x1F: along path `spline` from `start` to `end`.
    Path { start: i32, end: i32, spline: i16 },
    /// 0x29: turns to `ry` (degrees) over `frames`, `down` = direction 1.
    Turn {
        frame: i32,
        ry: f32,
        frames: i32,
        down: bool,
    },
}

impl Step {
    fn start(&self) -> i32 {
        match *self {
            Step::Place { frame, .. } | Step::Move { frame, .. } | Step::Turn { frame, .. } => {
                frame
            }
            Step::Path { start, .. } => start,
        }
    }
}

/// A path: its percent curve (0x1D) and its points (0x1E).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    pub id: i16,
    pub keys: Vec<CameraKey>,
    pub curve: i16,
    pub length: f32,
    pub points: Vec<SplinePoint>,
}

#[derive(Clone, Debug, Default)]
struct ActorSteps {
    id: i16,
    steps: Vec<Step>,
    /// 0x0E: (frame, from, to, frames).
    alphas: Vec<(i32, u8, u8, i32)>,
    /// 0x28 one axis, 0x3A mirror, in frame order. The 0x02 record's scale
    /// word is never read (FUN_1402d0bd0), so placements leave the scale.
    scales: Vec<ScaleStep>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum ScaleStep {
    Axis {
        frame: i32,
        axis: usize,
        from: f32,
        to: f32,
        frames: i32,
    },
    Mirror {
        frame: i32,
        axes: [bool; 3],
    },
}

impl ScaleStep {
    fn frame(&self) -> i32 {
        match *self {
            ScaleStep::Axis { frame, .. } | ScaleStep::Mirror { frame, .. } => frame,
        }
    }
}

/// An actor's pose from the motion records at one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// Position in the space 0x02 uses; None before any placement.
    pub position: Option<[f32; 3]>,
    /// Heading in degrees as 0x02 stores it (`ry`); None before any.
    pub ry: Option<f32>,
    /// Scale x, y, z (negative where mirrored).
    pub scale: [f32; 3],
    /// 0..=1 (0x80 is opaque).
    pub alpha: f32,
}

/// Every actor's motion records.
#[derive(Clone, Debug, Default)]
pub struct ActorMotion {
    actors: Vec<ActorSteps>,
    paths: Vec<Path>,
    /// 0x40 frames.
    cache_clears: Vec<i32>,
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

/// FUN_1403b6f20: an angle wrapped to [-pi, pi].
fn wrap(a: f32) -> f32 {
    let mut a = a % (2. * PI);
    if a > PI {
        a -= 2. * PI;
    } else if a < -PI {
        a += 2. * PI;
    }
    a
}

/// Share of `frames` done at `elapsed` frames (0 frames is done at once).
fn progress(elapsed: f32, frames: i32) -> f32 {
    if frames <= 0 {
        1.
    } else {
        (elapsed / frames as f32).clamp(0., 1.)
    }
}

/// FUN_1402d64a0: the cubic Hermite curve through `p0`, `p1` with tangents
/// `t0`, `t1` [I: the basis is the standard one; its table was not dumped].
fn hermite(p0: [f32; 3], p1: [f32; 3], t0: [f32; 3], t1: [f32; 3], u: f32) -> [f32; 3] {
    let (u2, u3) = (u * u, u * u * u);
    let b = [
        2. * u3 - 3. * u2 + 1.,
        -2. * u3 + 3. * u2,
        u3 - 2. * u2 + u,
        u3 - u2,
    ];
    [0, 1, 2].map(|i| b[0] * p0[i] + b[1] * p1[i] + b[2] * t0[i] + b[3] * t1[i])
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale3(a: [f32; 3], k: f32) -> [f32; 3] {
    a.map(|v| v * k)
}

impl Path {
    /// FUN_1402d7120: the point at `u` (0..1) of segment `seg`.
    fn point(&self, seg: i32, u: f32) -> [f32; 3] {
        let n = self.points.len() as i32;
        let at = |k: i32| self.points[k.rem_euclid(n) as usize];
        let (prev, p0, p1, p2) = (at(seg - 1), at(seg), at(seg + 1), at(seg + 2));
        match self.curve {
            0 => lerp3(p0.position, p1.position, u),
            // Bezier handles as Hermite tangents, times 3 (DAT_1405a9cb8).
            1 => hermite(
                p0.position,
                p1.position,
                scale3(sub(p0.handle_a, p0.position), 3.),
                scale3(sub(p1.position, p1.handle_b), 3.),
                u,
            ),
            // Uniform cubic B-spline (the basis at 0x1405b8fd0..0x1405b9008).
            2 => {
                let (u2, u3) = (u * u, u * u * u);
                let w = [
                    -u3 / 6. + u2 / 2. - u / 2. + 1. / 6.,
                    u3 / 2. - u2 + 2. / 3.,
                    -u3 / 2. + u2 / 2. + u / 2. + 1. / 6.,
                    u3 / 6.,
                ];
                let ps = [prev.position, p0.position, p1.position, p2.position];
                [0, 1, 2].map(|i| (0..4).map(|k| w[k] * ps[k][i]).sum())
            }
            // Catmull-Rom.
            3 => hermite(
                p0.position,
                p1.position,
                scale3(sub(p1.position, prev.position), 0.5),
                scale3(sub(p2.position, p0.position), 0.5),
                u,
            ),
            _ => p0.position,
        }
    }

    /// FUN_1402d66f0: the place `percent` (0..100) along the path and the
    /// heading there (radians), walking each segment in steps of 0.025.
    /// Authoring space (y and z as the cameras store them).
    pub fn at(&self, percent: f32) -> Option<([f32; 3], f32)> {
        const STEP: f32 = 0.025;
        let n = self.points.len() as i32;
        let target = percent.clamp(0., 100.) * self.length / 100.;
        // Bezier paths use every segment; the others keep the first and
        // last points as control points only.
        let (first, last, closed_end) = if self.curve == 1 {
            (0, n - 1, false)
        } else {
            (1, n - 2, true)
        };
        for seg in first..last {
            let (from, to) = (
                self.points[seg as usize].distance,
                self.points[seg as usize + 1].distance,
            );
            let inside = if closed_end {
                from <= target && target <= to
            } else {
                from <= target && target < to
            };
            if !inside {
                continue;
            }
            let mut before = self.point(seg, 0.);
            let mut walked = from;
            let mut u = STEP;
            if target == from {
                let next = self.point(seg, STEP);
                let d = sub(next, before);
                return Some((before, wrap(PI - d[0].atan2(d[2]))));
            }
            while if closed_end { u < 1. } else { u <= 1. } {
                let next = self.point(seg, u);
                let d = sub(next, before);
                let chord = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                if target < walked + chord {
                    let t = (target - walked) / chord;
                    return Some((
                        [0, 1, 2].map(|i| before[i] + d[i] * t),
                        wrap(PI - d[0].atan2(d[2])),
                    ));
                }
                before = next;
                walked += chord;
                u += STEP;
            }
        }
        None
    }
}

fn actor(actors: &mut Vec<ActorSteps>, id: i16) -> &mut ActorSteps {
    let i = match actors.iter().position(|a| a.id == id) {
        Some(i) => i,
        None => {
            actors.push(ActorSteps {
                id,
                ..Default::default()
            });
            actors.len() - 1
        }
    };
    &mut actors[i]
}

impl ActorMotion {
    pub fn new(commands: &[Command]) -> Self {
        let mut m = ActorMotion::default();
        for c in commands {
            match c {
                Command::ActorPosition {
                    position,
                    rotation,
                    actor: id,
                    frame,
                    ..
                } => {
                    actor(&mut m.actors, *id).steps.push(Step::Place {
                        frame: i32::from(*frame),
                        position: *position,
                        ry: rotation[1],
                    });
                }
                Command::Move {
                    actor: id,
                    frame,
                    from,
                    to,
                    rotation,
                    frames,
                    ..
                } => actor(&mut m.actors, *id).steps.push(Step::Move {
                    frame: i32::from(*frame),
                    from: *from,
                    to: *to,
                    ry: rotation[1],
                    frames: i32::from(*frames),
                }),
                Command::Spline {
                    actor: id,
                    start,
                    end,
                    spline,
                } => actor(&mut m.actors, *id).steps.push(Step::Path {
                    start: i32::from(*start),
                    end: i32::from(*end),
                    spline: *spline as i16,
                }),
                Command::Turn {
                    frame,
                    actor: id,
                    direction,
                    frames,
                    angle,
                } => actor(&mut m.actors, *id).steps.push(Step::Turn {
                    frame: i32::from(*frame),
                    // Target yaw pi - angle (FUN_1402d17b0), as 0x02's ry.
                    ry: 180. - angle,
                    frames: i32::from(*frames),
                    down: *direction == 1,
                }),
                Command::Alpha {
                    frame,
                    from,
                    to,
                    frames,
                    actor: id,
                } => actor(&mut m.actors, *id).alphas.push((
                    i32::from(*frame),
                    *from,
                    *to,
                    i32::from(*frames),
                )),
                Command::Scale {
                    frame,
                    actor: id,
                    from,
                    to,
                    frames,
                    axis,
                } => {
                    // Axis 0 is y, 1 z, 2 x (entity +0x34, +0x38, +0x30).
                    let axis = match axis {
                        0 => 1,
                        1 => 2,
                        2 => 0,
                        _ => continue,
                    };
                    actor(&mut m.actors, *id).scales.push(ScaleStep::Axis {
                        frame: i32::from(*frame),
                        axis,
                        from: *from,
                        to: *to,
                        frames: i32::from(*frames),
                    });
                }
                Command::Mirror {
                    frame,
                    actor: id,
                    axes,
                } => actor(&mut m.actors, *id).scales.push(ScaleStep::Mirror {
                    frame: i32::from(*frame),
                    axes: *axes,
                }),
                Command::SplineKeys { id, keys } => m.path(*id).keys = keys.clone(),
                Command::SplinePoints {
                    id,
                    curve,
                    length,
                    points,
                } => {
                    let p = m.path(*id);
                    p.curve = *curve;
                    p.length = *length;
                    p.points = points.clone();
                }
                Command::CacheClear { frame, .. } => m.cache_clears.push(i32::from(*frame)),
                _ => {}
            }
        }
        for a in &mut m.actors {
            a.steps.sort_by_key(Step::start);
            a.scales.sort_by_key(ScaleStep::frame);
            a.alphas.sort_by_key(|x| x.0);
        }
        m.cache_clears.sort_unstable();
        m
    }

    fn path(&mut self, id: i16) -> &mut Path {
        let i = match self.paths.iter().position(|p| p.id == id) {
            Some(i) => i,
            None => {
                self.paths.push(Path {
                    id,
                    ..Default::default()
                });
                self.paths.len() - 1
            }
        };
        &mut self.paths[i]
    }

    /// The last cache clear at or before `frame` and after `since`: the
    /// actor is off from it until its next animation (FUN_1402d8de0).
    pub fn cleared(&self, since: i32, frame: f32) -> bool {
        self.cache_clears
            .iter()
            .any(|&c| c > since && c as f32 <= frame)
    }

    /// A path's place and heading `elapsed` frames into it (FUN_1402d7850:
    /// the percent curve is read at elapsed / 30 seconds), in the actor's
    /// space: (x, -y, -z) of the authoring point.
    fn on_path(&self, spline: i16, elapsed: f32) -> Option<([f32; 3], f32)> {
        let path = self.paths.iter().find(|p| p.id == spline)?;
        if path.points.len() < 2 {
            return None;
        }
        let percent = event_camera::channel(&path.keys, elapsed / 30.);
        let (p, heading) = path.at(percent)?;
        Some(([p[0], -p[1], -p[2]], heading))
    }

    /// Heading (radians) and position after the steps before index `upto`,
    /// evaluated at `frame`.
    fn state(&self, steps: &[Step], upto: usize, frame: f32) -> (Option<[f32; 3]>, Option<f32>) {
        let mut position = None;
        let mut yaw: Option<f32> = None;
        for (i, step) in steps[..upto].iter().enumerate() {
            if step.start() as f32 > frame {
                break;
            }
            match *step {
                Step::Place {
                    position: p, ry, ..
                } => {
                    position = Some(p);
                    yaw = Some(ry.to_radians());
                }
                Step::Move {
                    frame: at,
                    from,
                    to,
                    ry,
                    frames,
                } => {
                    position = Some(lerp3(from, to, progress(frame - at as f32, frames)));
                    yaw = Some(ry.to_radians());
                }
                Step::Path { start, end, spline } => {
                    let elapsed = frame.min(end as f32) - start as f32;
                    if let Some((p, h)) = self.on_path(spline, elapsed) {
                        position = Some(p);
                        yaw = Some(h);
                    }
                }
                Step::Turn {
                    frame: at,
                    ry,
                    frames,
                    down,
                } => {
                    // FUN_1402d17b0: the turn starts from the heading of the
                    // moment it begins.
                    let from = self.state(steps, i, at as f32).1.unwrap_or(0.);
                    let (c, t) = (wrap(from), wrap(ry.to_radians()));
                    let mut d = (t - c).abs();
                    if (c <= t && down) || (c > t && !down) {
                        d = 2. * PI - d;
                    }
                    let k = progress(frame - at as f32, frames);
                    yaw = Some(if k >= 1. {
                        t
                    } else {
                        wrap(c + if down { -d } else { d } * k)
                    });
                }
            }
        }
        (position, yaw)
    }

    /// The pose the motion records give actor `id` at `frame`.
    pub fn pose(&self, id: i16, frame: f32) -> Pose {
        let Some(a) = self.actors.iter().find(|a| a.id == id) else {
            return Pose {
                position: None,
                ry: None,
                scale: [1.; 3],
                alpha: 1.,
            };
        };
        let (position, yaw) = self.state(&a.steps, a.steps.len(), frame);
        // 0x0E: linear on the integer frame, then held (FUN_1402d0380).
        let whole = frame.floor();
        let alpha = a.alphas.iter().rev().find(|x| x.0 as f32 <= whole).map_or(
            0x80 as f32,
            |&(at, from, to, frames)| {
                let end = at + frames;
                if (whole as i32) < end && frames != 0 {
                    let t = (whole - at as f32) / frames as f32;
                    (f32::from(from) + (f32::from(to) - f32::from(from)) * t).trunc()
                } else {
                    f32::from(to)
                }
            },
        );
        let mut scale = [1f32; 3];
        for s in a.scales.iter().take_while(|s| s.frame() as f32 <= frame) {
            match *s {
                ScaleStep::Axis {
                    frame: at,
                    axis,
                    from,
                    to,
                    frames,
                } => scale[axis] = from + (to - from) * progress(frame - at as f32, frames),
                ScaleStep::Mirror { axes, .. } => {
                    for (v, m) in scale.iter_mut().zip(axes) {
                        *v = if m { -v.abs() } else { v.abs() };
                    }
                }
            }
        }
        Pose {
            position,
            ry: yaw.map(f32::to_degrees),
            scale,
            alpha: (alpha / 128.).clamp(0., 1.),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(frame: i16, x: f32, ry: f32) -> Command {
        Command::ActorPosition {
            sub: 0,
            field_02: 0,
            position: [x, 0., 0.],
            rotation: [0., ry, 0.],
            scale: 1.,
            actor: 1,
            frame,
        }
    }

    #[test]
    fn a_move_runs_from_its_start_to_its_end_and_holds() {
        let m = ActorMotion::new(&[
            place(0, 0., 0.),
            Command::Move {
                actor: 1,
                frame: 10,
                from: [100., 0., 0.],
                to: [200., 0., 0.],
                rotation: [0., 90., 0.],
                frames: 20,
                field_2e: 0,
            },
        ]);
        assert_eq!(m.pose(1, 5.).position, Some([0., 0., 0.]));
        assert_eq!(m.pose(1, 20.).position, Some([150., 0., 0.]));
        assert_eq!(m.pose(1, 99.).position, Some([200., 0., 0.]));
        assert!((m.pose(1, 20.).ry.unwrap() - 90.).abs() < 1e-4);
    }

    #[test]
    fn a_turn_goes_the_way_its_direction_says() {
        // From heading 0 to pi - 90 deg = 90 deg: increasing goes +90,
        // decreasing goes the long way round through -90 and 180.
        let up = ActorMotion::new(&[
            place(0, 0., 0.),
            Command::Turn {
                frame: 0,
                actor: 1,
                direction: 0,
                frames: 10,
                angle: 90.,
            },
        ]);
        assert!((up.pose(1, 5.).ry.unwrap() - 45.).abs() < 1e-3);
        assert!((up.pose(1, 10.).ry.unwrap() - 90.).abs() < 1e-3);
        let down = ActorMotion::new(&[
            place(0, 0., 0.),
            Command::Turn {
                frame: 0,
                actor: 1,
                direction: 1,
                frames: 10,
                angle: 90.,
            },
        ]);
        assert!((down.pose(1, 5.).ry.unwrap() + 135.).abs() < 1e-3);
    }

    #[test]
    fn alpha_fades_on_whole_frames_and_holds() {
        let m = ActorMotion::new(&[Command::Alpha {
            frame: 10,
            from: 0,
            to: 0x80,
            frames: 4,
            actor: 1,
        }]);
        assert_eq!(m.pose(1, 0.).alpha, 1.);
        assert_eq!(m.pose(1, 10.).alpha, 0.);
        assert_eq!(m.pose(1, 12.7).alpha, 0.5);
        assert_eq!(m.pose(1, 30.).alpha, 1.);
    }

    #[test]
    fn scale_axes_and_mirrors_fold_in_order() {
        let m = ActorMotion::new(&[
            Command::Scale {
                frame: 0,
                actor: 1,
                from: 0.,
                to: 2.,
                frames: 10,
                axis: 0,
            },
            Command::Mirror {
                frame: 20,
                actor: 1,
                axes: [true, false, false],
            },
        ]);
        assert_eq!(m.pose(1, 5.).scale, [1., 1., 1.]);
        assert_eq!(m.pose(1, 25.).scale, [-1., 2., 1.]);
    }

    #[test]
    fn a_placement_leaves_the_scale() {
        // FUN_1402d0bd0 never reads the 0x02 scale word; most records hold 0.
        let mut record = place(0, 5., 90.);
        if let Command::ActorPosition { scale, .. } = &mut record {
            *scale = 0.;
        }
        let m = ActorMotion::new(&[record]);
        assert_eq!(m.pose(1, 3.).scale, [1., 1., 1.]);
    }

    #[test]
    fn a_linear_path_is_walked_by_length() {
        let point = |x: f32| SplinePoint {
            position: [x, 0., 0.],
            handle_a: [0.; 3],
            handle_b: [0.; 3],
            distance: x,
        };
        let path = Path {
            id: 0,
            keys: Vec::new(),
            curve: 0,
            length: 300.,
            points: vec![point(0.), point(100.), point(200.), point(300.)],
        };
        // Linear paths keep their first and last points as controls.
        let (p, heading) = path.at(50.).unwrap();
        assert!((p[0] - 150.).abs() < 1e-3);
        // Moving +x: heading pi - atan2(1, 0) = pi/2.
        assert!((heading - PI / 2.).abs() < 1e-4);
        assert!(path.at(10.).is_none());
    }
}
