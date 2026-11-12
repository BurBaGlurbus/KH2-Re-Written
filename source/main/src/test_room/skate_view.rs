//! The skateboard mode's tick, camera, board models and presentation.

use super::*;

/// The skateboard's fixed step: start a ride on the room's collision, step
/// the Skate 3 skater and put Sora where it is. An area change ends the ride.
pub fn skate_tick(
    mut skate: ResMut<crate::skate::Skate>,
    mut game: ResMut<Game>,
    area: Option<Res<AreaRes>>,
    audio: Option<Res<Audio>>,
) {
    // Skate 3's riding sounds play through the room's mixer.
    if let Some(change) = skate.take_stream_change()
        && let Some(output) = audio.as_ref().and_then(|a| a.output.as_ref())
        && let Ok(mut mixer) = output.mixer.lock()
    {
        mixer.set_stream(change);
    }
    if area.as_deref().is_some_and(|a| a.transition.is_some()) {
        if skate.riding() {
            skate.stop();
        }
        return;
    }
    if skate.wants_start() {
        let triangles = game.world.skate_triangles();
        let position = Vec3::from_array(game.sora.player.position);
        skate.start(&triangles, position, game.sora.player.yaw);
    }
    if let Some(ride) = skate.step() {
        game.sora.player.position = ride.position.to_array();
        game.sora.player.yaw = ride.yaw;
    }
}

/// Riding uses Skate 3's own gameplay camera in place of the follow camera.
pub fn skate_camera(
    mut skate: ResMut<crate::skate::Skate>,
    mut camera: Query<(&mut Transform, &mut Projection), CameraOnly>,
) {
    let Ok((mut transform, mut projection)) = camera.single_mut() else {
        return;
    };
    if let Projection::Perspective(p) = projection.as_mut() {
        skate.aspect = p.aspect_ratio;
        if let Some((view, fov)) = skate.camera() {
            *transform = view;
            p.fov = fov;
        }
    }
}

#[derive(Component)]
pub struct SkateBoard;

/// The optional skateboard's presentation (the Skate 3 score HUD).
pub struct SkatePlugins;

impl Plugin for SkatePlugins {
    fn build(&self, _app: &mut App) {
        #[cfg(feature = "skate3")]
        _app.add_plugins(crate::skate_hud::SkateHudPlugin);
    }
}

pub type BoardOnly = (With<SkateBoard>, Without<SoraRoot>);

/// Sora's skinning and the rider retarget built on his bind pose.
#[derive(Resource)]
pub struct SoraRig {
    pub skinning: data::model_pose::Skinning,
    pub rig: Option<crate::skate_rig::Rig>,
}

/// The skateboard's models: the equipped Keyblade's, read from the install
/// the first time it is ridden.
#[derive(Resource)]
pub struct BoardModels {
    pub keyblades: crate::keyblade_board::Keyblades,
    /// The room's own weapon model (the hand Keyblade's meshes serve it).
    pub hand: String,
    pub source: Arc<ProbeSource>,
    /// The Keyblades' shared idle motion (W_EX010.mset motion 0: every
    /// Keyblade model on the install uses that motion set), which swings the
    /// keychain.
    pub motion: Option<motion::SelectedMotion>,
    /// Model name -> the board model (None: unreadable).
    pub models: HashMap<String, Option<BoardModel>>,
    /// The model the spawned board shows.
    pub shown: Option<String>,
}

/// A Keyblade as the board: its model and its vertices for each 60 Hz frame
/// of the idle motion (one bind-pose frame without a usable motion).
pub struct BoardModel {
    pub model: model_inspection::InspectionModel,
    pub frames: Vec<Vec<Vec3>>,
    pub loop_start: usize,
    /// Its placement on the board frame and how far that raised it.
    pub placement: Transform,
    pub lift: f32,
}

/// The rider bone the board is drawn on (skate-sim's skeleton order).
pub const BOARD_BONE: usize = 25;

impl BoardModel {
    pub fn frame(&self, tick: u64) -> &[Vec3] {
        let n = self.frames.len() as u64;
        let i = if tick < n {
            tick
        } else {
            let start = (self.loop_start as u64).min(n - 1);
            start + (tick - start) % (n - start)
        };
        &self.frames[i as usize]
    }
}

/// One mesh of the board's Keyblade (its model part ordinal).
#[derive(Component)]
pub struct BoardPart(pub usize);

/// `obj/<name>.mdlx` from whichever index holds it, with its vertices in
/// its root joint's space (as the hand Keyblade's bind pose).
pub fn read_board_model(
    source: &ProbeSource,
    name: &str,
    idle: Option<&motion::SelectedMotion>,
) -> Result<BoardModel, Box<dyn std::error::Error>> {
    let hash = data::name_hash::of_path(&format!("obj/{name}.mdlx"));
    for (index, _) in validation::required_files()
        .into_iter()
        .filter(|(n, _)| n.ends_with(".hed"))
    {
        let checked = source.open_index(&index)?;
        let Some(ordinal) = checked
            .inventory
            .entries
            .iter()
            .position(|e| e.name_hash == hash)
        else {
            continue;
        };
        drop(checked);
        let mut models = model_inspection::read_model_at(source, &index, ordinal, hash)?;
        if models.is_empty() {
            break;
        }
        let model = models.remove(0);
        let pose = model.poses.first().ok_or("model pose absent")?;
        let root = pose.matrix_bits.first().map_or(Mat4::IDENTITY, |m| {
            Mat4::from_cols_array(&m.map(f32::from_bits))
        });
        let inverse = root.inverse();
        let points = pose
            .position_bits
            .iter()
            .map(|p| inverse.transform_point3(Vec3::from_array(p.map(f32::from_bits))))
            .collect();
        // The idle motion's frames, as the hand Keyblade's (its posed
        // vertices are in the grip joint's space).
        let animated = idle.and_then(|idle| {
            let (clip, key_start) = clip_for(idle).ok()?;
            let frames = (0..=clip.end)
                .map(|offset| {
                    let (pose, _) = model
                        .skinning
                        .sample_evaluated(&idle.motion, (key_start + offset) as f32)
                        .ok()?;
                    Some(
                        pose.position_bits
                            .iter()
                            .map(|p| Vec3::from_array(p.map(f32::from_bits)))
                            .collect::<Vec<_>>(),
                    )
                })
                .collect::<Option<Vec<_>>>()?;
            Some((frames, clip.loop_start as usize))
        });
        let (frames, loop_start) = animated.unwrap_or_else(|| {
            eprintln!("Keyblade board {name}: no idle motion, shown still");
            (vec![points], 0)
        });
        let (placement, lift) = crate::keyblade_board::deck_transform(&frames[0]);
        return Ok(BoardModel {
            model,
            frames,
            loop_start,
            placement,
            lift,
        });
    }
    Err(format!("obj/{name}.mdlx is not in the install").into())
}

/// Sora's root while skating, and his GPU pose when skinned there.
pub(super) type SkateRoot = (
    &'static mut Transform,
    Option<&'static mut visual::skin::SkinPose>,
);

/// Sora rides the Skate 3 rider's pose, and the Kingdom Key follows the
/// deck as the board.
// Bevy systems take each resource as a parameter.
#[allow(clippy::too_many_arguments)]
pub fn skate_present(
    mut commands: Commands,
    skate: Res<crate::skate::Skate>,
    game: Res<Game>,
    sora: Option<Res<SoraRig>>,
    mut roots: Query<SkateRoot, (With<SoraRoot>, Without<SkateBoard>)>,
    mut boards: Query<(Entity, &mut Transform), BoardOnly>,
    parts: Query<(&SoraPart, &Mesh3d)>,
    keyblade: Query<(&Mesh3d, &MeshMaterial3d<FogMaterial>), With<WeaponPart>>,
    mut hand: Query<&mut Visibility, (With<WeaponRoot>, Without<SkateBoard>)>,
    camp: Option<Res<CampRes>>,
    mut board_models: ResMut<BoardModels>,
    board_parts: Query<(&BoardPart, &Mesh3d)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut fog_materials: ResMut<Assets<FogMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(physics_deck) = skate.deck() else {
        for (entity, _) in &boards {
            commands.entity(entity).despawn();
        }
        board_models.shown = None;
        return;
    };
    // The equipped Keyblade is the board; an equipment change mid-ride
    // swaps it.
    let wanted = camp
        .as_deref()
        .and_then(|c| board_models.keyblades.model(c.equipment.weapon))
        .unwrap_or(&board_models.hand)
        .to_owned();
    if board_models.shown.as_deref() != Some(wanted.as_str()) {
        for (entity, _) in &boards {
            commands.entity(entity).despawn();
        }
    }
    // The Keyblade is the board, so it leaves Sora's hand.
    if let Ok(mut visibility) = hand.single_mut() {
        *visibility = Visibility::Hidden;
    }
    // The board is drawn where Skate 3 draws it: on the rider's animated
    // board bone (SKATEBOARD_ROOT, 25), which carries flips and shuvits; at
    // rest it coincides with the physics deck.
    let deck = skate
        .rider()
        .and_then(|(root, bones, rest)| {
            let (now, rest) = (bones.get(BOARD_BONE)?, rest.get(BOARD_BONE)?);
            let turn = now.to_scale_rotation_translation().1
                * rest.to_scale_rotation_translation().1.inverse();
            Some(Transform {
                translation: root.transform_point(now.w_axis.truncate()),
                rotation: (root.rotation * turn).normalize(),
                scale: Vec3::ONE,
            })
        })
        .unwrap_or(physics_deck);
    // How far the board was raised to clear the ground: Sora rises with it.
    let lift = board_models
        .models
        .get(&wanted)
        .and_then(Option::as_ref)
        .map_or(0., |b| b.lift);
    // With the rider retarget Sora takes the rider's root and pose;
    // otherwise he stands sideways on the deck in his current pose.
    let posed = sora.as_deref().and_then(|s| {
        let (root, bones, rest) = skate.rider()?;
        let matrices = s.rig.as_ref()?.pose(bones, rest)?;
        // A body skinned on the GPU takes the matrices themselves.
        if game.sora_skinned {
            return Some((*root, Vec::new(), matrices));
        }
        let rows: Vec<[[f32; 4]; 4]> = matrices.iter().map(Mat4::to_cols_array_2d).collect();
        let positions = s.skinning.positions_with(&rows).ok()?;
        Some((*root, positions, Vec::new()))
    });
    if let Ok((mut root, _)) = roots.single_mut() {
        match &posed {
            Some((rider, ..)) => {
                *root = *rider;
                root.translation += deck.rotation * Vec3::Y * lift;
            }
            None => {
                root.translation =
                    deck.translation + deck.rotation * Vec3::Y * crate::skate::DECK_TOP;
                root.rotation = deck.rotation * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
            }
        }
    }
    if let Some((_, _, matrices)) = &posed
        && game.sora_skinned
        && let Ok((_, Some(mut pose))) = roots.single_mut()
        && pose.matrices.len() == matrices.len()
    {
        pose.matrices.copy_from_slice(matrices);
    }
    if let Some((_, positions, _)) = &posed
        && !game.sora_skinned
    {
        for (part, handle) in &parts {
            let part_positions = game.part_indices[part.0]
                .iter()
                .filter_map(|&i| positions.get(i as usize).copied());
            visual::room::set_positions(&mut meshes, &handle.0, part_positions);
        }
    }
    if board_models.shown.as_deref() == Some(wanted.as_str())
        && let Ok((_, mut transform)) = boards.single_mut()
    {
        *transform = deck;
        // The keychain: this tick's idle-motion frame.
        if let Some(Some(b)) = board_models.models.get(&wanted)
            && b.frames.len() > 1
        {
            let frame = b.frame(game.tick);
            for (part, handle) in &board_parts {
                let positions = b.model.parts[part.0]
                    .indices
                    .iter()
                    .filter_map(|&i| frame.get(i as usize).map(|v| v.to_array()));
                visual::room::set_positions(&mut meshes, &handle.0, positions);
            }
        }
        return;
    }
    let board = commands
        .spawn((SkateBoard, deck, Visibility::default()))
        .id();
    if !board_models.models.contains_key(&wanted) {
        let model = read_board_model(&board_models.source, &wanted, board_models.motion.as_ref())
            .inspect_err(|e| eprintln!("Keyblade board {wanted}: {e}"))
            .ok();
        board_models.models.insert(wanted.clone(), model);
    }
    match board_models.models.get(&wanted).and_then(Option::as_ref) {
        // The Keyblade's own model, its keychain swinging with the idle
        // motion (placed by the first frame).
        Some(b) => {
            let blade = commands
                .spawn((b.placement, Visibility::default(), ChildOf(board)))
                .id();
            for (ordinal, entity) in spawn_model(
                &mut commands,
                &b.model,
                b.frame(game.tick),
                blade,
                &mut meshes,
                &mut fog_materials,
                &mut images,
            ) {
                if let Some(entity) = entity {
                    commands.entity(entity).insert(BoardPart(ordinal));
                }
            }
        }
        // The room's own Keyblade: its hand meshes.
        None if !keyblade.is_empty() => {
            let blade = commands
                .spawn((
                    crate::keyblade_board::deck_transform(&game.weapon_display).0,
                    Visibility::default(),
                    ChildOf(board),
                ))
                .id();
            for (mesh, material) in &keyblade {
                commands.spawn((mesh.clone(), material.clone(), ChildOf(blade)));
            }
        }
        None => {
            let [w, h, l] = crate::skate::DECK_SIZE;
            commands.spawn((
                Mesh3d(meshes.add(Cuboid::new(w, h, l))),
                MeshMaterial3d(materials.add(StandardMaterial {
                    base_color: Color::srgb(0.12, 0.12, 0.13),
                    perceptual_roughness: 0.9,
                    ..default()
                })),
                ChildOf(board),
            ));
        }
    }
    board_models.shown = Some(wanted);
}
