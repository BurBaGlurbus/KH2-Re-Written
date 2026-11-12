//! The cursor's lock-on: picking candidates, the lock tick, executing the
//! choice, projecting to the screen and pushing bodies apart.

use super::*;

/// The logical bit of the deck row's selector 1 (DAT_1405c4ed8: the back
/// button, logical bit 24) and the held back button (logical bit 8) that
/// keeps a dash going.
pub(super) const SELECTOR_BIT: u64 = 1 << 24;

pub(super) const BACK_HELD: u64 = 1 << 8;

/// R1 (logical 0x800) toggles the manual lock; the raw right-stick
/// directions (bits 16..19) flick it to another target.
pub(super) const LOCK_BIT: u64 = 0x800;

pub(super) const STICK_FLICKS: u64 = 0xf_0000;

/// An object's push shapes around `at` (engine space, Y down), placed as
/// the landing shapes are (FUN_1403c9c00 on the root, bone 0x4000: every
/// world map push shape is on it).
pub(super) fn push_body(a: &Actor, at: [f32; 3]) -> player::body_push::Body {
    player::body_push::Body {
        shapes: a
            .push
            .iter()
            .map(|e| player::body_push::Shape {
                kind: e.shape,
                centre: landing::shape_centre(
                    at,
                    a.yaw,
                    e.position.map(f32::from),
                    f32::from(e.position_height),
                ),
                radius: f32::from(e.radius),
                height: f32::from(e.height),
            })
            .collect(),
        weight: a.weight,
        fixed: false,
    }
}

/// FUN_1403b9090's push loop for the cursor at `at`: FUN_14040ad70 against
/// every other object with push shapes that is drawn (FUN_1403ba970 on
/// both: obj +0x120 bit 1 clear, the hidden flag of the symbols, the ships
/// and the warping cursor). What the
/// cursor gives back comes off its displacement (the pushes it received,
/// none on the map).
pub(super) fn cursor_push(wm: &WorldMap, at: [f32; 3]) -> [f32; 3] {
    let ci = wm.cursor;
    let me = &wm.actors[ci];
    if !me.drawn || me.push.is_empty() {
        return [0.; 3];
    }
    let mut mine = push_body(me, at);
    let mut acc = [0f32; 3];
    for (i, a) in wm.actors.iter().enumerate() {
        if i == ci || !a.drawn || a.push.is_empty() {
            continue;
        }
        let mut theirs = push_body(a, a.position);
        let (_, back) = player::body_push::resolve(&mut mine, &mut theirs, acc);
        for k in 0..3 {
            acc[k] -= back[k];
        }
    }
    [acc[0], 0., acc[2]]
}

/// The lock-on candidates: the TARGET shapes of the drawn symbols and route
/// objects (FUN_1403ba260: object flag 0x20 clear and a kind-3 shape).
pub(super) fn lock_candidates(wm: &WorldMap) -> Vec<Candidate> {
    wm.actors
        .iter()
        .enumerate()
        .filter(|(_, a)| a.drawn && matches!(a.kind, Kind::Symbol(_) | Kind::Gumi(_)))
        .flat_map(|(i, a)| {
            a.shapes
                .iter()
                .filter(|s| s.kind == object_collision::TARGET && s.parts & 1 == 0)
                .map(move |s| Candidate {
                    object: i,
                    centre: shape_at(a, s),
                    radius: s.radius as f32,
                })
        })
        .collect()
}

/// FUN_1403dcd70 for worldmap::Player (flag 0x20000000 skips the automatic
/// target): R1 locks on the nearest candidate in range of the look point
/// (FUN_1403bea30) with sound 7 and worldmap::LockOnCamera
/// (FUN_1403dd650 → FUN_1405635d0); R1 again, or the target leaving,
/// releases it with sound 8 (FUN_1403dd510 → FUN_140563430); a right-stick
/// flick moves it (FUN_1403bd750) with a new camera.
pub(super) fn lock_tick(wm: &mut WorldMap, free: bool, flicks: u64) {
    let candidates = lock_candidates(wm);
    let position = wm.actors[wm.cursor].position;
    let pressed = free && wm.pad.pressed & LOCK_BIT != 0;
    match wm.lock {
        Some(held) => {
            let now = candidates.iter().find(|c| c.object == held.object).copied();
            match now {
                Some(c) if !pressed => {
                    wm.lock = Some(c);
                    if free && flicks != 0 {
                        let r = wm.right;
                        if let Some(next) = cursor::switch_target(
                            position,
                            wm.lock_range,
                            &c,
                            [r[0], r[1]],
                            &candidates,
                        ) {
                            wm.lock = Some(next);
                            wm.lock_camera = Some(LockOnCamera::default());
                            wm.log.push(serde_json::json!({"event":"lock_switch",
                                "tick":wm.tick,"object":next.object}));
                        }
                    }
                }
                _ => {
                    wm.sounds.push(SE_UNLOCK);
                    wm.lock = None;
                    wm.lock_camera = None;
                    wm.camera.suspend();
                    wm.log
                        .push(serde_json::json!({"event":"lock_release","tick":wm.tick}));
                }
            }
        }
        None if pressed => {
            if let Some(c) = cursor::lock_search(position, wm.lock_range, &candidates) {
                wm.sounds.push(SE_LOCK);
                wm.lock = Some(c);
                wm.lock_camera = Some(LockOnCamera::default());
                wm.log
                    .push(serde_json::json!({"event":"lock","tick":wm.tick,
                    "object":c.object,"centre":c.centre,"radius":c.radius,"cursor":position}));
            } else {
                wm.log
                    .push(serde_json::json!({"event":"lock_none","tick":wm.tick}));
            }
        }
        None => {}
    }
}

/// FUN_140394fc0 for the deck's commands: 0x247 enters ActionDash
/// (FUN_1403b4da0(obj, 0x3b): the exit of the action it leaves, then
/// FUN_140563a70: the velocity along the move request at the dash speed,
/// motion 0x9a at once and element 2 (FUN_140395950)); 0x246 with a held
/// target kills that effect (FUN_1403f1ec0) and warps (FUN_1403978c0 then
/// action 0x3a, FUN_140563950: no velocity, motion 0xa1 at once).
pub(super) fn execute(wm: &mut WorldMap, command: u16) {
    let ci = wm.cursor;
    if command == cursor::CMD_DASH {
        if matches!(wm.action, Action::Dash) {
            // FUN_140563a30: the dash's own exit first.
            set_motion(&mut wm.actors[ci], CURSOR_IDLE, cursor::BLEND);
            if let Some(h) = wm.cursor_fx[0] {
                wm.fx_requests.push(FxRequest::Release(h));
            }
        }
        let [x, y, magnitude] = wm.stick;
        let len = x.hypot(y);
        let yaw = wm.actors[ci].yaw;
        let dir = if magnitude > 0. && len > 0. {
            [x / len, -y / len]
        } else {
            [yaw.sin(), yaw.cos()]
        };
        wm.velocity = [dir[0] * wm.dash_speed, dir[1] * wm.dash_speed];
        wm.sampler.reset();
        wm.action = Action::Dash;
        set_motion(&mut wm.actors[ci], cursor::MOTION_DASH, 0.);
        let h = wm.start_cursor_effect(cursor::DASH_EFFECT);
        wm.cursor_fx[0] = Some(h);
        wm.log
            .push(serde_json::json!({"event":"dash","tick":wm.tick}));
    } else if command == cursor::CMD_WARP
        && let Some(target) = wm.lock
    {
        if let Some(h) = wm.cursor_fx[0].take() {
            wm.fx_requests.push(FxRequest::Stop(h));
        }
        let from = wm.actors[ci].position;
        let body = wm.body;
        // FUN_1403f3dd0 → FUN_14040c2b0: the map's first hit on the
        // segment.
        let path = WarpPath::new(from, target.centre, target.radius, |top, bottom| {
            wm.collision
                .as_ref()?
                .ray(top, bottom, body.class)
                .map(|(p, _)| p)
        });
        let end = path.end();
        wm.velocity = [0.; 2];
        wm.sampler.reset();
        wm.action = Action::Warp(path);
        // FUN_140563950 sets obj+0x120 bit 1: the ship is not drawn and
        // takes no push (FUN_1403ba970) until the warp ends.
        wm.actors[ci].drawn = false;
        set_motion(&mut wm.actors[ci], cursor::MOTION_WARP, 0.);
        wm.log
            .push(serde_json::json!({"event":"warp","tick":wm.tick,
            "object":target.object,"from":from,"to":end}));
    }
}

/// FUN_14016b350 for the world map camera: a game-space point to layout
/// units and the clip depth (as follow_camera's projection).
pub(super) fn project(pose: &Pose, point: [f32; 3]) -> [f32; 3] {
    let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let norm = |v: [f32; 3], or: [f32; 3]| {
        let l = dot(v, v).sqrt();
        if l > 1e-6 { v.map(|c| c / l) } else { or }
    };
    let forward = norm(sub(pose.target, pose.eye), [0., 0., 1.]);
    let down = norm(
        sub([0., 1., 0.], forward.map(|c| c * forward[1])),
        [0., 1., 0.],
    );
    let right = [
        down[1] * forward[2] - down[2] * forward[1],
        down[2] * forward[0] - down[0] * forward[2],
        down[0] * forward[1] - down[1] * forward[0],
    ];
    let o = sub(point, pose.eye);
    let (x, y, z) = (dot(o, right), dot(o, down), dot(o, forward));
    let focal = 320. / (pose.fov * 0.5).tan();
    let (x, y) = if z != 0. { (x / z, y / z) } else { (x, y) };
    let (near, far) = (1., 4_000_000.);
    let depth = (far + near) / (far - near) * z - 2. * far * near / (far - near);
    [
        x * focal * 0.8 + 256.,
        y * focal * 0.866_666_7 + 208.,
        depth,
    ]
}
