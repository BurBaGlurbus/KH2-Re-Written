//! The party's warp trail in the room (`player::party_warp`): each tick the
//! ring takes Sora's place (FUN_1401b5e30), the scripts' warp-point calls
//! are applied, and a member long out of reach that nobody sees is put on a
//! ring place nobody sees either (FUN_1401b15f0's tail).
//!
//! The warped member gets 30 guard frames (FUN_1403d7e40 on +0xd70). [U]
//! Its actor's +0xb8, which the warp waits on before clearing +0xe18 bit 0,
//! is not read (Donald's and Goofy's personality +0x58 does nothing,
//! FUN_1401cd1e0): the member is only moved.

use super::room_area::{AreaRes, RoomWorld, to_world};
use super::room_state::{CameraRig, Game, WarpCall};
use bevy::prelude::*;
use enemy::crowd::View;
use player::party_warp::{Ground, Trail};

/// FUN_14041eb30's box round a member (DAT_1407536c0 / DAT_1407536d0), as
/// the crowds use it (engine frame).
const BOX_LOW: [f32; 3] = [-256., -512., -256.];
const BOX_HIGH: [f32; 3] = [256., 0., 256.];
/// [I] The view's width for the box test (the room draws 16:9).
const ASPECT: f32 = 16. / 9.;
/// [I] A warp place stands when a floor is within this below its feet
/// (FUN_14016fec0's probe is not read).
const FLOOR_REACH: f32 = 100.;

struct Field<'a> {
    view: View,
    tan_up: f32,
    map: Option<&'a crate::area::MapWorld>,
}

impl Field<'_> {
    /// FUN_140185f90: the box at `at` (engine) is inside the view unless
    /// every corner is outside one side.
    fn seen(&self, at: [f32; 3]) -> bool {
        let mut out = [true; 6];
        for k in 0..8 {
            let corner: [f32; 3] = std::array::from_fn(|i| {
                at[i]
                    + if k >> i & 1 == 0 {
                        BOX_LOW[i]
                    } else {
                        BOX_HIGH[i]
                    }
            });
            let c = self.view.to_camera(corner);
            let h = c[2] * self.tan_up;
            let w = h * ASPECT;
            let s = [
                c[2] < 1.,
                c[0] < -w,
                c[0] > w,
                c[1] < -h,
                c[1] > h,
                c[2] > 100_000.,
            ];
            for (o, x) in out.iter_mut().zip(s) {
                *o &= x;
            }
        }
        !out.iter().any(|&o| o)
    }

    /// The floor under a place (scene height), when the room has a map.
    fn floor(&self, at: [f32; 3]) -> Option<f32> {
        let s = to_world(at);
        let y = self.map?.floor_with_meshes(s[0], s[2], s[1] + 1.)?;
        (s[1] - y <= FLOOR_REACH).then_some(y)
    }
}

impl Ground for Field<'_> {
    fn unseen(&self, at: [f32; 3]) -> bool {
        !self.seen(at)
    }
    fn stands(&self, at: [f32; 3]) -> bool {
        self.floor(at).is_some()
    }
}

/// FUN_1401b3e20's mode (DAT_14071d680): 1 in world 8 area 8 and world 13
/// area 3 (no warp while a battle is on), else 2.
fn battle_blocks(area: Option<&AreaRes>) -> bool {
    area.is_some_and(|a| matches!((a.current.world, a.current.area), (8, 8) | (13, 3)))
}

fn drop_tick() -> Option<u64> {
    visual::env::var("KH2RW_TOUR_WARP_DROP").and_then(|v| v.parse().ok())
}

/// FUN_1401b3e20 at a room's load: the ring empties, the counts restart.
pub fn room_loaded(game: &mut Game) {
    game.world_signals.party_trail.clear();
    game.world_signals.party_warp = Default::default();
}

pub fn tick(
    mut game: ResMut<Game>,
    rig: Res<CameraRig>,
    area: Option<Res<AreaRes>>,
    mut seed: Local<u32>,
) {
    let game = &mut *game;
    let tick = game.tick;
    let sora = to_world(game.sora.player.position);
    // FUN_1401b5e30: Sora's place, then the scripts' calls of this tick.
    // [U] Sora's +0x18c bit 14 (no place taken) is not read.
    let signals = &mut game.world_signals;
    let mut took = signals.party_trail.push(sora);
    for call in std::mem::take(&mut signals.warp_calls) {
        match call {
            WarpCall::Point(p, None) => took |= signals.party_trail.push(to_world(p)),
            WarpCall::Point(p, Some(r)) => signals.party_trail.invalidate(to_world(p), r),
            WarpCall::Force(n) => {
                if let Some(w) = signals.party_warp.get_mut(n) {
                    w.force();
                }
            }
        }
    }
    if took {
        for w in &mut signals.party_warp {
            w.since = 0;
        }
    }
    // `KH2RW_TOUR_WARP_DROP=<tick>` [tour aid]: at that tick the first
    // member is put 600 under its feet and 1500 behind the camera, out of
    // reach and out of sight.
    let (eye, look) = (to_world(rig.camera.eye), to_world(rig.camera.look_at));
    let dropped = (drop_tick() == Some(tick))
        .then(|| game.party.first_mut())
        .flatten()
        .map(|m| {
            let back = [eye[0] - look[0], eye[2] - look[2]];
            let l = back[0].hypot(back[1]).max(1e-3);
            let p = &mut m.follower.position;
            *p = [
                eye[0] + back[0] / l * 1500.,
                p[1] - 600.,
                eye[2] + back[1] / l * 1500.,
            ];
            *p
        });
    if let Some(to) = dropped {
        game.event(serde_json::json!({"event":"party_warp_drop","tick":tick,"to":to}));
    }
    let map = match &game.world {
        RoomWorld::Map(map) => Some(map),
        RoomWorld::Triangles(_) => None,
    };
    let field = Field {
        view: View::look(rig.camera.eye, rig.camera.look_at),
        tan_up: (rig.camera.vertical_fov() * 0.5).tan(),
        map,
    };
    let blocked = battle_blocks(area.as_deref()) && game.party_state.party_battle.on;
    let trail: &Trail = &game.world_signals.party_trail;
    let mut warps = Vec::new();
    let mut settled = Vec::new();
    for (i, m) in game.party.iter().enumerate().take(3) {
        let w = &mut game.world_signals.party_warp[i];
        if m.stored {
            continue;
        }
        w.tick();
        // The warp state ends with the guard frames (kn::Friend +0xb8).
        if w.settle(m.guard_frames <= 0.) {
            settled.push(i);
        }
        let at = to_world(m.follower.position);
        let dy = sora[1] - at[1];
        let (dx, dz) = (sora[0] - at[0], sora[2] - at[2]);
        let across = dx.hypot(dz);
        w.count(dy, across);
        // The warp waits for a member that is free (+0x18c's states, no
        // hop, no event move): here no attack, reaction, KO or limit.
        let f = &m.follower;
        if blocked
            || f.attack.is_some()
            || f.reaction.is_some()
            || f.down.is_some()
            || m.limit.is_some()
        {
            continue;
        }
        let toward = if across > 0. {
            [dx / across, 0., dz / across]
        } else {
            [0.; 3]
        };
        *seed = seed.wrapping_mul(0x41c6_4e6d).wrapping_add(12345);
        let roll = (*seed >> 16) % 4;
        let seen = field.seen(at);
        let forced = w.forced;
        if let Some(k) = w.pick(trail, seen, sora, dy, toward, roll, &field) {
            let mut to = to_world(trail.points[k]);
            if let Some(y) = field.floor(trail.points[k]) {
                to[1] = y;
            }
            w.warped();
            warps.push((i, to, k, forced));
        }
    }
    for i in settled {
        let name = game.party[i].kind.name;
        game.event(serde_json::json!({"event":"party_warp_end","tick":tick,"member":name}));
    }
    for m in &mut game.party {
        if m.guard_frames > 0. {
            m.guard_frames -= 1.;
        }
    }
    for (i, to, k, forced) in warps {
        let m = &mut game.party[i];
        let from = m.follower.position;
        m.follower.position = to;
        m.guard_frames = player::party_warp::GUARD;
        let name = m.kind.name;
        game.event(
            serde_json::json!({"event":"party_warp","tick":tick,"member":name,
            "from":from,"to":to,"point":k,"forced":forced}),
        );
    }
}
