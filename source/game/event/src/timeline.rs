//! The event's commands indexed by frame.
use data::event_script::{CameraData, Command};

/// One `SeqPlayAnimation` (0x2C).
#[derive(Clone, Debug, PartialEq)]
pub struct Animation {
    pub start: i32,
    pub end: i32,
    pub motion_start: i32,
    pub loop_start: i32,
    pub loop_end: i32,
    pub blend: i32,
    pub name: String,
}

impl Animation {
    /// The motion's time, in event frames (30 a second), `elapsed` event
    /// frames after the record ran.
    ///
    /// Without a loop (`loop_end` -1) the motion free-runs from
    /// `motion_start`. With one, the record's slot (FUN_1402d2160) keeps its
    /// own time in ticks, two a frame, from `(motion_start - blend) * 2`;
    /// each tick FUN_1402d1c80 restarts the motion, with no blend, once that
    /// time reaches `loop_end * 2 + 1`, at
    /// `max(floor(time) - loop_end * 2, 2) + loop_start * 2`, and from then
    /// on the slot's time is the motion's.
    pub fn motion_frame(&self, elapsed: f32) -> f32 {
        let ticks = elapsed.max(0.) * 2.;
        let start = self.motion_start as f32 * 2.;
        if self.loop_end == -1 {
            return (start + ticks) / 2.;
        }
        let slot = (self.motion_start - self.blend) as f32 * 2.;
        let limit = self.loop_end as f32 * 2. + 1.;
        let first = (limit - slot).max(0.).ceil();
        if ticks < first {
            return (start + ticks) / 2.;
        }
        let restart = ((slot + first).floor() - self.loop_end as f32 * 2.).max(2.)
            + self.loop_start as f32 * 2.;
        let period = limit - restart;
        if period <= 0. {
            // Restarted every tick: it stands at the restart time.
            return restart / 2.;
        }
        (restart + (ticks - first) % period) / 2.
    }

    /// The lead-in's weight of this record's motion `elapsed` event frames
    /// after it ran: `blend * 2` ticks from the pose it replaced
    /// (FUN_1403c8730 -> FUN_1403c8a40), as the field's motion switch ramps
    /// ((ticks + 3) / blend, a blend of 2 ticks or less starting at once).
    /// None once the motion shows alone.
    pub fn blend_weight(&self, elapsed: f32) -> Option<f32> {
        let blend = self.blend as f32 * 2.;
        if blend <= 2. {
            return None;
        }
        let weight = ((elapsed.max(0.) * 2. + 3.) / blend).clamp(0., 1.);
        (weight < 1.).then_some(weight)
    }
}

/// One `SeqActorPosition` (0x02).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub frame: i32,
    pub position: [f32; 3],
    /// Degrees, as stored.
    pub rotation: [f32; 3],
    pub scale: f32,
}

#[derive(Clone, Debug, Default)]
pub struct ActorTrack {
    pub id: i16,
    pub object: u16,
    pub name: String,
    pub animations: Vec<Animation>,
    pub placements: Vec<Placement>,
    pub leaves: Vec<i32>,
    /// `SeqPart` (0x0D): frame and the part list.
    pub parts: Vec<(i32, Vec<i16>)>,
}

/// An actor's state at one event frame.
#[derive(Clone, Debug, PartialEq)]
pub struct ActorFrame<'a> {
    pub animation: &'a Animation,
    /// Frames since the animation started (event frames, fractional).
    pub elapsed: f32,
    pub placement: Option<Placement>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut {
    pub camera: i16,
    pub start: i32,
    pub end: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Subtitle {
    pub frame: i32,
    pub slot: i16,
    pub message: u16,
    pub hide: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fade {
    pub frame: i32,
    pub duration: i32,
    pub kind: i16,
}

/// `AttachEffect` type 1: `child` rides `parent`'s `bone` from `frame`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Attachment {
    pub frame: i32,
    pub parent: i16,
    pub child: i16,
    pub bone: i16,
}

#[derive(Clone, Debug, Default)]
pub struct Timeline {
    pub attachments: Vec<Attachment>,
    pub end_frame: i32,
    pub fade_in: i32,
    pub actors: Vec<ActorTrack>,
    pub cameras: Vec<CameraData>,
    pub cuts: Vec<Cut>,
    pub subtitles: Vec<Subtitle>,
    pub voices: Vec<(i32, String)>,
    pub fades: Vec<Fade>,
    /// (frame, flag) of `WideMask` (0x22).
    pub wide_masks: Vec<(i32, i16)>,
    /// `BgGrupe` (0x16): (frame, group bit, shown) in script order.
    pub bg_groups: Vec<(i32, u8, bool)>,
    /// `SetBgm` (frame, bank, bgm).
    pub set_bgm: Vec<(i32, i16, i16)>,
    /// `SeqPlayBgm` records.
    pub play_bgm: Vec<Command>,
    /// Everything else, kept for presentation layers (effects, sounds,
    /// blur, texture animation).
    pub other: Vec<Command>,
    /// Moves, paths, turns, fades and scale between placements.
    pub motion: crate::actor_motion::ActorMotion,
    /// Shakes, game speed, voice fades, rumble, balloons and the movie.
    pub screen: crate::screen_effects::ScreenEffects,
}

fn track(t: &mut Timeline, id: i16) -> &mut ActorTrack {
    let i = match t.actors.iter().position(|a| a.id == id) {
        Some(i) => i,
        None => {
            t.actors.push(ActorTrack {
                id,
                ..Default::default()
            });
            t.actors.len() - 1
        }
    };
    &mut t.actors[i]
}

/// The player objects FUN_1402d3590 follows (objentry 0x553 in one world,
/// 0x5d1 in another, else 0x23c; FUN_1402ceb10 / FUN_1402ceb00 pick).
pub const FOLLOWED_OBJECTS: [u16; 3] = [0x553, 0x5d1, 0x23c];

impl Timeline {
    /// SeqFollowPlayer (0x4A, FUN_1402d34f0): whether the camera follows
    /// the player object at `frame`. `stop` 0 starts the task
    /// (FUN_1402d3590, `DAT_140b64faa` = 1), anything else ends it.
    pub fn follows_player(&self, frame: f32) -> bool {
        self.other
            .iter()
            .filter_map(|c| match c {
                Command::FollowPlayer { frame: at, stop } if f32::from(*at) <= frame => Some(!stop),
                _ => None,
            })
            .next_back()
            .unwrap_or(false)
    }

    /// The actor whose object the camera follows: [I] the first of
    /// [`FOLLOWED_OBJECTS`] the event places (the exe picks by world).
    pub fn followed_actor(&self) -> Option<i16> {
        FOLLOWED_OBJECTS
            .iter()
            .find_map(|&o| self.actors.iter().find(|a| a.object == o).map(|a| a.id))
    }

    /// The background group mask at `frame`: `initial` with every `BgGrupe`
    /// at or before the frame applied in script order (bit `group` of the
    /// area's mask, FUN_140162a00 show / FUN_1401629b0 hide).
    pub fn bg_mask(&self, initial: u64, frame: f32) -> u64 {
        self.bg_groups
            .iter()
            .filter(|(at, ..)| *at as f32 <= frame)
            .fold(initial, |mask, &(_, group, show)| {
                let bit = 1u64.checked_shl(u32::from(group)).unwrap_or(0);
                if show { mask | bit } else { mask & !bit }
            })
    }

    pub fn new(commands: &[Command]) -> Self {
        let mut t = Timeline {
            motion: crate::actor_motion::ActorMotion::new(commands),
            screen: crate::screen_effects::ScreenEffects::new(commands),
            ..Timeline::default()
        };
        for c in commands {
            match c {
                Command::EndFrame { frame, .. } => t.end_frame = *frame as i32,
                Command::Start { fade_in, .. } => t.fade_in = *fade_in as i32,
                Command::Actor {
                    object,
                    actor,
                    name,
                } => {
                    let a = track(&mut t, *actor);
                    a.object = *object;
                    a.name = name.clone();
                }
                Command::CameraData(cam) => t.cameras.push(cam.clone()),
                Command::Camera {
                    camera, start, end, ..
                } => t.cuts.push(Cut {
                    camera: *camera,
                    start: *start as i32,
                    end: *end as i32,
                }),
                Command::Animation {
                    start,
                    end,
                    motion_start,
                    loop_start,
                    loop_end,
                    actor,
                    blend,
                    name,
                } => track(&mut t, *actor).animations.push(Animation {
                    start: *start as i32,
                    end: *end as i32,
                    motion_start: *motion_start as i32,
                    loop_start: *loop_start as i32,
                    loop_end: *loop_end as i32,
                    blend: *blend as i32,
                    name: name.clone(),
                }),
                Command::ActorPosition {
                    position,
                    rotation,
                    scale,
                    actor,
                    frame,
                    ..
                } => track(&mut t, *actor).placements.push(Placement {
                    frame: *frame as i32,
                    position: *position,
                    rotation: *rotation,
                    scale: *scale,
                }),
                Command::ActorLeave { frame, actor } => {
                    track(&mut t, *actor).leaves.push(*frame as i32)
                }
                Command::Part {
                    start,
                    actor,
                    parts,
                    ..
                } => track(&mut t, *actor)
                    .parts
                    .push((*start as i32, parts.clone())),
                Command::Subtitle {
                    frame,
                    slot,
                    message,
                    hide,
                } => t.subtitles.push(Subtitle {
                    frame: *frame as i32,
                    slot: *slot,
                    message: *message,
                    hide: *hide != 0,
                }),
                Command::BgGroup { frame, group, show } => {
                    t.bg_groups.push((*frame as i32, *group, *show))
                }
                Command::Voices(v) => t
                    .voices
                    .extend(v.iter().map(|v| (v.frame as i32, v.name.clone()))),
                Command::Fade {
                    frame,
                    duration,
                    kind,
                } => t.fades.push(Fade {
                    frame: *frame as i32,
                    duration: *duration as i32,
                    kind: *kind,
                }),
                Command::AttachEffect {
                    start,
                    attach,
                    actor,
                    bone,
                    kind: 1,
                    ..
                } => t.attachments.push(Attachment {
                    frame: *start as i32,
                    parent: *attach,
                    child: *actor,
                    bone: *bone,
                }),
                Command::WideMask { frame, flag } => t.wide_masks.push((*frame as i32, *flag)),
                Command::SetBgm { frame, bank, bgm } => {
                    t.set_bgm.push((*frame as i32, *bank, *bgm))
                }
                Command::PlayBgm { .. } => t.play_bgm.push(c.clone()),
                _ => t.other.push(c.clone()),
            }
        }
        for a in &mut t.actors {
            a.animations.sort_by_key(|x| x.start);
            a.placements.sort_by_key(|x| x.frame);
            a.leaves.sort_unstable();
        }
        t.cuts.sort_by_key(|c| c.start);
        t.attachments.sort_by_key(|a| a.frame);
        t
    }

    pub fn camera(&self, id: i16) -> Option<&CameraData> {
        self.cameras.iter().find(|c| c.id == id)
    }

    /// The cut showing at `frame`: the last one started at or before it.
    pub fn cut_at(&self, frame: f32) -> Option<Cut> {
        self.cuts
            .iter()
            .rev()
            .find(|c| c.start as f32 <= frame)
            .copied()
    }

    /// The actor's animation and placement at `frame`; `None` while it is
    /// not shown (before its first animation, or after a leave that follows
    /// its latest animation start).
    pub fn actor_at(&self, id: i16, frame: f32) -> Option<ActorFrame<'_>> {
        let a = self.actors.iter().find(|a| a.id == id)?;
        let animation = a
            .animations
            .iter()
            .rev()
            .find(|x| x.start as f32 <= frame)?;
        // A leave, or a cache clear (0x40, FUN_1402d8de0), after the latest
        // animation start takes the actor off until the next one.
        if a.leaves
            .iter()
            .any(|&l| l > animation.start && l as f32 <= frame)
            || self.motion.cleared(animation.start, frame)
        {
            return None;
        }
        let placement = a
            .placements
            .iter()
            .rev()
            .find(|p| p.frame as f32 <= frame)
            .copied();
        Some(ActorFrame {
            animation,
            elapsed: frame - animation.start as f32,
            placement,
        })
    }

    /// The animation `current` replaced on actor `id`: the one playing just
    /// before `current` started, none when the actor was away then.
    pub fn animation_before(&self, id: i16, current: &Animation) -> Option<&Animation> {
        self.actor_at(id, current.start as f32 - 0.01)
            .map(|f| f.animation)
            .filter(|a| !std::ptr::eq(*a, current))
    }

    /// The message showing in each subtitle slot at `frame`.
    pub fn subtitles_at(&self, frame: f32) -> Vec<(i16, u16)> {
        let mut slots: Vec<(i16, Option<u16>)> = Vec::new();
        for s in self.subtitles.iter().filter(|s| s.frame as f32 <= frame) {
            let value = (!s.hide).then_some(s.message);
            match slots.iter_mut().find(|(k, _)| *k == s.slot) {
                Some(e) => e.1 = value,
                None => slots.push((s.slot, value)),
            }
        }
        slots
            .into_iter()
            .filter_map(|(k, v)| v.map(|v| (k, v)))
            .collect()
    }
}
