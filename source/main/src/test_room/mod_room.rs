//! [rewrite design: the original has no mods] What code mods ask of the
//! room with host API 1.18: enemies frozen and turned on a party member,
//! solid boxes of a mod's own among the room's object meshes, exits shut,
//! the room's fog, tint and light table changed, people and chests hidden.
//! `mod_hooks::tick` gathers the asks each tick (`ModRoom::take`,
//! `ModRoom::end`); `apply` carries out what stands in the room, and the
//! field's own code asks `ModRoom` where it decides (an enemy's pause and
//! target, an exit's block, the scene tint). Nothing here reaches the save
//! or the story: all of it ends with the room or with the mod.

use std::collections::HashMap;

use bevy::prelude::*;
use code_mods::frame as f;
use visual::area_fog::{FogMaterial, FogParams};

use super::room_area::{AreaRes, RoomWorld};
use super::room_state::Game;

/// Owner keys of the mods' solid boxes among the room's object meshes (an
/// actor's key is its id, far below).
const SOLID_OWNER: u64 = 0x4d4f_4400_0000_0000;

/// Whether an object-mesh owner is a mod's box (the enemies' sweep of
/// actors that left keeps them).
pub fn solid_owner(owner: u64) -> bool {
    owner & 0xffff_ffff_0000_0000 == SOLID_OWNER
}

/// How often `EXIT_SHUT` is told for one destination, in ticks.
const SHUT_TOLD_EVERY: u64 = 60;

/// What the mods hold in the room, gathered over one tick of theirs.
#[derive(Clone, Default, PartialEq)]
pub struct Held {
    /// Enemy and the party member (1 + its slot) it is turned on.
    targets: Vec<(u32, u8)>,
    solids: Vec<(usize, f::Solid)>,
    exits_shut: Vec<(u8, u8)>,
    fog: Option<f::Fog>,
    tint: Option<[u8; 3]>,
    lights: Vec<(u8, [u8; 4])>,
    npcs_hidden: Vec<u16>,
    chests_hidden: Vec<u16>,
}

#[derive(Default)]
pub struct ModRoom {
    /// This tick's, while the mods run; `held` is the last whole tick's.
    next: Held,
    held: Held,
    /// Each mod's hold on an enemy: mod, enemy, ticks left.
    frozen: Vec<(usize, u32, u16)>,
    /// Each standing box's owner key, by (mod, key), and the boxes in the
    /// room's solve as last placed.
    owners: HashMap<(usize, u32), u64>,
    next_owner: u32,
    placed: Vec<(u64, f::Solid)>,
    /// The room's own fog and lights for the mods' reads, and what
    /// `apply` last showed (what tells a room's own change from a mod's).
    look: Option<f::RoomLook>,
    shown_fog: Option<FogParams>,
    shown_lights: Option<[[u8; 4]; 16]>,
    /// When `EXIT_SHUT` was last told for a destination.
    shut_told: Vec<((u8, u8), u64)>,
}

impl ModRoom {
    /// One mod's asks of this tick.
    pub fn take(&mut self, slot: usize, r: &mut f::Requests) {
        for (id, ticks) in r.enemy_freeze.drain(..) {
            self.frozen.retain(|h| (h.0, h.1) != (slot, id));
            if ticks > 0 {
                self.frozen.push((slot, id, ticks));
            }
        }
        let n = &mut self.next;
        for &(id, who) in &r.enemy_targets {
            // The first mod to turn an enemy keeps it.
            if !n.targets.iter().any(|t| t.0 == id) {
                n.targets.push((id, who));
            }
        }
        n.solids.extend(r.solids.iter().map(|s| (slot, *s)));
        for &to in &r.exits_shut {
            if !n.exits_shut.contains(&to) {
                n.exits_shut.push(to);
            }
        }
        if n.fog.is_none() {
            n.fog = r.fog;
        }
        if let Some(t) = r.tint {
            // Tints multiply, as the game's own lights do (0x80 = 1).
            let had = n.tint.unwrap_or([0x80; 3]);
            n.tint = Some(std::array::from_fn(|k| {
                ((u32::from(had[k]) * u32::from(t[k])) >> 7).min(255) as u8
            }));
        }
        for &(row, colour) in &r.lights {
            if !n.lights.iter().any(|l| l.0 == row) {
                n.lights.push((row, colour));
            }
        }
        for &i in &r.npcs_hidden {
            if !n.npcs_hidden.contains(&i) {
                n.npcs_hidden.push(i);
            }
        }
        for &i in &r.chests_hidden {
            if !n.chests_hidden.contains(&i) {
                n.chests_hidden.push(i);
            }
        }
    }

    /// The mods' tick is over. `running`: the field ran this tick (a
    /// freeze's clock stands under a menu).
    pub fn end(&mut self, running: bool) {
        self.held = std::mem::take(&mut self.next);
        if running {
            for h in &mut self.frozen {
                h.2 -= 1;
            }
            self.frozen.retain(|h| h.2 > 0);
        }
        let held = &self.held;
        self.owners
            .retain(|k, _| held.solids.iter().any(|(slot, s)| (*slot, s.key) == *k));
    }

    /// With no mod running, or as the room is left: every hold is let go.
    pub fn clear(&mut self) {
        self.next = Held::default();
        self.held = Held::default();
        self.frozen.clear();
        self.owners.clear();
    }

    /// A mod holds the enemy frozen.
    pub fn frozen(&self, id: u32) -> bool {
        self.frozen.iter().any(|h| h.1 == id)
    }

    /// The party member (its slot) a mod turned the enemy on.
    pub fn target(&self, id: u32) -> Option<usize> {
        self.held
            .targets
            .iter()
            .find(|t| t.0 == id)
            .map(|t| usize::from(t.1) - 1)
    }

    /// A mod keeps the exits to this place shut.
    pub fn exit_shut(&self, world: u8, area: u8) -> bool {
        self.held.exits_shut.contains(&(world, area))
    }

    /// Sora stands at an exit a mod keeps shut: whether to tell the mods
    /// now (once a second for one destination).
    pub fn shut_reached(&mut self, to: (u8, u8), tick: u64) -> bool {
        self.shut_told
            .retain(|t| tick.saturating_sub(t.1) < SHUT_TOLD_EVERY && t.1 <= tick);
        if self.shut_told.iter().any(|t| t.0 == to) {
            return false;
        }
        self.shut_told.push((to, tick));
        true
    }

    /// The mods' tint over the scene's (0x80 = 1).
    pub fn tint(&self) -> Option<[u8; 3]> {
        self.held.tint
    }

    pub fn npc_hidden(&self, index: usize) -> bool {
        self.held
            .npcs_hidden
            .iter()
            .any(|&i| usize::from(i) == index)
    }

    /// The room's own fog and light table (None until a room is drawn).
    pub fn look(&self) -> Option<f::RoomLook> {
        self.look
    }
}

/// The room's exits for the mods (`exit_state`): the type-1 points of its
/// setup, each with its first jump zone (else its first zone).
pub fn exits(game: &Game, area: &AreaRes) -> Vec<f::Exit> {
    let here = (area.current.world, area.current.area);
    let story = area.source.blocked_destinations();
    area.current
        .state
        .objects
        .iter()
        .filter(|o| o.point.kind == 1)
        .map(|o| {
            let a = o.point.exit_area();
            // FUN_1403ffb40's two fixed destinations.
            let (world, to) = match a {
                100 => (0x12, 1),
                101 => (2, 40),
                _ => (here.0, a),
            };
            let story_shut = story.contains(&(world, to))
                || data::made_story::door_shut(here.0, here.1, (world, to), &|flag| {
                    area.source.story_flag(flag)
                })
                .is_some();
            // Its zones are made as the point comes on; before that, what
            // its record would make.
            let made: Vec<::area::zone::Zone> = if o.zones.is_empty() {
                o.point
                    .activators
                    .iter()
                    .enumerate()
                    .filter(|(_, a)| a.option.wrapping_sub(3) > 1)
                    .filter_map(|(i, a)| ::area::zone::Zone::new(a, i))
                    .collect()
            } else {
                Vec::new()
            };
            let zones = if o.zones.is_empty() { &made } else { &o.zones };
            let zone = zones.iter().find(|z| z.option == 0).or(zones.first());
            let mut exit = f::Exit {
                point: u32::from(o.point.id),
                world,
                area: to,
                entrance: o.point.exit_entrance(),
                flags: (if o.flags & 3 == 2 {
                    f::exit_flag::OPEN
                } else {
                    0
                }) | (if story_shut {
                    f::exit_flag::STORY_SHUT
                } else {
                    0
                }) | (if game.mod_ui.room.exit_shut(world, to) {
                    f::exit_flag::MOD_SHUT
                } else {
                    0
                }),
                ..Default::default()
            };
            if let Some(z) = zone {
                exit.shape = match z.shape {
                    ::area::zone::Shape::Box => 0,
                    ::area::zone::Shape::Cylinder => 1,
                    ::area::zone::Shape::Infinity => 2,
                };
                // The zone is in the engine's frame (y down, z turned): its
                // turn about the up axis is the other way round in the
                // field's.
                exit.centre = [z.center[0], -z.center[1], -z.center[2]];
                exit.half = z.half;
                exit.yaw = -z.rot_y;
            }
            exit
        })
        .collect()
}

/// A box of half sizes `half` about its own origin as a collision mesh:
/// six faces that every body, attack and camera meets, facing out.
fn box_world(half: [f32; 3]) -> Option<collision::World> {
    use data::room_collision::{CollisionMesh, Node, Polygon, RoomCollision};
    let [x, y, z] = half;
    let corner = |i: usize| {
        [
            if i & 1 == 0 { -x } else { x },
            if i & 2 == 0 { -y } else { y },
            if i & 4 == 0 { -z } else { z },
        ]
    };
    // Each face: its outward normal's axis and sign, and its corners
    // counter-clockwise about that normal.
    const FACES: [(usize, f32, [i16; 4]); 6] = [
        (0, 1., [1, 3, 7, 5]),
        (0, -1., [0, 4, 6, 2]),
        (1, 1., [2, 6, 7, 3]),
        (1, -1., [0, 1, 5, 4]),
        (2, 1., [4, 5, 7, 6]),
        (2, -1., [0, 2, 3, 1]),
    ];
    let bounds = [
        (-x).floor() as i16,
        (-y).floor() as i16,
        (-z).floor() as i16,
        x.ceil() as i16,
        y.ceil() as i16,
        z.ceil() as i16,
    ];
    let c = RoomCollision {
        version: 1,
        depth: 1,
        kind: 0,
        table_spans: [[0; 2]; 8],
        nodes: vec![Node {
            children: [-1; 8],
            bounds,
            mesh_range: [0, 1],
        }],
        meshes: vec![CollisionMesh {
            bounds,
            polygon_range: [0, 6],
            visibility: 0,
            group: 0,
            padding: 0,
        }],
        polygons: FACES
            .iter()
            .enumerate()
            .map(|(i, f)| Polygon {
                ground: 0,
                floor_level: 0,
                vertices: f.2,
                plane: i as i16,
                bounding_box: -1,
                attribute: 0,
            })
            .collect(),
        vertex_bits: (0..8)
            .map(|i| {
                let v = corner(i);
                [
                    v[0].to_bits(),
                    v[1].to_bits(),
                    v[2].to_bits(),
                    1f32.to_bits(),
                ]
            })
            .collect(),
        plane_bits: FACES
            .iter()
            .map(|&(axis, sign, _)| {
                let mut p = [0f32; 4];
                p[axis] = sign;
                p[3] = -half[axis];
                p.map(f32::to_bits)
            })
            .collect(),
        bounding_boxes: Vec::new(),
        // Every body class, the attacks' and the camera's, and a foot's
        // placement; the plain surface.
        attributes: vec![0x3f0],
    };
    collision::World::new(&c, 1).ok()
}

/// The engine matrix (row vectors, y down) of a box at a scene place.
fn box_matrix(s: &f::Solid) -> [f32; 16] {
    let flip = Mat4::from_diagonal(Vec4::new(1., -1., -1., 1.));
    let root =
        Mat4::from_rotation_translation(Quat::from_rotation_y(s.yaw), Vec3::from_array(s.centre));
    (flip * root).to_cols_array()
}

/// After the mods' tick: their boxes join, move in and leave the room's
/// solve; the fog, the light table and the hidden people and chests
/// follow what they hold.
pub fn apply(
    mut game: ResMut<Game>,
    mut area: Option<ResMut<AreaRes>>,
    lights: Option<ResMut<visual::actor_light::AreaLight>>,
    mut materials: ResMut<Assets<FogMaterial>>,
) {
    let game = &mut *game;
    let tick = game.tick;
    let mut log = Vec::new();
    apply_room(
        game,
        area.as_deref_mut(),
        lights,
        &mut materials,
        tick,
        &mut log,
    );
    for line in log {
        game.event(line);
    }
}

fn apply_room(
    game: &mut Game,
    area: Option<&mut AreaRes>,
    lights: Option<ResMut<visual::actor_light::AreaLight>>,
    materials: &mut Assets<FogMaterial>,
    tick: u64,
    log: &mut Vec<serde_json::Value>,
) {
    let room = &mut game.mod_ui.room;
    // The boxes. (A room of the bare test arena has no object meshes.)
    if let RoomWorld::Map(map) = &game.world {
        let owners = &mut room.owners;
        let next_owner = &mut room.next_owner;
        let wanted: Vec<(u64, f::Solid)> = room
            .held
            .solids
            .iter()
            .map(|(slot, s)| {
                let owner = *owners.entry((*slot, s.key)).or_insert_with(|| {
                    *next_owner = next_owner.wrapping_add(1);
                    SOLID_OWNER | u64::from(*next_owner)
                });
                (owner, *s)
            })
            .collect();
        for (owner, _) in &room.placed {
            if !wanted.iter().any(|w| w.0 == *owner) {
                map.clear_colliders(*owner);
                log.push(serde_json::json!({"event":"mod_solid_clear","tick":tick}));
            }
        }
        for (owner, s) in &wanted {
            let had = room.placed.iter().find(|p| p.0 == *owner);
            // A new room's solve has none of them yet.
            if (had.is_none_or(|p| p.1.half != s.half) || map.collider_id(*owner).is_none())
                && let Some(mesh) = box_world(s.half)
            {
                map.add_colliders(*owner, true, vec![(0, mesh)]);
                map.set_lets_riders_off(*owner, true);
                log.push(serde_json::json!({"event":"mod_solid_box","tick":tick,
                    "centre":s.centre,"half":s.half,"yaw":s.yaw}));
            }
            // Placed every tick: what stands on it is carried by its move.
            let matrix = box_matrix(s);
            map.place_colliders(*owner, |_| Some(matrix));
        }
        room.placed = wanted;
    } else {
        room.placed.clear();
    }
    // The people and chests the mods hide.
    if let Some(area) = area {
        let held = &room.held;
        for (i, n) in area.current.npcs.iter_mut().enumerate() {
            n.hidden = held.npcs_hidden.iter().any(|&h| usize::from(h) == i);
        }
        for (i, c) in area.current.chests.iter_mut().enumerate() {
            c.hidden = held.chests_hidden.iter().any(|&h| usize::from(h) == i);
        }
    }
    // The light table: a change that is not this system's is the room's
    // own (a room was loaded), and the rows the mods hold go over it.
    let Some(mut lights) = lights else {
        room.look = None;
        room.shown_lights = None;
        room.shown_fog = None;
        return;
    };
    let mut look = room.look.unwrap_or_default();
    if room.shown_lights != Some(lights.lights) {
        look.lights = lights.lights;
    }
    let mut want = look.lights;
    for &(row, colour) in &room.held.lights {
        want[usize::from(row) & 15] = colour;
    }
    if lights.lights != want {
        lights.lights = want;
    }
    room.shown_lights = Some(want);
    // The fog, the same way.
    let now = visual::area_fog::current_params();
    if now != room.shown_fog || room.look.is_none() {
        look.fog = now.map(|p| f::Fog {
            colour: p.colour,
            near: p.near,
            far: p.far,
            min: p.min,
            max: p.max,
        });
    }
    let params = |g: f::Fog| FogParams {
        colour: g.colour,
        near: g.near,
        far: g.far,
        min: g.min,
        max: g.max,
    };
    let want = room
        .held
        .fog
        .filter(|_| look.fog.is_some())
        .or(look.fog)
        .map(params);
    if want != now {
        log.push(serde_json::json!({"event":"mod_room_fog","tick":tick,
            "colour":want.map(|w| w.colour),"near":want.map(|w| w.near),"far":want.map(|w| w.far),
            "own":room.held.fog.is_none()}));
        visual::area_fog::set_current(want);
        if let Some(colour) = visual::area_fog::tinted_colour(game.screen_state.scene_tint) {
            let ext = visual::area_fog::FogExt::from_params(want);
            // Only the surfaces the room fogs (the sky and its unfogged
            // layers keep theirs).
            let ids: Vec<_> = materials
                .iter()
                .filter(|(_, m)| m.extension.colour.w > 0.)
                .map(|(id, _)| id)
                .collect();
            for id in ids {
                if let Some(mut m) = materials.get_mut(id) {
                    m.extension.param = ext.param;
                    m.extension.colour = colour;
                }
            }
        }
    }
    room.shown_fog = visual::area_fog::current_params();
    room.look = Some(look);
}
