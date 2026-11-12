//! The members' bodies in the scene: spawning, bone matrices, posing and
//! presenting them.

use super::*;

/// Marks a member's root and its mesh parts.
#[derive(Component)]
pub struct PartyRoot(pub usize);

/// A member's body is skinned on the GPU (visual::skin).
pub fn skinned(kind: &PartyKind) -> bool {
    kind.rigid.is_some() && visual::skin::enabled()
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
            });
        }
    }
}

/// A member's shown body: its vertices, or its bones' matrices (root
/// removed) when it is skinned on the GPU.
pub enum Body {
    Vertices(Vec<Vec3>),
    Bones(Vec<Mat4>),
}

#[derive(Component)]
pub struct PartyPart {
    pub member: usize,
    pub ordinal: usize,
    pub weapon: bool,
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
pub(super) fn pose_member(m: &MemberRt, shown: &mut ShownPose) -> Option<(Body, Vec<Vec3>)> {
    let kind = &m.kind;
    let gpu = skinned(kind);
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
    let (weapon_local, weapon_target, weapon_chains) = data
        .weapon_local_with_chains(kind.weapon.as_ref(), f)
        .unwrap_or_default();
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
                },
                &shown.from_weapon,
                &weapon_target,
                w,
            )
        } else {
            weapon_target
        };
        let weapon_vertices = match (&kind.weapon, weapon.is_empty()) {
            (Some(model), false) => model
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
            // A weapon without joints (no motion set) rides the hand.
            _ => weapon_local
                .iter()
                .map(|v| hand.transform_point3(*v))
                .collect(),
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
    Some((
        body_now,
        weapon_local
            .iter()
            .map(|v| weapon_hand.transform_point3(*v))
            .collect(),
    ))
}

/// Places and poses the members.
pub fn present(
    mut game: ResMut<Game>,
    mut shown: Local<Vec<ShownPose>>,
    mut roots: Query<(
        &PartyRoot,
        &mut Transform,
        Option<&mut visual::skin::SkinPose>,
    )>,
    mut parts: Query<(
        &PartyPart,
        &Mesh3d,
        &mut Visibility,
        &MeshMaterial3d<FogMaterial>,
    )>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
) {
    while shown.len() < game.party.len() {
        shown.push(ShownPose::default());
    }
    let posed: Vec<Option<(Body, Vec<Vec3>)>> = game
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
    // The animation tour logs a shown pose that jumps in one tick.
    if game.party_anim_tour {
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
                let limit = super::party_anim_tour::POSE_JUMP;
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
    for (part, handle, mut visibility, material) in &mut parts {
        let Some(m) = game.party.get(part.member) else {
            continue;
        };
        // FUN_1403efa60's state: hidden (`+0x124` bit 8), or the colour
        // alpha while it fades in (`+0xa9c`).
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
            let alpha = if m.shield.is_some() {
                1.
            } else {
                m.weapon_draw.alpha
            };
            if let Some(mut mat) = materials.get_mut(&material.0)
                && (mat.base.base_color.alpha() - alpha).abs() > 1e-4
            {
                mat.base.base_color = mat.base.base_color.with_alpha(alpha);
                mat.base.alpha_mode = if alpha < 1. {
                    AlphaMode::Blend
                } else {
                    AlphaMode::Opaque
                };
            }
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
            let turn = Quat::from_rotation_y(s.yaw);
            let member = Vec3::from_array(m.follower.position);
            let back = Quat::from_rotation_y(-m.follower.yaw);
            let positions = weapon.parts[part.ordinal].indices.iter().map(|&i| {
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
            let Some(model) = &m.kind.weapon else {
                continue;
            };
            (weapon, model)
        } else {
            match body {
                Body::Vertices(body) => (body, &m.kind.model),
                // Skinned on the GPU from the root's matrices.
                Body::Bones(_) => continue,
            }
        };
        if frame.is_empty() {
            continue;
        }
        let positions = model.parts[part.ordinal].indices.iter().map(|&i| {
            frame
                .get(i as usize)
                .copied()
                .unwrap_or(Vec3::ZERO)
                .to_array()
        });
        // Unchanged parts (no new tick, no blend) are not uploaded again.
        visual::room::set_positions(&mut meshes, &handle.0, positions);
    }
}
