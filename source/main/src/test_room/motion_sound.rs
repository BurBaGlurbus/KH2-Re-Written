//! Sounds that belong to an object: its motion-sound slots and its voice.
//!
//! **Slots** (FUN_1403c8280 / FUN_1403c73c0): the motion controller
//! (obj+0x158) keeps eight (request, id) slots at +0x16c. A frame trigger 8
//! whose id (p0 × 1000 + p1, before any bank swap) is still live in one of the
//! object's slots is skipped: the playing sound is neither stopped nor
//! restarted. A new sound takes the last empty slot; with all eight busy it
//! still plays, unrecorded and not followed. Slots are freed by the refresh at
//! the end of the object's update once their request has ended, so a finished
//! sound blocks its id for one more frame; a loop wrap clears nothing. A motion
//! start (FUN_1403c8a40) and the object's removal or hiding (FUN_1403dabe0,
//! FUN_1403da6c0, FUN_1403b4700) run FUN_1403c7300 first: every slot's request
//! fades out over 10 units (FUN_1401de500) and the slots clear.
//!
//! **Following** (the same refresh): a live slot request moves to the object's
//! origin (FUN_1403b5b40 -> FUN_1401deee0), or while the object is stopped
//! (FUN_1403baad0) is muted instead (FUN_1401df020: request +0x28 bit 3, which
//! the next move clears). A voice line (YS::VOICE, FUN_1403ce260) moves to its
//! speaker each update while the speaker is in the object list and not hidden
//! (FUN_1403ba720: FUN_1403bfb70 and +0x120 & 0x10080000); otherwise the link
//! is dropped and the line plays on where it is. A voice is never muted. The
//! speaker's deletion stops it (FUN_1403da540 -> FUN_1403cd8e0:
//! FUN_1401de500 with 0).
//!
//! The exe hands every request a handle (FUN_1401de150); here each owned
//! request gets its own mixer key ([`OWNED_KEY`] and a counter), so two objects
//! playing one sound id are told apart.

/// Slot count (the controller's array at +0x16c).
const SLOTS: usize = 8;

/// The mixer key flag of a request an object owns (its handle).
pub const OWNED_KEY: u32 = 0x1000_0000;
const COUNTER: u32 = 0x0fff_ffff;
// Above every sound id (bank × 1000 + sound, under 2^20).
const _: () = assert!(OWNED_KEY > 1 << 20);

/// FUN_1401de500(handle, 10): [I] at the rewrite's rate for these units
/// (0x78 = 0.5 s, as for map effects), 10 units are 1/24 s.
pub const SLOT_FADE: f32 = 10. / 240.;

/// The next owned mixer key: never 0, never a plain sound id.
pub fn next_key(counter: &mut u32) -> u32 {
    *counter = *counter % COUNTER + 1;
    OWNED_KEY | *counter
}

/// Who a request belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Owner {
    Sora,
    /// Sora's weapon object of this slot (FUN_1403ef750 attaches it to his
    /// hand bone with FUN_1403d9fe0).
    Keyblade(usize),
    /// A party member, by its index in `Game::party`.
    Member(usize),
    /// That member's weapon object (obj+0xd60 slot 0, on its hand bone).
    MemberWeapon(usize),
    /// A battle actor of the gallery, by id.
    Actor(u64),
    /// The room's own battle enemy.
    RoomEnemy,
    /// The summon that is out (a kn::Friend, of the PARTY class).
    Summon,
}

/// How a request stays tied to its owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    /// A motion-slot sound.
    Slot,
    /// A voice line.
    Voice,
    /// A request at a place (FUN_1401de150 copies the place, FUN_1401a8e60):
    /// heard from where it started, never moved, muted or stopped by its
    /// owner. An enemy script's `obj_play_se_loop` (6:70).
    Placed,
}

/// The owner as this tick finds it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seen {
    /// At its origin; `stopped` is FUN_1403baad0.
    Here { at: [f32; 3], stopped: bool },
    /// Out of the field or hidden (+0x120 & 0x10080000).
    Hidden,
    /// Deleted.
    Gone,
}

/// What a playing owned request does this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// Moved to the owner (and unmuted).
    Move([f32; 3]),
    /// Silenced, still running.
    Mute,
    /// The owner link is dropped; it plays on where it is.
    Unlink,
    /// Faded out over [`SLOT_FADE`].
    Fade,
    /// Stopped at once.
    Stop,
}

/// The terms of FUN_1403baad0, "the object is stopped".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StopTerms {
    /// obj+0x64c bit 0: the object's stop requests (FUN_14040a910).
    pub requests: bool,
    /// obj+0x6c8 & 0x44: the object is of the PARTY or WEAPON class.
    pub party_or_weapon: bool,
    /// DAT_142a24edc == 1 (FUN_1403de250): a summon is appearing.
    pub summon_appearing: bool,
    /// obj+0x120 bit 10. Only the minigame manager's object pool
    /// (DAT_142b59840, objects with obj+0x6c8 bit 27) sets it, as it parks
    /// a removed object (FUN_1405535c0 / FUN_140553570 with 0x403,
    /// FUN_140562220, FUN_140552430); reusing it clears it (FUN_140552240,
    /// FUN_140552770).
    pub parked: bool,
    /// FUN_14038ee40: the world map's event player (DAT_140bf2ac8) holds a
    /// character scene in one of its four slots (worldmap::ObjWidget,
    /// FUN_14038ee70; `world_map::widgets`).
    pub map_scene: bool,
}

/// FUN_1403baad0.
pub fn stopped(t: StopTerms) -> bool {
    t.requests || (!t.party_or_weapon && t.summon_appearing) || t.parked || t.map_scene
}

/// FUN_1403c73c0 for a slot sound, FUN_1403ce260 for a voice line.
pub fn step(link: Link, seen: Seen) -> Step {
    match (link, seen) {
        (Link::Slot, Seen::Here { stopped: true, .. }) => Step::Mute,
        (_, Seen::Here { at, .. }) => Step::Move(at),
        (Link::Slot, Seen::Hidden | Seen::Gone) => Step::Fade,
        (Link::Voice, Seen::Hidden) => Step::Unlink,
        (Link::Voice, Seen::Gone) => Step::Stop,
        (Link::Placed, Seen::Hidden | Seen::Gone) => Step::Unlink,
    }
}

/// A request an object raised this tick, with its own mixer key. Without an
/// owner it plays centred.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Request {
    pub key: u32,
    pub id: u32,
    pub cause: &'static str,
    pub owner: Option<Owner>,
    pub link: Link,
    pub at: [f32; 3],
}

/// What FUN_1403c8280 does with a trigger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Admit {
    /// The same id is still live: skipped.
    Skip,
    /// Played and recorded under this key.
    Slot(u32),
    /// Every slot is busy: played, not recorded or followed.
    Overflow,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MotionSoundSlots {
    /// (mixer key, trigger id); key 0 is an empty slot.
    slots: [(u32, u32); SLOTS],
}

impl MotionSoundSlots {
    /// FUN_1403c8280: skip when `id` is still live in a slot; otherwise take
    /// the last empty slot for a new key from `key`.
    pub fn admit(&mut self, id: u32, key: impl FnOnce() -> u32) -> Admit {
        let mut free = None;
        for (i, &(k, s)) in self.slots.iter().enumerate() {
            if k == 0 {
                free = Some(i);
            } else if s == id {
                return Admit::Skip;
            }
        }
        match free {
            Some(i) => {
                let k = key();
                self.slots[i] = (k, id);
                Admit::Slot(k)
            }
            None => Admit::Overflow,
        }
    }

    /// FUN_1403c73c0: slots whose own request has ended are freed.
    pub fn refresh(&mut self, playing: impl Fn(u32) -> bool) {
        for s in &mut self.slots {
            if s.0 != 0 && !playing(s.0) {
                *s = (0, 0);
            }
        }
    }

    /// FUN_1403c7300: every slot clears; returns the keys to fade out.
    pub fn clear(&mut self) -> Vec<u32> {
        let keys = self.slots.iter().map(|s| s.0).filter(|&k| k != 0).collect();
        self.slots = [(0, 0); SLOTS];
        keys
    }
}
