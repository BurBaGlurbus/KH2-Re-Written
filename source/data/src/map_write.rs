//! Writing a room's map archive parts from triangles (Mythril Studio's map
//! maker): the map model (`room_geometry` reads it), its texture bank
//! (`model_texture`), the draw octree (DOCT), the collision octrees (COCT:
//! `room_collision`, for the body, the camera and the light floor), the
//! type-14 environment record and the type-21 table of map objects.
//! [rewrite design; the format rules are OpenKH's]
//!
//! Follows OpenKH at commit 2fc6c2c4a9783a7ab0124e2a82cd71fcbae4404b
//! (Apache-2.0, see NOTICE): OpenKh.Command.MapGen (MapBuilder.cs,
//! MapVifPacketBuilder.cs, FlattenCollisionBuilder.cs, DoctDummyBuilder.cs),
//! OpenKh.Kh2 ModelBackground.cs, ModelTexture.cs (the Build path), Coct.cs,
//! Doct.cs and Models/BobDescriptor.cs. As in MapGen, the model's vertices are
//! the scene's (y up) and the octrees' are the engine's (x, −y, −z); every
//! triangle is its own strip; textures are 8-bit indexed, uploaded as 32-bit.
//! Past MapGen: the model is cut into cells, one rendering group and one
//! DOCT entry each under a tree of boxes (`draw_tree`), so a room is drawn
//! cell by cell; a picture larger or richer than the indexed one can carry
//! goes beside the map as an HD picture (`hd`, `dds`); the room's
//! navigation map is drawn from its floors (`radar`).

/// A triangle of the map, in scene coordinates (y up, as a glTF has them).
#[derive(Clone, Debug, PartialEq)]
pub struct Triangle {
    pub corners: [[f32; 3]; 3],
    /// Texture coordinates, the picture's top left at 0, 0.
    pub uvs: [[f32; 2]; 3],
    /// Vertex colours, 128 = full (the PS2's scale; up to 255 brightens).
    pub colours: [[u8; 4]; 3],
    /// Index into the texture list.
    pub texture: usize,
    /// The background group it is drawn with (0 to 63): the room's script
    /// and its zones show and hide a group (`chunk_visible`).
    pub group: u8,
    /// The scroll record that moves its picture, from 1 (0: none; at most
    /// 31, `Moving::scrolls`).
    pub scroll: u8,
    /// Drawn from its front only (counter clockwise seen from the front,
    /// as glTF winds it): its chunk's descriptor has `ONE_SIDED` set.
    pub one_sided: bool,
    /// Its picture is drawn texel by texel, not smoothed (pixel art): its
    /// chunk's descriptor has `SHARP` set.
    pub sharp: bool,
}

/// A chunk descriptor's flags 1 bit (bytes 6 and 7) that the rewrite's
/// own maps set on a chunk drawn from its front only: the game's own maps
/// have only 0 and 1 there and are drawn from both sides.
/// [rewrite design: the original draws every map chunk from both sides]
pub const ONE_SIDED: u16 = 0x8000;

/// The most pictures a map's textures name with a byte each, as the game's
/// own maps do. A rewrite map with more pictures (a whole Source map has
/// several hundred) names each with two bytes, and a reader tells by the
/// picture count.
/// [rewrite design: the original's table is a byte a texture, 256 pictures at most]
pub const WIDE_PICTURES: usize = 256;

/// A chunk descriptor's flags 1 bit that the rewrite's own maps set on a
/// chunk whose picture is drawn texel by texel (the nearest texel, as
/// pixel art asks), where the game's own maps smooth every picture.
/// [rewrite design: the original smooths every map picture]
pub const SHARP: u16 = 0x4000;

/// A picture for the map: straight RGBA, any size (it is fitted to a power
/// of two between 128 and 512 texels a side).
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

/// A chunk's drawing: whether it blends, and its texture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    pub texture: usize,
    pub alpha: bool,
}

/// MapVifPacketBuilder: VIF code of one packet (triangles of ≤ 70 corners
/// and ≤ 70 distinct positions), with its first DMA tag's quadword count.
fn vif_packet(triangles: &[&Triangle]) -> (Vec<u8>, u16) {
    let mut coords: Vec<[f32; 3]> = Vec::new();
    let mut corners = Vec::new();
    for t in triangles {
        for k in 0..3 {
            let p = t.corners[k];
            let i = coords.iter().position(|c| *c == p).unwrap_or_else(|| {
                coords.push(p);
                coords.len() - 1
            });
            // Each triangle is a strip of three: two starts, then a draw.
            let flag = if k < 2 { 0x10u8 } else { 0x20 };
            corners.push((t.uvs[k], t.colours[k], i as u8, flag));
        }
    }
    let large = corners.len() as u32;
    let small = coords.len() as u32;
    let (off_idx, off_clr) = (4u32, 4 + large);
    let off_pos = off_clr + large;
    let mut out: Vec<u8> = Vec::new();
    let w = |out: &mut Vec<u8>, v: u32| out.extend(v.to_le_bytes());
    let align = |out: &mut Vec<u8>| {
        while !out.len().is_multiple_of(4) {
            out.push(0);
        }
    };
    // Header: unpack V4-32 of four quadwords.
    w(&mut out, 0x0100_0101);
    w(&mut out, 0x6C00_8000 | (4 << 16));
    for v in [
        0, 0, 0, 0, large, off_idx, 0, 0, large, off_clr, 0, 0, small, off_pos, 0, 0,
    ] {
        w(&mut out, v);
    }
    // Texture coordinates: V2-16, 4096 = 1.0.
    w(&mut out, 0x0100_0101);
    w(&mut out, 0x6500_8000 | off_idx | (large << 16));
    let fixed = |v: f32| ((v * 4096.).round().clamp(-32768., 32767.) as i16).to_le_bytes();
    for (uv, ..) in &corners {
        out.extend(fixed(uv[0]));
        out.extend(fixed(uv[1]));
    }
    align(&mut out);
    // Position indices into lane z: S-8 under mask 3 3 0 3.
    w(&mut out, 0x2000_0000);
    w(&mut out, 0xcfcf_cfcf);
    w(&mut out, 0x0100_0101);
    w(&mut out, 0x7200_C000 | off_idx | (large << 16));
    out.extend(corners.iter().map(|c| c.2));
    align(&mut out);
    // Strip flags into lane w: S-8 under mask 3 3 3 0.
    w(&mut out, 0x2000_0000);
    w(&mut out, 0x3f3f_3f3f);
    w(&mut out, 0x0100_0101);
    w(&mut out, 0x7200_C000 | off_idx | (large << 16));
    out.extend(corners.iter().map(|c| c.3));
    align(&mut out);
    // Vertex colours: V4-8.
    w(&mut out, 0x0100_0101);
    w(&mut out, 0x6E00_C000 | off_clr | (large << 16));
    for c in &corners {
        out.extend(c.1);
    }
    align(&mut out);
    // Positions: V3-32, lane w from the column register (1.0).
    w(&mut out, 0x3100_0000);
    for _ in 0..4 {
        w(&mut out, 0x3f80_0000);
    }
    w(&mut out, 0x2000_0000);
    w(&mut out, 0x8080_8080);
    w(&mut out, 0x0100_0101);
    w(&mut out, 0x7800_8000 | off_pos | (small << 16));
    for p in &coords {
        for v in p {
            out.extend(v.to_le_bytes());
        }
    }
    // MSCNT.
    w(&mut out, 0x1700_0000);
    // Align to 16 plus 8 (the first tag's own 8 bytes of VIF code, then
    // whole quadwords); the RET tag's last 8 bytes follow.
    while out.len() % 16 != 8 {
        out.push(0);
    }
    let qwc = (out.len() / 16) as u16;
    out.extend([0; 8]);
    (out, qwc)
}

/// Splits triangles into packets a VU can take (MapBuilder's 71 limit).
fn packets<'a>(triangles: &[&'a Triangle]) -> Vec<Vec<&'a Triangle>> {
    let mut out: Vec<Vec<&Triangle>> = Vec::new();
    let mut current: Vec<&Triangle> = Vec::new();
    let mut coords: Vec<[f32; 3]> = Vec::new();
    for &t in triangles {
        let fresh = t.corners.iter().filter(|p| !coords.contains(p)).count();
        if current.len() * 3 + 3 >= 71 || coords.len() + fresh >= 71 {
            out.push(std::mem::take(&mut current));
            coords.clear();
        }
        for p in t.corners {
            if !coords.contains(&p) {
                coords.push(p);
            }
        }
        current.push(t);
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

/// A node of the draw tree: its box (scene space: lowest corner, highest
/// corner), its children, and the cells it holds itself (a leaf's one).
#[derive(Clone, Debug, PartialEq)]
pub struct DrawNode {
    pub bounds: [f32; 6],
    pub children: Vec<usize>,
    pub cells: std::ops::Range<usize>,
}

/// The triangles cut into cells for drawing: each cell's triangles (by
/// index) and the tree of boxes over them, the root first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawTree {
    pub nodes: Vec<DrawNode>,
    pub cells: Vec<Vec<usize>>,
    /// Each cell's background group (a cell holds triangles of one group).
    pub groups: Vec<u8>,
}

/// A cell holds at most this many triangles (a few packets), unless it is
/// already this small a side.
const CELL_TRIANGLES: usize = 96;
const CELL_SIDE: f32 = 200.;

/// The draw tree of the triangles: cut apart by background group, then in
/// two along the longest side, at the middle triangle, until a cell is
/// small. The game draws a cell when its box (and its parents') is in view
/// and its group is shown, so a room is no longer drawn whole from
/// everywhere.
pub fn draw_tree(triangles: &[Triangle]) -> DrawTree {
    fn bounds(triangles: &[Triangle], of: &[usize]) -> [f32; 6] {
        let mut b = [f32::MAX, f32::MAX, f32::MAX, f32::MIN, f32::MIN, f32::MIN];
        for &i in of {
            for c in triangles[i].corners {
                for k in 0..3 {
                    b[k] = b[k].min(c[k]);
                    b[k + 3] = b[k + 3].max(c[k]);
                }
            }
        }
        b
    }
    fn cut(triangles: &[Triangle], mut of: Vec<usize>, tree: &mut DrawTree) -> usize {
        let b = bounds(triangles, &of);
        let at = tree.nodes.len();
        tree.nodes.push(DrawNode {
            bounds: b,
            children: Vec::new(),
            cells: 0..0,
        });
        // Groups apart first: a cell is shown and hidden whole.
        let mut groups: Vec<u8> = of.iter().map(|&i| triangles[i].group).collect();
        groups.sort_unstable();
        groups.dedup();
        let side = |k: usize| b[k + 3] - b[k];
        let k = (0..3)
            .max_by(|&x, &y| side(x).total_cmp(&side(y)))
            .unwrap_or(0);
        if groups.len() == 1 && (of.len() <= CELL_TRIANGLES || side(k) <= CELL_SIDE) {
            tree.cells.push(of);
            tree.groups.push(groups[0]);
            tree.nodes[at].cells = tree.cells.len() - 1..tree.cells.len();
            return at;
        }
        let right = if groups.len() > 1 {
            let from = groups[groups.len() / 2];
            let (left, right): (Vec<usize>, Vec<usize>) =
                of.iter().copied().partition(|&i| triangles[i].group < from);
            of = left;
            right
        } else {
            let middle = |i: usize| triangles[i].corners.iter().map(|c| c[k]).sum::<f32>();
            of.sort_by(|&x, &y| middle(x).total_cmp(&middle(y)));
            of.split_off(of.len() / 2)
        };
        let children = vec![cut(triangles, of, tree), cut(triangles, right, tree)];
        tree.nodes[at].children = children;
        at
    }
    let mut tree = DrawTree::default();
    if !triangles.is_empty() {
        cut(triangles, (0..triangles.len()).collect(), &mut tree);
    }
    tree
}

/// Model.Write + ModelBackground.InternalWrite: the type-2 map model of the
/// triangles, one chunk per packet; each cell (`draw_tree`) is a rendering
/// group, its chunks grouped by texture. `looks[i]` is texture i's. An
/// error when the model has more chunks or groups than the file can count.
pub fn model(
    triangles: &[Triangle],
    looks: &[Look],
    texture_count: u16,
    cells: &[Vec<usize>],
) -> Result<Vec<u8>, String> {
    struct Chunk {
        vif: Vec<u8>,
        qwc: u16,
        look: Look,
        scroll: u8,
        one_sided: bool,
        sharp: bool,
        polygons: i16,
    }
    let mut chunks = Vec::new();
    let mut groups: Vec<Vec<u16>> = Vec::new();
    for cell in cells {
        let mut group = Vec::new();
        for look in looks {
            let of_look: Vec<&Triangle> = cell
                .iter()
                .filter_map(|&i| triangles.get(i))
                .filter(|t| t.texture == look.texture)
                .collect();
            // (A chunk moves whole: one scroll record a chunk; it is drawn
            // from one side or both, and its picture smoothed or not.)
            let mut kinds: Vec<(u8, bool, bool)> = of_look
                .iter()
                .map(|t| (t.scroll & 0x1f, t.one_sided, t.sharp))
                .collect();
            kinds.sort_unstable();
            kinds.dedup();
            for (scroll, one_sided, sharp) in kinds {
                let mine: Vec<&Triangle> = of_look
                    .iter()
                    .copied()
                    .filter(|t| {
                        t.scroll & 0x1f == scroll && t.one_sided == one_sided && t.sharp == sharp
                    })
                    .collect();
                for p in packets(&mine) {
                    let (vif, qwc) = vif_packet(&p);
                    group.push(chunks.len() as u16);
                    chunks.push(Chunk {
                        vif,
                        qwc,
                        look: *look,
                        scroll,
                        one_sided,
                        sharp,
                        polygons: p.len() as i16,
                    });
                }
            }
        }
        groups.push(group);
    }
    if chunks.len() > 0xfffe || groups.len() > 0xffff {
        return Err(format!(
            "the room is drawn in {} pieces and a map holds 65534: it has too many triangles ({})",
            chunks.len(),
            triangles.len()
        ));
    }
    let mut body: Vec<u8> = Vec::new();
    let w32 = |out: &mut Vec<u8>, v: u32| out.extend(v.to_le_bytes());
    let w16 = |out: &mut Vec<u8>, v: u16| out.extend(v.to_le_bytes());
    // Header (filled again at the end).
    body.resize(32, 0);
    let descriptors = body.len();
    body.resize(descriptors + chunks.len() * 16, 0);
    // The rendering groups: where each one's list is, then the lists (a
    // group's chunks, ended by 0xffff).
    let group_table = body.len();
    body.resize(group_table + groups.len() * 4, 0);
    for (g, list) in groups.iter().enumerate() {
        let at = (body.len() as u32).to_le_bytes();
        body[group_table + g * 4..group_table + g * 4 + 4].copy_from_slice(&at);
        for &c in list {
            w16(&mut body, c);
        }
        w16(&mut body, 0xffff);
    }
    // The DMA chain remap table: identity.
    while !body.len().is_multiple_of(4) {
        body.push(0);
    }
    let remap = body.len();
    w32(&mut body, (remap + 4) as u32);
    for i in 0..chunks.len() {
        w16(&mut body, i as u16);
    }
    w16(&mut body, 0xffff);
    while !body.len().is_multiple_of(16) {
        body.push(0);
    }
    let mut tags = Vec::new();
    for c in &chunks {
        tags.push(body.len());
        // A CNT tag over the packet, then a RET tag with no data.
        w16(&mut body, c.qwc);
        w16(&mut body, 1 << 12);
        w32(&mut body, 0);
        body.extend(&c.vif[..8 + c.qwc as usize * 16]);
        w16(&mut body, 0);
        w16(&mut body, 6 << 12);
        w32(&mut body, 0);
        body.extend(&c.vif[8 + c.qwc as usize * 16..]);
    }
    while !body.len().is_multiple_of(0x80) {
        body.push(0);
    }
    for (i, c) in chunks.iter().enumerate() {
        let at = descriptors + i * 16;
        let mut d = Vec::with_capacity(16);
        w32(&mut d, tags[i] as u32);
        d.extend((c.look.texture as i16).to_le_bytes());
        w16(
            &mut d,
            if c.one_sided { ONE_SIDED } else { 0 } | if c.sharp { SHARP } else { 0 },
        ); // flags 1
        d.extend(16i16.to_le_bytes()); // priority
        d.extend(i16::from(c.look.alpha).to_le_bytes()); // transparency
        // Flags 2: the scroll record + 1 in bits 1 to 5, shadows on, no
        // add or subtract.
        d.push(c.scroll << 1);
        // Flags 3: draw priority 16, multi, alpha.
        d.push((16 << 2) | 0x02 | u8::from(c.look.alpha));
        d.extend(c.polygons.to_le_bytes());
        body[at..at + 16].copy_from_slice(&d);
    }
    let mut header = Vec::with_capacity(32);
    w32(&mut header, 2); // background
    w32(&mut header, 0); // field
    w32(&mut header, 0); // attribute
    w32(&mut header, 0); // no next model
    w16(&mut header, chunks.len() as u16);
    w16(&mut header, 0); // shadows
    w16(&mut header, texture_count);
    w16(&mut header, groups.len() as u16); // rendering groups
    w32(&mut header, group_table as u32);
    w32(&mut header, remap as u32);
    body[..32].copy_from_slice(&header);
    let mut out = vec![0u8; 0x90];
    out.extend(body);
    Ok(out)
}

/// The picture fitted to a power of two from 128 to 512 a side.
fn fitted(p: &Picture) -> Picture {
    let side = |v: usize| v.clamp(128, 512).next_power_of_two().min(512);
    let (w, h) = (side(p.width.max(1)), side(p.height.max(1)));
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let sx = (x * p.width.max(1) / w).min(p.width.saturating_sub(1));
            let sy = (y * p.height.max(1) / h).min(p.height.saturating_sub(1));
            let at = (sy * p.width + sx) * 4;
            rgba.extend(p.rgba.get(at..at + 4).unwrap_or(&[255, 255, 255, 255]));
        }
    }
    Picture {
        width: w,
        height: h,
        rgba,
    }
}

/// A 256-colour palette by median cut, and each texel's index in it.
fn indexed(p: &Picture) -> (Vec<[u8; 4]>, Vec<u8>) {
    let texels: Vec<[u8; 4]> = p
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| [c[0], c[1], c[2], c[3]])
        .collect();
    let mut unique = texels.clone();
    unique.sort_unstable();
    unique.dedup();
    let palette: Vec<[u8; 4]> = if unique.len() <= 256 {
        unique
    } else {
        // Each box's channel ranges, worked out once as the box is made
        // (not again for every cut: a large picture took seconds).
        let ranges = |b: &[[u8; 4]]| -> [u8; 4] {
            std::array::from_fn(|ch| {
                let lo = b.iter().map(|c| c[ch]).min().unwrap_or(0);
                let hi = b.iter().map(|c| c[ch]).max().unwrap_or(0);
                hi - lo
            })
        };
        let mut boxes: Vec<Vec<[u8; 4]>> = vec![texels.clone()];
        let mut box_ranges: Vec<[u8; 4]> = vec![ranges(&texels)];
        while boxes.len() < 256 {
            // The box with the widest channel range is cut at its median.
            let mut best = None;
            for (i, (b, r)) in boxes.iter().zip(&box_ranges).enumerate() {
                if b.len() < 2 {
                    continue;
                }
                for (ch, &range) in r.iter().enumerate() {
                    if range > 0 && best.is_none_or(|(_, _, r)| range > r) {
                        best = Some((i, ch, range));
                    }
                }
            }
            let Some((i, ch, _)) = best else { break };
            let mut b = boxes.swap_remove(i);
            box_ranges.swap_remove(i);
            b.sort_unstable_by_key(|c| c[ch]);
            let rest = b.split_off(b.len() / 2);
            box_ranges.push(ranges(&b));
            box_ranges.push(ranges(&rest));
            boxes.push(b);
            boxes.push(rest);
        }
        boxes
            .iter()
            .filter(|b| !b.is_empty())
            .map(|b| {
                let n = b.len() as u32;
                std::array::from_fn(|ch| {
                    (b.iter().map(|c| u32::from(c[ch])).sum::<u32>() / n) as u8
                })
            })
            .collect()
    };
    let mut cache = std::collections::HashMap::new();
    let indices = texels
        .iter()
        .map(|c| {
            *cache.entry(*c).or_insert_with(|| {
                let dist = |q: &[u8; 4]| {
                    (0..4)
                        .map(|k| (i32::from(c[k]) - i32::from(q[k])).pow(2))
                        .sum::<i32>()
                };
                palette
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, q)| dist(q))
                    .map_or(0, |(i, _)| i as u8)
            })
        })
        .collect();
    (palette, indices)
}

/// ModelTexture.GetClutPointer.
fn clut_index(index: usize, cbp: usize, csa: usize) -> usize {
    (index & 7)
        + (index & 8) * 8
        + (index & 16) / 2
        + (index & !31) * 4
        + (cbp & 7) * 4
        + (cbp & 8) * 128
        + (cbp & 16) * 2
        + (cbp & !31) * 64
        + (csa & 1) * 8
        + (csa & 14) * 64
}

/// `p` at `width` by `height` texels (the nearest texel of each).
fn sized(p: &Picture, width: usize, height: usize) -> Picture {
    let mut rgba = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            let sx = (x * p.width.max(1) / width).min(p.width.saturating_sub(1));
            let sy = (y * p.height.max(1) / height).min(p.height.saturating_sub(1));
            let at = (sy * p.width + sx) * 4;
            rgba.extend(p.rgba.get(at..at + 4).unwrap_or(&[255, 255, 255, 255]));
        }
    }
    Picture {
        width,
        height,
        rgba,
    }
}

/// Pictures shown one after another in place of picture `picture` (its
/// own first), each for `ticks` sixtieths of a second, over and over.
#[derive(Clone, Debug, PartialEq)]
pub struct Frames {
    pub picture: usize,
    pub images: Vec<Picture>,
    pub ticks: u16,
}

/// A scroll's speed (`UVSC`) for one texel a second (OpenKH: 6,400,000
/// scrolls 32 texels a second).
const SCROLL_PER_TEXEL: f32 = 200_000.;

/// The most pictures one picture is animated with (its own and 63 more:
/// the game reads at most 64 sprites a `TEXA`).
pub const FRAMES_MOST: usize = 63;

/// What moves a map's pictures (the texture bank's footer).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Moving {
    /// The scroll records: a triangle's `scroll` i + 1 slides its picture
    /// by record i's texels a second, across and down (`UVSC`; at most 31).
    pub scrolls: Vec<[f32; 2]>,
    /// The animated pictures (`TEXA`).
    pub frames: Vec<Frames>,
}

/// The size picture `p` has as a map texture.
pub fn texture_size(p: &Picture) -> [usize; 2] {
    let f = |v: usize| v.clamp(128, 512).next_power_of_two().min(512);
    [f(p.width.max(1)), f(p.height.max(1))]
}

/// A `TEXA` chunk's body: the picture `env`'s whole face (`width` by
/// `height`) swapped for each of `sprites` (8-bit indices into its
/// palette) in turn, `ticks` each, then from the first again. The layout
/// is the game's own (`visual::room::Texa`): twelve words (0x1C, the
/// picture, 0, bits a texel, the asked numbers' range, animations,
/// sprites, the corner, the size), the offsets of the number table, the
/// animations' table and the sprites, and the default animation; then the
/// number table, the animations' first records, the 8-byte records
/// (control, shortest and longest time, sprite; control 2 jumps back) and
/// the sprites.
fn texa(env: usize, width: usize, height: usize, sprites: &[Vec<u8>], ticks: u16) -> Vec<u8> {
    let mut out = Vec::new();
    let w16 = |out: &mut Vec<u8>, v: u16| out.extend(v.to_le_bytes());
    let w32 = |out: &mut Vec<u8>, v: u32| out.extend(v.to_le_bytes());
    let (slots, animations, records) = (40u32, 44u32, 48u32);
    let images = (records as usize + (sprites.len() + 1) * 8).next_multiple_of(16);
    for v in [
        0x1c,
        env as u16,
        0,
        8,
        0,
        0,
        1,
        sprites.len() as u16,
        0,
        0,
        width as u16,
        height as u16,
    ] {
        w16(&mut out, v);
    }
    for v in [slots, animations, images as u32, 0] {
        w32(&mut out, v);
    }
    w16(&mut out, 1); // number 0 asks for animation 0
    w16(&mut out, 0);
    w32(&mut out, records);
    for i in 0..sprites.len() {
        for v in [0, ticks.max(1), ticks.max(1), i as u16] {
            w16(&mut out, v);
        }
    }
    // Back to the first record.
    w16(&mut out, ((-(sprites.len() as i16)) << 4 | 2) as u16);
    for _ in 0..3 {
        w16(&mut out, 0);
    }
    out.resize(images, 0);
    for s in sprites {
        out.extend(s);
    }
    while !out.len().is_multiple_of(16) {
        out.push(0);
    }
    out
}

/// Whether a picture has see-through texels (it then draws blended).
pub fn has_alpha(p: &Picture) -> bool {
    p.rgba.as_chunks::<4>().0.iter().any(|c| c[3] < 250)
}

/// ModelTexture(Build).Write: every picture 8-bit indexed with its own
/// palette, repeating both ways, uploaded at 0x3000 with palettes at 0x2C00;
/// then the footer that moves them (`moving`: an animated picture's frames
/// share its palette).
pub fn textures(pictures: &[Picture], moving: &Moving) -> Vec<u8> {
    const CLUT_BASE: u64 = 0x2C00;
    const TEX_BASE: u64 = 0x3000;
    let mut picture_data = Vec::new();
    let mut palette = Vec::<u8>::new();
    let mut transfers = Vec::new(); // (dbw, rrw, rrh, qwc, relative offset)
    let mut environments = Vec::new(); // (tex0, clamp)
    let mut footer: Vec<(usize, Vec<u8>)> = Vec::new();
    for (i, p) in pictures.iter().enumerate() {
        let p = fitted(p);
        // An animated picture and its frames as one tall picture, so they
        // share a palette.
        let frames = moving
            .frames
            .iter()
            .find(|f| f.picture == i && !f.images.is_empty());
        let (colours, mut indices) = match frames {
            Some(f) => {
                let mut all = p.clone();
                for image in f.images.iter().take(FRAMES_MOST) {
                    all.rgba.extend(sized(image, p.width, p.height).rgba);
                    all.height += p.height;
                }
                indexed(&all)
            }
            None => indexed(&p),
        };
        if let Some(f) = frames {
            let sprites: Vec<Vec<u8>> = indices
                .chunks(p.width * p.height)
                .map(<[u8]>::to_vec)
                .collect();
            footer.push((i, texa(i, p.width, p.height, &sprites, f.ticks)));
            indices.truncate(p.width * p.height);
        }
        let mut clut = Vec::with_capacity(1024);
        for k in 0..256 {
            clut.extend(colours.get(k).copied().unwrap_or([0, 0, 0, 255]));
        }
        // The pixels swizzled for a 32-bit upload, as Imgd(…, true) has them.
        let imgd = crate::imgd_write::imgd(
            &crate::imgd_write::Picture {
                width: p.width,
                height: p.height,
                psm: 0x13,
                data: indices,
                clut: clut.clone(),
            },
            true,
        );
        let data = &imgd[0x40..0x40 + p.width * p.height];
        let cbp = i * 4;
        for (k, c) in clut.as_chunks::<4>().0.iter().enumerate() {
            let at = clut_index(k, cbp, 0) * 4;
            if palette.len() < at + 4 {
                palette.resize(at + 4, 0);
            }
            palette[at..at + 3].copy_from_slice(&c[..3]);
            palette[at + 3] = (u16::from(c[3]).div_ceil(2)) as u8;
        }
        transfers.push((
            (p.width / 128) as u64,
            (p.width / 2) as u64,
            (p.height / 2) as u64,
            (data.len() / 16) as u32,
            picture_data.len() as u32,
        ));
        picture_data.extend(data);
        let log2 = |v: usize| u64::from(v.trailing_zeros());
        let tex0 = TEX_BASE
            | ((p.width / 64) as u64) << 14
            | 0x13 << 20
            | log2(p.width) << 26
            | log2(p.height) << 30
            | 1 << 34
            | (CLUT_BASE + cbp as u64) << 37;
        // REPEAT both ways (MINU/MAXU kept as MapGen swaps them).
        let clamp = ((p.width - 1) as u64) << 4 | ((p.height - 1) as u64) << 24;
        environments.push((tex0, clamp));
    }
    // A whole number of 64-entry rows.
    palette.resize(palette.len().next_multiple_of(256), 0);
    let clut_qwc = (palette.len() / 16) as u32;
    let count = pictures.len();
    let header_len = 0x24usize;
    let mut out = vec![0u8; header_len];
    // Each texture's picture: a byte each as the game's own maps have
    // them, two bytes each past `WIDE_PICTURES` pictures.
    if count > WIDE_PICTURES {
        out.extend((0..count).flat_map(|i| (i as u16).to_le_bytes()));
    } else {
        out.extend((0..count).map(|i| i as u8));
    }
    while !out.len().is_multiple_of(16) {
        out.push(0);
    }
    let transfer_base = out.len();
    let w32 = |out: &mut Vec<u8>, v: u32| out.extend(v.to_le_bytes());
    let w64 = |out: &mut Vec<u8>, v: u64| out.extend(v.to_le_bytes());
    let transfer = |out: &mut Vec<u8>, bitblt: u64, trxreg: u64, qwc: u32, offset: u32| {
        for v in [
            0x1000_0006u32,
            0,
            0x1300_0000,
            0x5000_0006,
            4,
            0x1000_0000,
            0xe,
            0,
        ] {
            w32(out, v);
        }
        w64(out, bitblt);
        w64(out, 0x50);
        w64(out, 0); // TRXPOS
        w64(out, 0x51);
        w64(out, trxreg);
        w64(out, 0x52);
        w64(out, 0); // TRXDIR
        w64(out, 0x53);
        for v in [
            0x8000 | qwc,
            0x0800_0000,
            0,
            0,
            0x3000_0000 | qwc,
            offset,
            0,
            0x5000_0000 | qwc,
            0x6000_0000,
            0,
            0x1300_0000,
            0,
        ] {
            w32(out, v);
        }
    };
    // The palette's transfer, then each picture's.
    transfer(
        &mut out,
        CLUT_BASE << 32 | 1 << 48,
        64 | ((clut_qwc / 16) as u64) << 32,
        clut_qwc,
        0,
    );
    for &(dbw, rrw, rrh, qwc, offset) in &transfers {
        transfer(
            &mut out,
            TEX_BASE << 32 | dbw << 48,
            rrw | rrh << 32,
            qwc,
            offset,
        );
    }
    let environment_base = out.len();
    for &(tex0, clamp) in &environments {
        // TEX2 loads the palette (CLD 4) with PSMT8's 256 entries.
        let tex2 = (tex0 & !(0x3f << 20) & !(0x1f << 56)) | 0x13 << 20 | 4 << 61;
        for v in [
            0x0000_0000_1000_0008u64,
            0x5000_0008_1300_0000,
            0x1000_0000_0000_8007,
            0xe,
            0,
            0x3f,
            0,
            0x34,
            0,
            0x36,
            tex2,
            0x16,
            1 << 5, // TEX1: MMAG linear
            0x14,
            tex0,
            0x06,
            clamp,
            0x08,
            0x6000_0000,
            0x1300_0000,
        ] {
            w64(&mut out, v);
        }
    }
    while !out.len().is_multiple_of(0x80) {
        out.push(0);
    }
    let picture_base = out.len();
    out.extend(&picture_data);
    let palette_base = out.len();
    out.extend(&palette);
    // The footer: each animation (its body on 16 bytes), each scroll, the
    // end.
    for (_, body) in &footer {
        if !(out.len() + 8).is_multiple_of(16) {
            out.extend(b"_DMY");
            out.extend(0u32.to_le_bytes());
        }
        out.extend(b"TEXA");
        out.extend((body.len() as u32).to_le_bytes());
        out.extend(body);
    }
    for (i, speed) in moving.scrolls.iter().take(31).enumerate() {
        out.extend(b"UVSC");
        out.extend(12u32.to_le_bytes());
        out.extend((i as u32).to_le_bytes());
        for v in speed {
            out.extend((v * SCROLL_PER_TEXEL).to_le_bytes());
        }
    }
    out.extend(b"_KN5");
    let header = [
        0,
        (palette.len() / 4) as u32,
        count as u32,
        count as u32,
        header_len as u32,
        transfer_base as u32,
        environment_base as u32,
        picture_base as u32,
        palette_base as u32,
    ];
    for (i, v) in header.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
    }
    // The transfers' data pointers, made absolute.
    let add = |out: &mut Vec<u8>, at: usize, delta: usize| {
        let v = u32::from_le_bytes(out[at..at + 4].try_into().unwrap()) + delta as u32;
        out[at..at + 4].copy_from_slice(&v.to_le_bytes());
    };
    add(&mut out, transfer_base + 0x74, palette_base);
    for i in 0..count {
        add(
            &mut out,
            transfer_base + 0x90 * (1 + i) + 0x74,
            picture_base,
        );
    }
    out
}

/// Doct: the draw tree's nodes (eight child slots, the box, the range of
/// entries held) and one entry a cell (rendering group i is entry i, its
/// background group in the second byte), their boxes in the engine's space
/// (x, −y, −z).
/// A map with one cell is one node and one entry, as MapGen's
/// DoctDummyBuilder writes it, with the model's own box.
pub fn doct(tree: &DrawTree) -> Vec<u8> {
    let mut out = Vec::new();
    let w32 = |out: &mut Vec<u8>, v: u32| out.extend(v.to_le_bytes());
    let bbox = |out: &mut Vec<u8>, b: [f32; 6]| {
        for v in [b[0], -b[4], -b[5], b[3], -b[1], -b[2]] {
            out.extend(v.to_le_bytes());
        }
    };
    let cell_box = |i: usize| {
        tree.nodes
            .iter()
            .find(|n| n.children.is_empty() && n.cells.start == i)
            .map_or([0.; 6], |n| n.bounds)
    };
    let (e1, e2) = (
        (tree.nodes.len() * 48) as u32,
        (tree.cells.len() * 28) as u32,
    );
    for v in [
        0x5443_4F44,
        2,
        0,
        0,
        0x2C,
        0x2C,
        e1,
        0x2C + e1,
        e2,
        0x2C + e1 + e2,
        0,
    ] {
        w32(&mut out, v);
    }
    for n in &tree.nodes {
        for k in 0..8 {
            let child = n.children.get(k).map_or(-1, |&c| c as i16);
            out.extend(child.to_le_bytes());
        }
        bbox(&mut out, n.bounds);
        // (A node with children holds no entry of its own: 0, 0.)
        out.extend((n.cells.start as u16).to_le_bytes());
        out.extend((n.cells.end as u16).to_le_bytes());
        w32(&mut out, 0);
    }
    for i in 0..tree.cells.len() {
        // Flags: the background group's bit in the second byte.
        w32(
            &mut out,
            u32::from(tree.groups.get(i).copied().unwrap_or(0)) << 8,
        );
        bbox(&mut out, cell_box(i));
    }
    out
}

mod join;

/// A collision polygon: three engine-space corners (x, −y, −z of the scene)
/// with its surface flags, footstep sound (`ground`) and floor level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Polygon {
    pub corners: [[f32; 3]; 3],
    pub flags: u32,
    pub ground: u8,
    pub floor_level: u8,
    /// The background group it is there with (0 to 63).
    pub group: u8,
}

/// The most points and faces one collision holds (its tables number them
/// with 16 bits, the points signed).
pub const COCT_POINTS: usize = 32767;
pub const COCT_FACES: usize = 65535;

/// The engine's corners of a scene triangle.
pub fn engine(corners: [[f32; 3]; 3]) -> [[f32; 3]; 3] {
    corners.map(|[x, y, z]| [x, -y, -z])
}

/// Coct.Write with FlattenCollisionBuilder: one node; meshes of up to 64
/// polygons each, cut along the longest side; every mesh in group 0 (shown
/// when the area's background mask has bit 0). None without polygons; an
/// error (the counts, and the most a collision holds) when there are more
/// points or faces than its 16-bit tables can number, even with the flat
/// faces joined (`coct_noted`).
pub fn coct(polygons: &[Polygon]) -> Result<Option<Vec<u8>>, String> {
    coct_noted(polygons).map(|made| made.map(|(bytes, _)| bytes))
}

/// `coct`, and whether the flat faces had to be joined for it to hold them
/// (`join`): the faces before and after. Triangles are written each as its
/// own face while a collision holds them; only a room with more has its
/// flat faces joined into fewer three- and four-cornered ones.
#[allow(clippy::type_complexity)]
pub fn coct_noted(polygons: &[Polygon]) -> Result<Option<(Vec<u8>, Option<[usize; 2]>)>, String> {
    // Degenerate triangles have no plane.
    let items: Vec<(Polygon, [f32; 4])> = polygons
        .iter()
        .filter_map(|p| {
            let [a, b, c] = p.corners;
            let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let n = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            if len.is_nan() || len <= 1e-6 {
                return None;
            }
            let n = n.map(|x| x / len);
            let d = -(n[0] * a[0] + n[1] * a[1] + n[2] * a[2]);
            Some((*p, [n[0], n[1], n[2], d]))
        })
        .collect();
    if items.is_empty() {
        return Ok(None);
    }
    let [points, faces] = match coct_faces(join::plain(&items)) {
        Ok(bytes) => return Ok(Some((bytes, None))),
        Err(counts) => counts,
    };
    let joined = join::joined(&items);
    let after = joined.len();
    match coct_faces(joined) {
        Ok(bytes) => Ok(Some((bytes, Some([faces, after])))),
        Err([joined_points, joined_faces]) => Err(format!(
            "has {points} points and {faces} faces ({joined_points} and {joined_faces} with its flat faces joined); a room's collision holds {COCT_POINTS} points and {COCT_FACES} faces"
        )),
    }
}

/// The collision of these faces; its points and faces when it cannot hold
/// them.
fn coct_faces(mut items: Vec<join::Face>) -> Result<Vec<u8>, [usize; 2]> {
    let to16 = |v: f32| v.clamp(-32767., 32767.) as i16;
    let box_of = |pts: &mut dyn Iterator<Item = [f32; 3]>| {
        let mut b = [f32::MAX, f32::MAX, f32::MAX, f32::MIN, f32::MIN, f32::MIN];
        for p in pts {
            for k in 0..3 {
                b[k] = b[k].min(p[k]);
                b[k + 3] = b[k + 3].max(p[k]);
            }
        }
        b
    };
    // Cut into meshes: sort along the longest side of the whole, recursively.
    fn cut(items: &mut [join::Face], out: &mut Vec<std::ops::Range<usize>>, start: usize) {
        if items.len() <= 64 {
            out.push(start..start + items.len());
            return;
        }
        let centre = |f: &join::Face, k: usize| {
            f.corners[..f.count].iter().map(|c| c[k]).sum::<f32>() / f.count as f32
        };
        let mut lo = [f32::MAX; 3];
        let mut hi = [f32::MIN; 3];
        for f in items.iter() {
            for k in 0..3 {
                lo[k] = lo[k].min(centre(f, k));
                hi[k] = hi[k].max(centre(f, k));
            }
        }
        let k = (0..3)
            .max_by(|&a, &b| (hi[a] - lo[a]).total_cmp(&(hi[b] - lo[b])))
            .unwrap_or(0);
        items.sort_by(|a, b| centre(a, k).total_cmp(&centre(b, k)));
        let mid = items.len() / 2;
        let (left, right) = items.split_at_mut(mid);
        cut(left, out, start);
        cut(right, out, start + mid);
    }
    // Each background group's polygons in meshes of their own: a group is
    // switched mesh by mesh.
    items.sort_by_key(|f| f.like.group);
    let mut ranges = Vec::new();
    let mut from = 0;
    while from < items.len() {
        let group = items[from].like.group;
        let to = from
            + items[from..]
                .iter()
                .take_while(|f| f.like.group == group)
                .count();
        cut(&mut items[from..to], &mut ranges, from);
        from = to;
    }
    // Tables: vertices (shared), planes, boxes and flags (each kept once).
    let mut vertices: Vec<[f32; 3]> = Vec::new();
    let mut vertex_at = std::collections::HashMap::new();
    let mut planes: Vec<[f32; 4]> = Vec::new();
    let mut plane_at = std::collections::HashMap::new();
    let mut boxes: Vec<[i16; 6]> = Vec::new();
    let mut box_at = std::collections::HashMap::new();
    let mut flags: Vec<u32> = Vec::new();
    let mut records = Vec::new();
    let mut meshes = Vec::new();
    let mut whole = [i16::MAX, i16::MAX, i16::MAX, i16::MIN, i16::MIN, i16::MIN];
    for r in &ranges {
        let mut mesh_box = [i16::MAX, i16::MAX, i16::MAX, i16::MIN, i16::MIN, i16::MIN];
        let first = records.len();
        for f in &items[r.clone()] {
            let p = &f.like;
            let plane = &f.plane;
            let mut index = |vertices: &mut Vec<[f32; 3]>, c: [f32; 3]| -> i16 {
                *vertex_at.entry(c.map(f32::to_bits)).or_insert_with(|| {
                    vertices.push(c);
                    vertices.len() - 1
                }) as i16
            };
            let mut v = [-1i16; 4];
            for (k, c) in f.corners[..f.count].iter().enumerate() {
                v[k] = index(&mut vertices, *c);
            }
            // (Kept once by their numbers: a zero is a zero with either sign.)
            let plane_index = *plane_at
                .entry(plane.map(|x| (x + 0.).to_bits()))
                .or_insert_with(|| {
                    planes.push(*plane);
                    planes.len() - 1
                });
            // The polygon's box, one unit larger (MapGen's inflate).
            let b = box_of(&mut f.corners[..f.count].iter().copied());
            let b = [
                to16(b[0].floor()) - 1,
                to16(b[1].floor()) - 1,
                to16(b[2].floor()) - 1,
                to16(b[3].ceil()) + 1,
                to16(b[4].ceil()) + 1,
                to16(b[5].ceil()) + 1,
            ];
            for k in 0..3 {
                mesh_box[k] = mesh_box[k].min(b[k]);
                mesh_box[k + 3] = mesh_box[k + 3].max(b[k + 3]);
            }
            let box_index = *box_at.entry(b).or_insert_with(|| {
                boxes.push(b);
                boxes.len() - 1
            });
            let flag_index = flags.iter().position(|&x| x == p.flags).unwrap_or_else(|| {
                flags.push(p.flags);
                flags.len() - 1
            });
            records.push((
                p.ground,
                p.floor_level,
                v,
                plane_index as i16,
                box_index as i16,
                flag_index as i16,
            ));
        }
        for k in 0..3 {
            whole[k] = whole[k].min(mesh_box[k]);
            whole[k + 3] = whole[k + 3].max(mesh_box[k + 3]);
        }
        meshes.push((
            mesh_box,
            first as u16,
            records.len() as u16,
            items[r.start].like.group,
        ));
    }
    if vertices.len() > COCT_POINTS || records.len() > COCT_FACES || meshes.len() > COCT_FACES {
        return Err([vertices.len(), records.len()]);
    }
    // Header then the eight tables (Coct.Write's alignments).
    let sizes = [
        80,
        32,
        meshes.len() * 20,
        records.len() * 16,
        vertices.len() * 16,
        planes.len() * 16,
        boxes.len() * 12,
        flags.len() * 4,
    ];
    let aligns = [1usize, 16, 16, 4, 16, 16, 16, 4];
    let mut spans = Vec::new();
    let mut at = 0usize;
    for (size, align) in sizes.iter().zip(aligns) {
        at = at.next_multiple_of(align);
        spans.push((at, *size));
        at += size;
    }
    let mut out = vec![0u8; at];
    let put = |out: &mut Vec<u8>, at: usize, bytes: &[u8]| {
        out[at..at + bytes.len()].copy_from_slice(bytes);
    };
    put(&mut out, 0, b"COCT");
    put(&mut out, 4, &1i32.to_le_bytes());
    put(&mut out, 8, &0i32.to_le_bytes()); // depth
    put(&mut out, 12, &0i32.to_le_bytes()); // kind: whole units
    for (i, (o, s)) in spans.iter().enumerate() {
        put(&mut out, 16 + i * 8, &(*o as i32).to_le_bytes());
        put(&mut out, 20 + i * 8, &(*s as i32).to_le_bytes());
    }
    let mut node = Vec::new();
    for _ in 0..8 {
        node.extend((-1i16).to_le_bytes());
    }
    for v in whole {
        node.extend(v.to_le_bytes());
    }
    node.extend(0u16.to_le_bytes());
    node.extend((meshes.len() as u16).to_le_bytes());
    put(&mut out, spans[1].0, &node);
    for (i, (b, first, end, group)) in meshes.iter().enumerate() {
        let mut m = Vec::new();
        for v in b {
            m.extend(v.to_le_bytes());
        }
        m.extend(first.to_le_bytes());
        m.extend(end.to_le_bytes());
        m.push(0); // visibility
        m.push(*group);
        m.extend(0i16.to_le_bytes());
        put(&mut out, spans[2].0 + i * 20, &m);
    }
    for (i, (ground, level, v, plane, bx, flag)) in records.iter().enumerate() {
        let mut r = vec![*ground, *level];
        for x in v {
            r.extend(x.to_le_bytes());
        }
        r.extend(plane.to_le_bytes());
        r.extend(bx.to_le_bytes());
        r.extend(flag.to_le_bytes());
        put(&mut out, spans[3].0 + i * 16, &r);
    }
    for (i, v) in vertices.iter().enumerate() {
        let mut r = Vec::new();
        for x in v {
            r.extend(x.to_le_bytes());
        }
        r.extend(1f32.to_le_bytes());
        put(&mut out, spans[4].0 + i * 16, &r);
    }
    for (i, p) in planes.iter().enumerate() {
        let r: Vec<u8> = p.iter().flat_map(|x| x.to_le_bytes()).collect();
        put(&mut out, spans[5].0 + i * 16, &r);
    }
    for (i, b) in boxes.iter().enumerate() {
        let r: Vec<u8> = b.iter().flat_map(|x| x.to_le_bytes()).collect();
        put(&mut out, spans[6].0 + i * 12, &r);
    }
    for (i, f) in flags.iter().enumerate() {
        put(&mut out, spans[7].0 + i * 4, &f.to_le_bytes());
    }
    Ok(out)
}

/// The type-14 environment record (MapColor): clear colour, the 16-entry
/// light table, fog colour and its near, far, min and max.
pub fn environment(
    clear: [u8; 4],
    lights: [[u8; 4]; 16],
    fog: [u8; 4],
    range: [f32; 4],
) -> Vec<u8> {
    let mut out = Vec::with_capacity(0x58);
    out.extend(clear);
    for l in lights {
        out.extend(l);
    }
    out.extend(fog);
    for v in range {
        out.extend(v.to_le_bytes());
    }
    out
}

/// One map object (BobDescriptor): which model, where (scene translation,
/// written in engine space), its rotation in radians and scale; the motion
/// (−1 none), flags and level distances as a game record had them.
#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
    pub model: i32,
    pub at: [f32; 3],
    pub rotation: [f32; 3],
    pub scale: [f32; 3],
    pub motion: i32,
    pub flags: i32,
    pub levels: [f32; 4],
    /// The record's bytes past +0x48, kept from the game's record.
    pub rest: [u8; 0x20],
}

/// The type-21 entry: an offset (8) and size, then the 0x68-byte records.
pub fn placements(list: &[Placement]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(8i32.to_le_bytes());
    out.extend(((list.len() * 0x68) as i32).to_le_bytes());
    for p in list {
        let [x, y, z] = p.at;
        for v in [x, -y, -z] {
            out.extend(v.to_le_bytes());
        }
        for v in p.rotation.iter().chain(&p.scale) {
            out.extend(v.to_le_bytes());
        }
        out.extend(p.model.to_le_bytes());
        out.extend(0i32.to_le_bytes()); // background group
        out.extend(p.motion.to_le_bytes());
        out.extend(0i32.to_le_bytes()); // start
        out.extend(p.flags.to_le_bytes());
        for v in p.levels {
            out.extend(v.to_le_bytes());
        }
        out.extend(p.rest);
    }
    out
}

/// The longest side of an HD picture written beside a map.
pub const HD_SIDE: usize = 4096;

/// The HD picture of `p`: the same picture in full colour at a whole
/// multiple of the size its indexed texture has (`fitted`), as the game's
/// own HD pictures are and as its map reader asks. None when the indexed
/// texture already holds all of it (no larger, and 256 colours or fewer).
pub fn hd(p: &Picture) -> Option<Picture> {
    let base = fitted(p);
    let mut k = 1;
    while k < 8
        && (base.width * k < p.width || base.height * k < p.height)
        && base.width.max(base.height) * k * 2 <= HD_SIDE
    {
        k *= 2;
    }
    if k == 1 {
        let mut colours: Vec<&[u8; 4]> = base.rgba.as_chunks::<4>().0.iter().collect();
        colours.sort_unstable();
        colours.dedup();
        if colours.len() <= 256 {
            return None;
        }
        return Some(base);
    }
    // Each HD texel is the mean of the source texels it covers (or the
    // nearest one, where the source is smaller that way).
    let (w, h) = (base.width * k, base.height * k);
    let (sw, sh) = (p.width.max(1), p.height.max(1));
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        let (y0, y1) = (
            y * sh / h,
            ((y + 1) * sh).div_ceil(h).max(y * sh / h + 1).min(sh),
        );
        for x in 0..w {
            let (x0, x1) = (
                x * sw / w,
                ((x + 1) * sw).div_ceil(w).max(x * sw / w + 1).min(sw),
            );
            let mut sum = [0u32; 4];
            let mut n = 0u32;
            for sy in y0..y1 {
                for sx in x0..x1 {
                    if let Some(c) = p
                        .rgba
                        .get((sy * p.width + sx) * 4..(sy * p.width + sx) * 4 + 4)
                    {
                        for ch in 0..4 {
                            sum[ch] += u32::from(c[ch]);
                        }
                        n += 1;
                    }
                }
            }
            if n == 0 {
                rgba.extend([255; 4]);
            } else {
                rgba.extend(sum.map(|v| (v / n) as u8));
            }
        }
    }
    Some(Picture {
        width: w,
        height: h,
        rgba,
    })
}

/// A picture as a plain DDS file (32-bit BGRA, one level, rows packed):
/// the layout `hd_image` reads without a codec. A map's HD pictures are
/// stored under `remastered/<the map's path>/-<n>.dds` (`mod_files`).
pub fn dds(p: &Picture) -> Vec<u8> {
    let mut out = Vec::with_capacity(128 + p.rgba.len());
    out.extend(b"DDS ");
    let mut header = [0u32; 31];
    header[0] = 124;
    header[1] = 0x100f; // caps, height, width, pitch, pixel format
    header[2] = p.height as u32;
    header[3] = p.width as u32;
    header[4] = p.width as u32 * 4;
    header[6] = 1;
    header[18] = 32; // the pixel format's size
    header[19] = 0x41; // RGB with alpha
    header[21] = 32;
    header[22] = 0x00ff_0000;
    header[23] = 0x0000_ff00;
    header[24] = 0x0000_00ff;
    header[25] = 0xff00_0000;
    header[26] = 0x1000;
    for v in header {
        out.extend(v.to_le_bytes());
    }
    for c in p.rgba.as_chunks::<4>().0 {
        out.extend([c[2], c[1], c[0], c[3]]);
    }
    out
}

/// A way out marked on the navigation map: the middle of its floor (scene
/// x, z), half its width and depth, and its turn in degrees about up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RadarMark {
    pub at: [f32; 2],
    pub half: [f32; 2],
    pub turn: f32,
}

/// The side of the navigation map's square, and how much of it the room
/// fills (the rest fades under the frame).
const RADAR_VIEW: u32 = 96;
const RADAR_FILL: f32 = 76.;
/// The navigation map's colours (red, green, blue, alpha of 0x80): the
/// backdrop, the floor, its edge and a way out, as the game's own maps
/// have them.
const RADAR_BACK: [u8; 4] = [0x14, 0x00, 0x00, 0x80];
const RADAR_FLOOR: [u8; 4] = [0x66, 0x43, 0x46, 0x80];
const RADAR_EDGE: [u8; 4] = [0xb0, 0x97, 0xaa, 0x80];
const RADAR_EXIT: [u8; 4] = [0xba, 0x24, 0x30, 0x80];

/// The room's navigation map (a map BAR type-0x0a entry, `visual::radar`)
/// drawn from its floors: the triangles walked on seen from above, their
/// outline, and each way out in red. A 16-colour TIM2 whose picture header
/// holds the radar's numbers; the whole room shows in the square at once
/// and the cursor moves over it. `floors` and the marks are in scene space.
/// None without a floor, or for a room so far from its middle that the
/// picture could not hold it.
pub fn radar(floors: &[[[f32; 3]; 3]], exits: &[RadarMark]) -> Option<Vec<u8>> {
    // Only what is stood on: a wall of a walked-on material is a line from
    // above. Each with its plane, for the height under a pixel.
    let level: Vec<([[f32; 3]; 3], [f32; 3])> = floors
        .iter()
        .filter_map(|t| {
            let [a, b, c] = *t;
            let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let n = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            (len > 1e-6 && (n[1] / len).abs() > 0.5).then_some((*t, n))
        })
        .collect();
    let mut lo = [f32::MAX; 2];
    let mut hi = [f32::MIN; 2];
    for p in level.iter().flat_map(|(t, _)| t) {
        for (k, v) in [p[0], p[2]].into_iter().enumerate() {
            lo[k] = lo[k].min(v);
            hi[k] = hi[k].max(v);
        }
    }
    if level.is_empty() {
        return None;
    }
    // World units a pixel: the header's scale × 100 / 512, a whole scale.
    let extent = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(1.);
    let scale = ((extent / RADAR_FILL) * 512. / 100.).ceil().max(1.) as u32;
    let upp = scale as f32 * 100. / 512.;
    // The pixel of the room's middle from the picture's (the world's 0, 0
    // is the picture's middle; scene z runs down the picture).
    let origin = [
        ((lo[0] + hi[0]) / 2. / upp).round() as i32,
        ((lo[1] + hi[1]) / 2. / upp).round() as i32,
    ];
    let reach = origin[0].unsigned_abs().max(origin[1].unsigned_abs()) + RADAR_VIEW / 2;
    let side = (reach * 2).next_power_of_two().max(128) as usize;
    if side > 2048 {
        return None;
    }
    let half = side as f32 / 2.;
    let pixel = |p: [f32; 2]| [half + p[0] / upp, half + p[1] / upp];
    // Every pixel inside the outline (convex, scene x and z): `put` gets
    // its place and the scene point at its middle.
    let fill = |corners: &[[f32; 2]], put: &mut dyn FnMut(usize, [f32; 2])| {
        let px: Vec<[f32; 2]> = corners.iter().map(|c| pixel(*c)).collect();
        let most = (side - 1) as f32;
        let span = |k: usize| {
            let lo = px
                .iter()
                .map(|p| p[k])
                .fold(f32::MAX, f32::min)
                .floor()
                .clamp(0., most);
            let hi = px
                .iter()
                .map(|p| p[k])
                .fold(f32::MIN, f32::max)
                .ceil()
                .clamp(0., most);
            lo as usize..=hi as usize
        };
        for y in span(1) {
            for x in span(0) {
                let p = [x as f32 + 0.5, y as f32 + 0.5];
                // On one side of every edge.
                let mut sign = 0.;
                let mut inside = true;
                for i in 0..px.len() {
                    let (a, b) = (px[i], px[(i + 1) % px.len()]);
                    let cross = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
                    if cross != 0. {
                        if sign == 0. {
                            sign = cross.signum();
                        } else if cross.signum() != sign {
                            inside = false;
                            break;
                        }
                    }
                }
                if inside {
                    put(y * side + x, [(p[0] - half) * upp, (p[1] - half) * upp]);
                }
            }
        }
    };
    // The highest floor under each pixel (none: no floor).
    let mut tops: Vec<Option<f32>> = vec![None; side * side];
    for (t, n) in &level {
        let a = t[0];
        fill(&t.map(|c| [c[0], c[2]]), &mut |at, p| {
            let y = a[1] - (n[0] * (p[0] - a[0]) + n[2] * (p[1] - a[2])) / n[1];
            if tops[at].is_none_or(|top| y > top) {
                tops[at] = Some(y);
            }
        });
    }
    // The floor, and its edges: where it ends, and where it steps up by
    // more than a stride (a wall's top, a crate, a ledge: outlined on its
    // own side, as the game's maps draw what stands in a room).
    const STEP: f32 = 120.;
    let top = |x: i64, y: i64| -> Option<f32> {
        (x >= 0 && y >= 0 && (x as usize) < side && (y as usize) < side)
            .then(|| tops[y as usize * side + x as usize])
            .flatten()
    };
    let mut cells = vec![0u8; side * side];
    for y in 0..side as i64 {
        for x in 0..side as i64 {
            let Some(here) = top(x, y) else { continue };
            let edge = [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]
                .into_iter()
                .any(|(nx, ny)| top(nx, ny).is_none_or(|there| here > there + STEP));
            cells[y as usize * side + x as usize] = if edge { 2 } else { 1 };
        }
    }
    // The ways out: a bar across each, at least three pixels thick.
    for e in exits {
        let (s, c) = e.turn.to_radians().sin_cos();
        let hx = e.half[0].max(upp * 1.5);
        let hz = e.half[1].max(upp * 1.5);
        let corner = |dx: f32, dz: f32| [e.at[0] + dx * c + dz * s, e.at[1] - dx * s + dz * c];
        fill(
            &[
                corner(-hx, -hz),
                corner(hx, -hz),
                corner(hx, hz),
                corner(-hx, hz),
            ],
            &mut |at, _| {
                cells[at] = 3;
            },
        );
    }
    // TIM2: the file header, the picture header with the radar's numbers
    // where a plain TIM2 has its sizes and GS registers, 4-bit pixels (the
    // even pixel in the low half), then 16 colours.
    let image = side * side / 2;
    let mut out = Vec::with_capacity(0x40 + image + 64);
    out.extend(b"TIM2");
    out.extend([4, 0, 1, 0]);
    out.extend([0; 8]);
    out.extend(origin[0].to_le_bytes());
    out.extend(origin[1].to_le_bytes());
    out.extend((image as u32).to_le_bytes());
    out.extend(0x30u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend([0, 1, 3, 4]);
    out.extend((side as u16).to_le_bytes());
    out.extend((side as u16).to_le_bytes());
    out.extend(RADAR_VIEW.to_le_bytes());
    out.extend(2u32.to_le_bytes());
    out.extend(RADAR_VIEW.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(scale.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    for pair in cells.as_chunks::<2>().0 {
        out.push(pair[0] | pair[1] << 4);
    }
    for colour in [RADAR_BACK, RADAR_FLOOR, RADAR_EDGE, RADAR_EXIT] {
        out.extend(colour);
    }
    for _ in 4..16 {
        out.extend(RADAR_BACK);
    }
    Some(out)
}

/// A PNG picture as straight RGBA (any PNG kind); None for anything else.
pub fn decode_png(bytes: &[u8]) -> Option<Picture> {
    if !bytes.starts_with(b"\x89PNG") {
        return None;
    }
    let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Png).ok()?;
    let rgba = image.to_rgba8();
    Some(Picture {
        width: rgba.width() as usize,
        height: rgba.height() as usize,
        rgba: rgba.into_raw(),
    })
}
