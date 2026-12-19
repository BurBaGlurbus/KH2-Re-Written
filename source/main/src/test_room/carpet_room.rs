//! Agrabah's magic carpet in the field (issue #170): while Sora is the
//! carpet body P_EX100_AL_CARPET (objentry 0x4ff), his spawn and reset
//! (FUN_1403d6470, FUN_1403d4bd0) put him in `YS::ACTION_CARPET` (state 10)
//! and `minigame::agrabah::carpet` moves him: the hover ride with its boost
//! after aligned running, and the jump back down to the height he rode at.
//! The body comes from the place (`memt`) or the debug Outfits page
//! (AL_CARPET).
//!
//! The ride's numbers are the install's: the carpet body's PRTY record (its
//! objentry +0x4e; +0x00 walk, +0x08 jump, +0x24 boost, +0x28 / +0x2c
//! inertia and drag) and 03system `sstm` (+0x18..+0x20 the blow, +0xac..+0xb8
//! the boost). Stand-ins [I]: the stick's request length is the walk speed
//! below 0.8 of the stick and the run speed above (FUN_1403a8fa0), the jump
//! arc is the board's (rise sqrt(2h/g)).
//!
//! A blow while riding (reaction class 4) is the carpet's own: FUN_140409d30
//! sends any state with flag bit 5 (CARPET, CARPETJUMP, CARPETBLOW) to
//! ACTION_CARPETBLOW (0x15). The blow's velocity is the one the hit gives
//! (FUN_1403d2fe0 case 4: KB1 up and KB2 along the hit, else `sstm`
//! BlowUp / BlowSpeed). Sora flies with it, braked, and lands back on the
//! ride at the height he rode at.
use super::room_area::{AreaRes, RoomPart, RoomWorld, SceneRoot, from_world, to_world};
use super::room_load::bar_entry;
use super::room_spawn::spawn_model;
use super::room_state::{CameraRig, Game};
use super::{drive_room, enemy_gallery, minigame_room, skateboard_room};
use bevy::prelude::*;
use data::objentry;
use minigame::agrabah::carpet::{
    self, Arc as JumpArc, CarpetSstm, RideEvent, RideParams, Rider, State,
};
use player::actor_physics;
use std::collections::HashMap;
use std::sync::Arc;
use visual::area_fog::FogMaterial;
use visual::controller;

/// The carpet body's objentry id.
pub const CARPET_BODY: u32 = 0x4ff;
/// Field logical pad bit for Jump (pad mode 1, `read_pad`).
const JUMP_BIT: u64 = 0x100;
/// FUN_1403a8fa0: the stick share from which the request is the run speed.
const RUN_SHARE: f32 = 0.8;

/// `KH2RW_CARPET_TOUR=1` (unattended): Sora wears the carpet body at tick 5,
/// the stick pushes forward from 120 and Jump goes at 300. [Tour setup.]
fn tour() -> bool {
    visual::env::is_set("KH2RW_CARPET_TOUR")
}

#[derive(Resource, Default)]
pub struct Carpet {
    /// The install's numbers, read once.
    tuning: Option<Option<(RideParams, CarpetSstm, f32)>>,
    rider: Option<Rider>,
    /// The floor normal of the last move (engine frame).
    normal: [f32; 3],
    /// The ride motion playing: FUN_1403c6dc0 leaves a playing motion be.
    motion: Option<u32>,
    /// The carpet models by objentry, read once.
    models: HashMap<u32, Option<Arc<skateboard_room::PosedModel>>>,
    /// Where the field carpet object stood last (scene frame), for its
    /// follow while Sora is airborne.
    place: Option<Vec3>,
    /// The placed carpet object whose motion was asked for.
    asked: Option<u64>,
    /// Where the ride put Sora last tick (scene frame): a place set since
    /// by someone else (a boss's `obj_set_pos` as it grabs him) is where
    /// the ride goes on from.
    put: Option<[f32; 3]>,
}

static RIDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Sora rides the carpet: the field's own movement leaves the pad alone.
pub fn riding() -> bool {
    RIDING.load(std::sync::atomic::Ordering::Relaxed)
}

/// The ride's action (`player_class::action`, 0xff off the carpet).
static ACTION: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0xff);

/// A blow taken while riding, in the rider's frame (`blown`).
static BLOW: std::sync::Mutex<Option<[f32; 3]>> = std::sync::Mutex::new(None);

/// FUN_140409d30 for a rider: a class-4 hit's blow becomes CARPETBLOW at the
/// next carpet tick. Called with every hit Sora takes; a hit that is not a
/// blow, or Sora off the carpet, leaves it alone.
pub fn blown(hit: &player::Hit, sstm: &actor_physics::Sstm) {
    if !riding() || player::combat::reaction_class(hit.reaction) != 4 {
        return;
    }
    // FUN_1403d2fe0 case 4, as `player::Controller::react` builds it.
    let (up, side) = if player::combat::reaction_class(hit.original) == 4
        && (hit.knockback[0] != 0 || hit.knockback[1] != 0)
    {
        (hit.knockback[0] as f32, hit.knockback[1] as f32)
    } else {
        (sstm.blow_up, sstm.blow_speed)
    };
    let [x, z] = hit.direction;
    let v = to_world([x * side, up, z * side]);
    if let Ok(mut b) = BLOW.lock() {
        *b = Some(v);
    }
}

/// Sora's action while he rides: ACTION_CARPET (10), CARPETJUMP (0x14) or
/// CARPETBLOW (0x15).
pub fn action() -> Option<u8> {
    let a = ACTION.load(std::sync::atomic::Ordering::Relaxed);
    (a != 0xff).then_some(a)
}

fn set_action(a: Option<u8>) {
    ACTION.store(a.unwrap_or(0xff), std::sync::atomic::Ordering::Relaxed);
}

fn f32_word(words: &[u32; 13], i: usize) -> f32 {
    f32::from_bits(words[i])
}

/// The carpet body's PRTY record and the `sstm` fields the carpet reads.
fn tuning(source: &data::probe_source::ProbeSource) -> Option<(RideParams, CarpetSstm, f32)> {
    let mut library = data::path_lookup::Library::open(source).ok()?;
    let system = library.read("03system.bin").ok()?;
    let pref = bar_entry(&system, b"pref").ok()?;
    let sstm_bytes = bar_entry(pref, b"sstm").ok()?;
    let at = u32::from_le_bytes(sstm_bytes.get(4..8)?.try_into().ok()?) as usize;
    let record = sstm_bytes.get(at..)?;
    let sstm = CarpetSstm::read(record)?;
    let fall_max = actor_physics::Sstm::read(record)?.fall_max;
    let objects = objentry::read(&library.read("00objentry.bin").ok()?).ok()?;
    let body = objects.iter().find(|o| o.object_id == CARPET_BODY)?;
    let prty = data::party_records::read_prty(bar_entry(pref, b"prty").ok()?).ok()?;
    let offset = actor_physics::prty_offset(&prty.offsets, i32::from(body.neo_moveset as i16))?;
    let words = prty
        .records
        .iter()
        .find(|r| r.offset == offset && !r.overlaps_table)?
        .words;
    let params = RideParams {
        walk: f32_word(&words, 0),
        fall_max,
        boost_speed: f32_word(&words, 9),
        inertia: f32_word(&words, 10),
        drag: f32_word(&words, 11),
    };
    Some((params, sstm, f32_word(&words, 2)))
}

pub fn tick(
    mut carpet: ResMut<Carpet>,
    mut game: ResMut<Game>,
    area: Option<Res<AreaRes>>,
    gallery: Res<enemy_gallery::EnemyGallery>,
    rig: Res<CameraRig>,
) {
    let tick = game.tick;
    if tour() && tick == 5 {
        drive_room::set_outfit(&mut game, Some(CARPET_BODY));
    }
    // The tour's blow: the test room's debug blow (an enemy's reaction 4).
    if tour() && tick == 420 {
        game.unattended.debug_blow = true;
    }
    let wearing = game
        .drive
        .as_ref()
        .is_some_and(|d| d.outfit == Some(CARPET_BODY));
    if !wearing || area.as_deref().is_some_and(|a| a.transition.is_some()) {
        if carpet.rider.take().is_some() {
            game.event(serde_json::json!({"event":"carpet_off","tick":tick}));
        }
        RIDING.store(false, std::sync::atomic::Ordering::Relaxed);
        set_action(None);
        game.sora.player.ride_held = false;
        carpet.put = None;
        return;
    }
    if carpet.tuning.is_none() {
        let t = tuning(&gallery.source);
        game.event(serde_json::json!({"event":"carpet_tuning","tick":tick,
            "read":t.is_some(),"params":format!("{:?}", t.map(|t| t.0))}));
        carpet.tuning = Some(t);
    }
    let Some(Some((params, sstm, jump))) = carpet.tuning else {
        return;
    };
    RIDING.store(true, std::sync::atomic::Ordering::Relaxed);
    let carpet = &mut *carpet;
    let rider = carpet.rider.get_or_insert_with(|| {
        // FUN_1403d6470: state 10 at the body's spawn.
        Rider::new(to_world(game.sora.player.position))
    });
    // The ride's mode moves him; the motion he plays (a capture too) does
    // not (`player::Controller::ride_held`).
    game.sora.player.ride_held = true;
    // A script placed him (Jafar's grab, `obj_set_pos` on Sora): the mode
    // goes on from there, as FUN_140422fd0's rider reads his own place.
    if carpet.put.is_some_and(|p| p != game.sora.player.position) {
        rider.pos = to_world(game.sora.player.position);
    }
    if let Some(v) = BLOW.lock().ok().and_then(|mut b| b.take()) {
        // ACTION_CARPETBLOW enter (FUN_140423cd0 + FUN_1404228b0): the hover
        // height is kept from the ride, the speed floor from the blow.
        rider.vel = v;
        rider.start_blow(&sstm);
        carpet.motion = None;
        game.event(serde_json::json!({"event":"carpet_blow","tick":tick,
            "velocity":v,"hover_y":rider.hover_y}));
    }
    // The stick on the camera's ground plane (game space: x, -z).
    let [x, y, magnitude] = controller::analog(game.input_queues.pad_data.left);
    let stick = if tour() {
        Vec2::new(0., if tick >= 120 { 1. } else { 0. })
    } else {
        Vec2::new(x, -y).normalize_or_zero() * magnitude
    };
    let eye = from_world(rig.camera.eye);
    let look_at = from_world(rig.camera.look_at);
    let forward = (look_at - eye).xz().normalize_or(Vec2::NEG_Y);
    let right = Vec2::new(-forward.y, forward.x);
    let d = forward * stick.y + right * stick.x;
    let share = d.length();
    let speed = if share <= 0. {
        0.
    } else if share >= RUN_SHARE {
        game.params.run_speed.max(params.walk)
    } else {
        params.walk
    };
    let dir = d.normalize_or_zero();
    rider.wish = [dir.x, 0., -dir.y, speed];
    let facing = [game.sora.player.yaw.sin(), 0., -game.sora.player.yaw.cos()];
    let jump_pressed = game.input_queues.pad.pressed & JUMP_BIT != 0 || tour() && tick == 300;
    let mut events = Vec::new();
    let world = &game.world;
    let floor_y = player::World::floor(
        world,
        game.sora.player.position[0],
        game.sora.player.position[2],
        game.sora.player.position[1],
    )
    .map_or(f32::MAX, |f| -f);
    let mv = match rider.state {
        State::Ride => {
            if jump_pressed {
                // ACTION_CARPETJUMP (0x14): the ordinary jump from the ride.
                let rise = (2. * jump / carpet::GRAVITY).sqrt();
                rider.start_jump(JumpArc {
                    t: 0.,
                    peak: rise,
                    base: 0.,
                    height: -jump,
                });
                events.push(RideEvent::Motion(carpet::MOTION_RIDE));
                [0.; 3]
            } else {
                events.extend(rider.ride_tick(&sstm, &params, [0.; 3], facing, 1.));
                rider.ride_move(&sstm, &params, 1.)
            }
        }
        State::Jump => {
            let (mv, ev) = rider.jump_move(&params, floor_y, 1.);
            events.extend(ev);
            mv
        }
        State::Blow => {
            let (mv, ev) = rider.blow_move(&sstm, &params, floor_y, 1.);
            events.extend(ev);
            mv
        }
    };
    // The move goes through the map solver (FUN_1403b9090) in the air: the
    // carpet holds its height over the ground.
    if let RoomWorld::Map(map) = world {
        let from = from_world(rider.pos);
        let to = from_world([
            rider.pos[0] + mv[0],
            rider.pos[1] + mv[1],
            rider.pos[2] + mv[2],
        ]);
        let (feet, _, normal) = map.body_move(
            &crate::area::SORA_BODY,
            from.to_array(),
            (to - from).to_array(),
            true,
            carpet.normal,
            None,
        );
        carpet.normal = normal;
        rider.pos = to_world(feet);
    } else {
        rider.pos = [
            rider.pos[0] + mv[0],
            rider.pos[1] + mv[1],
            rider.pos[2] + mv[2],
        ];
    }
    let state = rider.state;
    set_action(Some(match state {
        State::Ride => player::player_class::action::CARPET,
        State::Jump => player::player_class::action::CARPET_JUMP,
        State::Blow => player::player_class::action::CARPET_BLOW,
    }));
    let pos = rider.pos;
    let h = Vec2::new(rider.vel[0], rider.vel[2]);
    game.sora.player.position = from_world(pos).to_array();
    carpet.put = Some(game.sora.player.position);
    if h.length() > 0.5 {
        game.sora.player.yaw = h.x.atan2(-h.y);
    }
    let g = &mut *game;
    let mut g_motion = carpet.motion;
    for e in events {
        match e {
            RideEvent::Motion(m) => {
                if g_motion == Some(m) {
                    continue;
                }
                g_motion = Some(m);
                let played = g
                    .sora
                    .player
                    .capture_motion(m as u16, carpet::MOTION_BLEND, &g.clips);
                g.event(serde_json::json!({"event":"carpet_motion","tick":tick,
                    "motion":m,"played":played,"state":format!("{state:?}")}));
            }
            other => g.event(serde_json::json!({"event":"carpet_event","tick":tick,
                "what":format!("{other:?}")})),
        }
    }
    carpet.motion = g_motion;
}

/// The escape's carpet object (`AL14_CARPET`, objentry 0x5ea, its state
/// 0x19) and the field's (`N_AL010_BTL`, 0x168, CARPETOBJ 0x13).
const ESCAPE_CARPET: u32 = 0x5ea;
const FIELD_CARPET: u32 = 0x168;

/// The field carpet object (`N_AL010_BTL`, objentry 0x168): it has no
/// script of its own and no collision table, yet it is an object of the
/// room the bosses' scripts find (`obj_search_by_entry` 360), grab
/// (`obj_attach`) and set back in its idle mode (6:62).
pub fn is_field_carpet(object_id: u32) -> bool {
    object_id == FIELD_CARPET
}

/// A drawn carpet model, with the objentry it shows.
#[derive(Component)]
pub struct CarpetPart(u32);

/// An object's model by objentry, posed in its set's first motion.
pub fn object_model(
    source: &data::probe_source::ProbeSource,
    object: u32,
) -> Option<skateboard_room::PosedModel> {
    let mut library = data::path_lookup::Library::open(source).ok()?;
    let objects = objentry::read(&library.read("00objentry.bin").ok()?).ok()?;
    let o = objects.iter().find(|o| o.object_id == object)?;
    let name = |b: &[u8]| {
        String::from_utf8_lossy(b)
            .trim_end_matches('\0')
            .to_string()
    };
    // Posed in its first motion slot that holds one (Balloon Bounce's
    // Tigger and Roo have only slots 3..5).
    let (model, set) = (name(&o.model_name), name(&o.animation_name));
    (0..8).find_map(|slot| skateboard_room::posed_model(source, &model, &set, slot))
}

/// Draws the carpet: at the escape's carpet node while the Ruins escape
/// runs, under Sora while he rides the field carpet.
///
/// The field carpet is the object `N_AL010_BTL` (part id 0x1390), which its
/// class (FUN_140406940, FUN_140406630 / FUN_140406a40) keeps in physics
/// mode 0x13 (CARPETOBJ, FUN_140422fd0): on Sora (FUN_1403b6760: his place
/// and turn) while he rides, and while he is airborne (FUN_1403ba9a0: the
/// carpet's jump and blow) on his x and z and turn, but never higher than
/// it already is. A set that places that object (al05's Jafar fight) has it
/// as a room actor: that actor is the one moved, not a second model.
#[allow(clippy::too_many_arguments)]
pub fn present(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut carpet: ResMut<Carpet>,
    game: Res<Game>,
    mut gallery: ResMut<enemy_gallery::EnemyGallery>,
    root: Option<Res<SceneRoot>>,
    mut parts: Query<(&CarpetPart, &mut Transform, &mut Visibility)>,
    minigames: Res<minigame_room::MinigameLink>,
) {
    let Some(root) = root else { return };
    let wanted = if let Some((pos, rot)) = minigames.escape_carpet() {
        // The exe's frame to the scene's: a half turn about x.
        let q = Quat::from_xyzw(rot[0], -rot[1], -rot[2], rot[3]);
        Some((ESCAPE_CARPET, from_world(pos), q))
    } else if let Some(rider) = &carpet.rider {
        let sora = Vec3::from_array(game.sora.player.position);
        let airborne = matches!(rider.state, State::Jump | State::Blow);
        let at = match carpet.place {
            Some(p) if airborne => Vec3::new(sora.x, p.y.min(sora.y), sora.z),
            _ => sora,
        };
        carpet.place = Some(at);
        Some((
            FIELD_CARPET,
            at,
            Quat::from_rotation_y(game.sora.player.yaw),
        ))
    } else {
        carpet.place = None;
        None
    };
    // The placed carpet object, when the set made one.
    let placed = gallery.actors.iter().position(|a| {
        a.spawn_serial != 0 && gallery.catalog.entries[a.entry].object_id == FIELD_CARPET
    });
    let wanted = match (wanted, placed) {
        (Some((FIELD_CARPET, at, _)), Some(k)) => {
            let yaw = game.sora.player.yaw;
            let a = &mut gallery.actors[k];
            // As an object of the room: mode 0x13 holds it unless a grab
            // carries it (`obj_attach`, physics mode 3), and the battle
            // places the drawn actor from it.
            if let Some(super::enemy_battle::Brain::Script(s)) =
                a.battle.as_mut().map(|b| &mut b.brain)
            {
                if !s.attached() {
                    s.set_position(at.to_array());
                    s.set_yaw(yaw);
                }
                for (_, _, mut visibility) in &mut parts {
                    *visibility = Visibility::Hidden;
                }
                return;
            }
            a.position = at;
            a.yaw = yaw;
            a.looping = true;
            // Its motion 0 (Jafar's script restarts it there, `sysobj_motion_start`
            // 0 before 6:62); [I] the first slot the set holds, as the drawn
            // stand-in was posed.
            let (id, unset) = (a.id, a.motion_choice.is_none());
            let first = a
                .kind
                .motions
                .iter()
                .enumerate()
                .filter(|(_, m)| m.status.is_none())
                .min_by_key(|(_, m)| m.slot)
                .map(|(c, _)| c);
            if unset
                && carpet.asked != Some(id)
                && let Some(c) = first
            {
                carpet.asked = Some(id);
                // Asked through the selection, which is given back.
                let before = gallery.selected;
                gallery.select(id);
                gallery.queue_motion(c);
                gallery.selected = before;
            }
            None
        }
        (w, _) => w,
    };
    let mut shown = false;
    for (part, mut transform, mut visibility) in &mut parts {
        match wanted {
            Some((object, at, q)) if object == part.0 => {
                *transform = Transform::from_translation(at).with_rotation(q);
                *visibility = Visibility::Inherited;
                shown = true;
            }
            _ => *visibility = Visibility::Hidden,
        }
    }
    let Some((object, at, q)) = wanted else {
        return;
    };
    if shown {
        return;
    }
    let Some(model) = carpet
        .models
        .entry(object)
        .or_insert_with(|| object_model(&gallery.source, object).map(Arc::new))
        .clone()
    else {
        return;
    };
    let holder = commands
        .spawn((
            RoomPart,
            CarpetPart(object),
            ChildOf(root.0),
            Transform::from_translation(at).with_rotation(q),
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
