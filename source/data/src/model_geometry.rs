//! Explicit public CPU topology profile. No bind pose, skinning or shadow mesh.
//! Adapted from pinned OpenKH VpuPacketExtensions and Kkdf2MdlxParser (NOTICE).
use crate::{model_packets::PacketGroup, model_skeleton::ModelStructure, vpu::VpuData};
use serde::Serialize;
use std::io;

pub const PROFILE: &str = "openkh_kkdf2_type1_topology_v1";
const MAX_ITEMS: usize = 262_144;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct PositionBinding {
    pub matrix_index: i32,
    pub vertex_index: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct VertexRef {
    pub vertex_index: usize,
    pub uv_index: usize,
}
#[derive(Debug, Serialize)]
pub struct GeometryPart {
    pub group_ordinal: usize,
    pub packet_ordinal: usize,
    pub texture_index: i32,
    pub is_opaque: bool,
    /// The mesh group's header word 0 (draw attributes; bit 0 = the
    /// translucent pass, bits 6..10 = part group).
    pub attributes: u32,
    pub vertex_base: usize,
    pub uv_base: usize,
    pub assignments: Vec<Vec<PositionBinding>>,
    pub uv_bits: Vec<[u32; 2]>,
    /// Each strip entry's vertex colour (VPU header words 8 / 9, one per
    /// strip entry like the UVs; 0x80 = 1.0), white where a packet has none.
    pub colours: Vec<[u8; 4]>,
    /// Each strip entry's normal, for a packet that has them (its header's
    /// vertex offset is past the strips and colours; count and offset at
    /// +0x40); empty otherwise.
    #[serde(skip)]
    pub normals: Vec<CornerNormal>,
    pub triangles: Vec<[VertexRef; 3]>,
}

/// A strip entry's normal: a direction in the space of one bone. The
/// record's fourth word is four times the bone's place in the packet's
/// matrix list (0, 4, 8... on the installed models, whose entries on one
/// matrix carry 0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CornerNormal {
    pub direction: [f32; 3],
    pub bone: u16,
}
#[derive(Debug, Serialize)]
pub struct Geometry {
    pub profile: &'static str,
    pub block_offset: usize,
    pub excluded_linked_groups: usize,
    pub parts: Vec<GeometryPart>,
    pub runtime_verified: bool,
}
fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
fn assignments(data: &VpuData, matrices: &[i32]) -> io::Result<Vec<Vec<PositionBinding>>> {
    // The packet's own header says how many bones it uses; entries of its
    // list past that are not read (tool-made models end a group's last
    // list with a spare one; OpenKH's Kkdf2MdlxParser indexes the list by
    // the packet's count the same way).
    let matrices = matrices
        .get(..data.matrix_counts.len())
        .filter(|used| used.iter().all(|&m| m >= 0))
        .ok_or_else(|| invalid("matrix-list/range disagreement"))?;
    let mut flat = Vec::new();
    for (&matrix_index, &count) in matrices.iter().zip(&data.matrix_counts) {
        if count < 0 || flat.len() + count as usize > data.vertex_bits.len() {
            return Err(invalid("matrix range exceeds coordinate array"));
        }
        for _ in 0..count {
            flat.push(PositionBinding {
                matrix_index,
                vertex_index: flat.len(),
            });
        }
    }
    if flat.len() != data.vertex_bits.len() {
        return Err(invalid("matrix ranges do not cover coordinates"));
    }
    if data.weighted_indices.is_empty() {
        return Ok(flat.into_iter().map(|binding| vec![binding]).collect());
    }
    if data.weighted_indices.len() > 32
        || data.weighted_indices.len() != data.weight_group_counts.len()
    {
        return Err(invalid("invalid weight-group shape"));
    }
    let mut result = Vec::new();
    let mut binding_count = 0;
    for (group, (entries, &count)) in data
        .weighted_indices
        .iter()
        .zip(&data.weight_group_counts)
        .enumerate()
    {
        if count < 0 || count as usize != entries.len() {
            return Err(invalid("weight-group count disagreement"));
        }
        for entry in entries {
            binding_count += entry.len();
            if entry.len() != group + 1 || binding_count > MAX_ITEMS {
                return Err(invalid("weight associations exceed profile"));
            }
            let mut bindings = Vec::new();
            for &index in entry {
                let binding = usize::try_from(index)
                    .ok()
                    .and_then(|i| flat.get(i))
                    .ok_or_else(|| invalid("weight coordinate index out of range"))?;
                bindings.push(*binding);
            }
            result.push(bindings);
        }
    }
    Ok(result)
}
pub fn read_geometry(bytes: &[u8]) -> io::Result<Geometry> {
    let structure = crate::model_skeleton::read_model_structure(bytes)?;
    let groups = crate::model_packets::read_packet_groups(bytes)?;
    assemble(&structure, &groups)
}
/// The model's shadow model: the linked type-4 block the body's header
/// points to at +0xc (FUN_1401c2680), which the field's shadow pass draws
/// in place of the body when there is one (FUN_1401d13b0). Its vertices
/// follow the body's bones. `None` when the model links none.
pub fn read_shadow_geometry(bytes: &[u8]) -> io::Result<Option<Geometry>> {
    let structure = crate::model_skeleton::read_model_structure(bytes)?;
    let groups = crate::model_packets::read_packet_groups(bytes)?;
    shadow_geometry(&structure, &groups)
}
/// `read_shadow_geometry` on an already read structure and packet groups.
pub fn shadow_geometry(
    structure: &ModelStructure,
    groups: &[PacketGroup],
) -> io::Result<Option<Geometry>> {
    let Some(shadow) = structure
        .blocks
        .iter()
        .skip(1)
        .find(|b| b.header_words[0] == 4)
    else {
        return Ok(None);
    };
    assemble_block(shadow, groups).map(Some)
}
fn assemble(structure: &ModelStructure, groups: &[PacketGroup]) -> io::Result<Geometry> {
    let root = structure
        .blocks
        .first()
        .ok_or_else(|| invalid("missing model root"))?;
    if root.offset != 0x90 || root.header_words[0] != 3 {
        return Err(invalid("unsupported topology root"));
    }
    assemble_block(root, groups)
}
fn assemble_block(
    root: &crate::model_skeleton::ModelBlock,
    groups: &[PacketGroup],
) -> io::Result<Geometry> {
    let root_groups: Vec<_> = groups
        .iter()
        .filter(|g| g.block_offset == root.offset)
        .collect();
    if root_groups.len() != root.group_headers.len() {
        return Err(invalid("root group count disagreement"));
    }
    let mut result = Geometry {
        profile: PROFILE,
        block_offset: root.offset,
        excluded_linked_groups: groups.len() - root_groups.len(),
        parts: Vec::new(),
        runtime_verified: false,
    };
    let mut ring: [Option<VertexRef>; 4] = [None; 4];
    let mut ring_index = 0;
    let mut vertex_base = 0;
    let mut uv_base = 0;
    let mut total_triangles = 0;
    let mut total_bindings = 0;
    for (ordinal, group) in root_groups.into_iter().enumerate() {
        if group.group_ordinal != ordinal {
            return Err(invalid("root group order disagreement"));
        }
        let matrix_lists: Vec<_> = group.matrix_entries.split(|&m| m == -1).collect();
        if matrix_lists.len() != group.packets.len() {
            return Err(invalid("matrix-list/packet count disagreement"));
        }
        let header = root.group_headers[ordinal];
        for (packet_ordinal, (packet, matrices)) in
            group.packets.iter().zip(matrix_lists).enumerate()
        {
            // A shadow model (block type 4) holds type-2 packets.
            let packet_type = if root.header_words[0] == 4 { 2 } else { 1 };
            if packet.vpu_header_words[0] != packet_type {
                return Err(invalid("root packet is outside type-1 topology"));
            }
            let data = packet
                .vpu_data
                .as_ref()
                .ok_or_else(|| invalid("missing type-1 data"))?;
            let assignments = assignments(data, matrices)?;
            total_bindings += assignments.iter().map(Vec::len).sum::<usize>();
            if vertex_base + assignments.len() > MAX_ITEMS
                || uv_base + data.strips.len() > MAX_ITEMS
                || total_bindings > MAX_ITEMS
            {
                return Err(invalid("cumulative geometry exceeds profile"));
            }
            let mut part = GeometryPart {
                group_ordinal: ordinal,
                packet_ordinal,
                texture_index: header[1],
                is_opaque: header[0] & 1 == 0,
                attributes: header[0] as u32,
                vertex_base,
                uv_base,
                assignments,
                uv_bits: Vec::new(),
                colours: Vec::new(),
                normals: Vec::new(),
                triangles: Vec::new(),
            };
            if data.normal_bits.len() == data.strips.len() {
                part.normals = data
                    .normal_bits
                    .iter()
                    .map(|n| CornerNormal {
                        direction: [n[0], n[1], n[2]].map(f32::from_bits),
                        bone: matrices
                            .get((n[3] / 4) as usize)
                            .and_then(|&m| u16::try_from(m).ok())
                            .unwrap_or(0),
                    })
                    .collect();
            }
            for (strip_ordinal, &[u, v, index, flag]) in data.strips.iter().enumerate() {
                if index < 0 || index as usize >= part.assignments.len() {
                    return Err(invalid("strip vertex index out of range"));
                }
                if ![0x00, 0x10, 0x20, 0x30].contains(&flag) {
                    return Err(invalid("unqualified strip function"));
                }
                ring[ring_index] = Some(VertexRef {
                    vertex_index: vertex_base + index as usize,
                    uv_index: uv_base + strip_ordinal,
                });
                ring_index = (ring_index + 1) & 3;
                for order in [[1, 3, 2], [1, 2, 3]] {
                    if (order[1] == 3 && [0x00, 0x20].contains(&flag))
                        || (order[1] == 2 && [0x00, 0x30].contains(&flag))
                    {
                        let triangle = order.map(|back| ring[(ring_index + 4 - back) & 3]);
                        let [Some(a), Some(b), Some(c)] = triangle else {
                            return Err(invalid("triangle references uninitialized strip ring"));
                        };
                        total_triangles += 1;
                        if total_triangles > MAX_ITEMS * 2 {
                            return Err(invalid("too many cumulative triangles"));
                        }
                        part.triangles.push([a, b, c]);
                    }
                }
                part.colours.push(
                    data.colors
                        .get(strip_ordinal)
                        .map_or([0x80; 4], |c| c.map(|v| v.clamp(0, 255) as u8)),
                );
                // Public expression uses integer /16 BEFORE float /256.
                part.uv_bits.push([
                    ((u / 16) as f32 / 256.0).to_bits(),
                    ((v / 16) as f32 / 256.0).to_bits(),
                ]);
            }
            vertex_base += part.assignments.len();
            uv_base += part.uv_bits.len();
            result.parts.push(part);
        }
    }
    Ok(result)
}
