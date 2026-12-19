//! KH2's own skateboard in the field (issue #173). The boards are the area's spawns of the F_TT010 objects (objentry
//! 1451, 2074, 2240..2245); each offers Hop On (command 327) through its
//! REACTION shape. Taking it runs what the board's script does on trigger
//! 11 (capture motion 252, `skateboard_ride` 6:32, skateboard mode 1) and
//! from then on `player::skateboard::Rider` moves Sora: ride, ollie, air and
//! landing, with his motions taken from the board's capture slots.
//!
//! Stand-ins, each [I]: the riding range bit (+0x18c bit 14) and bit 1 are
//! taken as always on while riding (the motion-change window comes from
//! the captured motion's ranges, `window_bits`), the ollie's
//! take-off frame event as the tick after its motion starts, and Triangle
//! as Get Off (330, a row of the exe's riding command menu, which the room
//! does not draw). Rails (Grind, 523) are not offered: who sets the rider's
//! rail path (+0xddc) is not traced. The board model is not drawn.
use super::room_area::{AreaRes, RoomPart, RoomWorld, SceneRoot, from_world, to_world};
use super::room_spawn::spawn_model;
use super::room_state::{CameraRig, Game};
use super::{boss, enemy_gallery};
use bevy::prelude::*;
use player::reaction_command as rc;
use player::skateboard::{self as board, Event as BoardEvent, Frame, Rider};
use std::collections::HashMap;
use std::sync::Arc;
use visual::area_fog::FogMaterial;
use visual::controller;

/// `KH2RW_BOARD_TOUR=1` (unattended): Sora stands at the area's first board
/// at tick 30 and presses Triangle at 60 (Hop On); the stick pushes forward
/// from 90, Heelflip at 120, Jump at 240, Method Grab at 270, Triangle
/// (Get Off) at 420. [Tour setup.]
fn tour() -> bool {
    visual::env::is_set("KH2RW_BOARD_TOUR")
}

/// Reaction owner keys: board `k` of the area is `BOARD + k`.
pub const BOARD: u32 = 0xffff_0500;
/// The board script's trigger-11 cases (F_TT010*.bdx).
const HOP_ON: u16 = 327;
/// Sora's capture slot the Hop On case plays (`obj_motion_capture(.., 252)`).
const MOUNT_SLOT: i32 = 252;
/// Field logical pad bits (pad mode 1, `read_pad`): jump and reaction.
const JUMP_BIT: u64 = 0x100;
const REACTION_BIT: u64 = 0x400;

// The reaction search has first use of Triangle. A physical press also
// reaches the board later in this tick, unlike a scripted tour request.
fn get_off(pressed: u64, consumed: bool, mounting: bool, chosen: Option<u16>) -> bool {
    chosen == Some(GET_OFF) || (!mounting && !consumed && pressed & REACTION_BIT != 0)
}

fn release_board(game: &mut Game, object: u32) {
    let motion = game.sora.player.motion_id(&game.clips);
    if let Some(slot) = boss::capture_slot(motion)
        && boss::capture_clip(object, slot as i32) == Some(motion)
    {
        // Get Off plays motion 0 and cancels the queued return to riding.
        game.sora.player.play_motion(0, 0., &game.clips);
    }
}

/// What the boards share with the reaction search and the command menu
/// (`Boards`' methods below). It goes with the room's resources, so it
/// starts empty each time the room does.
#[derive(Default)]
struct Link {
    riding: bool,
    shapes: Vec<rc::Shape>,
    wanted: Option<usize>,
    /// The riding command menu's rows this tick (FUN_1404064d0), and a row
    /// the player chose.
    menu: Option<[u16; 3]>,
    chosen: Option<u16>,
    /// The player's rail (+0xddc: the kind-10 point whose zone he entered
    /// last, FUN_1403fe320 case 9), Grind (523) offered on the manager's
    /// record 1 this tick, and Grind taken.
    rail_id: Option<u16>,
    grind_offer: Option<u32>,
    grind_taken: bool,
}

/// Grind's command (FUN_1403b2850(mgr, 1, 523, board, 1, 100)).
pub const GRIND: u16 = 523;

/// The board's commands: Jump (the mode's Jump slot) and Get Off.
const JUMP: u16 = 454;
const GET_OFF: u16 = 330;
/// Pop-Jump (510): `edge_jump` with the move's direction and 200 high.
const POP_JUMP: u16 = 510;
const POP_JUMP_HEIGHT: f32 = 200.;
/// Every trick's score window but Heelflip's (509, 24).
const SCORE_WINDOW: f32 = 60.;
const HEELFLIP: u16 = 509;
const HEELFLIP_WINDOW: f32 = 24.;
/// Method Grab (513) and Air Walk (514) only work in the air.
const AIR_ONLY: [u16; 2] = [513, 514];

impl Boards {
    /// The riding menu's three commands while Sora rides (the command menu
    /// shows them in place of its rows).
    pub fn menu(&self) -> Option<[u16; 3]> {
        self.link.menu
    }

    /// A kind-10 zone named the player's rail.
    pub fn rail_zone(&mut self, id: u16) {
        self.link.rail_id = Some(id);
    }

    /// Grind on the manager's record 1 (owner: the board) while the rail is
    /// in reach.
    pub fn grind_offer(&self) -> Option<(u16, u32)> {
        self.link.grind_offer.map(|owner| (GRIND, owner))
    }

    /// Grind was taken: the board's script runs `skateboard_ride_edge`
    /// (6:39).
    pub fn grind_taken(&mut self) {
        self.link.grind_taken = true;
    }

    /// A row of the riding menu was chosen.
    pub fn choose(&mut self, command: u16) {
        self.link.chosen = Some(command);
    }

    /// Sora is on a board: the field's own movement leaves the pad alone.
    pub fn riding(&self) -> bool {
        self.link.riding
    }

    /// The rider's skateboard state (+0xe14: 1 riding, 2 in the air, 3 on
    /// an edge; 0 on foot), which FUN_1403b6a10 reads like a running limit.
    pub fn skate_state(&self) -> u32 {
        self.ride.as_ref().map_or(0, |r| r.rider.skate_state)
    }

    /// The boards' Hop On shapes for the reaction search.
    pub fn shapes(&self) -> Vec<rc::Shape> {
        self.link.shapes.clone()
    }

    /// The reaction search took board `owner`'s Hop On.
    pub fn hop_on(&mut self, owner: u32) {
        self.link.wanted = Some((owner - BOARD) as usize);
    }
}

/// A rail: a kind-10 point's walk path as the rider's route (+0x630,
/// FUN_1403b9de0 → FUN_14054e130), in the exe's space.
struct RouteRail<'a> {
    id: u16,
    route: &'a mut enemy::route::Route,
}

fn v4(p: [f32; 3]) -> [f32; 4] {
    [p[0], p[1], p[2], 1.]
}

fn v3(p: [f32; 4]) -> [f32; 3] {
    [p[0], p[1], p[2]]
}

impl board::Rail for RouteRail<'_> {
    fn id(&self) -> u64 {
        u64::from(self.id)
    }
    fn reset_to(&mut self, p: [f32; 3]) {
        self.route.reset_to(&v4(p));
    }
    fn position(&self) -> [f32; 3] {
        v3(self.route.position())
    }
    fn direction(&self) -> [f32; 3] {
        v3(self.route.direction())
    }
    fn first_point(&self) -> [f32; 3] {
        v3(self.route.first_point())
    }
    fn last_point(&self) -> [f32; 3] {
        v3(self.route.last_point())
    }
    fn set_forward(&mut self, forward: bool) {
        self.route.set_forward(forward);
    }
    fn follow_direction(
        &mut self,
        position: [f32; 3],
        facing: [f32; 3],
        ahead: f32,
        blend: f32,
    ) -> [f32; 3] {
        let mut f = v4(facing);
        f[3] = 0.;
        v3(self.route.follow_direction(&v4(position), &f, ahead, blend))
    }
}

/// The area's rails: each kind-10 point's first walk path. The header's
/// bytes 0..2 are the path's id and 4 its flags (bit 0 closed, bit 1 no
/// smoothing) [I: read from the route reader's fields].
fn rails(area: &AreaRes) -> HashMap<u16, enemy::route::Route> {
    let mut out = HashMap::new();
    for o in &area.current.state.objects {
        if o.point.kind != 10 {
            continue;
        }
        let Some(w) = o.point.walk_paths.first() else {
            continue;
        };
        let path = enemy::route::WalkPath {
            id: u16::from_le_bytes([w.header[0], w.header[1]]),
            flags: w.header[4],
            group: w.header[5],
            points: w.points.clone(),
        };
        let start = v4(path.points.first().copied().unwrap_or_default());
        let (route, _) = enemy::route::Route::from_path(
            &path,
            enemy::route::Build::default(),
            &start,
            &mut || 0,
        );
        out.insert(o.point.id, route);
    }
    out
}

struct Board {
    object: u32,
    /// Its objentry model name (F_TT010, F_TT010_SORA, ...).
    model: Vec<u8>,
    /// Its objentry part id (+0x4c), which scripts search it by (1:210).
    part: u16,
    /// Scene position (Y up) and yaw.
    position: Vec3,
    yaw: f32,
    shape: data::object_collision::Entry,
}

struct Ride {
    board: usize,
    rider: Rider,
    /// The ollie's motion started last tick (its take-off follows).
    takeoff_next: bool,
    /// A held trick (Method Grab, Handstand): its motion, points, period
    /// and the frames since its last award (the board script's hold thread).
    hold: Option<Hold>,
    /// The floor normal the last move ended on (engine frame, obj+0x758).
    normal: [f32; 3],
}

#[derive(Resource, Default)]
pub struct Boards {
    list: Vec<Board>,
    seen_loads: Option<u32>,
    ride: Option<Ride>,
    shapes: HashMap<u32, Option<data::object_collision::Entry>>,
    /// The area load whose boards are drawn.
    drawn: Option<u32>,
    models: HashMap<u32, Option<Arc<PosedModel>>>,
    rails: HashMap<u16, enemy::route::Route>,
    link: Link,
}

fn is_board(name: &[u8]) -> bool {
    name.starts_with(b"F_TT010")
}

/// The REACTION entry of the board's collision table (BAR type 23).
fn reaction(
    source: &data::probe_source::ProbeSource,
    model: &str,
) -> Option<data::object_collision::Entry> {
    let mut library = data::path_lookup::Library::open(source).ok()?;
    let archive = library.read(&format!("obj/{model}.mdlx")).ok()?;
    let table = data::bar::read_bar(&archive).ok()?;
    let e = table
        .entries
        .iter()
        .find(|e| e.entry_type == 23 && e.size > 0)?;
    let shapes = data::object_collision::read(
        archive.get(e.offset as usize..e.offset as usize + e.size as usize)?,
    )
    .ok()?;
    shapes
        .into_iter()
        .find(|s| s.kind == data::object_collision::REACTION && s.argument as u16 == HOP_ON)
}

/// The map for the rider, in the exe's space (Y down): the floor ray and
/// the body move every object's update runs (FUN_1403b9090).
struct Floor<'a> {
    world: &'a RoomWorld,
    /// The floor normal the last move ended on (engine frame, obj+0x758).
    normal: std::cell::Cell<[f32; 3]>,
}

impl board::Ground for Floor<'_> {
    fn floor(&self, x: f32, z: f32, y: f32) -> Option<f32> {
        player::World::floor(self.world, x, -z, -y + 60.).map(|f| -f)
    }

    fn settle(&self, from: [f32; 3], to: [f32; 3], airborne: bool) -> ([f32; 3], bool) {
        let RoomWorld::Map(map) = self.world else {
            return (to, true);
        };
        let (a, b) = (from_world(from), from_world(to));
        let (feet, no_floor, normal) = map.body_move(
            &crate::area::SORA_BODY,
            a.to_array(),
            (b - a).to_array(),
            airborne,
            self.normal.get(),
            None,
        );
        self.normal.set(normal);
        (to_world(feet), !no_floor)
    }
}

pub fn tick(
    mut boards: ResMut<Boards>,
    mut game: ResMut<Game>,
    area: Option<Res<AreaRes>>,
    gallery: Res<enemy_gallery::EnemyGallery>,
    rig: Res<CameraRig>,
) {
    let Some(area) = area else { return };
    let tick = game.tick;
    if boards.seen_loads != Some(area.loads) {
        boards.seen_loads = Some(area.loads);
        if let Some(ride) = boards.ride.take() {
            release_board(&mut game, boards.list[ride.board].object);
        }
        boards.list.clear();
        boards.rails = rails(&area);
        boards.link = Link::default();
        for s in &area.current.spawns {
            let Some(o) = area.source.object(s.entity.object) else {
                continue;
            };
            if !is_board(&o.model_name) {
                continue;
            }
            let model = String::from_utf8_lossy(&o.model_name)
                .trim_end_matches('\0')
                .to_string();
            let id = s.entity.object;
            let shape = *boards
                .shapes
                .entry(id)
                .or_insert_with(|| reaction(&gallery.source, &model));
            let Some(shape) = shape else { continue };
            let [x, y, z] = s.entity.position;
            boards.list.push(Board {
                object: id,
                model: o.model_name.to_vec(),
                part: o.character,
                position: Vec3::new(x, -y, -z),
                yaw: s.yaw,
                shape,
            });
        }
        if !boards.list.is_empty() {
            let ids: Vec<_> = boards.list.iter().map(|b| b.object).collect();
            game.event(serde_json::json!({"event":"skateboards","tick":tick,"objects":ids}));
        }
    }
    if tour() && boards.ride.is_none() && (30..=60).contains(&tick) {
        if let Some(b) = boards.list.first() {
            let at = b.position + Vec3::new(0., 0., 40.);
            game.sora.player.position = at.to_array();
            if tick == 30 || tick == 60 {
                let row = format!(
                    "{:?}",
                    game.reaction_commands
                        .as_ref()
                        .map(|r| r.rows.get(&HOP_ON).copied())
                );
                let offer = format!("{:?}", game.reaction.offer);
                game.event(
                    serde_json::json!({"event":"skateboard_tour_place","tick":tick,
                    "board":b.position.to_array(),"sora":at.to_array(),
                    "shape":[b.shape.group,b.shape.argument,b.shape.radius,b.shape.height,
                        b.shape.position_height],
                    "row":row,"offer":offer,
                    "shapes":boards.link.shapes.len()}),
                );
            }
        }
        if tick == 60 {
            game.input_queues.rc_queued = true;
        }
    }
    // The Hop On shapes while Sora is on foot.
    let offers: Vec<rc::Shape> = if boards.ride.is_some() || area.transition.is_some() {
        Vec::new()
    } else {
        boards
            .list
            .iter()
            .enumerate()
            .map(|(k, b)| {
                let e = b.shape;
                rc::Shape {
                    owner: BOARD + k as u32,
                    group: e.group,
                    command: rc::shape_command(5, e.argument as u16, 0, None),
                    centre: (b.position
                        + Vec3::Y * (f32::from(e.position_height) - f32::from(e.position[1])))
                    .to_array(),
                    radius: f32::from(e.radius),
                    height: f32::from(e.height),
                    owner_yaw: b.yaw,
                    attack: None,
                }
            })
            .collect()
    };
    boards.link.shapes = offers;
    // The boards are found by the scripts' part searches (1:210) through
    // stand-ins, and `obj_reaction_callback` (1:325) on one runs the board's
    // trigger 11 here: TT06_WORK_LETTER's start hands Hop On (327) to the
    // board, which puts the player on it.
    enemy::world::set_host_objects(
        boards
            .list
            .iter()
            .map(|b| (b.part, to_world(b.position.to_array()), b.yaw))
            .collect(),
    );
    for (part, value) in enemy::world::take_host_reactions() {
        let k = boards.list.iter().position(|b| b.part == part);
        game.event(
            serde_json::json!({"event":"board_reaction_call","tick":tick,
            "part":part,"value":value,"board":k}),
        );
        if value == i32::from(HOP_ON) && boards.ride.is_none() {
            boards.link.wanted = k.or(boards.link.wanted);
        }
    }
    // Trigger 11, Hop On: the capture, `skateboard_ride` (6:32) and
    // `obj_set_skateboard_mode(rider, 1)` (1:302).
    let wanted = boards.link.wanted.take();
    if let Some(k) = wanted
        && boards.ride.is_none()
        && let Some(b) = boards.list.get(k)
    {
        let p = &game.params;
        let record = board::Params {
            walk: p.walk_speed,
            run: p.run_speed,
            jump: p.jump_height,
            turn: p.turn_speed,
            fall_max: p.fall_max,
        };
        let mut rider = Rider::new(
            to_world(game.sora.player.position),
            game.sora.player.yaw,
            record,
        );
        let frame = riding_frame(false);
        let mut events = vec![BoardEvent::Motion {
            rider: MOUNT_SLOT,
            board: None,
            blend: 0.,
            queued: false,
            capture: true,
        }];
        events.extend(rider.mount(&frame));
        rider.set_skateboard_mode(1);
        let object = b.object;
        game.event(
            serde_json::json!({"event":"skateboard_mount","tick":tick,"board":k,"object":object}),
        );
        boards.ride = Some(Ride {
            board: k,
            rider,
            takeoff_next: false,
            hold: None,
            normal: [0., -1., 0.],
        });
        apply(&mut game, object, events, tick);
    }
    let Some(k) = boards.ride.as_ref().map(|r| r.board) else {
        boards.link.riding = false;
        boards.link.menu = None;
        return;
    };
    // The tour picks Heelflip (509) riding and Method Grab (513) in the air.
    if tour() && tick == 120 {
        boards.choose(HEELFLIP);
    }
    if tour() && tick == 270 {
        boards.choose(513);
    }
    let chosen = boards.link.chosen.take();
    boards.link.riding = true;
    let object = boards.list[k].object;
    // Triangle: Get Off (330): `obj_detach`, Sora's motion 0.
    if get_off(
        game.input_queues.pad.pressed,
        game.reaction.press.is_some(),
        wanted.is_some(),
        chosen,
    ) || tour() && tick == 420
    {
        game.event(serde_json::json!({"event":"skateboard_get_off","tick":tick}));
        release_board(&mut game, object);
        boards.ride = None;
        boards.link = Link::default();
        return;
    }
    let Boards {
        ride, rails, link, ..
    } = &mut *boards;
    let Some(ride) = ride.as_mut() else {
        return;
    };
    // The stick on the camera's ground plane, as the field's (game space).
    let [x, y, magnitude] = controller::analog(game.input_queues.pad_data.left);
    let stick = if tour() {
        Vec2::new(0., if tick >= 90 { 1. } else { 0. })
    } else {
        Vec2::new(x, -y).normalize_or_zero() * magnitude
    };
    let eye = from_world(rig.camera.eye);
    let look_at = from_world(rig.camera.look_at);
    let forward = (look_at - eye).xz().normalize_or(Vec2::NEG_Y);
    let right = Vec2::new(-forward.y, forward.x);
    let d = forward * stick.y + right * stick.x;
    let jump = game.input_queues.pad.pressed & JUMP_BIT != 0
        || chosen == Some(JUMP)
        || tour() && tick == 240;
    let input = board::Input {
        // Scene x/z to the exe's x/-z.
        stick: [d.x, -d.y],
        jump,
        jump_held: game.input_queues.pad.held & JUMP_BIT != 0,
    };
    let mut frame = riding_frame(ride.takeoff_next);
    frame.ranges = frame.ranges & !0x1c | window_bits(&game);
    frame.board_attached = true;
    ride.takeoff_next = false;
    // `KH2RW_BOARD_DELIVER=<tick>` [tour setup]: while Sora rides, from that
    // tick every 100 ticks (eight times) the rider stands 120 in front of the
    // next skater whose shape carries Deliver (450), facing it, and Triangle
    // is pressed for 10 ticks.
    if let Some(first) =
        visual::env::var("KH2RW_BOARD_DELIVER").and_then(|v| v.trim().parse::<u64>().ok())
    {
        let at: Vec<u64> = (0..8).map(|k| first + 100 * k).collect();
        if let Some(k) = at.iter().position(|&t| t == tick) {
            let skaters: Vec<_> = area
                .current
                .npcs
                .iter()
                .filter(|n| {
                    n.alive
                        && area.source.kinds[n.kind]
                            .reaction
                            .is_some_and(|e| e.argument == 450)
                })
                .collect();
            if let Some(n) = skaters.get(k % skaters.len().max(1)) {
                let stand = n.position + Vec3::new(n.yaw.sin(), 0., n.yaw.cos()) * 120.;
                let d = n.position - stand;
                ride.rider.position = to_world(stand.to_array());
                ride.rider.yaw = d.x.atan2(-d.z);
                game.event(
                    serde_json::json!({"event":"board_deliver_place","tick":tick,
                    "skater":n.position.to_array(),"stand":stand.to_array()}),
                );
            }
        }
        if at.iter().any(|&t| (t..t + 10).contains(&tick)) {
            game.input_queues.rc_queued = true;
        }
    }
    let floor = Floor {
        world: &game.world,
        normal: std::cell::Cell::new(ride.normal),
    };
    // The tour stands the rider beside the area's first rail at tick 100,
    // facing along it, as if he had ridden into its zone [tour setup].
    if tour()
        && tick == 100
        && let Some((&id, route)) = rails.iter().min_by_key(|(id, _)| **id)
    {
        let (p, q) = (route.first_point(), route.last_point());
        let (dx, dz) = (q[0] - p[0], q[2] - p[2]);
        let len = dx.hypot(dz).max(1.);
        // A quarter of the way along, 120 to the side.
        let at = [
            p[0] + dx * 0.25,
            p[1] + (q[1] - p[1]) * 0.25,
            p[2] + dz * 0.25,
        ];
        ride.rider.position = [at[0] - dz / len * 120., at[1], at[2] + dx / len * 120.];
        ride.rider.yaw = dx.atan2(dz);
        link.rail_id = Some(id);
    }
    // Grind taken: `skateboard_ride_edge` (6:39) on the player's rail.
    let rail_id = link.rail_id;
    let grind = std::mem::take(&mut link.grind_taken);
    let mut events = Vec::new();
    let mut rail = rail_id.and_then(|id| rails.get_mut(&id).map(|route| RouteRail { id, route }));
    if grind && let Some(r) = rail.as_mut() {
        events.extend(ride.rider.ride_edge(r, &frame));
    }
    events.extend(ride.rider.step(
        &input,
        &frame,
        &floor,
        rail.as_mut().map(|r| r as &mut dyn board::Rail),
    ));
    let offered = events.iter().any(|e| matches!(e, BoardEvent::OfferGrind));
    let ground = grind && rail.is_some();
    link.grind_offer = offered.then_some(BOARD + k as u32);
    ride.normal = floor.normal.get();
    if ground {
        game.event(serde_json::json!({"event":"skateboard_grind","tick":tick,"rail":rail_id}));
    }
    // The board script's hold thread: while the rider's captured motion
    // stays the trick's, `points` every `period` frames (window 60).
    if let Some((motion, points, period, timer)) = ride.hold.as_mut() {
        if ride.rider.motion == *motion {
            *timer += 1.;
            if *timer >= *period {
                *timer = 0.;
                ride.rider.add_points(*points, SCORE_WINDOW);
            }
        } else {
            ride.hold = None;
        }
    }
    // The board script's trigger-11 cases for the menu's tricks.
    if let Some(command) = chosen.filter(|c| ![JUMP, GET_OFF].contains(c)) {
        let (ev, hold) = trick(&mut ride.rider, command, &frame);
        events.extend(ev);
        if hold.is_some() {
            ride.hold = hold;
        }
        game.event(serde_json::json!({"event":"skateboard_trick","tick":tick,"command":command}));
    }
    let rows = events.iter().rev().find_map(|e| match e {
        BoardEvent::CommandMenu(rows) => Some(*rows),
        _ => None,
    });
    link.menu = rows;
    if events
        .iter()
        .any(|e| matches!(e, BoardEvent::Motion { rider, .. } if *rider == board::motion::OLLIE))
    {
        ride.takeoff_next = true;
    }
    let position = from_world(ride.rider.position);
    let v = from_world(ride.rider.velocity);
    game.sora.player.position = position.to_array();
    if v.xz().length() > 0.5 {
        game.sora.player.yaw = v.x.atan2(v.z);
    }
    apply(&mut game, object, events, tick);
    // [Rewrite] A capture asked for while the area's captures were still
    // loading (`boss::captures_loading`) was not played; the executable
    // plays the board's slot at once. Once it can, the rider's motion is
    // played (the mail job puts Sora on the board within a second of the
    // room's arrival).
    let shown = game.sora.player.motion_id(&game.clips);
    if !boss::is_capture_clip(shown)
        && !boss::captures_loading(&game)
        && let Some(clip) = boss::capture_clip(object, ride.rider.motion)
        && let g = &mut *game
        && g.sora.player.capture_motion(clip, 0., &g.clips)
    {
        game.event(serde_json::json!({"event":"skateboard_motion","tick":tick,
            "motion":ride.rider.motion,"played":true,"late":true}));
    }
}

/// What the room reports to the rider while it rides ([I] stand-ins, see
/// the module notes).
fn riding_frame(takeoff: bool) -> Frame {
    Frame {
        ranges: 1 << 14 | 0x1c | 0b110,
        board_attached: true,
        takeoff,
        ..Frame::default()
    }
}

/// The rider's motion-change window (+0x18c & 0x1c) from the capture he
/// plays: FUN_14040d810 sets bits 2, 3 and 4 for motion ranges 0, 1 and 2.
/// The ride routines (FUN_14053c4e0, FUN_14053bf30, FUN_14053c040) change
/// his motion only inside it, so a trick without those ranges plays out:
/// Deliver's 264 has none, and its range 26 (state 327, which Deliver's
/// record needs) starts only at frame 35, so one press delivers one letter.
/// [I] While the captures still load (`boss::captures_loading`) the shown
/// motion is not the board's, and the window is taken as open.
fn window_bits(game: &Game) -> u32 {
    let p = &game.sora.player;
    if !boss::is_capture_clip(p.motion_id(&game.clips)) {
        return 0x1c;
    }
    let frame = p.motion_frame(&game.clips);
    p.clip(&game.clips)
        .windows
        .iter()
        .filter(|w| w.2 <= 2 && (w.0..=w.1).contains(&frame))
        .fold(0, |bits, w| bits | 4 << w.2)
}

/// The rider's requests: motions from the board's capture slots, signals
/// (points 0x8c, combo over 0x97) to the log.
fn apply(game: &mut Game, object: u32, events: Vec<BoardEvent>, tick: u64) {
    for e in events {
        match e {
            BoardEvent::Motion {
                rider,
                blend,
                queued,
                ..
            } => {
                let clip = boss::capture_clip(object, rider);
                // `obj_motion_queue` (6:34 on the board, trap 1,13's
                // FUN_1403c8310): after the current motion, not over it (the
                // tricks' and Deliver's way back to 252).
                let played = match clip {
                    Some(clip) if queued => {
                        game.sora.player.queue_motion(clip, blend);
                        true
                    }
                    Some(clip) => game.sora.player.capture_motion(clip, blend, &game.clips),
                    None => false,
                };
                game.event(serde_json::json!({"event":"skateboard_motion","tick":tick,
                    "motion":rider,"played":played,"queued":queued}));
            }
            BoardEvent::Signal { code, arg } => {
                // FUN_1403aabe0: points (0x8c) and the combo's end (0x97) go
                // to every script, as the exe's broadcast does.
                game.world_signals.mission_signals.push((code as i32, arg));
                game.event(serde_json::json!({"event":"skateboard_signal","tick":tick,
                    "code":code,"arg":arg}));
            }
            BoardEvent::ModeChanged(m) => {
                game.event(serde_json::json!({"event":"skateboard_mode","tick":tick,
                    "mode":format!("{m:?}")}));
            }
            _ => {}
        }
    }
}

/// The board's model in its riding stand pose (board motion 0x97, the
/// counterpart of Sora's 0xfc), read once per model.
pub struct PosedModel {
    pub model: data::model_inspection::InspectionModel,
    pub pose: Vec<Vec3>,
}

/// The board's own motion slot the model is posed in.
const STAND_SLOT: usize = 0x97;

fn board_model(source: &data::probe_source::ProbeSource, model: &str) -> Option<PosedModel> {
    posed_model(source, model, model, STAND_SLOT)
}

/// An object's model posed in the first frame of its motion set's `slot`
/// (slot 0 when that one is empty).
pub fn posed_model(
    source: &data::probe_source::ProbeSource,
    model: &str,
    set_name: &str,
    slot: usize,
) -> Option<PosedModel> {
    let library = data::path_lookup::Library::open(source).ok()?;
    let found = library.find(&format!("obj/{model}.mdlx"))?;
    let mut models =
        data::model_inspection::read_model_at(source, found.index, found.ordinal, found.name_hash)
            .ok()?;
    if models.is_empty() {
        return None;
    }
    let mut model_data = models.remove(0);
    model_data.merge_parts_by_texture();
    let set_name = set_name.trim_end_matches(".mset");
    let set = library.find(&format!("obj/{set_name}.mset"))?;
    let motion =
        data::motion::read_slots_each(source, set.index, set.ordinal, set.name_hash, &[slot, 0])
            .ok()?
            .into_iter()
            .flatten()
            .next()?;
    let pose = crate::npcs::build_anim(&model_data, &Arc::new(motion), None)
        .ok()?
        .frames
        .into_iter()
        .next()?;
    Some(PosedModel {
        model: model_data,
        pose,
    })
}

/// A drawn board: its index in the area's list.
#[derive(Component)]
pub struct BoardPart(usize);

/// Draws the area's boards: at their spawn points, or under Sora's feet
/// while he rides one (`obj_attach`, the board carried by the rider).
#[allow(clippy::too_many_arguments)]
pub fn present(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut boards: ResMut<Boards>,
    game: Res<Game>,
    gallery: Res<enemy_gallery::EnemyGallery>,
    root: Option<Res<SceneRoot>>,
    mut parts: Query<(&BoardPart, &mut Transform)>,
) {
    let Some(root) = root else { return };
    if boards.drawn != boards.seen_loads {
        boards.drawn = boards.seen_loads;
        for k in 0..boards.list.len() {
            let object = boards.list[k].object;
            let name = String::from_utf8_lossy(&boards.list[k].model)
                .trim_end_matches('\0')
                .to_string();
            let Some(model) = boards
                .models
                .entry(object)
                .or_insert_with(|| board_model(&gallery.source, &name).map(Arc::new))
                .clone()
            else {
                continue;
            };
            let b = &boards.list[k];
            let holder = commands
                .spawn((
                    RoomPart,
                    BoardPart(k),
                    ChildOf(root.0),
                    Transform::from_translation(b.position)
                        .with_rotation(Quat::from_rotation_y(b.yaw)),
                    Visibility::default(),
                ))
                .id();
            for (_, entity) in spawn_model(
                &mut commands,
                &model.model,
                &model.pose,
                holder,
                &mut meshes,
                &mut materials,
                &mut images,
            ) {
                if let Some(entity) = entity {
                    commands.entity(entity).insert(RoomPart);
                }
            }
        }
    }
    let riding = boards.ride.as_ref().map(|r| r.board);
    for (part, mut transform) in &mut parts {
        let Some(b) = boards.list.get(part.0) else {
            continue;
        };
        *transform = if riding == Some(part.0) {
            Transform::from_translation(Vec3::from_array(game.sora.player.position))
                .with_rotation(Quat::from_rotation_y(game.sora.player.yaw))
        } else {
            Transform::from_translation(b.position).with_rotation(Quat::from_rotation_y(b.yaw))
        };
    }
}

/// The board script's case for a trick command (F_TT010*.bdx trigger 11):
/// its capture motion, the motion queued after it, and its points.
/// A held trick: its motion, points, period and frames since its award.
type Hold = (i32, i32, f32, f32);

/// Spin (512) and Air Walk (514): `obj_jump_direct` with the move's
/// direction and these heights.
const SPIN_HOP: f32 = 10.;
const AIR_WALK_HOP: f32 = 5.;

/// The board script's case for a trick command (F_TT010*.bdx trigger 11):
/// its capture motion, the motion queued after it, its points and, for a
/// held trick, the hold to run.
fn trick(rider: &mut Rider, command: u16, frame: &Frame) -> (Vec<BoardEvent>, Option<Hold>) {
    let Some(t) = board::TRICKS.iter().find(|t| t.command == command) else {
        return (Vec::new(), None);
    };
    if AIR_ONLY.contains(&command) && !rider.mode.air() {
        return (Vec::new(), None);
    }
    let mut events = Vec::new();
    let [x, _, z] = rider.moved;
    let w = x.hypot(z);
    // Spin scores by the motion it starts from (the grind, the handstand).
    let points = if command == 512 {
        board::spin_points(rider.motion)
    } else {
        t.points
    };
    if command == POP_JUMP {
        events.extend(rider.edge_jump([x, POP_JUMP_HEIGHT, z, w], board::motion::OLLIE));
    } else {
        if command == 512 {
            events.extend(rider.jump_direct([x, SPIN_HOP, z, w], frame));
        } else if command == 514 {
            events.extend(rider.jump_direct([x, AIR_WALK_HOP, z, w], frame));
        }
        if let Some(m) = t.motion {
            events.extend(rider.trick(m, t.blend));
        }
    }
    if let Some(then) = t.then {
        events.extend(rider.trick_push(then, 0.));
    }
    let window = if command == HEELFLIP {
        HEELFLIP_WINDOW
    } else {
        SCORE_WINDOW
    };
    if points > 0 {
        rider.add_points(points, window);
    }
    let hold = t
        .hold
        .zip(t.motion)
        .map(|((points, period), motion)| (motion, points, period, 0.));
    (events, hold)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_unused_press_after_mount_dismounts() {
        assert!(!get_off(REACTION_BIT, true, true, None));
        assert!(!get_off(REACTION_BIT, false, true, None));
        assert!(!get_off(REACTION_BIT, true, false, None));
        assert!(!get_off(0, false, false, Some(JUMP)));
        assert!(get_off(REACTION_BIT, false, false, None));
        assert!(get_off(0, false, false, Some(GET_OFF)));
    }
}
