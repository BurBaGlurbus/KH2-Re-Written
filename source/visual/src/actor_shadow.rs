//! The characters' shadows on the map, as the PC executable (Steam build
//! 15194255) draws them: a silhouette seen from straight above, laid on the
//! map's own triangles.
//!
//! - Which models: each visible model whose shadow bit is on (model +0x118
//!   bit 3, set by FUN_1403cc3d0 unless FUN_1403ba890 hides it: entity +0x124
//!   bits 7/9, the world's hide-shadow status). FUN_140188770 walks them
//!   after the map's own draw.
//! - Its darkness: the alpha byte model +0x138 = object alpha / 128 ×
//!   entity +0xb8c (64 at spawn, FUN_1403b3200) × fade, and while the object
//!   stands on the map (FUN_1403ba940: +0x9b8 bit 0, map collision on)
//!   × (1 − height over the ground / +0x8e0), 0 at or past 300 (FUN_1403cc3d0).
//!   Past view depth +0x134 − 400 it fades out, gone at +0x134 = 2000
//!   (FUN_140188770 with FUN_1401879a0's view z). A byte of 0 draws nothing.
//! - Its box: the model's bounds (with attached models that carry their own
//!   shadow) stretched down by its height and 300 more (FUN_14018f7f0).
//! - The silhouette: the model's linked shadow model
//!   (`data::model_shadow`, FUN_1401d13b0) drawn black at that alpha into a
//!   cleared texture by an overhead camera (light at y = -1e7, DAT_14071d480)
//!   fitted to the box: the box spans N − 2 texels, N = 64, 128 or 256 by the
//!   shadow type (entity +0xb90 = objentry +0x56, FUN_1403cd500 and
//!   FUN_1401ac690), scissored 2 texels in (FUN_1401a1cc0). It is then
//!   softened by four offset copies of itself (FUN_1401a1ee0).
//! - On the map: the map triangles inside the box are drawn again with the
//!   texture projected straight down, alpha-blended (ALPHA 0x44), depth
//!   tested, not written (FUN_1401af5c0, FUN_14018faf0).
//!
//! Here the silhouettes share one 1024² atlas (16 cells of 256), the nearest
//! 16 shadows drawing. Opaque surfaces and the blended extensions of
//! walkable floors sample the same atlas after their respective draws.
use crate::glow::{Glow, keep_alpha};
use crate::skin::SkinPose;
use bevy::{
    asset::{AssetPath, embedded_asset, embedded_path},
    core_pipeline::{
        core_3d::{CORE_3D_DEPTH_FORMAT, main_opaque_pass_3d, main_transparent_pass_3d},
        schedule::{Core3d, Core3dSystems},
    },
    mesh::VertexBufferLayout,
    prelude::*,
    render::{
        ExtractSchedule, Render, RenderApp, RenderStartup, RenderSystems,
        camera::ExtractedCamera,
        diagnostic::RecordDiagnostics,
        render_resource::{
            AddressMode, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries,
            BlendComponent, BlendFactor, BlendOperation, BlendState, BufferInitDescriptor,
            BufferUsages, CachedRenderPipelineId, ColorTargetState, ColorWrites, CompareFunction,
            DepthBiasState, DepthStencilState, Extent3d, FilterMode, FragmentState,
            MultisampleState, Operations, PipelineCache, RenderPassColorAttachment,
            RenderPassDescriptor, RenderPipelineDescriptor, Sampler, SamplerBindingType,
            SamplerDescriptor, ShaderStages, SpecializedRenderPipeline, SpecializedRenderPipelines,
            StoreOp, TextureDescriptor, TextureDimension, TextureFormat, TextureSampleType,
            TextureUsages, VertexFormat, VertexState, VertexStepMode,
            binding_types::{sampler, texture_2d},
        },
        renderer::{RenderContext, RenderDevice, ViewQuery},
        texture::{CachedTexture, TextureCache},
        view::{ExtractedView, ViewDepthTexture, ViewTarget},
    },
    shader::Shader,
};
use data::model_shadow::ShadowModel;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

/// Model +0x130 (entity +0x8e0, FUN_1403b3200): the height over the ground
/// at which the shadow is gone; also how far its box reaches below the body.
pub const FADE_HEIGHT: f32 = 300.;
/// Model +0x134 (entity +0x8e4): the view depth at which the shadow is gone.
pub const FAR: f32 = 2000.;
/// DAT_140585f00: the depth over which it fades out before `FAR`.
const FAR_SPAN: f32 = 400.;
/// Entity +0xb8c at spawn (FUN_1403b3200).
pub const SPAWN_ALPHA: f32 = 64.;
/// FUN_1403b87e0's ground ray starts this far above the object (DAT_140585efc).
const GROUND_RAY_ABOVE: f32 = 200.;

const ATLAS: u32 = 1024;
const CELL: u32 = 256;
const CELLS: usize = ((ATLAS / CELL) * (ATLAS / CELL)) as usize;
/// Receiver grid cell (scene units).
const GRID: f32 = 256.;

/// The objentry shadow type (+0x56) of each model file, by name hash: the
/// first entry naming the model, as the loaders that read the table set it.
static KINDS: Mutex<Option<HashMap<[u8; 16], u8>>> = Mutex::new(None);

/// Records the shadow type of the models an object table names, keyed by
/// `md5("obj/<model>.mdlx")`; an earlier entry for the same model stays.
pub fn register_kinds(kinds: impl IntoIterator<Item = ([u8; 16], u8)>) {
    if let Ok(mut table) = KINDS.lock() {
        let table = table.get_or_insert_with(HashMap::new);
        for (hash, kind) in kinds {
            table.entry(hash).or_insert(kind);
        }
    }
}

/// `register_kinds` for an object table (00objentry): every model has one
/// shadow type across its entries in the installed table.
pub fn register_objects(objects: &[data::objentry::ObjectEntry]) {
    register_kinds(objects.iter().map(|o| {
        let name = format!("obj/{}.mdlx", String::from_utf8_lossy(&o.model_name));
        (data::path_lookup::md5(name.as_bytes()), o.shadow)
    }));
}

fn registered_kind(hash: Option<[u8; 16]>) -> Option<u8> {
    let hash = hash?;
    KINDS.lock().ok()?.as_ref()?.get(&hash).copied()
}

/// A model root's shadow (the exe's entity +0x124 bit 9, +0xb8c, +0xb90 and
/// +0x120 bit 0 for it).
#[derive(Component, Clone)]
pub struct ShadowCaster {
    pub model: Arc<ShadowModel>,
    /// Each bone's matrix in the root's space (`SkinPose`'s layout). Taken
    /// from the root's `SkinPose` every frame when it has one.
    pub matrices: Vec<Mat4>,
    /// The shadow type (objentry +0x56).
    pub kind: u8,
    /// Not hidden (entity +0x124 bit 9 clear).
    pub on: bool,
    /// Entity +0xb8c.
    pub alpha: f32,
    /// The alpha byte of the light the model stands in / 128
    /// (`actor_light`; FUN_1403cc3d0 multiplies it in). 1 until lit.
    pub light: f32,
    /// The height fade applies (FUN_1403ba940: an object on the map, its
    /// map collision on).
    pub falloff: bool,
}

impl ShadowCaster {
    /// A caster with the type registered for its model (1 when the model's
    /// object entry is not known), on, at the spawn alpha, fading with height.
    pub fn new(model: Arc<ShadowModel>) -> Self {
        let kind = registered_kind(model.name_hash).unwrap_or(1);
        ShadowCaster {
            model,
            matrices: Vec::new(),
            kind,
            on: true,
            alpha: SPAWN_ALPHA,
            light: 1.,
            falloff: true,
        }
    }

    /// FUN_1403cd820: types 1..=3 draw; 0 and 4..=6 keep the shadow hidden.
    pub fn draws(&self) -> bool {
        self.on && (1..=3).contains(&self.kind)
    }

    /// The silhouette's texels across its box (FUN_1401ac690's size by the
    /// model flags FUN_1403cd500 sets from the type).
    pub fn texels(&self) -> u32 {
        match self.kind {
            1 | 4 => 64,
            2 | 5 => 128,
            _ => 256,
        }
    }
}

/// The alpha byte of a shadow (model +0x138) before its view-depth fade:
/// +0xb8c, with the height fade over `ground` when it applies. `None` (no
/// ground found) draws nothing while the fade applies.
pub fn alpha_byte(alpha: f32, falloff: bool, height: Option<f32>) -> f32 {
    if !falloff {
        return alpha;
    }
    match height {
        Some(h) if h < FADE_HEIGHT => alpha * (1. - h / FADE_HEIGHT),
        _ => 0.,
    }
}

/// FUN_140188770's fade toward `FAR` by view depth.
pub fn depth_fade(depth: f32) -> f32 {
    if depth > FAR {
        0.
    } else if depth > FAR - FAR_SPAN {
        1. - (depth - (FAR - FAR_SPAN)) / FAR_SPAN
    } else {
        1.
    }
}

/// Triangles binned on a square grid over x and z.
#[derive(Default)]
struct Grid {
    triangles: Vec<[Vec3; 3]>,
    cells: HashMap<(i32, i32), Vec<u32>>,
    /// The triangles over more cells than `WIDE_CELLS` (a room's far
    /// ground or sky plane can lie over hundreds of millions): they are in
    /// no cell, and every search looks at each of them.
    wide: Vec<u32>,
}

/// The most cells one triangle is filed in.
const WIDE_CELLS: i64 = 256;

fn cell_of(v: f32) -> i32 {
    (v / GRID).floor() as i32
}

impl Grid {
    fn add(&mut self, t: [Vec3; 3]) {
        let index = self.triangles.len() as u32;
        let min = t[0].min(t[1]).min(t[2]);
        let max = t[0].max(t[1]).max(t[2]);
        let (x0, x1) = (cell_of(min.x), cell_of(max.x));
        let (z0, z1) = (cell_of(min.z), cell_of(max.z));
        let across = i64::from(x1) - i64::from(x0) + 1;
        let deep = i64::from(z1) - i64::from(z0) + 1;
        if across.saturating_mul(deep) > WIDE_CELLS {
            self.wide.push(index);
        } else {
            for x in x0..=x1 {
                for z in z0..=z1 {
                    self.cells.entry((x, z)).or_default().push(index);
                }
            }
        }
        self.triangles.push(t);
    }

    /// Each triangle whose bounds meet `[min, max]`, once.
    fn within(&self, min: Vec3, max: Vec3, out: &mut Vec<u32>) {
        out.clear();
        let meets = |i: &u32| {
            let t = &self.triangles[*i as usize];
            let (a, b) = (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]));
            a.cmple(max).all() && b.cmpge(min).all()
        };
        // A box from a chunk placed at scale 0 is not finite (its inverse
        // place): nothing of the chunk is under it. A box wider than the
        // grid's own cells walks those cells instead of every cell in it
        // (Olympus's event 206 ran out of 2^32 cells and froze).
        if !(min.is_finite() && max.is_finite()) {
            return;
        }
        let (xs, zs) = (
            cell_of(min.x)..=cell_of(max.x),
            cell_of(min.z)..=cell_of(max.z),
        );
        let span = (i64::from(*xs.end()) - i64::from(*xs.start()) + 1)
            * (i64::from(*zs.end()) - i64::from(*zs.start()) + 1);
        if span > self.cells.len() as i64 {
            for (cell, list) in &self.cells {
                if xs.contains(&cell.0) && zs.contains(&cell.1) {
                    out.extend(list.iter().copied().filter(meets));
                }
            }
        } else {
            for x in xs {
                for z in zs.clone() {
                    if let Some(list) = self.cells.get(&(x, z)) {
                        out.extend(list.iter().copied().filter(meets));
                    }
                }
            }
        }
        out.extend(self.wide.iter().copied().filter(meets));
        out.sort_unstable();
        out.dedup();
    }
}

/// The map triangles shadows fall on and the floors they measure the
/// height from, as the room spawn records them.
#[derive(Resource, Default)]
pub struct ShadowReceivers {
    /// Each drawn chunk: its entity (for its visibility and place) and its
    /// triangles in the chunk's space.
    chunks: Vec<(Entity, Grid, bool)>,
    floors: Grid,
}

impl ShadowReceivers {
    /// A map chunk's triangle list (three corners each).
    pub fn add_chunk(&mut self, entity: Entity, positions: &[[f32; 3]]) {
        let mut grid = Grid::default();
        for t in positions.as_chunks::<3>().0 {
            let [a, b, c] = t.map(Vec3::from_array);
            // A straight-down projection has no area on a vertical face.
            // Otherwise a single line of the silhouette runs down a wall.
            if (b - a).cross(c - a).y.abs() > f32::EPSILON {
                grid.add([a, b, c]);
            }
        }
        self.chunks.push((entity, grid, false));
    }

    /// The same floor texture can continue in a blended draw as its vertex
    /// alpha changes. Only take flat panels at the walkable surface, not
    /// the floating overlays, water or walls that also use the alpha pass.
    pub fn add_blended_floor(&mut self, entity: Entity, positions: &[[f32; 3]]) {
        let mut grid = Grid::default();
        for t in positions.as_chunks::<3>().0 {
            let [a, b, c] = t.map(Vec3::from_array);
            if a.y != b.y || a.y != c.y || (b - a).cross(c - a).y.abs() <= f32::EPSILON {
                continue;
            }
            let centre = (a + b + c) / 3.;
            if self
                .ground_below(centre)
                .is_some_and(|y| (y - a.y).abs() <= 1e-4)
            {
                grid.add([a, b, c]);
            }
        }
        if !grid.triangles.is_empty() {
            self.chunks.push((entity, grid, true));
        }
    }

    /// A floor the ground ray can hit (scene space).
    pub fn add_floor(&mut self, corners: [Vec3; 3]) {
        self.floors.add(corners);
    }

    /// FUN_1403b87e0: the ground under `at`, the highest floor below a
    /// point `GROUND_RAY_ABOVE` over it.
    pub fn ground_below(&self, at: Vec3) -> Option<f32> {
        let top = at.y + GROUND_RAY_ABOVE;
        let list = self.floors.cells.get(&(cell_of(at.x), cell_of(at.z)));
        let mut best: Option<f32> = None;
        for &i in list.into_iter().flatten().chain(&self.floors.wide) {
            let [a, b, c] = self.floors.triangles[i as usize];
            let Some(y) = height_at(a, b, c, at.x, at.z) else {
                continue;
            };
            if y <= top && best.is_none_or(|h| y > h) {
                best = Some(y);
            }
        }
        best
    }
}

/// The height of triangle (a, b, c) at (x, z), if the point is over it.
fn height_at(a: Vec3, b: Vec3, c: Vec3, x: f32, z: f32) -> Option<f32> {
    let d = (b.x - a.x) * (c.z - a.z) - (c.x - a.x) * (b.z - a.z);
    if d.abs() < 1e-6 {
        return None;
    }
    let u = ((x - a.x) * (c.z - a.z) - (c.x - a.x) * (z - a.z)) / d;
    let v = ((b.x - a.x) * (z - a.z) - (x - a.x) * (b.z - a.z)) / d;
    (u >= -1e-4 && v >= -1e-4 && u + v <= 1. + 1e-4)
        .then_some(a.y + u * (b.y - a.y) + v * (c.y - a.y))
}

/// A silhouette vertex: atlas clip x, y and the alpha (byte / 128).
type Silhouette = [f32; 3];
/// A receiving corner: scene position, atlas UV, its cell's UV rectangle.
type Receiver = ([f32; 3], [f32; 2], [f32; 4]);

#[derive(Clone, Default)]
struct Frame {
    silhouettes: Vec<Silhouette>,
    /// (first vertex, vertex count, scissor x, y, width, height).
    draws: Vec<[u32; 6]>,
    receivers: Vec<Receiver>,
    blended: Vec<Receiver>,
}

impl Frame {
    const fn new() -> Self {
        Self {
            silhouettes: Vec::new(),
            draws: Vec::new(),
            receivers: Vec::new(),
            blended: Vec::new(),
        }
    }
}

static LATEST: Mutex<Frame> = Mutex::new(Frame::new());

/// One shadow this frame.
struct Shadow {
    depth: f32,
    texels: u32,
    alpha: f32,
    points: Vec<Vec3>,
    triangles: Arc<ShadowModel>,
    min: Vec3,
    max: Vec3,
}

/// The box (FUN_14018f7f0): the points' bounds, reaching down by their
/// height and `FADE_HEIGHT` more.
fn shadow_box(points: &[Vec3]) -> Option<(Vec3, Vec3)> {
    let first = *points.first()?;
    let (mut min, max) = points
        .iter()
        .fold((first, first), |(a, b), p| (a.min(*p), b.max(*p)));
    min.y -= (max.y - min.y) + FADE_HEIGHT;
    Some((min, max))
}

/// Where a point falls in its cell's texels: the box spans N − 2 texels.
fn texel(cell: [u32; 2], texels: u32, min: Vec3, max: Vec3, p: Vec3) -> [f32; 2] {
    let span = (texels - 2) as f32;
    let w = (max.x - min.x).max(1e-3);
    let d = (max.z - min.z).max(1e-3);
    [
        cell[0] as f32 + 1. + (p.x - min.x) / w * span,
        cell[1] as f32 + 1. + (p.z - min.z) / d * span,
    ]
}

#[allow(clippy::type_complexity)]
fn gather(
    mut casters: Query<(
        &mut ShadowCaster,
        &GlobalTransform,
        &InheritedVisibility,
        Option<&SkinPose>,
    )>,
    receivers: Option<Res<ShadowReceivers>>,
    chunks: Query<(&InheritedVisibility, &GlobalTransform)>,
    cameras: Query<(&Camera, &GlobalTransform), With<Glow>>,
) {
    // `KH2RW_NO_SHADOWS` leaves them out (a comparison aid).
    static OFF: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| crate::env::is_set("KH2RW_NO_SHADOWS"));
    let started = std::time::Instant::now();
    let frame = if *OFF {
        Frame::new()
    } else {
        build(&mut casters, receivers.as_deref(), &chunks, &cameras)
    };
    COST.note(
        Cost::Gather,
        started.elapsed(),
        frame.draws.len(),
        (frame.receivers.len() + frame.blended.len()) / 3,
    );
    if let Ok(mut latest) = LATEST.lock() {
        *latest = frame;
    }
}

/// `KH2RW_GPU_PASSES=1` also prints the shadows' CPU time every 300 frames:
/// the main world's gather and the render world's vertex work (a measuring
/// aid; the GPU time is in the pass list as `actor_shadow_*`).
struct CostLog {
    on: std::sync::LazyLock<bool>,
    sums: Mutex<[(f64, u64, usize, usize); 2]>,
}

#[derive(Clone, Copy)]
enum Cost {
    Gather,
    Vertices,
}

static COST: CostLog = CostLog {
    on: std::sync::LazyLock::new(|| crate::env::is_set("KH2RW_GPU_PASSES")),
    sums: Mutex::new([(0., 0, 0, 0); 2]),
};

impl CostLog {
    fn note(&self, which: Cost, spent: std::time::Duration, shadows: usize, triangles: usize) {
        if !*self.on {
            return;
        }
        let Ok(mut sums) = self.sums.lock() else {
            return;
        };
        let s = &mut sums[which as usize];
        s.0 += spent.as_secs_f64() * 1000.;
        s.1 += 1;
        s.2 += shadows;
        s.3 += triangles;
        if s.1 == 300 {
            let n = s.1 as f64;
            eprintln!(
                "{}",
                serde_json::json!({"event":"actor_shadow_cost","part":match which {
                    Cost::Gather => "gather", Cost::Vertices => "render vertices" },
                    "cpu_ms":s.0 / n,"shadows":s.2 as f64 / n,"receiver_triangles":s.3 as f64 / n})
            );
            *s = (0., 0, 0, 0);
        }
    }
}

#[allow(clippy::type_complexity)]
fn build(
    casters: &mut Query<(
        &mut ShadowCaster,
        &GlobalTransform,
        &InheritedVisibility,
        Option<&SkinPose>,
    )>,
    receivers: Option<&ShadowReceivers>,
    chunks: &Query<(&InheritedVisibility, &GlobalTransform)>,
    cameras: &Query<(&Camera, &GlobalTransform), With<Glow>>,
) -> Frame {
    let mut frame = Frame::new();
    let Some(receivers) = receivers else {
        return frame;
    };
    let Some(eye) = cameras
        .iter()
        .find(|(c, _)| c.is_active)
        .map(|(_, t)| (t.translation(), t.forward().as_vec3()))
    else {
        return frame;
    };
    let mut shadows = Vec::new();
    for (mut caster, root, visible, pose) in casters.iter_mut() {
        if !visible.get() || !caster.draws() {
            continue;
        }
        if let Some(pose) = pose {
            caster.matrices.clone_from(&pose.matrices);
        }
        let root = root.affine();
        let points: Option<Vec<Vec3>> = caster
            .model
            .vertices
            .iter()
            .map(|(bone, p)| {
                let m = caster.matrices.get(usize::from(*bone))?;
                Some(root.transform_point3(m.transform_point3(Vec3::from_array(*p))))
            })
            .collect();
        let Some(points) = points else {
            continue;
        };
        let Some((min, max)) = shadow_box(&points) else {
            continue;
        };
        let origin = root.translation.into();
        let height = receivers.ground_below(origin).map(|g| origin.y - g);
        let centre = (min + max) / 2.;
        let depth = (centre - eye.0).dot(eye.1);
        let alpha =
            alpha_byte(caster.alpha * caster.light, caster.falloff, height) * depth_fade(depth);
        if alpha.trunc() < 1. {
            continue;
        }
        shadows.push(Shadow {
            depth,
            texels: caster.texels(),
            alpha: alpha.trunc(),
            points,
            triangles: caster.model.clone(),
            min,
            max,
        });
    }
    shadows.sort_by(|a, b| a.depth.total_cmp(&b.depth));
    shadows.truncate(CELLS);
    let mut found = Vec::new();
    let per_row = ATLAS / CELL;
    let to_clip = |t: [f32; 2]| [t[0] / ATLAS as f32 * 2. - 1., 1. - t[1] / ATLAS as f32 * 2.];
    for (i, s) in shadows.iter().enumerate() {
        let cell = [(i as u32 % per_row) * CELL, (i as u32 / per_row) * CELL];
        let value = (s.alpha / 128.).min(1.);
        let first = frame.silhouettes.len() as u32;
        for t in &s.triangles.triangles {
            for &v in t {
                let Some(p) = s.points.get(v as usize) else {
                    continue;
                };
                let [x, y] = to_clip(texel(cell, s.texels, s.min, s.max, *p));
                frame.silhouettes.push([x, y, value]);
            }
        }
        let count = frame.silhouettes.len() as u32 - first;
        let count = count - count % 3;
        frame.draws.push([
            first,
            count,
            cell[0] + 2,
            cell[1] + 2,
            s.texels - 4,
            s.texels - 4,
        ]);
        let a = ATLAS as f32;
        let rect = [
            (cell[0] + 1) as f32 / a,
            (cell[1] + 1) as f32 / a,
            (cell[0] + s.texels - 1) as f32 / a,
            (cell[1] + s.texels - 1) as f32 / a,
        ];
        for (entity, grid, blended) in &receivers.chunks {
            let Ok((shown, place)) = chunks.get(*entity) else {
                continue;
            };
            if !shown.get() {
                continue;
            }
            let place = place.affine();
            let identity = place == bevy::math::Affine3A::IDENTITY;
            let inverse = place.inverse();
            let (lmin, lmax) = if identity {
                (s.min, s.max)
            } else {
                let (a, b) = (
                    inverse.transform_point3(s.min),
                    inverse.transform_point3(s.max),
                );
                (a.min(b), a.max(b))
            };
            grid.within(lmin, lmax, &mut found);
            let output = if *blended {
                &mut frame.blended
            } else {
                &mut frame.receivers
            };
            for &index in &found {
                for corner in grid.triangles[index as usize] {
                    let p = if identity {
                        corner
                    } else {
                        place.transform_point3(corner)
                    };
                    let t = texel(cell, s.texels, s.min, s.max, p);
                    output.push((p.to_array(), [t[0] / a, t[1] / a], rect));
                }
            }
        }
    }
    frame
}

#[derive(Resource, Default)]
struct Current(Frame);

fn extract(mut current: ResMut<Current>) {
    if let Ok(latest) = LATEST.lock() {
        current.0.clone_from(&latest);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Key {
    Silhouette,
    Receive { format: TextureFormat, samples: u32 },
}

#[derive(Resource)]
struct ShadowPipeline {
    layout: BindGroupLayoutDescriptor,
    sampler: Sampler,
    shader: Handle<Shader>,
}

fn init_pipeline(mut commands: Commands, device: Res<RenderDevice>, server: Res<AssetServer>) {
    let layout = BindGroupLayoutDescriptor::new(
        "actor shadow layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
            ),
        ),
    );
    let sampler = device.create_sampler(&SamplerDescriptor {
        min_filter: FilterMode::Linear,
        mag_filter: FilterMode::Linear,
        address_mode_u: AddressMode::ClampToEdge,
        address_mode_v: AddressMode::ClampToEdge,
        ..default()
    });
    commands.insert_resource(ShadowPipeline {
        layout,
        sampler,
        shader: server.load(
            AssetPath::from_path_buf(embedded_path!("actor_shadow.wgsl")).with_source("embedded"),
        ),
    });
}

impl SpecializedRenderPipeline for ShadowPipeline {
    type Key = Key;

    fn specialize(&self, key: Key) -> RenderPipelineDescriptor {
        match key {
            Key::Silhouette => RenderPipelineDescriptor {
                label: Some("actor shadow silhouette".into()),
                layout: vec![],
                vertex: VertexState {
                    shader: self.shader.clone(),
                    entry_point: Some("silhouette_vertex".into()),
                    buffers: vec![VertexBufferLayout::from_vertex_formats(
                        VertexStepMode::Vertex,
                        [VertexFormat::Float32x2, VertexFormat::Float32],
                    )],
                    ..default()
                },
                fragment: Some(FragmentState {
                    shader: self.shader.clone(),
                    entry_point: Some("silhouette_fragment".into()),
                    // The GS keeps the source alpha: overlapping triangles
                    // do not darken twice.
                    targets: vec![Some(ColorTargetState {
                        format: TextureFormat::R8Unorm,
                        blend: None,
                        write_mask: ColorWrites::ALL,
                    })],
                    ..default()
                }),
                ..default()
            },
            Key::Receive { format, samples } => {
                let mut descriptor = RenderPipelineDescriptor {
                    label: Some("actor shadow".into()),
                    layout: vec![self.layout.clone()],
                    vertex: VertexState {
                        shader: self.shader.clone(),
                        entry_point: Some("receive_vertex".into()),
                        buffers: vec![VertexBufferLayout::from_vertex_formats(
                            VertexStepMode::Vertex,
                            [
                                VertexFormat::Float32x4,
                                VertexFormat::Float32x2,
                                VertexFormat::Float32x4,
                            ],
                        )],
                        ..default()
                    },
                    depth_stencil: Some(DepthStencilState {
                        format: CORE_3D_DEPTH_FORMAT,
                        depth_write_enabled: Some(false),
                        // Reversed z; the same triangles as the map's draw,
                        // pulled a little toward the eye.
                        depth_compare: Some(CompareFunction::GreaterEqual),
                        stencil: default(),
                        bias: DepthBiasState {
                            constant: 4,
                            slope_scale: 1.,
                            clamp: 0.,
                        },
                    }),
                    multisample: MultisampleState {
                        count: samples,
                        ..default()
                    },
                    fragment: Some(FragmentState {
                        shader: self.shader.clone(),
                        entry_point: Some("receive_fragment".into()),
                        // ALPHA_1 0x44 over the map: (Cs - Cd) · As + Cd.
                        targets: vec![Some(ColorTargetState {
                            format,
                            blend: Some(BlendState {
                                color: BlendComponent {
                                    src_factor: BlendFactor::SrcAlpha,
                                    dst_factor: BlendFactor::OneMinusSrcAlpha,
                                    operation: BlendOperation::Add,
                                },
                                alpha: BlendComponent::OVER,
                            }),
                            write_mask: ColorWrites::ALL,
                        })],
                        ..default()
                    }),
                    ..default()
                };
                // The scene's alpha holds the glow's stencil.
                keep_alpha(&mut descriptor);
                descriptor
            }
        }
    }
}

#[derive(Component)]
struct ShadowView {
    atlas: CachedTexture,
    silhouette: CachedRenderPipelineId,
    receive: CachedRenderPipelineId,
}

#[allow(clippy::too_many_arguments)]
fn prepare(
    mut commands: Commands,
    views: Query<(Entity, &ExtractedCamera, &ViewTarget, &Msaa), With<Glow>>,
    current: Res<Current>,
    mut cache: ResMut<TextureCache>,
    device: Res<RenderDevice>,
    pipeline_cache: Res<PipelineCache>,
    pipeline: Res<ShadowPipeline>,
    mut pipelines: ResMut<SpecializedRenderPipelines<ShadowPipeline>>,
) {
    let active = !current.0.receivers.is_empty() || !current.0.blended.is_empty();
    for (entity, camera, target, msaa) in &views {
        let size = camera.physical_target_size.unwrap_or_default();
        if !active || size.x == 0 || size.y == 0 {
            commands.entity(entity).remove::<ShadowView>();
            continue;
        }
        let silhouette = pipelines.specialize(&pipeline_cache, &pipeline, Key::Silhouette);
        let receive = pipelines.specialize(
            &pipeline_cache,
            &pipeline,
            Key::Receive {
                format: target.main_texture_format(),
                samples: msaa.samples(),
            },
        );
        let atlas = cache.get(
            &device,
            TextureDescriptor {
                label: Some("actor shadow atlas"),
                size: Extent3d {
                    width: ATLAS,
                    height: ATLAS,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: TextureFormat::R8Unorm,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
        );
        commands.entity(entity).insert(ShadowView {
            atlas,
            silhouette,
            receive,
        });
    }
}

/// A receiving corner's vertex data: 10 floats.
const RECEIVER_BYTES: usize = 40;

/// The GPU clips triangles crossing the near plane. Large floor panels
/// often have a corner behind the camera while the player stands on them.
fn receiver_vertices(list: &[Receiver], clip_from_world: Mat4) -> Vec<u8> {
    let mut out = Vec::with_capacity(list.len() * RECEIVER_BYTES);
    for triangle in list.as_chunks::<3>().0 {
        let clips = triangle.map(|(p, ..)| clip_from_world * Vec3::from(p).extend(1.));
        if clips.iter().all(|c| c.w <= 0.) {
            continue;
        }
        for (clip, (_, uv, rect)) in clips.iter().zip(triangle) {
            for f in clip.to_array().iter().chain(uv).chain(rect) {
                out.extend(f.to_le_bytes());
            }
        }
    }
    out
}

fn draw_shadows<const BLENDED: bool>(
    view: ViewQuery<(&ViewTarget, &ViewDepthTexture, &ExtractedView, &ShadowView)>,
    current: Res<Current>,
    cache: Res<PipelineCache>,
    pipeline: Res<ShadowPipeline>,
    device: Res<RenderDevice>,
    mut ctx: RenderContext,
) {
    let (target, depth, extracted, shadow) = view.into_inner();
    let (Some(silhouette), Some(receive)) = (
        cache.get_render_pipeline(shadow.silhouette),
        cache.get_render_pipeline(shadow.receive),
    ) else {
        return;
    };
    let started = std::time::Instant::now();
    let clip_from_world =
        extracted.clip_from_view * extracted.world_from_view.to_matrix().inverse();
    let list = if BLENDED {
        &current.0.blended
    } else {
        &current.0.receivers
    };
    if current.0.silhouettes.is_empty() || (BLENDED && list.is_empty()) {
        return;
    }
    let receivers = receiver_vertices(list, clip_from_world);
    let upload = |label, bytes: &[u8]| {
        device.create_buffer_with_data(&BufferInitDescriptor {
            label: Some(label),
            contents: bytes,
            usage: BufferUsages::VERTEX,
        })
    };
    COST.note(
        Cost::Vertices,
        started.elapsed(),
        current.0.draws.len(),
        receivers.len() / RECEIVER_BYTES / 3,
    );
    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    // One atlas per view. Even if the opaque list is empty the later
    // floor pass can still need the silhouette.
    if !BLENDED {
        let silhouettes: Vec<u8> = current
            .0
            .silhouettes
            .iter()
            .flatten()
            .flat_map(|f| f.to_le_bytes())
            .collect();
        let silhouette_buffer = upload("actor shadow silhouettes", &silhouettes);
        let descriptor = RenderPassDescriptor {
            label: Some("actor shadow silhouettes"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &shadow.atlas.default_view,
                depth_slice: None,
                resolve_target: None,
                // Cleared to 0 (FUN_1401a1cc0's sprite of colour 0).
                ops: Operations::default(),
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        };
        let mut pass = ctx.begin_tracked_render_pass(descriptor);
        let span = diagnostics.pass_span(&mut pass, "actor_shadow_silhouettes");
        pass.set_render_pipeline(silhouette);
        pass.set_vertex_buffer(0, silhouette_buffer.slice(..));
        for &[first, count, x, y, w, h] in &current.0.draws {
            if count == 0 {
                continue;
            }
            pass.set_scissor_rect(x, y, w, h);
            pass.draw(first..first + count, 0..1);
        }
        span.end(&mut pass);
    }
    if receivers.is_empty() {
        return;
    }
    let receiver_buffer = upload("actor shadow receivers", &receivers);
    let group = device.create_bind_group(
        Some("actor shadow group"),
        &cache.get_bind_group_layout(&pipeline.layout),
        &BindGroupEntries::sequential((&shadow.atlas.default_view, &pipeline.sampler)),
    );
    let descriptor = RenderPassDescriptor {
        label: Some("actor shadows"),
        color_attachments: &[Some(target.get_color_attachment())],
        depth_stencil_attachment: Some(depth.get_attachment(StoreOp::Store)),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    };
    let mut pass = ctx.begin_tracked_render_pass(descriptor);
    let span = diagnostics.pass_span(&mut pass, "actor_shadow_receivers");
    pass.set_render_pipeline(receive);
    pass.set_bind_group(0, &group, &[]);
    pass.set_vertex_buffer(0, receiver_buffer.slice(..));
    pass.draw(0..(receivers.len() / RECEIVER_BYTES) as u32, 0..1);
    span.end(&mut pass);
}

pub struct ActorShadowPlugin;

impl Plugin for ActorShadowPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "actor_shadow.wgsl");
        app.add_systems(
            PostUpdate,
            gather.after(bevy::transform::TransformSystems::Propagate),
        );
        let Some(render) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render
            .init_resource::<Current>()
            .init_resource::<SpecializedRenderPipelines<ShadowPipeline>>()
            .add_systems(RenderStartup, init_pipeline)
            .add_systems(ExtractSchedule, extract)
            .add_systems(Render, prepare.in_set(RenderSystems::PrepareResources))
            .add_systems(
                Core3d,
                draw_shadows::<false>
                    .in_set(Core3dSystems::MainPass)
                    .after(main_opaque_pass_3d)
                    .before(main_transparent_pass_3d),
            )
            .add_systems(
                Core3d,
                draw_shadows::<true>
                    .in_set(Core3dSystems::MainPass)
                    .after(main_transparent_pass_3d),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keep_floor_crossing_camera_plane_for_gpu_clipping() {
        let projection = Mat4::perspective_infinite_reverse_rh(1., 1., 0.1);
        let point = |x, z| ([x, -1., z], [0.; 2], [0.; 4]);
        let corners = [point(-2., -3.), point(2., -3.), point(0., 1.)];
        assert_eq!(
            receiver_vertices(&corners, projection).len(),
            3 * RECEIVER_BYTES
        );
        assert!(receiver_vertices(&[point(0., 1.); 3], projection).is_empty());
    }

    #[test]
    fn only_grounded_panels_receive_the_late_pass() {
        let mut receivers = ShadowReceivers::default();
        let ground = [Vec3::ZERO, Vec3::X, Vec3::Z];
        receivers.add_floor(ground);
        for offset in [Vec3::ZERO, Vec3::Y, Vec3::X * 3.] {
            receivers.add_blended_floor(
                Entity::PLACEHOLDER,
                &ground.map(|p| (p + offset).to_array()),
            );
        }
        assert_eq!(receivers.chunks.len(), 1);
        assert!(receivers.chunks[0].2);
        assert_eq!(receivers.chunks[0].1.triangles, [ground]);
    }

    #[test]
    fn receivers_include_floor_and_ramp_but_skip_the_vertical_riser() {
        let mut receivers = ShadowReceivers::default();
        let [o, x, y, z] = [Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z];
        let positions = [o, x, z, o, x, y, o, x, z + y].map(|v| v.to_array());
        receivers.add_chunk(Entity::PLACEHOLDER, &positions);
        assert_eq!(receivers.chunks[0].1.triangles, [[o, x, z], [o, x, z + y]]);
    }

    /// A triangle over a great many cells (the World of Nothing's far
    /// ground lies over hundreds of millions, and filing it cell by cell
    /// held a room for minutes) is filed in none, and is still found by
    /// every search, as a small one is.
    #[test]
    fn a_wide_triangle_is_found_without_being_filed_in_every_cell() {
        let far = GRID * 20_000.;
        let wide = [
            Vec3::new(-far, 0., -far),
            Vec3::new(far, 0., -far),
            Vec3::new(0., 0., far),
        ];
        let small = [
            Vec3::new(10., 50., 10.),
            Vec3::new(60., 50., 10.),
            Vec3::new(10., 50., 60.),
        ];
        let mut grid = Grid::default();
        grid.add(wide);
        grid.add(small);
        assert_eq!(grid.wide, vec![0]);
        assert_eq!(grid.cells.values().map(Vec::len).sum::<usize>(), 1);
        let mut found = Vec::new();
        grid.within(
            Vec3::new(0., -10., 0.),
            Vec3::new(30., 60., 30.),
            &mut found,
        );
        assert_eq!(found, vec![0, 1]);
        grid.within(
            Vec3::new(GRID * 500., -10., 0.),
            Vec3::new(GRID * 500. + 30., 10., 30.),
            &mut found,
        );
        assert_eq!(found, vec![0]);
        grid.within(Vec3::new(0., 20., 0.), Vec3::new(5., 30., 5.), &mut found);
        assert!(found.is_empty());

        let mut floors = ShadowReceivers::default();
        floors.add_floor(wide);
        floors.add_floor(small);
        // Over both: the higher one; with the ray starting under the small
        // one, or far from it: the wide one.
        assert_eq!(floors.ground_below(Vec3::new(20., 60., 20.)), Some(50.));
        assert_eq!(
            floors.ground_below(Vec3::new(20., 30. - GROUND_RAY_ABOVE, 20.)),
            Some(0.)
        );
        assert_eq!(
            floors.ground_below(Vec3::new(GRID * 900., 5., 0.)),
            Some(0.)
        );
        assert_eq!(ShadowReceivers::default().ground_below(Vec3::ZERO), None);
    }
}
