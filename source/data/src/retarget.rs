//! A person's animation moved from the skeleton it was made on to another
//! person's skeleton, so a dance made on one rig plays on a character of
//! the game. [rewrite design: the original has no importer]
//!
//! Both skeletons rest in a T-pose and are read as the same parts (hips,
//! spine, neck, head, each arm's shoulder, upper arm, forearm and hand,
//! each leg's thigh, shin, foot and toe). Each frame a part of the target
//! takes the source part's turn from its own T-pose, in the room's axes
//! (not the bone's own, which differ from rig to rig). An arm's and a
//! leg's parts first take a turn that lines the target's limb up with the
//! source's where their T-poses do not point the same way, so those limbs
//! point where the source's do; the rest keep the character's bearing. The
//! hips also take the source's place over the ground, in units of how high
//! the hips stand in the T-pose, so short legs take short steps. A bone
//! that is no part (fingers, hair, clothes, a face) keeps its rest place
//! on its parent.
//!
//! The axes both sides are told in: x the person's left, y up, z the way
//! the person faces. Matrices are column-major (`clip_import::Matrix`).
use crate::clip_import::{IDENTITY, Matrix, mul, rest_locals};
use std::io;

/// A rotation: its columns.
pub type Turn = [[f32; 3]; 3];

pub const NO_TURN: Turn = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];

/// A person's parts, each the joint it turns about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Hips,
    Spine,
    Chest,
    UpperChest,
    Neck,
    Head,
    LeftShoulder,
    LeftArm,
    LeftForearm,
    LeftHand,
    RightShoulder,
    RightArm,
    RightForearm,
    RightHand,
    LeftThigh,
    LeftShin,
    LeftFoot,
    LeftToe,
    RightThigh,
    RightShin,
    RightFoot,
    RightToe,
}

pub const PARTS: usize = 22;

impl Part {
    pub const ALL: [Part; PARTS] = [
        Part::Hips,
        Part::Spine,
        Part::Chest,
        Part::UpperChest,
        Part::Neck,
        Part::Head,
        Part::LeftShoulder,
        Part::LeftArm,
        Part::LeftForearm,
        Part::LeftHand,
        Part::RightShoulder,
        Part::RightArm,
        Part::RightForearm,
        Part::RightHand,
        Part::LeftThigh,
        Part::LeftShin,
        Part::LeftFoot,
        Part::LeftToe,
        Part::RightThigh,
        Part::RightShin,
        Part::RightFoot,
        Part::RightToe,
    ];

    /// The part's name in a file (`"left_forearm"`).
    pub fn word(self) -> &'static str {
        match self {
            Part::Hips => "hips",
            Part::Spine => "spine",
            Part::Chest => "chest",
            Part::UpperChest => "upper_chest",
            Part::Neck => "neck",
            Part::Head => "head",
            Part::LeftShoulder => "left_shoulder",
            Part::LeftArm => "left_arm",
            Part::LeftForearm => "left_forearm",
            Part::LeftHand => "left_hand",
            Part::RightShoulder => "right_shoulder",
            Part::RightArm => "right_arm",
            Part::RightForearm => "right_forearm",
            Part::RightHand => "right_hand",
            Part::LeftThigh => "left_thigh",
            Part::LeftShin => "left_shin",
            Part::LeftFoot => "left_foot",
            Part::LeftToe => "left_toe",
            Part::RightThigh => "right_thigh",
            Part::RightShin => "right_shin",
            Part::RightFoot => "right_foot",
            Part::RightToe => "right_toe",
        }
    }

    pub fn of_word(word: &str) -> Option<Part> {
        Part::ALL.into_iter().find(|p| p.word() == word)
    }

    /// The parts further along the body from this one, nearest first: a
    /// limb points from its joint to the first of these the skeleton has.
    fn next(self) -> &'static [Part] {
        use Part::*;
        match self {
            Hips => &[Spine, Chest, UpperChest, Neck, Head],
            Spine => &[Chest, UpperChest, Neck, Head],
            Chest => &[UpperChest, Neck, Head],
            UpperChest => &[Neck, Head],
            Neck => &[Head],
            LeftShoulder => &[LeftArm],
            LeftArm => &[LeftForearm],
            LeftForearm => &[LeftHand],
            RightShoulder => &[RightArm],
            RightArm => &[RightForearm],
            RightForearm => &[RightHand],
            LeftThigh => &[LeftShin],
            LeftShin => &[LeftFoot],
            LeftFoot => &[LeftToe],
            RightThigh => &[RightShin],
            RightShin => &[RightFoot],
            RightFoot => &[RightToe],
            Head | LeftHand | RightHand | LeftToe | RightToe => &[],
        }
    }

    /// The part is lined up with the source's (`on_body`): an arm or a leg,
    /// whose joints must point where the source's do for a hand or a foot
    /// to come where the source's does. A spine, a neck, a head and a
    /// collar keep the character's own bearing instead, and a foot and its
    /// toes stay flat on the ground when the source's are, whatever the
    /// shoes (an ankle stands higher over the toes in big ones).
    fn lined(self) -> bool {
        use Part::*;
        matches!(
            self,
            LeftArm
                | LeftForearm
                | LeftHand
                | RightArm
                | RightForearm
                | RightHand
                | LeftThigh
                | LeftShin
                | RightThigh
                | RightShin
        )
    }

    /// The part this one hangs from (the hips hang from nothing).
    fn before(self) -> Option<Part> {
        use Part::*;
        Some(match self {
            Hips => return None,
            Spine | LeftThigh | RightThigh => Hips,
            Chest => Spine,
            UpperChest => Chest,
            Neck | LeftShoulder | RightShoulder => UpperChest,
            Head => Neck,
            LeftArm => LeftShoulder,
            LeftForearm => LeftArm,
            LeftHand => LeftForearm,
            RightArm => RightShoulder,
            RightForearm => RightArm,
            RightHand => RightForearm,
            LeftShin => LeftThigh,
            LeftFoot => LeftShin,
            LeftToe => LeftFoot,
            RightShin => RightThigh,
            RightFoot => RightShin,
            RightToe => RightFoot,
        })
    }
}

/// One frame of a person's animation.
#[derive(Clone, Debug, PartialEq)]
pub struct Pose {
    /// Each part's turn from its T-pose (none: the source has no such
    /// part).
    pub turns: [Option<Turn>; PARTS],
    /// Where the hips are: x and z from where the source stands, y over
    /// the ground.
    pub hips: [f32; 3],
}

/// A person's animation, free of the skeleton it was made on.
#[derive(Clone, Debug, PartialEq)]
pub struct Moves {
    /// Where each part's joint is in the T-pose (none: no such part).
    pub rest: [Option<[f32; 3]>; PARTS],
    /// How high the hips stand over the ground in the T-pose.
    pub hips_height: f32,
    pub frames: Vec<Pose>,
}

/// A skeleton read as a person: the bone of each part, and the person's
/// left, up and forward in the model's space.
#[derive(Clone, Debug, PartialEq)]
pub struct Body {
    pub bones: [Option<usize>; PARTS],
    pub axes: Turn,
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn long(a: [f32; 3]) -> f32 {
    dot(a, a).sqrt()
}

fn unit(a: [f32; 3]) -> Option<[f32; 3]> {
    let n = dot(a, a).sqrt();
    (n > 1e-5).then(|| [a[0] / n, a[1] / n, a[2] / n])
}

/// `a * b`.
pub fn turn_mul(a: &Turn, b: &Turn) -> Turn {
    std::array::from_fn(|c| turn_of(a, b[c]))
}

/// `a` turning `v`.
pub fn turn_of(a: &Turn, v: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|r| a[0][r] * v[0] + a[1][r] * v[1] + a[2][r] * v[2])
}

/// A rotation's inverse (its transpose).
pub fn turn_back(a: &Turn) -> Turn {
    std::array::from_fn(|c| std::array::from_fn(|r| a[r][c]))
}

/// The rotation in a matrix's upper block, its scale taken out (none: a
/// flat one).
pub fn turn_in(m: &Matrix) -> Option<Turn> {
    let x = unit([m[0], m[1], m[2]])?;
    let y = [m[4], m[5], m[6]];
    // Made square again: y against x, z from both.
    let y = unit(sub(y, x.map(|v| v * dot(x, y))))?;
    let mut z = cross(x, y);
    if dot(z, [m[8], m[9], m[10]]) < 0. {
        z = z.map(|v| -v);
    }
    Some([x, y, z])
}

/// The shortest turn that takes direction `from` to direction `to` (both
/// of length one).
pub fn turn_between(from: [f32; 3], to: [f32; 3]) -> Turn {
    let c = dot(from, to).clamp(-1., 1.);
    let axis = cross(from, to);
    let s2 = dot(axis, axis);
    if s2 < 1e-10 {
        if c > 0. {
            return NO_TURN;
        }
        // Opposite: half a turn about any axis across it.
        let other = if from[0].abs() < 0.9 {
            [1., 0., 0.]
        } else {
            [0., 1., 0.]
        };
        let a = unit(cross(from, other)).unwrap_or([0., 0., 1.]);
        return std::array::from_fn(|col| {
            std::array::from_fn(|r| 2. * a[r] * a[col] - if r == col { 1. } else { 0. })
        });
    }
    // Rodrigues with the axis left unscaled: R = c I + [k]x + k kT / (1 + c).
    let k = axis;
    let f = 1. / (1. + c);
    std::array::from_fn(|col| {
        std::array::from_fn(|r| {
            let skew = match (r, col) {
                (0, 1) => -k[2],
                (0, 2) => k[1],
                (1, 0) => k[2],
                (1, 2) => -k[0],
                (2, 0) => -k[1],
                (2, 1) => k[0],
                _ => 0.,
            };
            (if r == col { c } else { 0. }) + skew + k[r] * k[col] * f
        })
    })
}

fn place(m: &Matrix) -> [f32; 3] {
    [m[12], m[13], m[14]]
}

/// The first of `parts` the body has, with its bone.
fn first_of(body: &Body, parts: &[Part]) -> Option<usize> {
    parts.iter().find_map(|p| body.bones[*p as usize])
}

/// The ground under a body posed as `pose` (each bone's model-space
/// matrix): how high its lowest foot or toe is along its up axis (the
/// model's origin without them).
fn ground_of(body: &Body, pose: &[Matrix]) -> f32 {
    let up = body.axes[1];
    [
        Part::LeftFoot,
        Part::RightFoot,
        Part::LeftToe,
        Part::RightToe,
    ]
    .iter()
    .filter_map(|p| body.bones[*p as usize])
    .filter_map(|b| pose.get(b))
    .map(|m| dot(place(m), up))
    .fold(None, |low: Option<f32>, h| {
        Some(low.map_or(h, |l| l.min(h)))
    })
    .unwrap_or(0.)
}

/// The spot on the ground (`ground` high along the body's up axis) under
/// the point `at`.
fn under_at(body: &Body, at: [f32; 3], ground: f32) -> [f32; 3] {
    let up = body.axes[1];
    let off = dot(at, up) - ground;
    [
        at[0] - up[0] * off,
        at[1] - up[1] * off,
        at[2] - up[2] * off,
    ]
}

/// Where a person posed as `now` (each bone's model-space matrix) stands
/// and faces: the spot on the ground under its hips (the ground: its
/// lowest foot or toe now), and how far its hips are turned about the up
/// axis from the way the body faces at rest (radians; a pose lying flat
/// has no such turn: 0). None: the body has no hips.
pub fn standing(rest: &[Matrix], body: &Body, now: &[Matrix]) -> Option<([f32; 3], f32)> {
    let hips = body.bones[Part::Hips as usize]?;
    let (at_rest, at_now) = (rest.get(hips)?, now.get(hips)?);
    let spot = under_at(body, place(at_now), ground_of(body, now));
    let (up, forward) = (body.axes[1], body.axes[2]);
    let turn = turn_in(at_rest)
        .zip(turn_in(at_now))
        .and_then(|(was, is)| {
            let faces = turn_of(&turn_mul(&is, &turn_back(&was)), forward);
            let flat = unit(sub(faces, up.map(|v| v * dot(faces, up))))?;
            Some(dot(cross(forward, flat), up).atan2(dot(forward, flat)))
        })
        .unwrap_or(0.);
    Some((spot, turn))
}

/// A motion's frames (`on_body`) moved to where its actor stands: the
/// spot under the hips of the first frame goes to `at`, and the whole
/// motion is turned by `turn` about the up axis through it (`standing`
/// tells both of a pose). An event's motions place their actor in the
/// room themselves, so a motion made in the model's own space would
/// otherwise play at the room's origin.
pub fn stand(frames: &mut [Vec<Matrix>], rest: &[Matrix], body: &Body, at: [f32; 3], turn: f32) {
    let Some(first) = body.bones[Part::Hips as usize]
        .and_then(|hips| frames.first().and_then(|f| f.get(hips)))
        .map(place)
    else {
        return;
    };
    let from = under_at(body, first, ground_of(body, rest));
    let up = body.axes[1];
    let (sin, cos) = turn.sin_cos();
    // Rodrigues about `up`: v cos + (up x v) sin + up (up . v) (1 - cos).
    let turned = |v: [f32; 3]| {
        let (side, along) = (cross(up, v), dot(up, v) * (1. - cos));
        std::array::from_fn::<f32, 3, _>(|i| v[i] * cos + side[i] * sin + up[i] * along)
    };
    let (x, y, z) = (
        turned([1., 0., 0.]),
        turned([0., 1., 0.]),
        turned([0., 0., 1.]),
    );
    let back = turned(from);
    let to: Matrix = [
        x[0],
        x[1],
        x[2],
        0.,
        y[0],
        y[1],
        y[2],
        0.,
        z[0],
        z[1],
        z[2],
        0.,
        at[0] - back[0],
        at[1] - back[1],
        at[2] - back[2],
        1.,
    ];
    for m in frames.iter_mut().flatten() {
        *m = mul(&to, m);
    }
}

/// The animation on a skeleton (each bone's parent, -1 for none, and its
/// rest model-space matrix) read as `body`: each frame's model-space
/// matrices, for `clip_import::raw_motion`.
pub fn on_body(
    moves: &Moves,
    parents: &[i32],
    rest: &[Matrix],
    body: &Body,
) -> io::Result<Vec<Vec<Matrix>>> {
    let bones = parents.len();
    if rest.len() != bones || bones == 0 {
        return Err(io::Error::other("the skeleton's rest pose does not fit it"));
    }
    let Some(hips) = body.bones[Part::Hips as usize].filter(|&b| b < bones) else {
        return Err(io::Error::other("the skeleton has no hips to move"));
    };
    if moves.rest[Part::Hips as usize].is_none() || moves.hips_height <= 1e-5 {
        return Err(io::Error::other("the animation has no hips"));
    }
    let axes = body.axes;
    let axes_back = turn_back(&axes);
    let up = axes[1];
    let ground = ground_of(body, rest);
    let scale = (dot(place(&rest[hips]), up) - ground) / moves.hips_height;
    // The turn that lines each arm's and leg's part up with the source's
    // (a hand, which has no limb of its own, takes its forearm's).
    let mut lined: [Option<Turn>; PARTS] = [None; PARTS];
    for p in Part::ALL {
        let i = p as usize;
        let Some(bone) = body.bones[i].filter(|&b| b < bones) else {
            continue;
        };
        if !p.lined() {
            continue;
        }
        // (The first further part both have that is somewhere else: a
        // doubled bone stands where its parent does.)
        let own = p.next().iter().find_map(|n| {
            let to = first_of(body, &[*n])?;
            let target = unit(sub(place(rest.get(to)?), place(&rest[bone])))?;
            let source = unit(sub(moves.rest[*n as usize]?, moves.rest[i]?))?;
            Some(turn_between(target, turn_of(&axes, source)))
        });
        lined[i] = own.or_else(|| {
            let mut before = p.before().filter(|b| b.lined());
            while let Some(b) = before {
                if let Some(t) = lined[b as usize] {
                    return Some(t);
                }
                before = b.before().filter(|b| b.lined());
            }
            None
        });
    }
    let part_of_bone: Vec<Option<Part>> = (0..bones)
        .map(|b| {
            Part::ALL
                .into_iter()
                .find(|p| body.bones[*p as usize] == Some(b))
        })
        .collect();
    let rest_local = rest_locals(parents, rest);
    let legs = legs_of(moves, parents, rest, body);
    let reach = legs.as_ref().map(|l| (l[0].reach + l[1].reach) / 2.);
    let high = |v: [f32; 3]| dot(v, up);
    let mut out = Vec::with_capacity(moves.frames.len());
    for pose in &moves.frames {
        let mut world: Vec<Option<Matrix>> = vec![None; bones];
        for b in 0..bones {
            solve(
                b,
                parents,
                rest,
                &rest_local,
                &part_of_bone,
                pose,
                &lined,
                (&axes, &axes_back),
                &mut world,
            );
        }
        let mut frame: Vec<Matrix> = world.into_iter().map(|m| m.unwrap_or(IDENTITY)).collect();
        // Where each foot goes (legs both sides read alike): its ankle as
        // far from its thigh's joint as the source's, in leg lengths, and
        // as high over the ground as the source's foot is over its own.
        let feet = legs.as_ref().zip(reach).map(|(legs, reach)| {
            let feet: [Foot; 2] =
                std::array::from_fn(|i| legs[i].foot(moves, pose, &frame, up, reach));
            // The hips stand where both legs reach: the lower of the two
            // heights that put a thigh's joint over its ankle as the
            // source's is.
            let hips_high = feet
                .iter()
                .zip(legs)
                .map(|(foot, leg)| {
                    foot.ankle_high + reach * foot.thigh_over
                        - (high(place(&frame[leg.bones[0]])) - high(place(&frame[hips])))
                })
                .fold(f32::MAX, f32::min);
            (feet, hips_high)
        });
        // The hips' place, and everything under them with it.
        let at = match (&feet, reach) {
            (Some((_, hips_high)), Some(reach)) => {
                let to = turn_of(&axes, [pose.hips[0] * reach, 0., pose.hips[2] * reach]);
                add(to, up.map(|v| v * hips_high))
            }
            _ => {
                let to = turn_of(&axes, pose.hips.map(|v| v * scale));
                add(to, up.map(|v| v * ground))
            }
        };
        let by = sub(at, place(&frame[hips]));
        for (b, m) in frame.iter_mut().enumerate().take(bones) {
            if under(b, hips, parents) {
                m[12] += by[0];
                m[13] += by[1];
                m[14] += by[2];
            }
        }
        if let (Some(legs), Some((feet, _)), Some(reach)) = (&legs, &feet, reach) {
            for (leg, foot) in legs.iter().zip(feet) {
                leg.reach_for(foot, reach, &axes, &mut frame);
            }
        }
        out.push(frame);
    }
    Ok(out)
}

/// A leg both the source and the target have whole: its thigh, shin and
/// foot. The target's foot is put where the source's is by reach (the
/// knee bent as far as that takes), since the same turns on legs of other
/// proportions leave a foot off the ground or under it.
struct Leg {
    /// The thigh's, shin's and foot's parts and bones, and the toe's when
    /// both have one.
    parts: [Part; 3],
    bones: [usize; 3],
    toe: Option<(Part, usize)>,
    /// How long the thigh and the shin are.
    thigh: f32,
    shin: f32,
    /// The target's leg in lengths of the source's.
    reach: f32,
    /// How high the ankle and the toes' joint rest along the body's up
    /// axis (the toes' as the ankle's without a toe).
    ankle_rest: f32,
    toe_rest: f32,
    /// The bones that go with the thigh (0), the shin (1) and the foot (2).
    carried: Vec<Option<u8>>,
}

/// Where a leg's foot goes this frame.
struct Foot {
    /// How high the ankle goes along the body's up axis.
    ankle_high: f32,
    /// How far the source's thigh joint is over its ankle, and its ankle
    /// from its thigh joint across the ground (x, z), in the source's size.
    thigh_over: f32,
    across: [f32; 2],
}

/// Both legs, when the source and the target have both whole.
fn legs_of(moves: &Moves, parents: &[i32], rest: &[Matrix], body: &Body) -> Option<[Leg; 2]> {
    use Part::*;
    let bones = parents.len();
    let up = body.axes[1];
    let leg = |parts: [Part; 3], toe: Part| -> Option<Leg> {
        let bone = |p: Part| body.bones[p as usize].filter(|&b| b < bones);
        let told = |p: Part| moves.rest[p as usize];
        let at = [bone(parts[0])?, bone(parts[1])?, bone(parts[2])?];
        let from = [told(parts[0])?, told(parts[1])?, told(parts[2])?];
        let thigh = long(sub(place(&rest[at[1]]), place(&rest[at[0]])));
        let shin = long(sub(place(&rest[at[2]]), place(&rest[at[1]])));
        let source = long(sub(from[1], from[0])) + long(sub(from[2], from[1]));
        if thigh <= 1e-5 || shin <= 1e-5 || source <= 1e-5 {
            return None;
        }
        let toe = bone(toe).filter(|_| told(toe).is_some()).map(|b| (toe, b));
        let ankle_rest = dot(place(&rest[at[2]]), up);
        Some(Leg {
            parts,
            bones: at,
            toe,
            thigh,
            shin,
            reach: (thigh + shin) / source,
            ankle_rest,
            toe_rest: toe.map_or(ankle_rest, |(_, b)| dot(place(&rest[b]), up)),
            carried: (0..bones)
                .map(|b| {
                    (0..3u8)
                        .rev()
                        .find(|&i| under(b, at[usize::from(i)], parents))
                })
                .collect(),
        })
    };
    moves.rest[Hips as usize]?;
    Some([
        leg([LeftThigh, LeftShin, LeftFoot], LeftToe)?,
        leg([RightThigh, RightShin, RightFoot], RightToe)?,
    ])
}

impl Leg {
    /// Where the foot goes: read from the source's leg this frame (its
    /// joints from the hips down, each part's limb turned as the part is)
    /// and from how the target's foot is turned in `frame`.
    fn foot(&self, moves: &Moves, pose: &Pose, frame: &[Matrix], up: [f32; 3], reach: f32) -> Foot {
        let told = |p: Part| moves.rest[p as usize].unwrap_or([0.; 3]);
        let limb = |by: Part, from: Part, to: Part| {
            let v = sub(told(to), told(from));
            pose.turns[by as usize].map_or(v, |t| turn_of(&t, v))
        };
        let [thigh, shin, foot] = self.parts;
        let s_thigh = add(pose.hips, limb(Part::Hips, Part::Hips, thigh));
        let s_ankle = add(
            add(s_thigh, limb(thigh, thigh, shin)),
            limb(shin, shin, foot),
        );
        // How far the source's foot is clear of the ground: the lower of
        // its ankle and its toes' joint, over where each rests on the
        // ground of its T-pose.
        let ground = told(Part::Hips)[1] - moves.hips_height;
        let mut clear = s_ankle[1] - (told(foot)[1] - ground);
        if let Some((toe, _)) = self.toe {
            let s_toe = add(s_ankle, limb(foot, foot, toe));
            clear = clear.min(s_toe[1] - (told(toe)[1] - ground));
        }
        // The target's ankle stands as high as it rests, or as high as
        // keeps its toes' joint from going under where that rests (a heel
        // raised), and over that by as much as the source's foot is clear.
        let mut stands = self.ankle_rest;
        if let Some((_, toe)) = self.toe {
            let toes_under = dot(sub(place(&frame[self.bones[2]]), place(&frame[toe])), up);
            stands = stands.max(self.toe_rest + toes_under);
        }
        Foot {
            ankle_high: stands + reach * clear,
            thigh_over: s_thigh[1] - s_ankle[1],
            across: [s_ankle[0] - s_thigh[0], s_ankle[2] - s_thigh[2]],
        }
    }

    /// The leg in `frame` bent so its ankle comes to where `foot` says,
    /// from where its thigh's joint is now: the knee keeps bending the way
    /// it does, the foot keeps its own turn, and every bone carried by the
    /// thigh, the shin or the foot goes with it.
    fn reach_for(&self, foot: &Foot, reach: f32, axes: &Turn, frame: &mut [Matrix]) {
        let up = axes[1];
        let [thigh, shin, ankle] = self.bones;
        let (hip, knee, was) = (
            place(&frame[thigh]),
            place(&frame[shin]),
            place(&frame[ankle]),
        );
        let across = turn_of(axes, [foot.across[0] * reach, 0., foot.across[1] * reach]);
        let flat = sub(hip, up.map(|v| v * dot(hip, up)));
        let to = add(add(flat, across), up.map(|v| v * foot.ankle_high));
        let (l1, l2) = (self.thigh, self.shin);
        // (Never quite straight, and never further than the leg is long.)
        let far = long(sub(to, hip)).clamp((l1 - l2).abs() + (l1 + l2) * 1e-4, (l1 + l2) * 0.9999);
        let dir = unit(sub(to, hip)).unwrap_or(up.map(|v| -v));
        let along = (l1 * l1 + far * far - l2 * l2) / (2. * far);
        let out = (l1 * l1 - along * along).max(0.).sqrt();
        // The knee bends the way it does now (forward from a straight leg).
        let now = sub(knee, hip);
        let across_leg = |v: [f32; 3]| unit(sub(v, dir.map(|d| d * dot(v, dir))));
        let pole = across_leg(now)
            .or_else(|| across_leg(axes[2]))
            .unwrap_or(axes[0]);
        let knee_to = add(hip, add(dir.map(|v| v * along), pole.map(|v| v * out)));
        let ankle_to = add(hip, dir.map(|v| v * far));
        let (Some(a), Some(b), Some(c), Some(d)) = (
            unit(now),
            unit(sub(knee_to, hip)),
            unit(sub(was, knee)),
            unit(sub(ankle_to, knee_to)),
        ) else {
            return;
        };
        let (thigh_turn, shin_turn) = (turn_between(a, b), turn_between(c, d));
        for (m, carried) in frame.iter_mut().zip(&self.carried) {
            let (turn, about, to) = match carried {
                Some(0) => (Some(&thigh_turn), hip, hip),
                Some(1) => (Some(&shin_turn), knee, knee_to),
                Some(_) => (None, was, ankle_to),
                None => continue,
            };
            let mut from = sub(place(m), about);
            if let Some(t) = turn {
                for c in 0..3 {
                    let v = turn_of(t, [m[c * 4], m[c * 4 + 1], m[c * 4 + 2]]);
                    m[c * 4..c * 4 + 3].copy_from_slice(&v);
                }
                from = turn_of(t, from);
            }
            m[12..15].copy_from_slice(&add(to, from));
        }
    }
}

/// Bone `b` is `top` or hangs under it.
fn under(mut b: usize, top: usize, parents: &[i32]) -> bool {
    for _ in 0..parents.len() {
        if b == top {
            return true;
        }
        match usize::try_from(parents[b]).ok().filter(|&p| p != b) {
            Some(p) => b = p,
            None => return false,
        }
    }
    false
}

/// Bone `b`'s model-space matrix this frame, its parents' first.
#[allow(clippy::too_many_arguments)]
fn solve(
    b: usize,
    parents: &[i32],
    rest: &[Matrix],
    rest_local: &[Matrix],
    part_of_bone: &[Option<Part>],
    pose: &Pose,
    lined: &[Option<Turn>; PARTS],
    axes: (&Turn, &Turn),
    world: &mut Vec<Option<Matrix>>,
) -> Matrix {
    if let Some(m) = world[b] {
        return m;
    }
    // (Held as its rest while its parents are solved, so a loop ends.)
    world[b] = Some(rest[b]);
    let parent = usize::try_from(parents[b])
        .ok()
        .filter(|&p| p < parents.len() && p != b);
    let carried = match parent {
        Some(p) => {
            let above = solve(
                p,
                parents,
                rest,
                rest_local,
                part_of_bone,
                pose,
                lined,
                axes,
                world,
            );
            mul(&above, &rest_local[b])
        }
        None => rest_local[b],
    };
    let turned = part_of_bone[b].and_then(|p| {
        let turn = pose.turns[p as usize]?;
        // The source's turn in the model's axes, after the lining up.
        let mut t = turn_mul(&turn_mul(axes.0, &turn), axes.1);
        if let Some(l) = &lined[p as usize] {
            t = turn_mul(&t, l);
        }
        let mut m = rest[b];
        for c in 0..3 {
            let v = turn_of(&t, [rest[b][c * 4], rest[b][c * 4 + 1], rest[b][c * 4 + 2]]);
            m[c * 4..c * 4 + 3].copy_from_slice(&v);
        }
        // It stays on its parent where its rest puts it.
        m[12..15].copy_from_slice(&carried[12..15]);
        Some(m)
    });
    let m = turned.unwrap_or(carried);
    world[b] = Some(m);
    m
}

/// A T-posed skeleton read as a person, from where its bones are: the
/// hands are the bones furthest to either side, the feet the lowest under
/// the hips, the head the highest over them, and the joints between are
/// the bones on the way that stand where an elbow, a knee or a collar
/// does. None: it is not shaped like a person standing with its arms out.
///
/// `parents` are each bone's parent (-1 for none) and `rest` its
/// model-space rest matrix.
pub fn find_body(parents: &[i32], rest: &[Matrix]) -> Option<Body> {
    let bones = parents.len();
    if bones < 8 || rest.len() != bones {
        return None;
    }
    let at: Vec<[f32; 3]> = rest.iter().map(place).collect();
    let up_to = |b: usize| -> Vec<usize> {
        // The bone and its parents, to the root.
        let mut chain = vec![b];
        let mut now = b;
        while let Some(p) = usize::try_from(parents[now])
            .ok()
            .filter(|&p| p < bones && !chain.contains(&p))
        {
            chain.push(p);
            now = p;
        }
        chain
    };
    // The axes. A person with its arms out is thin from front to back, so
    // forward is the axis the bones reach least along. Of the other two,
    // side to side is the one with a bone for every bone across the middle
    // (a left for every right), up the one without (no feet over a head).
    let spread = |axis: usize| {
        at.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| {
            (lo.min(p[axis]), hi.max(p[axis]))
        })
    };
    let size = |axis: usize| {
        let (lo, hi) = spread(axis);
        hi - lo
    };
    let other = (0..3).min_by(|&a, &b| size(a).total_cmp(&size(b)))?;
    let pair: Vec<usize> = (0..3).filter(|&a| a != other).collect();
    if size(pair[0]) <= 1e-3 || size(pair[1]) <= 1e-3 {
        return None;
    }
    // How far, on average, a bone is from the nearest bone to its place
    // mirrored along `axis` about the middle of the axis's reach.
    let uneven = |axis: usize| {
        let (lo, hi) = spread(axis);
        let total: f32 = at
            .iter()
            .map(|p| {
                let mut m = *p;
                m[axis] = lo + hi - p[axis];
                at.iter()
                    .map(|q| dot(sub(*q, m), sub(*q, m)))
                    .fold(f32::MAX, f32::min)
                    .sqrt()
            })
            .sum();
        total / at.len() as f32 / (hi - lo)
    };
    let (wide, tall) = if uneven(pair[0]) <= uneven(pair[1]) {
        (pair[0], pair[1])
    } else {
        (pair[1], pair[0])
    };
    // The hands: the furthest bone each way.
    let far = |sign: f32| {
        (0..bones).max_by(|&a, &b| (at[a][wide] * sign).total_cmp(&(at[b][wide] * sign)))
    };
    let (tip_a, tip_b) = (far(1.)?, far(-1.)?);
    // Up: the hands are held over the middle of the body.
    let (lo, hi) = spread(tall);
    let hands = (at[tip_a][tall] + at[tip_b][tall]) / 2.;
    let mut up = [0.; 3];
    up[tall] = if hands >= (lo + hi) / 2. { 1. } else { -1. };
    let height = |b: usize| dot(at[b], up);
    // The last bone over both hands: the chest, where the arms part.
    let (chain_a, chain_b) = (up_to(tip_a), up_to(tip_b));
    let chest = *chain_a.iter().find(|b| chain_b.contains(b))?;
    if chest == tip_a || chest == tip_b {
        return None;
    }
    // Bones that stand in one place: many rigs double a bone on its parent
    // (one to turn, one to twist), and a part is the first of such a run,
    // which carries the rest.
    let near = size(tall) * 0.002;
    let apart = |a: usize, b: usize| {
        let d = sub(at[a], at[b]);
        dot(d, d).sqrt()
    };
    let first_at = |chain: &[usize], b: usize| -> usize {
        let Some(mut i) = chain.iter().position(|&x| x == b) else {
            return b;
        };
        while i > 0 && apart(chain[i - 1], chain[i]) <= near {
            i -= 1;
        }
        chain[i]
    };
    let children = |b: usize| -> Vec<usize> {
        (0..bones)
            .filter(|&c| usize::try_from(parents[c]).ok() == Some(b) && c != b)
            .collect()
    };
    // The feet: the lowest bones whose chains leave the spine below the
    // chest, one each side.
    let spine_chain = up_to(chest);
    let leaves_at = |b: usize| -> Option<usize> {
        // The bone of the spine chain a bone hangs from, when it is not the
        // chest itself or over it.
        let chain = up_to(b);
        let join = *chain.iter().find(|x| spine_chain.contains(x))?;
        (join != chest && !chain.contains(&chest)).then_some(join)
    };
    let aside = size(wide) * 0.02;
    let low = |sign: f32| {
        (0..bones)
            .filter(|&b| leaves_at(b).is_some() && (at[b][wide] - at[chest][wide]) * sign > aside)
            .min_by(|&a, &b| height(a).total_cmp(&height(b)))
    };
    let (foot_a, foot_b) = (low(1.)?, low(-1.)?);
    let hips = leaves_at(foot_a)?;
    if leaves_at(foot_b)? != hips {
        // Legs that leave the spine at different bones.
        return None;
    }
    // Where a foot ends: the bone furthest from the lowest among those
    // hanging from it (on some rigs the toes hang from a bone on the ground
    // under the ankle), or the lowest itself.
    let end_of = |low: usize| -> usize {
        (0..bones)
            .filter(|&b| under(b, low, parents))
            .max_by(|&a, &b| apart(a, low).total_cmp(&apart(b, low)))
            .unwrap_or(low)
    };
    let (end_a, end_b) = (end_of(foot_a), end_of(foot_b));
    // A leg: the chain down to the foot's end from the first bone that
    // carries this leg alone (a pelvis may carry both).
    let leg_of = |end: usize, other: usize| -> Option<Vec<usize>> {
        let chain = up_to(end);
        let top = chain.iter().position(|&b| b == hips)?;
        let shared = up_to(other);
        let leg: Vec<usize> = chain[..top]
            .iter()
            .rev()
            .copied()
            .skip_while(|b| shared.contains(b))
            .collect();
        (!leg.is_empty()).then_some(leg)
    };
    let (leg_a, leg_b) = (leg_of(end_a, end_b)?, leg_of(end_b, end_a)?);
    // Forward: the feet's ends stand in front of the thighs.
    let front: f32 = [&leg_a, &leg_b]
        .iter()
        .map(|leg| at[*leg.last().unwrap()][other] - at[leg[0]][other])
        .sum();
    let mut forward = [0.; 3];
    forward[other] = if front >= 0. { 1. } else { -1. };
    let left = cross(up, forward);
    let leftness = |b: usize| dot(at[b], left);
    let ahead = |b: usize| dot(at[b], forward);
    // A limb's joints along its chain: the bones nearest the heights (or
    // reaches) a joint stands at.
    let limb = |chain: &[usize], measure: &dyn Fn(usize) -> f32, stops: &[f32]| -> Vec<usize> {
        let (from, to) = (measure(chain[0]), measure(*chain.last().unwrap()));
        stops
            .iter()
            .map(|s| {
                let want = from + (to - from) * s;
                *chain
                    .iter()
                    .min_by(|&&a, &&b| {
                        (measure(a) - want)
                            .abs()
                            .total_cmp(&(measure(b) - want).abs())
                    })
                    .unwrap()
            })
            .collect()
    };
    let mut body = Body {
        bones: [None; PARTS],
        axes: [left, up, forward],
    };
    let mut set = |p: Part, b: usize| body.bones[p as usize] = Some(b);
    set(Part::Hips, hips);
    // The legs: the thigh at the chain's top, the ankle where the chain
    // stops going down (the last bone clearly over the foot's end and
    // behind it, or the lowest of a leg with no toes), the knee the bone
    // nearest half way, the toe the first bone clearly in front of the
    // ankle.
    for (leg, is_left) in [
        (&leg_a, leftness(foot_a) > 0.),
        (&leg_b, leftness(foot_b) > 0.),
    ] {
        let (thigh, shin, foot, toe) = if is_left {
            (
                Part::LeftThigh,
                Part::LeftShin,
                Part::LeftFoot,
                Part::LeftToe,
            )
        } else {
            (
                Part::RightThigh,
                Part::RightShin,
                Part::RightFoot,
                Part::RightToe,
            )
        };
        let top = leg[0];
        let end = *leg.last().unwrap();
        let lowest = *leg
            .iter()
            .min_by(|&&a, &&b| height(a).total_cmp(&height(b)))
            .unwrap();
        let drop = height(top) - height(lowest);
        if drop <= 1e-3 {
            return None;
        }
        let ankle = leg
            .iter()
            .rev()
            .copied()
            .find(|&b| {
                b != end
                    && height(b) - height(end) > drop * 0.03
                    && ahead(end) - ahead(b) > drop * 0.05
            })
            .unwrap_or(lowest);
        let ankle = first_at(leg, ankle);
        let upper: Vec<usize> = leg
            .iter()
            .copied()
            .take_while(|&b| b != ankle)
            .chain([ankle])
            .collect();
        let knee = first_at(leg, limb(&upper, &height, &[0.5])[0]);
        set(thigh, top);
        if knee != top && knee != ankle {
            set(shin, knee);
        }
        set(foot, ankle);
        if let Some(next) = leg
            .iter()
            .copied()
            .skip_while(|&b| b != ankle)
            .skip(1)
            .find(|&b| ahead(b) - ahead(ankle) > drop * 0.05)
        {
            set(toe, next);
        }
    }
    // The spine: the bones from the hips up to the chest, one of each run
    // standing in one place.
    let mut between: Vec<usize> = Vec::new();
    for b in spine_chain
        .iter()
        .copied()
        .take_while(|&b| b != hips)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
    {
        if between.last().is_none_or(|&l| apart(l, b) > near) {
            between.push(b);
        }
    }
    // (`between` runs from just over the hips to the chest.)
    match between.len() {
        0 => {}
        1 => set(Part::UpperChest, between[0]),
        2 => {
            set(Part::Spine, between[0]);
            set(Part::UpperChest, between[1]);
        }
        n => {
            set(Part::Spine, between[0]);
            set(Part::Chest, between[n / 2]);
            set(Part::UpperChest, between[n - 1]);
        }
    }
    // The arms: from the chest out to the furthest bone. The hand is the
    // wrist: the first bone within a palm of where the fingers part (the
    // last on the chain with more than one child chain going on outward;
    // on some rigs that is a bone in the palm). The elbow is half way from
    // the shoulder to it, the collar the bone before the shoulder.
    for tip in [tip_a, tip_b] {
        let chain = up_to(tip);
        let top = chain.iter().position(|&b| b == chest)?;
        let arm: Vec<usize> = chain[..top].iter().rev().copied().collect();
        if arm.len() < 3 {
            return None;
        }
        let is_left = leftness(tip) > 0.;
        let reach = |b: usize| (leftness(b) - leftness(chest)).abs();
        let span = reach(tip);
        if span <= 1e-3 {
            return None;
        }
        let parting = arm
            .iter()
            .rev()
            .copied()
            .find(|&b| {
                children(b)
                    .iter()
                    .filter(|&&c| reach(c) > reach(b) + span * 0.005)
                    .count()
                    >= 2
            })
            .unwrap_or_else(|| {
                // No fingers part there (a rig with one finger, or none):
                // the upper arm and the forearm are the two longest bones
                // in a row, and the hand is where the second ends.
                let length = |i: usize| apart(arm[i + 1], arm[i]);
                let pairs: Vec<f32> = (0..arm.len().saturating_sub(2))
                    .map(|i| length(i) + length(i + 1))
                    .collect();
                let most = pairs.iter().copied().fold(0., f32::max);
                // (The first pair about as long as the longest: a long
                // finger does not make a forearm of the hand.)
                pairs
                    .iter()
                    .position(|&l| l >= most * 0.95)
                    .map_or_else(|| limb(&arm, &reach, &[0.8])[0], |i| arm[i + 2])
            });
        let mut wrist = arm.iter().position(|&b| b == parting)?;
        while wrist > 0 && apart(arm[wrist - 1], parting) <= span * 0.1 {
            wrist -= 1;
        }
        let hand = arm[wrist];
        let to_hand = &arm[..=wrist];
        // The shoulder: the first bone of the chain that is clearly out
        // from the chest (a collar bone starts near the neck).
        let out = reach(hand);
        let shoulder = to_hand
            .iter()
            .copied()
            .find(|&b| reach(b) > out * 0.18)
            .unwrap_or(to_hand[0]);
        let collar = to_hand
            .iter()
            .copied()
            .take_while(|&b| b != shoulder)
            .last()
            .map(|b| first_at(to_hand, b));
        let from_shoulder: Vec<usize> = to_hand
            .iter()
            .copied()
            .skip_while(|&b| b != shoulder)
            .collect();
        let elbow = first_at(&from_shoulder, limb(&from_shoulder, &reach, &[0.5])[0]);
        let (p_collar, p_arm, p_fore, p_hand) = if is_left {
            (
                Part::LeftShoulder,
                Part::LeftArm,
                Part::LeftForearm,
                Part::LeftHand,
            )
        } else {
            (
                Part::RightShoulder,
                Part::RightArm,
                Part::RightForearm,
                Part::RightHand,
            )
        };
        if let Some(c) = collar {
            set(p_collar, c);
        }
        set(p_arm, shoulder);
        if elbow != shoulder && elbow != hand {
            set(p_fore, elbow);
        }
        set(p_hand, hand);
    }
    // The head, on the chain from the chest to the highest bone over it
    // that is not on an arm. A face and hair hang from one bone of it
    // (three or more bones of its own); the head turns about the last bone
    // of the chain up to that one that stands under the middle of what
    // hangs there (on some rigs the face hangs from a bone on top of the
    // head, over the bone the head turns about). On a rig without them the
    // head is the second bone of the chain (a neck, then a head). The neck
    // is the chain's first bone.
    let arms: Vec<usize> = [tip_a, tip_b]
        .iter()
        .flat_map(|&t| {
            let chain = up_to(t);
            let top = chain.iter().position(|&b| b == chest).unwrap_or(0);
            chain[..top].to_vec()
        })
        .collect();
    let crown = (0..bones)
        .filter(|&b| {
            let chain = up_to(b);
            chain.contains(&chest) && b != chest && !chain.iter().any(|x| arms.contains(x))
        })
        .max_by(|&a, &b| height(a).total_cmp(&height(b)));
    if let Some(crown) = crown {
        let chain = up_to(crown);
        let top = chain.iter().position(|&b| b == chest)?;
        let neck_up: Vec<usize> = chain[..top].iter().rev().copied().collect();
        if let Some(&first) = neck_up.first() {
            let face = neck_up
                .iter()
                .copied()
                .filter(|&b| children(b).len() >= 3)
                .max_by_key(|&b| children(b).len());
            let head = match face {
                Some(face) => {
                    let hung: Vec<f32> = (0..bones)
                        .filter(|&b| b != face && under(b, face, parents))
                        .map(height)
                        .collect();
                    let middle = hung.iter().sum::<f32>() / hung.len().max(1) as f32;
                    neck_up
                        .iter()
                        .copied()
                        .take_while(|&b| b != face)
                        .chain([face])
                        .filter(|&b| height(b) < middle)
                        .last()
                        .unwrap_or(face)
                }
                None => *neck_up.get(1).unwrap_or(&first),
            };
            let head = first_at(&neck_up, head);
            if head != first {
                set(Part::Neck, first);
            }
            set(Part::Head, head);
        }
    }
    Some(body)
}

/// The part a joint's name stands for: the names Mixamo gives its rig
/// (`mixamorig:LeftForeArm`), with or without the prefix and with the
/// number a program adds behind (`_12`), and the names Birth by Sleep's
/// skeletons carry (`center`, `mune`, `L_ude1`, `R_momo`, ...).
pub fn part_of(name: &str) -> Option<Part> {
    let lower = name.to_ascii_lowercase();
    let last = lower.rsplit(':').next().unwrap_or(&lower);
    // A number a program put behind the name (`_12`), not one of the name
    // (`spine1`).
    let stem = match last.rsplit_once('_') {
        Some((head, tail)) if !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit()) => head,
        _ => last,
    };
    let word: String = stem
        .trim_start_matches("mixamorig")
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    let word = word.trim_start_matches(|c: char| c.is_ascii_digit());
    Some(match word {
        "hips" | "center" => Part::Hips,
        "spine" | "hara" => Part::Spine,
        "spine1" | "mune" => Part::Chest,
        "spine2" => Part::UpperChest,
        "neck" | "kubi" => Part::Neck,
        "head" | "atama" => Part::Head,
        "leftshoulder" | "lkata" => Part::LeftShoulder,
        "leftarm" | "lude1" => Part::LeftArm,
        "leftforearm" | "lude2" => Part::LeftForearm,
        "lefthand" | "lte" => Part::LeftHand,
        "rightshoulder" | "rkata" => Part::RightShoulder,
        "rightarm" | "rude1" => Part::RightArm,
        "rightforearm" | "rude2" => Part::RightForearm,
        "righthand" | "rte" => Part::RightHand,
        "leftupleg" | "lmomo" => Part::LeftThigh,
        "leftleg" | "lsune" => Part::LeftShin,
        "leftfoot" | "lashi1" => Part::LeftFoot,
        "lefttoebase" | "lashi2" => Part::LeftToe,
        "rightupleg" | "rmomo" => Part::RightThigh,
        "rightleg" | "rsune" => Part::RightShin,
        "rightfoot" | "rashi1" => Part::RightFoot,
        "righttoebase" | "rashi2" => Part::RightToe,
        _ => return None,
    })
}

/// A clip whose joints carry a person's names (`part_of`) as a person
/// plays it, its rest pose taken as its T-pose: for a clip made on
/// another game's skeleton (Birth by Sleep's), whose joints are no bones
/// of the target's (`clip_import::on_skeleton`). None: fewer than eight
/// parts are named, or it has no hips or does not stand on its feet.
pub fn clip_moves(clip: &crate::clip_import::Clip) -> Option<Moves> {
    let worlds = |locals: &[Matrix]| -> Vec<Matrix> {
        let mut out: Vec<Matrix> = Vec::with_capacity(locals.len());
        for (i, local) in locals.iter().enumerate() {
            let w = match clip.joints.get(i).and_then(|j| j.1).filter(|&p| p < i) {
                Some(p) => mul(&out[p], local),
                None => *local,
            };
            out.push(w);
        }
        out
    };
    let mut joint: [Option<usize>; PARTS] = [None; PARTS];
    for (j, (name, _)) in clip.joints.iter().enumerate() {
        if let Some(p) = part_of(name)
            && joint[p as usize].is_none()
        {
            joint[p as usize] = Some(j);
        }
    }
    let hips = joint[Part::Hips as usize]?;
    if joint.iter().flatten().count() < 8 {
        return None;
    }
    let bind = worlds(&clip.rest);
    let feet = [
        Part::LeftFoot,
        Part::RightFoot,
        Part::LeftToe,
        Part::RightToe,
    ];
    let lowest = |pose: &[Matrix]| {
        feet.iter()
            .filter_map(|p| joint[*p as usize])
            .filter_map(|j| pose.get(j))
            .map(|m| m[13])
            .fold(None, |low: Option<f32>, y| {
                Some(low.map_or(y, |l| l.min(y)))
            })
    };
    let hips_height = bind.get(hips)?[13] - lowest(&bind).unwrap_or(0.);
    if hips_height <= 1e-5 {
        return None;
    }
    let rest: [Option<[f32; 3]>; PARTS] =
        std::array::from_fn(|i| joint[i].and_then(|j| bind.get(j)).map(place));
    let bind_back: [Option<Turn>; PARTS] = std::array::from_fn(|i| {
        joint[i]
            .and_then(|j| turn_in(bind.get(j)?))
            .map(|t| turn_back(&t))
    });
    let mut frames = Vec::with_capacity(clip.frames.len());
    let mut ground = f32::MAX;
    for frame in &clip.frames {
        let world = worlds(frame);
        let turns = std::array::from_fn(|i| {
            let j = joint[i]?;
            Some(turn_mul(&turn_in(world.get(j)?)?, bind_back[i].as_ref()?))
        });
        if let Some(low) = lowest(&world) {
            ground = ground.min(low);
        }
        frames.push(Pose {
            turns,
            hips: world.get(hips).map_or([0.; 3], place),
        });
    }
    let ground = if ground == f32::MAX { 0. } else { ground };
    for pose in &mut frames {
        pose.hips[1] -= ground;
    }
    Some(Moves {
        rest,
        hips_height,
        frames,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(p: [f32; 3]) -> Matrix {
        let mut m = IDENTITY;
        m[12..15].copy_from_slice(&p);
        m
    }

    /// A small person in a T-pose, facing +z with its left at +x: the
    /// bones' parents and places, and which bone is which part.
    fn person() -> (Vec<i32>, Vec<Matrix>, Vec<(Part, usize)>) {
        let bones: Vec<(i32, [f32; 3])> = vec![
            (-1, [0., 0., 0.]),      // 0 root
            (0, [0., 90., 0.]),      // 1 hips
            (1, [0., 105., 0.]),     // 2 spine
            (2, [0., 120., 0.]),     // 3 chest
            (3, [0., 135., 0.]),     // 4 upper chest
            (4, [0., 150., 0.]),     // 5 neck
            (5, [0., 160., 0.]),     // 6 head
            (6, [0., 180., 2.]),     // 7 hair
            (6, [3., 165., 8.]),     // 8 left eye
            (6, [-3., 165., 8.]),    // 9 right eye
            (4, [5., 145., 0.]),     // 10 left collar
            (10, [18., 145., 0.]),   // 11 left arm
            (11, [43., 145., 0.]),   // 12 left forearm
            (12, [68., 145., 0.]),   // 13 left hand
            (13, [76., 145., 2.]),   // 14 left finger a
            (13, [76., 145., -2.]),  // 15 left finger b
            (14, [82., 145., 2.]),   // 16 left finger a tip
            (4, [-5., 145., 0.]),    // 17 right collar
            (17, [-18., 145., 0.]),  // 18 right arm
            (18, [-43., 145., 0.]),  // 19 right forearm
            (19, [-68., 145., 0.]),  // 20 right hand
            (20, [-76., 145., 2.]),  // 21 right finger a
            (20, [-76., 145., -2.]), // 22 right finger b
            (21, [-82., 145., 2.]),  // 23 right finger a tip
            (1, [9., 88., 0.]),      // 24 left thigh
            (24, [9., 48., 1.]),     // 25 left shin
            (25, [9., 8., 0.]),      // 26 left foot
            (26, [9., 1., 12.]),     // 27 left toe
            (1, [-9., 88., 0.]),     // 28 right thigh
            (28, [-9., 48., 1.]),    // 29 right shin
            (29, [-9., 8., 0.]),     // 30 right foot
            (30, [-9., 1., 12.]),    // 31 right toe
        ];
        let parts = vec![
            (Part::Hips, 1),
            (Part::Spine, 2),
            (Part::Chest, 3),
            (Part::UpperChest, 4),
            (Part::Neck, 5),
            (Part::Head, 6),
            (Part::LeftShoulder, 10),
            (Part::LeftArm, 11),
            (Part::LeftForearm, 12),
            (Part::LeftHand, 13),
            (Part::RightShoulder, 17),
            (Part::RightArm, 18),
            (Part::RightForearm, 19),
            (Part::RightHand, 20),
            (Part::LeftThigh, 24),
            (Part::LeftShin, 25),
            (Part::LeftFoot, 26),
            (Part::LeftToe, 27),
            (Part::RightThigh, 28),
            (Part::RightShin, 29),
            (Part::RightFoot, 30),
            (Part::RightToe, 31),
        ];
        (
            bones.iter().map(|b| b.0).collect(),
            bones.iter().map(|b| at(b.1)).collect(),
            parts,
        )
    }

    #[test]
    fn a_t_posed_skeleton_is_read_as_a_person() {
        let (parents, rest, parts) = person();
        let body = find_body(&parents, &rest).expect("a person");
        assert_eq!(body.axes, [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]]);
        for (part, bone) in parts {
            assert_eq!(body.bones[part as usize], Some(bone), "{part:?}");
        }
        // The same person lying along other axes (up -y, facing -z, as a
        // model of another program may) is read the same.
        let turned: Vec<Matrix> = rest.iter().map(|m| at([m[12], -m[13], -m[14]])).collect();
        let body = find_body(&parents, &turned).expect("a person");
        assert_eq!(body.axes[1], [0., -1., 0.]);
        assert_eq!(body.axes[2], [0., 0., -1.]);
        assert_eq!(body.axes[0], [1., 0., 0.]);
        assert_eq!(body.bones[Part::LeftHand as usize], Some(13));
        assert_eq!(body.bones[Part::RightFoot as usize], Some(30));
    }

    #[test]
    fn a_turn_takes_one_direction_to_another() {
        let t = turn_between([1., 0., 0.], [0., 1., 0.]);
        let v = turn_of(&t, [1., 0., 0.]);
        assert!(sub(v, [0., 1., 0.]).iter().all(|x| x.abs() < 1e-5));
        let half = turn_between([0., 0., 1.], [0., 0., -1.]);
        let v = turn_of(&half, [0., 0., 1.]);
        assert!(sub(v, [0., 0., -1.]).iter().all(|x| x.abs() < 1e-5));
        assert_eq!(turn_between([0., 1., 0.], [0., 1., 0.]), NO_TURN);
    }

    /// A source that raises its left arm straight up and steps half its
    /// hips' height forward: the target's left arm points up, its hand
    /// goes with it, its other bones keep their rest, and its hips move by
    /// half their own height.
    #[test]
    fn a_pose_goes_onto_another_skeleton() {
        let (parents, rest, parts) = person();
        let mut body = Body {
            bones: [None; PARTS],
            axes: NO_TURN,
        };
        for (p, b) in &parts {
            body.bones[*p as usize] = Some(*b);
        }
        // The source: twice the size, its T-pose the same shape.
        let mut source_rest = [None; PARTS];
        for (p, b) in &parts {
            source_rest[*p as usize] = Some(place(&rest[*b]).map(|v| v * 2.));
        }
        // A quarter turn about z (forward) takes +x (left) to +y (up).
        let up_turn: Turn = [[0., 1., 0.], [-1., 0., 0.], [0., 0., 1.]];
        let mut turns = [None; PARTS];
        for p in Part::ALL {
            turns[p as usize] = Some(NO_TURN);
        }
        for p in [Part::LeftArm, Part::LeftForearm, Part::LeftHand] {
            turns[p as usize] = Some(up_turn);
        }
        let moves = Moves {
            rest: source_rest,
            // The source's hips stand 2 * (90 - 1) over its toes.
            hips_height: 178.,
            frames: vec![Pose {
                turns,
                hips: [0., 178., 89.],
            }],
        };
        let frames = on_body(&moves, &parents, &rest, &body).unwrap();
        let f = &frames[0];
        let near = |a: [f32; 3], b: [f32; 3]| sub(a, b).iter().all(|x| x.abs() < 1e-3);
        // The hips: their own height (89 over the toes at 1), half of it
        // forward.
        assert!(near(place(&f[1]), [0., 90., 44.5]), "{:?}", place(&f[1]));
        // The left arm: shoulder where it was (moved with the hips), the
        // forearm 25 over it, the hand 50, the finger 58.
        assert!(near(place(&f[11]), [18., 145., 44.5]));
        assert!(
            near(place(&f[12]), [18., 170., 44.5]),
            "{:?}",
            place(&f[12])
        );
        assert!(near(place(&f[13]), [18., 195., 44.5]));
        assert!(
            near(place(&f[14]), [18., 203., 46.5]),
            "{:?}",
            place(&f[14])
        );
        // The right arm keeps its T-pose.
        assert!(near(place(&f[20]), [-68., 145., 44.5]));
        // A target whose arm rests pointing down and out (an A-pose)
        // still ends with its arm pointing up, as the source's does.
        let mut a_pose = rest.clone();
        for (b, p) in [(12, [36., 127., 0.]), (13, [54., 109., 0.])] {
            a_pose[b] = at(p);
        }
        let frames = on_body(&moves, &parents, &a_pose, &body).unwrap();
        let f = &frames[0];
        let arm = unit(sub(place(&f[12]), place(&f[11]))).unwrap();
        assert!(near(arm, [0., 1., 0.]), "{arm:?}");
        let fore = unit(sub(place(&f[13]), place(&f[12]))).unwrap();
        assert!(near(fore, [0., 1., 0.]), "{fore:?}");
    }

    /// A person standing somewhere in a room, turned a quarter to its
    /// left, is told as standing there and turned so; and a motion made
    /// at the model's origin, stood there, starts on that spot facing
    /// that way, its later frames carried along.
    #[test]
    fn a_motion_is_stood_where_its_actor_stands() {
        let (parents, rest, parts) = person();
        let mut body = Body {
            bones: [None; PARTS],
            axes: NO_TURN,
        };
        for (p, b) in &parts {
            body.bones[*p as usize] = Some(*b);
        }
        let near = |a: [f32; 3], b: [f32; 3]| sub(a, b).iter().all(|x| x.abs() < 1e-3);
        // A quarter turn about y (up): +z (forward) goes to +x (left).
        let quarter: Matrix = [
            0., 0., -1., 0., 0., 1., 0., 0., 1., 0., 0., 0., 300., 20., -150., 1.,
        ];
        let now: Vec<Matrix> = rest.iter().map(|m| mul(&quarter, m)).collect();
        let (spot, turn) = standing(&rest, &body, &now).unwrap();
        // Its toes (1 over the model's origin) are its ground.
        assert!(near(spot, [300., 21., -150.]), "{spot:?}");
        assert!((turn - std::f32::consts::FRAC_PI_2).abs() < 1e-4, "{turn}");
        assert_eq!(standing(&rest, &body, &rest).map(|s| s.1), Some(0.));

        // A motion of two frames: at rest, then a step of 10 forward.
        let step: Vec<Matrix> = rest
            .iter()
            .map(|m| at([m[12], m[13], m[14] + 10.]))
            .collect();
        let mut frames = vec![rest.clone(), step];
        stand(&mut frames, &rest, &body, spot, turn);
        for b in 0..parents.len() {
            assert!(
                near(place(&frames[0][b]), place(&now[b])),
                "bone {b}: {:?}",
                place(&frames[0][b])
            );
        }
        // The step forward is now a step to the left (+x).
        let moved = sub(place(&frames[1][1]), place(&frames[0][1]));
        assert!(near(moved, [10., 0., 0.]), "{moved:?}");
        // And its bones turned with it: the left arm points back (-z).
        let arm = unit(sub(place(&frames[0][13]), place(&frames[0][11]))).unwrap();
        assert!(near(arm, [0., 0., -1.]), "{arm:?}");
        assert_eq!(
            turn_in(&frames[0][1]).map(|t| t[2].map(f32::round)),
            Some([1., 0., 0.])
        );
        // With no hips there is nowhere to stand.
        let none = Body {
            bones: [None; PARTS],
            axes: NO_TURN,
        };
        assert_eq!(standing(&rest, &none, &now), None);
    }

    /// A skeleton built the way the game's people are: bones doubled on
    /// their parents, the legs hanging from a pelvis under the hips, the
    /// toes from a bone on the ground under the ankle, the fingers from a
    /// bone in the palm, the face and hair from a bone on top of the head,
    /// and twist bones beside the limbs. Returns its parents and places.
    fn game_person() -> (Vec<i32>, Vec<Matrix>) {
        let mut bones: Vec<(i32, [f32; 3])> = vec![
            (-1, [0., 100., 0.]), // 0 the hips
            (0, [0., 100., 0.]),  // 1 pelvis
            (1, [0., 86., -1.]),  // 2 pelvis, the legs' parent
        ];
        // A leg: 3 thigh, 4 its double, 5 knee, 6 ankle, 7 its double,
        // 8 sole, 9 toes, 10 their end, 11 a twist on the thigh (the right
        // leg: 12 to 20).
        for x in [8., -8.] {
            let first = bones.len() as i32;
            bones.extend([
                (2, [x, 86., -1.]),
                (first, [x, 86., -1.]),
                (first + 1, [x, 56., 1.]),
                (first + 2, [x, 15., -2.]),
                (first + 3, [x, 15., -2.]),
                (first + 4, [x, 0., -2.]),
                (first + 5, [x, 8., 14.]),
                (first + 6, [x, 8., 14.]),
                (first + 1, [x, 71., 0.]),
            ]);
        }
        bones.extend([
            (0, [0., 100., 0.]),   // 21 waist
            (21, [0., 105., 0.]),  // 22
            (22, [0., 112., -1.]), // 23 chest
            (23, [0., 132., -5.]), // 24 where the arms and the neck part
        ]);
        // An arm: 25 collar, 26 its double, 27 shoulder, 28 its double,
        // 29 elbow, 30 wrist, 31 its double, 32 palm, 33 and 35 fingers,
        // 34 and 36 their ends, 37 and 38 a twist chain back to the
        // shoulder (the right arm: 39 to 52).
        for s in [1., -1.] {
            let first = bones.len() as i32;
            bones.extend([
                (24, [5. * s, 132., -5.]),
                (first, [5. * s, 132., -5.]),
                (first + 1, [12. * s, 129., -5.]),
                (first + 2, [12. * s, 129., -5.]),
                (first + 3, [36. * s, 129., -5.]),
                (first + 4, [57. * s, 129., -4.]),
                (first + 5, [57. * s, 129., -4.]),
                (first + 6, [63. * s, 129., -4.]),
                (first + 7, [69. * s, 129., -1.]),
                (first + 8, [76. * s, 129., -1.]),
                (first + 7, [69. * s, 129., -7.]),
                (first + 10, [75. * s, 129., -7.]),
                (first + 3, [36. * s, 129., -5.]),
                (first + 12, [12. * s, 129., -5.]),
            ]);
        }
        bones.extend([
            (24, [0., 132., -5.]), // 53 neck
            (53, [0., 132., -5.]), // 54
            (54, [0., 141., -4.]), // 55 where the head turns
            (55, [0., 141., -4.]), // 56
            (56, [0., 157., -4.]), // 57 on top of the head
            (57, [0., 141., -4.]), // 58 face
            (58, [0., 136., 5.]),  // 59 jaw
            (57, [7., 153., 5.]),  // 60 hair
            (57, [-7., 153., 5.]), // 61
            (57, [0., 162., 0.]),  // 62
            (24, [0., 117., 7.]),  // 63 a pendant
        ]);
        (
            bones.iter().map(|b| b.0).collect(),
            bones.iter().map(|b| at(b.1)).collect(),
        )
    }

    #[test]
    fn a_games_skeleton_is_read_as_a_person() {
        use Part::*;
        let (parents, rest) = game_person();
        let body = find_body(&parents, &rest).expect("a person");
        assert_eq!(body.axes, [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]]);
        for (part, bone) in [
            (Hips, 0),
            (Spine, 21),
            (Chest, 23),
            (UpperChest, 24),
            (Neck, 53),
            (Head, 55),
            (LeftShoulder, 25),
            (LeftArm, 27),
            (LeftForearm, 29),
            (LeftHand, 30),
            (RightShoulder, 39),
            (RightArm, 41),
            (RightForearm, 43),
            (RightHand, 44),
            (LeftThigh, 3),
            (LeftShin, 5),
            (LeftFoot, 6),
            (LeftToe, 9),
            (RightThigh, 12),
            (RightShin, 14),
            (RightFoot, 15),
            (RightToe, 18),
        ] {
            assert_eq!(body.bones[part as usize], Some(bone), "{part:?}");
        }
    }

    /// A source with its knees bent and its feet flat on the ground, on a
    /// target whose legs are other legs (a short thigh, a long shin, a high
    /// ankle): the target's feet stand flat on its own ground, as far from
    /// its thighs' joints as the source's in leg lengths, its knees bent
    /// forward, and no bone longer or shorter than it rests.
    #[test]
    fn feet_stay_on_the_ground_on_other_legs() {
        let (_, source_rest, parts) = person();
        let mut told = [None; PARTS];
        for (p, b) in &parts {
            told[*p as usize] = Some(place(&source_rest[*b]));
        }
        // A turn about x (the left): the thighs 40 degrees forward, the
        // shins 30 back.
        let about_x = |degrees: f32| -> Turn {
            let (s, c) = degrees.to_radians().sin_cos();
            [[1., 0., 0.], [0., c, s], [0., -s, c]]
        };
        let (thigh, shin) = (about_x(-40.), about_x(30.));
        let mut turns = [Some(NO_TURN); PARTS];
        for p in [Part::LeftThigh, Part::RightThigh] {
            turns[p as usize] = Some(thigh);
        }
        for p in [Part::LeftShin, Part::RightShin] {
            turns[p as usize] = Some(shin);
        }
        // The source's hips over its ground with its toes (7 under its
        // ankles) resting on it: its thigh joint 2 under its hips.
        let down = turn_of(&thigh, [0., -40., 1.])[1] + turn_of(&shin, [0., -40., -1.])[1];
        let hips = 2. - down + 7.;
        let across = turn_of(&thigh, [0., -40., 1.])[2] + turn_of(&shin, [0., -40., -1.])[2];
        let moves = Moves {
            rest: told,
            hips_height: 89.,
            frames: vec![Pose {
                turns,
                hips: [0., hips, 0.],
            }],
        };
        let (parents, rest) = game_person();
        let body = find_body(&parents, &rest).unwrap();
        let frames = on_body(&moves, &parents, &rest, &body).unwrap();
        let f = &frames[0];
        let reach = (long(sub(place(&rest[5]), place(&rest[3])))
            + long(sub(place(&rest[6]), place(&rest[5]))))
            / (long([0., -40., 1.]) + long([0., -40., -1.]));
        for (thigh, knee, ankle, sole, toe) in [(3, 5, 6, 8, 9), (12, 14, 15, 17, 18)] {
            // Flat on the ground: the ankle, the sole and the toes as high
            // as they rest.
            for b in [ankle, sole, toe] {
                assert!(
                    (place(&f[b])[1] - place(&rest[b])[1]).abs() < 1e-2,
                    "bone {b} at {:?}",
                    place(&f[b])
                );
            }
            // The ankle from the thigh's joint as the source's.
            let from = sub(place(&f[ankle]), place(&f[thigh]));
            assert!((from[2] - across * reach).abs() < 1e-2, "{from:?}");
            assert!(from[0].abs() < 1e-3, "{from:?}");
            // The knee in front of the line from the thigh to the ankle.
            let half = add(place(&f[thigh]), from.map(|v| v / 2.));
            assert!(place(&f[knee])[2] > half[2] + 5., "{:?}", place(&f[knee]));
        }
        for b in 0..parents.len() {
            let Ok(p) = usize::try_from(parents[b]) else {
                continue;
            };
            let now = long(sub(place(&f[b]), place(&f[p])));
            let was = long(sub(place(&rest[b]), place(&rest[p])));
            assert!((now - was).abs() < 1e-3, "bone {b}: {now} from {was}");
        }
        // The hips came down with the knees, and the arms stayed out.
        assert!(place(&f[0])[1] < 99., "{:?}", place(&f[0]));
        let arm = unit(sub(place(&f[30]), place(&f[27]))).unwrap();
        assert!(arm[0] > 0.99, "{arm:?}");
    }
}
