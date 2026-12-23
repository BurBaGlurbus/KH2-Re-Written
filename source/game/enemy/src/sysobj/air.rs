//! Movement modes off the ground and back: riding, take-off and landing,
//! cycles, steering, hovering, hops, jumps, mode 7, flight, blows, the
//! Limit flight modes and falls.

use super::*;

impl Sysobj {
    /// FUN_1403b89a0 -> FUN_14040a0a0 at the start of the movement: an
    /// object that stood on a mesh after its last move is carried by the
    /// mesh's change from its previous placement to its current one, and
    /// its heading and wished heading turn with it (FUN_1403b7a80, unless
    /// +0x9b8 bit 3, which only a carried object gets). The carry joins this
    /// tick's first move ([`Sysobj::apply_movement`]). A host without that
    /// mesh any more drops the ride.
    pub(super) fn take_ride(&mut self, env: &dyn Env) {
        self.ride_carry = None;
        self.ride_lets_off = true;
        let Some(riding) = self.riding else {
            return;
        };
        let Some(ride) = env.ride(riding, self.position) else {
            self.riding = None;
            return;
        };
        self.ride_carry = Some(ride.carry);
        self.ride_lets_off = ride.lets_off;
        self.yaw = wrap(self.yaw + ride.turn);
        if let Some(w) = self.wish_yaw.as_mut() {
            *w = wrap(*w + ride.turn);
        }
    }

    /// Applies a requested displacement through the collision world.
    pub(super) fn apply_movement(&mut self, wished: Vec3, env: &dyn Env) {
        let from = self.position;
        let mut wished = wished;
        self.own_move = wished;
        // FUN_1403b9090 puts the ride's displacement into the move after the
        // floor projection, and CB+0x84 is DAT_14074b064 while riding.
        let carry = crate::env::Carry {
            displacement: self.ride_carry.take().unwrap_or([0.; 3]),
            snap: if self.riding.is_some() {
                crate::env::RIDE_SNAP
            } else {
                0.
            },
        };
        let air = self.air_query();
        // FUN_1403b9090's grounded step: an object that refuses edges probes
        // its move, turned into the floor plane keeping its length (the body
        // solve projects a grounded move the same way), lengthened by 0.2 x
        // its body radius (DAT_14074b060), plus the ride's carry, with a
        // body solve (FUN_1403ba750); no floor there, and only the carry is
        // left of the move and a battle object's knock-back (+0xd24..+0xd30)
        // ends.
        if let Some(body) = self.map_body.as_ref()
            && !air
            && self.refuses_edges()
        {
            let len =
                (wished[0] * wished[0] + wished[1] * wished[1] + wished[2] * wished[2]).sqrt();
            if len > 0. {
                let k = (EDGE_PROBE * body.radius + len) / len;
                let probe = wished.map(|v| v * k);
                if env
                    .collide(body, from, probe, false, self.floor_normal, carry)
                    .is_some_and(|m| m.no_floor)
                {
                    if self.class_flags & class_flag::BATTLE != 0 {
                        self.knock = None;
                    }
                    wished = [0.; 3];
                }
            }
        }
        let solved = self
            .map_body
            .as_ref()
            .and_then(|body| env.collide(body, from, wished, air, self.floor_normal, carry));
        // FUN_140409f30 then FUN_140409e70: a move outside the air query
        // whose floor came from an object's mesh rides it next tick; any
        // other move (or no solve) leaves nothing ridden.
        self.riding = None;
        if let Some(m) = solved {
            self.position = m.position;
            self.no_floor = m.no_floor;
            self.floor_normal = m.normal;
            if !air {
                self.riding = m.floor_mesh;
            }
        } else {
            let c = carry.displacement;
            self.position = env.movement(from, [0, 1, 2].map(|k| wished[k] + c[k]));
        }
        self.wished = wished;
        self.moved = sub(self.position, from);
        // FUN_1403b89a0: a rising move (engine y < 0) that kept less than
        // SSTM +0x00 of its rise bumped the head; the ride counts in both.
        let rise = wished[1] + carry.displacement[1];
        self.head_bump = rise > 0. && self.moved[1] / rise < self.sstm.ceiling_stop;
    }

    /// The floor an air move came down on this tick, if it did. With a map
    /// body it is FUN_1403b9090's land branch: not rising (`disp.y >= 0` in
    /// the engine's frame), the solve found a floor (`+0x744` bit 0 clear)
    /// and FUN_1403ba1e0 lets it land (no range 3); the solver has already
    /// put the feet on it. [I] Without one, the room's floor within 30
    /// units above the feet.
    pub(super) fn touchdown(&self, d: Vec3, env: &dyn Env) -> Option<f32> {
        if d[1] > 0. {
            return None;
        }
        if self.map_body.is_some() {
            let can_land = self.motion.flags.word & motion::flag::GRAVITY_FROZEN == 0;
            return (!self.no_floor && can_land).then_some(self.position[1]);
        }
        let [x, y, z] = self.position;
        env.floor(x, z, y + 30.).filter(|&floor| y <= floor)
    }

    /// FUN_1403b9090's airborne query (CB+0x70 bit 0): FUN_1403ba9a0 (an
    /// air mode, a gravity range or `+0x120` bit 23), the mode's flag bit 1,
    /// or a hold range.
    pub(super) fn air_query(&self) -> bool {
        self.mode_flags() & 3 != 0 || self.gravity_frozen() || self.flags >> 23 & 1 != 0
    }

    /// Take-off (frame event 0): enter the physics mode a script asked for.
    pub fn take_off(&mut self, env: &dyn Env) {
        match self.pending_mode {
            1 => {
                if let Some((direction, height, speed)) = self.pending_jump.take() {
                    self.start_jump(direction, height, speed);
                }
            }
            2 => {
                if let Some(PendingHop { hop }) = self.pending_hop.take() {
                    self.enter_hop(hop);
                }
            }
            3 => {
                if let Some(launch) = self.pending_fly.take() {
                    let floor = env.floor(self.position[0], self.position[2], self.position[1]);
                    let steer = self.steer.take();
                    self.fly = Some(Fly {
                        steer,
                        arc: actor_physics::Arc::launch(self.position[1], launch.height),
                        velocity: [
                            launch.direction[0] * launch.speed,
                            launch.direction[2] * launch.speed,
                        ],
                        initial_height: floor.map_or(0., |f| (self.position[1] - f).max(0.)),
                        original_airborne: self.airborne,
                        fall_started: false,
                    });
                    self.airborne = true;
                    self.sampler.reset();
                }
            }
            _ => {}
        }
        self.pending_mode = 0;
    }

    /// The take-off of a motion that has it on its start frame, which
    /// [`Sysobj::motion_start`] left among the effects: FUN_1403c8a40 fires
    /// that frame's events inside the start, so a script that hops and at
    /// once asks `obj_is_jump` (F_WI400's crate, thrown from Pete's boat)
    /// finds itself in the air.
    pub fn take_off_at_start(&mut self, env: &dyn Env) {
        if self.motion.tick != 0 {
            return;
        }
        while let Some(i) = self
            .effects
            .iter()
            .position(|e| *e == motion::Effect::Takeoff)
        {
            self.effects.remove(i);
            self.take_off(env);
        }
    }

    /// One step of `YS::ACTION_LIGHTCYCLE` for a battle object (obj+0x6c8
    /// bit 7). FUN_1404216e0: the script's move (`obj_set_movement`, local:
    /// x sideways, z forward) gets the run speed added forward; FUN_1404215d0:
    /// the forward speed keeps PRTY 54's +0x28 of last tick's, and the
    /// vector turns by the facing. On the two-frame step, as the player's.
    /// The request is local, but `obj_set_movement` stored it as a world
    /// direction (y and z turned to +Y-up); in the object's own axes the
    /// script's (x, z) are the rewrite's (-x, z) (`native_local`), so both
    /// lanes are turned back here.
    /// [U] The lean motions (0x97/0x98) and the bit-7 wall hits (attacks
    /// 0x3e0/0x3e1) are not carried out.
    pub(super) fn update_cycle(&mut self, speed: f32, env: &dyn Env) {
        let run = env.lightcycle_speed();
        if self.sampler.due(run) {
            let keep = env.lightcycle_keep();
            let (x, z) = if self.move_speed > 0. {
                (
                    -self.move_direction[0] * self.move_speed,
                    -self.move_direction[2] * self.move_speed,
                )
            } else {
                (0., 0.)
            };
            let z = z + run;
            let z = z + (speed - z) * keep;
            self.cycle = Some(z);
            let (s, c) = self.yaw.sin_cos();
            let world = [x * c + z * s, 0., -x * s + z * c];
            self.velocity = [world[0], 0., world[2], self.velocity[3]];
            self.sampler
                .store(world.map(|v| v * actor_physics::PHYSICS_STEP));
        }
        let d = self.sampler.displacement();
        self.apply_movement(d, env);
    }

    /// FUN_140421c80: one step of physics mode 5. Like every mode routine it
    /// runs every `PHYSICS_STEP` frames (FUN_1403b89a0) and its displacement is
    /// spread over them.
    pub(super) fn update_steer(&mut self, steer: Steer, env: &dyn Env) {
        if self.sampler.due(self.move_speed) {
            let dt = actor_physics::PHYSICS_STEP;
            // FUN_1403b7ad0: toward the request keeping `inertia` of the
            // velocity, or the velocity scaled by `inertia` without one.
            let v = self.velocity;
            let v3 = if self.move_speed > 0. {
                let target = self.move_direction.map(|c| c * self.move_speed);
                [0, 1, 2].map(|k| target[k] * (1. - steer.inertia) + v[k] * steer.inertia)
            } else {
                [v[0], v[1], v[2]].map(|c| c * steer.inertia)
            };
            self.velocity = [v3[0], v3[1], v3[2], v[3]];
            let step = v3.map(|c| c * dt);
            self.steer_moving = step[0] * step[0] + step[1] * step[1] + step[2] * step[2] > 1.0e-4;
            self.sampler.store(step);
        }
        self.steer = Some(steer);
        let mut d = self.sampler.displacement();
        // FUN_1403b89a0 adds the motion root's change in every mode: a flying
        // B_AL100 comes down by its motions.
        let root = self.motion.root_step;
        let (sin, cos) = self.root_frame().sin_cos();
        d[0] += root[0] * cos + root[2] * sin;
        d[1] += root[1];
        d[2] += -root[0] * sin + root[2] * cos;
        self.apply_movement(d, env);
    }

    /// `trap_obj_fly` (FUN_140421ce0): enter physics mode 5 with a velocity of
    /// `direction` (normalised) × `speed`.
    pub fn start_steer(&mut self, direction: Vec3, speed: f32, inertia: f32) {
        let len = (direction[0] * direction[0]
            + direction[1] * direction[1]
            + direction[2] * direction[2])
            .sqrt();
        let v = if len != 0. {
            direction.map(|c| c / len * speed)
        } else {
            direction.map(|c| c * speed)
        };
        self.velocity = [v[0], v[1], v[2], speed * speed];
        self.leave_air_modes();
        self.steer = Some(Steer {
            inertia,
            hover: false,
        });
        self.sampler.reset();
        self.airborne = true;
    }

    /// `trap_obj_hover` (FUN_140422950): physics mode 6, the steering mode
    /// with the velocity `normalize(v.xyz) * v.w`. Unlike `start_steer` it
    /// does not mark the object airborne (the mode flags are 0x100).
    pub fn start_hover(&mut self, v: [f32; 4], inertia: f32) {
        let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        let unit = if len != 0. {
            [v[0] / len, v[1] / len, v[2] / len]
        } else {
            [v[0], v[1], v[2]]
        };
        self.velocity = [unit[0] * v[3], unit[1] * v[3], unit[2] * v[3], v[3] * v[3]];
        self.leave_air_modes();
        self.steer = Some(Steer {
            inertia,
            hover: true,
        });
        self.sampler.reset();
    }

    /// The exits of the limits' own modes, which every mode change runs
    /// first (FUN_1403b4da0): mode 0x34's (FUN_14053d9b0) loads PRTY record
    /// 1, mode 0x2a's (FUN_14053d980) the object's own record (+0x148): the
    /// turn rate comes back [I: as it was on entry].
    fn leave_limit_modes(&mut self) {
        if let Some(f) = self.limit_flight.take() {
            self.turn_rate = f.turn;
        }
        if let Some(h) = self.limit_hover.take() {
            self.turn_rate = h.turn;
        }
    }

    /// Entering a physics mode leaves the others (FUN_1403b4da0).
    pub(super) fn leave_air_modes(&mut self) {
        self.leave_limit_modes();
        self.drop_blow();
        // Modes 0x32 and 0x39 leave through FUN_14053d960: PRTY record 1.
        if let Some(turn) = self.limit_idle.take() {
            self.turn_rate = turn;
            self.steer = None;
        }
        self.limit_stand = None;
        self.jump = None;
        self.mode7 = false;
        self.hop = None;
        self.fly = None;
        self.pending_fly = None;
        self.pending_hop = None;
        self.pending_mode = 0;
    }

    /// FUN_1403cbec0 (`trap_obj_hop`): arm a hop that starts at the next
    /// take-off event. `v` is the script's vector: heading x/z, the apex
    /// height in y (script frame: positive rises here) and the horizontal
    /// speed in w; `time` is how long the rise takes.
    pub fn arm_hop(&mut self, v: [f32; 4], time: f32, inertia: f32) {
        let (x, z) = (v[0], v[2]);
        let len = (x * x + z * z).sqrt();
        let dir = if len != 0. {
            [x / len, z / len]
        } else {
            [x, z]
        };
        // FUN_1403cbec0: g = 2h / t^2, rising speed g * t (Y-down: negative).
        let gravity = (v[1] + v[1]) / (time * time);
        self.pending_mode = 2;
        self.pending_hop = Some(PendingHop {
            hop: Hop {
                velocity: [dir[0] * v[3], dir[1] * v[3]],
                vy_down: -(gravity * time),
                gravity,
                inertia,
            },
        });
        self.pending_jump = None;
        self.jump_motions = JumpMotions::default();
        self.state_flags &= !state_flag::GROUND_ARMED;
    }

    /// Enter the hop mode now (mode 9; FUN_1403cbd30 on entry).
    pub fn enter_hop(&mut self, hop: Hop) {
        self.leave_air_modes();
        self.steer = None;
        self.hop = Some(hop);
        self.state_flags |= state_flag::GROUND_ARMED;
        self.sampler.reset();
        self.airborne = true;
    }

    /// FUN_1403cbdd0, once per physics step: horizontal velocity by the
    /// steering step (the object's move request, one inertia for pull and
    /// decay), vertical speed by the hop's gravity capped at the spec's
    /// maximum fall speed (+0x138). The fall motion plays five ticks before
    /// the apex; landing plays the land motion.
    pub(super) fn update_hop(&mut self, mut hop: Hop, clips: &dyn Clips, env: &dyn Env) {
        if self.sampler.due(self.move_speed) {
            let dt = actor_physics::PHYSICS_STEP;
            hop.velocity = actor_physics::steer(
                hop.velocity,
                [self.move_direction[0], self.move_direction[2]],
                self.move_speed,
                hop.inertia,
                hop.inertia,
            );
            // Y-down: positive falls. The cap is a spec word scripts write;
            // an unwritten one leaves the speed uncapped.
            let cap = self
                .raw_words
                .get(&0x138)
                .map_or(f32::INFINITY, |w| f32::from_bits(*w));
            hop.vy_down = (dt * hop.gravity + hop.vy_down).min(cap);
            // The vertical lane of the step is vy * dt (Y-up: negated).
            self.sampler.store([
                hop.velocity[0] * dt,
                -hop.vy_down * dt,
                hop.velocity[1] * dt,
            ]);
        }
        self.hop = Some(hop);
        let d = self.sampler.displacement();
        self.apply_movement(d, env);
        // FUN_1403cbe70 (mode slot 7): the fall motion, once, near the apex.
        if self.state_flags & state_flag::GROUND_ARMED != 0
            && self.jump_motions.fall >= 0
            && hop.vy_down + hop.gravity * actor_physics::FALL_MOTION_LEAD >= 0.
        {
            self.state_flags &= !state_flag::GROUND_ARMED;
            self.motion_change(
                self.jump_motions.fall as usize,
                actor_physics::MOTION_BLEND,
                clips,
            );
        }
        if let Some(floor) = self.touchdown(d, env) {
            self.position[1] = floor;
            self.hop = None;
            self.touch_down(clips);
        }
    }

    /// FUN_1403b9090's land branch: `+0x120` bit 27 is cleared, then (for an
    /// object with a script, after its act event 2 and script event 0xe,
    /// unless either sets the bit again, `obj_exec_land`) the mode's slot 6.
    /// [I] The jump or hop mode has already ended and the feet are on the
    /// floor whether or not the landing goes on.
    pub(super) fn touch_down(&mut self, clips: &dyn Clips) {
        self.flags &= !0x800_0000;
        if self.defer_ground {
            self.ground = Some(Ground::Land);
        } else {
            self.land(clips);
        }
    }

    /// FUN_1403b9090's land branch is the `else` of "a grounded mode with no
    /// hold range": an object in a grounded mode under `+0x18c & 0x1000020`
    /// (or `+0x120` bit 23, FUN_1403ba1e0) that is not rising, with a floor
    /// under it, lands too, every tick until its motion changes. No range 3
    /// (`+0x18c` bit 5). Script event 0xe often takes it (M_EX420's motion
    /// 203 to 204); otherwise the ground mode's slot 6 does nothing and the
    /// class's vt+0x58 runs ([`Sysobj::land_on_range`]).
    pub(super) fn range_land(&mut self, clips: &dyn Clips) {
        let w = self.motion.flags.word;
        if w & 0x100_0020 == 0 && self.flags >> 23 & 1 == 0 {
            return;
        }
        if w & motion::flag::GRAVITY_FROZEN != 0 || self.wished[1] > 0. || self.no_floor {
            return;
        }
        if self.map_body.is_none() {
            return;
        }
        self.flags &= !0x800_0000;
        if self.defer_ground {
            self.ground = Some(Ground::RangeLand);
        } else {
            self.land_on_range(clips);
        }
    }

    /// FUN_1403b7890 (the classes' vt+0x58): motion 5 with idle behind it,
    /// if the set has it and not `+0x194` bit 4; the ground mode; `+0x120`
    /// bit 27.
    pub fn land_on_range(&mut self, clips: &dyn Clips) {
        if self.motion.flags.word3 & 0x10 == 0
            && clips.length(5) != 0
            && self.motion_start(5, 0., clips)
        {
            self.motion_queue.push((0, 0.));
        }
        self.flags |= 0x800_0000;
    }

    /// FUN_1403cb940 (mode slot 6): touching down plays the land motion with
    /// idle queued behind it (FUN_1403c8310(motion 0)) and returns to the
    /// ground mode.
    pub fn land(&mut self, clips: &dyn Clips) {
        self.airborne = false;
        self.sampler = actor_physics::Sampler::default();
        // Mode 7's land (FUN_140422b30): mode 0, motion 157 with idle behind
        // it, and `+0x120` bit 27.
        if std::mem::take(&mut self.mode7) {
            if self.motion_start(157, 0., clips) {
                self.motion_queue.push((0, 0.));
            }
            self.flags |= 0x800_0000;
            return;
        }
        self.state_flags &= !(1 << 27);
        let land = self.jump_motions.land;
        if land >= 0 {
            let slot = land as usize;
            let played = if land != 5 {
                self.motion_change(slot, 0., clips);
                true
            } else if clips.length(slot) != 0 {
                self.motion_start(slot, 0., clips);
                true
            } else {
                false
            };
            if played {
                self.motion_queue.push((0, 0.));
            }
        }
    }

    pub(super) fn update_jump(
        &mut self,
        mut arc: actor_physics::Arc,
        mut velocity: [f32; 2],
        clips: &dyn Clips,
        env: &dyn Env,
    ) {
        // A gravity range (range 3, `+0x18c` bit 5) holds the height while
        // the curve's time runs on (FUN_1403cb500); when it ends the arc is
        // re-seeded as a fall from the height at the last step's vertical
        // speed (FUN_1403b4780).
        let floating = self.gravity_frozen();
        if self.jump_float.0 && !floating {
            arc = actor_physics::Arc::fall(self.position[1], self.jump_float.1);
        }
        if self.mode7 {
            self.update_mode7(arc, velocity, clips, env);
            return;
        }
        // FUN_1403cb680: a head bump while still rising (6 < t < rise) plays
        // the armed fall motion (FUN_1403cb610) and relaunches the mode's jump
        // slot with height 0, a fall from here.
        if std::mem::take(&mut self.head_bump) && arc.bumpable() {
            if self.state_flags & state_flag::GROUND_ARMED != 0 && self.jump_motions.fall >= 0 {
                self.state_flags &= !state_flag::GROUND_ARMED;
                self.motion_change(
                    self.jump_motions.fall as usize,
                    actor_physics::MOTION_BLEND,
                    clips,
                );
            }
            arc = actor_physics::Arc::launch(self.position[1], 0.);
            self.sampler.reset();
        }
        if self.sampler.due(self.move_speed) {
            let dt = actor_physics::PHYSICS_STEP;
            // FUN_1403cb100 -> FUN_1403b7ad0: the move request (+0x10
            // direction, +0x1c speed) steers the velocity; without one the
            // take-off velocity decays. N_BB070 (Mrs. Potts) hops toward
            // her target this way, a jump of speed 1 with `obj_set_movement`
            // each tick.
            velocity = actor_physics::steer(
                velocity,
                [self.move_direction[0], self.move_direction[2]],
                self.move_speed,
                actor_physics::AIR_INERTIA,
                actor_physics::AIR_DRAG,
            );
            let dy = arc.step(self.position[1], self.sstm.fall_max, floating, dt);
            self.sampler.store([velocity[0] * dt, dy, velocity[1] * dt]);
        }
        self.jump = Some((arc, velocity));
        let mut d = self.sampler.displacement();
        self.jump_float = (floating, d[1]);
        // FUN_1403b89a0 adds the motion root's change in every mode
        // (FUN_1403b7ca0, turned by the facing). Its height counts too: while
        // a gravity range holds the arc (FUN_1403cb100 adds no height under
        // `+0x18c & 0x1000020`) an authored fall comes down by it (M_EX630's
        // motion 210); otherwise the arc takes the height back on its next
        // step, as FUN_1403cb100 aims at the arc's height.
        let root = self.motion.root_step;
        let (sin, cos) = self.root_frame().sin_cos();
        d[0] += root[0] * cos + root[2] * sin;
        d[1] += root[1];
        d[2] += -root[0] * sin + root[2] * cos;
        self.apply_movement(d, env);
        // FUN_1403cb680 (mode slot 7): the fall motion starts five ticks before
        // the apex, once.
        if self.state_flags & state_flag::GROUND_ARMED != 0
            && self.jump_motions.fall >= 0
            && arc.falling_motion()
        {
            self.state_flags &= !state_flag::GROUND_ARMED;
            self.motion_change(
                self.jump_motions.fall as usize,
                actor_physics::MOTION_BLEND,
                clips,
            );
        }
        if let Some(floor) = self.touchdown(d, env) {
            self.position[1] = floor;
            self.jump = None;
            self.touch_down(clips);
        }
    }

    /// Physics mode 7's step (FUN_1404229f0): while it rises the arc runs
    /// with no horizontal move; past the apex the velocity steers
    /// (FUN_1403b7ad0, 0.95 / 0.9) and the arc falls, except that it holds
    /// while motion 156 has not reached its loop (FUN_1403c7e70). Its fall
    /// motion (FUN_140422af0): 155 becomes 156 five ticks before the apex
    /// (`DAT_140623b98`).
    pub(super) fn update_mode7(
        &mut self,
        mut arc: actor_physics::Arc,
        mut velocity: [f32; 2],
        clips: &dyn Clips,
        env: &dyn Env,
    ) {
        if self.sampler.due(0.) {
            let dt = actor_physics::PHYSICS_STEP;
            let (dy, h) = if arc.t + dt < arc.rise {
                let dy = arc.step(self.position[1], self.sstm.fall_max, false, dt);
                (dy, [0.; 2])
            } else {
                velocity = actor_physics::steer(velocity, [0.; 2], 0., 0.95, 0.9);
                let slot = self.motion.slot;
                let held = slot == 156
                    && !(self.motion.blend <= 0. && clips.in_loop(slot, self.motion.tick));
                let dy = if held {
                    0.
                } else {
                    arc.step(self.position[1], self.sstm.fall_max, false, dt)
                };
                (dy, velocity)
            };
            self.sampler.store([h[0] * dt, dy, h[1] * dt]);
        }
        self.jump = Some((arc, velocity));
        let d = self.sampler.displacement();
        self.apply_movement(d, env);
        if self.motion.slot == 155 && arc.rise <= arc.t + actor_physics::FALL_MOTION_LEAD {
            self.motion_start(156, 0., clips);
        }
        if let Some(floor) = self.touchdown(d, env) {
            self.position[1] = floor;
            self.jump = None;
            self.touch_down(clips);
        }
    }

    pub(super) fn update_fly(&mut self, clips: &dyn Clips, env: &dyn Env) {
        let mut fly = self.fly.expect("active fly jump");
        // FUN_1403cb680 (slot 7) -> FUN_1403cb610: the fall motion the jump
        // was armed with (+0x118, none by default), once, near the apex.
        if !fly.fall_started && fly.arc.falling_motion() && self.reaction == Reaction::None {
            if self.jump_motions.fall >= 0 {
                self.motion_start(
                    self.jump_motions.fall as usize,
                    actor_physics::MOTION_BLEND,
                    clips,
                );
            }
            fly.fall_started = true;
        }
        let height = env
            .floor(self.position[0], self.position[2], self.position[1])
            .map_or(0., |f| (self.position[1] - f).max(0.));
        // FUN_140423360 -> FUN_1404233e0 -> FUN_1403cb2a0: back at the height
        // it left, the land motion (+0x11c, motion 5 if the set has one) with
        // idle behind it, and the mode it left (+0x108).
        if fly.arc.t >= fly.arc.rise && height <= fly.initial_height {
            self.airborne = fly.original_airborne;
            self.steer = fly.steer;
            self.fly = None;
            self.sampler.reset();
            let land = self.jump_motions.land;
            if land >= 0
                && (land != 5 || clips.length(5) != 0)
                && self.motion_start(land as usize, 0., clips)
            {
                self.motion_queue.push((0, 0.));
            }
            self.flags |= 0x800_0000;
            return;
        }
        let frozen = self.gravity_frozen();
        if self.sampler.due(self.move_speed) {
            let dt = actor_physics::PHYSICS_STEP;
            let dy = fly
                .arc
                .step(self.position[1], self.sstm.fall_max, frozen, dt);
            fly.velocity = actor_physics::steer(
                fly.velocity,
                [self.move_direction[0], self.move_direction[2]],
                self.move_speed,
                actor_physics::AIR_INERTIA,
                actor_physics::AIR_DRAG,
            );
            self.sampler
                .store([fly.velocity[0] * dt, dy, fly.velocity[1] * dt]);
        }
        let root = self.motion.root_step;
        let (sin, cos) = self.root_frame().sin_cos();
        let root = [
            root[0] * cos + root[2] * sin,
            root[1],
            -root[0] * sin + root[2] * cos,
        ];
        let base = self.sampler.displacement();
        let wished = [0, 1, 2].map(|axis| base[axis] + root[axis]);
        self.apply_movement(wished, env);
        fly.arc.base -= self.moved[1] - wished[1];
        self.fly = Some(fly);
    }

    pub(super) fn update_reaction(&mut self, clips: &dyn Clips, env: &dyn Env) {
        if self.reaction == Reaction::FlyBlow {
            self.update_fly_blow(clips, env);
        } else if let Reaction::Blow { .. } | Reaction::BallBlow = self.reaction {
            self.step_blow(clips, env);
        } else {
            if let Some(knock) = &mut self.knock {
                if let Some(d) = knock.step() {
                    // Through the map solve, so the edge probe (FUN_1403bab20:
                    // a battle object being knocked back) can hold it.
                    self.apply_movement(d, env);
                } else {
                    self.knock = None;
                }
            }
            if self.reaction == Reaction::Slide {
                if self.knock.is_none() {
                    self.reaction = Reaction::None;
                }
            } else if clips.ended(self.motion.slot, self.motion.tick) {
                self.reaction = Reaction::None;
                let next = std::mem::take(&mut self.flinch_next);
                self.motion_start(next, 0., clips);
            }
        }
    }

    /// One tick of physics mode 4, a blow's flight. The mode runs whatever
    /// motion plays: a flinch in mid-flight does not stop it. [I] Landing
    /// under another motion than the blow's own goes as any landing does.
    pub(super) fn step_blow(&mut self, clips: &dyn Clips, env: &dyn Env) {
        if let Some(blow) = &mut self.blow {
            if self.sampler.due(0.) {
                self.sampler.store(blow.step(
                    &self.sstm,
                    self.sstm.fall_max,
                    actor_physics::PHYSICS_STEP,
                ));
            }
            let d = self.sampler.displacement();
            let from = self.position;
            // FUN_1403b9090: the blow's move is solved against the map
            // like every mode's (walls stop it); with a map body the
            // solve also says whether it came down on a floor.
            self.apply_movement(d, env);
            let landed = if self.map_body.is_some() {
                self.touchdown(d, env)
            } else {
                // The floor is looked for from above the step's start, as
                // the hop's landing does: a blow that starts on the floor
                // and drops at once still lands on it.
                env.floor(self.position[0], self.position[2], from[1] + 30.)
                    .filter(|&y| d[1] <= 0. && self.position[1] <= y)
            };
            if let Some(y) = landed {
                self.position[1] = y;
                self.blow = None;
                self.airborne = false;
                if let Reaction::Blow { land } = self.reaction {
                    self.reaction = Reaction::BlowLand;
                    self.motion_start(land, 0., clips);
                } else {
                    self.reaction = Reaction::None;
                    self.touch_down(clips);
                }
            }
        }
    }

    /// Physics mode 8 (slots FUN_140410390, FUN_140410330): the velocity
    /// brakes each step; below its stop speed the object plays the motion
    /// after the blow's, stands still and goes back to mode 5, or mode 0
    /// in a range with `+0x18c` bit 6.
    pub(super) fn update_fly_blow(&mut self, clips: &dyn Clips, env: &dyn Env) {
        let Some(mut blow) = self.fly_blow else {
            self.reaction = Reaction::None;
            return;
        };
        if self.sampler.due(0.) {
            blow.velocity = blow.velocity.map(|c| c * self.sstm.fly_blow_brake);
            self.sampler
                .store(blow.velocity.map(|c| c * actor_physics::PHYSICS_STEP));
        }
        self.fly_blow = Some(blow);
        let d = self.sampler.displacement();
        self.apply_movement(d, env);
        let [x, y, z] = blow.velocity;
        if (x * x + y * y + z * z).sqrt() < blow.stop {
            self.end_fly_blow();
            self.reaction = Reaction::BlowLand;
            self.motion_start(self.motion.slot + 1, 0., clips);
        }
    }

    /// Another physics mode replaced the blow's (mode 4) or the flying
    /// blow's (mode 8): its flight and its landing motion are dropped.
    pub(crate) fn drop_blow(&mut self) {
        if matches!(self.reaction, Reaction::Blow { .. } | Reaction::FlyBlow) {
            self.reaction = Reaction::None;
        }
        self.blow = None;
        self.fly_blow = None;
    }

    /// FUN_140410300: out of the flying blow with no velocity, into mode 5
    /// or (`+0x18c` bit 6) mode 0.
    pub(crate) fn end_fly_blow(&mut self) {
        let Some(blow) = self.fly_blow.take() else {
            return;
        };
        self.velocity = [0.; 4];
        self.sampler.reset();
        if self.motion.flags.word >> 6 & 1 == 0 {
            self.steer = blow.steer.or(Some(Steer {
                inertia: actor_physics::AIR_INERTIA,
                hover: false,
            }));
        }
    }

    /// FUN_1403cbb00 (`method_obj_jump`): arm a jump. The object leaves the
    /// ground when the playing motion's take-off event (frame event 0) fires
    /// (`+0x648` = 1). `height` is the Y-up apex height, `speed` the
    /// horizontal speed along `direction`.
    pub fn launch_jump(&mut self, direction: Vec3, height: f32, speed: f32) {
        self.pending_mode = 1;
        self.pending_jump = Some((direction, height, speed));
        self.pending_hop = None;
        // Arming resets the motions the jump plays near its apex and when it
        // lands (FUN_1403cbb00): none, and motion 5.
        self.jump_motions = JumpMotions::default();
        self.state_flags &= !state_flag::GROUND_ARMED;
    }

    /// The jump armed on Sora's stand-in: he carries it out.
    pub fn take_pending_jump(&mut self) -> Option<(Vec3, f32, f32)> {
        self.pending_mode = 0;
        self.pending_jump.take()
    }

    /// Frame event 3 (FUN_14040dd70 -> FUN_1403b4da0(obj, 7)): physics mode
    /// 7 enters as the jump does (FUN_1403cbd30) on the jump the last
    /// `obj_flyjump` / `method_obj_jump` armed (FUN_1403cbb00).
    pub fn enter_mode7(&mut self) {
        let (direction, height, speed) = self.pending_jump.take().unwrap_or(([0.; 3], 0., 0.));
        self.start_jump(direction, height, speed);
        self.mode7 = true;
    }

    /// Enter the jump physics mode now.
    pub(crate) fn start_jump(&mut self, direction: Vec3, height: f32, speed: f32) {
        let len = hlen(direction);
        let dir = if len > 0. {
            [direction[0] / len, direction[2] / len]
        } else {
            [0.; 2]
        };
        self.drop_blow();
        self.steer = None;
        self.hop = None;
        self.mode7 = false;
        self.leave_limit_modes();
        self.jump = Some((
            actor_physics::Arc::launch(self.position[1], height),
            [dir[0] * speed, dir[1] * speed],
        ));
        // FUN_1403cbd30 on entering the jump mode arms the fall motion.
        self.state_flags |= state_flag::GROUND_ARMED;
        self.sampler.reset();
        self.airborne = true;
    }

    /// Arc frozen by a gravity range (`+0x18c & 0x1000020` or bit 6).
    pub fn gravity_frozen(&self) -> bool {
        let w = self.motion.flags.word;
        w & (motion::flag::GRAVITY_FROZEN | motion::flag::GRAVITY_FROZEN_2) != 0
            || w & motion::flag::HOLD != 0
    }

    /// FUN_1403ba9a0: true while the object is airborne or in a special state;
    /// an act first run waits for it to clear. The mode's +0xc bit 0 is the
    /// jumps' and the blow's (mode 4, 0x1c1: F_NM170_CATCH's Capture hop
    /// waits on it before its landing motion). [U] Magnet's ground hold
    /// (0x311) has the bit too and is left out here.
    pub fn air_blocked(&self) -> bool {
        self.is_jump()
            || self.blow.is_some()
            || self.motion.flags.word
                & (motion::flag::GRAVITY_FROZEN | motion::flag::GRAVITY_FROZEN_2)
                != 0
            || self.flags >> 23 & 1 != 0
    }

    /// Whether FUN_1403b9090 pushes this object's body against `other`'s
    /// (FUN_14040ad70): not when +0x120 bit 1 is set (FUN_1403ba970), and
    /// not between a carried object and its holder (+0x6a0 names the
    /// other). [I] FUN_1403ba970's +0x9b8 bit 12 is left out: what clears
    /// it after `obj_set_pos_trans` is not traced.
    pub fn pushes_against(&self, other: crate::world::ObjId) -> bool {
        self.flags & 2 == 0 && self.attached.is_none_or(|a| a.to != other)
    }

    /// FUN_1403b9090's leave-ground branch: an object in a grounded mode
    /// (mode flag bits 0 and 1 clear) with no gravity range (`+0x18c &
    /// 0x1000020`) and no hold range (bit 6) that has no floor contact
    /// (`+0x744` bit 0, the collision query's flag) leaves the ground unless
    /// range 0x1d holds (`+0x18c` bit 23). It clears `+0x120` bit 26 (set by
    /// a handler to cancel the rest), then sends script event 0xd and runs
    /// the mode's slot 5 (a no-op for the ground mode) and its class's leave
    /// handler (vt+0x50). Every
    /// class wrapper ends in FUN_1403b7850: the mode's slot 4 with height 0
    /// (FUN_140409b00 -> FUN_1403cbc30: no vertical speed, no fall motion,
    /// motion 5 on landing; mode 1). The summon class (FUN_1403d6430) first
    /// changes to motion 4 over 16 frames unless +0x194 bit 4. (The other
    /// branch, with FUN_1403ba1e0, is the landing.) [I] The collision-enabled
    /// test (FUN_1403ba940) is taken as true; "on the floor" is within one
    /// unit of the floor under the object; event 0xd is not sent.
    pub(super) fn leave_ground(&mut self, clips: &dyn Clips, env: &dyn Env) {
        let w = self.motion.flags.word;
        let grounded_mode = self.mode_flags() & 3 == 0;
        let ranged = w
            & (motion::flag::GRAVITY_FROZEN | motion::flag::GRAVITY_FROZEN_2 | motion::flag::HOLD)
            != 0;
        if !grounded_mode || ranged {
            return;
        }
        // `+0x744` bit 0 from the solve; without a body, the floor within
        // one unit.
        // A flyer by its objentry (+0x48 bit 3) with no body here does not
        // leave: the exe gives it the flying body class (1 + that bit), and
        // the floor-within-a-unit stand-in would drop the ones placed in the
        // air (Space Paranoids' F_TR160) out of the room. [I]
        if self.map_body.is_none() && self.entry_fly {
            return;
        }
        let on_floor = if self.map_body.is_some() {
            !self.no_floor
        } else {
            let [x, y, z] = self.position;
            env.floor(x, z, y + 1.).is_some_and(|f| y - f <= 1.)
        };
        if on_floor || w & 0x80_0000 != 0 {
            return;
        }
        // The velocity (+0x20) becomes this tick's own move (param_2: before
        // the edge refusal, the push and the ride), normalised and scaled to
        // its length over the frame time (DAT_140717480, 1), capped at 8 a
        // tick (DAT_140623bac): the fall the script or the engine starts
        // next carries it.
        let d = self.own_move;
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if len > 0. {
            let k = len.min(LEAVE_SPEED_CAP) / len;
            self.velocity = [d[0] * k, d[1] * k, d[2] * k, 1.];
            self.leave_velocity = Some([d[0] * k, d[2] * k]);
        }
        self.flags &= !0x400_0000;
        if self.defer_ground {
            self.ground = Some(Ground::Leave);
            return;
        }
        self.finish_leave(clips);
    }

    /// FUN_1403b9090's leave branch after the act event and script event
    /// 0xd, unless either set `+0x120` bit 26 (`obj_exec_fall`): the mode's
    /// slot 5 and the class's leave handler.
    pub fn finish_leave(&mut self, clips: &dyn Clips) {
        if self.class_flags & class_flag::SUMMON != 0 && self.motion.flags.word3 & 0x10 == 0 {
            self.motion_change(4, 16., clips);
        }
        self.jump_motions = JumpMotions::default();
        self.start_fall(0.);
        self.state_flags &= !state_flag::GROUND_ARMED;
        // FUN_1403b7850 sets it again after the fall.
        self.flags |= 0x400_0000;
    }

    /// `obj_limit_peterpan_idle` (FUN_14053e900): physics mode 0x34 with
    /// its entry (FUN_14053da60): the movement block from PRTY record 0x3e
    /// (FUN_14040a480), no velocity, the vertical inertia from +0x140.
    pub fn to_limit_flight(&mut self, spec: Option<actor_physics::ObjParams>) {
        self.leave_air_modes();
        self.camera_space = false;
        self.steer = None;
        self.sampler.reset();
        let spec = spec.unwrap_or_else(|| actor_physics::ObjParams::defaults(self.sstm.fall_max));
        let turn = self.turn_rate;
        self.turn_rate = spec.turn;
        self.velocity = [0., 0., 0., self.velocity[3]];
        self.limit_flight = Some(LimitFlight {
            run: spec.run,
            inertia: spec.word10,
            turn,
        });
    }

    /// `obj_limit_mulan_idle` / `obj_limit_riku_idle` (FUN_14053e8d0 /
    /// FUN_14053e930): physics mode 0x32 / 0x39 with its entry
    /// (FUN_14053da20 / FUN_14053daa0): the movement block from PRTY record
    /// 0x3c / 0x3f (FUN_14040a480), then FUN_14053d700: no velocity, the
    /// inertia (+0x108) from the block's +0x140. Its step is mode 5's
    /// (FUN_140421c80: the velocity follows the move request).
    pub fn to_limit_idle(&mut self, spec: Option<actor_physics::ObjParams>) {
        self.leave_air_modes();
        self.camera_space = false;
        self.sampler.reset();
        let spec = spec.unwrap_or_else(|| actor_physics::ObjParams::defaults(self.sstm.fall_max));
        self.limit_idle = Some(self.turn_rate);
        self.turn_rate = spec.turn;
        self.velocity = [0., 0., 0., self.velocity[3]];
        self.steer = Some(Steer {
            inertia: spec.word10,
            hover: false,
        });
    }

    /// FUN_1403b4da0(obj, 0x3e or 0x3c): the current mode's exit, then the
    /// mode, which has no entry of its own.
    pub fn to_limit_stand(&mut self, mode: u8) {
        self.leave_air_modes();
        self.camera_space = false;
        self.limit_stand = Some(mode);
        self.sampler.reset();
    }

    /// `obj_limit_hover` (FUN_14053d680): a velocity of `v`'s direction
    /// times its w, then physics mode 0x2a with its entry (FUN_14053d9e0:
    /// the spec's turn rate, +0x134). `spec` is DAT_142b59470 with the
    /// call's inertias in place.
    pub fn to_limit_hover(&mut self, v: [f32; 4], spec: [f32; 9]) {
        let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        let d = if len != 0. {
            [v[0] / len, v[1] / len, v[2] / len]
        } else {
            [v[0], v[1], v[2]]
        };
        self.leave_air_modes();
        self.camera_space = false;
        self.steer = None;
        self.sampler.reset();
        self.velocity = [d[0] * v[3], d[1] * v[3], d[2] * v[3], self.velocity[3]];
        let turn = self.turn_rate;
        self.turn_rate = spec[2];
        self.limit_hover = Some(LimitHover { spec, turn });
    }

    /// FUN_1403b4da0(obj, 3) with FUN_1403cbfc0: physics mode 3 in camera
    /// space; any jump, fall, steering or hop ends.
    pub fn to_camera_mode(&mut self) {
        self.camera_space = true;
        self.jump = None;
        self.fly = None;
        self.steer = None;
        self.hop = None;
        self.airborne = false;
    }

    /// Physics mode entry for a fall (FUN_1403b8150): the parabola continues
    /// from the given Y-up vertical speed with no horizontal velocity.
    pub fn start_fall(&mut self, vertical_up: f32) {
        self.drop_blow();
        self.steer = None;
        self.hop = None;
        self.mode7 = false;
        self.jump = Some((
            actor_physics::Arc::fall(self.position[1], vertical_up),
            self.leave_velocity.take().unwrap_or([0.; 2]),
        ));
        self.sampler.reset();
        self.airborne = true;
    }

    /// `obj_jump_direct`: enter the jump mode now.
    pub fn jump_now(&mut self, direction: Vec3, height: f32, speed: f32) {
        self.pending_mode = 0;
        self.pending_jump = None;
        self.start_jump(direction, height, speed);
    }

    /// `obj_blow` (FUN_1403d3e50): knocked away with this velocity.
    pub fn blow_now(&mut self, velocity: Vec3) {
        self.blow = Some(actor_physics::Blow::new(velocity, &self.sstm));
        self.knock = None;
        self.jump = None;
        self.mode7 = false;
        self.hop = None;
        self.fly = None;
        self.steer = None;
        self.pending_fly = None;
        self.sampler.reset();
        self.airborne = true;
        self.reaction = Reaction::Blow { land: 17 };
    }

    /// `obj_tt_ball_blow` (FUN_14053e0d0 -> FUN_1403b4da0(obj, 0x24)): the
    /// ball's blow, entered at once. Its frame (FUN_14053adf0) brakes as
    /// the blow's (BlowBrakeXZ, BlowBrakeUp, gravity, FallMax) with the
    /// horizontal floor 1 (DAT_140623a80). [I] The wall bounce it solves
    /// (0.8 of the speed, turned at most 5° a frame) is not built.
    pub fn ball_blow_now(&mut self, velocity: Vec3) {
        self.blow_now(velocity);
        if let Some(blow) = &mut self.blow {
            blow.min_xz = 1.;
        }
        self.reaction = Reaction::BallBlow;
    }

    /// `trap_obj_is_fly` (FUN_14042ef50): the physics mode has the fly bit
    /// (the flyjump and steering modes here), or the motion holds the arc
    /// (+0x18c bit 6).
    pub fn is_fly(&self) -> bool {
        self.fly.is_some()
            || self.steer.is_some_and(|s| !s.hover)
            || self.motion.flags.word & motion::flag::HOLD != 0
    }

    /// `trap_obj_idle`: back to the ground physics mode (FUN_1403b4da0 mode 0).
    pub fn to_ground_mode(&mut self) {
        self.leave_limit_modes();
        if let Some(turn) = self.limit_idle.take() {
            self.turn_rate = turn;
        }
        self.jump = None;
        self.mode7 = false;
        self.hop = None;
        self.fly = None;
        self.steer = None;
        self.pending_fly = None;
        self.pending_hop = None;
        self.airborne = false;
        self.sampler.reset();
    }

    /// `trap_obj_is_jump`: the physics state byte at +0xc bit 0 (jump, hop
    /// and flyjump have it; the steering modes do not).
    pub fn is_jump(&self) -> bool {
        self.jump.is_some() || self.hop.is_some() || self.fly.is_some()
    }

    /// A fall (`start_fall`, e.g. `obj_fly_to_jump`) is running.
    pub fn falling(&self) -> bool {
        self.jump.is_some()
    }

    /// FUN_14040fbf0, reaction class 5 (FUN_1403d2fe0 case 5): held by the
    /// pulling attack `key` centred at `centre`. Motion 20 with the attack
    /// before the object (the record's direction against the facing,
    /// FUN_140140200 < 0), 21 behind it; physics mode 0xf for an object that
    /// flew (mode flag bit 1) or held its arc (`+0x18c` bit 6), else 0xe;
    /// turned toward the centre (FUN_14040fa50). `hold` is `+0xd00` (the
    /// host draws it between the ATKP's KB1 and KB2), `spin` the ATKP's
    /// `+0x10`, `body` the OBJ shape's centre above the origin. [I] A second
    /// hit of the attack already holding the object changes nothing.
    pub fn magnet_hold(
        &mut self,
        key: u64,
        centre: Vec3,
        (hold, spin): (f32, f32),
        body: Vec3,
        clips: &dyn Clips,
    ) {
        if self.magnet.is_some_and(|m| m.key == Some(key)) {
            return;
        }
        let d = self.damage_direction;
        let before = self.yaw.sin() * d[0] + self.yaw.cos() * d[2] < 0.;
        let motion = if before { 20 } else { 21 };
        let fly = self.mode_flags() & 2 != 0 || self.motion.flags.word & motion::flag::HOLD != 0;
        self.leave_air_modes();
        self.knock = None;
        self.jump = None;
        self.mode7 = false;
        self.hop = None;
        self.steer = None;
        self.fly = None;
        self.pending_fly = None;
        self.pending_hop = None;
        self.fly_blow = None;
        self.blow = None;
        self.sampler.reset();
        self.airborne = true;
        self.magnet = Some(Magnet {
            key: Some(key),
            centre,
            hold,
            spin,
            motion,
            fly,
            body,
            rise: 0.,
        });
        self.motion_start(motion, 0., clips);
        self.face_magnet();
    }

    /// The holding attack moved (its vt+8 each frame), or ended
    /// (FUN_1403d22d0 clears `+0xcf8` of every object it holds); `rise` is
    /// the engine draw the release in mode 0xe spends (see
    /// [`Self::update_magnet`]).
    pub fn magnet_follow(&mut self, centre: Option<Vec3>, rise: f32) {
        let Some(m) = self.magnet.as_mut() else {
            return;
        };
        match centre {
            Some(c) => m.centre = c,
            None => {
                m.key = None;
                m.rise = rise;
            }
        }
    }

    /// The OBJ shape's centre now (FUN_1403b55a0).
    fn magnet_body(&self, body: Vec3) -> Vec3 {
        let (s, c) = self.yaw.sin_cos();
        let p = self.position;
        [
            p[0] + body[0] * c + body[2] * s,
            p[1] + body[1],
            p[2] - body[0] * s + body[2] * c,
        ]
    }

    /// FUN_14040fa50: facing the attack's centre, away from it in motion 21.
    fn face_magnet(&mut self) {
        let Some(m) = self.magnet else {
            return;
        };
        let o = self.magnet_body(m.body);
        let mut d = [m.centre[0] - o[0], m.centre[2] - o[2]];
        if m.motion == 21 {
            d = [-d[0], -d[1]];
        }
        if d[0] != 0. || d[1] != 0. {
            self.yaw = d[0].atan2(d[1]);
            self.wish_yaw = None;
        }
    }

    /// One tick of physics modes 0xe / 0xf. Held: slot 7 (FUN_14040fb60 /
    /// FUN_14040fb10) faces the centre and slot 8 (FUN_1404097a0 /
    /// FUN_1404097f0 -> FUN_14040f8e0) moves by a pull toward it of
    /// (distance - hold) x 0.1, kept within 20 either way, plus the
    /// direction turned a quarter about Y, flattened, times the spin; over
    /// the mode's two-frame step (x 2.0). Let go: mode 0xe takes the mode's
    /// slot 4 (FUN_140409b00 -> FUN_1403cbc30, mode 1) with a rise of
    /// `rand x 20` and changes to motion 4 over 8 frames; mode 0xf goes to
    /// mode 5 and motion 0 over 8. Entering any other mode leaves these.
    /// Returns whether the object was held this tick.
    pub(super) fn update_magnet(&mut self, clips: &dyn Clips, env: &dyn Env) -> bool {
        let Some(m) = self.magnet else {
            return false;
        };
        let other = self.jump.is_some()
            || self.steer.is_some()
            || self.fly.is_some()
            || self.hop.is_some()
            || self.blow.is_some()
            || self.fly_blow.is_some()
            || self.cycle.is_some()
            || self.limit_flight.is_some()
            || self.limit_hover.is_some();
        if other {
            self.magnet = None;
            return false;
        }
        if m.key.is_none() {
            self.magnet = None;
            self.velocity = [0.; 4];
            self.sampler.reset();
            if m.fly {
                self.steer = Some(Steer {
                    inertia: actor_physics::AIR_INERTIA,
                    hover: false,
                });
                self.motion_start(0, MAGNET_BLEND, clips);
            } else {
                self.start_jump([0.; 3], m.rise, 0.);
                self.jump_motions = JumpMotions::default();
                self.motion_change(4, MAGNET_BLEND, clips);
            }
            return true;
        }
        self.face_magnet();
        if self.sampler.due(0.) {
            let o = self.magnet_body(m.body);
            let d = [m.centre[0] - o[0], m.centre[1] - o[1], m.centre[2] - o[2]];
            let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            let n = if len > 0. {
                d.map(|c| c / len)
            } else {
                [0.; 3]
            };
            let pull = ((len - m.hold) * 0.1).clamp(-20., 20.);
            let mut v = n.map(|c| c * pull);
            let side = hlen([n[2], 0., -n[0]]);
            if side > 0. {
                v[0] += n[2] / side * m.spin;
                v[2] += -n[0] / side * m.spin;
            }
            self.velocity = [v[0], v[1], v[2], self.velocity[3]];
            self.sampler
                .store(v.map(|c| c * actor_physics::PHYSICS_STEP));
        }
        let d = self.sampler.displacement();
        self.apply_movement(d, env);
        true
    }
}

/// DAT_140623bac: the blend of the motion a released hold changes to.
const MAGNET_BLEND: f32 = 8.;
