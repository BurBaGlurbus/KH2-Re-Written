//! Sora's and the party members' voice players (YS::VOICE at obj+0xbb4).
//!
//! A battle line (frame trigger 14, a spell, a blow, KO) goes through the
//! class's vt+0xa0 (SORA FUN_140404d00, PLAYER FUN_1403a72e0, FRIEND
//! FUN_1403c2a20 -> FUN_1403d69b0; PARTY FUN_1403d5180): FUN_1403cdb60 picks
//! the sound from the 00battle `vtbl` row and returns the row's priority
//! (byte 2), and FUN_1403dad90 asks the object's voice player for it
//! (FUN_1403ce580): taken when nothing waits or plays, or when its priority
//! is at least the one held. The player's update (FUN_1403ce260) stops the
//! line playing and starts the new one at the speaker, after which it
//! follows the speaker (`motion_sound`). The same YS::VOICE runs the gallery
//! enemies' lines (`enemy_battle::VoiceSlot`).
use super::Game;
use super::motion_sound::{self, Owner};

/// FUN_1403dad90 -> FUN_1403ce580: `owner`'s voice player is asked for the
/// line `id` at `priority`. Returns whether it was taken.
pub fn request(game: &mut Game, owner: Owner, id: u32, priority: i32) -> bool {
    let taken = game
        .sound_state
        .party_voices
        .entry(owner)
        .or_default()
        .request(id, priority);
    let tick = game.tick;
    game.event(serde_json::json!({"event":"voice_request","tick":tick,
        "owner":format!("{owner:?}"),"id":id,"priority":priority,"taken":taken}));
    taken
}

/// FUN_1403ce260 for Sora's and the members' voice players: returns the
/// keys of the lines a new one replaces (stopped at once, FUN_1401de500
/// with 0); the new lines start at their speaker as owned voice requests.
pub fn update(game: &mut Game, playing: impl Fn(u32) -> bool) -> Vec<u32> {
    let mut stops = Vec::new();
    let mut slots = std::mem::take(&mut game.sound_state.party_voices);
    for (&owner, slot) in slots.iter_mut() {
        let counter = &mut game.sound_requests.sound_keys;
        let (stop, play) = slot.update(&playing, || motion_sound::next_key(counter));
        stops.extend(stop);
        let Some((line, key)) = play else {
            continue;
        };
        let (at, cause) = match owner {
            Owner::Member(i) => (
                game.party.get(i).map(|m| m.follower.position),
                "party_voice",
            ),
            _ => (Some(game.sora.player.position), "voice"),
        };
        game.sound_requests.sound_owned.push(motion_sound::Request {
            key,
            id: line,
            cause,
            owner: at.map(|_| owner),
            link: motion_sound::Link::Voice,
            at: at.unwrap_or_default(),
        });
    }
    game.sound_state.party_voices = slots;
    stops
}
