//! Plays L2D sequences (`crate::l2d`) as the collection launcher does: one
//! clock per node, twelve keyed channels per layer, layer 0 of an anim the
//! root of the others, and node transforms composed down the parent chain.
//! The result is quads and text anchors in logical units (960x540, origin
//! at the screen's centre, y down).
//!
//! [Ghidra trace of `KINGDOM HEARTS HD 1.5+2.5 Launcher.exe`, private spec
//! launcher-menu-20261107 §2, §6] Rules, by the routines they come from:
//! - time (0x140141300): +1 per update; at the anim's end a loop count of 1
//!   holds, 0 wraps forever, more counts down then wraps; a wrap is
//!   `fmod(t - end, end - loop_start) + loop_start`.
//! - keys (0x1401400b0): before the first key the default is lerped toward
//!   it from frame 0; a segment uses the later key's mode (bits 0xC0): 0x00
//!   linear, 0x40 cubic Bezier `3(1-t)^2 t a + 3(1-t) t^2 b + t^3` with
//!   a = p1/100, b = p3/100, 0x80 linear plus a wave `sin(p1 t pi)` (cos for
//!   mode bit 0, negated for bit 1) times `lerp(p2, p3, t)` (x pi/100 for a
//!   rotation, /100 for a scale or colour), 0xC0 hold. The visible channel
//!   is a step, 0 visible.
//! - layer transform (0x14013e720): `M = Ry Rx Rz diag(sx, sy)`, `p = M (ox,
//!   oy) + (x, y)`; the root layer takes the node's scale, rotation and
//!   position then the parent block's; other layers are children of the
//!   root only. Positions floor unless layer flag bit 0. A vertex is `M v +
//!   p`; sprite corners TL, TR, BL, BR.
//! - colour: RGB key bytes x 2/255, alpha /255, multiplied with the node's
//!   and parent's; a vertex is the sprite's corner byte / 128 times that,
//!   clamped to 1.
use crate::l2d::{Anim, Key, L2d, Layer, Layout, Pack, channel};

/// A node's clock in its current anim.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Clock {
    pub anim: usize,
    pub time: f32,
    /// Wraps left for a loop count above 1 (set when the anim starts).
    pub loops_left: i32,
}

impl Clock {
    pub fn start(anim: usize, a: Option<&Anim>) -> Self {
        Self {
            anim,
            time: 0.,
            loops_left: a.map_or(0, |a| i32::from(a.loop_count)),
        }
    }

    /// One update (0x140141300).
    pub fn step(&mut self, a: &Anim) {
        self.time += 1.;
        if a.end < 0 {
            return;
        }
        let end = a.end as f32;
        if self.time < end {
            return;
        }
        let wrap = |t: f32| {
            let span = end - a.loop_start as f32;
            if span > 0. {
                (t - end) % span + a.loop_start as f32
            } else {
                end
            }
        };
        match self.loops_left {
            1 => self.time = end,
            0 => self.time = wrap(self.time),
            n if n > 1 => {
                self.loops_left = n - 1;
                self.time = wrap(self.time);
            }
            _ => self.time = end,
        }
    }

    /// Whether a play-once anim has reached its end.
    pub fn finished(&self, a: &Anim) -> bool {
        a.end >= 0 && self.loops_left == 1 && self.time >= a.end as f32
    }
}

/// Value of a channel at `t` (`default` before any key).
pub fn sample(keys: &[Key], c: usize, t: f32, default: f32) -> f32 {
    let Some(first) = keys.first() else {
        return default;
    };
    let wave_scale = match c {
        channel::ROTATE_Y | channel::ROTATE_X | channel::ROTATE_Z => std::f32::consts::PI / 100.,
        channel::SCALE_X | channel::SCALE_Y => 1. / 100.,
        _ => 1.,
    };
    let (from, to, a, b) = if t < first.frame {
        (0., first.frame, default, first)
    } else {
        match keys.windows(2).find(|w| t < w[1].frame) {
            Some(w) => (w[0].frame, w[1].frame, w[0].float(), &w[1]),
            None => return keys.last().map_or(default, Key::float),
        }
    };
    segment(t, from, to, a, b, wave_scale)
}

/// The segment from `(from, a)` to key `b` at `t`, by `b`'s mode.
fn segment(t: f32, from: f32, to: f32, a: f32, b: &Key, wave_scale: f32) -> f32 {
    let span = to - from;
    let s = if span > 0. {
        ((t - from) / span).clamp(0., 1.)
    } else {
        1.
    };
    let v = b.float();
    let [p1, p2, p3] = b.params.map(f32::from);
    match b.mode & 0xc0 {
        0x40 => {
            let (ca, cb) = (p1 / 100., p3 / 100.);
            let e = 3. * (1. - s).powi(2) * s * ca + 3. * (1. - s) * s * s * cb + s.powi(3);
            a + (v - a) * e
        }
        0x80 => {
            let phase = p1 * s * std::f32::consts::PI;
            let mut w = if b.mode & 1 != 0 {
                phase.cos()
            } else {
                phase.sin()
            };
            if b.mode & 2 != 0 {
                w = -w;
            }
            a + (v - a) * s + w * (p2 + (p3 - p2) * s) * wave_scale
        }
        0xc0 => a,
        _ => a + (v - a) * s,
    }
}

/// The colour channel at `t` as factors (RGB 0x80 = 1.0, alpha /255).
pub fn sample_color(keys: &[Key], t: f32) -> [f32; 4] {
    let bytes = |k: &Key| k.value.to_le_bytes().map(f32::from);
    let white = [128., 128., 128., 255.];
    let raw = match keys.first() {
        None => white,
        Some(first) if t < first.frame => {
            let b = bytes(first);
            std::array::from_fn(|i| segment_byte(t, 0., first.frame, white[i], b[i], first))
        }
        Some(_) => match keys.windows(2).find(|w| t < w[1].frame) {
            Some(w) => {
                let (a, b) = (bytes(&w[0]), bytes(&w[1]));
                std::array::from_fn(|i| segment_byte(t, w[0].frame, w[1].frame, a[i], b[i], &w[1]))
            }
            None => keys.last().map_or(white, bytes),
        },
    };
    [
        raw[0] * 2. / 255.,
        raw[1] * 2. / 255.,
        raw[2] * 2. / 255.,
        raw[3] / 255.,
    ]
}

fn segment_byte(t: f32, from: f32, to: f32, a: f32, b: f32, key: &Key) -> f32 {
    let as_key = Key {
        value: b.to_bits(),
        ..*key
    };
    segment(t, from, to, a, &as_key, 1. / 100.)
}

/// Whether the visible channel shows the layer at `t` (a step; 0 shows).
pub fn visible(keys: &[Key], t: f32) -> bool {
    keys.iter()
        .rev()
        .find(|k| k.frame <= t)
        .is_none_or(|k| k.value == 0)
}

/// A composed transform: matrix, position, colour factors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub m: [[f32; 2]; 2],
    pub p: [f32; 2],
    pub c: [f32; 4],
}

impl Block {
    pub fn at(x: f32, y: f32) -> Self {
        Self {
            m: [[1., 0.], [0., 1.]],
            p: [x, y],
            c: [1.; 4],
        }
    }

    /// `v` through the block: its matrix, then its position.
    pub fn apply(&self, v: [f32; 2]) -> [f32; 2] {
        [
            self.m[0][0] * v[0] + self.m[0][1] * v[1] + self.p[0],
            self.m[1][0] * v[0] + self.m[1][1] * v[1] + self.p[1],
        ]
    }
}

fn mul(a: [[f32; 2]; 2], b: [[f32; 2]; 2]) -> [[f32; 2]; 2] {
    [
        [
            a[0][0] * b[0][0] + a[0][1] * b[1][0],
            a[0][0] * b[0][1] + a[0][1] * b[1][1],
        ],
        [
            a[1][0] * b[0][0] + a[1][1] * b[1][0],
            a[1][0] * b[0][1] + a[1][1] * b[1][1],
        ],
    ]
}

fn rot_z(r: f32) -> [[f32; 2]; 2] {
    let (s, c) = r.sin_cos();
    [[c, -s], [s, c]]
}

/// A layer's own matrix, position and colour at `t`.
fn layer_local(pack: &Pack, layer: &Layer, t: f32) -> Block {
    let ch = |c: usize, d: f32| sample(pack.keys_of(layer, c), c, t, d);
    // Rotations about the screen's other axes foreshorten the 2D frame.
    let (ry, rx, rz) = (
        ch(channel::ROTATE_Y, 0.),
        ch(channel::ROTATE_X, 0.),
        ch(channel::ROTATE_Z, 0.),
    );
    let m = mul(
        [[ry.cos(), 0.], [0., rx.cos()]],
        mul(
            rot_z(rz),
            [
                [ch(channel::SCALE_X, 1.), 0.],
                [0., ch(channel::SCALE_Y, 1.)],
            ],
        ),
    );
    let o = [ch(channel::OFFSET_X, 0.), ch(channel::OFFSET_Y, 0.)];
    let p = [
        m[0][0] * o[0] + m[0][1] * o[1] + ch(channel::X, 0.),
        m[1][0] * o[0] + m[1][1] * o[1] + ch(channel::Y, 0.),
    ];
    Block {
        m,
        p,
        c: sample_color(pack.keys_of(layer, channel::COLOR), t),
    }
}

/// What a node's code sets on top of the data (`CD2Obj`): its own scale,
/// rotation and colour factors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NodeLook {
    pub scale: [f32; 2],
    pub rotate: f32,
    pub color: [f32; 4],
    /// Shift added to the node's position (a cursor moving between rows).
    pub shift: [f32; 2],
}

impl Default for NodeLook {
    fn default() -> Self {
        Self {
            scale: [1., 1.],
            rotate: 0.,
            color: [1.; 4],
            shift: [0., 0.],
        }
    }
}

/// One textured quad, logical units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawQuad {
    pub pack: usize,
    /// TL, TR, BL, BR.
    pub corners: [[f32; 2]; 4],
    /// Texels u0, v0, u1, v1.
    pub uv: [i32; 4],
    /// Final vertex colours, clamped 0..1.
    pub colors: [[f32; 4]; 4],
    /// 0 alpha, 1 additive, 2 subtractive.
    pub blend: u8,
}

/// Where a text slot draws.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawText {
    /// Index into `L2d::texts` (`None`: the caller's own text).
    pub slot: Option<usize>,
    /// Which of the sequence's text layers.
    pub layer: usize,
    pub at: [f32; 2],
    pub scale: [f32; 2],
    pub color: [f32; 4],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawn {
    pub quads: Vec<DrawQuad>,
    pub texts: Vec<DrawText>,
}

/// Draws node `index` of `layout` at its clock, under `parent` (the parent
/// node's block, or the layout's), and returns its block for its children.
/// `None` when the node has no sequence to play.
pub fn draw_node(
    file: &L2d,
    layout: &Layout,
    index: usize,
    parent: &Block,
    look: &NodeLook,
    clock: &Clock,
    out: &mut Drawn,
) -> Option<Block> {
    let node = file.nodes_of(layout).get(index)?;
    let pack = usize::try_from(node.pack).ok()?;
    let seq = usize::try_from(node.sequence).ok()?;
    let at = [f32::from(node.x), f32::from(node.y)];
    draw_sequence(
        file,
        pack,
        seq,
        at,
        parent,
        look,
        clock,
        usize::try_from(node.first_text).ok(),
        out,
    )
}

/// Draws sequence `seq` of pack `pack_index` with its origin at `at` under
/// `parent` (a node's own sequence, or one the menu code makes at a
/// position, `CreateSequence` 0x14013a320). Text layers anchor
/// `first_text + k` for the k-th one (`None`: a slot for the caller's own
/// text).
#[allow(clippy::too_many_arguments)]
pub fn draw_sequence(
    file: &L2d,
    pack_index: usize,
    seq: usize,
    at: [f32; 2],
    parent: &Block,
    look: &NodeLook,
    clock: &Clock,
    first_text: Option<usize>,
    out: &mut Drawn,
) -> Option<Block> {
    let pack = file.packs.get(pack_index)?;
    let anim = pack.anim(seq, clock.anim)?;
    let layers = pack.layers_of(anim);
    let t = clock.time;
    let (root, rest) = layers.split_first()?;
    let local = layer_local(pack, root, t);
    // The root layer: the node's scale on its position, its rotation and
    // scale on the matrix, its offset, then the parent's block.
    let p0 = [
        look.scale[0] * local.p[0] + at[0] + look.shift[0],
        look.scale[1] * local.p[1] + at[1] + look.shift[1],
    ];
    let m0 = mul(
        rot_z(look.rotate),
        mul(local.m, [[look.scale[0], 0.], [0., look.scale[1]]]),
    );
    let mut block = Block {
        m: mul(parent.m, m0),
        p: parent.apply(p0),
        c: std::array::from_fn(|i| local.c[i] * look.color[i] * parent.c[i]),
    };
    if root.flags & 1 == 0 {
        block.p = block.p.map(f32::floor);
    }
    let root_shown = visible(pack.keys_of(root, channel::VISIBLE), t) && !root.hidden();
    let mut text = 0usize;
    for layer in std::iter::once(root).chain(rest) {
        let is_root = std::ptr::eq(layer, root);
        let (m, p, c) = if is_root {
            (block.m, block.p, block.c)
        } else {
            let l = layer_local(pack, layer, t);
            let mut p = block.apply(l.p);
            if layer.flags & 1 == 0 {
                p = p.map(f32::floor);
            }
            (
                mul(block.m, l.m),
                p,
                std::array::from_fn(|i| l.c[i] * block.c[i]),
            )
        };
        let shown =
            root_shown && !layer.hidden() && visible(pack.keys_of(layer, channel::VISIBLE), t);
        match layer.kind() {
            1 if shown => {
                let Some(group) = usize::try_from(layer.group)
                    .ok()
                    .and_then(|g| pack.groups.get(g))
                else {
                    continue;
                };
                let blend = match layer.blend {
                    1 => 1,
                    2 => 2,
                    _ => 0,
                };
                let first = usize::from(group.first);
                for part in pack.parts.iter().skip(first).take(usize::from(group.parts)) {
                    let Some(sprite) = pack.sprites.get(usize::from(part.sprite)) else {
                        continue;
                    };
                    let [x0, y0, x1, y1] = part.rect.map(f32::from);
                    let at = |v: [f32; 2]| {
                        [
                            m[0][0] * v[0] + m[0][1] * v[1] + p[0],
                            m[1][0] * v[0] + m[1][1] * v[1] + p[1],
                        ]
                    };
                    let colors = sprite.colors.map(|s| {
                        [
                            (f32::from(s[0]) / 128. * c[0]).min(1.),
                            (f32::from(s[1]) / 128. * c[1]).min(1.),
                            (f32::from(s[2]) / 128. * c[2]).min(1.),
                            (f32::from(s[3]) / 128. * c[3]).min(1.),
                        ]
                    });
                    out.quads.push(DrawQuad {
                        pack: pack_index,
                        corners: [at([x0, y0]), at([x1, y0]), at([x0, y1]), at([x1, y1])],
                        uv: sprite.uv.map(i32::from),
                        colors,
                        blend,
                    });
                }
            }
            2 => {
                if shown {
                    out.texts.push(DrawText {
                        slot: first_text.map(|f| f + text),
                        layer: text,
                        at: p,
                        scale: [m[0][0].hypot(m[1][0]), m[0][1].hypot(m[1][1])],
                        color: c,
                    });
                }
                text += 1;
            }
            _ => {}
        }
    }
    Some(block)
}

/// The block node `index`'s children compose under: its ancestors and
/// itself, each in its still state (anim 0, frame 0), from the layout.
pub fn node_block(file: &L2d, layout: &Layout, index: usize) -> Block {
    let nodes = file.nodes_of(layout);
    let mut chain = vec![index];
    while let Some(&last) = chain.last()
        && let Some(parent) = nodes.get(last).and_then(|n| usize::try_from(n.parent).ok())
        && chain.len() <= nodes.len()
    {
        chain.push(parent);
    }
    let mut block = Block::at(f32::from(layout.x), f32::from(layout.y));
    let mut scratch = Drawn::default();
    for &i in chain.iter().rev() {
        if let Some(b) = draw_node(
            file,
            layout,
            i,
            &block,
            &NodeLook::default(),
            &Clock::default(),
            &mut scratch,
        ) {
            block = b;
        }
    }
    block
}

/// Text alignment of a slot's align byte (table 0x140249788): horizontal
/// 0 left, 1 centre, 2 right; vertical 0 top, 1 centre, 2 bottom.
pub fn alignment(align: u8) -> (u8, u8) {
    const TABLE: [u8; 9] = [0, 16, 32, 1, 17, 33, 2, 18, 34];
    let code = TABLE.get(usize::from(align & 0x0f)).copied().unwrap_or(0);
    (code & 3, code >> 4)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l2d;

    fn key(frame: f32, value: f32, mode: u8, params: [u8; 3]) -> Key {
        Key {
            frame,
            value: value.to_bits(),
            mode,
            params,
        }
    }

    #[test]
    fn keys_interpolate_by_the_later_keys_mode() {
        let keys = [key(0., 0., 0, [0; 3]), key(10., 10., 0, [0; 3])];
        assert_eq!(sample(&keys, channel::X, 5., 0.), 5.);
        assert_eq!(sample(&keys, channel::X, 20., 0.), 10.);
        // Hold.
        let keys = [key(0., 0., 0, [0; 3]), key(10., 10., 0xc0, [0; 3])];
        assert_eq!(sample(&keys, channel::X, 9., 0.), 0.);
        // The finger's bob: a wave of one half cycle, amplitude 6.
        let keys = [key(0., 0., 0, [0; 3]), key(50., 0., 0x80, [1, 6, 6])];
        assert!((sample(&keys, channel::OFFSET_X, 25., 0.) - 6.).abs() < 1e-4);
        // Bezier with a = 0, b = 1 eases in and out symmetrically.
        let keys = [key(0., 0., 0, [0; 3]), key(10., 1., 0x40, [0, 0, 100])];
        assert!((sample(&keys, channel::SCALE_Y, 5., 0.) - 0.5).abs() < 1e-4);
        // Before the first key: from the default at frame 0.
        let keys = [key(10., 3., 0, [0; 3])];
        assert_eq!(sample(&keys, channel::SCALE_X, 5., 1.), 2.);
    }

    #[test]
    fn colours_scale_rgb_by_two_and_alpha_by_one() {
        let c = |frame: f32, bytes: [u8; 4]| Key {
            frame,
            value: u32::from_le_bytes(bytes),
            mode: 0,
            params: [0; 3],
        };
        let keys = [
            c(0., [0x80, 0x80, 0x80, 0xc0]),
            c(30., [0x80, 0x80, 0x80, 0x80]),
        ];
        let got = sample_color(&keys, 15.);
        assert!((got[0] - 256. / 255.).abs() < 1e-4);
        assert!((got[3] - 160. / 255.).abs() < 1e-4);
    }

    #[test]
    fn visibility_is_a_step_with_zero_shown() {
        let v = |frame: f32, value: u32| Key {
            frame,
            value,
            mode: 0,
            params: [0; 3],
        };
        let keys = [v(0., 0), v(1., 1), v(2., 1)];
        assert!(visible(&keys, 0.5));
        assert!(!visible(&keys, 1.));
        assert!(visible(&[], 3.));
    }

    #[test]
    fn clocks_hold_loop_and_count_down() {
        let anim = |loop_count| Anim {
            end: 10,
            loop_start: 4,
            first_layer: 0,
            loop_count,
            layers: 0,
        };
        let once = anim(1);
        let mut c = Clock::start(0, Some(&once));
        for _ in 0..15 {
            c.step(&once);
        }
        assert_eq!(c.time, 10.);
        assert!(c.finished(&once));
        let forever = anim(0);
        let mut c = Clock::start(0, Some(&forever));
        for _ in 0..12 {
            c.step(&forever);
        }
        // 12 -> fmod(2, 6) + 4.
        assert_eq!(c.time, 6.);
    }

    #[test]
    fn a_node_draws_its_group_where_its_keys_and_parents_put_it() {
        let file = l2d::read(&l2d::tests::synthetic()).unwrap();
        let layout = *file.layout(50).unwrap();
        // Layer 1 starts hidden (type bit 7): nothing drawn, but the root
        // block composes: node (100, -20) + layout (5, 6) + x key at 15.
        let mut out = Drawn::default();
        let clock = Clock {
            anim: 0,
            time: 15.,
            loops_left: 0,
        };
        let block = draw_node(
            &file,
            &layout,
            0,
            &Block::at(5., 6.),
            &NodeLook::default(),
            &clock,
            &mut out,
        )
        .unwrap();
        assert_eq!(block.p, [110., -14.]);
        assert!(out.quads.is_empty());
        // Unhidden, the part's rect draws around the root's position.
        let mut file = file;
        file.packs[0].layers[1].kind = 1;
        let mut out = Drawn::default();
        draw_node(
            &file,
            &layout,
            0,
            &Block::at(5., 6.),
            &NodeLook::default(),
            &clock,
            &mut out,
        );
        let q = out.quads[0];
        assert_eq!(q.corners[0], [106., -22.]);
        assert_eq!(q.corners[3], [114., -6.]);
        assert_eq!(q.uv, [2, 4, 10, 20]);
        assert_eq!(q.colors[0], [1., 1., 1., 1.]);
        assert_eq!(q.blend, 1);
    }

    #[test]
    fn the_align_byte_picks_both_axes() {
        assert_eq!(alignment(3), (1, 0));
        assert_eq!(alignment(4), (1, 1));
        assert_eq!(alignment(6), (2, 0));
    }
}
