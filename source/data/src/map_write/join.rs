//! Joining the flat faces of a collision, for a room whose triangles are
//! more than a collision holds. [rewrite design: the game's own rooms were
//! made with four-cornered faces by hand; a model from a 3D program comes in
//! triangles]
//!
//! Triangles that lie in one plane with the same surface (flags, footstep
//! sound, floor level, background group) and touch along whole edges are one
//! flat piece. A piece with one outline and no hole is cut anew from its
//! outline alone: the points inside it and along its straight edges go, and
//! what is left is cut into as few three- and four-cornered faces as the
//! outline needs. A piece with a hole (a floor around a pillar) has its
//! triangles grown together instead: two neighbours become one wherever the
//! two make a shape that bulges at every corner, until none do, and each
//! such shape is cut into four-cornered faces from one corner. Triangles
//! that overlap keep their corners and are only joined two and two. The
//! surface covered is the same; only where a point went from a straight edge
//! does a neighbour's corner now meet an edge in its middle, which the
//! game's own rooms have too.
use super::Polygon;
use std::collections::{BTreeMap, HashMap};

/// A collision face: three or four corners (engine space) in one plane, and
/// the polygon whose surface it has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Face {
    pub corners: [[f32; 3]; 4],
    pub count: usize,
    pub like: Polygon,
    pub plane: [f32; 4],
}

/// Each triangle as a face of its own.
pub(super) fn plain(items: &[(Polygon, [f32; 4])]) -> Vec<Face> {
    items
        .iter()
        .map(|(p, plane)| Face {
            corners: [p.corners[0], p.corners[1], p.corners[2], [0.; 3]],
            count: 3,
            like: *p,
            plane: *plane,
        })
        .collect()
}

/// The most corners an outline is cut anew with (the cut tries every corner
/// against every other).
const MOST_OUTLINE: usize = 600;

/// What keeps triangles apart: the plane (its direction to a ten-thousandth,
/// its distance to a twentieth of a unit) and the surface.
type Key = ([i32; 3], i64, u32, u8, u8, u8);

/// The faces with the flat ones joined.
pub(super) fn joined(items: &[(Polygon, [f32; 4])]) -> Vec<Face> {
    let mut groups: BTreeMap<Key, Vec<usize>> = BTreeMap::new();
    for (i, (p, plane)) in items.iter().enumerate() {
        let key = (
            [0, 1, 2].map(|k| (plane[k] * 10000.).round() as i32),
            (f64::from(plane[3]) * 20.).round() as i64,
            p.flags,
            p.ground,
            p.floor_level,
            p.group,
        );
        groups.entry(key).or_default().push(i);
    }
    let mut out = Vec::new();
    for members in groups.values() {
        flat(items, members, &mut out);
    }
    out
}

type P2 = [f64; 2];

fn cross2(a: P2, b: P2) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn sub2(a: P2, b: P2) -> P2 {
    [a[0] - b[0], a[1] - b[1]]
}

fn length2(a: P2) -> f64 {
    a[0].hypot(a[1])
}

/// Whether the corner at `b` (from `a`, on to `c`) turns left by more than
/// nothing: the angle is neither straight nor folded back.
fn bulges(a: P2, b: P2, c: P2) -> bool {
    let (e1, e2) = (sub2(b, a), sub2(c, b));
    cross2(e1, e2) > 1e-5 * length2(e1) * length2(e2)
}

/// One plane's triangles (`members` of `items`), joined.
fn flat(items: &[(Polygon, [f32; 4])], members: &[usize], out: &mut Vec<Face>) {
    let (like, plane) = items[members[0]];
    // The plane's own two directions, so that a triangle wound about the
    // plane's normal turns left.
    let n = [
        f64::from(plane[0]),
        f64::from(plane[1]),
        f64::from(plane[2]),
    ];
    let least = (0..3)
        .min_by(|&a, &b| n[a].abs().total_cmp(&n[b].abs()))
        .unwrap_or(0);
    let mut axis = [0f64; 3];
    axis[least] = 1.;
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let u = cross(n, axis);
    let ul = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt().max(1e-12);
    let u = u.map(|x| x / ul);
    let v = cross(n, u);
    // The points, each once.
    let mut points: Vec<[f32; 3]> = Vec::new();
    let mut flat_points: Vec<P2> = Vec::new();
    let mut point_at: HashMap<[u32; 3], u32> = HashMap::new();
    let mut triangles: Vec<[u32; 3]> = Vec::new();
    for &m in members {
        let ids = items[m].0.corners.map(|c| {
            *point_at.entry(c.map(f32::to_bits)).or_insert_with(|| {
                points.push(c);
                let c = c.map(f64::from);
                flat_points.push([
                    c[0] * u[0] + c[1] * u[1] + c[2] * u[2],
                    c[0] * v[0] + c[1] * v[1] + c[2] * v[2],
                ]);
                points.len() as u32 - 1
            })
        });
        triangles.push(ids);
    }
    let face = |ids: &[u32]| -> Face {
        let mut corners = [[0f32; 3]; 4];
        for (k, &id) in ids.iter().enumerate() {
            corners[k] = points[id as usize];
        }
        Face {
            corners,
            count: ids.len(),
            like,
            plane,
        }
    };
    // Which triangle has each edge, by the way it runs. An edge two
    // triangles run the same way means they overlap: the plane keeps its
    // triangles.
    let mut edge: HashMap<(u32, u32), usize> = HashMap::new();
    let mut tangled = false;
    for (t, ids) in triangles.iter().enumerate() {
        for k in 0..3 {
            tangled |= edge.insert((ids[k], ids[(k + 1) % 3]), t).is_some();
        }
    }
    if tangled {
        out.extend(paired(&triangles, &flat_points).iter().map(|ids| face(ids)));
        return;
    }
    // The pieces: triangles that touch along an edge.
    let mut piece: Vec<usize> = (0..triangles.len()).collect();
    fn root(piece: &mut [usize], mut t: usize) -> usize {
        while piece[t] != t {
            piece[t] = piece[piece[t]];
            t = piece[t];
        }
        t
    }
    for (t, ids) in triangles.iter().enumerate() {
        for k in 0..3 {
            if let Some(&other) = edge.get(&(ids[(k + 1) % 3], ids[k])) {
                let (a, b) = (root(&mut piece, t), root(&mut piece, other));
                if a != b {
                    piece[a.max(b)] = a.min(b);
                }
            }
        }
    }
    let mut pieces: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for t in 0..triangles.len() {
        let r = root(&mut piece, t);
        pieces.entry(r).or_default().push(t);
    }
    for of in pieces.values() {
        let own: Vec<[u32; 3]> = of.iter().map(|&t| triangles[t]).collect();
        match recut(&own, &edge, &flat_points) {
            Some(faces) => out.extend(faces.iter().map(|ids| face(ids))),
            None => out.extend(grown(&own, &flat_points).iter().map(|ids| face(ids))),
        }
    }
}

/// Whether the corner at `b` (from `a`, on to `c`) does not turn right:
/// it bulges or runs straight on, and does not fold back.
fn not_inward(a: P2, b: P2, c: P2) -> bool {
    let (e1, e2) = (sub2(b, a), sub2(c, b));
    let (turn, slack) = (cross2(e1, e2), 1e-5 * length2(e1) * length2(e2));
    turn >= -slack && !(turn.abs() <= slack && e1[0] * e2[0] + e1[1] * e2[1] < 0.)
}

/// The corners of a shape without those its edges run straight through.
fn cornered(mut shape: Vec<u32>, at: &[P2]) -> Vec<u32> {
    loop {
        let n = shape.len();
        if n < 3 {
            return shape;
        }
        let kept: Vec<u32> = (0..n)
            .filter(|&i| {
                let (a, b, c) = (
                    at[shape[(i + n - 1) % n] as usize],
                    at[shape[i] as usize],
                    at[shape[(i + 1) % n] as usize],
                );
                let (e1, e2) = (sub2(b, a), sub2(c, b));
                let straight = cross2(e1, e2).abs() <= 1e-5 * length2(e1) * length2(e2)
                    && e1[0] * e2[0] + e1[1] * e2[1] > 0.;
                !straight
            })
            .map(|i| shape[i])
            .collect();
        if kept.len() == n {
            return shape;
        }
        shape = kept;
    }
}

/// A piece's triangles grown together: a shape takes the neighbour beyond
/// one of its edges whenever the two make a shape that turns inward at no
/// corner, until no two do (each pair is tried again after either grew).
/// The shapes, without the points along their straight edges, are then cut
/// from one corner into four-cornered faces (and one of three where the
/// corners are odd). Holes need no care: a shape never grows around one.
fn grown(triangles: &[[u32; 3]], at: &[P2]) -> Vec<Vec<u32>> {
    let mut shapes: Vec<Vec<u32>> = triangles.iter().map(|t| t.to_vec()).collect();
    let mut owner: HashMap<(u32, u32), usize> = HashMap::new();
    for (s, ids) in shapes.iter().enumerate() {
        for k in 0..3 {
            owner.insert((ids[k], ids[(k + 1) % 3]), s);
        }
    }
    for p in 0..shapes.len() {
        // Round and round its edges, until a whole round took nothing.
        let (mut i, mut tried) = (0usize, 0usize);
        while shapes[p].len() >= 3 && tried < shapes[p].len() {
            let n = shapes[p].len();
            i %= n;
            let (a, b) = (shapes[p][i], shapes[p][(i + 1) % n]);
            let with = owner
                .get(&(b, a))
                .copied()
                .filter(|&q| q != p && shapes[q].len() >= 3);
            let Some((q, (one, gone, fresh))) =
                with.and_then(|q| Some((q, taken(&shapes[p], i, &shapes[q], q, &owner, at)?)))
            else {
                i += 1;
                tried += 1;
                continue;
            };
            for (x, y) in gone {
                owner.remove(&(x, y));
                owner.remove(&(y, x));
            }
            // (The neighbour's edges are the shape's now, and tried first.)
            for k in fresh..one.len() {
                owner.insert((one[k], one[(k + 1) % one.len()]), p);
            }
            shapes[p] = one;
            shapes[q].clear();
            i = fresh.saturating_sub(1);
            tried = 0;
        }
    }
    let mut out = Vec::new();
    for shape in shapes {
        if shape.len() < 3 {
            continue;
        }
        let whole = shape.clone();
        let shape = cornered(shape, at);
        if shape.len() < 3 {
            // (Nothing but straight edges: kept as it was.)
            out.push(whole[..whole.len().min(4)].to_vec());
            continue;
        }
        let mut k = 1;
        while k + 1 < shape.len() {
            let end = (k + 2).min(shape.len() - 1);
            let mut face = vec![shape[0]];
            face.extend(&shape[k..=end]);
            out.push(face);
            k = end;
        }
    }
    out
}

/// The shape `p` and `q`, its neighbour beyond its edge `edge`, as one:
/// the whole, the edges that were between them, and where in the whole
/// `q`'s part begins. None when the whole would turn inward where what
/// they share ends. (Two shapes that turn inward nowhere share one run of
/// edges, so the run is followed from `edge` both ways.)
#[allow(clippy::type_complexity)]
fn taken(
    p: &[u32],
    edge: usize,
    q: &[u32],
    q_index: usize,
    owner: &HashMap<(u32, u32), usize>,
    at: &[P2],
) -> Option<(Vec<u32>, Vec<(u32, u32)>, usize)> {
    let n = p.len();
    let shared = |i: usize| owner.get(&(p[(i + 1) % n], p[i % n])) == Some(&q_index);
    let (mut start, mut count) = (edge, 1);
    while count < n && shared(start + n - 1) {
        start = (start + n - 1) % n;
        count += 1;
    }
    while count < n && shared(start + count) {
        count += 1;
    }
    if count >= n || count >= q.len() {
        return None;
    }
    // p from the run's end round to its start, then q's corners that are
    // not on the run.
    let m = q.len();
    let last = p[(start + count) % n];
    let t = q.iter().position(|&x| x == last)?;
    for k in 0..=count {
        if q[(t + k) % m] != p[(start + count - k) % n] {
            return None;
        }
    }
    // Where the run ends, with the corners the whole has there.
    let fresh = n - count + 1;
    let len = fresh + m - count - 1;
    if len < 3 {
        return None;
    }
    let corner = |i: usize| -> u32 {
        if i < fresh {
            p[(start + count + i) % n]
        } else {
            q[(t + count + 1 + i - fresh) % m]
        }
    };
    let turn = |i: usize| {
        not_inward(
            at[corner((i + len - 1) % len) as usize],
            at[corner(i) as usize],
            at[corner((i + 1) % len) as usize],
        )
    };
    if !turn(0) || !turn(fresh - 1) {
        return None;
    }
    let one: Vec<u32> = (0..len).map(corner).collect();
    let gone = (0..count)
        .map(|k| (p[(start + k) % n], p[(start + k + 1) % n]))
        .collect();
    Some((one, gone, fresh - 1))
}

/// A piece cut anew from its outline; None when it has a hole, a pinched
/// point or too long an outline, or when the outline does not cover what
/// the triangles do.
fn recut(
    triangles: &[[u32; 3]],
    edge: &HashMap<(u32, u32), usize>,
    at: &[P2],
) -> Option<Vec<Vec<u32>>> {
    if triangles.len() == 1 {
        return Some(vec![triangles[0].to_vec()]);
    }
    // The outline: the edges no triangle runs the other way.
    let mut next: BTreeMap<u32, u32> = BTreeMap::new();
    let mut edges = 0usize;
    for ids in triangles {
        for k in 0..3 {
            let (a, b) = (ids[k], ids[(k + 1) % 3]);
            if !edge.contains_key(&(b, a)) {
                if next.insert(a, b).is_some() {
                    return None;
                }
                edges += 1;
            }
        }
    }
    let start = *next.keys().next()?;
    let mut outline = vec![start];
    let mut now = *next.get(&start)?;
    while now != start {
        if outline.len() > edges {
            return None;
        }
        outline.push(now);
        now = *next.get(&now)?;
    }
    if outline.len() != edges {
        return None;
    }
    // The points along its straight edges go.
    loop {
        let n = outline.len();
        if n < 3 {
            return None;
        }
        let kept: Vec<u32> = (0..n)
            .filter(|&i| {
                let (a, b, c) = (
                    at[outline[(i + n - 1) % n] as usize],
                    at[outline[i] as usize],
                    at[outline[(i + 1) % n] as usize],
                );
                let (e1, e2) = (sub2(b, a), sub2(c, b));
                let straight = cross2(e1, e2).abs() <= 1e-5 * length2(e1) * length2(e2)
                    && e1[0] * e2[0] + e1[1] * e2[1] > 0.;
                !straight
            })
            .map(|i| outline[i])
            .collect();
        if kept.len() == n {
            break;
        }
        outline = kept;
    }
    if outline.len() > MOST_OUTLINE {
        return None;
    }
    // It covers what the triangles cover.
    let area = |ids: &[u32]| -> f64 {
        (0..ids.len())
            .map(|i| cross2(at[ids[i] as usize], at[ids[(i + 1) % ids.len()] as usize]))
            .sum::<f64>()
            / 2.
    };
    let covered: f64 = triangles.iter().map(|t| area(t)).sum();
    let outlined = area(&outline);
    if covered <= 0. || (outlined - covered).abs() > covered * 1e-3 + 1e-3 {
        return None;
    }
    // Ears cut off one by one.
    let mut rest = outline;
    let mut cut: Vec<[u32; 3]> = Vec::new();
    while rest.len() > 3 {
        let n = rest.len();
        let ear = (0..n).find(|&i| {
            let (ia, ib, ic) = (rest[(i + n - 1) % n], rest[i], rest[(i + 1) % n]);
            let (a, b, c) = (at[ia as usize], at[ib as usize], at[ic as usize]);
            if !bulges(a, b, c) {
                return false;
            }
            // No other corner in it or on its edge.
            !rest.iter().any(|&other| {
                if other == ia || other == ib || other == ic {
                    return false;
                }
                let p = at[other as usize];
                let slack = -1e-7
                    * (length2(sub2(b, a)) + length2(sub2(c, b)) + length2(sub2(a, c))).powi(2);
                cross2(sub2(b, a), sub2(p, a)) >= slack
                    && cross2(sub2(c, b), sub2(p, b)) >= slack
                    && cross2(sub2(a, c), sub2(p, c)) >= slack
            })
        })?;
        cut.push([rest[(ear + n - 1) % n], rest[ear], rest[(ear + 1) % n]]);
        rest.remove(ear);
    }
    let last = [rest[0], rest[1], rest[2]];
    if !bulges(
        at[last[0] as usize],
        at[last[1] as usize],
        at[last[2] as usize],
    ) {
        return None;
    }
    cut.push(last);
    Some(paired(&cut, at))
}

/// Triangles joined two and two along an edge where the two make a
/// four-cornered face that bulges at every corner; the others as they are.
fn paired(triangles: &[[u32; 3]], at: &[P2]) -> Vec<Vec<u32>> {
    let mut edge: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
    for (t, ids) in triangles.iter().enumerate() {
        for k in 0..3 {
            edge.entry((ids[k], ids[(k + 1) % 3])).or_default().push(t);
        }
    }
    let mut used = vec![false; triangles.len()];
    let mut out = Vec::new();
    for (t, ids) in triangles.iter().enumerate() {
        if used[t] {
            continue;
        }
        used[t] = true;
        let mut made = None;
        'edges: for k in 0..3 {
            let (a, b, c) = (ids[k], ids[(k + 1) % 3], ids[(k + 2) % 3]);
            for &other in edge.get(&(b, a)).map_or(&[][..], Vec::as_slice) {
                if used[other] {
                    continue;
                }
                let Some(d) = triangles[other].iter().copied().find(|&x| x != a && x != b) else {
                    continue;
                };
                // (a, d, b, c): the other's corner between the shared edge's ends.
                let four = [a, d, b, c];
                let p = four.map(|id| at[id as usize]);
                if (0..4).all(|i| bulges(p[(i + 3) % 4], p[i], p[(i + 1) % 4])) {
                    used[other] = true;
                    made = Some(four.to_vec());
                    break 'edges;
                }
            }
        }
        out.push(made.unwrap_or_else(|| ids.to_vec()));
    }
    out
}
