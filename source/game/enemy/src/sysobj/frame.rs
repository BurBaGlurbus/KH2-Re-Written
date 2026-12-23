//! One tick of the object: its start (`begin_tick`), the frame events and
//! ANB ranges it dispatches, and its end (`end_tick`).

use super::*;

impl Sysobj {
    /// The start of a frame (FUN_1403c6740): advance the motion clock, fire the
    /// frame events it passed, reset and re-evaluate the range flags. Runs
    /// before the script.
    pub fn begin_tick(&mut self, env: &dyn Env) {
        if self.gone {
            return;
        }
        self.step_part_colors(1.);
        let clips = env.clips(self.playing_model());
        let m = &mut self.motion;
        m.flags.pulses = 0;
        m.root_step = [0.; 3];
        if m.flags.word & motion::flag::PAUSED != 0 {
            return;
        }
        m.flags.word &= !0x102;
        // FUN_1403c6cc0 plays a captured slot in the victim's own motion
        // state (+0x158, the captor's set at +0x2b8): its own clip stops
        // until the capture ends, and the end bit is the capture's
        // ([`crate::world::World::tick_captures`]). [U] The captured clip's
        // frame events and ranges are not dispatched on a script object.
        if self.capture.is_some() {
            return;
        }
        if clips.length(m.slot) == 0 {
            return;
        }
        let old = m.tick;
        let mut stepped = false;
        if m.blend > 0. {
            // FUN_1403c6740: the clock steps on; once it reaches the blend
            // the motion continues from its start frame plus the overshoot.
            // [I] The clock is kept in whole ticks: a fractional blend's
            // overshoot is dropped.
            m.blend_elapsed = m.blend_elapsed.saturating_add(1);
            if m.blend_elapsed as f32 >= m.blend_duration {
                m.tick = 0;
                m.blend = 0.;
                m.blend_elapsed = 0;
                m.root_yaw = clips.root_yaw(m.slot, 0);
                m.root_turn += m.root_yaw;
                stepped = true;
            } else {
                m.blend = m.blend_duration - m.blend_elapsed as f32;
            }
        } else {
            m.tick = clips.advance(m.slot, m.tick);
            m.root_step = clips.root_delta(m.slot, old);
            m.root_turn += clips.root_turn(m.slot, old);
            m.root_yaw = clips.root_yaw(m.slot, m.tick);
            stepped = true;
        }
        if stepped {
            let ended = clips.ended(m.slot, m.tick);
            if ended {
                m.flags.word |= motion::flag::ENDED;
            }
            self.dispatch_frame_events(clips);
            // FUN_1403c6740: a clock that reached the end with a motion queued
            // behind it (`trap_sysobj_motion_push`) starts that motion now, and
            // the end bit is set after the start (`motion_is_end` sees it).
            // That motion comes from the table in use now, not the ended one's.
            let next = env.clips(self.model);
            if ended
                && !self.motion_queue.is_empty()
                && let (slot, blend) = self.motion_queue.remove(0)
                && self.motion_start(slot, blend, next)
            {
                self.motion.flags.word |= motion::flag::ENDED;
                self.dispatch_ranges(next);
                return;
            }
        }
        self.dispatch_ranges(clips);
    }

    /// Frame events whose frame the clock just passed.
    pub(super) fn dispatch_frame_events(&mut self, clips: &dyn Clips) {
        let slot = self.motion.slot;
        let (t, duration, loop_top) =
            (self.motion.tick, clips.length(slot), clips.loop_start(slot));
        let Some(events) = clips.events(slot) else {
            return;
        };
        for e in &events.frames {
            if motion::frame_event_fires(e.frame, t, duration, loop_top) {
                self.motion.flags.frame_event(e, slot, &mut self.effects);
            }
        }
    }

    /// FUN_14040e5c0 / FUN_14040e740: reset, then the ranges the clock is in.
    pub(super) fn dispatch_ranges(&mut self, clips: &dyn Clips) {
        let slot = self.motion.slot;
        self.motion.flags.reset();
        // FUN_14040e5c0: a battle object's pattern words +0xd14/+0xd18 and
        // its per-motion reaction-command enables are rebuilt every tick.
        if self.class_flags & class_flag::BATTLE != 0 {
            self.pattern_a = 0;
            self.pattern_b = 0;
        }
        self.reaction_groups.clear_motion();
        let clock =
            motion::native_clock(self.motion.tick, clips.length(slot), clips.loop_start(slot));
        let Some(events) = clips.events(slot) else {
            return;
        };
        for e in &events.ranges {
            if u32::from(e.start) <= clock && (e.end == u16::MAX || clock < u32::from(e.end)) {
                self.motion.flags.range_event(e, slot, &mut self.effects);
            }
        }
    }

    /// FUN_1403b7ca0: the object turns by what its motion's root turned, and
    /// so does the heading it is after (+0x7a8). A carried object has its
    /// holder's heading instead.
    fn take_root_turn(&mut self) {
        let turn = std::mem::take(&mut self.motion.root_turn);
        if turn == 0. || self.attached.is_some() {
            return;
        }
        self.yaw = wrap(self.yaw + turn);
        self.wish_yaw = self.wish_yaw.map(|yaw| wrap(yaw + turn));
    }

    /// The heading the root's steps are along (FUN_1403b7ca0): the object's
    /// without the turn its motion's root has made.
    pub(super) fn root_frame(&self) -> f32 {
        self.yaw - self.motion.root_yaw
    }

    /// The rest of a frame after the script: heading, root motion, physics.
    pub fn end_tick(&mut self, env: &dyn Env) {
        if self.gone {
            return;
        }
        let clips = env.clips(self.model);
        let reacting = self.reaction != Reaction::None && self.hp > 0;
        // `update_reaction` steps the flight of a blow whose motion plays.
        let blown = self.blow.is_some()
            && self.hp > 0
            && !matches!(self.reaction, Reaction::Blow { .. } | Reaction::BallBlow);
        // FUN_1403b89a0's carried branch drops what the object rode
        // (FUN_140409f30); any other object that moves takes its ride first.
        if self.attached.is_some() {
            self.riding = None;
        } else if !self.camera_space && self.limit_stand.is_none() {
            self.take_ride(env);
        }
        if reacting {
            self.update_reaction(clips, env);
        }
        // FUN_1403b4780 turns the heading (+0x68c) toward the wished one
        // (+0x7a8) every frame after the mode routine, gated only by the
        // direct-facing bit (+0x9b8 bit 3), not by the motion's no-control
        // range: Beast's Castle's servants (N_BB060, N_BB070) turn toward
        // their path while they land and hop the way they face once control
        // returns.
        if !reacting && let Some(desired) = self.wish_yaw {
            let delta = wrap(desired - self.yaw);
            let step = self.turn_rate.max(0.) * 2.;
            self.yaw = wrap(self.yaw + delta.clamp(-step, step));
        }
        self.take_root_turn();
        // FUN_1403cc730: the alpha fade (+0xa08), then the texture fade
        // (+0xaa4), run with the frame.
        self.fade.step(1.0);
        self.tex_fade.step(1.0);
        // FUN_1403bfd30, after the fades: a leaving object (`+0x9b8` bit 4)
        // whose alpha reached 0 goes to its class's vt+0x38 (FUN_1403b2e10
        // and the classes' wrappers), which frees its script and motion and
        // marks it for removal (`+0x120` bit 28).
        if self.left && self.fade.value == 0. {
            self.gone = true;
            return;
        }
        // A carried object does not move by itself (physics mode 3); the
        // world places it on its holder. Nor does one in camera space.
        if self.attached.is_some() || self.camera_space || self.limit_stand.is_some() {
            return;
        }
        if self.update_magnet(clips, env) {
            return;
        }
        if let Some(f) = self.limit_flight {
            // Like every mode routine it runs every `PHYSICS_STEP` frames.
            if self.sampler.due(self.move_speed) {
                let v = f.velocity(self);
                self.velocity = [v[0], v[1], v[2], self.velocity[3]];
                self.sampler
                    .store(v.map(|c| c * actor_physics::PHYSICS_STEP));
            }
            let d = self.sampler.displacement();
            self.apply_movement(d, env);
            return;
        }
        if let Some(h) = self.limit_hover {
            if self.sampler.due(self.move_speed) {
                let d = h.step(self, env);
                self.sampler.store(d);
            }
            let d = self.sampler.displacement();
            self.apply_movement(d, env);
            return;
        }
        if self.fly.is_some() {
            self.update_fly(clips, env);
        } else if let Some(speed) = self.cycle {
            self.update_cycle(speed, env);
        } else if let Some(steer) = self.steer {
            self.update_steer(steer, env);
        } else if let Some(hop) = self.hop {
            self.update_hop(hop, clips, env);
        } else if let Some((arc, velocity)) = self.jump {
            self.update_jump(arc, velocity, clips, env);
        } else if blown {
            self.step_blow(clips, env);
        } else if !reacting {
            // FUN_1403b89a0: the ground mode's step (YS::ACTION_IDLE,
            // FUN_140422350: the move request's direction times its speed)
            // and the motion root's change (FUN_1403b7ca0) add up. Minnie's
            // walk sets a request of speed 1 along her facing on top of her
            // walk clip's root motion.
            let root = self.motion.root_step;
            let (sin, cos) = self.root_frame().sin_cos();
            let request = if self.move_speed > 0. {
                self.move_direction.map(|v| v * self.move_speed)
            } else {
                [0.; 3]
            };
            let wished = [
                request[0] + root[0] * cos + root[2] * sin,
                request[1] + root[1],
                request[2] - root[0] * sin + root[2] * cos,
            ];
            self.apply_movement(wished, env);
            self.leave_ground(clips, env);
            self.range_land(clips);
        }
        // FUN_1403b89a0 adds a battle object's knock-back (FUN_1403d4570,
        // `obj_hitback`) in every mode; under a reaction `update_reaction`
        // steps it.
        if !reacting
            && self.class_flags & class_flag::BATTLE != 0
            && let Some(d) = self.knock.as_mut().map(|k| k.step())
        {
            match d {
                Some(d) => {
                    let earlier = self.moved;
                    self.apply_movement(d, env);
                    self.moved = [0, 1, 2].map(|k| earlier[k] + self.moved[k]);
                }
                None => self.knock = None,
            }
        }
        // FUN_1403b89a0 adds the frame's move request (`obj_move_request`,
        // +0xa58 direction, +0xa64 speed) times the frame time, then clears
        // it. [I] Here it is a second step through the collision world.
        if self.request_speed != 0. {
            let dt = 1.0;
            let d = self.request_direction;
            let wished = d.map(|v| v * self.request_speed * dt);
            let earlier = self.moved;
            self.apply_movement(wished, env);
            self.moved = [0, 1, 2].map(|k| earlier[k] + self.moved[k]);
        }
        self.request_direction = [0.; 3];
        self.request_speed = 0.;
        // A tick whose modes moved nothing still rides: FUN_1403b9090 runs
        // with the carry alone.
        if self.ride_carry.is_some() {
            self.apply_movement([0.; 3], env);
        }
    }
}
