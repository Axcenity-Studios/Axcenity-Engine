//! The Place panel's Vehicles group (`place_browser.rs`): one tile per
//! built-in vehicle (`procedural::vehicles::KINDS`), with its name and the
//! line on it. Armed like a street piece, its blue ghost (a box the size
//! of its body) stands on the ground under the mouse, its front toward
//! the camera (`,` and `.` turn it); a click writes its model files into
//! the project and puts the drivable Model there
//! ([`EditorApp::insert_vehicle_at`]), as Insert ▸ Vehicle does in front
//! of the camera. The pictures are the editor's, by name: a kind with no
//! picture of its own yet gets the plain car's.

use std::sync::OnceLock;

use axcenity_procedural::vehicles::{KINDS, VehicleKind};
use axcenity_render::glam::{DQuat, DVec3};

use super::*;

/// Each vehicle the group lists: its id in the panel (`vehicle:Sedan`)
/// and its kind. The ids are made once (a `&'static str` each, as every
/// tile's id is).
pub(in crate::app) fn vehicles() -> &'static [(&'static str, &'static VehicleKind)] {
    static VEHICLES: OnceLock<Vec<(&'static str, &'static VehicleKind)>> = OnceLock::new();
    VEHICLES.get_or_init(|| {
        KINDS
            .iter()
            .map(|kind| {
                let id: &'static str = Box::leak(format!("vehicle:{}", kind.name).into_boxed_str());
                (id, kind)
            })
            .collect()
    })
}

/// The built-in vehicle a Vehicles tile's id names.
pub(in crate::app) fn vehicle_of(piece: &str) -> Option<&'static VehicleKind> {
    vehicles()
        .iter()
        .find(|(id, _)| *id == piece)
        .map(|(_, kind)| *kind)
}

/// A vehicle's tile picture, by its name: the bus its own, any other the
/// plain car (so a new kind shows before it has one of its own).
pub(in crate::app) fn draw_vehicle(painter: &egui::Painter, rect: egui::Rect, name: &str) {
    match name {
        "City Bus" => super::ribbon_pictures::draw_bus(painter, rect),
        _ => super::ribbon_pictures::draw_vehicle(painter, rect),
    }
}

/// The box a vehicle's body fills, in units, in its own space (origin on
/// the ground under the middle of its wheelbase): its middle and size.
pub(in crate::app) fn body_box(kind: &VehicleKind) -> (Vector3, Vector3) {
    let vehicle = (kind.build)();
    let (mut low, mut high) = (DVec3::splat(f64::MAX), DVec3::splat(f64::MIN));
    for (_, body) in &vehicle.body.bodies {
        for p in &body.positions {
            let p = DVec3::new(p[0].into(), p[1].into(), p[2].into());
            low = low.min(p);
            high = high.max(p);
        }
    }
    if low.x > high.x {
        return (Vector3::new(0.0, 1.0, 0.0), Vector3::new(2.0, 2.0, 4.0));
    }
    let units = |v: DVec3| {
        let v = v * axcenity_core::units::UNITS_PER_METRE;
        Vector3::new(v.x as f32, v.y as f32, v.z as f32)
    };
    (units((low + high) / 2.0), units(high - low))
}

/// Turns everything in `id` that stands in the world (parts, and lights
/// or emitters not on a part) `yaw` degrees about the upright line through
/// `centre`. What sits on a part (an Attachment, a VehicleWheel) is placed
/// relative to it and follows.
pub(in crate::app) fn turn_about(world: &mut World, id: InstanceId, centre: Vector3, yaw: f64) {
    let turn = DQuat::from_rotation_y(yaw.to_radians());
    let centre = DVec3::new(centre.x.into(), centre.y.into(), centre.z.into());
    let inside: Vec<InstanceId> = std::iter::once(id)
        .chain(world.descendants_iter(id))
        .collect();
    for id in inside {
        let Some(instance) = world.get(id) else {
            continue;
        };
        let Some(Value::Vector3(position)) = instance.property("Position").cloned() else {
            continue;
        };
        let is_part = instance.property("Size").is_some();
        let free = matches!(
            axcenity_scene::mount_of(world, instance),
            Some(axcenity_scene::Mount::Free { .. })
        );
        if !is_part && !free {
            continue;
        }
        let orientation = match instance.property("Orientation") {
            Some(Value::Vector3(o)) => Some(*o),
            _ => None,
        };
        let at = DVec3::new(position.x.into(), position.y.into(), position.z.into());
        let moved = centre + turn * (at - centre);
        let tidy = |v: f64| ((v * 1000.0).round() / 1000.0 + 0.0) as f32;
        let _ = world.set_property(
            id,
            "Position",
            Value::Vector3(Vector3::new(tidy(moved.x), tidy(moved.y), tidy(moved.z))),
        );
        if let Some(orientation) = orientation {
            let was = axcenity_scene::rotation_from_orientation(orientation);
            let now = turn.as_quat() * was;
            let o = axcenity_scene::orientation_from_rotation(now);
            let _ = world.set_property(
                id,
                "Orientation",
                Value::Vector3(Vector3::new(
                    tidy(o.x.into()),
                    tidy(o.y.into()),
                    tidy(o.z.into()),
                )),
            );
        }
    }
}

impl EditorApp {
    /// A built-in vehicle put standing on `foot`, turned `yaw` degrees
    /// about the vertical: its files written into the project first, one
    /// undo step, selected. False when it can't be (in Play, no project,
    /// its files not written: the Console says why).
    pub(in crate::app) fn put_vehicle(
        &mut self,
        kind: &'static VehicleKind,
        foot: DVec3,
        yaw: f64,
    ) -> bool {
        let at = Vector3::new(foot.x as f32, foot.y as f32, foot.z as f32);
        self.insert_vehicle_at(kind.name, None, at, yaw)
    }
}
