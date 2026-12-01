//! Authority checks (Shield Phase 2): what a game lets a player's device
//! claim beyond the policy's limits, for a while. `net` does the checks
//! against the World; this keeps who may do what, and until when.

mod movement;

pub use movement::MovementAllowance;
pub(crate) use movement::{Allowances, MOST_ALLOWANCE_SECONDS, MOST_TELEPORT_WAIT};
