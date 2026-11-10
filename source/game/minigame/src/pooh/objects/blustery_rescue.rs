//! A Blustery Rescue (`Ti::MGOarashi`, po_06): Sora (`MGOarashiPlayer`, objentry
//! 0x35b, physics mode 0x25 ACTION_PO_OARASHI), the tornado modes (0x37 Wee, 0x38
//! Giant), Pooh (`MGOarashiPo`, 0x61d), Piglet (`MGOarashiPiglet`), the tornado spots
//! (0x7ef Wee, 0x7f0 Giant), and the reaction commands that clear the game.
//!
//! The camera scroll and the off-screen rule are the committed `games::Scroll` and
//! FUN_1405435b0. Positions are world centimetres; the path frame (FUN_1405438b0 /
//! FUN_140542b70) is handed in as functions.

use crate::pooh::objects::common::*;

/// The po_06 MCF2 fields used here (record at MGOarashi +0x68).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RescueObjTuning {
    /// +0x08 / +0x0c: ACTION_PO_OARASHI speed-up / slow-down blend (FUN_140543480).
    pub accel: f32,
    pub decel: f32,
    /// +0xac / +0xb0: frames in Wee (0x37) / Giant (0x38) tornado.
    pub wee_frames: f32,
    pub giant_frames: f32,
    /// +0xd0 / +0xd4: the blends in the Wee tornado.
    pub wee_accel: f32,
    pub wee_decel: f32,
    /// +0x100 / +0x104: Piglet's / Pooh's idle-pick period.
    pub idle_min: f32,
    pub idle_max: f32,
}

impl RescueObjTuning {
    pub fn from_record(rec: &[u8]) -> Option<Self> {
        let f = |o: usize| -> Option<f32> {
            Some(f32::from_le_bytes(rec.get(o..o + 4)?.try_into().ok()?))
        };
        Some(RescueObjTuning {
            accel: f(0x08)?,
            decel: f(0x0c)?,
            wee_frames: f(0xac)?,
            giant_frames: f(0xb0)?,
            wee_accel: f(0xd0)?,
            wee_decel: f(0xd4)?,
            idle_min: f(0x100)?,
            idle_max: f(0x104)?,
        })
    }
}

/// The blown props' objects: the honey pot (PO06_F_PO080) gives its prizes when hit while
/// Sora holds Pooh (FUN_14055a520); 0x65b breaks into its own ring.
pub const PROP_PLAIN: u32 = 0x65a;
pub const PROP_BIG: u32 = 0x65b;
pub const PROP_POT: u32 = 0x65d;

/// A ring burst's MCF2 block (FUN_14055b4f0, the fields FUN_140562a90 also
/// writes): rings, prizes per ring, then the floats.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct RingBurst {
    pub rings: i32,
    pub per_ring: i32,
    /// +8: each ring's start delay (+0xf8 = ring * this).
    pub delay: f32,
    /// +0xc: the radius growth (+0x14c), +0x10 the turn (+0x140), +0x14
    /// the age it may be taken from (+0x100).
    pub lift: f32,
    pub turn: f32,
    pub takeable: f32,
}

impl RingBurst {
    fn read(rec: &[u8], o: usize) -> Option<Self> {
        let i = |k: usize| -> Option<i32> {
            Some(i32::from_le_bytes(
                rec.get(o + k..o + k + 4)?.try_into().ok()?,
            ))
        };
        let f = |k: usize| -> Option<f32> {
            Some(f32::from_le_bytes(
                rec.get(o + k..o + k + 4)?.try_into().ok()?,
            ))
        };
        Some(RingBurst {
            rings: i(0)?,
            per_ring: i(4)?,
            delay: f(8)?,
            lift: f(0xc)?,
            turn: f(0x10)?,
            takeable: f(0x14)?,
        })
    }

    /// The prizes of the burst about `centre` (FUN_14055b4f0): ring `r`
    /// waits `r * delay`, prize `i` of `n` starts at `i * 2pi / n - pi`.
    pub fn prizes(&self, kind: u8, centre: V3) -> Vec<Prize> {
        let mut out = Vec::new();
        for ring in 0..self.rings.max(0) {
            for i in 0..self.per_ring.max(0) {
                out.push(Prize {
                    kind,
                    pos: centre,
                    angle: i as f32 * std::f32::consts::TAU / self.per_ring as f32
                        - std::f32::consts::PI,
                    ring_speed: ring as f32 * self.delay,
                    tilt: self.turn,
                    lift: self.lift,
                    spread: self.takeable,
                    up: 120.0,
                });
            }
        }
        out
    }
}

/// The props' MCF2 fields (record 0) for their hits and prizes.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct PropTuning {
    /// +0x1c / +0x20: how near Sora takes a prize, holding Pooh and not
    /// (MGOarashiPlayer's vt+0x198, FUN_14054a3e0); +0x24 the fly-in frames
    /// (FUN_14042a6c0 at MGOarashi's start).
    pub reach_holding: f32,
    pub reach: f32,
    pub flight: f32,
    /// +0x28 / +0xd8: the rings a broken prop throws while Sora holds Pooh
    /// (0x65b's own, kind 0; the others', kind 2).
    pub ring: RingBurst,
    pub ring_big: RingBurst,
    /// +0x40: the honey pot's bursts, +0x50 frames apart (FUN_14055a520).
    pub bursts: i32,
    pub burst_gap: f32,
    /// +0x44 prizes a burst, fanned over +0x48 radians, at speed +0x4c,
    /// taken from age +0x54, falling +0x58 per second (FUN_140559b60).
    pub per_burst: i32,
    pub fan: f32,
    pub speed: f32,
    pub takeable: f32,
    pub fall: f32,
    /// +0x64 / +0x70 / +0x7c: the hits that break a prop (walking, Wee,
    /// Giant) for the others, 0x65b and the honey pot (FUN_14055aa30).
    pub limits: [i32; 3],
    pub limits_big: [i32; 3],
    pub limits_pot: [i32; 3],
}

impl PropTuning {
    pub fn from_record(rec: &[u8]) -> Option<Self> {
        let f = |o: usize| -> Option<f32> {
            Some(f32::from_le_bytes(rec.get(o..o + 4)?.try_into().ok()?))
        };
        let i = |o: usize| -> Option<i32> {
            Some(i32::from_le_bytes(rec.get(o..o + 4)?.try_into().ok()?))
        };
        let three = |o: usize| -> Option<[i32; 3]> { Some([i(o)?, i(o + 4)?, i(o + 8)?]) };
        Some(PropTuning {
            reach_holding: f(0x1c)?,
            reach: f(0x20)?,
            flight: f(0x24)?,
            ring: RingBurst::read(rec, 0x28)?,
            ring_big: RingBurst::read(rec, 0xd8)?,
            bursts: i(0x40)?,
            per_burst: i(0x44)?,
            fan: f(0x48)?,
            speed: f(0x4c)?,
            burst_gap: f(0x50)?,
            takeable: f(0x54)?,
            fall: f(0x58)?,
            limits: three(0x64)?,
            limits_big: three(0x70)?,
            limits_pot: three(0x7c)?,
        })
    }

    fn limits_of(&self, object: u32) -> [i32; 3] {
        match object {
            PROP_BIG => self.limits_big,
            PROP_POT => self.limits_pot,
            _ => self.limits,
        }
    }
}

/// What a hit on a prop did (FUN_14055a520, Sora's branch).
#[derive(Clone, Debug, PartialEq)]
pub enum PropHit {
    /// It plays its hit motion 0x0e and is pushed (not 0x65a).
    Knocked,
    /// Its hits reached the limit: it goes (+0xde8, removed by
    /// FUN_140559b60).
    Broken,
    /// A ring of prizes about it (FUN_14055b4f0), before it breaks.
    Ring(Vec<Prize>),
}

/// A blown prop's hits and the honey pot's prize timers (+0xdd4, +0xde8,
/// +0xdec..).
#[derive(Clone, Debug, PartialEq)]
pub struct PropHits {
    pub hits: i32,
    pub done: bool,
    timers: [f32; 64],
}

impl Default for PropHits {
    fn default() -> Self {
        PropHits {
            hits: 0,
            done: false,
            timers: [-1.0; 64],
        }
    }
}

/// FUN_14054b390's index into a prop's limits: the Wee tornado 1, the
/// Giant 2, else 0.
pub fn limit_index(mode: u32) -> usize {
    match mode {
        MODE_WEE => 1,
        MODE_GIANT => 2,
        _ => 0,
    }
}

impl PropHits {
    /// FUN_14055a520 for a hit by Sora: one more hit; holding Pooh the
    /// honey pot arms its bursts (each free timer takes `(left - 1) * gap`)
    /// and another prop at its limit throws its ring; at the limit it
    /// breaks, else it is knocked.
    pub fn hit(
        &mut self,
        object: u32,
        holding: bool,
        mode: u32,
        centre: V3,
        t: &PropTuning,
    ) -> Vec<PropHit> {
        let mut out = Vec::new();
        if self.done {
            return out;
        }
        self.hits += 1;
        let limit = t.limits_of(object)[limit_index(mode)];
        let reached = 0 < limit && limit <= self.hits;
        if holding && (object == PROP_POT || reached) {
            if object == PROP_POT {
                let mut left = t.bursts;
                for timer in self.timers.iter_mut() {
                    if left < 1 {
                        break;
                    }
                    if *timer < 0.0 {
                        left -= 1;
                        *timer = left as f32 * t.burst_gap;
                    }
                }
            } else {
                let (ring, kind) = if object == PROP_BIG {
                    (t.ring_big, 0)
                } else {
                    (t.ring, 2)
                };
                out.push(PropHit::Ring(ring.prizes(kind, centre)));
            }
        }
        if reached {
            self.done = true;
            out.push(PropHit::Broken);
        } else if object != PROP_PLAIN {
            out.push(PropHit::Knocked);
        }
        out
    }

    /// FUN_140559b60's timers: each that runs below 0 this frame throws a
    /// burst. Returns how many.
    pub fn step(&mut self) -> usize {
        let mut due = 0;
        for timer in self.timers.iter_mut() {
            if 0.0 <= *timer {
                *timer -= FRAME;
                if *timer < 0.0 {
                    due += 1;
                }
            }
        }
        due
    }
}

/// A prize thrown by the honey pot (FUN_140559b60 -> FUN_1404286a0(.., 1, 1),
/// updated by FUN_140428c90): it flies on its heading at its speed, the fall
/// bends it, and it drifts with the scroll.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThrownPrize {
    pub kind: u8,
    pub pos: V3,
    /// +0x128: heading (and +0x134 speed), +0x118 the pull per frame.
    dir: V3,
    speed: f32,
    accel: V3,
    /// +0x3c age, +0xf8 start, +0x100 takeable from, +0xfc life.
    pub age: f32,
    start: f32,
    takeable: f32,
    life: f32,
}

impl ThrownPrize {
    /// The burst's prize `i` of `n` (FUN_140559b60): heading
    /// (sin a, -cos a, 0) with a = i * fan / (n - 1) - fan / 2.
    pub fn burst(centre: V3, t: &PropTuning) -> Vec<ThrownPrize> {
        let n = t.per_burst.max(0);
        (0..n)
            .map(|i| {
                let a = if n > 1 {
                    i as f32 * t.fan / (n - 1) as f32 - t.fan * 0.5
                } else {
                    -t.fan * 0.5
                };
                ThrownPrize {
                    kind: 1,
                    pos: centre,
                    dir: [a.sin(), -a.cos(), 0.0],
                    speed: t.speed,
                    accel: [0.0, t.fall / 60.0, 0.0],
                    age: 0.0,
                    start: 0.0,
                    takeable: t.takeable,
                    life: 120.0,
                }
            })
            .collect()
    }

    /// FUN_140428c90, one frame; `touch` is the player's test once it may
    /// be taken.
    pub fn step(&mut self, scroll: V3, touch: impl FnOnce(V3) -> bool) -> PrizeStep {
        if self.start <= self.age {
            self.pos = add(self.pos, scale(self.dir, self.speed * FRAME));
            let mut v = add(scale(self.dir, self.speed), scale(self.accel, FRAME));
            self.speed = normalize(&mut v);
            self.dir = v;
        }
        self.pos = add(self.pos, scroll);
        if self.takeable <= self.age && self.age != self.takeable && touch(self.pos) {
            return PrizeStep::Taken;
        }
        self.age += FRAME;
        if self.life <= self.age {
            PrizeStep::Expired
        } else {
            PrizeStep::Flying
        }
    }
}

/// FUN_140429930: a taken thrown prize flies straight in to the player's
/// target over `total` frames (MGOarashi sets no turn, DAT_140755074 = 0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StraightFlight {
    pub kind: u8,
    pub pos: V3,
    dir: V3,
    dist: f32,
    left: f32,
    total: f32,
    pub alpha: u8,
}

impl StraightFlight {
    pub fn new(kind: u8, pos: V3, target: V3, total: f32) -> Self {
        let mut dir = sub(pos, target);
        let dist = normalize(&mut dir);
        StraightFlight {
            kind,
            pos,
            dir,
            dist,
            left: total,
            total,
            alpha: 255,
        }
    }

    pub fn step(&mut self, target: V3) -> bool {
        self.left -= FRAME;
        if self.left <= 0.0 {
            return false;
        }
        let f = self.left / self.total;
        self.pos = add(target, scale(self.dir, f * self.dist));
        self.alpha = (f * 255.0) as i32 as u8;
        true
    }
}

/// Physics modes of the game.
pub const MODE_WALK: u32 = 0x25;
pub const MODE_WEE: u32 = 0x37;
pub const MODE_GIANT: u32 = 0x38;
/// The tornado spots' sound / effect on use (FUN_14055bcf0, class vt+0x98).
pub const WEE_FX: u32 = 0x60c;
pub const GIANT_FX: u32 = 0x60d;
/// DAT_140789fe4: Piglet's line when rescued (priority 2).
pub static PIGLET_RESCUED: VoiceList = VoiceList {
    priority: 2,
    lines: &[4],
};
/// DAT_140789fe0: Piglet's lines when it first comes on screen, and its
/// chatter after (FUN_14055a050, every MCF2 +0x100..+0x104 frames).
pub static PIGLET_SEEN: VoiceList = VoiceList {
    priority: 1,
    lines: &[0, 1, 2],
};
/// DAT_14078a37c: Pooh's chatter (FUN_14055e350 at his start and
/// FUN_14055f800 at the hand, every MCF2 +0x100..+0x104 frames).
pub static POOH_IDLE: VoiceList = VoiceList {
    priority: 1,
    lines: &[4, 5],
};
/// DAT_14078a378: Pooh's line as he takes the hand (priority 4; the line
/// byte is 0x14, or 0x15 when story flag 0x2437 is set: FUN_14055e350
/// writes it at init).
pub fn pooh_grab(flag_2437: bool) -> (u16, i32) {
    (if flag_2437 { 0x15 } else { 0x14 }, 4)
}

/// FUN_140543480: the walk velocity blend. `vel` is obj +0x20, `wish` obj +0x10 times
/// its length; speeding up blends with `accel`, slowing down with `decel`
/// (FUN_140141ae0(a, b, t) = b (1 - t) + a t). Returns the frame's move: the whole
/// blended vector (FUN_1401a8e60 copies all four lanes), so Sora moves up and down in
/// the scroll plane as well. MGOarashi's slot 8 (FUN_1405427e0) makes the wish
/// `(stick x, stick y, 0)`.
pub fn walk(vel: &mut V3, wish: V3, accel: f32, decel: f32) -> V3 {
    let t = if len(wish) < len(*vel) { decel } else { accel };
    *vel = add(scale(wish, 1.0 - t), scale(*vel, t));
    scale(*vel, FRAME)
}

/// What is near Sora this frame (FUN_14054ae70).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RescueNear {
    /// Distance to Piglet (player +0xeb0) and its shape-5 radius.
    pub piglet: Option<(f32, f32)>,
    /// Distance to Pooh on the path plane (y zeroed) and his shape-5 radius.
    pub pooh: Option<(f32, f32)>,
    /// Pooh holds Sora's hand (FUN_1403da520(Pooh)).
    pub holding: bool,
    /// The nearest Wee (0x7ef, MGOarashi +0x148) and Giant (0x7f0, +0x150) spots:
    /// (distance, shape-5 radius).
    pub wee: Option<(f32, f32)>,
    pub giant: Option<(f32, f32)>,
}

/// Sora in A Blustery Rescue.
#[derive(Clone, Debug, PartialEq)]
pub struct RescuePlayer {
    pub mode: u32,
    /// ACTION_PO_OARASHI_TORNADO_* +0x10: frames left.
    pub left: f32,
    /// +0xed8 / +0xee0: the spot whose command was offered (Wee 0 / Giant 1).
    pub spot: Option<u8>,
    pub vel: V3,
}

impl Default for RescuePlayer {
    fn default() -> Self {
        RescuePlayer {
            mode: MODE_WALK,
            left: 0.0,
            spot: None,
            vel: [0.0; 3],
        }
    }
}

impl RescuePlayer {
    /// FUN_14054ae70 (slot 2): the commands offered this frame. None in the tornadoes.
    pub fn offers(&mut self, near: &RescueNear) -> Vec<Command> {
        let mut out = Vec::new();
        if self.mode == MODE_WEE || self.mode == MODE_GIANT {
            return out;
        }
        if let Some((d, r)) = near.piglet
            && d < r
            && near.holding
        {
            out.push(Command::Rescue);
        }
        if let Some((d, r)) = near.pooh
            && !near.holding
            && d < r
        {
            out.push(Command::GrabPooh);
        }
        let wee = near.wee.filter(|(d, r)| d < r);
        let giant = near.giant.filter(|(d, r)| d < r);
        if wee.is_some() {
            out.push(Command::WeeTornado);
            self.spot = Some(0);
        } else if giant.is_some() {
            // [I] the exe offers 579 on whatever FUN_140543290(mg, 1) returned, which
            // is null when no Giant spot is in reach.
            out.push(Command::GiantTornado);
            self.spot = Some(1);
        }
        out
    }

    /// FUN_14054a1e0 / FUN_14054a7f0: a command was used.
    pub fn on_command(
        &mut self,
        cmd: Command,
        t: &RescueObjTuning,
        flag_2437: bool,
    ) -> Vec<ObjEvent> {
        let mut out = Vec::new();
        match cmd {
            Command::GrabPooh => {
                // FUN_14055f800: Pooh takes the hand; MGOarashi +0x140 = 0 (the scroll
                // runs again); two hand effects bind (FUN_1403b6630).
                out.push(ObjEvent::Motion {
                    who: Who::Pooh,
                    motion: 0,
                    blend: 0.0,
                });
                let (line, priority) = pooh_grab(flag_2437);
                out.push(ObjEvent::Voice {
                    who: Who::Pooh,
                    line,
                    priority,
                });
            }
            Command::Rescue => {
                out.push(ObjEvent::Signal(0x15));
                // FUN_14055baa0: Piglet stops (+0xda0 = 0) and says its line.
                out.push(ObjEvent::Voice {
                    who: Who::Piglet,
                    line: PIGLET_RESCUED.lines[0] as u16,
                    priority: PIGLET_RESCUED.priority as i32,
                });
            }
            Command::WeeTornado | Command::GiantTornado => {
                let giant = cmd == Command::GiantTornado;
                self.mode = if giant { MODE_GIANT } else { MODE_WEE };
                self.left = if giant { t.giant_frames } else { t.wee_frames };
                out.push(ObjEvent::Effect {
                    who: Who::Object(giant as usize),
                    id: if giant { GIANT_FX } else { WEE_FX },
                });
                out.push(ObjEvent::PhysicsMode(self.mode));
            }
            _ => {}
        }
        out
    }

    /// The action tick + move for one frame (ACTION_PO_OARASHI* slots 7 / 8). `wish`
    /// is the stick's world wish (obj +0x10 times its length).
    pub fn step(&mut self, wish: V3, t: &RescueObjTuning) -> (V3, Vec<ObjEvent>) {
        let mut out = Vec::new();
        let m = match self.mode {
            MODE_WEE => walk(&mut self.vel, wish, t.wee_accel, t.wee_decel),
            MODE_GIANT => {
                // FUN_140556c50: no own move in the Giant tornado.
                self.vel = [0.0; 3];
                [0.0; 3]
            }
            _ => walk(&mut self.vel, wish, t.accel, t.decel),
        };
        if self.mode != MODE_WALK {
            // FUN_140556d70 / FUN_140556d40, then FUN_14054b800
            self.left -= FRAME;
            if self.left <= 0.0 {
                self.mode = MODE_WALK;
                self.spot = None;
                out.push(ObjEvent::PhysicsMode(MODE_WALK));
            }
        }
        (m, out)
    }
}

/// FUN_14054ae70 head / FUN_14055e420: put a position on the scroll plane: into the
/// path frame, z = 0, back out.
pub fn on_plane(pos: V3, to_local: impl Fn(V3) -> V3, to_world: impl Fn(V3) -> V3) -> V3 {
    let mut l = to_local(pos);
    l[2] = 0.0;
    to_world(l)
}

/// MGOarashiPiglet slot 4 (FUN_14055a050): drifts over the screen once it was seen.
#[derive(Clone, Debug, PartialEq)]
pub struct Piglet {
    pub seen: bool,
    /// +0xd94: drift direction (screen-plane), +0xda0 speed.
    pub dir: V3,
    pub speed: f32,
    /// +0xda4: the wobble offset last frame; +0xdb4 phase, +0xdb8 radius, +0xdbc rate.
    pub wobble: V3,
    pub phase: f32,
    pub radius: f32,
    pub rate: f32,
    pub pos: V3,
}

impl Piglet {
    /// `screen` is Piglet's position on screen in -1..1 (FUN_140543c00), `scroll` the
    /// camera's move this frame (FUN_140543370).
    pub fn step(&mut self, screen: [f32; 2], scroll: V3, rng: &mut Rand) -> Vec<ObjEvent> {
        let mut out = Vec::new();
        let on = |v: f32| (-1.0..=1.0).contains(&v);
        if !self.seen && on(screen[0]) && on(screen[1]) {
            self.seen = true;
            if let Some((line, p)) = pick_voice(rng, &PIGLET_SEEN, 1.0) {
                out.push(ObjEvent::Voice {
                    who: Who::Piglet,
                    line: line as u16,
                    priority: p as i32,
                });
            }
        }
        if self.seen {
            let (sx, sy) = (screen[0], screen[1]);
            let leaving = (0.8 < sx && 0.0 < self.dir[0])
                || (sx < -0.8 && self.dir[0] < 0.0)
                || (0.8 < sy && 0.0 < self.dir[1])
                || (sy < -0.8 && self.dir[1] < 0.0);
            if leaving {
                let (mut a, mut b);
                loop {
                    a = rng.range(-1.0, 1.0);
                    b = rng.range(-1.0, 1.0);
                    if 0.001 <= a.abs() || 0.001 <= b.abs() {
                        break;
                    }
                }
                let mut na = a;
                if 0.7 < sx {
                    na = -a.abs();
                }
                if sx < -0.7 {
                    na = a.abs();
                }
                let mut nb = b;
                if 0.7 < sy {
                    nb = -b.abs();
                }
                if sy < -0.7 {
                    nb = b.abs();
                }
                self.dir = [na, nb, 0.0];
            }
            normalize(&mut self.dir);
        }
        // drift + scroll, then the wobble circle
        let base = sub(self.pos, self.wobble);
        let moved = add(
            base,
            add(scale(self.dir, FRAME * self.speed), [scroll[0], 0.0, 0.0]),
        );
        self.phase += FRAME * self.rate;
        while self.phase > std::f32::consts::PI {
            self.phase -= std::f32::consts::TAU;
        }
        while self.phase < -std::f32::consts::PI {
            self.phase += std::f32::consts::TAU;
        }
        let w = scale([self.phase.cos(), self.phase.sin(), 0.0], self.radius);
        self.pos = add(moved, w);
        self.wobble = sub(self.pos, moved);
        self.pos[2] = 0.0;
        out
    }
}

/// MGOarashiGimObj's drift (FUN_140559b60, the branch with no hit timer +0xd30): the
/// tornado spots and the blown props move on their MGIF row as Piglet does
/// (heading * speed, the scroll's x, the wobble circle) and bob up and down by
/// `amp * sin(2 pi t / period)` (+0xdc0 / +0xdc4 from the row's +0x1c / +0x1a).
/// FUN_140543380's pull toward the Wee spot while Sora's tornado runs
/// (FUN_14055bdb0) is not translated.
#[derive(Clone, Debug, PartialEq)]
pub struct BlownProp {
    /// +0xd94 heading, +0xda0 speed.
    pub dir: V3,
    pub speed: f32,
    /// +0xda4 the wobble (and bob) offset last frame; +0xdb4 phase, +0xdb8
    /// radius, +0xdbc rate.
    pub wobble: V3,
    pub phase: f32,
    pub radius: f32,
    pub rate: f32,
    /// +0xdc0 bob amplitude, +0xdc4 period, +0xdc8 clock, +0xdcc offset.
    pub bob_amp: f32,
    pub bob_period: f32,
    pub bob_t: f32,
    pub bob: f32,
    pub pos: V3,
}

/// FUN_14055bbe0: an angle back into -pi..pi.
fn wrap_pi(mut a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    if a <= 0.0 {
        while a < -PI {
            a += TAU;
        }
    } else {
        while PI < a {
            a -= TAU;
        }
    }
    a
}

impl BlownProp {
    /// One frame; `scroll_x` is the camera's move along x (FUN_140543370).
    pub fn step(&mut self, scroll_x: f32) {
        let base = sub(self.pos, self.wobble);
        let mut moved = add(base, scale(self.dir, FRAME * self.speed));
        moved[0] += scroll_x;
        self.phase = wrap_pi(FRAME * self.rate + self.phase);
        let w = scale([self.phase.cos(), self.phase.sin(), 0.0], self.radius);
        self.pos = add(moved, w);
        self.pos[1] += self.bob;
        self.wobble = sub(self.pos, moved);
        self.pos[2] = 0.0;
        if 0.0 < self.bob_period {
            let before = self.bob_t * std::f32::consts::TAU;
            self.bob_t += FRAME;
            while self.bob_period < self.bob_t {
                self.bob_t -= self.bob_period;
            }
            self.bob = (before / self.bob_period).sin() * self.bob_amp;
        }
    }
}

#[cfg(test)]
mod prop_tests {
    use super::*;

    fn tuning() -> PropTuning {
        PropTuning {
            reach_holding: 60.0,
            reach: 40.0,
            flight: 30.0,
            ring: RingBurst {
                rings: 2,
                per_ring: 5,
                delay: 6.0,
                lift: 10.0,
                turn: 0.1,
                takeable: 20.0,
            },
            ring_big: RingBurst {
                rings: 5,
                per_ring: 8,
                delay: 6.0,
                lift: 2.0,
                turn: 0.07,
                takeable: 30.0,
            },
            bursts: 5,
            burst_gap: 3.0,
            per_burst: 8,
            fan: 0.5,
            speed: 20.0,
            takeable: 60.0,
            fall: 40.0,
            limits: [3, 2, 1],
            limits_big: [4, 2, 1],
            limits_pot: [2, 1, 1],
        }
    }

    #[test]
    fn the_pot_hit_holding_pooh_bursts_five_times_three_frames_apart() {
        let t = tuning();
        let mut h = PropHits::default();
        assert_eq!(
            h.hit(PROP_POT, true, MODE_WALK, [0.0; 3], &t),
            vec![PropHit::Knocked]
        );
        let mut bursts = Vec::new();
        for f in 0..20 {
            for _ in 0..h.step() {
                bursts.push(f);
            }
        }
        assert_eq!(bursts, vec![0, 3, 6, 9, 12]);
        // Not holding: no bursts; the second hit breaks it.
        let mut h = PropHits::default();
        h.hit(PROP_POT, false, MODE_WALK, [0.0; 3], &t);
        assert_eq!(
            h.hit(PROP_POT, false, MODE_WALK, [0.0; 3], &t),
            vec![PropHit::Broken]
        );
        assert!(h.step() == 0 && h.done);
    }

    #[test]
    fn a_prop_at_its_limit_throws_its_ring_only_while_holding() {
        let t = tuning();
        let mut h = PropHits::default();
        assert_eq!(
            h.hit(PROP_BIG, true, MODE_WEE, [0.0; 3], &t),
            vec![PropHit::Knocked]
        );
        let out = h.hit(PROP_BIG, true, MODE_WEE, [0.0; 3], &t);
        match &out[..] {
            [PropHit::Ring(p), PropHit::Broken] => assert_eq!(p.len(), 40),
            o => panic!("{o:?}"),
        }
        let mut h = PropHits::default();
        assert_eq!(
            h.hit(PROP_PLAIN, false, MODE_GIANT, [0.0; 3], &t),
            vec![PropHit::Broken]
        );
    }

    #[test]
    fn a_thrown_prize_rises_falls_scrolls_and_flies_in() {
        let t = tuning();
        let mut p = ThrownPrize::burst([0.0; 3], &t);
        assert_eq!(p.len(), 8);
        let q = &mut p[3];
        q.step([1.0, 0.0, 0.0], |_| false);
        assert!(q.pos[1] < 0.0, "rises (game y down)");
        let mut top = q.pos[1];
        for _ in 0..58 {
            q.step([1.0, 0.0, 0.0], |_| false);
            top = top.min(q.pos[1]);
        }
        assert!(q.pos[1] > top, "falls again");
        // Ages 59 and 60 are not past +0x100 (60); 61 is.
        assert_eq!(q.step([0.0; 3], |_| true), PrizeStep::Flying);
        assert_eq!(q.step([0.0; 3], |_| true), PrizeStep::Flying);
        assert_eq!(q.step([0.0; 3], |_| true), PrizeStep::Taken);
        let mut f = StraightFlight::new(q.kind, [100.0, 0.0, 0.0], [0.0; 3], 4.0);
        assert!(f.step([0.0; 3]));
        assert!((f.pos[0] - 75.0).abs() < 1e-3);
        assert!(f.step([0.0; 3]) && f.step([0.0; 3]) && !f.step([0.0; 3]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t() -> RescueObjTuning {
        RescueObjTuning {
            accel: 0.5,
            decel: 0.93,
            wee_frames: 50.0,
            giant_frames: 38.0,
            wee_accel: 0.0,
            wee_decel: 0.0,
            idle_min: 600.0,
            idle_max: 900.0,
        }
    }

    #[test]
    fn rescue_needs_pooh_in_hand() {
        let mut p = RescuePlayer::default();
        let near = RescueNear {
            piglet: Some((100.0, 200.0)),
            pooh: Some((50.0, 200.0)),
            holding: false,
            ..Default::default()
        };
        let o = p.offers(&near);
        assert!(o.contains(&Command::GrabPooh));
        assert!(!o.contains(&Command::Rescue));
        let near = RescueNear {
            holding: true,
            ..near
        };
        let o = p.offers(&near);
        assert!(o.contains(&Command::Rescue));
        let ev = p.on_command(Command::Rescue, &t(), false);
        assert_eq!(ev[0], ObjEvent::Signal(0x15));
    }

    #[test]
    fn tornado_lasts_its_frames() {
        let t = t();
        let mut p = RescuePlayer::default();
        let near = RescueNear {
            wee: Some((10.0, 200.0)),
            ..Default::default()
        };
        assert!(p.offers(&near).contains(&Command::WeeTornado));
        p.on_command(Command::WeeTornado, &t, false);
        assert_eq!(p.mode, MODE_WEE);
        assert!(p.offers(&near).is_empty());
        let mut n = 0;
        while p.mode != MODE_WALK {
            p.step([1.0, 0.0, 0.0], &t);
            n += 1;
        }
        assert_eq!(n, 50);
    }

    #[test]
    fn blown_prop_drifts_scrolls_and_bobs() {
        let mut p = BlownProp {
            dir: [1.0, 0.0, 0.0],
            speed: 2.0,
            wobble: [0.0; 3],
            phase: 0.0,
            radius: 0.0,
            rate: 0.0,
            bob_amp: 10.0,
            bob_period: 4.0,
            bob_t: 0.0,
            bob: 0.0,
            pos: [0.0, 100.0, 0.0],
        };
        p.step(3.0);
        assert_eq!(p.pos, [5.0, 100.0, 0.0]);
        p.step(0.0);
        // the bob set last frame (sin(2 pi * 0 / 4) = 0) then sin(2 pi / 4) * 10
        assert_eq!(p.pos[0], 7.0);
        assert!((p.bob - 10.0).abs() < 1e-4);
        p.step(0.0);
        assert!((p.pos[1] - 110.0).abs() < 1e-3);
    }

    #[test]
    fn walk_blends() {
        let mut v = [0.0; 3];
        let m = walk(&mut v, [10.0, 5.0, 0.0], 0.5, 0.93);
        assert_eq!(v, [5.0, 2.5, 0.0]);
        assert_eq!(m, [5.0, 2.5, 0.0]);
        walk(&mut v, [0.0; 3], 0.5, 0.93);
        assert!((v[0] - 4.65).abs() < 1e-5);
    }

    #[test]
    fn piglet_turns_back_at_the_edge() {
        let mut p = Piglet {
            seen: false,
            dir: [1.0, 0.0, 0.0],
            speed: 2.0,
            wobble: [0.0; 3],
            phase: 0.0,
            radius: 0.0,
            rate: 0.0,
            pos: [0.0; 3],
        };
        let mut r = Rand::new(9);
        assert!(!p.step([0.0, 0.0], [0.0; 3], &mut r).is_empty());
        p.step([0.9, 0.0], [0.0; 3], &mut r);
        assert!(p.dir[0] <= 0.0);
        let q = on_plane([5.0, 6.0, 7.0], |v| v, |v| v);
        assert_eq!(q, [5.0, 6.0, 0.0]);
    }
}
