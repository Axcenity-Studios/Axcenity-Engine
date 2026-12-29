//! Movement presets (advanced physics AP2e). A character controller's
//! `MovementPreset` names one of these; setting it to a new name writes
//! that preset's value into each of [`PRESET_PROPERTIES`] (in
//! `World::set_property`, as a new `Material` writes `Metalness` and
//! `Roughness`). Setting the name it already has writes nothing, so values
//! tuned after picking a preset are kept, and "Custom" (or any name that
//! isn't a preset) never writes anything. Classic is the class defaults:
//! characters move as they always did.
//!
//! Anything that sets several properties at once (loading a file,
//! replication, undo, Collaborate, prefabs) sets the ones that write
//! others first ([`writes_others`]), so the values it gives win.

use crate::Value;

/// The properties every preset writes, in the order it writes them.
pub const PRESET_PROPERTIES: [&str; 33] = [
    "WalkSpeed",
    "RunSpeed",
    "JumpHeight",
    "MaxSlopeAngle",
    "MaxStepHeight",
    "TurnSpeed",
    "PushForce",
    "Acceleration",
    "Deceleration",
    "AirControl",
    "CoyoteTime",
    "JumpBuffer",
    "MaxJumps",
    "JumpCutoff",
    "TerminalVelocity",
    "GroundFriction",
    "CollisionMode",
    "ClimbSpeed",
    "WallClimb",
    "MantleHeight",
    "LedgeGrab",
    "ShimmySpeed",
    "PullUpSpeed",
    "WallJump",
    "SlopeSlide",
    "RunSlide",
    "SlideFriction",
    "HardLandingHeight",
    "LandingRoll",
    "SwimSpeed",
    "SprintSpeed",
    "SprintBuildTime",
    "GravityScale",
];

/// One preset's value for one property.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PresetValue {
    Number(f64),
    Bool(bool),
    Text(&'static str),
}

impl PresetValue {
    pub fn to_value(self) -> Value {
        match self {
            PresetValue::Number(n) => Value::Number(n),
            PresetValue::Bool(b) => Value::Bool(b),
            PresetValue::Text(t) => Value::String(t.to_owned()),
        }
    }
}

/// A named set of movement settings.
#[derive(Debug)]
pub struct MovementPreset {
    pub name: &'static str,
    /// One line on how it moves, for the Properties panel and the docs.
    pub summary: &'static str,
    /// A value for each of [`PRESET_PROPERTIES`], in that order.
    pub values: [PresetValue; 33],
}

impl MovementPreset {
    /// Each property this preset writes, with its value.
    pub fn properties(&self) -> impl Iterator<Item = (&'static str, Value)> + '_ {
        PRESET_PROPERTIES
            .iter()
            .zip(self.values)
            .map(|(&name, value)| (name, value.to_value()))
    }
}

/// The name that writes nothing: values picked by hand.
pub const CUSTOM: &str = "Custom";

use PresetValue::{Bool as B, Number as N, Text as T};

/// The built-in presets, in the order the Properties panel lists them.
pub const MOVEMENT_PRESETS: [MovementPreset; 6] = [
    MovementPreset {
        name: "Classic",
        summary: "How characters always moved: instant starts and stops, full air control, one jump.",
        values: [
            N(16.0),
            N(32.0),
            N(7.2),
            N(45.0),
            N(1.0),
            N(720.0),
            N(0.0),
            N(0.0),
            N(0.0),
            N(1.0),
            N(0.0),
            N(0.0),
            N(1.0),
            N(0.0),
            N(0.0),
            N(0.0),
            T("Rays"),
            N(8.0),
            B(false),
            N(0.0),
            B(false),
            N(0.0),
            N(0.0),
            B(false),
            B(false),
            B(false),
            N(14.0),
            N(0.0),
            B(false),
            N(12.0),
            N(0.0),
            N(1.0),
            N(1.0),
        ],
    },
    MovementPreset {
        name: "Realistic",
        summary: "Slower and weightier: eases into a walk, little air control, low jumps, slides on ice and steep slopes, climbs ledges and pushes crates. Sweeps its shape for walls.",
        values: [
            N(10.0),
            N(22.0),
            N(3.5),
            N(40.0),
            N(1.0),
            N(360.0),
            N(1500.0),
            N(40.0),
            N(50.0),
            N(0.2),
            N(0.05),
            N(0.1),
            N(1.0),
            N(0.0),
            N(180.0),
            N(1.0),
            T("Sweep"),
            N(6.0),
            B(false),
            N(4.0),
            B(true),
            N(0.0),
            N(0.0),
            B(false),
            B(true),
            B(false),
            N(14.0),
            N(0.0),
            B(false),
            N(8.0),
            N(0.0),
            N(1.0),
            N(1.0),
        ],
    },
    MovementPreset {
        name: "Arcade",
        summary: "Fast and snappy: instant starts and stops, high jumps with a little forgiveness, pushes crates out of the way.",
        values: [
            N(20.0),
            N(36.0),
            N(9.0),
            N(50.0),
            N(1.5),
            N(1080.0),
            N(3000.0),
            N(0.0),
            N(0.0),
            N(1.0),
            N(0.1),
            N(0.12),
            N(1.0),
            N(0.0),
            N(0.0),
            N(0.0),
            T("Rays"),
            N(12.0),
            B(false),
            N(0.0),
            B(false),
            N(0.0),
            N(0.0),
            B(false),
            B(false),
            B(false),
            N(14.0),
            N(0.0),
            B(false),
            N(16.0),
            N(0.0),
            N(1.0),
            N(1.0),
        ],
    },
    MovementPreset {
        name: "Platformer",
        summary: "Tight jumping: a double jump, short hops when Jump is let go, generous coyote time and buffering, wall jumps, ledge grabs and slope slides.",
        values: [
            N(18.0),
            N(30.0),
            N(10.0),
            N(45.0),
            N(1.0),
            N(1080.0),
            N(0.0),
            N(120.0),
            N(160.0),
            N(0.8),
            N(0.12),
            N(0.15),
            N(2.0),
            N(0.5),
            N(120.0),
            N(0.0),
            T("Rays"),
            N(10.0),
            B(false),
            N(0.0),
            B(true),
            N(0.0),
            N(0.0),
            B(true),
            B(true),
            B(false),
            N(14.0),
            N(0.0),
            B(false),
            N(14.0),
            N(0.0),
            N(1.0),
            N(1.0),
        ],
    },
    MovementPreset {
        name: "Shooter",
        summary: "First-person shooter: quick but not instant starts, low jumps with little air control, mantles over cover.",
        values: [
            N(16.0),
            N(26.0),
            N(5.0),
            N(45.0),
            N(1.5),
            N(720.0),
            N(0.0),
            N(120.0),
            N(140.0),
            N(0.4),
            N(0.1),
            N(0.1),
            N(1.0),
            N(0.0),
            N(0.0),
            N(0.0),
            T("Rays"),
            N(8.0),
            B(false),
            N(4.5),
            B(false),
            N(0.0),
            N(0.0),
            B(false),
            B(false),
            B(false),
            N(14.0),
            N(0.0),
            B(false),
            N(12.0),
            N(0.0),
            N(1.0),
            N(1.0),
        ],
    },
    MovementPreset {
        name: "Natural",
        summary: "Moves like a person: a brisk walk, a jog that builds to a sprint while Run is held, eased starts and stops, a low jump, and it climbs ledges, hangs from them, slides down steep slopes, slides along the ground when Crouch is pressed while running, and lands hard from high up (rolling at a run).",
        values: [
            // A brisk walk (1.75 m/s) and a jog (4.2 m/s); the sprint
            // (6 m/s) is SprintSpeed, at the end.
            N(5.0),
            N(12.0),
            // 0.55 m.
            N(1.6),
            N(45.0),
            N(1.0),
            N(400.0),
            N(1500.0),
            // Full speed in about a quarter second, stopped in a fifth.
            N(24.0),
            N(36.0),
            N(0.3),
            N(0.08),
            N(0.1),
            N(1.0),
            N(0.0),
            N(160.0),
            N(1.0),
            T("Sweep"),
            N(5.0),
            B(false),
            // Chest high (1.4 m).
            N(4.0),
            B(true),
            // Along a ledge hand over hand at 0.7 m/s (`anim`'s `hands.rs`
            // steps the hands; at ClimbSpeed they could only slide).
            N(2.0),
            // Up from a hang in about 1.4 s, the PullUp take keeping step
            // with it, onto the top.
            N(3.5),
            B(false),
            B(true),
            // Crouch while running slides: from a sprint about 3.5 m in a
            // second (seen on a frame strip 2026-12-29, hands and feet kept
            // on top of the floor by `anim`'s `floor.rs`).
            B(true),
            N(14.0),
            // A fall from over 6 (2.1 m) lands hard; at a run it rolls.
            N(6.0),
            B(true),
            N(4.0),
            N(17.0),
            N(1.0),
            // About 1.75 times real gravity, as first-person games use so a
            // jump doesn't float: a 0.55 m jump is half a second in the air.
            N(0.25),
        ],
    },
];

/// The built-in preset called `name` (any case), if there is one.
pub fn movement_preset(name: &str) -> Option<&'static MovementPreset> {
    MOVEMENT_PRESETS
        .iter()
        .find(|preset| preset.name.eq_ignore_ascii_case(name))
}

/// Whether setting property `name` can write other properties too (a new
/// `Material`, a new `MovementPreset` or `VehiclePreset`). Whatever sets several properties
/// at once sets these first, so its other values win.
pub fn writes_others(name: &str) -> bool {
    matches!(name, "Material" | "MovementPreset" | "VehiclePreset")
}

/// The properties setting `name` may write besides itself, whatever the
/// value: what must be put back after it when it's put back.
pub fn may_write(name: &str) -> &'static [&'static str] {
    match name {
        "Material" => &["Metalness", "Roughness"],
        "MovementPreset" => &PRESET_PROPERTIES,
        "VehiclePreset" => &crate::vehicle_preset::VEHICLE_PRESET_PROPERTIES,
        _ => &[],
    }
}

/// The properties setting `name` to `value` writes besides itself.
pub fn written_by(name: &str, value: &Value) -> &'static [&'static str] {
    match name {
        "Material" if value.as_material().is_some() => &["Metalness", "Roughness"],
        "MovementPreset" if value.as_str().and_then(movement_preset).is_some() => {
            &PRESET_PROPERTIES
        }
        "VehiclePreset"
            if value
                .as_str()
                .and_then(crate::vehicle_preset::vehicle_preset)
                .is_some() =>
        {
            &crate::vehicle_preset::VEHICLE_PRESET_PROPERTIES
        }
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ClassName, Edit, World};

    fn controller(world: &mut World, class: ClassName) -> crate::InstanceId {
        let id = world.create(class).unwrap();
        world.set_parent(id, Some(world.workspace())).unwrap();
        id
    }

    fn value(world: &World, id: crate::InstanceId, name: &str) -> Value {
        world.get(id).unwrap().property(name).unwrap().clone()
    }

    #[test]
    fn classic_is_the_class_defaults_and_every_preset_names_each_property_once() {
        for class in [
            ClassName::ThirdPersonController,
            ClassName::FirstPersonController,
        ] {
            let defaults = class.default_properties();
            let default = |name: &str| {
                defaults
                    .iter()
                    .find(|(n, _)| *n == name)
                    .map(|(_, v)| v.clone())
                    .unwrap_or_else(|| panic!("{class:?} has no {name}"))
            };
            assert_eq!(default("MovementPreset"), Value::String("Classic".into()));
            for preset in &MOVEMENT_PRESETS {
                for (name, value) in preset.properties() {
                    assert_eq!(default(name).kind(), value.kind(), "{} {name}", preset.name);
                }
            }
            for (name, value) in MOVEMENT_PRESETS[0].properties() {
                assert_eq!(default(name), value, "Classic {name}");
            }
        }
        let mut names = PRESET_PROPERTIES.to_vec();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), PRESET_PROPERTIES.len());
        assert!(movement_preset("platformer").is_some());
        assert!(movement_preset(CUSTOM).is_none());
    }

    #[test]
    fn a_new_preset_writes_its_values_and_the_same_one_again_keeps_tuned_ones() {
        let mut world = World::new();
        let id = controller(&mut world, ClassName::ThirdPersonController);
        world
            .set_property(id, "MovementPreset", Value::String("Platformer".into()))
            .unwrap();
        let platformer = movement_preset("Platformer").unwrap();
        for (name, expected) in platformer.properties() {
            assert_eq!(value(&world, id, name), expected, "{name}");
        }
        // Tuned after, and the same preset set again: kept.
        world
            .set_property(id, "WalkSpeed", Value::Number(21.0))
            .unwrap();
        world
            .set_property(id, "MovementPreset", Value::String("Platformer".into()))
            .unwrap();
        assert_eq!(value(&world, id, "WalkSpeed"), Value::Number(21.0));
        // Custom writes nothing; Classic puts every default back.
        world
            .set_property(id, "MovementPreset", Value::String(CUSTOM.into()))
            .unwrap();
        assert_eq!(value(&world, id, "MaxJumps"), Value::Number(2.0));
        world
            .set_property(id, "MovementPreset", Value::String("Classic".into()))
            .unwrap();
        for (name, expected) in MOVEMENT_PRESETS[0].properties() {
            assert_eq!(value(&world, id, name), expected, "{name}");
        }
    }

    #[test]
    fn a_presets_writes_are_changes_and_kept_edits_that_undo_in_order() {
        let mut world = World::new();
        let id = controller(&mut world, ClassName::FirstPersonController);
        world.record_changes();
        world.record_edits();
        world
            .set_property(id, "MovementPreset", Value::String("Realistic".into()))
            .unwrap();
        let changed: Vec<_> = world
            .take_changes()
            .into_iter()
            .filter_map(|recorded| match recorded.change {
                crate::Change::Property { instance, name } if instance == id => Some(name),
                _ => None,
            })
            .collect();
        assert!(changed.contains(&"MovementPreset"));
        assert!(changed.contains(&"CollisionMode"));
        assert!(changed.contains(&"WalkSpeed"));
        // Undoing the edits newest first puts every value back, the preset's
        // name last (side effects are kept first).
        let edits = world.take_edits();
        assert!(matches!(
            edits.last(),
            Some(Edit::Property {
                name: "MovementPreset",
                ..
            })
        ));
        for edit in edits.into_iter().rev() {
            if let Edit::Property { id, name, before } = edit {
                world.set_property(id, name, before).unwrap();
            }
        }
        for (name, expected) in MOVEMENT_PRESETS[0].properties() {
            assert_eq!(value(&world, id, name), expected, "{name}");
        }
        assert_eq!(
            value(&world, id, "MovementPreset"),
            Value::String("Classic".into())
        );
    }

    #[test]
    fn only_material_and_movement_preset_write_others() {
        assert!(writes_others("Material") && writes_others("MovementPreset"));
        assert!(!writes_others("WalkSpeed"));
        assert_eq!(
            written_by("MovementPreset", &Value::String("Arcade".into())).len(),
            PRESET_PROPERTIES.len()
        );
        assert!(written_by("MovementPreset", &Value::String(CUSTOM.into())).is_empty());
    }
}
