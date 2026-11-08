//! Ti::MG_ALEscape (vtable 0x140601968) with Sora's Ti::ACTION_AL_ESCAPE
//! (state 0x18) and the carpet's Ti::ACTION_AL_ESCAPE_CARPET (state 0x19).
//!
//! The minigame itself has no timer, score, hit points or HUD: it runs a
//! keyed camera along the course, pins Sora to a box in front of that
//! camera, lets the stick move him inside the box in sections 2..4, and
//! raises signal 0x15 once the last section's last frame is passed. Clear,
//! failure and obstacles live in the mission/ARD scripts and the ordinary
//! damage code, not here.

use crate::course::data::{Mpop, Tiaf};
use crate::course::math::*;
use crate::course::path::{NodeCache, SUB_CAMERA, SUB_CARPET, SUB_SORA};

/// Signal raised when the course ends (FUN_1403aabe0(0x15)) [O 140548400].
pub const SIGNAL_COURSE_END: u32 = 0x15;
/// Speed field +0x90 set by the ctor (percent) [O 140548510].
pub const DEFAULT_SPEED_PERCENT: i32 = 100;
/// frame += speed * dt * 0.5 / 100 (DAT_140623a4c, DAT_140623be4) [O].
pub const FRAME_RATE_SCALE: f32 = 0.5 / 100.0;
/// Vertical field of view, degrees (DAT_140789030) [O 140548330].
pub const FOV_Y_DEG: f32 = 60.0;
/// Width / height of the clamp box: 4.0 / 3.0 (DAT_140623b90 / DAT_1405a9cb8) [O].
pub const ASPECT: f32 = 4.0 / 3.0;
/// Margins inside the view at Sora's depth, ctor +0xdc = {80, 155} and
/// +0xec = {100, 85} (DAT_1406019d0, DAT_1406019c0) [O].
pub const MARGIN_LEFT: f32 = 80.0;
pub const MARGIN_TOP: f32 = 155.0;
pub const MARGIN_RIGHT: f32 = 100.0;
pub const MARGIN_BOTTOM: f32 = 85.0;
/// Camera-space depth Sora is pinned to (DAT_140789178) [O 140556ea0].
pub const SORA_DEPTH: f32 = 590.0;
/// Stick to wish scale (DAT_1405b5574) [O 140548860].
pub const STEER_SCALE: f32 = 25.0;
/// Velocity blend and drag in ACTION_AL_ESCAPE's move (DAT_140585c7c) [O].
pub const STEER_INERTIA: f32 = 0.8;
pub const STEER_DRAG: f32 = 0.8;

/// Objects the ctor switches (FUN_1403b4110 / FUN_1403b4da0) [O 140548510].
pub const CARPET_OBJECT_ID: u32 = 0x5ea; // objentry "AL14_CARPET"
pub const SORA_STATE: u32 = 0x18; // Ti::ACTION_AL_ESCAPE
pub const CARPET_STATE: u32 = 0x19; // Ti::ACTION_AL_ESCAPE_CARPET

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// +0x99 was set: the section index moved to this value.
    SectionChanged(usize),
    /// FUN_1403aabe0(id): broadcast to script slots, objects and the
    /// event-entry table. Raised for 0x15 every tick the frame reaches
    /// end + 1 of the last section (every 2nd tick at dt 1) [D].
    Signal(u32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Input {
    /// Analog stick as the pad block +0x30 holds it (x, y), magnitude <= 1.
    /// Which stick direction is +y is not traced [U].
    pub stick: [f32; 2],
    /// Frame-time scale (DAT_140717480; 1.0 at the base rate) [O name, I value].
    pub dt: f32,
}

/// Pose and motion state of an object the escape drives.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Body {
    /// obj+0x670
    pub pos: Vec3,
    /// obj+0x680 quaternion
    pub rot: Quat,
    /// obj+0x10 wish: unit direction and length (camera-local in the escape)
    pub wish: Vec4,
    /// obj+0x20 velocity (camera-local in the escape)
    pub vel: Vec3,
}

impl Body {
    pub fn at(pos: Vec3) -> Self {
        Body {
            pos,
            rot: [0.0, 0.0, 0.0, 1.0],
            wish: [0.0; 4],
            vel: [0.0; 3],
        }
    }
}

#[derive(Debug, Clone)]
pub struct Escape {
    pub mpop: Mpop,
    pub tiaf: Tiaf,
    pub cache: NodeCache,
    /// +0x88
    pub section: usize,
    /// +0x8c current path frame
    pub frame: f32,
    /// +0x90
    pub speed_percent: i32,
    /// +0x98 (never set by the recovered code) [U who sets it]
    pub paused: bool,
    /// +0x99
    pub section_changed: bool,
    /// +0x9c camera matrix saved by the advance task
    pub saved_camera: Mat4,
    /// +0x54
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum EscapeError {
    NoSections,
    MissingNode { id: u8, sub: u8 },
}

impl Escape {
    // FUN_140548510 (ctor): section 0, frame = its start, speed 100,
    // section_changed = 1, active. The ctor also registers the three
    // tasks at 0x140789040 and switches Sora/the carpet to their states.
    pub fn new(mpop: Mpop, tiaf: Tiaf) -> Result<Self, EscapeError> {
        let first = mpop.sections.first().ok_or(EscapeError::NoSections)?;
        for s in &mpop.sections {
            for sub in [SUB_CAMERA, SUB_SORA, SUB_CARPET] {
                if !tiaf.nodes.iter().any(|n| n.id == s.node_id && n.sub == sub) {
                    return Err(EscapeError::MissingNode { id: s.node_id, sub });
                }
            }
        }
        let frame = first.start as f32;
        let cache = NodeCache::new(&tiaf);
        Ok(Escape {
            mpop,
            tiaf,
            cache,
            section: 0,
            frame,
            speed_percent: DEFAULT_SPEED_PERCENT,
            paused: false,
            section_changed: true,
            saved_camera: IDENTITY,
            active: true,
        })
    }

    fn node_id(&self) -> u8 {
        self.mpop.sections[self.section].node_id
    }

    fn node(&self, sub: u8) -> Mat4 {
        // Checked in new(); every section has camera, Sora and carpet nodes.
        self.cache
            .world(&self.tiaf, self.node_id(), sub)
            .unwrap_or(IDENTITY)
    }

    // FUN_140548f00: free control unless the node id is 1 or 5.
    pub fn free_control(&self) -> bool {
        let id = self.node_id();
        (id.wrapping_sub(1) & 0xfb) != 0
    }

    // FUN_140548bd0: camera world matrix (sub 1).
    pub fn camera(&self) -> Mat4 {
        self.node(SUB_CAMERA)
    }

    // FUN_140548ed0: Sora's scripted pose (sub 2).
    pub fn sora_node(&self) -> Mat4 {
        self.node(SUB_SORA)
    }

    // FUN_140548c00: carpet pose (sub 3).
    pub fn carpet_node(&self) -> Mat4 {
        self.node(SUB_CARPET)
    }

    // Task 0x36b1, FUN_140548310: evaluate every node at the current frame.
    pub fn task_evaluate(&mut self) {
        self.cache.evaluate(&self.tiaf, self.frame);
    }

    // Task 0x7531, FUN_140548330: the view = inverse of the sub-1 node,
    // fov 60 deg. Returns (camera world matrix, vertical fov radians).
    pub fn task_camera(&self) -> (Mat4, f32) {
        (self.camera(), FOV_Y_DEG.to_radians())
    }

    // Task 0x493e0, FUN_140548400: advance the frame, move to the next
    // section past end + 1, raise 0x15 past the last one and hold there;
    // then save the (new) section's camera into +0x9c.
    pub fn task_advance(&mut self, dt: f32) -> Vec<Event> {
        let mut ev = Vec::new();
        self.section_changed = false;
        if !self.paused {
            self.frame += self.speed_percent as f32 * dt * FRAME_RATE_SCALE;
        }
        let end = self.mpop.sections[self.section].end as f32;
        if end + 1.0 <= self.frame {
            self.section += 1;
            if self.section < self.mpop.sections.len() {
                self.frame = self.mpop.sections[self.section].start as f32;
                self.section_changed = true;
                ev.push(Event::SectionChanged(self.section));
            } else {
                ev.push(Event::Signal(SIGNAL_COURSE_END));
                self.section = self.mpop.sections.len() - 1;
                self.frame = self.mpop.sections[self.section].end as f32;
            }
        }
        self.saved_camera = self.camera();
        ev
    }

    // vtable slot 8, FUN_140548860 (called from Sora's wish builder
    // FUN_1403a8fa0 while Sora is in state 0x18): zero in the scripted
    // sections, else (stick * 25) as unit direction + length.
    pub fn steer_wish(&self, stick: [f32; 2]) -> Vec4 {
        if !self.free_control() {
            return [0.0; 4];
        }
        let mut v = [stick[0] * STEER_SCALE, stick[1] * STEER_SCALE, 0.0];
        let len = normalize(&mut v);
        [v[0], v[1], v[2], len]
    }

    // vtable slot 4, FUN_140548900, called by the movement integrator
    // FUN_1403b9090 after body pushes: the target pos + mv + push is taken
    // into camera space, x/y are clamped to the view box at its depth
    // minus the margins, and push absorbs the correction. Only for objects
    // with +0x6c8 bit 7 and while DAT_142a11478 == 0 [O; meaning of both U].
    pub fn clamp_move(&self, pos: Vec3, mv: Vec3, push: Vec3) -> Vec3 {
        if !self.active {
            return push;
        }
        let target = [
            pos[0] + mv[0] + push[0],
            pos[1] + mv[1] + push[1],
            pos[2] + mv[2] + push[2],
        ];
        let cam = self.camera();
        let mut l = transform_point(&inverse_rigid(&cam), target);
        let half_h = (FOV_Y_DEG * 0.5).to_radians().tan() * l[2].abs();
        let half_w = half_h * ASPECT;
        l[0] = l[0].min(half_w - MARGIN_RIGHT).max(MARGIN_LEFT - half_w);
        l[1] = l[1].min(half_h - MARGIN_BOTTOM).max(MARGIN_TOP - half_h);
        let back = transform_point(&cam, l);
        [
            push[0] + back[0] - target[0],
            push[1] + back[1] - target[1],
            push[2] + back[2] - target[2],
        ]
    }

    // ACTION_AL_ESCAPE slot 8, FUN_140556e20 with FUN_1403b7ad0:
    // velocity = target*(1-0.8) + velocity*0.8 with input, velocity*0.8
    // without; the move is velocity*dt turned by the camera (no gravity).
    pub fn sora_move(&self, sora: &mut Body, dt: f32) -> Vec3 {
        let w = sora.wish;
        if w[3] <= 0.0 {
            sora.vel = [
                sora.vel[0] * STEER_DRAG,
                sora.vel[1] * STEER_DRAG,
                sora.vel[2] * STEER_DRAG,
            ];
        } else {
            let t = [w[0] * w[3], w[1] * w[3], w[2] * w[3]];
            let k = STEER_INERTIA;
            sora.vel = [
                t[0] * (1.0 - k) + sora.vel[0] * k,
                t[1] * (1.0 - k) + sora.vel[1] * k,
                t[2] * (1.0 - k) + sora.vel[2] * k,
            ];
        }
        let local = [sora.vel[0] * dt, sora.vel[1] * dt, sora.vel[2] * dt];
        transform_dir(&self.camera(), local)
    }

    // ACTION_AL_ESCAPE slot 7, FUN_140556ea0.
    // Scripted sections: Sora takes node sub 2's pose and the wish is
    // cleared. Free sections: his position in the saved camera's space
    // gets depth 590 and is carried to the current camera; he faces
    // rot_y(pi) then camera.
    pub fn sora_tick(&self, sora: &mut Body) {
        if !self.active {
            return;
        }
        if !self.free_control() {
            let m = self.sora_node();
            sora.rot = quat_from_mat(&m);
            sora.pos = [m[3][0], m[3][1], m[3][2]];
            sora.wish = [0.0; 4];
            return;
        }
        let cam = self.camera();
        let mut l = transform_point(&inverse_rigid(&self.saved_camera), sora.pos);
        l[2] = SORA_DEPTH;
        sora.pos = transform_point(&cam, l);
        let facing = then(&rot_y(std::f32::consts::PI), &cam);
        sora.rot = quat_from_mat(&facing);
    }

    // ACTION_AL_ESCAPE_CARPET slot 7, FUN_140557130.
    // Scripted sections: node sub 3's pose. Free sections: Sora's
    // position, up = camera row 1, forward from node sub 3's row 2.
    pub fn carpet_tick(&self, carpet: &mut Body, sora_pos: Vec3) {
        if !self.active {
            return;
        }
        if !self.free_control() {
            let m = self.carpet_node();
            carpet.rot = quat_from_mat(&m);
            carpet.pos = [m[3][0], m[3][1], m[3][2]];
            return;
        }
        carpet.pos = sora_pos;
        let cam = self.camera();
        let node = self.carpet_node();
        let mut up = [cam[1][0], cam[1][1], cam[1][2]];
        let fwd = [node[2][0], node[2][1], node[2][2]];
        let mut x = cross(up, fwd);
        let mut z = cross(x, up);
        normalize(&mut x);
        normalize(&mut up);
        normalize(&mut z);
        let m = [
            [x[0], x[1], x[2], 0.0],
            [up[0], up[1], up[2], 0.0],
            [z[0], z[1], z[2], 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        carpet.rot = quat_from_mat(&m);
    }

    /// One tick in the order this module assumes (task order by priority
    /// value is [I]; where the object update falls between the tasks is
    /// [U]): evaluate nodes, camera, Sora wish/move/clamp, Sora and carpet
    /// ticks, then advance (which saves the camera for the next tick).
    pub fn step(&mut self, input: Input, sora: &mut Body, carpet: &mut Body) -> Vec<Event> {
        self.task_evaluate();
        let _ = self.task_camera();
        sora.wish = self.steer_wish(input.stick);
        let mv = self.sora_move(sora, input.dt);
        if self.free_control() {
            let push = self.clamp_move(sora.pos, mv, [0.0; 3]);
            sora.pos = [
                sora.pos[0] + mv[0] + push[0],
                sora.pos[1] + mv[1] + push[1],
                sora.pos[2] + mv[2] + push[2],
            ];
        }
        self.sora_tick(sora);
        self.carpet_tick(carpet, sora.pos);
        self.task_advance(input.dt)
    }

    /// Total ticks from start until the first 0x15 at a constant dt [D].
    pub fn ticks_to_end(&self, dt: f32) -> u64 {
        let mut frame = self.mpop.sections[0].start as f32;
        let mut s = 0usize;
        let mut n = 0u64;
        loop {
            n += 1;
            frame += self.speed_percent as f32 * dt * FRAME_RATE_SCALE;
            if self.mpop.sections[s].end as f32 + 1.0 <= frame {
                s += 1;
                if s >= self.mpop.sections.len() {
                    return n;
                }
                frame = self.mpop.sections[s].start as f32;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::data::synth::{N, mpop, tiaf};
    use crate::course::data::{read_mpop, read_tiaf};

    fn hold(pos: [f32; 3]) -> Vec<([f32; 3], u32, [f32; 3], f32)> {
        vec![(pos, 1, [0.0; 3], 0.0)]
    }

    /// Two scripted-free-scripted sections; the course moves +x by 1 per
    /// frame in section 2; camera sits on the course; Sora/carpet nodes at
    /// the course point.
    fn course() -> Escape {
        let m = mpop(&[(0, 3, 1), (4, 20, 2), (21, 24, 5)]);
        let mut nodes = Vec::new();
        for id in [1u8, 2, 5] {
            let root = nodes.len() as u8;
            nodes.push(N {
                id,
                sub: 0,
                parent: 0xff,
                flags: 0,
                keys: hold([0.0; 3]),
            });
            nodes.push(N {
                id,
                sub: 0,
                parent: root,
                flags: 0,
                keys: vec![
                    ([0.0; 3], 0, [0.0; 3], 0.0),
                    ([100.0, 0.0, 0.0], 0, [0.0; 3], 100.0),
                ],
            });
            let course = root + 1;
            nodes.push(N {
                id,
                sub: 1,
                parent: course,
                flags: 0,
                keys: hold([0.0; 3]),
            });
            nodes.push(N {
                id,
                sub: 2,
                parent: course,
                flags: 0,
                keys: hold([0.0, 0.0, -590.0]),
            });
            nodes.push(N {
                id,
                sub: 3,
                parent: course,
                flags: 0,
                keys: hold([0.0, 0.0, -590.0]),
            });
        }
        let t = tiaf(&nodes, true);
        Escape::new(read_mpop(&m).unwrap(), read_tiaf(&t).unwrap()).unwrap()
    }

    #[test]
    fn advances_half_a_frame_per_tick_and_switches_sections() {
        let mut e = course();
        let mut ev = Vec::new();
        for _ in 0..8 {
            e.task_evaluate();
            ev.extend(e.task_advance(1.0));
        }
        // 0 -> 4.0 after 8 ticks: crosses end 3 + 1 on tick 8
        assert_eq!(ev, vec![Event::SectionChanged(1)]);
        assert_eq!(e.frame, 4.0);
        assert!(e.free_control());
    }

    #[test]
    fn end_signal_repeats_every_other_tick() {
        let mut e = course();
        let mut hits = Vec::new();
        for tick in 0..200u32 {
            e.task_evaluate();
            for x in e.task_advance(1.0) {
                if x == Event::Signal(SIGNAL_COURSE_END) {
                    hits.push(tick);
                }
            }
        }
        assert_eq!(hits[0] + 1, e.ticks_to_end(1.0) as u32);
        assert_eq!(hits[1] - hits[0], 2);
        assert_eq!(e.section, 2);
        assert!(e.frame == 24.0 || e.frame == 24.5);
    }

    #[test]
    fn scripted_sections_ignore_the_stick() {
        let e = course();
        assert!(!e.free_control());
        assert_eq!(e.steer_wish([1.0, 0.0]), [0.0; 4]);
    }

    #[test]
    fn steer_wish_scales_by_25() {
        let mut e = course();
        e.section = 1;
        let w = e.steer_wish([0.6, 0.8]);
        assert!((w[3] - 25.0).abs() < 1e-4);
        assert!((w[0] - 0.6).abs() < 1e-5 && (w[1] - 0.8).abs() < 1e-5);
    }

    #[test]
    fn velocity_blends_toward_target() {
        let mut e = course();
        e.section = 1;
        e.task_evaluate();
        let mut s = Body::at([0.0; 3]);
        s.wish = [1.0, 0.0, 0.0, 25.0];
        let mv = e.sora_move(&mut s, 1.0);
        assert!((s.vel[0] - 5.0).abs() < 1e-4);
        assert!((mv[0] - 5.0).abs() < 1e-4);
        s.wish = [0.0; 4];
        e.sora_move(&mut s, 1.0);
        assert!((s.vel[0] - 4.0).abs() < 1e-4);
    }

    #[test]
    fn clamp_keeps_sora_in_the_box() {
        let mut e = course();
        e.section = 1;
        e.task_evaluate();
        // camera at origin, identity: depth 590 -> half h = tan(30)*590
        let h = (30.0f32).to_radians().tan() * 590.0;
        let w = h * ASPECT;
        let push = e.clamp_move([0.0, 0.0, 590.0], [10_000.0, -10_000.0, 0.0], [0.0; 3]);
        let x = 10_000.0 + push[0];
        let y = -10_000.0 + push[1];
        assert!((x - (w - MARGIN_RIGHT)).abs() < 1e-2);
        assert!((y - (MARGIN_TOP - h)).abs() < 1e-2);
    }

    #[test]
    fn free_tick_pins_depth_and_carries_with_camera() {
        let mut e = course();
        e.section = 1;
        e.frame = 10.0;
        e.task_evaluate();
        e.saved_camera = e.camera();
        e.frame = 11.0;
        e.task_evaluate();
        let mut s = Body::at([10.0 + 30.0, 5.0, 123.0]);
        e.sora_tick(&mut s);
        assert!((s.pos[0] - 41.0).abs() < 1e-3);
        assert!((s.pos[1] - 5.0).abs() < 1e-3);
        assert!((s.pos[2] - 590.0).abs() < 1e-3);
    }

    #[test]
    fn scripted_tick_uses_sora_node() {
        let mut e = course();
        e.task_evaluate();
        let mut s = Body::at([1.0, 2.0, 3.0]);
        s.wish = [1.0, 0.0, 0.0, 3.0];
        e.sora_tick(&mut s);
        // node (1,2) local (0,0,-590) stored -> z flipped to +590
        assert!((s.pos[2] - 590.0).abs() < 1e-3);
        assert_eq!(s.wish, [0.0; 4]);
    }

    #[test]
    fn full_run_reaches_the_end() {
        let mut e = course();
        let mut s = Body::at([0.0; 3]);
        let mut c = Body::at([0.0; 3]);
        let mut ended = false;
        for _ in 0..(e.ticks_to_end(1.0) + 1) {
            let ev = e.step(
                Input {
                    stick: [1.0, 0.0],
                    dt: 1.0,
                },
                &mut s,
                &mut c,
            );
            ended |= ev.contains(&Event::Signal(SIGNAL_COURSE_END));
        }
        assert!(ended);
        assert!(s.pos.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn missing_node_is_an_error() {
        let m = mpop(&[(0, 3, 7)]);
        let t = tiaf(
            &[N {
                id: 1,
                sub: 0,
                parent: 0xff,
                flags: 0,
                keys: hold([0.0; 3]),
            }],
            false,
        );
        let r = Escape::new(read_mpop(&m).unwrap(), read_tiaf(&t).unwrap());
        assert_eq!(r.err(), Some(EscapeError::MissingNode { id: 7, sub: 1 }));
    }
}
