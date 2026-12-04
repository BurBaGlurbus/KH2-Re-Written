//! Body-versus-map collision, translated from the PC exe: the COCT world
//! (FUN_1401722f0), the sphere sweep (FUN_1401752e0 → FUN_140174640 /
//! FUN_140175190), the polygon gather (FUN_1401741c0), the segment ray
//! (FUN_140173b30 / FUN_14018b4d0) and the floor probe (FUN_140172840 /
//! FUN_140172640), driven by FUN_14016fec0 for the static map.
//!
//! Coordinates are the engine's (Y down: "up" is −y). The static map's
//! world matrix is the identity (W+0xe5 = 1). An object's own collision
//! meshes (`collider`) carry a world matrix (FUN_140174470): queries move
//! into the mesh's space through its inverse (W+0xa4) and their results come
//! back through the matrix (W+0x64), as FUN_1401752e0, FUN_140173b30,
//! FUN_140172640 and FUN_140173500 do when W+0xe5 is 0.
use data::room_collision::RoomCollision;

pub type V3 = [f32; 3];

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn scale(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
/// FUN_140140200 (three components).
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
/// FUN_140142120.
fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
/// FUN_140142080: normalizes in place unless the length is 0; returns the
/// length.
fn normalize(a: &mut V3) -> f32 {
    let l = dot(*a, *a).sqrt();
    if l != 0. {
        *a = scale(*a, 1. / l);
    }
    l
}
/// FUN_1401a8f20.
fn dist2(a: V3, b: V3) -> f32 {
    let d = sub(a, b);
    dot(d, d)
}

/// Push clearance (DAT_1405b2288).
pub const CLEARANCE: f32 = 0.008;
/// Query half-size factor × radius (DAT_1405b22e0).
pub const QUERY_SCALE: f32 = 1.5;
/// Knee offsets: airborne pass 1 (DAT_140623a4c) and pass 2 (DAT_1405b22dc).
pub const KNEE_AIR: f32 = 0.5;
pub const KNEE_EDGE: f32 = 1.02;
/// Point-in-polygon tolerance (DAT_1406239d8).
pub const FACE_TOLERANCE: f32 = 0.01;
/// Floor ray depth × offset (DAT_1405a9cb8) and its rise clamp
/// (DAT_140623be4).
pub const RAY_DEPTH: f32 = 3.0;
pub const RAY_RISE_MAX: f32 = 100.0;
/// Floor height reported without a floor.
pub const NO_FLOOR: f32 = 320000.0;
/// Most polygons one gather collects (`0x3fe < count` stops).
pub const GATHER_MAX: usize = 0x3ff;
/// [I] `World::push_walls`: polygons with a normal |y| of at least this are
/// floors, not walls (the test room's triangle split uses the same 0.5).
pub const WALL_MAX_Y: f32 = 0.5;
/// Pushes past which a grounded sub-step is reverted.
pub const PUSH_LIMIT: u32 = 9;
/// FUN_1401745c0's polygon filter: a polygon is gathered when
/// `attr & mask` equals `value` (W+0xe4 = 0) or differs from it (W+0xe4 = 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Filter {
    /// W+0x5c.
    mask: u32,
    /// W+0x60.
    value: u32,
    /// W+0xe4 = 1.
    unequal: bool,
}

impl Filter {
    /// FUN_1401745c0(W, 0xf, 4, 1, 0): body, floor and ray queries skip
    /// surface nibble 4.
    const BODY: Self = Self {
        mask: 0xf,
        value: 4,
        unequal: true,
    };
    /// FUN_1401745c0(W, 0, 0, 0, 0): the filter cleared.
    const NONE: Self = Self {
        mask: 0,
        value: 0,
        unequal: false,
    };
    /// FUN_1401745c0(W, 0x200, 0x200, 0, 0) in FUN_1401712b0: only the
    /// polygons a foot is placed on (attribute bit 9).
    const FOOT: Self = Self {
        mask: 0x200,
        value: 0x200,
        unequal: false,
    };
    /// FUN_1401745c0(W, 0x400, 0x400, 0, 0) in FUN_140184e30: only the
    /// polygons a ledge hang can take (attribute bit 10).
    const LEDGE: Self = Self {
        mask: LEDGE_ATTRIBUTE,
        value: LEDGE_ATTRIBUTE,
        unequal: false,
    };

    fn keeps(self, attr: u32) -> bool {
        let m = attr & self.mask;
        if self.unequal {
            m != self.value
        } else {
            m == self.value
        }
    }
}

/// The attribute bit of the polygons the ledge hang searches
/// (FUN_140184e30's filter).
pub const LEDGE_ATTRIBUTE: u32 = 0x400;
/// FUN_140184e30's pick: the score is the distance to the edge plus this
/// times the miss of the facing (`DAT_140623bb4` = 10), from a start of
/// `DAT_1405b2280` (1e14).
pub const LEDGE_FACING_WEIGHT: f32 = 10.;
const LEDGE_SCORE_START: f32 = 1.0e14;
/// FUN_140185400's span margin (`DAT_14071b688`, 0.008 on each axis).
const EDGE_MARGIN: f32 = 0.008;

/// A ledge FUN_140184e30 found: the nearest point on a polygon edge, the
/// edge's two corners in polygon order, and the polygon (obj+0xdb0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ledge {
    pub point: V3,
    pub from: V3,
    pub to: V3,
    pub polygon: u16,
}

/// Edge successor tables DAT_14071ba50 (triangle) / DAT_14071ba60 (quad).
const NEXT3: [usize; 3] = [1, 2, 0];
const NEXT4: [usize; 4] = [1, 2, 3, 0];

#[derive(Clone)]
struct Poly {
    verts: [u16; 4],
    plane: u16,
    bbox: u16,
    attr: u32,
    ground: u8,
}

#[derive(Clone)]
struct Mesh {
    bbox: [i16; 6],
    polys: [u16; 2],
    visible: bool,
    group: u8,
}

#[derive(Clone)]
struct Node {
    children: [i16; 8],
    bbox: [i16; 6],
    meshes: [u16; 2],
}

/// A collision world `W` (one COCT) with its mesh visibility.
#[derive(Clone)]
pub struct World {
    nodes: Vec<Node>,
    meshes: Vec<Mesh>,
    polys: Vec<Poly>,
    verts: Vec<V3>,
    planes: Vec<[f32; 4]>,
    bboxes: Vec<[i16; 6]>,
    /// COCT+0x0c: int16 box quantisation index.
    quant: usize,
    /// FUN_140174470: the world matrix (W+0x64) and its inverse (W+0xa4),
    /// row vectors (`p' = [x y z 1] · M`); None while it is the identity
    /// (W+0xe5 = 1).
    transform: Option<Box<([f32; 16], [f32; 16])>>,
}

/// `p · m` for a row vector with w = 1 (FUN_14013f900).
fn mul_point(m: &[f32; 16], p: V3) -> V3 {
    [
        p[0] * m[0] + p[1] * m[4] + p[2] * m[8] + m[12],
        p[0] * m[1] + p[1] * m[5] + p[2] * m[9] + m[13],
        p[0] * m[2] + p[1] * m[6] + p[2] * m[10] + m[14],
    ]
}

/// FUN_1401a9890: a general 4×4 inverse; None for a singular matrix.
fn invert(m: &[f32; 16]) -> Option<[f32; 16]> {
    let a = m.map(f64::from);
    let mut inv = [0f64; 16];
    inv[0] = a[5] * a[10] * a[15] - a[5] * a[11] * a[14] - a[9] * a[6] * a[15]
        + a[9] * a[7] * a[14]
        + a[13] * a[6] * a[11]
        - a[13] * a[7] * a[10];
    inv[4] = -a[4] * a[10] * a[15] + a[4] * a[11] * a[14] + a[8] * a[6] * a[15]
        - a[8] * a[7] * a[14]
        - a[12] * a[6] * a[11]
        + a[12] * a[7] * a[10];
    inv[8] = a[4] * a[9] * a[15] - a[4] * a[11] * a[13] - a[8] * a[5] * a[15]
        + a[8] * a[7] * a[13]
        + a[12] * a[5] * a[11]
        - a[12] * a[7] * a[9];
    inv[12] = -a[4] * a[9] * a[14] + a[4] * a[10] * a[13] + a[8] * a[5] * a[14]
        - a[8] * a[6] * a[13]
        - a[12] * a[5] * a[10]
        + a[12] * a[6] * a[9];
    inv[1] = -a[1] * a[10] * a[15] + a[1] * a[11] * a[14] + a[9] * a[2] * a[15]
        - a[9] * a[3] * a[14]
        - a[13] * a[2] * a[11]
        + a[13] * a[3] * a[10];
    inv[5] = a[0] * a[10] * a[15] - a[0] * a[11] * a[14] - a[8] * a[2] * a[15]
        + a[8] * a[3] * a[14]
        + a[12] * a[2] * a[11]
        - a[12] * a[3] * a[10];
    inv[9] = -a[0] * a[9] * a[15] + a[0] * a[11] * a[13] + a[8] * a[1] * a[15]
        - a[8] * a[3] * a[13]
        - a[12] * a[1] * a[11]
        + a[12] * a[3] * a[9];
    inv[13] = a[0] * a[9] * a[14] - a[0] * a[10] * a[13] - a[8] * a[1] * a[14]
        + a[8] * a[2] * a[13]
        + a[12] * a[1] * a[10]
        - a[12] * a[2] * a[9];
    inv[2] = a[1] * a[6] * a[15] - a[1] * a[7] * a[14] - a[5] * a[2] * a[15]
        + a[5] * a[3] * a[14]
        + a[13] * a[2] * a[7]
        - a[13] * a[3] * a[6];
    inv[6] = -a[0] * a[6] * a[15] + a[0] * a[7] * a[14] + a[4] * a[2] * a[15]
        - a[4] * a[3] * a[14]
        - a[12] * a[2] * a[7]
        + a[12] * a[3] * a[6];
    inv[10] = a[0] * a[5] * a[15] - a[0] * a[7] * a[13] - a[4] * a[1] * a[15]
        + a[4] * a[3] * a[13]
        + a[12] * a[1] * a[7]
        - a[12] * a[3] * a[5];
    inv[14] = -a[0] * a[5] * a[14] + a[0] * a[6] * a[13] + a[4] * a[1] * a[14]
        - a[4] * a[2] * a[13]
        - a[12] * a[1] * a[6]
        + a[12] * a[2] * a[5];
    inv[3] = -a[1] * a[6] * a[11] + a[1] * a[7] * a[10] + a[5] * a[2] * a[11]
        - a[5] * a[3] * a[10]
        - a[9] * a[2] * a[7]
        + a[9] * a[3] * a[6];
    inv[7] = a[0] * a[6] * a[11] - a[0] * a[7] * a[10] - a[4] * a[2] * a[11]
        + a[4] * a[3] * a[10]
        + a[8] * a[2] * a[7]
        - a[8] * a[3] * a[6];
    inv[11] = -a[0] * a[5] * a[11] + a[0] * a[7] * a[9] + a[4] * a[1] * a[11]
        - a[4] * a[3] * a[9]
        - a[8] * a[1] * a[7]
        + a[8] * a[3] * a[5];
    inv[15] = a[0] * a[5] * a[10] - a[0] * a[6] * a[9] - a[4] * a[1] * a[10]
        + a[4] * a[2] * a[9]
        + a[8] * a[1] * a[6]
        - a[8] * a[2] * a[5];
    let det = a[0] * inv[0] + a[1] * inv[4] + a[2] * inv[8] + a[3] * inv[12];
    if det == 0. || !det.is_finite() {
        return None;
    }
    Some(inv.map(|v| (v / det) as f32))
}

/// A camera segment hit (see `World::camera_ray`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraHit {
    pub point: V3,
    pub normal: V3,
    pub surface: u32,
}

/// An attack volume's environment hit (see `World::attack_ray`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AttackHit {
    pub point: V3,
    /// The polygon's stored plane normal (FUN_140173500 for a static map).
    pub normal: V3,
    /// The polygon's surface nibble (`attr & 0xf`, FUN_140170910); 1 picks
    /// the hit effect's category 0x100, any other 2.
    pub material: u32,
    /// The polygon hit (the script's map-line record keeps it).
    pub polygon: u16,
}

/// One polygon for presentation (collision overlays).
pub struct PolyView {
    pub corners: Vec<V3>,
    pub attr: u32,
    pub visible: bool,
}

impl World {
    /// FUN_1401722f0: every mesh starts hidden; meshes whose group bit is
    /// set in `group_mask` become visible.
    pub fn new(c: &RoomCollision, group_mask: u64) -> Result<Self, &'static str> {
        let attr_of = |i: i16| -> Result<u32, &'static str> {
            usize::try_from(i)
                .ok()
                .and_then(|i| c.attributes.get(i))
                .copied()
                .ok_or("polygon attribute outside table")
        };
        let polys = c
            .polygons
            .iter()
            .map(|p| {
                Ok(Poly {
                    verts: p.vertices.map(|v| v as u16),
                    plane: p.plane as u16,
                    bbox: p.bounding_box as u16,
                    attr: attr_of(p.attribute)?,
                    ground: p.ground,
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let verts: Vec<V3> = c
            .vertex_bits
            .iter()
            .map(|v| [0, 1, 2].map(|i| f32::from_bits(v[i])))
            .collect();
        for p in &polys {
            let n = if p.verts[3] == 0xffff { 3 } else { 4 };
            if p.verts[..n].iter().any(|&v| v as usize >= verts.len())
                || p.plane as usize >= c.plane_bits.len()
                || (p.bbox != 0xffff && p.bbox as usize >= c.bounding_boxes.len())
            {
                return Err("polygon reference outside table");
            }
        }
        let meshes = c
            .meshes
            .iter()
            .map(|m| Mesh {
                bbox: m.bounds,
                polys: m.polygon_range,
                visible: m.group < 64 && group_mask >> m.group & 1 != 0,
                group: m.group,
            })
            .collect();
        Ok(Self {
            nodes: c
                .nodes
                .iter()
                .map(|n| Node {
                    children: n.children,
                    bbox: n.bounds,
                    meshes: n.mesh_range,
                })
                .collect(),
            meshes,
            polys,
            verts,
            planes: c.plane_bits.iter().map(|p| p.map(f32::from_bits)).collect(),
            bboxes: c.bounding_boxes.clone(),
            quant: (c.kind.clamp(0, 3)) as usize,
            transform: None,
        })
    }

    /// FUN_140174470: the mesh's world matrix (row vectors, engine space).
    /// The identity marks the world untransformed (W+0xe5 = 1).
    pub fn set_matrix(&mut self, m: [f32; 16]) {
        const IDENTITY: [f32; 16] = [
            1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.,
        ];
        self.transform = if m == IDENTITY {
            None
        } else {
            // A singular matrix keeps no usable inverse; FUN_140173ef0 then
            // leaves the mesh out of the solve (see `degenerate`).
            Some(Box::new((m, invert(&m).unwrap_or([0.; 16]))))
        };
    }

    /// FUN_140173ef0: a matrix whose rows are shorter than the face
    /// tolerance (a mesh scaled to nothing) takes no part in a solve.
    pub fn degenerate(&self) -> bool {
        let Some(t) = &self.transform else {
            return false;
        };
        let m = &t.0;
        let row = |i: usize| (m[i] * m[i] + m[i + 1] * m[i + 1] + m[i + 2] * m[i + 2]).sqrt();
        row(0) < FACE_TOLERANCE || row(4) < FACE_TOLERANCE || row(8) < FACE_TOLERANCE
    }

    /// A world point in the mesh's own space (W+0xa4).
    fn local(&self, p: V3) -> V3 {
        match &self.transform {
            Some(t) => mul_point(&t.1, p),
            None => p,
        }
    }

    /// A mesh-space point in the world (W+0x64).
    fn world(&self, p: V3) -> V3 {
        match &self.transform {
            Some(t) => mul_point(&t.0, p),
            None => p,
        }
    }

    /// FUN_140173500's normal: the mesh-space normal turned by the matrix's
    /// 3×3 part and normalised.
    /// A world point through the matrix's change from `previous` to the
    /// current one (FUN_14040a0a0): where a rider at `p` is carried.
    pub fn carried(&self, previous: &[f32; 16], p: V3) -> V3 {
        match (invert(previous), &self.transform) {
            (Some(inv), Some(t)) => mul_point(&t.0, mul_point(&inv, p)),
            (Some(inv), None) => mul_point(&inv, p),
            (None, _) => p,
        }
    }

    /// FUN_14040a0a0's turn: the angle (atan2(x, z), engine) of the world
    /// +z direction carried from `previous` to the current matrix.
    pub fn carried_turn(&self, previous: &[f32; 16]) -> f32 {
        let dir = |m: &[f32; 16], v: V3| -> V3 {
            [
                v[0] * m[0] + v[1] * m[4] + v[2] * m[8],
                v[0] * m[1] + v[1] * m[5] + v[2] * m[9],
                v[0] * m[2] + v[1] * m[6] + v[2] * m[10],
            ]
        };
        let Some(inv) = invert(previous) else {
            return 0.;
        };
        let local = dir(&inv, [0., 0., 1.]);
        let d = match &self.transform {
            Some(t) => dir(&t.0, local),
            None => local,
        };
        d[0].atan2(d[2])
    }

    /// The current world matrix (the identity when untransformed).
    pub fn matrix(&self) -> [f32; 16] {
        match &self.transform {
            Some(t) => t.0,
            None => [
                1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.,
            ],
        }
    }

    fn world_normal(&self, n: V3) -> V3 {
        match &self.transform {
            Some(t) => {
                let m = &t.0;
                let mut v = [
                    n[0] * m[0] + n[1] * m[4] + n[2] * m[8],
                    n[0] * m[1] + n[1] * m[5] + n[2] * m[9],
                    n[0] * m[2] + n[1] * m[6] + n[2] * m[10],
                ];
                normalize(&mut v);
                v
            }
            None => n,
        }
    }

    /// FUN_1401715a0 / FUN_140174440: switch a background group's meshes.
    pub fn set_group(&mut self, group: u8, on: bool) {
        for m in self.meshes.iter_mut().filter(|m| m.group == group) {
            m.visible = on;
        }
    }

    pub fn polygons(&self) -> Vec<PolyView> {
        let mut visible = vec![false; self.polys.len()];
        for m in &self.meshes {
            for p in m.polys[0]..m.polys[1] {
                if let Some(v) = visible.get_mut(p as usize) {
                    *v |= m.visible;
                }
            }
        }
        self.polys
            .iter()
            .zip(visible)
            .map(|(p, visible)| PolyView {
                corners: self.corners(p).to_vec(),
                attr: p.attr,
                visible,
            })
            .collect()
    }

    fn corners(&self, p: &Poly) -> Few<V3, 4> {
        let n = if p.verts[3] == 0xffff { 3 } else { 4 };
        let mut out = Few::new();
        for &v in &p.verts[..n] {
            out.push(self.verts[v as usize]);
        }
        out
    }

    fn plane(&self, p: &Poly) -> [f32; 4] {
        self.planes[p.plane as usize]
    }

    /// FUN_140173500 for the static map: polygon `poly`'s plane normal,
    /// normalised (the map has no transform).
    /// The polygon's surface nibble (`attr & 0xf`, FUN_140170910).
    pub fn polygon_surface(&self, poly: u16) -> Option<u32> {
        let p = self.polys.get(poly as usize)?;
        Some(p.attr & 0xf)
    }

    pub fn polygon_normal(&self, poly: u16) -> Option<V3> {
        let p = self.polys.get(poly as usize)?;
        let [x, y, z, _] = self.plane(p);
        let l = (x * x + y * y + z * z).sqrt();
        (l > 0.).then(|| self.world_normal([x / l, y / l, z / l]))
    }

    /// FUN_1403b81d0's frame for a belt conveyor's floor (attribute bit 16):
    /// None for any other polygon. The belt's vector (`bg_set_belt_conveyor`)
    /// is `x · rows[0] + y · rows[1] + z · rows[2]` there.
    ///
    /// The corners (FUN_140173970, four rows that start as the identity, so a
    /// triangle's fourth is the origin) are sorted by z, lowest first. The
    /// edge between the first two, pointing toward −x, is crossed with the
    /// plane's normal (FUN_140173500) for the first row; the normal is the
    /// second, and the first crossed with the normal the third.
    pub fn conveyor_frame(&self, poly: u16) -> Option<[V3; 3]> {
        let p = self.polys.get(poly as usize)?;
        if p.attr >> 16 & 1 == 0 {
            return None;
        }
        let n = if p.verts[3] == 0xffff { 3 } else { 4 };
        let mut c = [[0f32; 3]; 4];
        for (i, v) in p.verts[..n].iter().enumerate() {
            c[i] = self.world(*self.verts.get(*v as usize)?);
        }
        // A bubble sort whose next pass stops at the last swap.
        let mut last = 3;
        while last > 0 {
            let count = last;
            last = 0;
            for i in 0..count {
                if c[i + 1][2] < c[i][2] {
                    c.swap(i, i + 1);
                    last = i;
                }
            }
        }
        let mut edge = if c[0][0] <= c[1][0] {
            sub(c[0], c[1])
        } else {
            sub(c[1], c[0])
        };
        normalize(&mut edge);
        let pl = self.plane(p);
        let normal = match &self.transform {
            Some(_) => self.world_normal([pl[0], pl[1], pl[2]]),
            None => [pl[0], pl[1], pl[2]],
        };
        let mut first = cross(edge, normal);
        normalize(&mut first);
        let mut third = cross(first, normal);
        normalize(&mut third);
        Some([first, normal, third])
    }

    /// The polygons with attribute bit 16 (belt conveyor floors).
    pub fn conveyor_polygons(&self) -> usize {
        self.polys.iter().filter(|p| p.attr >> 16 & 1 != 0).count()
    }

    /// FUN_140171480 → FUN_140173e90: the hang's polygon is still switched
    /// on. The first mesh whose polygon range holds it decides (its +0x10
    /// byte); a polygon no mesh holds is off, and 0xffff (none) is on.
    pub fn polygon_live(&self, poly: u16) -> bool {
        if poly == 0xffff {
            return true;
        }
        self.meshes
            .iter()
            .find(|m| m.polys[0] <= poly && poly < m.polys[1])
            .is_some_and(|m| m.visible)
    }

    /// FUN_140184310: a world box's eight corners through W+0xa4, and their
    /// bounds.
    fn local_box(&self, b: [f32; 6]) -> [f32; 6] {
        if self.transform.is_none() {
            return b;
        }
        let mut lo = [f32::MAX; 3];
        let mut hi = [f32::MIN; 3];
        for i in 0..8 {
            let c = [
                b[if i & 1 == 0 { 0 } else { 3 }],
                b[if i & 2 == 0 { 1 } else { 4 }],
                b[if i & 4 == 0 { 2 } else { 5 }],
            ];
            let l = self.local(c);
            for k in 0..3 {
                lo[k] = lo[k].min(l[k]);
                hi[k] = hi[k].max(l[k]);
            }
        }
        [lo[0], lo[1], lo[2], hi[0], hi[1], hi[2]]
    }

    /// FUN_140184e30 (through FUN_140170a60 on the walk collision): among
    /// the attribute-0x400 polygons in `bx` (engine box: min x y z, max x y
    /// z), the edge point (FUN_140185400) that scores lowest on its distance
    /// to `point` plus 10 × |the unit direction from `point` to it − `facing`|.
    /// The search runs in the mesh's space and the answer comes back
    /// through the matrix; as in the exe, the direction is taken from the
    /// world `point` to the mesh-space edge point.
    pub fn ledge(&self, point: V3, bx: [f32; 6], facing: V3) -> Option<Ledge> {
        let q = self.quantize(self.local_box(bx));
        let mut list = ScratchList::take();
        // param_6 = 0xf: no class test (the switch's default).
        self.gather(0, &q, 0xf, Filter::LEDGE, &mut list);
        let p = self.local(point);
        let mut best = None;
        let mut score_best = LEDGE_SCORE_START;
        for &pi in list.iter() {
            let Some((hit, from, to)) = self.edge_point(&self.polys[pi as usize], p) else {
                continue;
            };
            let near = dot(sub(hit, p), sub(hit, p)).sqrt();
            let mut d = sub(hit, point);
            normalize(&mut d);
            let miss = sub(d, facing);
            let score = dot(miss, miss).sqrt() * LEDGE_FACING_WEIGHT + near;
            if score <= score_best {
                score_best = score;
                best = Some((hit, from, to, pi));
            }
        }
        best.map(|(hit, from, to, polygon)| Ledge {
            point: self.world(hit),
            from: self.world(from),
            to: self.world(to),
            polygon,
        })
    }

    /// FUN_140185400: `p` projected on each edge's line (a degenerate edge
    /// keeps its first corner); an edge counts when on some axis the point
    /// does not lie on one side of both corners (each moved by 0.008). One
    /// edge is the answer; of several, the projection nearest `p`.
    fn edge_point(&self, poly: &Poly, p: V3) -> Option<(V3, V3, V3)> {
        let c = self.corners(poly);
        let next: &[usize] = if c.len() == 3 { &NEXT3 } else { &NEXT4 };
        let mut found: Few<(V3, V3, V3), 4> = Few::new();
        for (i, &n) in next.iter().enumerate() {
            let (a, b) = (c[i], c[n]);
            let d = sub(b, a);
            let dd = dot(d, d);
            let on = if dd != 0. {
                add(scale(d, -(dot(sub(a, p), d) / dd)), a)
            } else {
                a
            };
            let (lo, hi) = (add(a, [EDGE_MARGIN; 3]), add(b, [EDGE_MARGIN; 3]));
            if (0..3).any(|k| (on[k] < lo[k]) == (hi[k] < on[k])) {
                found.push((on, a, b));
            }
        }
        match found.len() {
            0 => None,
            1 => Some(found[0]),
            _ => {
                let mut pick = 0;
                let mut best = LEDGE_SCORE_START;
                for (i, f) in found.iter().enumerate() {
                    let d = dist2(p, f.0);
                    if d < best {
                        best = d;
                        pick = i;
                    }
                }
                Some(found[pick])
            }
        }
    }

    /// FUN_1401741c0 with the polygon filter `filter` (FUN_1401745c0's
    /// W+0x5c / W+0x60 / W+0xe4). Body and floor queries clear W+0xe7, so the
    /// nibble-5 class bypass never applies here.
    fn gather(&self, node: usize, bx: &[i16; 6], class: u32, filter: Filter, out: &mut Vec<u16>) {
        let Some(n) = self.nodes.get(node) else {
            return;
        };
        if !overlap16(&n.bbox, bx) {
            return;
        }
        for mi in n.meshes[0]..n.meshes[1] {
            let Some(m) = self.meshes.get(mi as usize) else {
                continue;
            };
            if !m.visible || !overlap16(&m.bbox, bx) {
                continue;
            }
            for pi in m.polys[0]..m.polys[1] {
                let Some(p) = self.polys.get(pi as usize) else {
                    continue;
                };
                let a = p.attr;
                if !filter.keeps(a) {
                    continue;
                }
                let pass = match class {
                    0 | 6 => a & 0x10 != 0,
                    1 => a & 0x20 != 0,
                    2 => a & 0x40 != 0,
                    3 => a & 0x10 != 0 || a & 0x80000 != 0,
                    4 => a & 0x80 != 0,
                    5 => a & 0x100 != 0,
                    _ => true,
                };
                if !pass {
                    continue;
                }
                if p.bbox != 0xffff && !overlap16(&self.bboxes[p.bbox as usize], bx) {
                    continue;
                }
                if out.len() > GATHER_MAX - 1 {
                    return;
                }
                out.push(pi);
            }
        }
        for &child in &n.children {
            if child == -1 {
                return;
            }
            self.gather(child as usize, bx, class, filter, out);
        }
    }

    /// FUN_140184970: a float box to the int16 query box.
    fn quantize(&self, b: [f32; 6]) -> [i16; 6] {
        const OFF: [f32; 4] = [1., 10., 20., 100.];
        const SCALE: [f32; 4] = [1., 0.1, 0.05, 0.01];
        let (off, s) = (OFF[self.quant], SCALE[self.quant]);
        let q = |v: f32| {
            let v = if self.quant != 0 { v * s } else { v };
            v.clamp(-32767., 32767.) as i32 as i16
        };
        [
            q(b[0] - off),
            q(b[1] - off),
            q(b[2] - off),
            q(off + b[3]),
            q(off + b[4]),
            q(off + b[5]),
        ]
    }

    /// FUN_14018b760: the point lies inside the polygon's edges.
    fn inside(&self, p: &Poly, point: V3, normal: V3) -> bool {
        let c = self.corners(p);
        let next: &[usize] = if c.len() == 3 { &NEXT3 } else { &NEXT4 };
        for (i, &n) in next.iter().enumerate() {
            let edge = sub(c[n], c[i]);
            let to = sub(point, c[i]);
            if dot(cross(to, edge), normal) > FACE_TOLERANCE {
                return false;
            }
        }
        true
    }

    /// FUN_140173b30: nearest front-facing hit of a segment.
    pub fn ray(&self, p0: V3, p1: V3, class: u32) -> Option<(V3, u16)> {
        self.ray_filtered(p0, p1, class, Filter::BODY)
    }

    /// FUN_1401712b0's cast on this mesh: the same ray over the polygons
    /// with attribute bit 9 only (FUN_1401745c0(W, 0x200, 0x200, 0, 0)),
    /// class 0xf. The motion evaluator puts a leg chain's target there.
    pub fn foot_ray(&self, p0: V3, p1: V3) -> Option<V3> {
        self.ray_filtered(p0, p1, 0xf, Filter::FOOT).map(|h| h.0)
    }

    /// FUN_140171350: the same ray with the polygon filter cleared
    /// (FUN_1401745c0(W, 0, 0, 0, 0)), so nibble-4 polygons count; the
    /// script's map-line queries (FUN_14040c2b0) pass their mask as `class`.
    pub fn segment(&self, p0: V3, p1: V3, class: u32) -> Option<(V3, u16)> {
        self.ray_filtered(p0, p1, class, Filter::NONE)
    }

    /// The camera's segment query (FUN_140171210): the same ray with the
    /// polygon filter cleared (FUN_1401745c0(W, 0, 0, 0, 0)), so nibble-4
    /// polygons count, and class 0xf. Returns the hit point, the polygon's
    /// stored plane normal and its surface nibble (`attr & 0xf`).
    pub fn camera_ray(&self, p0: V3, p1: V3) -> Option<CameraHit> {
        let (point, poly) = self.ray_filtered(p0, p1, 0xf, Filter::NONE)?;
        let p = self.polys.get(poly as usize)?;
        let plane = self.plane(p);
        Some(CameraHit {
            point,
            normal: self.world_normal([plane[0], plane[1], plane[2]]),
            surface: p.attr & 0xf,
        })
    }

    /// An attack volume's segment against the map (FUN_140171090 with
    /// class 4): polygons with attribute bit 7, the polygon filter cleared
    /// like the camera's (FUN_140163fc0 and the map's own call both reset
    /// it), so nibble-4 polygons count. Returns the hit point, the plane
    /// normal and the surface nibble.
    pub fn attack_ray(&self, p0: V3, p1: V3) -> Option<AttackHit> {
        self.attack_ray_class(p0, p1, 4)
    }

    /// [`World::attack_ray`] for any collision class: FUN_140171090 passes
    /// its caller's class on (4 for an attack volume, the low 16 bits of
    /// the mask for a script's map-line query, FUN_14040c2b0).
    pub fn attack_ray_class(&self, p0: V3, p1: V3, class: u32) -> Option<AttackHit> {
        let (point, poly) = self.ray_filtered(p0, p1, class, Filter::NONE)?;
        let p = self.polys.get(poly as usize)?;
        let plane = self.plane(p);
        Some(AttackHit {
            point,
            normal: self.world_normal([plane[0], plane[1], plane[2]]),
            material: p.attr & 0xf,
            polygon: poly,
        })
    }

    /// The rewrite's sideways wall push for callers that have no solver of
    /// their own (spell and attack centres, summon spots, bodiless objects).
    /// [I] Not an exe routine: spheres of `radius` stacked over the vertical
    /// span from `top` to `bottom` (engine Y, so `top` is the smaller) are
    /// pushed out of the class's wall polygons by FUN_140174640's face and
    /// edge push, as an airborne body (no push limit). Polygons whose normal
    /// has |y| of at least `WALL_MAX_Y` count as floors and are left out,
    /// so the push stays sideways, as the test room's triangle walls do.
    /// Returns the pushed (x, z).
    pub fn push_walls(
        &self,
        xz: [f32; 2],
        radius: f32,
        top: f32,
        bottom: f32,
        class: u32,
    ) -> [f32; 2] {
        if radius.is_nan() || radius <= 0. {
            return xz;
        }
        let (top, bottom) = (top.min(bottom), top.max(bottom));
        let half = radius * QUERY_SCALE;
        let bx = self.quantize([
            xz[0] - half,
            top - half,
            xz[1] - half,
            xz[0] + half,
            bottom + half,
            xz[1] + half,
        ]);
        let mut list = ScratchList::take();
        self.gather(0, &bx, class, Filter::BODY, &mut list);
        list.retain(|&pi| self.plane(&self.polys[pi as usize])[1].abs() < WALL_MAX_Y);
        if list.is_empty() {
            return xz;
        }
        // Sphere centres at most a radius apart, the first and last a radius
        // inside the span (the middle alone when the span is shorter than 2r).
        let span = bottom - top;
        let heights: Vec<f32> = if span <= 2. * radius {
            vec![top + span / 2.]
        } else {
            let n = ((span - 2. * radius) / radius).ceil() as usize;
            (0..=n)
                .map(|i| top + radius + (span - 2. * radius) * i as f32 / n as f32)
                .collect()
        };
        let mut cb = Cb {
            body: Body {
                radius,
                height: 0.,
                offset: 0.,
                mode: 0,
                class,
            },
            q: Query {
                airborne: true,
                ..Default::default()
            },
            result: [xz[0], 0., xz[1]],
            res: 0,
            touch_11: None,
            touch_12: None,
        };
        let mut at = xz;
        // FUN_140175190 retests up to five times.
        for _ in 0..5 {
            let mut moved = false;
            for &y in &heights {
                let mut c = [at[0], y, at[1]];
                let qbox = box_around(c, half);
                if push(self, &list, &mut c, radius, &qbox, &mut cb) > 0 {
                    moved |= c[0] != at[0] || c[2] != at[1];
                    at = [c[0], c[2]];
                }
            }
            if !moved {
                break;
            }
        }
        at
    }

    fn ray_filtered(&self, p0: V3, p1: V3, class: u32, filter: Filter) -> Option<(V3, u16)> {
        // FUN_140173b30: the segment moves into the mesh's space and the hit
        // comes back.
        if self.transform.is_some() {
            let (a, b) = (self.local(p0), self.local(p1));
            return self
                .ray_local(a, b, class, filter)
                .map(|(p, poly)| (self.world(p), poly));
        }
        self.ray_local(p0, p1, class, filter)
    }

    fn ray_local(&self, p0: V3, p1: V3, class: u32, filter: Filter) -> Option<(V3, u16)> {
        let lo = [p0[0].min(p1[0]), p0[1].min(p1[1]), p0[2].min(p1[2])];
        let hi = [p0[0].max(p1[0]), p0[1].max(p1[1]), p0[2].max(p1[2])];
        let bx = self.quantize([lo[0], lo[1], lo[2], hi[0], hi[1], hi[2]]);
        let mut list = ScratchList::take();
        self.gather(0, &bx, class, filter, &mut list);
        let dir = sub(p1, p0);
        let mut best = 1.0e14f32;
        let mut hit = None;
        for &pi in list.iter() {
            let p = &self.polys[pi as usize];
            let pl = self.plane(p);
            let n = [pl[0], pl[1], pl[2]];
            // FUN_14018b4d0.
            let denom = dot(n, dir);
            if denom >= 0. || denom.is_nan() {
                continue;
            }
            let v0 = self.verts[p.verts[0] as usize];
            let t = (dot(n, v0) - dot(n, p0)) / denom;
            if !(0. ..=1.0).contains(&t) {
                continue;
            }
            let point = add(scale(dir, t), p0);
            if !self.inside(p, point, n) {
                continue;
            }
            let d = dist2(point, p0);
            if d < best {
                best = d;
                hit = Some((point, pi));
            }
        }
        hit
    }
}

/// FUN_1401842d0 (int16, inclusive).
fn overlap16(a: &[i16; 6], b: &[i16; 6]) -> bool {
    b[0] <= a[3] && a[0] <= b[3] && b[1] <= a[4] && a[1] <= b[4] && b[2] <= a[5] && a[2] <= b[5]
}

/// FUN_140184280 (float, inclusive).
fn overlapf(a: &[f32; 6], b: &[f32; 6]) -> bool {
    b[0] <= a[3] && a[0] <= b[3] && b[1] <= a[4] && a[1] <= b[4] && b[2] <= a[5] && a[2] <= b[5]
}

fn box_around(c: V3, half: f32) -> [f32; 6] {
    [
        c[0] - half,
        c[1] - half,
        c[2] - half,
        c[0] + half,
        c[1] + half,
        c[2] + half,
    ]
}

/// A body's collision record (`CB`, obj+0x6d0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub radius: f32,
    pub height: f32,
    /// Sphere centre above the feet.
    pub offset: f32,
    /// Body mode (CB+0x70 bits 1–2): 1 when the object-collision entry's
    /// kind is not 0.
    pub mode: u32,
    /// Collision class (CB+0x70 bits 3–6): 0 for the player.
    pub class: u32,
}

/// One tick's query.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Query {
    /// Feet position.
    pub start: V3,
    pub displacement: V3,
    /// CB+0x70 bit0.
    pub airborne: bool,
    /// CB+0x84: 30 while riding another object.
    pub extra_snap: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Solved {
    /// Result feet position.
    pub position: V3,
    /// CB+0x68.
    pub floor_y: f32,
    /// CB+0x60.
    pub floor_polygon: Option<u16>,
    /// CB+0x74 bit0: no floor (walk-off when grounded, no landing in air).
    pub no_floor: bool,
    /// CB+0x74 bit1: the floor ray missed.
    pub ray_missed: bool,
    /// CB+0x74 bit2: the sphere touched something.
    pub touched: bool,
    /// Contacts with attribute bit 11 / 12 polygons (CB+0x40 / +0x50).
    pub touch_11: Option<(u16, V3)>,
    pub touch_12: Option<(u16, V3)>,
    /// CB+0x78: the collider (index into the solve's list) whose floor the
    /// feet came to, or whose floor ray hit last without a floor (only
    /// `solve_with`).
    pub collider: Option<usize>,
    /// The floor polygon belongs to `collider`'s mesh.
    pub floor_from_collider: bool,
}

/// An object's collision mesh for one solve (FUN_1401639b0's records in the
/// list at `DAT_140abccc0`).
#[derive(Clone, Copy)]
pub struct Collider<'a> {
    /// +0x00: the owner's collider id (`DAT_142ae9de0` when its meshes were
    /// made); a body never meets its own (CB+0x80).
    pub id: u32,
    pub world: &'a World,
    /// +0x10 bit 0 clear: it pushes bodies (FUN_1401638f0). Every live mesh
    /// can be stood on (FUN_140163750); objentry +0x12 bit 6 sets this.
    pub solid: bool,
}

/// Floor information (FUN_140170c10, obj+0x758) for the next tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FloorInfo {
    /// Plane normal of the floor, (0, −1, 0) without one.
    pub normal: V3,
    /// Poly byte 0 (`G+0x28`).
    pub ground: u8,
    /// Attribute bit 16 (obj+0x78c): a belt conveyor's floor, which moves a
    /// body standing on it ([`World::conveyor_frame`]).
    pub conveyor: bool,
}

struct Cb {
    body: Body,
    q: Query,
    result: V3,
    res: u32,
    touch_11: Option<(u16, V3)>,
    touch_12: Option<(u16, V3)>,
}

/// FUN_14016fec0 for the static map (no dynamic colliders).
pub fn solve(w: &World, body: &Body, q: &Query) -> Solved {
    let mut cb = Cb {
        body: *body,
        q: *q,
        result: q.start,
        res: 0,
        touch_11: None,
        touch_12: None,
    };
    sweep(w, &mut cb);
    let mut out = Solved {
        floor_y: NO_FLOOR,
        ..Default::default()
    };
    let floor = floor_probe(w, &mut cb, &mut out);
    out.floor_polygon = floor;
    out.position = cb.result;
    out.no_floor = cb.res & 1 != 0;
    out.ray_missed = cb.res & 2 != 0;
    out.touched = cb.res & 4 != 0;
    out.touch_11 = cb.touch_11;
    out.touch_12 = cb.touch_12;
    out
}

/// FUN_14016fec0 with the objects' meshes: the colliders' sweep
/// (FUN_1401638f0), each push restarting the displacement from the result;
/// the map's sweep; then the colliders' floor probe (FUN_140163750), where
/// the highest floor wins and the map is swept again from it, else the map's
/// floor probe. `own` is the body's own collider id (CB+0x80). Callers pass
/// only meshes that are switched on (+0x10 bit 1 clear).
pub fn solve_with(
    map: &World,
    colliders: &[Collider<'_>],
    own: Option<u32>,
    body: &Body,
    q: &Query,
) -> Solved {
    let mut cb = Cb {
        body: *body,
        q: *q,
        result: q.start,
        res: 0,
        touch_11: None,
        touch_12: None,
    };
    let live = |c: &Collider<'_>| Some(c.id) != own && !c.world.degenerate();
    let mut touched = false;
    for c in colliders.iter().filter(|c| c.solid && live(c)) {
        if sweep(c.world, &mut cb) {
            touched = true;
            cb.q.displacement = sub(cb.result, cb.q.start);
        }
    }
    touched |= sweep(map, &mut cb);
    let mut out = Solved {
        floor_y: NO_FLOOR,
        ..Default::default()
    };
    // FUN_140163750: the highest floor among the colliders. The feet's
    // height goes back after every probe; the best probe's state is kept.
    let y0 = cb.result[1];
    let mut best: Option<(f32, V3, u32, f32, Option<u16>, usize)> = None;
    let mut low_floor = NO_FLOOR;
    for (i, c) in colliders.iter().enumerate().filter(|(_, c)| live(c)) {
        let mut probe = Solved {
            floor_y: NO_FLOOR,
            ..Default::default()
        };
        let res = cb.res;
        let hit = floor_probe(c.world, &mut cb, &mut probe);
        if hit.is_some() {
            out.collider = Some(i);
            if cb.res & 1 == 0 {
                if best.is_none_or(|b| cb.result[1] < b.0) {
                    best = Some((cb.result[1], cb.result, cb.res, probe.floor_y, hit, i));
                }
            } else if probe.floor_y < low_floor {
                low_floor = probe.floor_y;
            }
        }
        cb.result[1] = y0;
        cb.res = res;
    }
    let floor = match best {
        Some((_, result, res, floor_y, poly, i)) => {
            cb.result = result;
            cb.res = res;
            out.floor_y = floor_y;
            out.collider = Some(i);
            out.floor_from_collider = true;
            cb.q.displacement = sub(cb.result, cb.q.start);
            touched |= sweep(map, &mut cb);
            poly
        }
        None => {
            let floor = floor_probe(map, &mut cb, &mut out);
            if floor.is_some() {
                out.collider = None;
            }
            floor
        }
    };
    if low_floor != NO_FLOOR {
        cb.res &= !2;
        out.floor_y = low_floor;
    }
    out.floor_polygon = floor;
    out.position = cb.result;
    out.no_floor = cb.res & 1 != 0;
    out.ray_missed = cb.res & 2 != 0;
    out.touched = touched || cb.res & 4 != 0;
    out.touch_11 = cb.touch_11;
    out.touch_12 = cb.touch_12;
    out
}

/// FUN_140170c10 for a solve with colliders: the floor polygon's world is
/// the collider's when the floor came from one.
pub fn floor_info_with(map: &World, colliders: &[Collider<'_>], s: &Solved) -> FloorInfo {
    match s.collider.filter(|_| s.floor_from_collider) {
        Some(i) => floor_info(colliders[i].world, s),
        None => floor_info(map, s),
    }
}

/// FUN_140170c10 for the map world.
pub fn floor_info(w: &World, s: &Solved) -> FloorInfo {
    match s.floor_polygon {
        None => FloorInfo {
            normal: [0., -1., 0.],
            ground: 0,
            conveyor: false,
        },
        Some(pi) => {
            let p = &w.polys[pi as usize];
            let pl = w.plane(p);
            FloorInfo {
                normal: w.world_normal([pl[0], pl[1], pl[2]]),
                ground: p.ground,
                conveyor: p.attr >> 16 & 1 != 0,
            }
        }
    }
}

/// FUN_1401752e0.
fn sweep(w: &World, cb: &mut Cb) -> bool {
    let class = cb.body.class;
    if class == 6 {
        cb.res = cb.res & !2 | 4;
    }
    let r = cb.body.radius;
    let c0w = [cb.q.start[0], cb.q.start[1] - cb.body.offset, cb.q.start[2]];
    // A collider's sweep runs in its own space (W+0xa4) and its result comes
    // back through its matrix (W+0x64).
    let c0 = w.local(c0w);
    let c1 = w.local(add(c0w, cb.q.displacement));
    let d = sub(c1, c0);
    let n = ((dot(d, d).sqrt() / r) as i32 + 1) as u32;
    let step = if n == 1 { d } else { scale(d, 1.0 / n as f32) };
    let half = r * QUERY_SCALE;
    let around = box_around(c1, half);
    let bx = w.quantize([
        c0[0].min(around[0]),
        c0[1].min(around[1]),
        c0[2].min(around[2]),
        c0[0].max(around[3]),
        c0[1].max(around[4]),
        c0[2].max(around[5]),
    ]);
    let mut list = ScratchList::take();
    w.gather(0, &bx, class, Filter::BODY, &mut list);
    let ret = if list.is_empty() {
        cb.result = w.world(c1);
        false
    } else {
        let mut p = c0;
        for _ in 0..n {
            let prev = p;
            p = add(p, step);
            let mut it = 1;
            let qbox = box_around(p, half);
            let k = push(w, &list, &mut p, r, &qbox, cb);
            if k == -1 {
                cb.result = prev;
                cb.res |= 4;
            } else if k == 0 {
                cb.result = p;
            } else {
                cb.result = p;
                retest(w, &list, cb, &mut p, half, &mut it, prev);
                cb.res |= 4;
            }
            p = cb.result;
        }
        cb.result = w.world(cb.result);
        if class != 6 && cb.result != c0w && w.ray(c0w, cb.result, class).is_some() {
            cb.result = cb.q.start;
            return false;
        }
        cb.res >> 2 & 1 != 0
    };
    cb.result[1] += cb.body.offset;
    ret
}

/// FUN_140175190.
fn retest(w: &World, list: &[u16], cb: &mut Cb, p: &mut V3, half: f32, it: &mut u32, prev: V3) {
    *it += 1;
    let qbox = box_around(*p, half);
    let k = push(w, list, p, cb.body.radius, &qbox, cb);
    if k == -1 {
        cb.result = prev;
    } else if k == 0 {
        cb.result = *p;
        return;
    } else {
        // `push` leaves the pushed centre in *p; FUN_140174640 writes it to
        // CB.result (param_6 = CB+0x30).
        cb.result = *p;
        if *it > 5 {
            return;
        }
        *p = cb.result;
        retest(w, list, cb, p, half, it, prev);
    }
    cb.res |= 4;
}

fn record_touch(cb: &mut Cb, attr: u32, poly: u16, at: V3) {
    if cb.body.class == 0 {
        if attr >> 11 & 1 != 0 {
            cb.touch_11 = Some((poly, at));
        }
        if attr >> 12 & 1 != 0 {
            cb.touch_12 = Some((poly, at));
        }
    }
}

/// FUN_140174640: pushes the sphere at `c` out of the listed polygons.
/// Returns the push count, or −1 when a grounded body needed more than 9.
fn push(w: &World, list: &[u16], c: &mut V3, r: f32, qbox: &[f32; 6], cb: &mut Cb) -> i32 {
    let mode = cb.body.mode;
    let air = cb.q.airborne;
    let mut count = 0u32;
    let mut edges = Vec::new();
    for &pi in list {
        let p = &w.polys[pi as usize];
        if p.attr >> 20 & 1 != 0 {
            continue;
        }
        let nib = p.attr & 0xf;
        let pl = w.plane(p);
        let n = [pl[0], pl[1], pl[2]];
        if mode != 1 {
            if mode == 2 && nib == 1 {
                continue;
            }
        } else if nib != 1 {
            // Knee sphere (static map, mode 1).
            let o = if !air {
                cb.body.radius
            } else {
                cb.body.offset - cb.body.height * KNEE_AIR
            };
            let knee = [c[0], c[1] + o, c[2]];
            let d = dot(knee, n) + pl[3];
            if d <= r && 0.0 <= d && overlapf(&poly_box(w, p), qbox) {
                let contact = sub(knee, scale(n, d));
                if w.inside(p, contact, n) {
                    record_touch(cb, p.attr, pi, contact);
                    let pushed = add(contact, scale(n, CLEARANCE + r));
                    *c = [pushed[0], pushed[1] - o, pushed[2]];
                }
            }
        }
        let d = dot(*c, n) + pl[3];
        if !(d <= r && 0.0 <= d) || !overlapf(&poly_box(w, p), qbox) {
            continue;
        }
        let contact = sub(*c, scale(n, d));
        if !w.inside(p, contact, n) {
            edges.push(pi);
            continue;
        }
        record_touch(cb, p.attr, pi, contact);
        *c = add(contact, scale(n, CLEARANCE + r));
        count += 1;
        if !air && count > PUSH_LIMIT {
            return -1;
        }
    }
    for &pi in &edges {
        let p = &w.polys[pi as usize];
        if p.attr >> 20 & 1 != 0 {
            continue;
        }
        let nib = p.attr & 0xf;
        if mode != 1 {
            if mode == 2 && nib == 1 {
                continue;
            }
        } else if nib != 1 && air {
            let o = cb.body.offset - cb.body.height * KNEE_EDGE;
            let knee = [c[0], c[1] + o, c[2]];
            if let Some(q) = closest(w, p, knee, r) {
                record_touch(cb, p.attr, pi, q);
                let mut away = sub(knee, q);
                normalize(&mut away);
                let pushed = add(q, scale(away, r + CLEARANCE));
                *c = [pushed[0], pushed[1] - o, pushed[2]];
            }
        }
        if let Some(q) = closest(w, p, *c, r) {
            record_touch(cb, p.attr, pi, q);
            let mut away = sub(*c, q);
            normalize(&mut away);
            *c = add(q, scale(away, CLEARANCE + r));
            count += 1;
            if !air && count > PUSH_LIMIT {
                return -1;
            }
        }
    }
    count as i32
}

/// FUN_1401838e0: a polygon's AABB.
fn poly_box(w: &World, p: &Poly) -> [f32; 6] {
    let c = w.corners(p);
    let mut b = [f32::MAX, f32::MAX, f32::MAX, f32::MIN, f32::MIN, f32::MIN];
    for v in c.iter() {
        for i in 0..3 {
            b[i] = b[i].min(v[i]);
            b[i + 3] = b[i + 3].max(v[i]);
        }
    }
    b
}

/// FUN_140178cb0: the closest edge point within `r`, else the nearest
/// vertex within `r`.
fn closest(w: &World, p: &Poly, c: V3, r: f32) -> Option<V3> {
    let v = w.corners(p);
    let next: &[usize] = if v.len() == 3 { &NEXT3 } else { &NEXT4 };
    let r2 = r * r;
    let mut found: Few<V3, 4> = Few::new();
    for (i, &n) in next.iter().enumerate() {
        let (a, b) = (v[i], v[n]);
        let d = sub(b, a);
        let len2 = dot(d, d);
        let q = if len2 != 0. {
            add(scale(d, -(dot(sub(a, c), d) / len2)), a)
        } else {
            a
        };
        if dist2(c, q) <= r2 {
            let hi = add(a, [CLEARANCE; 3]);
            let lo = add(b, [CLEARANCE; 3]);
            if (q[0] < hi[0]) == (lo[0] < q[0])
                || (q[1] < hi[1]) == (lo[1] < q[1])
                || (q[2] < hi[2]) == (lo[2] < q[2])
            {
                found.push(q);
            }
        }
    }
    match found.len() {
        0 => {
            let mut best = r2;
            let mut pick = None;
            for &vv in &v {
                let d = dist2(c, vv);
                if d <= best {
                    best = d;
                    pick = Some(vv);
                }
            }
            pick
        }
        1 => Some(found[0]),
        _ => {
            let mut best = 1.0e14f32;
            let mut pick = 0;
            for (i, &q) in found.iter().enumerate() {
                let d = dist2(c, q);
                if d < best {
                    best = d;
                    pick = i;
                }
            }
            Some(found[pick])
        }
    }
}

/// FUN_140172840 / FUN_140172640. Returns the floor polygon (CB+0x60).
fn floor_probe(w: &World, cb: &mut Cb, out: &mut Solved) -> Option<u16> {
    let mut dy = cb.q.displacement[1].abs();
    if cb.body.class == 0 {
        dy = if 0.0 <= dy { dy.min(RAY_RISE_MAX) } else { 0. };
    }
    let r = cb.result;
    let p0 = [r[0], r[1] - cb.body.offset - dy, r[2]];
    let p1 = [r[0], r[1] + cb.body.offset * RAY_DEPTH, r[2]];
    match w.ray(p0, p1, cb.body.class) {
        None => {
            out.floor_y = NO_FLOOR;
            cb.res |= 2;
            cb.res |= 1;
            None
        }
        Some((pt, pi)) => {
            out.floor_y = pt[1];
            cb.res &= !2;
            let p = &w.polys[pi as usize];
            if !cb.q.airborne {
                let mut y = cb.q.start[1];
                if 0.0 < cb.q.displacement[1] {
                    y += cb.q.displacement[1];
                }
                if cb.body.offset - cb.body.height + y + cb.q.extra_snap - 1.0 < pt[1] {
                    cb.res |= 1;
                    return Some(pi);
                }
                cb.res &= !1;
            } else {
                // FUN_14018b3b0: the side of the floor plane the feet are on,
                // in the mesh's space (FUN_140172640 turns the feet into it).
                let pl = w.plane(p);
                let v0 = w.verts[p.verts[0] as usize];
                let s = dot(sub(v0, w.local(cb.result)), [pl[0], pl[1], pl[2]]);
                let side = if s < -0.001 {
                    1
                } else if 0.001 < s {
                    0
                } else {
                    2
                };
                if side != 0 {
                    cb.res |= 1;
                    return Some(pi);
                }
                if p.attr & 0xf == 2 {
                    cb.res |= 1;
                } else {
                    cb.res &= !1;
                }
            }
            cb.result = pt;
            Some(pi)
        }
    }
}

/// FUN_1403b9090's ground projection: the displacement turned into the
/// floor plane, keeping its length. `down` is obj+0x768 (−normal).
pub fn project_on_floor(v: V3, down: V3) -> V3 {
    let mut v = v;
    let length = normalize(&mut v);
    let mut a = cross(down, v);
    normalize(&mut a);
    let mut b = cross(a, down);
    normalize(&mut b);
    scale(b, length)
}

/// A list of at most `N` items kept on the stack (a polygon's corners, the
/// edges a query picks out of one polygon): what a `Vec` held there, without
/// a heap allocation per polygon tested.
#[derive(Clone, Copy)]
struct Few<T: Copy + Default, const N: usize> {
    items: [T; N],
    len: usize,
}

impl<T: Copy + Default, const N: usize> Few<T, N> {
    fn new() -> Self {
        Few {
            items: [T::default(); N],
            len: 0,
        }
    }

    fn push(&mut self, item: T) {
        self.items[self.len] = item;
        self.len += 1;
    }
}

impl<T: Copy + Default, const N: usize> std::ops::Deref for Few<T, N> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        &self.items[..self.len]
    }
}

impl<'a, T: Copy + Default, const N: usize> IntoIterator for &'a Few<T, N> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// A polygon list for one query, taken from a per-thread pool and given back
/// when the query ends, so the per-tick queries (bodies, rays, ledges,
/// sweeps) reuse their buffers instead of allocating one each.
struct ScratchList(Vec<u16>);

thread_local! {
    static SCRATCH: std::cell::RefCell<Vec<Vec<u16>>> = const { std::cell::RefCell::new(Vec::new()) };
}

impl ScratchList {
    fn take() -> Self {
        let mut list = SCRATCH.with(|p| p.borrow_mut().pop()).unwrap_or_default();
        list.clear();
        ScratchList(list)
    }
}

impl Drop for ScratchList {
    fn drop(&mut self) {
        let list = std::mem::take(&mut self.0);
        SCRATCH.with(|p| p.borrow_mut().push(list));
    }
}

impl std::ops::Deref for ScratchList {
    type Target = Vec<u16>;
    fn deref(&self) -> &Vec<u16> {
        &self.0
    }
}

impl std::ops::DerefMut for ScratchList {
    fn deref_mut(&mut self) -> &mut Vec<u16> {
        &mut self.0
    }
}
