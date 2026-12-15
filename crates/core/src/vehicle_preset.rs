//! Vehicle presets. A VehicleSeat's `VehiclePreset` names one of these;
//! setting it to a new name writes that preset's value into each of
//! [`VEHICLE_PRESET_PROPERTIES`] on the seat (in `World::set_property`, as
//! a `MovementPreset` does on a character controller). Setting the name it
//! already has writes nothing, so values tuned after picking a preset are
//! kept, and "Custom" (or any name that isn't a preset) never writes
//! anything. Classic is the class defaults: cars drive as they always did,
//! with one constant push and parallel steering.
//!
//! The wheels keep their own settings (springs, grip): a preset is how the
//! car is driven, not how it's built.

use crate::Value;
use crate::movement_preset::PresetValue;

/// The properties every vehicle preset writes, in the order it writes them.
pub const VEHICLE_PRESET_PROPERTIES: [&str; 12] = [
    "MaxSpeed",
    "Torque",
    "TurnSpeed",
    "SteerAngle",
    "Gears",
    "IdleRpm",
    "RedlineRpm",
    "Ackermann",
    "SteerAtSpeed",
    "AntiRoll",
    "BodyRoll",
    "BrakeStrength",
];

/// A named set of driving settings.
#[derive(Debug)]
pub struct VehiclePreset {
    pub name: &'static str,
    /// One line on how it drives, for the Properties panel and the docs.
    pub summary: &'static str,
    /// A value for each of [`VEHICLE_PRESET_PROPERTIES`], in that order.
    pub values: [PresetValue; 12],
}

impl VehiclePreset {
    /// Each property this preset writes, with its value.
    pub fn properties(&self) -> impl Iterator<Item = (&'static str, Value)> + '_ {
        VEHICLE_PRESET_PROPERTIES
            .iter()
            .zip(self.values)
            .map(|(&name, value)| (name, value.to_value()))
    }
}

use PresetValue::Number as N;

/// The built-in presets, in the order the Properties panel lists them.
pub const VEHICLE_PRESETS: [VehiclePreset; 5] = [
    VehiclePreset {
        name: "Classic",
        summary: "How cars always drove: one steady push up to MaxSpeed, Steer turns both front wheels alike, S pushes backwards.",
        values: [
            N(60.0),
            N(80.0),
            N(120.0),
            N(30.0),
            N(0.0),
            N(800.0),
            N(6000.0),
            N(0.0),
            N(1.0),
            N(0.0),
            N(0.1),
            N(0.0),
        ],
    },
    VehiclePreset {
        name: "Car",
        summary: "A road car: five automatic gears, the inside wheel steering tighter, less steering at speed, brakes on S, anti-roll bars.",
        values: [
            N(90.0),
            N(90.0),
            N(150.0),
            N(35.0),
            N(5.0),
            N(800.0),
            N(6500.0),
            N(1.0),
            N(0.45),
            N(40.0),
            N(0.5),
            N(110.0),
        ],
    },
    VehiclePreset {
        name: "Truck",
        summary: "A pickup or van: four long gears, a low redline, slow heavy steering, soft anti-roll bars.",
        values: [
            N(75.0),
            N(70.0),
            N(110.0),
            N(38.0),
            N(4.0),
            N(650.0),
            N(4800.0),
            N(1.0),
            N(0.5),
            N(30.0),
            N(0.6),
            N(90.0),
        ],
    },
    VehiclePreset {
        name: "Sports",
        summary: "Fast and stiff: six close gears, a high redline, quick steering that calms at speed, strong brakes.",
        values: [
            N(140.0),
            N(120.0),
            N(200.0),
            N(30.0),
            N(6.0),
            N(900.0),
            N(8000.0),
            N(0.8),
            N(0.35),
            N(70.0),
            N(0.35),
            N(150.0),
        ],
    },
    VehiclePreset {
        name: "OffRoad",
        summary: "For rough ground: four short gears, a wide steering lock and soft anti-roll bars so the wheels keep touching.",
        values: [
            N(70.0),
            N(95.0),
            N(130.0),
            N(40.0),
            N(4.0),
            N(700.0),
            N(5500.0),
            N(1.0),
            N(0.55),
            N(15.0),
            N(0.6),
            N(100.0),
        ],
    },
];

/// The built-in preset called `name` (any case), if there is one.
pub fn vehicle_preset(name: &str) -> Option<&'static VehiclePreset> {
    VEHICLE_PRESETS
        .iter()
        .find(|preset| preset.name.eq_ignore_ascii_case(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movement_preset::{CUSTOM, may_write, writes_others, written_by};
    use crate::{ClassName, World};

    #[test]
    fn classic_is_the_class_defaults_and_every_preset_names_each_property_once() {
        let defaults = ClassName::VehicleSeat.default_properties();
        let default = |name: &str| {
            defaults
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| v.clone())
                .unwrap_or_else(|| panic!("VehicleSeat has no {name}"))
        };
        assert_eq!(default("VehiclePreset"), Value::String("Classic".into()));
        for preset in &VEHICLE_PRESETS {
            for (name, value) in preset.properties() {
                assert_eq!(default(name).kind(), value.kind(), "{} {name}", preset.name);
            }
        }
        for (name, value) in VEHICLE_PRESETS[0].properties() {
            assert_eq!(default(name), value, "Classic {name}");
        }
        let mut names = VEHICLE_PRESET_PROPERTIES.to_vec();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), VEHICLE_PRESET_PROPERTIES.len());
        assert!(vehicle_preset("truck").is_some());
        assert!(vehicle_preset(CUSTOM).is_none());
        assert!(writes_others("VehiclePreset"));
        assert_eq!(may_write("VehiclePreset"), VEHICLE_PRESET_PROPERTIES);
        assert!(written_by("VehiclePreset", &Value::String(CUSTOM.into())).is_empty());
    }

    #[test]
    fn a_new_preset_writes_its_values_and_the_same_one_again_keeps_tuned_ones() {
        let mut world = World::new();
        let seat = world.create(ClassName::VehicleSeat).unwrap();
        world.set_parent(seat, Some(world.workspace())).unwrap();
        let number = |world: &World, name: &str| {
            world
                .get(seat)
                .unwrap()
                .property(name)
                .and_then(Value::as_number)
                .unwrap()
        };
        world
            .set_property(seat, "VehiclePreset", Value::String("Truck".into()))
            .unwrap();
        assert_eq!(number(&world, "Gears"), 4.0);
        assert_eq!(number(&world, "RedlineRpm"), 4800.0);
        world
            .set_property(seat, "MaxSpeed", Value::Number(50.0))
            .unwrap();
        world
            .set_property(seat, "VehiclePreset", Value::String("Truck".into()))
            .unwrap();
        assert_eq!(number(&world, "MaxSpeed"), 50.0, "the same preset keeps it");
        world
            .set_property(seat, "VehiclePreset", Value::String("Classic".into()))
            .unwrap();
        assert_eq!(number(&world, "Gears"), 0.0);
        assert_eq!(number(&world, "MaxSpeed"), 60.0);
    }
}
