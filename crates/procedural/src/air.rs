//! Aircraft (transit stage A3): an airliner of the common kind, a twin
//! jet with one aisle (`airliner.rs`), shaped from photos of the type
//! at real size, under no airline's or maker's name or colours.

pub mod airliner;
#[path = "air/airliner_engines.rs"]
mod airliner_engines;
#[path = "air/airliner_gear.rs"]
mod airliner_gear;
#[path = "air/airliner_skin.rs"]
mod airliner_skin;
#[cfg(test)]
#[path = "air/airliner_tests.rs"]
mod airliner_tests;

pub use airliner::{AIRLINER_HEIGHT, AIRLINER_LENGTH, AIRLINER_SPAN, airliner};
