//! A user's own model (a mod's `.glb`, read by `creator::import`) drawn by
//! the rewrite: one mesh per part with its picture, placed by the mod's
//! scale, turn and offset. Mythril Studio's preview and the room's Keyblade
//! both draw it this way. [rewrite design: the original reads only its own
//! model format; the rewrite draws a mod's glTF directly rather than
//! writing that format]
use crate::test_room::{AddFogged, FogMaterial};
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;

/// Where a user's model sits: scaled, turned about x, y, z (degrees), then
/// moved (game units), in its parent's space (a hand joint's for a weapon).
#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
    pub scale: f32,
    pub rotate: [f32; 3],
    pub offset: [f32; 3],
}

impl Default for Placement {
    fn default() -> Self {
        Self {
            scale: 100.,
            rotate: [0.; 3],
            offset: [0.; 3],
        }
    }
}

impl Placement {
    pub fn transform(&self) -> Transform {
        let [x, y, z] = self.rotate.map(f32::to_radians);
        Transform {
            translation: Vec3::from_array(self.offset),
            rotation: Quat::from_euler(EulerRot::XYZ, x, y, z),
            scale: Vec3::splat(self.scale),
        }
    }

    /// The placement a recipe's `model` block names.
    pub fn of(model: &serde_json::Value) -> Self {
        let three = |key: &str| -> [f32; 3] {
            let a = model.get(key).and_then(serde_json::Value::as_array);
            std::array::from_fn(|i| {
                a.and_then(|a| a.get(i))
                    .and_then(serde_json::Value::as_f64)
                    .unwrap_or(0.) as f32
            })
        };
        Self {
            scale: model
                .get("scale")
                .and_then(serde_json::Value::as_f64)
                .unwrap_or(100.) as f32,
            rotate: three("rotate"),
            offset: three("offset"),
        }
    }
}

/// Marks what `spawn` made.
#[derive(Component)]
pub struct ImportedPart;

/// The model's meshes under a holder entity under `parent`; the holder.
/// `layer` puts them on a camera's layer (the Studio's preview).
#[allow(clippy::too_many_arguments)]
pub fn spawn(
    commands: &mut Commands,
    model: &creator::import::Imported,
    place: &Placement,
    parent: Entity,
    layer: Option<RenderLayers>,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
) -> Entity {
    let textures: Vec<Option<Handle<Image>>> = model
        .images
        .iter()
        .map(|bytes| {
            let picture = image::load_from_memory(bytes).ok()?.into_rgba8();
            let (w, h) = picture.dimensions();
            Some(visual::room::static_rgba_image(
                w,
                h,
                picture.into_raw(),
                images,
            ))
        })
        .collect();
    let holder = commands
        .spawn((
            place.transform(),
            Visibility::Inherited,
            ChildOf(parent),
            ImportedPart,
        ))
        .id();
    if let Some(layer) = &layer {
        commands.entity(holder).insert(layer.clone());
    }
    for part in &model.parts {
        let mut mesh = Mesh::new(
            bevy::mesh::PrimitiveTopology::TriangleList,
            bevy::asset::RenderAssetUsages::RENDER_WORLD,
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, part.positions.clone());
        if part.normals.len() == part.positions.len() {
            mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, part.normals.clone());
        }
        if part.uvs.len() == part.positions.len() {
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, part.uvs.clone());
        }
        mesh.insert_indices(bevy::mesh::Indices::U32(part.indices.clone()));
        let c = part.colour;
        let material = materials.add_fogged(StandardMaterial {
            base_color: Color::srgba(c[0], c[1], c[2], c[3]),
            base_color_texture: part.image.and_then(|i| textures.get(i).cloned().flatten()),
            unlit: true,
            cull_mode: None,
            double_sided: true,
            ..default()
        });
        let e = commands
            .spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(material),
                Transform::default(),
                ChildOf(holder),
                ImportedPart,
            ))
            .id();
        if let Some(layer) = &layer {
            commands.entity(e).insert(layer.clone());
        }
    }
    holder
}

/// A user's look (`creator::look`): one mesh per part at `posed` (game
/// units, each part's vertices), kept on the CPU too so each frame's pose
/// can be written into it, under `parent`. The parts' entities, in order.
#[allow(clippy::too_many_arguments)]
pub fn spawn_posable(
    commands: &mut Commands,
    model: &creator::import::Imported,
    posed: &[Vec<[f32; 3]>],
    parent: Entity,
    layer: Option<RenderLayers>,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
) -> Vec<Entity> {
    let textures: Vec<Option<Handle<Image>>> = model
        .images
        .iter()
        .map(|bytes| {
            let picture = image::load_from_memory(bytes).ok()?.into_rgba8();
            let (w, h) = picture.dimensions();
            Some(visual::room::static_rgba_image(
                w,
                h,
                picture.into_raw(),
                images,
            ))
        })
        .collect();
    let mut out = Vec::new();
    for (part, positions) in model.parts.iter().zip(posed) {
        let mut mesh = Mesh::new(
            bevy::mesh::PrimitiveTopology::TriangleList,
            bevy::asset::RenderAssetUsages::default(),
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions.clone());
        if part.uvs.len() == part.positions.len() {
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, part.uvs.clone());
        }
        mesh.insert_indices(bevy::mesh::Indices::U32(part.indices.clone()));
        let c = part.colour;
        let material = materials.add_fogged(StandardMaterial {
            base_color: Color::srgba(c[0], c[1], c[2], c[3]),
            base_color_texture: part.image.and_then(|i| textures.get(i).cloned().flatten()),
            unlit: true,
            cull_mode: None,
            double_sided: true,
            ..default()
        });
        let e = commands
            .spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(material),
                Transform::default(),
                ChildOf(parent),
                ImportedPart,
                // Posed every frame: its bounds are not its first pose's.
                bevy::camera::visibility::NoFrustumCulling,
            ))
            .id();
        if let Some(layer) = &layer {
            commands.entity(e).insert(layer.clone());
        }
        out.push(e);
    }
    out
}
