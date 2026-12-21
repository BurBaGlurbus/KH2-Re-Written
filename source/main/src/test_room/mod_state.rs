//! [Rewrite] The field's side of what host API 1.13 gave code mods: the
//! lock-on's target, Sora's numbers and equipment, a talk or event holding
//! the field, the size of a text, and the mods' changes to the room's
//! enemies, their system effects and the pads' motors. `mod_hooks` builds
//! the snapshot from these and hands the asks over.
//! [rewrite design: the original has no mods]

use super::enemy_gallery::EnemyGallery;
use super::enemy_target::{TargetId, Targeting};
use super::mod_hooks::{MOD_SPAWN_SERIAL, ModHooks, OWN_SHADOW};
use super::room_effects::EffectRequest;
use super::room_state::Game;
use crate::launcher::paint::{Face, load_font};
use bevy::prelude::*;
use code_mods::frame::{self as f, event};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// What the last tick saw, for the events a change makes.
#[derive(Default)]
pub struct Seen {
    scene: i32,
    form: Option<i32>,
    level: Option<i32>,
    lock: Option<f::LockTarget>,
    known: bool,
}

/// A talk window is up (1), an event holds the field (2).
pub fn scene(game: &Game) -> i32 {
    game.talking as i32 | (super::current_event::is_current(game) as i32) << 1
}

/// The lock-on's target as the mods name it: an enemy by its id, another
/// player's Sora by its slot.
pub fn lock_target(targeting: Option<&Targeting>, game: &Game) -> Option<f::LockTarget> {
    let (id, kind) = match targeting?.holder.target? {
        TargetId::Gallery(id, _) => (id as u32, 0),
        TargetId::Legacy(_) => (OWN_SHADOW, 0),
        TargetId::Rival(slot) => (u32::from(slot), 1),
    };
    Some(f::LockTarget {
        id,
        held: game.target_state.target_locked,
        kind,
    })
}

/// Sora's numbers as the camp menu's Status shows them.
pub fn stats(game: &Game) -> f::Stats {
    let v = &game.sora.vitals;
    f::Stats {
        level: v.level as i32,
        exp: game.enemy.as_ref().map_or(-1, |rt| rt.exp_total as i32),
        strength: v.attacker.strength,
        magic: v.attacker.magic,
        defense: v.target.defense,
        ap: i32::from(game.sora_record.gear.ap),
        max_hp: v.target.max_hp,
        max_mp: game.sora.player.mp.max,
        form: game
            .drive
            .as_ref()
            .filter(|d| d.active)
            .map_or(0, |d| i32::from(d.form)),
    }
}

/// Spell, Drive form and summon levels for the `save` group (host API
/// 1.14).
pub fn levels(game: &Game, save: &mut f::SaveView) {
    use super::status_forms::{SUMMON_EXP, SUMMON_LEVEL};
    save.magic = game.magic.as_ref().map(|m| m.levels);
    save.forms = game.drive.as_ref().map(|d| {
        std::array::from_fn(|i| {
            let r = &d.forms.records[i];
            (r.level, r.exp, d.forms.owned[i + 1])
        })
    });
    let image = &game.save.base;
    save.summon = Some((
        image.u8_at(SUMMON_LEVEL).max(1),
        image.u32_at(SUMMON_EXP) as i32,
    ));
}

/// The room's people, chests and prizes for the `world` group (host API
/// 1.14). `names` keeps the people's model names between ticks.
pub fn room(game: &Game, area: &super::room_area::AreaRes, names: &mut Vec<Arc<str>>) -> f::Room {
    use crate::chests::ChestState;
    let kinds = &area.source.kinds;
    let same =
        names.len() == kinds.len() && names.iter().zip(kinds.iter()).all(|(a, k)| **a == *k.name);
    if !same {
        *names = kinds.iter().map(|k| Arc::from(k.name.as_str())).collect();
    }
    let current = &area.current;
    let npcs = current
        .npcs
        .iter()
        .map(|n| {
            let talks =
                n.alive && !n.hidden && n.talk != 0 && current.scripts.contains_key(&n.talk);
            f::Npc {
                object: n.object,
                talk: n.talk,
                flags: if n.alive { f::npc_flag::HERE } else { 0 }
                    | if talks { f::npc_flag::TALKS } else { 0 }
                    | if n.hidden { f::npc_flag::HIDDEN } else { 0 },
                position: n.position.to_array(),
                yaw: n.yaw,
                name: names.get(n.kind).cloned().unwrap_or_else(|| Arc::from("")),
            }
        })
        .collect();
    let chests = current
        .chests
        .iter()
        .map(|c| f::RoomChest {
            object: c.object,
            item: c.item.unwrap_or(0),
            state: match c.state {
                ChestState::Unread | ChestState::Closed => 0,
                ChestState::Opening(_) => 1,
                ChestState::Opened => 2,
            },
            position: c.position.to_array(),
            yaw: c.yaw,
            bit: c.bit,
        })
        .collect();
    let mut prizes = Vec::new();
    if let Some(rt) = game.enemy.as_ref() {
        // (An orb flying into its collector is taken already.)
        prizes.extend(
            rt.orbs
                .iter()
                .filter(|o| o.flight.is_none())
                .map(|o| f::Prize {
                    kind: o.kind,
                    item: 0,
                    position: o.position,
                }),
        );
        prizes.extend(rt.drops.iter().map(|d| f::Prize {
            kind: f::prize::ITEM,
            item: d.item,
            position: d.position,
        }));
    }
    f::Room {
        npcs,
        chests,
        prizes,
    }
}

/// What Sora wears (weapon, armor, accessories, battle items), made again
/// only when it changed.
pub fn equipment(kept: &mut Arc<[Vec<u16>; 4]>, game: &Game) -> Arc<[Vec<u16>; 4]> {
    let e = &game.sora_record.equipment;
    let same = kept[0].as_slice() == [e.weapon]
        && kept[1] == e.armor
        && kept[2] == e.accessories
        && kept[3] == e.items;
    if !same {
        *kept = Arc::new([
            vec![e.weapon],
            e.armor.clone(),
            e.accessories.clone(),
            e.items.clone(),
        ]);
    }
    kept.clone()
}

/// The events a change since the last tick makes: a talk or event began or
/// ended, the Drive form, the level, the lock-on's target.
pub fn changes(
    seen: &mut Seen,
    scene: i32,
    stats: &f::Stats,
    lock: Option<f::LockTarget>,
    events: &mut Vec<f::Event>,
) {
    let mut push = |kind, a, b, c| {
        events.push(f::Event {
            kind,
            a,
            b,
            c,
            ..Default::default()
        })
    };
    if seen.known {
        if (scene != 0) != (seen.scene != 0) {
            let which = if scene != 0 { scene } else { seen.scene };
            push(event::SCENE, (scene != 0) as i32, which, 0);
        }
        if let Some(before) = seen.form.filter(|b| *b != stats.form) {
            push(event::DRIVE_FORM, stats.form, before, 0);
        }
        if let Some(before) = seen.level.filter(|b| *b < stats.level) {
            push(event::LEVEL_UP, stats.level, before, 0);
        }
        if lock != seen.lock {
            match lock {
                Some(t) => push(
                    event::LOCK_ON,
                    t.id as i32,
                    t.held as i32,
                    i32::from(t.kind),
                ),
                None => push(event::LOCK_ON, -1, 0, 0),
            }
        }
    }
    *seen = Seen {
        scene,
        form: Some(stats.form),
        level: Some(stats.level),
        lock,
        known: true,
    };
}

/// An enemy's motion, act and state flags for `enemy_state`.
pub fn enemy_state(brain: &super::enemy_battle::Brain, serial: u16) -> (i32, i32, i32, u32) {
    (
        brain.motion() as i32,
        brain.act_index().map_or(-1, |a| a as i32),
        brain.elapsed() as i32,
        (if brain.targetable() {
            f::enemy_flag::TARGETABLE
        } else {
            0
        }) | (if serial & 0xf000 == MOD_SPAWN_SERIAL {
            f::enemy_flag::BROUGHT
        } else {
            0
        }),
    )
}

fn face_of(face: u8) -> Face {
    match face {
        1 => Face::Heading,
        2 => Face::Plain,
        3 => Face::Bold,
        4 => Face::Mono,
        _ => Face::Body,
    }
}

/// `hud_text_size`: a text's width, its line's height and the ascent, in
/// canvas units, from the fonts `hud_text` draws with (the painter's own
/// sums: a character the font lacks takes no room).
pub fn measure() -> f::Measure {
    static MEASURE: OnceLock<f::Measure> = OnceLock::new();
    MEASURE
        .get_or_init(|| {
            let fonts: Mutex<HashMap<u8, Option<Arc<fontdue::Font>>>> = Mutex::default();
            f::Measure(Arc::new(move |face, size, text| {
                let Ok(mut fonts) = fonts.lock() else {
                    return [0.; 3];
                };
                let mut font_of = |face: u8| {
                    fonts
                        .entry(face)
                        .or_insert_with(|| load_font(face_of(face)).map(Arc::new))
                        .clone()
                };
                // A face the system lacks is drawn with the body face.
                let Some(font) = font_of(face.min(4)).or_else(|| font_of(0)) else {
                    return [0.; 3];
                };
                text_size(&font, size, text)
            }))
        })
        .clone()
}

/// A text's width, its line's height and the ascent in `font` at `size`,
/// as the painter sums them (a character the font lacks takes no room).
fn text_size(font: &fontdue::Font, size: f32, text: &str) -> [f32; 3] {
    let width = text
        .chars()
        .filter(|c| *c == ' ' || font.lookup_glyph_index(*c) != 0)
        .map(|c| font.metrics(c, size).advance_width)
        .sum();
    let (height, ascent) = font
        .horizontal_line_metrics(size)
        .map_or((size * 1.2, size * 0.8), |m| (m.new_line_size, m.ascent));
    [width, height, ascent]
}

/// `font_asset` (host API 1.14): a font file's bytes read as the painter
/// reads them, for its measure (`hud_text_font_size`).
pub fn font_load() -> f::FontLoad {
    f::FontLoad(Arc::new(|bytes: &[u8]| {
        let font = fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default()).ok()?;
        let measure: Arc<f::FontMeasureFn> =
            Arc::new(move |size: f32, text: &str| text_size(&font, size, text));
        Some(measure)
    }))
}

/// The mods' changes to the room's enemies and their system effects, after
/// their tick: an enemy's HP (0 defeats it, as a killing hit would), its
/// place, and one a mod brought in taken away at once. Each is logged.
pub fn apply(
    mut hooks: ResMut<ModHooks>,
    mut game: ResMut<Game>,
    mut gallery: ResMut<EnemyGallery>,
) {
    let tick = game.tick;
    for (slot, id, at) in std::mem::take(&mut hooks.effects) {
        game.fx_state.effect_queue.push(EffectRequest::System {
            id,
            at: Vec3::from_array(at),
        });
        game.event(
            serde_json::json!({"event":"mod_effect","tick":tick,"slot":slot,
            "id":id,"at":at}),
        );
    }
    for (slot, op) in std::mem::take(&mut hooks.enemy_ops) {
        let done = match op {
            f::EnemyOp::SetHp(OWN_SHADOW, hp) => game
                .enemy
                .as_mut()
                .filter(|rt| rt.enabled && rt.enemy.alive())
                .map(|rt| {
                    if hp <= 0 {
                        rt.enemy.defeat();
                    } else {
                        rt.enemy.hp = hp.min(rt.enemy.stats.max_hp);
                    }
                })
                .is_some(),
            f::EnemyOp::Move(OWN_SHADOW, at) => game
                .enemy
                .as_mut()
                .filter(|rt| rt.enabled && rt.enemy.alive())
                .map(|rt| rt.enemy.position = at)
                .is_some(),
            f::EnemyOp::Remove(OWN_SHADOW) => false,
            f::EnemyOp::Act(id, index) => brain_of(&mut gallery, id)
                .filter(|b| b.alive())
                .is_some_and(|b| b.mod_act(usize::from(index))),
            f::EnemyOp::Motion(id, slot) => brain_of(&mut gallery, id)
                .filter(|b| b.alive())
                .is_some_and(|b| b.mod_motion(usize::from(slot))),
            f::EnemyOp::SetHp(id, hp) => brain_of(&mut gallery, id)
                .filter(|b| b.alive())
                .map(|b| {
                    if hp <= 0 {
                        b.defeat();
                    } else {
                        b.mod_set_hp(hp);
                    }
                })
                .is_some(),
            f::EnemyOp::Move(id, at) => brain_of(&mut gallery, id)
                .filter(|b| b.alive())
                .map(|b| b.mod_place(at))
                .is_some(),
            f::EnemyOp::Remove(id) => gallery
                .actors
                .iter()
                .find(|a| a.id as u32 == id && a.spawn_serial & 0xf000 == MOD_SPAWN_SERIAL)
                .map(|a| a.spawn_serial)
                .and_then(|serial| gallery.remove_serial(serial))
                .is_some(),
        };
        // A mod's own change to an enemy's HP is no blow of Sora's: the
        // next tick's "hit dealt" compares against the HP it set. (A defeat
        // is still told, as the enemy's death.)
        if let (true, f::EnemyOp::SetHp(id, hp)) = (done, &op)
            && let Some(seen) = hooks.enemies.get_mut(id)
        {
            seen.0 = seen.0.min((*hp).max(0));
        }
        game.event(
            serde_json::json!({"event":"mod_enemy","tick":tick,"slot":slot,
            "change":format!("{op:?}"),"done":done}),
        );
    }
}

fn brain_of(gallery: &mut EnemyGallery, id: u32) -> Option<&mut super::enemy_battle::Brain> {
    gallery
        .actors
        .iter_mut()
        .find(|a| a.id as u32 == id)
        .and_then(|a| a.battle.as_mut())
        .map(|b| &mut b.brain)
}
