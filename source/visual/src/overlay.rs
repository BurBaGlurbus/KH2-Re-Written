//! GPU drawing of menu 2D layouts (title, camp menu) in the original's
//! layout space: 512x416 PS2 units widened to 682.67x416 for 16:9 with no X
//! origin (title-01 §3.1), so x runs from -85.33 to 597.33.
//!
//! Colour math follows the exe's sprite shaders: texture x vertex colour
//! (vertex bytes / 128), clamped, blended in gamma space (the camera uses
//! `CompositingSpace::Srgb`). SEQD blend 0 is alpha, 1 additive, 2
//! subtractive (destination - source x alpha), as in the repo's gauge
//! canvas.
use crate::circle_mask::{Mask, Vertex};
use bevy::{
    asset::{AssetEventSystems, AssetPath, RenderAssetUsages, embedded_asset, embedded_path},
    camera::{CameraOutputMode, CompositingSpace, ScalingMode, visibility::RenderLayers},
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    prelude::*,
    render::render_resource::{
        AsBindGroup, BlendComponent, BlendFactor, BlendOperation, BlendState, Extent3d,
        RenderPipelineDescriptor, SpecializedMeshPipelineError, TextureDescriptor,
        TextureDimension, TextureFormat,
    },
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d, Material2dKey, Material2dPlugin},
};
use data::sprite_sequence::Quad;
use std::collections::HashMap;

/// Visible layout width at 16:9 (512 x 4/3).
pub const WIDE_WIDTH: f32 = 512. * 4. / 3.;
pub const HEIGHT: f32 = 416.;
/// Layout x of the visible area's centre.
const CENTRE_X: f32 = 256.;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BlendKey {
    blend: u8,
    srgb_source: bool,
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
#[bind_group_data(BlendKey)]
pub struct LayoutMaterial {
    #[texture(0)]
    #[sampler(1)]
    pub texture: Handle<Image>,
    pub blend: u8,
    /// The texture is sRGB (a render target): re-encode to gamma.
    pub srgb_source: bool,
}

impl From<&LayoutMaterial> for BlendKey {
    fn from(m: &LayoutMaterial) -> Self {
        BlendKey {
            blend: m.blend,
            srgb_source: m.srgb_source,
        }
    }
}

impl Material2d for LayoutMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(
            AssetPath::from_path_buf(embedded_path!("overlay.wgsl")).with_source("embedded"),
        )
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }

    fn specialize(
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        key: Material2dKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let color = match key.bind_group_data.blend {
            1 => BlendComponent {
                src_factor: BlendFactor::SrcAlpha,
                dst_factor: BlendFactor::One,
                operation: BlendOperation::Add,
            },
            2 => BlendComponent {
                src_factor: BlendFactor::SrcAlpha,
                dst_factor: BlendFactor::One,
                operation: BlendOperation::ReverseSubtract,
            },
            _ => BlendComponent {
                src_factor: BlendFactor::SrcAlpha,
                dst_factor: BlendFactor::OneMinusSrcAlpha,
                operation: BlendOperation::Add,
            },
        };
        // Coverage for overlay layers (premultiplied "over"); additive and
        // subtractive draws leave it unchanged.
        let alpha = if key.bind_group_data.blend == 0 {
            BlendComponent {
                src_factor: BlendFactor::One,
                dst_factor: BlendFactor::OneMinusSrcAlpha,
                operation: BlendOperation::Add,
            }
        } else {
            BlendComponent {
                src_factor: BlendFactor::Zero,
                dst_factor: BlendFactor::One,
                operation: BlendOperation::Add,
            }
        };
        if let Some(fragment) = descriptor.fragment.as_mut() {
            if key.bind_group_data.srgb_source {
                fragment.shader_defs.push("SRGB_SOURCE".into());
            }
            for target in fragment.targets.iter_mut().flatten() {
                target.blend = Some(BlendState { color, alpha });
            }
        }
        Ok(())
    }
}

/// `order` places the 2D camera among the app's cameras; an overlay keeps
/// what earlier cameras drew instead of clearing.
pub struct Ui2dPlugin {
    pub order: isize,
    pub overlay: bool,
}

#[derive(Resource, Clone, Copy)]
struct CameraSettings {
    order: isize,
    overlay: bool,
}

impl Plugin for Ui2dPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "overlay.wgsl");
        app.add_plugins(Material2dPlugin::<LayoutMaterial>::default())
            .init_resource::<Ui2dFrame>()
            .init_resource::<WholeWindow>()
            .insert_resource(CameraSettings {
                order: self.order,
                overlay: self.overlay,
            })
            .add_systems(Startup, spawn_camera)
            .add_systems(
                PostUpdate,
                // A slot's rewrite must reach this frame's asset events: an
                // event a frame late finds the mesh already taken, and the
                // renderer then frees it without a new copy.
                (
                    present.before(AssetEventSystems).in_set(Ui2dPresent),
                    rebind_resized.after(AssetEventSystems),
                    letterbox.before(bevy::camera::CameraUpdateSystems),
                ),
            );
    }
}

/// The system that draws the frame's 2D list: a layer drawn over every
/// other pushes its quads before it (`main::mods::hot_reload::present`).
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Ui2dPresent;

/// A program laying its 2D out across the whole window at any shape
/// (Mythril Studio) rather than in the 16:9 picture: the layout rectangle
/// (left, top, width, height in layout units) the window shows. None (the
/// game, the launcher) keeps the 16:9 picture.
#[derive(Resource, Default, Clone, Copy, PartialEq)]
pub struct WholeWindow(pub Option<[f32; 4]>);

/// A camera drawing to the window that keeps the whole window rather than
/// the view (the touch controls, laid out in window pixels).
#[derive(Component)]
pub struct FullWindow;

/// Where the 16:9 picture sits in a window `size` physical pixels: the
/// whole window when it is 16:9 to within a pixel, else the largest 16:9
/// rectangle centred in it. The 2D layout (HUD, menus, the launcher) is
/// made for 16:9 and stays in this rectangle, never stretched.
pub fn picture_rect(size: UVec2) -> Option<URect> {
    let (w, h) = (u64::from(size.x), u64::from(size.y));
    if w == 0 || h == 0 {
        return None;
    }
    // The width a 16:9 picture of this height takes, rounded.
    let wide = (h * 32 + 9) / 18;
    let (pw, ph) = if wide.abs_diff(w) <= 1 {
        (w, h)
    } else if wide < w {
        (wide, h)
    } else {
        (w, ((w * 18 + 16) / 32).clamp(1, h))
    };
    let at = UVec2::new(((w - pw) / 2) as u32, ((h - ph) / 2) as u32);
    Some(URect::from_corners(
        at,
        at + UVec2::new(pw as u32, ph as u32),
    ))
}

/// The picture's size in physical pixels for a window (none while it is
/// minimized).
pub fn picture_size(window: &Window) -> Option<[u32; 2]> {
    picture_rect(window.physical_size()).map(|r| r.size().to_array())
}

/// Where the view (the 3D scene and the cameras drawing to the window)
/// sits in a window `size` physical pixels. A window wider than 16:9
/// (ultrawide, 21:9 or 32:9) is filled: the scene keeps its height and
/// field of view and shows more at the sides, with the 2D layout in the
/// centred 16:9 picture. A taller one (16:10, 4:3) shows the 16:9 picture
/// with black bars above and below, so nothing is cropped or stretched.
pub fn view_rect(size: UVec2) -> Option<URect> {
    let picture = picture_rect(size)?;
    let fill = WIDE_FILL.load(std::sync::atomic::Ordering::Relaxed);
    Some(if fill && picture.height() == size.y {
        URect::from_corners(UVec2::ZERO, size)
    } else {
        picture
    })
}

/// The Wide Screens setting: a window wider than 16:9 is filled (true) or
/// shows the 16:9 picture with bars (false).
static WIDE_FILL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub fn set_wide_fill(fill: bool) {
    WIDE_FILL.store(fill, std::sync::atomic::Ordering::Relaxed);
}

/// The view's size in physical pixels for a window (none while it is
/// minimized).
pub fn view_size(window: &Window) -> Option<[u32; 2]> {
    view_rect(window.physical_size()).map(|r| r.size().to_array())
}

/// A render target for `picture` drawn at `scale` (the Resolution
/// setting): both sides scaled alike, so the picture keeps its shape when
/// the 8192-texel side limit wgpu promises cuts the scale.
pub fn scaled_target(picture: [u32; 2], scale: f32) -> [u32; 2] {
    let long = picture[0].max(picture[1]).max(1) as f32;
    let scale = scale.min(8192. / long);
    picture.map(|v| ((v as f32 * scale).round() as u32).clamp(1, 8192))
}

/// Puts every camera drawing to the window inside the view (`view_rect`;
/// the rest of the window stays black) and widens the 2D layer's layout
/// across a view wider than 16:9, so the layout keeps its 16:9 picture in
/// the centre at its own proportions.
fn letterbox(
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut cameras: Query<(&mut Camera, &bevy::camera::RenderTarget), Without<FullWindow>>,
    mut layouts: Query<(&mut Projection, &mut Transform), With<Ui2dCamera>>,
    mut frame: ResMut<Ui2dFrame>,
    whole: Res<WholeWindow>,
) {
    let Ok(window) = windows.single() else { return };
    let size = window.physical_size();
    if let Some([x, y, w, h]) = whole.0 {
        // The whole window shows the layout rectangle: no bars, no widening.
        if frame.widen != 1. {
            frame.widen = 1.;
        }
        let at = Vec2::new(x + w / 2. - CENTRE_X, HEIGHT / 2. - (y + h / 2.));
        for (mut projection, mut t) in &mut layouts {
            if let Projection::Orthographic(o) = projection.as_ref()
                && !matches!(o.scaling_mode, ScalingMode::Fixed { width, height }
                    if width == w && height == h)
                && let Projection::Orthographic(o) = projection.as_mut()
            {
                o.scaling_mode = ScalingMode::Fixed {
                    width: w,
                    height: h,
                };
            }
            if t.translation.truncate() != at {
                t.translation.x = at.x;
                t.translation.y = at.y;
            }
        }
        for (mut camera, target) in &mut cameras {
            if matches!(
                target,
                bevy::camera::RenderTarget::Window(bevy::window::WindowRef::Primary)
            ) && camera.viewport.is_some()
            {
                camera.viewport = None;
            }
        }
        return;
    }
    let Some(view) = view_rect(size) else { return };
    let picture = picture_rect(size).unwrap_or(view);
    let widen = view.width() as f32 / picture.width().max(1) as f32;
    if frame.widen != widen {
        frame.widen = widen;
    }
    let layout = ScalingMode::Fixed {
        width: WIDE_WIDTH * widen,
        height: HEIGHT,
    };
    for (mut projection, _) in &mut layouts {
        if let Projection::Orthographic(o) = projection.as_ref()
            && !matches!(o.scaling_mode, ScalingMode::Fixed { width, height }
                if width == WIDE_WIDTH * widen && height == HEIGHT)
            && let Projection::Orthographic(o) = projection.as_mut()
        {
            o.scaling_mode = layout;
        }
    }
    let want = Some(view)
        .filter(|r| r.size() != size)
        .map(|r| (r.min, r.size()));
    for (mut camera, target) in &mut cameras {
        if !matches!(
            target,
            bevy::camera::RenderTarget::Window(bevy::window::WindowRef::Primary)
        ) {
            continue;
        }
        let now = camera
            .viewport
            .as_ref()
            .map(|v| (v.physical_position, v.physical_size));
        if now != want {
            camera.viewport = want.map(|(at, size)| bevy::camera::Viewport {
                physical_position: at,
                physical_size: size,
                ..default()
            });
        }
    }
}

/// A prepared material keeps the texture view it was built with, and an
/// image whose size or format changes gets a new GPU texture (Bevy only
/// reuses one with the same descriptor). So when a sheet's image is resized
/// (the scene target following the window: a resize, a minimize, alt-tab
/// out of full screen, the Resolution setting), the materials sampling it
/// are prepared again; otherwise they go on drawing the old texture's last
/// picture: a frozen scene under a live HUD.
fn rebind_resized(
    mut events: MessageReader<AssetEvent<Image>>,
    images: Res<Assets<Image>>,
    mut materials: ResMut<Assets<LayoutMaterial>>,
    mut known: Local<HashMap<AssetId<Image>, TextureDescriptor<'static>>>,
) {
    let mut changed = Vec::new();
    for event in events.read() {
        match *event {
            AssetEvent::Added { id } | AssetEvent::Modified { id } => {
                let Some(image) = images.get(id) else {
                    continue;
                };
                let descriptor = image.texture_descriptor.clone();
                if known
                    .insert(id, descriptor.clone())
                    .is_some_and(|d| d != descriptor)
                {
                    changed.push(id);
                }
            }
            AssetEvent::Unused { id } | AssetEvent::Removed { id } => {
                known.remove(&id);
            }
            AssetEvent::LoadedWithDependencies { .. } => {}
        }
    }
    if changed.is_empty() {
        return;
    }
    let stale: Vec<_> = materials
        .iter()
        .filter(|(_, m)| changed.contains(&m.texture.id()))
        .map(|(id, _)| id)
        .collect();
    for id in &stale {
        if let Some(m) = materials.get_mut(*id) {
            m.into_inner();
        }
    }
    info!(
        "2D layer: {} image(s) changed size, {} material(s) rebound",
        changed.len(),
        stale.len()
    );
}

/// A registered sheet: its GPU image, HD size and HD texels per sequence
/// texel.
#[derive(Clone)]
pub struct Sheet {
    pub image: Handle<Image>,
    pub size: [u32; 2],
    pub texel_scale: f32,
    pub srgb_source: bool,
}

/// The sheets and this frame's draw list, in draw order.
#[derive(Resource, Default)]
pub struct Ui2dFrame {
    pub sheets: Vec<Sheet>,
    /// The view's width over the 16:9 picture's (above 1 on an ultrawide
    /// window; 0 until the first frame sets it).
    pub widen: f32,
    pub draws: Vec<(usize, Vec<Quad>)>,
    /// This frame's draws already placed for the view (`full_screen`,
    /// `full_view`, `fill`, `push_fitted`): `fit_to_picture` leaves them.
    fitted: Vec<usize>,
    /// This frame's camp menu draws (`push_menu`): their panels and bands at
    /// an edge are mirrored into the sides down to `MENU_MIRROR_MIN_WIDTH`.
    menu_art: Vec<usize>,
    /// This frame's masked draws (`push_masked`): only what lies outside
    /// the mask's cover is drawn.
    masks: Vec<(usize, Mask)>,
    materials: HashMap<(usize, u8), Handle<LayoutMaterial>>,
}

impl Ui2dFrame {
    /// Uploads straight RGBA as a gamma-space (non-sRGB) bilinear sheet.
    pub fn add_sheet(
        &mut self,
        images: &mut Assets<Image>,
        rgba: Vec<u8>,
        size: [u32; 2],
        texel_scale: f32,
    ) -> usize {
        let mut image = Image::new(
            Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            rgba,
            TextureFormat::Rgba8Unorm,
            RenderAssetUsages::RENDER_WORLD,
        );
        image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::ClampToEdge,
            address_mode_v: ImageAddressMode::ClampToEdge,
            mag_filter: ImageFilterMode::Linear,
            min_filter: ImageFilterMode::Linear,
            ..default()
        });
        self.sheets.push(Sheet {
            image: images.add(image),
            size,
            texel_scale,
            srgb_source: false,
        });
        self.sheets.len() - 1
    }

    /// Drops every sheet and this frame's draws: a part's sheets (its HUD,
    /// menus, pictures) go with it when the host leaves it, as this list
    /// outlives the parts. Returns how many sheets went.
    pub fn clear_sheets(&mut self) -> usize {
        let n = self.sheets.len();
        self.sheets.clear();
        self.draws.clear();
        self.fitted.clear();
        self.menu_art.clear();
        self.masks.clear();
        self.materials.clear();
        n
    }

    /// An existing image (e.g. a render target) as a sheet; `srgb` when
    /// its format is sRGB, so samples are re-encoded to gamma.
    pub fn add_image(&mut self, image: Handle<Image>, size: [u32; 2], srgb: bool) -> usize {
        self.sheets.push(Sheet {
            image,
            size,
            texel_scale: 1.,
            srgb_source: srgb,
        });
        self.sheets.len() - 1
    }

    /// A quad of `sheet` (its full texel extent) over the 16:9 picture,
    /// tinted by `rgba`.
    pub fn full_screen(&mut self, sheet: usize, rgba: [f32; 4]) {
        self.quad_across(sheet, rgba, WIDE_WIDTH);
    }

    /// A quad of `sheet` over the whole view (the 3D scene's picture, wider
    /// than the 16:9 picture on an ultrawide window).
    pub fn full_view(&mut self, sheet: usize, rgba: [f32; 4]) {
        self.quad_across(sheet, rgba, self.view_width());
    }

    /// The view's width in layout units.
    pub fn view_width(&self) -> f32 {
        WIDE_WIDTH * self.widen.max(1.)
    }

    /// The camp menu's draws: on an ultrawide view its panels and bands
    /// that reach the picture's edge continue into the sides
    /// (`fit_to_picture`), not only its full-width layers.
    pub fn push_menu(&mut self, sheet: usize, quads: Vec<Quad>) {
        self.menu_art.push(self.draws.len());
        self.draws.push((sheet, quads));
    }

    /// Draws the parts of `quads` the mask's cover leaves (gb::CIRCLE_MASK
    /// before art with sprite flag 0x10, or a musical prompt's ring;
    /// `circle_mask`).
    pub fn push_masked(&mut self, sheet: usize, quads: Vec<Quad>, mask: impl Into<Mask>) {
        self.masks.push((self.draws.len(), mask.into()));
        self.draws.push((sheet, quads));
    }

    /// Draws `quads` exactly where they are, kept to the 16:9 picture on an
    /// ultrawide window (a movie, a picture that must not be extended).
    pub fn push_fitted(&mut self, sheet: usize, quads: Vec<Quad>) {
        self.fitted.push(self.draws.len());
        self.draws.push((sheet, quads));
    }

    fn quad_across(&mut self, sheet: usize, rgba: [f32; 4], width: f32) {
        let [w, h] = self.sheets[sheet].size;
        let (l, r) = (CENTRE_X - width / 2., CENTRE_X + width / 2.);
        self.fitted.push(self.draws.len());
        self.draws.push((
            sheet,
            vec![Quad {
                corners: [[l, 0.], [r, 0.], [l, HEIGHT], [r, HEIGHT]],
                uv: [0, 0, w as i32, h as i32],
                colors: [rgba; 4],
                blend: 0,
            }],
        ));
    }

    /// On a view wider than the 16:9 picture: the 2D layout is made for
    /// 16:9 and is drawn as it is, never stretched. A layout quad wholly
    /// outside the picture (art the layout parks off screen) is not drawn.
    /// A quad that spans the picture's width (a menu's backdrop, its
    /// full-width bands) is continued into each side by its own art
    /// mirrored at that edge, so the menu fills the window with no seam and
    /// nothing scaled. Narrower art at an edge (a title, a picture, an
    /// icon) is left alone: mirrored it would show flipped. Draws placed
    /// for the view are left as they are.
    fn fit_to_picture(&mut self) {
        let fitted = std::mem::take(&mut self.fitted);
        let menu_art = std::mem::take(&mut self.menu_art);
        if self.widen <= 1.001 {
            return;
        }
        let (pl, pr) = (CENTRE_X - WIDE_WIDTH / 2., CENTRE_X + WIDE_WIDTH / 2.);
        let half = self.view_width() / 2.;
        let (vl, vr) = (CENTRE_X - half, CENTRE_X + half);
        for (i, (_, quads)) in self.draws.iter_mut().enumerate() {
            if fitted.contains(&i) {
                continue;
            }
            let mut out = Vec::with_capacity(quads.len());
            for q in quads.drain(..) {
                let xs = q.corners.map(|c| c[0]);
                let lo = xs.iter().copied().fold(f32::INFINITY, f32::min);
                let hi = xs.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                if hi < pl - 0.5 || lo > pr + 0.5 {
                    continue;
                }
                let least = if menu_art.contains(&i) {
                    MENU_MIRROR_MIN_WIDTH
                } else {
                    MIRROR_MIN_WIDTH
                };
                let across = hi - lo >= WIDE_WIDTH * least;
                if across && lo <= pl + 0.5 && lo > vl {
                    out.extend(mirrored(&q, lo, hi, lo - vl));
                }
                if across && hi >= pr - 0.5 && hi < vr {
                    out.extend(mirrored(&q, hi, lo, vr - hi));
                }
                out.push(q);
            }
            *quads = out;
        }
    }

    /// Re-points a sheet slot at another upload (e.g. a device-glyph swap).
    pub fn rebind(&mut self, slot: usize, sheet: Sheet) {
        self.sheets[slot] = sheet;
        self.materials.retain(|(s, _), _| *s != slot);
    }

    /// A full-screen solid rectangle (screen fades); needs a white sheet.
    pub fn fill(&mut self, white: usize, rgba: [f32; 4]) {
        let half = self.view_width();
        let (l, r) = (CENTRE_X - half, CENTRE_X + half);
        self.fitted.push(self.draws.len());
        self.draws.push((
            white,
            vec![Quad {
                corners: [
                    [l, -HEIGHT],
                    [r, -HEIGHT],
                    [l, 2. * HEIGHT],
                    [r, 2. * HEIGHT],
                ],
                uv: [0, 0, 1, 1],
                colors: [rgba; 4],
                blend: 0,
            }],
        ));
    }
}

/// The narrowest layout quad `fit_to_picture` mirrors into the sides, as a
/// share of the picture's width.
const MIRROR_MIN_WIDTH: f32 = 0.9;
/// The camp's: its backdrop and bands come in pieces (no title text or
/// picture sits at its edges).
const MENU_MIRROR_MIN_WIDTH: f32 = 0.15;

/// The quad's art next to its side at x `side` (its other side at `far`),
/// mirrored out across that side for up to `reach` layout units: the same
/// texels at the same scale, flipped, so the art continues with no seam.
/// Only an upright quad (its two corners on that side sharing a texture
/// column) has one.
fn mirrored(q: &Quad, side: f32, far: f32, reach: f32) -> Option<Quad> {
    let on = |k: usize| (q.corners[k][0] - side).abs() < 0.01;
    // Corners 0 and 2 take u0, 1 and 3 take u1 (`quad_mesh`); the corner
    // across from k is k ^ 1.
    let (a, b) = if on(0) && on(2) {
        (0, 2)
    } else if on(1) && on(3) {
        (1, 3)
    } else {
        return None;
    };
    let width = (far - side).abs();
    if width < 0.01 {
        return None;
    }
    let span = reach.min(width);
    let t = span / width;
    let u_of = |k: usize| q.uv[if k.is_multiple_of(2) { 0 } else { 2 }];
    let (u_side, u_across) = (u_of(a), u_of(a ^ 1));
    let u_out = u_side + ((u_across - u_side) as f32 * t).round() as i32;
    let lerp = |k: usize| -> [f32; 4] {
        let (c0, c1) = (q.colors[k], q.colors[k ^ 1]);
        std::array::from_fn(|i| c0[i] + (c1[i] - c0[i]) * t)
    };
    let out = side + (side - far).signum() * span;
    let (ya, yb) = (q.corners[a][1], q.corners[b][1]);
    Some(Quad {
        corners: [[out, ya], [side, ya], [out, yb], [side, yb]],
        uv: [u_out, q.uv[1], u_side, q.uv[3]],
        colors: [lerp(a), q.colors[a], lerp(b), q.colors[b]],
        blend: q.blend,
    })
}

#[derive(Component)]
struct Slot;

/// The layer only the 2D layout camera renders, so other 2D cameras (the
/// test room's HUD) do not draw these meshes at their own scale.
pub const LAYER: usize = 7;

/// The 2D layer's camera.
#[derive(Component)]
pub struct Ui2dCamera;

fn spawn_camera(mut commands: Commands, settings: Res<CameraSettings>) {
    commands.spawn((Ui2dCamera, camera(*settings)));
}

/// Gives the 2D layer's camera another order and blend (a program sharing
/// the window with others: the world map lays it over its 3D view).
pub fn configure_camera(world: &mut World, order: isize, overlay: bool) {
    let settings = CameraSettings { order, overlay };
    world.insert_resource(settings);
    let cameras: Vec<Entity> = world
        .query_filtered::<Entity, With<Ui2dCamera>>()
        .iter(world)
        .collect();
    for e in cameras {
        world.entity_mut(e).insert(camera(settings));
    }
}

fn camera(settings: CameraSettings) -> impl Bundle {
    (
        Camera2d,
        if settings.overlay {
            // A gamma-space layer cleared transparent, laid over the
            // earlier cameras as premultiplied colour [approximation: the
            // exe blends 2D straight onto the gamma framebuffer].
            Camera {
                order: settings.order,
                clear_color: ClearColorConfig::Custom(Color::NONE),
                output_mode: CameraOutputMode::Write {
                    blend_state: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    clear_color: ClearColorConfig::None,
                },
                ..default()
            }
        } else {
            // The bars beside the 16:9 picture (`letterbox`) are cleared
            // black when the picture is written to the window, not to the
            // app's clear colour (the field sets it to its sky).
            Camera {
                order: settings.order,
                // The first frame can precede the scene texture upload.
                // Only the offscreen 3D camera should clear to the sky.
                clear_color: ClearColorConfig::Custom(Color::BLACK),
                output_mode: CameraOutputMode::Write {
                    blend_state: None,
                    clear_color: ClearColorConfig::Custom(Color::BLACK),
                },
                ..default()
            }
        },
        Msaa::Off,
        Tonemapping::None,
        DebandDither::Disabled,
        CompositingSpace::Srgb,
        RenderLayers::layer(LAYER),
        Projection::Orthographic(OrthographicProjection {
            // Layout units are not square: 682.67 x 416 fills the 16:9
            // window (title-01 §3.1).
            scaling_mode: ScalingMode::Fixed {
                width: WIDE_WIDTH,
                height: HEIGHT,
            },
            ..OrthographicProjection::default_2d()
        }),
    )
}

fn quad_mesh(quads: &[(&Quad, Option<Mask>)], sheet: &Sheet) -> Mesh {
    let mut positions = Vec::with_capacity(quads.len() * 4);
    let mut uvs = Vec::with_capacity(quads.len() * 4);
    let mut colors = Vec::with_capacity(quads.len() * 4);
    let mut indices = Vec::with_capacity(quads.len() * 6);
    let [w, h] = sheet.size.map(|v| v as f32);
    for (q, mask) in quads {
        let base = positions.len() as u32;
        let [u0, v0, u1, v1] = q.uv.map(|v| v as f32 * sheet.texel_scale);
        let corner = |k: usize| Vertex {
            at: q.corners[k],
            uv: [
                if k.is_multiple_of(2) { u0 } else { u1 },
                if k < 2 { v0 } else { v1 },
            ],
            color: q.colors[k],
        };
        let Some(mask) = mask else {
            for k in 0..4 {
                let v = corner(k);
                positions.push([v.at[0] - CENTRE_X, HEIGHT / 2. - v.at[1], 0.]);
                uvs.push([v.uv[0] / w, v.uv[1] / h]);
                colors.push(v.color);
            }
            indices.extend([0, 1, 2, 1, 3, 2].map(|i| base + i));
            continue;
        };
        // The quad's two triangles, each cut to the mask's visible pieces.
        for tri in [[0, 1, 2], [1, 3, 2]] {
            let tri = tri.map(corner);
            for piece in mask.visible() {
                for cut in crate::circle_mask::clip(tri, &piece) {
                    for v in cut {
                        indices.push(positions.len() as u32);
                        positions.push([v.at[0] - CENTRE_X, HEIGHT / 2. - v.at[1], 0.]);
                        uvs.push([v.uv[0] / w, v.uv[1] / h]);
                        colors.push(v.color);
                    }
                }
            }
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices))
}

/// What a slot's mesh was built from: the sheet (its image, size and texel
/// scale) and the quads.
#[derive(PartialEq)]
struct SlotSource {
    image: AssetId<Image>,
    size: [u32; 2],
    texel_scale: u32,
    quads: Vec<(Quad, Option<Mask>)>,
}

type SlotParts = (
    Entity,
    &'static Mesh2d,
    &'static mut MeshMaterial2d<LayoutMaterial>,
    &'static mut Transform,
    &'static mut Visibility,
);

/// Draws this frame's list: one mesh per run of quads sharing a sheet and a
/// blend, stacked in list order; then clears the list. A slot whose run is
/// the same as last frame's keeps its mesh (no rebuild, no upload).
fn present(
    mut commands: Commands,
    mut frame: ResMut<Ui2dFrame>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<LayoutMaterial>>,
    mut slots: Query<SlotParts, With<Slot>>,
    mut built: Local<HashMap<Entity, SlotSource>>,
) {
    let frame = &mut *frame;
    frame.fit_to_picture();
    type Run<'a> = (usize, u8, Vec<(&'a Quad, Option<Mask>)>);
    let mut runs: Vec<Run> = Vec::new();
    for (i, (sheet, quads)) in frame.draws.iter().enumerate() {
        let mask = frame.masks.iter().find(|(d, _)| *d == i).map(|(_, m)| *m);
        for q in quads {
            let blend = q.blend.clamp(0, 2) as u8;
            match runs.last_mut() {
                Some((s, b, list)) if *s == *sheet && *b == blend => list.push((q, mask)),
                _ => runs.push((*sheet, blend, vec![(q, mask)])),
            }
        }
    }
    let mut existing = slots.iter_mut();
    for (order, (sheet, blend, quads)) in runs.iter().enumerate() {
        let sheet_data = &frame.sheets[*sheet];
        let source = || SlotSource {
            image: sheet_data.image.id(),
            size: sheet_data.size,
            texel_scale: sheet_data.texel_scale.to_bits(),
            quads: quads.iter().map(|(q, m)| (**q, *m)).collect(),
        };
        let material = frame
            .materials
            .entry((*sheet, *blend))
            .or_insert_with(|| {
                materials.add(LayoutMaterial {
                    texture: frame.sheets[*sheet].image.clone(),
                    blend: *blend,
                    srgb_source: frame.sheets[*sheet].srgb_source,
                })
            })
            .clone();
        let z = order as f32 * 0.01;
        match existing.next() {
            Some((entity, handle, mut m, mut t, mut v)) => {
                let same = built.get(&entity).is_some_and(|b| {
                    b.image == sheet_data.image.id()
                        && b.size == sheet_data.size
                        && b.texel_scale == sheet_data.texel_scale.to_bits()
                        && b.quads.len() == quads.len()
                        && b.quads
                            .iter()
                            .zip(quads)
                            .all(|((a, am), (b, bm))| a == *b && am == bm)
                });
                if !same && let Some(mut slot) = meshes.get_mut(&handle.0) {
                    *slot = quad_mesh(quads, sheet_data);
                    built.insert(entity, source());
                }
                if m.0 != material {
                    m.0 = material;
                }
                if t.translation.z != z {
                    t.translation.z = z;
                }
                v.set_if_neq(Visibility::Visible);
            }
            None => {
                let mesh = quad_mesh(quads, sheet_data);
                let entity = commands.spawn((
                    Slot,
                    Mesh2d(meshes.add(mesh)),
                    MeshMaterial2d(material),
                    Transform::from_xyz(0., 0., z),
                    Visibility::Visible,
                    RenderLayers::layer(LAYER),
                ));
                built.insert(entity.id(), source());
            }
        }
    }
    for (_, _, _, _, mut v) in existing {
        v.set_if_neq(Visibility::Hidden);
    }
    frame.draws.clear();
    frame.masks.clear();
}
