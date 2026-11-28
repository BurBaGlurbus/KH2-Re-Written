//! The field track's place, carried between the room and the event player.
//!
//! In the game the field's BGM is one stream that plays on through a load
//! and under an event (an event's PlayBgm records fade or replace it,
//! FUN_1402cf490). Here the room and the event player are separate parts
//! with their own sound output, so the part that is playing the field track
//! notes where it is, and the next part to start the same track starts it
//! from there plus the time that has passed.
//! [rewrite design: stands for the one stream]
//!
//! The note lives in this process: parts chained as separate programs start
//! the track from its top.
use std::sync::Mutex;
use std::time::Instant;

struct Place {
    track: u16,
    seconds: f32,
    at: Instant,
}

static PLACE: Mutex<Option<Place>> = Mutex::new(None);

/// The field track `track` is `seconds` into its clip now.
pub fn note(track: u16, seconds: f32) {
    if let Ok(mut place) = PLACE.lock() {
        *place = Some(Place {
            track,
            seconds,
            at: Instant::now(),
        });
    }
}

/// The field track is gone (an event put another track in its slot).
pub fn forget() {
    if let Ok(mut place) = PLACE.lock() {
        *place = None;
    }
}

/// Where `track` is now if it is the track noted last, as seconds into its
/// clip: the noted place plus the time since. The note is taken.
pub fn resume(track: u16) -> Option<f32> {
    let place = PLACE.lock().ok()?.take();
    match place {
        Some(place) => {
            (place.track == track).then(|| place.seconds + place.at.elapsed().as_secs_f32())
        }
        None => test_place(),
    }
}

/// `KH2RW_FIELD_MUSIC_AT=<seconds>` [test aid]: a part started alone, with
/// nothing noted, takes its field track up from there.
pub const TEST_PLACE: &str = "KH2RW_FIELD_MUSIC_AT";

fn test_place() -> Option<f32> {
    std::env::var(TEST_PLACE).ok()?.parse().ok()
}
