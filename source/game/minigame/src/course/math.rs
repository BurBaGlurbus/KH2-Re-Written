//! Row-vector 4x4 matrix and quaternion helpers matching the exe's math
//! routines. `Mat4[r]` is row r; a point p maps to
//! p.x*row0 + p.y*row1 + p.z*row2 + w*row3.

pub type Vec3 = [f32; 3];
pub type Vec4 = [f32; 4];
pub type Mat4 = [[f32; 4]; 4];
pub type Quat = [f32; 4]; // x, y, z, w

pub const IDENTITY: Mat4 = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

// FUN_14013f900: out = v.x*m[0] + v.y*m[1] + v.z*m[2] + v.w*m[3].
pub fn transform4(m: &Mat4, v: Vec4) -> Vec4 {
    let mut o = [0.0; 4];
    for (c, oc) in o.iter_mut().enumerate() {
        *oc = v[0] * m[0][c] + v[1] * m[1][c] + v[2] * m[2][c] + v[3] * m[3][c];
    }
    o
}

pub fn transform_point(m: &Mat4, p: Vec3) -> Vec3 {
    let o = transform4(m, [p[0], p[1], p[2], 1.0]);
    [o[0], o[1], o[2]]
}

pub fn transform_dir(m: &Mat4, d: Vec3) -> Vec3 {
    let o = transform4(m, [d[0], d[1], d[2], 0.0]);
    [o[0], o[1], o[2]]
}

// FUN_14013f850(a, out, b): every row of b is transformed by a, so the
// result applies b first, then a ("b then a").
pub fn then(b: &Mat4, a: &Mat4) -> Mat4 {
    let mut o = [[0.0; 4]; 4];
    for r in 0..4 {
        o[r] = transform4(a, b[r]);
    }
    o
}

// FUN_1401ab220: adds v to the translation row.
pub fn add_translation(m: &mut Mat4, v: Vec3) {
    m[3][0] += v[0];
    m[3][1] += v[1];
    m[3][2] += v[2];
}

pub fn rot_x(a: f32) -> Mat4 {
    let (s, c) = a.sin_cos();
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, c, s, 0.0],
        [0.0, -s, c, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

pub fn rot_y(a: f32) -> Mat4 {
    let (s, c) = a.sin_cos();
    [
        [c, 0.0, -s, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [s, 0.0, c, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

pub fn rot_z(a: f32) -> Mat4 {
    let (s, c) = a.sin_cos();
    [
        [c, s, 0.0, 0.0],
        [-s, c, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

// FUN_1401aae60: m = m then X, then Y, then Z; a zero angle is skipped.
// The per-axis sign convention of FUN_1401411b0/141270/141320 is the
// usual one [I]; the order X, Y, Z is [O].
pub fn rotate_euler(m: &Mat4, r: Vec3) -> Mat4 {
    let mut o = *m;
    if r[0] != 0.0 {
        o = then(&o, &rot_x(r[0]));
    }
    if r[1] != 0.0 {
        o = then(&o, &rot_y(r[1]));
    }
    if r[2] != 0.0 {
        o = then(&o, &rot_z(r[2]));
    }
    o
}

// FUN_14013f3a0 (affine inverse; the exe inverts the full 4x4, which is
// the same for the rigid matrices used here).
#[allow(clippy::needless_range_loop)]
pub fn inverse_rigid(m: &Mat4) -> Mat4 {
    let mut o = IDENTITY;
    for r in 0..3 {
        for c in 0..3 {
            o[r][c] = m[c][r];
        }
    }
    let t = [m[3][0], m[3][1], m[3][2]];
    for c in 0..3 {
        o[3][c] = -(t[0] * o[0][c] + t[1] * o[1][c] + t[2] * o[2][c]);
    }
    o
}

pub fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

// FUN_140142120: a x b.
pub fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

// FUN_140142080: normalises in place when the length is not zero and
// returns the length it had.
pub fn normalize(v: &mut Vec3) -> f32 {
    let l = dot(*v, *v).sqrt();
    if l != 0.0 {
        let k = 1.0 / l;
        v[0] *= k;
        v[1] *= k;
        v[2] *= k;
    }
    l
}

pub fn lerp3(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

// FUN_1402e2f50 (rotation matrix to quaternion), standard method [I].
pub fn quat_from_mat(m: &Mat4) -> Quat {
    let tr = m[0][0] + m[1][1] + m[2][2];
    if tr > 0.0 {
        let s = (tr + 1.0).sqrt() * 2.0;
        [
            (m[1][2] - m[2][1]) / s,
            (m[2][0] - m[0][2]) / s,
            (m[0][1] - m[1][0]) / s,
            0.25 * s,
        ]
    } else if m[0][0] > m[1][1] && m[0][0] > m[2][2] {
        let s = (1.0 + m[0][0] - m[1][1] - m[2][2]).sqrt() * 2.0;
        [
            0.25 * s,
            (m[0][1] + m[1][0]) / s,
            (m[2][0] + m[0][2]) / s,
            (m[1][2] - m[2][1]) / s,
        ]
    } else if m[1][1] > m[2][2] {
        let s = (1.0 + m[1][1] - m[0][0] - m[2][2]).sqrt() * 2.0;
        [
            (m[0][1] + m[1][0]) / s,
            0.25 * s,
            (m[1][2] + m[2][1]) / s,
            (m[2][0] - m[0][2]) / s,
        ]
    } else {
        let s = (1.0 + m[2][2] - m[0][0] - m[1][1]).sqrt() * 2.0;
        [
            (m[2][0] + m[0][2]) / s,
            (m[1][2] + m[2][1]) / s,
            0.25 * s,
            (m[0][1] - m[1][0]) / s,
        ]
    }
}

// FUN_1402e33d0 (quaternion to rotation matrix) [I].
pub fn mat_from_quat(q: Quat) -> Mat4 {
    let [x, y, z, w] = q;
    [
        [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y + w * z),
            2.0 * (x * z - w * y),
            0.0,
        ],
        [
            2.0 * (x * y - w * z),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z + w * x),
            0.0,
        ],
        [
            2.0 * (x * z + w * y),
            2.0 * (y * z - w * x),
            1.0 - 2.0 * (x * x + y * y),
            0.0,
        ],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// |sin(theta)| below this takes the linear branch in FUN_1402e3550.
/// DAT_1405b2530 = 1e-5 [O].
pub const SLERP_LINEAR_BELOW: f32 = 1.0e-5;

// FUN_1402e3550: slerp along the shorter arc (b negated when the dot is
// negative); linear blend, not renormalised, when sin(theta) is tiny.
pub fn slerp(a: Quat, b: Quat, t: f32) -> Quat {
    let mut b = b;
    if a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3] < 0.0 {
        b = [-b[0], -b[1], -b[2], -b[3]];
    }
    let d = (a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]).min(1.0);
    let theta = if d < -1.0 {
        std::f32::consts::PI
    } else {
        d.acos()
    };
    let s = theta.sin();
    let mut o = [0.0; 4];
    if s.abs() >= SLERP_LINEAR_BELOW {
        let ka = ((1.0 - t) * theta).sin() / s;
        let kb = (theta * t).sin() / s;
        for i in 0..4 {
            o[i] = a[i] * ka + b[i] * kb;
        }
    } else {
        for i in 0..4 {
            o[i] = a[i] * (1.0 - t) + b[i] * t;
        }
    }
    o
}

// FUN_14013f3a0: the 4x4 inverse. A general cofactor inverse; the rides'
// matrices are rigid, so it agrees with `inverse_rigid` there.
pub fn inverse(m: &Mat4) -> Mat4 {
    let mut cof = [[0.0f32; 4]; 4];
    for (r, row) in cof.iter_mut().enumerate() {
        for (c, out) in row.iter_mut().enumerate() {
            let mut sub = [0.0f32; 9];
            let mut k = 0;
            for (rr, mrow) in m.iter().enumerate() {
                if rr == r {
                    continue;
                }
                for (cc, &v) in mrow.iter().enumerate() {
                    if cc == c {
                        continue;
                    }
                    sub[k] = v;
                    k += 1;
                }
            }
            let d = sub[0] * (sub[4] * sub[8] - sub[5] * sub[7])
                - sub[1] * (sub[3] * sub[8] - sub[5] * sub[6])
                + sub[2] * (sub[3] * sub[7] - sub[4] * sub[6]);
            *out = if (r + c) % 2 == 0 { d } else { -d };
        }
    }
    let det: f32 = (0..4).map(|c| m[0][c] * cof[0][c]).sum();
    if det == 0.0 {
        return IDENTITY;
    }
    let mut o = [[0.0f32; 4]; 4];
    for (r, row) in o.iter_mut().enumerate() {
        for (c, out) in row.iter_mut().enumerate() {
            *out = cof[c][r] / det;
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn inverse_undoes_rigid() {
        let mut m = rotate_euler(&IDENTITY, [0.3, -1.2, 0.5]);
        add_translation(&mut m, [10.0, -20.0, 5.0]);
        let p = [1.0, 2.0, 3.0];
        let q = transform_point(&inverse_rigid(&m), transform_point(&m, p));
        assert!(close(q[0], 1.0) && close(q[1], 2.0) && close(q[2], 3.0));
    }

    #[test]
    fn quat_round_trip() {
        let m = rotate_euler(&IDENTITY, [0.2, 0.7, -0.4]);
        let back = mat_from_quat(quat_from_mat(&m));
        for r in 0..3 {
            for c in 0..3 {
                assert!(close(m[r][c], back[r][c]));
            }
        }
    }

    #[test]
    fn slerp_ends() {
        let a = quat_from_mat(&rot_y(0.0));
        let b = quat_from_mat(&rot_y(1.0));
        let h = slerp(a, b, 0.5);
        let e = quat_from_mat(&rot_y(0.5));
        for i in 0..4 {
            assert!(close(h[i], e[i]));
        }
    }
}
