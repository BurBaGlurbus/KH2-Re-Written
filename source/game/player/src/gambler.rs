//! The Gambler's modes on Sora (Luxord B_EX150, the Gambler Nobody M_EX950):
//! `Ts::ACTION_DICE` (0x2b) and `Ts::ACTION_CARD` (0x2e), which their
//! scripts start on him (6:27 / 6:29) while he wears the die or card body.
//!
//! - **DICE** (vtable 0x1405cd1d8). Its move (slot +0x40, FUN_14053b520) is
//!   the move request scaled by the dice spec's first number
//!   (DAT_142b59378). Its Jump press (slot +0x48, FUN_14053b6f0) is the
//!   ground jump (FUN_1404222e0, then FUN_1403cbb00) with the request's
//!   speed (the request's fourth word) scaled by the fourth number
//!   (DAT_140787a04); the arc goes on in `Ts::ACTION_DICEJUMP` (0x2c), whose
//!   Jump slot is empty (FUN_1404092b0): no Aerial Dodge.
//! - **CARD** (vtable 0x1405cd2e8). Its jump slots (+0x18, +0x20) and its
//!   Jump press (+0x48) are empty. Its move (FUN_14053b7f0) eases toward the
//!   request through FUN_1403b7ad0 with the card spec's fourth number as the
//!   inertia (+0xae8) and 1 − the fifth (+0xaec) as the drag, then
//!   FUN_140540470 holds it the sixth number (+0xaf0) above the floor,
//!   moving up or down at most the seventh (+0xaf4) per tick.
//!
//! The hover (FUN_140540470, `Mode::hover_step`) casts a floor ray from
//! 200 above the feet to 10200 below (the floor collision of +0x740 bits
//! 3..6); with no floor the height counts as 10000. When the height is
//! more than `dt × rate + 10` off the sixth number, the step's vertical move
//! is `dt × rate` toward it. The move is otherwise flat, so the card holds a
//! band around that height with no fall.
//!
//! [I] The rewrite solves the hovering card as an airborne body that never
//! lands, since the exe's ground solve would hold it on the floor; which
//! solver flags CARD's mode sets was not traced.
//!
//! DICEBLOW (0x2d, vtable 0x1405cd288) is mode 4 with the die's exits: its
//! flight (FUN_140422780), land (FUN_140422700) and Jump press (Aerial
//! Dodge, FUN_1403cb9f0) are mode 4's; its jump slots go on in DICEJUMP
//! and its +0x30 slot back to DICE. DICE's +0x38 slot (FUN_140422520) is
//! the ground mode's idle picker (motions 8..11). [I] The rewrite keeps the
//! Gambler's mode beside the action, so a blown die flies and lands as
//! mode 4 and keeps the die's moves after it, which is taken to be the
//! same.

/// The mode a Gambler's script put Sora in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Dice {
        /// DAT_142b59378: the move request's scale.
        move_scale: f32,
        /// DAT_140787a04: the Jump press's speed scale.
        blow_scale: f32,
    },
    Card {
        /// +0xae8.
        inertia: f32,
        /// 1 − +0xaec.
        drag: f32,
        /// +0xaf0: the height held above the floor.
        height: f32,
        /// +0xaf4: the vertical move's rate.
        rate: f32,
    },
}

/// FUN_140540470's ray: from this far above the feet (DAT_140601298) ...
pub const HOVER_RAY_UP: f32 = 200.;
/// ... to this far below them (DAT_1406012a0).
pub const HOVER_RAY_DOWN: f32 = 10200.;
/// The height when the ray finds no floor (DAT_1405b22e4).
pub const HOVER_NO_FLOOR: f32 = 10000.;
/// The band's slack beyond one step (DAT_140623b58).
pub const HOVER_SLACK: f32 = 10.;

impl Mode {
    /// The scale of the ground move request.
    pub fn move_scale(self) -> f32 {
        match self {
            Mode::Dice { move_scale, .. } => move_scale,
            Mode::Card { .. } => 1.,
        }
    }

    /// The Jump press's horizontal velocity for `velocity` (the request),
    /// or None when the mode has no jump.
    pub fn jump_velocity(self, velocity: [f32; 2]) -> Option<[f32; 2]> {
        match self {
            Mode::Dice { blow_scale, .. } => Some(velocity.map(|v| v * blow_scale)),
            Mode::Card { .. } => None,
        }
    }

    /// The eased move's inertia and drag, when the mode always eases.
    pub fn ease(self) -> Option<(f32, f32)> {
        match self {
            Mode::Card { inertia, drag, .. } => Some((inertia, drag)),
            Mode::Dice { .. } => None,
        }
    }

    /// The held height and its rate, for the card.
    pub fn hover(self) -> Option<(f32, f32)> {
        match self {
            Mode::Card { height, rate, .. } => Some((height, rate)),
            Mode::Dice { .. } => None,
        }
    }

    /// FUN_140540470's vertical move over one step of `dt` (Y up), for the
    /// feet at `feet` and the floor the ray found (`floor`, Y up).
    pub fn hover_step(self, feet: f32, floor: Option<f32>, dt: f32) -> f32 {
        let Some((height, rate)) = self.hover() else {
            return 0.;
        };
        let above = floor
            .map(|f| feet - f)
            .filter(|h| *h <= HOVER_RAY_DOWN)
            .unwrap_or(HOVER_NO_FLOOR);
        let step = dt * rate;
        let off = above - height;
        if off.abs() <= step + HOVER_SLACK {
            0.
        } else if off >= 0. {
            -step
        } else {
            step
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dice_blow_scales_the_request_and_card_has_no_jump() {
        let dice = Mode::Dice {
            move_scale: 0.,
            blow_scale: 3.5,
        };
        assert_eq!(dice.move_scale(), 0.);
        assert_eq!(dice.jump_velocity([2., -4.]), Some([7., -14.]));
        let card = Mode::Card {
            inertia: 0.9,
            drag: 0.8,
            height: 50.,
            rate: 3.,
        };
        assert_eq!(card.jump_velocity([2., 4.]), None);
        assert_eq!(card.ease(), Some((0.9, 0.8)));
        // Luxord's card: 50 above the floor at 3, sampled every 2 frames.
        assert_eq!(card.hover_step(100., Some(100.), 2.), 6.);
        assert_eq!(card.hover_step(136., Some(100.), 2.), 0.);
        assert_eq!(card.hover_step(170., Some(100.), 2.), -6.);
        assert_eq!(card.hover_step(100., None, 2.), -6.);
        assert_eq!(dice.hover_step(100., Some(100.), 2.), 0.);
    }
}
