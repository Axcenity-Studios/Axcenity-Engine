//! Which properties are lengths, so Properties shows them in the unit
//! chosen for lengths (Settings > Viewport > Units; `docs/editor/units.md`)
//! and reads a bare number typed into them in that unit. What's stored
//! stays in units.

use axcenity_core::ClassName;

/// Whether `class`'s `name` is a length (or, for a vector, each axis is).
/// Angles, counts, shares and screen sizes aren't, even when their name
/// says Size or Width.
pub fn is_length(class: ClassName, name: &str) -> bool {
    use ClassName as C;
    match name {
        // Where things are and how big: a part's, a sketch point's, a
        // sound's. A post effect's or a particle's Size is a share or a
        // curve, and a UI element's is a UDim2 (never a length box).
        "Position" | "Size" => !matches!(
            class,
            C::VignetteEffect | C::FilmGrainEffect | C::ParticleEmitter
        ),
        // Floor plans.
        "WallHeight" | "WallThickness" | "FloorThickness" | "Sill" | "Rise" | "StepHeight"
        | "LandingDepth" | "Nosing" | "RailingHeight" | "Overhang" => true,
        "Start" | "End" => matches!(
            class,
            C::PlanWall | C::PlanStair | C::PlanRailing | C::PlanFence
        ),
        "Point" | "LabelOffset" => class == C::PlanRoom,
        "Height" | "Width" => matches!(
            class,
            C::PlanWall
                | C::PlanRoof
                | C::PlanOpening
                | C::PlanStair
                | C::PlanRailing
                | C::PlanFence
                | C::RectLight
                | C::TerrainPath
        ),
        "Thickness" => matches!(class, C::PlanWall | C::PlanRoof),
        "BracketSpacing" | "BracketHeight" | "GableAccentWidth" | "BreakHeight" | "Parapet" => {
            class == C::PlanRoof
        }
        "Base" => matches!(class, C::PlanRailing | C::PlanRoof | C::PlanStair),
        "Spacing" => matches!(
            class,
            C::PlanRailing | C::ScatterRule | C::SplineScatter | C::LightProbeVolume
        ),
        // Sketches.
        "Center" | "InTangent" | "OutTangent" | "Diameter" | "Depth" | "HeadDiameter"
        | "HeadDepth" | "CornerRadius" | "JoinRadius" | "EdgeSize" | "ShellThickness"
        | "StartOffset" | "PatternSpacing" | "PatternCenter" => true,
        "Distance" => class == C::Extrude,
        "Radius" => matches!(class, C::SketchProfile | C::VehicleWheel),
        // A station's platforms, and a railway's own.
        "PlatformLength" => matches!(class, C::Station | C::TerrainPath),
        // A texture's size on a surface, and how far a light reaches.
        "TileSize" => true,
        "Range" => matches!(class, C::PointLight | C::SpotLight | C::RectLight),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_distances_are_lengths_and_angles_and_shares_are_not() {
        assert!(is_length(ClassName::Part, "Size"));
        assert!(is_length(ClassName::Part, "Position"));
        assert!(is_length(ClassName::PlanWall, "Height"));
        assert!(is_length(ClassName::Station, "PlatformLength"));
        assert!(is_length(ClassName::PlanStair, "Rise"));
        // A sloped wall's or railing's rise and where a stair's foot stands.
        assert!(is_length(ClassName::PlanWall, "Rise"));
        assert!(is_length(ClassName::PlanRailing, "Rise"));
        assert!(is_length(ClassName::PlanStair, "Base"));
        assert!(is_length(ClassName::PointLight, "Range"));
        assert!(is_length(ClassName::SketchHole, "Diameter"));
        assert!(!is_length(ClassName::Part, "Orientation"));
        assert!(!is_length(ClassName::PlanOpening, "Offset"));
        assert!(!is_length(ClassName::VignetteEffect, "Size"));
        assert!(!is_length(ClassName::OutlineEffect, "Thickness"));
        assert!(!is_length(ClassName::PlanRoof, "Pitch"));
    }
}
