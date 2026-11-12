//! The ledge hang, `YS::ACTION_HANG` (physics action 2), translated from the
//! KH2FM executable (Steam build 15194255).
//!
//! The jump's update (FUN_1403cb680) tries the hang first, for a player-type
//! object with an ANB range 0–2 active, once the arc is past its rise by 6
//! ticks (15 for a plain fall). FUN_14040ea20 then looks for a ledge: a
//! polygon edge with attribute bit 10 (FUN_140184e30) near a point the PRTY
//! record's hang height above the feet, inside a box the SSTM hang ranges
//! give, high enough above the floor, close enough sideways and with room for
//! the body hanging off it. It snaps the facing and the feet and enters
//! action 2, whose enter (FUN_14040efa0) plays motion 7 and starts camera
//! mode 6. The hang's update (FUN_14040ee70) climbs on the stick pushed up
//! (motion 8, then a fall), and lets go when the ledge's mesh is switched
//! off; a Jump press lets go too (FUN_1403d6fc0 → the action's slot +0x48,
//! FUN_14040ef40).
//!
//! Everything here is in the executable's space (Y down); the controller
//! converts at the edges.

use crate::Vec3;
use crate::actor_physics::Arc;

/// Motion 7: hanging from the ledge (FUN_14040efa0).
pub const HANG_MOTION: u16 = 7;
/// Motion 8: the climb up (FUN_14040ee70).
pub const CLIMB_MOTION: u16 = 8;
/// Motion 4 (FALL), which the climb queues and the let-go starts.
pub const FALL_MOTION: u16 = 4;
/// The let-go's FALL blend (`DAT_140623bc4`, FUN_14040ef40).
pub const LET_GO_BLEND: f32 = 16.;
/// FUN_1403cb680: the hang is tried once the arc's time is past its rise by
/// this (`DAT_140623b9c`) …
pub const AFTER_RISE: f32 = 6.;
/// … or past this with no rise, a plain fall (`DAT_140623bc0`).
pub const AFTER_FALL: f32 = 15.;
/// FUN_1403ba3b0: the body fits at the hang point when a still solve there
/// ends nearer than this (`DAT_140623b98`).
pub const FIT_TOLERANCE: f32 = 5.;

/// The numbers FUN_14040ea20 reads: the object's PRTY record (obj+0x148)
/// and the SSTM block (`DAT_142ae5760`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reach {
    /// PRTY record +0x10 (word 4): the hang point's height above the feet,
    /// and how far below the ledge the feet hang.
    pub height: f32,
    /// PRTY record +0x14 (word 5): the least height of the ledge above the
    /// floor; 0 turns the hang off.
    pub margin: f32,
    /// SSTM +0x08: the search box reaches this far above the hang point …
    pub above: f32,
    /// SSTM +0x0c: … this far below it …
    pub below: f32,
    /// SSTM +0x10: … and this plus the body radius sideways.
    pub side: f32,
}

/// A ledge as FUN_140184e30 returns it (engine space).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ledge {
    /// The nearest point on the edge.
    pub point: Vec3,
    /// The edge's corners in polygon order.
    pub from: Vec3,
    pub to: Vec3,
    /// The polygon (obj+0xdb0).
    pub polygon: u16,
}

/// The walk collision as the hang sees it (engine space).
pub trait Ledges {
    /// FUN_140170a60 → FUN_140184e30: the best ledge edge in `bx` (min x y
    /// z, max x y z) for `point` and the facing `facing`.
    fn ledge(&self, point: Vec3, bx: [f32; 6], facing: Vec3) -> Option<Ledge>;
    /// FUN_1403b87e0 as FUN_14040ea20 uses it: the floor height the last
    /// solve found (obj+0x738), or None when its floor ray missed
    /// (obj+0x744 bit 1), which skips the height test.
    fn floor_below(&self) -> Option<f32>;
    /// FUN_1403ba3b0: a still solve of the body with its feet at `feet`
    /// ends within `FIT_TOLERANCE` of it.
    fn fits(&self, feet: Vec3) -> bool;
    /// The body radius (obj+0x6f0).
    fn body_radius(&self) -> f32;
    /// FUN_140171480: the polygon's mesh is still switched on.
    fn polygon_live(&self, polygon: u16) -> bool;
}

/// Where FUN_14040ea20 puts the hanging object.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grip {
    /// The feet (FUN_1403b64d0).
    pub feet: Vec3,
    /// The facing (FUN_1403b6420), toward the ledge.
    pub facing: Vec3,
    pub polygon: u16,
}

/// FUN_1403cb680's time test before it calls FUN_14040ea20.
pub fn arc_allows(arc: &Arc) -> bool {
    let after = if arc.rise != 0. {
        arc.rise + AFTER_RISE
    } else {
        AFTER_FALL
    };
    after < arc.t
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// FUN_14040ea20 from the feet `feet` and facing `facing` (obj+0x670 and
/// +0x680, the object not carried). Obj+0x124 bit 14 (set only by
/// FUN_1401cb6c0, Chicken Little's limit) is the caller's.
pub fn find(feet: Vec3, facing: Vec3, reach: &Reach, w: &dyn Ledges) -> Option<Grip> {
    if reach.margin == 0. {
        return None;
    }
    let radius = w.body_radius();
    let side = reach.side + radius;
    let point = [feet[0], feet[1] - reach.height, feet[2]];
    // FUN_140184940.
    let bx = [
        point[0] - side,
        point[1] - reach.above,
        point[2] - side,
        point[0] + side,
        point[1] + reach.below,
        point[2] + side,
    ];
    let ledge = w.ledge(point, bx, facing)?;
    if !(bx[1] <= ledge.point[1] && ledge.point[1] <= bx[4]) {
        return None;
    }
    if let Some(floor) = w.floor_below()
        && floor - ledge.point[1] < reach.margin
    {
        return None;
    }
    // FUN_140140f50: the flat distance to the edge, within the side reach.
    let d = sub(ledge.point, point);
    if d[0].hypot(d[2]) > side {
        return None;
    }
    // FUN_140142080 on the flat edge direction; the facing is its left
    // normal, (−z, 0, x).
    let e = sub(ledge.to, ledge.from);
    let l = e[0].hypot(e[2]);
    let (ex, ez) = if l != 0. {
        (e[0] / l, e[2] / l)
    } else {
        (0., 0.)
    };
    let facing = [-ez, 0., ex];
    // The feet: one body radius back from the edge, the hang height below.
    let target = [
        ledge.point[0] - facing[0] * radius,
        ledge.point[1] + reach.height,
        ledge.point[2] - facing[2] * radius,
    ];
    w.fits(target).then_some(Grip {
        feet: target,
        facing,
        polygon: ledge.polygon,
    })
}

/// What the hang's update (FUN_14040ee70) does this tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// Keep hanging.
    Hang,
    /// Motion 8 starts with FALL queued behind it, and camera mode 6 ends
    /// (the action's leave, FUN_14040ef20).
    Climb,
    /// The action's slot +0x48 (FUN_14040ef40): a fall from here, FALL
    /// blended over 16.
    LetGo,
}

/// FUN_14040ee70 with FUN_1403d6fc0's Jump branch before it. `stick_up` is
/// the move request's +0x14 < 0, which FUN_1403a8fa0 sets for action 2 when
/// the stick has a magnitude and points up (pad +0xb54 < 0); FUN_1403a89a0
/// clears the request, and FUN_1403d6fc0 takes no Jump, unless an ANB range
/// 0–2 holds (`actionable`).
pub fn hold(actionable: bool, stick_up: bool, jump: bool, live: bool) -> Hold {
    if actionable && jump {
        Hold::LetGo
    } else if actionable && stick_up {
        Hold::Climb
    } else if !live {
        Hold::LetGo
    } else {
        Hold::Hang
    }
}

/// FUN_14040edf0 at the climb's end: the fall's flat take-off velocity, the
/// last tick's displacement (obj+0xa38) flattened and given its full
/// length (FUN_1403cbb00 with height 0).
pub fn climb_exit_velocity(last: Vec3) -> [f32; 2] {
    let len = (last[0] * last[0] + last[1] * last[1] + last[2] * last[2]).sqrt();
    let flat = last[0].hypot(last[2]);
    if len == 0. || flat == 0. {
        return [0.; 2];
    }
    [last[0] / flat * len, last[2] / flat * len]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ledge strip edge along +x at y = −1000, z = −850 over a floor at
    /// y = −95; the body fits anywhere with z ≤ −940.
    struct Strip {
        floor: Option<f32>,
        live: bool,
    }

    impl Ledges for Strip {
        fn ledge(&self, point: Vec3, bx: [f32; 6], _facing: Vec3) -> Option<Ledge> {
            let p = [point[0], -1000., -850.];
            (bx[0] <= p[0] && p[0] <= bx[3] && bx[2] <= p[2] && p[2] <= bx[5]).then_some(Ledge {
                point: p,
                from: [0., -1000., -850.],
                to: [600., -1000., -850.],
                polygon: 9,
            })
        }
        fn floor_below(&self) -> Option<f32> {
            self.floor
        }
        fn fits(&self, feet: Vec3) -> bool {
            feet[2] <= -940. + 0.01
        }
        fn body_radius(&self) -> f32 {
            90.
        }
        fn polygon_live(&self, _: u16) -> bool {
            self.live
        }
    }

    const SORA: Reach = Reach {
        height: 150.,
        margin: 210.,
        above: 30.,
        below: 60.,
        side: 20.,
    };

    #[test]
    fn the_hang_waits_past_the_rise() {
        let jump = Arc {
            t: 36.,
            rise: 30.1,
            ..Arc::default()
        };
        assert!(!arc_allows(&jump));
        assert!(arc_allows(&Arc { t: 36.2, ..jump }));
        let fall = Arc {
            t: 15.,
            ..Arc::default()
        };
        assert!(!arc_allows(&fall));
        assert!(arc_allows(&Arc { t: 15.5, ..fall }));
    }

    #[test]
    fn the_grip_hangs_one_radius_out_and_the_hang_height_below() {
        let w = Strip {
            floor: Some(-95.),
            live: true,
        };
        // Feet 120 below the ledge, 60 out: the ledge is in the box.
        let g = find([300., -880., -910.], [0., 0., 1.], &SORA, &w).expect("grip");
        assert_eq!(g.feet, [300., -850., -940.]);
        assert_eq!(g.facing, [-0., 0., 1.]);
        assert_eq!(g.polygon, 9);
    }

    #[test]
    fn the_ledge_must_sit_in_the_height_window_above_a_deep_floor() {
        let w = Strip {
            floor: Some(-95.),
            live: true,
        };
        // 200 below the ledge: past the window's 150 + 30.
        assert_eq!(find([300., -800., -910.], [0., 0., 1.], &SORA, &w), None);
        // 80 below it: short of 150 − 60.
        assert_eq!(find([300., -920., -910.], [0., 0., 1.], &SORA, &w), None);
        // A floor 200 under the ledge is less than the margin of 210.
        let shallow = Strip {
            floor: Some(-800.),
            live: true,
        };
        assert_eq!(
            find([300., -880., -910.], [0., 0., 1.], &SORA, &shallow),
            None
        );
        // With the floor ray missed the height test is skipped.
        let none = Strip {
            floor: None,
            live: true,
        };
        assert!(find([300., -880., -910.], [0., 0., 1.], &SORA, &none).is_some());
        // A margin of 0 turns the hang off.
        let off = Reach { margin: 0., ..SORA };
        assert_eq!(find([300., -880., -910.], [0., 0., 1.], &off, &w), None);
    }

    #[test]
    fn the_hold_climbs_on_the_stick_and_lets_go_on_jump_or_a_dead_ledge() {
        assert_eq!(hold(true, false, false, true), Hold::Hang);
        assert_eq!(hold(true, true, false, true), Hold::Climb);
        assert_eq!(hold(true, true, true, true), Hold::LetGo);
        assert_eq!(hold(false, true, true, true), Hold::Hang);
        assert_eq!(hold(false, false, false, false), Hold::LetGo);
    }

    #[test]
    fn the_climb_ends_in_a_fall_at_the_last_speed() {
        let v = climb_exit_velocity([3., -4., 0.]);
        assert!((v[0] - 5.).abs() < 1e-6 && v[1] == 0.);
        assert_eq!(climb_exit_velocity([0., -4., 0.]), [0.; 2]);
    }
}
