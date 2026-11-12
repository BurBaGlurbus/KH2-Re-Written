//! Minigames in the field. The exe's area load FUN_1403a3fd0 ends with
//! FUN_1403fc530(mission number): the mission the area's battle program
//! registered (ARD op 0x15) picks the minigame (`minigame::start_for_mission`),
//! whose constructor reads `minigame/<name>.bar` and runs its tasks every
//! frame from then on. This module does the same for the room: when an area
//! becomes current with such a mission it starts the game, and each fixed
//! step it runs it.
//!
//! What runs here: the Ruins escape (`MG_ALEscape`) drives Sora along its
//! course with the stick, takes the view with the course camera and raises
//! signal 0x15 at the course's end, which goes to the area's own signal
//! entries (FUN_1403aabe0 -> FUN_1403f60d0). The final ride
//! (`MG_EHSidecar`) carries Sora on the rail and takes the view; its rail is
//! moved by the dragon's script (traps 5:28..5:32, `eh22_path_*`), so until
//! that script asks, the ride holds its first section, as the exe's does.
//! The 100 Acre Wood games start their base only (their rules are not in
//! yet); the room logs that.
use super::*;
use minigame::agrabah::escape::{self, Escape};
use minigame::course::{
    data::{read_mpop, read_tiaf},
    math,
};
use minigame::sidecar::ride::{Ride, RideEvent, RideInput};
use minigame::sidecar::vehicle::{self, Shot, Sidecar, SidecarEvent};
use minigame::{Base, Game as MiniGameKind};

/// The escape's camera: 60 degrees in the game's 4:3 horizontal sense
/// (`escape` module), converted as the talk camera's.
const ESCAPE_FOV: f32 = 60.;
/// A walker play request already handed to the ride.
const NO_PLAY: u32 = u32::MAX;

pub enum Play {
    Escape {
        escape: Box<Escape>,
        sora: escape::Body,
        carpet: escape::Body,
    },
    Ride {
        ride: Box<Ride>,
        /// Sora's position the ride carries (game space).
        position: [f32; 3],
        /// The actors whose walkers were seen: a walker's requests count
        /// from the tick after (its default 0 is not one).
        seen: std::collections::HashSet<u32>,
        /// The vehicle's command rules and its flying shots.
        vehicle: Sidecar,
        shots: Vec<(u64, Shot)>,
        next_shot: u64,
        /// Frames the Drain's effect 6 has left (`vehicle::DRAIN_LIFE`).
        drain_left: f32,
    },
    /// A game whose rules are not in yet: only its base runs.
    BaseOnly,
}

pub struct Run {
    pub base: Base,
    pub mission: u32,
    pub play: Play,
    pub started: u64,
    /// The end signal went out (the escape's 0x15) and was logged.
    pub ended: bool,
    pub camera: Option<boss::OverlayView>,
    /// The course camera's matrix (game space, camera to world).
    pub camera_world: Option<math::Mat4>,
}

/// The running course's camera matrix (game space, camera to world), for
/// the scripts' `camera_apply_pos` (enemy_script.rs).
static COURSE_CAMERA: std::sync::Mutex<Option<math::Mat4>> = std::sync::Mutex::new(None);

/// The course camera while a course holds the view.
pub fn course_camera() -> Option<math::Mat4> {
    COURSE_CAMERA.lock().ok().and_then(|c| *c)
}

/// The running ride's sections as (first, last) frames, for the scripts'
/// `event_path` (DAT_142b59840's MPOP list).
static COURSE_POINTS: std::sync::Mutex<Vec<(i32, i32)>> = std::sync::Mutex::new(Vec::new());

/// The ride's section frames for `eh22_path_move_next` / `_before`.
pub fn course_points() -> Vec<(i32, i32)> {
    COURSE_POINTS.lock().map(|p| p.clone()).unwrap_or_default()
}

/// The escape's carpet node this tick: position and rotation (game space).
static ESCAPE_CARPET: std::sync::Mutex<Option<([f32; 3], [f32; 4])>> = std::sync::Mutex::new(None);

/// Where the escape puts its carpet object (carpet_room.rs draws it).
pub fn escape_carpet() -> Option<([f32; 3], [f32; 4])> {
    ESCAPE_CARPET.lock().ok().and_then(|c| *c)
}

/// Keys of the vehicle's shots among the attack volumes.
pub const VEHICLE_KEY: u64 = 1 << 61;
/// The ride's deck (sheet mode 0xb, FUN_1404060e0): Laser, Drain, Attack.
const VEHICLE_MENU: [u16; 3] = [vehicle::CMD_LASER, vehicle::CMD_DRAIN, 1];
/// A Laser shot's attack (ATKP 1342) and its sphere (the vehicle script).
const SHOT_ATTACK: u16 = 1342;
const SHOT_RADIUS: f32 = 150.;

/// The vehicle's attacks this tick: key, attack, scene spheres (centre,
/// radius). A Laser shot is one sphere; a Megalaser line is a row of them.
type Volumes = Vec<(u64, u16, Vec<(Vec3, f32)>)>;
static VEHICLE_VOLUMES: std::sync::Mutex<Volumes> = std::sync::Mutex::new(Vec::new());
/// Keys of the Megalaser's lines (beam k, line l: `MEGA_KEY + 2k + l`).
const MEGA_KEY: u64 = 0x8000_0000;
/// The Megalaser (655) on record 1 while the gauge is full and the shot is
/// armed (B_EX270_SIDECAR word 2606, `command_override(1, 655)`).
static MEGA_OFFER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static MEGA_TAKEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The owner the reaction command manager hands a taken Megalaser back to.
pub const RIDE_OWNER: u32 = 0xffff_0700;
static VEHICLE_MENU_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static VEHICLE_CHOSEN: std::sync::Mutex<Option<u16>> = std::sync::Mutex::new(None);

/// The ride's offer on the manager's record 1 this tick (reaction_command.rs).
pub fn ride_offer() -> Option<u16> {
    MEGA_OFFER
        .load(std::sync::atomic::Ordering::Relaxed)
        .then_some(vehicle::CMD_MEGALASER)
}

/// The offered Megalaser was taken.
pub fn ride_taken() {
    MEGA_TAKEN.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// The vehicle's attacks as attack volumes (enemy_battle_hits.rs).
pub fn vehicle_volumes() -> Volumes {
    VEHICLE_VOLUMES
        .lock()
        .map(|v| v.clone())
        .unwrap_or_default()
}

/// The ride's command rows while it runs.
pub fn vehicle_menu() -> Option<[u16; 3]> {
    VEHICLE_MENU_ON
        .load(std::sync::atomic::Ordering::Relaxed)
        .then_some(VEHICLE_MENU)
}

/// A ride command was chosen.
pub fn vehicle_choose(command: u16) {
    if let Ok(mut c) = VEHICLE_CHOSEN.lock() {
        *c = Some(command);
    }
}

/// The running minigame's start and the tick it started (its identity).
static CURRENT: std::sync::Mutex<Option<(minigame::Start, u64)>> = std::sync::Mutex::new(None);

/// The minigame the area started, if any, and the tick it started.
pub fn current() -> Option<(minigame::Start, u64)> {
    CURRENT.lock().ok().and_then(|c| *c)
}

static HOLDS_SORA: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A running course game (the escape, the ride) places Sora itself: the
/// field's own movement leaves the pad alone.
pub fn holds_sora() -> bool {
    HOLDS_SORA.load(std::sync::atomic::Ordering::Relaxed) || super::pooh_room::active()
}

#[derive(Resource, Default)]
pub struct Minigames {
    pub run: Option<Run>,
    /// `AreaRes::loads` the room last looked at.
    seen_loads: Option<u32>,
}

impl Minigames {
    pub fn running(&self) -> bool {
        self.run.is_some()
    }
}

/// The two type-0x2a entries of a course game's BAR.
fn course_entries(
    source: &data::probe_source::ProbeSource,
    game: MiniGameKind,
) -> Option<(Vec<u8>, Vec<u8>)> {
    let path = game.data_path()?;
    let mut library = data::path_lookup::Library::open(source).ok()?;
    let bytes = library.read(&path).ok()?;
    let entries = minigame::data_entries(&bytes).ok()?;
    let mut course = entries.into_iter().filter(|(t, _)| *t == 0x2a);
    let mpop = course.next()?.1.to_vec();
    let tiaf = course.next()?.1.to_vec();
    Some((mpop, tiaf))
}

fn start(
    source: &data::probe_source::ProbeSource,
    mission: u32,
    tick: u64,
    at: [f32; 3],
) -> Option<Run> {
    let start = minigame::start_for_mission(mission)?;
    let base = Base::new(start)?;
    let play = match start.game {
        MiniGameKind::AlEscape => {
            let (mpop, tiaf) = course_entries(source, start.game)?;
            let escape = Escape::new(read_mpop(&mpop).ok()?, read_tiaf(&tiaf).ok()?).ok()?;
            Play::Escape {
                escape: Box::new(escape),
                sora: escape::Body::at(at),
                carpet: escape::Body::at(at),
            }
        }
        MiniGameKind::EhSidecar => {
            let (mpop, tiaf) = course_entries(source, start.game)?;
            Play::Ride {
                ride: Box::new(Ride::new(&mpop, &tiaf).ok()?),
                position: at,
                seen: Default::default(),
                vehicle: Sidecar::default(),
                shots: Vec::new(),
                next_shot: 0,
                drain_left: 0.,
            }
        }
        _ => Play::BaseOnly,
    };
    Some(Run {
        base,
        mission,
        play,
        started: tick,
        ended: false,
        camera: None,
        camera_world: None,
    })
}

/// A course camera's view (game space, row-vector matrix: row 2 the view
/// axis, row 3 the eye) in the room's scene space.
pub(super) fn view(m: &math::Mat4, fov: f32) -> boss::OverlayView {
    let eye = [m[3][0], m[3][1], m[3][2]];
    let target = [eye[0] + m[2][0], eye[1] + m[2][1], eye[2] + m[2][2]];
    boss::OverlayView {
        eye: from_world(eye),
        target: from_world(target),
        roll: 0.,
        fov,
        collision: false,
    }
}

/// The talk camera's conversion of a 4:3 horizontal angle to a vertical one.
pub(super) fn vertical(degrees: f32) -> f32 {
    2. * (240. / (320. / (degrees.to_radians() / 2.).tan())).atan()
}

/// Starts the area's minigame when an area becomes current; runs it each
/// fixed step after Sora's own update, so the course has the last word on
/// where he is.
pub fn tick(
    mut games: ResMut<Minigames>,
    mut game: ResMut<Game>,
    area: Option<Res<AreaRes>>,
    mut gallery: ResMut<enemy_gallery::EnemyGallery>,
    mut rig: ResMut<CameraRig>,
) {
    let Some(area) = area else { return };
    let tick = game.tick;
    // The ride sets these again while it runs.
    VEHICLE_MENU_ON.store(false, std::sync::atomic::Ordering::Relaxed);
    MEGA_OFFER.store(false, std::sync::atomic::Ordering::Relaxed);
    if let Ok(mut v) = VEHICLE_VOLUMES.lock() {
        v.clear();
    }
    if games.seen_loads != Some(area.loads) {
        games.seen_loads = Some(area.loads);
        games.run = None;
        if let Ok(mut c) = CURRENT.lock() {
            *c = None;
        }
        if let Ok(mut c) = ESCAPE_CARPET.lock() {
            *c = None;
        }
        let missions = area.current.state.setup.missions.clone();
        let at = to_world(game.sora.player.position);
        for (id, name) in missions {
            let Some(s) = minigame::start_for_mission(id) else {
                continue;
            };
            let run = start(&gallery.source, id, tick, at);
            game.event(
                serde_json::json!({"event":"minigame_start","tick":tick,"mission":id,
                "name":name,"game":format!("{:?}",s.game),"variant":s.variant,
                "loaded":run.is_some(),
                "rules":run.as_ref().is_some_and(|r| !matches!(r.play, Play::BaseOnly))}),
            );
            if let Some(Run {
                play: Play::Ride { ride, .. },
                ..
            }) = run.as_ref()
                && let Ok(mut p) = COURSE_POINTS.lock()
            {
                *p = ride.sections.iter().map(|s| (s.start, s.end)).collect();
            }
            if matches!(run.as_ref().map(|r| &r.play), Some(Play::Ride { .. })) {
                vehicle_names(&mut game, &area, &gallery.source);
            }
            if let Ok(mut c) = CURRENT.lock() {
                *c = run.as_ref().map(|r| (s, r.started));
            }
            games.run = run;
            break;
        }
    }
    let holds = games
        .run
        .as_ref()
        .is_some_and(|r| !matches!(r.play, Play::BaseOnly));
    HOLDS_SORA.store(holds, std::sync::atomic::Ordering::Relaxed);
    if let Ok(mut c) = COURSE_CAMERA.lock() {
        *c = games.run.as_ref().and_then(|r| r.camera_world);
    }
    let Some(run) = games.run.as_mut() else {
        return;
    };
    if area.transition.is_some() {
        return;
    }
    run.base.camera_task();
    let [x, y, magnitude] = controller::analog(game.pad_data.left);
    let stick = Vec2::new(x, -y).normalize_or_zero() * magnitude;
    let mut signals = Vec::new();
    match &mut run.play {
        Play::Escape {
            escape,
            sora,
            carpet,
        } => {
            let events = escape.step(
                escape::Input {
                    stick: [stick.x, stick.y],
                    dt: 1.,
                },
                sora,
                carpet,
            );
            for e in events {
                match e {
                    escape::Event::SectionChanged(s) => {
                        game.event(serde_json::json!({"event":"minigame_section","tick":tick,
                            "section":s,"steering":escape.free_control()}));
                    }
                    escape::Event::Signal(s) => signals.push(s),
                }
            }
            let (camera, _) = escape.task_camera();
            run.camera = Some(view(&camera, vertical(ESCAPE_FOV)));
            run.camera_world = Some(camera);
            game.sora.player.position = from_world(sora.pos).to_array();
            if let Ok(mut c) = ESCAPE_CARPET.lock() {
                *c = Some((carpet.pos, carpet.rot));
            }
        }
        Play::Ride {
            ride,
            position,
            seen,
            vehicle,
            shots,
            next_shot,
            drain_left,
        } => {
            // The dragon's script moves the rail (traps 5:28..5:32 on its
            // world's walker, the MG object's +0x110..+0x128): a move it
            // started plays here; a play request goes to task A.
            for a in gallery.actors.iter_mut() {
                let id = a.id as u32;
                let Some(b) = a.battle.as_mut() else { continue };
                let enemy_battle::Brain::Script(script) = &mut b.brain else {
                    continue;
                };
                let walker = script.eh22_mut();
                if walker.moving != 0 && !ride.is_moving() {
                    ride.play_section(walker.current, walker.moving == 1);
                }
                // FUN_1405540d0 keeps the request (-1: none) for task A;
                // `u32::MAX` marks one already handed over.
                if walker.play_value != NO_PLAY && !seen.insert(id) {
                    ride.request_play(walker.play_value as i32, walker.play);
                }
                walker.play_value = NO_PLAY;
            }
            let events = ride.step(&RideInput {
                stick: [stick.x, stick.y],
                player_pos: *position,
                ..RideInput::default()
            });
            for e in events {
                match e {
                    RideEvent::Teleport(p) => *position = p,
                    RideEvent::PlayerPose { pos, yaw } => {
                        *position = pos;
                        game.sora.player.yaw = yaw;
                    }
                    RideEvent::Camera(c) => {
                        run.camera = Some(view(&c.world, c.fov_rad));
                        run.camera_world = Some(c.world);
                    }
                    RideEvent::SectionDone { section } => {
                        game.event(serde_json::json!({"event":"minigame_section_done",
                            "tick":tick,"section":section}));
                    }
                    _ => {}
                }
            }
            // The traps read the ride object itself (DAT_142b59840):
            // `eh22_path_is_moving` its state +0x120 (FUN_140553ef0),
            // `eh22_path_get_point` +0x118 (FUN_140553ec0). A play the
            // script asks for (`eh22_path_play`, FUN_1405540d0) is only
            // recorded until task A starts it, so the walker mirrors the
            // ride after each tick instead of keeping its own copy.
            for a in gallery.actors.iter_mut() {
                if let Some(b) = a.battle.as_mut()
                    && let enemy_battle::Brain::Script(script) = &mut b.brain
                {
                    let walker = script.eh22_mut();
                    walker.moving = ride.state as i32;
                    walker.current = ride.next_index;
                    walker.next = ride.section;
                    walker.value = ride.time;
                }
            }
            game.sora.player.position = from_world(*position).to_array();
            // The vehicle (B_EX270_SIDECAR's script rules): the deck's
            // command, the Laser volley's shots homing on the dragon.
            VEHICLE_MENU_ON.store(true, std::sync::atomic::Ordering::Relaxed);
            // `KH2RW_RIDE_TOUR=1` (unattended): from tick 100 Drain every 80
            // ticks (as its effect ends) and a Laser volley between, which
            // clears the spent gauge enemies so their point sends the next
            // wave; an offered Megalaser is taken. [Tour setup.]
            let tour = std::env::var_os("KH2RW_RIDE_TOUR").is_some();
            // `KH2RW_RIDE_TOUR_BREAK=<ticks>`: every so many ticks the
            // dragon's next part is left at 1 HP and struck once on its own
            // target shape, so the break runs through the script's
            // OBJ_DAMAGE (`sheet_hp(n) == 0` while W4256 is that part's
            // phase) without the gauge. [Tour setup.]
            let mut tour_hit = None;
            if let Some(every) = std::env::var("KH2RW_RIDE_TOUR_BREAK")
                .ok()
                .and_then(|v| v.parse::<u64>().ok())
                .filter(|&n| n > 0)
                && tick > 0
                && tick.is_multiple_of(every)
            {
                for a in gallery.actors.iter_mut() {
                    let Some(b) = a.battle.as_mut() else { continue };
                    let enemy_battle::Brain::Script(s) = &mut b.brain else {
                        continue;
                    };
                    // The dragon: the boss whose sheet has the five parts.
                    if !s.boss() || !s.part_pools().get(4).is_some_and(|p| p.1 > 0) {
                        continue;
                    }
                    let Some(part) = s.wear_next_part() else {
                        continue;
                    };
                    // Pool p is `sheet_hp(p + 1)`; its shape carries parts p + 1.
                    let shape = b
                        .pose
                        .targets
                        .iter()
                        .find(|t| t.parts as usize == part + 1)
                        .map(|t| (t.centre, t.radius));
                    tour_hit = tour_hit.or(shape);
                    game.event(serde_json::json!({"event":"ride_tour_break",
                        "tick":tick,"actor":a.id,"pool":part,"shape":shape.is_some()}));
                }
            }
            if tour && tick >= 100 {
                match tick % 80 {
                    0 => vehicle_choose(vehicle::CMD_DRAIN),
                    40 => vehicle_choose(vehicle::CMD_LASER),
                    _ => {}
                }
            }
            let mut fired = Vec::new();
            let mut chosen = VEHICLE_CHOSEN.lock().ok().and_then(|mut c| c.take());
            if MEGA_TAKEN.swap(false, std::sync::atomic::Ordering::Relaxed) {
                chosen = Some(vehicle::CMD_MEGALASER);
            }
            if let Some(cmd) = chosen {
                fired.extend(vehicle.command(cmd));
                game.event(
                    serde_json::json!({"event":"vehicle_command","tick":tick,"command":cmd}),
                );
            }
            // `trap_mission_get_gauge_ratio(0)` (word 2784): the mission's
            // Energy gauge, which the enemies' shots the Drain takes fill
            // (EH_G_EX290 word 4434, `mission_add_gauge(5, 0)`).
            let team = enemy_script::fighters_teamwork();
            let ratio = team.lock().map_or(0., |t| t.gauge_ratio(0));
            fired.extend(vehicle.step(ratio, 1.));
            // Sora's facing (`obj_dir(player)`: his yaw from the rail's z
            // column, ACTION_EH_SIDECAR slot 7), level.
            let forward = {
                let m = ride.cur;
                Vec3::new(m[2][0], 0., m[2][2]).normalize_or(Vec3::Z)
            };
            for e in fired {
                match e {
                    SidecarEvent::ShotFired {
                        yaw_jitter_range: (lo, hi),
                    } => {
                        // The script's random_range [I: the host's rand]:
                        // a fixed spread over the volley.
                        let k = (*next_shot % 3) as f32 / 2.;
                        let jitter = lo + (hi - lo) * k;
                        // Word 297: `-obj_dir(player)` turned by the jitter;
                        // the shot then turns to its target (word 1105).
                        let dir = Quat::from_rotation_y(jitter) * -forward;
                        let shot = Shot::new(*position, dir.to_array());
                        shots.push((*next_shot, shot));
                        *next_shot += 1;
                        game.event(serde_json::json!({"event":"vehicle_shot","tick":tick}));
                    }
                    SidecarEvent::OfferMegalaser => {
                        MEGA_OFFER.store(true, std::sync::atomic::Ordering::Relaxed);
                        if tour {
                            ride_taken();
                        }
                    }
                    SidecarEvent::DrainStart => {
                        *drain_left = vehicle::DRAIN_LIFE;
                        game.event(serde_json::json!({"event":"vehicle_event",
                            "tick":tick,"what":"DrainStart"}));
                    }
                    // L2536: `mission_set_gauge_ratio(0.0, 0)`.
                    SidecarEvent::GaugeReset => {
                        if let Ok(mut t) = team.lock()
                            && t.gauge(0).is_some()
                        {
                            t.set_gauge(0, 0.);
                        }
                        game.event(serde_json::json!({"event":"vehicle_event",
                            "tick":tick,"what":"GaugeReset"}));
                    }
                    other => game.event(serde_json::json!({"event":"vehicle_event",
                        "tick":tick,"what":format!("{other:?}")})),
                }
            }
            // The shared block's Drain flag (+32) while effect 6 lives; a
            // shot it took (+36) is cleared as the vehicle's OBJ_MAIN does
            // (word 2808) [its effects 7 and 8 are not drawn].
            if let Ok(mut t) = team.lock() {
                let on = u32::from(*drain_left > 0.);
                let bytes = vehicle::SHARED_BYTES + 1;
                if let Some(w) = t.block_word(vehicle::SHARED_KEY, bytes, vehicle::DRAIN_FLAG) {
                    *w = on;
                }
                // Word 5263: the vehicle copies its own object reference to
                // +16, on which the enemies start their absorb effect 14
                // (EH_G_EX290 word 4382). The vehicle is no object of the
                // scripts' world here, so Sora's reference stands in [I: the
                // machine shares his place, ACTION_EH_SIDECAR_MACHINE slot 7;
                // effect 14 has no container of his to come from].
                if let Some(w) = t.block_word(vehicle::SHARED_KEY, bytes, vehicle::VEHICLE_REF + 4)
                {
                    *w = enemy::world::PLAYER_HANDLE;
                }
                let took = t
                    .block_word(vehicle::SHARED_KEY, bytes, vehicle::ABSORBED_FLAG)
                    .filter(|w| on == 1 && **w != 0)
                    .map(|w| *w = 0)
                    .is_some();
                if took {
                    game.event(serde_json::json!({"event":"vehicle_absorbed","tick":tick,
                        "gauge":t.gauge(0).map(|g| g.value)}));
                }
            }
            *drain_left = (*drain_left - 1.).max(0.);
            // The Laser's searcher (word 393, type 3, 500..5000): the
            // nearest target shape of a battle actor in range [I: the
            // searcher's own order and its angle test are not read]; with
            // none, the shot aims at the vehicle's position + its facing
            // x 100000 (words 686..723), the machine's yaw being pi
            // (ACTION_EH_SIDECAR_MACHINE slot 7): engine -Z.
            let here = from_world(*position);
            let (lo, hi) = vehicle::SEARCH_RANGE;
            let dragon = gallery
                .actors
                .iter()
                .filter_map(|a| a.battle.as_ref())
                .flat_map(|b| b.pose.targets.iter().map(|t| t.centre))
                .filter(|c| (lo..=hi).contains(&c.distance(here)))
                .min_by(|a, b| a.distance(here).total_cmp(&b.distance(here)))
                .map(|p| to_world(p.to_array()))
                .or(Some([position[0], position[1], position[2] - 100_000.]));
            // `step` wants the unit vector to the target; it says when the
            // shot ends (90 frames, or a hit).
            shots.retain_mut(|(_, s)| {
                let to = dragon.map(|t| {
                    (Vec3::from_array(t) - Vec3::from_array(s.pos))
                        .normalize_or_zero()
                        .to_array()
                });
                !s.step(to, false, 1.)
            });
            if tick.is_multiple_of(30)
                && let Some((_, s)) = shots.first()
            {
                let d = dragon.map(|t| Vec3::from_array(t).distance(Vec3::from_array(s.pos)));
                game.event(serde_json::json!({"event":"vehicle_shot_at","tick":tick,
                    "pos":s.pos,"age":s.age,"speed":s.speed,"to_dragon":d,"dragon":dragon,"sora":*position}));
            }
            // `KH2RW_RIDE_LOOK=1` (debug): the view turns from the rail's eye
            // to the dragon's tail shape, to see whether it draws.
            if std::env::var_os("KH2RW_RIDE_LOOK").is_some()
                && let Some(t) = gallery
                    .actors
                    .iter()
                    .filter_map(|a| a.battle.as_ref())
                    .flat_map(|b| b.pose.targets.iter())
                    .find(|t| t.parts == 1)
                && let Some(v) = run.camera.as_mut()
            {
                v.target = t.centre;
            }
            if std::env::var_os("KH2RW_RIDE_DEBUG").is_some() && tick.is_multiple_of(10) {
                let eye = from_world([ride.cur[3][0], ride.cur[3][1], ride.cur[3][2]]);
                let actors: Vec<_> = gallery
                    .actors
                    .iter()
                    .filter(|a| a.battle.is_some())
                    .map(|a| {
                        let b = a.battle.as_ref().unwrap();
                        let near = b
                            .pose
                            .targets
                            .iter()
                            .map(|t| (t.centre.distance(here), t.centre.distance(eye)))
                            .fold((f32::MAX, f32::MAX), |m, d| (m.0.min(d.0), m.1.min(d.1)));
                        let pools = match &b.brain {
                            enemy_battle::Brain::Script(s) => s.part_pools(),
                            _ => Vec::new(),
                        };
                        serde_json::json!({"id":a.id,"entry":a.entry,"pos":a.position.to_array(),"pools":pools,
                        "yaw":a.yaw,"motion":a.motion_choice,"frame":a.frame,
                        "near_sora":near.0,"near_eye":near.1,
                        "targets":b.pose.targets.iter().map(|t| (t.centre.to_array(),t.radius,t.parts,t.height,t.shape,t.group)).collect::<Vec<_>>()})
                    })
                    .collect();
                game.event(
                    serde_json::json!({"event":"ride_debug","tick":tick,"here":here.to_array(),
                    "rail_x":ride.cur[0],"rail_y":ride.cur[1],"rail_z":ride.cur[2],
                    "eye":eye.to_array(),"section":ride.section,"time":ride.time,"actors":actors}),
                );
            }
            // The Megalaser's two beams (word 2226 each): from the vehicle
            // [I: effect 10's place on it is not read; Sora's, which the
            // machine shares], along Sora's facing turned by the sweep.
            let mut beams = Vec::new();
            if let Some(turns) = vehicle.beam_turns() {
                for (k, turn) in turns.into_iter().enumerate() {
                    let dir = Quat::from_rotation_y(turn) * forward;
                    let lines = Sidecar::beam_lines(*position, dir.to_array());
                    for (l, (from, to, radius, atkp)) in lines.into_iter().enumerate() {
                        let (a, b) = (from_world(from), from_world(to));
                        let n = ((a.distance(b) / (radius * 0.5)).ceil() as usize).max(1);
                        let spheres = (0..=n)
                            .map(|i| (a.lerp(b, i as f32 / n as f32), radius))
                            .collect();
                        beams.push((MEGA_KEY + 2 * k as u64 + l as u64, atkp, spheres));
                    }
                }
            }
            if let Ok(mut v) = VEHICLE_VOLUMES.lock() {
                *v =
                    shots
                        .iter()
                        .map(|(k, s)| (*k, SHOT_ATTACK, vec![(from_world(s.pos), SHOT_RADIUS)]))
                        .chain(beams)
                        .chain(tour_hit.map(|(c, r)| {
                            (MEGA_KEY + 16, vehicle::ATK_MEGALASER_BEAM.0, vec![(c, r)])
                        }))
                        .collect();
            }
        }
        Play::BaseOnly => {}
    }
    rig.extra_view = run.camera.or(rig.extra_view);
    // FUN_1403aabe0: the end signal goes to the area's signal entries.
    // FUN_1403aabe0: the signal goes to the area's signal entries and to
    // every script, the mission's among them (its rule takes the clear).
    // The escape raises 0x15 every second tick past its last frame, and the
    // course keeps running until the mission hands the area on.
    for signal in signals {
        game.mission_signals.push((signal as i32, 0));
        if run.ended {
            continue;
        }
        run.ended = true;
        let jump = area
            .source
            .signal_jump(&area.current.state.setup.events, signal as i32);
        game.event(serde_json::json!({"event":"minigame_signal","tick":tick,
            "signal":signal,"ticks":tick - run.started,"jump":format!("{jump:?}")}));
    }
}

/// The deck's Laser and Drain names: messages 0x4951 / 0x4952 of the
/// world's own text (`msg/<language>/eh.bar`), not the system text the
/// command table's other names come from.
fn vehicle_names(game: &mut Game, area: &AreaRes, source: &data::probe_source::ProbeSource) {
    const NAMES: [(u16, u32); 2] = [(vehicle::CMD_LASER, 0x4951), (vehicle::CMD_DRAIN, 0x4952)];
    let Some(code) = crate::area::world_code(area.current.world) else {
        return;
    };
    let Some((index, ordinal, hash)) = area
        .source
        .locate(&format!("msg/{}/{code}.bar", area.source.language()))
    else {
        return;
    };
    let ids: Vec<u32> = NAMES.iter().map(|n| n.1).collect();
    let Ok(texts) = visual::hud::load_messages_optional(source, &index, ordinal, hash, &ids) else {
        return;
    };
    if let Some(commands) = game.reaction_commands.as_mut() {
        for ((cmd, _), text) in NAMES.iter().zip(texts) {
            if let Some(t) = text {
                commands.names.insert(*cmd, t);
            }
        }
    }
}
