//! A person's animation read from an imported file (`import`) free of the
//! skeleton it was made on, and put on a character of the game as a motion
//! of the game's (`data::retarget`, `data::clip_import::raw_motion`): a
//! dance made on a rig of another program plays on a game character whose
//! bones are other bones. [rewrite design: the original has no importer]
//!
//! The file's skeleton is read by its joints' names: the names Mixamo
//! gives its rig (`mixamorig:LeftForeArm`), with or without the prefix,
//! and with the number a program adds behind (`_12`). Its T-pose is the
//! pose its mesh was bound in (the skin's inverse bind matrices), not the
//! pose its nodes were saved in, which is often a frame of the animation.
//! The file's axes are glTF's: y up, the person facing +z, its left at +x.
use crate::import::{Imported, sample, trs};
use data::clip_import::{Matrix, inverse, mul};
use data::retarget::{Body, Moves, PARTS, Part, Pose, turn_back, turn_in, turn_mul};

/// The part a joint's name stands for.
pub fn part_of(name: &str) -> Option<Part> {
    data::retarget::part_of(name)
}

/// Each part's node in the file and its matrix in the pose the mesh was
/// bound in (none: the file has no such joint).
fn bound(model: &Imported) -> [Option<(usize, Matrix)>; PARTS] {
    let mut out = [None; PARTS];
    for (k, &node) in model.joints.iter().enumerate() {
        let (Some(n), Some(bind)) = (model.nodes.get(node), model.inverse_binds.get(k)) else {
            continue;
        };
        let Some(part) = part_of(&n.name) else {
            continue;
        };
        if out[part as usize].is_none()
            && let Some(m) = inverse(bind)
        {
            out[part as usize] = Some((node, m));
        }
    }
    out
}

/// Every node's matrix in the file's space at `time` of clip `index`.
fn world_at(model: &Imported, index: usize, time: f32) -> Vec<Matrix> {
    let clip = model.clips.get(index);
    let local: Vec<Matrix> = model
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let (mut t, mut q, mut s) = (n.translation, n.rotation, n.scale);
            for ch in clip
                .iter()
                .flat_map(|c| &c.channels)
                .filter(|ch| ch.node == i)
            {
                let Some(v) = sample(ch, time) else { continue };
                match (ch.path.as_str(), v.as_slice()) {
                    ("translation", [x, y, z]) => t = [*x, *y, *z],
                    ("rotation", [x, y, z, w]) => q = [*x, *y, *z, *w],
                    ("scale", [x, y, z]) => s = [*x, *y, *z],
                    _ => {}
                }
            }
            trs(t, q, s)
        })
        .collect();
    let mut world: Vec<Option<Matrix>> = vec![None; local.len()];
    fn solve(i: usize, model: &Imported, local: &[Matrix], world: &mut [Option<Matrix>]) -> Matrix {
        if let Some(m) = world[i] {
            return m;
        }
        world[i] = Some(local[i]);
        let m = match model.nodes[i].parent.filter(|&p| p < local.len() && p != i) {
            Some(p) => mul(&solve(p, model, local, world), &local[i]),
            None => local[i],
        };
        world[i] = Some(m);
        m
    }
    (0..local.len())
        .map(|i| solve(i, model, &local, &mut world))
        .collect()
}

/// Clip `index` of a file as a person plays it, `rate` frames a second:
/// each part's turn from the T-pose and the hips' place over the ground.
pub fn moves(model: &Imported, index: usize, rate: f32) -> Result<Moves, String> {
    let clip = model
        .clips
        .get(index)
        .ok_or("the file has no animation of that number")?;
    let bound = bound(model);
    let Some((hips_node, hips_bind)) = bound[Part::Hips as usize] else {
        return Err(
            "the file's skeleton has no joint named Hips (the names of a Mixamo rig are read: Hips, Spine, LeftArm, LeftUpLeg, ...)"
                .into(),
        );
    };
    let named = bound.iter().flatten().count();
    if named < 8 {
        return Err(format!(
            "only {named} joints of the file's skeleton have a person's names (Hips, Spine, LeftArm, LeftUpLeg, ...)"
        ));
    }
    let feet = [
        Part::LeftFoot,
        Part::RightFoot,
        Part::LeftToe,
        Part::RightToe,
    ];
    let lowest = |of: &dyn Fn(Part) -> Option<f32>| {
        feet.iter()
            .filter_map(|p| of(*p))
            .fold(None, |low: Option<f32>, y| {
                Some(low.map_or(y, |l| l.min(y)))
            })
    };
    let bind_ground = lowest(&|p| bound[p as usize].map(|(_, m)| m[13])).unwrap_or(0.);
    let hips_height = hips_bind[13] - bind_ground;
    if hips_height <= 1e-5 {
        return Err("the file's skeleton does not stand on its feet in its T-pose".into());
    }
    let rest: [Option<[f32; 3]>; PARTS] =
        std::array::from_fn(|i| bound[i].map(|(_, m)| [m[12], m[13], m[14]]));
    let bind_back: [Option<_>; PARTS] = std::array::from_fn(|i| {
        bound[i]
            .and_then(|(_, m)| turn_in(&m))
            .map(|t| turn_back(&t))
    });
    let count = ((clip.duration * rate).round() as usize).max(1) + 1;
    let mut frames = Vec::with_capacity(count);
    let mut ground = f32::MAX;
    for f in 0..count {
        let world = world_at(model, index, f as f32 / rate);
        let turns = std::array::from_fn(|i| {
            let (node, _) = bound[i]?;
            Some(turn_mul(&turn_in(&world[node])?, bind_back[i].as_ref()?))
        });
        if let Some(low) = lowest(&|p| bound[p as usize].map(|(node, _)| world[node][13])) {
            ground = ground.min(low);
        }
        let at = world[hips_node];
        frames.push(Pose {
            turns,
            hips: [at[12], at[13], at[14]],
        });
    }
    // The ground: the lowest a foot comes in the whole clip.
    let ground = if ground == f32::MAX { 0. } else { ground };
    for pose in &mut frames {
        pose.hips[1] -= ground;
    }
    Ok(Moves {
        rest,
        hips_height,
        frames,
    })
}

/// The file's own skeleton as a target (its joints in the pose its mesh
/// was bound in) and read as a person by its names: for seeing an
/// animation on the rig it was made for.
pub fn own_body(model: &Imported) -> (Vec<i32>, Vec<Matrix>, Body) {
    let parents: Vec<i32> = model
        .joints
        .iter()
        .map(|&node| {
            model.nodes[node]
                .parent
                .and_then(|p| model.joints.iter().position(|&j| j == p))
                .map_or(-1, |p| p as i32)
        })
        .collect();
    let rest: Vec<Matrix> = model
        .inverse_binds
        .iter()
        .map(|m| inverse(m).unwrap_or(data::clip_import::IDENTITY))
        .collect();
    let mut body = Body {
        bones: [None; PARTS],
        axes: data::retarget::NO_TURN,
    };
    for (k, &node) in model.joints.iter().enumerate() {
        if let Some(p) = part_of(&model.nodes[node].name)
            && body.bones[p as usize].is_none()
        {
            body.bones[p as usize] = Some(k);
        }
    }
    (parents, rest, body)
}

/// The frames a second a game motion is made at: an event's.
pub const EVENT_RATE: f32 = 30.;

fn clip_index(file: &Imported, clip: Option<&str>) -> Result<usize, String> {
    match clip {
        Some(name) => file
            .clips
            .iter()
            .position(|c| c.name == name)
            .ok_or_else(|| format!("the file has no animation named {name}")),
        None if file.clips.is_empty() => Err("the file holds no animation".into()),
        None => Ok(0),
    }
}

/// How long clip `clip` of the file `glb` plays as a game motion
/// (`game_motion`), in event frames: its last frame's number.
pub fn game_length(glb: &[u8], clip: Option<&str>) -> Result<usize, String> {
    let file = crate::import::read_gltf(glb)?;
    let index = clip_index(&file, clip)?;
    Ok(((file.clips[index].duration * EVENT_RATE).round() as usize).max(1))
}

/// Where a game motion's actor stands and faces while it plays: the
/// place of the spot under its hips at the animation's start, and the
/// turn about the up axis there (radians, 0: as the model faces).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    pub at: [f32; 3],
    pub turn: f32,
}

/// Where a raw motion's payload holds the frame it goes back to past its
/// end (`data::clip_import::raw_motion`: its frame window's fourth word).
const RETURN_FRAME: usize = 0x90 + 16 + 76;

/// The game motion (an ANB: a BAR with one motion in it) of clip `clip`
/// of the file `glb` (its first when none is named) on the skeleton of the
/// game model file `model` (an MDLX), 30 frames a second as an event plays
/// its motions; past its end it holds its last pose. `by_hand` puts parts
/// on bones (`"left_hand"`, 57) where the skeleton is not read right.
/// `stand`: the whole motion is moved and turned there (an event's motions
/// place their actor in the room themselves); none: where the model's own
/// space has it.
pub fn game_motion(
    glb: &[u8],
    clip: Option<&str>,
    model: &[u8],
    by_hand: &[(String, usize)],
    stand: Option<Stand>,
) -> Result<Vec<u8>, String> {
    let file = crate::import::read_gltf(glb)?;
    let index = clip_index(&file, clip)?;
    let moves = moves(&file, index, EVENT_RATE)?;
    let (parents, rest) = data::clip_import::skeleton_of_file(model).map_err(|e| e.to_string())?;
    let mut body = data::retarget::find_body(&parents, &rest);
    if !by_hand.is_empty() {
        let b = body.get_or_insert(Body {
            bones: [None; PARTS],
            axes: data::retarget::NO_TURN,
        });
        for (word, bone) in by_hand {
            let part = Part::of_word(word)
                .ok_or_else(|| format!("{word} is not a part of a person (hips, left_arm, ...)"))?;
            if *bone >= parents.len() {
                return Err(format!("the model has no bone {bone}"));
            }
            b.bones[part as usize] = Some(*bone);
        }
    }
    let body = body.ok_or(
        "the model's skeleton is not read as a person standing with its arms out; its bones can be named by hand",
    )?;
    let mut frames =
        data::retarget::on_body(&moves, &parents, &rest, &body).map_err(|e| e.to_string())?;
    if let Some(stand) = stand {
        data::retarget::stand(&mut frames, &rest, &body, stand.at, stand.turn);
    }
    let mut payload = data::clip_import::raw_motion(&frames).map_err(|e| e.to_string())?;
    // It holds its last pose past its end (its return frame is its last;
    // `raw_motion` leaves a motion looping from its first).
    let last = ((frames.len() - 1) as f32).to_bits().to_le_bytes();
    if let Some(word) = payload.get_mut(RETURN_FRAME..RETURN_FRAME + 4) {
        word.copy_from_slice(&last);
    }
    Ok(data::bar::write_bar(&data::bar::Bar {
        header_field_8: 0,
        header_field_12: 0,
        items: vec![data::bar::BarItem {
            entry_type: 9,
            index: 0,
            name_bytes: *b"own\0",
            data: data::bar::BarData::Bytes(payload),
        }],
        layout: None,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rigs_joint_names_are_read() {
        assert_eq!(part_of("mixamorig:LeftForeArm_8"), Some(Part::LeftForearm));
        assert_eq!(part_of("mixamorig:Spine1_20"), Some(Part::Chest));
        assert_eq!(part_of("mixamorig:Spine_21"), Some(Part::Spine));
        assert_eq!(part_of("Hips"), Some(Part::Hips));
        assert_eq!(part_of("mixamorig1:RightUpLeg"), Some(Part::RightThigh));
        assert_eq!(part_of("mixamorig:LeftHandIndex1_6"), None);
        assert_eq!(part_of("Armature_34"), None);
    }

    /// With a file named in `MYTHRIL_PERSON_FILE` (a `.glb` of a person on
    /// a Mixamo rig): its animation is put back on its own skeleton, and
    /// every part's joint must come out where the file's own animation has
    /// it (which shows the turns, the hierarchy and the hips are carried
    /// right); its skeleton is also read as a person from its shape alone,
    /// which must name the same joints as the names do. What is read is
    /// printed.
    #[test]
    #[ignore]
    fn a_files_animation_plays_the_same_on_its_own_skeleton() {
        let Some(path) = std::env::var_os("MYTHRIL_PERSON_FILE") else {
            return;
        };
        let bytes = std::fs::read(path).unwrap();
        let file = crate::import::read_gltf(&bytes).unwrap();
        let told = moves(&file, 0, 30.).unwrap();
        let (parents, rest, body) = own_body(&file);
        println!(
            "{} frames, hips {:.3} over the ground in the T-pose, {} parts named",
            told.frames.len(),
            told.hips_height,
            body.bones.iter().flatten().count()
        );
        let frames = data::retarget::on_body(&told, &parents, &rest, &body).unwrap();
        // The file's ground against the T-pose's.
        let low = [
            Part::LeftToe,
            Part::RightToe,
            Part::LeftFoot,
            Part::RightFoot,
        ]
        .iter()
        .filter_map(|p| body.bones[*p as usize])
        .map(|b| rest[b][13])
        .fold(f32::MAX, f32::min);
        let mut worst = 0f32;
        let mut ground = f32::MAX;
        let mut worlds = Vec::new();
        for f in 0..frames.len() {
            let world = world_at(&file, 0, f as f32 / 30.);
            for p in [
                Part::LeftToe,
                Part::RightToe,
                Part::LeftFoot,
                Part::RightFoot,
            ] {
                if let Some(b) = body.bones[p as usize] {
                    ground = ground.min(world[file.joints[b]][13]);
                }
            }
            worlds.push(world);
        }
        for (f, world) in worlds.iter().enumerate() {
            for p in Part::ALL {
                let Some(b) = body.bones[p as usize] else {
                    continue;
                };
                let want = world[file.joints[b]];
                let got = frames[f][b];
                let d = ((want[12] - got[12]).powi(2)
                    + (want[13] - ground - (got[13] - low)).powi(2)
                    + (want[14] - got[14]).powi(2))
                .sqrt();
                worst = worst.max(d);
            }
        }
        println!(
            "worst joint distance {worst:.4} (the T-pose hips stand {:.3} high)",
            told.hips_height
        );
        assert!(worst < told.hips_height * 0.01, "{worst}");
        let found = data::retarget::find_body(&parents, &rest).expect("read as a person");
        println!("axes {:?}", found.axes);
        assert_eq!(found.bones, body.bones, "read by its shape as by its names");
        for p in Part::ALL {
            let name = |b: Option<usize>| {
                b.map_or("none".to_owned(), |b| {
                    file.nodes[file.joints[b]].name.clone()
                })
            };
            let (by_name, by_shape) = (body.bones[p as usize], found.bones[p as usize]);
            println!(
                "{:15} {} {}",
                p.word(),
                name(by_name),
                if by_name == by_shape {
                    "same".to_owned()
                } else {
                    format!("BY SHAPE {}", name(by_shape))
                }
            );
        }
    }
}
