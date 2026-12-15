//! The field camera: first-person and zoom rules, the ledge-hang camera,
//! camera input and control, and the first-person fade.

use super::extension::hooks;
use super::field_npcs::{TALK_FOV, Talk};
use super::room_area::{from_world, to_world};
use super::room_state::{CameraOnly, CameraRig, Game, SoraOrWeapon, WeaponPart};
use super::{carpet_room, drive_room, settings_room, summon};
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use player::follow_camera::CameraInput;
use player::{Action, Clips, Player, follow_camera};
use visual::area_fog::FogMaterial;
use visual::input;

/// FUN_1403ba300: first person is possible in a physics mode with flag bit 7
/// (ground, air; not Quick Run's mode 0x10 or the glides' 0x11 / 0x12), with
/// `obj+0x194` bit 1 (range trigger 46) clear and `obj+0x18c` bit 14 clear.
/// Bit 14 is the riding state (`obj+0x2b0`, the ridden object, replaces the
/// actor in `FUN_14040d810` / `FUN_14040e4e0` when it is set); no rideable
/// object exists in the room, so it is always clear here.
pub fn first_person_allowed(player: &Player, clips: &Clips) -> bool {
    use player::growth::motion::{GLIDE, GLIDE_STAND, QUICK_RUN, QUICK_RUN_END};
    !player.dead()
        && !player.first_person_blocked(clips)
        && !matches!(player.action, Action::Growth(m)
            if (QUICK_RUN..=QUICK_RUN_END).contains(&m) || (GLIDE..=GLIDE_STAND).contains(&m))
}

/// Sora's current action where it matters to the camera's zoom lock
/// (FUN_1403babf0 reads obj+0xc): the carpet ride's, or merman Sora's
/// ACTION_LM (0x1d), ACTION_LM_SWIM (0x27) in its dash. `None` for the
/// room's other actions, none of which has the flag.
pub(super) fn zoom_action(game: &Game) -> Option<u8> {
    use player::player_class::action;
    if let Some(a) = carpet_room::action() {
        return Some(a);
    }
    let p = &game.sora.player;
    p.merman_tuning.is_some().then_some(if p.swim.dash {
        action::MERMAN_SWIM
    } else {
        action::MERMAN
    })
}

/// `KH2RW_TOUR_ZOOM=<from>-<to>` [tour aid]: the ticks the right stick
/// zooms out.
pub(super) fn tour_zoom(tick: u64) -> bool {
    static RANGE: std::sync::OnceLock<Option<(u64, u64)>> = std::sync::OnceLock::new();
    RANGE
        .get_or_init(|| {
            let v = visual::env::var("KH2RW_TOUR_ZOOM").map(str::to_owned)?;
            let (a, b) = v.split_once('-')?;
            Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
        })
        .is_some_and(|(a, b)| (a..=b).contains(&tick))
}

/// `KH2RW_TOUR_HANG` [tour aid]: where and when the ledge-hang tour drops
/// Sora, and when it pushes the stick up.
#[derive(Clone, Copy)]
pub(super) struct TourHang {
    pub(super) at: [f32; 3],
    pub(super) yaw: f32,
    pub(super) drop: u64,
    pub(super) climb: u64,
}

pub(super) fn tour_hang() -> Option<TourHang> {
    static HANG: std::sync::OnceLock<Option<TourHang>> = std::sync::OnceLock::new();
    *HANG.get_or_init(|| {
        let v = visual::env::var("KH2RW_TOUR_HANG").map(str::to_owned)?;
        let n: Vec<f32> = v
            .split(',')
            .map(|s| s.trim().parse().ok())
            .collect::<Option<_>>()?;
        let [x, y, z, yaw, drop, climb] = n[..] else {
            return None;
        };
        Some(TourHang {
            at: [x, y, z],
            yaw,
            drop: drop as u64,
            climb: climb as u64,
        })
    })
}

/// `KH2RW_TOUR_VIEWS` [tour aid]: places to drop Sora, `[x, y, z, yaw]`.
fn tour_views() -> &'static [[f32; 4]] {
    static VIEWS: std::sync::OnceLock<Vec<[f32; 4]>> = std::sync::OnceLock::new();
    VIEWS.get_or_init(|| {
        std::env::var("KH2RW_TOUR_VIEWS")
            .unwrap_or_default()
            .split(';')
            .filter_map(|v| {
                let n: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
                n.try_into().ok()
            })
            .collect()
    })
}

/// `KH2RW_TOUR_RIDE=<tick>,<actor>[,<stick from>]` [tour aid]: when the
/// ride tour drops Sora onto an actor's meshes, which actor, and from when
/// the stick pushes forward.
pub(super) fn tour_ride() -> Option<(u64, u64, Option<u64>)> {
    static RIDE: std::sync::OnceLock<Option<(u64, u64, Option<u64>)>> = std::sync::OnceLock::new();
    *RIDE.get_or_init(|| {
        let v = visual::env::var("KH2RW_TOUR_RIDE").map(str::to_owned)?;
        let n: Vec<u64> = v
            .split(',')
            .map(|s| s.trim().parse().ok())
            .collect::<Option<_>>()?;
        match n[..] {
            [tick, actor] => Some((tick, actor, None)),
            [tick, actor, from] => Some((tick, actor, Some(from))),
            _ => None,
        }
    })
}

/// [Tour aid] A ride tour (`KH2RW_TOUR_RIDE`) has dropped Sora: from then on
/// the enemy-combat tour neither attacks, casts, guards nor places him.
pub(super) fn ride_tour_holds(tick: u64) -> bool {
    tour_ride().is_some_and(|(at, _, _)| tick >= at)
}

/// FUN_1403b58c0 for Sora: the centre of the first live HEAD entry (kind
/// 0x11) of his collision list, else that of his TARGET entry
/// (FUN_1403bdde0), scene side, placed by FUN_1403c9c00
/// ([`drive_fx::sora_entry_point`]). Only asked for while Sora hangs.
pub(super) fn hang_point(game: &Game) -> Option<Vec3> {
    if !game.sora.player.hang_camera() {
        return None;
    }
    let centre = |e: &data::object_collision::Entry| super::drive_fx::sora_entry_point(game, e);
    game.target_state
        .player_head_shape
        .as_ref()
        .and_then(centre)
        .or_else(|| {
            game.target_state
                .player_target_shape
                .as_ref()
                .and_then(centre)
        })
        .filter(|p| p.is_finite())
}

/// Camera mode 6 follows Sora's ledge hang (FUN_14040efa0 enters it,
/// FUN_14040ee70 / FUN_14040ef20 end it), with a `ledge_hang` log event at
/// each change.
pub(super) fn follow_hang(game: &mut Game, camera: &mut follow_camera::FollowCamera) {
    // [Tour aid] after the hang tour's drop the camera swings behind Sora,
    // so a run can frame one spot the same way each time.
    // `KH2RW_TOUR_VIEWS=x,y,z,yaw;...` drops him at each place in turn,
    // every 120 ticks from tick 100 (capture 100 ticks after each drop).
    let views = tour_views();
    // With them, `KH2RW_TOUR_BODY=<model>` (P_EX110: Roxas) puts Sora in that
    // body at tick 5.
    if game.tick == 5
        && !views.is_empty()
        && let Ok(model) = std::env::var("KH2RW_TOUR_BODY")
        && let Some(id) = game.drive.as_ref().and_then(|d| {
            d.src
                .outfits
                .iter()
                .find(|o| o.model == model)
                .map(|o| o.object_id)
        })
    {
        drive_room::set_outfit(game, Some(id));
    }
    let at = game.tick.checked_sub(100).filter(|t| t % 120 == 0);
    if let Some(v) = at.and_then(|t| views.get((t / 120) as usize)) {
        game.sora.player.tour_drop(v[..3].try_into().unwrap(), v[3]);
    }
    let dropped = tour_hang().map(|t| t.drop).or_else(|| {
        (!views.is_empty() && game.tick >= 100).then(|| game.tick - (game.tick - 100) % 120)
    });
    if let Some(drop) = dropped
        && (drop + 1..drop + 30).contains(&game.tick)
    {
        let yaw = game.sora.player.yaw;
        let behind = follow_camera::behind(to_world([yaw.sin(), 0., yaw.cos()]));
        camera.yaw = behind;
        camera.yaw_target = behind;
    }
    let hanging = game.sora.player.hang_camera();
    let was = matches!(camera.special, follow_camera::Special::Hang { .. });
    if hanging == was {
        if was && game.tick.is_multiple_of(30) {
            let anchor = match camera.special {
                follow_camera::Special::Hang { anchor, .. } => Some(anchor),
                _ => None,
            };
            let record = serde_json::json!({"event":"camera_mode","tick":game.tick,
                "mode":camera.mode_number(),"eye":camera.eye,"look_at":camera.look_at,
                "radius":camera.radius,"yaw":camera.yaw,"anchor":anchor});
            game.event(record);
        }
        return;
    }
    if hanging {
        camera.enter_hang();
    } else {
        camera.leave_hang();
    }
    let point = hang_point(game).map(|v| v.to_array());
    let p = &game.sora.player;
    let record = serde_json::json!({"event":"ledge_hang","tick":game.tick,
        "hanging":hanging,"climbing":p.hang.is_some_and(|h| h.climbing),
        "polygon":p.hang.map(|h| h.polygon),"action":format!("{:?}", p.action),
        "position":p.position,"yaw":p.yaw,"camera_mode":camera.mode_number(),"point":point,"head_bone":game.target_state.player_head_shape.map(|e| e.bone)});
    game.event(record);
}

/// A `camera_zoom_lock` log event when the lock or the action changes, and
/// one every 30 ticks of a zoom tour, with the camera radius as the last
/// tick left it.
pub(super) fn log_zoom_lock(game: &mut Game, action: Option<u8>, locked: bool, radius: f32) {
    use std::sync::atomic::{AtomicU32, Ordering};
    static LAST: AtomicU32 = AtomicU32::new(u32::MAX);
    let key = u32::from(action.unwrap_or(0xff)) | u32::from(locked) << 8;
    let tick = game.tick;
    let changed = LAST.swap(key, Ordering::Relaxed) != key;
    if changed || tour_zoom(tick) && tick.is_multiple_of(30) {
        game.event(serde_json::json!({"event":"camera_zoom_lock","tick":tick,
            "action":action,"locked":locked,"radius":radius}));
    }
}

pub fn camera_input(player: &Player, previous: [f32; 3], speed: f32) -> CameraInput {
    let [s, c] = [player.yaw.sin(), player.yaw.cos()];
    CameraInput {
        player_position: to_world(player.position),
        player_forward: to_world([s, 0., c]),
        moved: player.position[0] != previous[0] || player.position[2] != previous[2],
        speed,
        ..Default::default()
    }
}

/// First person hides Sora (the ramp at `actor+0xa10`): his body and the
/// Keyblade he carries fade with it [I: the weapon follows the owner's flag,
/// FUN_1403d9fe0, not a measured capture]. The Keyblade's own fade multiplies
/// it (`+0xa9c`).
pub fn first_person_fade(
    game: Res<Game>,
    rig: Res<CameraRig>,
    mut materials: ResMut<Assets<FogMaterial>>,
    parts: Query<(&MeshMaterial3d<FogMaterial>, Has<WeaponPart>), SoraOrWeapon>,
) {
    // A field talk fades him out too (`PartyState::talk_fade`, slot 0).
    let body = rig.fade.value.clamp(0., 1.) * talk_alpha(&game);
    let keyblade = body * game.sora.player.weapon.alpha;
    for (material, is_keyblade) in &parts {
        let alpha = if is_keyblade { keyblade } else { body };
        let Some(current) = materials.get(&material.0) else {
            continue;
        };
        if (current.base.base_color.alpha() - alpha).abs() < 1e-4 {
            continue;
        }
        if let Some(mut m) = materials.get_mut(&material.0) {
            m.base.base_color = m.base.base_color.with_alpha(alpha);
            m.base.alpha_mode = visual::actor_alpha::at(alpha);
        }
    }
}

/// The field talk's party alpha (`PartyState::talk_fade`): 1 when none runs.
pub fn talk_alpha(game: &Game) -> f32 {
    game.party_state
        .talk_fade
        .map_or(1., |f| f.value.clamp(0., 1.))
}

#[allow(clippy::too_many_arguments)]
pub fn camera_control(
    motion: Res<AccumulatedMouseMotion>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    controls: Res<input::Controls>,
    mut rig: ResMut<CameraRig>,
    mut camera: Query<
        (
            &mut Transform,
            &mut Projection,
            Option<&mut visual::focus::Focus>,
        ),
        CameraOnly,
    >,
    talk: Option<Res<Talk>>,
    settings: Res<settings_room::SettingsRes>,
    game: Res<Game>,
    touch: Option<ResMut<crate::touch_controls::TouchControls>>,
    gallery: Option<Res<super::enemy_gallery::EnemyGallery>>,
    mut debug: Option<ResMut<super::debug_menu::DebugMenu>>,
) {
    // Mouse-look (input::mouse_look): the PC version reads the mouse while
    // its window is active with the cursor inside (FUN_140105810), and not
    // in an instance given a controller alone. The room's Camera Speed
    // scales it, 5 as the PC version.
    let inside = windows
        .single()
        .is_ok_and(|w| w.focused && w.cursor_position().is_some());
    // [Rewrite debug] Not while the mouse is on the debug menu's window or
    // flies its free camera.
    let menu_mouse = debug.as_ref().is_some_and(|d| d.takes_mouse());
    if inside && controls.devices.keyboard() && !menu_mouse {
        rig.mouse_counts += motion.delta;
    }
    // A touch drag on the camera side is mouse-look too, at the phone's
    // Drag Speed settings (`crate::touch_controls`).
    if let Some(mut touch) = touch {
        rig.mouse_counts += touch.take_look();
    }
    rig.mouse_gain = controls.bindings.mouse_gain() * settings.current.camera_factor();
    // The party-animation tour frames Donald and Goofy from the follow
    // camera's side, close enough to see their motions.
    let party_view = (game.tours.party_anim && game.party.len() >= 2).then(|| {
        let a = Vec3::from_array(game.party[0].follower.position);
        let b = Vec3::from_array(game.party[1].follower.position);
        let centre = (a + b) * 0.5 + Vec3::Y * 60.;
        // Member positions are scene coordinates; the follow camera's are
        // the game's.
        let from = from_world(rig.camera.eye) - centre;
        let side = Vec3::new(from.x, 0., from.z).normalize_or(Vec3::Z);
        let eye = centre + side * (260. + a.distance(b) * 0.7) + Vec3::Y * 110.;
        (eye, centre)
    });
    let (eye, look_at, fov) = match talk.as_ref().and_then(|t| t.camera).or(party_view) {
        // The talk camera (FUN_140175e50): 60° in the game's horizontal
        // 4:3 sense, converted like the follow camera's.
        Some((eye, target)) => (
            eye,
            target,
            2. * (240. / (320. / (TALK_FOV / 2.).tan())).atan(),
        ),
        None => (
            from_world(rig.camera.eye),
            from_world(rig.camera.look_at),
            rig.camera.vertical_fov(),
        ),
    };
    // A mission overlay's event camera takes the view while it runs; with
    // its camera collision on (opcode 0x46) the eye is kept out of the map
    // as the follow camera's is (FUN_140164940 from the target). [I] The
    // camera system's own test for event cameras (FUN_1401780d0) is taken
    // to be that one.
    // An extension's cameras, under a mission's.
    let extra_view = (hooks().camera_view)(&game, fov).or(rig.extra_view);

    let (pose, fov) = match game
        .screen_state
        .overlay_camera
        .or(game.screen_state.mickey_camera)
        .or(game.screen_state.chest_camera)
        .or(game.screen_state.limit_camera)
        .or_else(|| summon::camera_view(&game))
        .or(extra_view)
    {
        Some(v) => {
            let mut eye = v.eye;
            if v.collision {
                let target = to_world(v.target.to_array());
                let cast = |a: [f32; 3], b: [f32; 3]| rig.collision.cast(a, b);
                // Op 0x46's mode 1: the actors' camera spheres first.
                let spheres = match gallery.as_deref() {
                    Some(g) if v.spheres => super::enemy_target::camera_spheres(g, to_world),
                    _ => Vec::new(),
                };
                if let Some(p) = follow_camera::clip_with(
                    target,
                    target,
                    to_world(eye.to_array()),
                    &cast,
                    &spheres,
                ) {
                    eye = from_world(p);
                }
            }
            let mut pose = Transform::from_translation(eye).looking_at(v.target, Vec3::Y);
            pose.rotate_local_z(v.roll);
            (pose, v.fov)
        }
        None => {
            // A created move's camera (`move_runner`): turned toward the
            // locked target, shaken across the view. [rewrite design]
            let (turn, shake) = game.screen_state.move_camera;
            let mut look = look_at;
            let mut eye = eye;
            if turn > 0.
                && let Some(t) = game.target_state.selected_target.or_else(|| {
                    let e = &game.enemy.as_ref()?.enemy;
                    Some([e.position[0], e.position[1] + 60., e.position[2]])
                })
            {
                look = look.lerp(Vec3::from_array(t), turn);
            }
            if shake != [0.; 2] {
                let forward = (look - eye).normalize_or(Vec3::Z);
                let side = forward.cross(Vec3::Y).normalize_or(Vec3::X);
                let by = side * shake[0] + Vec3::Y * shake[1];
                eye += by;
                look += by;
            }
            // The follow camera's lens roll (FUN_14019d3d0), turned as an
            // event view's is.
            let mut pose = Transform::from_translation(eye).looking_at(look, Vec3::Y);
            if talk
                .as_ref()
                .and_then(|t| t.camera)
                .or(party_view)
                .is_none()
            {
                pose.rotate_local_z(rig.camera.roll());
            }
            (pose, fov)
        }
    };
    // The limit camera event's SeqFocus (Tron's): the blur pass behind its
    // depth while the event runs.
    let depth = game
        .limits
        .limit_event
        .as_ref()
        .and_then(|o| o.focus_depth());
    // [Rewrite debug] The debug menu's free camera takes the view from the
    // game's, and its field of view setting widens any view.
    let (pose, fov) = match debug.as_deref_mut() {
        Some(d) if d.free_camera.on => {
            (d.free_camera.take_pose(pose), d.free_camera.scaled_fov(fov))
        }
        Some(d) => (pose, d.free_camera.scaled_fov(fov)),
        None => (pose, fov),
    };
    if let Ok((mut transform, mut projection, focus)) = camera.single_mut() {
        *transform = pose;
        if let Projection::Perspective(p) = projection.as_mut()
            && p.fov != fov
        {
            p.fov = fov;
        }
        if let Some(mut focus) = focus
            && focus.depth != depth
        {
            focus.depth = depth;
        }
    }
}
