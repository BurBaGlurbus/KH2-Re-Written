//! Bounded TEXA reader observations; no runtime slot, timing or sprite choice.
//! Adapted from pinned OpenKH TextureFooterData/TextureFrame/BitsUtil (NOTICE).
use crate::{model_texture, model_texture_routing::TexaHeader};
use serde::Serialize;
use std::{collections::HashSet, io};

pub const PROFILE: &str = "openkh_texa_bounded_frame_graph_v1";
const FRAME_BYTES: usize = 8;
#[derive(Serialize)]
pub struct FrameRecord {
    pub index: i32,
    pub body_offset: usize,
    pub words: [u16; 4],
    pub control: u16,
    pub frame_index_delta: i32,
    pub next_index: i32,
}
#[derive(Serialize)]
pub struct FrameGroup {
    pub first_position: u32,
    pub records: Vec<FrameRecord>,
    pub repeated_index: i32,
}
#[derive(Serialize)]
pub struct AnimationRecords {
    #[serde(flatten)]
    pub header: TexaHeader,
    pub slot_table: Vec<i16>,
    pub frame_group_offsets: Vec<u32>,
    pub frame_groups: Vec<FrameGroup>,
}
#[derive(Serialize)]
pub struct TextureAnimationRecords {
    pub profile: &'static str,
    pub fixed_frame_size: usize,
    pub animations: Vec<AnimationRecords>,
    pub runtime_verified: bool,
}
#[derive(Default)]
struct Budget {
    slots: usize,
    groups: usize,
    frames: usize,
}
fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
fn range(body: &[u8], offset: usize, length: usize) -> io::Result<&[u8]> {
    body.get(
        offset
            ..offset
                .checked_add(length)
                .ok_or_else(|| invalid("TEXA record range overflow"))?,
    )
    .ok_or_else(|| invalid("TEXA record exceeds its footer body"))
}
fn table(body: &[u8], offset: i32, count: usize, stride: usize) -> io::Result<&[u8]> {
    range(
        body,
        usize::try_from(offset).map_err(|_| invalid("negative TEXA table pointer"))?,
        count
            .checked_mul(stride)
            .ok_or_else(|| invalid("TEXA table length overflow"))?,
    )
}
fn read_body(body: &[u8], header: TexaHeader, budget: &mut Budget) -> io::Result<AnimationRecords> {
    let slots = header.header_u16[5]
        .checked_sub(header.header_u16[4])
        .map(|n| n as usize + 1)
        .ok_or_else(|| invalid("reversed TEXA slot range"))?;
    budget.slots = budget
        .slots
        .checked_add(slots)
        .filter(|&n| n <= 262_144)
        .ok_or_else(|| invalid("cumulative TEXA slot budget exceeded"))?;
    let groups = header.header_u16[6] as usize;
    budget.groups = budget
        .groups
        .checked_add(groups)
        .filter(|&n| n <= 4096)
        .ok_or_else(|| invalid("cumulative TEXA group budget exceeded"))?;
    let slot_table = table(body, header.header_i32[0], slots, 2)?
        .as_chunks::<2>()
        .0
        .iter()
        .map(|v| i16::from_le_bytes(*v))
        .collect();
    let frame_group_offsets: Vec<_> = table(body, header.header_i32[1], groups, 4)?
        .as_chunks::<4>()
        .0
        .iter()
        .map(|v| u32::from_le_bytes(*v))
        .collect();
    let mut frame_groups = Vec::with_capacity(groups);
    for &first_position in &frame_group_offsets {
        let mut visited = HashSet::new();
        let mut records = Vec::new();
        let mut index = 0i32;
        while visited.insert(index) {
            if records.len() >= 16_384 {
                return Err(invalid("TEXA frame group visit budget exceeded"));
            }
            budget.frames = budget
                .frames
                .checked_add(1)
                .filter(|&n| n <= 65_536)
                .ok_or_else(|| invalid("cumulative TEXA frame budget exceeded"))?;
            let position = i64::from(first_position) + i64::from(index) * FRAME_BYTES as i64;
            let body_offset = usize::try_from(position)
                .map_err(|_| invalid("TEXA relative frame points before body"))?;
            let bytes = range(body, body_offset, FRAME_BYTES)?;
            let words: [u16; 4] = std::array::from_fn(|i| {
                u16::from_le_bytes(bytes[i * 2..i * 2 + 2].try_into().unwrap())
            });
            let control = words[0] & 15;
            let frame_index_delta = i32::from((words[0] as i16) >> 4);
            let next_index = index
                .checked_add(if control == 2 || control == 3 {
                    frame_index_delta
                } else {
                    1
                })
                .ok_or_else(|| invalid("TEXA logical frame index overflow"))?;
            records.push(FrameRecord {
                index,
                body_offset,
                words,
                control,
                frame_index_delta,
                next_index,
            });
            index = next_index;
        }
        frame_groups.push(FrameGroup {
            first_position,
            records,
            repeated_index: index,
        });
    }
    Ok(AnimationRecords {
        header,
        slot_table,
        frame_group_offsets,
        frame_groups,
    })
}
/// Read only bounded recognized TEXA chunks, retaining every visited raw record.
/// Aliased groups/negative logical indices and unknown controls remain visible.
pub fn read_records(bytes: &[u8]) -> io::Result<TextureAnimationRecords> {
    let layout = model_texture::read_layout(bytes)?;
    // Reuse already qualified header/environment/sprite admission. Asset offset
    // zero is sufficient here: no base/replacement link is exposed or selected.
    let headers = crate::model_texture_routing::read_links(bytes, 0, &[])?.texa_headers;
    let mut budget = Budget::default();
    let mut animations = Vec::with_capacity(headers.len());
    for header in headers {
        let chunk = &layout.footer[header.footer_ordinal];
        let body = range(bytes, chunk.offset + 8, chunk.length)?;
        animations.push(read_body(body, header, &mut budget)?);
    }
    Ok(TextureAnimationRecords {
        profile: PROFILE,
        fixed_frame_size: FRAME_BYTES,
        animations,
        runtime_verified: false,
    })
}
