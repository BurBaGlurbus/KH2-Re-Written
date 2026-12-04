//! Interpolated skeletal motion records from pinned OpenKH Motion.cs (NOTICE).
//! Constraint/helper structures survive even when a preview samples only FK.
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io;

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct LocalPose {
    pub rotation: [f32; 3],
    pub translation: [f32; 3],
}

#[derive(Clone, Debug, Serialize)]
pub struct InitialPose {
    pub bone_id: i16,
    pub channel: i16,
    pub value_bits: u32,
}
#[derive(Clone, Debug, Serialize)]
pub struct Curve {
    pub joint_id: i16,
    pub channel: u8,
    pub key_count: u8,
    /// The curve's first key: an unsigned index (an event motion's key
    /// table can pass 32767 keys).
    pub key_start: u16,
}
#[derive(Clone, Debug, Serialize)]
pub struct Table {
    pub offset: i32,
    pub stride: usize,
    pub bytes: Vec<u8>,
}
#[derive(Clone, Debug, Serialize)]
pub struct InterpolatedMotion {
    /// Authoritative type-one records use this matrix profile; the legacy
    /// interpolated fields below stay empty rather than fabricating curves.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw: Option<crate::raw_motion::RawMotion>,
    pub header_words: [u32; 4],
    pub interpolated_header_words: Vec<u32>,
    pub bone_count: usize,
    pub total_bone_count: usize,
    pub initial_poses: Vec<InitialPose>,
    pub forward_curves: Vec<Curve>,
    pub inverse_curves: Vec<Curve>,
    pub keys: Vec<[i16; 4]>,
    pub key_tail_bytes: Vec<u8>,
    pub time_bits: Vec<u32>,
    pub value_bits: Vec<u32>,
    pub tangent_bits: Vec<u32>,
    pub constraints: Table,
    pub activations: Table,
    pub limiters: Table,
    pub expressions: Table,
    pub expression_nodes: Table,
    pub helpers: Table,
    pub joints: Table,
    pub root: Table,
    pub external_effectors: Table,
    pub extra_sha256: String,
    pub extra_size: usize,
    /// The extra block's attachment list ([`attachment_list`]): joint pairs
    /// (a, b) a motion switch's blend puts a onto b (FUN_1401c3a30).
    pub attachments: Vec<(u16, u16)>,
    /// The evaluator's decoded tables, made on first use (motion_eval.rs).
    #[serde(skip)]
    pub eval_plan: crate::motion_eval::EvalPlanSlot,
}
fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
fn words<const N: usize>(bytes: &[u8]) -> [u32; N] {
    std::array::from_fn(|i| u32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap()))
}
fn half(bytes: &[u8], at: usize) -> i16 {
    // A short read panics, as the slice index did.
    crate::bytes::i16_le(bytes, at).expect("motion data in range")
}
/// The attachment list of a motion's extra block, as FUN_1401c5d00 copies it
/// into a pose snapshot (+0x20): the block (header word 2, read only when
/// word 3, its size, is not 0) is a chain of records, each a tag word and a
/// length in 16-byte units after its 16-byte head, ended by tag -1. The first
/// tag-0 record's word 2 counts the pairs of shorts (joint a, joint b) that
/// start 16 bytes into it. A malformed chain gives an empty list.
fn attachment_list(body: &[u8], header: [u32; 4]) -> Vec<(u16, u16)> {
    let word = |at: usize| {
        body.get(at..at.checked_add(4)?)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
    };
    if header[3] == 0 || header[2] == 0 {
        return Vec::new();
    }
    let mut at = header[2] as usize;
    for _ in 0..256 {
        let (Some(tag), Some(units)) = (word(at), word(at + 4)) else {
            return Vec::new();
        };
        match tag {
            u32::MAX => return Vec::new(),
            0 => {
                let n = word(at + 8).unwrap_or(0).min(4096) as usize;
                return (0..n)
                    .map_while(|k| {
                        let q = at + 16 + k * 4;
                        let b = body.get(q..q + 4)?;
                        Some((
                            u16::from_le_bytes([b[0], b[1]]),
                            u16::from_le_bytes([b[2], b[3]]),
                        ))
                    })
                    .collect();
            }
            _ => match (units as usize)
                .checked_mul(16)
                .and_then(|n| at.checked_add(n + 16))
            {
                Some(next) if next < body.len() => at = next,
                _ => return Vec::new(),
            },
        }
    }
    Vec::new()
}
fn count(value: u32) -> io::Result<usize> {
    if value > 262144 {
        Err(invalid("motion record count exceeds bounded profile"))
    } else {
        Ok(value as usize)
    }
}
fn span(bytes: &[u8], offset: u32, len: usize) -> io::Result<&[u8]> {
    if offset > i32::MAX as u32 {
        return Err(invalid("negative motion offset"));
    }
    bytes
        .get(
            offset as usize
                ..(offset as usize)
                    .checked_add(len)
                    .ok_or_else(|| invalid("motion range overflow"))?,
        )
        .ok_or_else(|| invalid("motion range outside payload"))
}
fn between(start: u32, end: u32, stride: usize) -> io::Result<usize> {
    let length = end
        .checked_sub(start)
        .ok_or_else(|| invalid("motion table order invalid"))? as usize;
    // (Whole records only: a tool-made motion can pad the table's end up
    // to the next table's alignment, as Motion.cs's integer division
    // allows for the key table.)
    count((length / stride) as u32)
}
fn table(bytes: &[u8], offset: u32, records: usize, stride: usize) -> io::Result<Table> {
    if records > 262144 {
        return Err(invalid("motion table count exceeds limit"));
    }
    Ok(Table {
        offset: offset as i32,
        stride,
        bytes: span(bytes, offset, records * stride)?.to_vec(),
    })
}
fn curves(bytes: &[u8], offset: u32, records: u32) -> io::Result<Vec<Curve>> {
    Ok(span(bytes, offset, count(records)? * 6)?
        .as_chunks::<6>()
        .0
        .iter()
        .map(|b| Curve {
            joint_id: half(b, 0),
            channel: b[2],
            key_count: b[3],
            key_start: half(b, 4) as u16,
        })
        .collect())
}
fn pool(bytes: &[u8], offset: u32, records: usize) -> io::Result<Vec<u32>> {
    Ok(span(bytes, offset, records * 4)?
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| u32::from_le_bytes(*b))
        .collect())
}
pub fn read_interpolated(bytes: &[u8]) -> io::Result<InterpolatedMotion> {
    if bytes.len() > 32 * 1024 * 1024 {
        return Err(invalid("motion exceeds 32 MiB"));
    }
    let body = bytes
        .get(0x90..)
        .ok_or_else(|| invalid("motion reserved area absent"))?;
    let header = words::<4>(span(body, 0, 16)?);
    let attachments = attachment_list(body, header);
    if header[0] == 1 {
        let raw = crate::raw_motion::read(bytes)?;
        let empty = |stride| Table {
            offset: 0,
            stride,
            bytes: Vec::new(),
        };
        return Ok(InterpolatedMotion {
            header_words: header,
            interpolated_header_words: Vec::new(),
            bone_count: raw.bone_count,
            total_bone_count: raw.bone_count,
            initial_poses: Vec::new(),
            forward_curves: Vec::new(),
            inverse_curves: Vec::new(),
            keys: Vec::new(),
            key_tail_bytes: Vec::new(),
            time_bits: Vec::new(),
            value_bits: Vec::new(),
            tangent_bits: Vec::new(),
            constraints: empty(12),
            activations: empty(8),
            limiters: empty(48),
            expressions: empty(8),
            expression_nodes: empty(12),
            helpers: empty(64),
            joints: empty(4),
            root: empty(84),
            external_effectors: empty(2),
            extra_sha256: raw.extra_sha256.clone(),
            extra_size: raw.extra_size,
            attachments,
            eval_plan: Default::default(),
            raw: Some(raw),
        });
    }
    if header[0] != 0 {
        return Err(invalid("unsupported skeletal motion type"));
    }
    let h = words::<40>(span(body, 16, 160)?);
    let bone_count = count(h[0] & 65535)?;
    let total_bone_count = count(h[0] >> 16)?;
    if bone_count == 0
        || bone_count > 2048
        || total_bone_count < bone_count
        || total_bone_count > 4096
    {
        return Err(invalid("motion bone counts invalid"));
    }
    let initial_poses = span(body, h[5], count(h[6])? * 8)?
        .as_chunks::<8>()
        .0
        .iter()
        .map(|b| InitialPose {
            bone_id: half(b, 0),
            channel: half(b, 2),
            value_bits: u32::from_le_bytes(b[4..8].try_into().unwrap()),
        })
        .collect::<Vec<_>>();
    let forward_curves = curves(body, h[8], h[9])?;
    let inverse_curves = curves(body, h[10], h[11])?;
    // Motion.cs uses integer division for this extent. KeyTimeOffset can include
    // alignment bytes after the final complete key; retain them separately.
    let key_length = h[13]
        .checked_sub(h[12])
        .ok_or_else(|| invalid("motion key table order invalid"))? as usize;
    let mut key_count = count((key_length / 8) as u32)?;
    let mut key_span = span(body, h[12], key_length)?;
    // The game reads a curve's keys by index from the table's start with
    // no bound (the table's length is in no header word; only the next
    // table's offset is). A motion edited by hand can have curves whose
    // keys run past that offset; they are read where the indices point,
    // as long as the motion holds them.
    let reached = forward_curves
        .iter()
        .chain(&inverse_curves)
        .map(|curve| usize::from(curve.key_start) + curve.key_count as usize)
        .max()
        .unwrap_or(0);
    let stated = key_count;
    if reached > key_count
        && let Ok(longer) = span(body, h[12], reached * 8)
    {
        key_count = reached;
        key_span = longer;
    }
    let keys = key_span[..key_count * 8]
        .as_chunks::<8>()
        .0
        .iter()
        .map(|b| std::array::from_fn(|i| half(b, i * 2)))
        .collect::<Vec<_>>();
    let time_bits = pool(body, h[13], count(h[4])?)?;
    let value_bits = pool(body, h[14], between(h[14], h[15], 4)?)?;
    let tangent_bits = pool(body, h[15], between(h[15], h[16], 4)?)?;
    let constraints = table(body, h[16], count(h[17])?, 12)?;
    let mut activation_count = 0usize;
    let mut limiter_count = 0usize;
    for record in constraints.bytes.as_chunks::<12>().0 {
        let activations = usize::try_from(half(record, 8))
            .map_err(|_| invalid("negative motion activation count"))?;
        activation_count += activations;
        limiter_count = limiter_count.max((i32::from(half(record, 6)) + 1).max(0) as usize);
    }
    let activations = table(body, h[18], activation_count, 8)?;
    let limiters = table(body, h[19], limiter_count, 48)?;
    let expressions = table(body, h[20], count(h[21])?, 8)?;
    let expression_nodes = table(body, h[22], count(h[23])?, 12)?;
    let helpers = table(body, h[2], total_bone_count - bone_count, 64)?;
    let joints = table(body, h[3], total_bone_count, 4)?;
    let root = table(body, h[7], 1, 84)?;
    let mut external_count = 0;
    let mut cursor = h[36];
    // The list runs to the extra block, or to the end of the motion when
    // there is none (header[2] == 0); the exe reads it with no bound at all
    // (FUN_1401d3b80, header +0xa0). Stopping at header[2] alone lost every
    // list in a motion without an extra block (M_EX640, M_EX730).
    let list_end = if header[2] > 0 {
        header[2]
    } else {
        u32::try_from(body.len()).map_err(|_| invalid("motion too large"))?
    };
    while cursor.checked_add(2).is_some_and(|next| next <= list_end) {
        let value = half(span(body, cursor, 2)?, 0);
        if value == 0 {
            break;
        }
        external_count += 1;
        if external_count > 4096 {
            return Err(invalid("external effector count exceeds limit"));
        }
        cursor = cursor
            .checked_add(2)
            .ok_or_else(|| invalid("effector offset overflow"))?;
    }
    let external_effectors = table(body, h[36], external_count, 2)?;
    let extra = span(body, header[2], count(header[3])?)?;
    for curve in forward_curves.iter().chain(&inverse_curves) {
        let start = usize::from(curve.key_start);
        if start + curve.key_count as usize > keys.len() {
            return Err(invalid("curve key range outside table"));
        }
    }
    Ok(InterpolatedMotion {
        raw: None,
        header_words: header,
        interpolated_header_words: h.to_vec(),
        bone_count,
        total_bone_count,
        initial_poses,
        forward_curves,
        inverse_curves,
        keys,
        key_tail_bytes: if key_count == stated {
            key_span[key_count * 8..].to_vec()
        } else {
            Vec::new()
        },
        time_bits,
        value_bits,
        tangent_bits,
        constraints,
        activations,
        limiters,
        expressions,
        expression_nodes,
        helpers,
        joints,
        root,
        external_effectors,
        extra_sha256: format!("{:x}", Sha256::digest(extra)),
        extra_size: extra.len(),
        attachments,
        eval_plan: Default::default(),
    })
}

impl InterpolatedMotion {
    /// Key `index` as (time, value, in-tangent, out-tangent).
    pub(crate) fn key_record(&self, index: usize) -> io::Result<[f32; 4]> {
        self.key(index)
    }
    fn key(&self, index: usize) -> io::Result<[f32; 4]> {
        let key = self
            .keys
            .get(index)
            .ok_or_else(|| invalid("sample key absent"))?;
        // Pinned legacy Motion.Read clamps time/value indices at the upper end.
        // Negative indices and empty pools are rejected rather than repaired.
        let clamped = |pool: &[u32], index: i16| -> io::Result<f32> {
            let index =
                usize::try_from(index).map_err(|_| invalid("negative sample pool index"))?;
            let last = pool
                .len()
                .checked_sub(1)
                .ok_or_else(|| invalid("empty sample pool"))?;
            Ok(f32::from_bits(pool[index.min(last)]))
        };
        // A tangent index past the pool (a motion edited by hand; the
        // installed ones stay inside) takes the pool's last, as the time
        // and value indices do; with no pool, a flat tangent.
        // [rewrite design: the original reads on past the pool]
        let tangent = |index: i16| -> io::Result<f32> {
            let index =
                usize::try_from(index).map_err(|_| invalid("negative sample pool index"))?;
            Ok(self
                .tangent_bits
                .get(index)
                .or(self.tangent_bits.last())
                .map_or(0.0, |&bits| f32::from_bits(bits)))
        };
        let values = [
            clamped(&self.time_bits, key[0] >> 2)?,
            clamped(&self.value_bits, key[1])?,
            tangent(key[2])?,
            tangent(key[3])?,
        ];
        if values.iter().any(|v| !v.is_finite()) {
            return Err(invalid("nonfinite sample key"));
        }
        Ok(values)
    }
    /// Samples explicit integer frames using only the pinned basic FK consumer.
    /// There is no implicit clock/loop or installed-runtime qualification.
    pub fn sample_fk(
        &self,
        bones: &[crate::model_skeleton::BoneRecord],
        frame: u32,
    ) -> io::Result<Vec<LocalPose>> {
        if self.raw.is_some() {
            return Err(invalid(
                "raw matrices require stored-matrix inspection sampling",
            ));
        }
        if bones.len() != self.bone_count || frame > 16_777_216 {
            return Err(invalid("sample skeleton/frame mismatch"));
        }
        let mut locals = vec![LocalPose::default(); self.total_bone_count];
        for (local, bone) in locals.iter_mut().zip(bones) {
            let t = bone.transform_bits.map(f32::from_bits);
            if t.iter().any(|v| !v.is_finite()) {
                return Err(invalid("nonfinite sample bone"));
            }
            local.rotation.copy_from_slice(&t[4..7]);
            local.translation.copy_from_slice(&t[8..11]);
        }
        let apply =
            |locals: &mut [LocalPose], joint: i16, channel: u8, value: f32| -> io::Result<()> {
                if !(3..=8).contains(&channel) {
                    return Ok(());
                } // Scale is ignored by this public consumer.
                let local = usize::try_from(joint)
                    .ok()
                    .and_then(|i| locals.get_mut(i))
                    .ok_or_else(|| invalid("sample joint outside skeleton"))?;
                if !value.is_finite() {
                    return Err(invalid("nonfinite interpolated sample"));
                }
                if channel < 6 {
                    local.rotation[(channel - 3) as usize] = value;
                } else {
                    local.translation[(channel - 6) as usize] = value;
                }
                Ok(())
            };
        for pose in &self.initial_poses {
            // Initial-pose channels are signed full words, unlike curve flags.
            if (3..=8).contains(&pose.channel) {
                apply(
                    &mut locals,
                    pose.bone_id,
                    pose.channel as u8,
                    f32::from_bits(pose.value_bits),
                )?;
            }
        }
        for curve in &self.forward_curves {
            let start = usize::from(curve.key_start);
            let end = start
                .checked_add(curve.key_count as usize)
                .filter(|&end| end <= self.keys.len())
                .ok_or_else(|| invalid("sample curve range invalid"))?;
            for index in (start..end).rev() {
                let left = self.key(index)?;
                if (frame as f32) < left[0] {
                    continue;
                }
                let right = self.key(if index + 1 < end { index + 1 } else { start })?;
                let kind = self.keys[index][0] & 3;
                let value = if kind == 0 {
                    left[1]
                } else {
                    let delta = right[0] - left[0];
                    if delta == 0. {
                        return Err(invalid(
                            "public FK has undefined zero-duration interpolation",
                        ));
                    }
                    let n = (frame as f32 - left[0]) / delta;
                    if kind == 1 {
                        left[1] * (1. - n) + right[1] * n
                    } else {
                        let n2 = n * n;
                        let n3 = n2 * n;
                        (2. * n3 - 3. * n2 + 1.) * left[1]
                            + (n3 - 2. * n2 + n) * left[2]
                            + (-2. * n3 + 3. * n2) * right[1]
                            + (n3 - n2) * left[3]
                    }
                };
                apply(&mut locals, curve.joint_id, curve.channel & 15, value)?;
                break;
            }
        }
        locals.truncate(bones.len());
        Ok(locals)
    }
}

#[derive(Clone)]
pub struct SelectedMotion {
    pub slot: usize,
    pub sha256: String,
    pub motion: InterpolatedMotion,
    pub triggers: Vec<crate::motion_trigger::SelectedTriggers>,
}
impl SelectedMotion {
    /// See [`crate::raw_motion::RawMotion::held`].
    pub fn held(matrices: Vec<[u32; 16]>) -> Self {
        let table = || Table {
            offset: 0,
            stride: 0,
            bytes: Vec::new(),
        };
        let bone_count = matrices.len();
        SelectedMotion {
            slot: 0,
            sha256: String::new(),
            motion: InterpolatedMotion {
                raw: Some(crate::raw_motion::RawMotion::held(matrices)),
                header_words: [0; 4],
                interpolated_header_words: Vec::new(),
                bone_count,
                total_bone_count: bone_count,
                initial_poses: Vec::new(),
                forward_curves: Vec::new(),
                inverse_curves: Vec::new(),
                keys: Vec::new(),
                key_tail_bytes: Vec::new(),
                time_bits: Vec::new(),
                value_bits: Vec::new(),
                tangent_bits: Vec::new(),
                constraints: table(),
                activations: table(),
                limiters: table(),
                expressions: table(),
                expression_nodes: table(),
                helpers: table(),
                joints: table(),
                root: table(),
                external_effectors: table(),
                extra_sha256: String::new(),
                extra_size: 0,
                attachments: Vec::new(),
                eval_plan: Default::default(),
            },
            triggers: Vec::new(),
        }
    }
}
/// Fresh source-bound inspection admission; selections are locators, not proof
/// of installed action routing or supported gameplay.
pub fn read_selected(
    source: &crate::probe_source::ProbeSource,
    path: &std::path::Path,
) -> Result<Vec<SelectedMotion>, Box<dyn std::error::Error>> {
    use std::{fs::File, io::Read};
    #[derive(serde::Deserialize)]
    struct Selection {
        schema_version: u32,
        source_content_identity: String,
        index: String,
        ordinal: usize,
        name_hash: [u8; 16],
        slots: Vec<usize>,
    }
    let mut bytes = Vec::new();
    File::open(path)?.take(1_048_577).read_to_end(&mut bytes)?;
    if bytes.len() > 1_048_576 {
        return Err("motion selection exceeds limit".into());
    }
    let selected: Selection = serde_json::from_slice(&bytes)?;
    if selected.schema_version != 1
        || selected.source_content_identity != source.content_identity()
        || selected.slots.is_empty()
        || selected.slots.len() > 8
        || selected
            .slots
            .iter()
            .enumerate()
            .any(|(i, slot)| selected.slots[..i].contains(slot))
    {
        return Err("motion selection identity/count invalid".into());
    }
    source.verify_full_source()?;
    read_slots(
        source,
        &selected.index,
        selected.ordinal,
        selected.name_hash,
        &selected.slots,
    )
}

/// One motion archive (an ANB BAR holding one type-9 motion and its
/// triggers), tagged with `slot`.
pub fn read_anb(anb: &[u8], slot: usize) -> Result<SelectedMotion, Box<dyn std::error::Error>> {
    let nested = crate::bar::read_bar(anb)?;
    let entries: Vec<_> = nested
        .entries
        .iter()
        .filter(|e| e.entry_type == 9 && e.offset > 0 && e.size > 0)
        .collect();
    if entries.len() != 1 {
        return Err("one nested motion required".into());
    }
    let entry = entries[0];
    let payload = &anb[entry.offset as usize..entry.offset as usize + entry.size as usize];
    Ok(SelectedMotion {
        slot,
        sha256: format!("{:x}", Sha256::digest(payload)),
        motion: read_interpolated(payload)?,
        triggers: crate::motion_trigger::inspect_anb(anb)?,
    })
}

/// Motions at explicit BAR slots of a motion set. Sets whose header byte
/// +0xc bit 0 is clear (e.g. M_EX020.mset) index slots directly by motion id
/// (executable FUN_1403c7c50 / FUN_14040d7d0).
pub fn read_slots(
    source: &crate::probe_source::ProbeSource,
    index: &str,
    ordinal: usize,
    name_hash: [u8; 16],
    slots: &[usize],
) -> Result<Vec<SelectedMotion>, Box<dyn std::error::Error>> {
    if slots.is_empty() || slots.len() > 32 {
        return Err("motion slot count invalid".into());
    }
    let mut checked = source.open_index(index)?;
    let entry = checked
        .inventory
        .entries
        .get(ordinal)
        .filter(|e| e.name_hash == name_hash)
        .ok_or("motion source entry mismatch")?;
    let original = crate::original_payload::read_original(&mut checked.reader, entry)?;
    let table = crate::bar::read_bar(&original.bytes)?;
    let mut result = Vec::new();
    for &slot in slots {
        let entry = table
            .entries
            .get(slot)
            .filter(|e| e.offset > 0 && e.size > 0)
            .ok_or("motion slot absent/dummy")?;
        let anb = original
            .bytes
            .get(entry.offset as usize..entry.offset as usize + entry.size as usize)
            .ok_or("motion slot exceeds set")?;
        result.push(read_anb(anb, slot)?);
    }
    checked.verify_unchanged()?;
    Ok(result)
}

/// Like [`read_slots`], reading the set once; an absent or dummy slot gives
/// `None` (any count). A weapon plays the slot its owner plays
/// (FUN_1403c8cd0 hands the slot down to the child controllers).
pub fn read_slots_optional(
    source: &crate::probe_source::ProbeSource,
    index: &str,
    ordinal: usize,
    name_hash: [u8; 16],
    slots: &[usize],
) -> Result<Vec<Option<SelectedMotion>>, Box<dyn std::error::Error>> {
    if slots.len() > 1024 {
        return Err("motion slot count invalid".into());
    }
    source.verify_full_source()?;
    let mut checked = source.open_index(index)?;
    let entry = checked
        .inventory
        .entries
        .get(ordinal)
        .filter(|e| e.name_hash == name_hash)
        .ok_or("motion source entry mismatch")?;
    let original = crate::original_payload::read_original(&mut checked.reader, entry)?;
    let table = crate::bar::read_bar(&original.bytes)?;
    let mut result = Vec::new();
    for &slot in slots {
        let Some(entry) = table
            .entries
            .get(slot)
            .filter(|e| e.offset > 0 && e.size > 0)
        else {
            result.push(None);
            continue;
        };
        let anb = original
            .bytes
            .get(entry.offset as usize..entry.offset as usize + entry.size as usize)
            .ok_or("motion slot exceeds set")?;
        result.push(Some(read_anb(anb, slot)?));
    }
    checked.verify_unchanged()?;
    Ok(result)
}

/// FUN_1403e6230's slot of `id` in a set: with bit 0 of the set's header +0xc
/// its variant 2, then 3, 1, 0 when that slot is empty; else the id itself.
pub fn variant_slot(variants: bool, id: u16, present: impl Fn(usize) -> bool) -> Option<usize> {
    let id = usize::from(id);
    if !variants {
        return present(id).then_some(id);
    }
    [2, 3, 1, 0]
        .iter()
        .map(|k| id * 4 + k)
        .find(|&s| present(s))
}

/// Motion `id` of a `_MEMO` set (the Journal's model pages), by
/// [`variant_slot`].
pub fn read_memo_motion(
    source: &crate::probe_source::ProbeSource,
    index: &str,
    ordinal: usize,
    name_hash: [u8; 16],
    id: u16,
) -> Result<Option<SelectedMotion>, Box<dyn std::error::Error>> {
    source.verify_full_source()?;
    let mut checked = source.open_index(index)?;
    let entry = checked
        .inventory
        .entries
        .get(ordinal)
        .filter(|e| e.name_hash == name_hash)
        .ok_or("motion source entry mismatch")?;
    let original = crate::original_payload::read_original(&mut checked.reader, entry)?;
    let table = crate::bar::read_bar(&original.bytes)?;
    let variants = original.bytes.get(0xc).is_some_and(|b| b & 1 != 0);
    let present = |slot: usize| {
        table
            .entries
            .get(slot)
            .is_some_and(|e| e.offset > 0 && e.size > 0)
    };
    let selected = match variant_slot(variants, id, present) {
        Some(slot) => {
            let e = &table.entries[slot];
            let anb = original
                .bytes
                .get(e.offset as usize..e.offset as usize + e.size as usize)
                .ok_or("motion slot exceeds set")?;
            Some(read_anb(anb, slot)?)
        }
        None => None,
    };
    checked.verify_unchanged()?;
    Ok(selected)
}

/// Like [`read_slots`] for each slot on its own, reading the set once: a
/// slot that is absent, a dummy or does not read gives `None`, as separate
/// `read_slots` calls of one slot each would have failed.
pub fn read_slots_each(
    source: &crate::probe_source::ProbeSource,
    index: &str,
    ordinal: usize,
    name_hash: [u8; 16],
    slots: &[usize],
) -> Result<Vec<Option<SelectedMotion>>, Box<dyn std::error::Error>> {
    let mut checked = source.open_index(index)?;
    let entry = checked
        .inventory
        .entries
        .get(ordinal)
        .filter(|e| e.name_hash == name_hash)
        .ok_or("motion source entry mismatch")?;
    let original = crate::original_payload::read_original(&mut checked.reader, entry)?;
    let table = crate::bar::read_bar(&original.bytes)?;
    let result = slots
        .iter()
        .map(|&slot| {
            let entry = table
                .entries
                .get(slot)
                .filter(|e| e.offset > 0 && e.size > 0)?;
            let anb = original
                .bytes
                .get(entry.offset as usize..entry.offset as usize + entry.size as usize)?;
            read_anb(anb, slot).ok()
        })
        .collect();
    checked.verify_unchanged()?;
    Ok(result)
}

/// Public slot chooser from pinned OpenKH MotionSet.GetMotionSetIndex: four
/// variant slots per motion ID, probed in a mode-dependent order.
pub fn motion_set_index(
    present: impl Fn(usize) -> bool,
    motion_id: u16,
    battle: bool,
    has_weapon: bool,
) -> Option<usize> {
    const MODE_TABLE: [usize; 16] = [0, 1, 3, 2, 1, 0, 2, 3, 2, 3, 1, 0, 3, 2, 0, 1];
    let mut mode = if battle { 1 } else { 2 };
    if has_weapon {
        mode ^= 1;
    }
    (0..4)
        .map(|i| MODE_TABLE[mode * 4 + i] + motion_id as usize * 4)
        .find(|&slot| present(slot))
}

/// One source-bound motion set resolved by motion ID through the public slot
/// chooser. The chooser is a public lead, not observed installed routing.
#[derive(Clone)]
pub struct MotionSetSelection {
    pub index: String,
    pub ordinal: usize,
    pub name_hash: [u8; 16],
    pub battle: bool,
    pub has_weapon: bool,
}
/// The last few motion sets' decoded bytes by index, ordinal, name hash
/// and package offset: a load reads one set many times (Sora's kit about
/// ten), and each read decompressed the whole set. The source checks still
/// run on every read; `release_motion_sets` drops the bytes after a load.
type SetKey = (String, usize, [u8; 16], u64);
static SETS: std::sync::Mutex<Vec<(SetKey, std::sync::Arc<Vec<u8>>)>> =
    std::sync::Mutex::new(Vec::new());
const KEPT_SETS: usize = 3;

fn set_bytes<R: std::io::Read + std::io::Seek>(
    reader: &mut R,
    entry: &crate::HedEntry,
    selection: &MotionSetSelection,
) -> io::Result<std::sync::Arc<Vec<u8>>> {
    let key: SetKey = (
        selection.index.clone(),
        selection.ordinal,
        selection.name_hash,
        entry.package_offset,
    );
    // (A read with the mods set aside takes the installed set, and what it
    // reads is not kept as the set of that name.)
    if crate::mod_files::set_aside() {
        return Ok(std::sync::Arc::new(
            crate::original_payload::read_original(reader, entry)?.bytes,
        ));
    }
    if let Some((_, bytes)) = SETS
        .lock()
        .expect("motion set cache")
        .iter()
        .find(|(k, _)| *k == key)
    {
        return Ok(bytes.clone());
    }
    let bytes = std::sync::Arc::new(crate::original_payload::read_original(reader, entry)?.bytes);
    let mut sets = SETS.lock().expect("motion set cache");
    if !sets.iter().any(|(k, _)| *k == key) {
        if sets.len() == KEPT_SETS {
            sets.remove(0);
        }
        sets.push((key, bytes.clone()));
    }
    Ok(bytes)
}

/// Drops the motion sets `read_motion_ids` keeps between reads.
pub fn release_motion_sets() {
    SETS.lock().expect("motion set cache").clear();
}

/// Motions `motion_ids` of the set. A mod's set that lacks one of them, or
/// holds one that does not read, leaves the game's own set in use for this
/// read (`mod_files::or_installed`).
pub fn read_motion_ids(
    source: &crate::probe_source::ProbeSource,
    selection: &MotionSetSelection,
    motion_ids: &[u16],
) -> Result<Vec<SelectedMotion>, Box<dyn std::error::Error>> {
    crate::mod_files::or_installed(&selection.name_hash, "motion set", || {
        read_motion_ids_as_read(source, selection, motion_ids)
    })
}

fn read_motion_ids_as_read(
    source: &crate::probe_source::ProbeSource,
    selection: &MotionSetSelection,
    motion_ids: &[u16],
) -> Result<Vec<SelectedMotion>, Box<dyn std::error::Error>> {
    if motion_ids.is_empty() || motion_ids.len() > 32 {
        return Err("motion ID selection count invalid".into());
    }
    source.verify_full_source()?;
    let mut checked = source.open_index(&selection.index)?;
    let entry = checked
        .inventory
        .entries
        .get(selection.ordinal)
        .filter(|e| e.name_hash == selection.name_hash)
        .ok_or("motion source entry mismatch")?;
    let original = set_bytes(&mut checked.reader, entry, selection)?;
    let table = crate::bar::read_bar(&original)?;
    let present = |slot: usize| {
        table
            .entries
            .get(slot)
            .is_some_and(|e| e.offset > 0 && e.size > 0)
    };
    let mut result = Vec::new();
    for &id in motion_ids {
        let slot = motion_set_index(present, id, selection.battle, selection.has_weapon)
            .ok_or("motion ID has no populated slot")?;
        let entry = &table.entries[slot];
        let anb = original
            .get(entry.offset as usize..entry.offset as usize + entry.size as usize)
            .ok_or("motion slot exceeds set")?;
        result.push(read_anb(anb, slot)?);
    }
    checked.verify_unchanged()?;
    Ok(result)
}

/// Like [`read_motion_ids`], reading the set once; an id with no populated
/// slot gives `None` instead of failing (any count).
pub fn read_motion_ids_optional(
    source: &crate::probe_source::ProbeSource,
    selection: &MotionSetSelection,
    motion_ids: &[u16],
) -> Result<Vec<Option<SelectedMotion>>, Box<dyn std::error::Error>> {
    if motion_ids.len() > 1024 {
        return Err("motion ID selection count invalid".into());
    }
    source.verify_full_source()?;
    let mut checked = source.open_index(&selection.index)?;
    let entry = checked
        .inventory
        .entries
        .get(selection.ordinal)
        .filter(|e| e.name_hash == selection.name_hash)
        .ok_or("motion source entry mismatch")?;
    let original = set_bytes(&mut checked.reader, entry, selection)?;
    let table = crate::bar::read_bar(&original)?;
    let present = |slot: usize| {
        table
            .entries
            .get(slot)
            .is_some_and(|e| e.offset > 0 && e.size > 0)
    };
    let mut result = Vec::new();
    for &id in motion_ids {
        let Some(slot) = motion_set_index(present, id, selection.battle, selection.has_weapon)
        else {
            result.push(None);
            continue;
        };
        let entry = &table.entries[slot];
        let anb = original
            .get(entry.offset as usize..entry.offset as usize + entry.size as usize)
            .ok_or("motion slot exceeds set")?;
        match read_anb(anb, slot) {
            Ok(motion) => result.push(Some(motion)),
            // A motion of a mod's set that does not read is one the set
            // does not have: the caller's stand-in plays in its place.
            Err(error) if crate::mod_files::provides(&selection.name_hash) => {
                eprintln!("A mod's motion set: slot {slot} (motion {id:#x}) left out: {error}");
                result.push(None);
            }
            Err(error) => return Err(error),
        }
    }
    checked.verify_unchanged()?;
    Ok(result)
}

impl InterpolatedMotion {
    /// Public FrameData words (FrameStart, FrameEnd, FramePerSecond,
    /// FrameReturn) at interpolated header words 32..35. Key times in this
    /// set use twice the declared 30-per-second frame units.
    pub fn frame_window(&self) -> io::Result<(f32, f32, f32, f32)> {
        if let Some(raw) = &self.raw {
            return raw.frame_window();
        }
        let word = |i: usize| {
            self.interpolated_header_words
                .get(i)
                .map(|&w| f32::from_bits(w))
                .filter(|v| v.is_finite())
                .ok_or_else(|| invalid("motion frame window absent"))
        };
        Ok((word(32)?, word(33)?, word(34)?, word(35)?))
    }
}
