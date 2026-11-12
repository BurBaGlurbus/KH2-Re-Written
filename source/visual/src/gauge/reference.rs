use super::*;
/// The rasterizer before tiles (the oracle for the current one): for the gauge: a straight-alpha RGBA canvas plus a
/// depth buffer emulating the GS depth trick (masks write depth only;
/// depth-tested sprites draw where their z is greater).
pub struct RefCanvas {
    pub width: usize,
    pub height: usize,
    /// Canvas pixels per layout unit.
    pub scale: f32,
    pub rgba: Vec<u8>,
    color: Vec<[f32; 4]>,
    depth: Vec<i32>,
    dirty: Option<[usize; 4]>,
    /// Threads for a large frame.
    pub threads: usize,
}

impl RefCanvas {
    pub fn new(scale: f32) -> Self {
        let width = (CANVAS_WIDTH * scale).ceil() as usize;
        let height = (CANVAS_HEIGHT * scale).ceil() as usize;
        RefCanvas {
            width,
            height,
            scale,
            rgba: vec![0; width * height * 4],
            color: vec![[0.; 4]; width * height],
            depth: vec![0; width * height],
            dirty: None,
            threads: std::thread::available_parallelism().map_or(1, |n| n.get().min(8)),
        }
    }

    fn clear(&mut self) {
        if let Some([x0, y0, x1, y1]) = self.dirty.take() {
            for y in y0..y1 {
                let row = y * self.width;
                self.color[row + x0..row + x1].fill([0.; 4]);
                self.depth[row + x0..row + x1].fill(0);
                self.rgba[(row + x0) * 4..(row + x1) * 4].fill(0);
            }
        }
    }

    /// Clears last frame's area and draws this frame; `rgba` then holds
    /// straight-alpha pixels. Large frames (the full-screen iris and fade)
    /// draw in horizontal bands on several threads; every pixel still sees
    /// the draws in order, so the result does not depend on the split.
    pub fn render(&mut self, draws: &[Draw], textures: &[Texture]) {
        self.clear();
        let k = self.scale;
        let mut tris = Vec::new();
        for draw in draws {
            match draw {
                Draw::Mask { polygons, z } => {
                    for q in polygons {
                        let q = q.map(|[x, y]| [(x + CANVAS_PAD) * k, y * k]);
                        for p in [[q[0], q[1], q[2]], [q[1], q[3], q[2]]] {
                            tris.extend(Tri::new(p, Fill::Mask(*z)));
                        }
                    }
                }
                Draw::Quads { quads, z, sheet } => {
                    let texture = &textures[*sheet];
                    for quad in quads {
                        let q = quad.corners.map(|[x, y]| [(x + CANVAS_PAD) * k, y * k]);
                        let [u0, v0, u1, v1] = quad.uv.map(|v| v as f32 * texture.texel_scale);
                        let uv = [[u0, v0], [u1, v0], [u0, v1], [u1, v1]];
                        for t in [[0usize, 1, 2], [1, 3, 2]] {
                            let fill = Fill::Sprite {
                                quad,
                                t,
                                uv,
                                z: *z,
                                texture,
                            };
                            tris.extend(Tri::new(t.map(|i| q[i]), fill));
                        }
                    }
                }
            }
        }
        // Pixel bounds clipped to the canvas; their union is this frame's
        // dirty area.
        let (width, height) = (self.width, self.height);
        tris.retain_mut(|tri| match bounds(&tri.p, width, height) {
            Some(b) => {
                tri.b = b;
                true
            }
            None => false,
        });
        for tri in &tris {
            let b = tri.b;
            self.dirty = Some(match self.dirty {
                None => b,
                Some(d) => [
                    d[0].min(b[0]),
                    d[1].min(b[1]),
                    d[2].max(b[2]),
                    d[3].max(b[3]),
                ],
            });
        }
        let Some(dirty) = self.dirty else { return };
        let pixels = (dirty[2] - dirty[0]) * (dirty[3] - dirty[1]);
        let threads = if pixels >= 1 << 18 { self.threads } else { 1 };
        let rows = (dirty[3] - dirty[1]).div_ceil(threads);
        let first = dirty[1] * width;
        let bands = self.color[first..]
            .chunks_mut(rows * width)
            .zip(self.depth[first..].chunks_mut(rows * width))
            .zip(self.rgba[first * 4..].chunks_mut(rows * width * 4))
            .enumerate()
            .take(threads)
            .map(|(n, ((color, depth), rgba))| Band {
                y0: dirty[1] + n * rows,
                y1: (dirty[1] + (n + 1) * rows).min(dirty[3]),
                width,
                color,
                depth,
                rgba,
            });
        let tris = &tris;
        if threads == 1 {
            for mut band in bands {
                band.draw(tris, dirty);
            }
        } else {
            std::thread::scope(|s| {
                for mut band in bands {
                    s.spawn(move || band.draw(tris, dirty));
                }
            });
        }
    }
}

/// Pixel bounds of a triangle clipped to the canvas.
fn bounds(p: &[[f32; 2]; 3], width: usize, height: usize) -> Option<[usize; 4]> {
    let min = |k: usize| p.iter().map(|v| v[k]).fold(f32::MAX, f32::min);
    let max = |k: usize| p.iter().map(|v| v[k]).fold(f32::MIN, f32::max);
    let x0 = min(0).floor().max(0.) as usize;
    let y0 = min(1).floor().max(0.) as usize;
    let x1 = (max(0).ceil().max(0.) as usize).min(width);
    let y1 = (max(1).ceil().max(0.) as usize).min(height);
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    Some([x0, y0, x1, y1])
}

/// What a triangle writes: depth only (a mask) or a textured sprite.
enum Fill<'a> {
    Mask(i32),
    Sprite {
        quad: &'a Quad,
        /// The quad corners of this triangle.
        t: [usize; 3],
        uv: [[f32; 2]; 4],
        z: i32,
        texture: &'a Texture<'a>,
    },
}

struct Tri<'a> {
    p: [[f32; 2]; 3],
    area: f32,
    /// Pixel bounds (set once clipped).
    b: [usize; 4],
    fill: Fill<'a>,
}

impl<'a> Tri<'a> {
    /// None for a degenerate triangle.
    fn new(p: [[f32; 2]; 3], fill: Fill<'a>) -> Option<Self> {
        let area =
            (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
        (area.abs() >= 1e-6).then_some(Self {
            p,
            area,
            b: [0; 4],
            fill,
        })
    }
}

/// Canvas rows `y0..y1`; the slices start at row `y0`.
struct Band<'a> {
    y0: usize,
    y1: usize,
    width: usize,
    color: &'a mut [[f32; 4]],
    depth: &'a mut [i32],
    rgba: &'a mut [u8],
}

impl Band<'_> {
    fn draw(&mut self, tris: &[Tri], dirty: [usize; 4]) {
        for tri in tris {
            self.raster(tri);
        }
        for y in self.y0..self.y1 {
            for x in dirty[0]..dirty[2] {
                let i = (y - self.y0) * self.width + x;
                let c = self.color[i];
                let o = i * 4;
                if c[3] > 0. {
                    for k in 0..3 {
                        self.rgba[o + k] = ((c[k] / c[3]).min(1.) * 255. + 0.5) as u8;
                    }
                    self.rgba[o + 3] = (c[3].min(1.) * 255. + 0.5) as u8;
                } else {
                    self.rgba[o..o + 4].fill(0);
                }
            }
        }
    }

    /// Each pixel centre of this band inside the triangle.
    fn raster(&mut self, tri: &Tri) {
        let (p, b, area) = (&tri.p, tri.b, tri.area);
        for y in b[1].max(self.y0)..b[3].min(self.y1) {
            for x in b[0]..b[2] {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let edge = |a: [f32; 2], c: [f32; 2]| {
                    (c[0] - a[0]) * (py - a[1]) - (px - a[0]) * (c[1] - a[1])
                };
                let w = [
                    edge(p[1], p[2]) / area,
                    edge(p[2], p[0]) / area,
                    edge(p[0], p[1]) / area,
                ];
                if w.iter().all(|&v| v >= 0.) {
                    self.pixel(&tri.fill, (y - self.y0) * self.width + x, w);
                }
            }
        }
    }

    fn pixel(&mut self, fill: &Fill, i: usize, w: [f32; 3]) {
        let Fill::Sprite {
            quad,
            t,
            uv,
            z,
            texture,
        } = fill
        else {
            if let Fill::Mask(z) = fill {
                self.depth[i] = *z;
            }
            return;
        };
        if *z != 0 && *z <= self.depth[i] {
            return;
        }
        // Barycentric interpolation (same operation order as one sum).
        let mix = |v: [f32; 4]| v[t[0]] * w[0] + v[t[1]] * w[1] + v[t[2]] * w[2];
        let tex = sample(texture, mix(uv.map(|c| c[0])), mix(uv.map(|c| c[1])));
        let vc: [f32; 4] = std::array::from_fn(|ch| mix(quad.colors.map(|c| c[ch])));
        let a = (tex[3] * vc[3]).clamp(0., 1.);
        if a <= 0. {
            return;
        }
        let src: [f32; 3] = std::array::from_fn(|ch| (tex[ch] * vc[ch]).min(1.));
        let dst = &mut self.color[i];
        match quad.blend {
            1 => {
                for ch in 0..3 {
                    dst[ch] = (dst[ch] + src[ch] * a).min(1.);
                }
                dst[3] = dst[3].max(a);
            }
            2 => {
                for ch in 0..3 {
                    dst[ch] = (dst[ch] - src[ch] * a).max(0.);
                }
            }
            _ => {
                for ch in 0..3 {
                    dst[ch] = src[ch] * a + dst[ch] * (1. - a);
                }
                dst[3] = a + dst[3] * (1. - a);
            }
        }
    }
}

fn sample(t: &Texture, u: f32, v: f32) -> [f32; 4] {
    let [tw, th] = t.size;
    let (u, v) = (u - 0.5, v - 0.5);
    let (x0, y0) = (u.floor(), v.floor());
    let (fx, fy) = (u - x0, v - y0);
    let at = |x: f32, y: f32| {
        let x = (x.max(0.) as usize).min(tw - 1);
        let y = (y.max(0.) as usize).min(th - 1);
        let o = (y * tw + x) * 4;
        [0, 1, 2, 3].map(|c| t.rgba[o + c] as f32 / 255.)
    };
    let (a, b, c, d) = (
        at(x0, y0),
        at(x0 + 1., y0),
        at(x0, y0 + 1.),
        at(x0 + 1., y0 + 1.),
    );
    std::array::from_fn(|i| {
        let top = a[i] + (b[i] - a[i]) * fx;
        let bottom = c[i] + (d[i] - c[i]) * fx;
        top + (bottom - top) * fy
    })
}
