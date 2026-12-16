//! Effects in the room: effect requests and running effects, hit sparks and
//! victim rings, the effect sources read at load, the per-tick effect runner
//! (`effects_tick`) and its presentation, and Sora's footstep dust.

use super::room_area::{RoomWorld, from_world, to_world};
use super::room_config::{EffectConfig, Locator};
use super::room_simulate::{bound_world, game_view};
use super::room_state::{CameraRig, Game};
use super::{drive_fx, drive_room, enemy_battle, rival, victim_hit, wall_hit, weapon_trail};
use bevy::prelude::*;
use data::object_effect;
use data::probe_source::ProbeSource;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Arc;
use visual::sound;

pub struct EffectSources {
    pub weapon: object_effect::Pax,
    pub enemy: Option<object_effect::Pax>,
    /// The other battle enemies' object effects by objentry id.
    pub enemy_paxes: Vec<(u32, object_effect::Pax)>,
    /// The sound bank number each enemy object carries (objentry id, 0 for
    /// the room's own enemy), read from the bank's header like the exe.
    pub enemy_banks: HashMap<u32, u16>,
    /// The voice bank number each battle enemy object carries (its
    /// `voice/...` asset), by objentry id.
    pub enemy_voices: HashMap<u32, u16>,
    pub system: Option<object_effect::Pax>,
    pub atlas: visual::effects::Atlas,
}

/// Effects raised by combat this tick.
pub enum EffectRequest {
    /// A guard meeting an attack: FUN_1403d10c0's spark on the attacker's own
    /// container (`object`, as in `EnemyHit`), else the system `element`
    /// (FUN_1403d0f00); `own` starts both, RefactSelf 2 marking no pair.
    /// `guard`: the guard attack's hit effect and whether its RefactSelf
    /// is 2, for FUN_1403d10c0's other direction on the guarding
    /// character's container: Sora's shown kit's, or `member`'s (a party
    /// member's own container and effect owner).
    ClashSpark {
        object: u32,
        effect: u8,
        own: bool,
        guard: Option<(u8, bool)>,
        member: Option<(Arc<object_effect::Pax>, u8)>,
        element: u16,
        at: Vec3,
    },
    /// Keyblade hit spark (FUN_1403d1b40): ATKP hit effect and random
    /// count, contact point and hit direction in scene coordinates, from
    /// the attack's container (ATTACK+0x28, see [`HitContainer`]).
    Hit {
        effect: u8,
        random: u8,
        contact: Vec3,
        direction: Vec3,
        container: HitContainer,
        /// The category's low bits (FUN_1403d1730): 1 for a hit that
        /// counts on a target that can be damaged, else 4.
        context: u64,
        /// The hit record's flag bit 2 (FUN_1403ce740: the target's resist
        /// to the element, or its general resist, is 0): 00effect element
        /// 0x12 replaces the container's spark.
        zero: bool,
    },
    /// The victim's own damage effect (FUN_1403d1b40's second half): ATKP
    /// DamageEffect (+0x24) on the victim's container (`object`, as in
    /// `EnemyHit`), category `(1 << (32 + effect - 1)) | 0x200`, one unit
    /// above the contact point, unrotated and outside the hit ring.
    Damage { object: u32, effect: u8, at: Vec3 },
    /// An enemy attack landing on Sora (FUN_1403d1b40 with the attacker's
    /// own container): `object` is the attacker's objentry id (0 = the
    /// room's enemy); the spark starts at the contact point.
    EnemyHit {
        object: u32,
        effect: u8,
        random: u8,
        contact: Vec3,
        direction: Vec3,
        /// Who was hit: FUN_1403d12c0 also binds the attacker's victim
        /// element to them (see [`VICTIM_OWNER`]).
        victim: HitVictim,
        /// FUN_1403d1730's context bits, as in `Hit`.
        context: u64,
    },
    /// A battle enemy's motion frame trigger 1: element `id` of its own
    /// container, bound to the actor.
    ActorElement { object: u32, actor: u64, id: u16 },
    /// The same element placed at a point by a script (`obj_effect_start_pos`).
    ActorElementAt { object: u32, id: u16, at: Vec3 },
    /// The enemy's `dead` act: effect_start_bind(obj, 2).
    EnemyDead,
    /// A system (00effect) element at a point, unrotated
    /// (FUN_1403d0f00 clash effects).
    System { id: u16, at: Vec3 },
    /// The victim's own hit sound (FUN_140410d60 -> FUN_1403dadf0): bank of
    /// the victim's effects x 1000 + an alternating bit + a class from the
    /// ATKP reaction. `key` tells victims apart for the alternation.
    VictimSound { object: u32, reaction: u8, key: u64 },
    /// A Keyblade swing that met the map (FUN_1403d1960): the weapon's hit
    /// element of the ATKP effect on this surface class at the contact,
    /// turned by the polygon normal's pitch and yaw (engine space). The
    /// container is the swinging Keyblade's (ATTACK+0x28): `second` for the
    /// form's second Keyblade. `container` names another one: a script
    /// attack's is its owner object's (FUN_1403cf830; Mickey's for Pearl).
    Wall {
        second: bool,
        container: Option<Arc<object_effect::Pax>>,
        effect: u8,
        material: u32,
        contact: Vec3,
        pitch: f32,
        yaw: f32,
    },
}

/// Whose effect container a hit spark comes from: ATTACK+0x28, which
/// FUN_1403cf830 sets to the attacking object's +0x80 (the object that plays
/// the motion with the window), the running limit's (ATKP flags bit 1,
/// FUN_1403d8a40) or the owner's partner's (bit 3, owner +0x2b0).
#[derive(Clone)]
pub enum HitContainer {
    /// The Keyblade object (a window of W_EX010.mset).
    Weapon,
    /// The form's second Keyblade.
    Second,
    /// Sora's shown kit (a window of his own motion set).
    Own,
    /// A container the hit names itself (a limit's file).
    Pax(Arc<object_effect::Pax>),
}

/// FUN_1403d1b40's pick of a hit effect among `random` neighbours: ATKP
/// hit effect − 1 plus a uniform draw from the shared 32-bit LCG
/// `DAT_140783ca0` (×0x10dcd per draw, 1 at load). [U] More than a hundred
/// routines advance the same state, so its value at a given hit is not the
/// original's; the draw itself is.
pub fn hit_pick(lcg: &mut u32, effect: u8, random: u8) -> u8 {
    let base = effect.wrapping_sub(1);
    if random == 0 {
        return base;
    }
    *lcg = lcg.wrapping_mul(0x10dcd);
    let n = u64::from(random);
    // ((n − 1) + 2^32) / n, i.e. ceil(2^32 / n).
    let step = (1u64 << 32).div_ceil(n);
    base.wrapping_add((u64::from(*lcg) / step) as u8)
}

/// The category bits of hit effect index `pick` (0-based): `0x100000000 <<
/// (pick & 0x3f)`, so an index past 31 leaves only the context bits.
pub fn hit_bits(pick: u8) -> u64 {
    (1u64 << 32) << (pick & 0x3f)
}

pub struct RunningEffect {
    pub instance: ::effect::Instance,
    pub label: &'static str,
    /// Element transform kept for effects bound to the enemy.
    pub bound: Option<object_effect::Element>,
    /// The serial it holds in the hit-effect ring (0 = none).
    pub spark: u64,
}

/// The executable's ring of the eight most recent hit effects
/// (`FUN_1403d9be0`, slots `DAT_142a24cd0`, index `DAT_142a24d10`): each
/// hit, clash and map spark registers in the next slot, and the effect
/// still sitting there is faded out over four event frames
/// (`FUN_1402be6a0(handle, 4.0)`). Instances are named by serial, so a slot
/// whose effect has ended fades nothing (the sweep `FUN_1403d9c40`).
#[derive(Default, Resource)]
pub struct SparkRing {
    pub slots: [u64; 8],
    pub next: usize,
    pub serial: u64,
    /// Serials to fade, for the legacy effect list and for `drive_fx`.
    pub fade_legacy: Vec<u64>,
    pub fade_fx: Vec<u64>,
}

impl SparkRing {
    /// FUN_1403d9be0: registers a new effect and returns its serial.
    pub fn register(&mut self) -> u64 {
        self.serial += 1;
        let old = std::mem::replace(&mut self.slots[self.next], self.serial);
        if old != 0 {
            self.fade_legacy.push(old);
            self.fade_fx.push(old);
        }
        self.next = (self.next + 1) & 7;
        self.serial
    }
}

/// Frames a displaced hit effect takes to fade out (`DAT_140623b90`).
pub const SPARK_FADE: f32 = 4.;

/// FUN_1403d12c0 -> FUN_1403d3dc0: a hit on Sora starts the attacker's row
/// of category `(1 << (32 + EffOnHit - 1)) | 0x400` (0x400 for a
/// player-character victim, 0x800 for any other) bound to him, held at his
/// +0xd34. The one before it fades out over `VICTIM_FADE` frames
/// (FUN_1402be6a0, `DAT_140623bb4`); a finished one is only let go
/// (FUN_1403d3730).
pub const VICTIM_OWNER: u8 = 0xf4;

pub const VICTIM_FADE: f32 = 10.;

/// The same for party member `i` (category 0x800, a victim that isn't the
/// player character), each holding its own.
pub const MEMBER_VICTIM_OWNER: u8 = 0xe8;

/// Who an enemy's hit landed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitVictim {
    Sora,
    /// A party member by its index in `Game::party`.
    Member(usize),
}

/// The effect owner id of an enemy attack's hit spark.
pub const ENEMY_HIT_OWNER: u8 = 0xf9;

/// The effect owners of the crowd of lasers' four elements (this plus the
/// list: 0 the beams, 1 struck, 2 reflected, 3 gone).
pub const LASER_FX: u8 = 0xe0;

/// FUN_14053a3f0: the crowd's elements of its owner's container, in list
/// order (0xe on the beams, 0x46 on the struck marks, 0x45 on the reflected
/// ones, 0x46 on the gone ones).
pub(super) const LASER_ELEMENTS: [u16; 4] = [0xe, 0x46, 0x45, 0x46];

/// Sora's key in the object sound banks (the PLAYER objentry id 0x236) and
/// in the victim hit counters.
pub const PLAYER_OBJECT: u32 = 0x236;

pub const PLAYER_VICTIM: u64 = u64::MAX;

/// Running effect instances and the quads they drew this tick.
#[derive(Resource)]
pub struct Effects {
    pub weapon: Option<Arc<object_effect::Pax>>,
    /// The room Keyblade's PAX as loaded (another Sora's trail until his
    /// own Keyblade's kit replaces it).
    pub room_weapon: Option<Arc<object_effect::Pax>>,
    pub enemy: Option<Arc<object_effect::Pax>>,
    pub enemy_paxes: HashMap<u32, Arc<object_effect::Pax>>,
    pub enemy_banks: HashMap<u32, u16>,
    pub system: Option<Arc<object_effect::Pax>>,
    pub running: Vec<RunningEffect>,
    pub rng: ::effect::Rng,
    pub quads: Vec<::effect::Quad>,
    /// The view matrix the quads were drawn with, and its inverse.
    pub view_inverse: Mat4,
    pub uv_scale: [f32; 2],
    pub reported: Vec<u32>,
    /// `DAT_140783ca0` as the hit routine draws from it ([`hit_pick`]).
    pub hit_lcg: u32,
}

#[derive(Component)]
pub struct EffectMesh {
    pub additive: bool,
}

#[derive(Deserialize)]
pub struct BankSource {
    #[serde(flatten)]
    pub locator: Locator,
    #[serde(default)]
    pub replacement: Option<String>,
}

/// Starts the map elements of every background group set in `mask`, in
/// bit order and then table order (FUN_1402c7010 per set bit).
pub fn start_map_effects(
    game: &mut Game,
    pax: &Arc<object_effect::Pax>,
    mask: u64,
    only: Option<u8>,
) {
    for bit in 0..64u8 {
        if mask >> bit & 1 == 0 || only.is_some_and(|o| o != bit) {
            continue;
        }
        for (index, element) in pax.elements.iter().enumerate() {
            if element.group == bit {
                game.fx_state.fx_queue.push(drive_fx::Placed {
                    req: drive_fx::FxRequest {
                        pax: pax.clone(),
                        id: element.id,
                        owner: 0xfd,
                    },
                    anchor: drive_fx::Anchor::Map { index },
                });
            }
        }
    }
}

/// The effect sources with their enemy bank maps still empty, and each enemy
/// object's sound and voice bank bytes (objentry id, 0 for the room's own
/// enemy) to register.
pub type ReadEffects = (EffectSources, Vec<(u32, Option<Vec<u8>>, Option<Vec<u8>>)>);

/// The configured effect containers (with their remaster pages) and the
/// battle enemies' object effects and sound banks.
pub fn read_effect_sources(
    source: &ProbeSource,
    e: &EffectConfig,
    player: &str,
) -> Result<ReadEffects, String> {
    use visual::effects::{load_atlas, load_pax};
    // Each enemy object's own sound bank (the `se/obj/seNNN` asset of its
    // archive): registered under its header number, which is the thousand
    // of the ids its hits play.
    let mut enemy_bank_bytes = Vec::new();
    let mut register = |key: u32, index: &str, ordinal: usize, hash: [u8; 16]| {
        let bank = sound::object_bank(source, index, ordinal, hash);
        if key == PLAYER_OBJECT && bank.is_none() {
            eprintln!("Sora's object archive carries no se/obj bank");
        }
        let voice = (key != 0 && key != PLAYER_OBJECT)
            .then(|| sound::object_voice_bank(source, index, ordinal, hash))
            .flatten();
        enemy_bank_bytes.push((key, bank, voice));
    };
    if let Some(l) = &e.enemy {
        register(0, &l.index, l.ordinal, l.name_hash);
    }
    if let Ok(library) = data::path_lookup::Library::open(source) {
        // Sora's own object archive: the bank his victim sound plays from.
        match library.find(&format!("obj/{player}.a.us")) {
            Some(f) => register(PLAYER_OBJECT, f.index, f.ordinal, f.name_hash),
            None => eprintln!("obj/{player}.a.us is not installed"),
        }
        for &(id, name) in &enemy_battle::SUPPORTED {
            if let Some(f) = library.find(&format!("obj/{name}.a.us")) {
                register(id, f.index, f.ordinal, f.name_hash);
            }
        }
    }
    let fail = |e: Box<dyn std::error::Error>| e.to_string();
    let pax = |l: &Locator| load_pax(source, &l.index, l.ordinal, l.name_hash);
    let sources = EffectSources {
        weapon: pax(&e.weapon).map_err(fail)?,
        enemy: e.enemy.as_ref().map(pax).transpose().map_err(fail)?,
        enemy_banks: HashMap::new(),
        enemy_voices: HashMap::new(),
        enemy_paxes: data::path_lookup::Library::open(source)
            .map(|mut library| {
                enemy_battle::SUPPORTED
                    .iter()
                    .filter_map(|&(id, name)| {
                        drive_room::object_pax(&mut library, name).map(|p| (id, p))
                    })
                    .collect()
            })
            .unwrap_or_default(),
        system: e.system.as_ref().map(pax).transpose().map_err(fail)?,
        atlas: load_atlas(source, &e.atlas.index, e.atlas.ordinal, e.atlas.name_hash)
            .map_err(fail)?,
    };
    Ok((sources, enemy_bank_bytes))
}

/// Starts requested effects, steps every running instance one game frame
/// and keeps the quads they drew.
pub fn effects_tick(
    mut game: ResMut<Game>,
    rig: Res<CameraRig>,
    mut fx: ResMut<Effects>,
    mut sparks: ResMut<SparkRing>,
) {
    let tick = game.tick;
    if std::mem::take(&mut game.body_display.weapon_pax_changed)
        && let Some(pax) = game.body_display.weapon_pax.clone()
    {
        fx.weapon = Some(pax);
    }
    weapon_trail::tick(&mut game, fx.weapon.as_ref(), 0, None);
    let second = game.body_display.weapon2_pax.clone();
    weapon_trail::tick(&mut game, second.as_ref(), 1, None);
    // Another Sora swings his own trails (his state swapped in).
    let mut rivals = std::mem::take(&mut game.rivals);
    for r in &mut rivals {
        rival::swap(&mut game, r);
        let first = game
            .body_display
            .weapon_pax
            .clone()
            .or_else(|| fx.room_weapon.clone());
        let second = game.body_display.weapon2_pax.clone();
        weapon_trail::tick(&mut game, first.as_ref(), 0, Some(r.slot));
        weapon_trail::tick(&mut game, second.as_ref(), 1, Some(r.slot));
        rival::swap(&mut game, r);
    }
    game.rivals = rivals;
    // The crowd of lasers' elements (FUN_14053a3f0 starts them as the crowd
    // is built, FUN_1403b6630 on its owner); they end with the crowd [I].
    let crowd = game.screen_state.laser_show.as_ref().map(|s| (s.0, s.1));
    if crowd.map(|c| c.0) != game.screen_state.laser_fx {
        if game.screen_state.laser_fx.take().is_some() {
            game.fx_state
                .fx_release
                .extend((0..4).map(|k| LASER_FX + k));
        }
        if let Some((actor, object)) = crowd
            && let Some(pax) = fx.enemy_paxes.get(&object).cloned()
        {
            game.screen_state.laser_fx = Some(actor);
            for (k, id) in LASER_ELEMENTS.into_iter().enumerate() {
                game.fx_state.fx_queue.push(drive_fx::Placed {
                    req: drive_fx::FxRequest {
                        pax: pax.clone(),
                        id,
                        owner: LASER_FX + k as u8,
                    },
                    anchor: drive_fx::Anchor::World {
                        at: Vec3::ZERO,
                        pitch: 0.,
                        yaw: 0.,
                    },
                });
            }
            game.event(serde_json::json!({"event":"laser_effects","tick":tick,"actor":actor,"object":object}));
        }
    }
    let view = game_view(rig.camera.eye, rig.camera.look_at);
    for request in std::mem::take(&mut game.fx_state.effect_queue) {
        let (pax, element, world, label, bound) = match request {
            EffectRequest::Hit {
                effect,
                random,
                contact,
                direction,
                container,
                context,
                zero,
            } => {
                // FUN_1403b7710: the hit direction's pitch and yaw replace
                // the element's rotation; the contact its translation.
                let d = to_world(direction.to_array());
                let pitch = (-d[1]).atan2((d[0] * d[0] + d[2] * d[2]).sqrt());
                let yaw = d[0].atan2(d[2]);
                let (pax, element) = if zero {
                    // A zero-damage hit: 00effect element 0x12
                    // (FUN_1402c6b30(DAT_142ae7508, 0x12, 1, 1, 10000, 0)).
                    let Some(pax) = fx.system.clone() else {
                        continue;
                    };
                    let Some(element) = pax.by_id(0x12).cloned() else {
                        continue;
                    };
                    (pax, element)
                } else {
                    // The attack's owner holds the container (ATTACK+0x28):
                    // the weapon object for a Keyblade window, Sora's shown
                    // kit for his own (a form with no matching element
                    // shows nothing), a limit's file for its attacks.
                    let pax = match container {
                        HitContainer::Own => game
                            .drive
                            .as_ref()
                            .and_then(|d| d.paxes.get(&d.shown).cloned()),
                        HitContainer::Second => game
                            .body_display
                            .weapon2_pax
                            .clone()
                            .or_else(|| fx.weapon.clone()),
                        HitContainer::Weapon => fx.weapon.clone(),
                        HitContainer::Pax(p) => Some(p),
                    };
                    let Some(pax) = pax else {
                        continue;
                    };
                    // mask = (0x100000000 << pick) | context, the first
                    // element holding every bit (FUN_1402c6730).
                    let pick = hit_pick(&mut fx.hit_lcg, effect, random);
                    let mask = hit_bits(pick) | context;
                    let Some(element) = pax.by_category(mask).cloned() else {
                        game.event(serde_json::json!({"event":"effect_missing","tick":tick,"mask":format!("{mask:#x}")}));
                        continue;
                    };
                    (pax, element)
                };
                let world = ::effect::instance_matrix(
                    to_world(contact.to_array()),
                    [pitch, yaw, 0.],
                    element.scale,
                );
                (pax, element, world, "hit", None)
            }
            EffectRequest::Damage { object, effect, at } => {
                let pax = if object == 0 {
                    fx.enemy.clone()
                } else {
                    fx.enemy_paxes.get(&object).cloned()
                };
                let Some(pax) = pax else { continue };
                let mask = hit_bits(effect.wrapping_sub(1)) | 0x200;
                let Some(element) = pax.by_category(mask).cloned() else {
                    continue;
                };
                // FUN_1403f6410 at the contact + (0, DAT_140623c48 = -1, 0)
                // in the engine's y-down space; the element keeps its own
                // rotation and scale.
                let mut p = to_world(at.to_array());
                p[1] -= 1.;
                let world = ::effect::instance_matrix(p, element.rotation, element.scale);
                game.event(serde_json::json!({"event":"damage_effect","tick":tick,
                    "object":object,"element":element.id}));
                (pax, element, world, "damage", None)
            }
            EffectRequest::VictimSound {
                object,
                reaction,
                key,
            } => {
                // FUN_140410d60 is reached only from enemy-type classes'
                // vt+0xc0: Sora, party members and Mickey have no victim
                // sound. It plays at the victim's origin.
                if object != PLAYER_OBJECT
                    && let Some(&bank) = fx.enemy_banks.get(&object)
                    && let Some(id) =
                        victim_hit::sound(bank, reaction, &mut game.hit_state.victim_hits, key)
                {
                    let at = game
                        .actor_state
                        .actor_poses
                        .get(&key)
                        .map(|p| p.0.to_array())
                        .or(game.enemy.as_ref().map(|rt| rt.enemy.position));
                    match at {
                        Some(at) => game.sound_requests.sound_at.push((id, "victim_hit", at)),
                        None => game.sound_requests.sound_queue.push((id, "victim_hit")),
                    }
                }
                continue;
            }
            EffectRequest::Wall {
                second,
                container,
                effect,
                material,
                contact,
                pitch,
                yaw,
            } => {
                let pax = if container.is_some() {
                    container
                } else if second {
                    game.body_display
                        .weapon2_pax
                        .clone()
                        .or_else(|| fx.weapon.clone())
                } else {
                    fx.weapon.clone()
                };
                let Some(pax) = pax else {
                    continue;
                };
                let mask = wall_hit::category(effect, material);
                let Some(element) = pax.by_category(mask).cloned() else {
                    game.event(serde_json::json!({"event":"effect_missing","tick":tick,"mask":format!("{mask:#x}")}));
                    continue;
                };
                let world = ::effect::instance_matrix(
                    to_world(contact.to_array()),
                    [pitch, yaw, 0.],
                    element.scale,
                );
                (pax, element, world, "hit", None)
            }
            EffectRequest::EnemyHit {
                object,
                effect,
                random,
                contact,
                direction,
                victim,
                context,
            } => {
                let pax = if object == 0 {
                    fx.enemy.clone()
                } else {
                    fx.enemy_paxes.get(&object).cloned()
                };
                let Some(pax) = pax else { continue };
                // FUN_1403d12c0: the victim element, bound to whoever was hit
                // (0x400 the player character, 0x800 anyone else).
                let (class, owner, anchor) = match victim {
                    HitVictim::Sora => (0x400, VICTIM_OWNER, drive_fx::Anchor::Sora),
                    HitVictim::Member(i) => (
                        0x800,
                        MEMBER_VICTIM_OWNER.wrapping_add(i as u8),
                        drive_fx::Anchor::Member(i),
                    ),
                };
                if effect != 0
                    && let Some(row) = pax.by_category((1u64 << (32 + effect as u64 - 1)) | class)
                {
                    game.fx_state.fx_fade.push((owner, VICTIM_FADE));
                    game.fx_state.fx_queue.push(drive_fx::Placed {
                        req: drive_fx::FxRequest {
                            pax: pax.clone(),
                            id: row.id,
                            owner,
                        },
                        anchor,
                    });
                    game.event(serde_json::json!({"event":"victim_effect","tick":tick,
                        "object":object,"element":row.id,"victim":format!("{victim:?}")}));
                }
                // mask = (0x100000000 << pick) | context on the attacker's
                // own container; a hit with no such element starts nothing.
                let pick = hit_pick(&mut fx.hit_lcg, effect, random);
                let mask = hit_bits(pick) | context;
                let Some(element) = pax.by_category(mask) else {
                    game.event(serde_json::json!({"event":"effect_missing","tick":tick,"object":object,"mask":format!("{mask:#x}")}));
                    continue;
                };
                let d = to_world(direction.to_array());
                game.fx_state.fx_queue.push(drive_fx::Placed {
                    req: drive_fx::FxRequest {
                        pax: pax.clone(),
                        id: element.id,
                        owner: ENEMY_HIT_OWNER,
                    },
                    anchor: drive_fx::Anchor::World {
                        at: contact,
                        pitch: (-d[1]).atan2((d[0] * d[0] + d[2] * d[2]).sqrt()),
                        yaw: d[0].atan2(d[2]),
                    },
                });
                continue;
            }
            EffectRequest::ActorElement { object, actor, id } => {
                let pax = if object == 0 {
                    fx.enemy.clone()
                } else {
                    fx.enemy_paxes.get(&object).cloned()
                };
                let Some(pax) = pax else { continue };
                game.fx_state.fx_queue.push(drive_fx::Placed {
                    req: drive_fx::FxRequest {
                        pax,
                        id,
                        owner: 0xfa,
                    },
                    anchor: drive_fx::Anchor::Actor(actor),
                });
                continue;
            }
            EffectRequest::ActorElementAt { object, id, at } => {
                let pax = if object == 0 {
                    fx.enemy.clone()
                } else {
                    fx.enemy_paxes.get(&object).cloned()
                };
                let Some(pax) = pax else { continue };
                game.fx_state.fx_queue.push(drive_fx::Placed {
                    req: drive_fx::FxRequest {
                        pax,
                        id,
                        owner: 0xfa,
                    },
                    anchor: drive_fx::Anchor::World {
                        at,
                        pitch: 0.,
                        yaw: 0.,
                    },
                });
                continue;
            }
            EffectRequest::EnemyDead => {
                // effect_start_bind(obj, 2): the enemy's own element 2,
                // bound to its object, with its own sound.
                let Some(pax) = fx.enemy.clone() else {
                    continue;
                };
                game.fx_state.fx_queue.push(drive_fx::Placed {
                    req: drive_fx::FxRequest {
                        pax,
                        id: 2,
                        owner: 0xfe,
                    },
                    anchor: drive_fx::Anchor::Enemy,
                });
                continue;
            }
            EffectRequest::ClashSpark {
                object,
                effect,
                own,
                guard,
                member,
                element: id,
                at,
            } => {
                // FUN_1403d10c0, both ways: each attack's own guard spark on
                // its owner's container. A spark marks the pair unless that
                // attack's RefactSelf is 2, and FUN_1403d0f00 starts the
                // system element only for an unmarked pair.
                let pax = if object == 0 {
                    fx.enemy.clone()
                } else {
                    fx.enemy_paxes.get(&object).cloned()
                };
                let row = pax.filter(|_| effect != 0).and_then(|pax| {
                    let mask = (1u64 << (32 + effect as u64 - 1)) | 0x10;
                    let row = pax.by_category(mask)?.id;
                    Some((pax, row))
                });
                let sparked = row.is_some();
                if let Some((pax, id)) = row {
                    game.fx_state.fx_queue.push(drive_fx::Placed {
                        req: drive_fx::FxRequest {
                            pax,
                            id,
                            owner: ENEMY_HIT_OWNER,
                        },
                        anchor: drive_fx::Anchor::World {
                            at,
                            pitch: 0.,
                            yaw: 0.,
                        },
                    });
                }
                let mut marked = sparked && !own;
                let guard_row = guard.filter(|g| g.0 != 0).and_then(|(effect, guard_own)| {
                    let (pax, owner) = match member {
                        Some(m) => m,
                        None => {
                            let d = game.drive.as_ref()?;
                            (d.paxes.get(&d.shown).cloned()?, d.shown)
                        }
                    };
                    let mask = (1u64 << (32 + effect as u64 - 1)) | 0x10;
                    let row = pax.by_category(mask)?.id;
                    Some((pax, row, owner, guard_own))
                });
                if let Some((pax, row, owner, guard_own)) = guard_row {
                    game.fx_state.fx_queue.push(drive_fx::Placed {
                        req: drive_fx::FxRequest {
                            pax,
                            id: row,
                            owner,
                        },
                        anchor: drive_fx::Anchor::World {
                            at,
                            pitch: 0.,
                            yaw: 0.,
                        },
                    });
                    marked |= !guard_own;
                }
                if marked {
                    continue;
                }
                let Some(pax) = fx.system.clone() else {
                    continue;
                };
                let Some(element) = pax.by_id(id).cloned() else {
                    continue;
                };
                let world = ::effect::instance_matrix(
                    to_world(at.to_array()),
                    element.rotation,
                    element.scale,
                );
                (pax, element, world, "system", None)
            }
            EffectRequest::System { id, at } => {
                let Some(pax) = fx.system.clone() else {
                    continue;
                };
                let Some(element) = pax.by_id(id).cloned() else {
                    continue;
                };
                let world = ::effect::instance_matrix(
                    to_world(at.to_array()),
                    element.rotation,
                    element.scale,
                );
                (pax, element, world, "system", None)
            }
        };
        // The element's own sound: FUN_1402c58f0 requests it through
        // FUN_1401de150 at the instance's place (FUN_1402be970). Only a
        // positive id plays; 0 is "no sound". These sparks start with no
        // wait and stay where they start.
        if element.sound > 0 {
            game.sound_requests.sound_at.push((
                element.sound as u32,
                "effect_se",
                [world[3][0], world[3][1], world[3][2]],
            ));
        }
        let Some(dpx) = pax.effect(element.effect_number) else {
            continue;
        };
        let Some(instance) = ::effect::Instance::new(
            pax.dpds[dpx.dpd].clone(),
            dpx.pdata,
            world,
            element.start_wait,
        ) else {
            continue;
        };
        // The eight most recent hit effects stay (FUN_1403d9be0).
        let spark = if matches!(label, "hit" | "system") {
            sparks.register()
        } else {
            0
        };
        game.event(serde_json::json!({"event":"effect","tick":tick,"kind":label,
            "element":element.id,"effect_number":element.effect_number,"dpd":dpx.dpd,"pdata":dpx.pdata,
            "position":[world[3][0],world[3][1],world[3][2]]}));
        fx.running.push(RunningEffect {
            instance,
            label,
            bound,
            spark,
        });
    }
    // Effects displaced from the ring fade out.
    for serial in std::mem::take(&mut sparks.fade_legacy) {
        for r in fx.running.iter_mut().filter(|r| r.spark == serial) {
            r.instance.fade_out(SPARK_FADE);
            game.event(serde_json::json!({"event":"spark_fade","tick":tick,"kind":r.label,"serial":serial}));
        }
    }
    let enemy = game
        .enemy
        .as_ref()
        .map(|rt| (rt.enemy.position, rt.enemy.yaw));
    let Effects {
        running,
        rng,
        quads,
        view_inverse,
        reported,
        ..
    } = &mut *fx;
    // The spread is only reported in the log's `effects_state` line.
    let report = tick.is_multiple_of(10) && game.logging();
    let mut spread: Vec<(&'static str, f32)> = Vec::new();
    quads.clear();
    for r in running.iter_mut() {
        if let (Some(element), Some((position, yaw))) = (&r.bound, enemy) {
            r.instance.world = bound_world(position, yaw, element);
        }
        let drawn = r.instance.frame(&view, rng);
        if report {
            // Farthest quad centre from the instance origin (view space).
            let o = ::effect::math::apply(&view, r.instance.world[3]);
            let far = drawn
                .iter()
                .map(|q| {
                    let c: [f32; 3] =
                        std::array::from_fn(|i| q.corners.iter().map(|p| p[i]).sum::<f32>() / 4.);
                    ((c[0] - o[0]).powi(2) + (c[1] - o[1]).powi(2) + (c[2] - o[2]).powi(2)).sqrt()
                })
                .fold(0f32, f32::max);
            spread.push((r.label, far));
        }
        quads.extend(drawn);
        for &kind in &r.instance.unsupported {
            if !reported.contains(&kind) {
                reported.push(kind);
                game.event(serde_json::json!({"event":"effect_unsupported","tick":tick,"program":kind,"effect":r.label}));
            }
        }
    }
    visual::refraction::publish(
        visual::refraction::Host::Effects,
        visual::refraction::room_scene(&view),
        running.iter().map(|r| &r.instance),
    );
    running.retain(|r| !r.instance.finished());
    *view_inverse = Mat4::from_cols_array_2d(&view).inverse();
    if report && !running.is_empty() {
        game.event(serde_json::json!({"event":"effects_state","tick":tick,"running":running.len(),
            "parts":running.iter().map(|r| r.instance.live_parts()).sum::<usize>(),"quads":quads.len(),
            "spread":spread}));
    }
}

/// Rebuilds the effect meshes from the last tick's quads: view space back
/// to game world through the inverse view, then to scene coordinates.
/// Colours are PS2 gamma-space multipliers, converted to linear.
pub fn present_effects(
    fx: Res<Effects>,
    targets: Query<(Ref<EffectMesh>, &Mesh3d)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    // The quads change once a tick: frames between ticks (over 60 FPS)
    // would rebuild the same meshes.
    let changed = fx.is_changed();
    for (target, handle) in &targets {
        if !changed && !target.is_added() {
            continue;
        }
        let mut positions = Vec::new();
        let mut uvs = Vec::new();
        let mut colors = Vec::new();
        for q in fx
            .quads
            .iter()
            .filter(|q| q.tbp == visual::effects::ATLAS_TBP)
            .filter(|q| (q.blend == 0x48) == target.additive)
        {
            let corner = |i: usize| {
                let p = fx
                    .view_inverse
                    .transform_point3(Vec3::from_array(q.corners[i]));
                from_world(p.to_array()).to_array()
            };
            let colour = [
                q.colour[0].max(0.).powf(2.2),
                q.colour[1].max(0.).powf(2.2),
                q.colour[2].max(0.).powf(2.2),
                q.colour[3].clamp(0., 1.),
            ];
            for i in [0, 1, 2, 0, 2, 3] {
                positions.push(corner(i));
                uvs.push([q.uv[i][0] * fx.uv_scale[0], q.uv[i][1] * fx.uv_scale[1]]);
                colors.push(colour);
            }
        }
        if positions.is_empty() {
            positions = vec![[0.; 3]; 3];
            uvs = vec![[0.; 2]; 3];
            colors = vec![[0.; 4]; 3];
        }
        visual::room::set_triangles(&mut meshes, &handle.0, positions, uvs, colors);
    }
}

/// The map-effect category bit of a ground attribute (the table at
/// 0x1405d4ff0, 0 = no dust).
pub fn dust_ground_bit(ground: u8) -> u8 {
    const TABLE: [u8; 28] = [
        0, 1, 0, 2, 3, 4, 5, 0, 0, 0, 6, 7, 8, 9, 10, 11, 0, 0, 0, 0, 0, 0, 12, 0, 0, 0, 0, 13,
    ];
    TABLE.get(ground as usize).copied().unwrap_or(0)
}

/// Frame trigger 19 (FUN_140424c60): the map's category element for this
/// ground and foot starts at the foot, turned along Sora's heading.
pub fn sora_dust(game: &mut Game) {
    let key = (game.hit_state.action_started, game.sora.player.action);
    let looped = game.sora.player.motion_frame(&game.clips);
    let from = match game.sound_state.dust_scan {
        Some((s, a, f)) if (s, a) == key && f <= looped => Some(f),
        _ => None,
    };
    game.sound_state.dust_scan = Some((key.0, key.1, looped));
    let (Some(pax), RoomWorld::Map(map)) = (game.fx_state.map_pax.clone(), &game.world) else {
        return;
    };
    // FUN_1403b84e0, as for the footsteps: the carpet's modes take
    // material 0x12, which has no dust.
    let ground = visual::footsteps::forced_material(super::carpet_room::action())
        .unwrap_or_else(|| map.floor_ground());
    let bit = dust_ground_bit(ground);
    if bit == 0 {
        return;
    }
    let clip = game.sora.player.clip(&game.clips);
    for &(at, p0) in &clip.dust {
        if !(0..32).contains(&p0) || !from.is_none_or(|f| at > f) || at > looped {
            continue;
        }
        let mask = (1u64 << bit) | (1u64 << (32 + p0 as u64));
        let Some(element) = pax.by_category(mask) else {
            continue;
        };
        let heading = to_world([game.sora.player.yaw.sin(), 0., game.sora.player.yaw.cos()]);
        game.fx_state.fx_queue.push(drive_fx::Placed {
            req: drive_fx::FxRequest {
                pax: pax.clone(),
                id: element.id,
                owner: 0xfb,
            },
            anchor: drive_fx::Anchor::World {
                at: Vec3::from_array(game.sora.player.position),
                pitch: 0.,
                yaw: heading[0].atan2(heading[2]),
            },
        });
    }
}
