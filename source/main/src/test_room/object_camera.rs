//! An object's own event camera, started by its script.
//!
//! `obj_camera_start` (1:157 / 1:219, FUN_14042e070) and its global form
//! (1:164, FUN_14042e0d0) call FUN_1403db2f0(object, name, base): the
//! type-22 entry `name` (its first four characters packed) of the object's
//! archive (obj+0x928, `obj/<model>.a.us`) becomes a camera event of kind
//! 0xb (FUN_1403abdc0) and the current event (FUN_1403ad2d0, which ends the
//! one before it). With a base object FUN_1403ad270 sets the event's base
//! (FUN_140406bc0): state 3 for an event of camera type 2 (the script's
//! byte +9, FUN_1402ce700), else state 2. FUN_140406a90 then gives the base
//! its matrix once: state 3 the object's own (+0x40), after which state 7
//! moves the base to the object's place every frame (FUN_1403b5b40); state
//! 2 the object's +0x808 matrix [U: read as its own], and the base stays.
//! Without a base object the base matrix stays the identity
//! (FUN_1403abdc0). +0x808 (FUN_1403ccb90) is the object's matrix (+0x40)
//! less its motion's root: the frame its model is drawn from, and the one
//! bone code 0x4002 gives an object attached to it (FUN_1403b50f0), so a
//! summon that rides Sora and the event's camera share it.
//!
//! [I] As for a limit's camera (current_event.rs, fitted to footage of the
//! game), a state-2 base stands a half turn from the frame a type-2
//! event's base gives the scene yaw.
//!
//! Kind 0xb's record in 03system's `evtp` (FUN_1403ead50: 8 bytes, here
//! 0b 00 6c 00 and a time of 0) has no fade and has flag bits 2 and 3 set,
//! so the event's start neither hides the HUD nor stops object groups 0
//! and 1 (FUN_1403ad2d0's FUN_140168b50 and FUN_1403bf2c0 branches).
use super::boss::{Overlay, OverlayView};
use bevy::prelude::*;
use data::{bar, probe_source::ProbeSource};

/// An object archive's type-22 entries (events): each one's name and bytes.
pub type ArchiveEvents = Vec<([u8; 4], Vec<u8>)>;

/// The type-22 entries (events) of an object's archive, by name.
pub fn archive_events(source: &ProbeSource, model: &str) -> ArchiveEvents {
    let Ok(bytes) = super::enemy_prepare::read(source, &format!("obj/{model}.a.us")) else {
        return Vec::new();
    };
    let Ok(table) = bar::read_bar(&bytes) else {
        return Vec::new();
    };
    table
        .entries
        .iter()
        .filter(|e| e.entry_type == 22 && e.offset >= 0 && e.size > 0)
        .filter_map(|e| {
            let at = usize::try_from(e.offset).ok()?;
            Some((e.name_bytes, bytes.get(at..at + e.size as usize)?.to_vec()))
        })
        .collect()
}

/// The event's camera type (its Project record, script byte +9).
fn camera_type(script: &[u8]) -> Option<u8> {
    data::event_script::read(script)
        .ok()?
        .iter()
        .find_map(|c| match c {
            data::event_script::Command::Project { camera_type, .. } => Some(*camera_type),
            _ => None,
        })
}

/// A camera event of an object while it runs.
pub struct Running {
    overlay: Overlay,
    pub name: [u8; 4],
    /// The object the base was given (FUN_1403ad270), by its id in the
    /// script's world.
    pub base: Option<u32>,
    /// State 7: the base's place follows the object.
    follows: bool,
    /// Where the base was put at the start.
    place: Vec3,
}

impl Running {
    /// FUN_1403db2f0 with the event's script: `base` is the base object's
    /// id, heading and place now (None: the identity).
    pub fn start(script: &[u8], name: [u8; 4], base: Option<(u32, f32, Vec3)>) -> Option<Self> {
        let follows = camera_type(script)? == 2;
        // The identity as the overlay's anchor: its turn is the heading
        // less pi.
        let (yaw, place) = base.map_or((std::f32::consts::PI, Vec3::ZERO), |b| {
            let turn = if follows { 0. } else { std::f32::consts::PI };
            (b.1 + turn, b.2)
        });
        Some(Running {
            overlay: Overlay::at(script, yaw, place)?,
            name,
            base: base.map(|b| b.0),
            follows: follows && base.is_some(),
            place,
        })
    }

    /// The base's place follows its object (state 7).
    pub fn follows(&self) -> bool {
        self.follows
    }

    /// One frame: `step` event frames on; the base follows `at` (the base
    /// object's place now) in state 7. Tag 1 re-bases it on Sora
    /// (FUN_1403ac630). The view, None once the event has ended.
    pub fn tick(&mut self, step: f32, at: Option<Vec3>, sora: (f32, Vec3)) -> Option<OverlayView> {
        if self.follows
            && let Some(at) = at
        {
            self.place = at;
        }
        self.overlay.follow(step, self.place, sora, None).0
    }

    pub fn is_running(&self) -> bool {
        self.overlay.is_running()
    }
}
