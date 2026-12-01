//! Authority checks (Shield Phase 2): what a game lets a player's device
//! claim beyond the policy's limits, for a while, what its network
//! events may carry, and what its currencies and items may do. `net` does the checks
//! against the World; this keeps who may do what, and until when.

mod events;
mod hits;
mod ledger;
mod movement;

pub(crate) use events::Cooldowns;
pub use events::{Arg, ArgSchema, EVENT_REFUSED, EVENT_TOO_FAST, EventSchema};
pub(crate) use hits::History;
pub use hits::{HIT_REFUSED, HitClaim};
pub use ledger::{
    CURRENCY_OVER_MAX, CURRENCY_TOO_FAST, CurrencyCheck, CurrencyLimits, ITEM_DUPLICATED,
};
pub(crate) use ledger::{Kept, Ledger, MOST_GAIN};
pub use movement::MovementAllowance;
pub(crate) use movement::{Allowances, MOST_ALLOWANCE_SECONDS, MOST_TELEPORT_WAIT};
