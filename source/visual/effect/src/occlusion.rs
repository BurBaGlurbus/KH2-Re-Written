//! The map's occluders (BAR type 19 `WA_t`, a plain COCT whose polygons
//! are quads) and the effect visibility test built on them.
//!
//! Every frame FUN_140170270 → FUN_140185930 turns each quad of an enabled
//! mesh that faces the camera and is on screen into five planes: the quad's
//! own and four through the camera and its edges. An effect instance whose
//! PDATA bounding box (eight corners through the instance matrix,
//! FUN_1402c1fc0) is off screen or lies behind all five planes of one
//! occluder is "occluded" (FUN_1401702c0), and FUN_1402c28e0 then neither
//! steps nor draws it when its PDATA asks for it (header +0xf8,
//! viewClipStop), once it has run its first tick.
//!
//! Coordinates are the game's (Y down), as the COCT and the effect VM keep
//! them. The visibility test (FUN_140186130) clips `(x, y, z, w)` against
//! `|x|, |y|, |z| <= w`; here the clip space is the scene camera's own
//! frustum ([`Clip`]).
use crate::math::{self, Mat};
use data::room_collision::RoomCollision;

/// One occluder polygon in file order (node, mesh, polygon).
#[derive(Clone, Debug, PartialEq)]
pub struct Quad {
    /// The mesh's background group bit (mesh +0x11): the mesh is enabled
    /// while the group is on (FUN_1401722f0, FUN_1401715a0 / FUN_140170f50).
    pub group: u8,
    /// The COCT plane (normal, d) of the polygon.
    pub plane: [f32; 4],
    /// The corners; a triangle repeats nothing here and has `corners == 3`.
    pub v: [[f32; 3]; 4],
    pub corners: u8,
}

/// The map's occluders, read once with the map.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Occluders {
    pub quads: Vec<Quad>,
}

/// Five planes (normal, d): a point is behind the occluder when it is on the
/// negative side of all five.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frustum {
    pub planes: [[f32; 4]; 5],
}

/// FUN_140185930 writes at most this many (the buffer at DAT_140abd4d0 /
/// mgr+0x508 holds 0x500 bytes; the exe does not check).
pub const MAX_FRUSTA: usize = 16;

/// The camera's clip transform: view (the effect VM's `game_view`), then a
/// perspective with these scales and planes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clip {
    pub view: Mat,
    /// 1 / tan(half the horizontal and vertical field of view).
    pub scale: [f32; 2],
    pub near: f32,
    pub far: f32,
}

impl Clip {
    /// `(x, y, z, w)` of a game-space point.
    pub fn clip(&self, p: [f32; 3]) -> [f32; 4] {
        let v = math::apply(&self.view, [p[0], p[1], p[2], 1.]);
        let (n, f) = (self.near, self.far);
        [
            v[0] * self.scale[0],
            v[1] * self.scale[1],
            v[2] * (f + n) / (f - n) - 2. * f * n / (f - n),
            v[2],
        ]
    }

    /// FUN_140186130: the eight points' clip codes ANDed; the box is on
    /// screen (inside or straddling) when no one side has all of them out.
    pub fn on_screen(&self, pts: &[[f32; 3]; 8]) -> bool {
        let mut all = 0x3fu32;
        for &p in pts {
            let [x, y, z, w] = self.clip(p);
            let code = u32::from(w < x)
                | u32::from(x < -w) << 1
                | u32::from(w < y) << 2
                | u32::from(y < -w) << 3
                | u32::from(w < z) << 4
                | u32::from(z < -w) << 5;
            all &= code;
            if all == 0 {
                return true;
            }
        }
        all == 0
    }
}

fn float3(bits: [u32; 4]) -> [f32; 3] {
    [
        f32::from_bits(bits[0]),
        f32::from_bits(bits[1]),
        f32::from_bits(bits[2]),
    ]
}

impl Occluders {
    /// The polygons in the order FUN_140185930 walks them: nodes, each
    /// node's mesh range, each mesh's polygon range.
    pub fn from_coct(c: &RoomCollision) -> Occluders {
        let mut quads = Vec::new();
        for node in &c.nodes {
            for mi in node.mesh_range[0]..node.mesh_range[1] {
                let Some(mesh) = c.meshes.get(mi as usize) else {
                    continue;
                };
                for pi in mesh.polygon_range[0]..mesh.polygon_range[1] {
                    let Some(p) = c.polygons.get(pi as usize) else {
                        continue;
                    };
                    let Some(&plane) = c.plane_bits.get(p.plane as usize) else {
                        continue;
                    };
                    let vertex = |i: i16| c.vertex_bits.get(i as usize).map(|&b| float3(b));
                    let (Some(a), Some(b), Some(cc)) = (
                        vertex(p.vertices[0]),
                        vertex(p.vertices[1]),
                        vertex(p.vertices[2]),
                    ) else {
                        continue;
                    };
                    // FUN_1401729d0: a fourth corner unless it is 0xffff.
                    let d = (p.vertices[3] != -1)
                        .then(|| vertex(p.vertices[3]))
                        .flatten();
                    quads.push(Quad {
                        group: mesh.group,
                        plane: plane.map(f32::from_bits),
                        v: [a, b, cc, d.unwrap_or(a)],
                        corners: if d.is_some() { 4 } else { 3 },
                    });
                }
            }
        }
        Occluders { quads }
    }

    /// FUN_140185930 for the camera at `eye` (game space) with the groups of
    /// `mask` on.
    pub fn frusta(&self, eye: [f32; 3], clip: &Clip, mask: u64) -> Vec<Frustum> {
        let mut out = Vec::new();
        for q in &self.quads {
            if q.group >= 64 || mask >> q.group & 1 == 0 {
                continue;
            }
            let pl = q.plane;
            // The camera behind the quad's plane.
            if eye[0] * pl[0] + eye[1] * pl[1] + eye[2] * pl[2] + pl[3] < 0. {
                continue;
            }
            let v = q.v;
            // FUN_14018b620: a quad's corners twice; a triangle's cycled.
            let pts = if q.corners == 4 {
                [v[0], v[1], v[2], v[3], v[0], v[1], v[2], v[3]]
            } else {
                [v[0], v[1], v[2], v[0], v[1], v[2], v[0], v[1]]
            };
            if !clip.on_screen(&pts) {
                continue;
            }
            // FUN_140186280 (each plane FUN_14018b200).
            out.push(Frustum {
                planes: [
                    plane(v[0], v[1], v[2]),
                    plane(eye, v[2], v[3]),
                    plane(eye, v[0], v[1]),
                    plane(eye, v[3], v[0]),
                    plane(eye, v[1], v[2]),
                ],
            });
            if out.len() == MAX_FRUSTA {
                break;
            }
        }
        out
    }
}

/// FUN_14018b200: the plane through `o`, `a`, `b` with normal
/// normalize((a − o) × (b − o)) (left as is when its length is 0).
fn plane(o: [f32; 3], a: [f32; 3], b: [f32; 3]) -> [f32; 4] {
    let a = [a[0] - o[0], a[1] - o[1], a[2] - o[2]];
    let b = [b[0] - o[0], b[1] - o[1], b[2] - o[2]];
    let mut n = [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ];
    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if l != 0. {
        let k = 1. / l;
        n = n.map(|c| c * k);
    }
    [n[0], n[1], n[2], -(n[0] * o[0] + n[1] * o[1] + n[2] * o[2])]
}

/// FUN_140185f00: all eight points behind all five planes.
pub fn behind(f: &Frustum, pts: &[[f32; 3]; 8]) -> bool {
    f.planes.iter().all(|p| {
        pts.iter()
            .all(|c| c[0] * p[0] + c[1] * p[1] + c[2] * p[2] + p[3] < 0.)
    })
}

/// FUN_1401702c0: off screen, or behind one of the occluders.
pub fn occluded(clip: &Clip, frusta: &[Frustum], pts: &[[f32; 3]; 8]) -> bool {
    !clip.on_screen(pts) || frusta.iter().any(|f| behind(f, pts))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::IDENTITY;

    /// A camera at the origin looking down +z (the VM's view: x right,
    /// y down, z forward), 90 degrees each way.
    fn clip() -> Clip {
        Clip {
            view: IDENTITY,
            scale: [1., 1.],
            near: 4.,
            far: 4_000_000.,
        }
    }

    fn cube(c: [f32; 3], h: f32) -> [[f32; 3]; 8] {
        std::array::from_fn(|i| {
            [
                c[0] + if i & 1 == 0 { h } else { -h },
                c[1] + if i & 2 == 0 { h } else { -h },
                c[2] + if i & 4 == 0 { h } else { -h },
            ]
        })
    }

    /// A wall at z = 100 facing the camera (its plane positive towards it,
    /// wound so the corners' own plane agrees).
    fn wall() -> Occluders {
        Occluders {
            quads: vec![Quad {
                group: 0,
                plane: [0., 0., -1., 100.],
                v: [
                    [-50., -50., 100.],
                    [-50., 50., 100.],
                    [50., 50., 100.],
                    [50., -50., 100.],
                ],
                corners: 4,
            }],
        }
    }

    #[test]
    fn a_box_in_view_is_on_screen_and_one_behind_the_camera_is_not() {
        assert!(clip().on_screen(&cube([0., 0., 50.], 5.)));
        assert!(!clip().on_screen(&cube([0., 0., -50.], 5.)));
        assert!(!clip().on_screen(&cube([500., 0., 50.], 5.)));
        // Straddling the left edge counts as on screen.
        assert!(clip().on_screen(&cube([50., 0., 50.], 5.)));
    }

    #[test]
    fn a_box_wholly_behind_the_wall_is_occluded_and_one_in_front_or_beside_is_not() {
        let c = clip();
        let f = wall().frusta([0.; 3], &c, 1);
        assert_eq!(f.len(), 1);
        assert!(occluded(&c, &f, &cube([0., 0., 300.], 10.)));
        assert!(!occluded(&c, &f, &cube([0., 0., 50.], 10.)));
        // Partly past the wall's edge (the wall spans |x| <= 150 at z 300).
        assert!(!occluded(&c, &f, &cube([150., 0., 300.], 10.)));
    }

    #[test]
    fn a_wall_seen_from_behind_or_with_its_group_off_hides_nothing() {
        let c = clip();
        assert!(wall().frusta([0.; 3], &c, 0).is_empty());
        let behind = Clip {
            view: [
                [1., 0., 0., 0.],
                [0., 1., 0., 0.],
                [0., 0., 1., 0.],
                [0., 0., -200., 1.],
            ],
            ..c
        };
        assert!(wall().frusta([0., 0., 200.], &behind, 1).is_empty());
    }

    #[test]
    fn at_most_sixteen_occluders_are_built() {
        let mut w = wall();
        let q = w.quads[0].clone();
        w.quads = vec![q; 20];
        assert_eq!(w.frusta([0.; 3], &clip(), 1).len(), MAX_FRUSTA);
    }
}
