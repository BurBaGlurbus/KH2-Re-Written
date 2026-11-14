//! Lossless type-1 VU data views following the pinned public VpuPacket reader,
//! and the type-2 shadow-model packet (`read_type2_data`, read from the
//! installed models' packets). No bind transform, vertex skinning or
//! triangles inferred here.
use serde::Serialize;
use std::io;

#[derive(Debug, Serialize)]
pub struct VpuData {
    pub normal_words: Option<[i32; 2]>,
    pub matrix_counts: Vec<i32>,
    pub strips: Vec<[i32; 4]>,
    pub vertex_bits: Vec<[u32; 4]>,
    pub colors: Vec<[i32; 4]>,
    pub normal_bits: Vec<[u32; 4]>,
    pub weight_group_counts: Vec<i32>,
    pub weighted_indices: Vec<Vec<Vec<i32>>>,
}
fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
fn scalar_words(memory: &[u8], offset: usize, count: usize) -> io::Result<Vec<i32>> {
    let end = offset
        .checked_add(
            count
                .checked_mul(4)
                .ok_or_else(|| invalid("VU count overflow"))?,
        )
        .ok_or_else(|| invalid("VU range overflow"))?;
    let bytes = memory
        .get(offset..end)
        .ok_or_else(|| invalid("VU range exceeds memory"))?;
    Ok(bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|w| i32::from_le_bytes(*w))
        .collect())
}
fn area(memory: &[u8], offset: i32, count: i32, stride: usize) -> io::Result<Vec<i32>> {
    if offset < 0 || count < 0 {
        return Err(invalid("negative VU range"));
    }
    scalar_words(memory, offset as usize * 16, count as usize * stride)
}
fn records(words: Vec<i32>) -> Vec<[i32; 4]> {
    words.as_chunks::<4>().0.to_vec()
}
fn bits(words: Vec<i32>) -> Vec<[u32; 4]> {
    records(words)
        .into_iter()
        .map(|w| w.map(|n| n as u32))
        .collect()
}
pub fn read_type1_data(memory: &[u8]) -> io::Result<Option<VpuData>> {
    read_data(memory, false)
}

/// A shadow model's packet (type 2; the linked type-4 model block, drawn by
/// the exe's shadow pass FUN_1401d13b0). Its header, as the installed models
/// hold it: words 4/5 the strip count and offset (quadwords), 6 the
/// per-matrix vertex counts' offset, 8/9 the vertex count and offset, 11
/// the matrix count. Strips are (0, 0, vertex, flag) like type 1's without
/// UVs; vertices are bone-space points with w = 0, one bone each. No
/// colours, normals or weights.
pub fn read_type2_data(memory: &[u8]) -> io::Result<Option<VpuData>> {
    if memory.len() > crate::vif::MEMORY_BYTES {
        return Err(invalid("VU input exceeds 16 KiB"));
    }
    let header = scalar_words(memory, 0, 16)?;
    if header[0] != 2 {
        return Ok(None);
    }
    Ok(Some(VpuData {
        normal_words: None,
        matrix_counts: area(memory, header[6], header[11], 1)?,
        strips: records(area(memory, header[5], header[4], 4)?),
        vertex_bits: bits(area(memory, header[9], header[8], 4)?),
        colors: Vec::new(),
        normal_bits: Vec::new(),
        weight_group_counts: Vec::new(),
        weighted_indices: Vec::new(),
    }))
}

/// Includes the pinned map packet layout (type zero) when explicitly requested.
pub fn read_map_data(memory: &[u8]) -> io::Result<Option<VpuData>> {
    read_data(memory, true)
}

fn read_data(memory: &[u8], map: bool) -> io::Result<Option<VpuData>> {
    if memory.len() > crate::vif::MEMORY_BYTES {
        return Err(invalid("VU input exceeds 16 KiB"));
    }
    let header = scalar_words(memory, 0, 16)?;
    if header[0] != if map { 0 } else { 1 } {
        return Ok(None);
    }
    let has_normals =
        i64::from(header[13]) != i64::from(header[5]) + i64::from(header[4]) + i64::from(header[8]);
    let normal_words: Option<[i32; 2]> = if has_normals {
        Some(scalar_words(memory, 64, 2)?.try_into().unwrap())
    } else {
        None
    };
    let normal_bits = if let Some([count, offset]) = normal_words {
        bits(area(memory, offset, count, 4)?)
    } else {
        Vec::new()
    };
    let matrix_counts = area(memory, header[6], header[15], 1)?;
    let strips = records(area(memory, header[5], header[4], 4)?);
    let colors = records(area(memory, header[9], header[8], 4)?);
    let vertex_bits = bits(area(memory, header[13], header[12], 4)?);
    let weight_group_counts = area(memory, header[11], header[10], 1)?;
    if weight_group_counts.len() > 32
        || weight_group_counts
            .iter()
            .any(|&n| !(0..=4096).contains(&n))
    {
        return Err(invalid("VU weight groups exceed bounded profile"));
    }
    // Literal public reader route: continue after the weight-count array and
    // align each group. Its VertexIndexOffset field is preserved, not substituted.
    let mut cursor = header[11] as usize * 16 + weight_group_counts.len() * 4;
    let mut weighted_indices = Vec::new();
    for (group, &count) in weight_group_counts.iter().enumerate() {
        cursor = (cursor + 15) & !15;
        let width = group + 1;
        let values = scalar_words(memory, cursor, count as usize * width)?;
        cursor += values.len() * 4;
        weighted_indices.push(
            values
                .chunks_exact(width)
                .map(|entry| entry.to_vec())
                .collect(),
        );
    }
    Ok(Some(VpuData {
        normal_words,
        matrix_counts,
        strips,
        vertex_bits,
        colors,
        normal_bits,
        weight_group_counts,
        weighted_indices,
    }))
}
