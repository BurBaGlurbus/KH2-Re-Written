//! The field HUD's canvas drawn on the GPU. The draws and their meaning are
//! the software canvas's (`gauge::Canvas`, kept as the reference): sprites
//! and depth-only masks in draw order, sprites with a z drawn only where it
//! is greater than the last mask's (the GS depth trick of the original's
//! gauge), SEQD blend 0 alpha, 1 additive, 2 subtractive, then straight
//! alpha for the 2D layer that lays the canvas over the window.
//!
//! The canvas is drawn premultiplied into an RGBA8 target (whose clamps are
//! the software canvas's: additive stops at 1, subtractive at 0) with a
//! depth buffer for the masks, then resolved to straight alpha into the HUD
//! image through a non-sRGB view, so the image holds the same gamma bytes
//! the software canvas wrote.
//!
//! The main world builds one frame of vertices and copies each sheet once;
//! the render world keeps the sheets' textures and draws the last frame
//! before the cameras run.
use crate::gauge::{CANVAS_HEIGHT, CANVAS_PAD, CANVAS_WIDTH, Draw, Texture};
use bevy::{
    asset::{AssetPath, embedded_asset, embedded_path},
    core_pipeline::{FullscreenShader, schedule::camera_driver},
    mesh::VertexBufferLayout,
    prelude::*,
    render::{
        ExtractSchedule, MainWorld, Render, RenderApp, RenderStartup, RenderSystems,
        render_asset::RenderAssets,
        render_resource::{
            BindGroup, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries,
            BlendComponent, BlendFactor, BlendOperation, BlendState, Buffer, BufferDescriptor,
            BufferUsages, CachedRenderPipelineId, ColorTargetState, ColorWrites, CompareFunction,
            DepthStencilState, Extent3d, FilterMode, FragmentState, IndexFormat, LoadOp,
            Operations, Origin3d, PipelineCache, RenderPassColorAttachment,
            RenderPassDepthStencilAttachment, RenderPassDescriptor, RenderPipelineDescriptor,
            Sampler, SamplerBindingType, SamplerDescriptor, ShaderStages, StoreOp,
            TexelCopyBufferLayout, TexelCopyTextureInfo, Texture as GpuTexture, TextureAspect,
            TextureDescriptor, TextureDimension, TextureFormat, TextureSampleType, TextureUsages,
            TextureView, TextureViewDescriptor, VertexFormat, VertexState, VertexStepMode,
            binding_types::{sampler, texture_2d},
        },
        renderer::{RenderContext, RenderDevice, RenderGraph, RenderGraphSystems, RenderQueue},
        texture::GpuImage,
    },
    shader::Shader,
};
use std::collections::{HashMap, HashSet};
use std::ops::Range;

/// The drawn canvas's format: the target the software canvas's clamps
/// match. The HUD image is RGBA8 sRGB, written through this view format.
const DRAWN: TextureFormat = TextureFormat::Rgba8Unorm;
const DEPTH: TextureFormat = TextureFormat::Depth32Float;
/// The depth of z 0, the canvas's depth before the first mask.
const CLEAR_DEPTH: f32 = 0.5;
/// The blank sheet's upload key. It is made before any sheet, so a sheet
/// whose fingerprint happens to be this still lands among the sheets.
const BLANK: u64 = 0;
/// Floats per vertex: position (2), uv (2), colour (4), depth (1).
const FLOATS: usize = 9;

/// The HUD image's texture settings for this pass: it is drawn into and
/// read back for comparisons.
pub fn prepare_target(image: &mut Image) {
    image.texture_descriptor.usage |= TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC;
    image.texture_descriptor.view_formats = &[DRAWN];
}

/// The canvas's pixel size at `scale` pixels per layout unit (the software
/// canvas's).
pub fn canvas_size(scale: f32) -> [u32; 2] {
    [
        (CANVAS_WIDTH * scale).ceil() as u32,
        (CANVAS_HEIGHT * scale).ceil() as u32,
    ]
}

/// A z as a depth: exact and in order for |z| below 2^23, and 0 at
/// `CLEAR_DEPTH`.
fn depth_of(z: i32) -> f32 {
    let z = z.clamp(-(1 << 23) + 1, (1 << 23) - 1);
    CLEAR_DEPTH + z as f32 / (1 << 24) as f32
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Kind {
    /// Depth only.
    Mask,
    /// A sprite with z 0: not depth tested.
    Sprite,
    /// A sprite with a z: drawn where it is greater than the depth.
    Tested,
}

#[derive(Clone, Debug, PartialEq)]
struct Batch {
    kind: Kind,
    /// SEQD blend: 1 additive, 2 subtractive, anything else alpha.
    blend: u8,
    /// The sheet's key (sprites).
    sheet: Option<u64>,
    indices: Range<u32>,
}

/// One canvas frame: vertices, indices and the draws over them, in order.
#[derive(Clone, Debug, Default, PartialEq)]
struct Frame {
    target: AssetId<Image>,
    size: [u32; 2],
    vertices: Vec<f32>,
    indices: Vec<u32>,
    batches: Vec<Batch>,
}

impl Frame {
    /// The frame's draws: layout units to the canvas's pixels (the software
    /// canvas's `(x + CANVAS_PAD) * scale`, `y * scale`) and on to clip
    /// space; uvs in sequence texels to the texture's 0..1.
    fn build(
        target: AssetId<Image>,
        scale: f32,
        draws: &[Draw],
        textures: &[Texture],
        keys: &[u64],
        capacity: [usize; 3],
    ) -> Self {
        let size = canvas_size(scale);
        let mut f = Frame {
            target,
            size,
            vertices: Vec::with_capacity(capacity[0]),
            indices: Vec::with_capacity(capacity[1]),
            batches: Vec::with_capacity(capacity[2]),
        };
        let [w, h] = size.map(|v| v as f32);
        let clip = |[x, y]: [f32; 2]| {
            let (px, py) = ((x + CANVAS_PAD) * scale, y * scale);
            [px / w * 2. - 1., 1. - py / h * 2.]
        };
        for draw in draws {
            match draw {
                Draw::Mask { polygons, z } => {
                    for q in polygons {
                        let corners = q.map(|p| (clip(p), [0.; 2], [0.; 4]));
                        f.quad(Kind::Mask, 0, None, *z, corners);
                    }
                }
                Draw::Quads { quads, z, sheet } => {
                    let t = &textures[*sheet];
                    let [tw, th] = t.size.map(|v| v as f32);
                    let kind = if *z == 0 { Kind::Sprite } else { Kind::Tested };
                    for quad in quads {
                        let [u0, v0, u1, v1] = quad.uv.map(|v| v as f32 * t.texel_scale);
                        let uv = [[u0, v0], [u1, v0], [u0, v1], [u1, v1]];
                        let corners: [_; 4] = std::array::from_fn(|i| {
                            (
                                clip(quad.corners[i]),
                                [uv[i][0] / tw, uv[i][1] / th],
                                quad.colors[i],
                            )
                        });
                        let blend = match quad.blend {
                            1 => 1,
                            2 => 2,
                            _ => 0,
                        };
                        f.quad(kind, blend, Some(keys[*sheet]), *z, corners);
                    }
                }
            }
        }
        f
    }

    /// A quad as the software canvas's two triangles (corners 0 1 2, 1 3 2),
    /// joined to the last batch when it draws the same way.
    fn quad(
        &mut self,
        kind: Kind,
        blend: u8,
        sheet: Option<u64>,
        z: i32,
        corners: [([f32; 2], [f32; 2], [f32; 4]); 4],
    ) {
        let base = (self.vertices.len() / FLOATS) as u32;
        let depth = depth_of(z);
        for (p, uv, c) in corners {
            self.vertices.extend(p);
            self.vertices.extend(uv);
            self.vertices.extend(c);
            self.vertices.push(depth);
        }
        let start = self.indices.len() as u32;
        self.indices
            .extend([0, 1, 2, 1, 3, 2].map(|i: u32| base + i));
        let end = self.indices.len() as u32;
        match self.batches.last_mut() {
            Some(b) if b.kind == kind && b.blend == blend && b.sheet == sheet => {
                b.indices.end = end;
            }
            _ => self.batches.push(Batch {
                kind,
                blend,
                sheet,
                indices: start..end,
            }),
        }
    }
}

/// A sheet's pixels the render world has not had yet.
struct Upload {
    key: u64,
    rgba: Vec<u8>,
    size: [u32; 2],
}

/// The main world's side: this frame's draws and the sheets they need.
#[derive(Resource, Default)]
pub struct HudCanvas {
    frame: Option<Frame>,
    uploads: Vec<Upload>,
    dropped: Vec<u64>,
    /// Sheets the render world has, by fingerprint.
    sent: HashSet<u64>,
    /// The last frame's vertex, index and batch counts: the next frame's
    /// lists start that large instead of growing from empty.
    capacity: [usize; 3],
    /// The textures' fingerprints, kept for its capacity.
    keys: Vec<u64>,
}

impl HudCanvas {
    /// Draws `draws` into `target` this frame, a canvas at `scale` pixels
    /// per layout unit. A sheet is copied the first time it is seen and
    /// kept while the HUD uses it.
    pub fn draw(
        &mut self,
        target: AssetId<Image>,
        scale: f32,
        draws: &[Draw],
        textures: &[Texture],
    ) {
        let mut keys = std::mem::take(&mut self.keys);
        keys.clear();
        keys.extend(textures.iter().map(Texture::fingerprint));
        for (t, &key) in textures.iter().zip(&keys) {
            if self.sent.insert(key) {
                self.uploads.push(Upload {
                    key,
                    rgba: t.rgba.to_vec(),
                    size: t.size.map(|v| v as u32),
                });
            }
        }
        if self.sent.len() > keys.len() + 16 {
            let unused: Vec<u64> = self
                .sent
                .iter()
                .filter(|k| !keys.contains(k))
                .copied()
                .collect();
            for k in unused {
                self.sent.remove(&k);
                self.dropped.push(k);
            }
        }
        let frame = Frame::build(target, scale, draws, textures, &keys, self.capacity);
        self.capacity = [
            frame.vertices.len(),
            frame.indices.len(),
            frame.batches.len(),
        ];
        self.frame = Some(frame);
        self.keys = keys;
    }

    /// Sends every sheet again with the next draw (after replacing one in
    /// place).
    pub fn forget(&mut self) {
        self.dropped.extend(self.sent.drain());
    }
}

/// What extraction brought: sheets to drop, then to add, and the newest
/// frame.
#[derive(Resource, Default)]
struct Inbox {
    dropped: Vec<u64>,
    uploads: Vec<Upload>,
    frame: Option<Frame>,
}

fn extract(mut main: ResMut<MainWorld>, mut inbox: ResMut<Inbox>) {
    let Some(mut c) = main.get_resource_mut::<HudCanvas>() else {
        return;
    };
    if c.frame.is_none() && c.uploads.is_empty() && c.dropped.is_empty() {
        return;
    }
    let c = &mut *c;
    inbox.dropped.append(&mut c.dropped);
    inbox.uploads.append(&mut c.uploads);
    if let Some(f) = c.frame.take() {
        inbox.frame = Some(f);
    }
}

#[derive(Resource)]
struct HudPipelines {
    layout: BindGroupLayoutDescriptor,
    sampler: Sampler,
    /// By kind and blend (masks: blend 0 only).
    draw: HashMap<(Kind, u8), CachedRenderPipelineId>,
    resolve: CachedRenderPipelineId,
}

fn blend_state(blend: u8) -> BlendState {
    // Colour: alpha `src*a + dst*(1-a)`, additive `dst + src*a`,
    // subtractive `dst - src*a`. Coverage: "over" for alpha, the larger for
    // additive, unchanged for subtractive.
    let (color, alpha) = match blend {
        1 => (
            BlendComponent {
                src_factor: BlendFactor::SrcAlpha,
                dst_factor: BlendFactor::One,
                operation: BlendOperation::Add,
            },
            BlendComponent {
                src_factor: BlendFactor::One,
                dst_factor: BlendFactor::One,
                operation: BlendOperation::Max,
            },
        ),
        2 => (
            BlendComponent {
                src_factor: BlendFactor::SrcAlpha,
                dst_factor: BlendFactor::One,
                operation: BlendOperation::ReverseSubtract,
            },
            BlendComponent {
                src_factor: BlendFactor::Zero,
                dst_factor: BlendFactor::One,
                operation: BlendOperation::Add,
            },
        ),
        _ => (
            BlendComponent {
                src_factor: BlendFactor::SrcAlpha,
                dst_factor: BlendFactor::OneMinusSrcAlpha,
                operation: BlendOperation::Add,
            },
            BlendComponent {
                src_factor: BlendFactor::One,
                dst_factor: BlendFactor::OneMinusSrcAlpha,
                operation: BlendOperation::Add,
            },
        ),
    };
    BlendState { color, alpha }
}

fn init_pipelines(
    mut commands: Commands,
    device: Res<RenderDevice>,
    cache: Res<PipelineCache>,
    fullscreen: Res<FullscreenShader>,
    server: Res<AssetServer>,
) {
    let shader: Handle<Shader> = server
        .load(AssetPath::from_path_buf(embedded_path!("hud_canvas.wgsl")).with_source("embedded"));
    let layout = BindGroupLayoutDescriptor::new(
        "hud canvas sheet layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
            ),
        ),
    );
    // Bilinear, clamped to the edge: the software canvas's `Texture::sample`.
    let sampler = device.create_sampler(&SamplerDescriptor {
        label: Some("hud canvas sheet"),
        min_filter: FilterMode::Linear,
        mag_filter: FilterMode::Linear,
        ..default()
    });
    let vertex = VertexState {
        shader: shader.clone(),
        entry_point: Some("vertex".into()),
        buffers: vec![VertexBufferLayout::from_vertex_formats(
            VertexStepMode::Vertex,
            [
                VertexFormat::Float32x2,
                VertexFormat::Float32x2,
                VertexFormat::Float32x4,
                VertexFormat::Float32,
            ],
        )],
        ..default()
    };
    let mut draw = HashMap::new();
    let kinds = [
        (Kind::Mask, 0),
        (Kind::Sprite, 0),
        (Kind::Sprite, 1),
        (Kind::Sprite, 2),
        (Kind::Tested, 0),
        (Kind::Tested, 1),
        (Kind::Tested, 2),
    ];
    for (kind, blend) in kinds {
        let (entry, target, depth_write_enabled, depth_compare) = match kind {
            Kind::Mask => (
                "mask",
                ColorTargetState {
                    format: DRAWN,
                    blend: None,
                    write_mask: ColorWrites::empty(),
                },
                true,
                CompareFunction::Always,
            ),
            Kind::Sprite | Kind::Tested => (
                "sprite",
                ColorTargetState {
                    format: DRAWN,
                    blend: Some(blend_state(blend)),
                    write_mask: ColorWrites::ALL,
                },
                false,
                if kind == Kind::Tested {
                    CompareFunction::Greater
                } else {
                    CompareFunction::Always
                },
            ),
        };
        let id = cache.queue_render_pipeline(RenderPipelineDescriptor {
            label: Some("hud canvas".into()),
            layout: vec![layout.clone()],
            vertex: vertex.clone(),
            fragment: Some(FragmentState {
                shader: shader.clone(),
                entry_point: Some(entry.into()),
                targets: vec![Some(target)],
                ..default()
            }),
            depth_stencil: Some(DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(depth_write_enabled),
                depth_compare: Some(depth_compare),
                stencil: default(),
                bias: default(),
            }),
            ..default()
        });
        draw.insert((kind, blend), id);
    }
    let resolve = cache.queue_render_pipeline(RenderPipelineDescriptor {
        label: Some("hud canvas resolve".into()),
        layout: vec![layout.clone()],
        vertex: fullscreen.to_vertex_state(),
        fragment: Some(FragmentState {
            shader,
            entry_point: Some("resolve".into()),
            targets: vec![Some(ColorTargetState {
                format: DRAWN,
                blend: None,
                write_mask: ColorWrites::ALL,
            })],
            ..default()
        }),
        ..default()
    });
    commands.insert_resource(HudPipelines {
        layout,
        sampler,
        draw,
        resolve,
    });
}

/// A sheet's texture in the render world.
struct GpuSheet {
    group: BindGroup,
}

/// The drawn canvas and its depth, at the target's size.
struct Targets {
    size: [u32; 2],
    drawn: TextureView,
    drawn_group: BindGroup,
    depth: TextureView,
}

/// The render world's side.
#[derive(Resource, Default)]
struct HudGpu {
    sheets: HashMap<u64, GpuSheet>,
    /// A 1x1 sheet for the masks' draws, which sample nothing (the drawn
    /// canvas cannot be bound while it is the target).
    blank: Option<BindGroup>,
    targets: Option<Targets>,
    /// The last frame and its buffers, until it is drawn.
    pending: Option<(Frame, Buffer, Buffer)>,
    /// The vertex and index buffers the frames are written into, with their
    /// sizes: kept from frame to frame and only replaced by larger ones.
    vertex_buffer: Option<(Buffer, u64)>,
    index_buffer: Option<(Buffer, u64)>,
}

fn prepare(
    mut inbox: ResMut<Inbox>,
    mut gpu: ResMut<HudGpu>,
    pipelines: Option<Res<HudPipelines>>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    cache: Res<PipelineCache>,
) {
    let Some(pipelines) = pipelines else { return };
    let gpu = &mut *gpu;
    for key in inbox.dropped.drain(..) {
        gpu.sheets.remove(&key);
    }
    let layout = cache.get_bind_group_layout(&pipelines.layout);
    if gpu.blank.is_none() {
        inbox.uploads.insert(
            0,
            Upload {
                key: BLANK,
                rgba: vec![0; 4],
                size: [1, 1],
            },
        );
    }
    for u in inbox.uploads.drain(..) {
        let texture = texture(&device, "hud canvas sheet", u.size, DRAWN, false);
        queue.write_texture(
            TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: Origin3d::ZERO,
                aspect: TextureAspect::All,
            },
            &u.rgba,
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(u.size[0] * 4),
                rows_per_image: Some(u.size[1]),
            },
            Extent3d {
                width: u.size[0],
                height: u.size[1],
                depth_or_array_layers: 1,
            },
        );
        let view = texture.create_view(&TextureViewDescriptor::default());
        let group = device.create_bind_group(
            Some("hud canvas sheet"),
            &layout,
            &BindGroupEntries::sequential((&view, &pipelines.sampler)),
        );
        if u.key == BLANK && gpu.blank.is_none() {
            gpu.blank = Some(group);
        } else {
            gpu.sheets.insert(u.key, GpuSheet { group });
        }
    }
    let Some(frame) = inbox.frame.take() else {
        return;
    };
    if gpu.targets.as_ref().is_none_or(|t| t.size != frame.size) {
        let drawn = texture(&device, "hud canvas drawn", frame.size, DRAWN, true)
            .create_view(&TextureViewDescriptor::default());
        let depth = texture(&device, "hud canvas depth", frame.size, DEPTH, true)
            .create_view(&TextureViewDescriptor::default());
        let drawn_group = device.create_bind_group(
            Some("hud canvas drawn"),
            &layout,
            &BindGroupEntries::sequential((&drawn, &pipelines.sampler)),
        );
        gpu.targets = Some(Targets {
            size: frame.size,
            drawn,
            drawn_group,
            depth,
        });
    }
    // A frame with nothing in it still clears the canvas: one zero-area
    // triangle keeps the buffers non-empty.
    let vertices: &[f32] = if frame.vertices.is_empty() {
        &[0.; FLOATS]
    } else {
        &frame.vertices
    };
    let indices: &[u32] = if frame.indices.is_empty() {
        &[0, 0, 0]
    } else {
        &frame.indices
    };
    let vertex = write_kept(
        &device,
        &queue,
        &mut gpu.vertex_buffer,
        "hud canvas vertices",
        BufferUsages::VERTEX,
        bytemuck::cast_slice(vertices),
    );
    let index = write_kept(
        &device,
        &queue,
        &mut gpu.index_buffer,
        "hud canvas indices",
        BufferUsages::INDEX,
        bytemuck::cast_slice(indices),
    );
    gpu.pending = Some((frame, vertex, index));
}

/// Writes `bytes` at the start of the kept buffer, made anew (a power of two
/// in size) only when it is too small. The draw reads the frame's own index
/// ranges, so what lies past `bytes` is never read.
fn write_kept(
    device: &RenderDevice,
    queue: &RenderQueue,
    kept: &mut Option<(Buffer, u64)>,
    label: &'static str,
    usage: BufferUsages,
    bytes: &[u8],
) -> Buffer {
    let need = bytes.len() as u64;
    if kept.as_ref().is_none_or(|(_, size)| *size < need) {
        let size = need.next_power_of_two().max(4096);
        let buffer = device.create_buffer(&BufferDescriptor {
            label: Some(label),
            size,
            usage: usage | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        *kept = Some((buffer, size));
    }
    let (buffer, _) = kept.as_ref().expect("kept buffer");
    queue.write_buffer(buffer, 0, bytes);
    buffer.clone()
}

fn texture(
    device: &RenderDevice,
    label: &'static str,
    size: [u32; 2],
    format: TextureFormat,
    attachment: bool,
) -> GpuTexture {
    device.create_texture(&TextureDescriptor {
        label: Some(label),
        size: Extent3d {
            width: size[0].max(1),
            height: size[1].max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage: if attachment {
            TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING
        } else {
            TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST
        },
        view_formats: &[],
    })
}

/// Draws the pending frame, once its pipelines, sheets and target exist;
/// until then the HUD image keeps its last picture.
fn draw(
    mut gpu: ResMut<HudGpu>,
    pipelines: Option<Res<HudPipelines>>,
    images: Res<RenderAssets<GpuImage>>,
    cache: Res<PipelineCache>,
    mut ctx: RenderContext,
) {
    let Some(pipelines) = pipelines else { return };
    let gpu = &mut *gpu;
    let (Some((frame, vertex, index)), Some(targets)) = (&gpu.pending, &gpu.targets) else {
        return;
    };
    let Some(image) = images.get(frame.target) else {
        return;
    };
    let Some(resolve) = cache.get_render_pipeline(pipelines.resolve) else {
        return;
    };
    let mut steps = Vec::with_capacity(frame.batches.len());
    for b in &frame.batches {
        let Some(pipeline) = cache.get_render_pipeline(pipelines.draw[&(b.kind, b.blend)]) else {
            return;
        };
        let group = match b.sheet {
            Some(key) => match gpu.sheets.get(&key) {
                Some(s) => &s.group,
                None => return,
            },
            None => match &gpu.blank {
                Some(g) => g,
                None => return,
            },
        };
        steps.push((pipeline, group, b.indices.clone()));
    }
    let target = image.texture.create_view(&TextureViewDescriptor {
        label: Some("hud canvas target"),
        format: Some(DRAWN),
        ..default()
    });
    {
        let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
            label: Some("hud canvas"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &targets.drawn,
                depth_slice: None,
                resolve_target: None,
                ops: Operations::default(),
            })],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &targets.depth,
                depth_ops: Some(Operations {
                    load: LoadOp::Clear(CLEAR_DEPTH),
                    store: StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_vertex_buffer(0, vertex.slice(..));
        pass.set_index_buffer(index.slice(..), IndexFormat::Uint32);
        for (pipeline, group, indices) in steps {
            pass.set_render_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw_indexed(indices, 0, 0..1);
        }
    }
    {
        let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
            label: Some("hud canvas resolve"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &target,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_render_pipeline(resolve);
        pass.set_bind_group(0, &targets.drawn_group, &[]);
        pass.draw(0..3, 0..1);
    }
    gpu.pending = None;
}

pub struct HudCanvasPlugin;

impl Plugin for HudCanvasPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "hud_canvas.wgsl");
        app.init_resource::<HudCanvas>();
        let Some(render) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render
            .init_resource::<Inbox>()
            .init_resource::<HudGpu>()
            .add_systems(RenderStartup, init_pipelines)
            .add_systems(ExtractSchedule, extract)
            .add_systems(Render, prepare.in_set(RenderSystems::PrepareResources))
            .add_systems(
                RenderGraph,
                draw.in_set(RenderGraphSystems::Render)
                    .before(camera_driver),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use data::sprite_sequence::Quad;

    fn quad(corners: [[f32; 2]; 4], blend: i32) -> Quad {
        Quad {
            corners,
            uv: [0, 0, 4, 2],
            colors: [[1., 0.5, 0.25, 1.]; 4],
            blend,
        }
    }

    const SQUARE: [[f32; 2]; 4] = [[0., 0.], [10., 0.], [0., 10.], [10., 10.]];

    #[test]
    fn layout_units_land_on_the_software_canvas_pixels() {
        let rgba = [255u8; 8 * 4 * 4];
        let textures = [Texture {
            rgba: &rgba,
            size: [8, 4],
            texel_scale: 2.,
        }];
        let draws = [Draw::Quads {
            quads: vec![quad(SQUARE, 0)],
            z: 0,
            sheet: 0,
        }];
        let f = Frame::build(AssetId::default(), 2., &draws, &textures, &[7], [0; 3]);
        assert_eq!(f.size, canvas_size(2.));
        let [w, h] = f.size.map(|v| v as f32);
        // Corner 3: layout (10, 10) is pixel ((10 + pad) * 2, 20).
        let v = &f.vertices[3 * FLOATS..4 * FLOATS];
        let px = (v[0] + 1.) / 2. * w;
        let py = (1. - v[1]) / 2. * h;
        assert!((px - (10. + CANVAS_PAD) * 2.).abs() < 1e-3);
        assert!((py - 20.).abs() < 1e-3);
        // uv (4, 2) sequence texels at texel scale 2 is the whole 8x4 sheet.
        assert_eq!(&v[2..4], &[1., 1.]);
        assert_eq!(&v[4..8], &[1., 0.5, 0.25, 1.]);
        assert_eq!(v[8], CLEAR_DEPTH);
        assert_eq!(f.indices, vec![0, 1, 2, 1, 3, 2]);
    }

    #[test]
    fn draws_batch_in_order_and_split_where_they_draw_differently() {
        let rgba = [255u8; 16];
        let textures = [
            Texture {
                rgba: &rgba,
                size: [2, 2],
                texel_scale: 1.,
            },
            Texture {
                rgba: &rgba[..4],
                size: [1, 1],
                texel_scale: 1.,
            },
        ];
        let draws = [
            Draw::Mask {
                polygons: vec![SQUARE, SQUARE],
                z: 200,
            },
            Draw::Quads {
                quads: vec![quad(SQUARE, 0), quad(SQUARE, 0), quad(SQUARE, 1)],
                z: 300,
                sheet: 0,
            },
            Draw::Quads {
                quads: vec![quad(SQUARE, 7)],
                z: 0,
                sheet: 1,
            },
        ];
        let f = Frame::build(AssetId::default(), 1., &draws, &textures, &[11, 22], [0; 3]);
        let shape: Vec<_> = f
            .batches
            .iter()
            .map(|b| (b.kind, b.blend, b.sheet, b.indices.clone()))
            .collect();
        assert_eq!(
            shape,
            vec![
                (Kind::Mask, 0, None, 0..12),
                (Kind::Tested, 0, Some(11), 12..24),
                (Kind::Tested, 1, Some(11), 24..30),
                (Kind::Sprite, 0, Some(22), 30..36),
            ]
        );
        assert_eq!(f.vertices[8], depth_of(200));
    }

    #[test]
    fn depths_keep_the_order_and_equality_of_z() {
        let zs = [
            -20000,
            -1,
            0,
            1,
            2,
            100,
            200,
            600,
            2000,
            6000,
            20000,
            1 << 22,
        ];
        for pair in zs.windows(2) {
            assert!(depth_of(pair[0]) < depth_of(pair[1]), "{pair:?}");
        }
        assert_eq!(depth_of(0), CLEAR_DEPTH);
        for z in zs {
            // Exact: the value round-trips.
            assert_eq!(((depth_of(z) - CLEAR_DEPTH) * (1 << 24) as f32) as i32, z);
        }
    }

    #[test]
    fn sheets_are_sent_once_and_dropped_when_long_unused() {
        let pixels: Vec<Vec<u8>> = (0..40u8).map(|i| vec![i; 4]).collect();
        let tex = |i: usize| Texture {
            rgba: &pixels[i],
            size: [1, 1],
            texel_scale: 1.,
        };
        let mut c = HudCanvas::default();
        let target = AssetId::default();
        c.draw(target, 1., &[], &[tex(0), tex(1)]);
        c.draw(target, 1., &[], &[tex(0), tex(1)]);
        assert_eq!(c.uploads.len(), 2);
        for i in 2..19 {
            c.draw(target, 1., &[], &[tex(0), tex(i)]);
        }
        // 19 sheets seen, two in use: past 16 spare, the unused go.
        assert_eq!(c.uploads.len(), 19);
        assert_eq!(c.sent.len(), 2);
        assert_eq!(c.dropped.len(), 17);
        c.forget();
        assert!(c.sent.is_empty());
        assert_eq!(c.dropped.len(), 19);
        c.draw(target, 1., &[], &[tex(0)]);
        assert_eq!(c.uploads.len(), 20);
    }
}
