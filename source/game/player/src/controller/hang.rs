//! The ledge hang as the controller runs it (the rules are in ledge_hang.rs).

use crate::*;

impl Player {
    /// Camera mode 6 holds: hanging, not yet climbing (ACTION_HANG's enter
    /// FUN_14040efa0 starts it; the climb and the action's leave end it).
    pub fn hang_camera(&self) -> bool {
        self.hang.is_some_and(|h| !h.climbing)
    }

    /// [Tour aid] At a place in a plain fall from rest, facing `yaw`.
    pub fn tour_drop(&mut self, position: Vec3, yaw: f32) {
        self.place(position, yaw);
        self.drop_off([0.; 2], &mut Step::default());
    }

    /// FUN_1403cb680's first branch: in the jump mode (the jump and fall
    /// actions, after take-off) with an ANB range 0-2 active, once the arc
    /// is past its rise by 6 (a plain fall by 15), FUN_14040ea20 looks for
    /// a ledge; on one the feet and facing snap to it and action 2 starts
    /// with motion 7 (FUN_1403b4da0 -> FUN_14040efa0, blend 0). The
    /// player-type test (obj+0x6c8 bit 2) holds for the controller; a set
    /// without motion 7 does not hang [I].
    pub(crate) fn try_hang(
        &mut self,
        p: &Params,
        clips: &Clips,
        world: &impl World,
        step: &mut Step,
    ) -> bool {
        if !matches!(self.action, Action::Jump | Action::HighJump | Action::Fall)
            || self.pending_jump.is_some()
            || !self.actionable(clips)
            || !ledge_hang::arc_allows(&self.arc)
            || clips.scripted_clip(ledge_hang::HANG_MOTION).is_none()
        {
            return false;
        }
        let Some(w) = world.ledges() else {
            return false;
        };
        let feet = [self.position[0], -self.position[1], -self.position[2]];
        let facing = [self.yaw.sin(), 0., -self.yaw.cos()];
        let Some(g) = ledge_hang::find(feet, facing, &p.hang, w) else {
            return false;
        };
        self.position = [g.feet[0], -g.feet[1], -g.feet[2]];
        // FUN_1403b6420: the yaw from the new facing (engine atan2(x, z)).
        self.yaw = g.facing[0].atan2(-g.facing[2]);
        self.hang = Some(Hang {
            polygon: g.polygon,
            climbing: false,
            last: [0.; 3],
        });
        self.arc = actor_physics::Arc::default();
        self.air_velocity = [0.; 2];
        self.sampler.reset();
        self.vertical_speed = 0.;
        self.jump_cut = JumpCut::default();
        self.queued.clear();
        self.start(Action::Scripted(ledge_hang::HANG_MOTION), step);
        self.scripted_air = true;
        true
    }

    /// One tick of `YS::ACTION_HANG`: FUN_14040ee70 (and FUN_1403d6fc0's
    /// Jump branch) while hanging; during the climb, motion 8's root motion
    /// through the solver (FUN_1403b89a0 runs in every mode [I: the mode's
    /// velocity slots are empty]) and, at its end, FUN_14040edf0's fall.
    /// Square and Attack go through `hang_command` first (T638).
    pub(crate) fn tick_hang(
        &mut self,
        input: &Input,
        p: &Params,
        clips: &Clips,
        world: &impl World,
    ) -> Step {
        let mut step = Step::default();
        self.advance_frame();
        let Some(mut h) = self.hang else {
            return step;
        };
        if !h.climbing {
            // FUN_1403d6fc0 runs before the hang's update: a Jump press
            // lets go (the action's slot +0x48), and the dispatch goes on
            // with Square and the command in the jump action.
            if self.actionable(clips) && input.jump {
                self.end_hang([0.; 2], ledge_hang::LET_GO_BLEND, &mut step);
                self.hang_command(input, p, clips, world, &mut step);
                return step;
            }
            if self.hang_command(input, p, clips, world, &mut step) {
                return step;
            }
            let live = world.ledges().is_none_or(|w| w.polygon_live(h.polygon));
            match ledge_hang::hold(self.actionable(clips), input.stick_up, input.jump, live) {
                ledge_hang::Hold::Hang => {}
                ledge_hang::Hold::Climb => {
                    // FUN_1403c86a0(motion 8), FUN_1403c8310(FALL, 0, 0,
                    // FUN_14040edf0).
                    self.start(Action::Scripted(ledge_hang::CLIMB_MOTION), &mut step);
                    h.climbing = true;
                }
                ledge_hang::Hold::LetGo => {
                    // FUN_14040ef40: FUN_1403cbb00 with a zero vector, then
                    // FALL blended over 16.
                    self.end_hang([0.; 2], ledge_hang::LET_GO_BLEND, &mut step);
                    return step;
                }
            }
            self.hang = Some(h);
            return step;
        }
        let Some((_, clip, root)) = clips.scripted_clip(ledge_hang::CLIMB_MOTION) else {
            self.end_hang([0.; 2], 0., &mut step);
            return step;
        };
        let at = |f: u32| root.get(clip.held_frame(f) as usize).copied();
        let mut disp = [0f32; 3];
        if let (Some(now), Some(before)) = (at(self.frame), at(self.prior_frame)) {
            let (s, c) = self.yaw.sin_cos();
            let (dx, dz) = (now[0] - before[0], now[2] - before[2]);
            disp = [dx * c + dz * s, now[1] - before[1], -dx * s + dz * c];
        }
        let end = clip.end;
        let body = Body {
            radius: 0.,
            height: 0.,
            step: 0.,
        };
        let start = self.position;
        let moved = world.collide(start, disp, true, &body);
        self.position = moved.position;
        h.last = [
            moved.position[0] - start[0],
            moved.position[1] - start[1],
            moved.position[2] - start[2],
        ];
        self.vertical_speed = h.last[1];
        self.hang = Some(h);
        if self.frame >= end {
            // FUN_1403c6740 starts the queued FALL and calls FUN_14040edf0
            // (engine space in, scene out).
            let v = ledge_hang::climb_exit_velocity([h.last[0], -h.last[1], -h.last[2]]);
            self.end_hang([v[0], -v[1]], 0., &mut step);
        }
        step
    }

    /// The hang's end into the jump mode (the action's slot +0x18,
    /// FUN_140409ad0: FUN_1403cbb00 with height 0, a fall from here, and
    /// the take-off velocity `velocity`), playing FALL with `blend`.
    pub(crate) fn end_hang(&mut self, velocity: [f32; 2], blend: f32, step: &mut Step) {
        self.hang = None;
        self.launch_arc(0.);
        self.air_velocity = velocity;
        self.sampler.reset();
        self.vertical_speed = 0.;
        self.pending_jump = None;
        self.jump_cut = JumpCut::default();
        self.queued.clear();
        self.start(Action::Fall, step);
        self.blend = blend;
        self.begin_blend();
    }
}
