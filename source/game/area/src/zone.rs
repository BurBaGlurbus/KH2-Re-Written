//! Spawn-point zones (YS::ZONE_BOX / ZONE_CYLINDER / ZONE_INFINITY), built
//! from event-activator records by FUN_140421010 / FUN_140420de0 and tested
//! by vtbl slot 1 (0x140421180 / 0x140421250 / 0x140421320).
use data::ard::Activator;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Box,
    Cylinder,
    Infinity,
}

/// A zone in engine coordinates (Y down).
#[derive(Clone, Debug, PartialEq)]
pub struct Zone {
    pub shape: Shape,
    pub option: u16,
    pub center: [f32; 3],
    pub half: [f32; 3],
    /// Rotation Y; X and Z are ignored by the ctor.
    pub rot_y: f32,
    /// World → local rows (row-vector convention), as the ctor's inverted
    /// RotY(−rotY)·T matrix.
    local: [[f32; 3]; 4],
    pub activator: usize,
}

impl Zone {
    /// FUN_140421010: shapes other than 0..2 make no zone.
    pub fn new(a: &Activator, activator: usize) -> Option<Self> {
        let shape = match a.shape {
            0 => Shape::Box,
            1 => Shape::Cylinder,
            2 => Shape::Infinity,
            _ => return None,
        };
        // M = RotY(−r) with row 3 = centre; FUN_140141270 rows
        // (c, 0, −s), (0, 1, 0), (s, 0, c) for angle −r. The inverse
        // (FUN_14013f3a0) transposes the rotation and sets t' = −t·Rᵀ.
        let r = -a.rotation[1];
        let (s, c) = r.sin_cos();
        let rot = [[c, 0., -s], [0., 1., 0.], [s, 0., c]];
        // (t·Rᵀ)_j = row j of R · t.
        let t = |j: usize| rot[j].iter().zip(a.center).map(|(r, p)| r * p).sum::<f32>();
        // Transposed rotation rows: row i of Rᵀ = column i of R.
        let rt = [
            [rot[0][0], rot[1][0], rot[2][0]],
            [rot[0][1], rot[1][1], rot[2][1]],
            [rot[0][2], rot[1][2], rot[2][2]],
        ];
        let translation = [-t(0), -t(1), -t(2)];
        Some(Self {
            shape,
            option: a.option,
            center: a.center,
            half: a.extent,
            rot_y: a.rotation[1],
            local: [rt[0], rt[1], rt[2], translation],
            activator,
        })
    }

    /// The point in zone-local space (`v·M` with w = 1).
    pub fn to_local(&self, p: [f32; 3]) -> [f32; 3] {
        let m = &self.local;
        std::array::from_fn(|j| p[0] * m[0][j] + p[1] * m[1][j] + p[2] * m[2][j] + m[3][j])
    }

    /// vtbl slot 1. Comparisons are inclusive and fail on NaN.
    pub fn contains(&self, p: [f32; 3]) -> bool {
        let [lx, ly, lz] = self.to_local(p);
        let [hx, hy, hz] = self.half;
        match self.shape {
            Shape::Box => -hx <= lx && lx <= hx && -hy <= ly && ly <= hy && -hz <= lz && lz <= hz,
            Shape::Cylinder => {
                let (z, x) = (lz / hz, lx / hx);
                -hy <= ly && ly <= hy && z * z + x * x <= 1.0
            }
            Shape::Infinity => true,
        }
    }
}
