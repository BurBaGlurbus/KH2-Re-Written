//! A character's bust drawn from its own model, for a HUD face the game
//! does not have (Kairi in the party mode) [rewrite design]: head and
//! shoulders in the bind pose, seen from the front, unlit (the textures and
//! vertex colours carry their shading), fading out below the shoulders,
//! with a dark outline like the game's drawn faces. Plain pixels, so the
//! game (`visual::portrait`) and a code mod built on this crate draw the
//! same picture.
use crate::model_inspection::InspectionModel;

/// Texels of the picture made, before its edge is smoothed (drawn at twice
/// the size and halved).
const SIDE: usize = 256;
/// How much of the model's height, from the top, the picture shows.
const BUST: f32 = 0.2;
/// Where the bust sits in the picture (fractions of its height): its top,
/// and its height. The drawn faces' shapes are larger than the head (room
/// for hair spikes), so the head is kept to the size of theirs.
const TOP: f32 = 0.1;
const TALL: f32 = 0.66;
/// Where (of the picture's height) the shoulders fade out, from the first to
/// the second, as the game's drawn faces end at the collar; the sides go
/// first, so the end is rounded.
const FADE: [f32; 2] = [0.6, 0.86];
/// The outline's width (texels of the final picture) and colour.
const OUTLINE: usize = 2;
const INK: [u8; 3] = [24, 18, 34];

/// A straight-RGBA picture `w` by `h`.
pub struct Picture {
    pub rgba: Vec<u8>,
    pub size: [u32; 2],
}

struct Texture<'a> {
    rgba: &'a [u8],
    w: usize,
    h: usize,
}

impl Texture<'_> {
    /// Bilinear, the picture repeating (as the field's model sampler).
    fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        let x = u * self.w as f32 - 0.5;
        let y = v * self.h as f32 - 0.5;
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let at = |x: f32, y: f32| {
            let xi = (x as i64).rem_euclid(self.w as i64) as usize;
            let yi = (y as i64).rem_euclid(self.h as i64) as usize;
            let o = (yi * self.w + xi) * 4;
            std::array::from_fn::<f32, 4, _>(|k| f32::from(self.rgba[o + k]) / 255.)
        };
        let (a, b, c, d) = (
            at(x0, y0),
            at(x0 + 1., y0),
            at(x0, y0 + 1.),
            at(x0 + 1., y0 + 1.),
        );
        std::array::from_fn(|k| {
            let top = a[k] + (b[k] - a[k]) * fx;
            let bottom = c[k] + (d[k] - c[k]) * fx;
            top + (bottom - top) * fy
        })
    }
}

/// `model`'s head and shoulders, `aspect` wide for 1 high, facing the
/// viewer. None when the model has no bind pose or no textures.
pub fn bust(model: &InspectionModel, aspect: f32) -> Option<Picture> {
    let pose = model.poses.first()?;
    let at: Vec<[f32; 3]> = pose
        .position_bits
        .iter()
        .map(|p| p.map(f32::from_bits))
        .collect();
    let set = model.textures.as_ref()?;
    let top = at.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
    let bottom = at.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
    let span = (top - bottom) * BUST;
    let floor = top - span;
    // The head's middle across: the mean of the points in the bust.
    let (mut sum, mut n) = (0., 0.);
    for p in at.iter().filter(|p| p[1] >= floor) {
        sum += p[0];
        n += 1.;
    }
    let mid = if n > 0. { sum / n } else { 0. };
    // Twice the size, halved at the end.
    let (h, w) = (
        SIDE * 2,
        ((SIDE * 2) as f32 * aspect).round().max(8.) as usize,
    );
    // A margin all round, as the drawn faces leave inside their shapes.
    let scale = (h as f32 * TALL) / span;
    let to_screen = |p: [f32; 3]| -> [f32; 3] {
        [
            w as f32 * 0.5 + (p[0] - mid) * scale,
            h as f32 * TOP + (top - p[1]) * scale,
            p[2],
        ]
    };
    let mut colour = vec![[0f32; 4]; w * h];
    let mut depth = vec![f32::MIN; w * h];
    for (ordinal, part) in model.parts.iter().enumerate() {
        let Some(route) = model
            .texture_routes
            .first()
            .and_then(|r| r.parts.get(ordinal))
        else {
            continue;
        };
        let texture = set
            .bind_hd_or_original(route.environment_ordinal)
            .ok()
            .and_then(|b| b.image_index)
            .and_then(|i| set.images.get(i))
            .and_then(|image| image.levels.first())
            .map(|l| Texture {
                rgba: &l.pixels_rgba,
                w: l.width as usize,
                h: l.height as usize,
            });
        let Some(texture) = texture.filter(|t| t.w > 0 && t.h > 0) else {
            continue;
        };
        for (t, tri) in part.indices.as_chunks::<3>().0.iter().enumerate() {
            let corner = |k: usize| {
                let c = t * 3 + k;
                let p = at.get(tri[k] as usize).copied().unwrap_or_default();
                let uv = route
                    .expanded_uv_bits
                    .get(c)
                    .map_or([0.; 2], |uv| uv.map(f32::from_bits));
                let tint = part
                    .corner_colours
                    .get(c)
                    .map_or([1.; 4], |c| c.map(|v| (f32::from(v) / 128.).min(2.)));
                (to_screen(p), uv, tint, p[1] >= floor - span * 0.2)
            };
            let (a, b, c) = (corner(0), corner(1), corner(2));
            if !(a.3 || b.3 || c.3) {
                continue;
            }
            fill(&mut colour, &mut depth, w, h, [a, b, c], &texture);
        }
    }
    Some(finish(&colour, w, h))
}

type Corner = ([f32; 3], [f32; 2], [f32; 4], bool);

/// One triangle into the picture: nearer (greater z) wins, texels under
/// half alpha left out.
fn fill(
    colour: &mut [[f32; 4]],
    depth: &mut [f32],
    w: usize,
    h: usize,
    c: [Corner; 3],
    tex: &Texture,
) {
    let [p0, p1, p2] = [c[0].0, c[1].0, c[2].0];
    let area = (p1[0] - p0[0]) * (p2[1] - p0[1]) - (p2[0] - p0[0]) * (p1[1] - p0[1]);
    if area.abs() < 1e-6 {
        return;
    }
    let x0 = p0[0].min(p1[0]).min(p2[0]).floor().max(0.) as usize;
    let x1 = (p0[0].max(p1[0]).max(p2[0]).ceil() as usize).min(w);
    let y0 = p0[1].min(p1[1]).min(p2[1]).floor().max(0.) as usize;
    let y1 = (p0[1].max(p1[1]).max(p2[1]).ceil() as usize).min(h);
    for y in y0..y1 {
        for x in x0..x1 {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let w0 = ((p1[0] - px) * (p2[1] - py) - (p2[0] - px) * (p1[1] - py)) / area;
            let w1 = ((p2[0] - px) * (p0[1] - py) - (p0[0] - px) * (p2[1] - py)) / area;
            let w2 = 1. - w0 - w1;
            if w0 < 0. || w1 < 0. || w2 < 0. {
                continue;
            }
            let z = p0[2] * w0 + p1[2] * w1 + p2[2] * w2;
            let i = y * w + x;
            if z <= depth[i] {
                continue;
            }
            let lerp = |f: &dyn Fn(&Corner) -> f32| f(&c[0]) * w0 + f(&c[1]) * w1 + f(&c[2]) * w2;
            let u = lerp(&|c| c.1[0]);
            let v = lerp(&|c| c.1[1]);
            let texel = tex.sample(u, v);
            let tint: [f32; 4] = std::array::from_fn(|k| lerp(&|c| c.2[k]));
            let a = texel[3] * tint[3];
            if a < 0.5 {
                continue;
            }
            depth[i] = z;
            colour[i] = [
                (texel[0] * tint[0]).min(1.),
                (texel[1] * tint[1]).min(1.),
                (texel[2] * tint[2]).min(1.),
                1.,
            ];
        }
    }
}

/// Halved (smooth edges), with the outline round the shape.
fn finish(colour: &[[f32; 4]], w: usize, h: usize) -> Picture {
    let (ow, oh) = (w / 2, h / 2);
    let mut out = vec![[0f32; 4]; ow * oh];
    for y in 0..oh {
        for x in 0..ow {
            let mut s = [0f32; 4];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let c = colour[(y * 2 + dy) * w + x * 2 + dx];
                // Premultiplied while summed.
                for k in 0..3 {
                    s[k] += c[k] * c[3];
                }
                s[3] += c[3];
            }
            out[y * ow + x] = if s[3] > 0. {
                [s[0] / s[3], s[1] / s[3], s[2] / s[3], s[3] / 4.]
            } else {
                [0.; 4]
            };
        }
    }
    // The shoulders fade out downwards, rounded at the sides.
    for y in 0..oh {
        let down = y as f32 / oh as f32;
        for x in 0..ow {
            let side = ((x as f32 + 0.5) / ow as f32 - 0.5).abs() * 2.;
            let end = FADE[1] - (FADE[1] - FADE[0]) * 0.6 * side * side;
            let start = FADE[0] - FADE[0] * 0.3 * side * side;
            let keep = 1. - ((down - start) / (end - start).max(0.02)).clamp(0., 1.);
            out[y * ow + x][3] *= keep * keep * (3. - 2. * keep);
        }
    }
    // The outline: ink where the shape is near but not there.
    let near = |x: usize, y: usize| -> f32 {
        let r = OUTLINE as isize;
        let mut most = 0f32;
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy > r * r + 1 {
                    continue;
                }
                let (nx, ny) = (x as isize + dx, y as isize + dy);
                if nx >= 0 && ny >= 0 && (nx as usize) < ow && (ny as usize) < oh {
                    most = most.max(out[ny as usize * ow + nx as usize][3]);
                }
            }
        }
        most
    };
    let mut rgba = Vec::with_capacity(ow * oh * 4);
    for y in 0..oh {
        for x in 0..ow {
            let c = out[y * ow + x];
            let ink = near(x, y);
            // The shape over its ink.
            let a = c[3] + ink * (1. - c[3]);
            let mix = |k: usize| {
                if a <= 0. {
                    0.
                } else {
                    (c[k] * c[3] + f32::from(INK[k]) / 255. * ink * (1. - c[3])) / a
                }
            };
            let byte = |v: f32| (v.clamp(0., 1.) * 255. + 0.5) as u8;
            rgba.extend_from_slice(&[byte(mix(0)), byte(mix(1)), byte(mix(2)), byte(a)]);
        }
    }
    Picture {
        rgba,
        size: [ow as u32, oh as u32],
    }
}
