//! The three 100 Acre Wood games' objects and the player's actions, from the
//! exe: Balloon Bounce's trampoline, Sora's bounce (physics mode 0x1e),
//! Tigger and Roo, the balloons, the prize tables (MPZ8) and the wave
//! schedule (MSQ2); Hunny Slider's lanes, Pooh and the gopher; A Blustery
//! Rescue's walk, Grab / Rescue / the tornadoes, Piglet and Pooh. Every
//! `step` returns [`common::ObjEvent`]s: the host gives `Score` to
//! `Mission::add`, `Signal` to the mission's script, `Combo` to the game,
//! and plays the motions and offers the reaction commands itself.
pub mod balloon_bounce;
pub mod blustery_rescue;
pub mod common;
pub mod hunny_slider;
