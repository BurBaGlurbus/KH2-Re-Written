//! 100 Acre Wood's Balloon Bounce in the room (issue #172): `Ti::MGJump`
//! (po08, `minigame/po_08.bar`). When the area's mission starts the game
//! (`minigame_room`), Sora becomes the bouncer (`ACTION_PO_JUMP_PLAYER`,
//! physics mode 0x1e) on the trampoline; the reaction slot offers Bounce
//! (565) at the timed moment; the wave schedule (MSQ2) starts the area's
//! spawn groups, whose balloons (objentries 0x664..0x667) fly as their MGIF
//! rows say; a bounce off a balloon pops it into prizes and points. The
//! camera is the game's (FUN_140546c80).
//!
//! The data are the install's: the type-0x2a entries of `po_08.bar` in file
//! order (#0 MCF2, #1 + 2·arg MGIF, #2 + 2·arg MSQ2, #9..#11 MPZ8) and the
//! area's ARD spawn sets. Not in yet: Tigger and Roo (they hop in their own
//! lanes and never touch Sora or the trampoline), the trampoline's drawing
//! ("tram" texture), and the prizes' flight (their points are counted).
use super::*;
use minigame::course::{
    data::{Tiaf, read_tiaf},
    math::transform_point,
    path::NodeCache,
};
use minigame::pooh::objects::balloon_bounce::{
    self as bb, Balloon, BalloonRow, BounceWorld, JumpTuning, Msq2Group, Player, PlayerInput,
};
use minigame::pooh::objects::common::{Command, ObjEvent, Who};
use minigame::pooh::{
    self,
    formats::{Mcf2, MissionRecord, SliderTuning},
    games::{HunnySlider, SliderInput},
    mission::Mission,
};
use player::reaction_command as rc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// Reaction owner key of the game's offers.
pub const OWNER: u32 = 0xffff_0600;

static ACTIVE: AtomicBool = AtomicBool::new(false);
static OFFER: Mutex<Option<u16>> = Mutex::new(None);
static TAKEN: AtomicBool = AtomicBool::new(false);

/// The game drives Sora: the field's own movement leaves the pad alone.
pub fn active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

/// The game's offer on the manager's record 1 this tick.
pub fn offer() -> Option<(u16, rc::Target)> {
    OFFER.lock().ok().and_then(|o| *o).map(|c| {
        (
            c,
            rc::Target {
                owner: OWNER,
                ..Default::default()
            },
        )
    })
}

/// The offered command was taken.
pub fn taken() {
    TAKEN.store(true, Ordering::Relaxed);
}

/// `KH2RW_POOH_TOUR=1` (unattended): every offered Bounce is taken, and the
/// stick sways left and right. [Tour setup.]
fn tour() -> bool {
    std::env::var_os("KH2RW_POOH_TOUR").is_some()
}

struct Game8 {
    world: BounceWorld,
    player: Player,
    groups: Vec<Msq2Group>,
    /// The MGIF entry (header and 32-byte rows) and the area's ARD.
    mgif: Vec<u8>,
    ard: Vec<u8>,
    score: i32,
    /// The mission's timer, counters and script rules (the record of the
    /// area's mission BAR, `minigame::pooh::mission`).
    mission: Option<Mission>,
    over: bool,
}

#[derive(Resource, Default)]
pub struct Pooh {
    game: Option<Game8>,
    slide: Option<Slide>,
    /// The minigame start this resource was built for.
    built_for: Option<u64>,
    models: HashMap<u32, Option<Arc<skateboard_room::PosedModel>>>,
}

/// A drawn object: its index in the drawn list and its object entry.
#[derive(Component)]
pub struct BalloonPart(usize, u32);

/// The mission BAR's record (type 2): the timer, the counters and the
/// script rules of `game` in the start's mode (not begun).
fn mission_of(
    library: &mut data::path_lookup::Library,
    name: Option<&str>,
    game: pooh::Game,
    variant: u8,
) -> Option<Mission> {
    let mode = match variant {
        0 => pooh::Mode::First,
        1 => pooh::Mode::Story,
        _ => pooh::Mode::Free,
    };
    let bytes = library.read(&format!("msn/us/{}.bar", name?)).ok()?;
    let (_, rec) = minigame::data_entries(&bytes)
        .ok()?
        .into_iter()
        .find(|(t, _)| *t == 2)?;
    let rec = MissionRecord::read(rec).ok()?;
    Some(Mission::new(game, mode, &rec))
}

/// Hunny Slider (`Ti::MGHachimitsu`, po07): the slide along the course's
/// records, Sora placed on each record's path node with his lateral offset.
struct Slide {
    game: HunnySlider,
    tiaf: Tiaf,
    cache: NodeCache,
    /// Sora's lateral offset in the course frame (+0xe98).
    lateral: f32,
    /// Where Pooh (0x65e) and the sled (0x661) are drawn, game space.
    pooh: Option<[f32; 3]>,
    sled: Option<[f32; 3]>,
    over: bool,
}

/// FUN_140544690's walls (±600 from the course centre) less 30
/// (FUN_14054cf60) [O spec]; Pooh is kept 70 apart (40 + 30).
const SLIDE_WALL: f32 = 600.;
const SLIDE_POOH_GAP: f32 = 70.;
/// MGHachimitsuPo, drawn beside Sora, and the sled under him.
const SLIDE_POOH: u32 = 0x65e;
const SLIDE_SLED: u32 = 0x661;

fn load_slide(
    source: &data::probe_source::ProbeSource,
    variant: u8,
    mission: Option<&str>,
) -> Option<Slide> {
    let mut library = data::path_lookup::Library::open(source).ok()?;
    let bytes = library.read("minigame/po_07.bar").ok()?;
    let entries = minigame::data_entries(&bytes).ok()?;
    let t42: Vec<&[u8]> = entries
        .iter()
        .filter(|(t, _)| *t == 0x2a)
        .map(|(_, b)| *b)
        .collect();
    let mcf2 = Mcf2::read(t42.first()?).ok()?;
    let tuning: Vec<SliderTuning> = (0..mcf2.records.len())
        .filter_map(|r| SliderTuning::from_mcf2(&mcf2, r))
        .collect();
    let courses = pooh::formats::read_mpop(t42.get(1)?).ok()?;
    let tiaf = read_tiaf(t42.get(2)?).ok()?;
    // The slide needs its mission: the course clear is the mission's signal.
    let mission = mission_of(&mut library, mission, pooh::Game::HunnySlider, variant)?;
    let mut game = HunnySlider::new(mission, courses, tuning, 0, [0; 3]);
    game.begin(pooh::mission::ScoreRecord::default());
    let cache = NodeCache::new(&tiaf);
    Some(Slide {
        game,
        tiaf,
        cache,
        lateral: 0.,
        pooh: None,
        sled: None,
        over: false,
    })
}

fn load(
    source: &data::probe_source::ProbeSource,
    variant: u8,
    world: u8,
    area: u8,
    mission: Option<&str>,
) -> Option<Game8> {
    let mut library = data::path_lookup::Library::open(source).ok()?;
    let bytes = library.read("minigame/po_08.bar").ok()?;
    let entries = minigame::data_entries(&bytes).ok()?;
    let t42: Vec<&[u8]> = entries
        .iter()
        .filter(|(t, _)| *t == 0x2a)
        .map(|(_, b)| *b)
        .collect();
    let arg = usize::from(variant);
    let tuning = JumpTuning::from_record(t42.first()?.get(0x10..)?)?;
    let mgif = t42.get(1 + 2 * arg)?.to_vec();
    let groups = bb::read_msq2(t42.get(2 + 2 * arg)?)?;
    let prizes = [
        bb::read_mpz8(t42.get(9)?)?,
        bb::read_mpz8(t42.get(10)?)?,
        bb::read_mpz8(t42.get(11)?)?,
    ];
    let code = crate::area::world_code(world)?;
    let ard = library.read(&format!("ard/us/{code}{area:02}.ard")).ok()?;
    let player = Player::enter([0., 0., 0.], &tuning);
    let mut mission = mission_of(&mut library, mission, pooh::Game::BalloonBounce, variant);
    if let Some(m) = mission.as_mut() {
        m.begin(pooh::mission::ScoreRecord::default(), &mut Vec::new());
    }
    Some(Game8 {
        world: BounceWorld::new(tuning, prizes, u32::from(variant), 1),
        player,
        groups,
        mgif,
        ard,
        score: 0,
        mission,
        over: false,
    })
}

/// FUN_140558300: the MGIF row of a spawn group's entity (the group name's
/// two digits and the entity's index in the group).
fn mgif_row(mgif: &[u8], name: [u8; 4], index: usize) -> Option<&[u8]> {
    let n = u32::from_le_bytes(mgif.get(8..12)?.try_into().ok()?) as usize;
    (0..n).find_map(|i| {
        let r = mgif.get(16 + 32 * i..48 + 32 * i)?;
        let idx = u16::from_le_bytes([r[4], r[5]]) as usize;
        (r[2] == name[2] && r[3] == name[3] && idx == index).then_some(r)
    })
}

/// FUN_1405537c0 → FUN_1403a5230: the named spawn sets' balloons.
fn spawn(game: &mut Game8, names: &[[u8; 4]]) -> usize {
    let Ok(table) = data::bar::read_bar(&game.ard) else {
        return 0;
    };
    let mut made = 0;
    for name in names {
        let Some(e) = table
            .entries
            .iter()
            .find(|e| e.entry_type == 12 && e.name_bytes == *name)
        else {
            continue;
        };
        let Some(bytes) = usize::try_from(e.offset)
            .ok()
            .and_then(|o| game.ard.get(o..o + e.size as usize))
        else {
            continue;
        };
        let Ok(set) = data::ard::spawn_set(bytes) else {
            continue;
        };
        for p in &set.points {
            for (i, ent) in p.entities.iter().enumerate() {
                let Some(kind) = bb::balloon_kind(ent.object) else {
                    continue;
                };
                let Some(row) = mgif_row(&game.mgif, *name, i).and_then(BalloonRow::from_mgif)
                else {
                    continue;
                };
                let b = Balloon::new(
                    kind,
                    row,
                    ent.position,
                    ent.rotation[1],
                    None,
                    None,
                    &game.world.tuning,
                );
                game.world.balloons.push(b);
                made += 1;
            }
        }
    }
    made
}

pub fn tick(
    mut pooh: ResMut<Pooh>,
    mut game: ResMut<Game>,
    area: Option<Res<AreaRes>>,
    gallery: Res<enemy_gallery::EnemyGallery>,
    mut rig: ResMut<CameraRig>,
) {
    let tick = game.tick;
    let start = minigame_room::current()
        .filter(|(s, _)| matches!(s.game, minigame::Game::Jump | minigame::Game::Hachimitsu));
    let Some((start, started)) = start else {
        pooh.game = None;
        pooh.slide = None;
        pooh.built_for = None;
        ACTIVE.store(false, Ordering::Relaxed);
        if let Ok(mut o) = OFFER.lock() {
            *o = None;
        }
        return;
    };
    let Some(area) = area else { return };
    if start.game == minigame::Game::Hachimitsu {
        slide_tick(
            &mut pooh, &mut game, &area, &gallery, &mut rig, start, started,
        );
        return;
    }
    if pooh.built_for != Some(started) {
        pooh.built_for = Some(started);
        let name = area
            .current
            .state
            .setup
            .missions
            .first()
            .map(|(_, n)| n.clone());
        pooh.game = load(
            &gallery.source,
            start.variant,
            area.current.world,
            area.current.area,
            name.as_deref(),
        );
        game.event(
            serde_json::json!({"event":"balloon_bounce_start","tick":tick,
            "variant":start.variant,"loaded":pooh.game.is_some(),
            "mission":pooh.game.as_ref().is_some_and(|g| g.mission.is_some())}),
        );
    }
    let Some(g) = pooh.game.as_mut() else { return };
    if g.over {
        ACTIVE.store(false, Ordering::Relaxed);
        if let Ok(mut o) = OFFER.lock() {
            *o = None;
        }
        return;
    }
    ACTIVE.store(true, Ordering::Relaxed);
    let [x, y, magnitude] = controller::analog(game.pad_data.left);
    let stick = if tour() {
        [((tick as f32) * 0.02).sin(), 0.]
    } else {
        let v = Vec2::new(x, -y).normalize_or_zero() * magnitude;
        [v.x, v.y]
    };
    let bounce = TAKEN.swap(false, Ordering::Relaxed);
    let input = PlayerInput { stick, bounce };
    let mut events = g.player.step(&input, &mut g.world);
    // The wave schedule (MGJump's task, FUN_1405468b0).
    let names = g
        .world
        .mg
        .seq
        .step(&g.groups, g.world.mg.combo, &g.world.tuning);
    if !names.is_empty() {
        let made = spawn(g, &names);
        let shown: Vec<String> = names
            .iter()
            .map(|n| String::from_utf8_lossy(n).into_owned())
            .collect();
        game.event(serde_json::json!({"event":"balloon_wave","tick":tick,
            "groups":shown,"balloons":made}));
    }
    events.extend(g.world.step_objects());
    let mut offer = None;
    let mut removed = Vec::new();
    let mut mission_events = Vec::new();
    if let Some(m) = g.mission.as_mut() {
        m.tick(1, &mut mission_events);
    }
    for e in events {
        match e {
            ObjEvent::Offer(c) => {
                offer = Some(c as u16);
                if tour() && c == Command::Bounce {
                    TAKEN.store(true, Ordering::Relaxed);
                }
            }
            ObjEvent::Motion {
                who: Who::Player,
                motion,
                blend,
            } => {
                let gm = &mut *game;
                let played = gm.sora.player.capture_motion(motion, blend, &gm.clips);
                if !played {
                    game.event(
                        serde_json::json!({"event":"balloon_bounce_motion","tick":tick,
                        "motion":motion,"played":false}),
                    );
                }
            }
            ObjEvent::Score { counter, delta } => {
                g.score += delta;
                if let Some(m) = g.mission.as_mut() {
                    m.add(counter, delta, &mut mission_events);
                }
                game.event(
                    serde_json::json!({"event":"balloon_bounce_score","tick":tick,
                    "counter":counter,"delta":delta,"score":g.score}),
                );
            }
            ObjEvent::Signal(s) => game.mission_signals.push((s, 0)),
            ObjEvent::Combo(c) => g.world.mg.combo = c,
            ObjEvent::Remove(Who::Object(n)) => removed.push(n),
            ObjEvent::Prizes(p) => {
                game.event(
                    serde_json::json!({"event":"balloon_bounce_prizes","tick":tick,
                    "count":p.len()}),
                );
            }
            _ => {}
        }
    }
    // The mission's script rules: clear or fail ends the game.
    if let Some(m) = g.mission.as_mut() {
        m.drain(&mut mission_events);
    }
    for e in mission_events {
        match e {
            pooh::Event::MissionComplete | pooh::Event::MissionFailed => {
                g.over = true;
                game.event(serde_json::json!({"event":"balloon_bounce_end","tick":tick,
                    "outcome":format!("{e:?}"),"score":g.score}));
            }
            pooh::Event::Counter { number, value } => {
                game.event(
                    serde_json::json!({"event":"balloon_bounce_counter","tick":tick,
                    "counter":number,"value":value}),
                );
            }
            _ => {}
        }
    }
    removed.sort_unstable();
    removed.dedup();
    for n in removed.into_iter().rev() {
        if n < g.world.balloons.len() {
            g.world.balloons.remove(n);
        }
    }
    if let Ok(mut o) = OFFER.lock() {
        *o = offer;
    }
    game.sora.player.position = from_world(g.player.pos).to_array();
    // The game's camera (FUN_140546c80): ctor fov 0.27925 [I: a half
    // angle], 1900 back.
    let (eye, look) = bb::camera(g.player.pos, g.world.mg.ramp, &g.world.tuning);
    rig.extra_view = Some(boss::OverlayView {
        eye: from_world(eye),
        target: from_world(look),
        roll: 0.,
        fov: 2. * 0.279_25,
        collision: false,
    });
}

/// Hunny Slider: the slide moves on its MCF2 speed along the MPOP records;
/// each frame the course's TIAF nodes are evaluated at the slide position
/// (FUN_140558410), the record's course node sub 1 is the camera
/// (FUN_140543e00) and sub 2 the frame Sora's lateral offset is placed in
/// (FUN_140543ca0 -> FUN_140544be0).
fn slide_tick(
    pooh: &mut Pooh,
    game: &mut Game,
    area: &AreaRes,
    gallery: &enemy_gallery::EnemyGallery,
    rig: &mut CameraRig,
    start: minigame::Start,
    started: u64,
) {
    let tick = game.tick;
    if pooh.built_for != Some(started) {
        pooh.built_for = Some(started);
        let name = area
            .current
            .state
            .setup
            .missions
            .first()
            .map(|(_, n)| n.clone());
        pooh.slide = load_slide(&gallery.source, start.variant, name.as_deref());
        game.event(serde_json::json!({"event":"hunny_slider_start","tick":tick,
            "variant":start.variant,"loaded":pooh.slide.is_some()}));
    }
    let Some(s) = pooh.slide.as_mut() else { return };
    if s.over {
        ACTIVE.store(false, Ordering::Relaxed);
        return;
    }
    ACTIVE.store(true, Ordering::Relaxed);
    let [x, y, magnitude] = controller::analog(game.pad_data.left);
    let side = if tour() {
        ((tick as f32) * 0.03).sin()
    } else {
        (Vec2::new(x, -y).normalize_or_zero() * magnitude).x
    };
    let course_before = s.game.index;
    let mut events = s.game.step(&SliderInput {
        frames: 1,
        ..SliderInput::default()
    });
    s.game.mission.drain(&mut events);
    for e in events {
        match e {
            pooh::Event::MissionComplete | pooh::Event::MissionFailed => {
                s.over = true;
                game.event(serde_json::json!({"event":"hunny_slider_end","tick":tick,
                    "outcome":format!("{e:?}"),"course":s.game.index,"pos":s.game.pos}));
            }
            pooh::Event::Course(i) => {
                game.event(
                    serde_json::json!({"event":"hunny_slider_course","tick":tick,
                    "record":i,"course":s.game.courses.get(i).map(|c| c.course)}),
                );
            }
            pooh::Event::Segment { kind, arg, frames } => {
                game.event(
                    serde_json::json!({"event":"hunny_slider_segment","tick":tick,
                    "kind":kind,"arg":arg,"frames":frames}),
                );
            }
            pooh::Event::Signal { signal, arg } => game.mission_signals.push((signal, arg)),
            _ => {}
        }
    }
    if s.game.index != course_before {
        s.lateral = 0.;
    }
    let Some(course) = s.game.courses.get(s.game.index).map(|c| c.course) else {
        return;
    };
    s.cache.evaluate(&s.tiaf, s.game.pos);
    // [I] Sora's sideways speed comes from the engine's own movement
    // (mode 3, FUN_14054c8c0 adds his x speed); the stick's 8 per frame is
    // a stand-in until that path is traced. The walls are the ±600 ray
    // casts' distances (FUN_140544690) without the casts.
    let (left, right) = (-SLIDE_WALL + 30., SLIDE_WALL - 30.);
    s.lateral = (s.lateral + side * 8.).clamp(left, right - SLIDE_POOH_GAP);
    let pooh_lateral = s.lateral + SLIDE_POOH_GAP;
    if let Some(frame) = s.cache.world(&s.tiaf, course, 2) {
        let here = transform_point(&frame, [s.lateral, 0., 0.]);
        game.sora.player.position = from_world(here).to_array();
        // FUN_1403b6420 with the frame's z column, as the ride's pose.
        game.sora.player.yaw = frame[2][0].atan2(frame[2][2]);
        s.pooh = Some(transform_point(&frame, [pooh_lateral, 0., 0.]));
        s.sled = Some(here);
    }
    if let Some(camera) = s.cache.world(&s.tiaf, course, 1) {
        // MGHachimitsu +0x68 = 60 degrees (FUN_140543f70), set with
        // FUN_14019dde0 as the escape's camera.
        rig.extra_view = Some(minigame_room::view(&camera, minigame_room::vertical(60.)));
    }
}

/// Draws the balloons where the game has them.
#[allow(clippy::too_many_arguments)]
pub fn present(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut pooh: ResMut<Pooh>,
    gallery: Res<enemy_gallery::EnemyGallery>,
    root: Option<Res<SceneRoot>>,
    mut parts: Query<(Entity, &BalloonPart, &mut Transform)>,
) {
    let Some(root) = root else { return };
    // (object entry, game-space position) of each drawn object.
    let mut balloons: Vec<(u32, [f32; 3])> = pooh
        .game
        .as_ref()
        .map(|g| {
            g.world
                .balloons
                .iter()
                .map(|b| {
                    (
                        [0x666, 0x665, 0x664, 0x667][usize::from(b.kind).min(3)],
                        b.pos,
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    if let Some(s) = pooh.slide.as_ref() {
        balloons.extend(s.pooh.map(|p| (SLIDE_POOH, p)));
        balloons.extend(s.sled.map(|p| (SLIDE_SLED, p)));
    }
    let mut drawn = vec![false; balloons.len()];
    for (entity, part, mut transform) in &mut parts {
        match balloons.get(part.0) {
            Some(&(object, pos)) if object == part.1 => {
                transform.translation = from_world(pos);
                drawn[part.0] = true;
            }
            _ => commands.entity(entity).despawn(),
        }
    }
    for (i, &(object, pos)) in balloons.iter().enumerate() {
        if drawn[i] {
            continue;
        }
        let Some(model) = pooh
            .models
            .entry(object)
            .or_insert_with(|| carpet_room::object_model(&gallery.source, object).map(Arc::new))
            .clone()
        else {
            continue;
        };
        let holder = commands
            .spawn((
                RoomPart,
                BalloonPart(i, object),
                ChildOf(root.0),
                Transform::from_translation(from_world(pos)),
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
