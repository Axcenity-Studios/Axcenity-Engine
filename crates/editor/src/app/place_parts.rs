//! The Place panel's Parts group (`place_browser.rs`): the six part
//! shapes the Build ribbon inserts (`Insertable::PARTS`), each a tile with
//! the ribbon's picture of it. Armed like a street piece, its blue ghost
//! stands on the ground under the mouse, square to the world (`,` and `.`
//! turn it), its middle on the move grid; a click inserts it there as a
//! blueprint part ([`EditorApp::put_part`]), as the ribbon's parts start.

use axcenity_core::PartType;
use axcenity_locale::tr_key;
use axcenity_render::glam::DVec3;

use super::*;

/// Each shape the group lists: its id in the panel, its name (the
/// ribbon's, `Insertable::label`) and what it is.
pub(in crate::app) const PARTS: [(PartType, &str, &str, &str); 6] = [
    (
        PartType::Block,
        "part:Block",
        tr_key("Block"),
        tr_key("A box: the part most things are built from."),
    ),
    (
        PartType::Ball,
        "part:Sphere",
        tr_key("Sphere"),
        tr_key("A ball, as wide as its smallest size."),
    ),
    (
        PartType::Cylinder,
        "part:Cylinder",
        tr_key("Cylinder"),
        tr_key("A cylinder lying along its length."),
    ),
    (
        PartType::Wedge,
        "part:Wedge",
        tr_key("Wedge"),
        tr_key("A ramp: its slope rises from the bottom front edge to the top back edge."),
    ),
    (
        PartType::CornerWedge,
        "part:Corner Wedge",
        tr_key("Corner Wedge"),
        tr_key("A roof's corner: four faces rising to a point over its back right corner."),
    ),
    (
        PartType::Capsule,
        "part:Capsule",
        tr_key("Capsule"),
        tr_key("A cylinder with round ends, lying along its length."),
    ),
];

/// The shape a Parts tile's id names.
pub(in crate::app) fn shape_of(piece: &str) -> Option<PartType> {
    PARTS
        .iter()
        .find(|(_, id, _, _)| *id == piece)
        .map(|(shape, ..)| *shape)
}

/// A new part's size, as the ribbon inserts it.
pub(in crate::app) fn part_size(shape: PartType) -> Vector3 {
    tree::new_part_size(shape)
}

impl EditorApp {
    /// A `shape` part inserted standing on `foot`, turned `yaw` degrees
    /// about the vertical, its middle on the move grid: one undo step,
    /// selected. False in Play.
    pub(in crate::app) fn put_part(&mut self, shape: PartType, foot: DVec3, yaw: f64) -> bool {
        if self.playing() {
            return false;
        }
        let size = part_size(shape);
        let tidy = |v: f32| (v * 1000.0).round() / 1000.0 + 0.0;
        let at = Vector3::new(
            tidy(self.snap.units(foot.x as f32)),
            tidy(foot.y as f32 + size.y / 2.0),
            tidy(self.snap.units(foot.z as f32)),
        );
        let what = Insertable::Part(shape);
        self.insert_named(
            what,
            None,
            what.label(),
            vec![
                ("Position", Value::Vector3(at)),
                (
                    "Orientation",
                    Value::Vector3(Vector3::new(0.0, tidy(yaw.rem_euclid(360.0) as f32), 0.0)),
                ),
                ("BlueprintTexture", Value::Bool(true)),
            ],
        );
        true
    }
}
