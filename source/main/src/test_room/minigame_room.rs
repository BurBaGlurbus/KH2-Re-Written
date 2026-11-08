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

static HOLDS_SORA: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A running course game (the escape, the ride) places Sora itself: the
/// field's own movement leaves the pad alone.
pub fn holds_sora() -> bool {
    HOLDS_SORA.load(std::sync::atomic::Ordering::Relaxed)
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
    })
}

/// A course camera's view (game space, row-vector matrix: row 2 the view
/// axis, row 3 the eye) in the room's scene space.
fn view(m: &math::Mat4, fov: f32) -> boss::OverlayView {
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
fn vertical(degrees: f32) -> f32 {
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
    if games.seen_loads != Some(area.loads) {
        games.seen_loads = Some(area.loads);
        games.run = None;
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
            games.run = run;
            break;
        }
    }
    let holds = games
        .run
        .as_ref()
        .is_some_and(|r| !matches!(r.play, Play::BaseOnly));
    HOLDS_SORA.store(holds, std::sync::atomic::Ordering::Relaxed);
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
            game.sora.player.position = from_world(sora.pos).to_array();
            if let Ok(mut c) = ESCAPE_CARPET.lock() {
                *c = Some((carpet.pos, carpet.rot));
            }
        }
        Play::Ride {
            ride,
            position,
            seen,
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
                    }
                    RideEvent::SectionDone { section } => {
                        // The host ends the walker's move once it arrived.
                        for a in gallery.actors.iter_mut() {
                            if let Some(b) = a.battle.as_mut()
                                && let enemy_battle::Brain::Script(script) = &mut b.brain
                            {
                                let walker = script.eh22_mut();
                                walker.moving = 0;
                                walker.value = ride.time;
                            }
                        }
                        game.event(serde_json::json!({"event":"minigame_section_done",
                            "tick":tick,"section":section}));
                    }
                    _ => {}
                }
            }
            game.sora.player.position = from_world(*position).to_array();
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
