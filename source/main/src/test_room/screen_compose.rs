//! Composing the frame: the 2D layer over the scene, the window resize and
//! the afterimage pass.

use super::camp_menu::CampRes;
use super::field_npcs::{DISSOLVE_FRAMES, Talk};
use super::room_area::AreaRes;
use super::room_state::{CameraRig, Game, Hud};
use super::{drive_room, game_over, settings_room, summon_picture};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::render::render_resource::Extent3d;
use data::sprite_sequence;
use player::follow_camera;
use visual::fade;
use visual::overlay::Ui2dFrame;

/// The 2D composition's sheets: the rendered scene, the dissolve snapshot
/// and the HUD canvas.
#[derive(Resource)]
pub struct Compose {
    pub scene: Handle<Image>,
    pub scene_sheet: usize,
    pub snapshot_sheet: Option<usize>,
    pub hud_sheet: Option<usize>,
    /// The area-change iris layout and a white sheet for the fade, drawn
    /// over the HUD by the 2D layer.
    pub iris_sheet: Option<usize>,
    pub white_sheet: Option<usize>,
    /// Frames since the scene image last changed size (unattended
    /// captures wait for a settled target).
    pub stable_frames: u64,
}

/// An attack window this frame: key, ATKP and its volumes (centre, radius,
/// height; a sphere when the two are equal).
pub type ActiveVolume = (u64, u16, Vec<(Vec3, f32, f32)>);

/// The afterimage's feedback cameras and whether they ran last frame.
#[derive(Resource)]
pub struct Afterimage {
    pub blur: crate::cutscene::blur::Blur,
    pub on: bool,
    /// The previous picture's zoom in use and the last overlay event frame
    /// fed.
    pub zoom: [f32; 2],
    pub step: Option<i32>,
}

/// FUN_14015f030 (priority 75000, after the 3D passes, before the 2D
/// sprites): while a Drive change holds the afterimage, the previous
/// picture is drawn over the scene at alpha/128 (0x70 → 0.875 [O]). The
/// first frame on has no history yet and shows the plain scene [I]; the
/// history lacks the HUD the exe's prevFrameTex holds [I].
pub fn afterimage(
    mut after: ResMut<Afterimage>,
    clock: Res<visual::smoothing::TickClock>,
    game: Res<Game>,
    game_over: Option<Res<game_over::GameOverRes>>,
    rig: Option<Res<CameraRig>>,
    mut cameras: Query<&mut Camera>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    // The death event's SeqBlur (alpha 56/128) and a mission overlay's feed
    // the same pass. SeqBlur (FUN_14015f250) zooms the previous picture
    // (514/512, 418/416), the Drive change (516/512, 420/416); an overlay's
    // takes a new one once per event frame.
    let drive = game
        .drive
        .as_ref()
        .and_then(drive_room::DriveRt::afterimage);
    let overlay = game.screen_state.overlay_blur.filter(|_| drive.is_none());
    let seq_blur = overlay.map(|o| o.0).or(game_over.and_then(|g| g.blur()));
    let alpha = drive.or(seq_blur);
    let zoom = if drive.is_some() {
        crate::cutscene::blur::DRIVE_ZOOM
    } else if seq_blur.is_some() {
        crate::cutscene::blur::ZOOM
    } else {
        [1., 1.]
    };
    if zoom != after.zoom {
        after.zoom = zoom;
        after.blur.set_zoom(zoom, &mut meshes);
    }
    let step = overlay.map(|o| o.1);
    // The pictures step once per tick (an overlay's once per event frame),
    // not once per drawn frame, so the trail fades at the same speed at
    // any frame rate.
    let mut advance = match step {
        None => clock.ticks_this_frame() > 0,
        Some(_) => step != after.step,
    };
    after.step = step;
    let mut weight = alpha.map(|a| if after.on { a } else { 0. });
    // Camera mode 5's Select (FUN_140163040, the event's 0x1B cross-fade):
    // the picture of the moment before the switch is held and drawn over the
    // new view, its alpha falling over 24 frames. The hub keeps the history
    // following the picture so there is one to hold.
    if alpha.is_none()
        && let Some(rig) = &rig
        && matches!(rig.camera.special, follow_camera::Special::Hub { .. })
    {
        let fade = rig.camera.hub_fade();
        weight = Some(fade);
        advance &= fade == 0.;
    }
    // While on, the composer shows the feedback picture (`compose_2d`).
    after.on = weight.is_some();
    after.blur.feed(weight, advance, &mut cameras, &mut meshes);
}

/// The HUD canvas follows the picture's size: one canvas pixel per screen
/// pixel, so the HD sheets are sampled at the screen's density (the
/// installed game's HUD is sharp at the window's resolution, owner
/// report). A canvas at the sheets' own texel scale came out soft once
/// stretched over a larger window. The software-canvas comparison keeps
/// its fixed scale.
pub fn resize_hud(
    compose: Option<Res<Compose>>,
    hud: Option<ResMut<Hud>>,
    windows: Query<&Window>,
    mut images: ResMut<Assets<Image>>,
    mut frame: ResMut<Ui2dFrame>,
    mut canvas: ResMut<visual::hud_canvas::HudCanvas>,
) {
    let (Some(c), Some(mut hud), Ok(w)) = (compose, hud, windows.single()) else {
        return;
    };
    let Some(sheet) = c.hud_sheet else { return };
    if hud.compare.is_some() {
        return;
    }
    // The 16:9 picture's pixels, not the window's (a window of another
    // shape has bars beside the picture).
    let Some(picture) = visual::overlay::picture_size(w) else {
        return;
    };
    let scale = hud_scale(picture);
    // On a window wider than 16:9 the canvas reaches the view's sides (the
    // debug menu's window can go there); the HUD stays in the middle.
    let widen = frame.widen.max(1.);
    if scale == hud.scale && canvas.widen == widen {
        return;
    }
    let size = visual::hud_canvas::wide_canvas_size(scale, widen);
    canvas.widen = widen;
    super::debug_menu::set_widen(widen);
    if let Some(mut image) = images.get_mut(&hud.image) {
        image.resize(Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        });
    }
    frame.sheets[sheet].size = size;
    hud.scale = scale;
    hud.updated = true;
    info!("HUD canvas resized to {}x{}", size[0], size[1]);
}

/// Canvas pixels per layout unit across and down for a window: the canvas
/// is the window's size, stretched over it one to one.
pub fn hud_scale(window: [u32; 2]) -> [f32; 2] {
    let canvas = [visual::gauge::CANVAS_WIDTH, visual::gauge::CANVAS_HEIGHT];
    // 8192 is the largest texture side wgpu promises.
    [0, 1].map(|i| window[i].clamp(1, 8192) as f32 / canvas[i])
}

/// The scene image (and the afterimage's pictures) follow the view in the
/// window (`visual::overlay::view_rect`: wider than 16:9 on an ultrawide
/// window); the talk dissolve's snapshot follows it too, at the view's own
/// size.
pub fn resize_scene(
    compose: Option<ResMut<Compose>>,
    after: Option<Res<Afterimage>>,
    windows: Query<&Window>,
    mut images: ResMut<Assets<Image>>,
    mut frame: ResMut<Ui2dFrame>,
    settings: Res<settings_room::SettingsRes>,
) {
    let (Some(mut c), Ok(w)) = (compose, windows.single()) else {
        return;
    };
    c.stable_frames += 1;
    // A minimized window reports no size; keep the target for the restore.
    let Some(view) = visual::overlay::view_size(w) else {
        return;
    };
    // The Resolution setting scales the scene against the view.
    let size = visual::overlay::scaled_target(view, settings.current.scale());
    if let Some(s) = c.snapshot_sheet
        && frame.sheets[s].size != view
    {
        resize_image(&frame.sheets[s].image, view, &mut images);
        frame.sheets[s].size = view;
    }
    if frame.sheets[c.scene_sheet].size == size {
        return;
    }
    c.stable_frames = 0;
    resize_image(&c.scene, size, &mut images);
    frame.sheets[c.scene_sheet].size = size;
    if let Some(after) = after {
        after.blur.resize(size, &mut images, &mut frame);
    }
    info!("scene target resized to {}x{}", size[0], size[1]);
}

fn resize_image(image: &Handle<Image>, [width, height]: [u32; 2], images: &mut Assets<Image>) {
    if let Some(mut image) = images.get_mut(image) {
        image.resize(Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        });
    }
}

/// `compose_2d`'s system parameters.
#[derive(SystemParam)]
pub struct Compose2dParams<'w, 's> {
    compose: Option<Res<'w, Compose>>,
    talk: Option<Res<'w, Talk>>,
    camp: Option<Res<'w, CampRes>>,
    area: Option<Res<'w, AreaRes>>,
    hud: Option<Res<'w, Hud>>,
    frame: ResMut<'w, Ui2dFrame>,
    settings: Res<'w, settings_room::SettingsRes>,
    game: Res<'w, Game>,
    after: Option<Res<'w, Afterimage>>,
    game_over: Option<Res<'w, game_over::GameOverRes>>,
    pictures: Option<Res<'w, summon_picture::Pictures>>,
    debug: Option<Res<'w, super::debug_menu::DebugMenu>>,
    _local: Local<'s, ()>,
}

/// The scene, then the dissolve snapshot fading out over it, then the HUD
/// (hidden while the camp is open [inferred]); the camp draws after.
pub fn compose_2d(params: Compose2dParams) {
    let Compose2dParams {
        compose,
        talk,
        camp,
        area,
        hud,
        mut frame,
        settings,
        game,
        after,
        game_over,
        pictures,
        debug,
        ..
    } = params;
    let Some(c) = compose else { return };
    // Brightness tints the scene; the HUD setting hides the field HUD. (The
    // colour filters tint the map and the actors, not the effects:
    // `boss::map_tint`.)
    let b = settings.current.brightness_factor();
    let scene = after
        .as_ref()
        .filter(|a| a.on)
        .map_or(c.scene_sheet, |a| a.blur.sheet());
    frame.full_view(scene, [b, b, b, 1.]);
    if let (Some(s), Some(t)) = (c.snapshot_sheet, &talk)
        && t.dissolve > 0
    {
        frame.full_view(s, [1., 1., 1., t.dissolve as f32 / DISSOLVE_FRAMES as f32]);
    }
    // A scene of an object's 2LD (`obj_show_picture`), under the HUD.
    if let Some(p) = pictures.as_ref() {
        summon_picture::compose(p, &mut frame);
    }
    let camp_open = camp.is_some_and(|c| c.menu_up()) || game_over.is_some_and(|g| g.hides_hud());
    // A script's `event_layer_off` hides the field HUD's layers.
    if let Some(h) = c.hud_sheet
        && !camp_open
        && settings.current.show_hud
        && !game.reaction.layers_off
    {
        // A widened canvas covers the whole view (`resize_hud`).
        if hud.as_ref().is_some_and(|h| h.compare.is_none()) {
            frame.full_view(h, [1.; 4]);
        } else {
            frame.full_screen(h, [1.; 4]);
        }
        // The debug menu's Enemies window: its model picture over its pane.
        if let Some(d) = debug.as_ref() {
            d.preview.compose(&mut frame);
        }
    }
    // The area-change iris (task priority 120000) and the fade (330000)
    // draw over the HUD.
    if let Some(t) = area.as_ref().and_then(|a| a.transition.as_ref()) {
        if let (Some(slot), Some(sheet), Some(player)) = (
            c.iris_sheet,
            hud.as_ref().and_then(|h| h.iris.as_ref()),
            t.iris.as_ref(),
        ) {
            let quads =
                sheet
                    .sequence
                    .quads(player, [0., 0.], &sprite_sequence::Modifiers::default());
            frame.draws.push((slot, quads));
        }
        if t.fade.state != fade::State::Idle
            && let Some(white) = c.white_sheet
        {
            frame.fill(white, [0., 0., 0., t.fade.alpha as f32 / 128.]);
        }
    }
    // The global fade a script drives (white flashes), at priority 330000.
    if game.screen_state.screen_fade.state != fade::State::Idle
        && let Some(white) = c.white_sheet
    {
        let ([r, g, b, a], _) = game.screen_state.screen_fade.colour();
        frame.fill(white, [r.min(1.), g.min(1.), b.min(1.), a]);
    }
    // A mission clear's overlay fades, or King Mickey's event's.
    let overlay_fade = game.mission.as_ref().and_then(|m| m.fade()).or_else(|| {
        game.mickey_state
            .mickey_event
            .as_ref()
            .filter(|(o, _)| o.is_running())
            .and_then(|(o, _)| o.fade())
    });
    if let (Some(colour), Some(white)) = (overlay_fade, c.white_sheet) {
        frame.fill(white, colour);
    }
}
