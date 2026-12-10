//! The Gummi Ship mode's rules: the mission records the save keeps, and
//! what a flight's result writes to them (ranks, medals, score, prizes,
//! treasure share, unlocks), from the exe's gumi battle code.
pub mod advice;
pub mod blueprint;
pub mod enemy;
pub mod goal;
pub mod medal;
pub mod menu;
pub mod path;
pub mod prize;
pub mod rail;
pub mod record;
pub mod rules;
pub mod score;
pub mod script;
pub mod ship;
pub mod ship_model;
pub mod treasure;

pub use record::{
    Mission, RECORD_BYTES, RECORD_COUNT, RECORDS, obtained, read_records, record_index,
    route_missions, write_records,
};
