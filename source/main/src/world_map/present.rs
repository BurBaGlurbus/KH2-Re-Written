//! Presenting the world map each frame: actors and their motions, triggers,
//! bones, widgets and the journal model.

use super::*;

/// FUN_14040e960 → FUN_14040dd70 for the world map objects: the frame
/// triggers the motion controller's clock passed this tick (in 60 Hz
/// ticks of the motion; a motion starts just before its first frame and a
/// loop resumes after its return frame). Trigger 1 starts an element of
/// the object's PAX, 8 plays a sound (`p0 × 1000 + p1`), 26 shows and 27
/// hides mesh part `p0` (FUN_1403cd670 / FUN_1403cd4c0 fade the part over
/// `p1` frames; the installed world map motions use 0, at once).
pub(super) fn fire_triggers(wm: &mut WorldMap) {
    for i in 0..wm.actors.len() {
        let a = &wm.actors[i];
        let (Some(m), Some(list)) = (a.motions.get(&a.motion), a.triggers.get(&a.motion)) else {
            continue;
        };
        let (start, end, fps, ret) = m.frame_window().unwrap_or((0., 1., 30., 0.));
        let to_ticks = 60. / fps.max(1.);
        let now = motion_time(m, a.time) * to_ticks;
        let changed = a.clock.is_some_and(|(motion, _)| motion != a.motion);
        let before = match a.clock {
            Some((motion, t)) if motion == a.motion => t,
            _ => start * to_ticks - 1.,
        };
        let passed = |f: f32| {
            if now >= before {
                before < f && f <= now
            } else {
                // Wrapped: the end of the pass, then from the return frame.
                (before < f && f <= end * to_ticks) || (ret * to_ticks < f && f <= now)
            }
        };
        let due: Vec<(u8, Vec<i16>)> = list
            .iter()
            .filter(|t| passed(t.0))
            .map(|t| (t.1, t.2.clone()))
            .collect();
        let motion = a.motion;
        wm.actors[i].clock = Some((motion, now));
        if changed {
            wm.fx_requests.push(FxRequest::ReleaseMotion(i));
            // FUN_1403c7300 → FUN_1401de500(handle, 10): the motion's sounds
            // fade out as the next one starts.
            let live = std::mem::take(&mut wm.actors[i].live_sounds);
            wm.sound_fades.extend(live);
        }
        for (kind, p) in due {
            let p0 = p.first().copied().unwrap_or(0);
            match kind {
                1 => {
                    wm.next_fx += 1;
                    let handle = wm.next_fx;
                    wm.fx_requests.push(FxRequest::Object {
                        handle,
                        actor: i,
                        id: p0 as u16,
                    });
                }
                8 if p.len() >= 2 => {
                    let id = p0 as u16 as u32 * 1000 + p[1] as u16 as u32;
                    // FUN_1403c8280: one still playing isn't started again
                    // ([I] on the map's one use, a motion played once).
                    if !wm.actors[i].live_sounds.contains(&id) {
                        wm.actors[i].live_sounds.push(id);
                        wm.sounds.push(id);
                    }
                }
                26 if (0..64).contains(&p0) => wm.actors[i].hidden_parts &= !(1 << p0),
                27 if (0..64).contains(&p0) => wm.actors[i].hidden_parts |= 1 << p0,
                _ => {}
            }
        }
    }
}

/// Key time of a looping motion `ticks` after its start.
pub(super) fn motion_time(motion: &InterpolatedMotion, ticks: f32) -> f32 {
    let (start, end, fps, ret) = motion.frame_window().unwrap_or((0., 1., 30., 0.));
    let t = start + ticks * fps / 60.;
    if t <= end {
        t
    } else if ret < end {
        ret + (t - end) % (end - ret)
    } else {
        end
    }
}

/// Bone matrices as a pose holds them (`ModelPose::matrix_bits`).
fn matrix_bits(matrices: &[[[f32; 4]; 4]]) -> Vec<[u32; 16]> {
    matrices
        .iter()
        .map(|m| std::array::from_fn(|i| m[i / 4][i % 4].to_bits()))
        .collect()
}

pub(super) fn to_scene(p: [f32; 3]) -> Vec3 {
    Vec3::new(p[0], -p[1], -p[2])
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(super) fn present(
    wm: Res<WorldMap>,
    bobs: Option<Res<BobState>>,
    mut roots: Query<
        (
            &ActorRoot,
            &mut Transform,
            &mut Visibility,
            Option<&mut visual::skin::SkinPose>,
        ),
        Without<ActorPart>,
    >,
    mut parts: Query<(
        Entity,
        &ActorPart,
        &Mesh3d,
        &MeshMaterial3d<FogMaterial>,
        &mut Visibility,
    )>,
    bob_parts: Query<
        (
            &BobPart,
            &Mesh3d,
            &MeshMaterial3d<FogMaterial>,
            &mut Visibility,
        ),
        (Without<ActorRoot>, Without<ActorPart>),
    >,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut cameras: Query<(&mut Transform, &mut Projection), (With<MapCamera>, Without<ActorRoot>)>,
    mut shown: Local<Option<u64>>,
    mut blends: Local<HashMap<usize, BlendTrack>>,
    mut posed: ResMut<PosedBones>,
    mut poses: Local<HashMap<usize, Vec<[f32; 3]>>>,
    mut gpu: Local<GpuActors>,
) {
    if *shown == Some(wm.tick) {
        return;
    }
    *shown = Some(wm.tick);
    gpu.posed.clear();
    // This tick's posed vertices by actor (kept for their capacity; an
    // actor not posed this tick has none).
    for pose in poses.values_mut() {
        pose.clear();
    }
    for (root, mut transform, mut visibility, skin) in &mut roots {
        let a = &wm.actors[root.0];
        *visibility = if a.drawn {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        // Engine yaw Y faces (sin Y, 0, cos Y); in the scene that is yaw
        // π − Y about +Y (area.rs).
        *transform = Transform::from_translation(to_scene(a.position))
            .with_rotation(Quat::from_rotation_y(std::f32::consts::PI - a.yaw));
        if let Some(model) = &a.model
            && let Some(m) = a.motions.get(&a.motion)
            && let Ok((pose, mut matrices, evaluated)) = if skin.is_some() {
                // (Skinned on the GPU: only the bones.)
                model
                    .skinning
                    .evaluated_matrices(m, motion_time(m, a.time))
                    .map(|(matrices, e)| (Vec::new(), matrix_bits(&matrices), e))
            } else {
                model
                    .skinning
                    .sample_evaluated(m, motion_time(m, a.time))
                    .map(|(p, e)| (p.position_bits, p.matrix_bits, e))
            }
        {
            let bones = model.skinning.bones.len();
            // (The evaluation's joints and the pose's matrices are moved, not
            // copied: nothing else reads them.)
            let mut joints = evaluated.joints;
            joints.truncate(bones);
            let mut positions = poses.remove(&root.0).unwrap_or_default();
            positions.clear();
            positions.extend(pose.iter().map(|p| p.map(f32::from_bits)));
            // A motion change with a blend over 2 ticks crossfades from the
            // last shown joints (FUN_1403c86a0; the clock starts at 2 and
            // counts one tick before the first frame, as the field's Sora).
            let track = blends.entry(root.0).or_default();
            if track.motion != Some(a.motion) {
                track.from = (track.motion.is_some() && a.blend > 2. && !track.joints.is_empty())
                    .then(|| (std::mem::take(&mut track.joints), wm.tick, a.blend));
                track.motion = Some(a.motion);
            }
            if let Some((from, start, length)) = &track.from {
                let weight = ((wm.tick.saturating_sub(*start) as f32 + 3.) / length).clamp(0., 1.);
                if weight >= 1. {
                    track.from = None;
                } else {
                    let parents: Vec<i32> = model
                        .skinning
                        .bones
                        .iter()
                        .map(|b| b.header_i32[1])
                        .collect();
                    let blended = data::motion_eval::blend_poses(&parents, from, &joints, weight);
                    if skin.is_some() {
                        matrices = matrix_bits(&model.skinning.matrices_from_worlds(&blended));
                        joints = blended;
                    } else if let Ok(p) = model.skinning.pose_from_worlds(&blended) {
                        positions.clear();
                        positions.extend(p.position_bits.iter().map(|v| v.map(f32::from_bits)));
                        matrices = p.matrix_bits;
                        joints = blended;
                    }
                }
            }
            track.joints = joints;
            // Row-vector matrix words: Bevy's column-major layout of the
            // same transform.
            let bones = posed.0.entry(root.0).or_default();
            bones.clear();
            bones.extend(
                matrices
                    .iter()
                    .map(|m| Mat4::from_cols_array(&m.map(f32::from_bits))),
            );
            // Skinned on the GPU: the same matrices go to its SkinPose, and its
            // parts find no vertices to write below.
            if let Some(mut skin) = skin {
                if skin.matrices != *bones {
                    skin.matrices.clone_from(bones);
                }
                positions.clear();
                gpu.posed.insert(root.0);
            }
            poses.insert(root.0, positions);
        }
    }
    for (entity, part, handle, material, mut visibility) in &mut parts {
        let a = &wm.actors[part.actor];
        let Some(model) = &a.model else { continue };
        // Frame triggers 26 / 27 [I: the part mask counts the model's
        // mesh parts in order].
        let want = if part.part < 64 && a.hidden_parts >> part.part & 1 != 0 {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        if *visibility != want {
            *visibility = want;
        }
        // The state tint (FUN_140390510's colour) and the part's blending.
        let color = Color::srgba(a.tint[0], a.tint[1], a.tint[2], 1.);
        let alpha = blend(model.parts[part.part].attributes);
        if let Some(m) = materials.get(&material.0)
            && (m.base.base_color != color || m.base.alpha_mode != alpha)
            && let Some(mut m) = materials.get_mut(&material.0)
        {
            m.base.base_color = color;
            m.base.alpha_mode = alpha;
        }
        // Skinned on the GPU, a see-through part still sorts by its posed
        // bounds, as the vertices written here would have placed them.
        if gpu.posed.contains(&part.actor) {
            if alpha != AlphaMode::Opaque
                && let Some(bones) = posed.0.get(&part.actor)
            {
                let rigid = gpu
                    .rigid
                    .entry(part.actor)
                    .or_insert_with(|| model.skinning.rigid().unwrap_or_default());
                visual::mesh_upload::centre(
                    handle.0.id(),
                    entity,
                    visual::skin::posed_centre(&model.parts[part.part].indices, rigid, bones),
                );
            }
            continue;
        }
        let Some(pose) = poses.get(&part.actor).filter(|p| !p.is_empty()) else {
            continue;
        };
        let positions = model.parts[part.part]
            .indices
            .iter()
            .map(|&i| pose[i as usize]);
        visual::room::set_positions(&mut meshes, &handle.0, positions);
    }
    // The map objects: looping motions and the slots' hiding.
    if let Some(bobs) = bobs {
        let mut bob_parts = bob_parts;
        let mut bob_poses = visual::scenery::PoseCache::default();
        for (part, handle, material, mut visibility) in &mut bob_parts {
            if wm.hidden_bobs.get(part.placement).copied().unwrap_or(false) {
                *visibility = Visibility::Hidden;
                continue;
            }
            let p = &bobs.0.placements[part.placement];
            let Some(Some(bob)) = bobs.0.models.get(p.model) else {
                continue;
            };
            let alpha = blend(bob.model.parts[part.ordinal].attributes);
            if let Some(m) = materials.get(&material.0)
                && m.base.alpha_mode != alpha
                && let Some(mut m) = materials.get_mut(&material.0)
            {
                m.base.alpha_mode = alpha;
            }
            if p.motion < 0 {
                continue;
            }
            let Some(anim) = bob.anims.get(p.motion as usize) else {
                continue;
            };
            if anim.is_empty() {
                continue;
            }
            let tick = (wm.tick as f32 + p.start) as usize % anim.len();
            let frame = bob_poses.positions(bob, p, tick, 0);
            if frame.is_empty() {
                continue;
            }
            let positions = bob.model.parts[part.ordinal]
                .indices
                .iter()
                .map(|&i| frame[i as usize].to_array());
            visual::room::set_positions(&mut meshes, &handle.0, positions);
        }
    }
    if let Ok((mut transform, mut projection)) = cameras.single_mut() {
        *transform = Transform::from_translation(to_scene(wm.pose.eye))
            .looking_at(to_scene(wm.pose.target), Vec3::Y);
        if let Projection::Perspective(p) = projection.as_mut() {
            let fov = horizontal_to_vertical(wm.pose.fov);
            if (p.fov - fov).abs() > 1e-6 {
                p.fov = fov;
            }
        }
    }
}

/// The actors skinned on the GPU and posed this tick, and each one's
/// vertices as (bone, coordinates) for its see-through parts' sort centres.
#[derive(Default)]
pub(super) struct GpuActors {
    posed: std::collections::HashSet<usize>,
    rigid: HashMap<usize, Vec<(u16, [f32; 3])>>,
}

/// An actor's last shown motion and joints, and the crossfade from the
/// joints of the motion it left (joints, start tick, length).
#[derive(Default)]
pub(super) struct BlendTrack {
    pub(super) motion: Option<u16>,
    pub(super) joints: Vec<data::motion_eval::World>,
    pub(super) from: Option<(Vec<data::motion_eval::World>, u64, f32)>,
}

/// The hand-over file's clock as the part enters: the total and per-world
/// play time (a part decoded ahead from a save point's menu read the file
/// when the menu opened; the menu changes nothing else in it).
pub(super) fn refresh_clock(mut wm: ResMut<WorldMap>) {
    let Some(path) = wm.load_image_path.clone() else {
        return;
    };
    if let Ok(image) = crate::test_room::game_save::read_image(&path) {
        let p = save::state::Persistent::read(&image);
        wm.play_time = p.play_frames;
        wm.world_times = p.world_frames;
    }
}

/// The bone matrices (model space, the drawn pose's) of each posed world
/// map object, from the last presented frame.
#[derive(Resource, Default)]
pub(super) struct PosedBones(pub(super) HashMap<usize, Vec<Mat4>>);

/// The object's scene matrix as its model is drawn: its position and the
/// turn π − yaw about the scene's +Y.
pub(super) fn object_root(a: &Actor) -> Mat4 {
    Mat4::from_rotation_translation(
        Quat::from_rotation_y(std::f32::consts::PI - a.yaw),
        to_scene(a.position),
    )
}

/// FUN_1403b50f0 for a world map object: bone code `code`'s matrix in
/// engine space. A skeleton bone's is its posed matrix on the object
/// (the bone read through FUN_1401a7af0 negates its y and z columns),
/// none until the object has been posed; the object codes (0x4000 and
/// up) and a bone the skeleton lacks stay on the object [I: the world map
/// objects use only 0x4000 and skeleton bones].
pub(super) fn bone_matrix(
    a: &Actor,
    bones: Option<&Vec<Mat4>>,
    code: i16,
) -> Option<::effect::math::Mat> {
    let flip = Mat4::from_diagonal(Vec4::new(1., -1., -1., 1.));
    let root = object_root(a);
    let scene = if (0..0x4000).contains(&code) && a.model.is_some() {
        match bones?.get(code as usize) {
            Some(m) => root * *m * flip,
            None => root,
        }
    } else {
        root
    };
    Some((flip * scene * flip).to_cols_array_2d())
}

/// The Journal's model pages, as in the room.
#[allow(clippy::too_many_arguments)]
pub(super) fn journal_model_present(
    mut commands: Commands,
    mut slot: ResMut<crate::test_room::journal_model::JournalModelSlot>,
    mut host: ResMut<CampHost>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut frame: ResMut<Ui2dFrame>,
    mut cameras: crate::test_room::journal_model::Cameras,
    mut roots: crate::test_room::journal_model::Roots,
    mut parts: crate::test_room::journal_model::Parts,
) {
    use crate::test_room::journal_model::{Scene, update};
    let Some(camp) = host.0.as_mut() else { return };
    update(
        &mut slot,
        camp.camp_mut(),
        &mut Scene {
            commands: &mut commands,
            meshes: &mut meshes,
            materials: &mut materials,
            images: &mut images,
            frame: &mut frame,
        },
        &mut cameras,
        &mut roots,
        &mut parts,
    );
}

/// The face materials `widget_faces` keeps.
#[derive(Default)]
pub(super) struct FaceMaterials {
    /// A face picture's material, by (model, patch, image).
    pictures: HashMap<(usize, usize, u16), Handle<FogMaterial>>,
    /// A part's own material, kept from before its first face picture: a
    /// record without an image shows the texture itself (FUN_1401bfe60).
    own: HashMap<Entity, Handle<FogMaterial>>,
}

/// FUN_1401a8a20 and FUN_1401c0310 per tick: while the playing motion names a
/// number, each worker whose id map holds it plays that group; the tick after
/// none does, it returns to its idle group. Two different groups on one worker
/// restart it each tick, which holds it on the later's first frame.
pub(super) fn widget_faces(
    mut commands: Commands,
    mut wm: ResMut<WorldMap>,
    parts: Query<(Entity, &WidgetPart, &MeshMaterial3d<FogMaterial>)>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut kept: Local<FaceMaterials>,
    mut shown_tick: Local<Option<u64>>,
) {
    if *shown_tick == Some(wm.tick) {
        return;
    }
    *shown_tick = Some(wm.tick);
    let wm = &mut *wm;
    let FaceMaterials { pictures, own } = &mut *kept;
    let tick = wm.tick;
    let archive = wm.event.as_ref().and_then(|e| wm.archives.get(&e.id));
    for (index, w) in wm.widget_models.iter_mut().enumerate() {
        let widget = wm.scene.slots[w.slot]
            .as_ref()
            .filter(|s| s.object == w.object);
        let Some(widget) = widget else {
            // A fresh menu::ObjWidget has fresh workers.
            w.faces.iter_mut().for_each(|f| *f = WidgetFace::default());
            continue;
        };
        let Some(set) = w.model.textures.as_ref() else {
            continue;
        };
        let clip = widget
            .track
            .entry
            .and_then(|e| archive?.clips.get(e as usize)?.as_ref());
        for (k, play) in set.play.iter().enumerate() {
            let Some(face) = w.faces.get_mut(k) else {
                continue;
            };
            let patch = &play.patch;
            let wanted: Vec<usize> = clip
                .map(|c| {
                    c.faces
                        .iter()
                        .filter_map(|&id| patch.animation_for(id))
                        .collect()
                })
                .unwrap_or_default();
            let group = wanted.last().copied().or(patch.default_animation);
            let restart = wanted.windows(2).any(|p| p[0] != p[1]);
            if group != face.group || restart {
                face.group = group;
                face.start = tick;
            }
            use data::model_texture_play::Shown;
            let Some(shown) = group.and_then(|g| patch.shown_at(g, (tick - face.start) as f32))
            else {
                continue;
            };
            // `face.shown` keeps the image, or NO_IMAGE for the texture.
            const NO_IMAGE: u16 = u16::MAX;
            let image = match shown {
                Shown::Image(i) => i,
                Shown::Texture => NO_IMAGE,
            };
            if face.shown == Some(image) {
                continue;
            }
            face.shown = Some(image);
            let material = (image != NO_IMAGE).then(|| {
                pictures
                    .entry((index, k, image))
                    .or_insert_with(|| {
                        let (width, height, rgba) =
                            crate::test_room::outfit::texa_image_page(set, play, image)
                                .unwrap_or((1, 1, vec![0; 4]));
                        let texture =
                            visual::room::static_rgba_image(width, height, rgba, &mut images);
                        materials.add_fogged(StandardMaterial {
                            base_color: Color::WHITE,
                            base_color_texture: Some(texture),
                            unlit: true,
                            cull_mode: None,
                            ..default()
                        })
                    })
                    .clone()
            });
            for (entity, part, current) in &parts {
                let on_page = part.model == index
                    && w.model
                        .texture_routes
                        .first()
                        .and_then(|r| r.parts.get(part.part))
                        .is_some_and(|r| r.environment_ordinal == patch.environment);
                if on_page {
                    let wear = match &material {
                        Some(picture) => {
                            own.entry(entity).or_insert_with(|| current.0.clone());
                            Some(picture.clone())
                        }
                        None => own.get(&entity).cloned(),
                    };
                    if let Some(wear) = wear {
                        commands.entity(entity).insert(MeshMaterial3d(wear));
                    }
                }
            }
            wm.log.push(
                serde_json::json!({"event":"widget_face","tick":tick,"object":w.object,
                "play":k,"image":image,"group":group,"ids":clip.map(|c| c.faces.clone())}),
            );
        }
    }
}

/// The character scene: while widgets exist the map hides and each widget
/// model draws at its matrix (FUN_1403939f0) on its motion (FUN_140535450)
/// through the widget camera (FUN_1405352e0: at the origin looking along
/// +Z, focal 512).
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(super) fn present_widgets(
    wm: Res<WorldMap>,
    mut maps: Query<&mut Visibility, With<MapRoot>>,
    mut roots: Query<(&WidgetRoot, &mut Transform, &mut Visibility), Without<MapRoot>>,
    parts: Query<(&WidgetPart, &Mesh3d, &MeshMaterial3d<FogMaterial>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut cameras: Query<(&mut Transform, &mut Projection), (With<MapCamera>, Without<WidgetRoot>)>,
    mut shown_tick: Local<Option<u64>>,
) {
    if *shown_tick == Some(wm.tick) {
        return;
    }
    *shown_tick = Some(wm.tick);
    let shown = wm.scene.shown();
    for mut v in &mut maps {
        let want = if shown {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        if *v != want {
            *v = want;
        }
    }
    let archive = wm.event.as_ref().and_then(|e| wm.archives.get(&e.id));
    let mut poses: HashMap<usize, Vec<[f32; 3]>> = HashMap::new();
    for (root, mut transform, mut visibility) in &mut roots {
        let w = &wm.widget_models[root.0];
        let widget = wm.scene.slots[w.slot]
            .as_ref()
            .filter(|s| s.object == w.object);
        let (Some(widget), Some(m)) = (widget, wm.scene.matrix(w.slot)) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        *visibility = Visibility::Inherited;
        *transform = Transform::from_matrix(Mat4::from_cols_array_2d(&scene::scene_matrix(&m)));
        let motion = widget
            .track
            .entry
            .and_then(|e| archive?.motions.get(e as usize)?.as_ref());
        if let Some(motion) = motion
            && let Ok((pose, _)) = w
                .model
                .skinning
                .sample_evaluated(motion, scene::key_time(motion, widget.track.time))
        {
            poses.insert(
                root.0,
                pose.position_bits
                    .iter()
                    .map(|p| p.map(f32::from_bits))
                    .collect(),
            );
        }
    }
    // FUN_140535040's draw block: flag 2 fogs towards its own colour, grey,
    // not the area's (FUN_1401af000).
    let fog = Vec4::new(128. / 255., 128. / 255., 128. / 255., 1.);
    for (part, handle, material) in &parts {
        let model = &wm.widget_models[part.model].model;
        let alpha = blend(model.parts[part.part].attributes);
        if let Some(m) = materials.get(&material.0)
            && (m.base.alpha_mode != alpha
                || (m.extension.colour.w > 0. && m.extension.colour != fog))
            && let Some(mut m) = materials.get_mut(&material.0)
        {
            m.base.alpha_mode = alpha;
            if m.extension.colour.w > 0. {
                m.extension.colour = fog;
            }
        }
        let Some(pose) = poses.get(&part.model) else {
            continue;
        };
        let positions: Vec<[f32; 3]> = model.parts[part.part]
            .indices
            .iter()
            .map(|&i| pose[i as usize])
            .collect();
        visual::room::set_positions(&mut meshes, &handle.0, positions);
    }
    if shown && let Ok((mut transform, mut projection)) = cameras.single_mut() {
        *transform = Transform::IDENTITY;
        if let Projection::Perspective(p) = projection.as_mut() {
            p.fov = horizontal_to_vertical(widgets::horizontal_fov());
            p.near = widgets::NEAR;
        }
    } else if let Ok((_, mut projection)) = cameras.single_mut()
        && let Projection::Perspective(p) = projection.as_mut()
        && p.near != MAP_NEAR
    {
        p.near = MAP_NEAR;
    }
}
