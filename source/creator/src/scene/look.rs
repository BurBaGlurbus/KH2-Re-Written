//! Look-at in a made scene: during a look clip (an actor's `looks`) the
//! actor's head turns to a point or to another actor's head, easing in over
//! the clip's `fade_in` frames and out over its `fade_out` frames with the
//! game's own look ease, `(1 - cos(pi t)) / 2` (`event::look_at`). The head
//! is the model's look bone (its object collision's look entry, as the
//! game's event looks use it, `data::object_collision::look_bone`), turned
//! before skinning about its own place, with everything it carries, so that
//! the face (the model's +Z in the bind pose, read off the head the look
//! bone carries) turns toward the point as a neck does: about the up axis at
//! most `MOST` degrees, then up or down at most `MOST_PITCH`. The Studio's stage and the game's
//! player both pose with these. [rewrite design: the game's scenes give a
//! look as two angles (0x36); a made scene names a point or an actor]
use super::{Matrix, Pose, clips, compose, frames, inverse, is_off, local, mul, num, point, track};
use data::model_inspection::InspectionModel;
use serde_json::Value;

/// A look clip's ease in and out when it names none, in frames.
pub const FADE: f32 = 12.;

/// Where a model with no look bone has its eyes, above its root.
const EYES: f32 = 150.;
/// The most a head turns to a side, and up or down, in degrees.
pub const MOST: f32 = 80.;
pub const MOST_PITCH: f32 = 45.;

fn axis_angle(axis: [f32; 3], angle: f32) -> [f32; 4] {
    let (s, c) = (angle * 0.5).sin_cos();
    [axis[0] * s, axis[1] * s, axis[2] * s, c]
}

fn qmul(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let [ax, ay, az, aw] = a;
    let [bx, by, bz, bw] = b;
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

fn rotate(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let u = [q[0], q[1], q[2]];
    let c1 = cross(u, v);
    let c2 = cross(u, c1);
    std::array::from_fn(|i| v[i] + 2. * (q[3] * c1[i] + c2[i]))
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(v: [f32; 3]) -> Option<[f32; 3]> {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    (l.is_finite() && l > 1e-6).then(|| v.map(|x| x / l))
}

/// What a look clip looks at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    /// Another actor's head (its track id).
    Actor(u64),
    /// A point of the stage.
    Point([f32; 3]),
    /// A turn of the head from where the actor faces: degrees down (about
    /// its side) and to its left (about its up), as Birth by Sleep's scenes
    /// give a neck turn.
    Turn([f32; 2]),
}

/// A look clip's target: `{ "actor": id }`, `{ "point": [x, y, z] }` or
/// `{ "turn": [down, left] }`.
pub fn target_of(c: &Value) -> Option<Target> {
    let t = c.get("target")?;
    if let Some(id) = t.get("actor").and_then(Value::as_u64) {
        return Some(Target::Actor(id));
    }
    if let Some(a) = t.get("turn").and_then(Value::as_array) {
        let n = |i: usize| a.get(i).and_then(Value::as_f64).map(|x| x as f32);
        return Some(Target::Turn([n(0)?, n(1)?]));
    }
    let p = t.get("point")?.as_array()?;
    let n = |i: usize| p.get(i).and_then(Value::as_f64).map(|x| x as f32);
    Some(Target::Point([n(0)?, n(1)?, n(2)?]))
}

/// The look an actor track holds at `frame`: the latest-starting look clip
/// that covers it, its target and its eased weight (0 to 1).
pub fn look_at(t: &Value, frame: f32) -> Option<(Target, f32)> {
    let mut best: Option<(&Value, [f32; 2])> = None;
    for c in clips(t, "looks") {
        let Some(f) = frames(c) else { continue };
        if is_off(c) || !(f[0] <= frame && frame < f[1]) {
            continue;
        }
        if best.is_none_or(|(_, b)| f[0] >= b[0]) {
            best = Some((c, f));
        }
    }
    let (c, [a, b]) = best?;
    let target = target_of(c)?;
    let ramp = |over: f32, by: f32| {
        if over > 0. {
            (by / over).clamp(0., 1.)
        } else {
            1.
        }
    };
    let t = ramp(num(c, "fade_in", FADE), frame - a).min(ramp(num(c, "fade_out", FADE), b - frame));
    let w = (1. - (std::f32::consts::PI * t).cos()) * 0.5;
    (w > 0.).then_some((target, w))
}

/// A model archive's look bone (its object collision, BAR type 23); none:
/// its head never turns.
pub fn look_bone(archive: &[u8]) -> Option<usize> {
    let table = data::bar::read_bar(archive).ok()?;
    let e = table
        .entries
        .iter()
        .find(|e| e.entry_type == 23 && e.size > 0)?;
    let at = e.offset as usize;
    let bytes = archive.get(at..at + e.size as usize)?;
    data::object_collision::look_bone(bytes).ok().flatten()
}

/// Where a model's eyes are in its own space: its look bone in its bind
/// pose, else a little above its root.
pub fn head_of(m: &InspectionModel, bone: Option<usize>) -> [f32; 3] {
    bone.and_then(|b| {
        let p = m.poses.first()?;
        let b = p.matrix_bits.get(b)?.map(f32::from_bits);
        Some([b[12], b[13], b[14]])
    })
    .unwrap_or([0., EYES, 0.])
}

/// The point of the stage a look turns to at `frame`: the point, or the
/// other actor's head where that actor stands (`heads` gives an actor's
/// head in its own space; none: a little above its root).
pub fn look_point(
    v: &Value,
    target: Target,
    frame: f32,
    heads: impl Fn(u64) -> Option<[f32; 3]>,
) -> Option<[f32; 3]> {
    match target {
        Target::Point(p) => Some(p),
        // (Where depends on the actor turning: `turned`.)
        Target::Turn(_) => None,
        Target::Actor(id) => {
            let t = track(v, id)?;
            Some(point(&local(t, frame), heads(id).unwrap_or([0., EYES, 0.])))
        }
    }
}

/// Which of `n` bones are `bone` or carried by it.
fn subtree(parents: &[i32], bone: usize, n: usize) -> Vec<bool> {
    let mut carried = vec![false; n];
    if bone >= n {
        return carried;
    }
    carried[bone] = true;
    for _ in 0..n {
        let mut more = false;
        for (b, &up) in parents.iter().enumerate().take(n) {
            if !carried[b] && usize::try_from(up).is_ok_and(|u| carried.get(u) == Some(&true)) {
                carried[b] = true;
                more = true;
            }
        }
        if !more {
            break;
        }
    }
    carried
}

/// `pose` with its look bone turned toward `at` (a point of the stage) by
/// `w`, the actor standing at `world`: the bones turned, the vertices
/// skinned again.
pub fn looked(
    m: &InspectionModel,
    pose: Pose,
    bone: usize,
    world: &Matrix,
    at: [f32; 3],
    w: f32,
) -> Pose {
    if w <= 0. || bone >= pose.bones.len() {
        return pose;
    }
    let parents: Vec<i32> = m.skinning.bones.iter().map(|b| b.header_i32[1]).collect();
    let carried = subtree(&parents, bone, pose.bones.len());
    // The face is the head the look bone carries: its child that carries the
    // most (the head, with its hair and eyes, under the neck), else itself.
    // Its way in the bind pose is the model's forward; a motion may turn the
    // head on the look bone, so the way it looks now is read off it.
    let face = (0..pose.bones.len())
        .filter(|&c| parents.get(c).copied() == i32::try_from(bone).ok())
        .max_by_key(|&c| {
            subtree(&parents, c, pose.bones.len())
                .iter()
                .filter(|x| **x)
                .count()
        })
        .unwrap_or(bone);
    let Some(rest) = m
        .poses
        .first()
        .and_then(|p| p.matrix_bits.get(face))
        .map(|b| b.map(f32::from_bits))
    else {
        return pose;
    };
    // (Through the whole matrices: a bone's may hold a scale or a mirror.)
    let back = inverse(&rest);
    let facing = [back[8], back[9], back[10]];
    let f = pose.bones[face];
    let b = pose.bones[bone];
    let p = [b[12], b[13], b[14]];
    let along =
        std::array::from_fn(|r| f[r] * facing[0] + f[4 + r] * facing[1] + f[8 + r] * facing[2]);
    let own = point(&inverse(world), at);
    let (Some(now), Some(want)) = (
        unit(along),
        unit([own[0] - p[0], own[1] - p[1], own[2] - p[2]]),
    ) else {
        return pose;
    };
    // As a neck turns: first about the up axis (at most `MOST`), then up or
    // down (at most `MOST_PITCH`), each part of the way by the weight.
    let w = w.min(1.);
    let up = [0., 1., 0.];
    let flat = |v: [f32; 3]| unit([v[0], 0., v[2]]);
    let yaw = match (flat(now), flat(want)) {
        (Some(a), Some(b)) => {
            let sin = cross(a, b)[1];
            let cos = a[0] * b[0] + a[2] * b[2];
            sin.atan2(cos).clamp(-MOST.to_radians(), MOST.to_radians()) * w
        }
        _ => 0.,
    };
    let q_yaw = axis_angle(up, yaw);
    let turned = rotate(q_yaw, now);
    let rise = |v: [f32; 3]| v[1].clamp(-1., 1.).asin();
    let pitch =
        (rise(want) - rise(turned)).clamp(-MOST_PITCH.to_radians(), MOST_PITCH.to_radians()) * w;
    let q_pitch = match unit(cross(turned, up)) {
        Some(side) => axis_angle(side, pitch),
        None => [0., 0., 0., 1.],
    };
    let turn = qmul(q_pitch, q_yaw);
    // About the head's place: it and every bone it carries.
    let about = mul(
        &compose([1.; 3], turn, p),
        &compose([1.; 3], [0., 0., 0., 1.], [-p[0], -p[1], -p[2]]),
    );
    let bones: Vec<Matrix> = pose
        .bones
        .iter()
        .zip(&carried)
        .map(|(b, c)| if *c { mul(&about, b) } else { *b })
        .collect();
    let rows: Vec<[[f32; 4]; 4]> = bones
        .iter()
        .map(|b| std::array::from_fn(|r| std::array::from_fn(|c| b[r * 4 + c])))
        .collect();
    match m.skinning.positions_with(&rows) {
        Ok(verts) => Pose {
            verts,
            bones: rows
                .iter()
                .map(|b| std::array::from_fn(|i| b[i / 4][i % 4]))
                .collect(),
        },
        Err(_) => pose,
    }
}

/// An actor's pose with its look at `frame` (none, or no look bone: as it
/// is); `heads` as `look_point`'s.
pub fn with_look(
    v: &Value,
    t: &Value,
    m: &InspectionModel,
    bone: Option<usize>,
    pose: Pose,
    frame: f32,
    heads: impl Fn(u64) -> Option<[f32; 3]>,
) -> Pose {
    let (Some(bone), Some((target, w))) = (bone, look_at(t, frame)) else {
        return pose;
    };
    let at = match target {
        Target::Turn(a) => Some(turned(t, frame, head_of(m, Some(bone)), a)),
        _ => look_point(v, target, frame, heads),
    };
    match at {
        Some(at) => looked(m, pose, bone, &local(t, frame), at, w),
        None => pose,
    }
}

/// The point of the stage a turn of the head (`Target::Turn`) looks at:
/// three metres from the head (`head`, in the actor's own space) along the
/// turn, the actor standing as its track has it at `frame`.
pub fn turned(t: &Value, frame: f32, head: [f32; 3], turn: [f32; 2]) -> [f32; 3] {
    let (down, left) = (turn[0].to_radians(), turn[1].to_radians());
    let way = [
        left.sin() * down.cos(),
        -down.sin(),
        left.cos() * down.cos(),
    ];
    let far = 300.;
    point(
        &local(t, frame),
        std::array::from_fn(|i| head[i] + way[i] * far),
    )
}

/// What the look changes at `frame`, for knowing when to pose again.
pub fn look_sign(v: &Value, t: &Value, frame: f32) -> Option<(f32, [f32; 3])> {
    let (target, w) = look_at(t, frame)?;
    let p = match target {
        Target::Turn(a) => turned(t, frame, [0., EYES, 0.], a),
        _ => look_point(v, target, frame, |_| None)?,
    };
    Some((w, p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_look_eases_in_and_out() {
        let t = json!({ "id": 1, "kind": "actor", "looks": [
            { "frames": [10, 50], "target": { "actor": 2 }, "fade_in": 10, "fade_out": 10 },
            { "frames": [60, 70], "target": { "point": [1, 2, 3] }, "fade_in": 0, "fade_out": 0 }
        ] });
        assert_eq!(look_at(&t, 5.), None);
        let (who, w) = look_at(&t, 15.).unwrap();
        assert_eq!(who, Target::Actor(2));
        assert!((w - 0.5).abs() < 1e-5, "half way in: {w}");
        assert!((look_at(&t, 30.).unwrap().1 - 1.).abs() < 1e-6);
        assert!((look_at(&t, 45.).unwrap().1 - 0.5).abs() < 1e-5);
        assert_eq!(look_at(&t, 50.), None);
        assert_eq!(look_at(&t, 65.), Some((Target::Point([1., 2., 3.]), 1.)));
    }

    #[test]
    fn an_actor_target_is_its_head_where_it_stands() {
        let v = json!({ "tracks": [{ "id": 2, "kind": "actor",
            "keys": { "position": [{ "frame": 0, "value": [100, 0, 0] }] } }] });
        let p = look_point(&v, Target::Actor(2), 0., |_| Some([0., 140., 0.])).unwrap();
        assert!((p[0] - 100.).abs() < 1e-4 && (p[1] - 140.).abs() < 1e-4);
    }
}
