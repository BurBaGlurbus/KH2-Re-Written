//! The fixed-tick update: `tick`, the Light Cycle and swim ticks, the stance
//! after a tick and the per-action update (`tick_action`).

use crate::*;

impl Player {
    pub fn tick(&mut self, input: &Input, p: &Params, clips: &Clips, world: &impl World) -> Step {
        // FUN_1403d4cc0: the battle flag sets the stance each tick.
        if self.battle_flag {
            self.armed = true;
        }
        // [Rewrite debug] The debug menu's noclip flies past the room.
        if crate::debug_config::on(&crate::debug_config::NOCLIP) {
            return self.tick_noclip(input, p);
        }
        if let Some(t) = self.merman_tuning {
            return self.tick_swim(input, p, clips, world, &t);
        }
        if let Some(t) = self.cycle_tuning {
            return self.tick_cycle(input, p, clips, world, &t);
        }
        if self.hang.is_some() {
            if matches!(
                self.action,
                Action::Scripted(ledge_hang::HANG_MOTION | ledge_hang::CLIMB_MOTION)
            ) {
                return self.tick_hang(input, p, clips, world);
            }
            // Another action took over (a hit, a script).
            self.hang = None;
        }
        let mut step = Step::default();
        if self.try_hang(p, clips, world, &mut step) {
            return step;
        }
        let was = self.action;
        let mut step = self.tick_action(input, p, clips, world);
        self.stance_after_tick(was, clips, &mut step);
        step
    }

    /// [Rewrite debug] A noclip tick: Sora stands in his idle motion and
    /// moves along the stick at the fly speed, up while Jump is held and
    /// down while Guard is held, through anything. Not a game rule.
    fn tick_noclip(&mut self, input: &Input, p: &Params) -> Step {
        let mut step = Step::default();
        if self.action != Action::Idle {
            self.start(Action::Idle, &mut step);
        }
        self.advance_frame();
        let speed = p.run_speed.max(1.)
            * crate::debug_config::percent(&crate::debug_config::FLY_SPEED) as f32
            / 100.;
        let [x, z] = input.direction;
        let magnitude = x.hypot(z).min(1.);
        if magnitude > 0. {
            self.yaw = x.atan2(z);
        }
        let rise = match (!input.jump_up, input.guard_held) {
            (true, false) => 1.,
            (false, true) => -1.,
            _ => 0.,
        };
        self.position[0] += x * speed;
        self.position[1] += rise * speed;
        self.position[2] += z * speed;
        self.vertical_speed = 0.;
        self.air_velocity = [0.; 2];
        self.pending_jump = None;
        self.knock = None;
        step
    }

    /// One tick of `YS::ACTION_LIGHTCYCLE`: a prompt's quarter turn (TRPLAYER
    /// slot 4), the sideways request from the stick's sign (slot 37), the
    /// forward push and lean motion (FUN_1404216e0, blend 12 while range 0
    /// holds), the velocity on the two-frame step (FUN_1404215d0) and the
    /// crash test against the map's push-back. The start motion 0x2c holds
    /// the cycle still; a crash plays 0x1e and the rider is dead (slot 22).
    pub(crate) fn tick_cycle(
        &mut self,
        input: &Input,
        p: &Params,
        clips: &Clips,
        world: &impl World,
        t: &light_cycle::Tuning,
    ) -> Step {
        use light_cycle::motion;
        let mut step = Step::default();
        self.advance_frame();
        let current = self.motion_id(clips);
        if self.cycle.crashed {
            return step;
        }
        self.yaw = self.cycle.take_turn(self.yaw);
        // [I] The stick's X in the cycle's frame: the follow camera sits
        // behind it, so the world stick's part along the cycle's right side.
        let (s, c) = self.yaw.sin_cos();
        let x = input.direction[0] * c - input.direction[1] * s;
        let side = crate::player_class::light_cycle_request(x, 1.);
        let ended = self.frame >= self.clip(clips).end;
        if (current == motion::START || motion::COMMANDS.contains(&current)) && ended {
            self.start(Action::Idle, &mut step);
        }
        // The button rows (mode 9): Cross 0x191, Square 0x192, Jump 0x193,
        // each a motion of the rider's (FUN_1403c86a0, no blend) while no
        // other command motion runs.
        if current != motion::START && !motion::COMMANDS.contains(&self.motion_id(clips)) {
            let pressed = light_cycle::BUTTON_ROWS
                .iter()
                .find(|&&(_, button)| match button {
                    4 => input.attack,
                    3 => input.guard,
                    _ => input.jump,
                });
            if let Some(m) = pressed
                .and_then(|&(command, _)| light_cycle::command_motion(command, x))
                .filter(|&m| clips.scripted_clip(m).is_some())
            {
                self.start(Action::Scripted(m), &mut step);
                self.blend = 0.;
            }
        }
        let v = self.cycle.speed;
        let mut lean = None;
        if self.sampler.due(v.max(t.run)) {
            let (d, m) = self.cycle.step(
                side,
                self.motion_id(clips),
                self.yaw,
                actor_physics::PHYSICS_STEP,
                t,
            );
            self.sampler.store(d);
            lean = Some(m);
        }
        if let Some(m) = lean
            && current != motion::START
            && !motion::COMMANDS.contains(&self.motion_id(clips))
            && self.command_window(clips)
        {
            let action = match m {
                motion::STRAIGHT => Action::Idle,
                m if clips.scripted_clip(m).is_some() => Action::Scripted(m),
                _ => Action::Idle,
            };
            if action != self.action {
                self.start(action, &mut step);
                self.blend = light_cycle::LEAN_BLEND;
                self.begin_blend();
            }
        }
        let disp = self.sampler.displacement();
        let body = Body {
            radius: p.radius,
            height: p.height,
            step: p.step_height,
        };
        let moved = world.collide(self.position, disp, false, &body);
        let push = [
            moved.position[0] - (self.position[0] + disp[0]),
            moved.position[2] - (self.position[2] + disp[2]),
        ];
        let facing = [self.yaw.sin(), self.yaw.cos()];
        self.position = moved.position;
        if light_cycle::Cycle::contact(push, facing, current) == light_cycle::Contact::Crash {
            self.cycle.crashed = true;
            self.cycle.speed = 0.;
            self.sampler = actor_physics::Sampler::default();
            if clips.scripted_clip(motion::CRASH).is_some() {
                self.start(Action::Scripted(motion::CRASH), &mut step);
            }
        }
        step
    }

    /// One tick of `YS::ACTION_LM` (merman Sora): the 3D request
    /// (FUN_1403a8fa0's flag-0x8 branch), the turn toward it (FUN_1403b74c0
    /// at obj+0x134 per tick), the motion (FUN_140424570, blend 20, while a
    /// range 0–2 holds) and the velocity on the two-frame step (FUN_140424530
    /// → FUN_1403b7ad0 with PRTY +0x28 / +0x2c). No gravity, no jump.
    pub(crate) fn tick_swim(
        &mut self,
        input: &Input,
        p: &Params,
        clips: &Clips,
        world: &impl World,
        t: &merman::Tuning,
    ) -> Step {
        let mut step = Step::default();
        self.advance_frame();
        let magnitude = input.direction[0].hypot(input.direction[1]).min(1.);
        let stick = if magnitude > 0. {
            [
                input.direction[0] / magnitude,
                input.direction[1] / magnitude,
            ]
        } else {
            [0.; 2]
        };
        let (dir, len) = merman::request(
            stick,
            magnitude,
            self.swim.vertical,
            p.walk_speed,
            p.run_speed,
            p.walk_threshold,
            t,
        );
        // [I] A request with no flat part keeps the facing.
        if dir[0] != 0. || dir[2] != 0. {
            self.turn_toward([dir[0], dir[2]], p.turn_speed);
        }
        if self.command_window(clips) || self.frame >= self.clip(clips).end {
            let want = merman::motion_for(dir, len, p.walk_speed, p.run_speed);
            let action = match want {
                merman::motion::IDLE => Action::Idle,
                merman::motion::SWIM => Action::Walk,
                merman::motion::FAST => Action::Run,
                m if clips.scripted_clip(m).is_some() => Action::Scripted(m),
                _ => Action::Idle,
            };
            if action != self.action {
                self.start(action, &mut step);
                self.blend = merman::BLEND;
                self.begin_blend();
            }
        }
        let v = self.swim.velocity;
        if self.sampler.due(v[0].hypot(v[1]).hypot(v[2]).max(len)) {
            let d = self.swim.step(
                dir,
                len,
                p.land_inertia,
                p.land_drag,
                actor_physics::PHYSICS_STEP,
            );
            self.sampler.store(d);
        }
        let disp = self.sampler.displacement();
        let body = Body {
            radius: p.radius,
            height: p.height,
            step: p.step_height,
        };
        let moved = world.collide(self.position, disp, true, &body);
        // A floor stops a sinking swim; the vertical velocity there is lost.
        if moved.on_floor && self.swim.velocity[1] < 0. {
            self.swim.velocity[1] = 0.;
        }
        self.position = moved.position;
        self.vertical_speed = disp[1];
        step
    }

    /// The stance's end and the motions that follow from it, after the
    /// tick's own action. FUN_1403c6740 calls FUN_1403ba350 at a loop's end,
    /// and at a motion's end with a motion behind it unless that motion's
    /// variant was 0: on the ground, with the flag down, the stance ends.
    /// FUN_1403c88c0 then plays motion 6 when idle crosses to the other
    /// stance; a walk or run just changes slot (FUN_1403c6dc0).
    pub(crate) fn stance_after_tick(&mut self, was: Action, clips: &Clips, step: &mut Step) {
        let locomotion = matches!(self.action, Action::Idle | Action::Walk | Action::Run);
        let looped = was == self.action
            && locomotion
            && self.frame > self.prior_frame
            && self.clip(clips).looped_frame(self.frame)
                < self.clip(clips).looped_frame(self.prior_frame);
        let ended = was != self.action && locomotion && self.played_variant != 0;
        if self.armed && !self.battle_flag && (looped || ended) {
            self.armed = false;
        }
        // A set whose two idles are of one stance (Space Paranoids' Sora has
        // no battle idle of its own) has no stance to switch to; the test
        // would start motion 6 again each time it ends. [I]
        let two_stances = (clips.idle.slot & 3 < 2) != (clips.field_idle.slot & 3 < 2);
        if self.action == Action::Idle
            && two_stances
            && (self.played_variant < 2) != self.armed
            && self.stance_switch(clips).is_some()
        {
            self.start(Action::StanceSwitch, step);
        } else if was == Action::StanceSwitch && self.action == Action::Idle {
            // The idle queued behind motion 6 starts unblended.
            self.blend = 0.;
        } else if was == self.action
            && matches!(self.action, Action::Walk | Action::Run)
            && self.armed != self.played_armed
        {
            self.switch_gait(self.action, clips, step);
        }
        self.played_variant = self.clip(clips).slot & 3;
        self.played_armed = self.armed;
    }

    /// One tick of the action.
    pub(crate) fn tick_action(
        &mut self,
        input: &Input,
        p: &Params,
        clips: &Clips,
        world: &impl World,
    ) -> Step {
        let mut step = Step::default();
        self.jump_reach_height = self.jump_height(p).0;
        self.advance_frame();
        self.command_lockout(clips);
        if self.action == Action::Item
            && clips
                .item
                .as_ref()
                .and_then(|c| c.item_use)
                .is_some_and(|at| self.passed(at))
        {
            self.item_fired = true;
        }
        // FUN_1403d6fc0: a rising variable jump whose button is up is
        // marked released (obj+0x120 bit 17 → bit 18).
        if self.jump_cut.held && input.jump_up {
            self.jump_cut.held = false;
            self.jump_cut.released = true;
        }
        // MP Charge runs down at 1 + the MP Haste terms (FUN_1403c0de0).
        self.mp.tick(1., self.abilities.mp_haste);
        self.mp_charging = self.mp.charging();
        // This tick's whole displacement: mode velocity, root motion and
        // knock-slide, collided once at the end (FUN_1403b89a0).
        let mut disp = [0f32; 3];
        // Mode 0 move request this tick (obj+0x10 × +0x1c): the stick, but
        // only while an ANB range 0–2 is active (the same gate as commands);
        // LAND before tick 12, attacks, damage and guard leave it idle [I:
        // the stick feed's gate was not traced; the original locks movement
        // on landing].
        let mut ground_request = [0f32; 2];
        let was_in_air = self.in_air();
        if !was_in_air {
            self.was_floating = false;
        }
        self.on_ground_mode = false;
        self.script_leap = None;
        let carried = std::mem::take(&mut self.carried);
        let held = self.ride_held || carried;
        // A script's motion on the ground mode under a no-gravity range.
        let floats = matches!(self.action, Action::Scripted(_))
            && !self.scripted_air
            && !held
            && Clip::within(&self.clip(clips).no_gravity, self.motion_frame(clips));
        let magnitude = input.direction[0].hypot(input.direction[1]).min(1.);
        // Any stick past the pad's dead zone moves (FUN_1403a8fa0: speed is
        // set whenever the stick magnitude is above 0).
        let moving = magnitude > 0.;
        let direction = if moving {
            [
                input.direction[0] / magnitude,
                input.direction[1] / magnitude,
            ]
        } else {
            [0., 0.]
        };
        let stick = Self::stick_velocity(direction, magnitude, p);
        // FUN_1403d6fc0: Square released clears obj+0x124 bit 2; the
        // invulnerability timer runs down (FUN_1403d68b0).
        if self.square_held && !input.guard_held {
            self.square_held = false;
        }
        self.invulnerable = (self.invulnerable - 1.).max(0.);
        // Height above the ground under the player (FUN_1403b87e0; no
        // floor reads as 0).
        let height = world
            .floor(self.position[0], self.position[2], self.position[1] + 1.)
            .map_or(0., |f| (self.position[1] - f).max(0.));
        if matches!(self.action, Action::Hurt(i) if hurt::BLOW.contains(&i)) {
            // Aerial Recovery or Retaliating Slash may take over this tick.
            self.recover(input, clips, direction, &mut step);
        }
        match self.action {
            // Pose table keys, never Sora's action.
            Action::LoweredWalk | Action::LoweredRun => {}
            // Lion Sora's dash on the ground (ACTION_LKDASH).
            Action::Growth(m) if self.lion.is_some_and(|l| !l.air) => {
                self.dash_frame(input, p, clips, m, moving, direction, &mut step);
            }
            Action::Idle | Action::Walk | Action::Run | Action::Land | Action::StanceSwitch => {
                // Commands need an active ANB range 0, 1 or 2 (obj+0x18c &
                // 0x1c, FUN_1401b15f0): always during locomotion, from
                // LAND's range-2 start (tick 12 installed) after a landing.
                let ready = self.command_window(clips);
                if (input.guard
                    && !input.attack
                    && self.square(input, clips, height, moving, direction, ready, &mut step))
                    || (ready
                        && input.attack
                        && self.try_attack(input, p, clips, ready, moving, direction, &mut step))
                {
                } else if ready && input.jump {
                    self.jump(p, stick, &mut step);
                } else {
                    let landing = self.action == Action::Land;
                    // FUN_1403a8fa0: run speed from stick magnitude 0.8
                    // (DAT_140585c7c), walk speed below; FUN_140422520 then
                    // plays RUN when speed ≥ (walk + run) / 2, else WALK, but
                    // only while ANB range 0 or 2 is active (obj+0x18c bits
                    // 2/4); LAND otherwise plays to its end, then idles.
                    let target = if !moving {
                        if landing && self.frame < clips.land.end {
                            Action::Land
                        } else if self.action == Action::StanceSwitch
                            && self.frame < self.clip(clips).end
                        {
                            Action::StanceSwitch
                        } else {
                            Action::Idle
                        }
                    } else if !ready {
                        self.action
                    } else if magnitude < p.walk_threshold {
                        Action::Walk
                    } else {
                        Action::Run
                    };
                    if target != self.action {
                        if matches!(
                            (self.action, target),
                            (Action::Walk, Action::Run) | (Action::Run, Action::Walk)
                        ) {
                            self.switch_gait(target, clips, &mut step);
                        } else {
                            self.start(target, &mut step);
                        }
                    }
                    if moving && ready {
                        // FUN_1403b4780 turns the facing at +0x134 per tick;
                        // FUN_140422350 moves along the stick direction at
                        // the full walk/run speed (inertially under range 42).
                        self.turn_toward(direction, p.turn_speed);
                        ground_request = stick;
                    }
                }
            }
            Action::Jump | Action::HighJump if self.pending_jump.is_some() => {
                // The jump mode is pending (obj+0x648 = 1) until the JUMP
                // motion's frame trigger 0 (tick 4 installed) switches to it
                // (FUN_14040dd70); until then mode 0 keeps going, with JUMP's
                // range 1 (tick 8) not yet feeding the stick.
                if self.actionable(clips) {
                    ground_request = stick;
                }
                if self.frame >= self.clip(clips).takeoff.unwrap_or(0)
                    && let Some((height, velocity)) = self.pending_jump.take()
                {
                    // Entering mode 1 from the ground readies the Aerial
                    // Dodge (FUN_1403cbd30, obj+0x124 bit 1).
                    self.dodge_ready = true;
                    self.launch_velocity = Some(velocity);
                    // FUN_1403cbd30 (mode 1 enter): the arc's base is the
                    // take-off height; the stored +0xe0 velocity applies;
                    // a variable jump becomes cuttable (bit 16 → bit 17).
                    self.launch_arc(height);
                    self.jump_cut = JumpCut {
                        held: self.jump_cut.variable,
                        ..JumpCut::default()
                    };
                    self.air_velocity = velocity;
                    self.sampler.reset();
                    disp = self.airborne(
                        input, moving, magnitude, direction, height, p, clips, &mut step,
                    );
                }
            }
            Action::Attack(i) if !self.lifted => {
                let clip = &clips.attacks[i].clip;
                self.face_target(clip, input);
                // Root motion: the attack's root-curve change this tick.
                let root = self.root_delta(clips);
                disp[0] += root[0];
                disp[2] += root[2];
                // A created attack's rising push lifts him the same way
                // (`move_hover`; the ground mode would turn it into the
                // floor plane, where an upward push is nothing).
                let pushed_up = self.move_hover && self.push[1] > 0.;
                if root[1] > 0. || pushed_up {
                    // A root that climbs (Finishing Leap, motion 167: 150 up
                    // under a no-gravity range from tick 1) lifts Sora off
                    // the floor: FUN_1403b7ca0 adds the root's Y in every
                    // mode, and the ground mode then has no floor, so the
                    // jump mode takes over with the motion still playing.
                    self.lifted = true;
                    self.arc = actor_physics::Arc::fall(self.position[1], 0.);
                    self.air_velocity = [0.; 2];
                    self.sampler.reset();
                    disp[1] += root[1].max(0.);
                }
                let recovery = self.frame >= clip.blend_to_idle.unwrap_or(clip.end);
                let ready = self.command_window(clips);
                // FUN_1403d6fc0 takes Square (FUN_1403a81f0) before the
                // attack command; its guard record needs a range 0–2
                // (FUN_1403bfb30), as in Anti Glide's own tail (92–108).
                if (input.guard
                    && self.square(input, clips, height, moving, direction, ready, &mut step))
                    || (input.attack
                        && self.try_attack(input, p, clips, ready, moving, direction, &mut step))
                {
                } else if recovery && input.jump {
                    self.jump(p, stick, &mut step);
                } else if recovery && moving {
                    self.start(Action::Idle, &mut step);
                } else if self.frame >= clip.end {
                    self.start(Action::Idle, &mut step);
                    self.blend = clips.attacks[i].blend;
                    self.begin_blend();
                }
            }
            Action::Cast(i) => {
                let clip = &clips.spells[i].clip;
                self.face_target(clip, input);
                let root = self.root_delta(clips);
                disp[0] += root[0];
                disp[2] += root[2];
                self.release_if_due(clips, i);
                // A spell is a combo hit: the next press may chain from the
                // cast's combo window (range 11 / 35, finisher range 50).
                let ready = self.command_window(clips);
                if (input.guard
                    && self.square(input, clips, height, moving, direction, false, &mut step))
                    || (input.attack
                        && self.try_attack(input, p, clips, ready, moving, direction, &mut step))
                {
                } else if self.frame >= clip.end {
                    self.cast = None;
                    self.start(Action::Idle, &mut step);
                }
            }
            Action::Scripted(m) if !self.scripted_air => {
                // A script's motion: root motion along the facing, range-28
                // turns toward the target, then the queued motions.
                let empty = Vec::new();
                let (clip, root) = match clips.scripted_clip(m) {
                    Some(g) => (&g.1, &g.2),
                    None => (&clips.idle, &empty),
                };
                self.face_target(clip, input);
                let at = |f: u32| clip.looped_root(root, f);
                if let (Some(now), Some(before)) = (at(self.frame), at(self.prior_frame)) {
                    let (s, c) = self.yaw.sin_cos();
                    let (dx, dz) = (now[0] - before[0], now[2] - before[2]);
                    disp[0] += dx * c + dz * s;
                    disp[2] += -dx * s + dz * c;
                    // The root's rise counts too (FUN_1403b7ca0). [I] Only
                    // under a no-gravity range, which keeps him off the floor:
                    // Dark Thorn's throw. [U] A start clears the stored root
                    // (FUN_1403c73c0), so where the root starts is moved as
                    // well; not added here, no motion seen needs it.
                    if floats {
                        disp[1] += now[1] - before[1];
                    }
                }
                if self.frame >= clip.end && !self.queued.is_empty() {
                    let (next, blend) = self.queued.remove(0);
                    if !self.start_motion_id(next, blend, clips) {
                        self.start(Action::Idle, &mut step);
                    }
                    step.started = Some(self.action);
                }
            }
            Action::Growth(growth::motion::DODGE_ROLL) => {
                // Motion 209 moves by its root curve (mode 0, no request).
                let empty = Vec::new();
                let (clip, root) = match clips.growth_clip(growth::motion::DODGE_ROLL) {
                    Some(g) => (&g.1, &g.2),
                    None => (&clips.idle, &empty),
                };
                let at = |f: u32| root.get(clip.held_frame(f) as usize).copied();
                if let (Some(now), Some(before)) = (at(self.frame), at(self.prior_frame)) {
                    let (s, c) = self.yaw.sin_cos();
                    let (dx, dz) = (now[0] - before[0], now[2] - before[2]);
                    disp[0] += dx * c + dz * s;
                    disp[2] += -dx * s + dz * c;
                }
                let ready = self.command_window(clips);
                let end = clip.end;
                if self.passed(growth::ROLL_CHAIN_TICK) && input.guard_held {
                    // Frame trigger 34: Square still held → Quick Run.
                    let facing = [self.yaw.sin(), self.yaw.cos()];
                    self.start_quick_run(facing, clips, &mut step);
                } else if ready
                    && input.attack
                    && self.try_attack(input, p, clips, ready, moving, direction, &mut step)
                {
                } else if ready && input.jump {
                    self.jump(p, stick, &mut step);
                } else if ready
                    && input.guard
                    && self.square(input, clips, height, moving, direction, true, &mut step)
                {
                } else if (ready && moving) || self.frame >= end {
                    self.start(Action::Idle, &mut step);
                }
            }
            Action::Growth(m @ (growth::motion::QUICK_RUN | growth::motion::QUICK_RUN_END)) => {
                // FUN_140423500: the hold runs down while Square is held;
                // then motion 204 and the after-decay.
                let held = self.square_held;
                if let Some(q) = self.quick_run.as_mut()
                    && q.frame(held, 1.)
                {
                    self.start(Action::Growth(growth::motion::QUICK_RUN_END), &mut step);
                } else if m == growth::motion::QUICK_RUN_END && self.frame >= self.clip(clips).end {
                    // The queued FALL (blend 8); on flat ground it lands at
                    // once [I: the hand-back to mode 0 is not traced].
                    self.quick_run = None;
                    self.arc = actor_physics::Arc::fall(self.position[1], 0.);
                    self.launch_velocity = None;
                    self.air_velocity = [0.; 2];
                    self.sampler.reset();
                    self.start(Action::Fall, &mut step);
                }
            }
            Action::Hurt(i) if hurt::BLOW.contains(&i) => {
                disp = self.blow_flight(p);
            }
            // Mode 0 with the velocity cleared; motion 0x34's range 3 holds
            // gravity off (an airborne start hovers) until the swap.
            Action::Drive => {}
            Action::Hurt(hurt::DEAD) => {
                if self.dead_air {
                    disp = self.dead_fall(p);
                }
            }
            // (A lifted ground attack: the arm above takes the others.)
            Action::AirAttack(_) | Action::AirCast(_) | Action::Attack(_) => {
                // The motion's root moves an air attack or cast too
                // (FUN_1403b7ca0), on top of mode 1's arc and drift.
                let root = self.root_delta(clips);
                disp = self.airborne(
                    input, moving, magnitude, direction, height, p, clips, &mut step,
                );
                for (d, r) in disp.iter_mut().zip(root) {
                    *d += r;
                }
            }
            Action::Jump
            | Action::HighJump
            | Action::Fall
            | Action::Growth(_)
            | Action::Scripted(_) => {
                disp = self.airborne(
                    input, moving, magnitude, direction, height, p, clips, &mut step,
                );
            }
            Action::Hurt(_) if self.in_air() => {
                disp = self.airborne(
                    input, moving, magnitude, direction, height, p, clips, &mut step,
                );
            }
            Action::Hurt(_)
            | Action::Guard
            | Action::GuardRecoil
            | Action::WallRecoil
            | Action::Item
            | Action::DriveIn => {
                // Locked until the clip's range-2 tick (hurt 50, guard 52,
                // recoil 40 installed), then input is taken again
                // (FUN_1401b15f0 actionable bits).
                let clip = self.clip(clips);
                let (end, ready) = (clip.end, clip.blend_to_idle.unwrap_or(clip.end));
                let actionable = self.frame >= ready;
                if input.attack
                    && self.try_attack(input, p, clips, actionable, moving, direction, &mut step)
                {
                } else if actionable {
                    if input.guard
                        && let Some(i) = self.guard_record(clips)
                    {
                        self.start_guard_record(i, input, clips, &mut step);
                    } else if input.jump {
                        self.jump(p, stick, &mut step);
                    } else if moving || self.frame >= end {
                        self.start(Action::Idle, &mut step);
                    }
                }
            }
        }
        // FUN_1403a89a0 clears the stick's request (FUN_1403a8fa0) after the
        // commands only when no range 0–2 and no range 41 holds: under
        // range 41 (Wisdom's shots and spells, Final Form's swings) mode 0
        // follows the stick while the motion plays.
        if moving && !self.in_air() && self.stick_held(clips) {
            ground_request = stick;
        }
        if !was_in_air && !self.in_air() {
            // Mode 0 (FUN_140422350) sampled by FUN_1403b89a0 every second
            // frame. Under ANB range 42 (obj+0x190 bit 0, e.g. all of LAND)
            // the velocity eases toward the request through FUN_1403b7ad0
            // with PRTY words 10/11 as inertia and drag; otherwise it is the
            // request itself.
            // DICE scales the request (`gambler`).
            if let Some(mode) = self.gambler {
                ground_request = ground_request.map(|v| v * mode.move_scale());
            }
            let speed = ground_request[0].hypot(ground_request[1]);
            let mut ran_out = false;
            if let (Some(l), Some(t)) = (self.lion.as_mut(), self.lion_tuning)
                && !l.air
            {
                // FUN_140423d20: the dash's own step, no gravity.
                let v = l.velocity[0].hypot(l.velocity[1]);
                if self.sampler.due(v) {
                    let (d, out) =
                        l.step(moving.then_some(direction), actor_physics::PHYSICS_STEP, &t);
                    self.sampler.store(d);
                    ran_out = out;
                }
            } else if let Some(q) = self.quick_run.as_mut() {
                // Mode 0x10 (FUN_140423480): no gravity, the decaying dash.
                let v = q.velocity[0].hypot(q.velocity[1]);
                if self.sampler.due(v) {
                    let d = q.step(actor_physics::PHYSICS_STEP);
                    self.sampler.store(d);
                }
            } else if self.sampler.due(speed) {
                let dt = actor_physics::PHYSICS_STEP;
                let clip = self.clip(clips);
                // CARD always eases, with its own numbers (`gambler`).
                let ease = match self.gambler.and_then(|m| m.ease()) {
                    Some(e) => Some(e),
                    None => Clip::within(&clip.inertia, self.frame)
                        .then_some((p.land_inertia, p.land_drag)),
                };
                if let Some((inertia, drag)) = ease {
                    let dir = if speed > 0. {
                        [ground_request[0] / speed, ground_request[1] / speed]
                    } else {
                        [0.; 2]
                    };
                    self.air_velocity =
                        actor_physics::steer(self.air_velocity, dir, speed, inertia, drag);
                } else {
                    self.air_velocity = ground_request;
                }
                // CARD's hover (FUN_140540470) is the step's vertical move.
                let rise = self.gambler.map_or(0., |m| {
                    let [x, y, z] = self.position;
                    let top = y + gambler::HOVER_RAY_UP;
                    m.hover_step(y, world.floor(x, z, top), dt)
                });
                self.sampler
                    .store([self.air_velocity[0] * dt, rise, self.air_velocity[1] * dt]);
            }
            let [vx, vy, vz] = self.sampler.displacement();
            disp[0] += vx;
            disp[2] += vz;
            if self.gambler.is_some_and(|m| m.hover().is_some()) {
                disp[1] += vy;
            }
            // FUN_140423d20: the trot's timer ran out: a dash motion turns to
            // 202, then the land motion (5) and the idle are queued.
            if ran_out && matches!(self.action, Action::Growth(_)) {
                self.start(Action::Growth(lion::motion::BURST), &mut step);
                self.queued = vec![(lion::motion::LAND, 0.)];
            }
        }
        if let Some(knock) = self.knock.as_mut() {
            match knock.step() {
                Some(d) => {
                    disp[0] += d[0];
                    disp[2] += d[2];
                }
                None => self.knock = None,
            }
        }
        // FUN_1403b9090's own move (param_2): before the push and the ride.
        let own = disp;
        let push = std::mem::take(&mut self.push);
        disp[0] += push[0];
        disp[1] += push[1];
        disp[2] += push[2];
        let carry = std::mem::take(&mut self.ride_carry);
        // The hovering card is solved as a body in the air that never lands
        // (`gambler`); the tick after it ends, the body is solved once more,
        // so a card left above the floor drops from there.
        // A script's motion under a no-gravity range is solved the same way.
        let hovering =
            !self.in_air() && (floats || self.gambler.is_some_and(|m| m.hover().is_some()));
        // Let go by what carried him, he is solved again as well: he is back in
        // his own mode (FUN_1403da250), whose step runs every tick, moving or
        // not, and one left above the floor falls (the Hydra's Pegasus sets
        // him down in the air).
        let kept_up = hovering || carried;
        let hover_ended = std::mem::replace(&mut self.card_hovered, kept_up) && !kept_up;
        let airborne = self.in_air() || hovering;
        // FUN_1403b89a0 clears the head bump before each move.
        self.head_bump = false;
        // A ride's carry (FUN_14040a0a0) moves a body that stands still,
        // vertically as well; a still body on an object's mesh is solved
        // all the same (FUN_1403b9090 runs every tick), which starts the
        // ride the tick after a landing.
        if !held
            && (airborne
                || hover_ended
                || disp[0] != 0.
                || disp[2] != 0.
                || push[1] != 0.
                || carry != [0.; 3]
                || self.on_object)
        {
            let body = Body {
                radius: p.radius,
                height: p.height,
                step: p.step_height,
            };
            // FUN_1403bab20 for the body itself: range 0x1d, or the knock-slide
            // still running (a battle object, +0x6c8 bit 1, whose +0xd30 is
            // above 0 after this tick's step; Sora is one, FUN_1403d5840 ->
            // FUN_1403d2da0). The leader's objentry type never refuses.
            let refuse_edges =
                Clip::within(&self.clip(clips).no_edge, self.frame) || self.knock.is_some();
            let moved =
                world.collide_riding(self.position, disp, carry, airborne, refuse_edges, &body);
            self.on_object = world.last_floor_on_object();
            // A refused edge ends a battle object's knock-slide.
            if world.last_edge_refused() {
                self.knock = None;
            }
            // FUN_1403b89a0: a rising move (engine y < 0) that kept less than
            // SSTM +0x00 of its rise bumped the head; the ride counts in both.
            let rise = disp[1] + carry[1];
            self.head_bump =
                rise > 0. && (moved.position[1] - self.position[1]) / rise < self.ceiling_stop;
            self.position = moved.position;
            // An attack that hops from the ground (FUN_1403d78d0 → the
            // mode's jump slot) enters mode 1 at the arc's start; the mode's
            // land test only runs once it has stepped, so the take-off tick
            // never lands.
            let took_off = !was_in_air && disp[1] >= 0.;
            // FUN_1403b9090 skips the land test while a no-gravity range
            // holds (obj+0x18c & 0x1000020, bit 6): Finishing Leap's hop
            // comes back to the floor at tick 28 and strikes from there
            // before its leap.
            // A created attack's held height (`move_hover`) skips it too, so
            // a push back down to the floor does not cut the move short.
            let frozen = Clip::within(&self.clip(clips).no_gravity, self.frame)
                || self.move_hover
                || hovering;
            if airborne && moved.on_floor && !took_off && !frozen {
                // Landing switches to the ground mode and plays the land
                // motion (FUN_1403cb940: obj+0x11c = 5, which FUN_1403d78d0
                // also sets for aerial attacks), cutting an aerial swing
                // short. The air velocity stays in obj+0x20 for LAND's
                // inertial slide.
                self.vertical_speed = 0.;
                self.sampler = actor_physics::Sampler::default();
                self.jump_cut = JumpCut::default();
                self.glide = None;
                self.quick_run = None;
                self.launch_velocity = None;
                step.landed = true;
                match self.action {
                    Action::Hurt(i) if hurt::BLOW.contains(&i) => {
                        // Mode 4's land (FUN_140422700): the land motion
                        // after the blow, with no slide.
                        let back = i == hurt::BLOW[1];
                        self.flight = None;
                        self.air_velocity = [0.; 2];
                        self.start(Action::Hurt(hurt::BLOW_LAND[back as usize]), &mut step);
                    }
                    Action::Hurt(hurt::DEAD) => self.dead_air = false,
                    // FUN_140424410 → FUN_1403cb2a0(…, 0x16): the dash jump
                    // lands into a new dash.
                    _ if self.lion.is_some_and(|l| l.air) && self.lion_tuning.is_some() => {
                        let dir = [self.yaw.sin(), self.yaw.cos()];
                        if let Some(t) = self.lion_tuning {
                            self.start_dash(dir, &t, &mut step);
                        }
                    }
                    _ => self.start(Action::Land, &mut step),
                }
            } else if !airborne && !moved.on_floor && !frozen {
                // FUN_1403b9090's leave branch is behind the same test as
                // the land test (no obj+0x18c & 0x1000020, no bit 6): a
                // no-gravity range keeps a body on its height off a ledge.
                // Walked off a ledge: fall keeping this tick's horizontal
                // own move, capped at 8 per tick, as the velocity
                // (FUN_1403b9090's leave branch reads param_2, without the
                // push or the ride).
                let h = own[0].hypot(own[2]);
                let k = if h > WALK_OFF_SPEED {
                    WALK_OFF_SPEED / h
                } else {
                    1.
                };
                let dashing = self.lion.is_some();
                self.drop_off([own[0] * k, own[2] * k], &mut step);
                // FUN_1404240e0: off a ledge in the dash, ACTION_LKDASH_JUMP
                // with the fall motion.
                if dashing && let Some(l) = self.lion.as_mut() {
                    l.air = true;
                    l.cut = false;
                }
            }
        }
        // The dash lasts while its motions, its stop's land motion or its
        // jump play.
        if let Some(l) = self.lion {
            let keep = if l.air {
                self.action.airborne() || self.pending_jump.is_some()
            } else {
                matches!(self.action, Action::Growth(_))
                    || (l.stopping && self.action == Action::Land)
            };
            if !keep {
                self.lion = None;
            }
        }
        step
    }
}
