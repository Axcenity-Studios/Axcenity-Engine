//! The engine's own description of Instance properties (roadmap R25,
//! feature expansion AE-00.1), so scripts, the editor, world files and the
//! network read one list instead of each keeping a copy.
//!
//! This first part is the registry of the enums that properties hold as
//! [`Value::EnumItem`](crate::Value::EnumItem): a hinge's `ActuatorType`, a
//! Weather's `Precipitation`. [`World::set_property`](crate::World::set_property)
//! and world files refuse an item its enum doesn't have, or an item of
//! another enum. The enums with a type of their own (`Material`, `PartType`,
//! `TextureChannel`, `ParticleType`, `ToneMapping`) are checked by that type
//! and stay out of it, and enums no property holds (`KeyCode`, the graphics
//! settings, `RaycastFilterType`) stay with the scripts that use them.
//!
//! Adding a property that holds a new enum: add the enum here, and
//! `schema_tests` checks that every property's default names a registered
//! enum and one of its items.

use crate::value::EnumItem;

/// An enum that properties hold as `Value::EnumItem`, with its items in the
/// order the editor's dropdown and `Enum.X:GetEnumItems()` show them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PropertyEnum {
    pub name: &'static str,
    pub items: &'static [&'static str],
}

/// Every enum that a property holds as `Value::EnumItem`.
pub const PROPERTY_ENUMS: &[PropertyEnum] = &[
    // What drives a hinge, prismatic or cylindrical constraint (Phase 36).
    PropertyEnum {
        name: "ActuatorType",
        items: &["None", "Motor", "Servo"],
    },
    // The axes a mover's vector is in (Phase 37).
    PropertyEnum {
        name: "ActuatorRelativeTo",
        items: &["Attachment0", "Attachment1", "World"],
    },
    // What an align follows: Attachment1, or its own target (Phase 37).
    PropertyEnum {
        name: "PositionAlignmentMode",
        items: ALIGNMENT_MODES,
    },
    PropertyEnum {
        name: "OrientationAlignmentMode",
        items: ALIGNMENT_MODES,
    },
    // How a Fracture's pieces are spread (Phase 42).
    PropertyEnum {
        name: "FracturePattern",
        items: &["Uniform", "Impact"],
    },
    // What a MeshPart or UnionPart collides as (Phase 50, R15.2).
    PropertyEnum {
        name: "CollisionFidelity",
        items: &["Default", "Box", "Hull", "PreciseConvexDecomposition"],
    },
    // How a Model streams (Phase 80).
    PropertyEnum {
        name: "ModelStreamingMode",
        items: &crate::streaming::STREAMING_MODES,
    },
    // Which InteractPrompts in reach show (Phase 44).
    PropertyEnum {
        name: "ProximityPromptExclusivity",
        items: &["OnePerButton", "OneGlobally", "AlwaysShow"],
    },
    // The room a ReverbZone sounds like (Phase 52).
    PropertyEnum {
        name: "ReverbType",
        items: &crate::sound::REVERB_TYPES,
    },
    // How a spatial Sound gets quieter with distance (G8).
    PropertyEnum {
        name: "RollOffMode",
        items: &crate::sound::ROLL_OFF_MODES,
    },
    // What a Weather lets fall (graphics Phase 27).
    PropertyEnum {
        name: "Precipitation",
        items: &["None", "Rain", "Snow"],
    },
    // How a SplinePoint's handles are made, and what a SplineFollower does
    // at the ends of its spline (Phase 73).
    PropertyEnum {
        name: "SplineTangentMode",
        items: &crate::spline::TangentMode::NAMES,
    },
    PropertyEnum {
        name: "SplineFollowMode",
        items: &["Loop", "PingPong", "Once"],
    },
    // A BuildingGenerator's roof (procedural worlds PW6).
    PropertyEnum {
        name: "BuildingRoofStyle",
        items: &["Flat", "Gable"],
    },
    // How an Effect changes what it changes (Phase 76).
    PropertyEnum {
        name: "EffectOperation",
        items: &["Add", "Multiply"],
    },
    // A part's face: a Decal's `Face` (Phase 75).
    PropertyEnum {
        name: "NormalId",
        items: &["Right", "Top", "Back", "Left", "Bottom", "Front"],
    },
    // Where a ParticleEmitter's particles are born and which way they head
    // (roadmap R17.2, R17.2b).
    PropertyEnum {
        name: "ParticleEmitterShape",
        items: &["Box", "Sphere", "Cylinder", "Disc"],
    },
    PropertyEnum {
        name: "ParticleEmitterShapeStyle",
        items: &["Volume", "Surface"],
    },
    PropertyEnum {
        name: "ParticleEmitterShapeInOut",
        items: &["Outward", "Inward", "InAndOut"],
    },
    // When a sub-emitter gives off particles (roadmap R17.4).
    PropertyEnum {
        name: "ParticleEmitterEmitOn",
        items: &["Always", "Birth", "Death", "Collision"],
    },
    // A particle texture's frames (roadmap R17.2c).
    PropertyEnum {
        name: "ParticleFlipbookLayout",
        items: &["None", "Grid2x2", "Grid4x4", "Grid8x8"],
    },
    PropertyEnum {
        name: "ParticleFlipbookMode",
        items: &["Loop", "OneShot", "PingPong", "Random"],
    },
];

/// `PositionAlignmentMode`'s and `OrientationAlignmentMode`'s items.
const ALIGNMENT_MODES: &[&str] = &["OneAttachment", "TwoAttachment"];

/// The registered enum named `name`.
pub fn property_enum(name: &str) -> Option<&'static PropertyEnum> {
    PROPERTY_ENUMS.iter().find(|e| e.name == name)
}

/// The items of the registered enum named `name`, in order.
pub fn enum_items(name: &str) -> Option<&'static [&'static str]> {
    property_enum(name).map(|e| e.items)
}

/// Why an enum item can't go in a property.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum EnumItemError {
    /// The item belongs to another enum: `FracturePattern.Uniform` given
    /// for an `ActuatorType`.
    #[error("expected an item of {expected}, not {given}.{item}")]
    WrongEnum {
        expected: String,
        given: String,
        item: String,
    },
    /// The enum has no item of that name.
    #[error("{enum_name} has no item `{item}`; it has {}", items.join(", "))]
    UnknownItem {
        enum_name: String,
        item: String,
        items: &'static [&'static str],
    },
}

/// Whether `item` can go in a property that holds a `expected` item.
/// Items of an enum that isn't registered are taken as they are.
pub fn check_item(expected: &str, item: &EnumItem) -> Result<(), EnumItemError> {
    if item.enum_name != expected {
        return Err(EnumItemError::WrongEnum {
            expected: expected.to_owned(),
            given: item.enum_name.clone(),
            item: item.item.clone(),
        });
    }
    match enum_items(expected) {
        Some(items) if !items.contains(&item.item.as_str()) => Err(EnumItemError::UnknownItem {
            enum_name: expected.to_owned(),
            item: item.item.clone(),
            items,
        }),
        _ => Ok(()),
    }
}

#[cfg(test)]
#[path = "schema_tests.rs"]
mod tests;
