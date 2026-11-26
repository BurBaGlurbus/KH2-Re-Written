//! The party's warp trail (kn::Friend): the ring of Sora's last places
//! (DAT_140ad6ae0, FUN_1401b3ea0), how long a member has been out of reach
//! (+0xf68) and the warp to one of those places once it has been long
//! enough and nobody can see it go (FUN_1401b7750, FUN_1401b15f0's tail /
//! FUN_1401b8ce0), and the scripts' warp-point calls (10:56, 10:57, 6:13).
//!
//! Places are the engine's (+Y down), as the trail's.

/// The ring's places (DAT_140ad6ae8, 32 of 16 bytes).
pub const POINTS: usize = 32;
/// A new place is taken once Sora is this far (squared) from the last
/// (DAT_1405b3a4c: 2025, 45 units).
pub const STEP2: f32 = 2025.;
/// Frames out of reach before a warp (FUN_1401b7750: +0xf68 >= 0x28).
pub const LOST: i32 = 40;
/// The wait after a warp (+0xf6c = 480.0) and the member's guard frames
/// (FUN_1403d7e40 with DAT_140623bcc, 30).
pub const COOL: f32 = 480.;
pub const GUARD: f32 = 30.;
/// A height apart from Sora past which a member counts as out of reach
/// (FUN_1401b53b0: |+0xe1c| > DAT_140585f00, 400).
pub const HEIGHT: f32 = 400.;
/// The other out-of-reach case (FUN_1401b41a0): Sora more than 250 above
/// (+0xe1c < DAT_1405b3a50, -250) and under 8 across (+0xe3c <
/// DAT_140623bac).
pub const ABOVE: f32 = -250.;
pub const ACROSS: f32 = 8.;
/// Apart in height by this much (DAT_140623c08, 1000), a warp place must lie
/// further round Sora (the dot at most DAT_140623c40, -0.5, not 0).
pub const FAR_HEIGHT: f32 = 1000.;
pub const FAR_DOT: f32 = -0.5;

type Vec3 = [f32; 3];

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn len2(v: Vec3) -> f32 {
    v[0] * v[0] + v[1] * v[1] + v[2] * v[2]
}

/// DAT_140ad6ae0: the ring, its head (+4, -1 empty) and whether the last
/// push took a place (+1).
#[derive(Clone, Debug, PartialEq)]
pub struct Trail {
    pub points: [Vec3; POINTS],
    pub head: i32,
    pub took: bool,
}

impl Default for Trail {
    fn default() -> Self {
        Trail {
            points: [[0.; 3]; POINTS],
            head: -1,
            took: false,
        }
    }
}

impl Trail {
    /// FUN_1401b3e20: emptied for a new room.
    pub fn clear(&mut self) {
        *self = Trail::default();
    }

    /// FUN_1401b3ea0: an empty ring fills with `p`; otherwise `p` is taken
    /// once it is [`STEP2`] from the head. True when it took one.
    pub fn push(&mut self, p: Vec3) -> bool {
        self.took = false;
        if self.head < 0 {
            self.points = [p; POINTS];
            self.head = 0;
            self.took = true;
            return true;
        }
        if len2(sub(p, self.points[self.head as usize])) >= STEP2 {
            self.head = (self.head + 1) & (POINTS as i32 - 1);
            self.points[self.head as usize] = p;
            self.took = true;
        }
        self.took
    }

    /// 10:56 FUN_1401b4f00: `p` is pushed, then every place further than
    /// `radius` from it becomes `p`.
    pub fn invalidate(&mut self, p: Vec3, radius: f32) {
        self.push(p);
        for q in &mut self.points {
            if radius * radius < len2(sub(*q, p)) {
                *q = p;
            }
        }
    }
}

/// A member's part (+0xe18 bits 0 / 15, +0xf68, +0xf6c, +0xf70).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Member {
    /// +0xf68: frames out of reach.
    pub lost: i32,
    /// +0xf6c: the wait after a warp.
    pub cool: f32,
    /// +0xf70: warps since the ring last took a place.
    pub since: i32,
    /// +0xe18 bit 15: 6:13 asked for a warp to the place nearest Sora.
    pub forced: bool,
    /// +0xe18 bit 0: a warp is under way. It lasts while the member cannot
    /// be hit (kn::Friend's +0xb8, FUN_1401b0280 -> FUN_1403d65a0: its 30
    /// guard frames); then bits 0 and 15 clear (FUN_1401b15f0).
    pub warping: bool,
}

/// What a warp place must pass (FUN_1401b3030), the host's part.
pub trait Ground {
    /// The member's box moved to `at` is out of the view (FUN_140185f90
    /// is 0).
    fn unseen(&self, at: Vec3) -> bool;
    /// The member could stand at `at` (FUN_14016fec0 with its probe).
    fn stands(&self, at: Vec3) -> bool;
}

impl Member {
    /// 6:13 FUN_1401b48d0.
    pub fn force(&mut self) {
        self.forced = true;
        self.lost = 1000;
    }

    /// FUN_1401b15f0: the wait runs down a frame.
    pub fn tick(&mut self) {
        if self.cool > 0. {
            self.cool -= 1.;
        }
    }

    /// FUN_1401b53b0 / FUN_1401b41a0's counts for one frame, from Sora's
    /// height less the member's (`dy`, +Y down) and their distance across.
    /// [U] The other counts (obj+0x790 bit 2, Sora's +0x9d8 object, a step
    /// the follow cannot take, FUN_1403b7f10) are not read.
    pub fn count(&mut self, dy: f32, across: f32) {
        if dy.abs() > HEIGHT {
            self.lost += 1;
        }
        if across < ACROSS && dy < ABOVE {
            self.lost += 1;
        }
    }

    /// FUN_1401b3030: the place's box unseen, Sora not on his +0x18c bit 14,
    /// the place not on the far side in height (`dy` × its height from Sora
    /// at most 0) and round Sora from the member (`toward` the member's
    /// way across to Sora, its dot with the place's way across from Sora at
    /// most 0, or -0.5 when [`FAR_HEIGHT`] apart), and ground to stand on.
    fn fits(&self, p: Vec3, sora: Vec3, dy: f32, toward: Vec3, ground: &dyn Ground) -> bool {
        if !ground.unseen(p) {
            return false;
        }
        let d = sub(p, sora);
        if dy * d[1] > 0. {
            return false;
        }
        let dot = toward[0] * d[0] + toward[2] * d[2];
        let limit = if dy.abs() >= FAR_HEIGHT { FAR_DOT } else { 0. };
        dot <= limit && ground.stands(p)
    }

    /// FUN_1401b7750: the ring place to warp to, if any: none with an empty
    /// ring, while the wait runs, under [`LOST`] frames, or while the member
    /// is seen. Asked by 6:13, the fitting place nearest Sora; otherwise
    /// eleven tries every third place from `since` - 4 + `roll` (0..3,
    /// FUN_14019be90(4)). [I] The start is read as the decompile gives it
    /// (+0xf70 with no head added).
    #[allow(clippy::too_many_arguments)]
    pub fn pick(
        &self,
        trail: &Trail,
        seen: bool,
        sora: Vec3,
        dy: f32,
        toward: Vec3,
        roll: u32,
        ground: &dyn Ground,
    ) -> Option<usize> {
        if self.warping || trail.head < 0 || self.cool > 0. || self.lost < LOST || seen {
            return None;
        }
        if self.forced {
            return (0..POINTS)
                .filter(|&k| self.fits(trail.points[k], sora, dy, toward, ground))
                .min_by(|&a, &b| {
                    len2(sub(trail.points[a], sora)).total_cmp(&len2(sub(trail.points[b], sora)))
                });
        }
        let mut k = (self.since - 4 + roll as i32) & (POINTS as i32 - 1);
        for _ in 0..11 {
            if self.fits(trail.points[k as usize], sora, dy, toward, ground) {
                return Some(k as usize);
            }
            k = (k + 3) & (POINTS as i32 - 1);
        }
        None
    }

    /// FUN_1401b8ce0's counts after a warp.
    pub fn warped(&mut self) {
        self.since += 1;
        self.lost = 0;
        self.cool = COOL;
        self.warping = true;
    }

    /// FUN_1401b15f0 while a warp is under way: it ends (bits 0 and 15
    /// clear) once the member can be hit again. True when it ended.
    pub fn settle(&mut self, hittable: bool) -> bool {
        if self.warping && hittable {
            self.warping = false;
            self.forced = false;
            return true;
        }
        false
    }
}
