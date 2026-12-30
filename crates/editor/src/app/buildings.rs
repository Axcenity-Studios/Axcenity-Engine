//! BuildingGenerators in the editor (procedural worlds PW6): Insert puts
//! one in front of the camera, standing on what the view looks at, or in
//! the selected Spline. What it makes is made each frame like a
//! SplineMesh's pieces (`spline_content.rs`), and Bake keeps it. Road
//! signs are put in front of the camera the same way, facing it.

use axcenity_core::{ClassName, InstanceId, Value, Vector3};

use super::EditorApp;
use crate::tree::Insertable;

/// Room kept clear round a new building's footprint, in units.
const BUILDING_ROOM: f32 = 2.0;
/// How far, in building widths, a new building looks for open ground.
const BUILDING_REACH: f32 = 3.0;

impl EditorApp {
    /// Insert > Building: into the Spline `near` is (or is a point of),
    /// whose points are then its corners, or standing free in front of the
    /// camera. Selected, so its handles move, turn and size its footprint.
    pub(super) fn insert_building(&mut self, near: Option<InstanceId>) {
        let what = Insertable::BuildingGenerator;
        let spline = near.and_then(|id| {
            let instance = self.world.get(id)?;
            match instance.class() {
                ClassName::Spline => Some(id),
                ClassName::SplinePoint => instance.parent(),
                _ => None,
            }
        });
        if let Some(spline) = spline {
            self.insert_named(what, Some(spline), "Building", Vec::new());
            self.generate_frame();
            return;
        }
        let defaults = what.class().default_properties();
        let size = defaults
            .iter()
            .find(|(name, _)| *name == "Size")
            .and_then(|(_, value)| value.as_vector3())
            .unwrap_or(Vector3::new(24.0, 1.0, 16.0));
        let spot = self.viewport.spawn_spot(&self.world);
        let tidy = |value: f32| (self.snap.units(value) * 1000.0).round() / 1000.0 + 0.0;
        let size = axcenity_render::glam::Vec3::new(size.x, size.y, size.z);
        // Upright on whatever it stands on, however that slopes.
        let spot = crate::spawning::Spot {
            normal: axcenity_render::glam::Vec3::Y,
            ..spot
        };
        // Onto open ground near there, with room round it, not over a
        // road or among trees (the walk's awkward spot, 2026-12-29).
        let spot = match crate::spawning::open_ground_for(
            &self.world,
            spot.point,
            axcenity_render::glam::Vec2::new(size.x, size.z) + BUILDING_ROOM * 2.0,
            BUILDING_REACH * size.x.max(size.z),
        ) {
            Some(point) if !spot.floating => crate::spawning::Spot { point, ..spot },
            _ => spot,
        };
        let at = crate::spawning::center(spot, size, tidy);
        self.insert_named(
            what,
            None,
            "Building",
            vec![("Position", Value::Vector3(Vector3::new(at.x, at.y, at.z)))],
        );
        self.generate_frame();
        // A camera close to where it lands would end up inside it: step
        // back until the whole building is in view.
        let height = ["Floors", "FloorHeight", "RoofHeight"].map(|name| {
            defaults
                .iter()
                .find(|(n, _)| *n == name)
                .and_then(|(_, value)| value.as_number())
                .unwrap_or(0.0) as f32
        });
        let height = height[0] * height[1] + height[2];
        let center = at + axcenity_render::glam::Vec3::Y * (height * 0.5);
        let radius = 0.5 * size.with_y(height).length();
        if self.viewport.fly_camera().position.distance(center) < radius * 2.0 {
            self.viewport.frame(center, radius, 0.0, 0.0);
        }
    }

    /// Insert > Road Sign or Traffic Signal: standing on what the view
    /// looks at, upright, its face turned toward the camera. Selected, so
    /// its handles move and turn it. (A signal's Position is its foot; a
    /// sign's the middle of its box.)
    pub(super) fn insert_road_sign(&mut self, what: Insertable) {
        self.insert_road_sign_with(what, Vec::new());
    }

    /// Transport ▸ Metro ▸ Metro train: a Train with metro cars, on the
    /// railway selected if one is.
    pub(super) fn insert_metro_train(&mut self) {
        let stock = Value::EnumItem(axcenity_core::EnumItem {
            enum_name: "TrainStock".to_owned(),
            item: "Metro".to_owned(),
        });
        self.insert_road_sign_with(Insertable::Train, vec![("Stock", stock)]);
    }

    /// [`Self::insert_road_sign`], with `extra` properties set on it too.
    fn insert_road_sign_with(&mut self, what: Insertable, extra: Vec<(&'static str, Value)>) {
        let size = what
            .class()
            .default_properties()
            .iter()
            .find(|(name, _)| *name == "Size")
            .and_then(|(_, value)| value.as_vector3())
            .unwrap_or(Vector3::new(0.0, 0.0, 0.0));
        let spot = self.viewport.spawn_spot(&self.world);
        let tidy = |value: f32| (self.snap.units(value) * 1000.0).round() / 1000.0 + 0.0;
        let spot = crate::spawning::Spot {
            normal: axcenity_render::glam::Vec3::Y,
            ..spot
        };
        let at = crate::spawning::center(
            spot,
            axcenity_render::glam::Vec3::new(size.x, size.y, size.z),
            tidy,
        );
        // Its front (-Z) toward the camera, to the nearest degree.
        let eye = self.viewport.render_camera().position;
        let toward = eye - at;
        let yaw = if toward.x.abs() + toward.z.abs() > 1e-3 {
            (-toward.x).atan2(-toward.z).to_degrees().round() + 0.0
        } else {
            0.0
        };
        // A slip's ramp reaches out along its front: away from the camera,
        // out over the water it looks at.
        let yaw = match what {
            Insertable::FerrySlip => {
                if yaw > 0.0 {
                    yaw - 180.0
                } else {
                    yaw + 180.0
                }
            }
            // An airliner side on, its left (its doors and stairs) toward
            // the camera: its nose a quarter turn round from facing it.
            Insertable::Airliner => {
                let turned = yaw - 90.0;
                if turned < -180.0 {
                    turned + 360.0
                } else {
                    turned
                }
            }
            _ => yaw,
        };
        let mut properties = vec![("Position", Value::Vector3(Vector3::new(at.x, at.y, at.z)))];
        // A train runs along its railway, and a station stands beside one,
        // so only where it stands counts: on the railway selected, if one
        // is.
        if matches!(what, Insertable::Train | Insertable::Station) {
            if let Some(railway) = self.selected.filter(|&id| {
                self.world
                    .get(id)
                    .is_some_and(|i| i.class() == ClassName::TerrainPath)
            }) {
                properties.push(("Railway", Value::Instance(Some(railway))));
            }
        } else {
            properties.push(("Orientation", Value::Vector3(Vector3::new(0.0, yaw, 0.0))));
        }
        // A pedestrian signal follows the traffic signal selected.
        if what == Insertable::PedestrianSignal
            && let Some(signal) = self.selected.filter(|&id| {
                self.world
                    .get(id)
                    .is_some_and(|i| i.class() == ClassName::TrafficSignal)
            })
        {
            properties.push(("Signal", Value::Instance(Some(signal))));
        }
        properties.extend(extra);
        // Slips are named so a ferry says where it sails ("Slip 2"), and
        // stations so a line and its signs do ("Station 2").
        let name = match what {
            Insertable::FerrySlip => super::transit_ferry::next_slip_name(&self.world),
            Insertable::Station => {
                let name = super::transit_lines::next_station_name(&self.world);
                properties.push(("StationName", Value::String(name.clone())));
                name
            }
            _ => what.class().as_str().to_owned(),
        };
        self.insert_named(what, None, &name, properties);
        self.generate_frame();
        // A camera close to where an airliner lands would end up inside
        // it: step back until the whole plane is in view.
        if what == Insertable::Airliner {
            use axcenity_procedural::air::{AIRLINER_HEIGHT, AIRLINER_LENGTH, AIRLINER_SPAN};
            let units = |metres: f64| (metres / 0.35) as f32;
            let center = at + axcenity_render::glam::Vec3::Y * units(AIRLINER_HEIGHT / 2.0);
            let radius = 0.5
                * axcenity_render::glam::Vec3::new(
                    units(AIRLINER_SPAN),
                    units(AIRLINER_HEIGHT),
                    units(AIRLINER_LENGTH),
                )
                .length();
            if self.viewport.fly_camera().position.distance(center) < radius * 2.0 {
                self.viewport.frame(center, radius, 0.0, 0.0);
            }
        }
    }
}
