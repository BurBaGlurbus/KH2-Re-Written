//! Where a file's HD pictures belong, worked out from the file itself the
//! way the PC mod tools work it out when they build a patched package
//! (docs/mods.md). The installed packages store, with each HD picture, the
//! offset of the PS2 picture it stands for; a mod's file has another
//! layout, so the tools scan the new file for its pictures, in a fixed
//! order, and give the mod's HD pictures those offsets one by one. The game
//! then finds each HD picture by its offset, as it does for installed
//! files. [rewrite design; the scan order and offset rules are OpenKH's]
//!
//! Follows OpenKH's EgsTools.cs (`SDasset` and its `BAR`, `RAW`, `PAX`,
//! `TM2`, `IMD` and `IMZ` classes) at commit
//! 41ac7b5fc542e92aa56b6b9b89973360877a5d96 (Apache-2.0, see NOTICE);
//! KHPCPatchManager builds its patches with the same code. As in OpenKH's
//! stream helpers, a read past the end of the file gives zeros; a place
//! before the file's start, which stops OpenKH's patch, gives no scan.
//!
//! Checked on the installed game (the `hd_scan_check` example): the scan of
//! an installed file gives the offsets the package itself stores for that
//! file's pictures, flag bits aside.

/// The marker OpenKH adds to an offset inside a file.
const INSIDE: i32 = 0x2000_0000;

/// A file's scan: how many HD pictures it takes, and the offsets of the
/// ones found, in order (sounds take a slot with offset -1; some slots a
/// file counts have no offset).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scan {
    pub count: usize,
    pub offsets: Vec<i32>,
}

/// `N` bytes at `at`, zeros where the file has ended; None before its start.
fn bytes_at<const N: usize>(b: &[u8], at: i64) -> Option<[u8; N]> {
    let at = usize::try_from(at).ok()?;
    let mut out = [0u8; N];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = at
            .checked_add(i)
            .and_then(|p| b.get(p))
            .copied()
            .unwrap_or(0);
    }
    Some(out)
}

fn i32_at(b: &[u8], at: i64) -> Option<i32> {
    bytes_at::<4>(b, at).map(i32::from_le_bytes)
}

fn i16_at(b: &[u8], at: i64) -> Option<i16> {
    bytes_at::<2>(b, at).map(i16::from_le_bytes)
}

/// A member's bytes (what is there of them).
fn member(b: &[u8], offset: i32, size: i32) -> Option<&[u8]> {
    let start = usize::try_from(offset).ok()?.min(b.len());
    let end = start
        .saturating_add(usize::try_from(size).ok()?)
        .min(b.len());
    Some(&b[start..end])
}

/// The scan of the file at `path` (its extension says what it is), when it
/// is a kind the tools scan and holds at least one picture.
pub fn scan(path: &str, bytes: &[u8]) -> Option<Scan> {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let extension = name.rsplit_once('.').map_or("", |(_, e)| e);
    let (count, offsets) = match extension {
        "2dd" | "2ld" | "bar" | "bin" | "mag" | "map" | "mdlx" | "fm" | "fr" | "gr" | "it"
        | "sp" | "us" | "uk" | "jp" => bar(bytes)?,
        "imd" => imd(bytes, 0, true)?,
        "imz" => imz(bytes, 0, true)?,
        "pax" => pax(bytes, 0, true)?,
        "tm2" => tm2(bytes, 0, true)?,
        _ => return None,
    };
    Some(Scan { count, offsets })
}

type Found = Option<(usize, Vec<i32>)>;

fn imd(b: &[u8], asset: i32, whole: bool) -> Found {
    if whole && b.get(..4) != Some(b"IMGD") {
        return None;
    }
    Some((
        1,
        vec![asset.wrapping_add(i32_at(b, 8)?).wrapping_add(INSIDE)],
    ))
}

fn imz(b: &[u8], asset: i32, whole: bool) -> Found {
    if whole && b.get(..4) != Some(b"IMGZ") {
        return None;
    }
    let count = i32_at(b, 12)?;
    let mut offsets = Vec::new();
    for i in 0..i64::from(count.clamp(0, 0x10000)) {
        let picture = i32_at(b, 0x10 + i * 8)?;
        if bytes_at::<4>(b, i64::from(picture))? == *b"IMGD" {
            let image = i32_at(b, i64::from(picture) + 8)?;
            offsets.push(
                asset
                    .wrapping_add(picture)
                    .wrapping_add(image)
                    .wrapping_add(INSIDE),
            );
        }
    }
    Some((offsets.len(), offsets))
}

fn pax(b: &[u8], asset: i32, whole: bool) -> Found {
    if whole && b.get(..4) != Some(b"PAX_") {
        return None;
    }
    let dpx = i64::from(i32_at(b, 12)?);
    let parts = i64::from(i32_at(b, dpx + 0xc)?);
    let dpd_count_at = dpx + 0x10 + parts * 0x20;
    let dpd_count = i32_at(b, dpd_count_at)?;
    let dpd_list = dpd_count_at + 4;
    let mut offsets: Vec<i32> = Vec::new();
    let mut count = 0;
    for d in 0..i64::from(dpd_count.clamp(0, 0x10000)) {
        let dpd = i64::from(i32_at(b, dpd_list + d * 4)?);
        let data_count = i64::from(i32_at(b, dpx + dpd + 4)?);
        let texture_count_at = dpx + dpd + 8 + data_count * 4;
        let texture_count = i32_at(b, texture_count_at)?;
        let texture_list = texture_count_at + 4;
        // Each texture: its id, its offset in the DPD, its shift.
        let mut textures = Vec::new();
        for t in 0..i64::from(texture_count.clamp(0, 0x10000)) {
            let texture = i32_at(b, texture_list + t * 4)?;
            let start = dpx + dpd + i64::from(texture);
            textures.push((i16_at(b, start)?, texture, i32_at(b, start + 8)?));
        }
        textures.sort_by_key(|t| t.0);
        let mut first_of: std::collections::HashMap<i16, i32> = std::collections::HashMap::new();
        for t in 0..textures.len() {
            let (id, texture, shift) = textures[t];
            let base = *first_of.entry(id).or_insert(texture.wrapping_add(0x20));
            let place = i32::try_from(i64::from(asset) + dpx + dpd + i64::from(base))
                .ok()?
                .wrapping_add(INSIDE);
            // Textures sharing an id are one picture when either is
            // shifted; the later one's offset stands.
            if t > 0 && textures[t - 1].0 == id && (shift != 0 || textures[t - 1].2 != 0) {
                if let Some(last) = offsets.last_mut() {
                    *last = place;
                }
                continue;
            }
            offsets.push(place);
            count += 1;
        }
    }
    Some((count, offsets))
}

/// A model's texture block (BAR type 7, "RAW" in OpenKH's scan).
fn raw(b: &[u8], asset: i32, whole: bool) -> Found {
    if whole && i32_at(b, 0)? != 0 {
        return None;
    }
    let texture_infos = i32_at(b, 8)?;
    let gs_infos = i64::from(i32_at(b, 12)?.clamp(0, 0x10000));
    let offset_data = i64::from(i32_at(b, 16)?);
    let transfers = i64::from(i32_at(b, 20)?);
    let gs = i64::from(i32_at(b, 24)?);
    let mut count = gs_infos as usize;
    let pictures: Vec<i32> = (0..i64::from(texture_infos.clamp(0, 0x10000)))
        .map(|t| i32_at(b, transfers + 0x90 + t * 0x90 + 116))
        .collect::<Option<_>>()?;
    let psm = |m: i64| -> Option<u64> {
        let tex0 = bytes_at::<8>(b, gs + 0x70 + m * 0xa0)?;
        Some((u64::from_le_bytes(tex0) >> 20) & 0x3f)
    };
    let mut modifier = 0;
    for m in 0..gs_infos {
        if psm(m)? != 20 {
            modifier += 1;
        }
    }
    let (mut four_bit, mut eight_bit) = (0, 0);
    let mut bases = Vec::new();
    for p in 0..gs_infos {
        // (Two bytes a texture in a rewrite map with more pictures than a
        // byte names: `map_write::WIDE_PICTURES`.)
        let key = if i64::from(texture_infos) > crate::map_write::WIDE_PICTURES as i64 {
            usize::from(u16::from_le_bytes(bytes_at::<2>(b, offset_data + p * 2)?))
        } else {
            usize::from(bytes_at::<1>(b, offset_data + p)?[0])
        };
        // (A key with no transfer stops OpenKH's patch.)
        let mut place = asset.wrapping_add(*pictures.get(key)?).wrapping_add(INSIDE);
        if psm(p)? == 20 {
            place = place.wrapping_add(four_bit + modifier * 0x10);
            four_bit += 1;
        } else {
            place = place.wrapping_add(eight_bit * 0x10);
            eight_bit += 1;
        }
        bases.push(place);
    }
    // Texture animations: each `TEXA` found adds a picture after the image
    // it animates.
    let mut animations: std::collections::HashMap<i16, Vec<i32>> = std::collections::HashMap::new();
    let mut from = 0;
    while let Some(found) = b
        .get(from..)
        .and_then(|rest| rest.windows(4).position(|w| w == b"TEXA"))
    {
        let index = (from + found) as i64;
        let image = i16_at(b, index + 0x0a)?;
        let sprite = i64::from(i32_at(b, index + 0x28)?);
        let place = i64::from(asset) + index + sprite + 8 + i64::from(image) * 0x10;
        animations
            .entry(image)
            .or_default()
            .push((place as i32).wrapping_add(INSIDE));
        count += 1;
        from += found + 1;
    }
    let mut offsets = Vec::new();
    for (i, base) in bases.into_iter().enumerate() {
        offsets.push(base);
        if let Some(more) = i16::try_from(i).ok().and_then(|i| animations.get(&i)) {
            offsets.extend(more);
        }
    }
    Some((count, offsets))
}

fn tm2(b: &[u8], asset: i32, whole: bool) -> Found {
    if whole && b.get(..4) != Some(b"TIM2") {
        return None;
    }
    let count = i16_at(b, 6)?;
    let mut total = 0i64;
    let mut offsets = Vec::new();
    for i in 0..count.max(0) {
        let start = 0x10 + total;
        total += i64::from(i32_at(b, start)?);
        if i == 0 && total == 0 && count > 1 {
            return None;
        }
        let header = i64::from(i16_at(b, start + 12)?);
        offsets.push(((i64::from(asset) + start + header) as i32).wrapping_add(INSIDE));
    }
    Some((offsets.len(), offsets))
}

/// A BAR: its members' pictures, model textures first, then effects,
/// TIM2s, pictures, picture packs, raw bitmaps and sounds.
fn bar(b: &[u8]) -> Found {
    if b.get(..3) != Some(b"BAR") {
        return None;
    }
    let entries = i64::from(i32_at(b, 4)?.clamp(0, 0x10000));
    let mut lists: [Vec<i32>; 7] = Default::default();
    let mut count = 0;
    let mut take = |found: (usize, Vec<i32>), into: usize| {
        count += found.0;
        lists[into].extend(found.1);
    };
    for i in 0..entries {
        let record = 0x10 + i * 0x10;
        // (The type is read with the two bytes after it, as OpenKH reads it:
        // a member with a number there is passed over.)
        let kind = i32_at(b, record)?;
        let offset = i32_at(b, record + 8)?;
        let size = i32_at(b, record + 12)?;
        let start = i64::from(offset);
        let magic = |n: usize| -> Option<Vec<u8>> {
            (0..n as i64)
                .map(|k| Some(bytes_at::<1>(b, start + k)?[0]))
                .collect()
        };
        match kind {
            7 if i32_at(b, start)? == 0 => take(raw(member(b, offset, size)?, offset, false)?, 0),
            10 if magic(4)? == b"TIM2" => take(tm2(member(b, offset, size)?, offset, false)?, 2),
            18 if magic(3)? == b"PAX" => take(pax(member(b, offset, size)?, offset, false)?, 1),
            24 if magic(4)? == b"IMGD" => take(imd(member(b, offset, size)?, offset, false)?, 3),
            29 if magic(4)? == b"IMGZ" => take(imz(member(b, offset, size)?, offset, false)?, 4),
            31 | 34 if magic(6)? == b"ORIGIN" => take((1, vec![-1]), 6),
            36 => take((1, vec![offset.wrapping_add(INSIDE)]), 5),
            46 if magic(3)? == b"BAR" => {
                let inner_count = i64::from(i32_at(b, start + 4)?.clamp(0, 0x10000));
                for s in 0..inner_count {
                    let inner = start + 0x10 + s * 0x10;
                    let inner_kind = i32_at(b, inner)?;
                    let inner_offset = i32_at(b, inner + 8)?;
                    let inner_size = i32_at(b, inner + 12)?;
                    let place = offset.checked_add(inner_offset)?;
                    let inner_magic = bytes_at::<4>(b, i64::from(place))?;
                    match inner_kind {
                        24 if inner_magic == *b"IMGD" => {
                            take(imd(member(b, place, inner_size)?, place, false)?, 3);
                        }
                        29 if inner_magic == *b"IMGZ" => {
                            take(imz(member(b, place, inner_size)?, place, false)?, 4);
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    if count == 0 {
        return None;
    }
    Some((count, lists.into_iter().flatten().collect()))
}
