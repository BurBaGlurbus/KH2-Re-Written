//! A mod's own look for Sora (a character recipe's `look`): the skinned
//! model drawn under his root in place of his body parts, posed each frame
//! by the bones his body is shown with (`creator::look`). The Keyblade and
//! everything else about him are left as they are. [rewrite design: the
//! original reads only its own model format]
use super::{FogMaterial, Game, SoraPart, SoraRoot};

use bevy::prelude::*;
use std::sync::Arc;

/// The Shadow's rest matrices, when a mod gives it a look (set as the
/// test room's enemy is read).
static SHADOW_REST: std::sync::OnceLock<Vec<[f32; 16]>> = std::sync::OnceLock::new();

pub fn set_rest(rest: Vec<[f32; 16]>) {
    let _ = SHADOW_REST.set(rest);
}

/// A part of the enemy's look: its ordinal.
#[derive(Component)]
pub struct EnemyLookPart(usize);

/// The test room's enemy (the Shadow) drawn with a mod's own look, posed by
/// its motion's bones each frame.
#[allow(clippy::too_many_arguments)]
pub fn present_enemy(
    mut state: Local<State>,
    mut commands: Commands,
    mut game: ResMut<Game>,
    roots: Query<Entity, With<super::room_enemy::EnemyRoot>>,
    mut body: Query<&mut Visibility, With<super::room_enemy::EnemyPart>>,
    parts: Query<(&EnemyLookPart, &Mesh3d)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    if state.look.is_none() {
        let Some(rest) = SHADOW_REST.get() else {
            return;
        };
        state.look = Some(crate::mods::look("M_EX020").map(|(model, by_hand)| {
            let bind = creator::look::bind(&model, rest, &by_hand);
            (model, bind)
        }));
    }
    let Some(Some((model, bind))) = state.look.clone() else {
        return;
    };
    let (Ok(root), Some(rt)) = (roots.single(), game.enemy.as_ref()) else {
        return;
    };
    let e = &rt.enemy;
    let Some(clip) = rt.clips.0.get(&e.motion) else {
        return;
    };
    let Some(bones) = clip
        .look
        .get((e.motion_tick as usize).min(clip.look.len().saturating_sub(1)))
    else {
        return;
    };
    let posed = creator::look::pose(&model, &bind, bones);
    if state.root != Some(root) || parts.is_empty() {
        state.root = Some(root);
        let spawned = crate::imported_model::spawn_posable(
            &mut commands,
            &model,
            &posed,
            root,
            None,
            &mut meshes,
            &mut materials,
            &mut images,
        );
        for (n, e) in spawned.into_iter().enumerate() {
            commands.entity(e).insert(EnemyLookPart(n));
        }
        if !state.logged {
            state.logged = true;
            game.event(serde_json::json!({"event":"user_look","model":"M_EX020",
                "parts":model.parts.len(),"triangles":model.triangles(),"joints":bind.joints.len()}));
        }
        return;
    }
    for mut v in &mut body {
        if *v != Visibility::Hidden {
            *v = Visibility::Hidden;
        }
    }
    for (part, mesh) in &parts {
        if let (Some(positions), Some(mut m)) = (posed.get(part.0), meshes.get_mut(&mesh.0))
            && let Some(bevy::mesh::VertexAttributeValues::Float32x3(held)) =
                m.attribute_mut(Mesh::ATTRIBUTE_POSITION)
            && held.len() == positions.len()
            && held.as_slice() != positions.as_slice()
        {
            held.copy_from_slice(positions);
        }
    }
}

/// A part of the look: its ordinal.
#[derive(Component)]
pub struct LookPart(usize);

/// The look read from the mods, once (None: there is none), and the root
/// it was spawned under.
#[derive(Default)]
pub struct State {
    look: Option<Option<(Arc<creator::import::Imported>, creator::look::Bind)>>,
    root: Option<Entity>,
    logged: bool,
}

/// Spawns the look under Sora's root (again after his model is rebuilt),
/// hides his body parts and poses the look from the shown bones.
#[allow(clippy::too_many_arguments)]
pub fn present(
    mut state: Local<State>,
    mut commands: Commands,
    mut game: ResMut<Game>,
    roots: Query<Entity, With<SoraRoot>>,
    mut body: Query<&mut Visibility, (With<SoraPart>, Without<LookPart>)>,
    parts: Query<(&LookPart, &Mesh3d)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    if state.look.is_none() {
        let found = crate::mods::look("P_EX100").and_then(|(model, by_hand)| {
            let clip = *game.poses.values().next()?;
            let skin = game.clip_poses.get(clip)?.skin.clone()?;
            let rest: Vec<[f32; 16]> = skin
                .skinning
                .bind_pose(data::model_pose::PoseProfile::Legacy)
                .ok()?
                .matrix_bits
                .iter()
                .map(|m| m.map(f32::from_bits))
                .collect();
            let bind = creator::look::bind(&model, &rest, &by_hand);
            Some((model, bind))
        });
        state.look = Some(found);
    }
    let Some(Some((model, bind))) = state.look.clone() else {
        return;
    };
    let Ok(root) = roots.single() else {
        return;
    };
    // The shown bones: the GPU-skinned body's, else this frame's clip
    // frame (the CPU path keeps only vertices).
    let bones: Vec<[f32; 16]> = if game.pose_display.display_bones.is_empty() {
        let clip = game.poses[&game.sora.player.pose_key()];
        let frame = game.pose_display.display_frame;
        game.clip_poses[clip]
            .frame_bones(frame)
            .iter()
            .map(Mat4::to_cols_array)
            .collect()
    } else {
        game.pose_display
            .display_bones
            .iter()
            .map(Mat4::to_cols_array)
            .collect()
    };
    let posed = creator::look::pose(&model, &bind, &bones);
    if state.root != Some(root) || parts.is_empty() {
        state.root = Some(root);
        let spawned = crate::imported_model::spawn_posable(
            &mut commands,
            &model,
            &posed,
            root,
            None,
            &mut meshes,
            &mut materials,
            &mut images,
        );
        for (n, e) in spawned.into_iter().enumerate() {
            commands.entity(e).insert(LookPart(n));
        }
        if !state.logged {
            state.logged = true;
            let by = |how: creator::look::How| bind.joints.iter().filter(|j| j.how == how).count();
            game.event(serde_json::json!({"event":"user_look","model":"P_EX100",
                "parts":model.parts.len(),"triangles":model.triangles(),"joints":bind.joints.len(),
                "by_name":by(creator::look::How::ByName),"by_place":by(creator::look::How::ByPlace),
                "by_hand":by(creator::look::How::ByHand)}));
        }
        return;
    }
    for mut v in &mut body {
        if *v != Visibility::Hidden {
            *v = Visibility::Hidden;
        }
    }
    for (part, mesh) in &parts {
        if let (Some(positions), Some(mut m)) = (posed.get(part.0), meshes.get_mut(&mesh.0))
            && let Some(bevy::mesh::VertexAttributeValues::Float32x3(held)) =
                m.attribute_mut(Mesh::ATTRIBUTE_POSITION)
            && held.len() == positions.len()
            && held.as_slice() != positions.as_slice()
        {
            held.copy_from_slice(positions);
        }
    }
}
