//! The 3D models shown in camp menus (party members and their slots) and
//! their camera.

use super::camp_menu::CampRes;
use super::room_spawn::{SoraRig, spawn_model, spawn_skinned_unshadowed};
use super::room_state::Game;
use super::{game_over, menu_friend, settings_room};
use bevy::camera::visibility::RenderLayers;
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureFormat};
use bevy::render::view::NoIndirectDrawing;
use data::model_inspection;
use visual::area_fog::FogMaterial;
use visual::overlay::Ui2dFrame;

/// The camp menu's member model (Tz::MenuObj) and its off-screen target.
pub const MENU_LAYER: usize = 3;

/// A menu target's size when made; while a menu shows it, it is the
/// picture's own size at the Resolution setting (`MenuTargets`).
pub const MENU_TARGET: [u32; 2] = [1280, 720];

#[derive(Component)]
pub struct MenuModelRoot;

#[derive(Component)]
pub struct MenuModelPart {
    /// The camp member (0 = Sora).
    pub member: usize,
    pub ordinal: usize,
}

/// The camp member a menu camera renders.
#[derive(Component)]
pub struct MenuCamera(pub usize);

#[derive(Resource)]
pub struct MenuModel {
    pub sheet: usize,
    pub clip: usize,
    /// Sora's body in the camp: the address of the field kit's model it was
    /// built from (`drive_room`'s models), whether it is skinned on the GPU,
    /// its parts' vertex lists and the vertices they reach.
    pub body: usize,
    pub skinned: bool,
    pub indices: Vec<Vec<u32>>,
    pub vertices: usize,
    /// Members 1.. (`None`: not rendered).
    pub friends: Vec<Option<MenuFriendView>>,
    /// Sora's walk time when last presented, and the camp updates since
    /// the members were added (their walks have their own lengths).
    pub last_time: Option<f32>,
    pub steps: u32,
}

pub struct MenuFriendView {
    /// Whose model it shows (the object's model name).
    pub body: String,
    pub sheet: usize,
    pub indices: Vec<Vec<u32>>,
    pub frames: MenuFrames,
    pub length: f32,
}

/// A menu model's poses by tick: its vertices, or its bones' matrices when
/// it is skinned on the GPU (visual::skin).
pub enum MenuFrames {
    Vertices(Vec<Vec<Vec3>>),
    Bones(Vec<Vec<Mat4>>),
}

impl MenuFrames {
    pub fn len(&self) -> usize {
        match self {
            MenuFrames::Vertices(f) => f.len(),
            MenuFrames::Bones(f) => f.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Tick `k`'s pose.
    pub fn at(&self, k: usize) -> MenuPose<'_> {
        match self {
            MenuFrames::Vertices(f) => MenuPose::Vertices(&f[k]),
            MenuFrames::Bones(f) => MenuPose::Bones(&f[k]),
        }
    }
}

/// One menu pose: vertices, or bone matrices for a model skinned on the GPU.
#[derive(Clone, Copy)]
pub enum MenuPose<'a> {
    Vertices(&'a [Vec3]),
    Bones(&'a [Mat4]),
}

/// A member's model under its own root and layer: skinned on the GPU from
/// the root's `SkinPose` when the pose is given as bone matrices.
pub fn spawn_menu_parts(
    commands: &mut Commands,
    member: usize,
    model: &model_inspection::InspectionModel,
    pose: MenuPose,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
) {
    let layer = RenderLayers::layer(MENU_LAYER + member);
    let menu_root = commands
        .spawn((
            MenuModelRoot,
            MenuSlot(member),
            Transform::from_xyz(0., 0., 100.),
            Visibility::Hidden,
            layer.clone(),
        ))
        .id();
    let rigid = match pose {
        MenuPose::Bones(_) => model.skinning.rigid(),
        MenuPose::Vertices(_) => None,
    };
    let spawned = match (pose, rigid) {
        (MenuPose::Bones(bones), Some(rigid)) => {
            commands
                .entity(menu_root)
                .insert(visual::skin::SkinPose::new(bones.to_vec()));
            spawn_skinned_unshadowed(
                commands, model, &rigid, menu_root, meshes, materials, images,
            )
        }
        (MenuPose::Vertices(pose), _) => {
            spawn_model(commands, model, pose, menu_root, meshes, materials, images)
        }
        // (Bones are only made for rigid models.)
        (MenuPose::Bones(_), None) => Vec::new(),
    };
    for (ordinal, entity) in spawned {
        if let Some(entity) = entity {
            commands
                .entity(entity)
                .insert((MenuModelPart { member, ordinal }, layer.clone()));
        }
    }
}

/// Each slot renders alone into its own target (camp-03 §5.1: RT1 is cleared
/// and drawn per member): Sora on MENU_LAYER, the members on the layers after
/// it.
#[allow(clippy::too_many_arguments)]
pub fn spawn_menu_slot(
    commands: &mut Commands,
    member: usize,
    model: &model_inspection::InspectionModel,
    pose: MenuPose,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
    frame: &mut Ui2dFrame,
) -> usize {
    spawn_menu_parts(commands, member, model, pose, meshes, materials, images);
    let layer = RenderLayers::layer(MENU_LAYER + member);
    let menu_target = images.add(visual::room::render_target(
        MENU_TARGET[0],
        MENU_TARGET[1],
        TextureFormat::Rgba8UnormSrgb,
    ));
    commands.spawn((
        Camera3d::default(),
        // (Unlit, like the main camera: no lights to cluster.)
        bevy::light::cluster::ClusterConfig::None,
        Camera {
            order: -3,
            is_active: false,
            clear_color: ClearColorConfig::Custom(Color::NONE),
            ..default()
        },
        bevy::camera::RenderTarget::Image(menu_target.clone().into()),
        // A 640x480-style camera with horizontal FOV 40° (focal 879.19):
        // vertical 2·atan(240 / 879.19); squeezed to the layout, the
        // target's 16:9 square pixels match it (camp-03 §1).
        Projection::Perspective(PerspectiveProjection {
            fov: 2. * (240f32 / 879.1928).atan(),
            near: 1.,
            far: 100_000.,
            ..default()
        }),
        Transform::from_xyz(0., 50., 800.).looking_at(Vec3::new(0., 0., -55.), Vec3::Y),
        Msaa::Off,
        Tonemapping::None,
        DebandDither::Disabled,
        NoIndirectDrawing,
        layer,
        MenuCamera(member),
    ));
    frame.add_image(menu_target, MENU_TARGET, true)
}

/// The ticks before an event's notice: the first area's row goes in and the
/// field starts following it.
pub(super) const NOTICE_AFTER: u64 = 2;

/// Which member a menu root belongs to.
#[derive(Component)]
pub struct MenuSlot(pub usize);

/// While the camp shows its members, render Sora's walk at the menu time
/// (root motion kept, camp-03 §3).
#[allow(clippy::too_many_arguments)]
pub fn menu_model_present(
    camp: Option<Res<CampRes>>,
    model: Option<ResMut<MenuModel>>,
    game_over: Option<Res<game_over::GameOverRes>>,
    sora_rig: Option<Res<SoraRig>>,
    game: Res<Game>,
    mut cameras: Query<(&mut Camera, &MenuCamera)>,
    mut roots: Query<&mut Visibility, With<MenuModelRoot>>,
    mut skins: Query<(&MenuSlot, &mut visual::skin::SkinPose), With<MenuModelRoot>>,
    parts: Query<(&MenuModelPart, &Mesh3d), Without<visual::skin::SkinnedPart>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut targets: MenuTargets,
) {
    // A model skinned on the GPU takes its pose as bone matrices (its parts
    // are left out of `parts`).
    let mut set_bones = |member: usize, bones: &[Mat4]| {
        for (slot, mut skin) in &mut skins {
            if slot.0 == member && skin.matrices.len() == bones.len() && skin.matrices != bones {
                skin.matrices.copy_from_slice(bones);
            }
        }
    };
    let Some(mut model) = model else { return };
    // The game-over list shows Sora on the GAMEOVER set's motion.
    let over = game_over.as_ref().and_then(|g| g.model_time());
    let camp_time = camp
        .as_ref()
        .and_then(|c| c.open.as_ref().and_then(|m| m.model_time));
    let time = camp_time.or(over);
    // Each target is the picture's size while a menu can show it.
    let open = camp.as_ref().is_some_and(|c| c.open.is_some());
    targets.resize(&model, open, game_over.is_some());
    // The game-over list shows Sora alone.
    for (mut camera, slot) in &mut cameras {
        let active = if slot.0 == 0 {
            time.is_some()
        } else {
            camp_time.is_some()
        };
        // (Written only when it changes: a written camera is recomputed.)
        if camera.is_active != active {
            camera.is_active = active;
        }
    }
    // The members walk while the camp shows them (FUN_1403001b0 per slot).
    match camp_time {
        Some(t) => {
            let last = model.last_time;
            model.steps += menu_friend::steps_between(last, t);
            model.last_time = Some(t);
        }
        None => {
            model.last_time = None;
            model.steps = 0;
        }
    }
    for mut v in &mut roots {
        let want = if time.is_some() {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        if *v != want {
            *v = want;
        }
    }
    let Some(t) = time else { return };
    if let (Some(t), Some(g), Some(rig)) = (over, game_over.as_ref(), sora_rig.as_ref()) {
        if model.skinned {
            if let Some(bones) = game_over::bones(g, rig, t) {
                set_bones(0, &bones);
            }
        } else if let Some(positions) = game_over::pose(g, rig, t)
            && positions.len() >= model.vertices
        {
            for (part, handle) in parts.iter().filter(|(p, _)| p.member == 0) {
                let positions = model.indices[part.ordinal]
                    .iter()
                    .map(|&i| positions[i as usize]);
                visual::room::set_positions(&mut meshes, &handle.0, positions);
            }
        }
        return;
    }
    for (part, handle) in parts.iter().filter(|(p, _)| p.member > 0) {
        let Some(Some(f)) = model.friends.get(part.member - 1) else {
            continue;
        };
        let k = menu_friend::time(model.steps, f.length).min(f.frames.len() - 1);
        let MenuPose::Vertices(pose) = f.frames.at(k) else {
            continue;
        };
        let positions = f.indices[part.ordinal]
            .iter()
            .map(|&i| pose[i as usize].to_array());
        visual::room::set_positions(&mut meshes, &handle.0, positions);
    }
    for (i, f) in model.friends.iter().enumerate() {
        if let Some(f) = f
            && let MenuFrames::Bones(frames) = &f.frames
            && !frames.is_empty()
        {
            let k = menu_friend::time(model.steps, f.length).min(frames.len() - 1);
            set_bones(i + 1, &frames[k]);
        }
    }
    // Sora's camp body is the field kit's (`menu_friend::sync`), on that
    // kit's walk; until a changed body is rebuilt the clips may be another's.
    if game.drive.as_ref().is_some_and(|d| d.respawn.is_some()) {
        return;
    }
    let Some(c) = game.clip_poses.get(model.clip) else {
        return;
    };
    let f = (t as usize).min(c.len() - 1);
    let root = c.root[f.min(c.root.len() - 1)];
    if model.skinned {
        let lift = Mat4::from_translation(root);
        let bones: Vec<Mat4> = c.frame_bones(f).into_iter().map(|b| lift * b).collect();
        set_bones(0, &bones);
        return;
    }
    let pose = c.frame(f);
    if pose.len() < model.vertices {
        return;
    }
    for (part, handle) in parts.iter().filter(|(p, _)| p.member == 0) {
        let positions = model.indices[part.ordinal]
            .iter()
            .map(|&i| (pose[i as usize] + root).to_array());
        visual::room::set_positions(&mut meshes, &handle.0, positions);
    }
}

/// The menu targets' sizes (camp-03 §1.4: the model is drawn into render
/// target 1 at the full render resolution and pasted 1:1): the 16:9
/// picture's pixels at the Resolution setting, as the scene, while a menu can
/// paste it; 1x1 otherwise (the camera is off and nothing samples it).
#[derive(bevy::ecs::system::SystemParam)]
pub struct MenuTargets<'w, 's> {
    windows: Query<'w, 's, &'static Window, With<bevy::window::PrimaryWindow>>,
    settings: Res<'w, settings_room::SettingsRes>,
    images: ResMut<'w, Assets<Image>>,
    frame: ResMut<'w, Ui2dFrame>,
}

impl MenuTargets<'_, '_> {
    /// Sizes every member's target: all while the camp is open, Sora's
    /// alone for the game-over list.
    fn resize(&mut self, model: &MenuModel, camp_open: bool, game_over: bool) {
        let full = self
            .windows
            .single()
            .ok()
            .and_then(visual::overlay::picture_size)
            .map(|p| visual::overlay::scaled_target(p, self.settings.current.scale()));
        let sheets = std::iter::once(Some(model.sheet))
            .chain(model.friends.iter().map(|f| f.as_ref().map(|f| f.sheet)))
            .enumerate();
        for (member, sheet) in sheets {
            let Some(sheet) = sheet else { continue };
            let shown = camp_open || (member == 0 && game_over);
            // (A minimised window has no picture: the size stays.)
            let want = match (shown, full) {
                (true, Some(size)) => size,
                (true, None) => continue,
                (false, _) => [1, 1],
            };
            let s = &mut self.frame.sheets[sheet];
            if s.size == want {
                continue;
            }
            s.size = want;
            if let Some(mut image) = self.images.get_mut(&s.image) {
                image.resize(Extent3d {
                    width: want[0],
                    height: want[1],
                    depth_or_array_layers: 1,
                });
            }
        }
    }
}
