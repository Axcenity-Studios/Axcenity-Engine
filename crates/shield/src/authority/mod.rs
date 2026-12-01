//! Authority checks (Shield Phase 2): what a game lets a player's device
//! claim beyond the policy's limits, for a while, and what its network
//! events may carry. `net` does the checks
//! against the World; this keeps who may do what, and until when.

mod events;
mod hits;
mod movement;

pub(crate) use events::Cooldowns;
pub use events::{Arg, ArgSchema, EVENT_REFUSED, EVENT_TOO_FAST, EventSchema};
pub(crate) use hits::History;
pub use hits::{HIT_REFUSED, HitClaim};
pub use movement::MovementAllowance;
pub(crate) use movement::{Allowances, MOST_ALLOWANCE_SECONDS, MOST_TELEPORT_WAIT};
