//! Commands: attacks and their PTYA steps, Square's command, the command
//! windows and lockouts, spell casts and their release, guarding, and
//! facing the target.

use crate::*;

impl Player {
    /// BDX trap 6,67 (FUN_14053ef20 → FUN_1403d78d0): PTYA record `id` of
    /// the set at once, with its hop toward the target.
    pub fn ptya_attack(&mut self, id: u8, input: &Input, clips: &Clips) -> bool {
        let Some(i) = ptya::find(&clips.records, id) else {
            return false;
        };
        if clips.attacks.len() <= i {
            return false;
        }
        let mut step = Step::default();
        let combo = self.combo;
        self.execute(i, combo, input, clips, &mut step);
        true
    }

    /// [rewrite design] Attack record `i` of the set (the number
    /// `Action::Attack` carries) at once, as [`Self::ptya_attack`] starts
    /// one by its id: a code mod's `player_attack` (host API 1.16).
    pub fn attack_record(&mut self, i: usize, input: &Input, clips: &Clips) -> bool {
        if clips.attacks.len() <= i || clips.records.len() <= i {
            return false;
        }
        let mut step = Step::default();
        let combo = self.combo;
        self.execute(i, combo, input, clips, &mut step);
        true
    }

    /// An ANB range 0, 1 or 2 covers the motion frame (obj+0x18c & 0x1c),
    /// the test FUN_1403bfb30 makes of the camera's followed object.
    pub fn in_command_range(&self, clips: &Clips) -> bool {
        self.actionable(clips)
    }

    /// Motion range 25 (FUN_14040d810 case 0x19: +0x18c bit 20 with the
    /// command in +0x638): the partner's reaction command (only M_EX770's
    /// capture 253 holds one, command 28).
    pub fn partner_command(&self, clips: &Clips) -> Option<u16> {
        let frame = self.motion_frame(clips);
        self.clip(clips)
            .windows
            .iter()
            .find(|w| w.2 == 25 && (w.0..=w.1).contains(&frame))
            .map(|w| w.3 as u16)
    }

    /// Whether range 46 covers the current motion frame.
    pub fn first_person_blocked(&self, clips: &Clips) -> bool {
        Clip::within(&self.clip(clips).no_first_person, self.motion_frame(clips))
    }

    /// FUN_1403ba070's main path: a range 0 to 2 is active and the command
    /// lockout (frame trigger 16) has run out.
    pub(crate) fn command_window(&self, clips: &Clips) -> bool {
        self.command_lock <= 0. && self.actionable(clips)
    }

    /// FUN_1403b4980 then the frame trigger: the lockout counts down while a
    /// range 0 to 2 holds and is cleared when none does; trigger 16 at this
    /// frame sets it anew. [I] The order within the frame is not traced.
    pub fn command_lockout(&mut self, clips: &Clips) {
        if self.command_lock > 0. {
            self.command_lock = if self.actionable(clips) {
                self.command_lock - 1.
            } else {
                0.
            };
        }
        let frame = self.motion_frame(clips);
        let clip = self.clip(clips);
        if let Some(&(_, ticks)) = clip.command_lockout.iter().find(|&&(f, _)| f == frame) {
            self.command_lock = ticks;
        }
    }

    /// The attack command (FUN_1403d6fc0 type 1 → FUN_1403d6ca0, then
    /// FUN_1403a8690 → FUN_1403d78d0). The press counts toward the combo
    /// only inside an "allow combo" (11) or finisher (50) range after an
    /// attack that connected (obj+0x120 bit 25) or with Combo Master;
    /// otherwise it needs an active range 0–2 and starts a new combo. The
    /// record comes from the PTYA chooser, or Counterguard (0x27) out of the
    /// guard recoil. Returns false when nothing starts. Requests last one
    /// frame (FUN_1403b2340 clears them), so there is no input buffer.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_attack(
        &mut self,
        input: &Input,
        p: &Params,
        clips: &Clips,
        actionable: bool,
        moving: bool,
        direction: [f32; 2],
        step: &mut Step,
    ) -> bool {
        if clips.records.is_empty() {
            return false;
        }
        let clip = self.clip(clips);
        let frame = self.motion_frame(clips);
        let state = ptya::State {
            abilities: &self.abilities,
            blocked: &self.blocked_records,
            sequences: &self.sequences,
            history: &self.combo_records,
            airborne: self.in_air(),
            mp_charging: self.mp_charging,
            combo_window: Clip::within(&clip.combo_windows, frame),
            finisher_window: Clip::within(&clip.finisher_windows, frame),
            actionable,
        };
        let chain =
            self.shoot || self.connected || self.abilities.has(abilities::bit::COMBO_MASTER);
        let mut combo = self.combo;
        if !ptya::advance(&mut combo, &state, chain) {
            return false;
        }
        let current = self.motion_id(clips);
        let counter = if current == 42 {
            ptya::find(&clips.records, 0x27)
                .filter(|&i| ptya::allowed(&clips.records[i], &state, combo))
        } else {
            None
        };
        // [test-room carry-over] The stick sets the facing an attack is
        // chosen and swung along, except out of a range 41, where the
        // stick may not turn the player (FUN_1403d65f0).
        let facing_yaw = if moving && !self.stick_held(clips) {
            direction[0].atan2(direction[1])
        } else {
            self.yaw
        };
        let nearby: Vec<ptya::Target> = input.nearby.iter().flatten().copied().collect();
        let scene = ptya::Scene {
            origin: self.position,
            facing: [facing_yaw.sin(), facing_yaw.cos()],
            target: input.target_shape,
            others: &nearby,
            jump_height: self.jump_height(p).0,
            current_motion: current,
        };
        let Some(i) = counter
            .or_else(|| ptya::select(&clips.records, &state, combo, &scene, input.probe_blocked))
        else {
            return false;
        };
        self.yaw = facing_yaw;
        self.execute(i, combo, input, clips, step);
        true
    }

    /// FUN_1403d78d0: starts PTYA record `i` with the counters `combo`.
    pub(crate) fn execute(
        &mut self,
        i: usize,
        combo: ptya::Combo,
        input: &Input,
        clips: &Clips,
        step: &mut Step,
    ) {
        let airborne = self.in_air();
        self.combo = combo;
        self.connected = false;
        // FUN_1403a89a0: an executed command uses up the Aerial Dodge.
        self.dodge_ready = false;
        self.glide = None;
        let record = clips.records[i];
        // FUN_1403d78d0: a hop from the ground starts a fresh count.
        if record.jump > 0. && !airborne {
            self.combo = ptya::Combo { step: 1, finish: 1 };
        }
        // [rewrite design] The records of the combo under way, which
        // created attacks' sequences ask about.
        if self.combo.step <= 1 {
            self.combo_records.clear();
        }
        if self.combo_records.len() < 100 {
            self.combo_records.push(record.id);
        }
        self.arm();
        self.pending_jump = None;
        let action = if airborne || record.leaves_ground() {
            Action::AirAttack(i)
        } else {
            Action::Attack(i)
        };
        self.start(action, step);
        self.face_target(&clips.attacks[i].clip, input);
        self.lift(&clips.attacks[i], input);
    }

    /// The Square combo abilities (FUN_1403a81f0 → FUN_1403a9950, tried in
    /// this order): each needs its record allowed (ability, ground/air,
    /// combo limit), refuses a non-finisher once a finisher may play
    /// (FUN_1403d7780 at offset 0), and needs the "allow combo" (11) or
    /// finisher (50) range plus a counted press (FUN_1403d6ca0).
    pub(crate) fn try_square(&mut self, input: &Input, clips: &Clips, step: &mut Step) -> bool {
        if clips.records.is_empty() || clips.attacks.len() < clips.records.len() {
            return false;
        }
        let clip = self.clip(clips);
        let frame = self.motion_frame(clips);
        let state = ptya::State {
            abilities: &self.abilities,
            blocked: &self.blocked_records,
            sequences: &self.sequences,
            history: &self.combo_records,
            airborne: self.in_air(),
            mp_charging: self.mp_charging,
            combo_window: Clip::within(&clip.combo_windows, frame),
            finisher_window: Clip::within(&clip.finisher_windows, frame),
            actionable: self.command_window(clips),
        };
        // FUN_1403a9950 passes only the connected flag; Combo Master
        // applies to the main attack command, not these Square abilities.
        let chain = self.connected;
        for id in SQUARE_ABILITIES {
            let Some(i) = ptya::find(&clips.records, id) else {
                continue;
            };
            let record = &clips.records[i];
            if !ptya::allowed(record, &state, self.combo) {
                continue;
            }
            if record.flags & ptya::flag::FINISHER == 0
                && ptya::finisher_allowed(&state, self.combo, 0)
            {
                continue;
            }
            if !(state.combo_window || state.finisher_window) {
                continue;
            }
            let mut combo = self.combo;
            if !ptya::advance(&mut combo, &state, chain) {
                continue;
            }
            self.execute(i, combo, input, clips, step);
            return true;
        }
        false
    }

    /// Whether commands are taken now: an ANB range 0–2, or the unlocked
    /// tail of a reaction (FUN_1401b15f0).
    /// Whether a command could run now (FUN_1403ba070's motion gate: an
    /// active ANB range 0–2, or a reaction's unlocked tail).
    pub fn can_command(&self, clips: &Clips) -> bool {
        !self.dead() && self.action != Action::Drive && self.command_ready(clips)
    }

    pub(crate) fn command_ready(&self, clips: &Clips) -> bool {
        match self.action {
            Action::Hurt(_)
            | Action::Guard
            | Action::GuardRecoil
            | Action::WallRecoil
            | Action::Item
            | Action::DriveIn => {
                let clip = self.clip(clips);
                self.frame >= clip.blend_to_idle.unwrap_or(clip.end)
            }
            _ => self.command_window(clips),
        }
    }

    /// The spell command (FUN_1403d6fc0 Execute 2 → FUN_1403d6ca0 →
    /// FUN_1403a9dd0 → FUN_1403c5170): counts a combo hit, picks the
    /// ground / finisher / air motion and row, and starts the cast. MP is
    /// spent at the release tick. Returns the new action, or None when the
    /// command is refused or the cast motion is not loaded.
    pub fn cast(
        &mut self,
        rec: &magic::Record,
        cost: u8,
        form: u8,
        target_is_self: bool,
        clips: &Clips,
    ) -> Option<(Action, magic::Start)> {
        // (His fallen motion's end would count as ready.)
        if self.dead() {
            return None;
        }
        let ready = self.command_ready(clips);
        let clip = self.clip(clips);
        let frame = self.motion_frame(clips);
        let state = ptya::State {
            abilities: &self.abilities,
            blocked: &self.blocked_records,
            sequences: &self.sequences,
            history: &self.combo_records,
            airborne: self.in_air(),
            mp_charging: self.mp_charging,
            combo_window: Clip::within(&clip.combo_windows, frame),
            finisher_window: Clip::within(&clip.finisher_windows, frame),
            actionable: ready,
        };
        // Casting needs the command to be accepted (FUN_1403ba070) and an
        // MP state the menu allows; the colour check is the caller's.
        let mut combo = self.combo;
        // FUN_1403d6fc0 command type 2 counts a spell with chain=1,
        // independently of contact and Combo Master.
        if !ptya::advance(&mut combo, &state, true) {
            return None;
        }
        // FUN_1403a9dd0: the Lion form never finishes; otherwise
        // FUN_1403d7780(obj, 0) after the count.
        let finisher = form != 7 && ptya::finisher_allowed(&state, combo, 0);
        let airborne = self.in_air();
        let start = magic::start(rec, finisher, airborne, form, target_is_self);
        let motion = start.motion as u16;
        let i = clips.spells.iter().position(|c| c.motion == motion)?;
        self.combo = combo;
        self.connected = false;
        self.arm();
        self.pending_jump = None;
        // FUN_1403a9dd0 sets obj+0x124 bit 18: the dash jump's forward speed
        // stops (FUN_140424330); on the ground the cast ends the dash.
        if let Some(l) = self.lion.as_mut() {
            l.cut = true;
        }
        let action = if airborne {
            // The air cast hop (physics vt+0x20 with SSTM +0x48 = 40).
            self.launch_arc(magic::AIR_HOP);
            self.jump_cut = JumpCut::default();
            self.air_velocity = [0.; 2];
            self.sampler.reset();
            self.vertical_speed = 0.;
            Action::AirCast(i)
        } else {
            Action::Cast(i)
        };
        self.action = action;
        self.frame = 0;
        self.lifted = false;
        self.blend = start.blend;
        self.cast = Some(CastState {
            start,
            magic_type: rec.magic_type,
            level: rec.level,
            cost,
            form,
            volleys: 0,
            last_frame: None,
        });
        // A release at tick 0 (Reflect) fires with the start.
        self.release_if_due_at(clips, i, 0);
        Some((action, start))
    }

    /// FUN_1403c6150 at a frame-trigger-17 tick: spends MP (FUN_1403d7e90)
    /// and reports the spell as released.
    pub(crate) fn release_if_due(&mut self, clips: &Clips, i: usize) {
        let frame = self.frame;
        self.release_if_due_at(clips, i, frame);
    }

    pub(crate) fn release_if_due_at(&mut self, clips: &Clips, i: usize, frame: u32) {
        let spell = &clips.spells[i];
        let Some(c) = self.cast.as_mut() else { return };
        if c.last_frame == Some(frame)
            || !spell
                .clip
                .release
                .iter()
                .any(|&(f, m)| f == frame && m.is_none_or(|m| m == spell.motion))
        {
            return;
        }
        c.last_frame = Some(frame);
        // 0xff is "all MP": it always takes MP below 0 and starts a charge.
        // The cost is taken once: FUN_1403d7e90 clears it (obj+0xd58 = 0).
        let cost = std::mem::take(&mut c.cost);
        if c.volleys == 0 {
            self.mp.change(-(cost as i32), magic::CHARGE_LENGTH);
        }
        self.mp_charging = self.mp.charging();
        self.released = Some(Released {
            magic_type: c.magic_type,
            level: c.level,
            row: c.start.row,
            finisher: c.start.finisher,
            airborne: c.start.airborne,
            form: c.form,
            volley: c.volleys,
        });
        c.volleys += 1;
    }

    /// What gates a command now: the combo window, the finisher window,
    /// whether the motion takes commands, and the combo counters.
    pub fn command_gate(&self, clips: &Clips) -> (bool, bool, bool, ptya::Combo) {
        let clip = self.clip(clips);
        let frame = self.motion_frame(clips);
        (
            Clip::within(&clip.combo_windows, frame),
            Clip::within(&clip.finisher_windows, frame),
            self.command_ready(clips),
            self.combo,
        )
    }

    /// Whether a cast is running (from the command to the end of its motion).
    pub fn casting(&self) -> bool {
        self.cast.is_some()
    }

    /// A Sora shown from another game's states (no tick of his own here):
    /// his cast releases at the frames he is shown at, `from` up to the
    /// frame he stands at now, and ends once he shows another motion; his
    /// item use fires at its frame trigger as his tick fires it.
    /// [rewrite design: the original has one Sora]
    pub fn follow_shown(&mut self, clips: &Clips, from: u32) {
        let from = from.max(self.frame.saturating_sub(30));
        match self.action {
            Action::Cast(i) | Action::AirCast(i) if self.cast.is_some() => {
                for frame in from..=self.frame {
                    self.release_if_due_at(clips, i, frame);
                }
            }
            _ => self.cast = None,
        }
        if self.action == Action::Item
            && let Some(at) = clips.item.as_ref().and_then(|c| c.item_use)
            && (from..=self.frame).contains(&at)
        {
            self.item_fired = true;
        }
    }

    /// The spell released since the last call.
    pub fn take_released(&mut self) -> Option<Released> {
        self.released.take()
    }

    /// FUN_1403a9c70: the guard command plays PTYA record 0x0b when
    /// FUN_140402750 allows it (the record's own ability, here Sora's Guard
    /// bit 1 and none for Antiform; ground or air; the combo limit) and its
    /// motion is loaded. Returns what the command starts.
    /// [Room model] A kit with no attack table at all (a test kit) guards by
    /// Sora's rule: the Guard bit and the guard motion.
    pub(crate) fn guard_record(&self, clips: &Clips) -> Option<GuardCommand> {
        if clips.records.is_empty() {
            return (self.abilities.has(abilities::bit::GUARD) && clips.guard.is_some())
                .then_some(GuardCommand::Guard);
        }
        let i = ptya::find(&clips.records, GUARD_RECORD)?;
        let command = if clips.guard.is_some() {
            GuardCommand::Guard
        } else if clips.attacks.len() >= clips.records.len() {
            GuardCommand::Record(i)
        } else {
            return None;
        };
        let clip = self.clip(clips);
        let frame = self.motion_frame(clips);
        let state = ptya::State {
            abilities: &self.abilities,
            blocked: &self.blocked_records,
            sequences: &self.sequences,
            history: &self.combo_records,
            airborne: self.in_air(),
            mp_charging: self.mp_charging,
            combo_window: Clip::within(&clip.combo_windows, frame),
            finisher_window: Clip::within(&clip.finisher_windows, frame),
            actionable: self.command_window(clips),
        };
        ptya::allowed(&clips.records[i], &state, self.combo).then_some(command)
    }

    /// FUN_1403a9c70 → FUN_1403d78d0 with the target: record 0x0b starts
    /// like any PTYA attack and drops the stick's request (obj+0x10 / +0x18
    /// = 0; the room's attacks ignore the stick outside range 41). [Room model] Sora's Guard keeps its own
    /// action (the Keyblade motion's guard volumes, the recoil); a kit with
    /// no guard model (Antiform: no weapon motion set, so no guard volumes)
    /// plays the record as an attack, which gives Anti Glide its root
    /// motion, its turn to the target and its hit volumes.
    pub(crate) fn start_guard_record(
        &mut self,
        command: GuardCommand,
        input: &Input,
        clips: &Clips,
        step: &mut Step,
    ) {
        match command {
            GuardCommand::Guard => self.start_guard(input, step),
            GuardCommand::Record(i) => {
                let combo = self.combo;
                self.execute(i, combo, input, clips, step);
            }
        }
    }

    pub(crate) fn start_guard(&mut self, input: &Input, step: &mut Step) {
        if let Some(t) = input.target
            && t[0].hypot(t[1]) > 1e-4
        {
            self.yaw = t[0].atan2(t[1]);
        }
        self.arm();
        self.start(Action::Guard, step);
    }

    /// Attack facing toward the target: ANB range 28 turns by up to its
    /// parameter in degrees per tick (FUN_14040d810 → FUN_1403d4b10 →
    /// FUN_1403d3a90, `DAT_1405b15b4` = π/180) and frame trigger 21 by up to
    /// its parameter at that tick, both only beyond 50 units horizontally
    /// (`DAT_1405b532c`).
    pub(crate) fn face_target(&mut self, clip: &Clip, input: &Input) {
        let Some(t) = input.target else { return };
        if t[0].hypot(t[1]) <= 50. {
            return;
        }
        let frame = self.frame;
        let ranges = clip
            .turn_to_target
            .iter()
            .filter(|&&(a, b, _)| (a..=b).contains(&frame))
            .map(|&(_, _, deg)| deg);
        let ticks = clip
            .face_target
            .iter()
            .filter(|&&(f, _)| f == frame)
            .map(|&(_, deg)| deg);
        let limit = ranges.chain(ticks).fold(0f32, f32::max);
        // FUN_1403b9f70: up to twice the parameter a tick (DAT_1405b18ec).
        if limit > 0. {
            self.turn_toward(t, limit * 2. * std::f32::consts::PI / 180.);
        }
    }
}
