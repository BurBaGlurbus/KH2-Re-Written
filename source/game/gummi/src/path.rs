//! An enemy's path (gb::PATH, script table 2) and an enemy on it
//! (FUN_140215770's 0x28-byte follower at obj+0x460): a Catmull-Rom curve
//! through the points (FUN_1401ebc30, tangents half the neighbours'
//! difference), walked by distance.

/// A path as the stage file holds it (`data::gummi_stage::Path`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    pub flags: u32,
    pub offset: [f32; 3],
    /// (x, y, z, distance, speed scale).
    pub points: Vec<[f32; 5]>,
    pub ups: Vec<[f32; 3]>,
}

/// DAT_1406239c4: the curve walk's step.
const WALK_STEP: f32 = 0.001;

type V3 = [f32; 3];

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(a: V3, s: f32) -> V3 {
    a.map(|c| c * s)
}

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn length(a: V3) -> f32 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

fn normalized(a: V3) -> V3 {
    let l = length(a);
    if l > 0. { scale(a, 1. / l) } else { a }
}

/// FUN_1401ebc30: the cubic Hermite through `p0`, `p1` with tangents
/// `m0`, `m1` at `t`.
fn hermite(p0: V3, p1: V3, m0: V3, m1: V3, t: f32) -> V3 {
    let (t2, t3) = (t * t, t * t * t);
    let a = scale(p0, (t3 + t3) - t2 * 3. + 1.);
    let b = scale(p1, t2 * 3. - (t3 + t3));
    let c = scale(m0, (t3 - (t2 + t2)) + t);
    let d = scale(m1, t3 - t2);
    add(add(add(a, b), c), d)
}

/// The Hermite's derivative (FUN_1401eb6e0's second half).
fn hermite_slope(p0: V3, p1: V3, m0: V3, m1: V3, t: f32) -> V3 {
    let t2 = t * t;
    let a = scale(p0, t2 * 6. - t * 6.);
    let b = scale(p1, t * 6. - t2 * 6.);
    let c = scale(m0, (t2 * 3. - t * 4.) + 1.);
    let d = scale(m1, t2 * 3. - (t + t));
    add(add(add(a, b), c), d)
}

impl Path {
    /// The point record `i` (clamped to the last). The exe reads the one
    /// before the first from the bytes before the points: the header's
    /// offset.
    fn place_at(&self, i: i32) -> V3 {
        let n = self.points.len() as i32;
        let i = i.min(n - 1);
        if i < 0 {
            return self.offset;
        }
        let p = self.points[i as usize];
        [p[0], p[1], p[2]]
    }

    /// An up vector; before the first, the bytes before the array: the last
    /// point's z, distance and speed scale.
    fn up_at(&self, i: i32) -> V3 {
        let n = self.ups.len() as i32;
        let i = i.min(n - 1);
        if i < 0 {
            return self.points.last().map_or([0.; 3], |p| [p[2], p[3], p[4]]);
        }
        self.ups[i as usize]
    }

    /// The four records around segment `int(t)` (FUN_1401eb500's loop).
    fn four(&self, t: f32, f: impl Fn(&Self, i32) -> V3) -> [V3; 4] {
        let n = self.points.len() as i32;
        let mut i = t as i32 - 1;
        std::array::from_fn(|_| {
            let k = i.min(n - 1);
            i = k + 1;
            f(self, k)
        })
    }

    fn curve(&self, t: f32, f: impl Fn(&Self, i32) -> V3) -> (V3, V3, V3, V3, f32) {
        let [a, b, c, d] = self.four(t, f);
        let m0 = scale(sub(c, a), 0.5);
        let m1 = scale(sub(d, b), 0.5);
        (b, c, m0, m1, t - (t as i32) as f32)
    }

    /// FUN_1401eb500 plus the offset (FUN_1401eb1c0).
    pub fn place(&self, t: f32) -> V3 {
        let (p0, p1, m0, m1, f) = self.curve(t, Self::place_at);
        add(hermite(p0, p1, m0, m1, f), self.offset)
    }

    /// FUN_1401eb6e0: the unit tangent.
    pub fn direction(&self, t: f32) -> V3 {
        let (p0, p1, m0, m1, f) = self.curve(t, Self::place_at);
        normalized(hermite_slope(p0, p1, m0, m1, f))
    }

    /// FUN_1401eba00: the up vector, on the same curve through the ups.
    pub fn up(&self, t: f32) -> V3 {
        let (p0, p1, m0, m1, f) = self.curve(t, Self::up_at);
        hermite(p0, p1, m0, m1, f)
    }

    /// FUN_1401eb460: the speed scale, straight between the points.
    pub fn speed_scale(&self, t: f32) -> f32 {
        let n = self.points.len();
        let i = (t as usize).min(n.saturating_sub(1));
        let (a, b) = (
            self.points.get(i).map_or(1., |p| p[4]),
            self.points.get(i + 1).map_or(1., |p| p[4]),
        );
        (b - a) * (t - (t as i32) as f32) + a
    }

    /// FUN_1401ef650: the curve parameter at `distance`, and false once the
    /// last segment is reached (the path's end).
    pub fn param(&self, distance: f32) -> (f32, bool) {
        let n = self.points.len() as i32;
        let dist = |i: i32| self.points.get(i.max(0) as usize).map_or(0., |p| p[3]);
        let (mut lo, mut hi) = (1, n - 1);
        if 1 < hi {
            while lo < hi {
                let mid = (hi + lo) / 2;
                let mut next = mid + 1;
                if distance < dist(mid) {
                    hi = mid;
                    next = lo;
                }
                lo = next;
            }
        }
        let seg = lo - 1;
        if seg == n - 2 || n < 2 {
            return (seg.max(0) as f32, false);
        }
        if self.flags & 2 == 0 {
            let f = (distance - dist(seg)) / (dist(lo) - dist(seg));
            return (seg as f32 + f, true);
        }
        // Along the curve: chords of WALK_STEP from the segment's start.
        let mut walked = dist(seg);
        let mut previous = self.place(seg as f32);
        let mut s = WALK_STEP;
        let mut f = 0.;
        while s <= 1. {
            let here = self.place(seg as f32 + s);
            walked += length(sub(here, previous));
            previous = here;
            f = s;
            if distance < walked {
                break;
            }
            s += WALK_STEP;
            f = 0.;
        }
        if 1. <= s {
            f = 1.;
        }
        (seg as f32 + f, true)
    }
}

/// An enemy on a path (obj+0x460, FUN_140215770).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Follower {
    pub path: usize,
    /// +0..+0xc and +0x18: the formation offset, turned by the path's frame
    /// (FUN_1402157e0).
    pub offset: V3,
    pub offset_on: bool,
    /// +0x1a: steps taken; +0x1c the distance looked up; +0x20 the
    /// distance run.
    steps: u16,
    looked: f32,
    run: f32,
}

impl Follower {
    pub fn new(path: usize, offset: V3) -> Self {
        Follower {
            path,
            offset,
            offset_on: true,
            ..Default::default()
        }
    }

    /// FUN_140214e90 / FUN_1402158e0 for a frame at `speed`: the place on
    /// the path (its frame), its direction and up, or `None` at the path's
    /// end.
    pub fn step(&mut self, path: &Path, speed: f32) -> Option<(V3, V3, V3)> {
        let (t, going) = path.param(self.looked);
        if !going {
            return None;
        }
        let mut at = path.place(t);
        let dir = path.direction(t);
        let up = path.up(t);
        if self.offset_on {
            // FUN_1401404c0's frame from up and the direction.
            let x = normalized([
                up[1] * dir[2] - up[2] * dir[1],
                up[2] * dir[0] - up[0] * dir[2],
                up[0] * dir[1] - up[1] * dir[0],
            ]);
            let y = [
                dir[1] * x[2] - dir[2] * x[1],
                dir[2] * x[0] - dir[0] * x[2],
                dir[0] * x[1] - dir[1] * x[0],
            ];
            let o = self.offset;
            at = add(
                at,
                add(add(scale(x, o[0]), scale(y, o[1])), scale(dir, o[2])),
            );
        }
        // FUN_140213ee0 at a frame time of 1: every other step the run
        // grows by twice the speed, and the distance looked up is the mean
        // of the old and the new.
        let scaled = speed * path.speed_scale(t);
        if self.steps & 1 == 0 {
            self.run += scaled + scaled;
            self.looked = (self.run + self.looked) * 0.5;
        } else {
            self.looked = self.run;
        }
        self.steps = self.steps.wrapping_add(1);
        Some((at, dir, up))
    }
}
