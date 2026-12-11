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
//! triangle is its own strip; the DOCT is one entry over the whole model, so
//! nothing is ever culled; textures are 8-bit indexed, uploaded as 32-bit.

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
}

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

/// Model.Write + ModelBackground.InternalWrite: the type-2 map model of the
/// triangles, one chunk per packet, grouped by texture; every chunk in
/// rendering group 0 (the DOCT's one entry). `looks[i]` is texture i's.
pub fn model(triangles: &[Triangle], looks: &[Look], texture_count: u16) -> Vec<u8> {
    struct Chunk {
        vif: Vec<u8>,
        qwc: u16,
        look: Look,
        polygons: i16,
    }
    let mut chunks = Vec::new();
    for look in looks {
        let mine: Vec<&Triangle> = triangles
            .iter()
            .filter(|t| t.texture == look.texture)
            .collect();
        for p in packets(&mine) {
            let (vif, qwc) = vif_packet(&p);
            chunks.push(Chunk {
                vif,
                qwc,
                look: *look,
                polygons: p.len() as i16,
            });
        }
    }
    let mut body: Vec<u8> = Vec::new();
    let w32 = |out: &mut Vec<u8>, v: u32| out.extend(v.to_le_bytes());
    let w16 = |out: &mut Vec<u8>, v: u16| out.extend(v.to_le_bytes());
    // Header (filled again at the end).
    body.resize(32, 0);
    let descriptors = body.len();
    body.resize(descriptors + chunks.len() * 16, 0);
    // One rendering group holding every chunk.
    let group_table = body.len();
    w32(&mut body, 0);
    let group_at = body.len();
    for i in 0..chunks.len() {
        w16(&mut body, i as u16);
    }
    w16(&mut body, 0xffff);
    body[group_table..group_table + 4].copy_from_slice(&(group_at as u32).to_le_bytes());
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
        w16(&mut d, 0); // flags 1
        d.extend(16i16.to_le_bytes()); // priority
        d.extend(i16::from(c.look.alpha).to_le_bytes()); // transparency
        d.push(0); // flags 2: no scroll, shadows on, no add or subtract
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
    w16(&mut header, 1); // rendering groups
    w32(&mut header, group_table as u32);
    w32(&mut header, remap as u32);
    body[..32].copy_from_slice(&header);
    let mut out = vec![0u8; 0x90];
    out.extend(body);
    out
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
        let mut boxes: Vec<Vec<[u8; 4]>> = vec![texels.clone()];
        while boxes.len() < 256 {
            // The box with the widest channel range is cut at its median.
            let mut best = None;
            for (i, b) in boxes.iter().enumerate() {
                if b.len() < 2 {
                    continue;
                }
                for ch in 0..4 {
                    let lo = b.iter().map(|c| c[ch]).min().unwrap_or(0);
                    let hi = b.iter().map(|c| c[ch]).max().unwrap_or(0);
                    let range = hi - lo;
                    if range > 0 && best.is_none_or(|(_, _, r)| range > r) {
                        best = Some((i, ch, range));
                    }
                }
            }
            let Some((i, ch, _)) = best else { break };
            let mut b = boxes.swap_remove(i);
            b.sort_unstable_by_key(|c| c[ch]);
            let rest = b.split_off(b.len() / 2);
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

/// Whether a picture has see-through texels (it then draws blended).
pub fn has_alpha(p: &Picture) -> bool {
    p.rgba.as_chunks::<4>().0.iter().any(|c| c[3] < 250)
}

/// ModelTexture(Build).Write: every picture 8-bit indexed with its own
/// palette, repeating both ways, uploaded at 0x3000 with palettes at 0x2C00.
pub fn textures(pictures: &[Picture]) -> Vec<u8> {
    const CLUT_BASE: u64 = 0x2C00;
    const TEX_BASE: u64 = 0x3000;
    let mut picture_data = Vec::new();
    let mut palette = Vec::<u8>::new();
    let mut transfers = Vec::new(); // (dbw, rrw, rrh, qwc, relative offset)
    let mut environments = Vec::new(); // (tex0, clamp)
    for (i, p) in pictures.iter().enumerate() {
        let p = fitted(p);
        let (colours, indices) = indexed(&p);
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
    out.extend((0..count).map(|i| i as u8));
    while !out.len().is_multiple_of(16) {
        out.push(0);
    }
    let transfer_base = out.len();
    let w32 = |out: &mut Vec<u8>, v: u32| out.extend(v.to_le_bytes());
    let w64 = |out: &mut Vec<u8>, v: u64| out.extend(v.to_le_bytes());
    let transfer = |out: &mut Vec<u8>, bitblt: u64, trxreg: u64, qwc: u32, offset: u32| {
        for v in [0x1000_0006u32, 0, 0x1300_0000, 0x5000_0006, 4, 0x1000_0000, 0xe, 0] {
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
        transfer(&mut out, TEX_BASE << 32 | dbw << 48, rrw | rrh << 32, qwc, offset);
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
        add(&mut out, transfer_base + 0x90 * (1 + i) + 0x74, picture_base);
    }
    out
}

/// Doct + DoctDummyBuilder: one node and one entry over every coordinate
/// (rendering group 0, background group bit 0), so the map always draws.
pub fn doct() -> Vec<u8> {
    let mut out = Vec::new();
    let w32 = |out: &mut Vec<u8>, v: u32| out.extend(v.to_le_bytes());
    let bbox = |out: &mut Vec<u8>| {
        for v in [-32767f32, -32767., -32767., 32767., 32767., 32767.] {
            out.extend(v.to_le_bytes());
        }
    };
    let (e1, e2) = (48u32, 28u32);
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
    for _ in 0..8 {
        out.extend((-1i16).to_le_bytes());
    }
    bbox(&mut out);
    out.extend(0u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    w32(&mut out, 0);
    w32(&mut out, 0); // flags
    bbox(&mut out);
    out
}

/// A collision polygon: three engine-space corners (x, −y, −z of the scene)
/// with its surface flags, footstep sound (`ground`) and floor level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Polygon {
    pub corners: [[f32; 3]; 3],
    pub flags: u32,
    pub ground: u8,
    pub floor_level: u8,
}

/// The engine's corners of a scene triangle.
pub fn engine(corners: [[f32; 3]; 3]) -> [[f32; 3]; 3] {
    corners.map(|[x, y, z]| [x, -y, -z])
}

/// Coct.Write with FlattenCollisionBuilder: one node; meshes of up to 64
/// polygons each, cut along the longest side; every mesh in group 0 (shown
/// when the area's background mask has bit 0). None without polygons.
pub fn coct(polygons: &[Polygon]) -> Option<Vec<u8>> {
    // Degenerate triangles have no plane.
    let mut items: Vec<(Polygon, [f32; 4])> = polygons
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
        return None;
    }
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
    fn cut(items: &mut [(Polygon, [f32; 4])], out: &mut Vec<std::ops::Range<usize>>, start: usize) {
        if items.len() <= 64 {
            out.push(start..start + items.len());
            return;
        }
        let centre = |p: &Polygon, k: usize| p.corners.iter().map(|c| c[k]).sum::<f32>();
        let mut lo = [f32::MAX; 3];
        let mut hi = [f32::MIN; 3];
        for (p, _) in items.iter() {
            for k in 0..3 {
                lo[k] = lo[k].min(centre(p, k));
                hi[k] = hi[k].max(centre(p, k));
            }
        }
        let k = (0..3)
            .max_by(|&a, &b| (hi[a] - lo[a]).total_cmp(&(hi[b] - lo[b])))
            .unwrap_or(0);
        items.sort_by(|a, b| centre(&a.0, k).total_cmp(&centre(&b.0, k)));
        let mid = items.len() / 2;
        let (left, right) = items.split_at_mut(mid);
        cut(left, out, start);
        cut(right, out, start + mid);
    }
    let mut ranges = Vec::new();
    cut(&mut items, &mut ranges, 0);
    // Tables: vertices (shared), planes, boxes and flags (each kept once).
    let mut vertices: Vec<[f32; 3]> = Vec::new();
    let mut vertex_at = std::collections::HashMap::new();
    let mut planes: Vec<[f32; 4]> = Vec::new();
    let mut boxes: Vec<[i16; 6]> = Vec::new();
    let mut flags: Vec<u32> = Vec::new();
    let mut records = Vec::new();
    let mut meshes = Vec::new();
    let mut whole = [i16::MAX, i16::MAX, i16::MAX, i16::MIN, i16::MIN, i16::MIN];
    for r in &ranges {
        let mut mesh_box = [i16::MAX, i16::MAX, i16::MAX, i16::MIN, i16::MIN, i16::MIN];
        let first = records.len();
        for (p, plane) in &items[r.clone()] {
            let mut index = |vertices: &mut Vec<[f32; 3]>, c: [f32; 3]| -> i16 {
                *vertex_at
                    .entry(c.map(f32::to_bits))
                    .or_insert_with(|| {
                        vertices.push(c);
                        vertices.len() - 1
                    }) as i16
            };
            let v = p.corners.map(|c| index(&mut vertices, c));
            let plane_index = planes.iter().position(|q| q == plane).unwrap_or_else(|| {
                planes.push(*plane);
                planes.len() - 1
            });
            // The polygon's box, one unit larger (MapGen's inflate).
            let b = box_of(&mut p.corners.iter().copied());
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
            let box_index = boxes.iter().position(|q| *q == b).unwrap_or_else(|| {
                boxes.push(b);
                boxes.len() - 1
            });
            let flag_index = flags.iter().position(|&f| f == p.flags).unwrap_or_else(|| {
                flags.push(p.flags);
                flags.len() - 1
            });
            records.push((
                p.ground,
                p.floor_level,
                [v[0], v[1], v[2], -1i16],
                plane_index as i16,
                box_index as i16,
                flag_index as i16,
            ));
        }
        for k in 0..3 {
            whole[k] = whole[k].min(mesh_box[k]);
            whole[k + 3] = whole[k + 3].max(mesh_box[k + 3]);
        }
        meshes.push((mesh_box, first as u16, records.len() as u16));
    }
    if vertices.len() > 32767 || records.len() > 65535 {
        return None;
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
    for (i, (b, first, end)) in meshes.iter().enumerate() {
        let mut m = Vec::new();
        for v in b {
            m.extend(v.to_le_bytes());
        }
        m.extend(first.to_le_bytes());
        m.extend(end.to_le_bytes());
        m.push(0); // visibility
        m.push(0); // group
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
    Some(out)
}

/// The type-14 environment record (MapColor): clear colour, the 16-entry
/// light table, fog colour and its near, far, min and max.
pub fn environment(clear: [u8; 4], lights: [[u8; 4]; 16], fog: [u8; 4], range: [f32; 4]) -> Vec<u8> {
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
