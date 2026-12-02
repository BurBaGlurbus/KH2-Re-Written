//! The area's collision triangles as code mods see them, with a ray cast
//! over a grid of cells across X and Z.

use std::collections::HashMap;

/// Grid cell size across X and Z, in field units (2 m).
const CELL: f32 = 200.;
/// A ray that would visit more cells than this tests every triangle.
const MAX_CELLS: i64 = 4096;

#[derive(Clone, Debug, Default)]
pub struct Collision {
    pub triangles: Vec<[[f32; 3]; 3]>,
    cells: HashMap<(i32, i32), Vec<u32>>,
    /// Triangles too wide for the grid: tested by every ray.
    wide: Vec<u32>,
}

/// A ray's first hit: where, the triangle's normal (facing the ray's
/// start), and how far along the segment (0..1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub point: [f32; 3],
    pub normal: [f32; 3],
    pub t: f32,
    pub triangle: u32,
}

fn cell(v: f32) -> i32 {
    (v / CELL).floor() as i32
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

impl Collision {
    pub fn new(triangles: Vec<[[f32; 3]; 3]>) -> Collision {
        let mut cells: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        let mut wide = Vec::new();
        for (i, t) in triangles.iter().enumerate() {
            let xs = t.map(|p| p[0]);
            let zs = t.map(|p| p[2]);
            let (x0, x1) = (
                cell(xs.iter().copied().fold(f32::MAX, f32::min)),
                cell(xs.iter().copied().fold(f32::MIN, f32::max)),
            );
            let (z0, z1) = (
                cell(zs.iter().copied().fold(f32::MAX, f32::min)),
                cell(zs.iter().copied().fold(f32::MIN, f32::max)),
            );
            if (x1 - x0 + 1) as i64 * (z1 - z0 + 1) as i64 > MAX_CELLS {
                wide.push(i as u32);
                continue;
            }
            for x in x0..=x1 {
                for z in z0..=z1 {
                    cells.entry((x, z)).or_default().push(i as u32);
                }
            }
        }
        Collision {
            triangles,
            cells,
            wide,
        }
    }

    /// Möller–Trumbore against one triangle, both faces.
    fn test(&self, i: u32, from: [f32; 3], d: [f32; 3]) -> Option<(f32, [f32; 3])> {
        let [a, b, c] = self.triangles[i as usize];
        let (e1, e2) = (sub(b, a), sub(c, a));
        let p = cross(d, e2);
        let det = dot(e1, p);
        if det.abs() < 1e-9 {
            return None;
        }
        let inv = 1. / det;
        let s = sub(from, a);
        let u = dot(s, p) * inv;
        if !(0. ..=1.).contains(&u) {
            return None;
        }
        let q = cross(s, e1);
        let v = dot(d, q) * inv;
        if v < 0. || u + v > 1. {
            return None;
        }
        let t = dot(e2, q) * inv;
        (0. ..=1.).contains(&t).then(|| {
            let n = cross(e1, e2);
            let len = dot(n, n).sqrt().max(1e-12);
            let mut n = n.map(|v| v / len);
            if dot(n, d) > 0. {
                n = n.map(|v| -v);
            }
            (t, n)
        })
    }

    /// The first triangle the segment `from`..`to` crosses.
    pub fn raycast(&self, from: [f32; 3], to: [f32; 3]) -> Option<Hit> {
        let d = sub(to, from);
        let (x0, x1) = (cell(from[0].min(to[0])), cell(from[0].max(to[0])));
        let (z0, z1) = (cell(from[2].min(to[2])), cell(from[2].max(to[2])));
        let mut best: Option<Hit> = None;
        let consider = |i: u32, best: &mut Option<Hit>| {
            if let Some((t, normal)) = self.test(i, from, d)
                && best.is_none_or(|b| t < b.t)
            {
                *best = Some(Hit {
                    point: [from[0] + d[0] * t, from[1] + d[1] * t, from[2] + d[2] * t],
                    normal,
                    t,
                    triangle: i,
                });
            }
        };
        if (x1 - x0 + 1) as i64 * (z1 - z0 + 1) as i64 > MAX_CELLS || self.cells.is_empty() {
            for i in 0..self.triangles.len() as u32 {
                consider(i, &mut best);
            }
            return best;
        }
        for &i in &self.wide {
            consider(i, &mut best);
        }
        let mut seen = std::collections::HashSet::new();
        for x in x0..=x1 {
            for z in z0..=z1 {
                for &i in self.cells.get(&(x, z)).into_iter().flatten() {
                    if seen.insert(i) {
                        consider(i, &mut best);
                    }
                }
            }
        }
        best
    }
}
