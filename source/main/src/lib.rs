//! The KH2 Re:Written engine, as a library: the room, the launcher and the
//! other programs. The `KH2RW` binary is its entry point; outside crates build
//! on the room through `test_room`'s public items.
#![allow(clippy::new_without_default, clippy::len_without_is_empty)]

#[cfg(target_os = "android")]
pub mod android;
#[cfg(any(target_os = "android", test))]
pub mod app_storage;
pub mod area;
pub mod chests;
pub mod crowds;
pub mod cutscene;
pub mod cutscene_menu;
pub mod dev_names;
pub mod early_renderer;
pub mod ending;
pub mod event_log;
pub mod field_music;
pub mod fx_host;
pub mod game_settings;
pub mod gummi_flight;
pub mod host;
pub mod image_inspector;
pub mod imported_model;
pub mod keyblade_model;
pub mod launcher;
pub mod load_timer;
pub mod loading_screen;
pub mod model_inspector;
pub mod mods;
pub mod movie_player;
pub mod npcs;
pub mod pc_controls;
#[cfg(feature = "perf-diag")]
pub mod perf;
pub mod pieces;
pub mod preload;
pub mod sandbox;
pub mod save_files;
pub mod save_import;
pub mod sephiroth;
#[cfg(feature = "steam")]
mod steam;
pub mod story;
pub mod test_room;
pub mod theater;
pub mod title;
pub mod touch_controls;
pub mod world_map;
