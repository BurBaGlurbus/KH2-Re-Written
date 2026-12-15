//! Map objects (BOBs): the type-4/7/30 'BOB' triples of a map archive
//! placed by its type-21 'out' records (draw-01 §6, area-01 §2.3).
//!
//! World matrix [O FUN_14016dca0]: `v' = (v·S)·Rx·Ry·Rz + T` with row
//! vectors. A BOB's motion is an interpolated type-9 motion advanced one
//! key-time unit per 60 Hz tick of its own frame rate.
use bevy::prelude::*;
use data::{
    bar,
    model_inspection::{self, InspectionModel},
    motion::{self, InterpolatedMotion},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// One looping motion, evaluated and skinned when shown as the original does.
pub struct BobAnim {
    motion: InterpolatedMotion,
    ticks: usize,
    frame_start: f32,
    scale: f32,
}

impl BobAnim {
    pub fn len(&self) -> usize {
        self.ticks
    }

    pub fn is_empty(&self) -> bool {
        self.ticks == 0
    }

    /// The motion's root at `tick`, in the model's space (obj+0x290 follows it,
    /// FUN_14016e790).
    pub fn root(&self, model: &InspectionModel, tick: usize) -> Option<Vec3> {
        if self.ticks == 0 {
            return None;
        }
        let frame = self.frame_start + (tick % self.ticks) as f32 / self.scale;
        // Only the skeleton: the vertices are skinned once a tick by
        // `positions`, not again here every frame for the root alone.
        let (matrices, evaluated) = model
            .skinning
            .evaluated_matrices(&self.motion, frame)
            .ok()?;
        model.skinning.bones_match(&matrices).then_some(())?;
        Some(Vec3::from_array(evaluated.root_translation))
    }

    /// The vertex positions at `tick` (wrapped into the loop).
    pub fn positions(&self, model: &InspectionModel, tick: usize) -> Vec<Vec3> {
        if self.ticks == 0 {
            return Vec::new();
        }
        let frame = self.frame_start + (tick % self.ticks) as f32 / self.scale;
        model
            .skinning
            .sample_evaluated(&self.motion, frame)
            .map(|(pose, _)| {
                pose.position_bits
                    .iter()
                    .map(|p| Vec3::from_array(p.map(f32::from_bits)))
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// The poses of a frame's motion parts, so the parts of one object at one
/// tick skin it once.
#[derive(Default)]
pub struct PoseCache(std::collections::HashMap<(usize, i32, usize, u8), Vec<Vec3>>);

impl PoseCache {
    pub fn positions(
        &mut self,
        bob: &Bob,
        placement: &Placement,
        tick: usize,
        level: u8,
    ) -> &[Vec3] {
        let key = (placement.model, placement.motion, tick, level);
        let bob = bob.level(level);
        self.0
            .entry(key)
            .or_insert_with(|| {
                bob.anims
                    .get(placement.motion as usize)
                    .map(|a| a.positions(&bob.model, tick))
                    .unwrap_or_default()
            })
            .as_slice()
    }
}

pub struct Bob {
    pub model: InspectionModel,
    /// One animation per type-9 entry of the BOB's motion BAR.
    pub anims: Vec<BobAnim>,
    /// A level container's levels after the first.
    pub far: Vec<Bob>,
}

impl Bob {
    /// Level `n`; one past the end draws the last (FUN_1401c3330).
    pub fn level(&self, n: u8) -> &Bob {
        match (n as usize).checked_sub(1) {
            None => self,
            Some(k) => self.far.get(k).or(self.far.last()).unwrap_or(self),
        }
    }
}

/// FUN_1401879a0, every draw: the level a container's object draws at distance
/// `d` from the eye, by its record's distances. Between two pairs it keeps
/// what it had, so a level doesn't flicker at its edge.
pub fn next_level(d: f32, f: [f32; 4], keep: u8) -> u8 {
    if d > f[3] {
        2
    } else if d > f[2] {
        keep
    } else if d > f[1] {
        1
    } else if d > f[0] {
        keep
    } else {
        0
    }
}

/// An 'out' record (0x68 bytes).
#[derive(Clone, Debug)]
pub struct Placement {
    /// Index into the BOB triples.
    pub model: usize,
    /// Scene-space translation: the record's is in the player's space, whose
    /// y and z the scene negates; FUN_1401a5180 negates only the matrix's rows,
    /// not the translation.
    pub translation: Vec3,
    pub rotation: [f32; 3],
    pub scale: Vec3,
    /// Background group bit gating creation.
    pub group: u8,
    /// Motion index in the BOB's motion BAR, −1 = none.
    pub motion: i32,
    /// Start offset in ticks (`rec +0x30 × 2.0`).
    pub start: f32,
    pub flags: u32,
    /// +0x38..+0x44: the distances `next_level` reads.
    pub levels: [f32; 4],
}

impl Placement {
    /// `(v·S)·Rx·Ry·Rz + T` as a scene transform.
    pub fn transform(&self) -> Transform {
        let q = Quat::from_rotation_z(-self.rotation[2])
            * Quat::from_rotation_y(-self.rotation[1])
            * Quat::from_rotation_x(self.rotation[0]);
        Transform {
            translation: self.translation,
            rotation: q,
            scale: self.scale,
        }
    }
}

pub struct LoadedBobs {
    /// Indexed like the 'BOB' type-4 entries; `None` where the model did
    /// not decode.
    pub models: Vec<Option<Bob>>,
    pub placements: Vec<Placement>,
}

fn build_anim(model: &InspectionModel, m: InterpolatedMotion) -> Result<BobAnim> {
    let (frame_start, frame_end, fps, _) = m.frame_window()?;
    if !(1. ..=60.).contains(&fps) || frame_end <= frame_start {
        return Err("BOB motion frame window outside profile".into());
    }
    // Motion length in ticks (header word 1, +0x14): FUN_140184d60 wraps
    // there (`t -= dur`). tt08's BOB 0 runs 13750 ticks.
    let ticks = m
        .interpolated_header_words
        .get(1)
        .map_or(0, |&t| t as usize)
        .clamp(1, 0xffff);
    let scale = 60. / fps;
    // The ticks are independent: evaluated on several threads, in order.
    // A motion that cannot be sampled is left out, as before.
    for tick in [0, ticks - 1] {
        model
            .skinning
            .sample_evaluated(&m, frame_start + tick as f32 / scale)?;
    }
    Ok(BobAnim {
        motion: m,
        ticks,
        frame_start,
        scale,
    })
}

/// Reads every BOB model and the placement table of a map archive, with the
/// map's remaster images for the models' textures.
/// A model's own data starts after 0x90 bytes the runtime keeps for its object.
const MODEL_DATA: usize = 0x90;

/// A level container (the data's first word -1, FUN_1401c3330): u32 offsets
/// from the data's +0x10, ending at 0, each to one level's whole model
/// (FUN_1401c3330); `n` past the end gives the last. Any other payload is
/// itself.
pub fn level_payload(payload: &[u8], n: usize) -> &[u8] {
    let word = |at: usize| -> Option<u32> {
        Some(u32::from_le_bytes(
            payload
                .get(MODEL_DATA + at..MODEL_DATA + at + 4)?
                .try_into()
                .ok()?,
        ))
    };
    let count = level_count(payload);
    if word(0) != Some(u32::MAX) || count == 0 {
        return payload;
    }
    let n = n.min(count - 1);
    let Some(first) = word(0x10 + 4 * n).filter(|&o| o != 0) else {
        return payload;
    };
    let end = word(0x14 + 4 * n)
        .filter(|&o| o != 0)
        .map_or(payload.len(), |o| MODEL_DATA + o as usize);
    payload
        .get(MODEL_DATA + first as usize..end)
        .unwrap_or(payload)
}

/// How many levels a payload holds (1 when it isn't a container).
pub fn level_count(payload: &[u8]) -> usize {
    let word = |at: usize| -> Option<u32> {
        let at = MODEL_DATA + at;
        Some(u32::from_le_bytes(
            payload.get(at..at + 4)?.try_into().ok()?,
        ))
    };
    if word(0) != Some(u32::MAX) {
        return 1;
    }
    (0..64)
        .take_while(|k| word(0x10 + 4 * k).is_some_and(|o| o != 0))
        .count()
        .max(1)
}

/// A level container's texture bank (FUN_1401a5180: first i16 -1, u32 count at
/// +4, u32 offsets at +8): level `n`'s, the last past the end, and how far in
/// it starts.
pub fn level_bank(bank: &[u8], n: usize) -> (&[u8], usize) {
    let word = |at: usize| -> Option<usize> {
        Some(u32::from_le_bytes(bank.get(at..at + 4)?.try_into().ok()?) as usize)
    };
    if bank.get(..2) == Some(&[0xff, 0xff])
        && let Some(count) = word(4).filter(|&c| c > 0)
        && let Some(first) = word(8 + 4 * n.min(count - 1))
        && let Some(rest) = bank.get(first..)
    {
        let end = word(12 + 4 * n.min(count - 1))
            .filter(|_| n + 1 < count)
            .and_then(|e| rest.get(..e.checked_sub(first)?));
        return (end.unwrap_or(rest), first);
    }
    (bank, 0)
}

/// A map object's model and its far levels, from its type-4 `payload`, its
/// texture `bank` (with the bank's archive offset) and its `motions`; `None`
/// when its first level is rejected (the slot stays, aligned with the
/// placement table). The messages say what was left out.
fn bob(
    i: usize,
    payload: &[u8],
    bank: Option<(Option<&[u8]>, usize)>,
    motions: Option<&[u8]>,
    replacements: &[data::replacement_payload::ReplacementSample],
) -> (Option<Bob>, Vec<String>) {
    let level = |n: usize| {
        let bank_arg = bank.and_then(|(b, off): (Option<&[u8]>, usize)| {
            b.map(|b| {
                let (b, skip) = level_bank(b, n);
                (b, off + skip, 0usize)
            })
        });
        let mut model = model_inspection::model_from_payload(
            level_payload(payload, n),
            bank_arg,
            replacements,
        )?;
        // (Region-sized remaster images are fitted to their pages as
        // the textures are read: `InspectionTextures::fit_hd_regions`.)
        model.merge_parts_by_texture();
        let mut anims = Vec::new();
        if let Some(bytes) = motions
            && let Ok(inner) = bar::read_bar(bytes)
        {
            for m in inner
                .entries
                .iter()
                .filter(|m| m.entry_type == 9 && m.size > 0)
            {
                let Some(raw) = bytes.get(m.offset as usize..m.offset as usize + m.size as usize)
                else {
                    continue;
                };
                if let Ok(motion) = motion::read_interpolated(raw)
                    && let Ok(a) = build_anim(&model, motion)
                {
                    anims.push(a);
                }
            }
        }
        Ok::<_, std::io::Error>(Bob {
            model,
            anims,
            far: Vec::new(),
        })
    };
    let mut messages = Vec::new();
    let mut bob = match level(0) {
        Ok(bob) => bob,
        Err(error) => {
            messages.push(format!("Map object {i} rejected: {error}"));
            return (None, messages);
        }
    };
    for n in 1..level_count(payload) {
        match level(n) {
            Ok(far) => bob.far.push(far),
            Err(error) => {
                messages.push(format!("Map object {i} level {n} rejected: {error}"));
                break;
            }
        }
    }
    (Some(bob), messages)
}

pub fn load(
    archive: &[u8],
    replacements: &[data::replacement_payload::ReplacementSample],
) -> Result<LoadedBobs> {
    let table = bar::read_bar(archive)?;
    let slice = |e: &bar::BarEntry| -> Option<&[u8]> {
        archive.get(e.offset as usize..e.offset as usize + e.size as usize)
    };
    // The triples follow each other: 4, then 7 and 30 when present.
    let entries = &table.entries;
    let mut triples = Vec::new();
    for (i, e) in entries.iter().enumerate() {
        if e.entry_type != 4 || e.name_bytes[..3] != *b"BOB" || e.size == 0 {
            continue;
        }
        let Some(payload) = slice(e) else { continue };
        // The next entries of the same name until the next type 4.
        let mut bank = None;
        let mut motions = None;
        for next in entries[i + 1..].iter() {
            if next.entry_type == 4 {
                break;
            }
            if next.name_bytes[..3] != *b"BOB" {
                continue;
            }
            match next.entry_type {
                7 if bank.is_none() => bank = Some((slice(next), next.offset as usize)),
                30 if motions.is_none() => motions = slice(next),
                _ => {}
            }
        }
        triples.push((i, payload, bank, motions));
    }
    // Each map object decodes on its own (its model, textures and motions
    // read nothing of another's), on several threads; the results and their
    // messages come back in archive order, as the plain loop gave them. The
    // world map's 1.3 s of map objects took most of its area load (T1320).
    let decoded = crate::par::map_indexed(triples.len(), |t| {
        let (i, payload, bank, motions) = triples[t];
        Ok::<_, std::convert::Infallible>(bob(i, payload, bank, motions, replacements))
    })
    .unwrap_or_else(|never| match never {});
    let mut models = Vec::new();
    for (model, messages) in decoded {
        for message in messages {
            eprintln!("{message}");
        }
        models.push(model);
    }
    // Placement table: BAR type 21 'out' = {i32 dataOff, i32 dataSize}.
    let mut placements = Vec::new();
    if let Some(e) = table
        .entries
        .iter()
        .find(|e| e.entry_type == 21 && e.size > 0)
        && let Some(d) = slice(e)
        && d.len() >= 8
    {
        let off = i32::from_le_bytes(d[0..4].try_into().unwrap()).max(0) as usize;
        let size = i32::from_le_bytes(d[4..8].try_into().unwrap()).max(0) as usize;
        let f = |r: &[u8], o: usize| f32::from_le_bytes(r[o..o + 4].try_into().unwrap());
        let i = |r: &[u8], o: usize| i32::from_le_bytes(r[o..o + 4].try_into().unwrap());
        for r in d.get(off..off + size).unwrap_or(&[]).as_chunks::<0x68>().0 {
            placements.push(Placement {
                model: i(r, 0x24).max(0) as usize,
                translation: Vec3::new(f(r, 0), -f(r, 4), -f(r, 8)),
                rotation: [f(r, 0x0c), f(r, 0x10), f(r, 0x14)],
                scale: Vec3::new(f(r, 0x18), f(r, 0x1c), f(r, 0x20)),
                group: i(r, 0x28).clamp(0, 255) as u8,
                motion: i(r, 0x2c),
                start: i(r, 0x30) as f32 * 2.0,
                flags: i(r, 0x34) as u32,
                levels: [f(r, 0x38), f(r, 0x3c), f(r, 0x40), f(r, 0x44)],
            });
        }
    }
    Ok(LoadedBobs { models, placements })
}
