//! The Gummi flight's HUD on `gumibattle/sprite/<lang>/sprite.bar` (the
//! sprite set the result panel uses; gb::SPRITE players, FUN_1401f3460(sys,
//! seq, group)), from the HUD task FUN_140211970:
//! - gb::MENU_MEDAL (DAT_14072c288, set-up FUN_140233eb0, frame
//!   FUN_1402341c0): the medal gauge. A frame (SEQD 8, group 0x32 then its
//!   loop 0x33) with nine pips turned 40° apart (lit 0xb for each medal
//!   toward the next value, else 0xc), the value's picture (SEQD 0), the
//!   value's two digits (0x19 + digit) and the ships destroyed (four digits,
//!   groups 0..9, the result's +6).
//! - gb::MENU_SCORE (DAT_14072c328, FUN_140234e50 / FUN_140235030): the
//!   score. A frame (SEQD 8, 0x4a then 0x4b) and seven digits (an eighth
//!   past 9,999,999); the last digit has glyphs of its own.
//!
//! Both frames start 85 units left of the 4:3 layout (FUN_1401f33d0(-0x55)),
//! read their place from the frame's animated context each frame and lay
//! their parts from the frame group's anchor (+0x10 / +0x14) and pitch
//! (+0x20), each digit advancing by its own group's +0x1c. Both fade to 0.3
//! at 0.05 a tick while the ship is in the top-left corner (field x < −20,
//! y < −70) and back to 1 when it leaves.
//!
//! - gb::MENU_GAUGE (set-up FUN_140236360, frame FUN_140235cd0): the ship's
//!   HP, on SEQD 3. Three frame parts (0x21, 0x27, 0x2a, each then its loop
//!   0x22, 0x28, 0x2b) start 85 units right (FUN_1401f33d0(0x55)); the ring
//!   (0x14, or 0x18 while the HP is low, FUN_140226260) and two bars sit at
//!   the second part's shifted place. The bars (0x16, then
//!   0x17) are each hidden under a gb::CIRCLE_MASK (`circle_mask`) whose
//!   cover is the HP lost: 0x17's at once, (1 − hp/max)·360°, 0x16's at a
//!   share that eases toward it by 0.1 a frame (+0x194, DAT_1406239f8), so
//!   it trails a hit. The gauge fades as the others do while the ship is in
//!   the bottom-right corner (field x > 120, y > 70).
//!
//! - gb::MENU_RANK (DAT_14072c548, frame FUN_140232fa0): each step up the
//!   rank (FUN_1402333b0) restarts it on SEQD 6, shifted 85 right: a banner
//!   (0x10 on the flight's first step, else 0x11) and the rank's picture
//!   (ranks 1..5 groups 4..0, higher 5). Once the picture's place has moved
//!   off zero, a rank of 7..16 adds its number (0x12..0x1b) there, drawn at
//!   the picture's own alpha (its colour's alpha / 128). The parts stay
//!   until the next step or the HUD's end.
//!
//! - The close (FUN_140211820 at the goal, the flight's phase 0xe): MEDAL,
//!   SCORE and GAUGE go to state 3, which runs no frame and gives each part
//!   a fade (FUN_1401f38f0(part, 20)): its alpha (+0x1c0) falls by a
//!   twentieth of what it was each tick, to 0 (FUN_1401f33e0). RANK's
//!   state 3 releases its parts at once (FUN_140232eb0).
//!
//! - The lock-on's reticle (FUN_140219470): SEQD 5 group 9, made anew for
//!   each new target (FUN_1401f3460(sys, 5, 9)) and placed each frame at
//!   the place the flight hands it (FUN_1401f3f10). A new target removes
//!   the old reticle at once: its ring of two (DAT_140af8080) steps by 2
//!   and wraps at 2 (DAT_140af807c), so only slot 0 is used and the old
//!   reticle there is deleted after FUN_1401f3dd0 turned it to group 8.
//!   When the target goes with none to follow, the reticle plays group 8
//!   (FUN_1401f3dd0(·, 8)) where it last was and goes at its end
//!   (FUN_1401f3b30, FUN_1401f36e0 setting +0x1d0 bit 0).
//!
//! [Not built] MENU_GAUGE's row of 0x1b parts (one per FUN_1401f8140(·, 4),
//! lit 0x1a by a count, or all 0x19), its SEQD 2 part (FUN_1401ffad0's
//! 1..8) and its 0x1d part with a text (FUN_140225e00); MENU_ITEM,
//! MENU_SWORDCOMBO, MENU_ITEMLIST and MENU_ADVICE; the goal task's HUD
//! (FUN_140231aa0).
use crate::circle_mask::CircleMask;
use crate::field_command_menu::Font;
use crate::sprite_player::{Id, Sprites};
use data::sprite_sequence::{Quad, Sequence};

/// FUN_1401f33d0(frame, -0x55): the frames' shift left.
const SHIFT: f32 = -85.;
/// DAT_1405b61f0: the pips' turn apart (−40°).
const PIP_TURN: f32 = -0.698_131_7;
/// DAT_1406239e4 a tick, between DAT_140623a28 and 1.
const FADE_STEP: f32 = 0.05;
const FADE_LOW: f32 = 0.3;
/// DAT_1405b541c / DAT_1405b61f4: the ship's corner under the HUD.
const CORNER: [f32; 2] = [-20., -70.];
/// SEQD 8 holds the HUD's parts; SEQD 0 the medal value's pictures.
const HUD: usize = 8;
const PICTURES: usize = 0;
/// SEQD 3: the HP gauge's parts.
const GAUGE: usize = 3;
/// SEQD 6: MENU_RANK's parts.
const RANK: usize = 6;
/// SEQD 5 group 9: the lock-on's reticle.
const RETICLE: usize = 5;
const RETICLE_GROUP: usize = 9;
/// SEQD 5 group 8: the reticle letting its target go (FUN_1401f3dd0).
const RETICLE_RELEASE: usize = 8;
/// FUN_1401f33d0(part, 0x55).
const GAUGE_SHIFT: f32 = 85.;
/// DAT_1405b5330 / DAT_1405b5720: the ship's corner under the gauge.
const GAUGE_CORNER: [f32; 2] = [120., 70.];
/// DAT_1405b5738: the close's fade, in ticks.
const CLOSE_TICKS: f32 = 20.;
/// DAT_1406239f8: the trailing bar's ease a frame.
const LAG_EASE: f32 = 0.1;
/// FUN_140241d10: the masks' square.
const MASK_SIZE: i32 = 100;
/// DAT_1405b4fe4: a share of the HP to the masks' degrees.
const FULL_TURN: f32 = 360.;
/// The gauge's draw passes by sprite priority: the frame and ring, the
/// trailing bar, the bar and the part drawn over them.
const BACK: u32 = 1;
const LAG_BAR: u32 = 2;
const BAR: u32 = 3;
const FRONT: u32 = 4;

/// What the HUD shows this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Numbers {
    /// The medal value (0..30), its tens toward the next (0..9) and whether
    /// it rose since the last hit (DAT_14072b2cc bit 1).
    pub medal_value: i32,
    pub medal_tens: i32,
    pub medal_risen: bool,
    /// The result's +6: ships destroyed.
    pub destroyed: u32,
    pub score: i32,
    /// The ship's HP and maximum (FUN_140225f50 / FUN_140225f60) and
    /// whether it is low (FUN_140226260); no gauge without them.
    pub hp: Option<(i32, i32)>,
    pub hp_low: bool,
    /// The ship's hits so far and the last one's kind (HP +0x50: 2 light,
    /// 3, 4 heavy). A new hit is FUN_1401ffdb0's one-update flag.
    pub hits: u32,
    pub hit_kind: u8,
    /// The flight's rank, its steps so far and whether the last one was
    /// the flight's first (MENU_RANK's +0x30).
    pub rank: u8,
    pub rank_steps: u32,
    pub rank_first: bool,
}

struct Medal {
    frame: Id,
    pips: [Id; 9],
    picture: Id,
    /// Units, tens.
    value: [Id; 2],
    /// Least significant first.
    destroyed: [Id; 4],
    alpha: f32,
}

struct Score {
    frame: Id,
    /// Least significant first.
    digits: [Id; 7],
    eighth: Option<Id>,
    alpha: f32,
}

struct Gauge {
    /// +8, +0x10 (the place the rest follows), +0x18.
    parts: [Id; 3],
    /// +0x20.
    ring: Id,
    /// +0x30 (0x16) and +0x40 (0x17).
    lag_bar: Id,
    bar: Id,
    /// +0x194: the trailing bar's share of the HP lost.
    lag: f32,
    /// +0x18c.
    alpha: f32,
    /// +0x170 (over the trailing bar) and +0x158 (over the bar).
    masks: [CircleMask; 2],
    /// The hits already shown.
    hits_seen: u32,
}

/// MENU_RANK's parts: +8 the banner, +0x10 the picture, +0x18 the number.
struct RankShow {
    banner: Id,
    picture: Id,
    number: Option<Id>,
    rank: u8,
}

#[derive(Default)]
pub struct FlightHud {
    /// One sprite list per SEQD.
    sprites: Vec<Sprites>,
    medal: Option<Medal>,
    score: Option<Score>,
    gauge: Option<Gauge>,
    rank: Option<RankShow>,
    /// The rank steps already shown.
    rank_seen: u32,
    /// Once closed: each part's list, the part and its fade a tick
    /// (+0x1c4).
    closing: Option<Vec<(usize, Id, f32)>>,
    /// The lock-on's target (the flight's enemy index, none while the
    /// reticle plays its release) and its reticle.
    reticle: Option<(Option<usize>, Id)>,
    /// The view-turn alert's three marks and their pops, in
    /// [`ALERT_MARKS`]' order.
    alerts: [AlertMark; 3],
}

/// One of the alert's marks (DAT_140aeb5b0 + 0x3008 + 8 k) and its pop
/// (+0x3020 + 8 k) with the pop's time left (+0x3040 + 4 k).
#[derive(Clone, Copy, Debug, Default)]
struct AlertMark {
    mark: Option<Id>,
    pop: Option<Id>,
    timer: f32,
}

/// SEQD 5 groups of the alert's marks (FUN_1401f5000 state 1,
/// FUN_1401f56d0), for the flight's alert bits 0x10 (the opposite turn),
/// 0x20 (the next) and 0x40 (the one before): the mark's own group, the
/// group it rests on, its flash, the pop it makes, the pop's close and the
/// pop's sound (FUN_140212650).
struct AlertSpec {
    mark: usize,
    rest: usize,
    flash: usize,
    pop: usize,
    pop_close: usize,
    sound: u32,
}

const ALERT_MARKS: [AlertSpec; 3] = [
    AlertSpec {
        mark: 0x22,
        rest: 0x23,
        flash: 0x1b,
        pop: 0x2a,
        pop_close: 0x29,
        sound: 0xf36ad,
    },
    AlertSpec {
        mark: 0x1f,
        rest: 0x20,
        flash: 0x1a,
        pop: 0x28,
        pop_close: 0x27,
        sound: 0xf36ab,
    },
    AlertSpec {
        mark: 0x25,
        rest: 0x26,
        flash: 0x1c,
        pop: 0x2c,
        pop_close: 0x2b,
        sound: 0xf36ac,
    },
];

/// FUN_1401f56d0: a pop lasts 60 ticks (0x42700000) unless the field turns.
const ALERT_POP_TICKS: f32 = 60.;

fn g(seq: &Sequence, group: usize) -> Option<&data::sprite_sequence::AnimationGroup> {
    seq.groups.get(group)
}

/// FUN_1402341c0's picture for a value: 2 + 3·(value − 1), or 3 + … once it
/// rose since the last hit; none at value 0 with no tens, nor at 30 not
/// risen (its table stops at 29).
fn picture_group(n: &Numbers) -> usize {
    if n.medal_value == 0 && n.medal_tens == 0 {
        return 0;
    }
    let v = n.medal_value;
    let top = if n.medal_risen { 30 } else { 29 };
    if (1..=top).contains(&v) {
        (2 + 3 * (v - 1) + i32::from(n.medal_risen)) as usize
    } else {
        0
    }
}

/// FUN_140235030's glyph for a score digit: the last digit's own set.
fn score_group(digit: u32, last: bool) -> usize {
    match (digit, last) {
        (0, _) => 0x34,
        (d, true) => 0x35 + 2 * d as usize,
        (d, false) => 0x34 + 2 * d as usize,
    }
}

impl FlightHud {
    fn list(&mut self, seq: usize) -> &mut Sprites {
        if self.sprites.len() <= seq {
            self.sprites.resize_with(seq + 1, Sprites::default);
        }
        &mut self.sprites[seq]
    }

    fn make(&mut self, seqs: &[Sequence], seq: usize, group: usize, lp: Option<usize>) -> Id {
        self.list(seq)
            .create(&seqs[seq], BACK, seq, group, lp, None)
    }

    /// FUN_140236360: the gauge's parts, in its order.
    fn build_gauge(&mut self, seqs: &[Sequence], hits: u32) {
        if seqs.get(GAUGE).is_none_or(|s| s.groups.len() <= 0x2b) {
            return;
        }
        let part = |hud: &mut Self, group: usize, lp: Option<usize>, prio: u32| {
            hud.list(GAUGE)
                .create(&seqs[GAUGE], prio, GAUGE, group, lp, None)
        };
        let a = part(self, 0x21, Some(0x22), BACK);
        let frame = part(self, 0x27, Some(0x28), BACK);
        let ring = part(self, 0x14, None, BACK);
        let lag_bar = part(self, 0x16, None, LAG_BAR);
        let bar = part(self, 0x17, None, BAR);
        let c = part(self, 0x2a, Some(0x2b), FRONT);
        for id in [a, frame, c] {
            self.list(GAUGE).get_mut(id).base = [GAUGE_SHIFT, 0.];
        }
        let mask = CircleMask {
            centre: [0.; 2],
            size: MASK_SIZE,
            angle: 0.,
        };
        self.gauge = Some(Gauge {
            parts: [a, frame, c],
            ring,
            lag_bar,
            bar,
            lag: 0.,
            alpha: 1.,
            masks: [mask; 2],
            hits_seen: hits,
        });
    }

    /// FUN_1402333b0 then FUN_140232fa0 state 1: the parts for a new rank.
    fn show_rank(&mut self, seqs: &[Sequence], rank: u8, first: bool) {
        if seqs.get(RANK).is_none_or(|s| s.groups.len() <= 0x1b) {
            return;
        }
        if let Some(old) = self.rank.take() {
            let list = self.list(RANK);
            for id in [old.banner, old.picture].into_iter().chain(old.number) {
                list.kill(id);
            }
        }
        let picture = match rank {
            1 => 4,
            2 => 3,
            3 => 2,
            4 => 1,
            5 => 0,
            _ => 5,
        };
        let banner = self.make(seqs, RANK, if first { 0x10 } else { 0x11 }, None);
        let picture = self.make(seqs, RANK, picture, None);
        for id in [banner, picture] {
            self.list(RANK).get_mut(id).base = [GAUGE_SHIFT, 0.];
        }
        self.rank = Some(RankShow {
            banner,
            picture,
            number: None,
            rank,
        });
    }

    /// FUN_140232fa0 state 2: the number past rank 6 follows the picture.
    fn rank_frame(&mut self, seqs: &[Sequence], mut r: RankShow) -> RankShow {
        let p = self.list(RANK).get(r.picture);
        let at = [p.offset[0] + p.ctx[0], p.offset[1] + p.ctx[1]];
        let alpha = p.ctx_color[3];
        match r.number {
            None if (7..=16).contains(&r.rank) && at.map(|v| v as i32) != [0, 0] => {
                let id = self.make(seqs, RANK, 0x12 + usize::from(r.rank - 7), None);
                self.list(RANK).get_mut(id).base = [GAUGE_SHIFT, 0.];
                r.number = Some(id);
            }
            Some(id) => {
                let s = self.list(RANK).get_mut(id);
                s.offset = at;
                s.multiplier[3] = alpha;
            }
            None => {}
        }
        r
    }

    /// FUN_140235cd0's ring, bars and masks.
    fn gauge_frame(
        &mut self,
        seqs: &[Sequence],
        mut g: Gauge,
        n: &Numbers,
        ship: [f32; 2],
        dt: f32,
    ) -> Gauge {
        let (hp, max) = n.hp.unwrap_or((1, 1));
        // A part whose group has run out goes back to its loop.
        for (id, group) in g.parts.into_iter().zip([0x22, 0x28, 0x2b]) {
            if self.list(GAUGE).done(id) {
                self.show(seqs, GAUGE, id, group);
            }
        }
        // A hit plays its kind's group on the second part.
        if n.hits > g.hits_seen {
            g.hits_seen = n.hits;
            let group = match n.hit_kind {
                2 => Some(0x25),
                3 => Some(0x24),
                4 => Some(0x23),
                _ => None,
            };
            if let Some(group) = group {
                self.show(seqs, GAUGE, g.parts[1], group);
            }
        }
        self.show(seqs, GAUGE, g.ring, if n.hp_low { 0x18 } else { 0x14 });
        // FUN_1401f39c0 reads the place before FUN_1401f33d0's shift, which
        // FUN_140235cd0 then adds (+0x55); the context here holds it already.
        let at = self.list(GAUGE).context(g.parts[1]);
        for id in [g.ring, g.lag_bar, g.bar] {
            self.list(GAUGE).get_mut(id).base = at;
        }
        let lost = 1. - hp as f32 / max.max(1) as f32;
        g.masks[0] = CircleMask {
            centre: at,
            size: MASK_SIZE,
            angle: g.lag * FULL_TURN,
        };
        g.masks[1] = CircleMask {
            centre: at,
            size: MASK_SIZE,
            angle: lost * FULL_TURN,
        };
        g.lag += (lost - g.lag) * LAG_EASE;
        let under = ship[0] > GAUGE_CORNER[0] && ship[1] > GAUGE_CORNER[1];
        g.alpha = if under {
            g.alpha - dt * FADE_STEP
        } else {
            g.alpha + dt * FADE_STEP
        }
        .clamp(FADE_LOW, 1.);
        let parts = g.parts.into_iter().chain([g.ring, g.lag_bar, g.bar]);
        for id in parts.collect::<Vec<_>>() {
            self.list(GAUGE).get_mut(id).multiplier[3] = g.alpha;
        }
        g
    }

    /// FUN_140233eb0 / FUN_140234e50 state 1: the parts.
    fn build(&mut self, seqs: &[Sequence]) {
        if seqs.len() <= HUD {
            return;
        }
        let frame = self.make(seqs, HUD, 0x32, Some(0x33));
        self.list(HUD).get_mut(frame).base = [SHIFT, 0.];
        let pips = std::array::from_fn(|_| self.make(seqs, HUD, 0xc, None));
        let picture = self.make(seqs, PICTURES, 0, None);
        let value = [
            self.make(seqs, HUD, 0x19, None),
            self.make(seqs, HUD, 0x23, None),
        ];
        let destroyed =
            std::array::from_fn(|k| self.make(seqs, HUD, if k == 0 { 0x19 } else { 10 }, None));
        self.medal = Some(Medal {
            frame,
            pips,
            picture,
            value,
            destroyed,
            alpha: 1.,
        });
        let frame = self.make(seqs, HUD, 0x4a, Some(0x4b));
        self.list(HUD).get_mut(frame).base = [SHIFT, 0.];
        let digits =
            std::array::from_fn(|k| self.make(seqs, HUD, if k == 0 { 0x34 } else { 0x48 }, None));
        self.score = Some(Score {
            frame,
            digits,
            eighth: None,
            alpha: 1.,
        });
    }

    /// Sets a part's group unless it already plays it (FUN_1401f3dd0).
    fn show(&mut self, seqs: &[Sequence], seq: usize, id: Id, group: usize) {
        if group >= seqs[seq].groups.len() {
            return;
        }
        let s = self.list(seq);
        if s.get(id).player.group != group {
            s.set(&seqs[seq], id, group, None);
        }
    }

    /// FUN_140211820: the HUD's close. The rank's parts go at once; every
    /// other part fades from its alpha to 0 over 20 ticks.
    pub fn close(&mut self) {
        if self.closing.is_some() {
            return;
        }
        if let Some(r) = self.rank.take() {
            let list = self.list(RANK);
            for id in [r.banner, r.picture].into_iter().chain(r.number) {
                list.kill(id);
            }
        }
        let mut fades = Vec::new();
        for (k, list) in self.sprites.iter().enumerate() {
            for (i, s) in list.list.iter().enumerate() {
                if !s.dead {
                    fades.push((k, Id(i), s.multiplier[3] / CLOSE_TICKS));
                }
            }
        }
        self.closing = Some(fades);
    }

    pub fn closed(&self) -> bool {
        self.closing.is_some()
    }

    /// FUN_1401f3dd0: `group` played unless the sprite already plays it.
    fn play(&mut self, seqs: &[Sequence], seq: usize, id: Id, group: usize) {
        if self.list(seq).get(id).player.group != group {
            self.list(seq).set(&seqs[seq], id, group, None);
        }
    }

    /// The view-turn alert for one frame (FUN_1401f56d0, run by FUN_1401f5000
    /// state 2): the marks are made at the first frame (state 1); each bit
    /// of `bits` (0x10, 0x20, 0x40, set by the stage's gb::ALERT cues) flashes
    /// its mark and makes its pop for 60 ticks, which ends early while the
    /// field `turning` (FUN_1401e9ae0). The sounds of the pops made.
    /// [Not built] The marks' other use: bits 2, 4 and 8 of +0x304c, set from
    /// counts of the 256 slots' flags 0x10/0x20/0x40, which nothing here
    /// reads.
    pub fn alert(&mut self, seqs: &[Sequence], bits: u8, turning: bool, dt: f32) -> Vec<u32> {
        let mut sounds = Vec::new();
        let Some(seq) = seqs.get(RETICLE) else {
            return sounds;
        };
        let has = |g: usize| seq.groups.len() > g;
        if self.closing.is_some() {
            return sounds;
        }
        for (k, spec) in ALERT_MARKS.iter().enumerate() {
            if !(has(spec.mark) && has(spec.rest) && has(spec.flash)) {
                continue;
            }
            if self.alerts[k].mark.is_none() {
                self.alerts[k].mark = Some(self.make(seqs, RETICLE, spec.mark, None));
                continue;
            }
            let mark = self.alerts[k].mark.unwrap();
            if self.list(RETICLE).done(mark) {
                self.play(seqs, RETICLE, mark, spec.rest);
            }
            let flash = bits & (0x10 << k) != 0;
            if flash {
                self.list(RETICLE)
                    .set(&seqs[RETICLE], mark, spec.flash, None);
            }
            let made = flash && self.alerts[k].pop.is_none() && has(spec.pop);
            if made {
                self.alerts[k].pop = Some(self.make(seqs, RETICLE, spec.pop, None));
                self.alerts[k].timer = ALERT_POP_TICKS;
                sounds.push(spec.sound);
            }
            // The turning test runs after the first pop is made and before
            // the other two are.
            if turning && (k == 0 || !made) {
                self.alerts[k].timer = 0.;
            }
            if 0. < self.alerts[k].timer {
                self.alerts[k].timer -= dt;
            } else if let Some(pop) = self.alerts[k].pop {
                if self.list(RETICLE).done(pop) {
                    self.list(RETICLE).kill(pop);
                    self.alerts[k].pop = None;
                } else if has(spec.pop_close) {
                    self.play(seqs, RETICLE, pop, spec.pop_close);
                }
            }
        }
        sounds
    }

    /// The lock-on's target and its place in layout units (512 by 416,
    /// from the top left), or none.
    pub fn reticle(&mut self, seqs: &[Sequence], lock: Option<(usize, [f32; 2])>) {
        if self.closing.is_some()
            || seqs
                .get(RETICLE)
                .is_none_or(|s| s.groups.len() <= RETICLE_GROUP)
        {
            return;
        }
        if let Some((Some(target), id)) = self.reticle
            && lock.is_none_or(|(t, _)| t != target)
        {
            if lock.is_none() && seqs[RETICLE].groups.len() > RETICLE_RELEASE {
                self.list(RETICLE)
                    .close(&seqs[RETICLE], id, RETICLE_RELEASE);
                self.reticle = Some((None, id));
            } else {
                self.list(RETICLE).kill(id);
                self.reticle = None;
            }
        }
        if let Some((None, id)) = self.reticle
            && (lock.is_some() || !self.list(RETICLE).alive(id))
        {
            self.list(RETICLE).kill(id);
            self.reticle = None;
        }
        let Some((target, at)) = lock else {
            return;
        };
        let id = match self.reticle {
            Some((_, id)) => id,
            None => {
                let id = self.make(seqs, RETICLE, RETICLE_GROUP, None);
                self.reticle = Some((Some(target), id));
                id
            }
        };
        self.list(RETICLE).get_mut(id).base = at;
    }

    /// One HUD frame (FUN_1402341c0, FUN_140235030), with the ship's field
    /// offset for the fade. Once closed, the parts only play and fade
    /// (FUN_1401f33e0).
    pub fn tick(&mut self, seqs: &[Sequence], n: &Numbers, ship: [f32; 2], dt: f32) {
        if let Some(fades) = self.closing.take() {
            for (k, s) in self.sprites.iter_mut().enumerate() {
                if let Some(seq) = seqs.get(k) {
                    s.update(seq);
                }
            }
            for &(k, id, step) in &fades {
                let s = self.sprites[k].get_mut(id);
                s.multiplier[3] = (s.multiplier[3] - dt * step).max(0.);
            }
            self.closing = Some(fades);
            return;
        }
        if self.medal.is_none() {
            self.build(seqs);
        }
        if seqs.len() <= HUD {
            return;
        }
        for (k, s) in self.sprites.iter_mut().enumerate() {
            s.update(&seqs[k]);
        }
        let under = ship[0] < CORNER[0] && ship[1] < CORNER[1];
        let fade = |a: f32| {
            let a = if under {
                a - dt * FADE_STEP
            } else {
                a + dt * FADE_STEP
            };
            a.clamp(FADE_LOW, 1.)
        };
        if let Some(m) = self.medal.take() {
            let m = self.medal_frame(seqs, m, n, fade);
            self.medal = Some(m);
        }
        if let Some(s) = self.score.take() {
            let s = self.score_frame(seqs, s, n, fade);
            self.score = Some(s);
        }
        if self.gauge.is_none() && n.hp.is_some() {
            self.build_gauge(seqs, n.hits);
        }
        if let Some(g) = self.gauge.take() {
            let g = self.gauge_frame(seqs, g, n, ship, dt);
            self.gauge = Some(g);
        }
        if n.rank_steps > self.rank_seen {
            self.rank_seen = n.rank_steps;
            self.show_rank(seqs, n.rank, n.rank_first);
        }
        if let Some(r) = self.rank.take() {
            let r = self.rank_frame(seqs, r);
            self.rank = Some(r);
        }
    }

    fn medal_frame(
        &mut self,
        seqs: &[Sequence],
        mut m: Medal,
        n: &Numbers,
        fade: impl Fn(f32) -> f32,
    ) -> Medal {
        for (i, &pip) in m.pips.iter().enumerate() {
            let group = if (i as i32) < n.medal_tens { 0xb } else { 0xc };
            self.show(seqs, HUD, pip, group);
        }
        self.show(seqs, PICTURES, m.picture, picture_group(n));
        let mut v = n.medal_value.max(0) as u32;
        for &d in &m.value {
            self.show(seqs, HUD, d, 0x19 + (v % 10) as usize);
            v /= 10;
        }
        let mut d = n.destroyed;
        for &part in &m.destroyed {
            self.show(seqs, HUD, part, (d % 10) as usize);
            d /= 10;
            if d == 0 {
                break;
            }
        }
        // The frame's place and its group's anchor and pitch.
        let hud = &seqs[HUD];
        let at = self.list(HUD).context(m.frame);
        let fg = g(hud, self.list(HUD).get(m.frame).player.group);
        let (ax, ay, pitch) = fg.map_or((0., 0., 0.), |k| {
            (
                k.light_position_x as f32,
                k.text_position_y as f32,
                k.text_position_x as f32,
            )
        });
        for (i, &pip) in m.pips.iter().enumerate() {
            let s = self.list(HUD).get_mut(pip);
            s.base = at;
            s.rotation = i as f32 * PIP_TURN;
        }
        self.list(PICTURES).get_mut(m.picture).base = at;
        let advance = |list: &Sprites, id: Id| {
            g(hud, list.get(id).player.group).map_or(0., |k| k.ui_padding as f32)
        };
        let mut x = at[0] + ax;
        for &d in m.value.iter().rev() {
            let list = self.list(HUD);
            list.get_mut(d).base = [x, at[1] + ay];
            x += advance(list, d);
        }
        let mut x = at[0] + ax + pitch;
        for &d in m.destroyed.iter().rev() {
            let list = self.list(HUD);
            list.get_mut(d).base = [x, at[1] + ay];
            x += advance(list, d);
        }
        m.alpha = fade(m.alpha);
        let a = m.alpha;
        let hud_parts = [m.frame]
            .into_iter()
            .chain(m.pips)
            .chain(m.value)
            .chain(m.destroyed);
        for id in hud_parts.collect::<Vec<_>>() {
            self.list(HUD).get_mut(id).multiplier[3] = a;
        }
        self.list(PICTURES).get_mut(m.picture).multiplier[3] = a;
        m
    }

    fn score_frame(
        &mut self,
        seqs: &[Sequence],
        mut s: Score,
        n: &Numbers,
        fade: impl Fn(f32) -> f32,
    ) -> Score {
        let mut v = n.score.max(0) as u32;
        let mut more = false;
        for (k, &d) in s.digits.iter().enumerate() {
            self.show(seqs, HUD, d, score_group(v % 10, k == 0));
            v /= 10;
            if v == 0 {
                break;
            }
            more = k == s.digits.len() - 1;
        }
        if more {
            match s.eighth {
                None => s.eighth = Some(self.make(seqs, HUD, 0x34, None)),
                Some(e) => self.show(seqs, HUD, e, score_group(v % 10, false)),
            }
        }
        let hud = &seqs[HUD];
        let at = self.list(HUD).context(s.frame);
        let fg = g(hud, self.list(HUD).get(s.frame).player.group);
        let (ax, ay) = fg.map_or((0., 0.), |k| {
            (k.light_position_x as f32, k.text_position_y as f32)
        });
        let pad = |list: &Sprites, id: Id| {
            g(hud, list.get(id).player.group).map_or(0., |k| k.ui_padding as f32)
        };
        let mut x = at[0] + ax;
        let mut tighten = 0.;
        if let Some(e) = s.eighth {
            let list = self.list(HUD);
            list.get_mut(e).base = [x, at[1] + ay];
            tighten = 2.;
            x += pad(list, e) - 2.;
        }
        for &d in s.digits.iter().rev() {
            let list = self.list(HUD);
            list.get_mut(d).base = [x, at[1] + ay];
            x += pad(list, d) - tighten;
        }
        s.alpha = fade(s.alpha);
        let a = s.alpha;
        let parts: Vec<Id> = [s.frame]
            .into_iter()
            .chain(s.digits)
            .chain(s.eighth)
            .collect();
        for id in parts {
            self.list(HUD).get_mut(id).multiplier[3] = a;
        }
        s
    }

    /// The draw list by SEQD (each SEQD draws from the image of its number),
    /// the gauge's bars with the masks over them.
    pub fn draw(&self, seqs: &[Sequence]) -> Vec<(usize, Vec<Quad>, Option<CircleMask>)> {
        let font = Font {
            widths: &[],
            pad: 0,
        };
        let mut out = Vec::new();
        let mut pass = |k: usize, prio: u32, mask: Option<CircleMask>| {
            let (Some(s), Some(seq)) = (self.sprites.get(k), seqs.get(k)) else {
                return;
            };
            for (_, quads) in s.draw_where(seq, &font, |p| p == prio) {
                out.push((k, quads, mask));
            }
        };
        for k in 0..self.sprites.len() {
            pass(k, BACK, None);
        }
        if let Some(g) = &self.gauge {
            pass(GAUGE, LAG_BAR, Some(g.masks[0]));
            pass(GAUGE, BAR, Some(g.masks[1]));
            pass(GAUGE, FRONT, None);
        }
        out
    }
}
