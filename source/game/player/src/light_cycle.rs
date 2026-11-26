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
    /// The rider's commands' motions (TRPLAYER slot 39, FUN_140403550):
    /// 0x191 swings 0xb8, or 0xb5 when the command manager's +0xb50 is
    /// below zero; 0x192 swings 0xbc, or 0xbb below zero; 0x193 plays 0xbd
    /// and 0x19a plays 0xbe.
    pub const SWING: u16 = 0xb8;
    pub const SWING_LEFT: u16 = 0xb5;
    pub const SWEEP: u16 = 0xbc;
    pub const SWEEP_LEFT: u16 = 0xbb;
    pub const THIRD: u16 = 0xbd;
    pub const FOURTH: u16 = 0xbe;
    /// The command motions, in the kit beside the leans.
    pub const COMMANDS: [u16; 6] = [SWING, SWING_LEFT, SWEEP, SWEEP_LEFT, THIRD, FOURTH];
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

/// The rider's button rows (FUN_1403db140(obj, 9) -> FUN_1404060e0 case 9,
/// table 0x1405cc4c8 of (command, selector)): 0x193 on selector 1, 0x192
/// on 3 (Square), 0x191 on 4 (Cross). [I] Selector 1 is read as the Jump
/// button, the one face button left.
pub const BUTTON_ROWS: [(u16, u8); 3] = [(0x193, 1), (0x192, 3), (0x191, 4)];

/// The motion command `command` plays (TRPLAYER slot 39, FUN_140403550);
/// `side` is the command manager's +0xb50: the stick's x (FUN_1403b2340
/// writes it with the y, and the slot-37 move FUN_1404034b0 scales by it;
/// T880).
pub fn command_motion(command: u16, side: f32) -> Option<u16> {
    match command {
        0x191 if side < 0. => Some(motion::SWING_LEFT),
        0x191 => Some(motion::SWING),
        0x192 if side < 0. => Some(motion::SWEEP_LEFT),
        0x192 => Some(motion::SWEEP),
        0x193 => Some(motion::THIRD),
        0x19a => Some(motion::FOURTH),
        _ => None,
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
    /// +0x28: the share of last tick's forward speed an obj+0x6c8 bit 7
    /// object keeps (FUN_1404215d0; the enemy riders).
    pub object_keep: f32,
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

    /// TRPLAYER slot 4: a taken prompt turns `yaw` by 90 degrees once. The
    /// exe turns the engine facing by -π/2 for the left prompt; `yaw` is the
    /// room's (π minus the engine's), so left adds a quarter turn here.
    pub fn take_turn(&mut self, yaw: f32) -> f32 {
        match self.turn.take() {
            Some(Side::Left) => yaw + SIDE_TURN,
            Some(Side::Right) => yaw - SIDE_TURN,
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

/// The `tr_cy.2ld` turn prompt's task (FUN_14040c4e0 makes it for the
/// missions above; its update LAB_14040c4a0 -> FUN_14040c640). The area's
/// type-7 zones ask for it every frame (FUN_14040c550): `request` bit 0
/// shows the arrows, bit 1 offers the turn; the request is cleared after
/// each update.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Prompt {
    /// [0]: 0 hidden, 1 shown, 2 offered, 3 taken.
    pub state: u8,
    /// [1]: the sides of the last request (bit 0 left, bit 1 right).
    pub mask: u32,
    /// [2]: this frame's request flags.
    pub request: u32,
}

/// What a prompt update asks the HUD to play: `(side, n)` with side 0 left,
/// 1 right and n 0 show, 1 hide, 2 offer, 3 chosen, 4 not chosen
/// (FUN_1405631f0's index into DAT_140608de0).
pub type PromptPlay = (usize, usize);

/// DAT_140608de0: the animation group of `(side, n)`.
pub const PROMPT_GROUPS: [[usize; 5]; 2] = [[4, 5, 2, 1, 3], [9, 10, 7, 6, 8]];

impl Prompt {
    /// FUN_14040c550 for a zone: the sides and either the show or the offer
    /// flag. Several zones in one frame add their flags; the last mask wins.
    pub fn ask(&mut self, mask: u32, show: bool) {
        self.mask = mask;
        self.request |= if show { 1 } else { 2 };
    }

    /// FUN_14040c640 for one frame. `left` / `right` are the frame's fresh
    /// presses of the left (L1, L2) and right (R1, R2) turn buttons
    /// (pad bits 0x4_0000_0000 / 0x8_0000_0000); `free` is the rider's
    /// motion outside 10..=39 (FUN_1403d4880) or obj+0x18c bit 4. Returns
    /// the HUD plays and the side taken (player obj+0xe18).
    pub fn update(
        &mut self,
        left: bool,
        right: bool,
        free: bool,
    ) -> (Vec<PromptPlay>, Option<Side>) {
        let mut plays = Vec::new();
        let mut taken = None;
        let sides = |mask: u32| (0..2).filter(move |s| mask & (1 << s) != 0);
        if self.request & 2 != 0 {
            if self.state < 2 {
                plays.extend(sides(self.mask).map(|s| (s, 2)));
                self.state = 2;
            }
            if self.state == 2 && free {
                if left && self.mask & 1 != 0 {
                    plays.push((0, 3));
                    if self.mask & 2 != 0 {
                        plays.push((1, 4));
                    }
                    taken = Some(Side::Left);
                    self.state = 3;
                } else if right && self.mask & 2 != 0 {
                    plays.push((1, 3));
                    if self.mask & 1 != 0 {
                        plays.push((0, 4));
                    }
                    taken = Some(Side::Right);
                    self.state = 3;
                }
            }
        } else if self.request & 1 != 0 {
            if self.state < 1 {
                // FUN_1405631f0 for both sides with group n 0.
                plays.extend([(0, 0), (1, 0)]);
                self.state = 1;
            }
        } else {
            match self.state {
                1 => plays.extend([(0, 1), (1, 1)]),
                2 => plays.extend([(0, 4), (1, 4)]),
                _ => {}
            }
            self.state = 0;
        }
        self.request = 0;
        (plays, taken)
    }
}

/// FUN_1403d4880: the rider may take a prompt when its motion is outside
/// 10..=39.
pub fn prompt_free(motion: u16) -> bool {
    !(10..=39).contains(&motion)
}
