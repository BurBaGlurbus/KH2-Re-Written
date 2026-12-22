//! Frame triggers of a battle enemy's own motion (FUN_14040dd70): type 8
//! plays a sound (id = p0 · 1000 + p1) and type 1 starts an element of the
//! enemy's own effect container by id, bound to the enemy. Each trigger
//! fires once when the motion's frame passes it; a new motion or a loop
//! rescans from the start. A script brain whose effects are drawn has its
//! engine start the type-1 effects instead (on the tracked path, where its
//! script's handles and the bone codes reach them).
use super::room_effects::EffectRequest;
use super::room_state::Game;
use super::{enemy_battle, enemy_gallery, motion_sound};

/// Fires the triggers of `actor`'s current motion reached since the last
/// scan.
pub fn scan(game: &mut Game, actor: &enemy_gallery::GalleryActor) {
    let Some(battle) = actor.battle.as_ref() else {
        return;
    };
    let frame = battle.frame;
    let serial = battle.serial;
    game.actor_state
        .actor_poses
        .insert(actor.id, (actor.position, actor.yaw));
    game.actor_state
        .actor_bones
        .insert(actor.id, battle.bones.clone());
    game.actor_state
        .actor_centres
        .insert(actor.id, battle.assets.centres);
    // FUN_1403baad0: an object with stop requests is stopped; its slot
    // sounds are muted while it is.
    if battle.brain.stopped() {
        game.sound_state.actor_stopped.insert(actor.id);
    } else {
        game.sound_state.actor_stopped.remove(&actor.id);
    }
    // What an effect started with it reads (FUN_1402c5f70, FUN_1402c58f0):
    // its motion, its hidden bit [I: a script's class hide is taken as
    // +0x124 bit 7], its stop, and its motion's range 0x27 (+0x18c bit 29).
    let (hidden, cut) = match &battle.brain {
        enemy_battle::Brain::Script(s) => (s.hidden(), s.motion_flags() & 0x2000_0000 != 0),
        _ => (false, false),
    };
    game.actor_held.insert(
        actor.id,
        super::bound_object::Held {
            motion: super::bound_object::MotionKey::Serial(serial),
            hidden,
            stopped: battle.brain.stopped(),
            cut,
        },
    );
    let owner = motion_sound::Owner::Actor(actor.id);
    let from = passed(game, actor.id, serial, frame);
    let object = battle.assets.object_id;
    // A script brain whose effects are drawn starts its own type-1 effects
    // on the tracked path (`Event::MotionEffect`), under the handle its
    // script's trigger 0x10 got.
    let engine_effects = battle.draws_script_effects();
    for records in battle.motion.triggers.iter().map(|t| &t.records.frames) {
        for f in records {
            let at = f.frame.max(0) as f32;
            if !(from.is_none_or(|prev| at > prev) && at <= frame) {
                continue;
            }
            match (f.trigger, f.parameters.as_slice()) {
                // Trigger 8 plays at the object's origin and moves with it
                // (FUN_1403c8280), unless the same id is still live in its
                // slots.
                (8, &[p0, p1, ..]) if p0 >= 0 && p1 >= 0 => {
                    let id = p0 as u32 * 1000 + p1 as u32;
                    game.play_slot_sound(id, "enemy_motion", owner, actor.position.to_array());
                }
                (1, &[id, ..]) if id >= 0 && !engine_effects => {
                    game.fx_state
                        .effect_queue
                        .push(EffectRequest::ActorElement {
                            object,
                            actor: actor.id,
                            id: id as u16,
                        });
                }
                _ => {}
            }
        }
    }
}

/// The frame `actor`'s motion was last scanned to, and now it is at `frame`
/// (None: the motion began, or began again, since). A new motion
/// (FUN_1403c8a40 -> FUN_1403c7300) fades the last one's slot sounds first.
fn passed(game: &mut Game, actor: u64, serial: u64, frame: f32) -> Option<f32> {
    let scanned = game.actor_state.actor_scan.get(&actor).copied();
    if scanned.is_some_and(|(s, _)| s != serial) {
        game.clear_slot_sounds(motion_sound::Owner::Actor(actor));
    }
    game.actor_state.actor_scan.insert(actor, (serial, frame));
    match scanned {
        Some((s, f)) if s == serial && f <= frame => Some(f),
        _ => None,
    }
}

/// Frames into a motion its first sounds still count, when it is first drawn.
const FIRST: f32 = 8.;

/// An enemy drawn for another player's game (`shared_enemies`) as an effect
/// started with it finds it (`held`), and the sounds of its motion, which it
/// is `frame` into. (Its effects come from the game that runs it,
/// `shared_cues`.) [rewrite design]
pub fn drawn(
    game: &mut Game,
    actor: &enemy_gallery::GalleryActor,
    held: super::bound_object::Held,
    centres: [bevy::math::Vec3; 2],
    frame: f32,
) {
    let id = actor.id;
    let state = &mut game.actor_state;
    state.actor_poses.insert(id, (actor.position, actor.yaw));
    state.actor_bones.insert(id, actor.drawn_bones());
    state.actor_centres.insert(id, centres);
    if held.stopped {
        game.sound_state.actor_stopped.insert(id);
    } else {
        game.sound_state.actor_stopped.remove(&id);
    }
    game.actor_held.insert(id, held);
    let super::bound_object::MotionKey::Serial(serial) = held.motion else {
        return;
    };
    let from = passed(game, id, serial, frame);
    let Some(motion) = actor.shown_motion() else {
        return;
    };
    let owner = motion_sound::Owner::Actor(id);
    // (One first seen in the middle of its motion does not make up for the
    // sounds it had.)
    let from = from.or((frame > FIRST).then_some(frame - FIRST));
    for f in motion.triggers.iter().flat_map(|t| &t.records.frames) {
        let at = f.frame.max(0) as f32;
        if from.is_none_or(|prev| at > prev)
            && at <= frame
            && let (8, &[p0, p1, ..]) = (f.trigger, f.parameters.as_slice())
            && p0 >= 0
            && p1 >= 0
        {
            let sound = p0 as u32 * 1000 + p1 as u32;
            game.play_slot_sound(sound, "enemy_motion", owner, actor.position.to_array());
        }
    }
}
