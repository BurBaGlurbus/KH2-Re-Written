//! [Test aid] The way round what stands between the test player and a fighter
//! (`story_fights`): a search over the room's floor by the player's own
//! collision, so it goes only where he can walk.
use bevy::math::Vec3;
use player::{Body, World};
use std::collections::{BinaryHeap, HashMap};

/// The spacing of the points looked at, how near the goal is near enough, and
/// how many points are looked at before it gives up.
const CELL: f32 = 100.;
const REACH: f32 = 170.;
const LIMIT: usize = 1500;

/// A point by its place in the grid around the start.
type Key = (i32, i32);

/// The corners of a walk from `from` to near `to`; none when no way is found.
pub fn find(world: &dyn World, body: &Body, from: Vec3, to: Vec3) -> Option<Vec<Vec3>> {
    let way = search(world, body, from, to);
    // The room keeps the last floor's slope for his next move: his own again.
    world.collide(from.to_array(), [0.; 3], false, body);
    way
}

fn search(world: &dyn World, body: &Body, from: Vec3, to: Vec3) -> Option<Vec<Vec3>> {
    let place = |k: Key, y: f32| from + Vec3::new(k.0 as f32 * CELL, y - from.y, k.1 as f32 * CELL);
    let left = |p: Vec3| (to - p).with_y(0.).length();
    // The cost so far, the height there and the point before it.
    let mut seen: HashMap<Key, (f32, f32, Key)> = HashMap::from([((0, 0), (0., from.y, (0, 0)))]);
    // (`BinaryHeap` hands out the greatest: the cost is negated, in tenths.)
    let mut open = BinaryHeap::from([(-(left(from) * 10.) as i64, (0, 0))]);
    let mut looked = 0;
    while let Some((_, at)) = open.pop() {
        let (cost, y, _) = seen[&at];
        let here = place(at, y);
        if left(here) < REACH {
            let (mut way, mut k) = (vec![here], at);
            while k != (0, 0) {
                k = seen[&k].2;
                way.push(place(k, seen[&k].1));
            }
            way.pop();
            way.reverse();
            return Some(way);
        }
        looked += 1;
        if looked > LIMIT {
            return None;
        }
        for (dx, dz) in [
            (1, 0),
            (-1, 0),
            (0, 1),
            (0, -1),
            (1, 1),
            (1, -1),
            (-1, 1),
            (-1, -1),
        ] {
            let next = (at.0 + dx, at.1 + dz);
            let step = CELL * ((dx * dx + dz * dz) as f32).sqrt();
            if seen.get(&next).is_some_and(|s| s.0 <= cost + step) {
                continue;
            }
            if let Some(y) = walk(world, body, here, place(next, y)) {
                seen.insert(next, (cost + step, y, at));
                let whole = cost + step + left(place(next, y));
                open.push((-(whole * 10.) as i64, next));
            }
        }
    }
    None
}

/// The height he comes out at when he can walk from `from` straight to `to`.
fn walk(world: &dyn World, body: &Body, from: Vec3, to: Vec3) -> Option<f32> {
    const STEPS: u8 = 6;
    let step = (to - from).with_y(0.) / f32::from(STEPS);
    let mut at = from;
    for _ in 0..STEPS {
        let moved = world.collide(at.to_array(), step.to_array(), false, body);
        if !moved.on_floor {
            return None;
        }
        at = Vec3::from_array(moved.position);
    }
    ((at - to).with_y(0.).length() < 12.).then_some(at.y)
}
