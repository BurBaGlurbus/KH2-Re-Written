//! A room's spot sounds (sound-placement research §3): map-collision
//! polygons whose attribute has bits 17..18 set (FUN_140172a30 at collision
//! load) each get one looped request of the room's 12soundinfo spot number
//! (+0x0A) from its ambient bank (FUN_140189b60 → FUN_1401de010, kind 4).
//!
//! Its place is fixed when it starts (FUN_1401dd880 → FUN_140189990): the
//! camera eye's projection when it lies over the polygon, else the nearest
//! point of its edges, within 5000 units (DAT_1405b26e4). A later frame
//! with nothing of the polygon in reach silences it for the rest of the
//! room (request +0x2c set to 0; nothing restores it). Shipped data uses
//! them in hb23 and hb25 only.
use audio::spatial::Listener;

/// DAT_1405b26e4.
pub const REACH: f32 = 5000.;
/// Mixer keys: a flag over the polygon's index.
pub const SPOT_KEY: u32 = 0x4000_0000;

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Waiting,
    Playing([f32; 3]),
    Silenced,
}

/// One polygon's sound.
#[derive(Clone, Debug)]
pub struct Spot {
    pub polygon: usize,
    pub corners: Vec<[f32; 3]>,
    pub sound: u32,
    pub state: State,
    /// The started request's own volume and music flag (its gain follows
    /// the listener).
    pub follow: Option<(f32, bool)>,
}

/// The room's spots: its flagged polygons, when the row names a sound.
pub fn collect(world: &collision::World, sound: Option<u32>) -> Vec<Spot> {
    let Some(sound) = sound else {
        return Vec::new();
    };
    world
        .polygons()
        .into_iter()
        .enumerate()
        .filter(|(_, p)| (p.attr >> 17) & 3 != 0)
        .map(|(polygon, p)| Spot {
            polygon,
            corners: p.corners,
            sound,
            state: State::Waiting,
            follow: None,
        })
        .collect()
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

fn along(a: [f32; 3], b: [f32; 3], p: [f32; 3]) -> [f32; 3] {
    let ab = sub(b, a);
    let len = dot(ab, ab);
    let t = if len > 0. {
        (dot(sub(p, a), ab) / len).clamp(0., 1.)
    } else {
        0.
    };
    [a[0] + ab[0] * t, a[1] + ab[1] * t, a[2] + ab[2] * t]
}

/// FUN_140189990: the point of a convex polygon nearest `p` within
/// `REACH`: the projection when it falls inside (FUN_140179150 /
/// FUN_14018b760), else the nearest edge point (FUN_140178cb0).
pub fn nearest(corners: &[[f32; 3]], p: [f32; 3]) -> Option<[f32; 3]> {
    if corners.len() < 3 {
        return None;
    }
    let n = cross(sub(corners[1], corners[0]), sub(corners[2], corners[0]));
    let nn = dot(n, n);
    if nn > 0. {
        let k = dot(sub(p, corners[0]), n) / nn;
        let q = [p[0] - n[0] * k, p[1] - n[1] * k, p[2] - n[2] * k];
        let m = corners.len();
        let side = |i: usize| {
            dot(
                cross(sub(corners[(i + 1) % m], corners[i]), sub(q, corners[i])),
                n,
            )
        };
        let first = side(0);
        if (0..m).all(|i| side(i) * first >= 0.) && (k * k * nn).sqrt() <= REACH {
            return Some(q);
        }
    }
    let m = corners.len();
    (0..m)
        .map(|i| along(corners[i], corners[(i + 1) % m], p))
        .map(|q| (q, dot(sub(q, p), sub(q, p))))
        .filter(|(_, d)| d.sqrt() <= REACH)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(q, _)| q)
}

/// What a frame does to the spots: (spot index, start at) and stops.
pub fn step(spots: &mut [Spot], listener: &Listener) -> (Vec<(usize, [f32; 3])>, Vec<usize>) {
    let (mut start, mut stop) = (Vec::new(), Vec::new());
    for (i, s) in spots.iter_mut().enumerate() {
        let near = nearest(&s.corners, listener.eye);
        match (&s.state, near) {
            (State::Waiting, Some(at)) => {
                s.state = State::Playing(at);
                start.push((i, at));
            }
            (State::Playing(_), None) => {
                s.state = State::Silenced;
                stop.push(i);
            }
            _ => {}
        }
    }
    (start, stop)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SQUARE: [[f32; 3]; 4] = [
        [0., 0., 0.],
        [100., 0., 0.],
        [100., 0., 100.],
        [0., 0., 100.],
    ];

    #[test]
    fn over_the_polygon_the_place_is_the_projection() {
        assert_eq!(nearest(&SQUARE, [50., 300., 50.]), Some([50., 0., 50.]));
    }

    #[test]
    fn beside_it_the_nearest_edge_point_within_reach() {
        assert_eq!(nearest(&SQUARE, [300., 0., 50.]), Some([100., 0., 50.]));
        assert_eq!(nearest(&SQUARE, [6000., 0., 50.]), None);
    }

    #[test]
    fn a_spot_out_of_reach_stays_silent_for_the_room() {
        let mut spots = vec![Spot {
            polygon: 0,
            corners: SQUARE.to_vec(),
            sound: 5025,
            state: State::Waiting,
            follow: None,
        }];
        let near = Listener::looking([50., 100., 50.], [50., 0., 60.]);
        let far = Listener::looking([9000., 100., 50.], [9000., 0., 60.]);
        let (start, _) = step(&mut spots, &near);
        assert_eq!(start, vec![(0, [50., 0., 50.])]);
        let (_, stop) = step(&mut spots, &far);
        assert_eq!(stop, vec![0]);
        let (start, _) = step(&mut spots, &near);
        assert!(start.is_empty());
        assert_eq!(spots[0].state, State::Silenced);
    }
}
