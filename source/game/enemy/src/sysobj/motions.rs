//! The object's motion and its parts: starting, stopping and changing
//! motions, motion hooks, and part colours and tints.

use super::*;

impl Sysobj {
    /// What FUN_1403c86a0 and FUN_1403c6dc0 do before anything else: the
    /// queue (+0x50) is emptied. A flinch and a landing wait there for their
    /// idle (FUN_1403c8310 after the motion; here [`Self::flinch_next`]), so
    /// a motion the script starts over one runs on, or loops, as any other
    /// does; the knock slide goes on by itself.
    pub fn drop_queued(&mut self) {
        self.motion_queue.clear();
        if matches!(self.reaction, Reaction::Flinch | Reaction::BlowLand) {
            self.flinch_next = 0;
            self.reaction = if self.knock.is_some() {
                Reaction::Slide
            } else {
                Reaction::None
            };
        }
    }

    /// FUN_1403c86a0 / FUN_1403c88c0: begin a motion. A blend of at most two
    /// ticks takes the immediate path; a longer one (FUN_1403c8a40) sets
    /// the clock to 2 and holds the new motion at its start frame until the
    /// clock reaches the blend. [U] The blend also needs +0x168 bit 0, which
    /// every object here is taken to have.
    pub fn motion_start(&mut self, slot: usize, blend: f32, clips: &dyn Clips) -> bool {
        if clips.length(slot) == 0 {
            return false;
        }
        let table = self.motion_hook;
        let m = &mut self.motion;
        m.slot = slot;
        m.table = table;
        m.tick = 0;
        m.serial = m.serial.wrapping_add(1);
        m.blend_duration = if blend <= 2. { 0. } else { blend };
        m.blend_elapsed = 2;
        m.blend = (m.blend_duration - 2.).max(0.);
        m.root_step = [0.; 3];
        // FUN_1403c73c0 clears the root it last read (+0xec) at a switch, so
        // the heading a motion starts with counts as a turn too; under a
        // blend it does when that ends. What the motion before turned this
        // tick stays.
        m.root_yaw = if m.blend > 0. {
            0.
        } else {
            clips.root_yaw(slot, 0)
        };
        m.root_turn += m.root_yaw;
        // A new motion's attacks have landed nothing yet (FUN_1403c88c0).
        self.attack_hit = false;
        let m = &mut self.motion;
        // FUN_1403c8a40 rewrites the flag word when a motion starts, so the end
        // pulse of the previous motion does not carry over to the new one.
        m.flags.word &= !motion::flag::ENDED;
        m.flags.pulses = 0;
        // A motion of its own ends a captured one.
        m.flags.word &= !(1 << 14);
        let unblended = m.blend_duration == 0.;
        self.capture = None;
        self.ranges_at_start(clips);
        // FUN_1403c8a40 without a blend: FUN_14040e960(start, -1.0) fires
        // the frame events at the start frame now (a take-off at frame 0,
        // which the clock's first step past 0 would never reach); with a
        // blend they fire when it ends ([`Sysobj::begin_tick`]). [I] Their
        // effects are carried out with the next tick's.
        if unblended {
            self.dispatch_frame_events(clips);
        }
        true
    }

    /// FUN_1403c7300 / FUN_14040e5c0 as FUN_1403c65e0 calls them when a
    /// motion has no entry: the object stops on an ended motion.
    pub fn motion_stop(&mut self) {
        let m = &mut self.motion;
        m.blend = 0.;
        m.root_step = [0.; 3];
        m.flags.word |= motion::flag::ENDED;
    }

    /// FUN_14040efe0: the record of exactly this mask, else the last free one
    /// (which then takes the mask).
    pub(super) fn part_color(&mut self, mask: u32) -> &mut PartColor {
        let same = self.part_colors.iter().position(|r| r.mask == mask);
        let free = self.part_colors.iter().rposition(|r| r.mask == 0);
        let r = &mut self.part_colors[same.or(free).unwrap_or(7)];
        r.mask = mask;
        r
    }

    /// FUN_1403cd670 (`obj_set_parts_color`, frame event 0x1a).
    pub fn set_parts_color(&mut self, mask: u32, color: u32, ticks: f32) {
        let r = self.part_color(mask);
        r.color = color.to_le_bytes();
        r.fade.start(0., 1., ticks);
    }

    /// FUN_1403cd4c0 (`obj_reset_parts_color`, frame event 0x1b).
    pub fn reset_parts_color(&mut self, mask: u32, ticks: f32) {
        let r = self.part_color(mask);
        let from = r.fade.value;
        r.fade.start(from, 0., ticks);
    }

    /// 1:194 / 1:195 (FUN_1401a8990 / FUN_1401a85e0 through the model's
    /// FUN_1401c2990 / FUN_1401c2760): mesh-group flag 4 on or off for every
    /// group whose part number (`word >> 6 & 0x1f`) is `part`, or for all
    /// groups when `part` is -1.
    pub fn set_stealth(&mut self, part: u32, on: bool) {
        let mask = match part {
            u32::MAX => u32::MAX,
            0..32 => 1 << part,
            _ => 0,
        };
        if on {
            self.stealth_parts |= mask;
        } else {
            self.stealth_parts &= !mask;
        }
    }

    /// FUN_1403cd810 / FUN_1403cc9b0: show or hide every mesh group whose
    /// part number is `part` (-1: every group). A part past 31 matches no
    /// group (the number is 5 bits).
    pub fn show_part(&mut self, part: u32, shown: bool) {
        let mask = match part {
            u32::MAX => u32::MAX,
            0..32 => 1 << part,
            _ => 0,
        };
        if shown {
            self.hidden_parts &= !mask;
        } else {
            self.hidden_parts |= mask;
        }
    }

    /// Mesh group part `part` is hidden (`obj_hide_part`).
    pub fn part_hidden(&self, part: u8) -> bool {
        self.hidden_parts >> (part & 31) & 1 != 0
    }

    /// The stealth colour of a part drawn as stealth, as multipliers
    /// (0x80 = 1.0), or `None`. FUN_1401d1730 draws such a group without its
    /// texture: the frame under it at its own screen place, coloured by the
    /// draw record's +0x31..+0x33 with alpha 0x80. FUN_1401d0320 leaves it
    /// out of the model's own draw.
    pub fn stealth_tint(&self, part: u8) -> Option<[f32; 3]> {
        (self.stealth_parts >> (part & 31) & 1 != 0)
            .then(|| self.stealth_color.map(|c| f32::from(c) / 128.))
    }

    /// FUN_14040f020's walk, once a frame: a record whose running fade has
    /// reached nothing is freed.
    pub(super) fn step_part_colors(&mut self, frame_time: f32) {
        for r in &mut self.part_colors {
            if r.mask != 0 && r.fade.rate != 0. {
                r.fade.step(frame_time);
                if r.fade.value == 0. {
                    *r = PartColor::default();
                }
            }
        }
    }

    /// FUN_14040f020's colour for mesh group `group`, as multipliers of the
    /// object's colour and alpha: each channel `(byte((c - 0x80) * fade) +
    /// 0x80) / 0x80`. [I] The first record that names the group wins.
    pub fn part_tint(&self, group: u8) -> [f32; 4] {
        let Some(r) = self
            .part_colors
            .iter()
            .find(|r| r.mask >> (group & 31) & 1 != 0)
        else {
            return [1.; 4];
        };
        r.color.map(|c| {
            let c = ((f32::from(c) - 128.) * r.fade.value) as i32 as u8;
            f32::from(c.wrapping_add(0x80)) / 128.
        })
    }

    /// FUN_1403c7c10 / FUN_1403c8f10: a hook table's motions take over from
    /// the set's for the motions started from now on (FUN_1403c8cd0 looks in
    /// the table first).
    pub fn set_motion_hook(&mut self, hook: Option<i32>) {
        self.motion_hook = hook;
        self.model = table_model(self.model, hook);
    }

    /// The model word that names the table the playing motion came from.
    pub fn playing_model(&self) -> u32 {
        table_model(self.model, self.motion.table)
    }

    /// FUN_1403c6dc0: like start, but nothing happens if `slot` already plays.
    pub fn motion_change(&mut self, slot: usize, blend: f32, clips: &dyn Clips) -> bool {
        if self.motion.slot == slot {
            return true;
        }
        self.motion_start(slot, blend, clips)
    }

    /// +0x18c bit 1 (the motion ended on this tick's step).
    pub fn motion_ended(&self) -> bool {
        self.motion.flags.word & motion::flag::ENDED != 0
    }
}
