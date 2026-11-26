//! pppRyjMegaBirthUserCtrl (239), pppRyjMegaBirthUserCtrl2 (240) and
//! pppRyjMegaBirthUserCtrl3 (242): sprites (and 240's models) at points an
//! object hands the effect, not particles of its own. The
//! object gives an element's instance a list (FUN_1402bebe0 sets flag
//! 0x40000, FUN_1402bebd0 flag 0x80000, both with the list at +0x48 and its
//! length at +0x50), and the instance's draw makes it the current one
//! (FUN_1402bebf0 → DAT_140b60268 / +0x264 for the first kind,
//! DAT_140b60270 / +0x278 for the second). The final Xemnas's crowd of
//! lasers is the one user of 239 / 242 in the installed data
//! (FUN_14053a3f0); the Gummi flight's lasers (gb::ENEMY_LASER, kind 0x22,
//! FUN_14021f7c0) and ring lasers (gb::ENEMY_RING_LASER, kind 0x24,
//! FUN_1402209c0) hand 240 their matrix lists.
//!
//! 240 (draw FUN_1404db5e0, create FUN_1404db640, no update) reads the
//! segment list: first the model of key +0x10 (colour +0x14..+0x17) at
//! every entry's whole matrix, its axes scaled by the look's size
//! (FUN_1404e3880), then the shape of key +4 (colour +8..+0xb) as a sprite
//! at every entry's position (FUN_1404e2c90), which steps the look as 239
//! does. A set entry's alpha stays the colour's alpha for the entries after
//! it (both loops keep one running alpha).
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
//! - The draw-state bits from key bytes +0x10 / +0x11 (240: +0x18 / +0x19,
//!   242: +0x1c / +0x1d) and the alpha 0xff flag (0x100) are not modelled;
//!   the create's instance byte +0xc3 neither, nor 240's model descriptor
//!   flags (FUN_1404e3880 builds 0x24 / 0x2c / 0x10 from the model's first
//!   byte): the model draws with its own mode word.
//! - The frame steps unless the instance skips this half tick; the exe's
//!   other pause tests (`DAT_142b0efc0`, instance +0xc1) are taken as clear,
//!   as in mega_birth.
use crate::math::{self, IDENTITY, Mat};
use crate::programs::{byte, emit_sprites, float, word};
use crate::{Ctx, Part};
use data::object_effect::{Program, i16_at};

/// pppRyjMegaBirthUserCtrl: sprites at the point list.
pub(crate) const POINTS: u32 = 239;
/// pppRyjMegaBirthUserCtrl2: models and sprites at the segment list.
pub(crate) const BEAMS: u32 = 240;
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

/// A 0x40-byte entry of the segment list (a matrix): its first two axes
/// (+0x00, +0x10; only 240 reads them), its direction (+0x20), position
/// (+0x30) and the look at +0x3c.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UserSegment {
    pub axes: [[f32; 3]; 2],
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
    matches!(kind, POINTS | BEAMS | SEGMENTS)
}

/// FUN_1404db5c0 / FUN_1404db640 / FUN_1404db6c0: the instance draws on
/// layer 3.
pub(crate) fn create(ctx: &mut Ctx) {
    ctx.flags[0] = 3;
}

pub(crate) fn draw(p: &Program, cursor: usize, _part: &mut Part, ctx: &mut Ctx) {
    match p.kind {
        POINTS => draw_points(cursor, ctx),
        BEAMS => draw_beams(cursor, ctx),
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

/// FUN_1404db5e0: 240's models (FUN_1404e3880), then its sprites
/// (FUN_1404e2c90), both over the segment list.
fn draw_beams(cursor: usize, ctx: &mut Ctx) {
    if ctx.user.segments.is_empty() {
        return;
    }
    beam_models(cursor, ctx);
    beam_sprites(cursor, ctx);
}

/// FUN_1404e3880: the model of key +0x10 at each entry's matrix (axes
/// scaled by the size), through ede0 · view (DAT_142b0ef20).
fn beam_models(cursor: usize, ctx: &mut Ctx) {
    let model = word(ctx, cursor + 0x10);
    if model == 0xffff || !ctx.dpd.models.contains_key(&(model as i16)) {
        return;
    }
    let mut rgba = std::array::from_fn(|i| byte(ctx, cursor + 0x14 + i));
    let ef20 = math::mul(&ctx.ede0, &ctx.view);
    let mut draws = Vec::new();
    for segment in &ctx.user.segments {
        let s = if plain(segment.look) {
            1.
        } else if segment.look[0] != 0 {
            rgba[3] = segment.look[0];
            segment.look[3] as f32 * SIZE_UNIT
        } else {
            continue;
        };
        let row = |v: [f32; 3]| [v[0] * s, v[1] * s, v[2] * s, 0.];
        let m: Mat = [
            row(segment.axes[0]),
            row(segment.axes[1]),
            row(segment.direction),
            [segment.at[0], segment.at[1], segment.at[2], 1.],
        ];
        draws.push(crate::ModelDraw {
            model: model as i16,
            vertices: None,
            a: math::mul(&ef20, &m),
            b: None,
            rgba,
            scroll: [0, 0],
            mode: None,
            depth_only: false,
        });
    }
    ctx.model_draws.extend(draws);
}

/// FUN_1404e2c90: the shape of key +4 as one sprite at each entry's
/// position, stepping the look.
fn beam_sprites(cursor: usize, ctx: &mut Ctx) {
    let Some(anim) = shape(ctx, cursor) else {
        return;
    };
    let mut rgba: [u8; 4] = std::array::from_fn(|i| byte(ctx, cursor + 8 + i));
    let mut segments = std::mem::take(&mut ctx.user.segments);
    for segment in &mut segments {
        let is_plain = plain(segment.look);
        let (s, frame) = if is_plain {
            (1., 0)
        } else if segment.look[0] != 0 {
            rgba[3] = segment.look[0];
            (segment.look[3] as f32 * SIZE_UNIT, segment.look[1])
        } else {
            continue;
        };
        let d = placed(ctx, IDENTITY, s, segment.at);
        emit_sprites(ctx, anim, frame as usize, &d, rgba);
        if !is_plain {
            step(ctx, anim, &mut segment.look);
        }
    }
    ctx.user.segments = segments;
}
