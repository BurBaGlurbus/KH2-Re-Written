//! dk::Glow (FUN_140169bd0, DAT_140abd198): the area's bloom. The exe's map
//! and sky opaque chunks write a stencil of 0xff where a triangle has a vertex
//! alpha over 0x80 (FUN_1401ba2c0, FUN_1401b9090) and 0 elsewhere; after the
//! scene the glow copies the frame where the stencil is 0xff, shrinks it to a
//! quarter, blurs it with six horizontal and vertical pairs of half-blended
//! shifted copies and adds the result back at full weight. No threshold and no
//! strength: the only input is an on/off flag (arif flag bit 4 at map load,
//! FUN_1403a5a80; SeqGlow in events).
//!
//! The room has no stencil, so the scene's alpha channel holds it: opaque draws
//! write their class to alpha (`fog.wgsl`; map and sky chunks carry a `UV_1`
//! class per triangle, models are class 0: FUN_1401bb350 writes the same stencil
//! for them and their vertices carry no alpha over 0x80 here), and blended draws
//! on a [`Glow`] camera leave alpha alone ([`keeps_alpha`]). The pass puts alpha
//! back to 1 when it is done.
use bevy::{
    asset::{AssetPath, embedded_asset, embedded_path},
    camera::CameraOutputMode,
    color::LinearRgba,
    core_pipeline::{
        FullscreenShader,
        schedule::{Core3d, Core3dSystems},
    },
    light::{ShadowFilteringMethod, cluster::ClusterConfig},
    mesh::VertexBufferLayout,
    pbr::MeshPipelineKey,
    prelude::*,
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        camera::ExtractedCamera,
        diagnostic::RecordDiagnostics,
        extract_component::{ExtractComponent, ExtractComponentPlugin},
        render_resource::{
            BindGroup, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries,
            BlendComponent, BlendFactor, BlendOperation, BlendState, Buffer, BufferInitDescriptor,
            BufferUsages, CachedRenderPipelineId, ColorTargetState, ColorWrites, Extent3d,
            FilterMode, FragmentState, LoadOp, Operations, PipelineCache, PrimitiveState,
            PrimitiveTopology, RenderPassColorAttachment, RenderPassDescriptor, RenderPipeline,
            RenderPipelineDescriptor, Sampler, SamplerBindingType, SamplerDescriptor, ShaderStages,
            SpecializedRenderPipeline, SpecializedRenderPipelines, StoreOp, TextureDescriptor,
            TextureDimension, TextureFormat, TextureSampleType, TextureUsages, TextureView,
            VertexFormat, VertexState, VertexStepMode,
            binding_types::{sampler, texture_2d},
        },
        renderer::{RenderContext, RenderDevice, ViewQuery},
        texture::{CachedTexture, TextureCache},
        view::ViewTarget,
    },
    shader::Shader,
};

/// On a scene camera: runs the pass, and keeps alpha for the stencil. A camera
/// without it (the camp's character views) draws as it always did.
#[derive(Component, Clone, Copy, Debug, ExtractComponent)]
pub struct Glow {
    pub on: bool,
    /// The camera's own clear colour; `None` follows the `ClearColor` resource.
    pub clear: Option<Color>,
}

/// The stencil's clear (0): the camera's clear colour with alpha 0.
fn clear_stencil(global: Res<ClearColor>, mut cameras: Query<(&mut Camera, &Glow)>) {
    for (mut camera, glow) in &mut cameras {
        let colour = glow.clear.unwrap_or(global.0).with_alpha(0.);
        if !matches!(camera.clear_color, ClearColorConfig::Custom(c) if c == colour) {
            camera.clear_color = ClearColorConfig::Custom(colour);
        }
    }
}

/// What a [`Glow`] camera wears: the marker below in its pipeline key, and a
/// depth buffer the sun's visibility test can copy from.
pub fn camera(
    on: bool,
    clear: Option<Color>,
) -> (Glow, ShadowFilteringMethod, ClusterConfig, Camera3d) {
    (
        Glow { on, clear },
        ShadowFilteringMethod::Hardware2x2,
        // Everything drawn is unlit: no lights to sort into clusters.
        ClusterConfig::None,
        Camera3d {
            depth_texture_usages: (TextureUsages::RENDER_ATTACHMENT
                | TextureUsages::TEXTURE_BINDING)
                .into(),
            ..default()
        },
    )
}

/// Pipelines of a [`Glow`] camera. The room draws no shadows, so the filter's
/// key bits are free to mark it (the default is Gaussian).
pub fn keeps_alpha(key: MeshPipelineKey) -> bool {
    key & MeshPipelineKey::SHADOW_FILTER_METHOD_RESERVED_BITS
        == MeshPipelineKey::SHADOW_FILTER_METHOD_HARDWARE_2X2
}

/// Nothing but the map and the sky writes the stencil.
pub fn keep_alpha(descriptor: &mut RenderPipelineDescriptor) {
    if let Some(fragment) = descriptor.fragment.as_mut() {
        for target in fragment.targets.iter_mut().flatten() {
            target.write_mask = ColorWrites::COLOR;
        }
    }
}

/// A blended draw that stands in front of the glow as far as it covers the
/// frame: the stencil in the alpha channel is taken down by the draw's own
/// alpha (`dst * (1 - As)`), so its solid middle has no glow and its soft
/// edge keeps the share of the glow behind that shows through it. [rewrite
/// design: the exe's stencil is one bit, written by opaque draws only]
pub fn cover_alpha(descriptor: &mut RenderPipelineDescriptor) {
    if let Some(fragment) = descriptor.fragment.as_mut() {
        for target in fragment.targets.iter_mut().flatten() {
            let color = target.blend.map_or(BlendComponent::OVER, |b| b.color);
            target.blend = Some(BlendState {
                color,
                alpha: BlendComponent {
                    src_factor: BlendFactor::Zero,
                    dst_factor: BlendFactor::OneMinusSrcAlpha,
                    operation: BlendOperation::Add,
                },
            });
            target.write_mask = ColorWrites::ALL;
        }
    }
}

/// A map or sky opaque triangle's class: 1 when a vertex alpha (`c / 128`) is
/// over 0x80 (FUN_1401b9b30), one per corner of the triangle list.
pub fn triangle_classes(alphas: &[f32]) -> Vec<[f32; 2]> {
    let mut out = Vec::with_capacity(alphas.len());
    for t in alphas.chunks(3) {
        let class = if t.iter().any(|a| *a > 1.) { 1. } else { 0. };
        out.extend(std::iter::repeat_n([class, 0.], t.len()));
    }
    out
}

const QUAD_VERTICES: u32 = 4;
/// Masked copy, shrink, 6 x 2 x (copy, half blend), composite.
const QUADS: usize = 2 + 6 * 2 * 2 + 1;
/// The table at 0x1405b1f80: (a, c, d) of each iteration.
const SHIFTS: [[i32; 3]; 6] = [
    [1, 0, -1],
    [-1, 1, 0],
    [2, 0, -2],
    [-2, 2, 0],
    [0, 0, -3],
    [0, 3, 0],
];

/// One quad in the exe's terms: destination and source rectangles in pixels of
/// their targets, with those targets' sizes.
struct Rect {
    dest: [f32; 4],
    uv: [f32; 4],
    dest_size: [f32; 2],
    source_size: [f32; 2],
}

fn rects(w: u32, h: u32) -> Vec<Rect> {
    let (w4, h4) = ((w / 4) as f32, (h / 4) as f32);
    let (w, h) = (w as f32, h as f32);
    let (full, small) = ([w, h], [w4, h4]);
    let mut out = Vec::with_capacity(QUADS);
    // A: the masked 1:1 copy. B: 4:1.
    out.push(Rect {
        dest: [0., 0., w, h],
        uv: [0.5, 0.5, w + 0.5, h + 0.5],
        dest_size: full,
        source_size: full,
    });
    out.push(Rect {
        dest: [0., 0., w4, h4],
        uv: [1.5, 1.5, w - 0.5, h - 0.5],
        dest_size: small,
        source_size: full,
    });
    // C: v = (a, c, d) · 16 · 0.5 in 12.4 units; the destination's shift
    // is snapped to whole pixels by `vertices`.
    for [a, c, d] in SHIFTS {
        let (v0, v2, v3) = (
            (a * 8) as f32 / 16.,
            (c * 8) as f32 / 16.,
            (d * 8) as f32 / 16.,
        );
        let shift = v0;
        for pass in 0..2 {
            let m = if pass == 0 { 0. } else { 1. };
            out.push(Rect {
                dest: [0., 0., w4, h4],
                uv: [0.5 + m, 0.5 + m, w4 + 0.5 - m, h4 + 0.5 - m],
                dest_size: small,
                source_size: small,
            });
            let (dest, uv) = if pass == 0 {
                (
                    [shift, 0., w4 + shift, h4],
                    [0.5 + v2, 0.5, w4 + 0.5 + v3, h4 + 0.5],
                )
            } else {
                (
                    [0., shift, w4, h4 + shift],
                    [0.5, 0.5 + v2, w4 + 0.5, h4 + 0.5 + v3],
                )
            };
            out.push(Rect {
                dest,
                uv,
                dest_size: small,
                source_size: small,
            });
        }
    }
    // D: the composite.
    out.push(Rect {
        dest: [0., 0., w, h],
        uv: [0.5, 0.5, w4, h4],
        dest_size: full,
        source_size: small,
    });
    out
}

/// A destination corner in the target's pixels: FUN_140168c90 adds 8 (half a
/// pixel) to each 12.4 position, as it adds 8 to the UVs, so a plain copy
/// (`uv` from 0.5) puts each texel centre on a pixel centre: a 1:1 copy, and
/// only the shifted half-blends blur. [I: matched to the PC's picture. Read
/// as vertex shader 000's `ceil(p - 0.5)` with no other offset, the corners
/// fall on x, every copy is a half-texel blend and the twelve passes carry
/// the glow 30-40 px up and left of its source at 2560x1440 (the lamps'
/// blobs); with corners on the GS pixel centre (ceil(x + 0.5)) it lands
/// about 20 px down and right, apart from the lamp. The original's lamp
/// tiles show no halo past 2 px and their cores are brighter than the
/// unglowed tile: the glow sits on its source. VS 000's position offsets
/// (cbConstantVS from dev +0x138, the GS XYOFFSET set by FUN_1404726b0) are
/// not traced.]
fn corner(x: f32) -> f32 {
    x + 0.5
}

fn vertices(rects: &[Rect]) -> Vec<[f32; 4]> {
    let mut out = Vec::with_capacity(rects.len() * QUAD_VERTICES as usize);
    for r in rects {
        let px = |x: f32, y: f32| {
            let (x, y) = (corner(x), corner(y));
            [2. * x / r.dest_size[0] - 1., 1. - 2. * y / r.dest_size[1]]
        };
        let st = |u: f32, v: f32| [u / r.source_size[0], v / r.source_size[1]];
        let [x0, y0, x1, y1] = r.dest;
        let [u0, v0, u1, v1] = r.uv;
        for (p, t) in [
            (px(x0, y0), st(u0, v0)),
            (px(x1, y0), st(u1, v0)),
            (px(x0, y1), st(u0, v1)),
            (px(x1, y1), st(u1, v1)),
        ] {
            out.push([p[0], p[1], t[0], t[1]]);
        }
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Kind {
    /// The stencil test: the scene's colour where its alpha is set.
    Masked,
    /// No blend.
    Copy,
    /// ALPHA_1 0x4000000064: 0.5·Cs + 0.5·Cd.
    Half,
    /// ALPHA_1 0x8000000068: Cs + Cd.
    Add,
    /// The scene's alpha back to 1.
    Reset,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    kind: Kind,
    format: TextureFormat,
}

#[derive(Resource)]
struct GlowPipeline {
    layout: BindGroupLayoutDescriptor,
    sampler: Sampler,
    shader: Handle<Shader>,
    fullscreen: FullscreenShader,
}

fn init_pipeline(
    mut commands: Commands,
    device: Res<RenderDevice>,
    fullscreen: Res<FullscreenShader>,
    server: Res<AssetServer>,
) {
    let layout = BindGroupLayoutDescriptor::new(
        "glow bind group layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
            ),
        ),
    );
    // CLAMP / CLAMP (FUN_1401271c0(1,1,0,0)); linear.
    let sampler = device.create_sampler(&SamplerDescriptor {
        min_filter: FilterMode::Linear,
        mag_filter: FilterMode::Linear,
        ..default()
    });
    commands.insert_resource(GlowPipeline {
        layout,
        sampler,
        shader: server
            .load(AssetPath::from_path_buf(embedded_path!("glow.wgsl")).with_source("embedded")),
        fullscreen: fullscreen.clone(),
    });
}

impl SpecializedRenderPipeline for GlowPipeline {
    type Key = Key;

    fn specialize(&self, key: Key) -> RenderPipelineDescriptor {
        let (entry, blend, write_mask) = match key.kind {
            Kind::Masked => ("masked", None, ColorWrites::ALL),
            Kind::Copy => ("copy", None, ColorWrites::ALL),
            Kind::Half => {
                let half = BlendComponent {
                    src_factor: BlendFactor::Constant,
                    dst_factor: BlendFactor::OneMinusConstant,
                    operation: BlendOperation::Add,
                };
                (
                    "copy",
                    Some(BlendState {
                        color: half,
                        alpha: half,
                    }),
                    ColorWrites::ALL,
                )
            }
            Kind::Add => {
                let add = BlendComponent {
                    src_factor: BlendFactor::One,
                    dst_factor: BlendFactor::One,
                    operation: BlendOperation::Add,
                };
                (
                    "copy",
                    Some(BlendState {
                        color: add,
                        alpha: add,
                    }),
                    ColorWrites::COLOR,
                )
            }
            Kind::Reset => ("opaque", None, ColorWrites::ALPHA),
        };
        let vertex = if key.kind == Kind::Reset {
            self.fullscreen.to_vertex_state()
        } else {
            VertexState {
                shader: self.shader.clone(),
                entry_point: Some("vertex".into()),
                buffers: vec![VertexBufferLayout::from_vertex_formats(
                    VertexStepMode::Vertex,
                    [VertexFormat::Float32x2, VertexFormat::Float32x2],
                )],
                ..default()
            }
        };
        RenderPipelineDescriptor {
            label: Some("glow".into()),
            layout: if key.kind == Kind::Reset {
                Vec::new()
            } else {
                vec![self.layout.clone()]
            },
            vertex,
            primitive: PrimitiveState {
                topology: if key.kind == Kind::Reset {
                    PrimitiveTopology::TriangleList
                } else {
                    PrimitiveTopology::TriangleStrip
                },
                ..default()
            },
            fragment: Some(FragmentState {
                shader: self.shader.clone(),
                entry_point: Some(entry.into()),
                targets: vec![Some(ColorTargetState {
                    format: key.format,
                    blend,
                    write_mask,
                })],
                ..default()
            }),
            ..default()
        }
    }
}

/// The small targets' format: blends on the stored values, as the PC's.
const TARGET: TextureFormat = TextureFormat::Rgba8Unorm;

#[derive(Component)]
struct GlowView {
    /// RT1 at full size, then the two quarter-size targets (RT1 and RT2).
    full: CachedTexture,
    a: CachedTexture,
    b: CachedTexture,
    masked: CachedRenderPipelineId,
    copy: CachedRenderPipelineId,
    half: CachedRenderPipelineId,
    add: CachedRenderPipelineId,
    vertices: Buffer,
}

/// The alpha reset's pipeline, on a view whose output still needs it.
#[derive(Component)]
struct GlowReset(CachedRenderPipelineId);

/// The scene's alpha is only the stencil, and nothing after the glow reads
/// it but the copy into the camera's target. A [`Glow`] camera that is the
/// first to write its target (Bevy's plain copy) instead copies the colour
/// and keeps the target's cleared alpha of 1: the same picture without a
/// full-screen pass that rewrote every pixel's alpha each frame (0.14 ms at
/// 5120x2880, T713). Others keep the reset.
const KEEP_CLEARED_ALPHA: BlendState = BlendState {
    color: BlendComponent::REPLACE,
    alpha: BlendComponent {
        src_factor: BlendFactor::Zero,
        dst_factor: BlendFactor::One,
        operation: BlendOperation::Add,
    },
};

/// Gives each [`Glow`] view it can the opaque copy of [`KEEP_CLEARED_ALPHA`]
/// (before Bevy picks the copy's pipeline), with its clear's alpha at 1.
fn opaque_output(global: Res<ClearColor>, mut views: Query<&mut ExtractedCamera, With<Glow>>) {
    for mut camera in &mut views {
        if camera.sorted_camera_index_for_target != 0 {
            continue;
        }
        let CameraOutputMode::Write {
            blend_state: None,
            clear_color,
        } = camera.output_mode
        else {
            continue;
        };
        let colour = match clear_color {
            ClearColorConfig::Default => global.0,
            ClearColorConfig::Custom(c) => c,
            ClearColorConfig::None => continue,
        };
        camera.output_mode = CameraOutputMode::Write {
            blend_state: Some(KEEP_CLEARED_ALPHA),
            clear_color: ClearColorConfig::Custom(colour.with_alpha(1.)),
        };
    }
}

/// Whether a view's copy leaves an opaque alpha without the reset.
fn copies_opaque(camera: &ExtractedCamera) -> bool {
    matches!(
        camera.output_mode,
        CameraOutputMode::Write {
            blend_state: Some(KEEP_CLEARED_ALPHA),
            ..
        }
    )
}

/// `KH2RW_GLOW_OFF` [compare aid]: the pass skipped, for a before/after of
/// what it adds.
static GLOW_OFF: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| crate::env::is_set("KH2RW_GLOW_OFF"));

/// The vertices of the last size seen.
#[derive(Resource, Default)]
struct GlowGeometry(Option<([u32; 2], Buffer)>);

#[allow(clippy::too_many_arguments)]
fn prepare(
    mut commands: Commands,
    views: Query<(Entity, &ExtractedCamera, &ViewTarget, &Glow)>,
    mut cache: ResMut<TextureCache>,
    device: Res<RenderDevice>,
    pipeline_cache: Res<PipelineCache>,
    pipeline: Res<GlowPipeline>,
    mut pipelines: ResMut<SpecializedRenderPipelines<GlowPipeline>>,
    mut geometry: ResMut<GlowGeometry>,
) {
    for (entity, camera, target, glow) in &views {
        let format = target.main_texture_format();
        let mut id =
            |kind, format| pipelines.specialize(&pipeline_cache, &pipeline, Key { kind, format });
        if copies_opaque(camera) {
            commands.entity(entity).remove::<GlowReset>();
        } else {
            let reset = id(Kind::Reset, format);
            commands.entity(entity).insert(GlowReset(reset));
        }
        let size = camera.physical_target_size.unwrap_or_default();
        if !glow.on || *GLOW_OFF || size.x < 4 || size.y < 4 {
            commands.entity(entity).remove::<GlowView>();
            continue;
        }
        let (masked, copy, half, add) = (
            id(Kind::Masked, TARGET),
            id(Kind::Copy, TARGET),
            id(Kind::Half, TARGET),
            id(Kind::Add, format),
        );
        let mut texture = |label, width, height| {
            cache.get(
                &device,
                TextureDescriptor {
                    label: Some(label),
                    size: Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format: TARGET,
                    usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
            )
        };
        let (full, a, b) = (
            texture("glow_full", size.x, size.y),
            texture("glow_a", size.x / 4, size.y / 4),
            texture("glow_b", size.x / 4, size.y / 4),
        );
        let key = [size.x, size.y];
        let vertices = match &geometry.0 {
            Some((at, buffer)) if *at == key => buffer.clone(),
            _ => {
                let data: Vec<u8> = vertices(&rects(size.x, size.y))
                    .iter()
                    .flatten()
                    .flat_map(|f| f.to_le_bytes())
                    .collect();
                let buffer = device.create_buffer_with_data(&BufferInitDescriptor {
                    label: Some("glow vertices"),
                    contents: &data,
                    usage: BufferUsages::VERTEX,
                });
                geometry.0 = Some((key, buffer.clone()));
                buffer
            }
        };
        commands.entity(entity).insert(GlowView {
            full,
            a,
            b,
            masked,
            copy,
            half,
            add,
            vertices,
        });
    }
}

/// One pass: its quads, each with its pipeline, from one source.
fn run(
    ctx: &mut RenderContext,
    span: &'static str,
    target: &TextureView,
    keep: bool,
    vertices: &Buffer,
    draws: &[(&RenderPipeline, Option<&BindGroup>, u32)],
) {
    let descriptor = RenderPassDescriptor {
        label: Some("glow"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: if keep {
                Operations {
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                }
            } else {
                Operations::default()
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    };
    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let mut pass = ctx.begin_tracked_render_pass(descriptor);
    let span = diagnostics.pass_span(&mut pass, span);
    pass.set_vertex_buffer(0, vertices.slice(..));
    pass.set_blend_constant(LinearRgba::new(0.5, 0.5, 0.5, 0.5));
    for (pipeline, group, quad) in draws {
        pass.set_render_pipeline(pipeline);
        if let Some(group) = group {
            pass.set_bind_group(0, group, &[]);
        }
        pass.draw(quad * QUAD_VERTICES..(quad + 1) * QUAD_VERTICES, 0..1);
    }
    span.end(&mut pass);
}

/// The pass's bind groups by the texture view each samples: the views live
/// for many frames (a view id is never reused), so their groups are made
/// once. A few are kept; past that the list starts again.
#[derive(Default)]
struct GlowGroups(Vec<(bevy::render::render_resource::TextureViewId, BindGroup)>);

const KEPT_GLOW_GROUPS: usize = 8;

/// FUN_140169bd0.
fn glow(
    view: ViewQuery<(&ViewTarget, Option<&GlowReset>, Option<&GlowView>)>,
    cache: Res<PipelineCache>,
    pipeline: Res<GlowPipeline>,
    mut kept: Local<GlowGroups>,
    mut ctx: RenderContext,
) {
    let (target, reset, glow) = view.into_inner();
    let scene = target.main_texture_view();
    if let Some(g) = glow {
        let found = (
            cache.get_render_pipeline(g.masked),
            cache.get_render_pipeline(g.copy),
            cache.get_render_pipeline(g.half),
            cache.get_render_pipeline(g.add),
        );
        if let (Some(masked), Some(copy), Some(half), Some(add)) = found {
            let layout = cache.get_bind_group_layout(&pipeline.layout);
            let device = ctx.render_device().clone();
            let mut group = |view: &TextureView| {
                if let Some((_, g)) = kept.0.iter().find(|(id, _)| *id == view.id()) {
                    return g.clone();
                }
                if kept.0.len() >= KEPT_GLOW_GROUPS {
                    kept.0.clear();
                }
                let g = device.create_bind_group(
                    Some("glow bind group"),
                    &layout,
                    &BindGroupEntries::sequential((view, &pipeline.sampler)),
                );
                kept.0.push((view.id(), g.clone()));
                g
            };
            let (from_scene, from_full, from_a, from_b) = (
                group(scene),
                group(&g.full.default_view),
                group(&g.a.default_view),
                group(&g.b.default_view),
            );
            let v = &g.vertices;
            run(
                &mut ctx,
                "glow_mask",
                &g.full.default_view,
                false,
                v,
                &[(masked, Some(&from_scene), 0)],
            );
            run(
                &mut ctx,
                "glow_quarter",
                &g.b.default_view,
                false,
                v,
                &[(copy, Some(&from_full), 1)],
            );
            let mut quad = 2;
            for _ in SHIFTS {
                for (to, from) in [(&g.a, &from_b), (&g.b, &from_a)] {
                    run(
                        &mut ctx,
                        "glow_blur",
                        &to.default_view,
                        false,
                        v,
                        &[(copy, Some(from), quad), (half, Some(from), quad + 1)],
                    );
                    quad += 2;
                }
            }
            run(
                &mut ctx,
                "glow_add",
                scene,
                true,
                v,
                &[(add, Some(&from_b), quad)],
            );
        }
    }
    // The stencil is done with; the frame goes on with an opaque alpha
    // (unless the copy into the target makes it opaque: `opaque_output`).
    if let Some(pipeline) = reset.and_then(|r| cache.get_render_pipeline(r.0)) {
        let descriptor = RenderPassDescriptor {
            label: Some("glow reset"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: scene,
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
        };
        let diagnostics = ctx.diagnostic_recorder();
        let diagnostics = diagnostics.as_deref();
        let mut pass = ctx.begin_tracked_render_pass(descriptor);
        let span = diagnostics.pass_span(&mut pass, "glow_reset");
        pass.set_render_pipeline(pipeline);
        pass.draw(0..3, 0..1);
        span.end(&mut pass);
    }
}

/// The glow's render system, for what must draw into the frame before it.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct GlowPass;

pub struct GlowPlugin;

impl Plugin for GlowPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "glow.wgsl");
        app.add_plugins((
            ExtractComponentPlugin::<Glow>::default(),
            crate::lens_probe::LensProbePlugin,
            crate::refraction::RefractionPlugin,
            crate::actor_shadow::ActorShadowPlugin,
            crate::actor_light::ActorLightPlugin,
        ))
        .add_systems(PostUpdate, clear_stencil);
        let Some(render) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render
            .init_resource::<SpecializedRenderPipelines<GlowPipeline>>()
            .init_resource::<GlowGeometry>()
            .add_systems(RenderStartup, init_pipeline)
            .add_systems(Render, opaque_output.in_set(RenderSystems::PrepareViews))
            .add_systems(Render, prepare.in_set(RenderSystems::PrepareResources))
            .add_systems(
                Core3d,
                glow.in_set(Core3dSystems::EarlyPostProcess)
                    .in_set(GlowPass),
            );
    }
}
