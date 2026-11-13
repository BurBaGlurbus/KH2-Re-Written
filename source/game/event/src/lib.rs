//! Event (cutscene) playback state, independent of presentation: which
//! camera, actor animation, position, subtitle and sound is current at an
//! event frame. Built from a decoded script (`data::event_script`).
pub mod actor_motion;
pub mod event_camera;
pub mod layouts;
pub mod look_at;
pub mod map_collision;
pub mod musical;
pub mod project;
pub mod screen_effects;
pub mod shadow;
pub mod timeline;

pub use timeline::Timeline;
