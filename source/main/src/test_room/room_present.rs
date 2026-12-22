//! Presenting the simulated state each frame (`present`), the frame's end
//! (`finish`: captures, autoplay exit) and frame statistics.

use super::clip_poses::{keyblade_bones, keyblade_pose};
use super::extension::hooks;
use super::room_area::AreaRes;
use super::room_input::{AUTOPLAY_WARMUP_FRAMES, POSE_JUMP_LOG};
use super::room_music::MusicRes;
use super::room_spawn::world_matrices;
use super::room_state::{
    CollisionOverlay, Game, SoraPart, SoraRoot, WeaponOnly, WeaponPart, WeaponRoot,
};
use super::screen_compose::Compose;
use super::{enemy_gallery, enemy_tour, party_camp_tour, summon};
use bevy::app::AppExit;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use std::fs::OpenOptions;
use std::time::Instant;

/// Frame pacing for the run log: one record per 600 frames (mean, worst
/// and frames over 20 ms) and one per frame slower than 50 ms.
#[derive(Resource)]
pub struct FrameStats {
    pub started: Instant,
    pub first_frame: bool,
    pub frames: u32,
    pub sum: f64,
    pub worst: f64,
    pub slow: u32,
    /// This window's frame times (ms), for its 1% low and 99th percentile.
    pub times: Vec<f64>,
}

pub fn frame_stats(
    time: Res<Time<Real>>,
    mut stats: ResMut<FrameStats>,
    mut game: ResMut<Game>,
    area: Option<Res<AreaRes>>,
) {
    if !stats.first_frame {
        stats.first_frame = true;
        let ms = stats.started.elapsed().as_secs_f64() * 1e3;
        eprintln!("First frame {ms:.0} ms after start.");
        game.event(serde_json::json!({"event":"first_frame","ms":ms}));
        return;
    }
    let ms = time.delta_secs_f64() * 1e3;
    let tick = game.tick;
    if ms > 50. {
        let stage = area
            .as_ref()
            .and_then(|a| a.transition.as_ref())
            .map(|t| format!("{:?}", t.stage));
        game.event(serde_json::json!({"event":"hitch","tick":tick,"ms":ms,"transition":stage}));
    }
    stats.frames += 1;
    stats.sum += ms;
    stats.worst = stats.worst.max(ms);
    stats.slow += u32::from(ms > 20.);
    stats.times.push(ms);
    if stats.frames == 600 {
        let mean = stats.sum / 600.;
        // The 1% low (the slowest 1% of frames' mean, as FPS) and the 99th
        // percentile frame time.
        let mut sorted = std::mem::take(&mut stats.times);
        sorted.sort_by(f64::total_cmp);
        let slowest = &sorted[sorted.len() - sorted.len().div_ceil(100)..];
        let low = 1e3 / (slowest.iter().sum::<f64>() / slowest.len() as f64);
        let p99 = sorted[(sorted.len() - 1) * 99 / 100];
        game.event(
            serde_json::json!({"event":"frame_stats","tick":tick,"mean_ms":mean,
            "worst_ms":stats.worst,"over_20ms":stats.slow,"fps":1e3 / mean,
            "low_1pct_fps":low,"p99_ms":p99}),
        );
        stats.frames = 0;
        stats.sum = 0.;
        stats.worst = 0.;
        stats.slow = 0;
    }
}

/// Where Sora stands (position and turn, as bits) while his feet are placed.
pub type Stand = Option<([u32; 3], [u32; 4])>;

/// Sora's skinned target pose, its joints and its (kit, clip, frame, and
/// where he stands when his feet are placed on the ground).
pub type ShownTarget = Option<(
    (usize, usize, usize, bool, Stand),
    ShownShape,
    Option<Vec<data::motion_eval::World>>,
    Vec<data::motion_eval::ChainTop>,
)>;

/// A kept target pose: its vertices, or its bones' matrices for a body
/// skinned on the GPU.
pub enum ShownShape {
    Vertices(Vec<Vec3>),
    Bones(Vec<Mat4>),
}

/// `present`'s system parameters.
#[derive(SystemParam)]
pub struct PresentParams<'w, 's> {
    fixed: Res<'w, Time<Fixed>>,
    virt: Res<'w, Time<Virtual>>,
    game: ResMut<'w, Game>,
    roots: Query<'w, 's, &'static mut Transform, (With<SoraRoot>, Without<WeaponRoot>)>,
    hands: Query<'w, 's, (&'static mut Transform, &'static mut Visibility), WeaponOnly>,
    parts: Query<'w, 's, (&'static SoraPart, &'static Mesh3d)>,
    weapon_parts: Query<'w, 's, (Entity, &'static WeaponPart, &'static Mesh3d)>,
    skins: Query<'w, 's, &'static mut visual::skin::SkinPose, With<SoraRoot>>,
    weapon_skins: Query<'w, 's, &'static mut visual::skin::SkinPose, WeaponOnly>,
    meshes: ResMut<'w, Assets<Mesh>>,
    shown_target: Local<'s, ShownTarget>,
}

// Bevy systems take each resource as a parameter.
pub fn present(params: PresentParams) {
    let PresentParams {
        fixed,
        virt,
        mut game,
        mut roots,
        mut hands,
        parts,
        weapon_parts,
        mut skins,
        mut weapon_skins,
        mut meshes,
        mut shown_target,
    } = params;
    if (hooks().draws_soras)(&game) {
        return;
    }
    let action = game.sora.player.action;
    let started = game.hit_state.action_started;
    let previous = game.pose_display.shown_action;
    if game.pose_display.shown_action != Some((action, started)) {
        if game.pose_display.shown_action.is_some() {
            game.pose_display.blend_from = Some((
                game.display.clone(),
                game.body_display.display_hand,
                game.hit_state.action_started,
            ));
            // (`display_bones` is written again below before anything reads it.)
            game.pose_display.blend_from_bones =
                std::mem::take(&mut game.pose_display.display_bones);
            game.pose_display.blend_from_joints =
                std::mem::take(&mut game.pose_display.display_joints);
            game.pose_display.blend_from_chains =
                std::mem::take(&mut game.pose_display.display_chains);
        }
        game.pose_display.shown_action = Some((action, started));
    }
    let frame = game.sora.player.motion_frame(&game.clips) as usize;
    let clip = game.poses[&game.sora.player.pose_key()];
    let skin = game.clip_poses[clip].skin.clone();
    // Skinned on the GPU, the pose is its bones' matrices; the vertices are
    // made only for the unattended logs.
    let gpu = game.body_display.sora_skinned;
    // `KH2RW_NO_POSE_LOG` leaves them out, for cost comparisons.
    let logging = game.unattended.autoplay.is_some() && !visual::env::is_set("KH2RW_NO_POSE_LOG");
    let vertices_of = |bones: &[Mat4]| -> Vec<Vec3> {
        let rows: Vec<[[f32; 4]; 4]> = bones.iter().map(Mat4::to_cols_array_2d).collect();
        skin.as_ref()
            .and_then(|s| s.skinning.positions_with(&rows).ok())
            .map(|p| p.into_iter().map(Vec3::from_array).collect())
            .unwrap_or_default()
    };
    // His feet on the ground (FUN_1403c8070's table, FUN_1401d3b80): each
    // leg chain's target through his placement onto the map's foot
    // polygons, from the middle joint's length above it to the foot's
    // height below it, kept that height above the hit. Skinned on the GPU
    // only: the other path shows baked or raw frames.
    // `KH2RW_NO_FOOT_IK=1` leaves the feet as the motion has them.
    let at = Vec3::from_array(game.sora.player.position);
    let turn = (hooks().sora_turn)(&game.sora);
    let grounded = gpu
        && !visual::env::is_set("KH2RW_NO_FOOT_IK")
        && matches!(game.world, super::room_area::RoomWorld::Map(_));
    if visual::env::is_set("KH2RW_FOOT_LOG") && game.tick % 120 == 0 {
        let polygons = match &game.world {
            super::room_area::RoomWorld::Map(w) => Some(w.foot_polygons()),
            super::room_area::RoomWorld::Triangles(_) => None,
        };
        eprintln!(
            "{}",
            serde_json::json!({"event":"sora_feet_state","tick":game.tick,"skinned":gpu,
            "foot_polygons":polygons,
            "feet":game.clip_poses[clip].skin.as_ref().map(|s| s.feet.len())})
        );
    }
    let placed_feet = std::cell::Cell::new(0u32);
    let world = &game.world;
    let place = |foot: &data::motion_eval::Foot, target: Vec3, shin: f32| {
        let scene = at + turn * target;
        let above = scene + Vec3::Y * shin;
        let reach = if foot.down { shin + foot.offset } else { 0. };
        let below = scene - Vec3::Y * (foot.offset + reach);
        let hit = Vec3::from_array(world.foot_hit(above.to_array(), below.to_array())?);
        placed_feet.set(placed_feet.get() + 1);
        Some(turn.inverse() * (hit + Vec3::Y * foot.offset - at))
    };
    // The skinned target is kept while the kit, clip and frame stay (the
    // pose changes once per tick; frames between ticks reuse it), and, with
    // his feet placed, while he stands where he stood.
    let stand = grounded.then(|| {
        (
            at.to_array().map(f32::to_bits),
            turn.to_array().map(f32::to_bits),
        )
    });
    let key = (game.clip_poses.as_ptr() as usize, clip, frame, gpu, stand);
    if shown_target.as_ref().is_none_or(|(k, ..)| *k != key) {
        let (shape, joints, chains) = if gpu {
            let (bones, joints, chains) =
                game.clip_poses[clip].bones_with_chains_on(frame, grounded.then_some(&place as _));
            if visual::env::is_set("KH2RW_FOOT_LOG") && grounded {
                eprintln!(
                    "{}",
                    serde_json::json!({"event":"sora_feet","tick":game.tick,
                    "on_ground":placed_feet.get()})
                );
            }
            (ShownShape::Bones(bones), joints, chains)
        } else {
            let (vertices, joints, chains) = game.clip_poses[clip].posed_with_chains(frame);
            (ShownShape::Vertices(vertices), joints, chains)
        };
        *shown_target = Some((key, shape, joints, chains));
    }
    let (_, target, target_joints, target_chains) =
        shown_target.as_ref().expect("target pose kept");
    // The bones go into last frame's buffer (it is written back below).
    let mut bones = std::mem::take(&mut game.pose_display.display_bones);
    bones.clear();
    let target = match target {
        ShownShape::Vertices(v) => v.clone(),
        ShownShape::Bones(b) => {
            bones.extend_from_slice(b);
            if logging { vertices_of(b) } else { Vec::new() }
        }
    };
    // Unattended runs log how far each switch of action moves the shown
    // pose when it is not blended (the first frame of the new motion
    // against the pose left behind).
    let switched = if game.unattended.autoplay.is_some()
        && let Some((from, _)) = previous
        && previous != Some((action, started))
        && game.display.len() == target.len()
    {
        let jump = target
            .iter()
            .zip(&game.display)
            .map(|(a, b)| a.distance(*b))
            .fold(0f32, f32::max);
        Some((format!("{from:?}"), jump, game.pose_display.display_frame))
    } else {
        None
    };
    let mut display = target;
    let weapons = &game.clip_poses[clip].weapon;
    let mut hand = Transform::from_matrix(weapons[frame.min(weapons.len() - 1)]);
    // Crossfade measured in simulation ticks (plus the fixed-step overstep),
    // applied to the body and the Keyblade alike. The reference starts a
    // blend's clock at 2 and counts one tick before the first shown frame
    // (FUN_1403c8a40, FUN_1403c6740), and takes durations of 2 or less as no
    // blend; the weight is that clock over the duration.
    // Into last frame's buffers (written back below).
    let mut shown_joints = std::mem::take(&mut game.pose_display.display_joints);
    shown_joints.clear();
    if let Some(joints) = target_joints {
        shown_joints.extend_from_slice(joints);
    }
    let mut shown_chains = std::mem::take(&mut game.pose_display.display_chains);
    shown_chains.clone_from(target_chains);
    if let Some((from, from_hand, start)) = &game.pose_display.blend_from {
        // A held clock (an unattended capture) shows the tick itself.
        let overstep = if virt.is_paused() {
            0.
        } else {
            fixed.overstep_fraction()
        };
        let elapsed = (game.tick - start) as f32 + overstep;
        let blend = game.sora.player.blend;
        let weight = if blend > 2. {
            ((elapsed + 3.) / blend).clamp(0., 1.)
        } else {
            1.
        };
        if weight >= 1. {
            game.pose_display.blend_from = None;
            game.pose_display.blend_from_joints.clear();
            game.pose_display.blend_from_chains.clear();
            game.pose_display.blend_from_bones.clear();
        } else if let (Some(skin), Some(to)) = (&skin, target_joints)
            && game.pose_display.blend_from_joints.len() == to.len()
            && let Ok(pose) = {
                shown_joints = data::motion_eval::blend_poses_with_chains(
                    &skin.parents,
                    &skin.helpers,
                    &data::motion_eval::ChainBlend {
                        lengths: &skin.lengths,
                        from: &game.pose_display.blend_from_chains,
                        to: target_chains,
                        // No Sora motion carries an attachment list (T1098's
                        // count).
                        attach_from: &[],
                        attach_to: &[],
                    },
                    &game.pose_display.blend_from_joints,
                    to,
                    weight,
                );
                shown_chains.clear();
                if gpu {
                    Ok(None)
                } else {
                    skin.skinning.pose_from_worlds(&shown_joints).map(Some)
                }
            }
        {
            // Joint by joint, as the reference blends (FUN_1401c3a30 with
            // FUN_1401c3970, FUN_1401c6150 for helper joints and
            // FUN_1401c57b0 re-solving the IK chains): the body's joints
            // turn between the two poses instead of the skinned points
            // sliding past each other.
            match pose {
                Some(pose) => {
                    display = pose
                        .position_bits
                        .iter()
                        .map(|p| Vec3::from_array(p.map(f32::from_bits)))
                        .collect();
                    if let Some(m) = pose.matrix_bits.get(skin.weapon_joint) {
                        hand =
                            Transform::from_matrix(Mat4::from_cols_array(&m.map(f32::from_bits)));
                    }
                }
                None => {
                    bones = world_matrices(&shown_joints, skin.skinning.bones.len());
                    if let Some(m) = bones.get(skin.weapon_joint) {
                        hand = Transform::from_matrix(*m);
                    }
                    if logging {
                        display = vertices_of(&bones);
                    }
                }
            }
        } else {
            if gpu {
                // Each vertex follows one bone, so its point between the
                // two poses is its bone's matrix between them.
                if game.pose_display.blend_from_bones.len() == bones.len() {
                    for (b, f) in bones.iter_mut().zip(&game.pose_display.blend_from_bones) {
                        *b = *f + (*b - *f) * weight;
                    }
                }
                if logging {
                    display = vertices_of(&bones);
                }
            } else {
                for (d, f) in display.iter_mut().zip(from) {
                    *d = f.lerp(*d, weight);
                }
            }
            hand = Transform {
                translation: from_hand.translation.lerp(hand.translation, weight),
                rotation: from_hand.rotation.slerp(hand.rotation, weight),
                scale: from_hand.scale.lerp(hand.scale, weight),
            };
            shown_joints.clear();
            shown_chains.clear();
        }
    }
    // Stitch's limit re-attaches the Keyblades at bone code 0x4000 (Sora's
    // own frame, FUN_1401c9d60 -> FUN_1403b50f0, no hand bone and no flip):
    // the captured weapon pose is drawn in his root's space.
    if summon::sora_camera_pose(&game).is_some() {
        hand = Transform::IDENTITY;
    }
    game.pose_display.display_joints = shown_joints;
    game.pose_display.display_chains = shown_chains;
    game.body_display.display_hand = hand;
    if let Ok((mut transform, mut visibility)) = hands.single_mut() {
        *transform = hand;
        // FUN_1403efa60's state, kept by `keyblade_tick`; a code mod may
        // hide it (`player_hide_weapon`).
        *visibility = if game.sora.player.weapon.shown && !crate::mods::code::hides_weapon() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    if gpu {
        if let Ok(mut pose) = skins.single_mut()
            && pose.matrices.len() == bones.len()
            && pose.matrices != bones
        {
            pose.matrices.copy_from_slice(&bones);
        }
    } else {
        for (part, handle) in &parts {
            let positions = game.body_display.part_indices[part.0]
                .iter()
                .map(|&i| display[i as usize].to_array());
            visual::room::set_positions(&mut meshes, &handle.0, positions);
        }
    }
    if let Some((from, jump, from_frame)) = switched {
        let (tick, blend) = (game.tick, game.sora.player.blend);
        game.event(serde_json::json!({"event":"pose_switch","tick":tick,"from":from,
            "to":format!("{action:?}"),"jump":jump,"blend":blend,"from_frame":from_frame,"frame":frame}));
    }
    // Unattended runs log every sudden change of the shown pose, with the
    // action, its frame and the blend, to find abrupt motion ends.
    if game.unattended.autoplay.is_some() && game.display.len() == display.len() {
        let jump = display
            .iter()
            .zip(&game.display)
            .map(|(a, b)| a.distance(*b))
            .fold(0f32, f32::max);
        if jump > POSE_JUMP_LOG {
            let (tick, frame, blend) = (game.tick, frame, game.sora.player.blend);
            game.event(
                serde_json::json!({"event":"pose_jump","tick":tick,"action":format!("{action:?}"),
                "frame":frame,"jump":jump,"blend":blend}),
            );
        }
    }
    game.display = display;
    game.pose_display.display_bones = bones;
    game.pose_display.display_frame = frame;
    // The Keyblade's own motion (key chain and blade) at the same frame:
    // its bones' matrices when it is skinned on the GPU, else its vertices.
    if game.body_display.weapon_skinned {
        if let Some(bones) = keyblade_bones(&game, clip, frame)
            && let Ok(mut pose) = weapon_skins.single_mut()
            && pose.matrices.len() == bones.len()
            && pose.matrices != bones
        {
            // Its parts sort by their posed bounds, as the CPU path's
            // rewritten vertices did.
            for (entity, part, handle) in &weapon_parts {
                visual::mesh_upload::centre(
                    handle.0.id(),
                    entity,
                    visual::skin::posed_centre(
                        &game.body_display.weapon_indices[part.0],
                        &game.body_display.weapon_rigid,
                        &bones,
                    ),
                );
            }
            pose.matrices = bones;
        }
    } else if let Some(pose) = keyblade_pose(&game, clip, frame) {
        for (_, part, handle) in &weapon_parts {
            let positions = game.body_display.weapon_indices[part.0]
                .iter()
                .map(|&i| pose[i as usize].to_array());
            visual::room::set_positions(&mut meshes, &handle.0, positions);
        }
    }
    if let Ok(mut root) = roots.single_mut() {
        root.translation = Vec3::from_array(game.sora.player.position);
        root.rotation = (hooks().sora_turn)(&game.sora);
        // Stitch's limit draws Sora in camera space (FUN_1403cbfc0 with
        // Stitch's second matrix).
        if let Some((at, turn)) = summon::sora_camera_pose(&game) {
            root.translation = at;
            root.rotation = turn;
        }
    }
}

/// `finish`'s system parameters.
#[derive(SystemParam)]
pub struct FinishParams<'w, 's> {
    commands: Commands<'w, 's>,
    keys: Res<'w, ButtonInput<KeyCode>>,
    overlay: Query<'w, 's, &'static mut Visibility, With<CollisionOverlay>>,
    game: ResMut<'w, Game>,
    time: ResMut<'w, Time<Virtual>>,
    closed: MessageReader<'w, 's, bevy::window::WindowCloseRequested>,
    exit: MessageWriter<'w, AppExit>,
    music: Option<Res<'w, MusicRes>>,
    compose: Option<Res<'w, Compose>>,
    gallery: Res<'w, enemy_gallery::EnemyGallery>,
    game_settings: Option<Res<'w, crate::game_settings::GameSettings>>,
    area: Option<Res<'w, AreaRes>>,
}

/// Whether the field's screen is black now: a jump's fade has closed (a
/// door to another world, a load) or the field's own fade holds black.
fn screen_black(game: &Game, area: Option<&AreaRes>) -> bool {
    use visual::fade::State;
    game.screen_state.screen_fade.state == State::Held
        || area
            .and_then(|a| a.transition.as_ref())
            .is_some_and(|t| t.fade.state == State::Held)
}

// Bevy systems take each resource as a parameter.
pub fn finish(params: FinishParams) {
    let FinishParams {
        mut commands,
        keys,
        mut overlay,
        mut game,
        mut time,
        mut closed,
        mut exit,
        music,
        compose,
        gallery,
        game_settings,
        area,
    } = params;
    // Unattended runs warm up once the music decodes have finished (they
    // compete with the first pipeline compiles).
    let music_ready = music.is_none_or(|m| {
        m.pending
            .iter()
            .flatten()
            .all(|slot| slot.lock().map_or(true, |r| r.is_some()))
    });
    let settled = compose.is_none_or(|c| c.stable_frames >= AUTOPLAY_WARMUP_FRAMES);
    if music_ready && settled {
        game.unattended.rendered_frames += 1;
    }
    if game.unattended.autoplay.is_some()
        && time.is_paused()
        && !game.unattended.capture_pending
        && game.unattended.rendered_frames >= AUTOPLAY_WARMUP_FRAMES
    {
        time.unpause();
    }
    // (A test faster than real time keeps one picture a room.)
    if audio::test_pace::on() && game.unattended.captures_taken > 0 {
        game.unattended.captures_taken = game.unattended.captures.len();
    }
    if let Some(dir) = game.unattended.autoplay.clone()
        && !game.unattended.capture_pending
        && let Some(&at) = game.unattended.captures.get(game.unattended.captures_taken)
        && game.tick >= at
    {
        game.unattended.capture_pending = true;
        // Hold simulation time so the capture shows exactly this tick.
        time.pause();
        let index = game.unattended.captures_taken;
        let path = dir.join(format!("test-room-{index:02}.png"));
        let action = format!("{:?}", game.sora.player.action);
        let tick = game.tick;
        commands.spawn(Screenshot::primary_window()).observe(
            move |event: On<ScreenshotCaptured>,
                  game: Option<ResMut<Game>>,
                  mut time: ResMut<Time<Virtual>>| {
                // A capture asked for just before the room handed over (a
                // chain test's next part) lands after the room is gone.
                let Some(mut game) = game else {
                    return;
                };
                let image = event
                    .image
                    .clone()
                    .try_into_dynamic()
                    .expect("test room capture");
                let luma = image.to_luma8();
                let (low, high) = luma.pixels().fold((u8::MAX, u8::MIN), |(l, h), p| {
                    (l.min(p.0[0]), h.max(p.0[0]))
                });
                let uniform = high.saturating_sub(low) < 8;
                if uniform {
                    game.unattended.autoplay_failed = true;
                }
                // A minimized window captures as 1x1 transparent, not as a
                // rendered black frame.
                let size = [image.width(), image.height()];
                let mut file = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&path)
                    .expect("new private capture");
                image
                    .write_to(&mut file, image::ImageFormat::Png)
                    .expect("capture encode");
                file.sync_all().expect("capture flush");
                game.unattended.capture_pending = false;
                game.unattended.captures_taken += 1;
                time.unpause();
                game.event(
                    serde_json::json!({"event":"capture","index":index,"tick":tick,"action":action,
                    "luma_range":[low,high],"uniform":uniform,"size":size}),
                );
            },
        );
    }
    if keys.just_pressed(KeyCode::F1) {
        game.unattended.show_collision = !game.unattended.show_collision;
    }
    // F1 and the debug menu's View tab both switch the overlay.
    if let Ok(mut visibility) = overlay.single_mut() {
        visibility.set_if_neq(if game.unattended.show_collision {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
    }
    let autoplay_done = game.unattended.autoplay.is_some()
        && game.tick >= game.unattended.autoplay_end
        && game.unattended.captures_taken == game.unattended.captures.len();
    if autoplay_done && game.unattended.exit_code.is_none() && game.tours.enemy {
        let pass = gallery.actors.len() == enemy_tour::MODELS.len()
            && gallery
                .actors
                .iter()
                .zip(enemy_tour::MODELS)
                .all(|(a, model)| {
                    gallery.catalog.entries[a.entry].model_name == *model
                        && a.error.is_none()
                        && a.motion_choice.is_some()
                });
        game.unattended.autoplay_failed |= !pass;
        game.event(serde_json::json!({"event":"enemy_tour_verdict","pass":pass,
            "actors":gallery.actors.iter().map(|a| serde_json::json!({"id":a.id,
                "model":gallery.catalog.entries[a.entry].model_name,
                "object_id":gallery.catalog.entries[a.entry].object_id,
                "motion_choice":a.motion_choice,"frame":a.frame,"error":a.error})).collect::<Vec<_>>(),
            "installed_comparison":"NOT RUN"}));
    }
    // The badge and journal tours (their Sora has the unattended run's extra
    // ability) have no ability verdict.
    if autoplay_done
        && game.unattended.exit_code.is_none()
        && !game.tours.badge
        && !game.tours.journal
        && let Some(tour) = &game.ability_tour
    {
        let expected = game
            .sora_record
            .ability_source
            .build(&tour.expected_slots, &game.sora_record.equipment);
        let pass = game.sora.player.abilities == expected;
        game.unattended.autoplay_failed |= !pass;
        let verdict = serde_json::json!({"event":"ability_tour_verdict","pass":pass,
            "growth":game.sora.player.abilities.growth,"ground_combo":game.sora.player.abilities.ground_combo,
            "air_combo":game.sora.player.abilities.air_combo,"finishers":game.sora.player.abilities.finishers});
        game.event(verdict);
    }
    if autoplay_done && game.unattended.exit_code.is_none() && game.tours.party_camp {
        let pass = game
            .party
            .iter()
            .find(|m| m.kind.character == 2)
            .is_some_and(|m| party_camp_tour::donald_passes(&m.save));
        game.unattended.autoplay_failed |= !pass;
        game.event(serde_json::json!({"event":"party_camp_verdict","pass":pass}));
    }
    let window_closed = closed.read().count() > 0;
    // Esc opens the Game Settings overlay (`game_settings`); its Quit Game
    // leaves, as on PC.
    let quit = match &game_settings {
        Some(g) => g.quit,
        None => keys.just_pressed(KeyCode::Escape),
    };
    if quit || window_closed || autoplay_done || game.limits.limit.is_some_and(|n| game.tick >= n) {
        // A chain test's hand-over (`KH2RW_CHAIN`, e.g. the last fight into
        // the ending) ends the tour as a success so the next part starts.
        let handed_over = crate::save_files::chain_test() && crate::host::next_pending();
        let code = if game.unattended.autoplay.is_some()
            && (!autoplay_done || game.unattended.autoplay_failed)
            && !handed_over
        {
            1
        } else {
            0
        };
        if game.unattended.exit_code.is_none() {
            // Leaving from a black screen: the hand-over needs no fade-out
            // of its own (`crate::host`).
            if code == 0 && screen_black(&game, area.as_deref()) {
                crate::loading_screen::hold(true);
            }
            game.unattended.exit_code = Some(code);
            let tick = game.tick;
            game.event(serde_json::json!({"event":"exit","tick":tick,"code":code,"window_closed":window_closed}));
            exit.write(if code == 0 {
                AppExit::Success
            } else {
                AppExit::Error(std::num::NonZeroU8::new(code).unwrap())
            });
        }
    }
}
