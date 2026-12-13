//! The Tools tab: cheats, time, the free camera, movement and views, and
//! what they do every frame. Not part of the original game; each tool works
//! on the game's own state (MP, the Drive gauge, PRTY's jump height, the
//! virtual clock) and Reset puts the game's behaviour back.
use super::super::room_area::AreaRes;
use super::super::room_state::{Game, Hud};
use super::*;
use player::debug_config as dc;
use player::drive::mode;

/// The view's width steps, in percent of the game's.
pub const FOVS: [u32; 8] = [50, 70, 85, 100, 115, 130, 150, 175];
/// Jump height steps, in percent.
pub const JUMPS: [u32; 9] = [50, 75, 100, 125, 150, 200, 300, 400, 600];
/// The free camera's speed (scene units a second), and Shift's and Ctrl's
/// factors.
const FLY_SPEED: f32 = 600.;
const FAST: f32 = 3.;
const SLOW: f32 = 0.25;
/// Radians a mouse count turns the free camera.
const LOOK_GAIN: f32 = 0.0025;

/// The free camera: where it is (scene coordinates; none until the camera
/// first takes it from the game's view) and which way it looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FreeCam {
    pub on: bool,
    pub pose: Option<Transform>,
    yaw: f32,
    pitch: f32,
    /// The view's width, in percent of the game's (any camera, not only
    /// the free one).
    pub fov: u32,
}

impl Default for FreeCam {
    fn default() -> Self {
        Self {
            on: false,
            pose: None,
            yaw: 0.,
            pitch: 0.,
            fov: 100,
        }
    }
}

impl FreeCam {
    /// The free camera's pose, starting from `game_pose` (the game's own
    /// view this frame) the first time.
    pub fn take_pose(&mut self, game_pose: Transform) -> Transform {
        if let Some(p) = self.pose {
            return p;
        }
        let f = game_pose.forward();
        self.yaw = (-f.x).atan2(-f.z);
        self.pitch = f.y.clamp(-1., 1.).asin();
        let pose =
            Transform::from_translation(game_pose.translation).with_rotation(self.rotation());
        self.pose = Some(pose);
        pose
    }

    fn rotation(&self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, 0.)
    }

    /// The game's vertical view angle `fov` widened by the setting.
    pub fn scaled_fov(&self, fov: f32) -> f32 {
        (fov * self.fov as f32 / 100.).clamp(0.05, 3.)
    }
}

/// Moves the free camera: WASD along the view, E or Space up, Q down, the
/// mouse turns it, Shift fast and Ctrl slow.
pub(super) fn fly(cam: &mut FreeCam, keys: &ButtonInput<KeyCode>, look: Vec2, dt: f32) {
    let Some(mut pose) = cam.pose else { return };
    cam.yaw -= look.x * LOOK_GAIN;
    cam.pitch = (cam.pitch - look.y * LOOK_GAIN).clamp(-1.55, 1.55);
    pose.rotation = cam.rotation();
    let key = |k: KeyCode| if keys.pressed(k) { 1. } else { 0. };
    let forward = key(KeyCode::KeyW) - key(KeyCode::KeyS);
    let side = key(KeyCode::KeyD) - key(KeyCode::KeyA);
    let up = key(KeyCode::KeyE) + key(KeyCode::Space) - key(KeyCode::KeyQ);
    let mut speed = FLY_SPEED;
    if keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight) {
        speed *= FAST;
    }
    if keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight) {
        speed *= SLOW;
    }
    let by = *pose.forward() * forward + *pose.right() * side + Vec3::Y * up;
    pose.translation += by.normalize_or_zero() * speed * dt;
    cam.pose = Some(pose);
}

/// Sora to the free camera's place.
pub(super) fn teleport(menu: &mut DebugMenu, game: &mut Game) -> Option<String> {
    let pose = menu.free_camera.pose.filter(|_| menu.free_camera.on)?;
    // Sora's position is in scene coordinates, as the camera's is.
    game.sora.player.position = pose.translation.to_array();
    Some("Sora is at the camera".into())
}

/// The step of `steps` `by` places from `now`, held at the ends.
pub(super) fn step_of(steps: &[u32], now: u32, by: i32) -> u32 {
    let at = steps.iter().position(|&s| s >= now).unwrap_or(0) as i32;
    steps[(at + by.signum()).clamp(0, steps.len() as i32 - 1) as usize]
}

/// The jump heights the tool scaled: the value the game held and the one
/// set, for PRTY's jump and each High Jump level (a form change brings new
/// values, which become the new held ones).
#[derive(Clone, Debug, Default)]
pub struct JumpScale {
    prty: Option<(f32, f32)>,
    high: Vec<Option<(f32, f32)>>,
}

/// `value` scaled to `percent` of what the game holds; `kept` is (held,
/// set). A value the game changed since is the new held value.
fn scaled(value: &mut f32, kept: &mut Option<(f32, f32)>, percent: u32) {
    let held = match *kept {
        Some((held, set)) if *value == set => held,
        _ => *value,
    };
    if percent == 100 {
        if kept.is_some() {
            *value = held;
            *kept = None;
        }
        return;
    }
    let set = held * percent as f32 / 100.;
    *value = set;
    *kept = Some((held, set));
}

fn scale_jumps(menu: &mut DebugMenu, game: &mut Game) {
    let percent = menu.jump_percent;
    let jump = &mut menu.jump;
    if percent == 100 && jump.prty.is_none() && jump.high.iter().all(Option::is_none) {
        return;
    }
    scaled(&mut game.params.jump_height, &mut jump.prty, percent);
    let rows = game.sora.player.fmab.rows_mut();
    jump.high.resize(rows.len(), None);
    for (row, kept) in rows.iter_mut().zip(jump.high.iter_mut()) {
        if let Some(row) = row {
            scaled(&mut row.high_jump, kept, percent);
        }
    }
}

/// The tools' every-frame part: Infinite MP and Drive, jump height and the
/// position readout.
pub(super) fn each_frame(
    menu: &mut DebugMenu,
    game: &mut Game,
    area: Option<&AreaRes>,
    hud: Option<&mut Hud>,
) {
    if game.unattended.cheats.infinite_mp {
        let player = &mut game.sora.player;
        if player.mp.cur < player.mp.max || player.mp_charging {
            let mp = &mut player.mp;
            (mp.cur, mp.remaining, mp.total) = (mp.max, 0., 0.);
            player.mp_charging = false;
        }
    }
    if dc::on(&dc::DRIVE_ANY_TIME) {
        // A form's (or summon's) gauge is its time left; outside one the
        // bars stay full.
        let gauge = &mut game.sora.player.drive;
        match gauge.mode {
            mode::FORM | mode::SUMMON => gauge.time = gauge.max_time,
            mode::DRIVE if gauge.level < gauge.max => gauge.refill(),
            _ => {}
        }
    }
    scale_jumps(menu, game);
    let readout = if menu.readout_on {
        let [x, y, z] = game.sora.player.position;
        let place = area.map_or_else(String::new, |a| {
            let (w, n) = (a.current.world, a.current.area);
            format!(
                "   {} {}{n:02}",
                area::world_name(w),
                data::worlds::code_or_zz(w)
            )
        });
        text(&format!("X {x:.0}  Y {y:.0}  Z {z:.0}{place}"))
    } else {
        Vec::new()
    };
    if readout != menu.readout {
        menu.readout = readout;
        if let Some(h) = hud {
            h.updated = true;
        }
    }
}

/// Every tool back to the game's behaviour.
pub(super) fn reset(menu: &mut DebugMenu, game: &mut Game) {
    let cheats = &mut game.unattended.cheats;
    (cheats.invincible, cheats.enemy_frozen, cheats.infinite_mp) = (false, false, false);
    let free_ability = dc::on(&dc::FREE_ABILITY);
    dc::reset();
    if free_ability {
        drive_room::rebuild_abilities(game, None);
    }
    menu.game_speed = status::NORMAL_SPEED;
    menu.frozen = false;
    menu.step_frames = 0;
    menu.jump_percent = 100;
    menu.free_camera = FreeCam::default();
    menu.hide_hud = false;
    menu.readout_on = false;
    game.unattended.show_collision = false;
    game.unattended.perf_overlay = false;
    menu.views = super::overlay::Views::default();
}

/// The Tools tab.
pub(super) fn rows(menu: &DebugMenu, game: &Game) -> Vec<Row> {
    let cheats = &game.unattended.cheats;
    let setting = |s: config::Setting| {
        Row::new(s.label(), Action::Setting(s), true)
            .value(&s.value())
            .e3(s.e3())
    };
    let toggle =
        |label: &str, action: Action, on: bool| Row::new(label, action, true).value(on_off(on));
    let minutes = game.save.play_frames(game.tick) / 3600;
    let scan_slot = game
        .sora_record
        .ability_slots
        .iter()
        .any(|s| s & 0x7fff == enemy_target::SCAN_ITEM);
    let cam = &menu.free_camera;
    vec![
        section("Combat"),
        toggle("Invincible", Action::ToggleInvincible, cheats.invincible),
        setting(config::Setting::OneHit),
        toggle("Infinite MP", Action::ToggleInfiniteMp, cheats.infinite_mp),
        setting(config::Setting::DriveAnyTime),
        setting(config::Setting::InfiniteItems),
        setting(config::Setting::FreeAbility),
        toggle("Enemies frozen", Action::ToggleFreeze, cheats.enemy_frozen)
            .e3("CONFIG > EDIT, lobotomize AI"),
        setting(config::Setting::EnemiesIgnore),
        setting(config::Setting::PlayerDamage),
        setting(config::Setting::AllyDamage),
        setting(config::Setting::EnemyDamage),
        setting(config::Setting::ExpRate),
        setting(config::Setting::Turbo),
        section("Time"),
        Row::new("Game speed", Action::GameSpeed, true)
            .value(&format!("{}x", status::SPEEDS[menu.game_speed]))
            .e3("SYSTEM > GAME SPEED"),
        toggle("Freeze time", Action::FreezeTime, menu.frozen),
        Row::new("Step one frame", Action::StepTime, menu.frozen),
        Row::new("Play time", Action::PlayTime, true)
            .value(&format!("{}:{:02}", minutes / 60, minutes % 60))
            .e3("SYSTEM > PLAY TIME"),
        section("Camera"),
        toggle("Free camera", Action::ToggleFreeCamera, cam.on).e3("MAP, free camera"),
        Row::new(
            "Move Sora to the camera",
            Action::TeleportToCamera,
            cam.on && cam.pose.is_some(),
        ),
        Row::new("Field of view", Action::CameraFov, true).value(&format!("{}%", cam.fov)),
        toggle("Hide the HUD", Action::ToggleHideHud, menu.hide_hud),
        Row::new("Hide HUD parts", Action::Page(Page::HudParts), true).value(&match menu
            .hud_hidden
            .count_ones()
        {
            0 => "None".to_owned(),
            n => format!("{n} hidden"),
        }),
        section("Movement"),
        setting(config::Setting::Noclip),
        setting(config::Setting::FlySpeed),
        setting(config::Setting::MoveSpeed),
        Row::new("Jump height", Action::JumpHeight, true).value(&format!("{}%", menu.jump_percent)),
        section("Views"),
        toggle(
            "Hitboxes and hurtboxes",
            Action::ToggleHitboxes,
            menu.views.hitboxes,
        ),
        toggle("Trigger zones", Action::ToggleZones, menu.views.zones),
        toggle(
            "Damage numbers",
            Action::ToggleDamageNumbers,
            menu.views.damage,
        ),
        toggle(
            "Enemy HP numbers",
            Action::ToggleEnemyHp,
            menu.views.enemy_hp,
        ),
        toggle(
            "Collision and push shapes",
            Action::ToggleCollisionOverlay,
            game.unattended.show_collision,
        )
        .e3("DEBUG DRAW"),
        Row::new("Enemy HP bars (Scan)", Action::ToggleScan, scan_slot).value(on_off(
            game.sora.player.abilities.has(enemy_target::SCAN_BIT),
        )),
        toggle("Position readout", Action::ToggleReadout, menu.readout_on),
        toggle(
            "Frame time graph",
            Action::ToggleFrameGraph,
            menu.views.graph,
        ),
        toggle(
            "Performance overlay",
            Action::TogglePerfOverlay,
            game.unattended.perf_overlay,
        ),
        section("More"),
        Row::new("Game values", Action::Page(Page::Tuning), true),
        Row::new("Reset every tool", Action::ResetTools, true),
    ]
}
