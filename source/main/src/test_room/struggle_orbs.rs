//! The Struggle's orbs (`YS::PRIZE_TT`, objentry 0x5f4, placed by the
//! matches' sets): a hit on either side knocks orbs out of its count
//! (FUN_140410100, called from the damage routine FUN_1403d2fe0), and a
//! landed orb goes to the first fighter that reaches it (slot 44,
//! FUN_14040ff50), whose count gains one. Count 0 is Sora's, count 1 the
//! opponent's (`~(+0x6c8 >> 7) & 1`: the leader bit). [Not built] The orbs
//! are not drawn.
use super::*;
use player::enemy_prizes::Orb;

/// The objentry of `PRIZE_TT`.
pub const PRIZE_TT: u32 = 0x5f4;

/// Templates 0x1405ce6e0: the pickup centre sits this far above the orb,
/// and its se000 sounds on a bounce (+8) and on pickup (+0xc).
pub const CENTRE: f32 = 27.9;
const BOUNCE_SOUND: u32 = 0x29;
const PICKUP_SOUND: u32 = 0x2a;

/// A Struggle orb out in the room, and the template it was made from
/// (Sora's orbs are template 0, the opponent's template 2).
#[derive(Clone, Copy, Debug)]
pub struct StruggleOrb {
    pub orb: Orb,
    pub template: u8,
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
    sounds: &mut Vec<(u32, &'static str, [f32; 3])>,
) -> Vec<usize> {
    let mut taken = Vec::new();
    let store = enemy_script::fighters_teamwork();
    orbs.retain_mut(|s| {
        let [x, y, z] = s.orb.position;
        let floor = world.floor(x, z, y + 30.).unwrap_or(y.min(0.));
        // FUN_1404132d0's bounce plays the template's sound.
        if s.orb.tick(floor).is_some() {
            sounds.push((BOUNCE_SOUND, "struggle_orb_bounce", s.orb.position));
        }
        let (at, draw, free) = sora;
        let side = if free && reaches(&s.orb, at, draw) {
            Some(0)
        } else {
            opponents
                .iter()
                .any(|&p| reaches(&s.orb, p, 0.))
                .then_some(1)
        };
        let Some(side) = side else {
            return true;
        };
        if let Ok(mut t) = store.lock() {
            let v = t.count(side as i32).map_or(0, |c| c.value);
            t.set_count(side as i32, v + 1);
        }
        taken.push(side);
        sounds.push((PICKUP_SOUND, "struggle_orb_pickup", s.orb.position));
        false
    });
    taken
}

/// The room's step for the orbs, after the hits: Sora reaches them unless he
/// is down or reeling (motions 10..=39); then the opponents still standing.
pub fn step(game: &mut Game, actors: &[enemy_gallery::GalleryActor], tick: u64) {
    if !game.struggle_prize || game.struggle_orbs.is_empty() {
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
    let mut orbs = std::mem::take(&mut game.struggle_orbs);
    let mut sounds = Vec::new();
    let taken = tick_orbs(&mut orbs, &game.world, sora, &opponents, &mut sounds);
    game.sound_at.extend(sounds);
    game.struggle_orbs = orbs;
    for side in taken {
        game.event(serde_json::json!({"event":"struggle_orb_taken","tick":tick,"side":side}));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hit_knocks_out_three_or_fifteen_by_its_reaction_class() {
        assert_eq!(knocked_out(0), 3);
        assert_eq!(knocked_out(2), 3);
        assert_eq!(knocked_out(6), 3);
        assert_eq!(knocked_out(7), 15);
        assert_eq!(knocked_out(5), 15);
        assert_eq!(knocked_out(0xe), 15);
        assert_eq!(knocked_out(1), 0);
        assert_eq!(knocked_out(0xc), 0);
        assert_eq!(knocked_out(0x20), 0);
    }

    #[test]
    fn a_landed_orb_is_reached_from_its_centre() {
        let mut orb = Orb::spawn(0, [0., 0., 0.], [0.5, 0.5, 0.5]);
        orb.position = [100., 0., 0.];
        assert!(!reaches(&orb, [0., 0., 0.], 0.));
        orb.landed = true;
        assert!(reaches(&orb, [0., 0., 0.], 0.));
        assert!(!reaches(&orb, [130., 0., 0.].map(|v: f32| v * 2.), 0.));
        assert!(reaches(&orb, [-30., 0., 0.], 10.));
        // 27.9 above the orb, so a body more than 30 off that misses.
        assert!(!reaches(&orb, [100., -5., 0.], 0.));
    }
}
