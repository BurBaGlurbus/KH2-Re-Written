//! The course the Ruins escape (`Ti::MG_ALEscape`) and the final ride
//! (`Ti::MG_EHSidecar`) share: both minigames read an `MPOP` section list
//! and a `TIAFPBIN` keyed node tree from their BAR (FUN_14055c3e0,
//! FUN_140558340), evaluate every node at the course frame
//! (FUN_140558710) and look up a node's world matrix by id and sub
//! (FUN_1405585e0), on the exe's row-vector matrix helpers.
pub mod data;
pub mod math;
pub mod path;
