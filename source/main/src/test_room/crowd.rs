//! The area's crowds each tick (`crate::crowds`): their members step with
//! the camera and Sora (FUN_14041f830 → FUN_140412b90 after the crowd's
//! own tick), and the unattended `--crowd-tour` turns the view over them.
use super::*;

/// The tour: Sora stands at the first crowd's first group or member from
/// tick 20, the camera turns a full circle by tick 260.
const TOUR_PLACE: u64 = 20;
pub const CAPTURES: [u64; 4] = [60, 120, 180, 240];
pub const END: u64 = 300;

pub fn tick(mut game: ResMut<Game>, mut rig: ResMut<CameraRig>, area: Option<ResMut<AreaRes>>) {
    let Some(mut area) = area else { return };
    let tick = game.tick;
    if game.crowd_tour {
        tour(&mut game, &mut rig, &area, tick);
    }
    // The camera rig is in the engine's frame (+Y down), as the members.
    let eye = Vec3::from_array(rig.camera.eye);
    let look = Vec3::from_array(rig.camera.look_at);
    let forward = (look - eye).normalize_or_zero();
    let sora = to_world(game.sora.player.position);
    let started = std::time::Instant::now();
    let mut members = 0;
    for c in &mut area.current.crowds {
        c.tick(eye, forward, sora);
        members += c.members.len();
    }
    if members > 0 && (tick % 60 == 0 || game.crowd_tour) {
        let micros = started.elapsed().as_micros() as u64;
        game.event(serde_json::json!({"event":"crowd_tick","tick":tick,
            "members":members,"micros":micros}));
    }
}

fn tour(game: &mut Game, rig: &mut CameraRig, area: &AreaRes, tick: u64) {
    if tick == 1 {
        let list: Vec<_> = area
            .current
            .crowds
            .iter()
            .map(|c| {
                serde_json::json!({"object":c.object,"sub":c.sub,"members":c.members.len(),
                "groups":c.groups.len(),"refused":c.refused,"sprites":c.sprites.is_some(),
                "placed_micros":c.placed_micros,
                "first":c.members.first().map(|m| m.base)})
            })
            .collect();
        game.event(serde_json::json!({"event":"crowds","list":list}));
    }
    let Some(c) = area.current.crowds.first() else {
        return;
    };
    let at = c
        .groups
        .first()
        .copied()
        .or(c.members.first().map(|m| m.base));
    let Some(at) = at else { return };
    if tick >= TOUR_PLACE {
        // Sora stands at the first group's spawn and turns a full circle
        // over the capture ticks, so the group is in view at every one.
        let p = to_world(at);
        let turn = (tick - TOUR_PLACE) as f32 / 240. * std::f32::consts::TAU;
        game.sora.player.position = [p[0], p[1] + 50., p[2]];
        game.sora.player.yaw = turn;
        rig.recenter_queued = true;
    }
    if CAPTURES.contains(&tick) {
        let eye = Vec3::from_array(rig.camera.eye);
        let forward = (Vec3::from_array(rig.camera.look_at) - eye).normalize_or_zero();
        let ahead = c
            .members
            .iter()
            .filter(|m| m.alpha > 0 && (Vec3::from_array(m.position) - eye).dot(forward) > 0.)
            .count();
        game.event(serde_json::json!({"event":"crowd_view","tick":tick,
            "eye":rig.camera.eye,"look":rig.camera.look_at,"ahead":ahead}));
    }
}
