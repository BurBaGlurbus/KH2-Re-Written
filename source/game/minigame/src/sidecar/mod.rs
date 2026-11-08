//! The final battle's ride (issue #171): `Ti::MG_EHSidecar` (vtable
//! 0x140603f78, `minigame/eh_22.bar`, missions 0x10f and 0x136 in eh22) on
//! the shared [`crate::course`], with Sora's `ACTION_EH_SIDECAR` and the
//! machine's `ACTION_EH_SIDECAR_MACHINE` ([`ride`]), and the vehicle's
//! commands as B_EX270_SIDECAR's script runs them ([`vehicle`]).
pub mod ride;
pub mod vehicle;
