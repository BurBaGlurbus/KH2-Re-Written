//! A boss fight (boss_fight.rs), the sandbox, story mode or
//! `KH2RW_AREA_ENEMIES=1`: the current area's
//! enemies and bosses (the objentry types `enemy_battle::supported` admits, in
//! the spawn sets its programs name) with their AI, each
//! with its spawn record's serial, so the scripts meet the map's ledges and
//! find the partners they look up. Entities of spawn types 0, 1 and 3 stand
//! at their places when the area is ready; the groups of spawn type 2 come
//! as the game brings them, when Sora stands in their point's zone
//! (FUN_1403fe320 case 1 -> FUN_1403fe6f0, `::area::Area::group_spawn`).
//! Spawn arguments 1 and 2 place an entity at a free point around Sora or
//! within its radius (FUN_1403f3fa0, or FUN_1403f4080 for an objentry with
//! +0x48 bit 3). [I] The ring search draws from this module's own engine
//! generator; the room holds 32 actors at most.
use super::room_area::{AreaRes, RoomWorld};
use super::room_state::Game;
use super::{enemy_battle, enemy_gallery};
use crate::area::AreaSource;
use bevy::prelude::*;
use player::World;

/// How long the tour stays in one group point's zone.
const TOUR_ZONE_TICKS: u64 = 450;
/// How often the tour puts Sora near the nearest enemy.
const TOUR_CLOSE_TICKS: u64 = 120;
/// [Tour setup] How far from its boss a reaction shape may stand for the tour
/// to put Sora on it (B_BB100's is 150 behind him).
const TOUR_REACTION_REACH: f32 = 400.;

#[derive(Resource, Default)]
pub struct AreaEnemies {
    /// The area (world, area) whose standing enemies were placed.
    /// And the area load it was (a cup's next round reloads the same place).
    placed: Option<(u8, u8, u32)>,
    /// DAT_142ae5e60: the serials of the objects made in this area, kept a
    /// few loads for the rooms left (`::area::defeat_memory`).
    listed: ::area::defeat_memory::DefeatMemory,
    /// The serials that stay on the list when the room is left: the dead
    /// (+0x9b8 bit 2) whose spawn record's +0x30 is below 100 (FUN_1403ffd90).
    kept: std::collections::HashSet<u16>,
    /// Actors whose AI was already asked for.
    enabled: std::collections::HashSet<u64>,
    /// The group zone the tour put Sora in last, and when.
    tour_zone: usize,
    tour_moved: Option<u64>,
    /// `KH2RW_TOUR_UNSTICK`: each walker's nearest approach to its goal,
    /// when it was reached, the goal, and the last tick it walked.
    tour_unstick: std::collections::HashMap<u64, (f32, u64, [f32; 3], u64)>,
    /// `KH2RW_TOUR_DEFEAT`: the last tick an event was current.
    tour_event_at: u64,
    /// The low bits of the last summoned fighter's serial.
    summon_serial: u16,
    /// The free-point search's generator and lap counter (DAT_142ae5d78).
    rng: enemy::world::Lcg,
    ring_counter: u32,
    /// The area's units (DAT_142ae8130, one per spawn point of a registered
    /// set, FUN_1403a4e80): the ordinary enemies each still has out (+0x24),
    /// and the point each placed one came from (+0x9e8).
    units: Vec<i32>,
    /// Each unit's count of the ordinary enemies it made (+0x28): a make
    /// raises it and sets the count still out to it (FUN_1403ff550,
    /// FUN_1403ff780, FUN_1403ff510).
    made: Vec<i32>,
    unit_of: std::collections::HashMap<u16, usize>,
    /// The counted serials whose actor has been made (a queued spawn is not
    /// down before it stood).
    unit_seen: std::collections::HashSet<u16>,
    /// The room's enemies are another player's game's (`shared_enemies`), so
    /// this game's own are still to be placed when it runs them itself.
    owed: bool,
    /// It takes the room over from that game this tick or soon: those that
    /// fell meanwhile, which it does not place, and where the others stand.
    taken_over: Option<super::shared_left::Left>,
}

impl AreaEnemies {
    /// The room's enemies that have fallen in this game and stay so, for the
    /// game that runs it next (`shared_enemies`).
    pub fn down(&self) -> Vec<u16> {
        let mut v: Vec<u16> = self.kept.iter().copied().collect();
        v.sort_unstable();
        v
    }
}

/// Signals the units raise (FUN_1403fed40): one point's enemies are all
/// down, and every point's are.
pub const UNIT_CLEARED: i32 = 3;
pub const UNITS_CLEARED: i32 = 2;

/// A unit counts the ZAKO it made (objentry types 4 and 0x15, FUN_1403b2f50's
/// bit 11) [I: the count's writer, FUN_1403fe590, is not traced].
fn counted(source: &AreaSource, object: u32) -> bool {
    source
        .object(object)
        .is_some_and(|o| matches!(o.object_type, 4 | 0x15))
}

/// Whether an enemy the room would place stays out: an ordinary one on the
/// room's list, or, in a room taken over, anyone beaten there.
fn left_out(counted: bool, listed: bool, serial: u16, beaten: &[u16]) -> bool {
    counted && listed || serial != 0 && beaten.contains(&serial)
}

/// FUN_1403fed40 for each counted enemy that went down since the last step:
/// its unit's count drops (unless the unit is disabled); the unit's last
/// raises 3, and the area's last 2. [U] The second condition on the
/// object (its +0x9f0 record's +0x30 below 100) is not modelled.
/// `KH2RW_TOUR_DEFEAT=<tick>[:<every>]` (see `tick`).
/// The story drive's `defeat` step (`story_drive`) does the same every 30
/// ticks.
fn tour_defeat() -> Option<(u64, u64)> {
    if super::story_drive::defeating() {
        return Some((0, 30));
    }
    let v = visual::env::var("KH2RW_TOUR_DEFEAT")?;
    let mut n = v.split(':').map(|t| t.trim().parse::<u64>().ok());
    let from = n.next()??;
    let every = n.next().flatten().unwrap_or(60).max(1);
    Some((from, every))
}

/// [Test aid] The fighter Sora is after in a fight the drive plays
/// (`story_fights`): the one his target stands on, else the nearest that can
/// be struck, else the nearest.
fn fight_foe(
    game: &Game,
    gallery: &enemy_gallery::EnemyGallery,
    sora: Vec3,
) -> Option<super::story_fights::Foe> {
    let target = game.target_state.selected_target.map(Vec3::from_array);
    let crowd = (gallery.actors.iter())
        .filter_map(|a| a.battle.as_ref().filter(|b| b.brain.targetable()))
        .filter(|b| {
            let off = Vec3::from_array(b.brain.position()) - sora;
            off.with_y(0.).length() < super::story_fights::FIRE && off.y.abs() < 200.
        })
        .count();
    let given = super::reaction_command::enemy_record(&gallery.actors, 0).is_some();
    let fights = |a: &enemy_gallery::GalleryActor| {
        let kind = gallery.catalog.entries[a.entry].object_type;
        matches!(kind, 3 | 4 | 12 | 0x15)
    };
    let enemies = gallery.actors.iter().filter(|a| fights(a));
    let health = enemies.filter_map(|a| Some(a.battle.as_ref()?.brain.hp()));
    super::story_fights::note_health(health.sum(), game.tick);
    gallery
        .actors
        .iter()
        .filter_map(|a| {
            let fighter = fights(a);
            let b = a.battle.as_ref().filter(|b| b.brain.alive())?;
            let at = Vec3::from_array(b.brain.position());
            // (The target is the middle of a shape, some way over the feet;
            // a large one's is far from them: the Hydra's heads.)
            let part = |from: Vec3| {
                let shapes = b.pose.targets.iter().map(|s| s.centre);
                shapes.min_by(|a, b| a.distance(from).total_cmp(&b.distance(from)))
            };
            let near = target.map_or(f32::MAX, |t| {
                part(t)
                    .map_or(f32::MAX, |p| p.distance(t))
                    .min(t.distance(at))
            });
            let given_up = super::story_fights::given_up(a.id, game.tick);
            // (One thrown high up comes down by itself: another first.)
            let high = at.y - sora.y > 450.;
            // (Nor one its script lets nothing hit, while another stands:
            // the steamboat that sucks Sora in, in Pete's last fight.)
            let out = !b.brain.strikable();
            let rank = if near < 400. && !given_up && !high && !out {
                near
            } else {
                let far = (at - sora).length();
                1000.
                    + far
                    + if b.brain.targetable() { 0. } else { 1e6 }
                    + if given_up { 1e5 } else { 0. }
                    + match (out, gallery.catalog.entries[a.entry].object_type) {
                        (false, _) => 0.,
                        // (A boss hides for a while: near it, not under
                        // Dark Thorn's chandelier.)
                        (true, 3) => 3000.,
                        (true, _) => 1e6,
                    }
                    + if high { 5000. } else { 0. }
            };
            let act = b.brain.description().to_lowercase();
            let attacks = ["attack", "atk", "claw", "shock", "rush", "spin"]
                .iter()
                .any(|n| act.contains(n));
            let away = match target.filter(|_| near < 400. && !given_up) {
                Some(t) => t - sora,
                None => part(sora).unwrap_or(at) - sora,
            };
            // Where a command of its comes up now, if that is close by but
            // not around him yet. Some are worth any way to it, before all
            // else, a thing's in the fight too (the crane of Pete's boat).
            let call = (b.pose.reactions.iter())
                .filter(|(s, kind, command)| {
                    *kind == data::object_collision::REACTION
                        && !super::story_fights::spent(*command as u16, game.tick)
                        && b.brain.reaction_offered(
                            i32::from(*command),
                            i32::from(s.group),
                            b.assets.default_groups,
                        )
                })
                .map(|(s, _, command)| {
                    let first = super::story_fights::worth_any_way(*command as u16);
                    let wide = !super::story_fights::shown_far_off(*command as u16);
                    let radius = if wide { s.radius } else { 0. };
                    (s.centre - (sora + Vec3::Y * 85.), radius, first)
                })
                // (Hercules' ball carries its command itself.)
                .chain(b.brain.script_attacks().into_iter().filter_map(|a| {
                    let command = a.rc.as_ref()?.command;
                    let first = super::story_fights::worth_any_way(command)
                        && !super::story_fights::spent(command, game.tick);
                    let to = Vec3::from_array(a.position) - (sora + Vec3::Y * 85.);
                    first.then_some((to, 0., true))
                }))
                .min_by(|a, b| a.0.length().total_cmp(&b.0.length()))
                .filter(|&(way, radius, first)| {
                    let far = way.length();
                    far > radius * 0.8 && (first || far < radius + 900.)
                });
            let rank = if call.is_some_and(|(.., first)| first) {
                -1.
            } else if fighter {
                rank
            } else {
                return None;
            };
            Some((
                rank,
                super::story_fights::Foe {
                    id: a.id,
                    hp: b.brain.hp(),
                    away,
                    attacks,
                    slams: act.contains("shock"),
                    // (Round a fighter's body; a thing's is not in the way.)
                    call: call.map(|(way, ..)| {
                        if fighter {
                            super::story_fights::around(way, at - sora)
                        } else {
                            way
                        }
                    }),
                    crowd: 0,
                    given,
                },
            ))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, f)| super::story_fights::Foe { crowd, ..f })
}

/// It left the room without dying.
fn left_alive(a: &enemy_gallery::GalleryActor) -> bool {
    (a.battle.as_ref()).is_some_and(|b| b.brain.gone() && !b.brain.died())
}

/// Whether a spawn record's enemy that left alive is made again by its group
/// (spawn type 2). FUN_1403ffd90: such a one stays in its unit's count and
/// joins it no second time; any other that leaves alive is counted down as
/// a dead one is.
fn made_again(objects: &[::area::SpawnObject], serial: u16) -> bool {
    (objects.iter())
        .flat_map(|o| o.point.entities.iter())
        .any(|e| e.serial == serial && e.spawn_type == 2)
}

fn units_tick(
    state: &mut AreaEnemies,
    gallery: &enemy_gallery::EnemyGallery,
    objects: &[::area::SpawnObject],
    signals: &mut Vec<(i32, i32)>,
) {
    let mut down = Vec::new();
    for &serial in state.unit_of.keys() {
        let actor = gallery.actors.iter().find(|a| a.spawn_serial == serial);
        match actor {
            Some(a) => {
                let left = left_alive(a);
                if left && made_again(objects, serial) {
                    state.unit_seen.remove(&serial);
                    continue;
                }
                state.unit_seen.insert(serial);
                if left || a.battle.as_ref().is_some_and(|b| !b.brain.alive()) {
                    down.push(serial);
                }
            }
            None if state.unit_seen.contains(&serial) => down.push(serial),
            None => {}
        }
    }
    for serial in down {
        let Some(unit) = state.unit_of.remove(&serial) else {
            continue;
        };
        if objects.get(unit).is_some_and(|o| o.flags & 1 != 0) {
            continue;
        }
        let Some(n) = state.units.get_mut(unit) else {
            continue;
        };
        *n -= 1;
        // FUN_1403fed40: the unit's last raises 3 with its point's id
        // (record +2), which the area's entries are keyed by.
        if *n == 0 {
            let id = objects.get(unit).map_or(0, |o| i32::from(o.point.id));
            signals.push((UNIT_CLEARED, id));
        }
        if state.units.iter().sum::<i32>() == 0 {
            signals.push((UNITS_CLEARED, 0));
        }
    }
}

/// A placed enemy joins its unit's count, unless the room's load already
/// counted it (a group point's enemy, `count_waiting`).
fn join_unit(state: &mut AreaEnemies, source: &AreaSource, s: &::area::Spawn) {
    if !counted(source, s.entity.object)
        || s.entity.serial == 0
        || state.unit_of.contains_key(&s.entity.serial)
    {
        return;
    }
    made_one(state, s.point);
    state.unit_of.insert(s.entity.serial, s.point);
}

/// An enemy its group makes: the room's load counted it already, and its
/// maker (FUN_1403fe6f0) adds nothing, so one made again after its death
/// (a wave that starts over) counts down once more but not up.
fn rejoin_unit(state: &mut AreaEnemies, source: &AreaSource, s: &::area::Spawn) {
    if state.made.get(s.point).is_none_or(|&n| n == 0) {
        return join_unit(state, source, s);
    }
    if counted(source, s.entity.object) && s.entity.serial != 0 {
        state.unit_of.entry(s.entity.serial).or_insert(s.point);
    }
}

/// A unit counts one more made enemy: +0x28 rises and +0x24 takes it.
fn made_one(state: &mut AreaEnemies, unit: usize) {
    for v in [&mut state.units, &mut state.made] {
        if v.len() <= unit {
            v.resize(unit + 1, 0);
        }
    }
    state.made[unit] += 1;
    state.units[unit] = state.made[unit];
}

/// FUN_1403ff550 at the room's load: a group point's ordinary enemy (spawn
/// type 2) whose serial the list does not hold joins its unit's count now,
/// before it stands (its maker, FUN_1403fe6f0, adds nothing), so the
/// area's last-enemy signal waits for the groups still to come (Agrabah's
/// AL13 climb). [U] Its other terms (DAT_142a11428's type cap, type 0x10's
/// FUN_140551d20) are not modelled.
fn count_waiting(state: &mut AreaEnemies, source: &AreaSource, objects: &[::area::SpawnObject]) {
    for (unit, o) in objects.iter().enumerate() {
        for e in &o.point.entities {
            if e.spawn_type != 2
                || e.serial == 0
                || !counted(source, e.object)
                || state.listed.contains(e.serial)
                || state.unit_of.contains_key(&e.serial)
            {
                continue;
            }
            made_one(state, unit);
            state.unit_of.insert(e.serial, unit);
        }
    }
}

/// The units of a room taken over made the fallen too, in the other player's
/// game: one made again there counts up no more (`rejoin_unit`), here neither.
fn count_fallen(
    made: &mut [i32],
    counted: impl Fn(u32) -> bool,
    objects: &[::area::SpawnObject],
    fell: impl Fn(u16) -> bool,
) {
    for (made, o) in made.iter_mut().zip(objects) {
        let own = o.point.entities.iter();
        let fallen = own.filter(|e| e.serial != 0 && counted(e.object) && fell(e.serial));
        *made += fallen.count() as i32;
    }
}

/// The map as the free-point search sees it (as the script brain's
/// `line_hit_polygon`: mask bit 16 takes the attack ray).
struct MapEnv<'a> {
    room: &'a RoomWorld,
    player: [f32; 3],
}

struct NoClips;
impl enemy::env::Clips for NoClips {
    fn length(&self, _: usize) -> u32 {
        0
    }
    fn loop_start(&self, _: usize) -> u32 {
        0
    }
    fn root_delta(&self, _: usize, _: u32) -> [f32; 3] {
        [0.; 3]
    }
    fn events(&self, _: usize) -> Option<&enemy::motion::MotionEvents> {
        None
    }
}

impl enemy::env::Env for MapEnv<'_> {
    fn floor(&self, x: f32, z: f32, top: f32) -> Option<f32> {
        self.room.floor(x, z, top)
    }
    fn clips(&self, _: u32) -> &dyn enemy::env::Clips {
        &NoClips
    }
    fn player_position(&self) -> [f32; 3] {
        self.player
    }
    fn target_position(&self, _: u32) -> Option<[f32; 3]> {
        None
    }
    fn line_hit_polygon(
        &self,
        from: [f32; 3],
        to: [f32; 3],
        class: u32,
    ) -> Option<([f32; 3], i32)> {
        self.line_hit_collider(from, to, class)
            .map(|(p, polygon, _)| (p, polygon))
    }
    /// FUN_14040c2b0: mask bit 16 takes the attack ray (FUN_140171090),
    /// class the mask's low 16 bits, through the objects' meshes first.
    fn line_hit_collider(
        &self,
        from: [f32; 3],
        to: [f32; 3],
        class: u32,
    ) -> Option<([f32; 3], i32, u32)> {
        match self.room {
            RoomWorld::Map(map) if class >> 16 & 1 != 0 => map
                .attack_line(from, to, class & 0xffff)
                .map(|(h, collider)| (h.point, i32::from(h.polygon), collider)),
            RoomWorld::Map(map) => map
                .line(from, to, class)
                .map(|(p, poly)| (p, i32::from(poly), 0)),
            RoomWorld::Triangles(_) => None,
        }
    }
}

/// A fallen one stays on the room's list (FUN_1403ffd90): its spawn record's
/// +0x30 (the required count) is below 100.
fn stays_down(objects: &[::area::SpawnObject], serial: u16) -> bool {
    objects
        .iter()
        .flat_map(|o| o.point.entities.iter())
        .find(|e| e.serial == serial)
        .is_none_or(|e| e.required_count < 100)
}

/// Whose walking into a point's zones called its enemies: this Sora, or
/// another player's when only he stands in them.
fn asker(game: &Game, zones: &[::area::zone::Zone]) -> [f32; 3] {
    let within = |p: [f32; 3]| zones.iter().any(|z| z.contains([p[0], -p[1], -p[2]]));
    let mine = game.sora.player.position;
    if within(mine) {
        return mine;
    }
    super::shared_enemies::other_soras(game)
        .map(|r| r.fighter.player.position)
        .find(|&p| within(p))
        .unwrap_or(mine)
}

/// FUN_1403fe6f0's place for spawn arguments 1 and 2, in the scene: around
/// Sora (the centre 200 above him, 150 to 450 out; in the air 100 below to
/// 100 above the ring) or within the record's radius of its own place.
fn free_point(
    state: &mut AreaEnemies,
    env: &MapEnv<'_>,
    flying: bool,
    place: ::area::Place,
    own: Vec3,
) -> Vec3 {
    use enemy::traps::random_position::{air_point, ground_point};
    let (center, near, far, low, high, class) = match place {
        ::area::Place::Own => return own,
        ::area::Place::NearPlayer => {
            let p = env.player;
            (
                [p[0], p[1] + 200., p[2], 1.],
                150.,
                450.,
                -100.,
                100.,
                0x1_0000,
            )
        }
        ::area::Place::NearOwn(r) => ([own.x, own.y, own.z, 1.], 0., r, 0., 0., 0),
    };
    let v = if flying {
        air_point(
            env,
            &mut state.rng,
            &mut state.ring_counter,
            center,
            near,
            far,
            low,
            high,
            class | 2,
        )
    } else {
        ground_point(
            env,
            &mut state.rng,
            &mut state.ring_counter,
            center,
            near,
            far,
            class | 1,
        )
    };
    Vec3::new(v[0], v[1], v[2])
}

/// On in a boss fight, the sandbox and story mode (the game's own field has
/// its area's enemies), or with `KH2RW_AREA_ENEMIES=1`.
pub fn enabled() -> bool {
    enemy_battle::boss_fight()
        || crate::sandbox::on()
        || super::story_events::enabled()
        || visual::env::is_set("KH2RW_AREA_ENEMIES")
}

/// T638: the field's enter (FUN_140152cd0 / FUN_140152f40) makes the area's
/// spawn sets (FUN_14039ca10 -> FUN_1403a4e10 -> FUN_1403ff550) before it
/// starts the mission (FUN_1403a3140), so the mission script's first
/// searches find them (CA01_MS204's count loop reads the medals of the
/// chest and the Grim Reaper it looks up then). Here they are placed from
/// the room's tick 30 and armed a few ticks later: true once this area
/// load's spawns are placed and every placed fighter is made and armed (or
/// refused).
pub fn spawns_ready(
    state: &AreaEnemies,
    gallery: &enemy_gallery::EnemyGallery,
    here: (u8, u8, u32),
) -> bool {
    ready(
        state.placed,
        here,
        gallery.spawns_pending(),
        gallery
            .actors
            .iter()
            // (Another player's game's never fight here.)
            .filter(|a| a.spawn_serial != 0 && !super::shared_enemies::is_drawn(a))
            .map(|a| a.id),
        &state.enabled,
    )
}

/// `spawns_ready` on its parts: the load placed, nothing still being made
/// or armed, and every placed fighter asked for its AI.
fn ready(
    placed: Option<(u8, u8, u32)>,
    here: (u8, u8, u32),
    pending: bool,
    mut fighters: impl Iterator<Item = u64>,
    enabled: &std::collections::HashSet<u64>,
) -> bool {
    placed == Some(here) && !pending && fighters.all(|id| enabled.contains(&id))
}

/// The group point's view of the room's objects.
struct Census<'a> {
    gallery: &'a enemy_gallery::EnemyGallery,
    listed: &'a mut ::area::defeat_memory::DefeatMemory,
    source: &'a AreaSource,
}

impl ::area::Census for Census<'_> {
    fn alive(&self, serial: u16) -> bool {
        self.gallery
            .actors
            .iter()
            .any(|a| a.spawn_serial == serial && a.battle.as_ref().is_none_or(|b| b.brain.alive()))
    }
    fn listed(&self, serial: u16) -> bool {
        self.listed.contains(serial)
    }
    fn list(&mut self, object: u32, serial: u16) {
        list(self.listed, self.source, object, serial);
    }
    fn forget(&mut self, serial: u16) {
        self.listed.remove(serial);
    }
    fn spawn_limit(&self, object: u32) -> u8 {
        self.source.object(object).map_or(0, |o| o.spawn_limit)
    }
}

/// FUN_1403fe590 / FUN_1403fe650: a made object of objentry type 4, 13, 21
/// or 23 (mask 0xa02010) goes on the list (FUN_1403f5be0).
fn list(
    listed: &mut ::area::defeat_memory::DefeatMemory,
    source: &AreaSource,
    object: u32,
    serial: u16,
) {
    if source
        .object(object)
        .is_some_and(|o| o.object_type < 0x18 && 0xa0_2010u32 >> o.object_type & 1 != 0)
    {
        listed.add(serial);
    }
}

/// The catalog entry of an object that can fight. Sephiroth is left to the
/// room that places him itself (`--sephiroth`).
fn fighter(
    gallery: &enemy_gallery::EnemyGallery,
    object: u32,
    own_sephiroth: bool,
) -> Option<usize> {
    gallery.catalog.entries.iter().position(|e| {
        e.object_id == object
            && enemy_battle::supported(e)
            && (e.object_id != enemy_battle::SEPHIROTH || !own_sephiroth)
            && e.model_available
            && (e.motions_available || e.animation_name.is_empty())
    })
}

/// Every fighter the area's spawn points name is read ahead
/// (`enemy_prepare`): by the area load's worker behind the black screen, or
/// for the room's first area from its first frame, so none is read as it
/// appears. Runs every frame, the field paused or not.
pub fn read_ahead(
    game: Res<Game>,
    gallery: Option<Res<enemy_gallery::EnemyGallery>>,
    area: Option<Res<AreaRes>>,
    mut done: Local<Option<(u8, u8)>>,
) {
    let (Some(gallery), Some(area), Some(rt)) = (gallery, area, game.enemy.as_ref()) else {
        return;
    };
    if !enabled() {
        return;
    }
    let own_sephiroth = game.sephiroth;
    super::enemy_prepare::register(
        &gallery.source,
        || {
            gallery
                .catalog
                .entries
                .iter()
                .filter_map(|e| {
                    let i = fighter(&gallery, e.object_id, own_sephiroth)?;
                    let e = &gallery.catalog.entries[i];
                    Some((e.object_id, e.clone()))
                })
                .collect()
        },
        rt.battle_level,
        rt.difficulty,
    );
    let here = (area.current.world, area.current.area);
    if *done != Some(here) && super::enemy_prepare::prepare(here, &area.current.state) {
        *done = Some(here);
    }
}

/// Summon a spawn record's entity: engine (Y down) to scene, and the yaw as
/// the boss placement turns it (sephiroth.rs).
fn place(
    gallery: &mut enemy_gallery::EnemyGallery,
    s: &::area::Spawn,
    at: Option<Vec3>,
    own_sephiroth: bool,
    world: u8,
) -> Option<serde_json::Value> {
    let entry = fighter(gallery, s.entity.object, own_sephiroth)?;
    // A party guest's game draws the host's enemies and places none of its
    // own (`shared_enemies`). [rewrite design]
    if gallery.actors.len() >= enemy_gallery::MAX_ACTORS
        || super::debug_menu::spawns_stopped()
        || super::shared_enemies::following()
    {
        return None;
    }
    let [x, y, z] = s.entity.position;
    let at = at.unwrap_or(Vec3::new(x, -y, -z));
    let carried = super::enemy_script::Carried {
        command: s.entity.reaction,
        appear: Some(s.entity.spawn_type),
        ..super::enemy_script::Carried::of(world, s.entity.raw[0x31])
    };
    gallery.queue_spawn_with(
        entry,
        at,
        ::area::wrap(std::f32::consts::PI - s.yaw),
        s.entity.serial,
        [s.entity.arg1 as i32, s.entity.arg2 as i32],
        // FUN_1403b3080: the record's byte +0x31 by world.
        carried,
    );
    Some(
        serde_json::json!({"model":gallery.catalog.entries[entry].model_name,
        "serial":s.entity.serial,"set":format!("{:x}", s.set),
        "spawn_type":s.entity.spawn_type,"position":at.to_array(),
        "medals":carried.medals,"presents":carried.presents}),
    )
}

/// `place` for one that goes on as it stood in another player's game.
/// [rewrite design]
fn resume(
    gallery: &mut enemy_gallery::EnemyGallery,
    s: &::area::Spawn,
    from: &super::shared_left::Standing,
    own_sephiroth: bool,
    world: u8,
) -> Option<serde_json::Value> {
    let entry = fighter(gallery, s.entity.object, own_sephiroth)?;
    if gallery.actors.len() >= enemy_gallery::MAX_ACTORS
        || super::debug_menu::spawns_stopped()
        || super::shared_enemies::following()
    {
        return None;
    }
    let [x, y, z] = s.entity.position;
    let home = (
        Vec3::new(x, -y, -z),
        ::area::wrap(std::f32::consts::PI - s.yaw),
    );
    let carried = super::enemy_script::Carried {
        command: s.entity.reaction,
        appear: Some(s.entity.spawn_type),
        ..super::enemy_script::Carried::of(world, s.entity.raw[0x31])
    };
    let args = [s.entity.arg1 as i32, s.entity.arg2 as i32];
    gallery.queue_resume(entry, *from, home, args, carried);
    Some(
        serde_json::json!({"model":gallery.catalog.entries[entry].model_name,
        "serial":s.entity.serial,"set":format!("{:x}", s.set),
        "spawn_type":s.entity.spawn_type,"position":from.at,"hp":from.hp,"max_hp":from.max_hp}),
    )
}

/// The group points' enemies (spawn type 2) among `standing`.
fn grouped<'a>(
    objects: &[::area::SpawnObject],
    standing: &'a [super::shared_left::Standing],
) -> Vec<(::area::Spawn, &'a super::shared_left::Standing)> {
    let mut out = Vec::new();
    for (point, o) in objects
        .iter()
        .enumerate()
        .filter(|(_, o)| o.point.kind == 2)
    {
        for e in o.point.entities.iter().filter(|e| e.spawn_type == 2) {
            if let Some(from) = standing
                .iter()
                .find(|f| (f.serial, f.object) == (e.serial, e.object))
            {
                let s = ::area::Spawn {
                    set: o.set,
                    point,
                    entity: e.clone(),
                    yaw: ::area::wrap(std::f32::consts::PI - e.rotation[1]),
                };
                out.push((s, from));
            }
        }
    }
    out
}

/// A streaming point (type 9, FUN_1404000a0) Sora stands in: its entities
/// ahead and near are made, those behind or far are taken away and leave the
/// made list (FUN_1403ffd90 forgets a living object as it goes), so they can
/// come again. Only tr02, the Light Cycle track, has such points: F_TR100,
/// F_TR110, F_TR120 and F_TR130, which stand as the room's gimmick objects
/// do (`enemy_battle::supported`).
fn stream(
    game: &mut Game,
    gallery: &mut enemy_gallery::EnemyGallery,
    state: &mut AreaEnemies,
    area: &mut AreaRes,
    object: usize,
    tick: u64,
) {
    let probe = crate::area::probe(
        Vec3::from_array(game.sora.player.position),
        game.sora.player.yaw,
        None,
        false,
    );
    let wanted = {
        let census = Census {
            gallery,
            listed: &mut state.listed,
            source: &area.source,
        };
        let at = |serial: u16| {
            gallery
                .actors
                .iter()
                .find(|a| a.spawn_serial == serial)
                .map(|a| {
                    let p = a
                        .battle
                        .as_ref()
                        .map_or(a.position, |b| Vec3::from_array(b.brain.position()));
                    [p.x, -p.y, -p.z]
                })
        };
        area.current.state.stream(object, &probe, at, &census)
    };
    let mut removed = Vec::new();
    for serial in wanted.remove {
        if let Some(id) = gallery.remove_serial(serial) {
            state.listed.remove(serial);
            removed.push((serial, id));
        }
    }
    let world = area.current.world;
    let mut made = Vec::new();
    for s in &wanted.make {
        if let Some(p) = place(gallery, s, None, game.sephiroth, world) {
            list(
                &mut state.listed,
                &area.source,
                s.entity.object,
                s.entity.serial,
            );
            made.push(p);
        }
    }
    if !made.is_empty() || !removed.is_empty() {
        game.event(serde_json::json!({"event":"area_stream","tick":tick,
            "point":area.current.state.objects[object].point.id,"made":made,
            "removed":removed,"actors":gallery.actors.len()}));
    }
}

/// `KH2RW_FIELD_GIMMICKS` [Test]: each gimmick actor's (and type-9 object's) place, motion and
/// fault every 60 frames (`KH2RW_FIELD_GIMMICKS_EVERY=<frames>` for another
/// interval), to see which of them move (#164's riding check).
fn gimmick_trace(game: &mut Game, gallery: &enemy_gallery::EnemyGallery, tick: u64) {
    if !tick.is_multiple_of(
        visual::env::var("KH2RW_FIELD_GIMMICKS_EVERY")
            .and_then(|v| v.parse().ok())
            .unwrap_or(60),
    ) || visual::env::var("KH2RW_FIELD_GIMMICKS").is_none()
    {
        return;
    }
    let gimmicks: Vec<_> = gallery
        .actors
        .iter()
        .filter_map(|a| {
            let e = &gallery.catalog.entries[a.entry];
            (e.model_name.starts_with("F_") || e.object_type == 9).then(|| {
                let rc = a.battle.as_ref().map(|b| {
                    let shapes: Vec<_> = b.pose.reactions.iter().map(|(s, k, arg)| {
                        let on = b.brain.reaction_offered(i32::from(*arg), i32::from(s.group), b.assets.default_groups);
                        serde_json::json!([k, arg, s.group, on, s.centre.to_array(), s.radius, s.height])
                    }).collect();
                    serde_json::json!({"active":b.brain.reaction_active(),"spawn":b.brain.spawn_command(),"shapes":shapes})
                });
                serde_json::json!({"actor":a.id,"model":e.model_name,
                    "position":a.position.to_array(),"yaw":a.yaw,
                    "motion":a.motion_choice,"error":a.error,"rc":rc})
            })
        })
        .collect();
    if !gimmicks.is_empty() {
        game.event(serde_json::json!({"event":"field_gimmicks","tick":tick,"actors":gimmicks}));
    }
}

/// FUN_1403df930: a set's entity whose objentry type is 0 (a player) is made
/// as the player (FUN_1403a7cb0), so Sora wears that body; 0x236 is made
/// from the place's `memt` row instead (FUN_140405190), which the room's
/// enter already wears. Al05's Jafar fight (AL05_MS203, set b_60) puts Sora
/// on the carpet (0x4ff) this way. The body lasts until the next place's
/// enter wears that place's own. FUN_1403a7cb0 also stands the player on the
/// entity's place, turned as the entity is.
fn player_body(game: &mut Game, spawns: &[::area::Spawn], source: &AreaSource, tick: u64) {
    const MEMT_PLAYER: u32 = 0x236;
    let Some(s) = spawns.iter().find(|s| {
        // 0x319, 0x31a and 0x3ee are never made from a set. The wrapping
        // gun is a room actor Sora stands in (`nm_gun`), not his body.
        !matches!(s.entity.object, MEMT_PLAYER | 0x319 | 0x31a | 0x3ee)
            && !super::nm_gun::is_gun(s.entity.object)
            && source
                .object(s.entity.object)
                .is_some_and(|o| o.object_type == 0)
    }) else {
        return;
    };
    let object = s.entity.object;
    let already = game
        .drive
        .as_ref()
        .is_some_and(|d| d.outfit == Some(object));
    if !already {
        super::drive_room::set_outfit(game, Some(object));
    }
    let [x, y, z] = s.entity.position;
    let at = [x, -y, -z];
    // Engine yaw Y faces (sin, cos) in the engine; the scene's is π − Y.
    let yaw = ::area::wrap(std::f32::consts::PI - s.yaw);
    game.sora.player.position = at;
    game.sora.player.yaw = yaw;
    game.event(serde_json::json!({"event":"area_player_body","tick":tick,
        "object":object,"serial":s.entity.serial,"already":already,
        "position":at,"yaw":yaw}));
}

pub fn tick(
    mut game: ResMut<Game>,
    mut gallery: ResMut<enemy_gallery::EnemyGallery>,
    area: Option<ResMut<AreaRes>>,
    mut state: ResMut<AreaEnemies>,
) {
    if !enabled() {
        return;
    }
    let Some(mut area) = area else {
        return;
    };
    super::enemy_target::tour_scan(&mut game);
    let tick = game.tick;
    gimmick_trace(&mut game, &gallery, tick);
    // FUN_1403a1f50: the area's budget (DAT_142a0f7dc, ARD op 4, default
    // 10000) less what its objects use (DAT_142a0f830): each object adds its
    // objentry +0x54 as it is made (FUN_1403b3200) and takes it off as it
    // goes (FUN_1403b2e10 / FUN_1403b4700). [U] The magic threads' costs
    // (2:68 `trap_magic_set_cost`, FUN_1403c6130) are not counted, and only
    // the room's battle actors are (not Sora or the party).
    let used: u32 = gallery
        .actors
        .iter()
        .filter(|a| {
            a.battle
                .as_ref()
                .is_some_and(|b| b.brain.alive() && !b.brain.gone())
        })
        .map(|a| {
            let id = gallery.catalog.entries[a.entry].object_id;
            u32::from(area.source.object(id).map_or(0, |o| o.spawn_limit))
        })
        .sum();
    game.world_signals.area_cost_rest = area.current.state.setup.capacity - used as f32;
    if tick.is_multiple_of(300) {
        game.event(serde_json::json!({"event":"area_cost","tick":tick,
            "capacity":area.current.state.setup.capacity,"used":used,
            "rest":area.current.state.setup.capacity - used as f32}));
    }
    let here = (area.current.world, area.current.area);
    let load = area.loads;
    if super::shared_enemies::following() {
        if !state.owed {
            state.owed = true;
            // Its own enemies went without falling: no unit is cleared.
            state.unit_of.clear();
            state.unit_seen.clear();
        }
    } else if std::mem::take(&mut state.owed) {
        // The player whose game ran them is gone from the room: this game
        // runs it from here, with those that still stood. [rewrite design]
        let mut left = super::shared_left::take(here);
        left.stand_again(|object| counted(&area.source, object));
        left.fallen
            .retain(|&s| stays_down(&area.current.state.objects, s));
        // Those this game saw fall itself; but one that stood there in the
        // other's game (which loaded the room again) stands.
        let up: Vec<u16> = left.standing.iter().map(|s| s.serial).collect();
        let kept: Vec<u16> = (state.kept.iter().copied())
            .filter(|s| !up.contains(s))
            .collect();
        left.fallen.extend(&kept);
        left.beaten
            .retain(|&s| stays_down(&area.current.state.objects, s));
        left.beaten.extend(kept);
        // One that left alive is made again by its group, here as there.
        let (beaten, objects) = (&left.beaten, &area.current.state.objects);
        left.fallen
            .retain(|s| beaten.contains(s) || !made_again(objects, *s));
        let (left_out, standing) = (left.fallen.len(), left.standing.len());
        state.taken_over = Some(left);
        state.placed = None;
        for o in area.current.state.objects.iter_mut() {
            if matches!(o.point.kind, 2 | 9) {
                (o.wave, o.timer, o.triggered) = (0, 0., false);
            }
        }
        game.event(serde_json::json!({"event":"area_enemies_own","tick":tick,
            "world":here.0,"area":here.1,"left_out":left_out,"standing":standing}));
    }
    if state.placed != Some((here.0, here.1, load)) {
        // The gallery clears its actors when it sees the room change
        // (`enemy_gallery::service`, which may run after this in the frame):
        // the new room's objects wait for that clear.
        if tick < 30 || !gallery.observed(here) {
            return;
        }
        state.placed = Some((here.0, here.1, load));
        // FUN_1403a2170 → FUN_1403f5980: the list is this room's own when
        // it was entered within its keep (op 0x06), else a fresh one; the
        // units start empty.
        let keep = area.current.state.setup.defeat_memory[0];
        // The room left: FUN_1403ffd90 for each of its objects as they go.
        let kept = std::mem::take(&mut state.kept);
        state.listed.keep_only(|s| kept.contains(&s));
        state.listed.enter(here.1, keep);
        let taken_over = state.taken_over.take();
        for &s in taken_over.iter().flat_map(|l| &l.fallen) {
            state.listed.add(s);
            state.kept.insert(s);
        }
        if taken_over.is_none() {
            // (Of a room left since.)
            super::shared_left::take(here);
        }
        let standing = taken_over
            .as_ref()
            .map_or_else(Vec::new, |l| l.standing.clone());
        state.units = vec![0; area.current.state.objects.len()];
        state.made = vec![0; area.current.state.objects.len()];
        // The scripts reach the units' walk paths through their objects.
        super::area_units::set_current(Some(super::area_units::AreaUnits::of_area(
            &area.current.state.objects,
        )));
        state.unit_of.clear();
        state.unit_seen.clear();
        // [Tour setup] Points that start disabled wait for a mission or event
        // signal the room does not send (hb25's 1000 Heartless); the tour
        // opens the group points itself.
        if game.tours.enemy_battle {
            for o in &mut area.current.state.objects {
                if o.point.kind == 2 {
                    o.flags &= !1;
                }
            }
        }
        // FUN_1403ff550: an ordinary enemy (objentry type 4 / 0x15) whose
        // serial the room's list holds is not made again (FUN_1403f5900). In a
        // room taken over nobody beaten there is: its boss's fight is won.
        let beaten = taken_over.as_ref().map_or(&[][..], |l| &l.beaten);
        let spawns: Vec<_> = area
            .current
            .spawns
            .iter()
            .filter(|s| {
                let serial = s.entity.serial;
                let counted = counted(&area.source, s.entity.object);
                !left_out(counted, state.listed.contains(serial), serial, beaten)
            })
            .cloned()
            .collect();
        let kept = area.current.spawns.len() - spawns.len();
        if kept > 0 {
            game.event(
                serde_json::json!({"event":"area_enemies_remembered","tick":tick,
                "world":here.0,"area":here.1,"left_out":kept}),
            );
        }
        for s in &spawns {
            list(
                &mut state.listed,
                &area.source,
                s.entity.object,
                s.entity.serial,
            );
        }
        let mut placed = Vec::new();
        for s in &spawns {
            let from = standing
                .iter()
                .find(|f| (f.serial, f.object) == (s.entity.serial, s.entity.object));
            let made = match from {
                Some(from) => resume(&mut gallery, s, from, game.sephiroth, here.0),
                None => place(&mut gallery, s, None, game.sephiroth, here.0),
            };
            if let Some(p) = made {
                join_unit(&mut state, &area.source, s);
                placed.push(p);
            }
        }
        // The groups' enemies that still stood in the other player's game
        // stand here at once, their point on the wave they came with.
        for (s, from) in grouped(&area.current.state.objects, &standing) {
            if let Some(p) = resume(&mut gallery, &s, from, game.sephiroth, here.0) {
                list(
                    &mut state.listed,
                    &area.source,
                    s.entity.object,
                    s.entity.serial,
                );
                join_unit(&mut state, &area.source, &s);
                let o = &mut area.current.state.objects[s.point];
                o.wave = o.wave.max(s.entity.required_count);
                placed.push(p);
            }
        }
        count_waiting(&mut state, &area.source, &area.current.state.objects);
        if taken_over.is_some() {
            let counts = |object| counted(&area.source, object);
            let fell = state.kept.clone();
            count_fallen(&mut state.made, counts, &area.current.state.objects, |s| {
                fell.contains(&s)
            });
        }
        // (A room taken over was entered long ago.)
        if taken_over.is_none() {
            // Port Royal's prize objects leave their medals (medal_scatter.rs).
            super::medal_scatter::at_spawn(&mut game, &spawns, here.0, &area.source);
            player_body(&mut game, &spawns, &area.source, tick);
        }
        // What stays out, and why: its objentry row's type, or what it lacks.
        let skipped: Vec<_> = spawns
            .iter()
            .filter(|s| fighter(&gallery, s.entity.object, game.sephiroth).is_none())
            .map(|s| {
                let object = area.source.object(s.entity.object);
                let row = gallery
                    .catalog
                    .entries
                    .iter()
                    .find(|e| e.object_id == s.entity.object);
                serde_json::json!({"object":s.entity.object,
                    "type":object.map(|o| o.object_type),
                    "spawn_type":s.entity.spawn_type,
                    "model":row.map(|e| e.model_name.clone()),
                    "model_available":row.map(|e| e.model_available),
                    "motions_available":row.map(|e| e.motions_available),
                    "animation":row.map(|e| e.animation_name.clone())})
            })
            .collect();
        game.event(
            serde_json::json!({"event":"area_enemies_placed","tick":tick,
            "world":here.0,"area":here.1,"enemies":placed,"skipped":skipped}),
        );
    }
    // [Tour setup] The unattended tour walks no route: Sora is put in the
    // group points' zones, one after another, as if he had walked in.
    if game.tours.enemy_battle
        && tick >= 40
        && state.tour_moved.is_none_or(|t| tick >= t + TOUR_ZONE_TICKS)
    {
        state.tour_moved = Some(tick);
        let zones: Vec<_> = area
            .current
            .state
            .objects
            .iter()
            .filter(|o| o.point.kind == 2)
            .filter_map(|o| o.zones.first().map(|z| z.center))
            .collect();
        let zone = (!zones.is_empty()).then(|| zones[state.tour_zone % zones.len()]);
        state.tour_zone += 1;
        if let Some([x, y, z]) = zone {
            let to = [x, -y, -z];
            game.sora.player.position = to;
            game.event(
                serde_json::json!({"event":"area_enemies_sora_moved","tick":tick,
                "to":to,"authored_debug_placement":true}),
            );
        }
    }
    super::story_drive::tick(&mut game, &mut area, tick);
    // `KH2RW_TOUR_GOTO=<tick>:<point>[:<back>][,..]` [Tour aid]: an
    // unattended run walks nowhere, so at each tick Sora is put at the
    // centre of that area point's first zone, and those who follow him come
    // after (Minnie in DC02_MS100 offers her Finish only inside zone tag
    // 417). With `back`, he stands that far before the zone on the side its
    // facing enters from, turned to go in: an exit of mode 1 or 2 takes
    // only a player walking in its way (`direction_ok`), as an exploring
    // run then does (HB24_CONFINE_3 ends at a door, signal 1).
    if let Some(v) = visual::env::var("KH2RW_TOUR_GOTO") {
        for one in v.split(',') {
            let n: Vec<u64> = one
                .split(':')
                .filter_map(|p| p.trim().parse().ok())
                .collect();
            if !(2..=3).contains(&n.len()) || n[0] != tick {
                continue;
            }
            let zone = area
                .current
                .state
                .objects
                .iter()
                .find(|o| u64::from(o.point.id) == n[1])
                .and_then(|o| o.zones.first());
            if let Some(zone) = zone {
                let [x, y, z] = zone.center;
                // The way in (`direction_ok`'s heading, engine axes, z
                // flipped to the scene's).
                let way = ::area::forward(-zone.rot_y - std::f32::consts::FRAC_PI_2);
                let back = n.get(2).map_or(0., |&b| b as f32);
                let to = [x - way[0] * back, -y, -z + way[2] * back];
                game.sora.player.position = to;
                if back > 0. {
                    game.sora.player.yaw = way[0].atan2(-way[2]);
                    // He walks in for the next 90 ticks.
                    *TOUR_WALK.lock().unwrap_or_else(|e| e.into_inner()) =
                        Some((tick + 90, [way[0], -way[2]]));
                }
                game.event(serde_json::json!({"event":"tour_goto","tick":tick,
                    "point":n[1],"to":to,"authored_debug_placement":true}));
            }
        }
    }
    // `KH2RW_TOUR_LEAD=<model>:<point>:<step>:<every>` [Tour aid]: an escort
    // the player leads. Every `every` ticks Sora stands `step` units from
    // the first actor of that model toward the centre of that point's first
    // zone (at the centre once it is nearer), as a player walks ahead and
    // waits for the one he calls (Minnie's Call Over reaches 2000 and is
    // off within 300 of her, DC02_MS100).
    if let Some(v) = visual::env::var("KH2RW_TOUR_LEAD") {
        let n: Vec<&str> = v.split(':').collect();
        let num = |i: usize| n.get(i).and_then(|t| t.trim().parse::<f32>().ok());
        if let (Some(model), Some(point), Some(step), Some(every)) =
            (n.first(), num(1), num(2), num(3))
            && every >= 1.
            && tick.is_multiple_of(every as u64)
        {
            let centre = area
                .current
                .state
                .objects
                .iter()
                .find(|o| f32::from(o.point.id) == point)
                .and_then(|o| o.zones.first().map(|z| z.center));
            let led = gallery.actors.iter().find_map(|a| {
                (gallery.catalog.entries[a.entry].model_name == *model)
                    .then(|| a.battle.as_ref().map(|b| b.brain.position()))
                    .flatten()
            });
            if let (Some([x, y, z]), Some(from)) = (centre, led) {
                let goal = Vec3::new(x, -y, -z);
                let from = Vec3::from_array(from);
                let way = goal - from;
                let to = if way.length() <= step {
                    goal
                } else {
                    from + way.normalize() * step
                };
                game.sora.player.position = to.to_array();
                game.event(serde_json::json!({"event":"tour_lead","tick":tick,
                    "from":from.to_array(),"to":to.to_array(),"left":way.length(),
                    "authored_debug_placement":true}));
            }
        }
    }
    // `KH2RW_TOUR_CHASE=<model>:<distance>:<every>[:<until>[:<x>,<z>|downhill]]` [Tour aid]: an
    // animal that runs from the player. Every `every` ticks, before tick
    // `until`, Sora stands `distance` units from the nearest actor of that
    // model, on his side of it, as a player who chases it (F_TT110 offers its command within 300,
    // TT12_WORK_BOX). Not while he is in the air, rides it (a captured
    // motion) or is hurt: he jumps on, and when it throws him off he runs
    // after it again, so no `until` need fit the ride's ticks; a hit sends
    // him off on his own (the aid kept him beside the bag, inside F_TT100's
    // reach, and he was hit each time he stood up).
    if let Some(v) = visual::env::var("KH2RW_TOUR_CHASE") {
        let n: Vec<&str> = v.split(':').collect();
        let num = |i: usize| n.get(i).and_then(|t| t.trim().parse::<f32>().ok());
        let busy = game.sora.player.action.airborne()
            || matches!(game.sora.player.action, player::Action::Hurt(_))
            || super::boss::is_capture_clip(game.sora.player.motion_id(&game.clips));
        if let (Some(model), Some(distance), Some(every)) = (n.first(), num(1), num(2))
            && every >= 1.
            && !busy
            && num(3).is_none_or(|until| (tick as f32) < until)
            && tick.is_multiple_of(every as u64)
            // `<model>` may name several, split by `/`: the nearest one still
            // in play of any (Junk Sweep's F_TT040/F_TT120/F_TT130).
            && let sora = Vec3::from_array(game.sora.player.position)
            && let Some(at) = gallery
                .actors
                .iter()
                .filter(|a| {
                    model
                        .split('/')
                        .any(|m| gallery.catalog.entries[a.entry].model_name == m.trim())
                })
                .filter_map(|a| {
                    a.battle
                        .as_ref()
                        .filter(|b| b.brain.alive() && !b.brain.gone())
                        .map(|b| Vec3::from_array(b.brain.position()))
                })
                .min_by(|p, q| p.distance(sora).total_cmp(&q.distance(sora)))
        {
            let away = Vec3::new(sora.x - at.x, 0., sora.z - at.z);
            let mut away = if away.length() > 1. {
                away.normalize()
            } else {
                Vec3::Z
            };
            let floor = |p: Vec3| player::World::floor(&game.world, p.x, p.z, at.y + 150.);
            // A fifth field `<x>,<z>`: on the side of it away from that
            // point, so his hits send it there (Cargo Climb's cart to zone
            // 118); or `downhill`: on the side where the floor is lowest.
            let toward = n.get(4).and_then(|t| {
                let (x, z) = t.split_once(',')?;
                Some(Vec3::new(
                    x.trim().parse().ok()?,
                    0.,
                    z.trim().parse().ok()?,
                ))
            });
            if let Some(t) = toward {
                away = Vec3::new(at.x - t.x, 0., at.z - t.z).normalize_or(away);
            } else if n.get(4).is_some_and(|t| t.trim() == "downhill")
                && let Some(low) = (0..16)
                    .map(|k| {
                        let a = k as f32 * std::f32::consts::TAU / 16.;
                        Vec3::new(a.sin(), 0., a.cos())
                    })
                    .filter_map(|d| floor(at + d * distance).map(|y| (d, y)))
                    .min_by(|p, q| p.1.total_cmp(&q.1))
            {
                away = low.0;
            }
            let to = at + away * distance;
            // On the floor there when there is one (a slope), else at his height.
            let y = floor(to).unwrap_or(sora.y);
            game.sora.player.position = [to.x, y, to.z];
            game.sora.player.yaw = (-away.x).atan2(-away.z);
            game.event(serde_json::json!({"event":"tour_chase","tick":tick,
                "at":at.to_array(),"to":to.to_array(),"authored_debug_placement":true}));
        }
    }
    // [Tour setup] And he goes to the nearest enemy still fighting, so its
    // close-range acts and its reaction commands come up.
    // A ride tour (`KH2RW_TOUR_RIDE`) keeps Sora where it dropped him, and
    // a lead (`KH2RW_TOUR_LEAD`) where it put him: back beside the escort,
    // Minnie's walk ends within 0.8 x 220 of him.
    if game.tours.enemy_battle
        && tick >= 60
        && tick.is_multiple_of(TOUR_CLOSE_TICKS)
        && super::room_camera::tour_ride().is_none()
        && visual::env::var("KH2RW_TOUR_LEAD").is_none()
        // Not while a captor plays its motion on him: B_EX170's Facedown
        // (561) runs him up the skyscraper from the origin, and a move
        // mid-capture threw him off it.
        && !super::boss::is_capture_clip(game.sora.player.motion_id(&game.clips))
    {
        let sora = Vec3::from_array(game.sora.player.position);
        let fighting = || {
            gallery.actors.iter().filter(|a| {
                a.battle
                    .as_ref()
                    .is_some_and(|b| b.brain.alive() && !b.brain.gone())
            })
        };
        // A boss with a character of its own first (a helper has none), so a
        // fight's own reaction commands come up.
        let boss = |a: &&enemy_gallery::GalleryActor| {
            gallery.catalog.entries[a.entry].character != 0
                && a.battle
                    .as_ref()
                    .is_some_and(|b| matches!(&b.brain, enemy_battle::Brain::Script(s) if s.boss()))
        };
        let bosses = fighting().filter(boss).count();
        let nearest = fighting()
            .filter(|a| bosses == 0 || boss(a))
            .filter_map(|a| a.battle.as_ref())
            .map(|b| Vec3::from_array(b.brain.position()))
            .min_by(|p, q| {
                p.distance_squared(sora)
                    .total_cmp(&q.distance_squared(sora))
            });
        // A boss's reaction command on offer comes first: it can stand behind
        // the boss (B_BB100's), where a walk from the front does not reach.
        // Only a shape by the boss with floor under it: B_EX110's origin-bound
        // group 21 stands about 680 out, and off the tt20 floor as he turns,
        // where Sora fell for the rest of the run and no hit could land.
        let world = &game.world;
        let offered = fighting().filter(boss).find_map(|a| {
            let b = a.battle.as_ref()?;
            let boss_at = Vec3::from_array(b.brain.position());
            b.pose.reactions.iter().find_map(|(shape, kind, argument)| {
                let at = shape.centre;
                let near = ((at - boss_at) * Vec3::new(1., 0., 1.)).length() <= TOUR_REACTION_REACH;
                let offered = *kind == data::object_collision::REACTION
                    && b.brain.reaction_offered(
                        i32::from(*argument),
                        i32::from(shape.group),
                        b.assets.default_groups,
                    );
                let floor = world.floor(at.x, at.z, boss_at.y + 200.)?;
                (near && offered).then_some([at.x, floor, at.z])
            })
        });
        let to = if let Some(at) = offered {
            Some(at)
        } else if let Some(at) = nearest
            && at.distance(sora) > 300.
        {
            let away = (sora - at) * Vec3::new(1., 0., 1.);
            Some((at + away.normalize_or_zero() * 150.).to_array())
        } else {
            None
        };
        if let Some(to) = to {
            game.sora.player.position = to;
            game.event(
                serde_json::json!({"event":"area_enemies_sora_moved","tick":tick,
                "to":to,"authored_debug_placement":true,"close":true}),
            );
        }
    }
    // The scripts' `func_history_clear_enemy` and `obj_levelup_unit`.
    let mut clears = 0;
    let mut level_ups = Vec::new();
    for a in gallery.actors.iter_mut() {
        if let Some(enemy_battle::Brain::Script(s)) = a.battle.as_mut().map(|b| &mut b.brain) {
            clears += s.take_history_clears();
            level_ups.extend(s.take_unit_level_ups());
        }
    }
    // FUN_1403fe290: each unit's count still out goes back to what it made,
    // and the room's made list empties.
    for _ in 0..clears {
        state.units = state.made.clone();
        state.listed.clear_current();
        game.event(serde_json::json!({"event":"area_history_clear","tick":tick,
            "units":&state.units}));
    }
    // FUN_14042dc10: the unit steps its wave and acts as its zone would
    // (`::area::Area::level_up`).
    for unit in level_ups {
        let ar = &mut *area;
        let request = {
            let mut census = Census {
                gallery: &gallery,
                listed: &mut state.listed,
                source: &ar.source,
            };
            ar.current.state.level_up(unit as usize, &mut census)
        };
        if let Some(::area::Request::Group { object } | ::area::Request::Stream { object }) =
            request
        {
            ar.groups.push(object);
        }
        let o = ar.current.state.objects.get(unit as usize);
        game.event(
            serde_json::json!({"event":"area_level_up","tick":tick,"unit":unit,
            "kind":o.map(|o| o.point.kind),"wave":o.map(|o| o.wave),
            "request":request.is_some()}),
        );
    }
    // The scripts' `unit_enable` / `unit_disable` (the eh22 dragon opens and
    // closes its gauge enemies' points 98.. this way) switch the points.
    for a in gallery.actors.iter_mut() {
        let Some(enemy_battle::Brain::Script(s)) = a.battle.as_mut().map(|b| &mut b.brain) else {
            continue;
        };
        for (id, enabled) in s.take_unit_requests() {
            let found = area.current.state.set_unit(id, enabled);
            let sora = game.sora.player.position;
            // The point as it stands: its kind, flags, wave and timer, its
            // zones, the wave header bytes +0x22..+0x24 (weight cap, end,
            // restart), and each entity's object, spawn type, serial,
            // required count and respawn delay.
            let point = area
                .current
                .state
                .objects
                .iter()
                .find(|o| u32::from(o.point.id) == id)
                .map(|o| {
                    serde_json::json!({"kind":o.point.kind,"flags":o.flags,"wave":o.wave,
                    "timer":o.timer,"zones":o.zones.iter().map(|z| (z.center, z.half, z.option)).collect::<Vec<_>>(),"header":&o.point.header[0x22..0x25],
                    "entities":o.point.entities.iter().map(|e| (e.object, e.spawn_type,
                        e.serial, e.required_count, e.respawn_delay)).collect::<Vec<_>>()})
                });
            game.event(
                serde_json::json!({"event":"area_unit","tick":tick,"unit":id,
                "enabled":enabled,"found":found,"point":point,"sora":sora}),
            );
        }
    }
    let groups = std::mem::take(&mut area.groups);
    let area = &mut *area;
    for object in groups {
        if area
            .current
            .state
            .objects
            .get(object)
            .is_some_and(|o| o.point.kind == 9)
        {
            stream(&mut game, &mut gallery, &mut state, area, object, tick);
            continue;
        }
        let made = {
            let mut census = Census {
                gallery: &gallery,
                listed: &mut state.listed,
                source: &area.source,
            };
            area.current.state.group_spawn(object, &mut census)
        };
        // `KH2RW_AREA_DEBUG=1` [Test]: once a second, a group point that made
        // nothing, with its wave, timer and each entity's (serial, required
        // count, listed, alive).
        if made.is_empty()
            && tick.is_multiple_of(60)
            && visual::env::is_set("KH2RW_AREA_DEBUG")
            && let Some(o) = area.current.state.objects.get(object)
        {
            use ::area::Census as _;
            let census = Census {
                gallery: &gallery,
                listed: &mut state.listed,
                source: &area.source,
            };
            let entities: Vec<_> = o
                .point
                .entities
                .iter()
                .map(|e| {
                    (
                        e.serial,
                        e.required_count,
                        census.listed(e.serial),
                        census.alive(e.serial),
                    )
                })
                .collect();
            game.event(serde_json::json!({"event":"area_group_idle","tick":tick,
                "point":o.point.id,"wave":o.wave,"timer":o.timer,"flags":o.flags,
                "entities":entities}));
        }
        let env = MapEnv {
            room: &game.world,
            player: asker(&game, &area.current.state.objects[object].zones),
        };
        let mut placed = Vec::new();
        for g in &made {
            let [x, y, z] = g.spawn.entity.position;
            let flying = area
                .source
                .object(g.spawn.entity.object)
                .is_some_and(|o| o.flags >> 3 & 1 != 0);
            let at = free_point(&mut state, &env, flying, g.place, Vec3::new(x, -y, -z));
            let world = area.current.world;
            if let Some(p) = place(&mut gallery, &g.spawn, Some(at), game.sephiroth, world) {
                rejoin_unit(&mut state, &area.source, &g.spawn);
                placed.push(p);
            } else {
                // Not made (the list is full): off the made list again, so a
                // later round makes it. [rewrite design: the engine's list
                // has no such cap]
                state.listed.remove(g.spawn.entity.serial);
            }
        }
        if !placed.is_empty() {
            let wave = area.current.state.objects[object].wave;
            game.event(serde_json::json!({"event":"area_group_spawn","tick":tick,
                "point":area.current.state.objects[object].point.id,"wave":wave,"enemies":placed}));
        }
    }
    // [Test aid] The story drive plays a room's fight before it stands in
    // for it: the fighters standing (the ones the stand-in below would put
    // down) and how the nearest lies from Sora.
    if super::story_drive::enabled() && tick.is_multiple_of(5) {
        let sora = Vec3::from_array(game.sora.player.position);
        let catalog = &gallery.catalog;
        let standing: Vec<(u64, Vec3)> = gallery
            .actors
            .iter()
            .filter(|a| matches!(catalog.entries[a.entry].object_type, 3 | 4 | 12 | 0x15))
            .filter_map(|a| {
                let b = a.battle.as_ref().filter(|b| b.brain.alive())?;
                Some((a.id, Vec3::from_array(b.brain.position()) - sora))
            })
            .collect();
        let nearest = standing
            .iter()
            .map(|&(_, d)| [d.x, d.z])
            .min_by(|a, b| a[0].hypot(a[1]).total_cmp(&b[0].hypot(b[1])));
        // [Test aid] `KH2RW_AREA_DEBUG`: what the fighters' scripts made.
        if game.tick.is_multiple_of(60) && visual::env::var("KH2RW_AREA_DEBUG").is_some() {
            for a in &gallery.actors {
                let Some(b) = a.battle.as_ref() else {
                    continue;
                };
                let enemy_battle::Brain::Script(s) = &b.brain else {
                    continue;
                };
                let calls: Vec<_> = (b.pose.reactions.iter())
                    .map(|(s, _, command)| (*command, s.group, s.centre.to_array(), s.radius))
                    .collect();
                game.event(serde_json::json!({"event":"act_waits","tick":tick,
                    "actor":a.id,"waits":s.act_waits(),"at":b.brain.position(),"calls":calls}));
                let made = s.made_seen();
                if !made.is_empty() {
                    game.event(serde_json::json!({"event":"script_made","tick":tick,
                        "actor":a.id,"made":made}));
                }
            }
        }
        let nearest = if super::story_fights::on() {
            let foe = fight_foe(&game, &gallery, sora);
            let body = player::Body {
                radius: game.params.radius,
                height: game.params.height,
                step: game.params.step_height,
            };
            let way = super::story_fights::after(foe, game.tick, &game.world, &body, sora);
            let led = (gallery.actors.iter())
                .filter(|a| gallery.catalog.entries[a.entry].model_name == "N_DC010_BTL")
                .find_map(|a| Some(Vec3::from_array(a.battle.as_ref()?.brain.position()) - sora));
            let tag = (area.current.state.objects.iter())
                .filter(|o| o.point.kind == 4)
                .find_map(|o| o.zones.first())
                .map(|z| Vec3::new(z.center[0], sora.y, -z.center[2]) - sora);
            let way = way.or(super::story_fights::leads(led.zip(tag)));
            if super::story_fights::lets_go() && game.target_state.target_locked {
                game.input_queues.lock_queued = true;
            }
            way
        } else {
            nearest
        };
        super::story_drive::foes(standing.iter().map(|&(id, _)| id).collect(), nearest);
    }
    // `KH2RW_TOUR_DEFEAT=<tick>[:<every>]` [Tour aid]: an unattended story run
    // gets past a fight it can't win. Sora takes no damage (F3's
    // Invincible), and from that tick, every `every` ticks (60), each
    // placed enemy (objentry types 3, 4, 12, 0x15: the fighters
    // `enemy_battle::supported` makes) still standing is defeated as
    // F3's "Defeat this enemy" does: it dies by the game's death path
    // (`Object::die`), so its dead act runs and the counts and missions see
    // it go down (a boss's signal 4 is its mission's clear).
    //
    // Nobody falls while an event is current (a mission's start overlay),
    // nor in the 30 ticks after one: a player can't strike then, and a
    // mission script that waits on `event_is_exec` (1:34) clears its result
    // word once the event ends (MU09_MS108 loses a boss down before then).
    // Nor before the story has arrived in the room: the signals raised
    // before then are dropped (HB08_MS102's DEAD_GROUP 56 opens its next
    // waves).
    if let Some((from, every)) = tour_defeat() {
        game.unattended.cheats.invincible = true;
        if super::current_event::is_current(&game)
            || super::story_events::enabled() && !super::story_events::arrived(area.loads)
        {
            state.tour_event_at = tick;
        }
        let quiet = tick >= state.tour_event_at + 30;
        if quiet && tick >= from && (tick - from).is_multiple_of(every) {
            let mut defeated = Vec::new();
            // `KH2RW_TOUR_DEFEAT_MODELS=<model>,..`: objects of these models
            // go down too (breakable props a player would strike);
            // `KH2RW_TOUR_DEFEAT_SPARE=<model>,..`: these stay up (a boss
            // whose fight ends by the enemies it makes).
            let also: Vec<String> = visual::env::var("KH2RW_TOUR_DEFEAT_MODELS")
                .map(|v| v.split(',').map(|m| m.trim().to_owned()).collect())
                .unwrap_or_default();
            let spare: Vec<String> = visual::env::var("KH2RW_TOUR_DEFEAT_SPARE")
                .map(|v| v.split(',').map(|m| m.trim().to_owned()).collect())
                .unwrap_or_default();
            let g = &mut *gallery;
            let catalog = &g.catalog;
            for a in g.actors.iter_mut() {
                // The actor's own objentry type: the ones a script makes
                // (Demyx's water forms) have no spawn record.
                let entry = &catalog.entries[a.entry];
                let model = &entry.model_name;
                let fighter = (matches!(entry.object_type, 3 | 4 | 12 | 0x15)
                    || also.iter().any(|m| m == model))
                    && !spare.iter().any(|m| m == model);
                let Some(b) = a.battle.as_mut().filter(|b| fighter && b.brain.alive()) else {
                    continue;
                };
                b.brain.defeat();
                defeated.push(a.spawn_serial);
            }
            if !defeated.is_empty() {
                super::story_drive::downed(defeated.len());
                game.event(serde_json::json!({"event":"tour_defeat","tick":tick,
                    "serials":defeated}));
            }
        }
    }
    // `KH2RW_TOUR_UNSTICK=<ticks>` [Tour aid]: an unattended run can't
    // steer the servants Sora leads, and a path walker whose hop can't
    // clear a ledge (BB12's last lantern stands two 130-unit steps above
    // the room; the walkers hop 42) makes no headway. One in a forward walk
    // act that has not come 60 units nearer its path's next node in that
    // many ticks is stood on the node; Mrs. Potts' `move_jump` hops at her
    // target, Sora, and one stuck below him is stood by him.
    if let Some(wait) = visual::env::var("KH2RW_TOUR_UNSTICK").and_then(|v| v.parse::<u64>().ok()) {
        let sora = game.sora.player.position;
        for a in &mut gallery.actors {
            let Some(b) = a.battle.as_mut() else {
                continue;
            };
            let act = b.brain.description();
            let at = b.brain.position();
            let next = match act.as_str() {
                "move_pass" | "move_path" => b.brain.route_progress().map(|(_, n)| n),
                "move_jump" if sora[1] - at[1] > 100. => Some([sora[0], sora[1], sora[2] + 120.]),
                _ => None,
            };
            // A walk act that ends and starts again (`move_selector`
            // between hops) is one walk; a longer pause starts afresh.
            let Some(next) = next else {
                if state
                    .tour_unstick
                    .get(&a.id)
                    .is_some_and(|s| tick - s.3 > 30)
                {
                    state.tour_unstick.remove(&a.id);
                }
                continue;
            };
            // A walker below its goal by more than a hop is judged by the
            // climb left (sliding along a ledge is no headway).
            let rise = next[1] - at[1];
            let gap = if rise > 100. {
                rise
            } else {
                (at[0] - next[0]).hypot(at[2] - next[2])
            };
            let seen = state
                .tour_unstick
                .entry(a.id)
                .or_insert((gap, tick, next, tick));
            seen.3 = tick;
            // A path's next node counts as new ground; Sora moving does not.
            let new_node =
                act != "move_jump" && (seen.2[0] - next[0]).hypot(seen.2[2] - next[2]) > 30.;
            if new_node || gap < seen.0 - 60. {
                *seen = (gap, tick, next, tick);
            } else if tick - seen.1 >= wait {
                b.brain.tour_place(next);
                state.tour_unstick.remove(&a.id);
                game.event(serde_json::json!({"event":"tour_unstick","tick":tick,
                    "actor":a.id,"to":next}));
            }
        }
    }
    // The fallen the list keeps (FUN_1403ffd90's dead branch): those whose
    // spawn record's +0x30 (the required count) is below 100.
    for a in &gallery.actors {
        if a.spawn_serial == 0
            || state.kept.contains(&a.spawn_serial)
            || !a.battle.as_ref().is_some_and(|b| b.brain.died())
        {
            continue;
        }
        if stays_down(&area.current.state.objects, a.spawn_serial) {
            state.kept.insert(a.spawn_serial);
        }
    }
    // Then the gone leave the list (the list holds at most
    // `enemy_gallery::MAX_ACTORS`; the final ride's later waves need the
    // places of the earlier ones, #171).
    let going: Vec<(u64, u16, bool)> = (gallery.actors.iter())
        .filter(|a| a.spawn_serial != 0)
        .filter_map(|a| {
            let b = a.battle.as_ref().filter(|b| b.brain.gone())?;
            Some((a.id, a.spawn_serial, b.brain.died()))
        })
        .collect();
    let reaped = gallery.reap_gone();
    // FUN_1403ffd90, as each goes: one that left alive is off the made list,
    // and so is a dead one whose required count is 100 or more, which its
    // group makes again (the pots of the Hydra's fight); the point then
    // waits its own delay (header +0x20).
    for &(_, serial, died) in going.iter().filter(|(id, ..)| reaped.contains(id)) {
        let objects = &mut area.current.state.objects;
        if !died || !stays_down(objects, serial) {
            state.listed.remove(serial);
        }
        if !died && made_again(objects, serial) {
            state.unit_seen.remove(&serial);
        }
        if let Some(o) =
            (objects.iter_mut()).find(|o| o.point.entities.iter().any(|e| e.serial == serial))
        {
            o.timer = f32::from(u16::from_le_bytes([
                o.point.header[0x20],
                o.point.header[0x21],
            ]));
        }
    }
    if !reaped.is_empty() {
        game.event(serde_json::json!({"event":"area_actors_reaped","tick":tick,"actors":reaped}));
    }
    let mut signals = Vec::new();
    // (Another player's game counts the enemies it runs.)
    if !state.owed {
        units_tick(
            &mut state,
            &gallery,
            &area.current.state.objects,
            &mut signals,
        );
    }
    for &(code, arg) in &signals {
        // (The other players' games in the room hear it too.)
        super::shared_enemies::note_signal(tick, 0, code, arg);
        game.event(
            serde_json::json!({"event":"area_units_signal","tick":tick,"code":code,
            "arg":arg}),
        );
    }
    game.world_signals.mission_signals.extend(signals);
    // A summoner's call (M_EX740, `enemy_summon_entry`) adds a fighter of its
    // own, with a serial past the area's.
    let summoned: Vec<_> = gallery
        .actors
        .iter_mut()
        .filter_map(|a| a.battle.as_mut())
        .filter_map(|b| match &mut b.brain {
            enemy_battle::Brain::Script(s) => Some(s.take_summoned()),
            _ => None,
        })
        .flatten()
        .collect();
    for (object, at, yaw) in summoned {
        if gallery.actors.len() >= enemy_gallery::MAX_ACTORS || super::debug_menu::spawns_stopped()
        {
            break;
        }
        if let Some(entry) = fighter(&gallery, object, game.sephiroth) {
            state.summon_serial = state.summon_serial.wrapping_add(1);
            gallery.queue_spawn(
                entry,
                Vec3::from_array(at),
                yaw,
                0xf000 | state.summon_serial,
            );
            let model = gallery.catalog.entries[entry].model_name.clone();
            game.event(
                serde_json::json!({"event":"area_enemy_summoned","tick":tick,
                "model":model,"position":at}),
            );
        }
    }
    // Every placed enemy gets its AI once its summon has been made.
    let ids: Vec<_> = gallery
        .actors
        .iter()
        .filter(|a| {
            a.spawn_serial != 0
                && a.battle.is_none()
                && !state.enabled.contains(&a.id)
                // Another game's enemy, drawn here, does not fight here.
                && !super::shared_enemies::is_drawn(a)
        })
        .map(|a| a.id)
        .collect();
    for id in ids {
        state.enabled.insert(id);
        gallery.select(id);
        gallery.queue_battle();
    }
}

/// `KH2RW_TOUR_GOTO`'s walk in: until which tick, and the way (scene x, z)
/// [Tour aid].
static TOUR_WALK: std::sync::Mutex<Option<(u64, [f32; 2])>> = std::sync::Mutex::new(None);

/// Sora walks that way (scene x, z) until tick `until` [Tour aid].
pub fn walk_in(until: u64, way: [f32; 2]) {
    *TOUR_WALK.lock().unwrap_or_else(|e| e.into_inner()) = Some((until, way));
}

/// The walk in ends with the area it walked into: a new area, or a new
/// part of the one-window host whose ticks start again, must not take the
/// last area's walk on (Timeless River's wi07 was left at tick 32 by it).
pub fn end_walk() {
    *TOUR_WALK.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// The way `KH2RW_TOUR_GOTO` has Sora walk at `tick`, if any [Tour aid].
pub fn tour_walk(tick: u64) -> Option<[f32; 2]> {
    TOUR_WALK
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .filter(|&(until, _)| tick < until)
        .map(|(_, way)| way)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A room walked into again leaves out who was counted there as always; a
    /// room taken over leaves out everyone beaten in it, a boss too.
    #[test]
    fn a_beaten_boss_stays_out_of_a_room_taken_over() {
        let (heartless, boss) = (12, 40);
        assert!(left_out(true, true, heartless, &[]));
        assert!(!left_out(true, false, heartless, &[]));
        assert!(!left_out(false, true, boss, &[]), "a boss fought again");
        assert!(left_out(false, false, boss, &[boss]));
        assert!(!left_out(false, false, boss, &[heartless]));
        assert!(!left_out(false, false, 0, &[0]), "one with no serial");
    }
}
