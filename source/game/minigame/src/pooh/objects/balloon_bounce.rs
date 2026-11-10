//! Balloon Bounce (`Ti::MGJump`, po_08): the trampoline, Sora's bounce action
//! (`Ti::ACTION_PO_JUMP_PLAYER`, physics mode 0x1e), the hopping Tigger / Roo
//! (`ACTION_PO_JUMP_TIGGER` 0x22 on objentry 0x6a2, `ACTION_PO_JUMP_ROO` 0x23 on 0x6a3),
//! the balloons (`Ti::MGJumpGimObj`, objentries 0x664..0x667), the MSQ2 wave sequencer,
//! the MPZ8 prize tables and the camera.
//!
//! Units: world positions in centimetres with KH2's y pointing down; the jump physics in
//! metres with height up: `world_y = -100 * h - 300` (FUN_140556330, DAT_140601840).

use crate::pooh::objects::common::*;

// --------------------------------------------------------------------------- tuning

/// The po_08 MCF2 record (0x180 bytes, MGJump +0x78). Offsets are the record's.
#[derive(Clone, Debug, PartialEq)]
pub struct JumpTuning {
    /// +0x00 / +0xb4: horizontal speed factor after a plain / timed bounce (FUN_140547b10),
    /// times 10 (DAT_140623bb4) in FUN_14054d710.
    pub move_plain: f32,
    pub move_good: f32,
    /// +0x04: frames on the trampoline before an untimed launch (+0x40, FUN_140555ca0).
    pub ready_frames: f32,
    /// +0x08: frames Sora keeps pressing the trampoline down (+0x44, FUN_140556250).
    pub press_frames: f32,
    /// +0x0c: frames on the trampoline before the Bounce press counts (+0x48).
    pub press_from: f32,
    /// +0x10: rise in cm by table index (FUN_140547a90).
    pub height: [f32; 12],
    /// +0x40: launch speed in m/s by table index (FUN_140547a80).
    pub speed: [f32; 12],
    /// +0x70: the "high" line: world y = -(this) - 300 (FUN_140547a60).
    pub high_line: f32,
    /// +0x74: frames on a balloon before it throws Sora (FUN_140547aa0).
    pub hover_frames: f32,
    /// +0x7c..+0x88: sway amplitude of balloon path modes 1..4.
    pub sway: [f32; 4],
    /// +0x8c: combo at which MSQ2 group a = 1 is used (FUN_1405468b0).
    pub combo_switch: i32,
    /// +0x90 / +0xb8: fall gravity after a plain / timed launch.
    pub fall_plain: f32,
    pub fall_good: f32,
    /// +0x94 / +0x98 / +0x9c: stick-y fall time-scale step, min, max (FUN_14054d710).
    pub scale_step: f32,
    pub scale_min: f32,
    pub scale_max: f32,
    /// +0xa0: camera ramp frames; +0xa4 / +0xa8 camera pitch high / low (radians).
    pub camera_frames: f32,
    pub pitch_high: f32,
    pub pitch_low: f32,
    /// +0xac / +0xb0: balloon sink start speed and its loss per frame (FUN_140562f50,
    /// FUN_1405625e0).
    pub sink_speed: f32,
    pub sink_loss: f32,
    /// +0xbc / +0xc0 / +0xc4 / +0xc8: prize burst ring speed, lift, tilt, spread.
    pub prize_ring: f32,
    pub prize_lift: f32,
    pub prize_tilt: f32,
    pub prize_spread: f32,
    /// +0xcc: chance of a flourish motion on launch (Pooh / Tigger / Roo).
    pub flourish: f32,
    /// Tigger: +0xd8 step, +0xdc..+0xe0 hop rise (cm), +0xe4 / +0xe8 turn / chase
    /// chances, +0xec near distance. Roo: +0xf0, +0xf4..+0xf8, +0xfc / +0x100, +0x104.
    pub tigger: HopTuning,
    pub roo: HopTuning,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HopTuning {
    pub step: f32,
    pub rise_min: f32,
    pub rise_max: f32,
    pub turn: f32,
    pub chase: f32,
    pub near: f32,
}

fn f(rec: &[u8], o: usize) -> Option<f32> {
    Some(f32::from_le_bytes(rec.get(o..o + 4)?.try_into().ok()?))
}
fn i(rec: &[u8], o: usize) -> Option<i32> {
    Some(i32::from_le_bytes(rec.get(o..o + 4)?.try_into().ok()?))
}

impl JumpTuning {
    /// `rec` is the record (MCF2 entry + 0x10).
    pub fn from_record(rec: &[u8]) -> Option<Self> {
        let mut height = [0.0; 12];
        let mut speed = [0.0; 12];
        for k in 0..12 {
            height[k] = f(rec, 0x10 + 4 * k)?;
            speed[k] = f(rec, 0x40 + 4 * k)?;
        }
        let hop = |b: usize| -> Option<HopTuning> {
            Some(HopTuning {
                step: f(rec, b)?,
                rise_min: f(rec, b + 4)?,
                rise_max: f(rec, b + 8)?,
                turn: f(rec, b + 0xc)?,
                chase: f(rec, b + 0x10)?,
                near: f(rec, b + 0x14)?,
            })
        };
        Some(JumpTuning {
            move_plain: f(rec, 0)?,
            move_good: f(rec, 0xb4)?,
            ready_frames: f(rec, 4)?,
            press_frames: f(rec, 8)?,
            press_from: f(rec, 0xc)?,
            height,
            speed,
            high_line: f(rec, 0x70)?,
            hover_frames: f(rec, 0x74)?,
            sway: [f(rec, 0x7c)?, f(rec, 0x80)?, f(rec, 0x84)?, f(rec, 0x88)?],
            combo_switch: i(rec, 0x8c)?,
            fall_plain: f(rec, 0x90)?,
            fall_good: f(rec, 0xb8)?,
            scale_step: f(rec, 0x94)?,
            scale_min: f(rec, 0x98)?,
            scale_max: f(rec, 0x9c)?,
            camera_frames: f(rec, 0xa0)?,
            pitch_high: f(rec, 0xa4)?,
            pitch_low: f(rec, 0xa8)?,
            sink_speed: f(rec, 0xac)?,
            sink_loss: f(rec, 0xb0)?,
            prize_ring: f(rec, 0xbc)?,
            prize_lift: f(rec, 0xc0)?,
            prize_tilt: f(rec, 0xc4)?,
            prize_spread: f(rec, 0xc8)?,
            flourish: f(rec, 0xcc)?,
            tigger: hop(0xd8)?,
            roo: hop(0xf0)?,
        })
    }
}

/// DAT_140601840: the trampoline's rest height in world units (world y -300 = h 0).
pub const BASE: f32 = 300.0;
/// Seconds per frame unit in the arcs (DAT_140623bd4).
pub const FPS: f32 = 60.0;

pub fn world_y(h: f32) -> f32 {
    h * -100.0 - BASE
}

// ------------------------------------------------------------------------ trampoline

/// FUN_1402e0cf0 / FUN_1402e1b40: 41 nodes over `width` metres, ends pinned, springs
/// k 1000, damping 0, rest = the start spacing.
#[derive(Clone, Debug)]
pub struct Trampoline {
    pub width: f32,
    pub pos: Vec<V3>,
    pub vel: Vec<V3>,
    /// The force gathered this frame by `push` (node +0x30).
    pub gathered: Vec<V3>,
    pub pinned: Vec<bool>,
    pub k: f32,
    pub damping: f32,
    pub rest: Vec<f32>,
}

pub const NODES: usize = 41;
const SPAN: f32 = 40.0; // DAT_1405b53a4
const SUBSTEPS: usize = 20;
const SUB_DT: f32 = 0.02 / 20.0; // DAT_1406239dc / 20
const INV_MASS: f32 = 100.0; // DAT_140623be4
const DRAG: f32 = 0.1; // DAT_1406239f8

impl Trampoline {
    pub fn new() -> Self {
        let width = 15.0;
        let pos: Vec<V3> = (0..NODES)
            .map(|n| [n as f32 * width / SPAN - width * 0.5, 0.0, 0.0])
            .collect();
        let rest = (0..NODES - 1)
            .map(|n| len(sub(pos[n], pos[n + 1])))
            .collect();
        let mut pinned = vec![false; NODES];
        pinned[0] = true;
        pinned[NODES - 1] = true;
        Trampoline {
            width,
            pos,
            vel: vec![[0.0; 3]; NODES],
            gathered: vec![[0.0; 3]; NODES],
            pinned,
            k: 1000.0,
            damping: 0.0,
            rest,
        }
    }

    fn cell(&self, x: f32) -> Option<(usize, f32)> {
        let u = (self.width * 0.5 + x) / self.width;
        if !(0.0..=1.0).contains(&u) {
            return None;
        }
        let s = u * SPAN;
        let n = s as usize;
        Some((n, s - n as f32))
    }

    /// FUN_1402e19d0: surface height (m) at x (m); 0 off the ends.
    pub fn height(&self, x: f32) -> f32 {
        match self.cell(x) {
            None => 0.0,
            Some((n, t)) if t < 1.0e-4 => self.pos[n][1],
            Some((n, t)) => (1.0 - t) * self.pos[n][1] + t * self.pos[n + 1][1],
        }
    }

    /// FUN_1402e0e20: add a vertical force at x, shared by the two nodes around it.
    pub fn push(&mut self, x: f32, force: f32) {
        if let Some((n, t)) = self.cell(x) {
            if t < 1.0e-4 {
                self.gathered[n][1] += force;
            } else {
                self.gathered[n][1] += (1.0 - t) * force;
                self.gathered[n + 1][1] += t * force;
            }
        }
    }

    /// FUN_140547ac0: the horizontal limits in cm, `+-(width/2 - 1) * 100`.
    pub fn limits(&self) -> (f32, f32) {
        let hi = (self.width * 0.5 - 1.0) * 100.0;
        (-hi, hi)
    }

    /// FUN_140547320: clamp a world x (cm) to the limits.
    pub fn clamp_x(&self, x: f32) -> f32 {
        let (lo, hi) = self.limits();
        x.min(hi).max(lo)
    }

    /// MGJump task 0x36b1 (FUN_140546a80) with the force pass FUN_1402e0ec0.
    /// The node arrays are walked by index, as the exe walks them.
    #[allow(clippy::needless_range_loop)]
    pub fn step(&mut self) {
        for _ in 0..SUBSTEPS {
            let mut f: Vec<V3> = self
                .gathered
                .iter()
                .map(|g| scale(*g, 1.0 / SUBSTEPS as f32))
                .collect();
            for n in 0..NODES {
                if !self.pinned[n] {
                    let mut d = scale(self.vel[n], -1.0);
                    let s = len(self.vel[n]);
                    normalize(&mut d);
                    f[n] = add(f[n], scale(d, s * s * DRAG));
                }
            }
            for n in 0..NODES - 1 {
                let d = sub(self.pos[n], self.pos[n + 1]);
                let dv = sub(self.vel[n], self.vel[n + 1]);
                let l = len(d);
                if l == 0.0 {
                    continue;
                }
                let inv = 1.0 / l;
                let mag = -((l - self.rest[n]) * self.k + dot(dv, d) * self.damping * inv);
                let force = scale(scale(d, inv), mag);
                if !self.pinned[n] {
                    f[n] = add(f[n], force);
                }
                if !self.pinned[n + 1] {
                    f[n + 1] = add(f[n + 1], scale(force, -1.0));
                }
            }
            for n in 0..NODES {
                let acc = scale(f[n], INV_MASS);
                self.vel[n] = add(self.vel[n], scale(acc, SUB_DT));
                self.pos[n] = add(self.pos[n], scale(self.vel[n], SUB_DT));
            }
        }
        self.gathered.fill([0.0; 3]);
    }

    /// The player's ground: the highest of x and x +- 0.2 m (FUN_1405567a0).
    pub fn ground3(&self, x: f32) -> f32 {
        let a = self.height(x);
        let b = self.height(x + 0.2).max(a);
        self.height(x - 0.2).max(b)
    }
}

impl Default for Trampoline {
    fn default() -> Self {
        Self::new()
    }
}

// ----------------------------------------------------------------------- MPZ8 prizes

/// One MPZ8 row (po_08 type-42 #9 / #10 / #11, MGJump +0x80 / +0x88 / +0x90).
#[derive(Clone, Debug, PartialEq)]
pub struct PrizeRow {
    /// +0 i16: the row is used while combo <= this.
    pub combo_max: i16,
    /// +4: (prize kind, count) per ring.
    pub rings: Vec<(u8, u8)>,
}

pub fn read_mpz8(bytes: &[u8]) -> Option<Vec<PrizeRow>> {
    if bytes.get(0..4)? != b"MPZ8" {
        return None;
    }
    let n = u32::from_le_bytes(bytes.get(8..12)?.try_into().ok()?) as usize;
    let mut out = Vec::with_capacity(n);
    for r in 0..n {
        let row = bytes.get(16 + 32 * r..48 + 32 * r)?;
        let combo_max = i16::from_le_bytes([row[0], row[1]]);
        let rings_n = i16::from_le_bytes([row[2], row[3]]).max(0) as usize;
        let rings = (0..rings_n.min(14))
            .map(|j| (row[4 + 2 * j], row[5 + 2 * j]))
            .collect();
        out.push(PrizeRow { combo_max, rings });
    }
    Some(out)
}

/// FUN_140547b30: table 2 while a special wave runs (+0x7ec8), else 1 when high
/// (+0x7ea4), else 0; first row with combo <= combo_max, else the last.
pub fn prize_row(
    tables: &[Vec<PrizeRow>; 3],
    special: bool,
    high: bool,
    combo: i32,
) -> Option<&PrizeRow> {
    let t = &tables[if special { 2 } else { high as usize }];
    t.iter().find(|r| combo <= r.combo_max as i32).or(t.last())
}

/// FUN_140562c50: the burst a popped balloon throws.
pub fn burst(row: &PrizeRow, at: V3, t: &JumpTuning) -> Vec<Prize> {
    let mut out = Vec::new();
    for (ring, &(kind, n)) in row.rings.iter().enumerate() {
        for k in 0..n {
            out.push(Prize {
                kind,
                pos: at,
                angle: (k as f32 * std::f32::consts::TAU) / n as f32 - std::f32::consts::PI,
                ring_speed: ring as f32 * t.prize_ring,
                tilt: t.prize_tilt,
                lift: t.prize_lift,
                spread: t.prize_spread,
                up: 120.0,
            });
        }
    }
    out
}

// --------------------------------------------------------------------- MSQ2 sequencer

#[derive(Clone, Debug, PartialEq)]
pub struct Msq2Group {
    /// +0: 1 when the combo reached MCF2 +0x8c.
    pub a: u8,
    /// +1: the wave sequence (0 normal, 1/2 the special waves a balloon starts).
    pub b: u8,
    pub steps: Vec<Msq2Step>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Msq2Step {
    /// +0 u16: the second the step fires at.
    pub second: u16,
    /// +2 u16 (always 0 in the install).
    pub pad: u16,
    /// +4: a 4-byte ARD spawn-group name ("m_21"), or {u16 kind, u16 target} for control
    /// steps (kind 1 = go to second, kind 2 = back to sequence 0 at second), or 0.
    pub value: [u8; 4],
}

impl Msq2Step {
    pub fn control(&self) -> (u16, u16) {
        (
            u16::from_le_bytes([self.value[0], self.value[1]]),
            u16::from_le_bytes([self.value[2], self.value[3]]),
        )
    }
}

pub fn read_msq2(bytes: &[u8]) -> Option<Vec<Msq2Group>> {
    if bytes.get(0..4)? != b"MSQ2" {
        return None;
    }
    let n = u32::from_le_bytes(bytes.get(8..12)?.try_into().ok()?) as usize;
    let mut o = 16;
    let mut out = Vec::new();
    for _ in 0..n {
        let h = bytes.get(o..o + 4)?;
        let count = u16::from_le_bytes([h[2], h[3]]) as usize;
        o += 4;
        let mut steps = Vec::with_capacity(count);
        for _ in 0..count {
            let s = bytes.get(o..o + 8)?;
            steps.push(Msq2Step {
                second: u16::from_le_bytes([s[0], s[1]]),
                pad: u16::from_le_bytes([s[2], s[3]]),
                value: [s[4], s[5], s[6], s[7]],
            });
            o += 8;
        }
        out.push(Msq2Group {
            a: h[0],
            b: h[1],
            steps,
        });
    }
    Some(out)
}

/// FUN_14055dcd0: a control step of `kind` at `second` in any group of sequence `seq`.
pub fn msq2_control(groups: &[Msq2Group], second: u16, kind: u16, seq: u8) -> Option<u16> {
    groups.iter().filter(|g| g.b == seq).find_map(|g| {
        g.steps
            .iter()
            .find(|s| s.second == second && s.control().0 == kind)
            .map(|s| s.control().1)
    })
}

/// FUN_14055ddd0: every step value at `second` in the groups (a, seq), at most 16.
pub fn msq2_collect(groups: &[Msq2Group], second: u16, a: u8, seq: u8) -> Vec<[u8; 4]> {
    let mut out = Vec::new();
    for g in groups
        .iter()
        .filter(|g| g.a == a && g.b == seq && !g.steps.is_empty())
    {
        for s in g.steps.iter().filter(|s| s.second == second) {
            if out.len() < 16 {
                out.push(s.value);
            }
        }
    }
    out
}

/// MGJump +0xa0 / +0xa4 / +0xec / +0xf0 / +0x7ec8 (task 0x3e8, FUN_1405468b0).
#[derive(Clone, Debug, PartialEq)]
pub struct Sequencer {
    pub time: f32,
    pub prev: f32,
    pub seq: u8,
    pub special: bool,
    pub combo_flag: bool,
}

impl Default for Sequencer {
    fn default() -> Self {
        // ctor: +0xf0 = -1.0, +0xec = 0.
        Sequencer {
            time: 0.0,
            prev: -1.0,
            seq: 0,
            special: false,
            combo_flag: false,
        }
    }
}

impl Sequencer {
    /// FUN_140548080: a special balloon starts sequence `seq` from second 0; the
    /// balloons on the field are removed (the host removes subtype 0x16 objects).
    pub fn start_special(&mut self, seq: u8) {
        self.prev = -1.0;
        self.time = 0.0;
        self.seq = seq;
        self.special = true;
    }

    /// One frame while the minigame runs and is not paused. Returns the spawn groups
    /// to start this frame (empty most frames).
    pub fn step(&mut self, groups: &[Msq2Group], combo: i32, t: &JumpTuning) -> Vec<[u8; 4]> {
        self.combo_flag = t.combo_switch <= combo;
        let mut spawned = Vec::new();
        let mut sec = (self.time / FPS) as i32;
        if self.prev / FPS < sec as f32 {
            if let Some(to) = msq2_control(groups, sec as u16, 1, self.seq) {
                self.time = to as f32 * FPS;
                sec = to as i32;
            }
            if let Some(to) = msq2_control(groups, sec as u16, 2, self.seq) {
                self.seq = 0;
                self.special = false;
                self.time = to as f32 * FPS;
                sec = to as i32;
            }
            let names = msq2_collect(groups, sec as u16, self.combo_flag as u8, self.seq);
            if !names.is_empty() {
                if self.special && names.iter().any(|n| *n != [0; 4] && &n[..3] != b"m_1") {
                    self.special = false;
                }
                spawned = names.into_iter().filter(|n| *n != [0; 4]).collect();
            }
        }
        self.prev = self.time;
        self.time += FRAME;
        spawned
    }
}

// --------------------------------------------------------------------------- balloon

/// The MGIF row fields a balloon reads (row +6 .. +0x16; FUN_140562220).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BalloonRow {
    /// +6: heading in pi/16 steps, 0x7fff = the spawn's yaw.
    pub heading: i16,
    /// +8: speed (cm per frame).
    pub speed: i16,
    /// +0xc: path mode; 1..3 = travel to the second point then sway, else straight.
    pub mode: i16,
    /// +0x10: spawn delay in seconds (FUN_140552e10).
    pub delay: i16,
    /// +0x12 bit 0: the special balloon (high launch, Pooh's motion 0x0e).
    pub flags: i16,
    /// +0x14: sway count.
    pub sways: i16,
    /// +0x16: the wave sequence a kind-3 balloon starts when hit high (-1 none).
    pub sequence: i16,
}

impl BalloonRow {
    pub fn from_mgif(row: &[u8]) -> Option<Self> {
        let h = |o: usize| -> Option<i16> {
            Some(i16::from_le_bytes(row.get(o..o + 2)?.try_into().ok()?))
        };
        Some(BalloonRow {
            heading: h(6)?,
            speed: h(8)?,
            mode: h(0xc)?,
            delay: h(0x10)?,
            flags: h(0x12)?,
            sways: h(0x14)?,
            sequence: h(0x16)?,
        })
    }
    pub fn special(&self) -> bool {
        self.flags & 1 != 0
    }
}

/// FUN_140562020: objentry -> bouncer kind (+0xd80): L 0, M 1, S 2, X 3.
pub fn balloon_kind(objentry: u32) -> Option<u8> {
    match objentry {
        0x666 => Some(0),
        0x665 => Some(1),
        0x664 => Some(2),
        0x667 => Some(3),
        _ => None,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Balloon {
    pub kind: u8,
    pub row: BalloonRow,
    pub pos: V3,
    /// Shape: horizontal radius and the top's offset from `pos.y` (world y).
    pub radius: f32,
    pub top_offset: f32,
    /// +0xd88: path mode.
    pub path: bool,
    pub dir: V3,
    pub start: V3,
    pub target: V3,
    pub travel_dir: V3,
    pub travel_frames: f32,
    pub sway_frames: f32,
    pub sway_amp: f32,
    pub sway_count: f32,
    pub sway_right: bool,
    /// +0xde4: where the balloon wants to be.
    pub desired: V3,
    /// +0xe44.
    pub t: f32,
    /// Flag 8 + +0xe48: Sora stands on it.
    pub sinking: bool,
    pub sink_v: f32,
    pub removed: bool,
}

impl Balloon {
    /// FUN_140562220 (slot 47 init). `yaw` is the spawn's rotation +0x24; `first` /
    /// `second` the spawn record's two ARD points (+0xd58 / +0xd60).
    pub fn new(
        kind: u8,
        row: BalloonRow,
        pos: V3,
        yaw: f32,
        first: Option<V3>,
        second: Option<V3>,
        t: &JumpTuning,
    ) -> Self {
        let a = if row.heading == 0x7fff {
            yaw
        } else {
            row.heading as f32 * std::f32::consts::PI * 0.0625
        };
        let dir = [a.cos(), -a.sin(), 0.0];
        let mut b = Balloon {
            kind,
            row,
            pos,
            radius: 100.0,
            top_offset: 0.0,
            path: false,
            dir,
            start: pos,
            target: pos,
            travel_dir: [0.0; 3],
            travel_frames: 0.0,
            sway_frames: 0.0,
            sway_amp: 0.0,
            sway_count: 0.0,
            sway_right: false,
            desired: pos,
            t: 0.0,
            sinking: false,
            sink_v: 0.0,
            removed: false,
        };
        if (1..=3).contains(&row.mode)
            && let Some(sec) = second
        {
            b.path = true;
            let mut target = sec;
            if let Some(fst) = first {
                target = add(target, sub(pos, fst));
            }
            b.sway_amp = t.sway[(row.mode - 1) as usize];
            let speed = row.speed as f32;
            let mut d = sub(target, pos);
            let l = normalize(&mut d);
            b.travel_dir = d;
            b.travel_frames = l / speed;
            b.sway_count = row.sways as f32;
            if (d[0] > 0.0) != (dir[0] > 0.0) {
                b.sway_count += 0.5;
            }
            b.target = target;
            b.sway_frames = (b.sway_amp / speed) * 2.0 * b.sway_count * 1.5;
            b.sway_right = d[0] > 0.0;
        }
        b
    }

    /// FUN_140562fc0: the top Sora stands on (world y).
    pub fn top(&self) -> f32 {
        self.pos[1] + self.top_offset
    }

    /// FUN_140562f50: Sora landed on it.
    pub fn land(&mut self, t: &JumpTuning) {
        self.sinking = true;
        self.sink_v = t.sink_speed;
    }

    /// FUN_1405625e0 (slot 4) for one frame. True on the frame it removes itself
    /// (more than 600 from where it wants to be).
    pub fn step(&mut self, t: &JumpTuning) -> bool {
        if self.removed {
            return false;
        }
        if self.sinking {
            self.sink_v = (self.sink_v - FRAME * t.sink_loss).max(0.0);
            self.pos[1] += self.sink_v * FRAME;
            return false;
        }
        let speed = self.row.speed as f32;

        let max_step = if !self.path {
            self.desired = add(
                self.desired,
                scale([self.dir[0], self.dir[1], 0.0], FRAME * speed),
            );
            FRAME * speed
        } else {
            let tt = self.t;
            if tt < self.travel_frames {
                self.desired = add(self.start, scale(self.travel_dir, tt * speed));
            } else if tt < self.travel_frames + self.sway_frames {
                self.desired = self.target;
                let mut ph = (tt - self.travel_frames) / self.sway_frames;
                ph = (ph + ph) * std::f32::consts::PI * self.sway_count;
                while ph > std::f32::consts::PI {
                    ph -= std::f32::consts::TAU;
                }
                while ph < -std::f32::consts::PI {
                    ph += std::f32::consts::TAU;
                }
                let side = if self.sway_right { 1.0 } else { -1.0 };
                self.desired[0] += ph.sin() * self.sway_amp * 0.5 * side;
            } else {
                let k = (tt - self.travel_frames) - self.sway_frames;
                self.desired = add(self.target, scale(self.dir, k * speed));
            }
            FRAME * speed
        };
        let mut d = sub(self.desired, self.pos);
        let l = normalize(&mut d);
        let gone = l > 600.0;
        if gone {
            self.removed = true;
        }
        self.pos = add(self.pos, scale(d, l.min(max_step * 1.5)));
        self.t += FRAME;
        gone
    }
}

// ---------------------------------------------------------------- shared arc (base)

/// The ACTION_PO_JUMP fields shared by Sora, Tigger and Roo.
#[derive(Clone, Debug, PartialEq)]
pub struct Arc {
    /// +0x14: gravity (m/s^2) for Tigger / Roo.
    pub gravity: f32,
    /// +0x1c: apex height (m).
    pub target: f32,
    /// +0x20: launch height.
    pub base: f32,
    /// +0x24: launch speed (m/s).
    pub v0: f32,
    /// +0x28: height now.
    pub h: f32,
    /// +0x2c: vertical speed now.
    pub vy: f32,
    /// +0x30: frames in this phase.
    pub t: f32,
    /// +0x34.
    pub grounded: bool,
    /// +0x35: the timed press landed (Sora) / unused (Tigger, Roo).
    pub good: bool,
}

impl Arc {
    /// FUN_140556330 (enter): stand at `target`.
    pub fn enter(target: f32, gravity: f32) -> Self {
        Arc {
            gravity,
            target,
            base: target,
            v0: 0.0,
            h: target,
            vy: 0.0,
            t: 0.0,
            grounded: false,
            good: false,
        }
    }
}

// ----------------------------------------------------------------------- Tigger, Roo

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hopper {
    Tigger,
    Roo,
}

/// Motion ids of ACTION_PO_JUMP (slots 11/12/13): jump 3, fall 4, land 5.
pub const HOP_JUMP: u16 = 3;
pub const HOP_FALL: u16 = 4;
pub const HOP_LAND: u16 = 5;
/// DAT_140789944 (Tigger) / DAT_14078993c (Roo): the lines they may say as
/// they launch (slot 16, chance MCF2 +0xcc).
pub static TIGGER_FLOURISH: VoiceList = VoiceList {
    priority: 1,
    lines: &[0, 1, 2, 3, 5],
};
pub static ROO_FLOURISH: VoiceList = VoiceList {
    priority: 1,
    lines: &[0, 1, 2, 3, 4],
};

#[derive(Clone, Debug, PartialEq)]
pub struct HopperState {
    pub who: Hopper,
    pub arc: Arc,
    /// +0x18: the lane (z): Tigger +100, Roo -100 (FUN_140029bc0 / FUN_140029b80).
    pub lane: f32,
    /// +0x38: -1 / 0 / 1.
    pub dir: i32,
    /// +0x3c: 1 once Sora came near the next hop point, -1 after the choice.
    pub near: i32,
    pub pos: V3,
    /// The per-frame displacement the action hands the engine (obj +0x10).
    pub disp: V3,
}

/// What the host tells a hopper about its motion player (FUN_140555c50).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MotionNow {
    pub motion: u16,
    pub time: f32,
    pub busy: bool,
}

impl HopperState {
    /// Slot 1 (FUN_140556520 Tigger / FUN_140556490 Roo).
    pub fn enter(who: Hopper, pos: V3, t: &JumpTuning, rng: &mut Rand) -> Self {
        let ht = match who {
            Hopper::Tigger => t.tigger,
            Hopper::Roo => t.roo,
        };
        let rise = if ht.rise_min != ht.rise_max {
            rng.range(ht.rise_min, ht.rise_max)
        } else {
            ht.rise_min
        };
        let mut s = HopperState {
            who,
            arc: Arc::enter(rise * CM, 10.0),
            lane: if who == Hopper::Tigger { 100.0 } else { -100.0 },
            dir: if who == Hopper::Tigger { 1 } else { -1 },
            near: 0,
            pos,
            disp: [0.0; 3],
        };
        s.pos[1] = world_y(s.arc.h);
        s
    }

    fn tune<'a>(&self, t: &'a JumpTuning) -> &'a HopTuning {
        match self.who {
            Hopper::Tigger => &t.tigger,
            Hopper::Roo => &t.roo,
        }
    }

    /// FUN_140555660: pick the direction after a landing.
    fn choose(&mut self, sora_x: f32, tramp: &Trampoline, ht: &HopTuning, rng: &mut Rand) {
        let (lo, hi) = tramp.limits();
        let (lo, hi) = (lo * 0.8, hi * 0.8);
        let x = self.pos[0];
        if self.near != 0 {
            self.near = -1;
            let r = rng.unit(1.0);
            if r < ht.turn {
                self.dir = if self.dir > 0 { -1 } else { 1 };
            } else if r < ht.turn + ht.chase {
                self.near = 0;
            }
            if self.near < 0 {
                if self.dir >= 0 && x >= hi {
                    self.dir = -1;
                } else if self.dir > 0 {
                    return;
                }
                if lo < x {
                    return;
                }
                self.dir = 1;
                return;
            }
        }
        self.dir = if x <= sora_x { 1 } else { -1 };
        if self.dir >= 0 && hi <= x {
            self.dir = 0;
        }
        if self.dir <= 0 && x <= lo {
            self.dir = 0;
        }
    }

    /// Slot 7 (FUN_140555490 Tigger / FUN_1405552d0 Roo) with the shared integration
    /// (FUN_1405557f0) and the height slot (FUN_1405565b0).
    pub fn step(
        &mut self,
        now: MotionNow,
        sora: V3,
        tramp: &Trampoline,
        t: &JumpTuning,
        rng: &mut Rand,
    ) -> Vec<ObjEvent> {
        let mut out = Vec::new();
        let ht = *self.tune(t);
        let who = Who::Object(self.who as usize);
        self.pos[2] = self.lane;
        // FUN_1405557f0
        let x0 = self.pos[0];
        let x = if self.arc.grounded {
            x0
        } else {
            tramp.clamp_x(FRAME * self.disp[0] * 0.5 + x0)
        };
        let vy_before = self.arc.vy;
        // FUN_1405565b0 (the base height slot; Tigger and Roo do not press the trampoline)
        let xm = x * CM;
        let ground = tramp
            .height(xm)
            .max(tramp.height(xm + 0.2))
            .max(tramp.height(xm));
        let a = &mut self.arc;
        if !a.grounded {
            let tt = a.t / FPS;
            a.vy = a.v0 - a.gravity * tt;
            a.h = (a.v0 * tt + a.base) - a.gravity * 0.5 * tt * tt;
            a.t += FRAME;
            if a.vy < 0.0 && a.h <= ground {
                a.h = ground;
                a.t = 0.0;
                a.grounded = true;
                // slot 14: land motion, queue the jump, next rise and direction
                out.push(ObjEvent::Motion {
                    who,
                    motion: HOP_LAND,
                    blend: 0.0,
                });
                out.push(ObjEvent::QueueMotion {
                    who,
                    motion: HOP_JUMP,
                });
                let rise = if ht.rise_min != ht.rise_max {
                    rng.range(ht.rise_min, ht.rise_max)
                } else {
                    ht.rise_min
                };
                self.arc.target = rise * CM;
                self.choose(sora[0], tramp, &ht, rng);
                self.arc.good = false;
            }
        } else {
            let ready = now.motion != HOP_LAND && 8.0 <= now.time;
            if !ready {
                a.h = ground;
                a.t += FRAME;
            } else {
                let from = a.base;
                a.base = ground;
                a.grounded = false;
                a.v0 = ((a.gravity + a.gravity) * (a.target - from)).abs().sqrt();
                a.vy = 0.0;
                a.t = 0.0;
                a.h = ground;
                // slot 16 (FUN_140555f40 / FUN_140555ee0): a line now and then,
                // unless the voice is still speaking (FUN_1403ce550)
                if !now.busy {
                    let list = if self.who == Hopper::Tigger {
                        &TIGGER_FLOURISH
                    } else {
                        &ROO_FLOURISH
                    };
                    if let Some((line, p)) = pick_voice(rng, list, t.flourish) {
                        out.push(ObjEvent::Voice {
                            who,
                            line: line as u16,
                            priority: p as i32,
                        });
                    }
                }
            }
        }
        if 0.0 <= vy_before && self.arc.vy < 0.0 {
            // slot 15 (FUN_140555da0): the fall motion, blend 8
            out.push(ObjEvent::Motion {
                who,
                motion: HOP_FALL,
                blend: 8.0,
            });
        }
        let ny = world_y(self.arc.h);
        // the hop step along x (the tail of FUN_140555490 / FUN_1405552d0)
        let (lo, hi) = tramp.limits();
        let step_to = (x0 + self.dir as f32 * ht.step)
            .min(hi * 0.95)
            .max(lo * 0.95);
        self.disp = [step_to - x0, (ny - self.pos[1]) / FRAME, 0.0];
        if self.near == 0 {
            let p = [step_to, self.pos[1], self.pos[2]];
            if len(sub(sora, p)) <= ht.near {
                self.near = 1;
            }
        }
        // the engine applies the displacement (slot 8, FUN_140554c80)
        self.pos[0] += self.disp[0];
        self.pos[1] += self.disp[1];
        out
    }
}

// --------------------------------------------------------------------------- Sora

/// Sora's motions in ACTION_PO_JUMP_PLAYER (slots 11/12/13): plain 0x9a/0x9b/0x9c,
/// after the timed press 3/4/5.
pub fn player_motion(good: bool, which: u8) -> u16 {
    match (good, which) {
        (true, w) => 3 + w as u16,
        (false, w) => 0x9a + w as u16,
    }
}
/// DAT_140789930: Pooh (0x663) cheers on a plain launch (chance MCF2 +0xcc).
pub static POOH_CHEER: VoiceList = VoiceList {
    priority: 1,
    lines: &[4, 5, 0x0a, 0x0d],
};
/// DAT_140789938: Pooh on a special balloon landing.
pub static POOH_SPECIAL: VoiceList = VoiceList {
    priority: 2,
    lines: &[0x0e],
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerInput {
    /// The pad's stick (+0xdd0 +0xb50 / +0xb54).
    pub stick: [f32; 2],
    /// +0x122 bit 0: the offered Bounce was used this frame.
    pub bounce: bool,
}

/// The MGJump fields the player touches.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct JumpMg {
    /// +0x98: 0 / 1 (MS301) / 2 (FREE).
    pub mode: u32,
    /// +0x7eac.
    pub combo: i32,
    /// +0x7ea4: Sora was thrown by a special balloon and is above the line.
    pub high: bool,
    /// +0x7ea8: the last launch was timed.
    pub good_launch: bool,
    /// +0x7ea0: camera ramp.
    pub ramp: f32,
    pub seq: Sequencer,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    pub arc: Arc,
    /// +0x64 / +0x68 / +0x6c: rise gravity, fall gravity, frames to the apex (s).
    pub rise_g: f32,
    pub fall_g: f32,
    pub apex: f32,
    /// +0x50 / +0x58 / +0x5c: the balloon ridden, its top at contact, its kind.
    pub ride: Option<usize>,
    pub contact_top: f32,
    pub ride_kind: u8,
    /// +0x60.
    pub high: bool,
    /// +0x70: last frame's position (the swept contact test).
    pub prev: V3,
    pub pos: V3,
    /// Obj +0x10 / +0x1c: the wish set from the stick, then the frame's displacement.
    pub vel: V3,
    /// Obj +0xe98: the fall time scale.
    pub scale: f32,
    /// Sora's body: radius and height (shape record 6; [I] cylinder).
    pub radius: f32,
    pub body: f32,
}

impl Player {
    /// MGJump ctor sets mode 0x1e; slot 1 FUN_1405563b0 + FUN_140556330.
    pub fn enter(pos: V3, t: &JumpTuning) -> Self {
        let target = t.height[0] * CM;
        let mut p = Player {
            arc: Arc::enter(target, 10.0),
            rise_g: 10.0,
            fall_g: t.fall_plain,
            apex: 0.0,
            ride: None,
            contact_top: 0.0,
            ride_kind: 0,
            high: false,
            prev: pos,
            pos,
            vel: [0.0; 3],
            scale: 1.0,
            radius: 50.0,
            body: 150.0,
        };
        p.pos[1] = world_y(target);
        p.prev = p.pos;
        p
    }

    /// MGJumpPlayer slot 4 (FUN_14054d710): stick -> wish, stick y -> fall time scale.
    pub fn read_pad(&mut self, input: &PlayerInput, mg: &JumpMg, t: &JumpTuning) {
        let speed = if mg.good_launch {
            t.move_good
        } else {
            t.move_plain
        } * 10.0;
        let mut w = [input.stick[0], 0.0, 0.0];
        normalize(&mut w);
        self.vel = scale(w, speed);
        let sy = input.stick[1];
        let mut s = self.scale;
        if 0.1 <= sy.abs() {
            s += sy * t.scale_step;
        } else {
            let gap = (1.0 - s).abs().min(t.scale_step);
            if 0.0 <= 1.0 - s { s += gap } else { s -= gap }
        }
        if s < t.scale_min {
            s = t.scale_min;
        } else if t.scale_max < s {
            s = t.scale_max;
        }
        self.scale = s;
    }

    fn launch(
        &mut self,
        good: bool,
        mg: &mut JumpMg,
        t: &JumpTuning,
        rng: &mut Rand,
        out: &mut Vec<ObjEvent>,
    ) {
        // slot 16, FUN_140555e10
        out.push(ObjEvent::Motion {
            who: Who::Player,
            motion: player_motion(good, 0),
            blend: 0.0,
        });
        mg.good_launch = good;
        self.fall_g = if good { t.fall_good } else { t.fall_plain };
        if !self.high
            && let Some((line, p)) = pick_voice(rng, &POOH_CHEER, t.flourish)
        {
            out.push(ObjEvent::Voice {
                who: Who::Pooh,
                line: line as u16,
                priority: p as i32,
            });
        }
    }

    /// FUN_140554cc0: the swept test against the balloons; returns the one landed on.
    fn contact(
        &mut self,
        balloons: &mut [Balloon],
        t: &JumpTuning,
        rng: &mut Rand,
        out: &mut Vec<ObjEvent>,
    ) -> Option<usize> {
        let mut found = None;
        'outer: for (n, b) in balloons.iter().enumerate() {
            if b.removed {
                continue;
            }
            for k in 1..5 {
                let p = add(self.prev, scale(sub(self.pos, self.prev), k as f32 / 5.0));
                let dx = p[0] - b.pos[0];
                let dz = p[2] - b.pos[2];
                let top = b.top();
                // [I] cylinders: Sora's feet at p.y, his head at p.y - body (y down).
                if (dx * dx + dz * dz).sqrt() <= b.radius + self.radius
                    && p[1] - self.body <= top
                    && top <= p[1]
                {
                    found = Some((n, top));
                    break 'outer;
                }
            }
        }
        let mut taken = None;
        if let Some((n, top)) = found
            && !self.arc.grounded
            && self.arc.vy < 0.0
        {
            taken = Some(n);
            self.contact_top = top;
            self.arc.good = false;
            self.ride = Some(n);
            self.ride_kind = balloons[n].kind;
            balloons[n].land(t);
            out.push(ObjEvent::Motion {
                who: Who::Player,
                motion: player_motion(false, 2),
                blend: 0.0,
            });
            self.arc.vy = 0.0;
            self.arc.t = 0.0;
            self.arc.base = (BASE + top) * -CM;
            if balloons[n].row.special()
                && let Some((line, p)) = pick_voice(rng, &POOH_SPECIAL, 1.0)
            {
                out.push(ObjEvent::Voice {
                    who: Who::Pooh,
                    line: line as u16,
                    priority: p as i32,
                });
            }
        }
        self.prev = self.pos;
        taken
    }

    /// FUN_140555920: standing on a balloon.
    fn ride_step(
        &mut self,
        n: usize,
        input: &PlayerInput,
        w: &mut BounceWorld,
        out: &mut Vec<ObjEvent>,
    ) {
        let t = &w.tuning;
        let special = w.balloons[n].row.special();
        let mut pressed = false;
        if !special && input.bounce {
            self.arc.good = true;
            pressed = true;
        }
        if t.hover_frames <= self.arc.t || self.arc.good {
            if w.mg.high && self.ride_kind == 3 {
                let s = w.balloons[n].row.sequence;
                if 0 < s {
                    w.mg.seq.start_special(s as u8);
                    for b in w.balloons.iter_mut() {
                        b.removed = true;
                    }
                }
            }
            let top = w.balloons[n].top();
            let (index, rise) = if !special {
                let i = self.arc.good as usize + 2 + 2 * self.ride_kind as usize;
                let rise = (t.height[i] + (top - self.contact_top)) * CM;
                self.arc.target = rise - (BASE + top) * CM;
                (i, rise)
            } else {
                self.arc.good = true;
                self.high = true;
                let i = 10 + w.mg.high as usize;
                self.arc.target = t.height[i] * CM;
                (i, self.arc.target - (-top - BASE) * CM)
            };
            let v0 = t.speed[index];
            self.arc.v0 = v0;
            self.arc.vy = 0.0;
            self.arc.t = 0.0;
            self.rise_g = (v0 * v0) / (rise + rise);
            self.apex = v0 / self.rise_g;
            self.arc.base = (BASE + top) * -CM;
            self.arc.h = self.arc.base;
            // FUN_140562c50: the balloon pops
            let at = w.balloons[n].pos;
            if let Some(row) = prize_row(&w.prizes, w.mg.seq.special, w.mg.high, w.mg.combo) {
                out.push(ObjEvent::Prizes(burst(row, at, t)));
            }
            w.balloons[n].removed = true;
            out.push(ObjEvent::Remove(Who::Object(n)));
            let good = self.arc.good;
            let mut mg = std::mem::take(&mut w.mg);
            self.launch(good, &mut mg, t, &mut w.rng, out);
            w.mg = mg;
            self.ride = None;
            w.mg.combo += 1;
            out.push(ObjEvent::Combo(w.mg.combo));
            if w.mg.mode == 1 {
                out.push(ObjEvent::Score {
                    counter: 0,
                    delta: 1,
                });
            }
        } else {
            if !pressed {
                out.push(ObjEvent::Offer(Command::Bounce));
            }
            self.arc.h = BASE * -CM;
            self.arc.t += FRAME;
        }
    }

    /// FUN_1405567a0: the height slot of Sora.
    fn height(&mut self, x: f32, w: &mut BounceWorld, out: &mut Vec<ObjEvent>) {
        let t = &w.tuning;
        let xm = x * CM;
        let ground = w.tramp.ground3(xm);
        let press = (50.0 * self.arc.vy).abs() * 0.3;
        if !self.arc.grounded {
            let tt = self.arc.t / FPS;
            let mut sc = 1.0;
            let (vy, h);
            if tt <= self.apex {
                self.scale = 1.0;
                vy = self.arc.v0 - self.rise_g * tt;
                h = (self.arc.v0 * tt - self.rise_g * 0.5 * tt * tt) + self.arc.base;
            } else {
                let tf = tt - self.apex;
                sc = self.scale;
                vy = -(self.fall_g * tf);
                h = self.arc.target - self.fall_g * 0.5 * tf * tf;
            }
            self.arc.vy = vy;
            self.arc.h = h;
            self.arc.t += FRAME * sc;
            if self.arc.vy < 0.0 && h <= ground {
                self.arc.h = ground;
                w.tramp.push(xm, -press);
                self.arc.grounded = true;
                self.arc.t = 0.0;
                // slot 14, FUN_140556000: land motion; a landing ends the chain
                out.push(ObjEvent::Motion {
                    who: Who::Player,
                    motion: player_motion(self.arc.good, 2),
                    blend: 0.0,
                });
                if 0 < w.mg.combo && w.mg.mode == 2 {
                    out.push(ObjEvent::Score {
                        counter: 1,
                        delta: -1,
                    });
                }
                w.mg.combo = 0;
                out.push(ObjEvent::Combo(0));
                self.arc.good = false;
            }
        } else {
            // slot 18, FUN_140556250
            if t.press_from <= self.arc.t {
                if w.pressed_now {
                    self.arc.good = true;
                } else {
                    out.push(ObjEvent::Offer(Command::Bounce));
                }
            }
            if !self.arc.good && self.arc.t < t.press_frames {
                w.tramp.push(xm, -press);
            }
            // slot 17, FUN_140555ca0
            let ready = t.ready_frames <= self.arc.t || self.arc.good;
            if !ready {
                self.arc.h = ground;
                self.arc.t += FRAME;
            } else {
                self.arc.base = ground;
                self.arc.grounded = false;
                let good = self.arc.good;
                self.arc.target = t.height[good as usize] * CM;
                let rise = self.arc.target - self.arc.base;
                let v0 = t.speed[good as usize];
                self.arc.h = self.arc.base;
                self.arc.v0 = v0;
                self.arc.vy = 0.0;
                self.arc.t = 0.0;
                self.rise_g = (v0 * v0) / (rise + rise);
                self.apex = v0 / self.rise_g;
                let mut mg = std::mem::take(&mut w.mg);
                self.launch(good, &mut mg, t, &mut w.rng, out);
                w.mg = mg;
            }
        }
    }

    /// One frame of Sora: the pad (class slot 4) then the action tick (slot 7,
    /// FUN_1405551a0) and the engine move (slot 8).
    pub fn step(&mut self, input: &PlayerInput, w: &mut BounceWorld) -> Vec<ObjEvent> {
        let mut out = Vec::new();
        let tuning = w.tuning.clone();
        self.read_pad(input, &w.mg, &tuning);
        w.pressed_now = input.bounce;
        self.pos[2] = 0.0;
        if self.ride.is_none() {
            let mut balloons = std::mem::take(&mut w.balloons);
            self.ride = self.contact(&mut balloons, &tuning, &mut w.rng, &mut out);
            w.balloons = balloons;
        } else if let Some(n) = self.ride {
            self.ride_step(n, input, w, &mut out);
        }
        if let Some(n) = self.ride {
            self.vel = [0.0; 3];
            self.pos[1] = w.balloons[n].top();
        } else {
            // FUN_1405557f0
            let x0 = self.pos[0];
            let x = if self.arc.grounded {
                x0
            } else {
                w.tramp.clamp_x(FRAME * self.vel[0] * 0.5 + x0)
            };
            let vy_before = self.arc.vy;
            self.height(x, w, &mut out);
            if 0.0 <= vy_before && self.arc.vy < 0.0 {
                // slot 15, FUN_140555dd0
                out.push(ObjEvent::Motion {
                    who: Who::Player,
                    motion: player_motion(self.arc.good, 1),
                    blend: 8.0,
                });
            }
            let ny = world_y(self.arc.h);
            self.vel = [x - x0, (ny - self.pos[1]) / FRAME, 0.0];
            self.pos[0] += self.vel[0];
            self.pos[1] += self.vel[1];
        }
        let line = -tuning.high_line - BASE;
        if self.arc.vy <= 0.0 && line <= self.pos[1] {
            self.high = false;
        }
        w.mg.high = self.high && self.pos[1] < line;
        out
    }
}

// ------------------------------------------------------------------- world + camera

pub struct BounceWorld {
    pub tuning: JumpTuning,
    pub tramp: Trampoline,
    pub balloons: Vec<Balloon>,
    pub prizes: [Vec<PrizeRow>; 3],
    pub mg: JumpMg,
    pub rng: Rand,
    /// The Bounce command was used this frame (copied from the input for slot 18).
    pub pressed_now: bool,
}

impl BounceWorld {
    pub fn new(tuning: JumpTuning, prizes: [Vec<PrizeRow>; 3], mode: u32, seed: u32) -> Self {
        BounceWorld {
            tuning,
            tramp: Trampoline::new(),
            balloons: Vec::new(),
            prizes,
            mg: JumpMg {
                mode,
                ..Default::default()
            },
            rng: Rand::new(seed),
            pressed_now: false,
        }
    }

    /// The MG tasks after the objects: balloons, trampoline (0x36b1), camera ramp
    /// (0x752f).
    pub fn step_objects(&mut self) -> Vec<ObjEvent> {
        let mut out = Vec::new();
        for (n, b) in self.balloons.iter_mut().enumerate() {
            if b.step(&self.tuning) {
                out.push(ObjEvent::Remove(Who::Object(n)));
            }
        }
        self.tramp.step();
        let lim = self.tuning.camera_frames;
        if self.mg.high {
            if self.mg.ramp < lim {
                self.mg.ramp += FRAME;
            }
        } else if 0.0 < self.mg.ramp {
            self.mg.ramp -= FRAME;
        }
        out
    }
}

/// FUN_140546c80: eye and look-at for Sora at `sora` (MGJump +0x6c 1900, +0x70 0.5).
pub fn camera(sora: V3, ramp: f32, t: &JumpTuning) -> (V3, V3) {
    let k = (ramp / t.camera_frames).clamp(0.0, 1.0);
    let pitch = k * (t.pitch_high - t.pitch_low) + t.pitch_low;
    let x = sora[0] * 0.5;
    let base = sora[1] + BASE;
    let look = [x, (base - 80.0) - BASE, 0.0];
    let eye = [
        x,
        (base - pitch.sin() * 1900.0) - BASE,
        -(pitch.cos() * 1900.0),
    ];
    (eye, look)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tuning() -> JumpTuning {
        // the installed values (po_08 MCF2) re-typed as a synthetic record
        let mut r = vec![0u8; 0x180];
        let mut put = |o: usize, v: f32| r[o..o + 4].copy_from_slice(&v.to_le_bytes());
        put(0, 1.2);
        put(4, 32.0);
        put(8, 32.0);
        put(0xc, 6.0);
        let a = [
            80.0, 350.0, 250.0, 330.0, 250.0, 260.0, 250.0, 260.0, 250.0, 330.0, 1800.0, 5500.0,
        ];
        let b = [
            6.0, 10.0, 9.0, 18.0, 6.0, 12.0, 6.0, 12.0, 12.0, 18.0, 30.0, 30.0,
        ];
        for k in 0..12 {
            put(0x10 + 4 * k, a[k]);
            put(0x40 + 4 * k, b[k]);
        }
        put(0x70, 1200.0);
        put(0x74, 30.0);
        put(0x7c, 100.0);
        put(0x80, 200.0);
        put(0x84, 300.0);
        put(0x88, 400.0);
        put(0x90, 8.0);
        put(0x94, 0.1);
        put(0x98, 0.5);
        put(0x9c, 1.5);
        put(0xa0, 45.0);
        put(0xa4, -0.0872665);
        put(0xa8, 0.349066);
        put(0xac, 10.0);
        put(0xb0, 0.5);
        put(0xb4, 1.7);
        put(0xb8, 20.0);
        put(0xcc, 0.2);
        put(0xd8, 3.0);
        put(0xdc, 200.0);
        put(0xe0, 500.0);
        put(0xe4, 0.3);
        put(0xe8, 0.3);
        put(0xec, 150.0);
        put(0xf0, 2.0);
        put(0xf4, 200.0);
        put(0xf8, 450.0);
        put(0xfc, 0.3);
        put(0x100, 0.3);
        put(0x104, 150.0);
        r[0x8c..0x90].copy_from_slice(&5i32.to_le_bytes());
        JumpTuning::from_record(&r).unwrap()
    }

    #[test]
    fn trampoline_rests_flat_and_sags_under_a_push() {
        let mut tr = Trampoline::new();
        assert_eq!(tr.limits(), (-650.0, 650.0));
        assert!(tr.height(0.0).abs() < 1e-6);
        for _ in 0..5 {
            tr.push(0.0, -50.0);
            tr.step();
        }
        assert!(tr.height(0.0) < -0.001);
        assert_eq!(tr.height(9.0), 0.0);
    }

    #[test]
    fn untimed_bounce_reaches_table_zero() {
        let t = tuning();
        let mut w = BounceWorld::new(t.clone(), [vec![], vec![], vec![]], 2, 1);
        let mut p = Player::enter([0.0, 0.0, 0.0], &t);
        let mut top: f32 = 0.0;
        let mut landed = 0;
        for _ in 0..600 {
            let ev = p.step(&PlayerInput::default(), &mut w);
            w.step_objects();
            top = top.max(p.arc.h);
            landed += ev
                .iter()
                .filter(|e| matches!(e, ObjEvent::Combo(0)))
                .count();
        }
        assert!(landed >= 2);
        // plain trampoline launches aim at A[0] = 80 cm
        assert!(top < 0.85, "{top}");
    }

    #[test]
    fn timed_bounce_goes_higher() {
        let t = tuning();
        let mut w = BounceWorld::new(t.clone(), [vec![], vec![], vec![]], 2, 1);
        let mut p = Player::enter([0.0, 0.0, 0.0], &t);
        let mut top: f32 = 0.0;
        for _ in 0..400 {
            let press = p.arc.grounded && p.arc.t >= 6.0;
            p.step(
                &PlayerInput {
                    stick: [0.0; 2],
                    bounce: press,
                },
                &mut w,
            );
            w.step_objects();
            top = top.max(p.arc.h);
        }
        assert!(top > 3.0, "{top}");
    }

    #[test]
    fn balloon_launch_uses_kind_table_and_pops() {
        let t = tuning();
        let rows = vec![PrizeRow {
            combo_max: 5,
            rings: vec![(2, 3)],
        }];
        let mut w = BounceWorld::new(t.clone(), [rows, vec![], vec![]], 1, 3);
        let row = BalloonRow {
            heading: 0,
            speed: 0,
            mode: 0,
            delay: 0,
            flags: 0,
            sways: 0,
            sequence: -1,
        };
        w.balloons.push(Balloon::new(
            2,
            row,
            [0.0, -900.0, 0.0],
            0.0,
            None,
            None,
            &t,
        ));
        let mut p = Player::enter([0.0, -1200.0, 0.0], &t);
        p.arc = Arc {
            gravity: 10.0,
            target: 9.0,
            base: 9.0,
            v0: 0.0,
            h: 9.0,
            vy: -0.1,
            t: 1.0,
            grounded: false,
            good: false,
        };
        p.pos = [0.0, world_y(9.0), 0.0];
        p.prev = p.pos;
        p.apex = 0.0;
        let mut popped = false;
        let mut scored = 0;
        for _ in 0..200 {
            let ev = p.step(&PlayerInput::default(), &mut w);
            w.step_objects();
            for e in ev {
                match e {
                    ObjEvent::Prizes(v) => {
                        popped = true;
                        assert_eq!(v.len(), 3);
                        assert_eq!(v[0].kind, 2);
                    }
                    ObjEvent::Score { counter: 0, delta } => scored += delta,
                    _ => {}
                }
            }
            if popped {
                break;
            }
        }
        assert!(popped);
        assert_eq!(scored, 1);
        assert_eq!(w.mg.combo, 1);
    }

    #[test]
    fn sequencer_loops_and_returns() {
        let t = tuning();
        let step = |s: u16, v: [u8; 4]| Msq2Step {
            second: s,
            pad: 0,
            value: v,
        };
        let g = vec![
            Msq2Group {
                a: 0,
                b: 0,
                steps: vec![step(0, *b"m_15"), step(2, [1, 0, 0, 0])],
            },
            Msq2Group {
                a: 0,
                b: 1,
                steps: vec![step(0, *b"m_11"), step(1, [2, 0, 0, 0])],
            },
        ];
        let mut s = Sequencer::default();
        let first = s.step(&g, 0, &t);
        assert_eq!(first, vec![*b"m_15"]);
        let mut loops = 0;
        for _ in 0..200 {
            let v = s.step(&g, 0, &t);
            if !v.is_empty() {
                loops += 1;
            }
        }
        assert!(loops >= 1);
        s.start_special(1);
        assert_eq!(s.step(&g, 0, &t), vec![*b"m_11"]);
        for _ in 0..60 {
            s.step(&g, 0, &t);
        }
        assert_eq!(s.seq, 0);
        assert!(!s.special);
    }

    #[test]
    fn balloon_path_travels_then_sways() {
        let t = tuning();
        let row = BalloonRow {
            heading: 0,
            speed: 4,
            mode: 1,
            delay: 0,
            flags: 0,
            sways: 2,
            sequence: -1,
        };
        let mut b = Balloon::new(
            0,
            row,
            [0.0, -500.0, 0.0],
            0.0,
            Some([0.0, -500.0, 0.0]),
            Some([400.0, -500.0, 0.0]),
            &t,
        );
        assert!(b.path);
        assert_eq!(b.travel_frames, 100.0);
        for _ in 0..100 {
            b.step(&t);
        }
        assert!((b.pos[0] - 400.0).abs() < 8.0, "{:?}", b.pos);
        b.land(&t);
        let y = b.pos[1];
        for _ in 0..40 {
            b.step(&t);
        }
        assert!(b.pos[1] > y + 90.0);
    }

    #[test]
    fn mpz8_and_kinds() {
        let mut bytes = b"MPZ8".to_vec();
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend_from_slice(&2u32.to_le_bytes());
        bytes.extend_from_slice(&0u32.to_le_bytes());
        let mut row = [0u8; 32];
        row[0] = 5;
        row[2] = 1;
        row[4] = 2;
        row[5] = 3;
        bytes.extend_from_slice(&row);
        row[0] = 10;
        bytes.extend_from_slice(&row);
        let rows = read_mpz8(&bytes).unwrap();
        let tables = [rows.clone(), rows.clone(), rows];
        assert_eq!(prize_row(&tables, false, false, 7).unwrap().combo_max, 10);
        assert_eq!(prize_row(&tables, false, false, 99).unwrap().combo_max, 10);
        assert_eq!(balloon_kind(0x667), Some(3));
        assert_eq!(balloon_kind(0x664), Some(2));
    }

    #[test]
    fn hoppers_stay_in_their_lanes_and_bounds() {
        let t = tuning();
        let tr = Trampoline::new();
        let mut rng = Rand::new(5);
        let mut h = HopperState::enter(Hopper::Tigger, [0.0, 0.0, 0.0], &t, &mut rng);
        let mut motion = MotionNow {
            motion: HOP_JUMP,
            time: 10.0,
            busy: false,
        };
        for _ in 0..2000 {
            let ev = h.step(motion, [300.0, -400.0, 0.0], &tr, &t, &mut rng);
            for e in ev {
                if let ObjEvent::Motion { motion: m, .. } = e {
                    motion = MotionNow {
                        motion: m,
                        time: 0.0,
                        busy: false,
                    };
                }
                if let ObjEvent::QueueMotion { motion: m, .. } = e {
                    motion = MotionNow {
                        motion: m,
                        time: 0.0,
                        busy: false,
                    };
                }
            }
            motion.time += 1.0;
            assert_eq!(h.pos[2], 100.0);
            assert!(h.pos[0].abs() <= 650.0 * 0.95 + 1e-3);
        }
    }

    #[test]
    fn camera_pitch_moves_with_the_ramp() {
        let t = tuning();
        let (e0, l0) = camera([100.0, -380.0, 0.0], 0.0, &t);
        let (e1, _) = camera([100.0, -380.0, 0.0], 45.0, &t);
        assert_eq!(l0[0], 50.0);
        assert!(e0[1] < e1[1]);
        assert!((len(sub(e0, [50.0, -380.0, 0.0])) - 1900.0).abs() < 1.0);
    }
}
