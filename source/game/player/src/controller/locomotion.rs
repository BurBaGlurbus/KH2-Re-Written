//! Moving: turning, the jump and its height, the aerial dodge, Square's
//! moves (dash, Quick Run, glide), dropping off ledges and stick velocity.

use crate::*;

impl Player {
    /// Mode 0's walk↔run switch (FUN_1403c6dc0): the new loop starts at the
    /// old one's phase, `fmod(len_new × (t + blend) / len_old, len_new)`,
    /// with the locomotion blend.
    pub(crate) fn switch_gait(&mut self, action: Action, clips: &Clips, step: &mut Step) {
        let old = self.clip(clips).end.max(1) as f32;
        let time = self.motion_frame(clips) as f32;
        self.start(action, step);
        let new = self.clip(clips).end.max(1) as f32;
        self.frame = ((new * ((time + actor_physics::MOTION_BLEND) / old)) % new) as u32;
    }

    /// The mode's jump slot (physics vt+0x20 → FUN_1403cbb00): a fresh arc
    /// of `height` from here. Its mode-1 enter FUN_1403cbd30 clears obj+0x120
    /// bits 23/24, so a no-gravity range that ended with the last motion no
    /// longer re-seeds the arc as a plain fall (FUN_1403b4780).
    pub(crate) fn launch_arc(&mut self, height: f32) {
        self.arc = actor_physics::Arc::launch(self.position[1], height);
        self.was_floating = false;
    }

    pub(crate) fn turn_toward(&mut self, direction: [f32; 2], rate: f32) {
        let target = direction[0].atan2(direction[1]);
        let delta = wrap_angle(target - self.yaw);
        self.yaw = wrap_angle(self.yaw + delta.clamp(-rate, rate));
    }

    /// PTYA attack start with a positive Jump field (FUN_1403d78d0), then
    /// the mode's jump slot (FUN_140409ad0: FUN_1403cbb00 + mode 1). With a
    /// target the height is its rise clamped to [+0x14, +0x10] and the speed
    /// (distance − reach + PTYA +0x3c) / √(2h/g) clamped to [+0x18, +0x1c]
    /// toward it; without one, PTYA +0xc along the facing at +0x1c.
    pub(crate) fn lift(&mut self, step: &AttackStep, input: &Input) {
        if !(step.hop.is_finite() && step.hop > 0.) {
            return;
        }
        let finite = |v: f32| if v.is_finite() { v } else { 0. };
        let (height, dir, speed) = match input.hop_vector {
            Some(v) if v[0].hypot(v[2]) > 1e-4 => {
                let t = [v[0], v[2]];
                let lo = finite(step.hop_min);
                let mut hi = finite(step.hop_max);
                if step.hop_jump_reach {
                    hi += self.jump_reach_height;
                }
                let rise = v[1];
                let height = if rise < lo {
                    lo
                } else if rise > hi {
                    hi
                } else {
                    rise
                };
                let len = t[0].hypot(t[1]);
                let reach = len - input.target_reach + finite(step.hop_reach);
                let per_tick = reach / actor_physics::rise_time(height);
                let (smin, smax) = (finite(step.hop_speed_min), finite(step.hop_speed));
                let speed = if smin <= per_tick {
                    per_tick.min(smax)
                } else {
                    smin
                };
                (height, [t[0] / len, t[1] / len], speed)
            }
            _ => (
                step.hop,
                [self.yaw.sin(), self.yaw.cos()],
                finite(step.hop_speed),
            ),
        };
        self.launch_arc(height);
        self.air_velocity = [dir[0] * speed, dir[1] * speed];
        self.sampler.reset();
        self.jump_cut = JumpCut::default();
    }

    /// Jump (mode 0 slot +0x48, FUN_140422630 → FUN_1403cbb00): plays JUMP
    /// and queues the arc of the PRTY jump height with the stick velocity
    /// (obj+0xe0); the jump mode starts at JUMP's take-off trigger. The
    /// Jump button's jump is variable (obj+0x120 bit 16).
    pub(crate) fn jump(&mut self, p: &Params, velocity: [f32; 2], step: &mut Step) {
        // The Gambler's modes: DICE's hop, CARD's empty slot (`gambler`).
        let velocity = match self.gambler {
            Some(mode) => match mode.jump_velocity(velocity) {
                Some(v) => v,
                None => return,
            },
            None => velocity,
        };
        let (height, action) = self.jump_height(p);
        self.pending_jump = Some((height, velocity));
        self.jump_cut = JumpCut {
            variable: true,
            ..JumpCut::default()
        };
        self.vertical_speed = 0.;
        self.quick_run = None;
        self.start(action, step);
    }

    /// FUN_1403b59b0: High Jump's row height and motion 201, else the PRTY
    /// height and JUMP.
    pub(crate) fn jump_height(&self, p: &Params) -> (f32, Action) {
        match self.growth_row(growth::HIGH_JUMP) {
            Some(r) => (r.high_jump * self.jump_scale, Action::HighJump),
            None => (p.jump_height * self.jump_scale, Action::Jump),
        }
    }

    /// FUN_1403cb9f0 (an airborne mode's jump slot): Aerial Dodge, once per
    /// airtime (obj+0x124 bit 1) below level 5: a new arc of the row's
    /// height from here, at the row's speed along the stick (0 without
    /// one), motion 202. The arc cannot be cut.
    pub(crate) fn aerial_dodge(
        &mut self,
        moving: bool,
        direction: [f32; 2],
        step: &mut Step,
    ) -> bool {
        let level = self.growth_level(growth::AERIAL_DODGE);
        if !(level > 4 || (level != 0 && self.dodge_ready)) {
            return false;
        }
        let Some(row) = self.fmab.row(level).copied() else {
            return false;
        };
        let (dir, speed) = if moving {
            (direction, row.dodge_speed)
        } else {
            ([self.yaw.sin(), self.yaw.cos()], 0.)
        };
        if moving {
            self.yaw = direction[0].atan2(direction[1]);
        }
        self.launch_arc(row.dodge_height);
        self.air_velocity = [dir[0] * speed, dir[1] * speed];
        self.launch_velocity = Some(self.air_velocity);
        self.sampler.reset();
        self.jump_cut = JumpCut::default();
        self.glide = None;
        self.dodge_ready = false;
        self.vertical_speed = 0.;
        self.start(Action::Growth(growth::motion::AERIAL_DODGE), step);
        true
    }

    /// FUN_1403a81f0's growth branches and Square attacks, in its order:
    /// Glide (airborne, above the row's start height), the Square combo
    /// abilities, Guard with the stick idle, Dodge Roll, Quick Run, Guard.
    /// All growth branches need an active ANB range 0–2. `guard` allows
    /// the Guard branches (the test room's existing gate).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn square(
        &mut self,
        input: &Input,
        clips: &Clips,
        height: f32,
        moving: bool,
        direction: [f32; 2],
        guard: bool,
        step: &mut Step,
    ) -> bool {
        let actionable = self.command_window(clips);
        let air = self.in_air();
        // FUN_1403a81f0's first test: lion Sora dashes (action 0x16).
        if let Some(t) = self.lion_tuning
            && lion::can_dash(
                true,
                !air && matches!(self.action, Action::Idle | Action::Walk | Action::Run),
                actionable,
                moving,
                self.abilities.has(lion::DASH_ABILITY),
            )
        {
            self.start_dash(direction, &t, step);
            return true;
        }
        if air
            && actionable
            && let Some(row) = self.growth_row(growth::GLIDE)
            && height > row.glide_start
        {
            self.start_glide(row, moving, step);
            return true;
        }
        if self.try_square(input, clips, step) {
            return true;
        }
        if guard
            && !moving
            && let Some(i) = self.guard_record(clips)
        {
            self.start_guard_record(i, input, clips, step);
            return true;
        }
        if !air && actionable {
            let dir = if moving {
                direction
            } else {
                [self.yaw.sin(), self.yaw.cos()]
            };
            if let Some(row) = self.growth_row(growth::DODGE_ROLL)
                && clips.growth_clip(growth::motion::DODGE_ROLL).is_some()
            {
                self.yaw = dir[0].atan2(dir[1]);
                self.invulnerable = row.roll_invulnerable;
                self.arm();
                self.start(Action::Growth(growth::motion::DODGE_ROLL), step);
                return true;
            }
            if self.start_quick_run(dir, clips, step) {
                return true;
            }
        }
        if guard && let Some(i) = self.guard_record(clips) {
            self.start_guard_record(i, input, clips, step);
            return true;
        }
        false
    }

    /// FUN_140424240 (ACTION_LKDASH's enter): the burst along `dir`, motion
    /// 202 with 201 after it.
    pub(crate) fn start_dash(&mut self, dir: [f32; 2], t: &lion::Tuning, step: &mut Step) {
        self.lion = Some(lion::Dash::start(dir, t));
        self.yaw = dir[0].atan2(dir[1]);
        self.sampler.reset();
        self.queued.clear();
        self.start(Action::Growth(lion::motion::BURST), step);
    }

    /// One tick of ACTION_LKDASH on the ground: the Jump slot
    /// (FUN_1404241b0) and the motion select (FUN_140423ef0). The move step
    /// (FUN_140423d20) runs with the ground sampler below.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn dash_frame(
        &mut self,
        input: &Input,
        p: &Params,
        clips: &Clips,
        motion: u16,
        moving: bool,
        direction: [f32; 2],
        step: &mut Step,
    ) {
        let (Some(t), Some(mut dash)) = (self.lion_tuning, self.lion) else {
            return;
        };
        let ready = self.command_window(clips);
        if ready && input.jump {
            let request = if moving { direction } else { dash.direction };
            let velocity = match dash.jump(&t) {
                Some(speed) => [request[0] * speed, request[1] * speed],
                None => [dash.velocity[0], dash.velocity[1]],
            };
            self.lion = dash.air.then_some(dash);
            self.jump(p, velocity, step);
            return;
        }
        // [I] The attack command is the shared dispatcher's (no kind test).
        if ready && input.attack && self.try_attack(input, p, clips, ready, moving, direction, step)
        {
            self.lion = None;
            return;
        }
        if moving {
            self.turn_toward(direction, p.turn_speed);
        }
        let end = self.clip(clips).end;
        let request = if moving { direction } else { dash.direction };
        if dash.held && !input.guard_held {
            // Square let go: the burst again, then the skid by the side.
            let skid = dash.release(request);
            self.lion = Some(dash);
            self.start(Action::Growth(lion::motion::BURST), step);
            self.queued = vec![(skid, 0.)];
            return;
        }
        if dash.held && !dash.stopping && ready && moving && motion != lion::motion::BURST {
            let (want, blend) = dash.turn_motion(direction, &t);
            if want != motion {
                self.start(Action::Growth(want), step);
                self.blend = blend;
                self.begin_blend();
            }
            return;
        }
        if self.frame >= end {
            // The queued motion: 201 after the burst, the skid after a
            // release, the land motion (5) once the timer ran out.
            match self.queued.first().copied() {
                Some((next, blend)) => {
                    self.queued.remove(0);
                    if next == lion::motion::LAND {
                        self.start(Action::Land, step);
                    } else {
                        self.start(Action::Growth(next), step);
                        self.blend = blend;
                        self.begin_blend();
                    }
                }
                None => self.start(Action::Growth(lion::motion::LOOP), step),
            }
        }
    }

    /// FUN_1403a9830: Quick Run along `dir` (mode 0x10, motion 203).
    pub(crate) fn start_quick_run(
        &mut self,
        dir: [f32; 2],
        clips: &Clips,
        step: &mut Step,
    ) -> bool {
        let Some(row) = self.growth_row(growth::QUICK_RUN) else {
            return false;
        };
        if clips.growth_clip(growth::motion::QUICK_RUN).is_none() {
            return false;
        }
        self.quick_run = Some(growth::QuickRun::start(dir, &row));
        // The dash's own effect: element level + 0x6c of Sora's effects for
        // the second level and up (the levels' speed streaks).
        let level = self.growth_level(growth::QUICK_RUN);
        self.quick_run_effect = (level > 1).then(|| QUICK_RUN_EFFECT_BASE + level as u16);
        self.yaw = dir[0].atan2(dir[1]);
        self.square_held = true;
        self.invulnerable = row.run_invulnerable;
        self.sampler.reset();
        self.arm();
        self.start(Action::Growth(growth::motion::QUICK_RUN), step);
        true
    }

    /// Square in the air: modes 0x11 (stick idle) / 0x12. The shared
    /// mode-1 enter (FUN_1403cbd30) restarts the velocity from the last
    /// arc's take-off velocity.
    pub(crate) fn start_glide(&mut self, row: growth::Row, moving: bool, step: &mut Step) {
        if let Some(v) = self.launch_velocity {
            self.air_velocity = v;
        }
        self.glide = Some(row);
        self.square_held = true;
        self.jump_cut = JumpCut::default();
        self.pending_jump = None;
        let m = if moving {
            growth::motion::GLIDE
        } else {
            growth::motion::GLIDE_STAND
        };
        self.start(Action::Growth(m), step);
        self.blend = growth::GLIDE_BLEND;
        self.begin_blend();
    }

    /// Leaving the ground without jumping (FUN_1403b4780 / FUN_1403b8150),
    /// keeping the ground velocity (obj+0xa38 → +0x20 [I: +0xa38 is the
    /// last ground velocity]).
    pub(crate) fn drop_off(&mut self, velocity: [f32; 2], step: &mut Step) {
        self.dodge_ready = true;
        self.launch_velocity = None;
        self.quick_run = None;
        self.arc = actor_physics::Arc::fall(self.position[1], 0.);
        self.pending_jump = None;
        self.jump_cut = JumpCut::default();
        self.air_velocity = velocity;
        self.sampler.reset();
        self.vertical_speed = 0.;
        self.start(Action::Fall, step);
    }

    /// FUN_1403a8fa0's move request: the stick direction at the walk speed
    /// below magnitude 0.8 and the run speed from it; zero without a stick.
    pub(crate) fn stick_velocity(direction: [f32; 2], magnitude: f32, p: &Params) -> [f32; 2] {
        if magnitude <= 0. {
            return [0.; 2];
        }
        let speed = if magnitude < p.walk_threshold {
            p.walk_speed
        } else {
            p.run_speed
        };
        [direction[0] * speed, direction[1] * speed]
    }

    /// Modes 0x11 / 0x12 each frame (FUN_140423840 / FUN_140423a70): the
    /// standing glide becomes the moving one once the stick moves; the
    /// moving glide banks (206 / 207) when the facing and the stick differ;
    /// releasing Square or nearing the ground ends it with a fall from zero
    /// vertical speed (FUN_1404235b0, FUN_1403cbc30).
    pub(crate) fn glide_frame(
        &mut self,
        height: f32,
        moving: bool,
        direction: [f32; 2],
        step: &mut Step,
    ) {
        let Some(row) = self.glide else { return };
        if !self.square_held || height < row.glide_end {
            self.glide = None;
            self.arc = actor_physics::Arc::fall(self.position[1], 0.);
            self.launch_velocity = None;
            self.sampler.reset();
            self.start(Action::Fall, step);
            self.blend = growth::GLIDE_BLEND;
            self.begin_blend();
            return;
        }
        let Action::Growth(current) = self.action else {
            return;
        };
        let want = if current == growth::motion::GLIDE_STAND && !moving {
            growth::motion::GLIDE_STAND
        } else if !moving {
            growth::motion::GLIDE
        } else {
            let f = [self.yaw.sin(), self.yaw.cos()];
            let dot = f[0] * direction[0] + f[1] * direction[1];
            if dot >= growth::GLIDE_STRAIGHT {
                growth::motion::GLIDE
            } else {
                // The cross product's y in the game's Y-down space (scene
                // z is negated there).
                let cy = -(f[1] * direction[0] - f[0] * direction[1]);
                if cy <= 0. {
                    growth::motion::GLIDE_LEFT
                } else {
                    growth::motion::GLIDE_RIGHT
                }
            }
        };
        if want != current {
            // motion_keep: the new glide motion blends over 16.
            self.start(Action::Growth(want), step);
            self.blend = growth::GLIDE_BLEND;
            self.begin_blend();
        }
        if moving {
            let rate = if want == growth::motion::GLIDE_STAND {
                0.
            } else {
                row.glide_turn
            };
            self.turn_toward(direction, rate);
        }
    }

    /// The glide's two-frame velocity (FUN_140423650 / FUN_140423920):
    /// standing, the velocity keeps 0.9 a step; moving, the speed eases
    /// toward the row's along the facing. Either sinks by the row.
    pub(crate) fn glide_velocity(&mut self, row: &growth::Row, height: f32) -> [f32; 3] {
        if self.sampler.due(1.) {
            let dt = actor_physics::PHYSICS_STEP;
            if self.action == Action::Growth(growth::motion::GLIDE_STAND) {
                self.air_velocity = [
                    self.air_velocity[0] * growth::GLIDE_STAND_KEEP,
                    self.air_velocity[1] * growth::GLIDE_STAND_KEEP,
                ];
            } else {
                let a = row.glide_keep;
                let speed = (1. - a) * row.glide_speed
                    + self.air_velocity[0].hypot(self.air_velocity[1]) * a;
                self.air_velocity = [self.yaw.sin() * speed, self.yaw.cos() * speed];
            }
            let dy = -row.glide_sink(height) * dt;
            self.sampler
                .store([self.air_velocity[0] * dt, dy, self.air_velocity[1] * dt]);
        }
        let d = self.sampler.displacement();
        self.vertical_speed = d[1];
        d
    }

    /// Mode 1 for one tick: action changes in the air, then this tick's
    /// displacement (collided by `tick`).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn airborne(
        &mut self,
        input: &Input,
        moving: bool,
        magnitude: f32,
        direction: [f32; 2],
        height: f32,
        p: &Params,
        clips: &Clips,
        step: &mut Step,
    ) -> [f32; 3] {
        let glide_motion =
            |m: u16| (growth::motion::GLIDE..=growth::motion::GLIDE_STAND).contains(&m);
        // The dispatcher hands a Jump press to the airborne mode's jump
        // slot while actionable (FUN_1403d6fc0 → FUN_1403cb9f0).
        if input.jump
            && self.gambler.is_none()
            && self.command_window(clips)
            && !matches!(self.action, Action::Hurt(_))
            && self.aerial_dodge(moving, direction, step)
        {
        } else if let Action::Growth(m) = self.action
            && glide_motion(m)
        {
            self.glide_frame(height, moving, direction, step);
        } else if let Action::Scripted(m) = self.action {
            let clip = clips.scripted_clip(m).map_or(&clips.idle, |g| &g.1);
            self.face_target(clip, input);
            if self.frame >= clip.end && !self.queued.is_empty() {
                let (next, blend) = self.queued.remove(0);
                if !self.start_motion_id(next, blend, clips) {
                    self.start(Action::Fall, step);
                }
            }
        } else if let Action::Hurt(_) = self.action {
            // The air flinch and Aerial Recovery play out, then fall;
            // Aerial Recovery takes commands from its range-1 tick.
            let ready = self.command_window(clips);
            if input.attack
                && ready
                && self.try_attack(input, p, clips, true, moving, direction, step)
            {
            } else if self.frame >= self.clip(clips).end {
                self.start(Action::Fall, step);
            }
        } else if let Action::AirCast(i) = self.action {
            let clip = &clips.spells[i].clip;
            self.face_target(clip, input);
            self.release_if_due(clips, i);
            let ready = self.command_window(clips);
            if (input.guard && self.square(input, clips, height, moving, direction, false, step))
                || (input.attack
                    && self.try_attack(input, p, clips, ready, moving, direction, step))
            {
            } else if self.frame >= clip.end {
                self.cast = None;
                self.start(Action::Fall, step);
            }
        } else if let Action::AirAttack(i) | Action::Attack(i) = self.action {
            let clip = &clips.attacks[i].clip;
            self.face_target(clip, input);
            let ready = self.command_window(clips);
            if (input.guard && self.square(input, clips, height, moving, direction, false, step))
                || (input.attack
                    && self.try_attack(input, p, clips, ready, moving, direction, step))
            {
            } else if self.frame >= clip.end {
                self.start(Action::Fall, step);
                self.blend = clips.attacks[i].blend;
            }
        } else if input.attack
            && self.command_window(clips)
            && self.try_attack(input, p, clips, true, moving, direction, step)
        {
            // Air attacks need an active ANB range 0–2 too: JUMP from its
            // range-1 start (tick 8 installed), FALL throughout.
        } else if input.guard && self.square(input, clips, height, moving, direction, false, step) {
        } else if matches!(
            self.action,
            Action::Jump | Action::HighJump | Action::Growth(growth::motion::AERIAL_DODGE)
        ) && self.arc.falling_motion()
        {
            // FUN_1403cb680 → FUN_1403cb610: FALL (motion 4) blended over 8
            // once the apex is within 5 ticks, while obj+0x124 bit 0 holds.
            // The Aerial Dodge's relaunch (FUN_140409ad0) clears it in
            // FUN_1403cbb00 and re-enters mode 1 (FUN_1403b4da0 →
            // FUN_1403cbd30), which sets it again, and obj+0x118 = 4 picks
            // FALL: motion 202 loops until then.
            self.start(Action::Fall, step);
        }
        // FUN_1403cb680: a released jump still rising (6 < t < rise − 5)
        // plays FALL (FUN_1403cb610) and is relaunched with a 5-tick rise
        // of g × 12.5 (mode vt+0x20, FUN_140409b00 → FUN_1403cbc30, then
        // the mode re-entry clears the flags); within 5 ticks of the apex
        // the jump stops being cuttable.
        // FUN_1403cb680: a head bump while still rising (6 < t < rise) plays
        // FALL like a cut and relaunches the mode's jump slot with height 0,
        // a fall from here, clearing bits 17 and 18.
        if std::mem::take(&mut self.head_bump) && self.arc.bumpable() {
            if matches!(self.action, Action::Jump | Action::HighJump) {
                self.start(Action::Fall, step);
            }
            self.launch_arc(0.);
            self.sampler.reset();
            self.jump_cut.held = false;
            self.jump_cut.released = false;
        } else if self.jump_cut.released && self.arc.cuttable() {
            if matches!(self.action, Action::Jump | Action::HighJump) {
                self.start(Action::Fall, step);
            }
            self.launch_arc(actor_physics::JUMP_CUT_HOP);
            self.sampler.reset();
            self.jump_cut = JumpCut::default();
        } else if self.arc.falling_motion() {
            self.jump_cut.held = false;
        }
        // ANB "No gravity" ranges (range 3 → obj+0x18c bit 5, FUN_14040d810)
        // hold the height while the curve's time keeps running
        // (FUN_1403cb500).
        if let Some(row) = self.glide {
            return self.glide_velocity(&row, height);
        }
        // A created attack's up or down push holds the height too
        // (`move_hover`, the rewrite's move runner).
        let floating = Clip::within(&self.clip(clips).no_gravity, self.frame) || self.move_hover;
        // FUN_1403b4780 (the per-frame update): when a no-gravity range has
        // just ended the arc is re-seeded as a plain fall from the current
        // height, starting at the last tick's actual vertical speed (zero
        // after a hover) — not from the curve's elapsed time, which would
        // have dropped far below Sora while the range held him.
        if self.was_floating && !floating {
            self.arc = actor_physics::Arc::fall(self.position[1], self.vertical_speed);
        }
        self.was_floating = floating;
        // Mode 1 horizontal (FUN_1403cb360 → FUN_1403b7ad0 with 0.9, 0.95):
        // the velocity keeps 90% of itself and takes 10% of the stick
        // velocity, or decays ×0.95 without a stick. The stick only feeds it
        // under an ANB range 0–2 (JUMP from tick 8, FALL throughout) or a
        // range 41, which keeps the request without letting the stick turn
        // the facing (FUN_1403a89a0, FUN_1403d65f0): Wisdom's air shot and
        // Final Form's air swings drift with the stick, other air attacks
        // do not.
        let held = self.stick_held(clips);
        let steering = moving && (held || self.actionable(clips));
        if steering && !held {
            self.turn_toward(direction, p.turn_speed);
        }
        let (dir, speed) = if !steering {
            ([0.; 2], 0.)
        } else {
            let v = Self::stick_velocity(direction, magnitude, p);
            (direction, v[0].hypot(v[1]))
        };
        // FUN_140424330 (ACTION_LKDASH_JUMP): the request is the dash speed
        // along the stick, or the facing when it is centred; 0 after a spell.
        let (dir, speed) = match (self.lion, self.lion_tuning) {
            (Some(l), Some(t)) if l.air => (
                if moving {
                    direction
                } else {
                    [self.yaw.sin(), self.yaw.cos()]
                },
                l.air_speed(&t),
            ),
            _ => (dir, speed),
        };
        // FUN_1403b89a0: the mode routine runs every second frame with a
        // two-frame step; its displacement is spread over those frames.
        if self.sampler.due(speed) {
            let dt = actor_physics::PHYSICS_STEP;
            let dy = self.arc.step(self.position[1], p.fall_max, floating, dt);
            self.air_velocity = actor_physics::steer(
                self.air_velocity,
                dir,
                speed,
                actor_physics::AIR_INERTIA,
                actor_physics::AIR_DRAG,
            );
            self.sampler
                .store([self.air_velocity[0] * dt, dy, self.air_velocity[1] * dt]);
        }
        let d = self.sampler.displacement();
        self.vertical_speed = d[1];
        d
    }
}
