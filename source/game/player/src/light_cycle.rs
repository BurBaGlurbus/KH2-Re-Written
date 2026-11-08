//! Space Paranoids' Light Cycle: `YS::TRPLAYER` (FUN_140403680, object
//! 0x5f5 P_EX100_TR_LIGHTCYCLE) in `YS::ACTION_LIGHTCYCLE` (action 0x17).
//!
//! The rider's movement block is PRTY record 54 (walk 12, run 50). The move
//! request takes only the stick's sign along X (TRPLAYER slot 37,
//! FUN_1404034b0): a sideways unit at walk speed. Each tick the action adds
//! the run speed forward (FUN_1404216e0) and its velocity keeps 0.8 of the
//! last forward speed (FUN_1404215d0), turned by the facing. The HUD's left
//! and right prompts turn the facing by 90 degrees at once (TRPLAYER slot 4,
//! FUN_1404030c0). A head-on wall ends the ride.

/// The rider's motions: the start (0x2c), straight (0), leaning left (0x97)
/// and right (0x98), and the crash (0x1e, slot 22).
pub mod motion {
    pub const START: u16 = 0x2c;
    pub const STRAIGHT: u16 = 0;
    pub const LEAN_LEFT: u16 = 0x97;
    pub const LEAN_RIGHT: u16 = 0x98;
    pub const CRASH: u16 = 0x1e;
    /// Motions in which FUN_1404216e0 holds the cycle still.
    pub const STOPPED: [u16; 2] = [0x10, 0x2c];
    /// Motions in which a glancing wall is fatal (0x1f, 0x20 and the hit
    /// reactions 0x8c..=0x96, FUN_1403d48d0).
    pub fn fragile(m: u16) -> bool {
        matches!(m, 0x1f | 0x20 | 0x8c..=0x96)
    }
}

/// The missions whose area load starts the ride (FUN_1403fc530 → FUN_14040c4e0):
/// TR02_MS102A, TR02_MS102B and TR02_MS102_FREE, registered by tr02's battle
/// programs (ARD op 0x15). Their spawn groups (`b_99`, `b_97`) place object
/// 0x5f5 itself, which FUN_1403df930 hands the player factory.
pub const MISSIONS: [u32; 3] = [0x32, 0x33, 0x34];

/// The player object of a place: the Light Cycle's rider when one of its
/// missions runs, else `memt`'s.
pub fn place_player(memt: u16, missions: impl IntoIterator<Item = u32>) -> u16 {
    if missions.into_iter().any(|m| MISSIONS.contains(&m)) {
        crate::player_class::object::LIGHT_CYCLE as u16
    } else {
        memt
    }
}

/// The lean motions blend over 12 (`DAT_140623bbc`).
pub const LEAN_BLEND: f32 = 12.;
/// FUN_1404215d0's share of last tick's forward speed kept (`DAT_140585c7c`,
/// 0.8) for the player; PRTY +0x28 (0.95) for obj+0x6c8 bit 7 objects.
pub const KEEP: f32 = 0.8;
/// A wall whose push meets the facing at more than 150 degrees is head-on
/// (`DAT_1405d4fe4`, -0.866).
pub const HEAD_ON: f32 = -0.866;
/// TRPLAYER slot 4's turns (`DAT_1405b2e48` = -π/2 for the left prompt,
/// `DAT_140623ab0` = +π/2 for the right).
pub const SIDE_TURN: f32 = std::f32::consts::FRAC_PI_2;

/// PRTY record 54's speeds (FUN_1403e9590(0x36), cached in DAT_142af7bc8).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    /// +0x00: the sideways speed.
    pub walk: f32,
    /// +0x04: the forward speed.
    pub run: f32,
}

/// Which prompt the HUD took (player obj+0xe18: 1 left, 2 right).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// What a tick's wall contact did (the crash test in FUN_1404216e0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Contact {
    None,
    /// Along a wall: nothing happens.
    Graze,
    /// Head-on, or glancing during a fragile motion: the ride ends
    /// (FUN_1403cae60 "dead_crash", FUN_1403d3f10 → slot 22).
    Crash,
}

/// The ride's state: the forward speed (obj+0x28) and a prompt taken.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cycle {
    pub speed: f32,
    pub turn: Option<Side>,
    pub crashed: bool,
}

impl Cycle {
    /// FUN_140421c40 (the action's enter): the forward speed is the run
    /// speed.
    pub fn start(t: &Tuning) -> Self {
        Self {
            speed: t.run,
            ..Self::default()
        }
    }

    /// TRPLAYER slot 4: a taken prompt turns `yaw` by 90 degrees once.
    pub fn take_turn(&mut self, yaw: f32) -> f32 {
        match self.turn.take() {
            Some(Side::Left) => yaw - SIDE_TURN,
            Some(Side::Right) => yaw + SIDE_TURN,
            None => yaw,
        }
    }

    /// FUN_1404216e0 then FUN_1404215d0 over `dt`: the local move vector
    /// (x sideways, z forward) from the stick's sign `side` (None centred),
    /// the forward speed's ease, and the world displacement for facing
    /// `yaw`. Returns the displacement and the lean motion.
    pub fn step(
        &mut self,
        side: Option<f32>,
        motion: u16,
        yaw: f32,
        dt: f32,
        t: &Tuning,
    ) -> ([f32; 3], u16) {
        if motion::STOPPED.contains(&motion) || self.crashed {
            self.speed = 0.;
            return ([0.; 3], motion::STRAIGHT);
        }
        let (x, lean) = match side {
            Some(s) if s < 0. => (-t.walk, motion::LEAN_LEFT),
            Some(_) => (t.walk, motion::LEAN_RIGHT),
            None => (0., motion::STRAIGHT),
        };
        // FUN_1404215d0: keep KEEP of last tick's forward speed.
        let z = t.run + (self.speed - t.run) * KEEP;
        self.speed = z;
        let (s, c) = yaw.sin_cos();
        let world = [x * c + z * s, 0., -x * s + z * c];
        (world.map(|v| v * dt), lean)
    }

    /// The crash test: `push` is the map's push-back this tick (the wall
    /// contact vector obj+0xa78), `facing` the unit facing.
    pub fn contact(push: [f32; 2], facing: [f32; 2], motion: u16) -> Contact {
        let len = push[0].hypot(push[1]);
        if len < 1. {
            return Contact::None;
        }
        let d = (push[0] * facing[0] + push[1] * facing[1]) / len;
        if d < HEAD_ON || motion::fragile(motion) {
            Contact::Crash
        } else {
            Contact::Graze
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: Tuning = Tuning {
        walk: 12.,
        run: 50.,
    };

    #[test]
    fn the_cycle_rides_forward_and_strafes_by_the_sign() {
        let mut c = Cycle::start(&T);
        let (d, lean) = c.step(None, motion::STRAIGHT, 0., 1., &T);
        assert_eq!(lean, motion::STRAIGHT);
        assert!((d[2] - 50.).abs() < 1e-4 && d[0].abs() < 1e-4);
        let (d, lean) = c.step(Some(-0.2), motion::STRAIGHT, 0., 1., &T);
        assert_eq!(lean, motion::LEAN_LEFT);
        assert!((d[0] + 12.).abs() < 1e-4);
        // The start motion holds it still.
        assert_eq!(c.step(None, motion::START, 0., 1., &T).0, [0.; 3]);
        // From standing it eases back toward 50, keeping 0.8.
        let (d, _) = c.step(None, motion::STRAIGHT, 0., 1., &T);
        assert!((d[2] - 10.).abs() < 1e-4);
    }

    #[test]
    fn a_prompt_turns_a_quarter_once() {
        let mut c = Cycle::start(&T);
        c.turn = Some(Side::Right);
        assert!((c.take_turn(0.) - SIDE_TURN).abs() < 1e-6);
        assert_eq!(c.take_turn(1.), 1.);
    }

    #[test]
    fn head_on_crashes_and_along_a_wall_grazes() {
        let f = [0., 1.];
        assert_eq!(Cycle::contact([0., -5.], f, 0), Contact::Crash);
        assert_eq!(Cycle::contact([3., 0.], f, 0), Contact::Graze);
        assert_eq!(Cycle::contact([3., 0.], f, 0x8d), Contact::Crash);
        assert_eq!(Cycle::contact([0.5, 0.], f, 0x8d), Contact::None);
    }
}
