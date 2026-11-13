//! The commands a ledge hang takes besides Jump and the stick, translated
//! from the KH2FM executable (Steam build 15194255).
//!
//! The input dispatch FUN_1403a89a0 runs before the current action's
//! update. It first asks the class for the move request (YS::PLAYER slot
//! 37, FUN_1403a8fa0), which in action 2 (`YS::ACTION_HANG`) is zero but
//! for the climb's "stick up". FUN_1403d6fc0 then lets go on a Jump press
//! under a range 0–2, hands a Square press to the class's slot +0x100
//! (FUN_1403a81f0), and the command to its kind's handler: Attack (kind 1)
//! to FUN_1403d6ca0 and the class's slot +0xf8 (FUN_1403a8690), a spell
//! (kind 2) to FUN_1403d6ca0 and FUN_1403a9dd0, an item (kind 3) to motion
//! 9. None of these looks at the action's id: what the hang changes is its
//! action flags, 0x105 (action table entry 2), where the ground action has
//! 0x180 and the jump 0x181. Bit 0 makes FUN_1403ba9a0 read the hang as
//! airborne, so:
//!
//! - Attack takes the air records (the PTYA chooser through FUN_1403ba9a0).
//!   Every air record of Sora's set hops, so FUN_1403d78d0 calls the
//!   action's slot +0x18, which for the hang is the same FUN_140409ad0 as
//!   the ground's and the jump's: FUN_1403cbb00 and action 1. The hang is
//!   left (its leave FUN_14040ef20 ends camera mode 6) into an air attack.
//! - Square tries the Glide (growth slot 3, airborne, action flag bit 1
//!   clear, FUN_1403bfb30), the Square combo abilities and the guard, as in
//!   the air; with no stick the Glide starts standing (action 0x11).
//! - A spell takes the air cast through the action's slot +0x20, the same
//!   FUN_140409b00 as the jump's (FUN_1403cbc30 and action 1).
//! - Items carry command flag bit 1, which FUN_1403ba070 refuses while
//!   airborne and the menu colours 5 (FUN_1403b6cf0): no item from the hang.

use crate::{Clips, Input, Params, Player, Step, World};

impl Player {
    /// FUN_1403d6fc0 after its Jump branch while hanging (or just let go):
    /// Square, then the Attack command. A command that starts leaves the
    /// hang (its leave turns camera mode 6 off). Spells and items come
    /// through `cast` and `use_item`, which already read the hang as
    /// airborne.
    pub(crate) fn hang_command(
        &mut self,
        input: &Input,
        p: &Params,
        clips: &Clips,
        world: &impl World,
        step: &mut Step,
    ) -> bool {
        if !(input.guard || input.attack) {
            return false;
        }
        // FUN_1403b87e0: the feet's height above the floor under them.
        let height = world
            .floor(self.position[0], self.position[2], self.position[1] + 1.)
            .map_or(0., |f| (self.position[1] - f).max(0.));
        // FUN_1403a8fa0 zeroes the move request in action 2, so neither
        // Square nor the attack sees a stick.
        let (moving, direction) = (false, [0.; 2]);
        let ready = self.command_window(clips);
        let started = (input.guard
            && self.square(input, clips, height, moving, direction, false, step))
            || (input.attack && self.try_attack(input, p, clips, ready, moving, direction, step));
        if started {
            self.hang = None;
        }
        started
    }
}
