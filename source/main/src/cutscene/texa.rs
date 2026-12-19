//! `SeqTextureAnim` (0x19): the model texture patches of the TEXA chunks
//! (private screen-spec 5). A command `no` sets, on every texture node
//! whose id map holds it, the idle animation; a node plays its idle
//! animation from the command's frame, one tick = half an event frame.
//! Nodes no command reaches play the model's default animation.
//!
//! A motion's range trigger 0x17 (FUN_14040d810 -> FUN_1403cd890 ->
//! FUN_1401a8a20 -> FUN_1401c0580) asks each tick it covers for animation
//! `no` on every node whose id map holds it: the node plays that one in
//! place of its idle animation, and goes back to the idle one the first
//! tick nothing asks (FUN_1401c0310). An animation that becomes current
//! starts from its first record (FUN_1401c0750); one that already is
//! current plays on.
use bevy::prelude::*;
use data::event_script::Command;
use data::model_texture_play::Shown;
use std::collections::HashMap;

/// Ticks per event frame (the exe runs events at dt 2).
const TICKS_PER_FRAME: f32 = 2.;

struct PatchState {
    /// Index into the model texture set's `play` list.
    play: usize,
    image: Handle<Image>,
    texture_width: u32,
    shown: Option<Shown>,
    /// The texture's own pixels under the patch, taken before anything is
    /// painted (a record without an image shows them).
    own: Option<Vec<u8>>,
    /// The animation playing and the event frame it became current at.
    current: Option<(usize, f32)>,
    /// The texture's multiple of the original (the remaster's page) and the
    /// node's strip in the set at that multiple; 1 and none on the original.
    scale: u32,
    strip: Option<usize>,
    /// What the node's random durations are drawn from.
    seed: u64,
}

#[derive(Resource)]
pub struct Texa {
    /// Per actor index: its patches.
    actors: Vec<Vec<PatchState>>,
    /// Per actor id: `(frame, number, flag)` in script order.
    commands: HashMap<i16, Vec<(i32, i16, u8)>>,
}

impl Texa {
    /// `shared` maps (actor index, environment ordinal) to the model
    /// texture's shared image handle.
    pub fn new(
        actors: &[super::ActorRuntime],
        shared: &HashMap<(usize, usize), (Handle<Image>, u32)>,
        script: &[Command],
    ) -> Self {
        let mut commands: HashMap<i16, Vec<(i32, i16, u8)>> = HashMap::new();
        for c in script {
            if let Command::TextureAnimation {
                frame,
                actor,
                number,
                flag,
                ..
            } = c
            {
                commands
                    .entry(*actor)
                    .or_default()
                    .push((*frame as i32, *number, *flag));
            }
        }
        for list in commands.values_mut() {
            list.sort_by_key(|c| c.0);
        }
        let actors = actors
            .iter()
            .enumerate()
            .map(|(ai, actor)| {
                let Some(set) = &actor.model.textures else {
                    return Vec::new();
                };
                set.play
                    .iter()
                    .enumerate()
                    .filter_map(|(play, p)| {
                        let (image, texture_width) = shared.get(&(ai, p.patch.environment))?;
                        use crate::test_room::face_animation::remaster_page;
                        let (scale, strip) = match remaster_page(set, p.patch.environment) {
                            Some((k, _)) => (k, p.strip.map(|(_, i)| i)),
                            None => (1, None),
                        };
                        Some(PatchState {
                            scale,
                            strip,
                            seed: (ai as u64) << 32 | play as u64,
                            play,
                            image: image.clone(),
                            texture_width: *texture_width,
                            shown: None,
                            own: None,
                            current: None,
                        })
                    })
                    .collect()
            })
            .collect();
        Texa { actors, commands }
    }
}

/// Repaints every patch whose image changed at this event frame.
pub fn animate(
    mut event: ResMut<super::Event>,
    mut texa: ResMut<Texa>,
    mut images: ResMut<Assets<Image>>,
) {
    let frame = event.frame;
    let Texa { actors, commands } = &mut *texa;
    let mut log = Vec::new();
    // The textures' own pixels under every patch, before the first paint.
    for (ai, patches) in actors.iter_mut().enumerate() {
        let Some(set) = &event.actors[ai].model.textures else {
            continue;
        };
        for state in patches.iter_mut().filter(|s| s.own.is_none()) {
            if let Some(data) = images.get(&state.image).and_then(|i| i.data.as_ref()) {
                state.own = Some(set.play[state.play].patch.copy_texture_at(
                    data,
                    state.texture_width,
                    state.scale,
                ));
            }
        }
    }
    for (ai, patches) in actors.iter_mut().enumerate() {
        let actor = &event.actors[ai];
        let Some(set) = &actor.model.textures else {
            continue;
        };
        let list = commands.get(&actor.id).map(Vec::as_slice).unwrap_or(&[]);
        // The numbers the actor's motion asks for at its time now (range
        // trigger 0x17; the trigger frames are motion ticks).
        let asked: Vec<u16> = event
            .timeline
            .actor_at(actor.id, frame)
            .and_then(|state| {
                let ranges = actor.texture_ranges.get(&state.animation.name)?;
                let motion = actor.motions.get(&state.animation.name)?;
                let now = super::motion_sample(motion, state.animation.motion_frame(state.elapsed));
                Some(
                    ranges
                        .iter()
                        .filter(|r| f32::from(r.0) <= now && now <= f32::from(r.1))
                        .map(|r| r.2)
                        .collect(),
                )
            })
            .unwrap_or_default();
        for state in patches {
            let play = &set.play[state.play];
            let patch = &play.patch;
            let mut idle = patch.default_animation;
            for &(_, number, flag) in list.iter().filter(|c| c.0 as f32 <= frame) {
                if flag == 1 {
                    if let Some(a) = u16::try_from(number)
                        .ok()
                        .and_then(|n| patch.animation_for(n))
                    {
                        idle = Some(a);
                    }
                } else {
                    idle = patch.default_animation;
                }
            }
            // The last range that names one of this node's animations
            // (FUN_1401a8a20 walks them in order; each sets the current).
            let over = asked.iter().rev().find_map(|&n| patch.animation_for(n));
            let Some(animation) = over.or(idle) else {
                continue;
            };
            let started = match state.current {
                Some((a, at)) if a == animation => at,
                _ => {
                    state.current = Some((animation, frame));
                    frame
                }
            };
            let ticks = (frame - started) * TICKS_PER_FRAME;
            // Each start of an animation draws its own durations.
            let seed = state.seed ^ (animation as u64) << 16 ^ u64::from(started.to_bits()) << 40;
            let Some(shown) = patch.shown_at_seeded(animation, ticks, seed) else {
                continue;
            };
            if state.shown == Some(shown) {
                continue;
            }
            state.shown = Some(shown);
            let image = match shown {
                Shown::Image(i) => Some(i),
                Shown::Texture => None,
            };
            log.push(
                serde_json::json!({"event":"texture_anim","frame":frame,"actor":actor.id,
                "environment":patch.environment,"animation":animation,"image":image,
                "asked":over.is_some()}),
            );
            if let Some(mut target) = images.get_mut(&state.image)
                && let Some(data) = target.data.as_mut()
            {
                match (shown, &state.own, state.strip) {
                    (Shown::Image(i), _, Some(strip)) => {
                        let strip = &set.images[strip].levels[0];
                        patch.paint_strip(
                            data,
                            state.texture_width,
                            i,
                            &strip.pixels_rgba,
                            (strip.width, strip.height),
                            state.scale,
                        )
                    }
                    (Shown::Image(i), _, None) => {
                        patch.paint(data, state.texture_width, i, &play.clut_rgba)
                    }
                    (Shown::Texture, Some(own), _) => {
                        patch.restore_at(data, state.texture_width, own, state.scale)
                    }
                    (Shown::Texture, None, _) => {}
                }
            }
        }
    }
    event.log.extend(log);
}
