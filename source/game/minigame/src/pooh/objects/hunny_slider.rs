//! Hunny Slider (`Ti::MGHachimitsu`, po_07): Sora (`MGHachimitsuPlayer`, objentry
//! 0x35c, physics mode 3), Pooh beside him (`MGHachimitsuPo`, 0x65e), the sled 0x661,
//! the gopher (`MGHachimitsuGopher`), the hazards (objentry subtype 0x15) and the
//! reaction commands. The course itself (MPOP, path, segments, pods, scoring) is the
//! committed `games::HunnySlider`.
//!
//! Lateral positions are in centimetres across the course frame (MGHachimitsu +0x170).

use crate::pooh::objects::common::*;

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

/// DAT_14078a478: the gopher's spawn motions (blend 1).
pub static GOPHER_START: MotionList = MotionList {
    blend: 1,
    motions: &[1, 2, 3],
};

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
