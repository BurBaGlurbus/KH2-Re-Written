//! Sora held by a captor's capture (`obj_motion_capture`, FUN_1403c6cc0):
//! two steps of the executable that only a captured motion reaches.
//!
//! - **The land motion.** On landing, FUN_1403cb940 plays the land motion a
//!   script set (`obj_set_land_motion`, obj+0x11c) when it is not 5, through
//!   FUN_1403c7190. While a capture holds him that call takes the slot from
//!   the captor's motion set (obj+0x2b8, which FUN_1403c6cc0 wrote), not his
//!   own. M_EX770's Snag sets 254 after its capture 253 and jump.
//! - **Motion range 20.** FUN_14040d810 case 0x14 offers the range's command
//!   on Sora's manager record 1 (FUN_1403b25c0, record priority 1) each tick
//!   it holds. For the leader with +0x18c bit 14 (a captured motion plays,
//!   FUN_1403c8a40) its target is the partner (+0x2b0, the captor), group 0
//!   for a range with fewer than two parameters or its second one. The search
//!   shows record 1 at 0xcb in a mode the press takes (FUN_1403b2340 →
//!   FUN_1403b22d0 → FUN_1403d7f30), and the request reaches the captor's
//!   trigger 11 (FUN_1403aa370 → FUN_1403b5fa0).
//!
//! That is how Triangle takes M_EX770's Sparkle Ray (28): capture 253's range
//! 25 only shows it, in mode 7, while Sora is in the air; capture 254, the
//! land motion, offers it on record 1.
//!
//! The room's `Clip::windows` keep a range's first parameter only, so the
//! offer's group is 0 (capture 254's range is `[28, 0]`). Range 20 on Sora's
//! own motions (Limit Form's sets hold some) is left to the paths that
//! already take them; only captured motions are read here.
use super::*;
use player::reaction_command as rc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Held {
    /// The land motion a captor's script set: (its object, the slot).
    land: Option<(u32, i32)>,
    /// A captured motion played at the end of the last tick.
    held: bool,
}

static HELD: std::sync::Mutex<Held> = std::sync::Mutex::new(Held {
    land: None,
    held: false,
});

fn state() -> std::sync::MutexGuard<'static, Held> {
    HELD.lock().unwrap_or_else(|e| e.into_inner())
}

/// A captor's script started Sora's fall with this land motion
/// (`boss::requests`); 5 (his own land) and -1 (none) leave the land as it is.
pub fn set_land(object: u32, land: i32) {
    state().land = custom_land(land).then_some((object, land));
}

fn custom_land(land: i32) -> bool {
    land >= 0 && land != 5
}

/// What to play on landing: the land slot, when a capture held Sora up to
/// this tick's touch-down.
fn land_due(s: &mut Held, landed: bool) -> Option<(u32, i32)> {
    if landed && s.held {
        s.land.take()
    } else {
        None
    }
}

/// What FUN_1403cb940 queues behind the land motion: FUN_1403c8310(ctl, 0,
/// 0, 0, 0), motion 0 with no blend. The queue entry's flag (+0x70) is 0, so
/// when the land motion ends FUN_1403c6740 plays it through FUN_1403c88c0 →
/// FUN_1403c8cd0, which takes the slot from Sora's own sets (ctl+8, then
/// ctl+0) and clears the captor's set (ctl+0x160): his own idle, not the
/// captor's motion 0.
const AFTER_LAND: [(usize, f32); 1] = [(0, 0.)];

/// After Sora's tick: on touching down while a capture held him, the
/// script's land motion plays from the captor's set (FUN_1403cb940 →
/// FUN_1403c7190), with his own motion 0 queued behind it. A land motion
/// left over once no capture holds him is dropped.
pub fn after_tick(game: &mut Game, landed: bool) {
    let due = land_due(&mut state(), landed);
    if let Some((object, slot)) = due {
        super::boss::play_on_sora(game, object, &[(slot, 0.)], &AFTER_LAND);
        let tick = game.tick;
        game.event(serde_json::json!({"event":"capture_land","tick":tick,
            "object":object,"slot":slot}));
    }
    let held = captured(game);
    let mut s = state();
    s.held = held;
    if !held {
        s.land = None;
    }
}

/// Sora's motion is a captured one (+0x18c bit 14).
fn captured(game: &Game) -> bool {
    super::boss::is_capture_clip(game.sora.player.motion_id(&game.clips))
}

/// Record 1 from Sora's captured motion: range 20's command, aimed at the
/// captor (the partner, +0x2b0; the room's Sora is the leader). The caller
/// passes the reaction state's captor, as that state is held apart while
/// the search runs.
pub fn offer(game: &Game, captor: Option<u32>) -> Option<(u16, rc::Target)> {
    if !captured(game) {
        return None;
    }
    let command = game.sora.player.offered_command(&game.clips)?;
    let owner = captor?;
    Some((
        command,
        rc::Target {
            owner,
            ..Default::default()
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct World(HashMap<u16, rc::Row>);
    impl rc::Env for World {
        fn row(&self, id: u16) -> Option<rc::Row> {
            self.0.get(&id).copied()
        }
        fn offered(&self, _: &rc::Shape) -> bool {
            false
        }
    }

    fn sparkle_ray() -> rc::Row {
        rc::Row {
            id: 28,
            exec: 28,
            argument: 28,
            flags: 0xb917,
            facing_cos: -1.,
            target_cos: -1.,
            priority: 100,
            mark: 5,
            ..Default::default()
        }
    }

    fn inputs() -> rc::Inputs {
        rc::Inputs {
            sora: rc::Sora {
                centre: [0., 85., 0.],
                radius: 35.,
                height: 55.,
                battle: true,
                class: 1,
                leader: true,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    fn press(inputs: &rc::Inputs) -> (rc::Offer, Option<rc::Press>) {
        let w = World([(28, sparkle_ray())].into());
        let mut seed = 1;
        let o = rc::search(&w, inputs, &mut seed).expect("an offer");
        let mut slot = rc::Slot::default();
        slot.update(&w, Some(o), rc::SlotState::default());
        let row = sparkle_ray();
        let p = rc::press(&mut slot, rc::Manager::default(), true, Some(&row), |_| {
            true
        });
        (o, p)
    }

    #[test]
    fn range_25_shows_sparkle_ray_in_mode_7_and_the_press_ignores_it() {
        let mut i = inputs();
        i.sora.partner = Some((28, 9));
        let (o, p) = press(&i);
        assert_eq!(
            (o.candidate.source, o.candidate.mode),
            (rc::Source::Partner, rc::MODE_PARTNER)
        );
        assert_eq!(p, Some(rc::Press::Ignored));
    }

    #[test]
    fn range_20_offers_it_on_record_1_and_the_press_takes_it_for_the_captor() {
        let mut i = inputs();
        i.offered = Some((
            28,
            rc::Target {
                owner: 9,
                ..Default::default()
            },
        ));
        let (o, p) = press(&i);
        assert_eq!(o.candidate.source, rc::Source::Offered);
        assert_eq!(o.priority, rc::OFFERED);
        assert!(o.candidate.mode < 4);
        assert_eq!(o.candidate.target.owner, 9);
        assert!(matches!(p, Some(rc::Press::Taken { command: 28, .. })));
    }

    #[test]
    fn the_land_slot_plays_only_after_a_capture_held_sora() {
        let mut s = Held::default();
        assert!(!custom_land(5) && !custom_land(-1) && custom_land(254));
        s.land = Some((1469, 254));
        assert_eq!(land_due(&mut s, true), None, "no capture held him");
        s.held = true;
        assert_eq!(land_due(&mut s, false), None, "still in the air");
        assert_eq!(land_due(&mut s, true), Some((1469, 254)));
        assert_eq!(s.land, None, "played once");
    }
}
