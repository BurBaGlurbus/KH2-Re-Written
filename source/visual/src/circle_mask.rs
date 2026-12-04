//! gb::CIRCLE_MASK (FUN_140241d10, draw FUN_140241d70): a square of the 2D
//! layer whose eighths are covered one after another, hiding the art drawn
//! under it after it. The game draws it into the depth buffer: the square
//! (FUN_1402422d0) at depth 16000, then the covered part (FUN_1402425c0,
//! eight triangles from the centre) at 48000, writing no colour; the art
//! that follows (sprite flag 0x10, FUN_1401f40a0) passes the depth test
//! GREATER only where the cover is not. The Gummi HP gauge hides each of
//! its two bars this way (`gummi_hud`).
//!
//! Here the art is cut on the CPU instead: `Ui2dFrame::push_masked` draws
//! only the parts of its quads that lie in `CircleMask::visible`.

/// One mask: its centre (+8, +0xc), the square's side (+0x14, 100 from the
/// constructor) and the degrees covered (+0x10).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CircleMask {
    pub centre: [f32; 2],
    pub size: i32,
    pub angle: f32,
}

/// FUN_1402425c0's eighth: 45° (DAT_1405b67f0).
const EIGHTH: f32 = 45.;
/// Far enough to stand for "the rest of the layer".
const FAR: f32 = 1.0e5;

impl CircleMask {
    /// The convex pieces where art under the mask still shows: the four
    /// bands around the square, and in each eighth of the square the
    /// triangle the cover has not reached. They do not overlap.
    ///
    /// FUN_1402425c0: the cover starts at the square's left middle and turns
    /// counter-clockwise on screen (down the left side first). Eighth k runs
    /// from point S to point E (k·45° to (k+1)·45°); past (k+1)·45° it is
    /// covered, under k·45° it is not, and between, the cover's edge P moves
    /// from S toward E by fmod(angle, 45)/45 of the edge. The game cuts
    /// half the square's side times that share to an integer, measured
    /// from the square's centre line: from S where S is a middle point, from
    /// E where S is a corner.
    pub fn visible(&self) -> Vec<Vec<[f32; 2]>> {
        let [x, y] = self.centre;
        let h = (self.size / 2) as f32;
        let (l, r, t, b) = (x - h, x + h, y - h, y + h);
        let mut out = vec![
            vec![[-FAR, -FAR], [l, -FAR], [l, FAR], [-FAR, FAR]],
            vec![[r, -FAR], [FAR, -FAR], [FAR, FAR], [r, FAR]],
            vec![[l, -FAR], [r, -FAR], [r, t], [l, t]],
            vec![[l, b], [r, b], [r, FAR], [l, FAR]],
        ];
        // S of each eighth; E is the next one's S.
        let points = [
            [l, y], // left middle
            [l, b], // bottom left
            [x, b],
            [r, b],
            [r, y],
            [r, t],
            [x, t],
            [l, t],
        ];
        let a = self.angle;
        let f = (a % EIGHTH) / EIGHTH;
        for k in 0..8 {
            let s = points[k];
            let e = points[(k + 1) % 8];
            let (lo, hi) = (k as f32 * EIGHTH, (k + 1) as f32 * EIGHTH);
            let share = if a >= hi {
                1.
            } else if a <= lo {
                0.
            } else {
                f
            };
            if share >= 1. {
                continue;
            }
            // The coordinate that moves along the edge.
            let axis = if s[0] == e[0] { 1 } else { 0 };
            let mut p = s;
            p[axis] = if k.is_multiple_of(2) {
                s[axis] + (e[axis] - s[axis]).signum() * (h * share).trunc()
            } else {
                e[axis] + (s[axis] - e[axis]).signum() * (h * (1. - share)).trunc()
            };
            out.push(vec![self.centre, p, e]);
        }
        out
    }
}

/// A vertex of a cut quad: layout position, texel position and colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub at: [f32; 2],
    pub uv: [f32; 2],
    pub color: [f32; 4],
}

fn lerp(a: &Vertex, b: &Vertex, s: f32) -> Vertex {
    let m = |p: f32, q: f32| p + (q - p) * s;
    Vertex {
        at: [m(a.at[0], b.at[0]), m(a.at[1], b.at[1])],
        uv: [m(a.uv[0], b.uv[0]), m(a.uv[1], b.uv[1])],
        color: std::array::from_fn(|i| m(a.color[i], b.color[i])),
    }
}

fn cross(o: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

/// The part of the triangle `tri` inside the convex polygon `piece`
/// (Sutherland–Hodgman), as a fan of triangles; nothing when it is empty.
pub fn clip(tri: [Vertex; 3], piece: &[[f32; 2]]) -> Vec<[Vertex; 3]> {
    let n = piece.len();
    if n < 3 {
        return Vec::new();
    }
    let area: f32 = (0..n)
        .map(|i| cross([0., 0.], piece[i], piece[(i + 1) % n]))
        .sum();
    if area.abs() < 1e-6 {
        return Vec::new();
    }
    let side = area.signum();
    let mut poly = tri.to_vec();
    for i in 0..n {
        let (p, q) = (piece[i], piece[(i + 1) % n]);
        let inside = |v: &Vertex| cross(p, q, v.at) * side;
        let mut next = Vec::with_capacity(poly.len() + 1);
        for j in 0..poly.len() {
            let a = &poly[j];
            let b = &poly[(j + 1) % poly.len()];
            let (da, db) = (inside(a), inside(b));
            if da >= 0. {
                next.push(*a);
            }
            if (da >= 0.) != (db >= 0.) {
                next.push(lerp(a, b, da / (da - db)));
            }
        }
        poly = next;
        if poly.len() < 3 {
            return Vec::new();
        }
    }
    (1..poly.len() - 1)
        .map(|i| [poly[0], poly[i], poly[i + 1]])
        .filter(|t| cross(t[0].at, t[1].at, t[2].at).abs() > 1e-4)
        .collect()
}
