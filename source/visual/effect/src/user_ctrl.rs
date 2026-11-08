//! pppRyjMegaBirthUserCtrl (239) and pppRyjMegaBirthUserCtrl3 (242): sprites
//! at points an object hands the effect, not particles of its own. The
//! object gives an element's instance a list (FUN_1402bebe0 sets flag
//! 0x40000, FUN_1402bebd0 flag 0x80000, both with the list at +0x48 and its
//! length at +0x50), and the instance's draw makes it the current one
//! (FUN_1402bebf0 → DAT_140b60268 / +0x264 for the first kind,
//! DAT_140b60270 / +0x278 for the second). The final Xemnas's crowd of
//! lasers is the one user in the installed data (FUN_14053a3f0).
//!
//! Translated from the draws FUN_1404db590 (239) and FUN_1404db660 →
//! FUN_1404e2fe0 (242) and the creates FUN_1404db5c0 / FUN_1404db6c0. The
//! table records have no update.
//!
//! An entry's last four bytes are its look: the alpha (0 hides it), the
//! flip-book frame, a turn about the view axis (byte · 0x100 of 0x10000)
//! and the size in tenths. When they read as the float 1.0 (an entry the
//! object never set) the entry is drawn plain: size 1, frame 0, the key's
//! alpha. A drawn entry with a look steps its frame each draw; past the
//! shape's last frame it starts again, and a shape that does not loop
//! clears the alpha.
//!
//! Uncertain:
//! - The plain entries' matrix `DAT_142b0ef60` is taken as no rotation, as
//!   the ModelFilter draw reads it.
//! - The draw-state bits from key bytes +0x10 / +0x11 (242: +0x1c / +0x1d)
//!   and the alpha 0xff flag (0x100) are not modelled; the create's
//!   instance byte +0xc3 neither.
//! - The frame steps unless the instance skips this half tick; the exe's
//!   other pause tests (`DAT_142b0efc0`, instance +0xc1) are taken as clear,
//!   as in mega_birth.
use crate::math::{self, IDENTITY, Mat};
use crate::programs::{byte, emit_sprites, float, word};
use crate::{Ctx, Part};
use data::object_effect::{Program, i16_at};

/// pppRyjMegaBirthUserCtrl: sprites at the point list.
pub(crate) const POINTS: u32 = 239;
/// pppRyjMegaBirthUserCtrl3: sprites along the segment list.
pub(crate) const SEGMENTS: u32 = 242;

/// DAT_1406239f8: a look's size byte is in tenths.
const SIZE_UNIT: f32 = 0.1;
/// The look bytes of an entry the object never set: the float 1.0
/// (DAT_140623a80, which the draws compare with).
pub const PLAIN: [u8; 4] = 1f32.to_le_bytes();

/// A 0x10-byte entry of the point list: a position (in the effect's world)
/// and the look at +0xc.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UserPoint {
    pub at: [f32; 3],
    pub look: [u8; 4],
}

/// A 0x40-byte entry of the segment list (a matrix): its direction (+0x20),
/// position (+0x30) and the look at +0x3c.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UserSegment {
    pub direction: [f32; 3],
    pub at: [f32; 3],
    pub look: [u8; 4],
}

/// The lists an object gives an instance (flags 0x40000 and 0x80000). The
/// draws write the frame and alpha bytes back, as the exe writes into the
/// object's own memory.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UserLists {
    pub points: Vec<UserPoint>,
    pub segments: Vec<UserSegment>,
}

pub(crate) fn handles(kind: u32) -> bool {
    matches!(kind, POINTS | SEGMENTS)
}

/// FUN_1404db5c0 / FUN_1404db6c0: the instance draws on layer 3.
pub(crate) fn create(ctx: &mut Ctx) {
    ctx.flags[0] = 3;
}

pub(crate) fn draw(p: &Program, cursor: usize, _part: &mut Part, ctx: &mut Ctx) {
    match p.kind {
        POINTS => draw_points(cursor, ctx),
        SEGMENTS => draw_segments(cursor, ctx),
        _ => {}
    }
}

/// The shape a key names (+4, 0xffff none) and its flip-book.
fn shape(ctx: &Ctx, cursor: usize) -> Option<usize> {
    let id = word(ctx, cursor + 4);
    if id == 0xffff {
        return None;
    }
    ctx.dpd.shapes.get(&(id as i16)).map(|s| s.anim)
}

fn plain(look: [u8; 4]) -> bool {
    f32::from_le_bytes(look) == 1.
}

/// The look after a draw: the frame steps; past the last frame it starts
/// again and a shape that does not loop (its frame's loop byte has bit 7
/// clear) clears the alpha.
fn step(ctx: &Ctx, anim: usize, look: &mut [u8; 4]) {
    if ctx.skip {
        return;
    }
    let frame = look[1];
    look[1] = look[1].wrapping_add(1);
    let count = i16_at(&ctx.dpd.bytes, anim + 6).unwrap_or(0);
    if count <= look[1] as i16 {
        look[1] = 0;
        let looped = ctx
            .dpd
            .bytes
            .get(anim + 0x14 + frame as usize * 8)
            .is_some_and(|&b| (b as i8) < 0);
        if !looped {
            look[0] = 0;
        }
    }
}

/// `m`'s axes scaled by `s`, its translation the view-space point of `at`
/// in the draw space.
fn placed(ctx: &Ctx, mut m: Mat, s: f32, at: [f32; 3]) -> Mat {
    for c in m.iter_mut().take(3) {
        *c = c.map(|v| v * s);
    }
    m[3] = math::apply(&ctx.view, [at[0], at[1], at[2], 1.]);
    m[3][3] = 1.;
    math::mul(&ctx.ede0, &m)
}

/// FUN_1404db590: one sprite at every point of the list.
fn draw_points(cursor: usize, ctx: &mut Ctx) {
    if ctx.user.points.is_empty() {
        return;
    }
    let Some(anim) = shape(ctx, cursor) else {
        return;
    };
    let rgb = [
        byte(ctx, cursor + 8),
        byte(ctx, cursor + 9),
        byte(ctx, cursor + 0xa),
    ];
    let key_alpha = byte(ctx, cursor + 0xb);
    let mut points = std::mem::take(&mut ctx.user.points);
    for point in &mut points {
        let (m, s, frame, alpha) = if plain(point.look) {
            (IDENTITY, 1., 0, key_alpha)
        } else if point.look[0] != 0 {
            let turn = point.look[2];
            let m = if turn != 0 {
                math::rot_z((turn as i32) << 8)
            } else {
                IDENTITY
            };
            (
                m,
                point.look[3] as f32 * SIZE_UNIT,
                point.look[1],
                point.look[0],
            )
        } else {
            continue;
        };
        let d = placed(ctx, m, s, point.at);
        emit_sprites(
            ctx,
            anim,
            frame as usize,
            &d,
            [rgb[0], rgb[1], rgb[2], alpha],
        );
        if !plain(point.look) {
            step(ctx, anim, &mut point.look);
        }
    }
    ctx.user.points = points;
}

/// FUN_1404e2fe0 (shape +4, colour +8..+0xb, size +0xc, length +0x10,
/// copies +0x14): each segment drawn as `copies` sprites spread over
/// `length` along its direction, centred on its position.
fn draw_segments(cursor: usize, ctx: &mut Ctx) {
    if ctx.user.segments.is_empty() {
        return;
    }
    let Some(anim) = shape(ctx, cursor) else {
        return;
    };
    let rgb = [
        byte(ctx, cursor + 8),
        byte(ctx, cursor + 9),
        byte(ctx, cursor + 0xa),
    ];
    let key_alpha = byte(ctx, cursor + 0xb);
    let size = float(ctx, cursor + 0xc);
    let copies = word(ctx, cursor + 0x14);
    let gap = float(ctx, cursor + 0x10) / copies as f32;
    // DAT_140623a4c (0.5) and DAT_140623c48 (-1).
    let first = -(copies as f32 * 0.5 * gap);
    let mut segments = std::mem::take(&mut ctx.user.segments);
    for segment in &mut segments {
        let is_plain = plain(segment.look);
        if !is_plain && segment.look[0] == 0 {
            continue;
        }
        let (s, frame, alpha) = if is_plain {
            (1., 0, key_alpha)
        } else {
            (
                segment.look[3] as f32 * size * SIZE_UNIT,
                segment.look[1],
                segment.look[0],
            )
        };
        let mut t = first;
        for _ in 0..copies {
            let at = std::array::from_fn(|i| segment.at[i] + segment.direction[i] * t);
            let d = placed(ctx, IDENTITY, s, at);
            emit_sprites(
                ctx,
                anim,
                frame as usize,
                &d,
                [rgb[0], rgb[1], rgb[2], alpha],
            );
            t += gap;
        }
        if !is_plain {
            step(ctx, anim, &mut segment.look);
        }
    }
    ctx.user.segments = segments;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Quad, Rng};
    use data::object_effect::{Dpd, ShapeRef};
    use std::collections::HashMap;

    const CURSOR: usize = 0x20;
    const ANIM: usize = 0x100;

    fn put(b: &mut [u8], at: usize, v: u32) {
        b[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }

    /// A key at `CURSOR` naming shape 0 (one 32-unit sprite, one frame that
    /// loops when `looped`), colour 0x80 and key alpha 0x20.
    fn dpd(looped: bool, edit: impl FnOnce(&mut [u8])) -> Dpd {
        let mut b = vec![0u8; 0x200];
        put(&mut b, CURSOR + 4, 0);
        b[CURSOR + 8..CURSOR + 0xb].fill(0x80);
        b[CURSOR + 0xb] = 0x20;
        edit(&mut b[CURSOR..CURSOR + 0x20]);
        b[ANIM + 6] = 1;
        b[ANIM + 0x10] = 0x20;
        b[ANIM + 0x13] = 0x02;
        b[ANIM + 0x14] = if looped { 0x80 } else { 0 };
        let f = ANIM + 0x20;
        b[f + 2] = 1;
        put(&mut b, f + 4, 0x30);
        for (i, v) in [-16i16, -16, 16, 16, 0, 0, 16, 16].into_iter().enumerate() {
            b[f + 0x20 + 2 * i..f + 0x22 + 2 * i].copy_from_slice(&v.to_le_bytes());
        }
        b[f + 0x30..f + 0x38].copy_from_slice(&[0x80, 0x80, 0x80, 0x80, 0x48, 0, 0, 0]);
        let mut shapes = HashMap::new();
        shapes.insert(
            0,
            ShapeRef {
                anim: ANIM,
                packet_size: 0,
            },
        );
        Dpd {
            bytes: b,
            pdata: Vec::new(),
            shapes,
            model_vertices: HashMap::new(),
            models: HashMap::new(),
            vsf: HashMap::new(),
            textures: Vec::new(),
        }
    }

    fn run(dpd: &Dpd, kind: u32, user: &mut UserLists) -> (Vec<Quad>, [u8; 3]) {
        let mut rng = Rng::default();
        let mut quads = Vec::new();
        let mut unsupported = Vec::new();
        let mut flags = [0; 3];
        let mut ctx = Ctx {
            dpd,
            world: IDENTITY,
            view: IDENTITY,
            ed60: IDENTITY,
            ede0: IDENTITY,
            scales: [1.; 3],
            origin: [0., 0., 0., 1.],
            colour: [1.; 4],
            parent_cur: None,
            skip: false,
            rng: &mut rng,
            quads: &mut quads,
            model_draws: &mut Vec::new(),
            triangles: &mut Vec::new(),
            refractions: &mut Vec::new(),
            screen: crate::DEFAULT_SCREEN_SCALE,
            heads: Vec::new(),
            births: Vec::new(),
            unsupported: &mut unsupported,
            catch_up: false,
            flags: &mut flags,
            trail: None,
            user,
        };
        create(&mut ctx);
        match kind {
            POINTS => draw_points(CURSOR, &mut ctx),
            _ => draw_segments(CURSOR, &mut ctx),
        }
        (quads, flags)
    }

    fn centre(q: &Quad) -> [f32; 3] {
        std::array::from_fn(|i| q.corners.iter().map(|c| c[i]).sum::<f32>() / 4.)
    }

    fn width(q: &Quad) -> f32 {
        let xs = q.corners.map(|c| c[0]);
        xs.iter().cloned().fold(f32::MIN, f32::max) - xs.iter().cloned().fold(f32::MAX, f32::min)
    }

    #[test]
    fn points_draw_plain_and_looked_entries_and_step_their_frame() {
        let dpd = dpd(true, |_| {});
        let mut user = UserLists {
            points: vec![
                UserPoint {
                    at: [10., 0., 0.],
                    look: PLAIN,
                },
                UserPoint {
                    at: [0., 5., 0.],
                    look: [0x40, 0, 0, 20],
                },
                UserPoint {
                    at: [0., 9., 0.],
                    look: [0, 0, 0, 20],
                },
            ],
            segments: Vec::new(),
        };
        let (quads, flags) = run(&dpd, POINTS, &mut user);
        assert_eq!(flags[0], 3);
        assert_eq!(quads.len(), 2);
        assert_eq!(centre(&quads[0]), [10., 0., 0.]);
        // The sprite's ±16 is ±1 unit in the shape's scale.
        assert_eq!(width(&quads[0]), 2.);
        assert_eq!(quads[0].colour[3], 0.25);
        assert_eq!(centre(&quads[1]), [0., 5., 0.]);
        assert_eq!(width(&quads[1]), 4.);
        assert_eq!(quads[1].colour[3], 0.5);
        // One frame that loops: the frame wraps and the alpha stays; the
        // plain entry is not written.
        assert_eq!(user.points[0].look, PLAIN);
        assert_eq!(user.points[1].look, [0x40, 0, 0, 20]);
    }

    #[test]
    fn a_shape_that_does_not_loop_clears_the_alpha() {
        let dpd = dpd(false, |_| {});
        let mut user = UserLists {
            points: vec![UserPoint {
                at: [0.; 3],
                look: [0x80, 0, 0x40, 10],
            }],
            segments: Vec::new(),
        };
        let (quads, _) = run(&dpd, POINTS, &mut user);
        assert_eq!(quads.len(), 1);
        assert_eq!(user.points[0].look, [0, 0, 0x40, 10]);
        let (quads, _) = run(&dpd, POINTS, &mut user);
        assert!(quads.is_empty());
    }

    #[test]
    fn segments_spread_copies_along_their_direction() {
        // Size 0.5, length 100, two copies.
        let dpd = dpd(true, |k| {
            k[0xc..0x10].copy_from_slice(&0.5f32.to_le_bytes());
            k[0x10..0x14].copy_from_slice(&100f32.to_le_bytes());
            k[0x14] = 2;
        });
        let mut user = UserLists {
            points: Vec::new(),
            segments: vec![
                UserSegment {
                    direction: [1., 0., 0.],
                    at: [0., 7., 0.],
                    look: [0x80, 0, 0, 20],
                },
                UserSegment {
                    direction: [1., 0., 0.],
                    at: [0., 7., 0.],
                    look: [0, 0, 0, 20],
                },
            ],
        };
        let (quads, _) = run(&dpd, SEGMENTS, &mut user);
        assert_eq!(quads.len(), 2);
        assert_eq!(centre(&quads[0]), [-50., 7., 0.]);
        assert_eq!(centre(&quads[1]), [0., 7., 0.]);
        // 20 tenths × 0.5.
        assert_eq!(width(&quads[0]), 2.);
        assert_eq!(quads[0].colour[3], 1.);
    }
}
