//! Space Paranoids' Light Cycle race in the room: the turn prompt task
//! (FUN_14040c4e0's block, updated by FUN_14040c640) fed by the area's type-7
//! zones, and its `tr_cy.2ld` arrows (FUN_140563050). The race's start is the
//! mission's kind-1 start event (boss.rs `Mission::start_event`), played
//! while the rider holds motion 0x2c (150 frames, which ends with the event).
use super::room_area::{RoomPart, SceneRoot};
use super::room_spawn::spawn_model;
use super::room_state::{Game, Hud};
use super::{carpet_room, enemy_gallery, skateboard_room};
use bevy::prelude::*;
use std::sync::Arc;
use visual::area_fog::FogMaterial;

/// Pad bits of the turn buttons in field mode: L1/L2 and R1/R2.
const TURN_LEFT: u64 = 0x4_0000_0000;
const TURN_RIGHT: u64 = 0x8_0000_0000;

/// PRTY record 54 as ACTION_LIGHTCYCLE caches it (DAT_142af7bc8): the run
/// speed (+4) the enemy riders' push and FUN_140421940 read, and +0x28,
/// the speed share they keep. Set when the room reads the rider's record.
static TUNING: std::sync::Mutex<Option<player::light_cycle::Tuning>> = std::sync::Mutex::new(None);

pub fn set_tuning(t: player::light_cycle::Tuning) {
    if let Ok(mut g) = TUNING.lock() {
        *g = Some(t);
    }
}

/// (run speed, kept share) for the enemy riders; zeros before the record
/// is read.
pub fn tuning() -> (f32, f32) {
    TUNING
        .lock()
        .ok()
        .and_then(|g| *g)
        .map_or((0., 0.), |t| (t.run, t.object_keep))
}

/// FUN_140563050's sheet: `file/us/tr_cy.2ld`, sequence `tr_c`.
pub fn sheet(source: &data::probe_source::ProbeSource) -> Option<visual::hud::Sheet> {
    let library = data::path_lookup::Library::open(source).ok()?;
    let found = library.find("file/us/tr_cy.2ld")?;
    visual::hud::load(source, found.index, found.ordinal, found.name_hash, b"tr_c")
        .map_err(|e| eprintln!("tr_cy.2ld: {e}"))
        .ok()
}

/// [Test] The turns `KH2RW_CYCLE_TURN` has taken.
static TURNS_TAKEN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// FUN_14040c640 for one frame, after the zones asked (FUN_14040c550). A
/// taken side is the rider's obj+0xe18, which TRPLAYER slot 4 turns by.
///
/// `KH2RW_CYCLE_TURN=left|right|arrow[,...]` [Test] takes each offered
/// turn that way: the nth turn the nth entry, the last entry after that.
/// `arrow` takes the side the prompt offers (left when it offers both).
pub fn prompt_tick(game: &mut Game) {
    if game.sora.player.cycle_tuning.is_none() {
        game.world_signals.cycle_prompt = Default::default();
        TURNS_TAKEN.store(0, std::sync::atomic::Ordering::Relaxed);
        return;
    }
    super::story_fights::hangs_back(game);
    let tour = visual::env::var("KH2RW_CYCLE_TURN")
        .or(super::story_fights::turns())
        .map(str::to_owned);
    let offered = game.world_signals.cycle_prompt.request & 2 != 0;
    let mask = game.world_signals.cycle_prompt.mask;
    let (mut left, mut right) = (
        game.input_queues.pad.pressed & TURN_LEFT != 0,
        game.input_queues.pad.pressed & TURN_RIGHT != 0,
    );
    if offered && game.world_signals.cycle_prompt.state == 2 {
        let n = TURNS_TAKEN.load(std::sync::atomic::Ordering::Relaxed);
        let pick = tour.as_deref().and_then(|t| {
            let list: Vec<&str> = t.split(',').map(str::trim).collect();
            list.get(n).or(list.last()).copied()
        });
        match pick {
            Some("left") => left = true,
            Some("right") => right = true,
            Some("arrow") if mask == 2 => right = true,
            Some("arrow") => left = true,
            _ => {}
        }
    }
    let free = player::light_cycle::prompt_free(game.sora.player.motion_id(&game.clips));
    let before = game.world_signals.cycle_prompt.state;
    let (plays, taken) = game.world_signals.cycle_prompt.update(left, right, free);
    if let Some(side) = taken {
        game.sora.player.cycle.turn = Some(side);
        TURNS_TAKEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    if before != game.world_signals.cycle_prompt.state || taken.is_some() {
        let tick = game.tick;
        let state = game.world_signals.cycle_prompt.state;
        game.event(
            serde_json::json!({"event":"cycle_prompt","tick":tick,"state":state,
            "mask":mask,"taken":taken.map(|s| format!("{s:?}"))}),
        );
    }
    game.world_signals.cycle_prompt_plays.extend(plays);
}

/// The arrows: made when a Light Cycle mission's sheet is loaded, then each
/// frame the task's plays and one step of both sprites.
pub fn hud_update(game: &mut Game, hud: &mut Hud) {
    let plays = std::mem::take(&mut game.world_signals.cycle_prompt_plays);
    let Some(sheet) = game.mission.as_ref().and_then(|m| m.cycle_sheet.clone()) else {
        hud.cycle_prompt = None;
        return;
    };
    let (sheet, prompt) = match &mut hud.cycle_prompt {
        Some(p) => p,
        slot => {
            let Some(p) = visual::cycle_prompt::CyclePrompt::new(&sheet.sequence) else {
                return;
            };
            slot.insert((sheet, p))
        }
    };
    for (side, n) in plays {
        prompt.play(&sheet.sequence, side, n);
    }
    prompt.update(&sheet.sequence);
}

/// F_TR140, the cycle TRPLAYER's init makes and carries (FUN_140402fe0:
/// FUN_1403b4110(0x654), attached with FUN_1403d9fe0(child, obj, 0x4002, 0)).
pub const CYCLE_BODY: u32 = 0x654;

/// The cycle body's model, read once.
#[derive(Resource, Default)]
pub struct CycleBody {
    model: Option<Option<Arc<skateboard_room::PosedModel>>>,
}

/// A drawn cycle body.
#[derive(Component)]
pub struct CycleBodyPart;

/// Draws the cycle body under the rider while he rides. [I] The body sits
/// at the rider's origin and facing, posed in its set's first motion; the
/// exe appends its motion controller to the rider's (FUN_1403c8e90) so it
/// plays the rider's motion numbers, which this does not.
#[allow(clippy::too_many_arguments)]
pub fn present(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut body: ResMut<CycleBody>,
    game: Res<Game>,
    gallery: Res<enemy_gallery::EnemyGallery>,
    root: Option<Res<SceneRoot>>,
    mut parts: Query<(&mut Transform, &mut Visibility), With<CycleBodyPart>>,
) {
    let Some(root) = root else { return };
    let riding = game.sora.player.cycle_tuning.is_some();
    let at = Vec3::from_array(game.sora.player.position);
    let q = Quat::from_rotation_y(game.sora.player.yaw);
    let mut shown = false;
    for (mut transform, mut visibility) in &mut parts {
        shown = true;
        if riding {
            *transform = Transform::from_translation(at).with_rotation(q);
            *visibility = Visibility::Inherited;
        } else {
            *visibility = Visibility::Hidden;
        }
    }
    if shown || !riding {
        return;
    }
    if body.model.is_none() {
        // Its set keeps motions in variant slots as the rider's does
        // (motion 0 at slot 2), so the pose is the rider's riding motion's.
        let model = skateboard_room::posed_model(&gallery.source, "F_TR140", "F_TR140", 2)
            .or_else(|| carpet_room::object_model(&gallery.source, CYCLE_BODY))
            .map(Arc::new);
        eprintln!(
            "light cycle body F_TR140: {}",
            model.as_ref().map_or("not loaded".to_owned(), |m| format!(
                "{} bones",
                m.pose.len()
            ))
        );
        body.model = Some(model);
    }
    let Some(model) = body.model.clone().flatten() else {
        return;
    };
    let holder = commands
        .spawn((
            RoomPart,
            CycleBodyPart,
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
