//! The exe's per-area fog (draw-01 §4.5, §8.1) as a `StandardMaterial`
//! extension: `f = clamp((far - w) / (far - near), min/255, max/255)` with
//! `w` the view-space depth, `rgb = c * f + fog * (1 - f)` blended in the
//! exe's gamma space. Bevy's own distance fog has no lower bound on `f`,
//! so the cap (tt08 keeps at most 25.5% fog) needs this shader.
use bevy::{
    asset::{AssetPath, embedded_asset, embedded_path},
    mesh::MeshVertexBufferLayoutRef,
    pbr::{
        ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline,
        MaterialPlugin, MeshPipelineKey,
    },
    prelude::*,
    render::render_resource::{
        AsBindGroup, BlendComponent, BlendFactor, BlendOperation, BlendState,
        RenderPipelineDescriptor, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};
use std::sync::Mutex;

/// A type-14 environment record's fog fields.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FogParams {
    pub colour: [u8; 3],
    pub near: f32,
    pub far: f32,
    /// 0..=255 byte scale (FogParam z/w times 255).
    pub min: f32,
    pub max: f32,
}

impl FogParams {
    /// FUN_14016f830: fog is off iff min == 0, max == 255 and the colour is
    /// the neutral grey 0x808080. A record without fog uses
    /// near 1000, far 1,000,000, min 0, max 255 (FUN_14016f690).
    pub fn enabled(&self) -> bool {
        !(self.min == 0. && self.max == 255. && self.colour == [0x80; 3])
    }
}

/// Fog applied to materials created from now on; an area load sets it
/// before its models spawn (every draw of an area shares one record).
static CURRENT: Mutex<Option<FogParams>> = Mutex::new(None);

pub fn set_current(params: Option<FogParams>) {
    *CURRENT.lock().unwrap() = params.filter(FogParams::enabled);
}

fn current() -> Option<FogParams> {
    *CURRENT.lock().unwrap()
}

/// The area's fog as last set (None without fog).
pub fn current_params() -> Option<FogParams> {
    current()
}

/// The area's fog colour scaled by a scene tint (0x80 = 1.0) as
/// FUN_1401626f0 rescales the current fog from the area's record, as the
/// shader's colour; `None` without fog.
pub fn tinted_colour(tint: [u8; 3]) -> Option<Vec4> {
    let p = current()?;
    let c = |k: usize| ((u32::from(p.colour[k]) * u32::from(tint[k])) >> 7).min(255) as f32 / 255.;
    Some(Vec4::new(c(0), c(1), c(2), 1.))
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
#[bind_group_data(FogKey)]
pub struct FogExt {
    /// (-1/(far-near), far/(far-near), min/255, max/255); enabled flag in w
    /// of `colour`.
    #[uniform(100)]
    pub param: Vec4,
    #[uniform(100)]
    pub colour: Vec4,
    /// A character's light (`actor_light`): rgb multiplies the stored
    /// colour (0x80 = 1.0, cbShaderParam[1]) when w is set.
    #[uniform(100)]
    pub tint: Vec4,
    /// A model group drawn as stealth (`obj_set_stealth`, FUN_1401d1730) when
    /// w is set: no texture, the frame under it multiplied by rgb (0x80 =
    /// 1.0, the stealth colour) in the exe's gamma space.
    #[uniform(100)]
    pub stealth: Vec4,
    /// The base material is unlit (copied from it by [`material`]): its
    /// pipeline is built without Bevy's lighting code, which an unlit draw
    /// never runs but whose registers slowed every fragment (T713: the
    /// opaque pass about 30% faster, the same colours).
    pub unlit: bool,
    /// A blended draw that covers the glow behind it as far as it covers
    /// the frame (`glow::cover_alpha`): a picture with soft edges that is
    /// to stand in front of a glowing sky as an opaque thing does. [rewrite
    /// design: a made world's symbol on the world map]
    pub covers_glow: bool,
}

/// [`FogExt`]'s part of the pipeline key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FogKey {
    unlit: bool,
    stealth: bool,
    covers_glow: bool,
}

impl From<&FogExt> for FogKey {
    fn from(ext: &FogExt) -> Self {
        FogKey {
            unlit: ext.unlit,
            stealth: ext.stealth.w > 0.5,
            covers_glow: ext.covers_glow,
        }
    }
}

impl MaterialExtension for FogExt {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(
            AssetPath::from_path_buf(embedded_path!("fog.wgsl")).with_source("embedded"),
        )
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    /// On a glow camera opaque draws write the exe's stencil to the alpha
    /// channel: their `UV_1` class, or 0 for a model without one. Blended
    /// draws leave it alone (the alpha pass masks the frame's alpha).
    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if key.bind_group_data.unlit
            && let Some(fragment) = descriptor.fragment.as_mut()
        {
            fragment.shader_defs.push("FOG_UNLIT".into());
        }
        let blend = key.mesh_key & MeshPipelineKey::BLEND_RESERVED_BITS;
        if blend == MeshPipelineKey::BLEND_MULTIPLY
            && let Some(fragment) = descriptor.fragment.as_mut()
        {
            // `AlphaMode::Multiply` stands for the GS's subtractive ALPHA_1
            // 0x8000000042, Cd - Cs·As (D3D REV_SUBTRACT): a map chunk with
            // descriptor fc bit 7 and not bit 6 (FUN_1401cf5e0). The shader
            // hands Cs·As.
            for target in fragment.targets.iter_mut().flatten() {
                target.blend = Some(BlendState {
                    color: BlendComponent {
                        src_factor: BlendFactor::One,
                        dst_factor: BlendFactor::One,
                        operation: BlendOperation::ReverseSubtract,
                    },
                    alpha: BlendComponent {
                        src_factor: BlendFactor::Zero,
                        dst_factor: BlendFactor::One,
                        operation: BlendOperation::Add,
                    },
                });
            }
        }
        if key.bind_group_data.stealth
            && let Some(fragment) = descriptor.fragment.as_mut()
        {
            // FUN_1401d1730 samples a copy of the frame at the fragment's own
            // screen place (the 0x341 transform: x / width + 0.5 - 2048 /
            // width) and colours it: here the target times the shader's
            // colour. [I] the copy and the target are the same pixels; groups
            // of one model that overlap multiply twice.
            fragment.shader_defs.push("FOG_STEALTH".into());
            for target in fragment.targets.iter_mut().flatten() {
                target.blend = Some(BlendState {
                    color: BlendComponent {
                        src_factor: BlendFactor::Dst,
                        dst_factor: BlendFactor::Zero,
                        operation: BlendOperation::Add,
                    },
                    alpha: BlendComponent {
                        src_factor: BlendFactor::Zero,
                        dst_factor: BlendFactor::One,
                        operation: BlendOperation::Add,
                    },
                });
            }
        }
        if crate::glow::keeps_alpha(key.mesh_key) {
            if blend == MeshPipelineKey::BLEND_OPAQUE {
                if let Some(fragment) = descriptor.fragment.as_mut() {
                    fragment.shader_defs.push("GLOW_STENCIL".into());
                }
            } else if key.bind_group_data.covers_glow {
                crate::glow::cover_alpha(descriptor);
            } else {
                crate::glow::keep_alpha(descriptor);
            }
        }
        Ok(())
    }
}

pub type FogMaterial = ExtendedMaterial<StandardMaterial, FogExt>;

impl FogExt {
    pub fn from_params(params: Option<FogParams>) -> Self {
        match params {
            Some(p) => {
                let span = (p.far - p.near).max(1e-3);
                FogExt {
                    param: Vec4::new(-1. / span, p.far / span, p.min / 255., p.max / 255.),
                    colour: Vec4::new(
                        p.colour[0] as f32 / 255.,
                        p.colour[1] as f32 / 255.,
                        p.colour[2] as f32 / 255.,
                        1.,
                    ),
                    tint: Vec4::ZERO,
                    stealth: Vec4::ZERO,
                    unlit: false,
                    covers_glow: false,
                }
            }
            None => FogExt::default(),
        }
    }
}

pub fn material(base: StandardMaterial, fogged: bool) -> FogMaterial {
    let extension = FogExt {
        unlit: base.unlit,
        ..FogExt::from_params(if fogged { current() } else { None })
    };
    ExtendedMaterial { base, extension }
}

/// `Assets<FogMaterial>::add` for a plain base material, fogged with the
/// area's current record.
pub trait AddFogged {
    fn add_fogged(&mut self, base: StandardMaterial) -> Handle<FogMaterial>;
    /// Unfogged (sky layer 0 and screen-space overlays).
    fn add_plain(&mut self, base: StandardMaterial) -> Handle<FogMaterial>;
}

impl AddFogged for Assets<FogMaterial> {
    fn add_fogged(&mut self, base: StandardMaterial) -> Handle<FogMaterial> {
        self.add(material(base, true))
    }

    fn add_plain(&mut self, base: StandardMaterial) -> Handle<FogMaterial> {
        self.add(material(base, false))
    }
}

pub struct FogPlugin;

impl Plugin for FogPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "fog.wgsl");
        app.add_plugins(MaterialPlugin::<FogMaterial>::default());
    }
}
