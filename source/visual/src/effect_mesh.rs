//! One entity and one mesh for each effect batch, kept between ticks. A batch
//! that spawned its own entity and mesh every tick cost a spawn and despawn, a
//! mesh allocated, uploaded and freed, and a pipeline looked up, for what is a
//! new set of vertices. Here only the vertices change (`mesh_upload`), written
//! over the mesh's own in place, so a tick allocates nothing: the presenters
//! keep their batches' room between ticks too. A batch not drawn this tick is
//! hidden, and leaves after a while unused.
use crate::room;
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;
use std::collections::HashMap;
use std::hash::Hash;

/// The smallest vertex room a batch's mesh has.
const MIN_ROOM: usize = 48;
/// Drawn ticks a hidden batch keeps its entity.
const IDLE_TICKS: u32 = 600;

/// Marks a batch's entity.
#[derive(Component)]
pub struct EffectMesh;

/// A batch's triangles for this tick. A presenter keeps its batches between
/// ticks and clears them, so their room is allocated once.
#[derive(Default, Clone)]
pub struct Vertices {
    pub positions: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub colors: Vec<[f32; 4]>,
}

impl Vertices {
    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }

    pub fn clear(&mut self) {
        self.positions.clear();
        self.uvs.clear();
        self.colors.clear();
    }

    /// The mesh's vertices keep their number while a batch grows and shrinks:
    /// the unused ones repeat the first position, so their triangles have no
    /// area and the bounds stay the batch's.
    fn filled(&self, room: usize) -> Mesh {
        let first = self.positions.first().copied().unwrap_or_default();
        let mut positions = Vec::with_capacity(room);
        positions.extend_from_slice(&self.positions);
        positions.resize(room, first);
        let mut uvs = Vec::with_capacity(room);
        uvs.extend_from_slice(&self.uvs);
        uvs.resize(room, [0.; 2]);
        let mut colors = Vec::with_capacity(room);
        colors.extend_from_slice(&self.colors);
        colors.resize(room, [0.; 4]);
        room::mesh(positions, uvs, colors)
    }

    /// `filled` over a mesh it made, in place (no new allocation).
    fn fill(&self, mesh: &mut Mesh, room: usize) {
        let first = self.positions.first().copied().unwrap_or_default();
        if let Some(VertexAttributeValues::Float32x3(p)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
        {
            p.clear();
            p.extend_from_slice(&self.positions);
            p.resize(room, first);
        }
        if let Some(VertexAttributeValues::Float32x2(u)) = mesh.attribute_mut(Mesh::ATTRIBUTE_UV_0)
        {
            u.clear();
            u.extend_from_slice(&self.uvs);
            u.resize(room, [0.; 2]);
        }
        if let Some(VertexAttributeValues::Float32x4(c)) = mesh.attribute_mut(Mesh::ATTRIBUTE_COLOR)
        {
            c.clear();
            c.extend_from_slice(&self.colors);
            c.resize(room, [0.; 4]);
        }
    }
}

fn room_for(vertices: usize) -> usize {
    vertices.next_power_of_two().max(MIN_ROOM)
}

struct Slot {
    entity: Entity,
    mesh: Handle<Mesh>,
    room: usize,
    shown: bool,
    idle: u32,
}

/// The batches' entities, by what makes a batch.
pub struct EffectMeshes<K> {
    slots: HashMap<K, Slot>,
    /// Entities whose key went away between ticks.
    left: Vec<Entity>,
    shown: usize,
}

impl<K> Default for EffectMeshes<K> {
    fn default() -> Self {
        EffectMeshes {
            slots: HashMap::new(),
            left: Vec::new(),
            shown: 0,
        }
    }
}

impl<K: Hash + Eq> EffectMeshes<K> {
    /// How many batches this tick has drawn.
    pub fn shown(&self) -> usize {
        self.shown
    }

    /// Puts the vertices on `key`'s entity; false when it has none yet (for
    /// `spawn`).
    pub fn show(
        &mut self,
        key: &K,
        vertices: &Vertices,
        meshes: &mut Assets<Mesh>,
        visibility: &mut Query<&mut Visibility, With<EffectMesh>>,
    ) -> bool {
        let Some(slot) = self.slots.get_mut(key) else {
            return false;
        };
        let Ok(mut seen) = visibility.get_mut(slot.entity) else {
            // Its scene went away.
            self.slots.remove(key);
            return false;
        };
        seen.set_if_neq(Visibility::Inherited);
        slot.shown = true;
        slot.idle = 0;
        self.shown += 1;
        let n = vertices.positions.len();
        if n > slot.room {
            slot.room = room_for(n);
            if let Some(mut mesh) = meshes.get_mut(&slot.mesh) {
                *mesh = vertices.filled(slot.room);
            }
            return true;
        }
        if crate::mesh_upload::active() {
            if let Some(mesh) = meshes.get_mut_untracked(&slot.mesh) {
                vertices.fill(mesh, slot.room);
                crate::mesh_upload::changed(slot.mesh.id());
            }
        } else if let Some(mut mesh) = meshes.get_mut(&slot.mesh) {
            vertices.fill(&mut mesh, slot.room);
        }
        true
    }

    /// `key`'s first batch: its entity and mesh, the material made once.
    pub fn spawn<M: Material>(
        &mut self,
        key: K,
        vertices: &Vertices,
        material: Handle<M>,
        parent: Option<Entity>,
        commands: &mut Commands,
        meshes: &mut Assets<Mesh>,
    ) {
        let room = room_for(vertices.positions.len());
        let mesh = meshes.add(vertices.filled(room));
        let mut e = commands.spawn((
            EffectMesh,
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material),
            Transform::default(),
            Visibility::default(),
        ));
        if let Some(parent) = parent {
            e.insert(ChildOf(parent));
        }
        let entity = e.id();
        self.slots.insert(
            key,
            Slot {
                entity,
                mesh,
                room,
                shown: true,
                idle: 0,
            },
        );
        self.shown += 1;
    }

    /// After a tick's batches: hides the ones it did not draw.
    pub fn finish(
        &mut self,
        commands: &mut Commands,
        visibility: &mut Query<&mut Visibility, With<EffectMesh>>,
    ) {
        for entity in self.left.drain(..) {
            if visibility.contains(entity) {
                commands.entity(entity).despawn();
            }
        }
        self.slots.retain(|_, slot| {
            if std::mem::take(&mut slot.shown) {
                return true;
            }
            let Ok(mut seen) = visibility.get_mut(slot.entity) else {
                return false;
            };
            seen.set_if_neq(Visibility::Hidden);
            slot.idle += 1;
            if slot.idle < IDLE_TICKS {
                return true;
            }
            commands.entity(slot.entity).despawn();
            false
        });
    }

    /// A new tick's count starts.
    pub fn begin(&mut self) {
        self.shown = 0;
    }

    /// Lets go of the batches `keep` refuses (their entities leave next tick).
    pub fn retain(&mut self, mut keep: impl FnMut(&K) -> bool) {
        let left = &mut self.left;
        self.slots.retain(|key, slot| {
            let kept = keep(key);
            if !kept {
                left.push(slot.entity);
            }
            kept
        });
    }
}

/// A presenter's batches between ticks: the last tick's keep their room, the
/// rest go, and every batch starts the tick empty.
pub fn clear_batches<K: Hash + Eq>(batches: &mut HashMap<K, Vertices>) {
    batches.retain(|_, b| !b.is_empty());
    batches.values_mut().for_each(Vertices::clear);
}
