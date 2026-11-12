//! The player controller's methods, by subject. `Player` and its state are in
//! the crate root (lib.rs); each module here adds one part of its behaviour.

pub(crate) mod commands;
pub(crate) mod hang;
pub(crate) mod locomotion;
pub(crate) mod reactions;
pub(crate) mod tick;
