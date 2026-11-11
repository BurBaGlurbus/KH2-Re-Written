//! Frame triggers of a battle enemy's own motion (FUN_14040dd70): type 8
//! plays a sound (id = p0 · 1000 + p1) and type 1 starts an element of the
//! enemy's own effect container by id, bound to the enemy. Each trigger
//! fires once when the motion's frame passes it; a new motion or a loop
//! rescans from the start.
use super::*;

/// Fires the triggers of `actor`'s current motion reached since the last
/// scan.
pub fn scan(game: &mut Game, actor: &enemy_gallery::GalleryActor) {
    let Some(battle) = actor.battle.as_ref() else {
        return;
    };
    let frame = battle.frame;
    let serial = battle.serial;
    game.actor_poses
        .insert(actor.id, (actor.position, actor.yaw));
    game.actor_bones.insert(actor.id, battle.bones.clone());
    game.actor_centres.insert(actor.id, battle.assets.centres);
    let from = match game.actor_scan.get(&actor.id) {
        Some(&(s, f)) if s == serial && f <= frame => Some(f),
        _ => None,
    };
    game.actor_scan.insert(actor.id, (serial, frame));
    let object = battle.assets.object_id;
    for records in battle.motion.triggers.iter().map(|t| &t.records.frames) {
        for f in records {
            let at = f.frame.max(0) as f32;
            if !(from.is_none_or(|prev| at > prev) && at <= frame) {
                continue;
            }
            match (f.trigger, f.parameters.as_slice()) {
                // Trigger 8 plays at the object's origin (FUN_1403c8280),
                // unless the same id is still live in its slots.
                (8, &[p0, p1, ..]) if p0 >= 0 && p1 >= 0 => {
                    let id = p0 as u32 * 1000 + p1 as u32;
                    if game.motion_sounds.entry(actor.id).or_default().admit(id) {
                        game.sound_at
                            .push((id, "enemy_motion", actor.position.to_array()));
                    }
                }
                (1, &[id, ..]) if id >= 0 => {
                    game.effect_queue.push(EffectRequest::ActorElement {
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
