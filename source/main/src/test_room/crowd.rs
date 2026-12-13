//! The area's crowds each tick (`crate::crowds`): their members step with
//! the camera and Sora (FUN_14041f830 → FUN_140412b90 after the crowd's
//! own tick), they make their real enemies through the area's enemies
//! (`area_enemies`, on with `KH2RW_AREA_ENEMIES=1`), and each of those that
//! falls is the crowd's message 0x4b. The unattended `--crowd-tour` stands
//! Sora in the first group and turns the view.
use super::room_area::{AreaRes, RoomWorld, to_world};
use super::room_state::{CameraRig, Game};
use super::{area_enemies, enemy_battle, enemy_gallery, enemy_script};
use bevy::prelude::*;
use enemy::crowd::{Floor, Host, Sora, View};

/// The tour: Sora stands 1000 out from the first crowd's first group from
/// tick 20, facing it (members past 700 hold their places), then from tick
/// 150 at its centre (they scatter, or make their enemies), the view turning.
const TOUR_PLACE: u64 = 20;
const TOUR_IN: u64 = 150;
const TOUR_DEFEAT: u64 = 200;
pub const CAPTURES: [u64; 4] = [60, 120, 180, 240];
const END: u64 = 300;

/// The tour's last tick: 300, or `KH2RW_TOUR_CROWD_END` [tour aid] for a
/// longer stand in the group (so a made M_EX770 has time to strike).
pub fn end() -> u64 {
    visual::env::var("KH2RW_TOUR_CROWD_END")
        .map(str::to_owned)
        .and_then(|v| v.parse().ok())
        .unwrap_or(END)
}
/// `KH2RW_TOUR_CROWD_SWEEP=1` [tour aid]: the tour takes the reaction
/// commands the crowd's enemies offer (Triangle every 2 ticks), leaves Sora
/// free from the first one on (so a script's jump and capture move him).
/// M_EX770's Sparkle Ray (28) is pressed the game's way: once Sora lands in
/// the robot's capture 254, its range 20 offers it on record 1
/// (`sora_capture`).
pub fn sweep_aid() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| visual::env::is_set("KH2RW_TOUR_CROWD_SWEEP"))
}
/// M_EX770's Snag, the command that starts its capture (trigger 11 case 27).
pub const SNAG: u16 = 27;
/// Set by the first command the sweep aid takes: the tour stops placing Sora.
static SORA_FREE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn free_sora() {
    SORA_FREE.store(true, std::sync::atomic::Ordering::Relaxed);
}
/// The sweep aid's place for Sora: beside the enemy whose command shows
/// dimmed (out of its reach), set by the reaction search.
static STAND_BY: std::sync::Mutex<Option<[f32; 3]>> = std::sync::Mutex::new(None);
pub fn stand_by(at: [f32; 3]) {
    *STAND_BY.lock().unwrap_or_else(|e| e.into_inner()) = Some(at);
}
/// FUN_14041eb30's box round a member (DAT_1407536c0 / DAT_1407536d0).
const BOX_LOW: [f32; 3] = [-256., -512., -256.];
const BOX_HIGH: [f32; 3] = [256., 0., 256.];
/// [I] The view's width for the frustum test (the room draws 16:9).
const ASPECT: f32 = 16. / 9.;
/// [I] The serials the room gives a crowd's enemies: the area's enemies take
/// their AI only with a serial (a made object has no spawn record).
const SERIAL: u16 = 0xc000;

/// The crowd's view of the field this tick.
struct Field<'a> {
    game: &'a mut Game,
    gallery: Option<&'a mut enemy_gallery::EnemyGallery>,
    view: View,
    tan_up: f32,
    /// Enemies asked of the gallery this tick (it makes them next).
    asked: Vec<u32>,
    culled: Vec<u64>,
    budget: Budget,
}

/// FUN_1403df930's gate (FUN_1403a1f00): an object is made only while its
/// objentry +0x54 fits in the area's capacity (ARD op 4, default 10000) less
/// what the area's objects already use. The game has no fixed count of
/// objects; this is what limits a crowd's real enemies.
struct Budget {
    capacity: f32,
    /// The costs of the room's standing battle actors, of those asked for
    /// and not made yet, and of this tick's asks.
    used: f32,
    /// The objentry +0x54 of each crowd's enemy kinds.
    costs: Vec<(u32, u8)>,
    /// Asks refused this tick because their cost did not fit.
    refused: u32,
}

impl Budget {
    fn new(
        area: &AreaRes,
        gallery: Option<&enemy_gallery::EnemyGallery>,
        kinds: impl Iterator<Item = u32>,
    ) -> Self {
        let cost = |id: u32| area.source.object(id).map_or(0, |o| o.spawn_limit);
        // As `area_enemies` counts the area's used capacity: the battle
        // actors that are up.
        let used: u32 = gallery.map_or(0, |g| {
            let of = |entry: usize| {
                g.catalog
                    .entries
                    .get(entry)
                    .map_or(0, |e| u32::from(cost(e.object_id)))
            };
            g.actors
                .iter()
                .filter(|a| {
                    a.battle
                        .as_ref()
                        .is_some_and(|b| b.brain.alive() && !b.brain.gone())
                })
                .map(|a| of(a.entry))
                .chain(g.pending_entries().map(of))
                .sum()
        });
        let mut costs: Vec<(u32, u8)> = Vec::new();
        for k in kinds {
            if !costs.iter().any(|&(o, _)| o == k) {
                costs.push((k, cost(k)));
            }
        }
        Self {
            capacity: area.current.state.setup.capacity,
            used: used as f32,
            costs,
            refused: 0,
        }
    }

    /// FUN_1403a1f00: the cost fits; when it does it is counted as used.
    fn take(&mut self, enemy: u32) -> bool {
        let cost = f32::from(
            self.costs
                .iter()
                .find(|&&(o, _)| o == enemy)
                .map_or(0, |&(_, c)| c),
        );
        if cost <= self.capacity - self.used {
            self.used += cost;
            true
        } else {
            self.refused += 1;
            false
        }
    }
}

impl Field<'_> {
    fn sees(&self, p: [f32; 3]) -> [bool; 6] {
        let c = self.view.to_camera(p);
        let h = c[2] * self.tan_up;
        let w = h * ASPECT;
        [
            c[2] < 1.,
            c[0] < -w,
            c[0] > w,
            c[1] < -h,
            c[1] > h,
            c[2] > 100_000.,
        ]
    }

    fn fighting(&self) -> impl Iterator<Item = &enemy_gallery::GalleryActor> {
        self.gallery
            .iter()
            .flat_map(|g| g.actors.iter())
            .filter(|a| {
                a.battle
                    .as_ref()
                    .is_some_and(|b| b.brain.alive() && !b.brain.gone())
            })
    }
}

impl Floor for Field<'_> {
    fn floor(&self, from: [f32; 3], to: [f32; 3], mask: u32) -> Option<[f32; 3]> {
        match &self.game.world {
            RoomWorld::Map(map) => map
                .line(to_world(from), to_world(to), mask)
                .map(|(p, _)| to_world(p)),
            RoomWorld::Triangles(_) => None,
        }
    }
}

impl Host for Field<'_> {
    /// FUN_1403f3ed0: out only when every corner of the box is outside one
    /// side of the view.
    fn in_view(&self, at: [f32; 3]) -> bool {
        let mut out = [true; 6];
        for k in 0..8 {
            let corner = std::array::from_fn(|i| {
                at[i]
                    + if k >> i & 1 == 0 {
                        BOX_LOW[i]
                    } else {
                        BOX_HIGH[i]
                    }
            });
            let s = self.sees(corner);
            for (o, x) in out.iter_mut().zip(s) {
                *o &= x;
            }
        }
        !out.iter().any(|&o| o)
    }

    fn spawn(&mut self, enemy: u32, at: [f32; 3], yaw: f32, args: [i32; 2]) -> bool {
        if !area_enemies::enabled() || super::debug_menu::spawns_stopped() {
            return false;
        }
        let pending = self.asked.len();
        let Some(gallery) = self.gallery.as_deref_mut() else {
            return false;
        };
        let standing = gallery
            .actors
            .iter()
            .filter(|a| a.battle.as_ref().is_none_or(|b| !b.brain.gone()))
            .count();
        // [I] The room's own cap on its actors stays as a backstop.
        if standing + pending >= enemy_gallery::MAX_ACTORS {
            return false;
        }
        let Some(entry) = gallery.catalog.entries.iter().position(|e| {
            e.object_id == enemy
                && enemy_battle::supported(e)
                && e.model_available
                && (e.motions_available || e.animation_name.is_empty())
        }) else {
            return false;
        };
        if !self.budget.take(enemy) {
            return false;
        }
        let serial = SERIAL | (gallery.actors.len() + pending) as u16;
        gallery.queue_spawn_with(
            entry,
            Vec3::from_array(to_world(at)),
            ::area::wrap(std::f32::consts::PI - yaw),
            serial,
            args,
            enemy_script::Carried::default(),
        );
        self.asked.push(enemy);
        true
    }

    fn cull_out_of_view(&mut self) {
        let out = self
            .fighting()
            .find(|a| !self.in_view(to_world(a.position.to_array())))
            .map(|a| a.id);
        if let (Some(id), Some(g)) = (out, self.gallery.as_deref_mut()) {
            let keep = g.selected;
            g.selected = Some(id);
            g.remove_selected();
            g.selected = keep.filter(|&k| k != id);
            self.culled.push(id);
        }
    }

    fn live(&self, enemy: Option<u32>) -> u32 {
        let catalog = self.gallery.as_deref().map(|g| &g.catalog);
        let made = self
            .fighting()
            .filter(|a| {
                enemy.is_none_or(|k| {
                    catalog
                        .is_some_and(|c| c.entries.get(a.entry).is_some_and(|e| e.object_id == k))
                })
            })
            .count();
        let asked = self
            .asked
            .iter()
            .filter(|&&k| enemy.is_none_or(|e| e == k))
            .count();
        (made + asked) as u32
    }

    /// [I] The room has no event holding the field while it runs.
    fn in_event(&self) -> bool {
        false
    }

    fn sora_can_act(&self) -> bool {
        self.game.sora.vitals.hp > 0
    }

    /// FUN_140427d30 walks the attack list (DAT_142a24b40 through
    /// FUN_1403cfe70) for one whose parameter id (+0x18) is 0x44: ATKP 68,
    /// the radius-100 blow M_EX770's script makes (`attack_new(68, -1, 0)`).
    fn sweeping(&self) -> bool {
        self.gallery.iter().flat_map(|g| g.actors.iter()).any(|a| {
            a.battle.as_ref().is_some_and(|b| {
                b.brain
                    .script_attacks()
                    .iter()
                    .any(|k| k.id == enemy::crowd::SWEEP_ATTACK)
            })
        })
    }

    fn signal(&mut self, signal: i32) {
        self.game.world_signals.mission_signals.push((signal, 0));
        let tick = self.game.tick;
        self.game
            .event(serde_json::json!({"event":"crowd_signal","tick":tick,"signal":signal}));
    }
}

pub fn tick(
    mut game: ResMut<Game>,
    mut rig: ResMut<CameraRig>,
    area: Option<ResMut<AreaRes>>,
    gallery: Option<ResMut<enemy_gallery::EnemyGallery>>,
    mut alive: Local<std::collections::HashMap<u64, u32>>,
) {
    let Some(mut area) = area else { return };
    let tick = game.tick;
    if game.tours.crowd {
        tour(&mut game, &mut rig, &area, tick);
    }
    if area.current.crowds.is_empty() {
        alive.clear();
        return;
    }
    // The camera rig is in the engine's frame (+Y down), as the members.
    let view = View::look(rig.camera.eye, rig.camera.look_at);
    let tan_up = (rig.camera.vertical_fov() * 0.5).tan();
    let sora_at = to_world(game.sora.player.position);
    let yaw = game.sora.player.yaw;
    // Scene facing (sin, cos) in the engine's frame.
    let sora = Sora {
        at: sora_at,
        facing: [yaw.sin(), 0., -yaw.cos()],
    };
    let mut gallery = gallery;
    // A crowd's enemy that left (its script's leave) is freed, as the
    // engine frees a leaving object; the room keeps others' actors.
    if let Some(g) = gallery.as_deref_mut() {
        let left: Vec<u64> = g
            .actors
            .iter()
            .filter(|a| a.spawn_serial & SERIAL == SERIAL)
            .filter(|a| a.battle.as_ref().is_some_and(|b| b.brain.gone()))
            .map(|a| a.id)
            .collect();
        for id in left {
            let keep = g.selected.filter(|&k| k != id);
            g.select(id);
            g.remove_selected();
            g.selected = keep;
        }
    }
    // [Tour aid] One of the crowd's enemies is struck down at tick 200, so
    // the count of the fallen shows in the run.
    // `KH2RW_TOUR_CROWD_DEFEAT_EVERY=<n>` [tour aid]: one more each n ticks
    // after that, so a charge can run to its last member.
    let every = visual::env::var("KH2RW_TOUR_CROWD_DEFEAT_EVERY")
        .map(str::to_owned)
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|&n| n > 0);
    let defeat_now = tick == TOUR_DEFEAT
        || every.is_some_and(|n| tick > TOUR_DEFEAT && (tick - TOUR_DEFEAT).is_multiple_of(n));
    if game.tours.crowd
        && defeat_now
        && let Some(g) = gallery.as_deref_mut()
    {
        let kinds: Vec<u32> = area
            .current
            .crowds
            .iter()
            .flat_map(|c| c.enemies())
            .collect();
        let target = g
            .actors
            .iter()
            .filter(|a| a.battle.as_ref().is_some_and(|b| b.brain.alive()))
            .find(|a| {
                g.catalog
                    .entries
                    .get(a.entry)
                    .is_some_and(|e| kinds.contains(&e.object_id))
            })
            .map(|a| a.id);
        if let Some(id) = target {
            g.select(id);
            g.defeat_selected();
        }
    }
    // The crowds' enemies struck down since the last tick (message 0x4b):
    // up last tick, now at 0 HP. [I] One that leaves (its script's leave)
    // sends nothing.
    let mut fallen: Vec<u32> = Vec::new();
    if let Some(g) = gallery.as_deref() {
        let mut now = std::collections::HashMap::new();
        for a in &g.actors {
            let (Some(e), Some(b)) = (g.catalog.entries.get(a.entry), a.battle.as_ref()) else {
                continue;
            };
            if b.brain.alive() && !b.brain.gone() {
                now.insert(a.id, e.object_id);
            } else if b.brain.hp() <= 0
                && let Some(&kind) = alive.get(&a.id)
            {
                fallen.push(kind);
            }
        }
        *alive = now;
    }
    let started = std::time::Instant::now();
    let mut members = 0;
    let budget = Budget::new(
        &area,
        gallery.as_deref(),
        area.current.crowds.iter().flat_map(|c| c.enemies()),
    );
    let mut field = Field {
        game: &mut game,
        gallery: gallery.as_deref_mut(),
        view,
        tan_up,
        asked: Vec::new(),
        culled: Vec::new(),
        budget,
    };
    let sweeping = field.sweeping();
    let mut swept = Vec::new();
    for c in &mut area.current.crowds {
        let kinds = c.enemies();
        for _ in fallen.iter().filter(|k| kinds.contains(k)) {
            c.fallen(&mut field, sora.at);
        }
        let thrown = |c: &crate::crowds::Crowd| {
            c.members
                .iter()
                .filter(|m| m.state == enemy::crowd::State::Thrown)
                .count()
        };
        let before = (thrown(c), c.counts.killed);
        c.tick(&mut field, &view, &sora);
        members += c.members.len();
        if sweeping {
            swept.push(serde_json::json!({"object":c.object,
                "thrown_before":before.0,"thrown":thrown(c),
                "struck":c.counts.killed - before.1,
                "groups_in_way":c.groups.iter().filter(|g| g.flags & 2 != 0).count()}));
        }
    }
    // A live ATKP 68 attack (M_EX770's sweep) and what it did this tick.
    if sweeping {
        let near: Vec<_> = field
            .fighting()
            .filter(|a| {
                a.battle.as_ref().is_some_and(|b| {
                    b.brain
                        .script_attacks()
                        .iter()
                        .any(|k| k.id == enemy::crowd::SWEEP_ATTACK)
                })
            })
            .map(|a| {
                let p = to_world(a.position.to_array());
                let d = [p[0] - sora.at[0], p[2] - sora.at[2]];
                (a.id, (d[0] * d[0] + d[1] * d[1]).sqrt())
            })
            .collect();
        field
            .game
            .event(serde_json::json!({"event":"crowd_sweep","tick":tick,
            "attackers":near,"crowds":swept}));
    }
    let (asked, culled) = (field.asked.len(), field.culled.len());
    let budget = serde_json::json!({"capacity":field.budget.capacity,
        "used":field.budget.used,"refused":field.budget.refused});
    for id in std::mem::take(&mut field.culled) {
        alive.remove(&id);
    }
    if tick.is_multiple_of(60) || game.tours.crowd {
        let micros = started.elapsed().as_micros() as u64;
        let counts: Vec<_> = area
            .current
            .crowds
            .iter()
            .map(|c| {
                let state =
                    |s: enemy::crowd::State| c.members.iter().filter(|m| m.state == s).count();
                serde_json::json!({"object":c.object,"members":c.counts.members,
                "killed":c.counts.killed,"live":c.counts.live,"charge":c.counts.charge,
                "diving":state(enemy::crowd::State::Dive),
                "thrown":state(enemy::crowd::State::Thrown),"records":c.members.len()})
            })
            .collect();
        game.event(serde_json::json!({"event":"crowd_tick","tick":tick,
            "members":members,"micros":micros,"asked":asked,"culled":culled,"budget":budget,
            "fallen":fallen.len(),"crowds":counts}));
    }
}

fn tour(game: &mut Game, rig: &mut CameraRig, area: &AreaRes, tick: u64) {
    if tick == 1 {
        let list: Vec<_> = area
            .current
            .crowds
            .iter()
            .map(|c| {
                serde_json::json!({"object":c.object,"sub":c.sub,"members":c.members.len(),
                "groups":c.groups.len(),"refused":c.refused,"sprites":c.sprites.is_some(),
                "placed_micros":c.placed_micros,
                "first":c.members.first().map(|m| m.base)})
            })
            .collect();
        game.event(serde_json::json!({"event":"crowds","list":list}));
    }
    let Some(c) = area.current.crowds.first() else {
        return;
    };
    let at = c
        .groups
        .first()
        .map(|g| g.at)
        .or(c.members.first().map(|m| m.base));
    let Some(at) = at else { return };
    // [Tour aid] Sora is kept above a third of his HP, so a long stand in
    // the crowd does not end in a game over.
    let v = &mut game.sora.vitals;
    if v.hp * 3 < v.target.max_hp {
        v.hp = v.target.max_hp;
    }
    if tick >= TOUR_PLACE && !SORA_FREE.load(std::sync::atomic::Ordering::Relaxed) {
        let p = to_world(at);
        let near = *STAND_BY.lock().unwrap_or_else(|e| e.into_inner());
        if tick < TOUR_IN {
            game.sora.player.position = [p[0] + 1000., p[1] + 50., p[2]];
            game.sora.player.yaw = -std::f32::consts::FRAC_PI_2;
        } else if let Some(e) = near.filter(|_| sweep_aid()) {
            // Beside the enemy, facing it; left to land (a falling Sora has
            // no control, which dims Snag), and placed again only when the
            // enemy has moved away.
            let s = game.sora.player.position;
            let (dx, dz) = (s[0] - (e[0] + 60.), s[2] - e[2]);
            if dx * dx + dz * dz > 150. * 150. {
                game.sora.player.position = [e[0] + 60., p[1] + 50., e[2]];
            }
            game.sora.player.yaw = -std::f32::consts::FRAC_PI_2;
        } else {
            let turn = (tick - TOUR_IN) as f32 / 150. * std::f32::consts::TAU;
            game.sora.player.position = [p[0], p[1] + 50., p[2]];
            game.sora.player.yaw = turn;
        }
        rig.recenter_queued = true;
    }
}
