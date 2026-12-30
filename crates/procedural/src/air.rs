//! Aircraft (transit stage A3): an airliner of the common kind, a twin
//! jet with one aisle (`airliner.rs`), shaped from photos of the type
//! at real size, under no airline's or maker's name or colours, and
//! the Airliner class that parks one in the world (`placed.rs`).

pub mod airliner;
#[path = "air/airliner_engines.rs"]
mod airliner_engines;
#[path = "air/airliner_gear.rs"]
mod airliner_gear;
#[path = "air/airliner_skin.rs"]
mod airliner_skin;
#[path = "air/airliner_stairs.rs"]
mod airliner_stairs;
#[path = "air/placed.rs"]
pub mod placed;
#[cfg(test)]
#[path = "air/placed_tests.rs"]
mod placed_tests;
#[path = "air/solid.rs"]
mod solid;
#[cfg(test)]
#[path = "air/airliner_tests.rs"]
mod airliner_tests;

pub use airliner::{AIRLINER_HEIGHT, AIRLINER_LENGTH, AIRLINER_SPAN, airliner};
