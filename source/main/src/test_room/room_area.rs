//! The loaded area: its world and floor queries, area jobs and transitions,
//! texture animation (TEXA) and UV scrolling, background models (BOB), the
//! glow and visibility of map parts.

use super::field_npcs::spawn_field_npcs;
use super::room_camera::camera_input;
use super::room_simulate::{FLOOR_MIN_NORMAL_Y, PARTY_STAND};
use super::room_sound::{room_ambient, room_rate, step_room_bank};
use super::room_spawn::{Parts, spawn_parts, spawn_room};
use super::room_state::{CameraCollision, CameraOnly, CameraRig, Game, Hud};
use super::{
    Stage, boss, chest, cleanup, enemy_prepare, game_save, outfit, party_room, piece, spot_sounds,
    struggle_orbs,
};
use crate::area;
use crate::area::{AreaSource, LoadedArea, MapWorld};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use data::sprite_sequence;
use player::follow_camera::FollowCamera;
use player::{Player, TriangleWorld, World, follow_camera, shadow};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;
use visual::area_fog::FogMaterial;
use visual::fade::Fade;
use visual::hud::{Sheet, SystemFont};
use visual::room::{CollisionTriangle, LoadedRoom};
use visual::{fade, hud};

/// The room collision the controller and the enemy read: the generated
/// arena's triangles, or a game map's COCT through the exe's routines.
// Only the Android build's layout crosses clippy's size line; one room
// world exists at a time, so boxing would buy nothing.
#[cfg_attr(target_os = "android", allow(clippy::large_enum_variant))]
pub enum RoomWorld {
    Triangles(TriangleWorld),
    Map(MapWorld),
}

impl RoomWorld {
    /// FUN_1403b9ac0 (`MapWorld::sweep_out`): Sora moved out of the walls
    /// for a limit's camera. None on the flat test floor, which has no walls.
    pub fn sweep_out(&self, at: player::Vec3, reach: f32, airborne: bool) -> Option<player::Vec3> {
        match self {
            RoomWorld::Triangles(_) => None,
            RoomWorld::Map(w) => w.sweep_out(at, reach, airborne),
        }
    }

    /// The collision triangles in scene coordinates (code mods' `world`
    /// group).
    pub fn mod_triangles(&self) -> Vec<[Vec3; 3]> {
        match self {
            RoomWorld::Triangles(w) => w.triangles().map(|t| t.map(Vec3::from_array)).collect(),
            RoomWorld::Map(w) => w.triangles(),
        }
    }

    /// An attack volume's segment against the map's attack polygons (scene
    /// coordinates in and out); the room's own triangles have none.
    pub fn attack_hit(&self, from: Vec3, to: Vec3) -> Option<::collision::AttackHit> {
        self.attack_hit_mesh(from, to).map(|(hit, _)| hit)
    }

    /// [`RoomWorld::attack_hit`] and the object mesh it crossed (0: the
    /// map; FUN_140171090 tries the objects' meshes first).
    pub fn attack_hit_mesh(&self, from: Vec3, to: Vec3) -> Option<(::collision::AttackHit, u32)> {
        match self {
            RoomWorld::Triangles(_) => None,
            RoomWorld::Map(w) => w.attack_line(from.to_array(), to.to_array(), 4),
        }
    }

    /// Where the segment first meets a polygon a foot is placed on (scene
    /// coordinates; FUN_1401712b0). The room's own triangles have none.
    pub fn foot_hit(&self, from: [f32; 3], to: [f32; 3]) -> Option<[f32; 3]> {
        match self {
            RoomWorld::Triangles(_) => None,
            RoomWorld::Map(w) => w.foot_hit(from, to),
        }
    }

    /// The first point where the map crosses the segment (scene
    /// coordinates; `bghit_check_line` for the scripts).
    pub fn line_hit(&self, from: [f32; 3], to: [f32; 3]) -> Option<[f32; 3]> {
        match self {
            RoomWorld::Triangles(w) => w.segment_hit(from, to),
            RoomWorld::Map(w) => w.line_hit(from, to),
        }
    }
}

impl World for RoomWorld {
    fn floor(&self, x: f32, z: f32, top: f32) -> Option<f32> {
        match self {
            RoomWorld::Triangles(w) => w.floor(x, z, top),
            RoomWorld::Map(w) => w.floor(x, z, top),
        }
    }
    fn resolve_walls(&self, position: [f32; 2], radius: f32, low: f32, high: f32) -> [f32; 2] {
        match self {
            RoomWorld::Triangles(w) => w.resolve_walls(position, radius, low, high),
            RoomWorld::Map(w) => w.resolve_walls(position, radius, low, high),
        }
    }
    fn ledges(&self) -> Option<&dyn player::ledge_hang::Ledges> {
        match self {
            RoomWorld::Triangles(_) => None,
            RoomWorld::Map(w) => w.ledges(),
        }
    }
    fn collide(
        &self,
        start: player::Vec3,
        displacement: player::Vec3,
        airborne: bool,
        body: &player::Body,
    ) -> player::Collided {
        match self {
            RoomWorld::Triangles(w) => w.collide(start, displacement, airborne, body),
            RoomWorld::Map(w) => w.collide(start, displacement, airborne, body),
        }
    }
    fn collide_riding(
        &self,
        start: player::Vec3,
        displacement: player::Vec3,
        carry: player::Vec3,
        airborne: bool,
        refuse_edges: bool,
        body: &player::Body,
    ) -> player::Collided {
        let (s, d, c, a, e) = (start, displacement, carry, airborne, refuse_edges);
        match self {
            RoomWorld::Triangles(w) => w.collide_riding(s, d, c, a, e, body),
            RoomWorld::Map(w) => w.collide_riding(s, d, c, a, e, body),
        }
    }
    fn last_floor_on_object(&self) -> bool {
        match self {
            RoomWorld::Triangles(_) => false,
            RoomWorld::Map(w) => w.last_floor_on_object(),
        }
    }
    fn last_edge_refused(&self) -> bool {
        match self {
            RoomWorld::Triangles(_) => false,
            RoomWorld::Map(w) => w.last_edge_refused(),
        }
    }
}

/// Window art, font, text colour and the Talk label for field talks.
pub struct AreaTalk {
    pub sheet: Sheet,
    pub font: SystemFont,
    pub colour: u32,
    pub palette: visual::dialogue::Palette,
    pub label: Vec<u8>,
}

/// The current area and the files to load the next one.
#[derive(Resource)]
pub struct AreaRes {
    pub source: AreaSource,
    pub current: LoadedArea,
    /// The area before this one (unattended runs avoid going back).
    pub previous: Option<u8>,
    /// The room before this one, world and area (a made scene that plays
    /// only when the player comes from a room, `made_scenes`).
    pub came_from: Option<(u8, u8)>,
    /// A jump requested by an exit: world, area, entrance.
    pub pending: Option<(u8, u8, u8)>,
    /// The area-change presentation in progress.
    pub transition: Option<Transition>,
    /// Unattended runs walk toward an exit (false = stand still).
    pub explore: bool,
    /// NPC slots that already have meshes.
    pub rendered: usize,
    /// Areas made current so far, a reload in place included.
    pub loads: u32,
    /// The live background group mask (ARD scripts plus zone switches).
    pub bg_mask: u64,
    /// Music to switch at the next tick (taken by `area_music`).
    pub music: Option<area::MusicChange>,
    /// The place name shown on entering an area (`place_banner`).
    pub banner: Option<PlaceBanner>,
    /// The exit's destination name while facing a guide zone.
    pub guide: Option<Vec<u8>>,
    /// Ticks left of a story-block disable reason.
    pub guide_hold: u32,
    /// Areas (world, area) Sora has stood in (their names show instead
    /// of "???").
    pub visited: std::collections::HashSet<(u8, u8)>,
    /// The townsperson the talk resource currently points at.
    pub talk_npc: Option<usize>,
    pub was_talking: bool,
    /// Group points (object indexes) whose zone Sora stood in this tick,
    /// for `area_enemies` to spawn (FUN_1403fe6f0), and the streaming
    /// points (type 9, FUN_1404000a0) likewise.
    pub groups: Vec<usize>,
}

/// The place name on entering an area (FUN_140168080, exit-01 §4.7).
pub enum PlaceBanner {
    /// `dk::BILLBOARD_PLACE` (task priority 20000): the area's own name
    /// picture, the `telo` image and sequence (BAR types 24 / 25) of
    /// `map/<lang>/<area>.bar`, playing one group at the frame's origin
    /// until it ends (FUN_14016a900, FUN_14016b3c0).
    Image {
        sheet: Arc<Sheet>,
        player: data::sprite_sequence::Player,
    },
    /// `dk::BILLBOARD_PLACE_M`: the name as text for 120 frames, for an
    /// area with no picture.
    Text(Vec<u8>, u32),
}

/// FUN_140168080 for (world, area): the picture when the area's localized
/// bar has one, else the place.bin name. The picture plays group 1 in
/// Hollow Bastion once story flag 0x108b is set (FUN_1402ecbd0), group 0
/// otherwise; the exe also asks for game mode 1 or 2 (DAT_140716750),
/// taken here as met [I].
pub fn place_banner(source: &AreaSource, world: u8, area: u8) -> Option<PlaceBanner> {
    // (A made world's rooms too: its file code of this run names them.)
    let picture = data::worlds::code(world)
        .map(|code| format!("map/us/{code}{area:02}.bar"))
        .and_then(|name| {
            let (found, probe) = source.find(&name)?;
            hud::load(probe, found.index, found.ordinal, found.name_hash, b"telo")
                .inspect_err(|e| eprintln!("{name} place name: {e}"))
                .ok()
        })
        .filter(|sheet| !sheet.sequence.groups.is_empty());
    if let Some(sheet) = picture {
        let wanted = usize::from(world == 4 && source.progress().test(0x108b));
        let group = if wanted < sheet.sequence.groups.len() {
            wanted
        } else {
            0
        };
        let player = data::sprite_sequence::Player::new(&sheet.sequence, group);
        return Some(PlaceBanner::Image {
            sheet: Arc::new(sheet),
            player,
        });
    }
    source
        .place_name(world, area)
        .map(|t| PlaceBanner::Text(t.clone(), 120))
}

/// Same-world area change (FUN_140156520 mode 0 / FUN_1401561b0): the
/// 'mapj' iris closes (group 1, 71 frames), a 2-frame fade to black
/// (FUN_140156ce0(fade, 1)), the next area loads, then a fade in
/// (128, 128, 64, 0) while the iris opens (group 0) [exit-01 §4].
pub struct Transition {
    pub stage: Stage,
    pub iris: Option<sprite_sequence::Player>,
    pub fade: Fade,
    pub target: (u8, u8, u8),
    /// The next area, decoded on a worker thread while the iris closes
    /// (the screen holds black until it is done).
    pub job: Option<std::thread::JoinHandle<AreaJob>>,
    /// A jump's arrival mode (FUN_140152990 stores it in DAT_140abad88 and
    /// FUN_1401561b0 plays it): 1 fades in from black and 2 from white over
    /// 15; None (mode 0, a door's) opens the iris (FUN_14015f560).
    pub arrival: Option<u8>,
}

impl Transition {
    /// Whether the old room stands still under the leave: every jump mode
    /// captures the frame it starts on (FUN_140156520 -> FUN_140156720 ->
    /// FUN_140153430) and FUN_1401567a0 draws that still picture while
    /// DAT_140abade0 is 1, with the pad off (FUN_140152990 ->
    /// FUN_14039b640). The arrival (FUN_140152cd0) turns the pad back on
    /// first (FUN_1401504d0 -> FUN_14039b6d0) and only then starts the
    /// opening (FUN_1401561b0), so Sora moves while the iris opens.
    pub fn holds_field(&self) -> bool {
        self.stage != Stage::Opening
    }
}

/// Whether an area change holds the field still now (`Transition::holds_field`).
pub fn field_held(area: Option<&AreaRes>) -> bool {
    area.and_then(|a| a.transition.as_ref())
        .is_some_and(Transition::holds_field)
}

/// Run condition: the field is held by an area change (`field_held`), so
/// `camp_menu::field_running` skips the field and `area_tick` runs alone.
/// (Another player's room never holds: it is not stepped apart.)
pub fn area_held(area: Option<Res<AreaRes>>, game: Res<Game>) -> bool {
    !game.versus && field_held(area.as_deref())
}

/// The decoded area, the fork that decoded it and the job's timing marks;
/// None when the worker could not open the indexes (the area then loads
/// in place, as when no worker starts).
pub type AreaJob = Result<Option<(LoadedRoom, LoadedArea, AreaSource, JobTimes)>, String>;

/// A door's timing marks, for `area_load`'s fields: where the time between
/// asking for an area and playing in it goes (`area_transition`).
pub struct JobTimes {
    /// When the area was asked for (before the fork).
    pub asked: Instant,
    /// The fork's opening of the indexes, on the worker (ms).
    pub fork_ms: f64,
    /// From the ask to the worker's first line (ms): the fork's copy of
    /// the state and the thread's start.
    pub start_ms: f64,
    /// The worker's load (ms).
    pub worker_ms: f64,
    /// When the worker finished.
    pub done: Instant,
    /// What the read-ahead had for the map (`read_ahead::last_take`).
    pub read_ahead: &'static str,
}

fn ms(d: std::time::Duration) -> f64 {
    d.as_secs_f64() * 1e3
}

/// Starts decoding an area on a worker thread with a fork of the source.
pub fn start_area_job(
    source: &AreaSource,
    place: (u8, u8, u8),
) -> Option<std::thread::JoinHandle<AreaJob>> {
    start_area_job_with(source, place, [-1; 3])
}

/// `start_area_job` with a jump by program id's overrides (FUN_14039fbc0).
pub fn start_area_job_with(
    source: &AreaSource,
    (world, area, entrance): (u8, u8, u8),
    programs: [i16; 3],
) -> Option<std::thread::JoinHandle<AreaJob>> {
    let asked = Instant::now();
    // The state is copied here; the indexes open on the worker.
    let fork = source.fork();
    std::thread::Builder::new()
        .name("area load".into())
        .spawn(move || {
            let opening = Instant::now();
            let mut fork = match fork.open() {
                Ok(fork) => fork,
                Err(e) => {
                    eprintln!(
                        "Area {world}/{area}: background load unavailable ({e}); loading in place."
                    );
                    return Ok(None);
                }
            };
            let fork_ms = ms(opening.elapsed());
            let started = Instant::now();
            let (room, loaded) = fork
                .load(world, area, entrance, programs)
                .map_err(|e| e.to_string())?;
            let read_ahead = crate::area::read_ahead::last_take();
            // Its enemies are read with it (`enemy_prepare`).
            enemy_prepare::area_loaded((loaded.world, loaded.area), &loaded.state);
            let times = JobTimes {
                asked,
                fork_ms,
                start_ms: ms(opening - asked),
                worker_ms: ms(started.elapsed()),
                done: Instant::now(),
                read_ahead,
            };
            Ok(Some((room, loaded, fork, times)))
        })
        .ok()
}

/// The ambient beds of the areas `area`'s exits lead to (and its own), to
/// decode before Sora walks in (`Banks::warm_fresh`).
pub fn neighbour_ambients(
    info: &Option<(u8, visual::footsteps::WorldInfo)>,
    area: &LoadedArea,
) -> Vec<u32> {
    let mut ids: Vec<u32> = Vec::new();
    let exits = area
        .state
        .objects
        .iter()
        .filter(|o| o.point.kind == 1)
        .map(|o| o.point.exit_area());
    for a in std::iter::once(area.area).chain(exits) {
        if let Some(id) = room_ambient(info, area.world, a)
            && !ids.contains(&id)
        {
            ids.push(id);
        }
    }
    // A town's areas share a few beds; more than these are left to the door.
    ids.truncate(4);
    ids
}

/// The scene root every room part hangs under.
#[derive(Resource)]
pub struct SceneRoot(pub Entity);

#[derive(Component)]
pub struct RoomPart;

/// The generated test arena's floor and walls (hidden while an arena is in
/// the Mirage Arena).
#[derive(Component)]
pub struct ArenaFloor;

/// A scrolling chunk's UV animation (UVSC record, draw-01 §7).
#[derive(Component)]
pub struct UvScroll {
    pub(super) material: Handle<FogMaterial>,
    pub(super) speed: [f32; 2],
    pub(super) ratio: [f32; 2],
    pub(super) scale: [f32; 2],
    /// The work's counts (+0x38, +0x3c) and the tick they were last
    /// advanced to, once the room's field ticks have reached it.
    pub(super) counts: Option<([i64; 2], u64)>,
}

/// TEXA workers of the current area (draw-02 section 1): frame scripts
/// that swap sprites into an environment's texture.
#[derive(Resource)]
pub struct TexaWorkers {
    pub(super) list: Vec<TexaWorker>,
    pub(super) last_tick: u64,
}

pub struct TexaWorker {
    pub image: Handle<Image>,
    pub texa: visual::room::Texa,
    /// Crop origin of the environment's cropped copy.
    pub origin: [u32; 2],
    pub player: visual::room::TexaPlayer,
    pub shown: Option<usize>,
}

pub fn texa_tick(
    game: Res<Game>,
    workers: Option<ResMut<TexaWorkers>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(mut workers) = workers else { return };
    texa_advance(&mut workers, game.tick, &mut images);
}

/// Runs every TEXA worker up to `tick` (at most four 60 Hz ticks per call)
/// and uploads the sprites that changed.
pub fn texa_advance(workers: &mut TexaWorkers, tick: u64, images: &mut Assets<Image>) {
    let ticks = if workers.last_tick == u64::MAX {
        1
    } else {
        tick.saturating_sub(workers.last_tick).min(4)
    };
    workers.last_tick = tick;
    for w in &mut workers.list {
        let mut sprite = None;
        for _ in 0..ticks {
            sprite = w.player.tick(&w.texa);
        }
        if ticks == 0 || sprite.is_none() || sprite == w.shown {
            continue;
        }
        if let Some(mut image) = images.get_mut(&w.image) {
            let (width, height) = (image.width(), image.height());
            if let Some(data) = image.data.as_mut() {
                visual::room::texa_upload(
                    &w.texa,
                    sprite.unwrap_or(0),
                    w.origin,
                    width,
                    height,
                    data,
                );
            }
            w.shown = sprite;
        }
    }
}

/// UV scroll of the map's chunks: counts accumulate per tick as
/// `(int)(speed × the map's UV speed)` (FUN_1401c0e50; the speed is 1 until
/// `bg_set_uvscroll_speed` sets it), the offset is
/// `((ratio * acc) >> 16 & 0xfff) / 4096`.
pub fn uv_scroll_tick(
    game: Res<Game>,
    mut scrolls: Query<&mut UvScroll>,
    mut materials: ResMut<Assets<FogMaterial>>,
) {
    let speed = match &game.world {
        RoomWorld::Map(w) => w.uv_speed,
        RoomWorld::Triangles(_) => 1.,
    };
    for mut s in &mut scrolls {
        let step = |k: usize| (speed * s.speed[k]) as i32 as i64;
        let tick = game.tick;
        // At speed 1 the counts start where `tick × (int)speed` puts them.
        let (mut counts, last) = s.counts.unwrap_or_else(|| {
            (
                [0, 1].map(|k| tick as i64 * (s.speed[k] as i32 as i64)),
                tick,
            )
        });
        for _ in last..tick {
            counts = [counts[0] + step(0), counts[1] + step(1)];
        }
        s.counts = Some((counts, tick.max(last)));
        let (u, v) = (
            uv_offset(counts[0], s.ratio[0]),
            uv_offset(counts[1], s.ratio[1]),
        );
        set_uv(&s, u, v, &mut materials);
    }
}

/// FUN_1401c0cf0: a count's UV offset.
fn uv_offset(acc: i64, ratio: f32) -> f32 {
    ((((ratio * acc as f32) as i64) >> 16) & 0xfff) as f32 / 4096.
}

fn set_uv(s: &UvScroll, u: f32, v: f32, materials: &mut Assets<FogMaterial>) {
    let transform =
        bevy::math::Affine2::from_translation(Vec2::new(u * s.scale[0], v * s.scale[1]));
    // Only a changed offset touches the material (a write re-prepares it).
    if materials
        .get(&s.material)
        .is_some_and(|m| m.base.uv_transform != transform)
        && let Some(mut m) = materials.get_mut(&s.material)
    {
        m.base.uv_transform = transform;
    }
}

/// Sets every scrolling chunk's UV offset for `tick`.
pub fn uv_scroll_apply<'a>(
    tick: i64,
    scrolls: impl Iterator<Item = &'a UvScroll>,
    materials: &mut Assets<FogMaterial>,
) {
    for s in scrolls {
        let off = |speed: f32, ratio: f32| uv_offset(tick * (speed as i32 as i64), ratio);
        let (u, v) = (off(s.speed[0], s.ratio[0]), off(s.speed[1], s.ratio[1]));
        set_uv(s, u, v, materials);
    }
}

/// A map chunk's background group bit (`NO_GROUP` = always drawn).
#[derive(Component)]
pub struct BgChunk(pub u8);

/// Scene (Y up) to game world (Y down) and back; the map is converted with
/// (x, -y, -z).
pub fn to_world(p: [f32; 3]) -> [f32; 3] {
    [p[0], -p[1], -p[2]]
}

pub fn from_world(p: [f32; 3]) -> Vec3 {
    Vec3::new(p[0], -p[1], -p[2])
}

pub struct RoomFloor<'a>(pub(super) &'a RoomWorld);

impl shadow::Env for RoomFloor<'_> {
    fn floor(&self, x: f32, z: f32, top: f32) -> Option<f32> {
        self.0.floor(x, z, top)
    }
}

/// Walkable collision levels (8-unit height bins) by XZ area, largest first,
/// each with the centroid of its largest triangle.
pub fn floor_levels(triangles: &[CollisionTriangle]) -> Vec<(f32, [f32; 3])> {
    let mut bins: HashMap<i32, (f32, f32, [f32; 3])> = HashMap::new();
    for [a, b, c] in triangles
        .iter()
        .filter(|t| t.surface_flags & PARTY_STAND != 0)
        .map(|t| &t.corners)
    {
        let normal = (*b - *a).cross(*c - *a);
        if normal.length() <= 1e-6 || normal.normalize().y.abs() < FLOOR_MIN_NORMAL_Y {
            continue;
        }
        let area = 0.5 * normal.y.abs();
        let centroid = (*a + *b + *c) / 3.;
        let bin = bins
            .entry((centroid.y / 8.).round() as i32)
            .or_insert((0., 0., [0.; 3]));
        bin.0 += area;
        if area > bin.1 {
            bin.1 = area;
            bin.2 = (centroid + Vec3::Y).to_array();
        }
    }
    let mut levels: Vec<_> = bins.into_values().map(|(a, _, p)| (a, p)).collect();
    levels.sort_by(|x, y| y.0.total_cmp(&x.0));
    levels
}

// Bevy systems take each resource as a parameter.
#[allow(clippy::too_many_arguments)]
/// The room's glow, read at each map load in the exe (FUN_140157bb0 →
/// FUN_140169180 → FUN_1403a5a80).
pub fn area_glow(area: Option<Res<AreaRes>>, mut cameras: Query<&mut visual::glow::Glow>) {
    let Some(area) = area else {
        return;
    };
    let on = area.source.glow(area.current.world, area.current.area);
    for mut glow in &mut cameras {
        if glow.on != on {
            glow.on = on;
        }
    }
}

/// Advances the area-change presentation one tick (FUN_14015f690 /
/// FUN_14015f5f0 with the fade task FUN_140156f10).
pub fn area_tick(
    area: Option<ResMut<AreaRes>>,
    hud: Option<ResMut<Hud>>,
    game: Option<Res<Game>>,
    mut body_wait: Local<u32>,
) {
    let Some(mut area) = area else { return };
    // The place's own body for the player (a door into a world whose
    // player is another: Roxas's Twilight Town to a made world and back)
    // is built on a worker after the area is in. The exe's load is over
    // before the screen opens, so the opening waits for the body (three
    // seconds at most: a body that fails keeps the one on screen).
    let body_pending = game
        .as_ref()
        .and_then(|g| g.drive.as_ref())
        .is_some_and(|d| d.outfit_pending);
    // The place name: the picture until its group ends, the text 120
    // frames (BILLBOARD_PLACE_M).
    if area.transition.is_none() {
        let over = match area.banner.as_mut() {
            Some(PlaceBanner::Image { sheet, player }) => {
                player.update(&sheet.sequence, 1.);
                player.finished()
            }
            Some(PlaceBanner::Text(_, left)) => {
                *left = left.saturating_sub(1);
                *left == 0
            }
            None => false,
        };
        if over {
            area.banner = None;
        }
    }
    let AreaRes {
        transition,
        pending,
        ..
    } = &mut *area;
    let Some(t) = transition.as_mut() else { return };
    let seq = hud
        .as_ref()
        .and_then(|h| h.iris.as_ref())
        .map(|s| &s.sequence);
    match t.stage {
        Stage::Closing => match seq {
            Some(seq) => {
                let p = t
                    .iris
                    .get_or_insert_with(|| sprite_sequence::Player::new(seq, 1));
                p.update(seq, 1.0);
                if p.finished() {
                    t.fade.fade_out(1, false);
                    t.stage = Stage::Black;
                }
            }
            None => {
                t.fade.fade_out(1, false);
                t.stage = Stage::Black;
            }
        },
        Stage::Black => {
            t.fade.update(1.0);
            // (No fade at all: a jump of mode 3 loads under the still
            // picture, FUN_140156520 -> LAB_140156450.)
            if matches!(t.fade.state, fade::State::Held | fade::State::Idle) {
                t.stage = Stage::Loading;
                *pending = Some(t.target);
            }
        }
        Stage::Loading => *body_wait = 0,
        Stage::Opening if body_pending && *body_wait < 180 => *body_wait += 1,
        Stage::Opening => {
            t.fade.update(1.0);
            let iris_done = match (seq, t.iris.as_mut()) {
                (Some(seq), Some(p)) => {
                    p.update(seq, 1.0);
                    p.finished()
                }
                _ => true,
            };
            if iris_done && t.fade.state == fade::State::Idle {
                *transition = None;
            }
        }
    }
    if let Some(mut h) = hud {
        h.updated = true;
    }
}

/// While an area change loads and fades in, a slow frame advances the
/// simulation by at most two ticks instead of catching up in one jump
/// (the iris and fade would skip frames otherwise).
pub fn transition_time(area: Option<Res<AreaRes>>, mut time: ResMut<Time<Virtual>>) {
    let loading = area.is_some_and(|a| {
        a.transition
            .as_ref()
            .is_some_and(|t| matches!(t.stage, Stage::Loading | Stage::Opening))
    });
    let max = if loading {
        std::time::Duration::from_secs_f64(2. / 60.)
    } else {
        std::time::Duration::from_millis(250)
    };
    if time.max_delta() != max {
        time.set_max_delta(max);
    }
}

/// `area_transition`'s system parameters.
#[derive(SystemParam)]
pub struct AreaTransitionParams<'w, 's> {
    camp: Option<Res<'w, super::camp_menu::CampRes>>,
    commands: Commands<'w, 's>,
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<FogMaterial>>,
    images: ResMut<'w, Assets<Image>>,
    game: ResMut<'w, Game>,
    rig: ResMut<'w, CameraRig>,
    area: Option<ResMut<'w, AreaRes>>,
    root: Option<Res<'w, SceneRoot>>,
    parts: Query<'w, 's, Entity, With<RoomPart>>,
    hud: Option<Res<'w, Hud>>,
    trim: ResMut<'w, visual::low_cost::WorkingSetTrim>,
}

/// Loads the area an exit asked for and swaps the room, the collision, the
/// camera collision and Sora's placement (FUN_140152a90 → FUN_140152be0 →
/// FUN_140152680; the iris presentation is not drawn yet).
pub fn area_transition(params: AreaTransitionParams) {
    let AreaTransitionParams {
        camp,
        mut commands,
        mut meshes,
        mut materials,
        mut images,
        mut game,
        mut rig,
        area,
        root,
        parts,
        hud,
        mut trim,
    } = params;
    let (Some(mut area), Some(root)) = (area, root) else {
        return;
    };
    let Some((world, number, entrance)) = area.pending else {
        return;
    };
    // At black the fixed field schedule is suspended. Dispatch the door
    // here, exactly once, before attempting any local room replacement.
    if let Some(place) = game.world_signals.door_out.take() {
        area.pending = None;
        if let Some(c) = camp {
            game_save::jump_to_field(&mut game, &c, Some(&area), place);
        } else {
            area.transition = None;
            game.event(serde_json::json!({"event":"area_error","error":"door has no camp"}));
        }
        return;
    }
    // The screen stays black until the worker has decoded the area.
    let job = match area.transition.as_mut().map(|t| t.job.take()) {
        Some(Some(job)) if !job.is_finished() => {
            area.transition.as_mut().expect("transition").job = Some(job);
            // Held black: the loading heart's timer runs (loading_screen.rs).
            crate::loading_screen::hold(true);
            return;
        }
        Some(job) => job,
        None => None,
    };
    crate::loading_screen::hold(false);
    area.pending = None;
    let started = Instant::now();
    let mut times = None;
    let mut read_ahead = "none";
    let loaded = match job.map(|j| j.join()) {
        Some(Ok(Ok(Some((room, next, fork, t))))) => {
            area.source.adopt(fork);
            read_ahead = t.read_ahead;
            times = Some(t);
            Ok((room, next))
        }
        Some(Ok(Err(e))) => Err(e.into()),
        Some(Err(_)) => Err("area load thread panicked".into()),
        Some(Ok(Ok(None))) | None => {
            let loaded = area.source.load(world, number, entrance, [-1; 3]);
            read_ahead = crate::area::read_ahead::last_take();
            loaded
        }
    };
    let (room, mut next) = match loaded {
        Ok(loaded) => loaded,
        Err(e) => {
            area.transition = None;
            eprintln!("Area {world}/{number} entrance {entrance} failed to load: {e}");
            game.event(
                serde_json::json!({"event":"area_error","world":world,"area":number,
                "entrance":entrance,"error":e.to_string()}),
            );
            return;
        }
    };
    let decoded = started.elapsed();
    for part in &parts {
        // (A part's parent may be going in the same pass.)
        commands.entity(part).try_despawn();
    }
    let show = game.unattended.show_collision;
    spawn_room(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &room,
        root.0,
        show,
        next.state.setup.bg_mask,
    );
    let room_spawned = started.elapsed();
    spawn_bobs(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &next,
        root.0,
        next.state.setup.bg_mask,
    );
    chest::spawn(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &next,
        root.0,
    );
    piece::spawn(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &next,
        root.0,
    );
    spawn_field_npcs(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &area.source,
        &next,
        root.0,
        0,
    );
    area.rendered = next.npcs.len();
    let collision = next.take_collision();
    // FUN_140172a30 at collision load: the flagged polygons' spot sounds.
    let spot = game
        .sound_state
        .step_info
        .as_ref()
        .filter(|(w, _)| *w == next.world)
        .and_then(|(_, i)| i.spot(next.area));
    game.sound_requests.spots = spot_sounds::collect(&collision, spot);
    game.sound_state.reverb_wet = audio::reverb::PRESET_WET
        * audio::reverb::level(
            game.sound_state
                .step_info
                .as_ref()
                .filter(|(w, _)| *w == next.world)
                .map_or(-1, |(_, i)| i.reverb(next.area)),
        );
    game.world = RoomWorld::Map(MapWorld::new(collision));
    game.sound_state.step_bank = step_room_bank(&game.sound_state.step_info, next.world, next.area);
    game.sound_state.ambient = room_ambient(&game.sound_state.step_info, next.world, next.area);
    game.sound_state.warm_sounds = neighbour_ambients(&game.sound_state.step_info, &next);
    game.sound_state.sound_range = audio::spatial::silence_range(room_rate(
        &game.sound_state.step_info,
        next.world,
        next.area,
    ));
    let (position, yaw) = next.player;
    // A new object in the new room; what belongs to Sora stays his.
    let mut fresh = Player::new(position.to_array(), yaw);
    let old = &mut game.sora.player;
    fresh.abilities = std::mem::take(&mut old.abilities);
    fresh.fmab = std::mem::take(&mut old.fmab);
    fresh.mp = old.mp;
    fresh.drive = old.drive;
    fresh.shoot = old.shoot;
    fresh.ceiling_stop = old.ceiling_stop;
    game.sora.player = fresh;
    rig.collision = CameraCollision::new(&room);
    let row = follow_camera::area_row(
        next.state.setup.camera_mode,
        area.source.camera_row_flag(world, number),
    )
    .unwrap_or(rig.camera.mode);
    game.event(
        serde_json::json!({"event":"camera_row","world":world,"area":number,
        "kind":next.state.setup.camera_mode,"radius":row.radius,"fov":row.fov}),
    );
    rig.camera = FollowCamera::new(
        row,
        &camera_input(
            &game.sora.player,
            game.sora.player.position,
            game.params.run_speed,
        ),
    );
    rig.camera.enter_area_kind(next.state.setup.camera_mode);
    rig.previous_position = game.sora.player.position;
    // The door's timing marks (`JobTimes`): the worker's index opening and
    // load, how long its result waited for the screen to close (about 0
    // when the door held black for the worker), and the install here.
    let since = |t: Instant| ms(started.saturating_duration_since(t));
    game.event(
        serde_json::json!({"event":"area_load","world":world,"area":number,
        "worker_ms":times.as_ref().map(|t| t.worker_ms),
        "fork_ms":times.as_ref().map(|t| t.fork_ms),
        "start_ms":times.as_ref().map(|t| t.start_ms),
        "asked_to_ready_ms":times.as_ref().map(|t| ms(t.done - t.asked)),
        "ready_to_join_ms":times.as_ref().map(|t| since(t.done)),
        "asked_to_join_ms":times.as_ref().map(|t| since(t.asked)),
        "read_ahead":read_ahead,
        "main_decode_ms":ms(decoded),
        "spawn_room_ms":ms(room_spawned - decoded),
        "main_total_ms":ms(started.elapsed())}),
    );
    super::area_enemies::end_walk();
    game.event(serde_json::json!({"event":"area_enter","world":world,"area":number,
        "entrance":entrance,"programs":next.programs,
        "jump_name":crate::dev_names::jump(world, number, next.programs[2]),"bg_mask":format!("{:#x}", next.state.setup.bg_mask),
        "spawn":position.to_array(),"yaw":yaw,
        // The room's music pair, and which slots take a new track (the
        // others go on playing).
        "bgm":next.music.pair,"bgm_changed":[next.music.slots[0].is_some(), next.music.slots[1].is_some()],
        "save_points":next.save_points.iter().map(|(p, _)| p.to_array()).collect::<Vec<_>>(),
        "bob_models":next.bobs.models.len(),
        "bobs_unread":next.bobs.models.iter().filter(|m| m.is_none()).count(),
        "bob_levels":next.bobs.models.iter().flatten().map(|b| b.far.len() + 1).collect::<Vec<_>>()}));
    area.previous = Some(area.current.area);
    area.came_from = Some((area.current.world, area.current.area));
    area.visited.insert((next.world, next.area));
    area.music = Some(std::mem::take(&mut next.music));
    area.banner = place_banner(&area.source, next.world, next.area);
    let banner = match &area.banner {
        Some(PlaceBanner::Image { sheet, player }) => {
            let g = &sheet.sequence.groups[player.group];
            serde_json::json!({"kind":"image","group":player.group,
                "groups":sheet.sequence.groups.len(),"plays":g.play_count,
                "loop":g.loop_frames})
        }
        Some(PlaceBanner::Text(..)) => serde_json::json!({"kind":"text"}),
        None => serde_json::json!(null),
    };
    game.event(
        serde_json::json!({"event":"place_banner","world":next.world,
        "area":next.area,"banner":banner}),
    );
    area.bg_mask = next.state.setup.bg_mask;
    game.world_signals.map_groups.clear();
    game.world_signals.script_groups = [0; 2];
    // FUN_1403ee1d0 at the end of the area loader.
    if let Some(rt) = game.enemy.as_mut() {
        rt.battle_level =
            area.source
                .progress()
                .battle_level(next.state.setup.battle_level, next.world) as u16;
    }
    if next.world_points.contains(&true) {
        let (world, number) = (next.world, next.area);
        area.source.progress_mut().enter_world_point(world, number);
    }
    let tick = game.tick;
    game.save.note_world(next.world, tick);
    // ARD op 0x0f (FUN_1403a24c0 → FUN_1403e31f0) works on the world's row, so
    // a Party swap survives it.
    if next.members.record.is_some()
        && let Some(to) = game.save.party_table.get_mut(next.world as usize)
    {
        *to = game_save::row_with_presets(*to, &next.members.presets);
    }
    party_room::follow_party_table(&mut game, next.world);
    // The members' objects are made anew at the entrance's FRIEND places,
    // or round Sora (party_room/entry.rs).
    party_room::place_at_entrance(&mut game, party_room::friend_places(&next.spawns));
    // The Light Cycle's missions spawn its rider as the player (T463).
    let mut members = next.members.clone();
    members.player = player::light_cycle::place_player(
        members.player,
        next.state.setup.missions.iter().map(|m| m.0),
    );
    outfit::enter_place(&mut game, &members);
    enemy::world::set_place(enemy::world::Place {
        world: next.world,
        area: next.area,
        entrance: next.state.entrance,
        programs: next.programs,
    });
    game.battle_rules.colosseum_prize = boss::has_colosseum_prize(&next.state);
    game.battle_rules.struggle_prize = struggle_orbs::has_prize(&next.state);
    struggle_orbs::note_hercules_prize(&next.state);
    game.battle_rules.struggle_orbs.clear();
    game.mission_state.no_gameover_raised = false;
    // [test-room carry-over] A won mission's command lock and a script's
    // menu locks end with the room: they were cleared only at launch, so
    // after a won fight Attack, Magic and Items stayed dead in every room.
    game.battle_rules.battle_won = false;
    game.reaction.input_off = false;
    game.reaction.layers_off = false;
    game.reaction.group_lock = 0;
    // So do what an enemy's script put on his menu and the signals reserved
    // on the room's objects: their objects are gone, and Sora's own would go
    // off in the next fight.
    game.menu_object_skin = None;
    if let Ok(mut team) = super::enemy_script::fighters_teamwork().lock() {
        team.reserved.clear();
    }
    // FUN_14039ca10 -> FUN_1403bf810: the control-off bits start clear.
    enemy::world::clear_control_off();
    area.current = next;
    area.loads += 1;
    // The old place's mission goes with it (FUN_1403a3460); the new place
    // loads its own (FUN_1403a3fa0), as a cup's next round does.
    game.mission = None;
    // FUN_14039c860 → FUN_1403abab0: an area starts out of battle
    // (DAT_142a11404 = 0), whatever the last one's mission held.
    game.battle_rules.battle_style = 0;
    game.mission_state.command_cage = false;
    // Its no-game-over status no longer scales damage.
    enemy::world::set_no_gameover(false);
    enemy::world::reset_prize_ratio();
    game.mission_state.mission_tried = false;
    game.mission_state.mission_cleared = false;
    game.mission_state.mission_failed = false;
    // The old area's effects end with it; the new area's start next tick.
    game.fx_state.fx_clear_map.push(None);
    game.fx_state.map_fx_pending = true;
    game.fx_state.cleanups.push(cleanup::Scope::RoomChange);
    party_room::room_loaded(&mut game);
    // FUN_140405630 with spawn reason 0: an object an area load builds while
    // Sora is in a form plays the arrival motion 0x35 and its elements.
    if let Some(form) = game.drive.as_ref().filter(|d| d.active).map(|d| d.form)
        && (1..=6).contains(&form)
    {
        let g = &mut *game;
        g.sora.player.arrive(form, false, &g.clips);
        g.event(serde_json::json!({"event":"form_arrival","tick":tick,"form":form}));
    }
    trim.after_load();
    if let Some(t) = area.transition.as_mut() {
        t.stage = Stage::Opening;
        // FUN_1401504d0 -> FUN_14039b6d0: the pad comes back on with no
        // press pending (a button held through the change is no new press;
        // the stick moves Sora at once).
        game.input_queues.drop_presses();
        match t.arrival {
            // FUN_1401561b0: a jump's mode 1 or 2 fades in over 15 with no
            // iris, mode 0 opens at once.
            Some(mode @ (1 | 2)) => {
                t.iris = None;
                t.fade.fade_in(15, mode == 2);
            }
            // Mode 3 (FUN_1401563b0): no fade; the still picture is drawn
            // twice more and the new area shows. [I] Its two frames are
            // the next tick's end of the opening here.
            Some(_) => {
                t.iris = None;
                t.fade = Fade::default();
            }
            None => {
                t.iris = hud
                    .as_ref()
                    .and_then(|h| h.iris.as_ref())
                    .map(|s| sprite_sequence::Player::new(&s.sequence, 0));
                // Keep the normal room iris, with the same black ramp as
                // a landing instead of revealing the field in two ticks.
                t.fade.fade_in(15, false);
            }
        }
    }
}

/// A placed map object and its mesh parts.
#[derive(Component)]
pub struct BobRoot;

#[derive(Component)]
pub struct BobPart {
    pub placement: usize,
    pub ordinal: usize,
    /// The level of a container this part draws at (0 otherwise).
    pub level: u8,
}

/// On a level container's object: the level byte (+0x139).
#[derive(Component)]
pub struct BobLevel {
    pub placement: usize,
    pub level: u8,
}

/// Creates the meshes of an area's map objects (those whose group bit is
/// set draw; the others are hidden and switch with the mask).
pub fn spawn_bobs(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
    area: &LoadedArea,
    parent: Entity,
    mask: u64,
) {
    // FUN_1401d0320 for a BOB (model word 1 != 0, object alpha 0x80): every
    // chunk draws in the opaque pass (phase 7) alpha-tested at AREF 0x10
    // (TEST 0x5010d) with no blend; a chunk with word 0 bit 0 draws again
    // in the alpha pass (phase 0xb), additive with bit 27 (ALPHA 0x48),
    // else standard (0x44). Bit 28 (subtractive) is unused by TT. Corners
    // keep their vertex colours (raw / 128).
    let opaque = |_| Some(AlphaMode::Mask(31.5 / 255.));
    let blended = |w: u32| {
        (w & 1 != 0).then_some(if w >> 27 & 1 != 0 {
            AlphaMode::Add
        } else {
            AlphaMode::Blend
        })
    };
    spawn_bobs_passes(
        commands,
        meshes,
        materials,
        images,
        area,
        parent,
        mask,
        &[Some(&opaque), Some(&blended)],
    );
}

/// `spawn_bobs`, with `shade` drawing the objects' parts as
/// [`spawn_model_shaded`] does.
#[allow(clippy::too_many_arguments)]
pub fn spawn_bobs_with(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
    area: &LoadedArea,
    parent: Entity,
    mask: u64,
    shade: Option<&dyn Fn(u32) -> AlphaMode>,
) {
    let every = shade.map(|f| move |w| Some(f(w)));
    let pass = every
        .as_ref()
        .map(|f| f as &dyn Fn(u32) -> Option<AlphaMode>);
    spawn_bobs_passes(
        commands,
        meshes,
        materials,
        images,
        area,
        parent,
        mask,
        &[pass],
    );
}

/// The objects' parts, once per pass (`None` draws them plain).
#[allow(clippy::too_many_arguments)]
pub(super) fn spawn_bobs_passes(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
    area: &LoadedArea,
    parent: Entity,
    mask: u64,
    passes: &[Option<&dyn Fn(u32) -> Option<AlphaMode>>],
) {
    for (i, p) in area.bobs.placements.iter().enumerate() {
        let Some(Some(bob)) = area.bobs.models.get(p.model) else {
            continue;
        };
        let bit = p.group;
        let visible = visual::room::chunk_visible(bit, mask);
        let root = commands
            .spawn((
                RoomPart,
                BobRoot,
                BgChunk(bit),
                ChildOf(parent),
                p.transform(),
                if visible {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                },
            ))
            .id();
        if !bob.far.is_empty() {
            commands.entity(root).insert(BobLevel {
                placement: i,
                level: 0,
            });
        }
        for level in 0..=bob.far.len() as u8 {
            let bob = bob.level(level);
            let pose: Vec<Vec3> = bob.model.poses[0]
                .position_bits
                .iter()
                .map(|v| Vec3::from_array(v.map(f32::from_bits)))
                .collect();
            let spawned: Vec<_> = passes
                .iter()
                .flat_map(|&shade| {
                    spawn_parts(
                        commands,
                        &bob.model,
                        Parts::Posed(&pose),
                        root,
                        meshes,
                        materials,
                        images,
                        shade,
                    )
                })
                .collect();
            for (ordinal, entity) in spawned {
                if let Some(entity) = entity {
                    commands.entity(entity).insert((
                        RoomPart,
                        BobPart {
                            placement: i,
                            ordinal,
                            level,
                        },
                    ));
                    if level != 0 {
                        commands.entity(entity).insert(Visibility::Hidden);
                    }
                }
            }
        }
    }
}

/// FUN_1401879a0: each level container's object measures the eye's distance
/// from its point every draw, paused too, and shows that level's parts. An
/// object with a motion measures from the motion's root (FUN_14016e790).
pub fn bob_levels(
    mut game: ResMut<Game>,
    area: Option<Res<AreaRes>>,
    cameras: Query<&GlobalTransform, CameraOnly>,
    mut roots: Query<(&mut BobLevel, &GlobalTransform)>,
    mut parts: Query<(&BobPart, &mut Visibility)>,
) {
    let Some(area) = area else { return };
    // (Before the first tick the camera stands at the origin.)
    let Some(eye) = cameras
        .iter()
        .next()
        .map(GlobalTransform::translation)
        .filter(|_| game.tick != 0)
    else {
        return;
    };
    for (mut root, at) in &mut roots {
        let p = &area.current.bobs.placements[root.placement];
        let Some(Some(bob)) = area.current.bobs.models.get(p.model) else {
            continue;
        };
        let point = (p.motion >= 0)
            .then(|| {
                let anim = bob.anims.get(p.motion as usize)?;
                let tick = (game.tick as f32 + p.start) as usize;
                anim.root(&bob.model, tick)
            })
            .flatten()
            .map_or(at.translation(), |r| at.transform_point(r));
        let d = eye.distance(point);
        let level = visual::scenery::next_level(d, p.levels, root.level);
        if level == root.level {
            continue;
        }
        root.level = level;
        // A level past the end draws the last.
        let shown = level.min(bob.far.len() as u8);
        for (part, mut v) in &mut parts {
            if part.placement == root.placement {
                let want = if part.level == shown {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
                if *v != want {
                    *v = want;
                }
            }
        }
        let (placement, tick) = (root.placement, game.tick);
        game.event(
            serde_json::json!({"event":"bob_level","tick":tick,"placement":placement,
            "level":level,"d":d,"eye":eye.to_array(),"point":point.to_array()}),
        );
    }
}

/// Plays the map objects' looping motions (one tick per tick, start offset
/// from the record).
pub fn bob_present(
    game: Res<Game>,
    area: Option<Res<AreaRes>>,
    parts: Query<(&BobPart, &Mesh3d, &InheritedVisibility)>,
    added: Query<(), Added<BobPart>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut shown: Local<Option<u64>>,
) {
    let Some(area) = area else { return };
    // The pose changes once per tick; extra frames would re-upload it.
    if *shown == Some(game.tick) && added.is_empty() {
        return;
    }
    *shown = Some(game.tick);
    let mut poses = visual::scenery::PoseCache::default();
    for (part, handle, seen) in &parts {
        let p = &area.current.bobs.placements[part.placement];
        // (Its background group hidden: nothing to upload; the pose reads
        // the motion by time when the group comes back. Off screen still
        // uploads: a moving object's bounds come from its pose.)
        if p.motion < 0 || !seen.get() {
            continue;
        }
        let Some(Some(bob)) = area.current.bobs.models.get(p.model) else {
            continue;
        };
        let level = bob.level(part.level);
        let Some(anim) = level.anims.get(p.motion as usize) else {
            continue;
        };
        if anim.is_empty() {
            continue;
        }
        let tick = (game.tick as f32 + p.start) as usize % anim.len();
        let frame = poses.positions(bob, p, tick, part.level);
        if frame.is_empty() {
            continue;
        }
        let positions = level.model.parts[part.ordinal]
            .indices
            .iter()
            .map(|&i| frame[i as usize].to_array());
        visual::room::set_positions(&mut meshes, &handle.0, positions);
    }
}

/// Shows and hides map chunks when the background group mask changes.
pub fn bg_visibility(
    area: Option<Res<AreaRes>>,
    mut last: Local<Option<u64>>,
    mut chunks: Query<(&BgChunk, &mut Visibility)>,
    added: Query<(), Added<BgChunk>>,
) {
    let Some(area) = area else { return };
    if *last == Some(area.bg_mask) && added.is_empty() {
        return;
    }
    *last = Some(area.bg_mask);
    for (chunk, mut v) in &mut chunks {
        *v = if visual::room::chunk_visible(chunk.0, area.bg_mask) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}
