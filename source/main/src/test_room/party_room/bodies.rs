//! The members' bodies in the scene: spawning, bone matrices, posing and
//! presenting them.

use super::*;
use crate::test_room::room_spawn::{spawn_model, spawn_skinned_model, spawn_skinned_unshadowed};
use visual::area_fog::FogMaterial;

/// Marks a member's root and its mesh parts.
#[derive(Component)]
pub struct PartyRoot(pub usize);

/// A member's body is skinned on the GPU (visual::skin).
pub fn skinned(kind: &PartyKind) -> bool {
    kind.rigid.is_some() && visual::skin::enabled()
}

/// A member's weapon is skinned on the GPU (visual::skin).
pub fn weapon_skinned(kind: &PartyKind) -> bool {
    kind.weapon_rigid.is_some() && visual::skin::enabled()
}

/// Under a member's root, the root of its weapon skinned on the GPU: its
/// `SkinPose` holds the weapon's bones in the member's space (the hand's
/// matrix times each bone's), as the CPU path places its vertices.
#[derive(Component)]
pub struct PartyWeaponRoot;

/// Spawns member `member`'s weapon parts at the idle motion's first tick:
/// skinned on the GPU under a `PartyWeaponRoot` when the weapon allows it,
/// else posed under `root`.
#[allow(clippy::too_many_arguments)]
pub fn spawn_weapon(
    commands: &mut Commands,
    kind: &PartyKind,
    idle: &MotionData,
    root: Entity,
    member: usize,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
) {
    spawn_weapon2(commands, kind, root, member, meshes, materials, images);
    let Some(weapon) = &kind.weapon else {
        return;
    };
    let parts = match &kind.weapon_rigid {
        Some(rigid) if weapon_skinned(kind) => {
            let Some(bones) = idle.weapon_bones(Some(weapon), 0) else {
                return;
            };
            let holder = commands
                .spawn((
                    PartyWeaponRoot,
                    Transform::default(),
                    Visibility::default(),
                    visual::skin::SkinPose::new(bones),
                    ChildOf(root),
                ))
                .id();
            spawn_skinned_unshadowed(commands, weapon, rigid, holder, meshes, materials, images)
        }
        _ => {
            let Some(pose) = idle.weapon_vertices(Some(weapon), 0) else {
                return;
            };
            spawn_model(commands, weapon, &pose, root, meshes, materials, images)
        }
    };
    for (ordinal, entity) in parts {
        if let Some(entity) = entity {
            commands.entity(entity).insert(PartyPart {
                member,
                ordinal,
                weapon: true,
                second: false,
            });
        }
    }
}

/// Weapon slot 1's object (Mulan's Mushu) under `root` at its bind pose,
/// hidden until a clip gives it a motion (`present`).
fn spawn_weapon2(
    commands: &mut Commands,
    kind: &PartyKind,
    root: Entity,
    member: usize,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
) {
    let Some(model) = &kind.weapon2 else {
        return;
    };
    let Ok(bind) = model
        .skinning
        .bind_pose(data::model_pose::PoseProfile::Legacy)
    else {
        return;
    };
    let pose = unbits(&bind.position_bits);
    for (ordinal, entity) in spawn_model(commands, model, &pose, root, meshes, materials, images) {
        if let Some(entity) = entity {
            commands.entity(entity).insert((
                PartyPart {
                    member,
                    ordinal,
                    weapon: true,
                    second: true,
                },
                Visibility::Hidden,
            ));
        }
    }
}

/// The attach code of an object's own matrix (FUN_1403b50f0 case 0x4002):
/// SKLT's secondary bone for Mulan, whose Mushu flies about her origin.
const OBJECT_MATRIX: usize = 0x4002;

/// Weapon slot 1's vertices in the member's space: its own motion at the
/// shown clip's key (FUN_1403c8cd0: a weapon plays its owner's slot), hung
/// from the secondary joint of the pose shown. None while the clip gives it
/// no motion, which hides it (FUN_1403efa60). [I] Not blended across a
/// switch, and not tied to slot 0's draw state.
fn second_pose(m: &MemberRt, s: &ShownPose) -> Option<Vec<Vec3>> {
    let model = m.kind.weapon2.as_ref()?;
    let (data, f) = m.shown()?;
    let motion = data.weapon2_motion.as_ref()?;
    let key = (data.key_start as usize + f) as f32;
    let (pose, _) = model.skinning.sample_evaluated(motion, key).ok()?;
    // FUN_1403b50f0: 0x4002 is the owner's object matrix (obj+0x808), the
    // member's own space here; other codes from 0x4000 are not built.
    let hand = match m.kind.hand2_bone {
        OBJECT_MATRIX => Mat4::IDENTITY,
        bone => s
            .body
            .get(bone)
            .map(|j| Mat4::from_cols_array_2d(&j.matrix()))?,
    };
    Some(
        unbits(&pose.position_bits)
            .into_iter()
            .map(|v| hand.transform_point3(v))
            .collect(),
    )
}

/// A thrown shield's bones in its member's space: it flies as an object of
/// its own, placed in the world by the script (the CPU path's vertices
/// brought back into the member's space, as matrices).
fn shield_bones(m: &MemberRt) -> Option<Vec<Mat4>> {
    let s = m.shield?;
    let weapon = m.kind.weapon.as_ref()?;
    let motion = m.kind.motions.get(&s.motion)?;
    let (bones, _, _) = motion.weapon_bones_with_chains(Some(weapon), motion.frame_of(s.tick))?;
    let place = Mat4::from_quat(Quat::from_rotation_y(-m.follower.yaw))
        * Mat4::from_translation(
            Vec3::from_array(s.position) - Vec3::from_array(m.follower.position),
        )
        * Mat4::from_quat(Quat::from_rotation_y(s.yaw));
    Some(bones.into_iter().map(|b| place * b).collect())
}

/// A weapon pose in its own space carried by the hand.
fn in_hand(local: &Body, hand: Mat4) -> Body {
    match local {
        Body::Vertices(v) => Body::Vertices(v.iter().map(|v| hand.transform_point3(*v)).collect()),
        Body::Bones(b) => Body::Bones(b.iter().map(|b| hand * *b).collect()),
    }
}

/// Each joint's matrix.
pub(super) fn bone_matrices(joints: &[Joint]) -> Vec<Mat4> {
    joints
        .iter()
        .map(|w| Mat4::from_cols_array_2d(&w.matrix()))
        .collect()
}

/// Spawns member `member`'s body parts under `root`, at the idle motion's
/// first tick: skinned on the GPU when `skinned`, else posed there.
#[allow(clippy::too_many_arguments)]
pub fn spawn_body(
    commands: &mut Commands,
    kind: &PartyKind,
    idle: &MotionData,
    root: Entity,
    member: usize,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
) {
    let gpu = skinned(kind);
    let Some((body, _, _)) = idle.posed_body(&kind.model, 0, gpu) else {
        return;
    };
    let parts = match (body, &kind.rigid) {
        (Body::Bones(matrices), Some(rigid)) => {
            commands
                .entity(root)
                .insert(visual::skin::SkinPose::new(matrices));
            spawn_skinned_model(
                commands,
                &kind.model,
                rigid,
                root,
                meshes,
                materials,
                images,
            )
        }
        (Body::Vertices(pose), _) => spawn_model(
            commands,
            &kind.model,
            &pose,
            root,
            meshes,
            materials,
            images,
        ),
        (Body::Bones(_), None) => return,
    };
    for (ordinal, entity) in parts {
        if let Some(entity) = entity {
            commands.entity(entity).insert(PartyPart {
                member,
                ordinal,
                weapon: false,
                second: false,
            });
        }
    }
}

/// A member's shown body: its vertices, or its bones' matrices (root
/// removed) when it is skinned on the GPU. A weapon's likewise.
pub enum Body {
    Vertices(Vec<Vec3>),
    Bones(Vec<Mat4>),
}

#[derive(Component)]
pub struct PartyPart {
    pub member: usize,
    pub ordinal: usize,
    pub weapon: bool,
    /// A part of weapon slot 1's object (`PartyKind::weapon2`; `weapon` is
    /// set too, so it leaves with the weapon).
    pub second: bool,
}

/// What the room last showed of a member: the controller start it belongs
/// to, and the joints, which the next blending switch turns from.
#[derive(Default)]
pub struct ShownPose {
    pub(super) serial: Option<u32>,
    pub(super) body: Vec<Joint>,
    pub(super) weapon: Vec<Joint>,
    pub(super) from_body: Vec<Joint>,
    pub(super) from_weapon: Vec<Joint>,
    /// The IK chains of the joints above (none for a blended pose, whose
    /// snapshot holds no motion).
    pub(super) body_chains: Vec<ChainTop>,
    pub(super) weapon_chains: Vec<ChainTop>,
    pub(super) from_body_chains: Vec<ChainTop>,
    pub(super) from_weapon_chains: Vec<ChainTop>,
    /// The vertices, the tick and the controller start last shown (the
    /// tour's pose-jump log).
    pub(super) last: Vec<Vec3>,
    pub(super) last_tick: u64,
    pub(super) last_serial: Option<u32>,
}

pub(super) fn unbits(bits: &[[u32; 3]]) -> Vec<Vec3> {
    bits.iter()
        .map(|p| Vec3::from_array(p.map(f32::from_bits)))
        .collect()
}

/// The member's vertices this frame (body, and weapon in the member's
/// space): the controller's clip at its frame, or, while a switch blends
/// (FUN_1401c3a30 with FUN_1401c3970), the joints the switch left behind
/// turned toward the new clip's start frame, body and weapon alike.
pub(super) fn pose_member(m: &MemberRt, shown: &mut ShownPose) -> Option<(Body, Body)> {
    let kind = &m.kind;
    let gpu = skinned(kind);
    let weapon_gpu = weapon_skinned(kind);
    let ctl = &m.follower.ctl;
    let (data, f) = m.shown()?;
    if shown.serial != Some(ctl.serial) {
        shown.serial = Some(ctl.serial);
        if ctl.weight().is_some() {
            shown.from_body = std::mem::take(&mut shown.body);
            shown.from_weapon = std::mem::take(&mut shown.weapon);
            shown.from_body_chains = std::mem::take(&mut shown.body_chains);
            shown.from_weapon_chains = std::mem::take(&mut shown.weapon_chains);
        } else {
            shown.from_body.clear();
            shown.from_weapon.clear();
            shown.from_body_chains.clear();
            shown.from_weapon_chains.clear();
        }
    }
    let (body_now, body_target, body_chains) = data.posed_body(&kind.model, f, gpu)?;
    let (weapon_local, weapon_target, weapon_chains) = if weapon_gpu {
        data.weapon_bones_with_chains(kind.weapon.as_ref(), f)
            .map(|(b, j, c)| (Body::Bones(b), j, c))
    } else {
        data.weapon_local_with_chains(kind.weapon.as_ref(), f)
            .map(|(v, j, c)| (Body::Vertices(v), j, c))
    }
    .unwrap_or_else(|| (Body::Vertices(Vec::new()), Vec::new(), Vec::new()));
    // The hand the weapon's vertices hang on, unblended.
    let weapon_hand = data.hand.get(f).copied().unwrap_or(Mat4::IDENTITY);
    if let Some(w) = ctl.weight()
        && !body_target.is_empty()
        && shown.from_body.len() == body_target.len()
    {
        let body = data::motion_eval::blend_poses_with_chains(
            &kind.parents,
            &kind.helpers,
            &data::motion_eval::ChainBlend {
                lengths: &kind.lengths,
                from: &shown.from_body_chains,
                to: &body_chains,
                // No party motion carries an attachment list (T1098's count).
                attach_from: &[],
                attach_to: &[],
            },
            &shown.from_body,
            &body_target,
            w,
        );
        let (blended, hand) = if gpu {
            let matrices = bone_matrices(&body);
            let hand = matrices
                .get(kind.hand_bone)
                .copied()
                .unwrap_or(Mat4::IDENTITY);
            (Body::Bones(matrices), hand)
        } else {
            let pose = kind.model.skinning.pose_from_worlds(&body).ok()?;
            let hand = pose
                .matrix_bits
                .get(kind.hand_bone)
                .map_or(Mat4::IDENTITY, |b| {
                    Mat4::from_cols_array(&b.map(f32::from_bits))
                });
            (Body::Vertices(unbits(&pose.position_bits)), hand)
        };
        let weapon_blends =
            !weapon_target.is_empty() && shown.from_weapon.len() == weapon_target.len();
        let weapon = if weapon_blends {
            data::motion_eval::blend_poses_with_chains(
                &kind.weapon_parents,
                &kind.weapon_helpers,
                &data::motion_eval::ChainBlend {
                    lengths: &kind.weapon_lengths,
                    from: &shown.from_weapon_chains,
                    to: &weapon_chains,
                    attach_from: &[],
                    attach_to: &[],
                },
                &shown.from_weapon,
                &weapon_target,
                w,
            )
        } else {
            weapon_target
        };
        let weapon_vertices = match (&kind.weapon, weapon.is_empty()) {
            (Some(model), false) if weapon_gpu => Body::Bones(
                model
                    .skinning
                    .matrices_from_worlds(&weapon)
                    .iter()
                    .map(|m| hand * Mat4::from_cols_array_2d(m))
                    .collect(),
            ),
            (Some(model), false) => Body::Vertices(
                model
                    .skinning
                    .pose_from_worlds(&weapon)
                    .ok()
                    .map(|p| {
                        unbits(&p.position_bits)
                            .into_iter()
                            .map(|v| hand.transform_point3(v))
                            .collect()
                    })
                    .unwrap_or_default(),
            ),
            // A weapon without joints (no motion set) rides the hand.
            _ => in_hand(&weapon_local, hand),
        };
        shown.body = body;
        shown.weapon = weapon;
        shown.body_chains.clear();
        shown.weapon_chains = if weapon_blends {
            Vec::new()
        } else {
            weapon_chains
        };
        return Some((blended, weapon_vertices));
    }
    shown.body = body_target;
    shown.weapon = weapon_target;
    shown.body_chains = body_chains;
    shown.weapon_chains = weapon_chains;
    Some((body_now, in_hand(&weapon_local, weapon_hand)))
}

/// A weapon root's parent and pose.
type WeaponSkin = (&'static ChildOf, &'static mut visual::skin::SkinPose);

/// Places and poses the members.
#[allow(clippy::too_many_arguments)]
pub fn present(
    mut game: ResMut<Game>,
    mut shown: Local<Vec<ShownPose>>,
    mut roots: Query<(
        &PartyRoot,
        &mut Transform,
        Option<&mut visual::skin::SkinPose>,
    )>,
    mut parts: Query<(
        Entity,
        &PartyPart,
        &Mesh3d,
        &mut Visibility,
        &MeshMaterial3d<FogMaterial>,
    )>,
    mut weapon_roots: Query<WeaponSkin, (With<PartyWeaponRoot>, Without<PartyRoot>)>,
    members: Query<&PartyRoot>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut second_shown: Local<Vec<bool>>,
    mut mismatch_logged: Local<bool>,
) {
    // [rewrite design] A part whose ordinal its member's model lacks (its
    // number out of step with the party) is skipped, not indexed: the first
    // is logged.
    let mut mismatch: Option<(usize, usize, bool, usize)> = None;
    let mut missing = |part: &PartyPart, len: usize| {
        mismatch.get_or_insert((part.member, part.ordinal, part.weapon, len));
    };
    while shown.len() < game.party.len() {
        shown.push(ShownPose::default());
    }
    let posed: Vec<Option<(Body, Body)>> = game
        .party
        .iter()
        .zip(shown.iter_mut())
        .map(|(m, s)| pose_member(m, s))
        .collect();
    for (root, mut t, skin) in &mut roots {
        if let Some(m) = game.party.get(root.0) {
            t.translation = Vec3::from_array(m.follower.position);
            t.rotation = Quat::from_rotation_y(m.follower.yaw);
        }
        if let (Some(mut skin), Some(Some((Body::Bones(matrices), _)))) = (skin, posed.get(root.0))
            && skin.matrices.len() == matrices.len()
            && skin.matrices != *matrices
        {
            skin.matrices.copy_from_slice(matrices);
        }
    }
    // Weapons skinned on the GPU: the thrown shield's flight, else the
    // posed bones in the member's space.
    let mut weapon_bones: Vec<Option<Vec<Mat4>>> = vec![None; game.party.len()];
    for (i, m) in game.party.iter().enumerate() {
        if !weapon_skinned(&m.kind) {
            continue;
        }
        weapon_bones[i] = if m.shield.is_some() {
            shield_bones(m)
        } else {
            match posed.get(i) {
                Some(Some((_, Body::Bones(b)))) => Some(b.clone()),
                _ => None,
            }
        };
    }
    for (holder, mut skin) in &mut weapon_roots {
        if let Ok(member) = members.get(holder.parent())
            && let Some(Some(bones)) = weapon_bones.get(member.0)
            && skin.matrices.len() == bones.len()
            && skin.matrices != *bones
        {
            skin.matrices.copy_from_slice(bones);
        }
    }
    // The animation tour logs a shown pose that jumps in one tick.
    if game.tours.party_anim {
        let tick = game.tick;
        let mut jumps = Vec::new();
        for (i, (p, s)) in posed.iter().zip(shown.iter_mut()).enumerate() {
            let Some((body, _)) = p else { continue };
            let skinned_body;
            let body = match body {
                Body::Vertices(v) => v,
                // The tour's log reads vertices: skinned here for it.
                Body::Bones(m) => {
                    let Some(kind) = game.party.get(i).map(|m| &m.kind) else {
                        continue;
                    };
                    let m: Vec<_> = m.iter().map(Mat4::to_cols_array_2d).collect();
                    skinned_body = kind
                        .model
                        .skinning
                        .positions_with(&m)
                        .map(|p| p.into_iter().map(Vec3::from_array).collect::<Vec<_>>())
                        .unwrap_or_default();
                    &skinned_body
                }
            };
            let ticks = tick.saturating_sub(s.last_tick);
            if ticks > 0 && s.last.len() == body.len() {
                let jump = body
                    .iter()
                    .zip(&s.last)
                    .map(|(a, b)| a.distance(*b))
                    .fold(0f32, f32::max)
                    / ticks as f32;
                let switched = s.last_serial != s.serial;
                let limit = crate::test_room::party_anim_tour::POSE_JUMP;
                if (jump > limit && switched || jump > 3. * limit)
                    && let Some(m) = game.party.get(i)
                {
                    let c = &m.follower.ctl;
                    jumps.push(serde_json::json!({"event":"party_pose_jump","tick":tick,
                        "member":m.kind.name,"jump":jump,"ticks":ticks,"motion":c.motion,
                        "slot":c.clip.map(|c| c.slot),"frame":c.frame(),"weight":c.weight(),
                        "switched":switched}));
                }
            }
            if ticks > 0 {
                s.last = body.clone();
                s.last_tick = tick;
                s.last_serial = s.serial;
            }
        }
        for j in jumps {
            game.event(j);
        }
    }
    // Weapon slot 1 (Mushu), posed once a member; its shown state logged.
    let seconds: Vec<Option<Vec<Vec3>>> = game
        .party
        .iter()
        .zip(shown.iter())
        .map(|(m, s)| second_pose(m, s))
        .collect();
    second_shown.resize(seconds.len(), false);
    for (i, pose) in seconds.iter().enumerate() {
        let now = pose.is_some();
        if second_shown[i] != now {
            second_shown[i] = now;
            let (tick, m) = (game.tick, &game.party[i]);
            let e = serde_json::json!({"event":"party_weapon2","tick":tick,
                "member":m.kind.name,"shown":now,"motion":m.follower.ctl.motion,
                "slot":m.follower.ctl.clip.map(|c| c.slot)});
            game.event(e);
        }
    }
    for (entity, part, handle, mut visibility, material) in &mut parts {
        let Some(m) = game.party.get(part.member) else {
            continue;
        };
        // The party change's leaver (YS::CHANGEIN, FUN_1403e90e0 mode 0):
        // its object alpha (`+0xa08`) runs 1 -> 0 over 8 ticks, body and
        // weapon alike.
        let fade = change_fade(&game, part.member);
        if part.second {
            let pose = seconds.get(part.member).and_then(Option::as_ref);
            visibility.set_if_neq(if pose.is_some() {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
            let (Some(pose), Some(model)) = (pose, &m.kind.weapon2) else {
                continue;
            };
            if materials
                .get(&material.0)
                .is_some_and(|mat| (mat.base.base_color.alpha() - fade).abs() > 1e-4)
                && let Some(mut mat) = materials.get_mut(&material.0)
            {
                set_alpha(&mut mat, fade);
            }
            let Some(model_part) = model.parts.get(part.ordinal) else {
                missing(part, model.parts.len());
                continue;
            };
            let positions = model_part.indices.iter().map(|&i| {
                pose.get(i as usize)
                    .copied()
                    .unwrap_or(Vec3::ZERO)
                    .to_array()
            });
            visual::room::set_positions(&mut meshes, &handle.0, positions);
            continue;
        }
        // FUN_1403efa60's state: hidden (`+0x124` bit 8), or the colour
        // alpha while it fades in (`+0xa9c`).
        let mut alpha = fade;
        if part.weapon {
            let shown = m.weapon_draw.shown || m.shield.is_some();
            visibility.set_if_neq(if shown {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
            if !shown {
                continue;
            }
            if m.shield.is_none() {
                alpha *= m.weapon_draw.alpha;
            }
        }
        // Looked at first: `get_mut` marks the material changed. Mickey's
        // fade-in of the friends (`mickey::friends_fade`) writes its own.
        let mickey_fade = game
            .mickey_state
            .mickey_friends_fade
            .iter()
            .any(|(i, _)| *i == part.member);
        if !mickey_fade
            && materials
                .get(&material.0)
                .is_some_and(|mat| (mat.base.base_color.alpha() - alpha).abs() > 1e-4)
            && let Some(mut mat) = materials.get_mut(&material.0)
        {
            set_alpha(&mut mat, alpha);
        }
        // Skinned on the GPU from its weapon root; while it fades in, it
        // sorts by its posed bounds, as the vertices written below would.
        if part.weapon && weapon_skinned(&m.kind) {
            if alpha < 1.
                && m.shield.is_none()
                && let (Some(Some(bones)), Some(rigid), Some(weapon)) = (
                    weapon_bones.get(part.member),
                    &m.kind.weapon_rigid,
                    &m.kind.weapon,
                )
            {
                let Some(weapon_part) = weapon.parts.get(part.ordinal) else {
                    missing(part, weapon.parts.len());
                    continue;
                };
                visual::mesh_upload::centre(
                    handle.0.id(),
                    entity,
                    visual::skin::posed_centre(&weapon_part.indices, rigid, bones),
                );
            }
            continue;
        }
        // A thrown shield flies as an object of its own: its vertices in its
        // own space, placed in the world by the script and brought back into
        // the member's space for the mesh.
        if part.weapon
            && let Some(s) = m.shield
            && let Some(weapon) = &m.kind.weapon
            && let Some(motion) = m.kind.motions.get(&s.motion)
            && let Some((local, _)) = motion.weapon_local(Some(weapon), motion.frame_of(s.tick))
        {
            let Some(weapon_part) = weapon.parts.get(part.ordinal) else {
                missing(part, weapon.parts.len());
                continue;
            };
            let turn = Quat::from_rotation_y(s.yaw);
            let member = Vec3::from_array(m.follower.position);
            let back = Quat::from_rotation_y(-m.follower.yaw);
            let positions = weapon_part.indices.iter().map(|&i| {
                let world = Vec3::from_array(s.position) + turn * local[i as usize];
                (back * (world - member)).to_array()
            });
            visual::room::set_positions(&mut meshes, &handle.0, positions);
            continue;
        }
        let Some(Some((body, weapon))) = posed.get(part.member) else {
            continue;
        };
        let (frame, model) = if part.weapon {
            let (Some(model), Body::Vertices(weapon)) = (&m.kind.weapon, weapon) else {
                continue;
            };
            (weapon, model)
        } else {
            match body {
                Body::Vertices(body) => (body, &m.kind.model),
                // Skinned on the GPU from the root's matrices; while it
                // fades out, it sorts by its posed bounds.
                Body::Bones(matrices) => {
                    if alpha < 1.
                        && let Some(rigid) = &m.kind.rigid
                    {
                        let Some(body_part) = m.kind.model.parts.get(part.ordinal) else {
                            missing(part, m.kind.model.parts.len());
                            continue;
                        };
                        visual::mesh_upload::centre(
                            handle.0.id(),
                            entity,
                            visual::skin::posed_centre(&body_part.indices, rigid, matrices),
                        );
                    }
                    continue;
                }
            }
        };
        if frame.is_empty() {
            continue;
        }
        let Some(model_part) = model.parts.get(part.ordinal) else {
            missing(part, model.parts.len());
            continue;
        };
        let positions = model_part.indices.iter().map(|&i| {
            frame
                .get(i as usize)
                .copied()
                .unwrap_or(Vec3::ZERO)
                .to_array()
        });
        // Unchanged parts (no new tick, no blend) are not uploaded again.
        visual::room::set_positions(&mut meshes, &handle.0, positions);
    }
    if let Some((member, ordinal, weapon, len)) = mismatch
        && !std::mem::replace(&mut *mismatch_logged, true)
    {
        let tick = game.tick;
        let name = game.party.get(member).map(|m| m.kind.name);
        game.event(
            serde_json::json!({"event":"party_part_mismatch","tick":tick,
            "member":member,"name":name,"ordinal":ordinal,"weapon":weapon,"parts":len}),
        );
    }
}

/// Member `member`'s alpha in the party change's fade-out (1 unless it is
/// the leaver whose fade runs) and in a field talk's, which fades every
/// member out (FUN_140400f90).
fn change_fade(game: &Game, member: usize) -> f32 {
    let change = match game.party_state.change_in {
        Some(c) if c.member == member && !c.loading => c.alpha.clamp(0., 1.),
        _ => 1.,
    };
    change * super::super::room_camera::talk_alpha(game)
}

/// A part's colour alpha, blended below 1 and alpha-tested at 1
/// (`visual::actor_alpha`).
fn set_alpha(mat: &mut FogMaterial, alpha: f32) {
    mat.base.base_color = mat.base.base_color.with_alpha(alpha);
    mat.base.alpha_mode = visual::actor_alpha::at(alpha);
}
