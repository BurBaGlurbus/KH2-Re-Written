//! Hunny Slider (`Ti::MGHachimitsu`, po_07): Sora (`MGHachimitsuPlayer`, objentry
//! 0x35c, physics mode 3), Pooh beside him (`MGHachimitsuPo`, 0x65e), the sled 0x661,
//! the gopher (`MGHachimitsuGopher`), the hazards (objentry subtype 0x15) and the
//! reaction commands. The course itself (MPOP, path, segments, pods, scoring) is the
//! committed `games::HunnySlider`.
//!
//! Lateral positions are in centimetres across the course frame (MGHachimitsu +0x170).

use crate::pooh::formats::SliderTuning;
use crate::pooh::objects::common::*;

/// FUN_14055d090: Pooh's motion as he is knocked off the sled.
pub const POOH_KNOCKED: u16 = 0x99;
/// FUN_14055c510: the arc ends when falling below this height (DAT_1406239f8).
const LANDED: f32 = 0.1;

/// MGHachimitsuPo off the sled, from the knock (FUN_14055d090) until he is
/// saved: his arc (slot 2, FUN_14055c510), his sideways place in the course
/// frame (FUN_14055cdc0) and the hazards' push (slot 5, FUN_14055c5e0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PoohOff {
    /// +0xd84: his place across the course frame.
    pub lateral: f32,
    /// +0xe58: his height above the floor (drawn at -height in game y,
    /// FUN_14055cfa0).
    pub height: f32,
    /// +0xe44 / +0xe48: the knock's sideways and upward speed.
    vx: f32,
    vy: f32,
    /// +0xe68: the upward speed lost per frame, so the arc peaks at +0x40.
    fall: f32,
    /// +0xe40: still in the air.
    pub airborne: bool,
    /// +0xd88: pushed toward +x (he was on the -x side).
    toward_plus: bool,
    /// +0xe64: the hazards' push frames left.
    push: f32,
}

impl PoohOff {
    /// FUN_14055d090(pooh, side) with `side` Sora's place across the frame
    /// (player +0xe98): the angle is +0x2c from the -x side and pi less it
    /// from the other, the speed +0x28, so Pooh flies toward the middle.
    pub fn knock(lateral: f32, side: f32, t: &SliderTuning) -> Self {
        let toward_plus = side < 0.0;
        let a = if toward_plus {
            t.knock_angle
        } else {
            std::f32::consts::PI - t.knock_angle
        };
        let (vx, vy) = (a.cos() * t.knock_speed, a.sin() * t.knock_speed);
        PoohOff {
            lateral,
            height: 0.0,
            vx,
            vy,
            fall: vy * vy / (t.knock_height + t.knock_height),
            airborne: true,
            toward_plus,
            push: 0.0,
        }
    }

    /// One frame: the arc rises by its speed and slows by `fall`; it lands
    /// once falling below 0.1. In the air he moves sideways by the knock's
    /// speed; on the ground the push moves him +0x30 a frame away from his
    /// side while it lasts.
    pub fn step(&mut self, t: &SliderTuning) {
        if self.airborne {
            self.height += self.vy * FRAME;
            self.vy -= FRAME * self.fall;
            if self.vy < 0.0 && self.height < LANDED {
                self.airborne = false;
                self.height = 0.0;
            }
        }
        if self.airborne {
            self.lateral += FRAME * self.vx;
        } else if 0.0 < self.push {
            let d = if self.toward_plus {
                t.pooh_push
            } else {
                -t.pooh_push
            };
            self.lateral += d * FRAME;
            self.push -= FRAME;
        }
    }

    /// FUN_14055c5e0: a hazard reaches him on the ground with no push
    /// running: he is pushed away from the side he is on for +0x34 frames.
    /// Returns whether it took.
    pub fn hit(&mut self, t: &SliderTuning) -> bool {
        if self.airborne || 0.0 < self.push {
            return false;
        }
        self.toward_plus = self.lateral < 0.0;
        self.push = t.pooh_hit_cooldown;
        true
    }

    /// FUN_14054ca90 offers Save only once he has landed (FUN_14055cfe0).
    pub fn can_save(&self) -> bool {
        !self.airborne
    }

    /// FUN_14054cf60 while he is off the sled: Sora's place across (`sora`,
    /// player +0xe98) and his are kept within `lo..hi` (the walls, 30 in,
    /// FUN_1405457f0); once he has landed neither may come within
    /// `POOH_GAP` of the other (Pooh moves first, then Sora). Returns
    /// Sora's place.
    pub fn place(&mut self, mut sora: f32, lo: f32, hi: f32) -> f32 {
        let clamp = |mut v: f32| {
            if v < lo {
                v = lo;
            }
            if hi < v {
                v = hi;
            }
            v
        };
        let mut p = self.lateral;
        sora = clamp(sora);
        if !self.airborne {
            let g = POOH_GAP;
            if sora < p && p < sora + g {
                p = sora + g;
            }
            if p < sora && sora < p + g {
                p = sora - g;
            }
            p = clamp(p);
            if p < sora && sora < p + g {
                sora = p + g;
            }
            if sora < p && p < sora + g {
                sora = p - g;
            }
        } else {
            p = clamp(p);
        }
        self.lateral = p;
        sora
    }
}

/// FUN_140561600: the gopher's motion as it is knocked away.
pub const GOPHER_KNOCKED: u16 = 0x97;
/// DAT_140608040: the gopher's fall per frame in its flight.
const GOPHER_FALL: f32 = 1.0 / 6.0;

/// The gopher knocked out of Sora's hold by a hazard (FUN_140561600; its
/// flight is slot 2, FUN_140561490, placed by FUN_140560f90): it flies off
/// in the course frame from where it was and is gone when it lands. The
/// game forgets it (MGHachimitsu +0x200 = 0), so Grab is not offered again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GopherKnock {
    /// +0xdb0: where it was across the frame; +0xda0 / +0xda4 its flight's
    /// sideways offset and height.
    pub start: f32,
    pub offset: f32,
    pub height: f32,
    /// +0xd90 / +0xd94: its speed across and up.
    pub vx: f32,
    pub vy: f32,
}

impl GopherKnock {
    /// The angle is pi - +0x2c when `pick` (FUN_14019be90(2)) is 0, else
    /// +0x3c; the speed +0x38.
    pub fn knock(start: f32, pick: usize, t: &SliderTuning) -> Self {
        let a = if pick == 0 {
            std::f32::consts::PI - t.knock_angle
        } else {
            t.gopher_angle
        };
        GopherKnock {
            start,
            offset: 0.0,
            height: 0.0,
            vx: a.cos() * t.gopher_speed,
            vy: a.sin() * t.gopher_speed,
        }
    }

    /// One frame; false once it has landed (and is removed).
    pub fn step(&mut self) -> bool {
        self.offset += FRAME * self.vx;
        self.height += self.vy * FRAME;
        self.vy -= FRAME * GOPHER_FALL;
        !(self.vy < 0.0 && self.height < LANDED)
    }
}

/// FUN_140545660: from course byte 7 past 250 (DAT_140623bf0) the pickup
/// tests the 8 points at player +0xf40 (+0xea5). Nothing in the exe writes
/// them after the constructor (FUN_14054c220) sets each to the origin, so
/// there the drops are tested against the world origin.
pub fn origin_pickup(course: u8, pos: f32) -> bool {
    course == 7 && 250.0 <= pos
}

/// FUN_14054cf60: Sora and Pooh are kept this far apart (DAT_1405b53a4 40
/// plus DAT_140623bcc 30).
pub const POOH_GAP: f32 = 70.0;

/// The po_07 MCF2 fields the objects read (record = MPOP course byte - 1, 0x80 bytes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlideObjTuning {
    /// +0x1c: Sora's stun after a hit (player +0xea0).
    pub stun: f32,
    /// +0x30: Pooh's sideways drift per frame while knocked.
    pub knock: f32,
    /// +0x34: Pooh's knock frames (+0xe64).
    pub knock_frames: f32,
    /// +0x48 / +0x4c: Pooh's idle-pick period (FUN_14055e1d0).
    pub idle_min: f32,
    pub idle_max: f32,
}

impl SlideObjTuning {
    pub fn from_record(rec: &[u8]) -> Option<Self> {
        let f = |o: usize| -> Option<f32> {
            Some(f32::from_le_bytes(rec.get(o..o + 4)?.try_into().ok()?))
        };
        Some(SlideObjTuning {
            stun: f(0x1c)?,
            knock: f(0x30)?,
            knock_frames: f(0x34)?,
            idle_min: f(0x48)?,
            idle_max: f(0x4c)?,
        })
    }
}

/// Sora's hit motion (FUN_14054c8c0) and the leaning motions (FUN_14054bf10).
pub const HIT: u16 = 0x0e;
pub const LEAN_LEFT: u16 = 0x98;
pub const LEAN_RIGHT: u16 = 0x99;
pub const POOH_LEFT: u16 = 0x9a;
pub const POOH_RIGHT: u16 = 0x9b;
/// FUN_14054d5b0 (course 4 past 671): Sora and the sled 0xad, Pooh follows with 0xfe.
pub const DROP: u16 = 0xad;

/// FUN_14054bf10 (player slot 4): the lean for this frame's sideways speed. Played on
/// Sora and the sled, and the Pooh one on Pooh, with blend 8 (DAT_140623bac), unless
/// Sora's motion is the hit (0x0e) still running.
pub fn lean(vx: f32) -> (u16, u16) {
    if vx < 0.0 {
        (LEAN_LEFT, POOH_LEFT)
    } else if vx > 0.0 {
        (LEAN_RIGHT, POOH_RIGHT)
    } else {
        (0, 0)
    }
}

/// FUN_1405457f0: the usable width, 30 cm inside the walls FUN_140544690 found
/// (+0x1f8 left, +0x1f4 right).
pub fn bounds(left_wall: f32, right_wall: f32) -> (f32, f32) {
    (left_wall + 30.0, right_wall - 30.0)
}

/// FUN_14054cf60: clamp Sora and Pooh into the width and keep them 70 cm apart
/// (40 + DAT_140623bcc 30); a jumping Pooh is only clamped.
pub fn pair(sora: f32, pooh: f32, lo: f32, hi: f32, pooh_jumping: bool) -> (f32, f32) {
    let (mut s, mut p) = (sora.max(lo).min(hi), pooh);
    if pooh_jumping {
        return (s, p.max(lo).min(hi));
    }
    let gap = 70.0;
    if s < p && p < s + gap {
        p = s + gap;
    }
    if p < s && s < p + gap {
        p = s - gap;
    }
    p = p.max(lo).min(hi);
    if p < s && s < p + gap {
        s = p + gap;
    }
    if s < p && p < s + gap {
        s = p - gap;
    }
    (s, p)
}

/// MGHachimitsuPo: the jump (+0xe40 .. +0xe68) and the knock (+0xe64, +0xd88).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pooh {
    pub lateral: f32,
    pub jumping: bool,
    /// +0xe44 sideways speed in the jump, +0xe48 vertical speed, +0xe58 height,
    /// +0xe68 gravity.
    pub jump_side: f32,
    pub jump_v: f32,
    pub jump_h: f32,
    pub jump_g: f32,
    pub knock_left: f32,
    pub knocked_right: bool,
    /// Pooh is linked to Sora (FUN_1403da520) — the host keeps this.
    pub linked: bool,
}

impl Pooh {
    /// FUN_14055c510 (slot 2): the jump arc; it ends falling below 0.1.
    pub fn step_jump(&mut self) {
        if !self.jumping {
            return;
        }
        self.jump_h += self.jump_v * FRAME;
        self.jump_v -= FRAME * self.jump_g;
        if self.jump_v < 0.0 && self.jump_h < 0.1 {
            self.jumping = false;
            self.jump_side = 0.0;
            self.jump_v = 0.0;
            self.jump_h = 0.0;
        }
    }

    /// FUN_14055cdc0: where Pooh wants to be across the course this frame.
    pub fn want_lateral(&mut self, t: &SlideObjTuning) -> f32 {
        if self.jumping {
            self.lateral += FRAME * self.jump_side;
        } else if 0.0 < self.knock_left {
            let k = if self.knocked_right {
                t.knock
            } else {
                -t.knock
            };
            self.lateral += k * FRAME;
            self.knock_left -= FRAME;
        }
        self.lateral
    }

    /// FUN_14055c5e0 (slot 5): a hazard touched Pooh. `story` = MS201.
    pub fn hit(&mut self, t: &SlideObjTuning, story: bool) -> Vec<ObjEvent> {
        let mut out = Vec::new();
        if self.jumping || 0.0 < self.knock_left || self.linked {
            return out;
        }
        self.knocked_right = self.lateral < 0.0;
        self.knock_left = t.knock_frames;
        if story {
            out.push(ObjEvent::Score {
                counter: 0,
                delta: -1,
            });
        }
        out
    }

    /// FUN_14055cfa0: the height handed to the placement (negated jump height).
    pub fn lift(&self) -> f32 {
        if !self.linked && self.jumping {
            -self.jump_h
        } else {
            0.0
        }
    }
}

/// MGHachimitsuPlayer state the objects use.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SlidePlayer {
    /// +0xe98: lateral in the course frame (projected each frame, then + velocity x).
    pub lateral: f32,
    /// +0xea0: stun frames left.
    pub stun: f32,
    /// The current motion (to skip leaning / hits during 0x0e).
    pub motion: u16,
    pub motion_done: bool,
}

/// What a hazard test found this frame (FUN_140544ec0: objentry subtype 0x15 within
/// 1000, Sora's shape 2 swept over 4 steps against the hazard's shape 6).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HitTest {
    pub hits: u32,
    /// Sora "cannot be damaged" (class vt+0xb8).
    pub immune: bool,
}

/// The objects near Sora for the reaction commands (FUN_14054ca90).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Near {
    /// The registered gopher (MGHachimitsu +0x200): distance, shape-5 radius, linked.
    pub gopher: Option<(f32, f32, bool)>,
    /// Pooh: distance to Sora, his shape-5 radius.
    pub pooh: Option<(f32, f32)>,
    /// MGHachimitsu +0xd8 == 0 (FUN_140545980).
    pub course_free: bool,
    pub paused: bool,
}

impl SlidePlayer {
    /// FUN_14054ca90 (slot 2): the reaction command offered this frame.
    pub fn offer(&mut self, near: &Near, pooh: &Pooh) -> Option<Command> {
        if 0.0 < self.stun {
            self.stun -= FRAME;
        }
        if let Some((d, r, linked)) = near.gopher
            && !linked
            && d < r
        {
            return Some(Command::GrabGopher);
        }
        let (d, r) = near.pooh?;
        if pooh.linked || pooh.jumping || r <= d || !near.course_free || near.paused {
            return None;
        }
        Some(Command::Save)
    }

    /// FUN_14054c8c0 (slot 5): the hazard result for this frame. `gopher_held` =
    /// MGHachimitsu +0x200 exists and is linked (the gopher takes the hit instead,
    /// FUN_140561600).
    pub fn hit(
        &mut self,
        test: HitTest,
        gopher_held: bool,
        story: bool,
        pooh: &mut Pooh,
        t: &SlideObjTuning,
    ) -> Vec<ObjEvent> {
        let mut out = Vec::new();
        if test.hits == 0 || self.motion == HIT || test.immune {
            return out;
        }
        if !gopher_held {
            if story {
                out.push(ObjEvent::Score {
                    counter: 0,
                    delta: -1,
                });
            }
            out.push(ObjEvent::Motion {
                who: Who::Player,
                motion: HIT,
                blend: 0.0,
            });
            out.push(ObjEvent::QueueMotion {
                who: Who::Player,
                motion: 0,
            });
            out.push(ObjEvent::Motion {
                who: Who::Sled,
                motion: HIT,
                blend: 0.0,
            });
            if pooh.linked {
                // FUN_14055d090: Pooh is knocked from Sora's lateral [U body].
                pooh.lateral = self.lateral;
            }
            self.motion = HIT;
        }
        self.stun = t.stun;
        out
    }

    /// FUN_14054bf10: the leaning motions for this frame's sideways speed.
    pub fn lean(&mut self, vx: f32) -> Vec<ObjEvent> {
        let mut out = Vec::new();
        if self.motion != HIT || (self.motion_done && vx != 0.0) {
            let (s, p) = lean(vx);
            out.push(ObjEvent::Motion {
                who: Who::Player,
                motion: s,
                blend: 8.0,
            });
            out.push(ObjEvent::Motion {
                who: Who::Sled,
                motion: s,
                blend: 8.0,
            });
            out.push(ObjEvent::Motion {
                who: Who::Pooh,
                motion: p,
                blend: 8.0,
            });
            self.motion = s;
        }
        out
    }
}

/// MGHachimitsuGopher (slot 2 FUN_14055ffc0): its hop (+0xd88 flag, +0xd90 sideways,
/// +0xd94 vertical speed, +0xda0 lateral, +0xda4 height), gravity 1/6 (DAT_140608040).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gopher {
    pub hopping: bool,
    pub side: f32,
    pub v: f32,
    pub lateral: f32,
    pub h: f32,
}

/// DAT_14078a478: the gopher's lines (priority 1).
pub static GOPHER_START: VoiceList = VoiceList {
    priority: 1,
    lines: &[1, 2, 3],
};
/// DAT_14078a0dc: Pooh's chatter while he rides (FUN_14055c450 at his
/// start, FUN_14055cd00 when saved; every course +0x48..+0x4c frames).
pub static POOH_RIDE_CHATTER: VoiceList = VoiceList {
    priority: 1,
    lines: &[0x0c, 0x16],
};
/// DAT_14078a0c8: Pooh's line as he is knocked off (FUN_14055d090).
pub static POOH_KNOCKED_VOICE: VoiceList = VoiceList {
    priority: 3,
    lines: &[1, 6, 0x0b, 0x11],
};
/// DAT_14078a0d0: Pooh's chatter while off the sled (FUN_14055d090; every
/// course +0x48..+0x4c frames).
pub static POOH_OFF_CHATTER: VoiceList = VoiceList {
    priority: 1,
    lines: &[2, 3, 8, 0x12, 0x13],
};
/// DAT_14078a0d8: Pooh's line when saved (FUN_14055cd00, when it asks for
/// one): 0x14, or 0x15 when story flag 0x2437 is set (FUN_14055c450 writes
/// the byte).
pub fn pooh_saved_voice(flag_2437: bool) -> (u16, i32) {
    (if flag_2437 { 0x15 } else { 0x14 }, 4)
}

impl Gopher {
    /// Returns true on the frame the hop ends (the class's slot 7 is called then).
    pub fn step(&mut self) -> bool {
        if !self.hopping {
            return false;
        }
        self.lateral += FRAME * self.side;
        self.h += self.v * FRAME;
        self.v -= FRAME * (1.0 / 6.0);
        if self.v < 0.0 && self.h < 0.1 {
            *self = Gopher::default();
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_knocked_gopher_arcs_and_is_gone_when_it_lands() {
        use super::*;
        let mut t = SliderTuning {
            speed: 1.0,
            take_reach: 100.0,
            take_reach_with_pooh: 150.0,
            range_near: 0.0,
            range_far: 0.0,
            hit_stun: 90.0,
            pooh_hit_cooldown: 3.0,
            chatter_min: 100.0,
            chatter_max: 200.0,
            knock_speed: 10.0,
            knock_angle: std::f32::consts::FRAC_PI_3,
            knock_height: 50.0,
            pooh_push: 5.0,
            gopher_speed: 6.0,
            gopher_angle: std::f32::consts::FRAC_PI_4,
            prize_flight: 30.0,
        };
        let mut g = GopherKnock::knock(40.0, 0, &t);
        let mut frames = 0;
        while g.step() {
            frames += 1;
            assert!(frames < 200);
        }
        // pi - 60 degrees: it goes toward -x; vy 5.2, fall 1/6: about 62
        // frames up and down.
        assert!(g.offset < 0.0 && (55..70).contains(&frames), "{frames}");
        t.gopher_angle = 0.5;
        assert!(GopherKnock::knock(0.0, 1, &t).vx > 0.0);
        assert!(origin_pickup(7, 250.0) && !origin_pickup(7, 249.0) && !origin_pickup(6, 300.0));
    }

    #[test]
    fn knocked_pooh_arcs_to_the_middle_lands_and_is_pushed() {
        use super::*;
        let t = SliderTuning {
            speed: 1.0,
            take_reach: 100.0,
            take_reach_with_pooh: 150.0,
            range_near: 0.0,
            range_far: 0.0,
            hit_stun: 90.0,
            pooh_hit_cooldown: 3.0,
            chatter_min: 100.0,
            chatter_max: 200.0,
            knock_speed: 10.0,
            knock_angle: std::f32::consts::FRAC_PI_4,
            knock_height: 50.0,
            pooh_push: 5.0,
            gopher_speed: 10.0,
            gopher_angle: 1.0,
            prize_flight: 30.0,
        };
        // Sora on the +x side: Pooh flies toward -x.
        let mut p = PoohOff::knock(100.0, 30.0, &t);
        let mut peak = 0.0f32;
        let mut frames = 0;
        while p.airborne {
            p.step(&t);
            peak = peak.max(p.height);
            frames += 1;
            assert!(frames < 100);
        }
        assert!((peak - 50.0).abs() < 4.0, "peak {peak}");
        assert!(p.lateral < 100.0);
        assert!(p.can_save());
        let landed = p.lateral;
        // He flew past the middle; a hazard on the ground pushes him away
        // from the side he is on, for 3 frames only.
        assert!(landed < 0.0);
        assert!(p.hit(&t));
        assert!(!p.hit(&t));
        for _ in 0..5 {
            p.step(&t);
        }
        assert_eq!(p.lateral, landed + 15.0);
        // Placed: inside the walls and 70 from Sora.
        let mut q = PoohOff::knock(100.0, 30.0, &t);
        q.lateral = 400.0;
        assert_eq!(q.place(0.0, -270.0, 270.0), 0.0);
        assert_eq!(q.lateral, 400.0f32.min(270.0));
        while q.airborne {
            q.step(&t);
        }
        q.lateral = 20.0;
        assert_eq!(q.place(0.0, -270.0, 270.0), 0.0);
        assert_eq!(q.lateral, 70.0);
    }

    use super::*;

    fn t() -> SlideObjTuning {
        SlideObjTuning {
            stun: 90.0,
            knock: 10.0,
            knock_frames: 10.0,
            idle_min: 500.0,
            idle_max: 900.0,
        }
    }

    #[test]
    fn pair_keeps_seventy_apart_inside_the_walls() {
        let (lo, hi) = bounds(-300.0, 300.0);
        let (s, p) = pair(0.0, 20.0, lo, hi, false);
        assert_eq!((s, p), (0.0, 70.0));
        let (s, p) = pair(260.0, 265.0, lo, hi, false);
        assert!(s <= hi && p <= hi);
        assert!((p - s).abs() >= 70.0 - 1e-3);
        let (_, p) = pair(0.0, 10.0, lo, hi, true);
        assert_eq!(p, 10.0);
    }

    #[test]
    fn pooh_knock_and_cooldown() {
        let t = t();
        let mut p = Pooh {
            lateral: -50.0,
            ..Default::default()
        };
        let ev = p.hit(&t, true);
        assert_eq!(
            ev,
            vec![ObjEvent::Score {
                counter: 0,
                delta: -1
            }]
        );
        assert!(p.hit(&t, true).is_empty());
        for _ in 0..10 {
            p.want_lateral(&t);
        }
        assert_eq!(p.lateral, 50.0);
        assert_eq!(p.knock_left, 0.0);
    }

    #[test]
    fn sora_hit_costs_a_counter_in_story_only() {
        let t = t();
        let mut s = SlidePlayer::default();
        let mut p = Pooh::default();
        let ev = s.hit(
            HitTest {
                hits: 1,
                immune: false,
            },
            false,
            true,
            &mut p,
            &t,
        );
        assert!(ev.contains(&ObjEvent::Score {
            counter: 0,
            delta: -1
        }));
        assert_eq!(s.stun, 90.0);
        // already in the hit motion: no second hit
        assert!(
            s.hit(
                HitTest {
                    hits: 1,
                    immune: false
                },
                false,
                true,
                &mut p,
                &t
            )
            .is_empty()
        );
        let mut s = SlidePlayer::default();
        let ev = s.hit(
            HitTest {
                hits: 1,
                immune: false,
            },
            false,
            false,
            &mut p,
            &t,
        );
        assert!(!ev.iter().any(|e| matches!(e, ObjEvent::Score { .. })));
    }

    #[test]
    fn offers() {
        let mut s = SlidePlayer::default();
        let p = Pooh::default();
        let near = Near {
            gopher: Some((100.0, 400.0, false)),
            pooh: Some((50.0, 200.0)),
            course_free: true,
            paused: false,
        };
        assert_eq!(s.offer(&near, &p), Some(Command::GrabGopher));
        let near = Near {
            gopher: None,
            ..near
        };
        assert_eq!(s.offer(&near, &p), Some(Command::Save));
        let near = Near {
            course_free: false,
            ..near
        };
        assert_eq!(s.offer(&near, &p), None);
    }

    #[test]
    fn gopher_hop_lands() {
        let mut g = Gopher {
            hopping: true,
            v: 2.0,
            ..Default::default()
        };
        let mut n = 0;
        while !g.step() {
            n += 1;
            assert!(n < 100);
        }
        assert!(!g.hopping);
        assert_eq!(lean(-1.0), (0x98, 0x9a));
    }
}
