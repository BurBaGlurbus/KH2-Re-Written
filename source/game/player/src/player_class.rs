//! The class the executable builds for the player object (FUN_1403a7cb0).
//!
//! The factory reads the player object's `objentry` id, not the world: the
//! merman (0x3be, P_LM100) is `YS::LMPLAYER`, the Christmas Town object
//! F_NM180 (0x3c8) is `YS::NMPLAYER`, the Light Cycle rider (0x5f5,
//! P_EX100_TR_LIGHTCYCLE) is `YS::TRPLAYER` and the three 100 Acre Wood
//! minigame bodies (0x35b..0x35d) have their own `Ti::` classes. Every other
//! player object is `YS::SORA` (FUN_140405030), so Halloween Town's,
//! Christmas Town's and Space Paranoids' Sora (`memt` objects 693, 2389 and
//! 1622) and lion Sora (650) all keep base Sora's class.
//!
//! The classes differ from `YS::SORA` only in a few `YS::PLAYER` slots (the
//! vtables at 0x1405cba28 SORA, 0x1405cc2b0 LMPLAYER, 0x1405cb1b8 NMPLAYER,
//! 0x1405ca948 TRPLAYER). Sora's own slots carry the Drive form, Limit Form,
//! summon and party-limit rules (init FUN_140405630, update FUN_140404a40,
//! death FUN_140404d60, messages FUN_140405440); the three world classes use
//! the plain `YS::PLAYER` bodies there instead.

/// The executable's class of a player object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    /// `YS::SORA` (FUN_140405030): base Sora, his forms, his world bodies
    /// and lion Sora.
    Sora,
    /// `YS::LMPLAYER` (FUN_140405fa0): merman Sora in Atlantica.
    Merman,
    /// `YS::NMPLAYER` (FUN_1404044d0): the player while he works the
    /// Christmas Town object F_NM180.
    NmObject,
    /// `YS::TRPLAYER` (FUN_140403680): Sora on the Light Cycle.
    LightCycle,
    /// A 100 Acre Wood minigame body (0x35b FUN_14054a4c0, 0x35c
    /// FUN_14054c220, 0x35d FUN_14054dc70); not built here.
    Pooh(u16),
}

/// Lion Sora's kind: P_LK100's objentry +0x57, which FUN_1403df930 hands
/// FUN_1403a7cb0 and FUN_1403a7a40 stores at obj+0xde0.
pub const LION_KIND: u32 = 7;

/// Player object ids FUN_1403a7cb0 tests.
pub mod object {
    pub const MERMAN: u32 = 0x3be;
    pub const NM_OBJECT: u32 = 0x3c8;
    pub const LIGHT_CYCLE: u32 = 0x5f5;
    pub const POOH: [u32; 3] = [0x35b, 0x35c, 0x35d];
    /// The cycle TRPLAYER's init makes and rides (FUN_140402fe0's
    /// FUN_1403b4110(0x654), F_TR140).
    pub const CYCLE: u32 = 0x654;
}

/// `YS::ACTION` table indices (FUN_140409d20, 0x140750d30) the classes start.
pub mod action {
    pub const IDLE: u8 = 0;
    pub const JUMP: u8 = 1;
    /// `YS::ACTION_HANG`: hanging from a ledge (FUN_14040ea20 enters it from
    /// the jump, FUN_1403cb680). Its enter starts camera mode 6.
    pub const HANG: u8 = 2;
    pub const CARPET: u8 = 0xa;
    pub const CARPET_JUMP: u8 = 0x14;
    pub const CARPET_BLOW: u8 = 0x15;
    pub const LION_DASH: u8 = 0x16;
    pub const LIGHT_CYCLE: u8 = 0x17;
    pub const LION_DASH_JUMP: u8 = 0x1a;
    pub const NM_GUN: u8 = 0x1c;
    pub const MERMAN: u8 = 0x1d;
    pub const MERMAN_SWIM: u8 = 0x27;
    pub const MERMAN_DOLPHIN: u8 = 0x28;
    pub const DEAD_SORA: u8 = 0x29;

    /// Each action's flag word (+0xc of the static action objects at
    /// 0x140750950.., which FUN_140409d20 hands out by index). The object's
    /// +0xc names its current action (FUN_1403b4da0 sets it on every
    /// change). Four of the table's entries (0x1e, 0x22..0x24) point at
    /// objects the start-up initialisers build in the data segment, each
    /// writing the whole word: 0x1e `Ti::ACTION_PO_JUMP_PLAYER`
    /// (FUN_140029b60 -> FUN_140554ba0: 0x100 | 0x800), 0x22
    /// `Ti::ACTION_PO_JUMP_TIGGER` and 0x23 `Ti::ACTION_PO_JUMP_ROO`
    /// (FUN_140029bc0 / FUN_140029b80 -> FUN_140554b60: 0x100), 0x24
    /// `Ts::ACTION_TT_BALL_BLOW` (FUN_140029cf0 -> FUN_14053adc0: 0x100 |
    /// 0x81). None of them has [`ZOOM_LOCK`].
    pub const FLAGS: [u32; 0x40] = [
        0x180, 0x181, 0x105, 0x100, 0x1c1, 0x102, 0x100, 0x101, // 0x00
        0x142, 0x101, 0x4012a, 0x103, 0x101, 0x102, 0x311, 0x112, // 0x08
        0x100, 0x4101, 0x4101, 0x902, 0x40123, 0x16b, 0x100, 0x20000, // 0x10
        0x12902, 0x102, 0x101, 0x102, 0x0, 0x18a, 0x900, 0x502, // 0x18
        0x502, 0x542, 0x100, 0x100, 0x181, 0x102, 0x102, 0x102, // 0x20
        0x102, 0x102, 0x100, 0x1900, 0x1901, 0x1941, 0x902, 0x900, // 0x28
        0x100, 0x101, 0x10a, 0x101, 0x10a, 0x50902, 0x102, 0x102, // 0x30
        0x102, 0x10a, 0x802, 0x8900, 0x900, 0x2101, 0x900, 0x901, // 0x38
    ];

    /// Flag 0x8: the move request is three-dimensional (FUN_1403a8fa0), and
    /// the camera's right-stick zoom is held (FUN_1403babf0, read by the
    /// field, first-person, lock-on and hang cameras). The carpet ride and
    /// its blow, merman Sora's float and three world limits
    /// (Ts::ACTION_LIMIT_MULAN, _PETERPAN, _RIKU: 0x32, 0x34, 0x39) have it.
    pub const ZOOM_LOCK: u32 = 0x8;

    /// The current action holds the camera zoom (FUN_1403babf0). An index
    /// past the table's 64 does not.
    pub fn zoom_locked(action: u8) -> bool {
        FLAGS
            .get(usize::from(action))
            .is_some_and(|f| f & ZOOM_LOCK != 0)
    }
}

/// How the class turns the stick into its move request (`YS::PLAYER` slot
/// 37, which fills obj+0x10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Steering {
    /// FUN_1403a8fa0: the camera-relative stick, at walk or run speed by the
    /// run threshold.
    Stick,
    /// FUN_1404043e0: the pad vector as it is (no walk/run split).
    Pad,
    /// FUN_1404034b0: only the stick's sign along X, as a unit left or
    /// right at walk speed; none while it is centred.
    LeftRight,
}

impl Class {
    /// FUN_1403a7cb0's choice for a player object.
    pub fn of_object(object_id: u32) -> Self {
        match object_id {
            object::MERMAN => Self::Merman,
            object::NM_OBJECT => Self::NmObject,
            object::LIGHT_CYCLE => Self::LightCycle,
            id if object::POOH.contains(&id) => Self::Pooh(id as u16),
            _ => Self::Sora,
        }
    }

    /// The kind the class's setup hands FUN_1403a7a40 (obj+0xde0): 8 for
    /// the merman, 0xb for NMPLAYER, 0 for TRPLAYER; `YS::SORA` passes the
    /// form the factory was given (`form`).
    pub fn kind(self, form: u32) -> u32 {
        match self {
            Self::Sora => form,
            Self::Merman => 8,
            Self::NmObject => 0xb,
            Self::LightCycle | Self::Pooh(_) => 0,
        }
    }

    /// The action the class's init starts (`YS::PLAYER` slot 1), when it
    /// starts one: ACTION_LM (FUN_140405b40), ACTION_NMGUN (FUN_140403e80),
    /// ACTION_LIGHTCYCLE (FUN_140402fe0).
    pub fn first_action(self) -> Option<u8> {
        match self {
            Self::Merman => Some(action::MERMAN),
            Self::NmObject => Some(action::NM_GUN),
            Self::LightCycle => Some(action::LIGHT_CYCLE),
            Self::Sora | Self::Pooh(_) => None,
        }
    }

    /// The command menu set the init picks (FUN_1403db140's argument):
    /// 9 for the Light Cycle, 10 for NMPLAYER; the others keep the room's.
    pub fn command_set(self) -> Option<u8> {
        match self {
            Self::LightCycle => Some(9),
            Self::NmObject => Some(10),
            _ => None,
        }
    }

    /// Only `YS::SORA`'s slots run the Drive form, Limit Form, summon and
    /// party-limit rules: the form arrival in init (FUN_140405630), the
    /// Limit Form and auto-change checks each tick (FUN_140404a40), the
    /// form's KO (FUN_140404d60) and the Drive/Revert/summon messages
    /// (FUN_140405440, messages 4, 5, 0x48, 0x49, 0x51, 0x13c, 0x2c3).
    pub fn drive_rules(self) -> bool {
        self == Self::Sora
    }

    /// The Drive command rows (execute 4 and 0x48) are usable: only
    /// `YS::SORA` answers them, and FUN_140401d60 greys them for kind 7 (lion
    /// Sora, objentry +0x57) and kind 0xc.
    pub fn drive_usable(self, kind: u32) -> bool {
        self.drive_rules() && !matches!(kind, LION_KIND | 0xc)
    }

    /// `YS::PLAYER` slot 32 (FUN_1403a81f0, the Square button's Retaliating
    /// Slash, combo abilities and Guard): NMPLAYER's FUN_140404370 returns 0.
    pub fn square_actions(self) -> bool {
        self != Self::NmObject
    }

    pub fn steering(self) -> Steering {
        match self {
            Self::NmObject => Steering::Pad,
            Self::LightCycle => Steering::LeftRight,
            _ => Steering::Stick,
        }
    }

    /// Kind `kind` is a Drive form (FUN_1403aa4f0: 1..=6 on Sora's
    /// character).
    pub fn in_form(kind: u32) -> bool {
        (1..7).contains(&kind)
    }
}

/// FUN_1404034b0: the Light Cycle's move request from the stick's X
/// (`pad_x` times its magnitude, as `*(obj+0xdd0)+0xb5c * +0xb50`): a unit
/// vector left (-1) or right (+1) at walk speed, or none.
pub fn light_cycle_request(pad_x: f32, magnitude: f32) -> Option<f32> {
    let v = pad_x * magnitude;
    if v == 0. {
        None
    } else if v > 0. {
        Some(1.)
    } else {
        Some(-1.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_factory_reads_the_object_not_the_world() {
        assert_eq!(Class::of_object(0x3be), Class::Merman);
        assert_eq!(Class::of_object(0x3c8), Class::NmObject);
        assert_eq!(Class::of_object(0x5f5), Class::LightCycle);
        assert_eq!(Class::of_object(0x35c), Class::Pooh(0x35c));
        // Halloween Town, Christmas Town, Space Paranoids and lion Sora.
        for id in [693, 2389, 1622, 650, 1] {
            assert_eq!(Class::of_object(id), Class::Sora);
        }
    }

    #[test]
    fn only_sora_keeps_the_drive_rules() {
        assert!(Class::Sora.drive_rules());
        for c in [Class::Merman, Class::NmObject, Class::LightCycle] {
            assert!(!c.drive_rules());
        }
        assert_eq!(Class::Merman.kind(3), 8);
        assert_eq!(Class::Sora.kind(3), 3);
        assert_eq!(Class::LightCycle.first_action(), Some(action::LIGHT_CYCLE));
        assert!(!Class::NmObject.square_actions());
        assert!(Class::Sora.drive_usable(0));
        assert!(!Class::Sora.drive_usable(LION_KIND));
        assert!(!Class::Merman.drive_usable(8));
    }

    #[test]
    fn the_carpet_ride_and_the_merman_float_hold_the_camera_zoom() {
        let locked: Vec<u8> = (0..0x40u8).filter(|&a| action::zoom_locked(a)).collect();
        assert_eq!(locked, [0xa, 0x15, 0x1d, 0x32, 0x34, 0x39]);
        // The carpet's jump, the merman's dash and the ledge hang do not.
        for a in [
            action::CARPET_JUMP,
            action::MERMAN_SWIM,
            action::HANG,
            action::IDLE,
        ] {
            assert!(!action::zoom_locked(a), "{a:#x}");
        }
        // The merman's flag word (T462) and the start-up actions.
        assert_eq!(action::FLAGS[usize::from(action::MERMAN)], 0x18a);
        // The four built at start-up: the 100 Acre Wood jumps and the
        // Twilight Town ball's blow.
        assert_eq!(action::FLAGS[0x1e], 0x900);
        assert_eq!(action::FLAGS[0x22..=0x24], [0x100, 0x100, 0x181]);
        assert!(!action::zoom_locked(0x40));
    }

    #[test]
    fn the_cycle_steers_by_the_sign_alone() {
        assert_eq!(light_cycle_request(0.3, 0.5), Some(1.));
        assert_eq!(light_cycle_request(-0.01, 1.), Some(-1.));
        assert_eq!(light_cycle_request(0., 1.), None);
    }
}
