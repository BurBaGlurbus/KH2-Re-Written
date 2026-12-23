//! Being hit and other outside events: hurt and recoil motions, reaction
//! commands run on the player, items, Drive starts, death and revival, guard
//! and wall recoils, and recovery from a blow.

use crate::*;

impl Player {
    /// Sora's side of a reaction command he carries out on another object
    /// (FUN_1403a8b10's default branch, before FUN_1403b5fa0 sends the
    /// target its trigger 11): the combo counters go back to one
    /// (FUN_1403d7c60 writes +0xd74 = 0x101), then the record's +0x25:
    /// - 1: FUN_1403b4da0(obj, 0) when the physics mode is not mode 0 (the
    ///   mode object's id, +8, of the table at 0x140750d30): the ground
    ///   mode, whose enter and the air mode's exit change no motion. A blow
    ///   or a flight ends; in the air he keeps falling from where he is
    ///   with no speed [I: mode 0's own update finding no floor].
    /// - 2: the velocity (+0x20..+0x2f) zeroed, then the mode's vt+0x18 with
    ///   a zero vector (FUN_140409ad0 → FUN_1403cbb00, then mode 1): a
    ///   take-off with no height and no speed, so in the air a fall from
    ///   where he is; on the ground he stands [I: the zero take-off lands at
    ///   once].
    ///
    /// Both clear the knock-slide (+0xd24..+0xd33); 0 leaves it.
    pub fn reaction_executed(&mut self, action: u8) {
        self.combo = ptya::Combo { step: 1, finish: 1 };
        if !matches!(action, 1 | 2) {
            return;
        }
        self.flight = None;
        self.knock = None;
        if action == 2 {
            self.pending_jump = None;
        }
        if action == 2 || self.in_air() {
            self.air_velocity = [0.; 2];
        }
        if self.in_air() {
            self.arc = actor_physics::Arc::fall(self.position[1], 0.);
            self.sampler.reset();
            self.vertical_speed = 0.;
        }
    }

    /// A script's `method_obj_jump` on him (FUN_1403cbb00): the apex above where
    /// he stands and a speed along the heading, under the motion he plays. With
    /// JUMP started on him by the same script it is his own jump, which waits
    /// for JUMP's take-off but can't be cut (the hung platform F_WI360).
    pub fn script_jump(&mut self, direction: [f32; 3], height: f32, speed: f32) {
        let len = direction[0].hypot(direction[2]);
        let dir = if len > 0. {
            [direction[0] / len, direction[2] / len]
        } else {
            [0.; 2]
        };
        if let Some(blend) = self.script_leap.take() {
            self.pending_jump = Some((height, dir.map(|d| d * speed)));
            self.jump_cut = JumpCut::default();
            self.vertical_speed = 0.;
            self.quick_run = None;
            self.scripted_air = false;
            self.cast = None;
            self.action = Action::Jump;
            self.frame = 0;
            self.lifted = false;
            self.blend = blend;
            self.begin_blend();
            self.arm();
            return;
        }
        self.arc = actor_physics::Arc::launch(self.position[1], height);
        self.sampler.reset();
        self.air_velocity = [dir[0] * speed, dir[1] * speed];
        self.scripted_air = true;
    }

    /// `obj_set_movement` (1:111) on him during a script's jump: the
    /// flight's horizontal velocity takes the request's heading and speed.
    /// Returns false when no script's jump carries him.
    pub fn steer_script_jump(&mut self, direction: [f32; 3], speed: f32) -> bool {
        if !self.scripted_air {
            return false;
        }
        let len = direction[0].hypot(direction[2]);
        self.air_velocity = if len > 0. {
            [direction[0] / len * speed, direction[2] / len * speed]
        } else {
            [0.; 2]
        };
        true
    }

    /// `obj_sysjump` (1:128): leave the ground into a fall that starts at
    /// `vertical_up` (Y up), from where he is, with no horizontal speed.
    pub fn script_fall(&mut self, vertical_up: f32) {
        self.arc = actor_physics::Arc::fall(self.position[1], vertical_up);
        self.sampler.reset();
        self.air_velocity = [0.; 2];
        self.scripted_air = true;
    }

    /// BDX trap 1,4 (FUN_1403b65c0) with the facing reversed: turn round.
    pub fn turn_round(&mut self) {
        self.yaw = wrap_angle(self.yaw + std::f32::consts::PI);
    }

    /// BDX trap 1,111 with speed 0 and trap 1,146 (FUN_1403d4960): the
    /// move request cleared and a knock-slide backwards.
    pub fn recoil_back(&mut self, strength: f32) {
        self.air_velocity = [0.; 2];
        let back = [-self.yaw.sin(), -self.yaw.cos()];
        self.recoil(back, strength);
    }

    /// Starts a grounded damage reaction with a knock-slide away along
    /// `direction` (XZ) at `strength` × 0.1 per tick, ×0.9 per tick until
    /// below 1 (FUN_1403d4960 / FUN_1403d4570). Airborne actions only take
    /// the slide.
    pub fn hurt(
        &mut self,
        index: usize,
        direction: [f32; 2],
        strength: f32,
        clips: &Clips,
    ) -> Option<Action> {
        self.knock = actor_physics::Knock::new([direction[0], 0., direction[1]], strength, 0.);
        // A hit (vt+0xc0) removes the Aerial Dodge and ends a dash.
        self.dodge_ready = false;
        self.quick_run = None;
        self.lion = None;
        if self.in_air() || index >= clips.hurt.len() {
            return None;
        }
        self.pending_jump = None;
        self.cast = None;
        self.action = Action::Hurt(index);
        self.frame = 0;
        self.blend = 0.;
        Some(self.action)
    }

    /// A knock-slide without a reaction motion (`obj_hitback`, FUN_1403d4960):
    /// away along `direction` (XZ) at `strength` x 0.1 per tick.
    pub fn recoil(&mut self, direction: [f32; 2], strength: f32) {
        self.knock = actor_physics::Knock::new([direction[0], 0., direction[1]], strength, 0.);
    }

    /// FUN_1403d2fe0 for Sora: the reaction class picks a knock-slide only
    /// (1), a flinch (2), a flinch with a slide on the ground or an air
    /// flinch with a hop in the air (3), or a blow (4). Returns the new
    /// action when a motion started. Facing: a ground flinch keeps it; the
    /// air flinch and the blow turn to the attacker when hit from the front.
    pub fn react(
        &mut self,
        hit: &Hit,
        sstm: &actor_physics::Sstm,
        clips: &Clips,
    ) -> Option<Action> {
        if self.dead() {
            return None;
        }
        let class = combat::reaction_class(hit.reaction);
        let original = combat::reaction_class(hit.original);
        let dir = hit.direction;
        let back = {
            let (s, c) = self.yaw.sin_cos();
            s * dir[0] + c * dir[1] >= 0.
        };
        let facing = |back: bool| {
            let d = if back { dir } else { [-dir[0], -dir[1]] };
            d[0].atan2(d[1])
        };
        let slide = |kb: f32| actor_physics::Knock::new([dir[0], 0., dir[1]], kb, 0.);
        let strength = sstm.knock_strength(hit.knockback[0], original, hit.reaction);
        match class {
            1 => {
                self.knock = slide(strength);
                None
            }
            2 | 3 if !self.in_air() => {
                // FUN_1403d43b0: FRONT/BACK by the facing, HIGH/LOW by the
                // sphere; the partner motion when one is missing.
                let mut i = if back { 2 } else { 0 } + (!hit.high) as usize;
                if i >= clips.hurt.len() {
                    i ^= 1;
                }
                if i >= clips.hurt.len() {
                    return None;
                }
                self.knock = if class == 3 { slide(strength) } else { None };
                self.begin_reaction(Action::Hurt(i));
                Some(self.action)
            }
            2 | 3 => {
                // FUN_1403d3840 + FUN_1403d4800: the air flinch and a hop
                // (class 2 in the air takes the same motion here: the
                // ground flinch is not a mode-1 motion).
                let mut i = hurt::AIR[back as usize];
                if i >= clips.hurt.len() {
                    i = hurt::AIR[!back as usize];
                }
                if i >= clips.hurt.len() {
                    return None;
                }
                self.yaw = facing(back);
                self.knock = None;
                self.flight = None;
                self.launch_arc(AIR_HIT_HOP);
                self.jump_cut = JumpCut::default();
                let v = strength * sstm.hit_back_to_jump;
                self.air_velocity = [dir[0] * v, dir[1] * v];
                self.sampler.reset();
                self.vertical_speed = 0.;
                self.begin_reaction(Action::Hurt(i));
                Some(self.action)
            }
            4 => {
                // The blow: KB1 up and KB2 along the hit, or SSTM BlowUp /
                // BlowSpeed (FUN_1403d2fe0 case 4, FUN_140409d30 → mode 4).
                let (up, side) =
                    if original == 4 && (hit.knockback[0] != 0 || hit.knockback[1] != 0) {
                        (hit.knockback[0] as f32, hit.knockback[1] as f32)
                    } else {
                        (sstm.blow_up, sstm.blow_speed)
                    };
                let i = hurt::BLOW[back as usize];
                if i >= clips.hurt.len() {
                    return None;
                }
                self.yaw = facing(back);
                self.knock = None;
                let v = [dir[0] * side, up, dir[1] * side];
                self.jump_cut = JumpCut::default();
                self.flight = Some(Flight {
                    blow: actor_physics::Blow::new(v, sstm),
                    sstm: *sstm,
                    time: 0.,
                });
                self.sampler.reset();
                self.vertical_speed = 0.;
                self.air_velocity = [0.; 2];
                self.begin_reaction(Action::Hurt(i));
                Some(self.action)
            }
            _ => None,
        }
    }

    /// The common start of a reaction motion: blend 0, commands dropped.
    pub(crate) fn begin_reaction(&mut self, action: Action) {
        self.pending_jump = None;
        self.cast = None;
        self.action = action;
        self.frame = 0;
        self.lifted = false;
        self.blend = 0.;
        self.arm();
    }

    /// The item command (FUN_1403d6fc0 execute 3): motion 9 with a 8-tick
    /// blend, no combo counting. Needs an active ANB range 0–2 or the
    /// unlocked tail of a reaction, the ground (FUN_1403b6cf0) and a living
    /// Sora; the use itself fires at the motion's frame trigger 6.
    pub fn use_item(&mut self, clips: &Clips) -> Option<Action> {
        if self.dead() || self.in_air() || clips.item.is_none() || !self.command_ready(clips) {
            return None;
        }
        self.begin_reaction(Action::Item);
        self.blend = actor_physics::MOTION_BLEND;
        self.begin_blend();
        Some(self.action)
    }

    /// The Drive command (FUN_14040ce60 for a form): physics mode 0, motion
    /// 0x34 with no blend, the velocity (obj+0x20..+0x2f) cleared. Any
    /// cast, knock-slide, blow or pending jump ends.
    pub fn start_drive(&mut self) -> Action {
        self.pending_jump = None;
        self.cast = None;
        self.knock = None;
        self.flight = None;
        self.air_velocity = [0.; 2];
        self.sampler = actor_physics::Sampler::default();
        self.jump_cut = JumpCut::default();
        self.vertical_speed = 0.;
        self.connected = false;
        self.combo = ptya::Combo::default();
        self.action = Action::Drive;
        self.frame = 0;
        self.blend = 0.;
        self.arm();
        self.action
    }

    /// Whether the drive-start motion has played to its end
    /// (FUN_1403c7e70 on motion 0x34).
    pub fn drive_done(&self, clips: &Clips) -> bool {
        self.action != Action::Drive || self.frame >= self.clip(clips).end
    }

    /// The new player object's first frame (FUN_140405630): on the ground
    /// a form plays its drive-in motion (0x35); in the air, and after a
    /// revert, it falls (motion 4) or idles (motion 0).
    pub fn arrive(&mut self, form: u8, airborne: bool, clips: &Clips) -> Action {
        self.combo = ptya::Combo::default();
        self.frame = 0;
        self.blend = 0.;
        if airborne {
            self.arc = actor_physics::Arc::fall(self.position[1], 0.);
            self.air_velocity = [0.; 2];
            self.sampler = actor_physics::Sampler::default();
            self.action = Action::Fall;
        } else if form != 0 && clips.drive_in.is_some() {
            self.action = Action::DriveIn;
        } else {
            self.action = Action::Idle;
        }
        self.arm();
        self.action
    }

    /// Whether the item-use trigger fired since the last call.
    pub fn take_item(&mut self) -> bool {
        std::mem::take(&mut self.item_fired)
    }

    /// Whether the DEAD motion is playing (obj+0x9b8 bit 2).
    pub fn dead(&self) -> bool {
        self.action == Action::Hurt(hurt::DEAD)
            || (self.cycle_tuning.is_some() && self.cycle.crashed)
    }

    /// Sora's death (FUN_140404d60 → FUN_140405a00): the DEAD motion with
    /// no horizontal motion; in the air the body keeps falling (mode 0x29).
    pub fn die(&mut self, clips: &Clips) -> Option<Action> {
        if self.dead() || clips.hurt.len() <= hurt::DEAD {
            return None;
        }
        let air = self.in_air();
        self.knock = None;
        self.flight = None;
        self.air_velocity = [0.; 2];
        self.sampler = actor_physics::Sampler::default();
        if air {
            self.arc = actor_physics::Arc::fall(self.position[1], self.vertical_speed);
            self.jump_cut = JumpCut::default();
        }
        self.begin_reaction(Action::Hurt(hurt::DEAD));
        self.dead_air = air;
        Some(self.action)
    }

    /// Back on his feet after the DEAD motion (FUN_1403c3c30 plays 0x37,
    /// which this set does not hold): idle.
    pub fn revive(&mut self) {
        if !self.dead() {
            return;
        }
        self.dead_air = false;
        self.action = Action::Idle;
        self.frame = 0;
        self.blend = 0.;
        self.combo = ptya::Combo::default();
    }

    /// FUN_1403ba9a0, which FUN_1403ba070 also runs for a record with flag
    /// bit 1: an air physics mode (the mode object's +0xc bit 0) or a "no
    /// gravity" range (obj+0x18c & 0x1000020). [I] Range 24 (bit 6) is in the
    /// same list here; [U] the third test, obj+0x120 bit 23, is not kept.
    pub fn no_control(&self, clips: &Clips) -> bool {
        self.in_air() || Clip::within(&self.clip(clips).no_gravity, self.frame)
    }

    /// An obj_motion_capture (FUN_1403c6cc0) took Sora over: the captor's
    /// motion `motion` (a scripted clip of his kit) starts with this blend
    /// and replaces what was queued.
    pub fn capture_motion(&mut self, motion: u16, blend: f32, clips: &Clips) -> bool {
        self.queued.clear();
        if motion == 3 && clips.scripted_clip(motion).is_none() {
            self.script_leap = Some(blend);
            return true;
        }
        let grounded = std::mem::take(&mut self.on_ground_mode);
        let started = self.start_motion_id(motion, blend, clips);
        if started && grounded {
            self.scripted_air = false;
        }
        started
    }

    /// An ANB range 27 is active (obj+0x18c bit 22): no damage.
    pub fn range_invulnerable(&self, clips: &Clips) -> bool {
        self.invulnerable > 0. || Clip::within(&self.clip(clips).invulnerable, self.frame)
    }

    /// FUN_1403d6d50, a blow's recovery: Jump with Aerial Recovery plays
    /// motion 40 and hops; Square starts Retaliating Slash (PTYA
    /// 0x28), setting the counters to 1/1 first. Both wait for the blow to
    /// have run `RECOVERY_AFTER` ticks.
    pub(crate) fn recover(
        &mut self,
        input: &Input,
        clips: &Clips,
        stick: [f32; 2],
        step: &mut Step,
    ) {
        let Some(flight) = self.flight else {
            return;
        };
        if flight.time < RECOVERY_AFTER {
            return;
        }
        if input.jump
            && self.abilities.has(abilities::bit::AERIAL_RECOVERY)
            && clips.hurt.len() > hurt::RECOVERY
        {
            let h = stick[0].hypot(stick[1]);
            let (dir, speed) = if h > 0. {
                self.yaw = stick[0].atan2(stick[1]);
                ([stick[0] / h, stick[1] / h], RECOVERY_SPEED)
            } else {
                ([0.; 2], 0.)
            };
            self.flight = None;
            self.launch_arc(RECOVERY_HEIGHT);
            self.jump_cut = JumpCut::default();
            self.air_velocity = [dir[0] * speed, dir[1] * speed];
            self.sampler.reset();
            self.vertical_speed = 0.;
            self.begin_reaction(Action::Hurt(hurt::RECOVERY));
            step.started = Some(self.action);
            return;
        }
        // Square (request bit 3), not Attack, starts it.
        if input.guard {
            self.combo = ptya::Combo { step: 1, finish: 1 };
            let state = ptya::State {
                abilities: &self.abilities,
                blocked: &self.blocked_records,
                sequences: &self.sequences,
                history: &self.combo_records,
                airborne: true,
                mp_charging: self.mp_charging,
                combo_window: false,
                finisher_window: false,
                actionable: true,
            };
            if let Some(i) = ptya::find(&clips.records, RETALIATING_SLASH)
                && ptya::allowed(&clips.records[i], &state, self.combo)
                && let Some(attack) = clips.attacks.get(i)
            {
                self.flight = None;
                self.connected = false;
                self.begin_reaction(Action::AirAttack(i));
                step.started = Some(self.action);
                self.face_target(&attack.clip, input);
                self.lift(attack, input);
            }
        }
    }

    /// Mode 4 for one tick (FUN_140422780 every second frame).
    pub(crate) fn blow_flight(&mut self, p: &Params) -> [f32; 3] {
        let Some(flight) = self.flight.as_mut() else {
            return [0.; 3];
        };
        flight.time += 1.;
        if self.sampler.due(0.) {
            let dt = actor_physics::PHYSICS_STEP;
            let sstm = flight.sstm;
            let d = flight.blow.step(&sstm, p.fall_max, dt);
            self.sampler.store(d);
        }
        let d = self.sampler.displacement();
        self.vertical_speed = d[1];
        d
    }

    /// Mode 0x29 for one tick: no horizontal motion, the curve's fall.
    pub(crate) fn dead_fall(&mut self, p: &Params) -> [f32; 3] {
        if self.sampler.due(0.) {
            let dt = actor_physics::PHYSICS_STEP;
            let dy = self.arc.step(self.position[1], p.fall_max, false, dt);
            self.sampler.store([0., dy, 0.]);
        }
        let d = self.sampler.displacement();
        self.vertical_speed = d[1];
        d
    }

    /// Guard success (FUN_1403d61d0, grounded): face the attacker, play the
    /// recoil and knock-slide away at 200 × 0.1 per tick (×0.9 per tick,
    /// stopping below 1). `away` is the XZ unit vector from the attacker.
    pub fn guard_recoil(&mut self, away: [f32; 2], clips: &Clips) -> Option<Action> {
        if self.in_air() || clips.guard_recoil.is_none() {
            return None;
        }
        self.cast = None;
        self.yaw = (-away[0]).atan2(-away[1]);
        self.knock = actor_physics::Knock::new([away[0], 0., away[1]], GUARD_KNOCK, 0.);
        self.action = Action::GuardRecoil;
        self.frame = 0;
        self.blend = 0.;
        self.arm();
        Some(self.action)
    }

    /// A Keyblade swing that met the map (the owner callback FUN_1403d63e0
    /// of FUN_1403d1960): the swing counts as a connected hit without
    /// advancing the combo (obj+0x120 bit 25 set, the step byte lowered),
    /// then FUN_1403d4650 with its defaults: on the ground motion 0x29, a
    /// knock-slide backward of 50 and the idle next; in the air motion
    /// 0x2b, the fall next and the aerial hit's hop (FUN_1403d4800: height
    /// 50, speed 50 × HitBackToJump backward). Returns the new action when
    /// a motion started.
    pub fn wall_recoil(&mut self, sstm: &actor_physics::Sstm, clips: &Clips) -> Option<Action> {
        if self.dead() {
            return None;
        }
        self.connected = true;
        self.combo.step = self.combo.step.saturating_sub(1);
        self.bounce_back(sstm, clips)
    }

    /// The guard's bounce (FUN_1403d61d0's last branch → FUN_1403d4650 with
    /// its defaults): the same recoil, with the combo left alone.
    pub fn guard_bounce(&mut self, sstm: &actor_physics::Sstm, clips: &Clips) -> Option<Action> {
        if self.dead() {
            return None;
        }
        self.bounce_back(sstm, clips)
    }

    /// FUN_1403d4650 (motion -1, strength -1): on the ground motion 0x29 and a
    /// slide of 50 backward, in the air motion 0x2b and the hop.
    pub(crate) fn bounce_back(
        &mut self,
        sstm: &actor_physics::Sstm,
        clips: &Clips,
    ) -> Option<Action> {
        let back = [-self.yaw.sin(), -self.yaw.cos()];
        if self.in_air() {
            if !self.play_motion(WALL_RECOIL_AIR, 0., clips) {
                return None;
            }
            self.queue_motion(4, 0.);
            self.knock = None;
            self.flight = None;
            self.launch_arc(AIR_HIT_HOP);
            self.jump_cut = JumpCut::default();
            let v = WALL_RECOIL_STRENGTH * sstm.hit_back_to_jump;
            self.air_velocity = [back[0] * v, back[1] * v];
            self.sampler.reset();
            self.vertical_speed = 0.;
        } else {
            clips.wall_recoil.as_ref()?;
            self.begin_reaction(Action::WallRecoil);
            self.recoil(back, WALL_RECOIL_STRENGTH);
        }
        Some(self.action)
    }

    /// Motion range 26 (FUN_14040d810 case 0x1a: +0x18c bit 21 with its
    /// value in +0x638): the state a chained reaction command needs.
    pub fn reaction_state(&self, clips: &Clips) -> Option<u16> {
        let frame = self.motion_frame(clips);
        self.clip(clips)
            .windows
            .iter()
            .find(|w| w.2 == 26 && (w.0..=w.1).contains(&frame))
            .map(|w| w.3 as u16)
    }
}
