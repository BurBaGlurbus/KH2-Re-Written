//! Host API 1.6 `session`: what a mod that plays with other players asks
//! of the game as a whole, held here for the part that carries it out
//! (the title, the world map, the field): starting from the title, going
//! where another player went, and whether F3 opens the debug menu.
//! [rewrite design: the original has no mods]

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Where a mod asked the game to go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Travel {
    /// A field area: world, area and entrance numbers as the save holds
    /// them, and the map, battle and event programs to enter it by (host API
    /// 1.21 `travel_program`; -1: the story's own).
    Area {
        world: u8,
        area: u8,
        entrance: u8,
        programs: [i16; 3],
    },
    /// The world map (from a field, as its World Map choice goes).
    WorldMap,
}

static TITLE_CONTINUE: AtomicBool = AtomicBool::new(false);
static DEBUG_MENU_LOCKED: AtomicBool = AtomicBool::new(false);
/// The mod that locked the debug menu (its `Host::owner`; 0 none): the lock
/// goes when that mod stops, so one that trapped does not leave it locked.
static DEBUG_MENU_OWNER: AtomicU64 = AtomicU64::new(0);
static TRAVEL: Mutex<Option<Travel>> = Mutex::new(None);
/// The story's own programs, whatever they are.
pub const OWN_PROGRAMS: [i16; 3] = [-1; 3];

/// A place in the field: world, area and entrance, and the programs its
/// scripts ran under.
type Here = ((u8, u8, u8), [i16; 3]);
/// Where the field is (host API 1.7 `area_entrance`, 1.21 `area_programs`).
static HERE: Mutex<Option<Here>> = Mutex::new(None);

/// The field: where it is, the entrance it came in by and its programs (None
/// off the field).
pub fn set_here(here: Option<Here>) {
    if let Ok(mut g) = HERE.lock() {
        *g = here;
    }
}

pub fn here() -> Option<(u8, u8, u8)> {
    HERE.lock().ok().and_then(|g| *g).map(|(place, _)| place)
}

/// The map, battle and event programs of the room the field is in.
pub fn here_programs() -> Option<[i16; 3]> {
    HERE.lock().ok().and_then(|g| *g).map(|(_, p)| p)
}

/// Whether a mod may ask for this place: the game's worlds and every made
/// world there is (numbered from `GAME_COUNT` up, as `world_find` gives
/// them). Numbers below 0x20 were always taken (1.6), so they still are.
#[cfg(feature = "runtime")]
pub fn place(world: i32, area: i32, entrance: i32) -> Option<(u8, u8, u8)> {
    let world = u8::try_from(world).ok()?;
    let area = u8::try_from(area).ok().filter(|&a| a != 0xff)?;
    let entrance = u8::try_from(entrance).ok()?;
    (world < 0x20 || usize::from(world) < data::worlds::count()).then_some((world, area, entrance))
}

/// `title_continue`: the title leaves as its Continue does.
pub fn ask_title_continue() {
    TITLE_CONTINUE.store(true, Ordering::Relaxed);
}

/// The title takes the ask, once.
pub fn take_title_continue() -> bool {
    TITLE_CONTINUE.swap(false, Ordering::Relaxed)
}

/// `debug_menu_allow`, from the mod `owner`: the last call of any mod
/// wins, and a lock is its caller's.
pub fn allow_debug_menu(owner: u64, on: bool) {
    DEBUG_MENU_LOCKED.store(!on, Ordering::Relaxed);
    DEBUG_MENU_OWNER.store(if on { 0 } else { owner }, Ordering::Relaxed);
}

/// The mod `owner` stopped (a trap, its time, its memory): a debug menu it
/// locked opens again. Other mods' asks stay.
pub fn stopped(owner: u64) {
    if DEBUG_MENU_OWNER
        .compare_exchange(owner, 0, Ordering::Relaxed, Ordering::Relaxed)
        .is_ok()
    {
        DEBUG_MENU_LOCKED.store(false, Ordering::Relaxed);
    }
}

/// F3 opens the debug menu (no mod has locked it).
pub fn debug_menu_allowed() -> bool {
    !DEBUG_MENU_LOCKED.load(Ordering::Relaxed)
}

/// `travel` / `travel_world_map`: the last ask wins.
pub fn ask_travel(t: Travel) {
    if let Ok(mut g) = TRAVEL.lock() {
        *g = Some(t);
    }
}

/// `travel_cancel`: an ask not taken yet is no more.
pub fn cancel_travel() {
    if let Ok(mut g) = TRAVEL.lock() {
        *g = None;
    }
}

/// Whether the field plays the story (host API 1.21 `story_on`).
static STORY: AtomicBool = AtomicBool::new(false);

pub fn set_story(on: bool) {
    STORY.store(on, Ordering::Relaxed);
}

pub fn story() -> bool {
    STORY.load(Ordering::Relaxed)
}

/// The part that can go there takes the ask.
pub fn take_travel(can: impl FnOnce(&Travel) -> bool) -> Option<Travel> {
    let mut g = TRAVEL.lock().ok()?;
    if g.as_ref().is_some_and(can) {
        g.take()
    } else {
        None
    }
}

/// The mods stopped (or were reloaded): nothing they asked holds.
pub fn reset() {
    TITLE_CONTINUE.store(false, Ordering::Relaxed);
    DEBUG_MENU_LOCKED.store(false, Ordering::Relaxed);
    DEBUG_MENU_OWNER.store(0, Ordering::Relaxed);
    cancel_travel();
}
