//! A character model's shadow model: the linked type-4 block (its packets
//! are VU type 2, `vpu::read_type2_data`) that the field's shadow pass draws
//! into the shadow texture in place of the body (FUN_1401d13b0 picks it
//! through FUN_1401c2680, the body header's +0xc). Every installed
//! character, enemy and weapon model checked links one (`model_shadow`
//! example). Its vertices follow the body's bones, one bone each.
use std::io;

/// The shadow model's triangles over bone-space vertices.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShadowModel {
    /// Each vertex: the body bone it follows and its point in that bone's
    /// space.
    pub vertices: Vec<(u16, [f32; 3])>,
    pub triangles: Vec<[u32; 3]>,
    /// The model file's name hash, when the loader knows it (the objentry
    /// shadow type is looked up by it).
    pub name_hash: Option<[u8; 16]>,
}

impl ShadowModel {
    fn from_geometry(
        geometry: &crate::model_geometry::Geometry,
        name_hash: Option<[u8; 16]>,
    ) -> io::Result<Self> {
        let mut model = ShadowModel {
            name_hash,
            ..Default::default()
        };
        for part in &geometry.parts {
            for assignment in &part.assignments {
                let [binding] = assignment.as_slice() else {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "shadow vertex with more than one bone",
                    ));
                };
                let bone = u16::try_from(binding.matrix_index)
                    .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "shadow bone"))?;
                model.vertices.push((bone, [0.; 3]));
            }
            model.triangles.extend(
                part.triangles
                    .iter()
                    .map(|t| t.map(|corner| corner.vertex_index as u32)),
            );
        }
        Ok(model)
    }

    /// Fills the vertex points from their packets' coordinates (kept apart
    /// from `from_geometry`, which only has the topology).
    fn with_points(mut self, points: Vec<[f32; 3]>) -> io::Result<Self> {
        if points.len() != self.vertices.len() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "shadow point count disagreement",
            ));
        }
        for (vertex, point) in self.vertices.iter_mut().zip(points) {
            vertex.1 = point;
        }
        Ok(self)
    }
}

/// The shadow model of a model payload with its points, `None` when it
/// links none.
pub fn read(bytes: &[u8], name_hash: Option<[u8; 16]>) -> io::Result<Option<ShadowModel>> {
    let structure = crate::model_skeleton::read_model_structure(bytes)?;
    let groups = crate::model_packets::read_packet_groups(bytes)?;
    from_parsed(&structure, &groups, name_hash)
}

/// `read` on an already read structure and packet groups.
pub fn from_parsed(
    structure: &crate::model_skeleton::ModelStructure,
    groups: &[crate::model_packets::PacketGroup],
    name_hash: Option<[u8; 16]>,
) -> io::Result<Option<ShadowModel>> {
    let Some(geometry) = crate::model_geometry::shadow_geometry(structure, groups)? else {
        return Ok(None);
    };
    let mut points = Vec::new();
    for part in &geometry.parts {
        let data = groups
            .iter()
            .find(|g| {
                g.block_offset == geometry.block_offset && g.group_ordinal == part.group_ordinal
            })
            .and_then(|g| g.packets.get(part.packet_ordinal))
            .and_then(|p| p.vpu_data.as_ref())
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "shadow packet missing"))?;
        for assignment in &part.assignments {
            let v = data
                .vertex_bits
                .get(assignment[0].vertex_index)
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "shadow point"))?;
            points.push([v[0], v[1], v[2]].map(f32::from_bits));
        }
    }
    ShadowModel::from_geometry(&geometry, name_hash)?
        .with_points(points)
        .map(Some)
}
