//! Halloween Town's wrapping gun (NM10_MS203, the Wrapping Room): the set's
//! F_NM180 (objentry 968, type 0) is made as the player, so Sora is the gun
//! (`YS::NMPLAYER`, vtable 0x1405cb1b8). Its script stays the object's own:
//! OBJ_INIT sets the camera points and the turn (`obj_set_cannon_*`), and a
//! frame event of its fire motion runs trigger 0x10, which sends a shot (a
//! magic thread with ATKP 972..974) along the effect it started.
//!
//! The rewrite keeps the gun a room actor that runs that script, and Sora
//! stands hidden in it:
//! - ACTION_NMGUN (FUN_140424440) turns it by the stick: +0xe28 times the
//!   stick's sideways share a frame, held within +0xe2c. [I] The limit is
//!   taken about the heading the set gave it (the scene's yaw 0 here), and
//!   the stick's share is its own x, not the camera-turned request the exe
//!   reads (+0x10). The turn about X (+0xe30 / +0xe34) is 0 for F_NM180 and
//!   is not modelled.
//! - FUN_140403f10 clears the deck and puts command 0x19b (fire) on its one
//!   row (+6 = 4), greyed (+5 = 5) while a mission runs and its count 1, the
//!   shots left, is below 1 (FUN_1403fb640). While that count warns (+0x18
//!   bit 3, FUN_1403fb870) it offers 0x19c (reload) on the command
//!   manager's record 1 (FUN_1403b2850, priority 100): the Triangle slot,
//!   not a deck row. FUN_140404410 runs 0x19b as motion 0xc9 with count 1
//!   down by one (FUN_1403fb2b0(-1, 1)), and 0x19c as motion 0xa1 with
//!   count 1 back at its first value (FUN_1403fb950(1)). Decide fires once
//!   the last motion has ended and does nothing on the greyed row; the
//!   reload goes through the room's reaction slot ([`offer`],
//!   [`reload_taken`]). [Not built] The deck's row is not drawn, and the
//!   gun's two effects (0xc loaded, 0xd empty, bound to it,
//!   FUN_1403b6670) and the show/hide calls that go with them
//!   (FUN_1403cd810, FUN_1403cc9b0).
//! - NM10_MS203's count 0 (to 100) is what the presents fill; its count 1
//!   (30, warning at 5) is the gun's shots.
//! - The camera looks from +0xe18 at +0xe08 in the gun's own frame. [I]
//!   Read from the constructor's defaults (FUN_1404044d0: the second point
//!   lower and behind, the first above and ahead); the camera class that
//!   reads them was not traced.
use super::enemy_gallery::EnemyGallery;
use super::room_state::{CameraRig, Game, SoraRoot};
use bevy::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};
use visual::controller;

/// The wrapping gun's objentry (F_NM180).
pub const GUN: u32 = 968;
/// FUN_140404410: command 0x19b's motion and 0x19c's.
const FIRE_MOTION: usize = 0xc9;
const RELOAD_MOTION: usize = 0xa1;
/// The mission count that holds the shots left.
const SHOTS: i32 = 1;
/// The motion the gun stands in between shots.
const IDLE_MOTION: usize = 0;
/// FUN_140403f10's offer on the command manager's record 1.
pub const RELOAD: u16 = 0x19c;
/// The owner the room's record-1 offers name for the gun's reload.
pub const OWNER: u32 = 0xffff_0800;

static RIDING: AtomicBool = AtomicBool::new(false);
/// The reload is offered (the shots count warns) / was taken.
static OFFERED: AtomicBool = AtomicBool::new(false);
static TAKEN: AtomicBool = AtomicBool::new(false);

/// The gun's reload while it is offered, for the reaction slot's search.
pub fn offer() -> Option<u16> {
    (riding() && OFFERED.load(Ordering::Relaxed)).then_some(RELOAD)
}

/// The reaction slot took the reload; the gun runs it on its next tick.
pub fn reload_taken() {
    TAKEN.store(true, Ordering::Relaxed);
    // Offered once per warning: the full count clears it next tick.
    OFFERED.store(false, Ordering::Relaxed);
}

pub fn is_gun(object: u32) -> bool {
    object == GUN
}

/// Sora is in the gun: the field leaves his movement alone.
pub fn riding() -> bool {
    RIDING.load(Ordering::Relaxed)
}

/// `KH2RW_TOUR_GUN=<from>[,<every>]` [Tour aid]: from tick `from` Decide
/// is pressed every `every` ticks (60), and the stick turns the gun toward
/// the nearest present ([`TOUR_PRESENTS`]) inside its turn, for an
/// unattended run.
fn tour() -> Option<(u64, u64)> {
    let v = visual::env::var("KH2RW_TOUR_GUN")?;
    let mut n = v.split(',').map(|p| p.trim().parse::<u64>().ok());
    let from = n.next().flatten()?;
    let every = n.next().flatten().unwrap_or(60).max(1);
    Some((from, every))
}

/// [Tour aid] The Wrapping Room's presents (objentries 1060..1063): the
/// tour aims at one still in the air, at the shots' height or above (a
/// present a shot meets as it falls is wrapped).
const TOUR_PRESENTS: std::ops::RangeInclusive<u32> = 1060..=1063;

#[derive(Resource, Default)]
pub struct NmGun {
    /// The camera this module put in the rig, to take back out.
    camera: bool,
    shots: u32,
}

/// Runs after Sora's move (`RoomSet::SoraMove`): the gun turns and fires,
/// Sora stays where it stands, and the camera sits behind it.
pub fn tick(
    mut gun: ResMut<NmGun>,
    mut game: ResMut<Game>,
    mut gallery: ResMut<EnemyGallery>,
    mut rig: ResMut<CameraRig>,
) {
    let tick = game.tick;
    let tour = tour();
    let presents: Vec<Vec3> = if tour.is_some() {
        gallery
            .actors
            .iter()
            .filter(|a| {
                a.battle
                    .as_ref()
                    .is_some_and(|b| b.brain.alive() && TOUR_PRESENTS.contains(&b.assets.object_id))
            })
            .filter(|a| a.position.y > 120.)
            .map(|a| a.position)
            .collect()
    } else {
        Vec::new()
    };
    let found = gallery.actors.iter_mut().find(|a| {
        a.battle.as_ref().is_some_and(|b| {
            b.error.is_none() && b.brain.alive() && !b.brain.gone() && is_gun(b.assets.object_id)
        })
    });
    let Some(actor) = found else {
        if RIDING.swap(false, Ordering::Relaxed) {
            game.event(serde_json::json!({"event":"nm_gun_off","tick":tick}));
        }
        OFFERED.store(false, Ordering::Relaxed);
        TAKEN.store(false, Ordering::Relaxed);
        if std::mem::take(&mut gun.camera) {
            rig.extra_view = None;
        }
        return;
    };
    let position = actor.position;
    let Some(brain) = super::enemy_battle::fighter_brain(actor) else {
        return;
    };
    if !RIDING.swap(true, Ordering::Relaxed) {
        game.event(serde_json::json!({"event":"nm_gun_on","tick":tick,
            "position":position.to_array(),"cannon":format!("{:?}", brain.cannon())}));
    }
    let cannon = brain.cannon();
    // The stick's sideways share (right positive), or the tour's aim.
    let (stick, fire) = match tour {
        Some((from, every)) if tick >= from => {
            let [turn, limit, ..] = cannon.turn;
            let yaw = brain.yaw();
            let aim = presents
                .iter()
                .map(|p| *p - position)
                .map(|d| (d.length(), d.x.atan2(d.z)))
                .filter(|&(_, a)| a.abs() <= limit)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, a)| a);
            // With none in the air, it sweeps side to side.
            let sweep = if (tick / 120).is_multiple_of(2) {
                1.
            } else {
                -1.
            };
            let x = aim.map_or(sweep, |a| ((yaw - a) / turn.max(1e-3)).clamp(-1., 1.));
            (x, (tick - from).is_multiple_of(every))
        }
        _ => {
            let [x, y, magnitude] = controller::analog(game.input_queues.pad_data.left);
            let x = Vec2::new(x, -y).normalize_or_zero().x * magnitude;
            (x, game.input_queues.decide_now)
        }
    };
    // FUN_140424440: the scene's heading is pi less the engine's, so the
    // engine's turn to the right lowers it.
    if stick != 0. {
        let [turn, limit, ..] = cannon.turn;
        let yaw = (brain.yaw() - turn * stick).clamp(-limit, limit);
        brain.set_yaw(yaw);
    }
    let acting = matches!(brain.motion(), FIRE_MOTION | RELOAD_MOTION);
    let idle = !(acting && !brain.motion_ended());
    // FUN_1403fb640 / FUN_1403fb870 / FUN_1403fb2b0 / FUN_1403fb950 act
    // only while a mission runs (FUN_1403a3b50) on a defined count.
    let teamwork = super::enemy_script::fighters_teamwork();
    let mut t = teamwork.lock().ok();
    let left = t
        .as_ref()
        .filter(|_| game.mission.is_some())
        .and_then(|t| t.count(SHOTS))
        .filter(|c| c.defined);
    let warned = left.is_some_and(|c| c.warned);
    // A taken reload refills the count this tick; the warning it read is
    // already stale, so the offer stays cleared (reload_taken).
    let taken = TAKEN.swap(false, Ordering::Relaxed);
    if !taken && OFFERED.swap(warned, Ordering::Relaxed) != warned {
        game.event(
            serde_json::json!({"event":"nm_gun_reload_offer","tick":tick,
            "on":warned,"shots_left":left.map(|c| c.value)}),
        );
    }
    let empty = left.is_some_and(|c| c.value < 1);
    // [Tour aid] The tour's Decide reloads an empty gun itself, as before.
    let tour_reload = tour.is_some() && fire && empty && idle;
    if taken || tour_reload {
        if let Some(c) = left
            && brain.play_motion(RELOAD_MOTION)
            && let Some(t) = t.as_mut()
        {
            t.set_count(SHOTS, c.first);
            game.event(serde_json::json!({"event":"nm_gun_reload","tick":tick,
                "shots_left":c.first}));
        }
    } else if fire && idle && !empty {
        if brain.play_motion(FIRE_MOTION) {
            if let (Some(c), Some(t)) = (left, t.as_mut()) {
                t.set_count(SHOTS, c.value - 1);
            }
            gun.shots += 1;
            game.event(serde_json::json!({"event":"nm_gun_fire","tick":tick,
                "yaw":brain.yaw(),"shots":gun.shots,
                "shots_left":left.map(|c| c.value - 1)}));
        }
    } else if acting && brain.motion_ended() {
        brain.play_motion(IDLE_MOTION);
    }
    drop(t);
    let yaw = brain.yaw();
    // Sora stands in the gun.
    game.sora.player.position = position.to_array();
    game.sora.player.yaw = yaw;
    // The camera: from +0xe18 toward +0xe08, the script's Y-down points in
    // the gun's frame turned to the scene's (x and y negated).
    let turn = Quat::from_rotation_y(yaw);
    let local = |p: [f32; 4]| Vec3::new(-p[0], -p[1], p[2]);
    let [ahead, behind] = cannon.camera;
    rig.extra_view = Some(super::boss::OverlayView {
        eye: position + turn * local(behind),
        target: position + turn * local(ahead),
        roll: 0.,
        fov: rig.camera.vertical_fov(),
        collision: false,
        spheres: false,
    });
    gun.camera = true;
}

/// Sora is not drawn while he is the gun.
pub fn present(mut roots: Query<&mut Visibility, With<SoraRoot>>, mut was: Local<bool>) {
    let now = riding();
    if now == *was {
        return;
    }
    *was = now;
    for mut v in &mut roots {
        *v = if now {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
}
