//! TIAFPBIN node evaluation (the escape's and the ride's camera, rider and vehicle paths).

use crate::course::data::{Node, Tiaf};
use crate::course::math::*;

/// Sub ids looked up by the escape [O 140548bd0 / 140548ed0 / 140548c00].
pub const SUB_CAMERA: u8 = 1;
pub const SUB_SORA: u8 = 2;
pub const SUB_CARPET: u8 = 3;

/// Pivot used by nodes with flags bit 0 (DAT_1406017e0 / DAT_140601250,
/// DAT_140604170 / DAT_140604180) [O].
pub const PIVOT_LIFT: Vec3 = [0.0, 100.0, 0.0];

/// Below this blend factor the left key is used alone (DAT_1406239b4) [O].
pub const BLEND_EPSILON: f32 = 1.0e-4;

fn key_pos(n: &Node, i: usize) -> Vec3 {
    let p = n.keys[i].pos;
    [p[0], -p[1], -p[2]]
}

fn key_rot(n: &Node, i: usize) -> Vec3 {
    let r = n.keys[i].rot;
    [r[0], -r[1], -r[2]]
}

// FUN_140558710 key search: before/at the first key -> key 0; at/after
// the last key -> last key; otherwise a binary search for the segment
// [i, i+1] with key[i].time < t <= key[i+1].time, blend
// (t - ti) / (ti1 - ti) unless key i has flag bit 0 (hold). An exact hit
// on a probed key returns that key with no blend.
fn segment(n: &Node, t: f32) -> (usize, usize, f32) {
    let count = n.keys.len();
    if count == 0 || t <= n.keys[0].time {
        return (0, 0, 0.0);
    }
    let last = count - 1;
    if t >= n.keys[last].time {
        return (last, last, 0.0);
    }
    let (mut lo, mut hi) = (0usize, last);
    while hi - lo > 1 {
        let mid = lo + (hi - lo) / 2;
        let tm = n.keys[mid].time;
        if t == tm {
            return (mid, mid, 0.0);
        }
        if n.keys[lo].time < t && t <= tm {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let f = if n.keys[lo].flags & 1 == 0 {
        let t0 = n.keys[lo].time;
        (t - t0) / (n.keys[hi].time - t0)
    } else {
        0.0
    };
    (lo, hi, f)
}

// FUN_140558710: local matrix of one node at path frame t.
pub fn node_local(n: &Node, t: f32) -> Mat4 {
    if n.keys.is_empty() {
        return IDENTITY;
    }
    let (a, b, f) = segment(n, t);
    let pivot = n.flags & 1 != 0;
    let mut m;
    if f <= BLEND_EPSILON {
        m = IDENTITY;
        if pivot {
            add_translation(&mut m, PIVOT_LIFT);
            m = rotate_euler(&m, key_rot(n, a));
            add_translation(&mut m, [0.0, -PIVOT_LIFT[1], 0.0]);
        } else {
            m = rotate_euler(&m, key_rot(n, a));
        }
        add_translation(&mut m, key_pos(n, a));
    } else {
        let qa = quat_from_mat(&rotate_euler(&IDENTITY, key_rot(n, a)));
        let qb = quat_from_mat(&rotate_euler(&IDENTITY, key_rot(n, b)));
        let r = mat_from_quat(slerp(qa, qb, f));
        let p = lerp3(key_pos(n, a), key_pos(n, b), f);
        if pivot {
            m = IDENTITY;
            add_translation(&mut m, PIVOT_LIFT);
            m = then(&m, &r);
            add_translation(&mut m, [0.0, -PIVOT_LIFT[1], 0.0]);
        } else {
            m = r;
        }
        add_translation(&mut m, p);
    }
    m
}

/// FUN_140558490: the node's direction at path frame `t`, from the keys
/// by index (not by time): key `max(0, (int)(t - start_time))` to the next
/// one, or the last two keys past the end; y and z negated as the
/// evaluator's, normalized. A node with fewer than two keys gives zero.
pub fn node_tangent(n: &Node, t: f32) -> Vec3 {
    let count = n.keys.len();
    if count < 2 {
        return [0.0; 3];
    }
    let i = ((t - n.start_time) as i32).max(0) as usize;
    let i = if i < count - 1 { i } else { count - 2 };
    let (a, b) = (key_pos(n, i), key_pos(n, i + 1));
    let mut d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    normalize(&mut d);
    d
}

/// The per-node cache filled once per tick (task FUN_140548310 at task
/// priority 0x36b1 [O]); every node is evaluated at the same frame.
#[derive(Debug, Clone)]
pub struct NodeCache {
    pub local: Vec<Mat4>,
}

impl NodeCache {
    pub fn new(t: &Tiaf) -> Self {
        NodeCache {
            local: vec![IDENTITY; t.nodes.len()],
        }
    }

    // FUN_140548310
    pub fn evaluate(&mut self, t: &Tiaf, frame: f32) {
        for (i, n) in t.nodes.iter().enumerate() {
            self.local[i] = node_local(n, frame);
        }
    }

    // FUN_1405585e0: first node with (id, sub); its cached matrix, then
    // each parent's cached matrix applied after it, up to parent 0xff.
    // The exe reads before the cache when nothing matches; this returns
    // None instead.
    pub fn world(&self, t: &Tiaf, id: u8, sub: u8) -> Option<Mat4> {
        let idx = t.nodes.iter().position(|n| n.id == id && n.sub == sub)?;
        let mut m = self.local[idx];
        let mut p = t.nodes[idx].parent;
        let mut guard = 0;
        while p != 0xff {
            let pi = p as usize;
            let parent = self.local.get(pi)?;
            m = then(&m, parent);
            p = t.nodes[pi].parent;
            guard += 1;
            if guard > t.nodes.len() {
                return None;
            }
        }
        Some(m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::data::{Key, Node, Tiaf};

    fn key(pos: Vec3, rot: Vec3, time: f32, flags: u32) -> Key {
        Key {
            pos,
            flags,
            rot,
            time,
        }
    }

    fn node(id: u8, sub: u8, parent: u8, flags: u8, keys: Vec<Key>) -> Node {
        Node {
            id,
            sub,
            parent,
            flags,
            start_time: 0.0,
            keys,
        }
    }

    #[test]
    fn tangent_steps_by_key_index() {
        let n = node(
            0,
            0,
            0xff,
            0,
            vec![
                key([0.0, 0.0, 0.0], [0.0; 3], 0.0, 0),
                key([0.0, 2.0, 0.0], [0.0; 3], 1.0, 0),
                key([3.0, 2.0, 0.0], [0.0; 3], 2.0, 0),
            ],
        );
        assert_eq!(node_tangent(&n, 0.5), [0.0, -1.0, 0.0]);
        assert_eq!(node_tangent(&n, 1.2), [1.0, 0.0, 0.0]);
        assert_eq!(node_tangent(&n, 9.0), [1.0, 0.0, 0.0]);
        assert_eq!(node_tangent(&n, -4.0), [0.0, -1.0, 0.0]);
    }

    #[test]
    fn position_blends_and_flips_y_z() {
        let n = node(
            1,
            0,
            0xff,
            0,
            vec![
                key([0.0, 0.0, 0.0], [0.0; 3], 0.0, 0),
                key([10.0, 20.0, 30.0], [0.0; 3], 10.0, 0),
            ],
        );
        let m = node_local(&n, 5.0);
        assert!((m[3][0] - 5.0).abs() < 1e-4);
        assert!((m[3][1] + 10.0).abs() < 1e-4);
        assert!((m[3][2] + 15.0).abs() < 1e-4);
    }

    #[test]
    fn hold_flag_keeps_left_key() {
        let n = node(
            1,
            0,
            0xff,
            0,
            vec![
                key([1.0, 0.0, 0.0], [0.0; 3], 0.0, 1),
                key([9.0, 0.0, 0.0], [0.0; 3], 10.0, 0),
            ],
        );
        assert_eq!(node_local(&n, 7.0)[3][0], 1.0);
        assert_eq!(node_local(&n, 10.0)[3][0], 9.0);
        assert_eq!(node_local(&n, -3.0)[3][0], 1.0);
    }

    #[test]
    fn pivot_rotation_moves_origin() {
        // rotating pi about Z around (0,-100,0): origin goes to (0,-200,0)
        let n = node(
            1,
            0,
            0xff,
            1,
            vec![key([0.0; 3], [0.0, 0.0, -std::f32::consts::PI], 0.0, 1)],
        );
        let m = node_local(&n, 0.0);
        let p = transform_point(&m, [0.0; 3]);
        assert!(p[0].abs() < 1e-3 && (p[1] + 200.0).abs() < 1e-3);
    }

    #[test]
    fn world_chains_parents() {
        let t = Tiaf {
            version: 0x401,
            nodes: vec![
                node(
                    2,
                    0,
                    0xff,
                    0,
                    vec![key([100.0, 0.0, 0.0], [0.0; 3], 0.0, 1)],
                ),
                node(2, 1, 0, 0, vec![key([0.0, -5.0, 0.0], [0.0; 3], 0.0, 1)]),
            ],
        };
        let mut c = NodeCache::new(&t);
        c.evaluate(&t, 0.0);
        let w = c.world(&t, 2, 1).unwrap();
        assert_eq!([w[3][0], w[3][1]], [100.0, 5.0]);
        assert!(c.world(&t, 3, 1).is_none());
    }
}
