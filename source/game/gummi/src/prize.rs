//! The prizes a destroyed enemy drops (FUN_14020d560 makes them from a pool;
//! FUN_14020e260 runs each one): a medal (kind 0) or a heal (kind 2) that
//! flies out, drifts toward the screen, and, once the ship comes near, homes
//! on it and is collected.
//!
//! Places are in the field view's frame (DAT_140aea1a0 +0x40), where the
//! ship's own place is (view +0x80): x and y across the screen, z along the
//! rail. Times are in frames of `dt` (FUN_140154430).

/// The prize's own generator (DAT_140783ca0, times 0x10dcd each draw).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lcg(pub u32);

impl Lcg {
    pub fn draw(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(0x10dcd);
        self.0
    }

    /// A draw as a fraction of 2^32 (DAT_1405b4d30).
    pub fn unit(&mut self) -> f32 {
        self.draw() as f32 * 2.328_306_4e-10
    }
}

impl Default for Lcg {
    /// [I] DAT_140783ca0's first value was not traced.
    fn default() -> Self {
        Lcg(1)
    }
}

/// What a prize is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Kind 0: a medal (FUN_140207c30, the result's +0x12, se997 #71).
    Medal,
    /// Kind 2: a heal (FUN_1401ffc60, se997 #72).
    Heal,
}

impl Kind {
    /// The byte FUN_14020d560 keeps (+0x95).
    pub fn byte(self) -> u8 {
        match self {
            Kind::Medal => 0,
            Kind::Heal => 2,
        }
    }
}

/// The screen box a drifting prize's goal is kept in (FUN_1401e9330 in
/// view modes 0..3: DAT_1405b4e6c / DAT_140623bec, DAT_1405b4e68 /
/// DAT_140623be8).
pub const BOX: [f32; 2] = [180., 140.];
/// The goal's least distance from the centre (DAT_140623be4).
pub const GOAL_MIN: f32 = 100.;
/// The pick-up reach's margin over the ship's own (DAT_1405b3a48).
pub const REACH_MARGIN: f32 = 80.;
/// Within this the homing prize is collected (DAT_140623bcc).
pub const COLLECT: f32 = 30.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prize {
    pub kind: Kind,
    /// +0x94: 0 start, 1 fly out, 2 drift, 3 home, 4 collected, 5 gone.
    pub state: u8,
    /// +0x20: the place, view frame.
    pub at: [f32; 3],
    /// +0x10: the way (unit).
    pub dir: [f32; 3],
    /// +0x8c the speed, +0x90 its fall, +0x88 the time left.
    pub speed: f32,
    pub slow: f32,
    pub time: f32,
    /// +0x9b: it started behind the ship's plane (z < 0).
    pub behind: bool,
    /// +0x96 / +0x97: the tint and the alpha the depth gives.
    pub tint: u8,
    pub alpha: u8,
    /// +0x98: the last byte of its draw point, copied back after each draw
    /// (FUN_14020e260).
    pub look3: u8,
}

/// What a frame did to a prize.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Alive,
    Collected(Kind),
    Gone,
}

/// The ship as a prize sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ship {
    /// The ship's place (view +0x80).
    pub at: [f32; 3],
    /// The camera's eye, view frame (FUN_14019ce40(1) -> FUN_14019cfb0).
    pub eye: [f32; 3],
    /// The HP's +0x48: the blocks' pick-up reach (FUN_140225f40).
    pub reach: f32,
}

fn norm3(v: [f32; 3]) -> ([f32; 3], f32) {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l > 0. {
        ([v[0] / l, v[1] / l, v[2] / l], l)
    } else {
        (v, 0.)
    }
}

impl Prize {
    /// FUN_14020d560: from the enemy's place (view frame), a random way in
    /// the screen's plane (two draws: x from the second, y from the first).
    pub fn new(rng: &mut Lcg, kind: Kind, at: [f32; 3]) -> Self {
        let r1 = rng.unit();
        let r2 = rng.unit();
        let (dir, _) = norm3([2. * r2 - 1., 2. * r1 - 1., 0.]);
        Prize {
            kind,
            state: 0,
            at,
            dir,
            speed: 0.,
            slow: 0.,
            time: 0.,
            behind: false,
            tint: 0xd0,
            alpha: 0x80,
            look3: 0,
        }
    }

    /// The tint and alpha for a depth (FUN_14020e630's / FUN_14020eb70's
    /// tails): tint 0x60 + |z| / 1000 * 112, 0xd0 past 1000; alpha |z| /
    /// 100 * 128, 0x80 past 100.
    fn shade(&mut self) {
        let z = self.at[2].abs();
        self.tint = if z >= 1000. {
            0xd0
        } else {
            ((z / 1000. * 112.) as i32 + 0x60) as u8
        };
        self.alpha = if z >= GOAL_MIN {
            0x80
        } else if z > 0. {
            (z / GOAL_MIN * 128.) as u8
        } else {
            0
        };
    }

    /// FUN_14020e260 for one frame.
    pub fn tick(&mut self, rng: &mut Lcg, ship: &Ship, dt: f32) -> Step {
        if self.state == 0 {
            // Case 0: the time 20 + r * 20; the speed by depth (5 under
            // 100, 40 from 500, 35 per 400 between) times 0.1 + 0.9 r, its
            // fall a tenth of it.
            self.state = 1;
            self.time = rng.unit() * 20. + 20.;
            let z = self.at[2].abs();
            let base = if z < 100. {
                5.
            } else if z < 500. {
                (z - 100.) / 400. * 35. + 5.
            } else {
                40.
            };
            self.speed = (rng.unit() * 0.9 + 0.1) * base;
            self.slow = self.speed * 0.1;
            self.behind = self.at[2] < 0.;
        }
        match self.state {
            1 => self.fly_out(ship, dt),
            2 => self.drift(ship, dt),
            3 => self.home(ship, dt),
            _ => {}
        }
        match self.state {
            4 => {
                self.state = 5;
                Step::Collected(self.kind)
            }
            5 => Step::Gone,
            _ => Step::Alive,
        }
    }

    fn step_at(&mut self, dt: f32) {
        for k in 0..3 {
            self.at[k] += self.dir[k] * self.speed * dt;
        }
    }

    /// FUN_14020e630: out along its way, slowing; then a goal on the
    /// screen (FUN_1401e9bd0), at least 100 out (FUN_14013fcc0 scales it)
    /// and inside the box (FUN_1401e9330), 40 a frame toward it for 450
    /// frames.
    fn fly_out(&mut self, ship: &Ship, dt: f32) {
        self.step_at(dt);
        self.speed = (self.speed - dt * self.slow).max(0.);
        self.time -= dt;
        if self.time <= 0. {
            self.state = 2;
            self.time = 450.;
            // FUN_1401e9bd0: the prize's x and y times |eye z| / (|z| +
            // |eye z|).
            let (ez, pz) = (ship.eye[2].abs(), self.at[2].abs());
            let f = if ez + pz > 0. { ez / (ez + pz) } else { 0. };
            let mut g = [self.at[0] * f, self.at[1] * f];
            let l = (g[0] * g[0] + g[1] * g[1]).sqrt();
            if l < GOAL_MIN {
                let s = if l > 0. { GOAL_MIN / l } else { 0. };
                g = [g[0] * s, g[1] * s];
            }
            g = [g[0].clamp(-BOX[0], BOX[0]), g[1].clamp(-BOX[1], BOX[1])];
            self.speed = 40.;
            self.dir = norm3([g[0] - self.at[0], g[1] - self.at[1], -self.at[2]]).0;
        }
        self.shade();
    }

    /// FUN_14020eb70: toward the goal, its speed by depth (20 under 100,
    /// rising 20 per 600 to 40); gone once it crosses the ship's plane or
    /// its time runs out; homing once the ship is within reach (x and y
    /// within the blocks' reach + 80, z between -100 and 400), at 15.
    fn drift(&mut self, ship: &Ship, dt: f32) {
        self.step_at(dt);
        let z = self.at[2];
        let d = z.abs();
        self.speed = if d < 100. {
            20.
        } else if d < 700. {
            (d - 100.) / 600. * 20. + 20.
        } else {
            40.
        };
        self.shade();
        let on_side = if self.behind { z < 0. } else { z > 0. };
        if !on_side && z != 0. {
            self.state = 5;
        }
        self.time -= dt;
        if self.time <= 0. {
            self.state = 5;
        }
        let reach = ship.reach + REACH_MARGIN;
        if (ship.at[0] - self.at[0]).abs() < reach
            && (ship.at[1] - self.at[1]).abs() < reach
            && z < 400.
            && z > -100.
        {
            self.state = 3;
            self.speed = 15.;
        }
    }

    /// The homing (case 3): along its way, then the way turned to the ship;
    /// the speed grows a frame at a time to 20; collected within 30.
    fn home(&mut self, ship: &Ship, dt: f32) {
        self.step_at(dt);
        self.speed = (self.speed + dt).min(20.);
        let (dir, l) = norm3([
            ship.at[0] - self.at[0],
            ship.at[1] - self.at[1],
            ship.at[2] - self.at[2],
        ]);
        self.dir = dir;
        if l < COLLECT {
            self.state = 4;
        }
    }
}
