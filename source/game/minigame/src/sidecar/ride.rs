//! Ti::MG_EHSidecar (vtable 0x140603f78, 0x150 bytes) and the two actions it puts on the
//! riders: ACTION_EH_SIDECAR (0x35, on Sora) and ACTION_EH_SIDECAR_MACHINE (0x36, on objentry
//! 0x841 B_EX270_SIDECAR). The exe's object offsets are noted on each field.

use crate::course::data::{ReadError, Section, Tiaf, read_mpop, read_tiaf};
use crate::course::math::{self, Mat4 as Mat};
use crate::course::path::NodeCache;

/// DAT_140789700: the ride camera's field of view, degrees.
pub const FOV_DEG: f32 = 45.0;
/// DAT_1405b15b4.
pub const DEG2RAD: f32 = 0.017453292;
/// DAT_140623a4c: rail frames advance by frame_scale * 0.5 per tick.
pub const RAIL_RATE: f32 = 0.5;
/// DAT_140789848: Sora's fixed depth ahead of the rail anchor (rail-local z).
pub const RIDE_DEPTH: f32 = 1000.0;
/// DAT_140789840: teleport offset added to the rail translation (world).
pub const TELEPORT_OFFSET: [f32; 3] = [0.0, 0.0, 1000.0];
/// DAT_1405b5574: stick -> local velocity scale.
pub const STICK_SCALE: f32 = 25.0;
/// DAT_140585c7c: velocity smoothing kept from the previous tick.
pub const SMOOTH: f32 = 0.8;
/// DAT_140623b90 / DAT_1405a9cb8: screen aspect used by the clamp (4 / 3).
pub const ASPECT: f32 = 4.0 / 3.0;
/// DAT_140623b78: the machine's fixed yaw.
pub const MACHINE_YAW: f32 = std::f32::consts::PI;
/// Clamp margins (DAT_140603fe0 -> +0x12c, DAT_140603fd0 -> +0x13c): x low, y low / x high, y high.
pub const CLAMP_LO: [f32; 2] = [130.0, 180.0];
pub const CLAMP_HI: [f32; 2] = [140.0, 150.0];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayState {
    Idle = 0,
    Forward = 1,
    Backward = 2,
}

/// What the host hands the ride each tick.
#[derive(Debug, Clone, Copy)]
pub struct RideInput {
    /// DAT_142a11478 != 0 (FUN_1403ac220): every task and action body is skipped.
    pub paused: bool,
    /// DAT_140717480 (1.0 at the normal rate) [I: global frame scale].
    pub frame_scale: f32,
    /// Left stick (input +0x30, x and y) [U: sign convention of y].
    pub stick: [f32; 2],
    /// Sora's position (obj +0x670) at the start of the tick.
    pub player_pos: [f32; 3],
    /// The physics step's move and push deltas before the clamp (FUN_1403b9090 args).
    pub move_delta: [f32; 4],
    pub push_delta: [f32; 4],
    /// Whether Sora carries obj +0x6c8 bit 7 (the clamp's gate) [U which objects set it].
    pub player_clamped: bool,
    /// The scalar ACTION_EH_SIDECAR slot 8 is called with [U: caller not traced].
    pub speed_scale: f32,
}

impl Default for RideInput {
    fn default() -> Self {
        RideInput {
            paused: false,
            frame_scale: 1.0,
            stick: [0.0; 2],
            player_pos: [0.0; 3],
            move_delta: [0.0; 4],
            push_delta: [0.0; 4],
            player_clamped: true,
            speed_scale: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraOut {
    /// The rail anchor's world matrix (camera space -> world).
    pub world: Mat,
    pub eye: [f32; 3],
    pub target: [f32; 3],
    pub fov_rad: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RideEvent {
    /// Task A's one-shot placement of Sora (FUN_1403b64d0).
    Teleport([f32; 3]),
    /// The camera of view 1 (task B).
    Camera(CameraOut),
    /// ACTION_EH_SIDECAR slot 7: Sora's new position and yaw.
    PlayerPose { pos: [f32; 3], yaw: f32 },
    /// ACTION_EH_SIDECAR slot 8: Sora's world velocity for this tick (w = 0).
    PlayerVelocity([f32; 4]),
    /// MG slot 4: the push delta after the screen clamp.
    PushDelta([f32; 4]),
    /// ACTION_EH_SIDECAR_MACHINE slot 7: the machine's pose.
    MachinePose { pos: [f32; 3], yaw: f32 },
    /// A play stopped at the end of its section (state went to Idle in task C).
    SectionDone { section: i32 },
}

#[derive(Debug, Clone)]
pub struct Ride {
    pub sections: Vec<Section>,
    pub tiaf: Tiaf,
    pub path: NodeCache,
    /// +0x68: index of the current MPOP record (pointer in the exe).
    pub record: usize,
    /// +0x80: last tick's rail matrix; +0xc0: this tick's.
    pub prev: Mat,
    pub cur: Mat,
    /// +0x100: offset added to the rail translation; zeroed every tick (no writer found).
    pub offset: [f32; 4],
    /// +0x110, +0x114, +0x118.
    pub next_index: i32,
    pub time: f32,
    pub section: i32,
    /// +0x11c, +0x120, +0x124, +0x128.
    pub teleport: bool,
    pub state: PlayState,
    pub pending: i32,
    pub pending_forward: bool,
    /// +0x12c, +0x13c.
    pub clamp_lo: [f32; 2],
    pub clamp_hi: [f32; 2],
    /// +0x54 (MiniGame active).
    pub active: bool,
    /// Sora's smoothed local velocity (obj +0x20).
    pub velocity: [f32; 4],
}

impl Ride {
    // 0x140553b80 (ctor; base FUN_140549390(this, 5, 0)): entries 0 / 1 of type 0x2a.
    pub fn new(mpop: &[u8], tiaf: &[u8]) -> Result<Ride, ReadError> {
        let sections = read_mpop(mpop)?.sections;
        if sections.is_empty() {
            return Err(ReadError::Empty("MPOP"));
        }
        let tiaf = read_tiaf(tiaf)?;
        let path = NodeCache::new(&tiaf);
        let mut r = Ride {
            time: sections[0].start as f32,
            sections,
            tiaf,
            path,
            record: 0,
            prev: math::IDENTITY,
            cur: math::IDENTITY,
            offset: [0.0, 0.0, 0.0, 1.0],
            next_index: 0,
            section: 0,
            teleport: true,
            state: PlayState::Idle,
            pending: -1,
            pending_forward: false,
            clamp_lo: CLAMP_LO,
            clamp_hi: CLAMP_HI,
            active: true,
            velocity: [0.0; 4],
        };
        r.update_rail();
        Ok(r)
    }

    fn rail_world(&self) -> Mat {
        let id = self.sections[self.record].node_id;
        self.path.world(&self.tiaf, id, 1).unwrap_or(math::IDENTITY)
    }

    // 0x1405543c0: evaluate the path at +0x114 and take the record's (node_id, 1) node.
    pub fn update_rail(&mut self) {
        self.path.evaluate(&self.tiaf, self.time);
        self.cur = self.rail_world();
        math::add_translation(
            &mut self.cur,
            [self.offset[0], self.offset[1], self.offset[2]],
        );
    }

    fn valid(&self, i: i32) -> bool {
        i >= 0 && (i as usize) < self.sections.len()
    }

    // 0x1405546c0: start section i forward (from start) or backward (from end).
    // The exe does not range-check i; out-of-range requests are ignored here.
    pub fn play_section(&mut self, i: i32, forward: bool) {
        if self.state != PlayState::Idle || !self.valid(i) {
            return;
        }
        self.next_index = i;
        self.record = i as usize;
        let rec = &self.sections[self.record];
        self.time = if forward { rec.start } else { rec.end } as f32;
        self.state = if forward {
            PlayState::Forward
        } else {
            PlayState::Backward
        };
        self.section = if forward { i + 1 } else { i };
    }

    // 0x1405540d0 (trap 5:32 eh22_path_play via thunk 0x140558190: args obj, index, flag != 0):
    // only records the request; task A starts it.
    pub fn request_play(&mut self, i: i32, forward: bool) {
        self.pending = i;
        self.pending_forward = forward;
    }

    // 0x140553fd0 / 0x140554800 (trap 5:28 eh22_path_move_next via thunk 0x140558130).
    // The exe wraps only when count < section, so section == count reads past the list;
    // that case is ignored here.
    pub fn move_next(&mut self) {
        if self.state != PlayState::Idle {
            return;
        }
        let mut i = self.section;
        if (self.sections.len() as i32) < i {
            i = 0;
        }
        if !self.valid(i) {
            return;
        }
        self.next_index = i;
        self.record = i as usize;
        self.state = PlayState::Forward;
        self.section = i + 1;
        self.time = self.sections[self.record].start as f32;
    }

    // 0x140553f20 / 0x140554760 (trap 5:29 eh22_path_move_before via thunk 0x140558140).
    pub fn move_before(&mut self) {
        if self.state != PlayState::Idle {
            return;
        }
        let mut i = self.section - 1;
        if i < 0 {
            i = self.sections.len() as i32 - 1;
        }
        self.next_index = i;
        self.record = i as usize;
        self.time = self.sections[self.record].end as f32;
        self.state = PlayState::Backward;
        self.section = i;
    }

    // 0x140553ef0 via 0x140558150 (trap 5:30 eh22_path_is_moving).
    pub fn is_moving(&self) -> bool {
        self.state != PlayState::Idle
    }

    // 0x140553ec0 via 0x140558170 (trap 5:31 eh22_path_get_point): +0x118.
    pub fn point(&self) -> i32 {
        self.section
    }

    // 0x140554980: reset to section 0 (no caller found other than .pdata).
    pub fn reset(&mut self) {
        self.section = 0;
        self.next_index = 0;
        self.record = 0;
        self.time = self.sections[0].start as f32;
        self.update_rail();
        self.teleport = true;
        self.state = PlayState::Idle;
        self.pending = -1;
        self.clamp_lo = CLAMP_LO;
        self.clamp_hi = CLAMP_HI;
    }

    // 0x1405538d0 (task, priority 0x36b1) == 0x1405545f0.
    fn task_rail(&mut self, input: &RideInput, ev: &mut Vec<RideEvent>) {
        if self.pending >= 0 {
            let (i, f) = (self.pending, self.pending_forward);
            self.play_section(i, f);
            self.pending = -1;
        }
        self.offset = [0.0; 4];
        self.update_rail();
        if self.teleport {
            let p = [
                self.cur[3][0] + TELEPORT_OFFSET[0],
                self.cur[3][1] + TELEPORT_OFFSET[1],
                self.cur[3][2] + TELEPORT_OFFSET[2],
            ];
            ev.push(RideEvent::Teleport(p));
            self.teleport = false;
        }
        let _ = input;
    }

    // 0x140553970 (task, priority 0x7531) == 0x140554a30: view 1 at the rail anchor.
    fn task_camera(&self) -> CameraOut {
        let mut w = self.rail_world();
        math::add_translation(&mut w, [self.offset[0], self.offset[1], self.offset[2]]);
        let eye = [w[3][0], w[3][1], w[3][2]];
        let target = [eye[0] + w[2][0], eye[1] + w[2][1], eye[2] + w[2][2]];
        CameraOut {
            world: w,
            eye,
            target,
            fov_rad: FOV_DEG * DEG2RAD,
        }
    }

    // 0x140553ab0 (task, priority 0x493e0) == 0x1405548a0.
    fn task_advance(&mut self, input: &RideInput, ev: &mut Vec<RideEvent>) {
        self.prev = self.cur;
        let step = input.frame_scale * RAIL_RATE;
        let rec = &self.sections[self.record];
        match self.state {
            PlayState::Forward => {
                self.time += step;
                let end = rec.end as f32;
                if end <= self.time {
                    self.time = end;
                    self.state = PlayState::Idle;
                    ev.push(RideEvent::SectionDone {
                        section: self.section,
                    });
                }
            }
            PlayState::Backward => {
                self.time -= step;
                let start = rec.start as f32;
                if self.time <= start {
                    self.time = start;
                    self.state = PlayState::Idle;
                    ev.push(RideEvent::SectionDone {
                        section: self.section,
                    });
                }
            }
            PlayState::Idle => {}
        }
    }

    // 0x140557390 (ACTION_EH_SIDECAR slot 7): keep Sora's rail-local x/y, fix z at 1000.
    pub fn carry_player(&self, pos: [f32; 3]) -> ([f32; 3], f32) {
        let mut local = math::transform4(&math::inverse(&self.prev), [pos[0], pos[1], pos[2], 1.0]);
        local[2] = RIDE_DEPTH;
        let world = math::transform4(&self.cur, local);
        // the exe goes back through inverse(cur) and cur again; kept for float parity
        let again = math::transform4(
            &self.cur,
            math::transform4(&math::inverse(&self.cur), world),
        );
        // FUN_1403b6420 with cur's z column: yaw = atan2(x, z)
        let yaw = self.cur[2][0].atan2(self.cur[2][2]);
        ([again[0], again[1], again[2]], yaw)
    }

    // 0x140557310 (ACTION_EH_SIDECAR slot 8) with FUN_1403b7ad0 and MG slot 8 0x140554080.
    pub fn player_velocity(&mut self, stick: [f32; 2], scale: f32) -> [f32; 4] {
        // 0x140554080: (x, y, 0) * 25, normalised, w = length
        let mut v = [stick[0] * STICK_SCALE, stick[1] * STICK_SCALE, 0.0, 0.0];
        let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        if len != 0.0 {
            v = [v[0] / len, v[1] / len, v[2] / len, 0.0];
        }
        v[3] = len;
        // 0x1403b7ad0
        let smoothed = if 0.0 < v[3] {
            let target = v.map(|c| c * v[3]);
            [0, 1, 2, 3].map(|i| target[i] * (1.0 - SMOOTH) + self.velocity[i] * SMOOTH)
        } else {
            self.velocity.map(|c| c * SMOOTH)
        };
        self.velocity = smoothed;
        let mut out = smoothed.map(|c| c * scale);
        out[3] = 0.0;
        math::transform4(&self.cur, out)
    }

    // 0x140554120 (MG slot 4, via FUN_140549670 from FUN_1403b9090): keep the object inside
    // the view at its depth; returns the corrected push delta.
    pub fn clamp(&self, pos: [f32; 3], mv: [f32; 4], push: [f32; 4]) -> [f32; 4] {
        let p = [
            pos[0] + mv[0] + push[0],
            pos[1] + mv[1] + push[1],
            pos[2] + mv[2] + push[2],
            1.0 + mv[3] + push[3],
        ];
        let mut l = math::transform4(&math::inverse(&self.cur), [p[0], p[1], p[2], 1.0]);
        l[3] = 1.0;
        let h = (FOV_DEG * RAIL_RATE * DEG2RAD).tan() * l[2].abs();
        let w = h * ASPECT;
        l[0] = l[0].min(w - self.clamp_hi[0]);
        l[0] = l[0].max(self.clamp_lo[0] - w);
        l[1] = l[1].min(h - self.clamp_hi[1]);
        l[1] = l[1].max(self.clamp_lo[1] - h);
        let c = math::transform4(&self.cur, l);
        [0, 1, 2, 3].map(|i| c[i] - p[i] + push[i])
    }

    /// One tick: task A (0x36b1), task B (0x7531), the riders' actions, task C (0x493e0).
    /// [I] The actions' place between B and C follows the task priorities; the object update's
    /// own priority was not traced.
    pub fn step(&mut self, input: &RideInput) -> Vec<RideEvent> {
        let mut ev = Vec::new();
        if input.paused {
            return ev;
        }
        self.task_rail(input, &mut ev);
        ev.push(RideEvent::Camera(self.task_camera()));
        if self.active {
            let mut pos = input.player_pos;
            if let Some(RideEvent::Teleport(p)) = ev.first() {
                pos = *p;
            }
            let vel = self.player_velocity(input.stick, input.speed_scale);
            ev.push(RideEvent::PlayerVelocity(vel));
            // The physics step (FUN_1403b9090) moves Sora by this tick's
            // velocity and push; MG slot 4 corrects the push so he stays in
            // view. Without it the first carry (prev = identity, as the
            // ctor's FUN_140142280 leaves +0x80) would leave him at his
            // world height again in rail space, about 10000 off the rail.
            let mv = [
                vel[0] + input.move_delta[0],
                vel[1] + input.move_delta[1],
                vel[2] + input.move_delta[2],
                vel[3] + input.move_delta[3],
            ];
            // [I] the action's slot 7 runs before the physics step.
            let (p, yaw) = self.carry_player(pos);
            let mut push = input.push_delta;
            if input.player_clamped {
                push = self.clamp(p, mv, push);
                ev.push(RideEvent::PushDelta(push));
            }
            let p = [
                p[0] + mv[0] + push[0],
                p[1] + mv[1] + push[1],
                p[2] + mv[2] + push[2],
            ];
            ev.push(RideEvent::PlayerPose { pos: p, yaw });
            // 0x140557580 (ACTION_EH_SIDECAR_MACHINE slot 7)
            ev.push(RideEvent::MachinePose {
                pos: p,
                yaw: MACHINE_YAW,
            });
        }
        self.task_advance(input, &mut ev);
        ev
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::data::synth::*;

    fn ride() -> Ride {
        let m = mpop(&[(0, 4, 1), (0, 2, 2)]);
        let mk = |id: u8| {
            vec![
                N {
                    id,
                    sub: 0,
                    parent: 0xff,
                    flags: 1,
                    keys: (0..5)
                        .map(|k| ([0., 0., -(k as f32) * 100.], 0, [0.; 3], k as f32))
                        .collect(),
                },
                N {
                    id,
                    sub: 1,
                    parent: 0,
                    flags: 1,
                    keys: vec![([0., 0., 0.], 1, [0.; 3], 0.)],
                },
            ]
        };
        let mut nodes = mk(1);
        let mut n2 = mk(2);
        n2[0].parent = 0xff;
        n2[1].parent = 2;
        nodes.extend(n2);
        Ride::new(&m, &tiaf(&nodes, false)).unwrap()
    }

    #[test]
    fn plays_forward_at_half_rate() {
        let mut r = ride();
        r.request_play(0, true);
        let ev = r.step(&RideInput::default());
        assert!(matches!(ev[0], RideEvent::Teleport(p) if p == [0., 0., 1000.]));
        assert_eq!(r.state, PlayState::Forward);
        assert_eq!(r.point(), 1);
        assert_eq!(r.time, 0.5);
        for _ in 0..7 {
            r.step(&RideInput::default());
        }
        assert_eq!(r.time, 4.0);
        assert!(!r.is_moving());
        // the rail moved +z by 100 per frame (file z negated); cur is taken in task A,
        // before task C advances the clock, so it lags one tick (t = 3.5)
        assert!((r.cur[3][2] - 350.0).abs() < 1e-3);
    }

    #[test]
    fn first_tick_keeps_sora_in_view() {
        // A rail 10000 up: the first carry runs with prev = identity, so
        // Sora's world height comes back as a rail-local offset; the clamp
        // brings him inside the view at depth 1000.
        let m = mpop(&[(0, 4, 1)]);
        let nodes = vec![
            N {
                id: 1,
                sub: 0,
                parent: 0xff,
                flags: 1,
                keys: (0..5)
                    .map(|k| ([0., 10000., -(k as f32) * 100.], 0, [0.; 3], k as f32))
                    .collect(),
            },
            N {
                id: 1,
                sub: 1,
                parent: 0,
                flags: 1,
                keys: vec![([0., 0., 0.], 1, [0.; 3], 0.)],
            },
        ];
        let mut r = Ride::new(&m, &tiaf(&nodes, false)).unwrap();
        let ev = r.step(&RideInput::default());
        let Some(RideEvent::PlayerPose { pos, .. }) = ev
            .iter()
            .find(|e| matches!(e, RideEvent::PlayerPose { .. }))
            .cloned()
        else {
            panic!("no pose");
        };
        let local = math::transform4(&math::inverse(&r.cur), [pos[0], pos[1], pos[2], 1.0]);
        let h = (22.5f32 * DEG2RAD).tan() * 1000.0;
        assert!((local[2] - 1000.0).abs() < 1e-2);
        assert!(local[1] <= h - 150.0 + 1e-2 && local[1] >= 180.0 - h - 1e-2);
    }

    #[test]
    fn next_and_before() {
        let mut r = ride();
        r.move_next();
        assert_eq!((r.record, r.section, r.state), (0, 1, PlayState::Forward));
        r.state = PlayState::Idle;
        r.move_next();
        assert_eq!((r.record, r.section), (1, 2));
        r.state = PlayState::Idle;
        r.move_before();
        assert_eq!((r.record, r.section, r.time), (1, 1, 2.0));
    }

    #[test]
    fn carry_and_clamp() {
        let mut r = ride();
        r.step(&RideInput::default());
        let (p, _) = r.carry_player([50., 20., 7.]);
        assert!((p[2] - (r.cur[3][2] + 1000.0)).abs() < 1e-3);
        assert!((p[0] - 50.0).abs() < 1e-3);
        // far off to the side: pulled back inside tan(22.5 deg) * 1000 * 4/3 - 140
        let push = r.clamp([5000., 0., r.cur[3][2] + 1000.], [0.; 4], [0.; 4]);
        let x = 5000. + push[0];
        let lim = (22.5f32 * DEG2RAD).tan() * 1000.0 * ASPECT - 140.0;
        assert!((x - lim).abs() < 1e-2);
        let v = r.player_velocity([1.0, 0.0], 1.0);
        assert!((v[0] - 5.0).abs() < 1e-4); // 25 * 0.2 on the first tick
    }
}
