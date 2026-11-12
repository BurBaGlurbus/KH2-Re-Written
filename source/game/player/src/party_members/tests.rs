use super::*;
use crate::Collided;

struct Flat;
impl World for Flat {
    fn floor(&self, _: f32, _: f32, _: f32) -> Option<f32> {
        Some(0.)
    }
    fn resolve_walls(&self, p: [f32; 2], _: f32, _: f32, _: f32) -> [f32; 2] {
        p
    }
    fn collide(&self, start: Vec3, d: Vec3, _: bool, _: &Body) -> Collided {
        Collided {
            position: [start[0] + d[0], 0., start[2] + d[2]],
            on_floor: true,
        }
    }
}
const BODY: Body = Body {
    radius: 30.,
    height: 140.,
    step: 24.,
};
fn length(m: u16) -> Option<u32> {
    matches!(m, 151 | 152).then_some(60)
}
fn no_root(_: u16, _: u32) -> Vec3 {
    [0.; 3]
}
fn no_actionable(_: u16) -> Option<u32> {
    None
}
/// Every spell equipped, no items.
const EVERY: Save = {
    let mut s = Save::EMPTY;
    let ids = [0xa5, 0xa6, 0xa7, 0xa8, 0x1a7, 0x1ad, 0x1a9];
    let mut k = 0;
    while k < ids.len() {
        s.abilities[k] = 0x8000 | ids[k];
        k += 1;
    }
    s
};

/// [`EVERY`] with these items in its slots.
const fn with_items(items: [u16; 5]) -> Save {
    let mut s = EVERY;
    let mut k = 0;
    while k < 5 {
        s.items[k] = items[k];
        k += 1;
    }
    s.item_slots = 5;
    s
}
pub(super) fn test_sstm() -> Sstm {
    let mut record = [0u8; 0x48];
    for (at, v) in [
        (0x14usize, 16f32),
        (0x18, 0.8),
        (0x1c, 0.1),
        (0x20, 0.8),
        (0x24, 24.),
        (0x28, 40.),
        (0x2c, 8.),
        (0x30, 200.),
        (0x34, 200.),
        (0x38, 0.048),
    ] {
        record[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
    Sstm::read(&record).unwrap()
}
pub(super) fn test_rates() -> party_hit::Rates {
    party_hit::Rates {
        revive_keep: 0.5,
        revive_hp: 0.5,
        ko_speed: 8.,
    }
}
fn no_range(m: u16) -> Option<(u32, u32)> {
    match m {
        191 => Some((50, 380)),
        194 => Some((92, 330)),
        _ => None,
    }
}
fn scene(leader: Vec3, target: Option<Target>, world: &Flat) -> Scene<'_, Flat> {
    Scene {
        leader,
        leader_yaw: 0.,
        target,
        world,
        body: BODY,
        length: &length,
        root: &no_root,
        busy: false,
        spells: false,
        centre: None,
        leader_y: 0.,
        range: &no_range,
        mp: None,
        hp: [None; 3],
        mp_all: [None; 3],
        save: &EVERY,
        actionable: &no_actionable,
        sstm: test_sstm(),
        rates: test_rates(),
        battle: true,
        scripted: None,
        can_bash: true,
        clips: None,
    }
}

#[test]
fn a_distant_member_walks_then_runs_and_settles_at_the_goal() {
    let mut f = Follower::spawn([0., 0., 0.], 0., 0);
    let leader = [0., 0., 600.];
    let mut gaits = Vec::new();
    for _ in 0..400 {
        f.tick(&DONALD, &scene(leader, None, &Flat));
        if gaits.last() != Some(&f.gait) {
            gaits.push(f.gait);
        }
    }
    assert_eq!(gaits, vec![Gait::Walk, Gait::Run, Gait::Walk, Gait::Stand]);
    let goal = f.goal(leader, 0.);
    let d = (goal[0] - f.position[0]).hypot(goal[2] - f.position[2]);
    assert!(d < 200., "{d}");
}

#[test]
fn the_two_slots_stand_on_either_side_behind_the_leader() {
    let a = Follower::spawn([0.; 3], 0., 0).goal([0.; 3], 0.);
    let b = Follower::spawn([0.; 3], 0., 1).goal([0.; 3], 0.);
    assert!(a[0] > 0. && b[0] < 0. || a[0] < 0. && b[0] > 0.);
    assert!(a[2] < 0. && b[2] < 0.);
}

#[test]
fn a_member_closes_in_on_the_enemy_and_attacks_in_range() {
    let mut f = Follower::spawn([0.; 3], 0., 0);
    let t = Target {
        position: [0., 0., 500.],
        radius: 40.,
    };
    let mut started = None;
    for tick in 0..200 {
        f.tick(&DONALD, &scene([0.; 3], Some(t), &Flat));
        if f.attack.is_some() && started.is_none() {
            started = Some((tick, f.position[2]));
        }
    }
    let (_, z) = started.expect("an attack starts");
    // Within the longest record's reach plus the target's radius.
    assert!(500. - z <= 200. + 40. + 1., "{z}");
}

#[test]
fn attacks_play_to_their_end_and_never_repeat_three_times() {
    // No hops: they would carry the member out of one record's reach.
    let mut f = Follower::spawn([0., 0., 400.], 0., 0).with_personality(Personality {
        hop_chance: 0.,
        ..DONALD_PERSONALITY
    });
    let t = Target {
        position: [0., 0., 480.],
        radius: 40.,
    };
    let mut chosen = Vec::new();
    for _ in 0..3000 {
        let before = f.attack;
        f.tick(&DONALD, &scene([0.; 3], Some(t), &Flat));
        if before.is_none()
            && let Some(a) = f.attack
        {
            chosen.push(a.record);
        }
    }
    assert!(chosen.len() > 10, "{}", chosen.len());
    assert!(
        chosen
            .windows(4)
            .all(|w| !(w[0] == w[1] && w[1] == w[2] && w[2] == w[3]))
    );
    assert!(chosen.contains(&0) && chosen.contains(&1));
}

fn spell_length(m: u16) -> Option<u32> {
    matches!(m, 151 | 152 | 191 | 192).then_some(60)
}

fn spell_scene<'a>(
    t: Option<Target>,
    world: &'a Flat,
    mp: (i32, i32, bool),
    hp: [Option<(i32, i32)>; 3],
) -> Scene<'a, Flat> {
    Scene {
        leader: [0.; 3],
        leader_yaw: 0.,
        target: t,
        world,
        body: BODY,
        length: &spell_length,
        root: &no_root,
        busy: false,
        spells: true,
        centre: t.map(|t| t.position),
        leader_y: 0.,
        range: &no_range,
        mp: Some(mp),
        hp,
        mp_all: [None; 3],
        save: &EVERY,
        actionable: &no_actionable,
        sstm: test_sstm(),
        rates: test_rates(),
        battle: true,
        scripted: None,
        can_bash: true,
        clips: None,
    }
}

#[test]
fn spells_need_the_permit_and_an_mp_bar_that_is_not_charging() {
    let t = Target {
        position: [0., 0., 300.],
        radius: 40.,
    };
    // Full MP: the permit odds are 1; the member casts something.
    let mut f = Follower::spawn([0., 0., 100.], 0., 0);
    let mut spells = 0;
    for _ in 0..4000 {
        f.tick(
            &DONALD,
            &spell_scene(Some(t), &Flat, (100, 100, false), [Some((20, 20)); 3]),
        );
        if f.attack.is_some_and(|a| a.spell.is_some() && a.tick == 0) {
            spells += 1;
        }
    }
    assert!(spells > 5, "{spells}");
    // An MP Charge running: no spell is ever chosen.
    let mut f = Follower::spawn([0., 0., 100.], 0., 0);
    for _ in 0..4000 {
        f.tick(
            &DONALD,
            &spell_scene(Some(t), &Flat, (0, 100, true), [Some((20, 20)); 3]),
        );
        assert!(f.attack.is_none_or(|a| a.spell.is_none()));
    }
}

#[test]
fn blizzard_waits_for_distance_and_fire_for_the_enemy_to_be_near() {
    // At 600 only Blizzard (250-750) is in range.
    let mut f = Follower::spawn([0., 0., 0.], 0., 0);
    f.permit = true;
    let t = Target {
        position: [0., 0., 600.],
        radius: 40.,
    };
    let scene = spell_scene(Some(t), &Flat, (100, 100, false), [Some((20, 20)); 3]);
    let ready: Vec<u8> = DONALD
        .iter()
        .filter(|r| r.item.is_none() && f.eligible(r, &t) && f.spell_ready(r, &scene))
        .map(|r| r.id)
        .collect();
    assert_eq!(ready, vec![58]);
}

/// Donald's new-game record (plrp row 1): Potion and Ether, Thunder and
/// Cure equipped.
fn donald_new_game() -> Save {
    Save::new_game(2, &[0x8001, 0x8003, 0x80a7, 0x80a8], |id| id <= 7)
}

#[test]
fn frequencies_are_indexed_by_item_then_by_ability() {
    assert_eq!(frequency_index(1), Some(0));
    assert_eq!(frequency_index(7), Some(6));
    assert_eq!(frequency_index(0xa7), Some(9));
    assert_eq!(frequency_index(0x1ad), Some(8));
    assert_eq!(frequency_index(8), None);
}

#[test]
fn a_new_game_record_fills_items_and_equipped_abilities() {
    let s = donald_new_game();
    assert_eq!((s.count(1), s.count(3), s.count(2)), (1, 1, 0));
    assert_eq!(s.spell_frequency(Spell::Thunder), Some(frequency::FREE));
    assert_eq!(s.spell_frequency(Spell::Fire), None);
    let mut s = s;
    assert!(s.take(1) && !s.take(1));
    // Held but not equipped, or equipped but off: refused.
    let mut held = Save::EMPTY;
    held.abilities[0] = 0xa6;
    assert_eq!(held.spell_frequency(Spell::Blizzard), None);
    let mut off = EVERY;
    off.frequency[ability_of(Spell::Blizzard).unwrap().1] = frequency::OFF;
    assert_eq!(off.spell_frequency(Spell::Blizzard), None);
}

#[test]
fn the_frequencies_decide_when_a_spell_is_chosen() {
    // At 600 only Blizzard (250-750) is in range.
    let t = Target {
        position: [0., 0., 600.],
        radius: 40.,
    };
    let pick = |save: &Save, mp: i32, history: [u8; 3]| {
        let mut f = Follower::spawn([0., 0., 0.], 0., 0);
        f.permit = true;
        f.history = history;
        let mut scene = spell_scene(Some(t), &Flat, (mp, 100, false), [Some((20, 20)); 3]);
        scene.save = save;
        f.choose(&DONALD, &t, &scene).map(|r| r.id)
    };
    let mut s = EVERY;
    let k = ability_of(Spell::Blizzard).unwrap().1;
    assert_eq!(pick(&s, 100, [255; 3]), Some(58));
    // A fourth Blizzard in a row is not taken while no Rare entry stands in.
    assert_eq!(pick(&s, 100, [58; 3]), None);
    // Not equipped: never.
    assert_eq!(pick(&donald_new_game(), 100, [255; 3]), None);
    // Well-Balanced needs the MP for its cost.
    s.frequency[k] = frequency::WELL_BALANCED;
    assert_eq!(pick(&s, 100, [255; 3]), Some(58));
    assert_eq!(pick(&s, 1, [255; 3]), None);
    // Rare: only in place of a fourth repeat.
    s.frequency[k] = frequency::RARE;
    assert_eq!(pick(&s, 100, [255; 3]), None);
}

#[test]
fn cure_heals_the_partner_in_need_then_itself_then_sora_then_the_other_member() {
    let f = Follower::spawn([0.; 3], 0., 0); // Donald: party slot 1
    // Sora at a quarter of his HP is the partner in need, whoever else
    // is hurt.
    assert_eq!(
        f.heal_target(0.4, &[Some((5, 20)), Some((1, 20)), Some((1, 20))]),
        Some(0)
    );
    // Else Donald himself under 0.4 (8 of 20).
    assert_eq!(
        f.heal_target(0.4, &[Some((20, 20)), Some((7, 20)), Some((20, 20))]),
        Some(1)
    );
    // Goofy at a quarter is the partner in need before Donald's 0.4.
    assert_eq!(
        f.heal_target(0.4, &[Some((20, 20)), Some((7, 20)), Some((5, 20))]),
        Some(2)
    );
    // Nobody under 0.4: no heal.
    assert_eq!(
        f.heal_target(0.4, &[Some((20, 20)), Some((20, 20)), Some((20, 20))]),
        None
    );
    // Sora alone under 0.4 but above a quarter (7 of 20).
    assert_eq!(
        f.heal_target(0.4, &[Some((7, 20)), Some((20, 20)), Some((20, 20))]),
        Some(0)
    );
}

#[test]
fn turbo_waits_for_its_range_then_dashes_fifteen_a_tick_at_the_target() {
    let mut f = Follower::spawn([0.; 3], 0., 1);
    let t = Target {
        position: [0., 0., 6000.],
        radius: 40.,
    };
    f.begin(&GOOFY[6], &t, 0);
    let scene = |t: Target| Scene {
        centre: Some(t.position),
        length: &|m| matches!(m, 194).then_some(400),
        ..spell_scene(Some(t), &Flat, (100, 100, false), [None; 3])
    };
    let mut z_at = Vec::new();
    for _ in 0..400 {
        f.tick(&GOOFY, &scene(t));
        z_at.push(f.position[2]);
    }
    // Motionless before the range opens (attack tick 92 is index 91).
    assert!(z_at[..91].iter().all(|&z| z == 0.), "{}", z_at[90]);
    // Fifteen a tick inside it, straight along the target's bearing.
    assert!((z_at[92] - z_at[91] - 15.).abs() < 1e-3);
    // And it stops when the range ends (attack tick 330).
    assert_eq!(z_at[340], z_at[345]);
    assert!(z_at[345] > 3000.);
}

fn all_motions(_: u16) -> Option<u32> {
    Some(70)
}
fn ready_at_58(_: u16) -> Option<u32> {
    Some(58)
}
fn reaction_scene<'a>(world: &'a Flat, target: Option<Target>, battle: bool) -> Scene<'a, Flat> {
    Scene {
        leader: [0., 0., 0.],
        leader_yaw: 0.,
        target,
        world,
        body: BODY,
        length: &all_motions,
        root: &no_root,
        busy: false,
        spells: false,
        centre: None,
        leader_y: 0.,
        range: &no_range,
        mp: None,
        hp: [None; 3],
        mp_all: [None; 3],
        save: &EVERY,
        actionable: &ready_at_58,
        sstm: test_sstm(),
        rates: test_rates(),
        battle,
        scripted: None,
        can_bash: true,
        clips: None,
    }
}
fn claw_hit() -> Hit {
    Hit {
        reaction: 3,
        original: 3,
        direction: [0., -1.],
        high: true,
        knockback: [0x7fff, 0],
    }
}

#[test]
fn a_hit_ends_the_attack_and_locks_the_member_until_the_reaction_lets_it_act() {
    let t = Target {
        position: [0., 0., 100.],
        radius: 40.,
    };
    let mut f = Follower::spawn([0., 0., 0.], 0., 0);
    f.begin(&DONALD[0], &t, 0);
    assert!(f.attack.is_some());
    let sstm = test_sstm();
    let motion = f.react(&claw_hit(), &sstm, &Flat, &|m| m < 100);
    assert_eq!(motion, Some(10));
    assert!(f.attack.is_none());
    assert_eq!(f.motion(), 10);
    // An enemy stands in range, yet nothing is chosen while locked.
    for _ in 0..57 {
        f.tick(&DONALD, &reaction_scene(&Flat, Some(t), true));
        assert_eq!(f.motion(), 10);
        assert!(f.attack.is_none());
    }
    f.tick(&DONALD, &reaction_scene(&Flat, Some(t), true));
    assert!(f.reaction.is_none());
    // The slide carried the member along the hit, toward -z.
    assert!(f.position[2] < -30.);
    // Free again: the next tick decides.
    f.tick(&DONALD, &reaction_scene(&Flat, Some(t), true));
    assert!(f.attack.is_some() || f.gait != Gait::Stand);
}

#[test]
fn a_ko_member_plays_its_reaction_then_lies_down_until_the_timer_and_a_heal() {
    let mut f = Follower::spawn([0., 0., 0.], 0., 0);
    let sstm = test_sstm();
    f.ko(3600.);
    f.react(&claw_hit(), &sstm, &Flat, &|m| m < 100);
    // The killing blow's reaction plays out first.
    for _ in 0..40 {
        f.tick(&DONALD, &reaction_scene(&Flat, None, false));
        assert_eq!(f.motion(), 10);
    }
    for _ in 0..40 {
        f.tick(&DONALD, &reaction_scene(&Flat, None, false));
    }
    assert_eq!(f.motion(), party_hit::motion::DEAD);
    // Outside battle the timer falls 8 a tick: 3600 lasts 450 ticks
    // from the KO.
    let mut ticks = 80;
    while !f.revive_due() {
        f.tick(&DONALD, &reaction_scene(&Flat, None, false));
        ticks += 1;
        assert!(ticks < 1000);
    }
    assert_eq!(ticks, 450);
    assert_eq!(f.motion(), party_hit::motion::DEAD);
    // The heal gets it up with motion 55, then it acts again.
    f.revive(&sstm);
    assert!(f.down.is_none());
    assert_eq!(f.motion(), party_hit::motion::REVIVE);
    for _ in 0..58 {
        f.tick(&DONALD, &reaction_scene(&Flat, None, false));
    }
    assert!(f.reaction.is_none());
    assert_eq!(f.motion(), 0);
}

#[test]
fn the_ko_timer_runs_at_one_a_tick_in_battle() {
    let mut f = Follower::spawn([0., 0., 0.], 0., 0);
    f.ko(100.);
    for _ in 0..99 {
        f.tick(&DONALD, &reaction_scene(&Flat, None, true));
    }
    assert!(!f.revive_due());
    f.tick(&DONALD, &reaction_scene(&Flat, None, true));
    assert!(f.revive_due());
}

#[test]
fn a_guard_bounce_slides_the_member_back_and_returns_it_to_the_ai() {
    let mut f = Follower::spawn([0., 0., 0.], 0., 0);
    let sstm = test_sstm();
    assert_eq!(f.bounce(&sstm, &Flat, &|_| true), Some(41));
    assert_eq!(f.motion(), 41);
    for _ in 0..70 {
        f.tick(&DONALD, &reaction_scene(&Flat, None, true));
    }
    assert!(f.reaction.is_none());
    // Facing +z, so the slide went toward -z.
    assert!(f.position[2] < -30.);
}

/// A flat floor at 0 that stops a fall.
struct Ground;
impl World for Ground {
    fn floor(&self, _: f32, _: f32, _: f32) -> Option<f32> {
        Some(0.)
    }
    fn resolve_walls(&self, p: [f32; 2], _: f32, _: f32, _: f32) -> [f32; 2] {
        p
    }
    fn collide(&self, start: Vec3, d: Vec3, _: bool, _: &Body) -> Collided {
        let y = start[1] + d[1];
        Collided {
            position: [start[0] + d[0], y.max(0.), start[2] + d[2]],
            on_floor: y <= 0. && d[1] <= 0.,
        }
    }
}

/// The air attack's motion ends well before the jump does.
fn air_length(m: u16) -> Option<u32> {
    Some(if m == 181 { 20 } else { 70 })
}

fn air_scene<'a>(world: &'a Ground, target: Option<Target>) -> Scene<'a, Ground> {
    Scene {
        leader: [0.; 3],
        leader_yaw: 0.,
        target,
        world,
        body: BODY,
        length: &air_length,
        root: &no_root,
        busy: false,
        spells: false,
        centre: None,
        leader_y: 0.,
        range: &no_range,
        mp: None,
        hp: [None; 3],
        mp_all: [None; 3],
        save: &EVERY,
        actionable: &ready_at_58,
        sstm: test_sstm(),
        rates: test_rates(),
        battle: true,
        scripted: None,
        can_bash: true,
        clips: None,
    }
}

#[test]
fn an_air_attack_needs_a_target_above_and_jumps_to_it_then_lands() {
    let high = Target {
        position: [0., 200., 150.],
        radius: 40.,
    };
    let level = Target {
        position: [0., 0., 150.],
        radius: 40.,
    };
    let mut f = Follower::spawn([0.; 3], 0., 0);
    // 200 above is inside the air window (100-385) and outside the
    // ground one (-100-150, each widened by the radius).
    assert!(f.eligible(&DONALD[2], &high));
    assert!(!f.eligible(&DONALD[0], &high));
    assert!(!f.eligible(&DONALD[2], &level));
    assert!(f.eligible(&DONALD[0], &level));
    f.begin(&DONALD[2], &high, 0);
    let mut peak = 0f32;
    let mut played = Vec::new();
    for _ in 0..400 {
        f.tick(&DONALD, &air_scene(&Ground, Some(high)));
        peak = peak.max(f.position[1]);
        if played.last() != Some(&f.motion()) {
            played.push(f.motion());
        }
        // Stop when the land motion lets the AI act again.
        if played.contains(&5) && f.reaction.is_none() {
            break;
        }
    }
    // The jump clears the target's height, carries the member toward
    // it, and ends with the fall and land motions before the AI resumes.
    assert!(peak >= 200., "{peak}");
    assert!(f.position[2] > 100.);
    assert_eq!(f.position[1], 0.);
    assert!(f.air.is_none() && f.reaction.is_none());
    assert_eq!(&played[..3], &[181, FALL, 5]);
}

#[test]
fn a_hit_in_the_air_cancels_the_air_attack() {
    let high = Target {
        position: [0., 200., 150.],
        radius: 40.,
    };
    let mut f = Follower::spawn([0.; 3], 0., 0);
    f.begin(&DONALD[2], &high, 0);
    for _ in 0..10 {
        f.tick(&DONALD, &air_scene(&Ground, Some(high)));
    }
    assert!(f.position[1] > 0. && f.air.is_some());
    f.react(&claw_hit(), &test_sstm(), &Ground, &|m| m < 100);
    assert!(f.attack.is_none() && f.air.is_none());
}

fn item_scene<'a>(
    hp: [Option<(i32, i32)>; 3],
    mp: [Option<(i32, i32)>; 3],
    save: &'a Save,
    target: Option<Target>,
) -> Scene<'a, Flat> {
    Scene {
        hp,
        mp_all: mp,
        save,
        target,
        spells: true,
        mp: Some((100, 100, false)),
        ..spell_scene(target, &Flat, (100, 100, false), hp)
    }
}

const STOCK: Save = with_items([1, 2, 3, 5, 6]);

#[test]
fn an_hp_item_goes_to_the_first_member_under_45_percent() {
    let f = Follower::spawn([0.; 3], 0., 0);
    let full = Some((100, 100));
    // Donald (own slot 1) at 44: the Potion for himself.
    let s = item_scene([full, Some((44, 100)), full], [None; 3], &STOCK, None);
    assert_eq!(f.item_pick(ItemNeed::Hp, &s), Some((1, 1)));
    // 45 is not under 45.
    let s = item_scene([full, Some((45, 100)), full], [None; 3], &STOCK, None);
    assert_eq!(f.item_pick(ItemNeed::Hp, &s), None);
    // Sora under 45 and above a quarter: Sora, before Goofy.
    let s = item_scene(
        [Some((30, 100)), full, Some((40, 100))],
        [None; 3],
        &STOCK,
        None,
    );
    assert_eq!(f.item_pick(ItemNeed::Hp, &s).map(|p| p.1), Some(0));
    // Two members under it: the Mega-Potion first; without one, the
    // Potion (the list order, FUN_1401cc970).
    let s = item_scene(
        [Some((30, 100)), full, Some((10, 100))],
        [None; 3],
        &STOCK,
        None,
    );
    assert_eq!(f.item_pick(ItemNeed::Hp, &s).map(|p| p.0), Some(5));
    let no_mega = with_items([1, 0, 0, 0, 0]);
    let s = item_scene(
        [Some((30, 100)), full, Some((10, 100))],
        [None; 3],
        &no_mega,
        None,
    );
    assert_eq!(f.item_pick(ItemNeed::Hp, &s).map(|p| p.0), Some(1));
    // Nothing in the slots, nothing used.
    let none = EVERY;
    let s = item_scene([Some((30, 100)), full, full], [None; 3], &none, None);
    assert_eq!(f.item_pick(ItemNeed::Hp, &s), None);
}

#[test]
fn a_partner_in_need_is_the_hp_items_target_first() {
    let f = Follower::spawn([0.; 3], 0., 0);
    let full = Some((100, 100));
    // Sora at a quarter and Donald under 45: Sora is served.
    let s = item_scene(
        [Some((25, 100)), Some((40, 100)), full],
        [None; 3],
        &STOCK,
        None,
    );
    assert_eq!(f.item_pick(ItemNeed::Hp, &s).map(|p| p.1), Some(0));
}

#[test]
fn an_mp_item_prefers_ether_and_the_mega_one_for_two() {
    let f = Follower::spawn([0.; 3], 0., 1);
    let hp = [Some((100, 100)); 3];
    // Goofy (own slot 2) at 40% MP: the Ether for himself.
    let mp = [Some((100, 100)), Some((100, 100)), Some((40, 100))];
    let s = item_scene(hp, mp, &STOCK, None);
    assert_eq!(f.item_pick(ItemNeed::Mp, &s), Some((3, 2)));
    // Two under it: the Mega-Ether.
    let mp = [Some((10, 100)), Some((100, 100)), Some((40, 100))];
    let s = item_scene(hp, mp, &STOCK, None);
    assert_eq!(f.item_pick(ItemNeed::Mp, &s), Some((6, 2)));
    // A dead member needs no MP.
    let dead = [Some((100, 100)), Some((0, 100)), Some((100, 100))];
    let mp = [Some((100, 100)), Some((0, 100)), Some((100, 100))];
    let s = item_scene(dead, mp, &STOCK, None);
    assert_eq!(f.item_pick(ItemNeed::Mp, &s), None);
}

#[test]
fn a_partner_in_need_is_served_before_the_attacks() {
    let t = Target {
        position: [0., 0., 100.],
        radius: 40.,
    };
    let mut f = Follower::spawn([0.; 3], 0., 0);
    // Sora at a quarter, an enemy in reach and an item in the slots.
    let full = Some((100, 100));
    let s = Scene {
        length: &all_motions,
        ..item_scene([Some((25, 100)), full, full], [None; 3], &STOCK, Some(t))
    };
    let mut used = false;
    for _ in 0..20 {
        f.tick(&DONALD, &s);
        if let Some(a) = f.attack {
            // Cure or the item, never a weapon swing.
            assert!(a.item.is_some() || a.spell == Some(Spell::Cure), "{a:?}");
            used = true;
            break;
        }
    }
    assert!(used);
}

#[test]
fn a_scripted_bash_follows_the_engine_and_ends_when_it_says() {
    let mut f = Follower::spawn([0., 0., 0.], 0., 1);
    let t = Target {
        position: [0., 0., 500.],
        radius: 40.,
    };
    let bash = GOOFY
        .iter()
        .find(|r| r.spell == Some(Spell::Bash))
        .expect("Goofy has the Bash");
    f.begin(bash, &t, 0);
    // Before the room has started the engine's act the member waits.
    let waiting = Scene {
        ..spell_scene(Some(t), &Flat, (100, 100, false), [None; 3])
    };
    f.tick(&GOOFY, &waiting);
    assert_eq!(f.motion(), 192);
    let running = Scene {
        scripted: Some(Scripted {
            motion: 192,
            tick: 12,
            serial: 1,
            blend: 0.,
            queue: [None; 2],
            position: [5., 0., 7.],
            yaw: 0.5,
            done: false,
        }),
        ..spell_scene(Some(t), &Flat, (100, 100, false), [None; 3])
    };
    f.tick(&GOOFY, &running);
    assert_eq!(
        (f.position, f.yaw, f.motion(), f.tick),
        ([5., 0., 7.], 0.5, 192, 12)
    );
    let over = Scene {
        scripted: Some(Scripted {
            motion: 0,
            tick: 0,
            serial: 2,
            blend: 0.,
            queue: [None; 2],
            position: [5., 0., 9.],
            yaw: 0.5,
            done: true,
        }),
        ..spell_scene(Some(t), &Flat, (100, 100, false), [None; 3])
    };
    f.tick(&GOOFY, &over);
    assert!(f.attack.is_none());
    assert_eq!(f.position, [5., 0., 9.]);
}

#[test]
fn the_bash_needs_the_script_and_a_target_250_to_750_away() {
    let f = Follower::spawn([0.; 3], 0., 1);
    let bash = GOOFY.iter().find(|r| r.spell == Some(Spell::Bash)).unwrap();
    let near = Target {
        position: [0., 0., 100.],
        radius: 40.,
    };
    let far = Target {
        position: [0., 0., 500.],
        radius: 40.,
    };
    assert!(!f.eligible(bash, &near));
    assert!(f.eligible(bash, &far));
    // Without the member's script no Bash is chosen.
    let mut s = spell_scene(Some(far), &Flat, (100, 100, false), [None; 3]);
    s.length = &spell_length_with_bash;
    s.can_bash = false;
    assert!(!f.ready(bash, &far, &s) || !s.spells);
}

fn spell_length_with_bash(m: u16) -> Option<u32> {
    matches!(m, 151 | 152 | 191 | 192 | 193 | 194).then_some(60)
}

/// A motion set for the controller: idle (slots 0 battle, 2 field),
/// walk (4, 7), run (8, 11) and the weapon switch (24, 27) with range 0
/// open throughout, the attacks 151 and 152 and the spell motion 192.
struct Set;
impl Clips for Set {
    fn clip(&self, motion: u16, field: bool) -> Option<party_motion::Clip> {
        let (slot, length, loop_top) = match (motion, field) {
            (0, false) => (0, 400, 0),
            (0, true) => (2, 300, 0),
            (1, false) => (4, 52, 0),
            (1, true) => (7, 48, 0),
            (2, false) => (8, 36, 0),
            (2, true) => (11, 36, 0),
            (6, false) => (24, 26, 26),
            (6, true) => (27, 40, 40),
            (151, _) => (604, 64, 64),
            (152, _) => (608, 84, 84),
            (192, _) => (768, 76, 76),
            _ => return None,
        };
        Some(party_motion::Clip {
            slot,
            length,
            loop_top,
        })
    }
    fn range(&self, slot: usize, kind: u8, _: u32) -> bool {
        kind == 0 && slot < 28
    }
}

fn set_length(m: u16) -> Option<u32> {
    Set.clip(m, false).map(|c| c.length + 1)
}

fn set_scene<'a>(target: Option<Target>, leader: Vec3, battle: bool) -> Scene<'a, Flat> {
    Scene {
        leader,
        length: &set_length,
        battle,
        clips: Some(&Set),
        ..scene(leader, target, &Flat)
    }
}

#[test]
fn an_attack_runs_on_its_clock_and_ends_into_the_queued_idle() {
    let t = Target {
        position: [0., 0., 150.],
        radius: 40.,
    };
    let mut f = Follower::spawn([0.; 3], 0., 0);
    f.begin(&DONALD[0], &t, 0);
    // Out of reach of a new decision: no target for the ticks after.
    f.tick(&DONALD, &set_scene(None, [0.; 3], true));
    let a = f.attack.expect("attacking");
    // FUN_1401b0420: the motion starts unblended, the first step jumps
    // from 0 to 2.
    assert_eq!(
        (a.motion, a.tick, a.hold, f.ctl.weight()),
        (151, 2, 0, None)
    );
    assert_eq!(f.ctl.queued().collect::<Vec<_>>(), vec![0]);
    let mut ticks = 1;
    while f.attack.is_some() {
        f.tick(&DONALD, &set_scene(None, [0.; 3], true));
        ticks += 1;
        assert!(ticks < 100);
    }
    // 62 more steps reach tick 64, where the queued idle starts at once.
    assert_eq!(ticks, 63);
    assert_eq!((f.ctl.motion, f.ctl.clip.unwrap().slot), (0, 0));
}

#[test]
fn a_spell_motion_holds_its_first_frame_through_its_blend() {
    let t = Target {
        position: [0., 0., 200.],
        radius: 40.,
    };
    let mut f = Follower::spawn([0.; 3], 0., 0);
    let fire = DONALD
        .iter()
        .find(|r| r.spell == Some(Spell::Fire))
        .unwrap();
    f.begin(fire, &t, 0);
    assert_eq!(f.attack.unwrap().hold, 6);
    let mut ticks = Vec::new();
    for _ in 0..8 {
        f.tick(&DONALD, &set_scene(None, [0.; 3], true));
        ticks.push(f.attack.unwrap().tick);
    }
    // The blend counts 3..8 on the held frame 0, then the frames run.
    assert_eq!(ticks, vec![0, 0, 0, 0, 0, 0, 2, 3]);
}

#[test]
fn the_battle_flag_draws_the_weapon_and_an_idle_loop_end_puts_it_away() {
    let mut f = Follower::spawn([0.; 3], 0., 0);
    // Out of battle the field idle plays.
    f.tick(&DONALD, &set_scene(None, [0.; 3], false));
    assert_eq!(f.ctl.clip.unwrap().slot, 2);
    // The battle flag: the stance turns, idle in it is the switch
    // motion first (FUN_1403c88c0), then the battle idle.
    f.tick(&DONALD, &set_scene(None, [0.; 3], true));
    assert!(f.battle_stance);
    assert_eq!((f.ctl.motion, f.ctl.clip.unwrap().slot), (6, 24));
    for _ in 0..30 {
        f.tick(&DONALD, &set_scene(None, [0.; 3], true));
    }
    assert_eq!(f.ctl.clip.unwrap().slot, 0);
    // The flag drops: the stance holds until the idle loop ends.
    let mut ticks = 0;
    while f.battle_stance {
        f.tick(&DONALD, &set_scene(None, [0.; 3], false));
        ticks += 1;
        assert!(ticks < 500);
    }
    assert!(ticks > 300, "{ticks}");
    f.tick(&DONALD, &set_scene(None, [0.; 3], false));
    assert_eq!((f.ctl.motion, f.ctl.clip.unwrap().slot), (6, 27));
}

#[test]
fn with_no_action_possible_the_member_waits_facing_the_enemy_then_attacks() {
    // The enemy is behind: no record passes the front test.
    let t = Target {
        position: [0., 0., -120.],
        radius: 40.,
    };
    let mut f = Follower::spawn([0.; 3], 0., 0);
    f.tick(&DONALD, &scene([0.; 3], Some(t), &Flat));
    assert!(f.wait.is_some() && f.attack.is_none());
    // Holding, the member stands and turns toward the enemy.
    f.wait = Some(Wait::Hold(30.));
    let mut turned = 0;
    while f.attack.is_none() {
        let before = f.position;
        f.tick(&DONALD, &scene([0.; 3], Some(t), &Flat));
        if f.attack.is_none() {
            assert_eq!(f.position, before);
        }
        turned += 1;
        assert!(turned < 30);
    }
    // Facing it, an attack is possible: the wait ends and it attacks.
    assert!(f.wait.is_none());
}

#[test]
fn after_an_action_a_hop_leaves_the_ground_and_lands() {
    let t = Target {
        position: [0., 0., 150.],
        radius: 40.,
    };
    let mut f = Follower::spawn([0.; 3], 0., 0).with_personality(Personality {
        hop_chance: 1.,
        ..DONALD_PERSONALITY
    });
    f.begin(&DONALD[0], &t, 0);
    let mut peak = 0f32;
    let mut hopped = false;
    for _ in 0..200 {
        f.tick(&DONALD, &air_scene(&Ground, Some(t)));
        peak = peak.max(f.position[1]);
        hopped |= f.hop.is_some();
    }
    // Donald's row: 15 high, back from the enemy.
    assert!(hopped);
    assert!((peak - 15.).abs() < 3., "{peak}");
    assert!(f.position[2] < 0.);
    assert_eq!(f.position[1], 0.);
}

#[test]
fn a_follower_blends_into_a_walk_and_keeps_the_phase_into_the_run() {
    let mut f = Follower::spawn([0.; 3], 0., 0);
    // Settled behind a leader close by, then the leader is far away.
    for _ in 0..20 {
        f.tick(&DONALD, &set_scene(None, [0., 0., 150.], false));
    }
    let mut seen: Vec<(u16, f32, Option<f32>)> =
        vec![(f.ctl.motion, f.ctl.frame(), f.ctl.weight())];
    for _ in 0..120 {
        f.tick(&DONALD, &set_scene(None, [0., 0., 900.], false));
        if seen.last().is_none_or(|s| s.0 != f.ctl.motion) {
            seen.push((f.ctl.motion, f.ctl.frame(), f.ctl.weight()));
        }
    }
    let motions: Vec<u16> = seen.iter().map(|s| s.0).collect();
    assert_eq!(&motions[..3], &[0, 1, 2]);
    // Each change blends over 8 (shown at 3/8 the tick it starts).
    assert_eq!(seen[1].2, Some(3. / 8.));
    assert_eq!(seen[2].2, Some(3. / 8.));
    // The run starts where the walk's phase put it, not at frame 0.
    assert!(seen[2].1 > 0., "{seen:?}");
}
