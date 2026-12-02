//! A user's skinned model as a look of one of the game's characters or
//! enemies (Mythril Studio's docs/creator-kit.md, "Imports"): the model's skin joints are
//! put on the bones of the game's skeleton, and each frame the game's own
//! bone matrices pose the model. [rewrite design: the original reads only
//! its own model format]
//!
//! A joint goes on a bone, in this order: by hand (the recipe's `bones`),
//! by its name (`bone_NNN` or `NNN`, the names of the rig Mythril Studio
//! exports), by its place (the bone whose rest position is nearest the
//! joint's, within `NEAR` game units, for a skeleton built over the game
//! character's rest pose), else with its nearest placed parent joint
//! (the skeleton's root bone when none is placed).
//!
//! A joint carries its vertices by its bone's change from rest: the skin
//! matrix is `bone(now) · bone(rest)⁻¹ · joint(rest) · inverse bind`, so at
//! the rest pose the model shows as it was made, and a model made on the
//! exported rig follows the bones exactly. Matrices are column-major, in
//! game units (the model's metres times `import::UNITS_PER_METRE`).
use crate::import::{Imported, UNITS_PER_METRE, trs};
use data::clip_import::{IDENTITY, Matrix, bone_of, inverse, mul};

/// The game model whose skeleton a recipe's look goes on: a character
/// recipe's member (Sora, Donald, Goofy) or an enemy recipe's base row
/// that the rewrite's code names a model for (the Shadow, 34); `folder`
/// is the recipe's kind folder (`characters` or `enemies`).
pub fn skeleton_of(folder: &str, v: &serde_json::Value) -> Option<&'static str> {
    use serde_json::Value;
    match folder {
        "characters" => {
            let who = v
                .get("records")?
                .get(0)?
                .get("Character")
                .and_then(Value::as_u64)?;
            match who {
                1 => Some("P_EX100"),
                2 => Some("P_EX020"),
                3 => Some("P_EX030"),
                _ => None,
            }
        }
        "enemies" => {
            let base = v
                .get("base")
                .and_then(Value::as_u64)
                .or_else(|| v.get("game")?.get(0)?.get("Id").and_then(Value::as_u64));
            (base == Some(34)).then_some("M_EX020")
        }
        _ => None,
    }
}

/// The joints a recipe's look puts on bones by hand (`look.bones`).
pub fn bones_by_hand(v: &serde_json::Value) -> Vec<(String, usize)> {
    v.get("look")
        .and_then(|l| l.get("bones"))
        .and_then(serde_json::Value::as_object)
        .map(|b| {
            b.iter()
                .filter_map(|(n, v)| Some((n.clone(), v.as_u64()? as usize)))
                .collect()
        })
        .unwrap_or_default()
}

/// The farthest a joint may be from a bone (game units) to be put on it
/// by place.
pub const NEAR: f32 = 4.;

/// How a joint was put on its bone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    ByHand,
    ByName,
    ByPlace,
    /// With its parent joint (or the root bone).
    WithParent,
}

impl How {
    pub fn words(self) -> &'static str {
        match self {
            How::ByHand => "by hand",
            How::ByName => "by name",
            How::ByPlace => "by place",
            How::WithParent => "with its parent",
        }
    }
}

/// A look's skin on a skeleton: each skin joint's bone, how it was chosen,
/// and the matrix from the joint's bind space to its bone's rest space.
#[derive(Clone, Debug, PartialEq)]
pub struct Bind {
    pub joints: Vec<Joint>,
    /// The root bone's rest inverse, for parts with no skin.
    pub whole: Matrix,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Joint {
    pub name: String,
    pub bone: usize,
    pub how: How,
    pub to_bone: Matrix,
}

/// The rest matrix of every node of the file, in game units.
pub fn node_worlds(m: &Imported) -> Vec<Matrix> {
    let locals: Vec<Matrix> = m
        .nodes
        .iter()
        .map(|n| {
            trs(
                n.translation.map(|v| v * UNITS_PER_METRE),
                n.rotation,
                n.scale,
            )
        })
        .collect();
    let mut worlds: Vec<Option<Matrix>> = vec![None; locals.len()];
    fn world(i: usize, m: &Imported, locals: &[Matrix], worlds: &mut [Option<Matrix>]) -> Matrix {
        if let Some(w) = worlds[i] {
            return w;
        }
        // (A parent loop in a broken file ends at the node itself.)
        worlds[i] = Some(locals[i]);
        let w = match m.nodes[i].parent.filter(|&p| p < locals.len() && p != i) {
            Some(p) => mul(&world(p, m, locals, worlds), &locals[i]),
            None => locals[i],
        };
        worlds[i] = Some(w);
        w
    }
    (0..locals.len())
        .map(|i| world(i, m, &locals, &mut worlds))
        .collect()
}

/// Which bone each joint goes on (`names`, their parent joints and rest
/// positions), on a skeleton with `bones` rest positions; `by_hand` first.
pub fn match_bones(
    names: &[String],
    parents: &[Option<usize>],
    places: &[[f32; 3]],
    bones: &[[f32; 3]],
    by_hand: &[(String, usize)],
) -> Vec<(usize, How)> {
    let count = bones.len();
    let mut out: Vec<Option<(usize, How)>> = names
        .iter()
        .zip(places)
        .map(|(name, at)| {
            if let Some((_, b)) = by_hand.iter().find(|(n, b)| n == name && *b < count) {
                return Some((*b, How::ByHand));
            }
            if let Some(b) = bone_of(name).filter(|&b| b < count) {
                return Some((b, How::ByName));
            }
            let far = |b: &[f32; 3]| {
                (b[0] - at[0]).powi(2) + (b[1] - at[1]).powi(2) + (b[2] - at[2]).powi(2)
            };
            bones
                .iter()
                .enumerate()
                .map(|(i, b)| (i, far(b)))
                .filter(|(_, d)| *d <= NEAR * NEAR)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| (i, How::ByPlace))
        })
        .collect();
    // The rest go with their nearest placed parent.
    for i in 0..out.len() {
        if out[i].is_some() {
            continue;
        }
        let mut at = parents[i];
        let mut steps = 0;
        let found = loop {
            match at {
                Some(p) if p < out.len() && steps < out.len() => {
                    if let Some((b, how)) = out[p].filter(|(_, how)| *how != How::WithParent) {
                        let _ = how;
                        break Some(b);
                    }
                    at = parents[p];
                    steps += 1;
                }
                _ => break None,
            }
        };
        out[i] = Some((found.unwrap_or(0), How::WithParent));
    }
    out.into_iter()
        .map(|o| o.unwrap_or((0, How::WithParent)))
        .collect()
}

/// A look's skin put on a skeleton (each bone's rest model-space matrix),
/// with joints put on bones by hand.
pub fn bind(m: &Imported, rest: &[Matrix], by_hand: &[(String, usize)]) -> Bind {
    let worlds = node_worlds(m);
    let names: Vec<String> = m
        .joints
        .iter()
        .map(|&n| m.nodes.get(n).map_or_else(String::new, |n| n.name.clone()))
        .collect();
    // A joint's parent among the joints.
    let parents: Vec<Option<usize>> = m
        .joints
        .iter()
        .map(|&n| {
            let mut at = m.nodes.get(n).and_then(|n| n.parent);
            while let Some(p) = at {
                if let Some(j) = m.joints.iter().position(|&x| x == p) {
                    return Some(j);
                }
                at = m.nodes.get(p).and_then(|n| n.parent);
            }
            None
        })
        .collect();
    let world_of = |n: usize| worlds.get(n).copied().unwrap_or(IDENTITY);
    let places: Vec<[f32; 3]> = m
        .joints
        .iter()
        .map(|&n| {
            let w = world_of(n);
            [w[12], w[13], w[14]]
        })
        .collect();
    let bone_places: Vec<[f32; 3]> = rest.iter().map(|r| [r[12], r[13], r[14]]).collect();
    let matched = match_bones(&names, &parents, &places, &bone_places, by_hand);
    let joints = m
        .joints
        .iter()
        .enumerate()
        .map(|(j, &n)| {
            let (bone, how) = matched[j];
            let joint_rest = world_of(n);
            // The inverse bind in game units (its translation scaled).
            let inverse_bind = match m.inverse_binds.get(j) {
                Some(ib) => {
                    let mut ib = *ib;
                    for v in &mut ib[12..15] {
                        *v *= UNITS_PER_METRE;
                    }
                    ib
                }
                None => inverse(&joint_rest).unwrap_or(IDENTITY),
            };
            let bone_rest_inv = rest.get(bone).and_then(inverse).unwrap_or(IDENTITY);
            Joint {
                name: names[j].clone(),
                bone,
                how,
                to_bone: mul(&bone_rest_inv, &mul(&joint_rest, &inverse_bind)),
            }
        })
        .collect();
    Bind {
        joints,
        whole: rest.first().and_then(inverse).unwrap_or(IDENTITY),
    }
}

fn apply(m: &Matrix, p: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|r| m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2] + m[12 + r])
}

/// Each part's vertex positions (game units) with the skeleton's bones
/// at `bones` (model-space matrices, as the rest matrices are).
pub fn pose(m: &Imported, bind: &Bind, bones: &[Matrix]) -> Vec<Vec<[f32; 3]>> {
    let bone = |b: usize| bones.get(b).copied().unwrap_or(IDENTITY);
    let skins: Vec<Matrix> = bind
        .joints
        .iter()
        .map(|j| mul(&bone(j.bone), &j.to_bone))
        .collect();
    let whole = mul(&bone(0), &bind.whole);
    m.parts
        .iter()
        .map(|part| {
            let skinned = !skins.is_empty() && part.joints.len() == part.positions.len();
            part.positions
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let at = p.map(|v| v * UNITS_PER_METRE);
                    if !skinned {
                        return apply(&whole, at);
                    }
                    let joints = part.joints[i];
                    let weights = part.weights.get(i).copied().unwrap_or([1., 0., 0., 0.]);
                    let total: f32 = weights.iter().sum();
                    if total <= 1e-6 {
                        return apply(&whole, at);
                    }
                    let mut out = [0.; 3];
                    for k in 0..4 {
                        let w = weights[k] / total;
                        if w == 0. {
                            continue;
                        }
                        let Some(skin) = skins.get(usize::from(joints[k])) else {
                            continue;
                        };
                        let moved = apply(skin, at);
                        for c in 0..3 {
                            out[c] += moved[c] * w;
                        }
                    }
                    out
                })
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import::{Node, Part};

    fn translate(x: f32, y: f32, z: f32) -> Matrix {
        let mut m = IDENTITY;
        m[12] = x;
        m[13] = y;
        m[14] = z;
        m
    }

    /// A two-joint skin over a three-bone skeleton: one joint by name, one
    /// by place; at rest the model shows as made, and turning the second
    /// bone moves only its vertex.
    #[test]
    fn joints_go_on_bones_by_name_and_place_and_follow_them() {
        let rest = vec![
            translate(0., 0., 0.),
            translate(0., 100., 0.),
            translate(50., 100., 0.),
        ];
        let node = |name: &str, parent: Option<usize>, t: [f32; 3]| Node {
            name: name.into(),
            parent,
            translation: t,
            rotation: [0., 0., 0., 1.],
            scale: [1.; 3],
        };
        // Metres: the second joint sits on bone 2 (0.5, 1.0, 0).
        let model = Imported {
            nodes: vec![
                node("bone_001", None, [0., 1., 0.]),
                node("RightArm", Some(0), [0.5, 0., 0.]),
            ],
            joints: vec![0, 1],
            parts: vec![Part {
                positions: vec![[0., 1., 0.], [0.6, 1., 0.]],
                joints: vec![[0, 0, 0, 0], [1, 0, 0, 0]],
                weights: vec![[1., 0., 0., 0.], [1., 0., 0., 0.]],
                indices: vec![0, 1, 0],
                ..Part::default()
            }],
            ..Imported::default()
        };
        let b = bind(&model, &rest, &[]);
        assert_eq!(
            b.joints.iter().map(|j| (j.bone, j.how)).collect::<Vec<_>>(),
            vec![(1, How::ByName), (2, How::ByPlace)]
        );
        let near = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-3);
        let still = pose(&model, &b, &rest);
        assert!(near(still[0][0], [0., 100., 0.]));
        assert!(near(still[0][1], [60., 100., 0.]));
        // Bone 2 lifted by 30: only the arm's vertex follows.
        let mut moved = rest.clone();
        moved[2] = translate(50., 130., 0.);
        let posed = pose(&model, &b, &moved);
        assert!(near(posed[0][0], [0., 100., 0.]));
        assert!(near(posed[0][1], [60., 130., 0.]));
        // By hand wins over the name.
        let b = bind(&model, &rest, &[("bone_001".into(), 0)]);
        assert_eq!((b.joints[0].bone, b.joints[0].how), (0, How::ByHand));
    }
}
