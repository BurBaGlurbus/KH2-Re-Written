//! Fresh source-bound research meshes. Positions/indices retain the explicit
//! public profiles; no installed material, normal, shadow or animation claim.
use crate::{
    model_geometry::Geometry,
    model_inspection_textures::{InspectionTextures, TextureMode, UvProfile, UvRoutes},
    model_pose::{ModelPose, PoseProfile},
    probe_source::ProbeSource,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs::File,
    io::{self, Read},
    path::Path,
    sync::Arc,
};

#[derive(Deserialize)]
struct SelectionFile {
    schema_version: u32,
    source_content_identity: String,
    selections: Vec<Selection>,
    inspect_model_geometry: bool,
    model_pose_profiles: Vec<PoseProfile>,
    #[serde(default)]
    inspect_model_textures: bool,
    #[serde(default)]
    model_texture_modes: Vec<TextureMode>,
    #[serde(default)]
    model_uv_profiles: Vec<UvProfile>,
}
#[derive(Deserialize)]
struct Selection {
    index: String,
    ordinal: usize,
    name_hash: [u8; 16],
}
#[derive(Serialize)]
pub struct InspectionPart {
    pub group_ordinal: usize,
    pub packet_ordinal: usize,
    pub texture_index: i32,
    pub source_is_opaque: bool,
    /// The mesh group's header word 0 ([`model_geometry::GeometryPart`]).
    #[serde(skip)]
    pub attributes: u32,
    pub indices: Vec<u32>,
    pub cross_part_corners: usize,
    /// The mesh's part group, bits 6..10 of its descriptor word 0 (what a
    /// script's `SeqPart` list names); filled by `read_models`.
    #[serde(skip)]
    pub mesh_group: u8,
    /// Each corner's vertex colour (in `indices` order; 0x80 = 1.0).
    #[serde(skip)]
    pub corner_colours: Vec<[u8; 4]>,
    /// Each corner's normal (in `indices` order) when the part's packets
    /// carry normals, else empty. A corner from a packet without them, in a
    /// part merged from several, has a direction of no length.
    #[serde(skip)]
    pub corner_normals: Vec<crate::model_geometry::CornerNormal>,
}

/// `corner_normals` brought to the length of `indices`.
fn pad_normals(part: &mut InspectionPart) {
    part.corner_normals.resize(
        part.indices.len(),
        crate::model_geometry::CornerNormal {
            direction: [0.; 3],
            bone: 0,
        },
    );
}
pub struct InspectionModel {
    pub index: String,
    pub ordinal: usize,
    pub bar_ordinal: usize,
    pub excluded_linked_groups: usize,
    pub parts: Vec<InspectionPart>,
    pub poses: Vec<ModelPose>,
    pub skinning: crate::model_pose::Skinning,
    pub textures: Option<Arc<InspectionTextures>>,
    pub texture_routes: Vec<UvRoutes>,
}
impl InspectionModel {
    /// The model of an object archive with no model entry: nothing to draw and
    /// no bones.
    pub fn empty() -> Self {
        let skinning = crate::model_pose::Skinning::default();
        let poses = skinning
            .bind_pose(crate::model_pose::PoseProfile::Modern)
            .into_iter()
            .collect();
        InspectionModel {
            index: String::new(),
            ordinal: 0,
            bar_ordinal: 0,
            excluded_linked_groups: 0,
            parts: Vec::new(),
            poses,
            skinning,
            textures: None,
            texture_routes: Vec::new(),
        }
    }
}

/// Part `i`'s texture in every UV profile.
fn part_key(routes: &[UvRoutes], i: usize) -> Vec<usize> {
    routes
        .iter()
        .map(|r| r.parts[i].environment_ordinal)
        .collect()
}

/// Parts with the same texture in every profile become one, in the order of
/// their first part; each keeps its corners and their UVs.
fn merge_by_texture(parts: &mut Vec<InspectionPart>, routes: &mut [UvRoutes]) {
    let mut first: Vec<(Vec<usize>, usize)> = Vec::new();
    let mut kept = 0;
    for i in 0..parts.len() {
        let key = part_key(routes, i);
        match first.iter().find(|(k, _)| *k == key).map(|f| f.1) {
            Some(into) => {
                // Normals stay in step with the corners.
                let lit =
                    !parts[i].corner_normals.is_empty() || !parts[into].corner_normals.is_empty();
                if lit {
                    pad_normals(&mut parts[i]);
                    pad_normals(&mut parts[into]);
                }
                let normals = std::mem::take(&mut parts[i].corner_normals);
                parts[into].corner_normals.extend(normals);
                let indices = std::mem::take(&mut parts[i].indices);
                parts[into].indices.extend(indices);
                let colours = std::mem::take(&mut parts[i].corner_colours);
                parts[into].corner_colours.extend(colours);
                parts[into].cross_part_corners += parts[i].cross_part_corners;
                for r in routes.iter_mut() {
                    let uvs = std::mem::take(&mut r.parts[i].expanded_uv_bits);
                    r.parts[into].expanded_uv_bits.extend(uvs);
                    r.parts[into].cross_part_uv_corners += r.parts[i].cross_part_uv_corners;
                }
            }
            None => {
                first.push((key, kept));
                parts.swap(kept, i);
                for r in routes.iter_mut() {
                    r.parts.swap(kept, i);
                    r.parts[kept].part_ordinal = kept;
                }
                kept += 1;
            }
        }
    }
    parts.truncate(kept);
    for r in routes.iter_mut() {
        r.parts.truncate(kept);
    }
}

impl InspectionModel {
    /// One part per texture, for a model drawn whole: each part is a mesh to
    /// upload and a draw, and a character's many small ones cost far more
    /// than their vertices. Not for code that selects parts (`mesh_group`,
    /// `attributes`).
    pub fn merge_parts_by_texture(&mut self) {
        merge_by_texture(&mut self.parts, &mut self.texture_routes);
    }

    pub fn texture_modes(&self) -> &[TextureMode] {
        self.textures
            .as_ref()
            .map_or(&[TextureMode::PartColors], |t| t.modes.as_slice())
    }
    pub fn uv_profile_count(&self) -> usize {
        self.texture_routes.len().max(1)
    }
}
fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
fn parts(geometry: &Geometry, poses: &[ModelPose]) -> io::Result<Vec<InspectionPart>> {
    if geometry.parts.is_empty() || poses.is_empty() || poses.len() > 2 {
        return Err(invalid("empty mesh or invalid explicit pose count"));
    }
    let count: usize = geometry
        .parts
        .iter()
        .map(|part| part.assignments.len())
        .sum();
    if count == 0
        || count > 262_144
        || poses.iter().any(|pose| {
            pose.position_bits.len() != count
                || pose
                    .position_bits
                    .iter()
                    .flatten()
                    .any(|&word| !f32::from_bits(word).is_finite())
        })
    {
        return Err(invalid("mesh/pose positions disagree or are nonfinite"));
    }
    let mut result = Vec::new();
    let mut vertex_base = 0;
    let mut corners = 0;
    for part in &geometry.parts {
        if part.vertex_base != vertex_base {
            return Err(invalid("noncontiguous global vertex bases"));
        }
        let end = vertex_base + part.assignments.len();
        let mut indices = Vec::new();
        let mut corner_colours = Vec::new();
        let mut corner_normals = Vec::new();
        let mut cross_part_corners = 0;
        for triangle in &part.triangles {
            for vertex in triangle {
                if vertex.vertex_index >= count {
                    return Err(invalid("global triangle position out of range"));
                }
                indices.push(vertex.vertex_index as u32);
                if !part.normals.is_empty() {
                    corner_normals.push(
                        vertex
                            .uv_index
                            .checked_sub(part.uv_base)
                            .and_then(|i| part.normals.get(i))
                            .copied()
                            .unwrap_or(crate::model_geometry::CornerNormal {
                                direction: [0.; 3],
                                bone: 0,
                            }),
                    );
                }
                corner_colours.push(
                    vertex
                        .uv_index
                        .checked_sub(part.uv_base)
                        .and_then(|i| part.colours.get(i))
                        .copied()
                        .unwrap_or([0x80; 4]),
                );
                cross_part_corners +=
                    usize::from(!(vertex_base..end).contains(&vertex.vertex_index));
            }
        }
        corners += indices.len();
        if corners > 524_288 * 3 {
            return Err(invalid("inspection triangle budget exceeded"));
        }
        result.push(InspectionPart {
            group_ordinal: part.group_ordinal,
            packet_ordinal: part.packet_ordinal,
            texture_index: part.texture_index,
            source_is_opaque: part.is_opaque,
            attributes: part.attributes,
            indices,
            cross_part_corners,
            mesh_group: 0,
            corner_colours,
            corner_normals,
        });
        vertex_base = end;
    }
    if corners == 0 {
        return Err(invalid("inspection model has no triangles"));
    }
    Ok(result)
}
/// Decode selected original BAR models only after a complete fresh source
/// scan. HD replacements and prior derived reports are not mesh inputs.
/// Images one inspection call may decode across its models.
const MAX_INSPECTION_TEXTURES: usize = 256;

pub fn read_selected_models(
    source: &ProbeSource,
    path: &Path,
) -> Result<Vec<InspectionModel>, Box<dyn std::error::Error>> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(1024 * 1024 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > 1024 * 1024 {
        return Err("model selection exceeds 1 MiB".into());
    }
    let selection: SelectionFile = serde_json::from_slice(&bytes)?;
    read_selection_models(source, selection)
}

/// One installed model by its HED identity, with the explicit profiles the
/// viewers and the test room use (legacy bind, original indexed textures,
/// integer-truncated UVs). Used for models named at run time.
pub fn read_model_at(
    source: &ProbeSource,
    index: &str,
    ordinal: usize,
    name_hash: [u8; 16],
) -> Result<Vec<InspectionModel>, Box<dyn std::error::Error>> {
    read_selection_models(
        source,
        SelectionFile {
            schema_version: 1,
            source_content_identity: source.content_identity().to_owned(),
            selections: vec![Selection {
                index: index.to_owned(),
                ordinal,
                name_hash,
            }],
            inspect_model_geometry: true,
            model_pose_profiles: vec![PoseProfile::Legacy],
            inspect_model_textures: true,
            model_texture_modes: vec![TextureMode::OriginalIndexed],
            model_uv_profiles: vec![UvProfile::Kkdf2IntegerTruncated],
        },
    )
}

/// Explicit original-only inspection. HD replacements are not requested or
/// decoded. `textures=false` is a geometry preview, never a textured fallback.
/// The caller retains the reason for choosing the untextured profile.
pub fn read_original_model_at(
    source: &ProbeSource,
    index: &str,
    ordinal: usize,
    name_hash: [u8; 16],
    textures: bool,
) -> Result<Vec<InspectionModel>, Box<dyn std::error::Error>> {
    source.verify_full_source()?;
    read_models_profile(
        source,
        &[ModelItem {
            index: index.to_owned(),
            ordinal,
            name_hash,
        }],
        &ModelOptions {
            pose_profiles: vec![PoseProfile::Legacy],
            textures,
            texture_modes: if textures {
                vec![TextureMode::OriginalIndexed]
            } else {
                Vec::new()
            },
            uv_profiles: if textures {
                vec![UvProfile::Kkdf2IntegerTruncated]
            } else {
                Vec::new()
            },
        },
        false,
    )
}

fn read_selection_models(
    source: &ProbeSource,
    selection: SelectionFile,
) -> Result<Vec<InspectionModel>, Box<dyn std::error::Error>> {
    if selection.schema_version != 1
        || selection.source_content_identity != source.content_identity()
        || !selection.inspect_model_geometry
        || selection.selections.is_empty()
        || selection.selections.len() > 64
        || selection.model_pose_profiles.is_empty()
        || selection.model_pose_profiles.len() > 2
        || (selection.model_pose_profiles.len() == 2
            && selection.model_pose_profiles[0] == selection.model_pose_profiles[1])
    {
        return Err("model selection identity/schema/count/explicit profiles invalid".into());
    }
    if selection.inspect_model_textures {
        if selection.model_texture_modes.is_empty()
            || selection.model_texture_modes.len() > 3
            || selection.model_uv_profiles.is_empty()
            || selection.model_uv_profiles.len() > 2
            || selection
                .model_texture_modes
                .iter()
                .enumerate()
                .any(|(i, m)| selection.model_texture_modes[..i].contains(m))
            || (selection.model_uv_profiles.len() == 2
                && selection.model_uv_profiles[0] == selection.model_uv_profiles[1])
        {
            return Err("texture inspection requires distinct explicit texture/UV choices".into());
        }
    } else if !selection.model_texture_modes.is_empty() || !selection.model_uv_profiles.is_empty() {
        return Err("texture/UV choices require explicit model texture inspection".into());
    }
    let mut seen = HashSet::new();
    for item in &selection.selections {
        if !validation::required_files()
            .iter()
            .any(|(name, _)| name == &item.index && name.ends_with(".hed"))
            || !seen.insert((&item.index, item.ordinal))
        {
            return Err("invalid/duplicate model source identity".into());
        }
    }
    source.verify_full_source()?;
    let items: Vec<_> = selection
        .selections
        .iter()
        .map(|s| ModelItem {
            index: s.index.clone(),
            ordinal: s.ordinal,
            name_hash: s.name_hash,
        })
        .collect();
    read_models(
        source,
        &items,
        &ModelOptions {
            pose_profiles: selection.model_pose_profiles,
            textures: selection.inspect_model_textures,
            texture_modes: selection.model_texture_modes,
            uv_profiles: selection.model_uv_profiles,
        },
    )
}

/// One installed model archive (`obj/<NAME>.mdlx`) by HED locator.
#[derive(Clone, Debug)]
pub struct ModelItem {
    pub index: String,
    pub ordinal: usize,
    pub name_hash: [u8; 16],
}

/// Decoding choices for [`read_models`].
#[derive(Clone, Debug)]
pub struct ModelOptions {
    pub pose_profiles: Vec<PoseProfile>,
    pub textures: bool,
    pub texture_modes: Vec<TextureMode>,
    pub uv_profiles: Vec<UvProfile>,
}

/// Decodes the type-4 models of already admitted archives; the caller has
/// verified the bound source.
pub fn read_models(
    source: &ProbeSource,
    items: &[ModelItem],
    options: &ModelOptions,
) -> Result<Vec<InspectionModel>, Box<dyn std::error::Error>> {
    read_models_profile(source, items, options, true)
}

/// The models of `items`. When a mod's model, its textures or its HD
/// pictures cannot be loaded, the game's own are (`mod_files::or_installed`).
fn read_models_profile(
    source: &ProbeSource,
    items: &[ModelItem],
    options: &ModelOptions,
    include_replacements: bool,
) -> Result<Vec<InspectionModel>, Box<dyn std::error::Error>> {
    let files: Vec<[u8; 16]> = items.iter().map(|item| item.name_hash).collect();
    // (A mod's archive with no model in it is a mod taking an object out
    // of sight: that is its answer, and the game's own model does not
    // stand in for it.)
    let first = read_models_profile_as_read(source, items, options, include_replacements);
    if first
        .as_ref()
        .is_err_and(|e| e.to_string() == "no admitted inspection models")
    {
        return first;
    }
    if first.is_ok() {
        return first;
    }
    crate::mod_files::or_installed_any(&files, "model", || {
        read_models_profile_as_read(source, items, options, include_replacements)
    })
}

fn read_models_profile_as_read(
    source: &ProbeSource,
    items: &[ModelItem],
    options: &ModelOptions,
    include_replacements: bool,
) -> Result<Vec<InspectionModel>, Box<dyn std::error::Error>> {
    let mut models = Vec::new();
    let mut storage_bytes = 0usize;
    let mut position_words = 0usize;
    let mut index_words = 0usize;
    let mut texture_rgba = 0usize;
    let mut texture_images = 0usize;
    let mut uv_corners = 0usize;
    for (relative, _) in validation::required_files()
        .into_iter()
        .filter(|(name, _)| name.ends_with(".hed"))
    {
        let selected: Vec<_> = items.iter().filter(|item| item.index == relative).collect();
        if selected.is_empty() {
            continue;
        }
        let mut checked = source.open_index(&relative)?;
        for item in selected {
            let entry = checked
                .inventory
                .entries
                .get(item.ordinal)
                .filter(|entry| entry.name_hash == item.name_hash)
                .ok_or("model entry identity differs from HED")?;
            let original = crate::original_payload::read_original(&mut checked.reader, entry)?;
            storage_bytes += original.bytes.len();
            if storage_bytes > 1024 * 1024 * 1024 {
                return Err("model storage exceeds 1 GiB".into());
            }
            let bar = crate::bar::read_bar(&original.bytes)?;
            // An object archive with no model (the game has some; a mod
            // makes one to take an object out of sight) has nothing to
            // load, textures included.
            if !bar
                .entries
                .iter()
                .any(|e| e.entry_type == 4 && e.offset >= 0 && e.size != 0)
            {
                continue;
            }
            let textures = if options.textures {
                let replacements = if include_replacements
                    && !crate::replacement_payload::without_pictures()
                {
                    crate::replacement_payload::read_all_replacements(&mut checked.reader, entry)?
                } else {
                    Vec::new()
                };
                storage_bytes += replacements.iter().map(|r| r.bytes.len()).sum::<usize>();
                if storage_bytes > 1024 * 1024 * 1024 {
                    return Err("model/replacement storage exceeds 1 GiB".into());
                }
                let entries: Vec<_> = bar
                    .entries
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| e.entry_type == 7 && e.offset >= 0 && e.size != 0)
                    .collect();
                // The archive's first texture entry with bytes, as the game
                // finds one by type. The installed models each hold one,
                // named `tim_`; a mod's can be named otherwise, or have a
                // second from another mod after it. Timeless River's
                // F_WI000 holds none (its entries are a model, a script and
                // a type 23): it loads untextured, as the enemy preview
                // shows such a model, instead of refusing the whole load.
                // [U] What the executable draws it with is not traced.
                match entries.first() {
                    None => None,
                    Some(&(ordinal, record)) => {
                        let start = record.offset as usize;
                        let set = crate::model_inspection_textures::read_textures(
                            &original.bytes[start..start + record.size as usize],
                            start,
                            ordinal,
                            &replacements,
                            &options.texture_modes,
                            &mut texture_rgba,
                        )?;
                        texture_images += set.images.len();
                        // Events load every actor in one call; tt01's scenes need
                        // more than 64 images together.
                        if texture_images > MAX_INSPECTION_TEXTURES {
                            return Err(format!(
                        "cumulative inspection texture count exceeds {MAX_INSPECTION_TEXTURES}"
                    )
                    .into());
                        }
                        Some(Arc::new(set))
                    }
                }
            } else {
                None
            };
            let before = models.len();
            for (bar_ordinal, entry) in bar
                .entries
                .iter()
                .enumerate()
                .filter(|(_, entry)| entry.entry_type == 4)
            {
                if entry.offset < 0 || entry.size == 0 {
                    return Err("model BAR entry has no payload".into());
                }
                let start = entry.offset as usize;
                let payload = &original.bytes[start..start + entry.size as usize];
                let geometry = crate::model_geometry::read_geometry(payload)?;
                let mut skinning = crate::model_pose::Skinning::read(payload)?;
                if let Some(shadow) = skinning.shadow.as_mut() {
                    Arc::make_mut(shadow).name_hash = Some(item.name_hash);
                }
                let poses: Vec<_> = options
                    .pose_profiles
                    .iter()
                    .map(|&profile| skinning.bind_pose(profile))
                    .collect::<io::Result<_>>()?;
                let mut mesh_parts = parts(&geometry, &poses)?;
                if let Some(root) = crate::model_skeleton::read_model_structure(payload)?
                    .blocks
                    .first()
                {
                    for part in &mut mesh_parts {
                        if let Some(header) = root.group_headers.get(part.group_ordinal) {
                            part.mesh_group = ((header[0] >> 6) & 0x1f) as u8;
                        }
                    }
                }
                let texture_routes = if let Some(set) = &textures {
                    let environments = set
                        .images
                        .iter()
                        .filter(|i| {
                            matches!(
                                i.identity,
                                crate::model_inspection_textures::ImageIdentity::Original { .. }
                            )
                        })
                        .count();
                    let routes = crate::model_inspection_textures::read_uv_routes(
                        payload,
                        &geometry,
                        environments,
                        &options.uv_profiles,
                    )?;
                    uv_corners += routes
                        .iter()
                        .flat_map(|r| &r.parts)
                        .map(|p| p.expanded_uv_bits.len())
                        .sum::<usize>();
                    if uv_corners > 2 * 524_288 * 3 {
                        return Err("cumulative inspection UV corner budget exceeded".into());
                    }
                    routes
                } else {
                    Vec::new()
                };
                position_words += poses
                    .iter()
                    .map(|pose| pose.position_bits.len() * 3)
                    .sum::<usize>();
                index_words += mesh_parts
                    .iter()
                    .map(|part| part.indices.len())
                    .sum::<usize>();
                if position_words > 2 * 262_144 * 3
                    || index_words > 524_288 * 3
                    || models.len() >= 64
                {
                    return Err("cumulative inspection mesh budget exceeded".into());
                }
                models.push(InspectionModel {
                    index: relative.clone(),
                    ordinal: item.ordinal,
                    bar_ordinal,
                    excluded_linked_groups: geometry.excluded_linked_groups,
                    parts: mesh_parts,
                    poses,
                    skinning,
                    textures: textures.clone(),
                    texture_routes,
                });
            }
            if models.len() == before {
                return Err("selected original has no model BAR entry".into());
            }
        }
        checked.verify_unchanged()?;
    }
    if models.is_empty() {
        return Err("no admitted inspection models".into());
    }
    Ok(models)
}

/// A model from its BAR payloads (type 4 and the same-name type 7 bank),
/// as used for map objects that live inside the map archive. Original
/// indexed textures only; the legacy bind pose and integer-truncated UVs
/// are the same explicit profiles as the named loader.
/// `textures` is the texture bank, its offset in its file and its BAR
/// ordinal; `replacements` are the file's remaster images, of which those
/// inside the bank are read with it.
pub fn model_from_payload(
    model: &[u8],
    textures: Option<(&[u8], usize, usize)>,
    replacements: &[crate::replacement_payload::ReplacementSample],
) -> io::Result<InspectionModel> {
    let geometry = crate::model_geometry::read_geometry(model)?;
    let skinning = crate::model_pose::Skinning::read(model)?;
    let poses = vec![skinning.bind_pose(PoseProfile::Legacy)?];
    let mesh_parts = parts(&geometry, &poses)?;
    let (textures, texture_routes) = match textures {
        Some((bank, offset, ordinal)) => {
            let inside: Vec<_> = replacements
                .iter()
                .filter(|r| {
                    let at = (r.metadata.original_asset_offset & 0x1fff_ffff) as usize;
                    (offset..offset + bank.len()).contains(&at)
                })
                .collect();
            let mut budget = 0usize;
            let read = |replacements: &[&_], modes: &[_], budget: &mut usize| {
                crate::model_inspection_textures::read_textures(
                    bank,
                    offset,
                    ordinal,
                    replacements,
                    modes,
                    budget,
                )
            };
            // The remaster images where they read, else the originals alone.
            let set = read(
                &inside,
                &[TextureMode::OriginalIndexed, TextureMode::ExactHdBase],
                &mut budget,
            )
            .or_else(|_| {
                budget = 0;
                read(&[], &[TextureMode::OriginalIndexed], &mut budget)
            })?;
            let environments = set.images.len();
            let routes = crate::model_inspection_textures::read_uv_routes(
                model,
                &geometry,
                environments,
                &[UvProfile::Kkdf2IntegerTruncated],
            )?;
            (Some(Arc::new(set)), routes)
        }
        None => (None, Vec::new()),
    };
    Ok(InspectionModel {
        index: String::new(),
        ordinal: 0,
        bar_ordinal: 0,
        excluded_linked_groups: geometry.excluded_linked_groups,
        parts: mesh_parts,
        poses,
        skinning,
        textures,
        texture_routes,
    })
}
