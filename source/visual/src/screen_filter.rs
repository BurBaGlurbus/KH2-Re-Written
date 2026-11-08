//! The PC version's last full-screen copy (pixel shader 046 of the exe's
//! embedded DXBC, cbuffer `cbConstantPS` at cb6): Display Brightness and the
//! Colorblind filter of the Game Settings overlay.
//!
//! ```text
//! c.rgb = pow(c.rgb, inverseGamma)                    // always
//! if type != 0:
//!     sim   = S[(type - 1) * 11 + severity] * c.rgb   // 3x3, no interpolation
//!     c.rgb += E[type - 1] * (c.rgb - sim)
//! ```
//!
//! `inverseGamma = 2.2 / (b + 2.2)` with b = brightness / 50 (FUN_1401268c0,
//! brightness -50..=50 from the overlay, FUN_1405061c0); type 0 off, 1
//! protan, 2 deutan, 3 tritan, severity 1..=10 (FUN_140125d00, clamped by
//! FUN_140506240). The simulation matrices S are the exe's (they equal
//! Machado, Oliveira and Fernandes 2009); E are its error-shift matrices.
//! The pass works on the gamma-encoded picture, as the exe's does (no
//! linearise around the matrices); the shader does not clamp.
//!
//! Here it runs on the 2D camera that composes the frame (the scene, the HUD
//! and the menus), after everything it draws, and only when it changes
//! something.
use bevy::{
    asset::{AssetPath, embedded_asset, embedded_path},
    core_pipeline::{
        FullscreenShader,
        schedule::{Core2d, Core2dSystems},
    },
    prelude::*,
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        extract_component::{ExtractComponent, ExtractComponentPlugin},
        render_resource::{
            BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries,
            BufferInitDescriptor, BufferUsages, CachedRenderPipelineId, ColorTargetState,
            ColorWrites, FragmentState, Operations, PipelineCache, RenderPassColorAttachment,
            RenderPassDescriptor, RenderPipelineDescriptor, Sampler, SamplerBindingType,
            SamplerDescriptor, ShaderStages, SpecializedRenderPipeline, SpecializedRenderPipelines,
            TextureFormat, TextureSampleType, VertexState,
            binding_types::{sampler, texture_2d, uniform_buffer_sized},
        },
        renderer::{RenderContext, RenderDevice, ViewQuery},
        view::ViewTarget,
    },
    shader::Shader,
};

/// Colorblind filter types of the overlay (record +0x10).
pub const VISION_TYPES: [&str; 4] = ["Off", "Protanopia", "Deuteranopia", "Tritanopia"];
/// Display Brightness range (record +0x0c).
pub const BRIGHTNESS: std::ops::RangeInclusive<i16> = -50..=50;
/// Colorblind strength range (record +0x12).
pub const SEVERITY: std::ops::RangeInclusive<u8> = 1..=10;
/// The uniform's size: exponent, switch, two padded 3x3 matrices.
const UNIFORM_BYTES: usize = 112;

/// The simulation matrices, row-major (out.r = row 0 . rgb), 11 per type
/// (index 0 the identity, never chosen from the menu).
#[rustfmt::skip]
pub const SIMULATION: [[f32; 9]; 33] = [
    // protan 0: identity
    [1., 0., 0., 0., 1., 0., 0., 0., 1.],
    [0.856167, 0.182038, -0.038205, 0.029342, 0.955115, 0.015544, -0.002880, -0.001563, 1.004443],
    [0.734766, 0.334872, -0.069637, 0.051840, 0.919198, 0.028963, -0.004928, -0.004209, 1.009137],
    [0.630323, 0.465641, -0.095964, 0.069181, 0.890046, 0.040773, -0.006308, -0.007724, 1.014032],
    [0.539009, 0.579343, -0.118352, 0.082546, 0.866121, 0.051332, -0.007136, -0.011959, 1.019095],
    [0.458064, 0.679578, -0.137642, 0.092785, 0.846313, 0.060902, -0.007494, -0.016807, 1.024301],
    [0.385450, 0.769005, -0.154455, 0.100526, 0.829802, 0.069673, -0.007442, -0.022190, 1.029632],
    [0.319627, 0.849633, -0.169261, 0.106241, 0.815969, 0.077790, -0.007025, -0.028051, 1.035076],
    [0.259411, 0.923008, -0.182420, 0.110296, 0.804340, 0.085364, -0.006276, -0.034346, 1.040622],
    [0.203876, 0.990338, -0.194214, 0.112975, 0.794542, 0.092483, -0.005222, -0.041043, 1.046265],
    [0.152286, 1.052583, -0.204868, 0.114503, 0.786281, 0.099216, -0.003882, -0.048116, 1.051998],
    // deutan 0: identity
    [1., 0., 0., 0., 1., 0., 0., 0., 1.],
    [0.866435, 0.177704, -0.044139, 0.049567, 0.939063, 0.011370, -0.003453, 0.007233, 0.996220],
    [0.760729, 0.319078, -0.079807, 0.090568, 0.889315, 0.020117, -0.006027, 0.013325, 0.992702],
    [0.675425, 0.433850, -0.109275, 0.125303, 0.847755, 0.026942, -0.007950, 0.018572, 0.989378],
    [0.605511, 0.528560, -0.134071, 0.155318, 0.812366, 0.032316, -0.009376, 0.023176, 0.986200],
    [0.547494, 0.607765, -0.155259, 0.181692, 0.781742, 0.036566, -0.010410, 0.027275, 0.983136],
    [0.498864, 0.674741, -0.173604, 0.205199, 0.754872, 0.039929, -0.011131, 0.030969, 0.980162],
    [0.457771, 0.731899, -0.189670, 0.226409, 0.731012, 0.042579, -0.011595, 0.034333, 0.977261],
    [0.422823, 0.781057, -0.203881, 0.245752, 0.709602, 0.044646, -0.011843, 0.037423, 0.974421],
    [0.392952, 0.823610, -0.216562, 0.263559, 0.690210, 0.046232, -0.011910, 0.040281, 0.971630],
    [0.367322, 0.860646, -0.227968, 0.280085, 0.672501, 0.047413, -0.011820, 0.042940, 0.968881],
    // tritan 0: identity
    [1., 0., 0., 0., 1., 0., 0., 0., 1.],
    [0.926670, 0.092514, -0.019184, 0.021191, 0.964503, 0.014306, 0.008437, 0.054813, 0.936750],
    [0.895720, 0.133330, -0.029050, 0.029997, 0.945400, 0.024603, 0.013027, 0.104707, 0.882266],
    [0.905871, 0.127791, -0.033662, 0.026856, 0.941251, 0.031893, 0.013410, 0.148296, 0.838294],
    [0.948035, 0.089490, -0.037526, 0.014364, 0.946792, 0.038844, 0.010853, 0.193991, 0.795156],
    [1.017277, 0.027029, -0.044306, -0.006113, 0.958479, 0.047634, 0.006379, 0.248708, 0.744913],
    [1.104996, -0.046633, -0.058363, -0.032137, 0.971635, 0.060503, 0.001336, 0.317922, 0.680742],
    [1.193214, -0.109812, -0.083402, -0.058496, 0.979410, 0.079086, -0.002346, 0.403492, 0.598854],
    [1.257728, -0.139648, -0.118081, -0.078003, 0.975409, 0.102594, -0.003316, 0.501214, 0.502102],
    [1.278864, -0.125333, -0.153531, -0.084748, 0.957674, 0.127074, -0.000989, 0.601151, 0.399838],
    [1.255528, -0.076749, -0.178779, -0.078411, 0.930809, 0.147602, 0.004733, 0.691367, 0.303900],
];

/// The error-shift matrices per type, row-major.
#[rustfmt::skip]
pub const ERROR_SHIFT: [[f32; 9]; 3] = [
    [0.5, 1., 1., 0.5, 0.5, 0.5, 0.5, 0.5, 0.5],
    [0.5, 0., 0.5, 1., 0., 1., 0.5, 0., 0.5],
    [0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 1., 1., 0.5],
];

/// FUN_1401268c0: the final copy's exponent for an overlay brightness.
pub fn inverse_gamma(brightness: i16) -> f32 {
    let b = brightness.clamp(*BRIGHTNESS.start(), *BRIGHTNESS.end()) as f32 / 50.;
    2.2 / (b + 2.2)
}

/// On the 2D camera that composes the frame: the overlay's brightness and
/// colour filter.
#[derive(Component, Clone, Copy, Debug, PartialEq, ExtractComponent)]
pub struct ScreenFilter {
    pub brightness: i16,
    /// 0 off, 1..=3 (`VISION_TYPES`).
    pub vision: u8,
    /// 1..=10.
    pub severity: u8,
}

impl Default for ScreenFilter {
    fn default() -> Self {
        Self {
            brightness: 0,
            vision: 0,
            severity: 1,
        }
    }
}

impl ScreenFilter {
    /// Nothing to do: the copy would return the picture unchanged.
    pub fn is_identity(&self) -> bool {
        self.brightness == 0 && self.uploaded().0 == 0
    }

    /// FUN_140506240: type 0 uploads (0, 0); severity clamps to 1..=10.
    pub fn uploaded(&self) -> (u32, u32) {
        if self.vision == 0 || self.vision > 3 {
            (0, 0)
        } else {
            (
                self.vision as u32,
                self.severity.clamp(*SEVERITY.start(), *SEVERITY.end()) as u32,
            )
        }
    }

    fn matrices(&self) -> Option<(&'static [f32; 9], &'static [f32; 9])> {
        let (kind, severity) = self.uploaded();
        (kind != 0).then(|| {
            (
                &SIMULATION[((kind - 1) * 11 + severity) as usize],
                &ERROR_SHIFT[kind as usize - 1],
            )
        })
    }

    /// The shader's input: inverse gamma, the filter switch, the simulation
    /// and error-shift matrices with each row stored as a padded column (the
    /// shader takes `rgb * M`).
    pub fn uniform(&self) -> Vec<u8> {
        let (kind, _) = self.uploaded();
        let mut out = Vec::with_capacity(UNIFORM_BYTES);
        for word in [inverse_gamma(self.brightness).to_bits(), kind, 0, 0] {
            out.extend(word.to_le_bytes());
        }
        let (sim, err) = self.matrices().unwrap_or((&SIMULATION[0], &SIMULATION[0]));
        for m in [sim, err] {
            for row in m.chunks(3) {
                for f in row.iter().chain([&0.]) {
                    out.extend(f.to_le_bytes());
                }
            }
        }
        out
    }

    /// The pass on one gamma-encoded colour, for checks.
    pub fn apply(&self, rgb: [f32; 3]) -> [f32; 3] {
        let g = inverse_gamma(self.brightness);
        let c = rgb.map(|v| v.max(0.).powf(g));
        let Some((sim, err)) = self.matrices() else {
            return c;
        };
        let mul = |m: &[f32; 9], v: [f32; 3]| {
            [0, 1, 2].map(|r| m[3 * r] * v[0] + m[3 * r + 1] * v[1] + m[3 * r + 2] * v[2])
        };
        let s = mul(sim, c);
        let e = mul(err, [0, 1, 2].map(|k| c[k] - s[k]));
        [0, 1, 2].map(|k| c[k] + e[k])
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    format: TextureFormat,
    /// The main texture is sRGB: samples come back linear.
    srgb: bool,
}

#[derive(Resource)]
struct FilterPipeline {
    layout: BindGroupLayoutDescriptor,
    sampler: Sampler,
    vertex: VertexState,
    shader: Handle<Shader>,
}

fn init_pipeline(
    mut commands: Commands,
    device: Res<RenderDevice>,
    server: Res<AssetServer>,
    fullscreen: Res<FullscreenShader>,
) {
    let layout = BindGroupLayoutDescriptor::new(
        "screen filter layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
                uniform_buffer_sized(false, std::num::NonZeroU64::new(UNIFORM_BYTES as u64)),
            ),
        ),
    );
    commands.insert_resource(FilterPipeline {
        layout,
        sampler: device.create_sampler(&SamplerDescriptor::default()),
        vertex: fullscreen.to_vertex_state(),
        shader: server.load(
            AssetPath::from_path_buf(embedded_path!("screen_filter.wgsl")).with_source("embedded"),
        ),
    });
}

impl SpecializedRenderPipeline for FilterPipeline {
    type Key = Key;

    fn specialize(&self, key: Key) -> RenderPipelineDescriptor {
        let mut shader_defs = Vec::new();
        if key.srgb {
            shader_defs.push("SRGB_MAIN".into());
        }
        RenderPipelineDescriptor {
            label: Some("screen filter".into()),
            layout: vec![self.layout.clone()],
            vertex: self.vertex.clone(),
            fragment: Some(FragmentState {
                shader: self.shader.clone(),
                shader_defs,
                entry_point: Some("fragment".into()),
                targets: vec![Some(ColorTargetState {
                    format: key.format,
                    blend: None,
                    write_mask: ColorWrites::ALL,
                })],
            }),
            ..default()
        }
    }
}

#[derive(Component)]
struct FilterView(CachedRenderPipelineId);

fn prepare(
    mut commands: Commands,
    views: Query<(Entity, &ViewTarget, &ScreenFilter)>,
    pipeline_cache: Res<PipelineCache>,
    pipeline: Res<FilterPipeline>,
    mut pipelines: ResMut<SpecializedRenderPipelines<FilterPipeline>>,
) {
    for (entity, target, filter) in &views {
        if filter.is_identity() {
            commands.entity(entity).remove::<FilterView>();
            continue;
        }
        let format = target.main_texture_format();
        let id = pipelines.specialize(
            &pipeline_cache,
            &pipeline,
            Key {
                format,
                srgb: format.is_srgb(),
            },
        );
        commands.entity(entity).insert(FilterView(id));
    }
}

fn filter(
    view: ViewQuery<(&ViewTarget, &ScreenFilter, &FilterView)>,
    cache: Res<PipelineCache>,
    pipeline: Res<FilterPipeline>,
    device: Res<RenderDevice>,
    mut ctx: RenderContext,
) {
    let (target, filter, v) = view.into_inner();
    if filter.is_identity() {
        return;
    }
    let Some(render_pipeline) = cache.get_render_pipeline(v.0) else {
        return;
    };
    let uniform = device.create_buffer_with_data(&BufferInitDescriptor {
        label: Some("screen filter"),
        contents: &filter.uniform(),
        usage: BufferUsages::UNIFORM,
    });
    let post = target.post_process_write();
    let group = device.create_bind_group(
        Some("screen filter"),
        &cache.get_bind_group_layout(&pipeline.layout),
        &BindGroupEntries::sequential((
            post.source,
            &pipeline.sampler,
            uniform.as_entire_binding(),
        )),
    );
    let descriptor = RenderPassDescriptor {
        label: Some("screen filter"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view: post.destination,
            depth_slice: None,
            resolve_target: None,
            ops: Operations::default(),
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    };
    let mut pass = ctx.command_encoder().begin_render_pass(&descriptor);
    pass.set_pipeline(render_pipeline);
    pass.set_bind_group(0, &group, &[]);
    pass.draw(0..3, 0..1);
}

/// The filter's settings for the frame-composing 2D camera.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct ScreenFilterSettings(pub ScreenFilter);

/// Puts the settings on the 2D layout camera.
fn attach(
    mut commands: Commands,
    settings: Res<ScreenFilterSettings>,
    cameras: Query<(Entity, Option<&ScreenFilter>), With<crate::overlay::Ui2dCamera>>,
) {
    for (entity, current) in &cameras {
        if current != Some(&settings.0) {
            commands.entity(entity).insert(settings.0);
        }
    }
}

pub struct ScreenFilterPlugin;

impl Plugin for ScreenFilterPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "screen_filter.wgsl");
        app.add_plugins(ExtractComponentPlugin::<ScreenFilter>::default())
            .init_resource::<ScreenFilterSettings>()
            .add_systems(PostUpdate, attach);
        let Some(render) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render
            .init_resource::<SpecializedRenderPipelines<FilterPipeline>>()
            .add_systems(RenderStartup, init_pipeline)
            .add_systems(Render, prepare.in_set(RenderSystems::PrepareResources))
            .add_systems(Core2d, filter.in_set(Core2dSystems::PostProcess));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brightness_maps_to_the_exes_exponent() {
        assert!((inverse_gamma(-50) - 2.2 / 1.2).abs() < 1e-6);
        assert_eq!(inverse_gamma(0), 1.);
        assert!((inverse_gamma(50) - 0.6875).abs() < 1e-6);
    }

    #[test]
    fn severity_picks_one_tabulated_matrix() {
        let f = ScreenFilter {
            brightness: 0,
            vision: 2,
            severity: 10,
        };
        assert_eq!(f.uploaded(), (2, 10));
        // Deutan at full strength is index 21.
        assert_eq!(f.matrices().unwrap().0[0], 0.367322);
        // Off uploads (0, 0); an out-of-range strength clamps.
        let off = ScreenFilter { vision: 0, ..f };
        assert_eq!(off.uploaded(), (0, 0));
        assert!(off.is_identity());
        let high = ScreenFilter { severity: 40, ..f };
        assert_eq!(high.uploaded(), (2, 10));
    }

    #[test]
    fn the_filter_shifts_what_the_simulation_loses() {
        // Grey stays grey (each simulation row sums to about 1).
        let f = ScreenFilter {
            brightness: 0,
            vision: 1,
            severity: 10,
        };
        let g = f.apply([0.5, 0.5, 0.5]);
        assert!(g.iter().all(|v| (v - 0.5).abs() < 1e-3), "{g:?}");
        // Pure red: what protanopia loses (0.85 of red) is pushed into all
        // three channels.
        let r = f.apply([1., 0., 0.]);
        assert!((r[0] - 1.3133).abs() < 1e-3, "{r:?}");
        assert!((r[1] - 0.3685).abs() < 1e-3 && (r[2] - 0.3685).abs() < 1e-3);
        assert_eq!(f.uniform().len(), UNIFORM_BYTES);
    }
}
