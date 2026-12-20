//! [Test aid] A chained story run's world map (`KH2RW_WM_AUTOPLAY_LAND`
//! with `KH2RW_CHAIN=1`): what a player does on the map to reach the next
//! story step's world, pressed through the map's own menus.
//!
//! Once the arrival scenes are over, the cursor is put beside the place to
//! use (logged as scripted, the flight there stood in for): the story
//! world's symbol when it offers landing, else the first drawn Gummi route
//! (the game opens the next worlds only through a cleared route). Then
//! Triangle opens its menu and Cross takes the first row. Through the Gummi
//! menu, the result, its notices and hand-out Cross is pressed; the
//! after-clear list goes down to World Map. The flight itself is the gummi
//! part's own autoplay.

use super::*;

/// Ticks after the scenes before the cursor is placed, then the presses.
const PLACE_AFTER: u64 = 30;
const OPEN_AT: u64 = 30;
const DECIDE_AT: u64 = 150;
/// The Gummi screens' presses: one every this many ticks.
const GUMMI_EVERY: u64 = 40;

/// The aid's state on one map.
#[derive(Default)]
pub(super) struct StoryAid {
    /// The next story step's world (`launch::story_landing`).
    pub world: Option<u8>,
    /// When the cursor was placed.
    placed: Option<u64>,
}

impl StoryAid {
    pub fn new(world: Option<u8>) -> Self {
        Self {
            world,
            placed: None,
        }
    }
}

/// Whether the aid runs on this map.
pub(super) fn on(wm: &WorldMap) -> bool {
    wm.story.world.is_some()
}

/// The aid's buttons this tick (`controller::button` bits).
pub(super) fn input(wm: &mut WorldMap) -> u16 {
    use controller::button;
    let t = wm.tick;
    if wm.gummi.is_some()
        || wm.gummi_result.is_some()
        || wm.gummi_list.is_some()
        || wm.gummi_handout.notice.is_open()
    {
        if !t.is_multiple_of(GUMMI_EVERY) {
            return 0;
        }
        // The after-clear list: row 3, World Map.
        if let Some((list, ..)) = &wm.gummi_list
            && list.cursor < 2
        {
            return button::DOWN;
        }
        return button::CROSS;
    }
    if wm.event.is_some() || !wm.event_queue.is_empty() {
        return 0;
    }
    let since = t.saturating_sub(wm.event_ticks);
    let Some(at) = wm.story.placed else {
        if since >= PLACE_AFTER {
            place(wm);
        }
        return 0;
    };
    let after = t - at;
    if after == OPEN_AT || after == OPEN_AT + 1 {
        button::TRIANGLE
    } else if after == DECIDE_AT || after == DECIDE_AT + 1 {
        button::CROSS
    } else {
        0
    }
}

/// Puts the cursor at the reaction sphere of the story world's symbol, or
/// of the first drawn route when that symbol offers no landing.
fn place(wm: &mut WorldMap) {
    let Some(world) = wm.story.world else {
        return;
    };
    let symbol = wm
        .actors
        .iter()
        .position(|a| actor_world(a) == Some(world) && a.reacts);
    // The route whose goal's world event opens the world (op 4 on it,
    // `world_state::route_event`), else the first drawn one.
    let opens = |r: u8| {
        let (Some(t), Some(id)) = (&wm.tables, world_state::route_event(r)) else {
            return false;
        };
        t.event(id).is_some_and(|e| {
            e.script
                .iter()
                .any(|o| o.op == 4 && o.args.contains(&u32::from(world)))
        })
    };
    let routes: Vec<(u8, usize)> = wm
        .actors
        .iter()
        .enumerate()
        .filter(|(_, a)| a.drawn)
        .filter_map(|(i, a)| actor_route(a).map(|r| (r, i)))
        .collect();
    let route = routes
        .iter()
        .copied()
        .filter(|&(r, _)| opens(r))
        .min()
        .or_else(|| routes.iter().copied().min());
    let (target, what) = match (symbol, route) {
        (Some(i), _) => (i, serde_json::json!({"symbol":world})),
        (None, Some((r, i))) => (i, serde_json::json!({"route":r})),
        (None, None) => {
            wm.story.placed = Some(wm.tick);
            wm.log
                .push(serde_json::json!({"event":"story_map_aid","tick":wm.tick,
                "world":world,"placed":null}));
            return;
        }
    };
    let a = &wm.actors[target];
    let centre = a
        .shapes
        .iter()
        .find(|s| s.kind == object_collision::REACTION && s.shape == 3)
        .map_or(a.position, |s| shape_at(a, s));
    let cursor = &mut wm.actors[wm.cursor];
    cursor.position[0] = centre[0];
    cursor.position[2] = centre[2];
    wm.velocity = [0.; 2];
    wm.story.placed = Some(wm.tick);
    wm.log
        .push(serde_json::json!({"event":"story_map_aid","tick":wm.tick,
        "world":world,"placed":what,"at":centre,"scripted":true}));
}
