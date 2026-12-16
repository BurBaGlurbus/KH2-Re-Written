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
//!
//! So do Space Paranoids' prizes (`PRIZE_TR`, objentry 0x74b, class 0xc):
//! scripts make them (`obj_scatter_prize_tr`, `prize_appear_tr`), Sora takes
//! them by the field prizes' reach, and each one he takes adds 1 to the
//! mission's gauge 0 (container slot 44, FUN_14042a8d0 -> FUN_1403dc650 ->
//! FUN_1403fb3a0). `prize_get_all_tr` sends every one still lying out into
//! the object that asks.
//!
//! Mushroom XIII's third game (`PRIZE_M_EX350_03`, objentry 0x9d1, class
//! 0x10, placed in bb13's battle 10) works the same way: its prizes
//! (`prize_appear_xaldin`, 1:363 -> FUN_14042ad40) live 120 ticks, and each
//! one Sora takes adds 1 to the mission's count 0 (slot 44, FUN_14042ac50 ->
//! FUN_1403fb2b0).
//!
//! Olympus Coliseum's training prizes (`PRIZE_HE`, objentry 0x5f3, placed
//! in he00's `b_4a` for Phil's training) are made by every prize drop while
//! one is in the room (FUN_1403dc170 -> FUN_140414700): for each of the drop
//! row's nine counts, that many prizes of the kind's group (0x1405d098e:
//! groups 0, 0, 1, 0, 0, 1, 1, 1, 1). Each one Sora takes (slot 44,
//! FUN_140414600) adds its group's points (0x1405d0478: 10 for group 0, 1
//! for group 1) to the mission's count 0 (FUN_1403fb2b0), the count
//! HE00_MS104A/B fill to clear.
//!
//! The Land of Dragons' prizes (`PRIZE_MU`, objentry 0x5c4, class 4, placed
//! in the morale missions' sets) are made by `obj_scatter_prize_mu` (1:226 ->
//! FUN_140414220): a value split over three groups, the largest first. Each
//! one Sora takes (slot 44, FUN_140414170 -> FUN_1403dc650) adds its group's
//! worth to the mission's gauge 0 (FUN_1403fb3a0), the morale gauge.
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

/// Template 0x1405d5cc0 (`PRIZE_TR`'s): group 0, its centre's height. Its
/// sounds are the Struggle's.
const TRON_CENTRE: f32 = 31.;
/// FUN_140412d40's life (+0x3c, 900 ticks). Under 12 left, FUN_140413a80
/// stops the pickup and fades the alpha with the ticks left; at 0 the prize
/// goes.
const TRON_LIFE: f32 = 900.;
const TRON_FADE: f32 = 12.;
/// Template 0x1405d61e0 (`PRIZE_M_EX350_03`'s): group 0, its centre's
/// height; FUN_14042ad40 sets each one's life (+0x3c) to 120.
const MUSHROOM_CENTRE: f32 = 22.8;
const MUSHROOM_LIFE: f32 = 120.;
/// Templates 0x1405d0458 (`PRIZE_HE`'s): group 0 is the big prize, group 1
/// the small one, each with its centre's height. Their sounds are the
/// Struggle's. FUN_1403dc950 leaves FUN_140412d40's life (900 ticks).
pub const PRIZE_HE: u32 = 0x5f3;
const HE_CENTRE: [f32; 2] = [37.2, 21.7];
const HE_LIFE: f32 = 900.;
/// 0x1405d0478: a taken `PRIZE_HE`'s points by its group.
const HE_POINTS: [i32; 2] = [10, 1];
/// 0x1405d098e: the group of each drop kind's `PRIZE_HE`.
const HE_GROUP: [u8; 9] = [0, 0, 1, 0, 0, 1, 1, 1, 1];

/// Templates 0x1405cfee8 (`PRIZE_MU`'s): groups 0..2, each with its centre's
/// height. Their sounds are the Struggle's. FUN_1403dc950 leaves
/// FUN_140412d40's life (900 ticks).
pub const PRIZE_MU: u32 = 0x5c4;
const MU_CENTRE: [f32; 3] = [40.3, 27.9, 18.6];
const MU_LIFE: f32 = 900.;
/// 0x1405cff18: a group's worth (what a taken one adds to the gauge).
const MU_WORTH: [f32; 3] = [2., 0.5, 0.1];
/// 0x1405d0448: the share of the value each group is made from.
const MU_SHARE: [f32; 3] = [0.9, 0.9, 1.];

/// The model an orb is drawn from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrbModel {
    /// `obj/PRIZE_TT.mdlx`: a Struggle orb.
    Struggle,
    /// `obj/PRIZE_COLOSSEUM.mdlx`: a Coliseum round's prize.
    Colosseum,
    /// `obj/PRIZE_TR.mdlx`: a Space Paranoids prize.
    Tron,
    /// `obj/PRIZE_M_EX350_03.mdlx`: a prize of Mushroom XIII's third game.
    Mushroom,
    /// `obj/PRIZE_HE.mdlx`: a prize of Phil's training.
    Hercules,
    /// `obj/PRIZE_MU.mdlx`: a Land of Dragons morale prize.
    Mulan,
}

impl OrbModel {
    /// A pool prize's centre height and life (`None` for the Struggle's
    /// and the Coliseum's).
    fn pool(self) -> Option<(f32, f32)> {
        match self {
            OrbModel::Tron => Some((TRON_CENTRE, TRON_LIFE)),
            OrbModel::Mushroom => Some((MUSHROOM_CENTRE, MUSHROOM_LIFE)),
            OrbModel::Hercules => Some((HE_CENTRE[0], HE_LIFE)),
            OrbModel::Mulan => Some((MU_CENTRE[0], MU_LIFE)),
            _ => None,
        }
    }
}

/// Who a prize flies into when it is not Sora: an actor, read live, or a
/// fixed place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Taker {
    Actor(u64),
    Place([f32; 3]),
}

/// An orb out in the room, and the template it was made from (the group of
/// its model). Sora's Struggle orbs are template 0, the opponent's
/// template 2.
#[derive(Clone, Copy, Debug)]
pub struct StruggleOrb {
    pub orb: Orb,
    pub template: u8,
    pub model: OrbModel,
    /// A Space Paranoids prize taken by `prize_get_all_tr`.
    pub taker: Option<Taker>,
}

impl StruggleOrb {
    /// The height of the orb's centre above its place (the template's +4).
    pub fn centre(&self) -> f32 {
        match self.model {
            OrbModel::Struggle => CENTRE,
            OrbModel::Colosseum => COLOSSEUM_CENTRE[usize::from(self.template.min(1))],
            OrbModel::Tron => TRON_CENTRE,
            OrbModel::Mushroom => MUSHROOM_CENTRE,
            OrbModel::Hercules => HE_CENTRE[usize::from(self.template.min(1))],
            OrbModel::Mulan => MU_CENTRE[usize::from(self.template.min(2))],
        }
    }
}

/// FUN_140414700's prizes for one drop at `at`: for each of the row's nine
/// counts (`counts`, the przt row's +2, unscaled), that many `PRIZE_HE` of
/// the kind's group, each with FUN_1403dc950's random velocity.
pub fn hercules_spawn(
    orbs: &mut Vec<StruggleOrb>,
    counts: &[u8; 9],
    at: [f32; 3],
    random: &mut impl FnMut() -> f32,
) -> u32 {
    let mut n = 0;
    for (&count, &template) in counts.iter().zip(&HE_GROUP) {
        for _ in 0..count {
            let r = [random(), random(), random()];
            orbs.push(StruggleOrb {
                orb: Orb::spawn(0, at, r),
                template,
                model: OrbModel::Hercules,
                taker: None,
            });
            n += 1;
        }
    }
    n
}

/// FUN_140414220's prizes for `value` at `at`: for each group, largest
/// first, `trunc(value * share / worth)` prizes, each with FUN_1403dc950's
/// random velocity; what they are worth is taken off the value.
pub fn mulan_spawn(
    orbs: &mut Vec<StruggleOrb>,
    mut value: f32,
    at: [f32; 3],
    random: &mut impl FnMut() -> f32,
) -> u32 {
    let mut n = 0;
    for (template, (&worth, &share)) in MU_WORTH.iter().zip(&MU_SHARE).enumerate() {
        let count = ((value * share) / worth) as i32;
        for _ in 0..count.clamp(0, 64) {
            let r = [random(), random(), random()];
            orbs.push(StruggleOrb {
                orb: Orb::spawn(0, at, r),
                template: template as u8,
                model: OrbModel::Mulan,
                taker: None,
            });
            n += 1;
        }
        value -= count as f32 * worth;
    }
    n
}

static HE_PRIZE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static MU_PRIZE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// [Host] Whether the room's sets hold a `PRIZE_HE` (FUN_1404146a0 keeps
/// the one made in DAT_142aea3d0) or a `PRIZE_MU` (FUN_1404141c0,
/// DAT_142aea388), noted when a place is entered.
pub fn note_hercules_prize(area: &::area::Area) {
    let holds = |id: u32| {
        area.objects
            .iter()
            .any(|o| o.point.entities.iter().any(|e| e.object == id))
    };
    HE_PRIZE.store(holds(PRIZE_HE), std::sync::atomic::Ordering::Relaxed);
    MU_PRIZE.store(holds(PRIZE_MU), std::sync::atomic::Ordering::Relaxed);
}

/// Whether `obj_scatter_prize_mu` makes prizes here.
pub fn mulan_prize() -> bool {
    MU_PRIZE.load(std::sync::atomic::Ordering::Relaxed)
}

/// Whether drops make `PRIZE_HE` prizes here.
pub fn hercules_prize() -> bool {
    HE_PRIZE.load(std::sync::atomic::Ordering::Relaxed)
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
            taker: None,
        });
    }
}

/// FUN_14042a980 (`PRIZE_TR`) and FUN_14042ad40 (`PRIZE_M_EX350_03`):
/// `count` of the pool's prizes at `at`, each with FUN_1403dc950's random
/// velocity.
pub fn pool_spawn(
    orbs: &mut Vec<StruggleOrb>,
    model: OrbModel,
    count: u32,
    at: [f32; 3],
    random: &mut impl FnMut() -> f32,
) {
    if model.pool().is_none() {
        return;
    }
    for _ in 0..count.min(64) {
        let r = [random(), random(), random()];
        orbs.push(StruggleOrb {
            orb: Orb::spawn(0, at, r),
            template: 0,
            model,
            taker: None,
        });
    }
}

/// FUN_14042a9d0: every `PRIZE_TR` prize not taken yet flies into `taker`
/// (FUN_140413650 mode 0), whose middle is `to` now; its pickup sound plays
/// there. Returns how many.
pub fn tron_take_all(
    orbs: &mut [StruggleOrb],
    taker: Taker,
    to: [f32; 3],
    sounds: &mut Vec<(u32, &'static str, [f32; 3])>,
) -> usize {
    let mut n = 0;
    for s in orbs
        .iter_mut()
        .filter(|s| s.model == OrbModel::Tron && s.orb.flight.is_none())
    {
        s.orb.take_off_raised(TRON_CENTRE, to, 1);
        s.taker = Some(taker);
        sounds.push((PICKUP_SOUND, "tron_prize_take_all", to));
        n += 1;
    }
    n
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
            taker: None,
        });
    }
    n
}

/// FUN_14040ff50's reach (FUN_1403dc500 from the template's centre): within
/// 120 (+ Draw for Sora) across and 30 up or down.
fn reaches(orb: &Orb, body: [f32; 3], draw: f32) -> bool {
    orb.landed && within(orb, CENTRE, body, draw)
}

/// FUN_140413540 -> FUN_1403dc500: the template's centre within 120 (+ Draw)
/// across and 30 up or down of the body.
fn within(orb: &Orb, centre: f32, body: [f32; 3], draw: f32) -> bool {
    let d = [
        orb.position[0] - body[0],
        orb.position[1] + centre - body[1],
        orb.position[2] - body[2],
    ];
    d[1].abs() <= 30. && d[0].hypot(d[2]) <= 120. + draw
}

/// What a tick of the orbs leaves for the room: the sounds, and the pool
/// prizes Sora took (Space Paranoids', Mushroom XIII's).
#[derive(Default)]
struct Ticked {
    sounds: Vec<(u32, &'static str, [f32; 3])>,
    tron_taken: u32,
    mushroom_taken: u32,
    /// `PRIZE_HE` points taken (each prize's group's).
    hercules_points: i32,
    /// `PRIZE_MU` worth taken (each prize's group's).
    mulan_worth: f32,
}

/// One tick of a pool prize (FUN_140413240): it falls and bounces
/// (FUN_1404132d0); while its life lasts, Sora takes it once it has started
/// to fall (+0x28 bit 0) and is in reach (FUN_1403dc650 / FUN_14042ac50 [I:
/// Sora's state test FUN_1403ba720 is read as the Struggle's free test]);
/// near its end it fades, then goes (FUN_140413a80). False when it goes.
fn pool_tick(
    s: &mut StruggleOrb,
    world: &RoomWorld,
    sora: ([f32; 3], f32, bool),
    takers: &[(u64, [f32; 3])],
    middle: impl Fn([f32; 3]) -> [f32; 3],
    out: &mut Ticked,
) -> bool {
    if s.orb.flight.is_some() {
        let to = match s.taker {
            None => Some(middle(sora.0)),
            Some(Taker::Place(p)) => Some(p),
            Some(Taker::Actor(id)) => takers.iter().find(|t| t.0 == id).map(|t| middle(t.1)),
        };
        return to.is_some_and(|p| s.orb.fly(p));
    }
    let Some((_, life)) = s.model.pool() else {
        return false;
    };
    let centre = s.centre();
    let [x, y, z] = s.orb.position;
    let floor = world.floor(x, z, y + 30.).unwrap_or(y.min(0.));
    if s.orb.tick(floor).is_some() {
        out.sounds
            .push((BOUNCE_SOUND, "pool_prize_bounce", s.orb.position));
    }
    let left = life - s.orb.age as f32;
    if left < TRON_FADE {
        s.orb.alpha = (left.max(0.) * 255. / TRON_FADE) as u8;
        return left > 0.;
    }
    let (at, draw, free) = sora;
    // `KH2RW_TOUR_PRIZES=1` [Tour aid]: an unattended Sora, who does not
    // walk to them, takes each pool prize from wherever it falls.
    let reach = within(&s.orb, centre, at, draw)
        || visual::env::var("KH2RW_TOUR_PRIZES").is_some_and(|v| v == "1");
    if free && s.orb.falling() && reach {
        let to = middle(at);
        s.orb.take_off_raised(centre, to, 0);
        out.sounds.push((PICKUP_SOUND, "pool_prize_pickup", to));
        match s.model {
            OrbModel::Tron => out.tron_taken += 1,
            OrbModel::Hercules => {
                out.hercules_points += HE_POINTS[usize::from(s.template.min(1))];
            }
            OrbModel::Mulan => out.mulan_worth += MU_WORTH[usize::from(s.template.min(2))],
            _ => out.mushroom_taken += 1,
        }
    }
    true
}

/// Every step: the orbs fall, and a landed one goes to the first battle
/// object in reach that is not reeling (motion states 10..40 or
/// 0x8c..0x97): Sora first, then the opponents. Returns who took one
/// (side 0 or 1) for the log.
fn tick_orbs(
    orbs: &mut Vec<StruggleOrb>,
    world: &RoomWorld,
    sora: ([f32; 3], f32, bool),
    opponents: &[(u64, [f32; 3])],
    lift: f32,
    out: &mut Ticked,
) -> Vec<usize> {
    let mut taken = Vec::new();
    let store = enemy_script::fighters_teamwork();
    // [I] A taker's middle is Sora's lift above where it stands.
    let middle = |p: [f32; 3]| [p[0], p[1] + lift, p[2]];
    let sounds = &mut out.sounds;
    orbs.retain_mut(|s| {
        if s.model == OrbModel::Colosseum {
            return colosseum_tick(s, world, middle(sora.0), sounds);
        }
        if s.model.pool().is_some() {
            let mut o = Ticked::default();
            let keep = pool_tick(s, world, sora, opponents, middle, &mut o);
            sounds.extend(o.sounds);
            out.tron_taken += o.tron_taken;
            out.mushroom_taken += o.mushroom_taken;
            out.hercules_points += o.hercules_points;
            out.mulan_worth += o.mulan_worth;
            return keep;
        }
        // FUN_14040ff50 → FUN_140413650 mode 0: a taken orb flies into its
        // taker (FUN_1404130a0) and goes when its time is up or the taker is.
        if let Some(f) = s.orb.flight {
            let to = match f.by {
                0 => Some(sora.0),
                k => opponents.get(k as usize - 1).map(|o| o.1),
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
                .position(|&(_, p)| reaches(&s.orb, p, 0.))
                .map(|i| (i + 1, opponents[i].1))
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
    let opponents: Vec<(u64, [f32; 3])> = actors
        .iter()
        .filter_map(|a| Some((a.id, a.battle.as_ref()?)))
        .filter(|(_, b)| b.brain.alive())
        .map(|(id, b)| (id, b.brain.position()))
        .collect();
    let mut orbs = std::mem::take(&mut game.battle_rules.struggle_orbs);
    let mut out = Ticked::default();
    let lift = game.magic.as_ref().map_or(85., |m| m.src.body_lift);
    let taken = tick_orbs(&mut orbs, &game.world, sora, &opponents, lift, &mut out);
    game.sound_requests.sound_at.extend(out.sounds);
    game.battle_rules.struggle_orbs = orbs;
    // FUN_1403fb3a0(1.0, 0): while the mission runs, its gauge 0 gains one
    // for each prize taken. [I] The remaster's frame-time scaling of the
    // gain (TR04_MS104 and others) is not carried over.
    if out.tron_taken > 0 {
        let gauge = enemy_script::fighters_teamwork()
            .lock()
            .ok()
            .and_then(|mut t| {
                let g = t.gauge(0).filter(|_| t.life.running())?;
                t.set_gauge(0, g.value + out.tron_taken as f32);
                t.gauge(0).map(|g| g.value)
            });
        game.event(serde_json::json!({"event":"tron_prizes_taken","tick":tick,
            "count":out.tron_taken,"gauge":gauge}));
    }
    // FUN_1403fb2b0(1): while the mission runs, its count 0 gains one for
    // each prize taken. [I] The count's index is the register the caller
    // leaves 0; FUN_1403a3b50's test is not carried out.
    if out.mushroom_taken > 0 {
        let count = enemy_script::fighters_teamwork()
            .lock()
            .ok()
            .and_then(|mut t| {
                let c = t.defined_count(0).filter(|_| t.life.running())?;
                t.set_count(0, c.value + out.mushroom_taken as i32);
                t.count(0).map(|c| c.value)
            });
        game.event(
            serde_json::json!({"event":"mushroom_prizes_taken","tick":tick,
            "count":out.mushroom_taken,"mission_count":count}),
        );
    }
    // FUN_140414600 -> FUN_1403fb2b0(points, 0): the same rule, by the
    // prize's group's points.
    if out.hercules_points > 0 {
        let count = enemy_script::fighters_teamwork()
            .lock()
            .ok()
            .and_then(|mut t| {
                let c = t.defined_count(0).filter(|_| t.life.running())?;
                t.set_count(0, c.value + out.hercules_points);
                t.count(0).map(|c| c.value)
            });
        game.event(
            serde_json::json!({"event":"hercules_prizes_taken","tick":tick,
            "points":out.hercules_points,"mission_count":count}),
        );
    }
    // FUN_140414170 -> FUN_1403dc650 -> FUN_1403fb3a0(worth, 0): while the
    // mission runs, its gauge 0 gains each prize's group's worth.
    if out.mulan_worth > 0. {
        let gauge = enemy_script::fighters_teamwork()
            .lock()
            .ok()
            .and_then(|mut t| {
                let g = t.gauge(0).filter(|_| t.life.running())?;
                t.set_gauge(0, g.value + out.mulan_worth);
                t.gauge(0).map(|g| g.value)
            });
        game.event(serde_json::json!({"event":"mulan_prizes_taken","tick":tick,
            "worth":out.mulan_worth,"gauge":gauge}));
    }
    for side in taken {
        game.event(serde_json::json!({"event":"struggle_orb_taken","tick":tick,"side":side}));
    }
}
