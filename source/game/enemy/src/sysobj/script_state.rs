//! State the object's script reads and writes: words, return flags,
//! collision switches, group bits and the HP pool.

use super::*;

impl Sysobj {
    /// Read a word of the engine object that scripts access directly through
    /// its handle (`.d` addressing). Only the offsets found in installed
    /// scripts are mapped: +0x30..+0x38 is the scale, +0x134 the turn rate
    /// (word 12 of the spec `obj_spec` returns).
    pub fn peek_word(&self, offset: u32) -> Option<u32> {
        match offset {
            0x30 => Some(self.scale[0].to_bits()),
            0x34 => Some(self.scale[1].to_bits()),
            0x38 => Some(self.scale[2].to_bits()),
            0x3c => Some(self.scale_w.to_bits()),
            // The move request (+0x10): direction, then speed.
            0x10..=0x18 if offset.is_multiple_of(4) => {
                Some(self.move_direction[((offset - 0x10) / 4) as usize].to_bits())
            }
            0x1c => Some(self.move_speed.to_bits()),
            0x20..=0x2c if offset.is_multiple_of(4) => {
                Some(self.velocity[((offset - 0x20) / 4) as usize].to_bits())
            }
            0x134 => Some(self.turn_rate.to_bits()),
            // The rest of the spec block `obj_spec` hands out (+0x128): what
            // a script wrote, or the block's defaults (FUN_14040a440).
            0x128 | 0x12c | 0x130 | 0x138 | 0x13c | 0x140 => {
                self.raw_words.get(&offset).copied().or_else(|| {
                    let p = actor_physics::ObjParams::defaults(self.sstm.fall_max);
                    Some(
                        match offset {
                            0x128 => p.walk,
                            0x12c => p.run,
                            0x130 => p.jump,
                            0x138 => p.fall_max,
                            0x13c => p.word8,
                            _ => p.word10,
                        }
                        .to_bits(),
                    )
                })
            }
            _ => self.raw_words.get(&offset).copied(),
        }
    }

    /// Write a word of the engine object (see [`Sysobj::peek_word`]).
    pub fn poke_word(&mut self, offset: u32, value: u32) -> bool {
        match offset {
            0x30 => self.scale[0] = f32::from_bits(value),
            0x34 => self.scale[1] = f32::from_bits(value),
            0x38 => self.scale[2] = f32::from_bits(value),
            0x3c => self.scale_w = f32::from_bits(value),
            0x10..=0x18 if offset.is_multiple_of(4) => {
                self.move_direction[((offset - 0x10) / 4) as usize] = f32::from_bits(value)
            }
            0x1c => self.move_speed = f32::from_bits(value),
            0x20..=0x2c if offset.is_multiple_of(4) => {
                self.velocity[((offset - 0x20) / 4) as usize] = f32::from_bits(value)
            }
            0x134 => self.turn_rate = f32::from_bits(value),
            _ if offset < 0x1000 && offset.is_multiple_of(4) => {
                self.raw_words.insert(offset, value);
            }
            _ => return false,
        }
        true
    }

    /// FUN_140418800: set routine option flag `index`.
    pub fn set_rtn_flag(&mut self, index: u32) {
        let w = (index >> 5) as usize;
        if self.rtn_flags.len() <= w {
            self.rtn_flags.resize(w + 1, 0);
        }
        self.rtn_flags[w] |= 1 << (index & 31);
    }

    /// FUN_140417630.
    pub fn rtn_flag(&self, index: u32) -> bool {
        self.rtn_flags
            .get((index >> 5) as usize)
            .is_some_and(|w| w >> (index & 31) & 1 != 0)
    }

    /// FUN_1403f1fa0: enable collision shape `index` (bit in the first word of
    /// its pair).
    pub fn enable_collision(&mut self, index: u32) {
        let w = (index >> 5) as usize;
        if self.collision.len() <= w + 1 {
            self.collision.resize(w + 2, 0);
        }
        self.collision[w] |= 1 << (index & 31);
    }

    /// FUN_1403f1f80: disable collision shape `index` (bit in the second word of
    /// its pair).
    pub fn disable_collision(&mut self, index: u32) {
        let w = (index >> 5) as usize + 1;
        if self.collision.len() <= w {
            self.collision.resize(w + 1, 0);
        }
        self.collision[w] |= 1 << (index & 31);
    }

    /// FUN_1403f2000: reset collision shape `index` (clears the bit in both words).
    pub fn reset_collision(&mut self, index: u32) {
        let w = (index >> 5) as usize;
        if self.collision.len() <= w + 1 {
            self.collision.resize(w + 2, 0);
        }
        self.collision[w] &= !(1 << (index & 31));
        self.collision[w + 1] &= !(1 << (index & 31));
    }

    /// The script's collision-group words (+0x5a8: {enable, disable}).
    pub fn script_group_bits(&self) -> [u32; 2] {
        [0, 1].map(|k| self.collision.get(k).copied().unwrap_or(0))
    }

    /// Pool `index` of the battle sheet (0 is the object's HP).
    pub fn pool(&self, index: usize) -> Option<Pool> {
        if index == 0 {
            Some(Pool {
                hp: self.hp,
                max: self.stats.max_hp,
                min: self.min_hp,
            })
        } else {
            self.extra_pools.get(index - 1).copied()
        }
    }

    pub fn set_pool_min(&mut self, index: usize, value: i32) {
        if index == 0 {
            self.min_hp = value;
        } else if let Some(p) = self.extra_pools.get_mut(index - 1) {
            p.min = value;
        }
    }

    /// FUN_140431140: a value under the floor lands on the floor, one over the
    /// maximum on the maximum.
    pub fn set_pool_hp(&mut self, index: usize, value: i32) {
        let Some(p) = self.pool(index) else {
            return;
        };
        let hp = if value < p.min {
            p.min
        } else {
            value.min(p.max)
        };
        if index == 0 {
            self.hp = hp;
        } else if let Some(p) = self.extra_pools.get_mut(index - 1) {
            p.hp = hp;
        }
    }
}
