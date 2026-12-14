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
//! [U] The card's hover (FUN_140540470) is not carried out: the card keeps
//! Sora's fall. DICEBLOW (0x2d), the blow's landing motions (FUN_140422520,
//! 8..11) and motion 7 are not played.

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
    },
}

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
            Mode::Card { inertia, drag } => Some((inertia, drag)),
            Mode::Dice { .. } => None,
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
        };
        assert_eq!(card.jump_velocity([2., 4.]), None);
        assert_eq!(card.ease(), Some((0.9, 0.8)));
    }
}
