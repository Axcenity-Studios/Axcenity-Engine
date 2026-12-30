//! Aircraft (transit stage A3): an airliner of the common kind, a twin
//! jet with one aisle (`airliner.rs`), shaped from photos of the type
//! at real size, under no airline's or maker's name or colours, with
//! its cabin inside (`cabin.rs`, drawn by `cabin_build.rs`), and
//! the Airliner class that parks one in the world (`placed.rs`).

pub mod airliner;
#[path = "air/airliner_door.rs"]
mod airliner_door;
#[path = "air/airliner_engines.rs"]
mod airliner_engines;
#[path = "air/airliner_gear.rs"]
mod airliner_gear;
#[path = "air/airliner_skin.rs"]
mod airliner_skin;
#[path = "air/airliner_stairs.rs"]
mod airliner_stairs;
#[cfg(test)]
#[path = "air/airliner_tests.rs"]
mod airliner_tests;
#[path = "air/cabin.rs"]
mod cabin;
#[path = "air/cabin_build.rs"]
mod cabin_build;
#[path = "air/cabin_seats.rs"]
mod cabin_seats;
#[cfg(test)]
#[path = "air/cabin_tests.rs"]
mod cabin_tests;
#[path = "air/cockpit.rs"]
mod cockpit;
#[path = "air/cockpit_desk.rs"]
mod cockpit_desk;
#[path = "air/cockpit_looks.rs"]
mod cockpit_looks;
#[path = "air/cockpit_frame.rs"]
mod cockpit_frame;
#[path = "air/placed.rs"]
pub mod placed;
#[cfg(test)]
#[path = "air/placed_tests.rs"]
mod placed_tests;
#[path = "air/window_holes.rs"]
mod window_holes;
#[path = "air/solid.rs"]
mod solid;

pub use airliner::{AIRLINER_HEIGHT, AIRLINER_LENGTH, AIRLINER_SPAN, airliner};
