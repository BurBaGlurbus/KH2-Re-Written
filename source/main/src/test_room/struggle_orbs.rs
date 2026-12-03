//! The Struggle's orbs (`YS::PRIZE_TT`, objentry 0x5f4, placed by the
//! matches' sets): a hit on either side knocks orbs out of its count
//! (FUN_140410100, called from the damage routine FUN_1403d2fe0), and a
//! landed orb goes to the first fighter that reaches it (slot 44,
//! FUN_14040ff50), whose count gains one. Count 0 is Sora's, count 1 the
//! opponent's (`~(+0x6c8 >> 7) & 1`: the leader bit).
//!
//! The Coliseum's prizes (`PRIZE_COLOSSEUM`, objentry 0x859) share the list:
//! a kill makes them (FUN_140414b50), and each one flies to Sora once it has
//! bounced and falls again (FUN_140414a10).
use super::room_area::RoomWorld;
use super::room_state::Game;
use super::{enemy_gallery, enemy_script};
use player::World;
use player::enemy_prizes::Orb;

/// The objentry of `PRIZE_TT`.
pub const PRIZE_TT: u32 = 0x5f4;

/// Templates 0x1405ce6e0: the pickup centre sits this far above the orb,
/// and its se000 sounds on a bounce (+8) and on pickup (+0xc).
pub const CENTRE: f32 = 27.9;
const BOUNCE_SOUND: u32 = 0x29;
const PICKUP_SOUND: u32 = 0x2a;

/// Templates 0x1405d09a0 (`PRIZE_COLOSSEUM`'s): group 0 is the big prize,
/// group 1 the small one, each with its centre's height. Their sounds are
/// the Struggle's.
pub const COLOSSEUM_BIG: u8 = 0;
pub const COLOSSEUM_SMALL: u8 = 1;
const COLOSSEUM_CENTRE: [f32; 2] = [37.2, 21.7];

/// The model an orb is drawn from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrbModel {
    /// `obj/PRIZE_TT.mdlx`: a Struggle orb.
    Struggle,
    /// `obj/PRIZE_COLOSSEUM.mdlx`: a Coliseum round's prize.
    Colosseum,
}

/// An orb out in the room, and the template it was made from (the group of
/// its model). Sora's Struggle orbs are template 0, the opponent's
/// template 2.
#[derive(Clone, Copy, Debug)]
pub struct StruggleOrb {
    pub orb: Orb,
    pub template: u8,
    pub model: OrbModel,
}

impl StruggleOrb {
    /// The height of the orb's centre above its place (the template's +4).
    pub fn centre(&self) -> f32 {
        match self.model {
            OrbModel::Struggle => CENTRE,
            OrbModel::Colosseum => COLOSSEUM_CENTRE[usize::from(self.template.min(1))],
        }
    }
}

/// FUN_140414b50's prizes for one kill at `at`: `small` of template 1 and
/// `big` of template 0, each with FUN_1403dc950's random velocity (the
/// same spread as the field's prizes).
pub fn colosseum_spawn(
    orbs: &mut Vec<StruggleOrb>,
    small: i32,
    big: i32,
    at: [f32; 3],
    random: &mut impl FnMut() -> f32,
) {
    let groups = std::iter::repeat_n(COLOSSEUM_SMALL, small.max(0) as usize)
        .chain(std::iter::repeat_n(COLOSSEUM_BIG, big.max(0) as usize));
    for template in groups {
        let r = [random(), random(), random()];
        orbs.push(StruggleOrb {
            orb: Orb::spawn(0, at, r),
            template,
            model: OrbModel::Colosseum,
        });
    }
}

/// Whether a place's sets hold a `PRIZE_TT`.
pub fn has_prize(area: &::area::Area) -> bool {
    area.objects
        .iter()
        .any(|o| o.point.entities.iter().any(|e| e.object == PRIZE_TT))
}

/// FUN_140410100's count for a hit, by the damage record's reaction (+0x26,
/// through FUN_1403ce980): 3 for reactions of class 0, 2 and 3, 15 for
/// classes 4, 5 and 0xe, none for the rest.
pub fn knocked_out(reaction: u8) -> i32 {
    let class = match reaction {
        1 | 0xc => 1,
        3 | 6 | 8 | 10 | 0xd | 0x10 | 0x12 => 3,
        4 | 7 | 9 | 0xb | 0xf | 0x11 => 4,
        r => r,
    };
    match class {
        0 | 2 | 3 => 3,
        4 | 5 | 0xe => 15,
        _ => 0,
    }
}

/// FUN_140410100: side `side` is hit with `reaction` at `at` (scene
/// position): it loses up to its count's worth of orbs, which fall there.
pub fn hit(
    orbs: &mut Vec<StruggleOrb>,
    side: usize,
    reaction: u8,
    at: [f32; 3],
    random: &mut impl FnMut() -> f32,
) -> i32 {
    let store = enemy_script::fighters_teamwork();
    let Ok(mut t) = store.lock() else {
        return 0;
    };
    let have = t.count(side as i32).map_or(0, |c| c.value);
    let n = knocked_out(reaction).min(have);
    if n <= 0 {
        return 0;
    }
    t.set_count(side as i32, have - n);
    for _ in 0..n {
        let r = [random(), random(), random()];
        orbs.push(StruggleOrb {
            orb: Orb::spawn(0, at, r),
            template: (side * 2) as u8,
            model: OrbModel::Struggle,
        });
    }
    n
}

/// FUN_14040ff50's reach (FUN_1403dc500 from the template's centre): within
/// 120 (+ Draw for Sora) across and 30 up or down.
fn reaches(orb: &Orb, body: [f32; 3], draw: f32) -> bool {
    let d = [
        orb.position[0] - body[0],
        orb.position[1] + CENTRE - body[1],
        orb.position[2] - body[2],
    ];
    orb.landed && d[1].abs() <= 30. && d[0].hypot(d[2]) <= 120. + draw
}

/// Every step: the orbs fall, and a landed one goes to the first battle
/// object in reach that is not reeling (motion states 10..40 or
/// 0x8c..0x97): Sora first, then the opponents. Returns who took one
/// (side 0 or 1) for the log.
fn tick_orbs(
    orbs: &mut Vec<StruggleOrb>,
    world: &RoomWorld,
    sora: ([f32; 3], f32, bool),
    opponents: &[[f32; 3]],
    lift: f32,
    sounds: &mut Vec<(u32, &'static str, [f32; 3])>,
) -> Vec<usize> {
    let mut taken = Vec::new();
    let store = enemy_script::fighters_teamwork();
    // [I] A taker's middle is Sora's lift above where it stands.
    let middle = |p: [f32; 3]| [p[0], p[1] + lift, p[2]];
    orbs.retain_mut(|s| {
        if s.model == OrbModel::Colosseum {
            return colosseum_tick(s, world, middle(sora.0), sounds);
        }
        // FUN_14040ff50 → FUN_140413650 mode 0: a taken orb flies into its
        // taker (FUN_1404130a0) and goes when its time is up or the taker is.
        if let Some(f) = s.orb.flight {
            let to = match f.by {
                0 => Some(sora.0),
                k => opponents.get(k as usize - 1).copied(),
            };
            return to.is_some_and(|p| s.orb.fly(middle(p)));
        }
        let [x, y, z] = s.orb.position;
        let floor = world.floor(x, z, y + 30.).unwrap_or(y.min(0.));
        // FUN_1404132d0's bounce plays the template's sound.
        if s.orb.tick(floor).is_some() {
            sounds.push((BOUNCE_SOUND, "struggle_orb_bounce", s.orb.position));
        }
        let (at, draw, free) = sora;
        let taker = if free && reaches(&s.orb, at, draw) {
            Some((0, at))
        } else {
            opponents
                .iter()
                .position(|&p| reaches(&s.orb, p, 0.))
                .map(|i| (i + 1, opponents[i]))
        };
        let Some((by, body)) = taker else {
            return true;
        };
        let side = by.min(1);
        if let Ok(mut t) = store.lock() {
            let v = t.count(side as i32).map_or(0, |c| c.value);
            t.set_count(side as i32, v + 1);
        }
        taken.push(side);
        let to = middle(body);
        s.orb.take_off_raised(CENTRE, to, by as u8);
        sounds.push((PICKUP_SOUND, "struggle_orb_pickup", to));
        true
    });
    taken
}

/// One tick of a Coliseum prize (FUN_140414cc0): it falls and bounces
/// (FUN_1404132d0), and once it has bounced (+0x40) and falls again (+0x30
/// downward) it flies into Sora (FUN_140414a10 -> FUN_140413650 mode 0,
/// whose start plays the pickup sound). False when its flight is over.
fn colosseum_tick(
    s: &mut StruggleOrb,
    world: &RoomWorld,
    sora: [f32; 3],
    sounds: &mut Vec<(u32, &'static str, [f32; 3])>,
) -> bool {
    if s.orb.flight.is_some() {
        return s.orb.fly(sora);
    }
    let [x, y, z] = s.orb.position;
    let floor = world.floor(x, z, y + 30.).unwrap_or(y.min(0.));
    if s.orb.tick(floor).is_some() {
        sounds.push((BOUNCE_SOUND, "colosseum_prize_bounce", s.orb.position));
    }
    if s.orb.bounces > 0 && s.orb.velocity[1] < 0. {
        s.orb.take_off_raised(s.centre(), sora, 0);
        sounds.push((PICKUP_SOUND, "colosseum_prize_pickup", sora));
    }
    true
}

/// The room's step for the orbs, after the hits: Sora reaches them unless he
/// is down or reeling (motions 10..=39); then the opponents still standing.
pub fn step(game: &mut Game, actors: &[enemy_gallery::GalleryActor], tick: u64) {
    if game.battle_rules.struggle_orbs.is_empty() {
        return;
    }
    let player = &game.sora.player;
    let reeling = (10..=39).contains(&player.motion_id(&game.clips));
    let sora = (
        player.position,
        player.abilities.draw,
        !player.dead() && !reeling,
    );
    let opponents: Vec<[f32; 3]> = actors
        .iter()
        .filter_map(|a| a.battle.as_ref())
        .filter(|b| b.brain.alive())
        .map(|b| b.brain.position())
        .collect();
    let mut orbs = std::mem::take(&mut game.battle_rules.struggle_orbs);
    let mut sounds = Vec::new();
    let lift = game.magic.as_ref().map_or(85., |m| m.src.body_lift);
    let taken = tick_orbs(&mut orbs, &game.world, sora, &opponents, lift, &mut sounds);
    game.sound_requests.sound_at.extend(sounds);
    game.battle_rules.struggle_orbs = orbs;
    for side in taken {
        game.event(serde_json::json!({"event":"struggle_orb_taken","tick":tick,"side":side}));
    }
}
