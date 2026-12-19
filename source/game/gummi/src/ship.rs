//! The Gummi Ship in flight (gb::PLAYER, `DAT_140af0540`, FUN_1401fd1e0
//! state 2): its offset in the field plane, the stick's speed and the dodge
//! roll (FUN_1401ffe80, FUN_1401fe860), the screen box (FUN_1401e9b00), the
//! bank (FUN_1401fd930) and the roll (FUN_1401fda40); the basic gun's burst
//! (gb::GUN, FUN_1401f0f00, G_BL500's SEARCH_GUN) and its shots
//! (gb::PLAYER_SHOT, FUN_14023e060 / FUN_1402228b0).
//!
//! Units are the exe's: speeds per 30 Hz frame, `dt` 1.0 per 60 Hz tick.
//! Several blends are per tick with no `dt`, as in the exe.
use crate::rail::wrap;

const DEGREE: f32 = std::f32::consts::PI / 180.;

/// `gumibattle/playerparam.bin` (loader FUN_1401fbd60, "1i 22f 1i 1f 1i 3f
/// 12c", 0x80-byte records after `{i32 version, i32 count}`). The flight uses
/// record id 0 (FUN_1401fbd10(0)).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerParam {
    pub id: i32,
    /// +0x04 max speed, +0x08 acceleration, +0x0c deceleration.
    pub max_speed: f32,
    pub accel: f32,
    pub decel: f32,
    /// +0x10: the slow-down each source takes off (FUN_1401ff930).
    pub slow_step: f32,
    /// +0x14 the bank angle (degrees), +0x18 its blend.
    pub bank: f32,
    pub bank_blend: f32,
    /// +0x1c / +0x20: the knock-back's speed and ticks; +0x24 the hit tilt.
    pub knock_speed: f32,
    pub knock_time: f32,
    pub hit_tilt: f32,
    /// +0x40 the dodge's ticks, +0x44 its invincibility, +0x48 its roll
    /// (degrees a tick).
    pub dodge_time: f32,
    pub dodge_invincible: f32,
    pub dodge_roll: f32,
    /// +0x60: the lock-on step (ticks).
    pub lock_step: f32,
    /// +0x4c: invincibility after a hit (FUN_1401ff340 and FUN_1401ff4f0
    /// set +0x5dc from it).
    pub hit_invincible: f32,
    /// +0x58: the ticks between the regen ability's heals (FUN_1401fef40,
    /// FUN_1401fd1e0 case 2).
    pub regen_time: f32,
    /// +0x64: a heal prize's HP (FUN_1401ffc60).
    pub heal: i32,
}

fn f32_at(b: &[u8], o: usize) -> Option<f32> {
    Some(f32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
}

fn i32_at(b: &[u8], o: usize) -> Option<i32> {
    Some(i32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
}

/// The records of a `{i32 version, i32 count}` table of `size`-byte records.
fn records(bytes: &[u8], size: usize) -> Option<impl Iterator<Item = &[u8]>> {
    let count = usize::try_from(i32_at(bytes, 4)?).ok()?;
    let body = bytes.get(8..8 + count.checked_mul(size)?)?;
    Some(body.chunks_exact(size))
}

impl PlayerParam {
    pub const SIZE: usize = 0x80;

    fn from_record(r: &[u8]) -> Option<Self> {
        let f = |o| f32_at(r, o);
        Some(PlayerParam {
            id: i32_at(r, 0)?,
            max_speed: f(0x04)?,
            accel: f(0x08)?,
            decel: f(0x0c)?,
            slow_step: f(0x10)?,
            bank: f(0x14)?,
            bank_blend: f(0x18)?,
            knock_speed: f(0x1c)?,
            knock_time: f(0x20)?,
            hit_tilt: f(0x24)?,
            dodge_time: f(0x40)?,
            dodge_invincible: f(0x44)?,
            dodge_roll: f(0x48)?,
            lock_step: f(0x60)?,
            hit_invincible: f(0x4c)?,
            regen_time: f(0x58)?,
            heal: i32_at(r, 0x64)?,
        })
    }

    /// FUN_1401fbd10: the record with `id`.
    pub fn read(bytes: &[u8], id: i32) -> Option<Self> {
        records(bytes, Self::SIZE)?
            .filter_map(Self::from_record)
            .find(|p| p.id == id)
    }
}

/// FUN_1401ffb20: what a player shot's damage is multiplied by when it hits
/// an enemy (FUN_140214190), by its record's kind. `attack` is the ship's
/// +0x10 (the blocks' `decogumiparam` +8, FUN_14052f960) and `sums` its
/// ability sums ([`crate::blueprint::Plan::ability_sums`]). Kinds 1, 4 and
/// 9 add the ability +8 (FUN_140226000), 2 and 3 the +0xa
/// (FUN_140225f80), 7 the +0xc (FUN_140226040), any other none
/// (FUN_140225fc0); then 1 + the sum / 100, kept within 0.1 and 10. The
/// ship's +0x14, which every kind adds too, is never raised in the exe and
/// is taken as 0.
pub fn damage_factor(attack: i32, sums: &[i32; 11], kind: i32) -> f32 {
    let extra = match kind {
        1 | 4 | 9 => sums[0],
        2 | 3 => sums[1],
        7 => sums[2],
        _ => 0,
    };
    ((attack + extra) as f32 / 100.0 + 1.0).clamp(0.1, 10.0)
}

/// `gumibattle/missileparam.bin` (loader FUN_1401f0590, "2i 4f 1i 4c 4f",
/// 0x30-byte records).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MissileParam {
    pub id: i32,
    pub kind: i32,
    /// +0x08 speed (per tick), +0x0c acceleration, +0x10 life (ticks).
    pub speed: f32,
    pub accel: f32,
    pub life: f32,
    /// +0x14 [I] the hit size.
    pub size: f32,
    pub damage: i32,
    /// +0x1c: the shot lives in the rail's space.
    pub rail_local: bool,
    /// +0x20: for the search gun's shots, the homing turn (degrees a tick);
    /// for a bomb, its blast's ticks.
    pub p0: f32,
    /// +0x24: a bomb's blast radius.
    pub p1: f32,
}

impl MissileParam {
    pub const SIZE: usize = 0x30;

    fn from_record(r: &[u8]) -> Option<Self> {
        Some(MissileParam {
            id: i32_at(r, 0)?,
            kind: i32_at(r, 4)?,
            speed: f32_at(r, 8)?,
            accel: f32_at(r, 0xc)?,
            life: f32_at(r, 0x10)?,
            size: f32_at(r, 0x14)?,
            damage: i32_at(r, 0x18)?,
            rail_local: *r.get(0x1c)? != 0,
            p0: f32_at(r, 0x20)?,
            p1: f32_at(r, 0x24)?,
        })
    }

    /// FUN_1401f0290: the record with `id`.
    pub fn read(bytes: &[u8], id: i32) -> Option<Self> {
        records(bytes, Self::SIZE)?
            .filter_map(Self::from_record)
            .find(|p| p.id == id)
    }
}

/// The flight pad (mode 2, table 0x1405c3710) as the ship reads it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pad {
    /// +0x30: the left stick (x right, y down, each in -1..1) and its
    /// length, at most 1.
    pub stick: [f32; 3],
    /// Logical bits held and newly pressed (+0x00 / +0x08).
    pub held: u64,
    pub pressed: u64,
}

pub mod button {
    /// Logical 0x100: the decide button, fire (press) and lock-on (hold).
    pub const FIRE: u64 = 0x100;
    /// Logical 0x400: the back button, the dodge roll.
    pub const DODGE: u64 = 0x400;
}

/// The ship's state (+0x5d8).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Init,
    Idle,
    Playing,
    Goal,
    Dead,
    /// +0x5d8 state 5 (FUN_1401fe240 with the HP's +0x40 above 0, once a
    /// flight): the ship was destroyed and comes back
    /// ([`Ship::revive_tick`]).
    Revive,
}

/// The ship numbers FUN_1401fb8b0 fills from its ability blocks'
/// `abilityparam` records that the flight reads (the HP object, ship
/// +0x570). [Not built] +0x34 / +0x38 (record +0xe / +0x10: the special
/// gauge's gain and start, ship +0x1308) and +0x44 (+0x1a: the charge at
/// +0xb90), which belong to systems the flight lacks; flags bit 0 / 1 (the
/// Teeny ships' formation and their button, FUN_1401fe590).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AbilityNumbers {
    /// +0x30 (record +0x16): a heal prize's HP is `1 + this / 100` times
    /// playerparam +0x64 (FUN_140225ee0, FUN_1401ffc60).
    pub heal_boost: i32,
    /// +0x3c (record +0x14): 100 with no such block (FUN_140225c30); each
    /// block with a value above 0 makes it `value / 100` of itself
    /// (FUN_140225d60). Below 100 an enemy's heal prizes become that share
    /// and the rest medals (FUN_140214570).
    pub prize_share: i32,
    /// +0x4c (record +0x18): HP back every playerparam +0x58 ticks while
    /// the ship plays (FUN_1401fef40).
    pub regen: i32,
    /// +0x40 (record +0x1c): once destroyed, the ship comes back with this
    /// share of its HP (FUN_1401fe240, FUN_1402260a0).
    pub revive: i32,
}

impl Default for AbilityNumbers {
    fn default() -> Self {
        AbilityNumbers {
            heal_boost: 0,
            prize_share: 100,
            regen: 0,
            revive: 0,
        }
    }
}

impl AbilityNumbers {
    /// FUN_1401fb8b0's loop, from the records of the ship's ability blocks
    /// in order (`values` from record +8, as [`crate::blueprint::Ability`]).
    pub fn from_records<'a>(records: impl IntoIterator<Item = &'a [i16; 11]>) -> Self {
        let mut n = AbilityNumbers::default();
        for v in records {
            n.heal_boost += i32::from(v[7]);
            if v[6] > 0 {
                n.prize_share = (f32::from(v[6]) / 100. * n.prize_share as f32) as i32;
            }
            n.regen += i32::from(v[8]);
            n.revive += i32::from(v[10]);
        }
        n
    }

    /// FUN_1401ffc60: a heal prize's HP.
    pub fn heal(&self, p: &PlayerParam) -> f32 {
        (self.heal_boost as f32 / 100. + 1.) * p.heal as f32
    }

    /// FUN_140214570: an enemy's prizes (`medals`, `heals` from its record
    /// +0xd / +0xe) on the ship's share; then, on a difficulty below 2
    /// (FUN_140151ae0) with the ship's HP low (FUN_140226260), one more
    /// heal for each of the record's medals.
    pub fn prizes(&self, medals: u8, heals: u8, difficulty: u8, hp_low: bool) -> (u32, u32) {
        let (mut kind0, mut kind2) = (i32::from(medals), i32::from(heals));
        if self.prize_share < 100 {
            let share = self.prize_share as f32 / 100.;
            let heals = f32::from(heals);
            kind2 = (heals * share) as i32;
            kind0 = i32::from(medals) - ((share - 1.) * heals) as i32;
        }
        if difficulty < 2 && hp_low {
            kind2 += i32::from(medals);
        }
        (kind0.max(0) as u32, kind2.max(0) as u32)
    }
}

/// FUN_1401fd1e0 case 5 (FUN_140200290): the destruction's effect is freed
/// after 30 ticks (DAT_140623bcc), the ship comes back at 120
/// (DAT_1405b5330, FUN_140200150) and plays again at 240 (DAT_1405b4b20).
pub const REVIVE_EFFECT_END: f32 = 30.;
pub const REVIVE_BACK: f32 = 120.;
pub const REVIVE_END: f32 = 240.;

/// What a revive tick did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviveStep {
    Waiting,
    /// FUN_140200150: the parts back (FUN_1401fb740), the HP's share
    /// healed, effect 5 on the ship.
    Back,
    Playing,
}

/// gb::PLAYER's flight fields.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ship {
    pub state: State,
    /// Field +0x80: the ship's offset in the field plane (x right, y down,
    /// z out of the plane), reset to 0.
    pub offset: [f32; 3],
    /// +0x448 / +0x454: the move direction (the last stick) and speed.
    pub move_dir: [f32; 2],
    pub speed: f32,
    /// +0x458 / +0x464: the dodge's (or knock-back's) direction and speed;
    /// +0x5e0 / +0x5e4 / +0x5e8 its start speed, length and ticks left.
    pub dodge_dir: [f32; 2],
    pub dodge_speed: f32,
    pub dodge_v0: f32,
    pub dodge_total: f32,
    pub dodge_left: f32,
    /// +0x5c8 barrel roll, +0x5cc bank, +0x5d0 roll speed (radians).
    pub roll: f32,
    pub bank: f32,
    pub roll_speed: f32,
    /// +0x5dc: invincibility ticks left (flag 0x20 while it runs).
    pub invincible: f32,
    /// Flag 0x4000: rolling; 0x80: a dodge runs.
    pub rolling: bool,
    pub dodging: bool,
    /// DAT_1409ba860 bit 1 (the pause menu's Y Axis Reverse): FUN_1401ffe80
    /// takes the move direction's y as the stick's times -1 (DAT_140623c48).
    pub y_reverse: bool,
    /// Enemy shots that struck, and their damage in all ([U] the ship's HP,
    /// FUN_14052e5d0 over the chosen ship's blocks into obj+0x570, is not
    /// read).
    pub hits_taken: u32,
    pub damage_taken: i32,
    /// obj+0x570: the HP, when the ship's blueprint was read.
    pub hp: Option<Hp>,
    /// Flag 0x400000, set at the goal: enemy shots do nothing.
    pub goal_guard: bool,
    /// Flag 0x80000: the revive was used (FUN_1401fe240).
    pub revive_used: bool,
    /// +0x5fc: ticks since the ship was destroyed (state 5).
    pub revive_time: f32,
    /// Flag 0x40000: back from the revive, until state 2.
    pub revived: bool,
    /// +0x5f4: ticks to the regen ability's next heal, from 0.
    pub regen_left: f32,
}

/// The ship's HP (obj+0x570 + 8 / +0xc).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hp {
    pub hp: f32,
    pub max: i32,
    /// +0x50: the last hit's kind (FUN_140225e60: 2 light, 3, 4 heavy).
    pub kind: u8,
}

/// DAT_1406239f8, DAT_1405b1d8c and DAT_140623a28: the hit kinds' and the
/// low-HP warning's shares of the maximum.
pub const HIT_LIGHT: f32 = 0.1;
pub const HIT_HEAVY: f32 = 0.4;
pub const LOW_HP: f32 = 0.3;

impl Hp {
    /// FUN_140225d00 from zero: at least 1.
    pub fn new(sum: i32) -> Self {
        let max = sum.max(1);
        Hp {
            hp: max as f32,
            max,
            kind: 0,
        }
    }

    /// FUN_140225e60: false once the HP is gone.
    pub fn damage(&mut self, damage: i32) -> bool {
        let light = (self.max as f32 * HIT_LIGHT) as i32;
        self.kind = if damage < light {
            2
        } else {
            3 + u8::from((self.max as f32 * HIT_HEAVY) as i32 <= damage)
        };
        self.hp -= damage as f32;
        if self.hp <= 0. {
            self.hp = 0.;
            return false;
        }
        true
    }

    /// FUN_1402265e0: HP back (at least 1), to the maximum; the last
    /// change's kind (+0x50) is 1.
    pub fn heal(&mut self, amount: f32) {
        let amount = if amount <= 0. { 1. } else { amount };
        self.hp = (self.hp + amount).min(self.max as f32);
        self.kind = 1;
    }

    /// FUN_140226260.
    pub fn low(&self) -> bool {
        self.hp <= self.max as f32 * LOW_HP
    }
}

/// FUN_140225f10 / FUN_140226120: a stat's factor, `stat / 100 + 1`
/// clamped.
pub fn stat_factor(stat: f32, lo: f32, hi: f32) -> f32 {
    (stat / 100. + 1.).clamp(lo, hi)
}

/// FUN_1403b4d30: the 30 Hz decay `x` spread over one 60 Hz tick.
pub fn half_step_decay(x: f32) -> f32 {
    ((8. * x + 1.).sqrt() - 1.) * 0.5 * 0.35 + (2. * x / (x + 1.)) * 0.65
}

/// FUN_1401e9b00's screen box (DAT_1405b4e6c/140623bec,
/// DAT_1405b4e68/140623be8).
pub const BOX_X: f32 = 180.;
pub const BOX_Y: f32 = 140.;

impl Ship {
    /// FUN_140200b50: the flight starts.
    pub fn start(&mut self) {
        self.state = State::Playing;
    }

    /// FUN_1402104b0 at the goal: unless the ship is destroyed, flags
    /// 0x400000 (hits do nothing, FUN_1401ff340) and 0x200000
    /// (FUN_1401ff830).
    pub fn guard_for_goal(&mut self) {
        if self.state != State::Dead {
            self.goal_guard = true;
        }
    }

    /// FUN_1401ffc00: the goal state (3). [U] A ship in the knock-back's
    /// state 5 first recovers (FUN_140200150); the rewrite has no state 5.
    pub fn reach_goal(&mut self) {
        if self.state == State::Playing {
            self.state = State::Goal;
        }
    }

    /// FUN_1401fe240 on a destroyed ship: with the revive ability unused
    /// (flag 0x80000 clear, +0x40 above 0) it goes to state 5 instead of 4.
    /// True when it does.
    pub fn try_revive(&mut self, n: &AbilityNumbers) -> bool {
        if self.state != State::Dead || self.revive_used || n.revive <= 0 {
            return false;
        }
        self.revive_used = true;
        self.revive_time = 0.;
        self.state = State::Revive;
        true
    }

    /// FUN_1401fd1e0 case 5 for one tick.
    pub fn revive_tick(&mut self, n: &AbilityNumbers, dt: f32) -> ReviveStep {
        if self.state != State::Revive {
            return ReviveStep::Waiting;
        }
        self.revive_time += dt;
        let mut step = ReviveStep::Waiting;
        if self.revive_time >= REVIVE_BACK && !self.revived {
            // FUN_140200150: flag 0x10 off and 0x40000 on, the HP's share
            // (FUN_1402260a0) healed (FUN_1402265e0), the dodge and roll
            // stopped (flags 0x7c80 off).
            self.revived = true;
            if let Some(hp) = self.hp.as_mut() {
                hp.heal((n.revive as f32 / 100. * hp.max as f32) as i32 as f32);
            }
            self.dodging = false;
            self.rolling = false;
            self.roll_speed = 0.;
            step = ReviveStep::Back;
        }
        if self.revive_time >= REVIVE_END {
            self.revived = false;
            self.state = State::Playing;
            step = ReviveStep::Playing;
        }
        step
    }

    /// FUN_1401fd1e0 case 2's regen (FUN_1402260d0 into FUN_1402265e0):
    /// with the ability's +0x4c above 0, HP back each playerparam +0x58
    /// ticks. True when it healed.
    pub fn regen_tick(&mut self, p: &PlayerParam, n: &AbilityNumbers, dt: f32) -> bool {
        if self.state != State::Playing || n.regen <= 0 {
            return false;
        }
        self.regen_left -= dt;
        if self.regen_left > 0. {
            return false;
        }
        if let Some(hp) = self.hp.as_mut() {
            hp.heal(n.regen as f32);
        }
        self.regen_left = p.regen_time;
        true
    }

    /// FUN_1401fd1e0 case 2 for one tick with default stats (speed and
    /// dodge stat 0, no slow-down source) in field mode `mode`: the dodge
    /// (FUN_1401fe860), the move (FUN_1401ffe80) into the box
    /// (FUN_1401e9b00), the bank (FUN_1401fd930), the roll (FUN_1401fda40)
    /// and the invincibility clock; then the field's z decay (FUN_1401e94a0).
    ///
    /// In the goal state (case 3) the stick and buttons are not read; the
    /// ship first glides back toward the box's middle (field +0x80 negated,
    /// normalised, times dt · min(1.5, length / 50), through FUN_1401e9b00),
    /// then the dodge's fall-off, the bank and the roll run as in play.
    pub fn tick(&mut self, p: &PlayerParam, pad: &Pad, mode: u8, dt: f32) {
        let idle = Pad::default();
        let pad = match self.state {
            State::Playing => pad,
            State::Goal => {
                self.glide_home(dt);
                &idle
            }
            _ => return,
        };
        // FUN_1401fe860: a dodge starts on the back button.
        if pad.pressed & button::DODGE != 0 && !self.dodging {
            let k = stat_factor(0., 0., 3.);
            self.dodge_dir = self.move_dir;
            self.dodge_speed = k * self.speed;
            self.dodge_v0 = k * self.speed;
            self.dodge_total = p.dodge_time;
            self.dodge_left = p.dodge_time;
            self.dodging = true;
            let w = if self.dodge_dir[0] >= 0. {
                -p.dodge_roll
            } else {
                p.dodge_roll
            };
            // Mode 2 (FUN_1401e9a90, the view from the front) turns the roll
            // the other way (DAT_140623c48 = -1).
            self.roll_speed = w * DEGREE * if mode == 2 { -1. } else { 1. };
            self.rolling = true;
            if self.invincible <= 0. {
                self.invincible = p.dodge_invincible;
            }
        }
        // FUN_1401ffe80.
        if self.dodge_left > 0. {
            self.dodge_speed = self.dodge_left / self.dodge_total * self.dodge_v0;
            self.dodge_left -= dt;
            if self.dodge_left <= 0. {
                self.dodge_speed = 0.;
                self.dodging = false;
                self.rolling = false;
            }
        }
        let ks = stat_factor(0., 0.1, 3.);
        let (vmax, acc) = (ks * p.max_speed, ks * p.accel);
        // FUN_1401ff930 with no source: 1.
        let slow = 1.;
        let [sx, sy, mag] = pad.stick;
        if mag > 0. {
            self.move_dir = [sx, if self.y_reverse { -sy } else { sy }];
            self.speed = (self.speed + 2. * acc).min(mag * vmax);
        } else {
            self.speed -= 2. * ks * p.decel;
            if self.speed < 0. {
                self.speed = 0.;
                self.move_dir = [0.; 2];
            }
        }
        self.speed *= slow;
        let h = dt * 0.5;
        let delta = [0, 1]
            .map(|k| self.speed * self.move_dir[k] * h + self.dodge_speed * self.dodge_dir[k] * h);
        // FUN_1401e9b00.
        self.offset[0] = (self.offset[0] + delta[0]).clamp(-BOX_X, BOX_X);
        self.offset[1] = (self.offset[1] + delta[1]).clamp(-BOX_Y, BOX_Y);
        // FUN_1401fd930: field modes 0 and 2 bank against the stick (mode 2
        // the other way, DAT_140623c48); the side views (1 and 3) level out.
        let mut target = 0.;
        if !self.rolling && matches!(mode, 0 | 2) {
            if sx > 0. {
                target = -p.bank * DEGREE * mag * slow;
            } else if sx < 0. {
                target = p.bank * DEGREE * mag * slow;
            }
        }
        if mode == 2 {
            target = -target;
        }
        self.bank = wrap(self.bank + ks * (target - self.bank) * p.bank_blend);
        // FUN_1401fda40's roll.
        if !self.rolling {
            self.roll_speed = 0.;
            self.roll *= if dt <= 2. {
                half_step_decay(0.85)
            } else {
                0.85
            };
        } else {
            self.roll += dt * self.roll_speed;
            self.roll_speed *= if dt < 2. { half_step_decay(0.95) } else { 0.95 };
        }
        self.roll = wrap(self.roll);
        if self.invincible > 0. {
            self.invincible -= dt;
        }
        // FUN_1401e94a0: the offset's z falls back into the plane.
        self.offset[2] += (0. - self.offset[2]) * 0.2;
    }

    /// FUN_1401fd7e0 (3:106): the ship is knocked along a way in the rail's
    /// screen plane (FUN_1401e9f80, the depth dropped, normalised: +0x458).
    /// The push is the dodge's (FUN_1401ffe80): +0x5e0 the speed
    /// (playerparam +0x1c), +0x5e4 / +0x5e8 its ticks (+0x20), falling off
    /// with the ticks left. The invincibility starts (+0x6c) unless it runs.
    /// [U] The tumble FUN_140200440 starts (an axis across the way, a spin
    /// from +0x24, flags 0x6000) is not drawn. True when it knocked.
    pub fn knock(&mut self, p: &PlayerParam, direction: [f32; 2]) -> bool {
        if self.state != State::Playing {
            return false;
        }
        let l = (direction[0] * direction[0] + direction[1] * direction[1]).sqrt();
        if l <= 0. {
            return false;
        }
        self.dodge_dir = [direction[0] / l, direction[1] / l];
        self.dodge_v0 = p.knock_speed;
        self.dodge_total = p.knock_time;
        self.dodge_left = p.knock_time;
        if self.invincible <= 0. {
            self.invincible = p.hit_invincible;
        }
        true
    }

    /// FUN_1401ff340: an enemy shot's hit. While the invincibility runs
    /// (flag 0x20) it does nothing; else the invincibility starts
    /// (playerparam +0x6c) and the damage lands (FUN_140225e60 on the HP).
    /// [U] The shield blocks (FUN_1401ffae0/af0), flags 0x400000 / 0x40000
    /// / 0x10 are not modelled. The HP's hit kind drives the gauge's hit
    /// part (FUN_1401ffdb0 / FUN_1401ffa80). True when it struck.
    pub fn hit(&mut self, p: &PlayerParam, damage: i32) -> bool {
        // Flag 0x10 (destroyed) also turns a hit away.
        // Flags 0x10 (destroyed) and 0x40000 (back from a revive) turn a
        // hit away too: neither ends before state 5 does.
        if self.invincible > 0.
            || self.goal_guard
            || matches!(self.state, State::Dead | State::Revive)
        {
            return false;
        }
        self.invincible = p.hit_invincible;
        self.hits_taken += 1;
        self.damage_taken += damage;
        // Flag 0x10 and FUN_14020fdc0(6): the ship is destroyed.
        if let Some(hp) = self.hp.as_mut()
            && !hp.damage(damage)
        {
            self.state = State::Dead;
        }
        true
    }

    /// FUN_1401fd1e0 case 3's glide (DAT_1405b532c 50, DAT_1405b22e0 1.5).
    fn glide_home(&mut self, dt: f32) {
        let v = self.offset.map(|c| -c);
        let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        if length == 0. {
            return;
        }
        let s = (length / 50.).clamp(0., 1.5) * dt / length;
        self.offset[0] = (self.offset[0] + v[0] * s).clamp(-BOX_X, BOX_X);
        self.offset[1] = (self.offset[1] + v[1] * s).clamp(-BOX_Y, BOX_Y);
        self.offset[2] += v[2] * s;
    }

    /// The ship's roll about its forward axis: bank plus barrel roll
    /// (FUN_140200650's FUN_1403b6fb0 angle).
    pub fn roll_angle(&self) -> f32 {
        wrap(self.bank + self.roll)
    }
}

/// gb::GUN in its burst mode, as G_BL500's SEARCH_GUN sets it
/// (FUN_1401f2620(gun, 6.0, 2); no reload: FUN_1401f2380 zeroes it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gun {
    /// +0x80 / +0x84: the burst delay and its timer; +0x93 / +0x94 the burst
    /// count and counter; +0x88 / +0x8c the reload and its timer.
    pub delay: f32,
    pub timer: f32,
    pub count: u8,
    pub counter: u8,
    pub reload: f32,
    pub reload_left: f32,
    /// +0x9c bit 0: a fire request.
    pub request: bool,
}

/// G_BL500's burst: 2 shots 6 ticks apart (DAT_140623b9c).
pub const BASIC_BURST: (f32, u8) = (6., 2);

/// A main-ship gun part's blocks (FUN_140201140).
#[derive(Clone, Debug, PartialEq)]
pub struct GunSpec {
    /// The shots' kind: 0x40..0x43 search shots (gb::PLAYER_SHOT),
    /// 0x49..0x4b bombs (gb::PLAYER_BOMB).
    pub kind: u8,
    /// The missile record.
    pub missile: i32,
    /// Each block's direction in the part's space (the exe's row vectors,
    /// before the field turns them).
    pub directions: Vec<[f32; 3]>,
    /// Each block's place from the part's (only the missile guns' differ).
    pub offsets: Vec<[f32; 3]>,
    /// The burst: ticks between shots and shots a press.
    pub burst: (f32, u8),
    /// FUN_1401f2610: the most a shot tips at random from its way
    /// (degrees), 0 for none.
    pub spread: f32,
}

impl GunSpec {
    pub fn bomb(&self) -> bool {
        matches!(self.kind, 0x49..=0x4b)
    }

    pub fn missile(&self) -> bool {
        matches!(self.kind, 0x47 | 0x48)
    }
}

/// The missile guns' bursts (FUN_1401f2620): 0x1f9 one every 40 ticks
/// (DAT_1405b53a4), 0x1fa one every 60 (DAT_140623bd4).
pub const MISSILE_BURST: (f32, u8) = (40., 1);
pub const BIG_MISSILE_BURST: (f32, u8) = (60., 1);

/// FUN_1402031d0: each missile gun block waits this much more than the
/// ship's last one of its kind before its first shot (FUN_1401f2680 sets
/// the reload; DAT_140af059c steps by DAT_140623b18 for kind 0x47,
/// DAT_140af05e8 by DAT_140623b90 for 0x48; both start at 0,
/// FUN_140202750).
pub fn missile_stagger(kind: u8) -> f32 {
    if kind == 0x47 { 2. } else { 4. }
}

/// The bomb guns' bursts (FUN_1401f2620): 0x1f3 two shots 14 ticks apart
/// (DAT_1405b539c), 0x1f4 and 0x1f5 one every 36 (DAT_1405b53a0).
pub const BOMB_BURST: (f32, u8) = (14., 2);
pub const BIG_BOMB_BURST: (f32, u8) = (36., 1);

/// The gun blocks a main-ship gun part carries (FUN_140201140).
///
/// - The search guns (FUN_140203330, the burst above): single guns 0x1ed/
///   0x1ee/0x1ef fire records 5, 6 and 7 along -Z as kinds 0x41, 0x42 and
///   0x43. The spreads fire record 8 as kind 0x40: 0x1f0 two blocks turned
///   +-10 degrees about Y; 0x1f1 three, the first tipped -15 degrees about
///   X, each next one turned 120 degrees about Z; 0x1f2 four, the first
///   turned 20 degrees about Y then 45 about Z, each next one 90 more about
///   Z.
/// - The bomb guns (gb::GUN, FUN_1401f2380, along -Z): 0x1f3 fires record
///   9 as kind 0x49, tipped up to 5 degrees at random; 0x1f4 record 10 as
///   0x4a; 0x1f5 record 11 as 0x4b.
///
/// - The missile guns (gb::GUN, FUN_1402031d0; FUN_140219c80 turns the
///   lock-on on): 0x1f9 fires record 12 as kind 0x47 from two blocks, one
///   at the part turned 30 degrees about Y (DAT_1405b50a0), one 10 to -X
///   (DAT_140623c88) turned -30 (DAT_1405b50c4); 0x1fa record 13 as 0x48
///   from four, 10 to +X (DAT_140623bb4) turned 60 and 20 degrees
///   (DAT_1405b50a4, DAT_1405b22ec), 10 to -X turned -20 and -60
///   (DAT_1405b22f0, DAT_1405b50c8).
pub fn gun_blocks(object: u16) -> Option<GunSpec> {
    use std::f32::consts::{FRAC_PI_2, FRAC_PI_3, FRAC_PI_4, FRAC_PI_6};
    const AHEAD: [f32; 3] = [0., 0., -1.];
    let ten = 0.174_532_92_f32; // DAT_1405b2300
    let around = |first: [f32; 3], step: f32, count: usize| {
        let mut out = vec![first];
        while out.len() < count {
            let last = out[out.len() - 1];
            out.push(turn_z(last, step));
        }
        out
    };
    let (kind, missile, directions) = match object {
        0x1ed => (0x41, 5, vec![AHEAD]),
        0x1ee => (0x42, 6, vec![AHEAD]),
        0x1ef => (0x43, 7, vec![AHEAD]),
        0x1f0 => (0x40, 8, vec![turn_y(AHEAD, ten), turn_y(AHEAD, -ten)]),
        // DAT_1405b53ac, DAT_1405b50a8.
        0x1f1 => (0x40, 8, around(turn_x(AHEAD, -0.261_799_4), 2.094_395_2, 3)),
        // DAT_1405b22ec, DAT_1405b402c, DAT_140623ab0.
        0x1f2 => (
            0x40,
            8,
            around(turn_z(turn_y(AHEAD, 0.349_065_85), FRAC_PI_4), FRAC_PI_2, 4),
        ),
        0x1f3 => (0x49, 9, vec![AHEAD]),
        0x1f4 => (0x4a, 10, vec![AHEAD]),
        0x1f5 => (0x4b, 11, vec![AHEAD]),
        0x1f9 => (
            0x47,
            12,
            vec![turn_y(AHEAD, FRAC_PI_6), turn_y(AHEAD, -FRAC_PI_6)],
        ),
        0x1fa => (
            0x48,
            13,
            vec![
                turn_y(AHEAD, FRAC_PI_3),
                turn_y(AHEAD, 0.349_065_84),
                turn_y(AHEAD, -0.349_065_84),
                turn_y(AHEAD, -FRAC_PI_3),
            ],
        ),
        _ => return None,
    };
    let offsets = match object {
        0x1f9 => vec![[0.; 3], [-10., 0., 0.]],
        0x1fa => vec![[10., 0., 0.], [10., 0., 0.], [-10., 0., 0.], [-10., 0., 0.]],
        _ => vec![[0.; 3]; directions.len()],
    };
    let (burst, spread) = match object {
        0x1f3 => (BOMB_BURST, 5.),
        0x1f4 | 0x1f5 => (BIG_BOMB_BURST, 0.),
        0x1f9 => (MISSILE_BURST, 0.),
        0x1fa => (BIG_MISSILE_BURST, 0.),
        _ => (BASIC_BURST, 0.),
    };
    Some(GunSpec {
        kind,
        missile,
        directions,
        offsets,
        burst,
        spread,
    })
}

/// The game's shared random number (DAT_140783ca0): `* 0x10dcd`.
pub fn lcg_next(state: &mut u32) -> u32 {
    if *state == 0 {
        *state = 1; // [I] its state when the flight starts
    }
    *state = state.wrapping_mul(0x10dcd);
    *state
}

/// FUN_1401f1b20 with flag 0x10: `direction` tipped by a random angle up
/// to `most` degrees (`n · 2^-32 · most`), about a random roll (`n ·
/// 2^-32 · 360`, DAT_1405b4fe4). [I] The tip is taken about the axis
/// normal to the direction and the world's up, then rolled about the
/// direction; the exe tips (0, 0, 1) and turns it onto the direction.
pub fn spread(direction: [f32; 3], most: f32, state: &mut u32) -> [f32; 3] {
    const UNIT: f32 = 2.328_306_4e-10; // DAT_1405b4d30
    let tip = (lcg_next(state) as f32 * UNIT * most).to_radians();
    let roll = (lcg_next(state) as f32 * UNIT * 360.).to_radians();
    let norm = |v: [f32; 3]| {
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        (l > 1e-6).then(|| v.map(|c| c / l))
    };
    let Some(d) = norm(direction) else {
        return direction;
    };
    let a = norm(cross(d, [0., 1., 0.])).unwrap_or([1., 0., 0.]);
    let b = cross(a, d);
    let (sr, cr) = roll.sin_cos();
    let side: [f32; 3] = std::array::from_fn(|k| a[k] * cr + b[k] * sr);
    let (st, ct) = tip.sin_cos();
    std::array::from_fn(|k| d[k] * ct + side[k] * st)
}

/// Where a bomb is in its life (gb::PLAYER_BOMB, FUN_14023d160 and
/// FUN_14023d010).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BombState {
    /// Flying until it touches an enemy or its life ends.
    Flying,
    /// Its blast: it stops and hurts every enemy in reach each tick.
    Blast,
    /// Its life ended with no touch: it fades (0x49's alpha 10 a tick,
    /// FUN_140218be0) and goes with no blast.
    Fading,
    Done,
}

/// The lock-on's reach (DAT_140623c18): an enemy farther from the ship
/// (its +0x468) is neither taken nor kept (FUN_140219900, FUN_140219470).
pub const LOCK_REACH: f32 = 2000.;
/// FUN_140219900 takes the enemy nearest the ship on the screen, closer
/// than this squared (DAT_1405b59f8): 200 units of the 512 by 416 layout
/// the reticle is placed in.
pub const LOCK_SCREEN_SQ: f32 = 40000.;
/// FUN_140219470: once the lock-on takes a new enemy it waits this many
/// ticks before taking another (DAT_140623bb4).
pub const LOCK_WAIT: f32 = 10.;

/// A missile gun's shot (gb::PLAYER_SEARCHING, made by FUN_140219210), in
/// the rail's space (records 12 and 13 are rail-local).
#[derive(Clone, Debug, PartialEq)]
pub struct Missile {
    pub position: [f32; 3],
    pub direction: [f32; 3],
    /// +0x74 and +0x50: the speed and its growth a tick.
    pub speed: f32,
    pub accel: f32,
    /// +0x78: the ticks left; +0x7c the alpha (1, then the life / 16 over
    /// the last 16 ticks, DAT_140623bc4 and DAT_1405a9c9c).
    pub life: f32,
    pub alpha: f32,
    /// +0x58: the reach it hits its target within.
    pub touch: f32,
    pub damage: i32,
    /// +0xa0: the most it turns a tick (radians; record +0x20 in degrees,
    /// FUN_14021a250), growing by record +0x24 degrees a tick.
    pub turn: f32,
    pub turn_growth: f32,
    /// +0xa8 / +0xac: with no target it heads for a point circling 1000
    /// around the place 2000 ahead of the field; the circle's angle and
    /// its step a tick.
    pub angle: f32,
    pub spin: f32,
    pub kind: u8,
    pub serial: u32,
}

impl Missile {
    /// FUN_140219210 and FUN_14023e060 from the muzzle and a unit
    /// direction: the circle's angle at random within a half turn either
    /// way (DAT_140623ba4, DAT_140623b78), its step 2 to 5 degrees a tick
    /// (DAT_1405a9cb8, DAT_140623b18), the other way round half the time
    /// (DAT_140623a4c, DAT_140623c48), each on the shared random number.
    pub fn new(
        muzzle: [f32; 3],
        direction: [f32; 3],
        m: &MissileParam,
        damage: i32,
        kind: u8,
        lcg: &mut u32,
    ) -> Self {
        const UNIT: f32 = 2.328_306_4e-10; // DAT_1405b4d30
        let mut random = || lcg_next(lcg) as f32 * UNIT;
        let angle = random() * std::f32::consts::TAU - std::f32::consts::PI;
        let mut spin = (random() * 3. + 2.).to_radians();
        if random() < 0.5 {
            spin = -spin;
        }
        Missile {
            position: muzzle,
            direction,
            speed: m.speed,
            accel: m.accel,
            life: m.life,
            alpha: 1.,
            touch: m.size,
            damage,
            turn: m.p0.to_radians(),
            turn_growth: m.p1.to_radians(),
            angle,
            spin,
            kind,
            serial: 0,
        }
    }

    /// FUN_140219c90: with a `target` the missile heads for it (kind 0x47
    /// straight at it, flag 0x1000 being set by FUN_14023e060; 0x48
    /// turning at most `turn`); with none, for the point `ahead`
    /// (FUN_1401e9830 + 2000 along the field's `forward`) plus the field's
    /// `up` times 1000 turned `angle` about `forward` (FUN_140217e00),
    /// the angle stepping on. Then it moves, speeds up and ages. False once
    /// its life is over.
    pub fn tick(
        &mut self,
        target: Option<[f32; 3]>,
        ahead: [f32; 3],
        forward: [f32; 3],
        up: [f32; 3],
        dt: f32,
    ) -> bool {
        let aim = match target {
            Some(t) => t,
            None => {
                let r = rotate_about(forward, self.angle, up.map(|v| v * 1000.));
                self.angle = wrap_angle(self.angle + dt * self.spin);
                std::array::from_fn(|k| ahead[k] + forward[k] * 2000. + r[k])
            }
        };
        let way: [f32; 3] = std::array::from_fn(|k| aim[k] - self.position[k]);
        self.direction = if target.is_some() && self.kind == 0x47 {
            let l = (way[0] * way[0] + way[1] * way[1] + way[2] * way[2]).sqrt();
            if l > 0. {
                way.map(|v| v / l)
            } else {
                self.direction
            }
        } else {
            crate::treasure::turn_toward(self.direction, way, self.turn * dt)
        };
        self.turn += self.turn_growth * dt;
        for k in 0..3 {
            self.position[k] += self.direction[k] * self.speed * dt;
        }
        self.speed += self.accel * dt;
        self.life -= dt;
        if self.life <= 16. {
            self.alpha = self.life * 0.0625;
        }
        self.life >= 0.
    }
}

/// FUN_140217e00's turn of `v` by `angle` about the unit `axis` (the exe's
/// row vectors).
fn rotate_about(axis: [f32; 3], angle: f32, v: [f32; 3]) -> [f32; 3] {
    let l = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
    if l == 0. {
        return v;
    }
    let [x, y, z] = axis.map(|a| a / l);
    let (s, c) = angle.sin_cos();
    let t = 1. - c;
    let m = [
        [x * x * t + c, x * y * t + s * z, x * z * t - s * y],
        [x * y * t - s * z, y * y * t + c, y * z * t + s * x],
        [x * z * t + s * y, y * z * t - s * x, z * z * t + c],
    ];
    std::array::from_fn(|k| v[0] * m[0][k] + v[1] * m[1][k] + v[2] * m[2][k])
}

/// FUN_1403b6f20: an angle kept within a half turn either way.
fn wrap_angle(a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    let mut a = a % TAU;
    if a > PI {
        a -= TAU;
    } else if a < -PI {
        a += TAU;
    }
    a
}

/// A bomb gun's shot (gb::PLAYER_BOMB, made by FUN_140218630).
#[derive(Clone, Debug, PartialEq)]
pub struct Bomb {
    pub position: [f32; 3],
    pub direction: [f32; 3],
    pub speed: f32,
    pub accel: f32,
    pub life: f32,
    /// Record +0x14: the touch reach (FUN_140218a60).
    pub touch: f32,
    /// Record +0x20 / +0x24: the blast's ticks and reach (FUN_140218900).
    pub blast_life: f32,
    pub blast: f32,
    /// Record +0x18, which the gun's builder sets to its part's attack.
    pub damage: i32,
    pub kind: u8,
    pub serial: u32,
    pub state: BombState,
    /// Kind 0x49's point entry look (FUN_140218dd0: 0x5000080).
    pub look: [u8; 4],
}

/// FUN_140218be0: a fading 0x49 bomb's alpha falls this much a draw.
pub const BOMB_FADE_STEP: u8 = 10;

impl Bomb {
    /// FUN_14023d4d0 from the muzzle (no lead) and a unit direction.
    pub fn new(
        muzzle: [f32; 3],
        direction: [f32; 3],
        m: &MissileParam,
        damage: i32,
        kind: u8,
    ) -> Self {
        Bomb {
            position: muzzle,
            direction,
            speed: m.speed,
            accel: m.accel,
            life: m.life,
            touch: m.size,
            blast_life: m.p0,
            blast: m.p1,
            damage,
            kind,
            serial: 0,
            state: BombState::Flying,
            look: [0x80, 0, 0, 5],
        }
    }

    /// The touch (FUN_14023d160 sets flags 0x500): the blast's life starts
    /// and the bomb stops (FUN_14023d5b0 clears +0x74).
    pub fn explode(&mut self) {
        self.state = BombState::Blast;
        self.life = self.blast_life;
        self.speed = 0.;
    }

    /// FUN_14023d010: the move, then the life. A flying bomb's life ending
    /// fades it (flag 0x20, set by FUN_140218630); a blast's ending stops
    /// its harm (flag 0x400 cleared).
    pub fn tick(&mut self, dt: f32) {
        if self.state == BombState::Done {
            return;
        }
        for k in 0..3 {
            self.position[k] += self.direction[k] * dt * self.speed;
        }
        self.speed += dt * self.accel;
        self.life -= dt;
        if self.life < 0. {
            self.life = 0.;
            self.state = match self.state {
                BombState::Flying => BombState::Fading,
                BombState::Blast => BombState::Done,
                s => s,
            };
        }
        if self.state == BombState::Fading {
            if self.kind == 0x49 {
                self.look[0] = self.look[0].saturating_sub(BOMB_FADE_STEP);
                if self.look[0] == 0 {
                    self.state = BombState::Done;
                }
            } else {
                self.state = BombState::Done;
            }
        }
    }
}

/// `v * R` for the exe's turns about X, Y and Z (FUN_1401411b0,
/// FUN_140141270, FUN_140141320).
fn turn_x(v: [f32; 3], a: f32) -> [f32; 3] {
    let (s, c) = a.sin_cos();
    [v[0], v[1] * c - v[2] * s, v[1] * s + v[2] * c]
}

fn turn_y(v: [f32; 3], a: f32) -> [f32; 3] {
    let (s, c) = a.sin_cos();
    [v[0] * c + v[2] * s, v[1], -v[0] * s + v[2] * c]
}

fn turn_z(v: [f32; 3], a: f32) -> [f32; 3] {
    let (s, c) = a.sin_cos();
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c, v[2]]
}

impl Gun {
    pub fn burst(delay: f32, count: u8) -> Self {
        Gun {
            delay,
            timer: 0.,
            count,
            counter: 0,
            reload: 0.,
            reload_left: 0.,
            request: false,
        }
    }

    /// FUN_1401f26a0(gun, 0): the button's request; a burst gun starts its
    /// burst again.
    pub fn trigger(&mut self) {
        self.request = true;
        self.counter = 0;
    }

    /// FUN_1401f0f00 for a burst gun: the shots fired this tick.
    pub fn tick(&mut self, dt: f32) -> u32 {
        let mut shots = 0;
        if self.request && self.reload_left <= 0. {
            self.timer -= dt;
            if self.timer <= 0. {
                loop {
                    if self.counter >= self.count {
                        self.counter = 0;
                        self.timer = 0.;
                        self.request = false;
                        break;
                    }
                    shots += 1;
                    self.counter += 1;
                    self.timer = self.delay;
                    if self.delay > 0. {
                        break;
                    }
                }
            }
        }
        self.reload_left = if self.request {
            (self.reload_left - dt).max(0.)
        } else {
            self.reload
        };
        shots
    }
}

/// gb::PLAYER_SHOT in the rail's space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub position: [f32; 3],
    pub direction: [f32; 3],
    pub speed: f32,
    pub accel: f32,
    pub life: f32,
    pub damage: i32,
    /// The kind FUN_1401f0c50 made it as (0x21..0x28), and the flight's
    /// number for it (its effect's handle).
    pub kind: u8,
    pub serial: u32,
    /// An enemy shot's entry look in its pool's effect list (alpha, frame,
    /// turn, size; [`enemy_look`]); the draw steps the frame and the flight
    /// copies it back, as the exe's draw writes into the list.
    pub look: [u8; 4],
    /// +0x9c of a laser (its roll, radians) or a ring laser (its growth
    /// angle); 0 at the start (FUN_14021f410 / FUN_140220690).
    pub turn: f32,
    /// +0x80 bit 5 (set by the enemy shots' makers FUN_14021e660,
    /// FUN_14021f410, FUN_140220690): the shot is held at the end of its
    /// life while near the rail; bit 13 once it has been let go.
    pub hold: bool,
    pub released: bool,
    /// +0x7c: the life left over the last [`FADE_LIFE`] ticks (1 to 0),
    /// the entry's alpha · 128 from then on.
    pub fade: f32,
    /// A player search shot's target (+0xa0, the flight's enemy index) and
    /// its turn toward it, radians a tick (record +0x20 in degrees).
    pub target: Option<usize>,
    pub homing: f32,
}

/// DAT_1405b5398: a search gun takes as its shot's target the nearest
/// enemy to the ship within this angle of the shot's direction
/// (FUN_140231db0, the gun's +0xa8).
pub const SEARCH_CONE: f32 = 0.087_266_46;
/// DAT_1405a9cb8: the search guns' record +0x20, the shots' turn in
/// degrees a tick (FUN_140201140 writes it into every one).
pub const SEARCH_TURN_DEGREES: f32 = 3.;

/// DAT_140623bb4: the ticks a shot fades over at the end of its life.
pub const FADE_LIFE: f32 = 10.;
/// DAT_1405b6438: a held shot is let go once this far (squared) from the
/// rail's place.
pub const HOLD_REACH_SQ: f32 = 9_000_000.;
/// DAT_1405b2300: a laser's roll per tick (10 degrees).
const LASER_ROLL: f32 = 0.174_532_92;
/// DAT_1405b5398 and DAT_140623ab0: a ring laser's growth angle per tick
/// and its end (a quarter turn); DAT_1405b5574 the size byte at the end.
const RING_STEP: f32 = 0.087_266_46;
const RING_END: f32 = std::f32::consts::FRAC_PI_2;
const RING_SIZE: f32 = 25.;

/// The first look an enemy shot's maker writes in its list (FUN_14021f2a0
/// 0x5000080, FUN_14021fdd0 0x4000080, FUN_140220e90 0x80): alpha 0x80,
/// size 0.5 / 0.4 / 0 (tenths). Kinds without a pool list keep 0x80.
pub fn enemy_look(kind: u8) -> [u8; 4] {
    match kind {
        0x21 => [0x80, 0, 0, 5],
        0x22 => [0x80, 0, 0, 4],
        _ => [0x80, 0, 0, 0],
    }
}

/// Whether an enemy shot's maker sets the hold bit (+0x80 bit 5): the
/// shot (0x21), laser (0x22) and ring laser (0x24) makers do; the bomb
/// (0x23) and homing (0x25) makers are not traced.
pub fn enemy_holds(kind: u8) -> bool {
    matches!(kind, 0x21 | 0x22 | 0x24)
}

/// A 0x40-byte entry of a laser pool's matrix list: the first two axes, the
/// direction, the place and the look (+0x3c).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beam {
    pub axes: [[f32; 3]; 2],
    pub direction: [f32; 3],
    pub at: [f32; 3],
    pub look: [u8; 4],
}

/// FUN_140142120: `a` × `b`.
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// FUN_14023e060: a shot starts this far along its direction from the
/// muzzle (DAT_140623be4).
pub const SHOT_LEAD: f32 = 100.;

impl Shot {
    /// FUN_14023e060 from a muzzle and a unit direction.
    pub fn new(muzzle: [f32; 3], direction: [f32; 3], m: &MissileParam, damage: i32) -> Self {
        Shot {
            position: std::array::from_fn(|k| muzzle[k] + direction[k] * SHOT_LEAD),
            direction,
            speed: m.speed,
            accel: m.accel,
            life: m.life,
            damage,
            kind: 0x26,
            serial: 0,
            look: [0; 4],
            turn: 0.,
            hold: false,
            released: false,
            fade: 0.,
            target: None,
            homing: 0.,
        }
    }

    /// FUN_140217fa0: turns the direction toward `to - position` by at most
    /// `homing * dt` radians (about their cross axis).
    pub fn steer(&mut self, to: [f32; 3], dt: f32) {
        let norm = |v: [f32; 3]| {
            let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            (l > 1e-6).then(|| v.map(|c| c / l))
        };
        let (Some(d), Some(t)) = (
            norm(self.direction),
            norm(std::array::from_fn(|k| to[k] - self.position[k])),
        ) else {
            return;
        };
        let angle = (d[0] * t[0] + d[1] * t[1] + d[2] * t[2])
            .clamp(-1., 1.)
            .acos();
        let step = angle.min(self.homing * dt);
        let Some(axis) = norm(cross(d, t)) else {
            return;
        };
        // Rodrigues: d turned about `axis` by `step` (axis is normal to d).
        let (s, c) = step.sin_cos();
        let ad = cross(axis, d);
        self.direction = std::array::from_fn(|k| d[k] * c + ad[k] * s);
    }

    /// FUN_14023d8d0, the enemy shots' update: the move, then the life; at
    /// the last [`FADE_LIFE`] ticks a held shot stays at full life while
    /// within reach of the rail's place `anchor`, and is let go (and fades)
    /// once out of it. False once the life is out.
    pub fn tick_enemy(&mut self, dt: f32, anchor: [f32; 3]) -> bool {
        for k in 0..3 {
            self.position[k] += self.direction[k] * dt * self.speed;
        }
        self.speed += dt * self.accel;
        self.life -= dt;
        if self.life <= FADE_LIFE {
            if self.hold && !self.released {
                let d: f32 = (0..3).map(|k| (self.position[k] - anchor[k]).powi(2)).sum();
                if d >= HOLD_REACH_SQ {
                    self.released = true;
                } else {
                    self.life = FADE_LIFE;
                }
            }
            self.fade = self.life / FADE_LIFE;
        }
        self.life >= 0.
    }

    /// The entry's alpha while the shot fades (FUN_14021f140, FUN_14021fad0,
    /// FUN_140220c60: `(int)(+0x7c · 128)` into the look's first byte).
    fn faded(&self, mut look: [u8; 4]) -> [u8; 4] {
        if self.life <= FADE_LIFE {
            look[0] = (self.fade * 128.) as i32 as u8;
        }
        look
    }

    /// FUN_14021f140: kind 0x21's point entry (its place and look).
    pub fn point_look(&mut self) -> [u8; 4] {
        self.look = self.faded(self.look);
        self.look
    }

    /// FUN_14021fad0: a laser's matrix entry. The axes come from the
    /// direction and the world's up, rolled by `turn` about the direction;
    /// the roll then grows by [`LASER_ROLL`] a tick.
    pub fn laser_beam(&mut self, dt: f32) -> Beam {
        let (side, up) = self.axes();
        let (s, c) = self.turn.sin_cos();
        // FUN_1401aadc0 / FUN_140141320: rows (c, s) and (-s, c) times the
        // matrix (FUN_14013f850).
        let axes = [
            std::array::from_fn(|k| c * side[k] + s * up[k]),
            std::array::from_fn(|k| -s * side[k] + c * up[k]),
        ];
        self.turn = wrap(dt * LASER_ROLL + self.turn);
        self.look = self.faded(self.look);
        Beam {
            axes,
            direction: self.direction,
            at: self.position,
            look: self.look,
        }
    }

    /// FUN_140220c60: a ring laser's matrix entry; its size byte is
    /// sin(`turn`) · 25, the angle growing by [`RING_STEP`] a tick up to a
    /// quarter turn.
    pub fn ring_beam(&mut self, dt: f32) -> Beam {
        let (side, up) = self.axes();
        let mut look = self.faded(self.look);
        look[3] = (self.turn.sin() * RING_SIZE) as i32 as u8;
        self.look = look;
        let mut t = self.turn;
        if t < RING_END {
            t += dt * RING_STEP;
        }
        self.turn = t.min(RING_END);
        Beam {
            axes: [side, up],
            direction: self.direction,
            at: self.position,
            look,
        }
    }

    /// The beam's first two axes: direction × up, then that × direction.
    fn axes(&self) -> ([f32; 3], [f32; 3]) {
        let side = cross(self.direction, [0., 1., 0.]);
        (side, cross(side, self.direction))
    }

    /// FUN_140222c30: a player shot's matrix entry, from its direction and
    /// the world's up (+0xb8), at `at` along `direction` (both in the
    /// world); FUN_1402234a0's look: alpha 0x80 and the kind's size byte
    /// (DAT_1405b5d88, 5 for kinds 0x40..0x43; their step DAT_1405b5da0 is
    /// 0).
    pub fn player_beam(at: [f32; 3], direction: [f32; 3]) -> Beam {
        let side = cross(direction, [0., 1., 0.]);
        Beam {
            axes: [side, cross(side, direction)],
            direction,
            at,
            look: [0x80, 0, 0, 5],
        }
    }

    /// FUN_1402228b0 with no target: false once its life is out.
    pub fn tick(&mut self, dt: f32) -> bool {
        for k in 0..3 {
            self.position[k] += self.direction[k] * dt * self.speed;
        }
        self.speed += dt * self.accel;
        self.life -= dt;
        self.life >= 0.
    }
}
