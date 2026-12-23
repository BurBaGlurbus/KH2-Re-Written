//! Host API 1.7 `players`: other players' Soras for a mod that plays with
//! other games. The field hands the mod its own Sora's state as bytes
//! (`player_state`); the mod sends them to the other games, which hand them
//! back (`other_show`) and the field shows each as another Sora in the room,
//! as Kingdom Hearts: Connected's joiner shows the host's. What the mod asks
//! is held here for the field; the field writes back where each one stands.
//! On the world map the same holds for the Gummi ships (`ship_state`,
//! `other_ship`). [rewrite design: the original has no mods]

use std::sync::Mutex;

/// The other players' places: slots 1 to 3 (0 is the game's own Sora).
pub const SLOTS: usize = 4;
/// The most bytes a state may have.
pub const STATE_BYTES: usize = 2048;
/// The most bytes of a room's enemies (`enemies_state`).
pub const ENEMY_BYTES: usize = 7168;

/// What a mod asked about the host's enemies, in the order it did.
#[derive(Clone, Debug, PartialEq)]
pub enum EnemiesAsk {
    /// Another game's enemies (`enemies_state`'s bytes from the host's
    /// game), stamped with its tick: this game shows them in place of its
    /// own, and tests their attacks on the Sora that game calls `me`.
    Show { me: u8, tick: u32, bytes: Vec<u8> },
    /// This game runs its own enemies again.
    Hide,
}

/// What a mod asked about another player.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// A state of another player's Sora (`player_state`'s bytes from their
    /// game), stamped with their game's tick.
    Show { slot: u8, tick: u32, state: Vec<u8> },
    /// That player's Sora leaves the room.
    Hide { slot: u8 },
    /// Another player's Gummi ship on the world map: where it is, which way
    /// it faces, stamped with their game's tick.
    Ship { slot: u8, tick: u32, at: [f32; 4] },
    /// That player's ship leaves the world map.
    HideShip { slot: u8 },
}

/// Where the field or the world map shows another player: position, yaw,
/// the top of his body (for a name over him), and his place on the screen
/// in the HUD's canvas (x, y; off screen when behind the camera).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shown {
    pub at: [f32; 3],
    pub yaw: f32,
    pub top: f32,
    pub screen: Option<[f32; 2]>,
}

/// Host API 1.10 (`other_pose`): another player's Sora drawn in a pose the
/// mod gives (each bone in his root's space, as `player_bones` gives this
/// game's), in place of his motion's, until it is taken away.
#[derive(Clone, Debug, PartialEq)]
pub struct Pose {
    pub bones: std::sync::Arc<Vec<[f32; 16]>>,
    /// His Keyblades are not drawn while he is posed.
    pub hide_weapon: bool,
}

struct State {
    asks: Vec<Ask>,
    /// The game's own Sora this tick (`player_state`), and its ship.
    mine: Option<Vec<u8>>,
    ship: Option<[f32; 4]>,
    shown: [Option<Shown>; SLOTS],
    /// Where the party gauge showing each other player stands on the HUD
    /// canvas (its ring's centre and radius).
    gauges: [Option<[f32; 3]>; SLOTS],
    /// The mods stopped: the field takes every other Sora away.
    cleared: bool,
    /// The room's enemies this tick (`enemies_state`), and what was asked
    /// about another game's.
    enemies: Option<Vec<u8>>,
    enemies_asks: Vec<EnemiesAsk>,
    /// This game's seat in the party (0 the host), as its mod gives it.
    seat: Option<u8>,
    /// Each seat's HUD face as the field draws it (`set_face`).
    faces: [Option<std::sync::Arc<Vec<u8>>>; SLOTS],
    /// The pose each other player is drawn in (`other_pose`).
    poses: [Option<Pose>; SLOTS],
    /// Host API 1.20 (`other_body`): the players whose body the game does
    /// not draw (a mod draws them).
    unseen: [bool; SLOTS],
    /// Host API 1.21 (`players_fall_waits`).
    fall_waits: bool,
}

static STATE: Mutex<State> = Mutex::new(State {
    asks: Vec::new(),
    mine: None,
    ship: None,
    shown: [None; SLOTS],
    gauges: [None; SLOTS],
    cleared: false,
    enemies: None,
    enemies_asks: Vec::new(),
    seat: None,
    faces: [const { None }; SLOTS],
    poses: [const { None }; SLOTS],
    unseen: [false; SLOTS],
    fall_waits: false,
});

/// The mod that last changed what is shown here or the duel (its
/// `Host::owner`; 0 none). The state is one for every mod (the last call
/// wins); when the mod that last changed it stops, it is cleared.
static OWNER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The mod `owner` changed the other players or the duel.
pub fn touch(owner: u64) {
    OWNER.store(owner, std::sync::atomic::Ordering::Relaxed);
}

/// The mod that last changed them (0: none since the last reset).
pub fn owner() -> u64 {
    OWNER.load(std::sync::atomic::Ordering::Relaxed)
}

fn with<T>(f: impl FnOnce(&mut State) -> T) -> Option<T> {
    STATE.lock().ok().map(|mut g| f(&mut g))
}

/// A mod's ask, for the field (or the world map) to take.
pub fn ask(a: Ask) {
    with(|s| {
        // A long stay off the field must not pile them up: the newest few.
        if s.asks.len() >= 256 {
            s.asks.drain(..128);
        }
        s.asks.push(a);
    });
}

/// The part showing other players takes what was asked, and whether the
/// mods stopped since.
pub fn take() -> (Vec<Ask>, bool) {
    with(|s| (std::mem::take(&mut s.asks), std::mem::take(&mut s.cleared))).unwrap_or_default()
}

/// Host API 1.14 (`players_version`): the version of the bytes this game
/// exchanges with other games (`player_state`, `enemies_state`,
/// `duel_hits`), 0 until the game says it.
static VERSION: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

/// The game: the formats of a Sora's state, a room's enemies and a duel's
/// hits, as its own code tags them.
pub fn set_version(player: u8, enemies: u8, duel: u8) {
    let v = i32::from(player) << 16 | i32::from(enemies) << 8 | i32::from(duel);
    VERSION.store(v, std::sync::atomic::Ordering::Relaxed);
}

pub fn version() -> i32 {
    VERSION.load(std::sync::atomic::Ordering::Relaxed)
}

/// The field: the game's own Sora as `player_state` gives it (None off the
/// field).
pub fn set_mine(state: Option<Vec<u8>>) {
    with(|s| s.mine = state);
}

pub fn mine() -> Option<Vec<u8>> {
    with(|s| s.mine.clone()).flatten()
}

/// The world map: the game's own ship (x, y, z, yaw; None off the map).
pub fn set_ship(at: Option<[f32; 4]>) {
    with(|s| s.ship = at);
}

pub fn ship() -> Option<[f32; 4]> {
    with(|s| s.ship).flatten()
}

/// Where another player is shown (None: not shown).
pub fn set_shown(slot: u8, shown: Option<Shown>) {
    with(|s| {
        if let Some(v) = s.shown.get_mut(usize::from(slot)) {
            *v = shown;
        }
    });
}

/// The field's HUD: where the party gauge showing another player stands
/// (None: no gauge shows him).
pub fn set_gauge(slot: u8, at: Option<[f32; 3]>) {
    with(|s| {
        if let Some(v) = s.gauges.get_mut(usize::from(slot)) {
            *v = at;
        }
    });
}

pub fn gauge(slot: u8) -> Option<[f32; 3]> {
    with(|s| s.gauges.get(usize::from(slot)).copied().flatten()).flatten()
}

pub fn shown(slot: u8) -> Option<Shown> {
    with(|s| s.shown.get(usize::from(slot)).copied().flatten()).flatten()
}

/// The field: the room's enemies as `enemies_state` gives them (None off
/// the field, or while it shows another game's).
pub fn set_enemies(bytes: Option<Vec<u8>>) {
    with(|s| s.enemies = bytes);
}

pub fn enemies() -> Option<Vec<u8>> {
    with(|s| s.enemies.clone()).flatten()
}

/// A mod's ask about another game's enemies. (Each message counts: late
/// ones fill in what is shown, and parts of one come one by one.)
pub fn ask_enemies(a: EnemiesAsk) {
    with(|s| {
        if a == EnemiesAsk::Hide {
            s.enemies_asks.clear();
        }
        // As with `ask`: a long stay off the field leaves the newest few.
        if s.enemies_asks.len() >= 256 {
            s.enemies_asks.drain(..128);
        }
        s.enemies_asks.push(a);
    });
}

/// The field takes what was asked about another game's enemies.
pub fn take_enemies() -> Vec<EnemiesAsk> {
    with(|s| std::mem::take(&mut s.enemies_asks)).unwrap_or_default()
}

/// This game's seat in the party (`players_seat`; None out of one).
pub fn set_seat(seat: Option<u8>) {
    with(|s| s.seat = seat);
}

pub fn seat() -> Option<u8> {
    with(|s| s.seat).flatten()
}

/// What a face picture is laid out as (`players_face`'s fifth byte).
pub const FACE_SHEET: u8 = 0;
pub const FACE_WHOLE: u8 = 1;

/// A seat's HUD face as the field draws it, for a mod's own screens
/// (`players_face`): width and height (u16 each), its layout (`FACE_SHEET`:
/// in Sora's face sheet's places, `FACE_WHOLE`: one picture), a zero, then
/// straight RGBA. The field sets it when it has read the seats' faces; it
/// outlives a mod's restart.
pub fn set_face(seat: u8, face: Option<std::sync::Arc<Vec<u8>>>) {
    with(|s| {
        if let Some(f) = s.faces.get_mut(usize::from(seat)) {
            *f = face;
        }
    });
}

pub fn face(seat: u8) -> Option<std::sync::Arc<Vec<u8>>> {
    with(|s| s.faces.get(usize::from(seat)).cloned().flatten()).flatten()
}

/// Host API 1.10: draws another player in this pose (None: his motion's
/// again).
pub fn set_pose(slot: u8, pose: Option<Pose>) {
    with(|s| {
        if let Some(p) = s.poses.get_mut(usize::from(slot)) {
            *p = pose;
        }
    });
}

pub fn pose(slot: u8) -> Option<Pose> {
    with(|s| s.poses.get(usize::from(slot)).cloned().flatten()).flatten()
}

/// Host API 1.20: whether the game draws another player's body and
/// Keyblade (a mod that hides them draws him itself).
pub fn set_body_hidden(slot: u8, hidden: bool) {
    with(|s| {
        if let Some(u) = s.unseen.get_mut(usize::from(slot)) {
            *u = hidden;
        }
    });
}

pub fn body_hidden(slot: u8) -> bool {
    with(|s| s.unseen.get(usize::from(slot)).copied()).flatten() == Some(true)
}

/// Host API 1.21: while another player of the party stands somewhere he will
/// be taken to, a fallen Sora waits where he lies: no game over.
pub fn set_fall_waits(on: bool) {
    with(|s| s.fall_waits = on);
}

pub fn fall_waits() -> bool {
    with(|s| s.fall_waits) == Some(true)
}

/// The mods stopped (or were reloaded).
pub fn reset() {
    touch(0);
    with(|s| {
        s.asks.clear();
        s.mine = None;
        s.ship = None;
        s.shown = [None; SLOTS];
        s.gauges = [None; SLOTS];
        s.cleared = true;
        s.enemies = None;
        s.enemies_asks = vec![EnemiesAsk::Hide];
        s.seat = None;
        s.poses = [const { None }; SLOTS];
        s.unseen = [false; SLOTS];
        s.fall_waits = false;
    });
}
