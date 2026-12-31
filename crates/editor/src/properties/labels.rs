//! Plain words for some classes' settings (the building tools', a
//! Rope's, a Cloth's): which sections a floor plan's, a sketch's, a rope's
//! or a cloth's objects show in Properties, the name each setting
//! goes by there, and which are rare enough to wait under Advanced.
//!
//! The code name (`StepHeight`) is what scripts use, so it stays in the
//! hover; the panel shows the plain one ("Max step height"). Classes not
//! listed here keep their property names as they are.

use axcenity_core::ClassName;
use axcenity_locale::tr_key;

/// One section: its title and its settings, each with the name it's shown by.
pub type LabeledSection = (&'static str, &'static [(&'static str, &'static str)]);

/// How one class's settings are laid out in Properties.
pub struct Layout {
    pub class: ClassName,
    /// In panel order.
    pub sections: &'static [LabeledSection],
    /// Shown under Advanced, closed until opened.
    pub advanced: &'static [(&'static str, &'static str)],
}

/// Section titles. "Placement", "Appearance" and "Behavior" are the
/// titles other classes use too.
const PLACEMENT: &str = tr_key("Placement");
const LOOK: &str = tr_key("Appearance");
/// A floor plan lamp's light: when it's on, how bright, how warm.
const LIGHT: &str = tr_key("Light");
const LAMP: &[(&str, &str)] = &[
    ("Switch", tr_key("When it's on")),
    ("Brightness", tr_key("Brightness")),
    ("Temperature", tr_key("Warmth (kelvin)")),
];

const MATERIAL: (&str, &str) = ("Material", tr_key("Material"));
const COLOR: (&str, &str) = ("Color", tr_key("Color"));
const MATERIAL_FILE: (&str, &str) = ("MaterialVariant", tr_key("Material file"));
const POSITION: (&str, &str) = ("Position", tr_key("Position"));
const ORIENTATION: (&str, &str) = ("Orientation", tr_key("Orientation"));
/// The sketch items' formulas: one line a setting, worked out from the
/// parameters (the Sketch panel edits them line by line).
const FORMULAS: (&str, &str) = ("Formulas", tr_key("Formulas"));
/// A sketch feature's or hole's switch: off, it makes and cuts nothing.
const FEATURE_ON: (&str, &str) = ("Enabled", tr_key("On"));
/// Copies of a sketch solid or hole in a row, a grid or a circle.
const PATTERN: LabeledSection = (
    tr_key("Pattern"),
    &[
        ("Pattern", tr_key("Pattern")),
        ("PatternCount", tr_key("Copies")),
        ("PatternRows", tr_key("Rows")),
        ("PatternSpacing", tr_key("Spacing")),
        ("PatternCenter", tr_key("Center")),
        ("PatternAngle", tr_key("Angle")),
    ],
);

pub const LAYOUTS: &[Layout] = &[
    Layout {
        class: ClassName::FloorPlan,
        sections: &[
            (
                tr_key("Walls"),
                &[
                    ("WallHeight", tr_key("Wall height")),
                    ("WallThickness", tr_key("Wall thickness")),
                    ("WallMaterial", tr_key("Wall material")),
                    ("WallColor", tr_key("Wall color")),
                    ("TrimColor", tr_key("Frame color")),
                ],
            ),
            (
                tr_key("Outside walls"),
                &[
                    ("Cladding", tr_key("Clad the outside")),
                    ("CladdingMaterial", tr_key("Cladding material")),
                    ("CladdingColor", tr_key("Cladding color")),
                    ("CladdingThickness", tr_key("Cladding thickness")),
                    ("PlinthHeight", tr_key("Plinth height")),
                    ("PlinthMaterial", tr_key("Plinth material")),
                    ("PlinthColor", tr_key("Plinth color")),
                ],
            ),
            (
                tr_key("Foundation"),
                &[
                    ("Foundation", tr_key("Foundation under the walls")),
                    ("FoundationDepth", tr_key("Foundation depth")),
                    ("FoundationBelowGround", tr_key("Depth below ground")),
                    ("FoundationMaterial", tr_key("Foundation material")),
                    ("FoundationColor", tr_key("Foundation color")),
                ],
            ),
            // Vents and service details.
            (tr_key("Vents"), &[("SoffitVents", tr_key("Soffit vents"))]),
            (tr_key("Play"), &[("Breakable", tr_key("Breaks when hit"))]),
            (PLACEMENT, &[POSITION, ORIENTATION]),
            (
                tr_key("Wall finishes"),
                &[
                    ("OutsideFinish", tr_key("Outside finish")),
                    ("OutsideFinishColor", tr_key("Outside tint")),
                    ("InsideFinish", tr_key("Inside finish")),
                    ("InsideFinishColor", tr_key("Inside tint")),
                ],
            ),
        ],
        advanced: &[
            ("WallMaterialVariant", tr_key("Wall material file")),
            ("TrimMaterialVariant", tr_key("Frame material file")),
            ("TrimSheet", tr_key("Trim sheet")),
            ("CladdingMaterialVariant", tr_key("Cladding material file")),
            ("FloorThickness", tr_key("Floor and ceiling thickness")),
            ("CanCollide", tr_key("Can collide")),
        ],
    },
    // How the game's prompts look: a template, laid out by what changes.
    Layout {
        class: ClassName::PromptStyle,
        sections: &[
            (
                tr_key("Size and place"),
                &[
                    ("Size", tr_key("Size")),
                    ("Placement", tr_key("Shows")),
                    ("Offset", tr_key("Moved by (pixels)")),
                ],
            ),
            (
                tr_key("Background"),
                &[
                    ("ShowBackground", tr_key("Show background")),
                    ("BackgroundColor", tr_key("Background color")),
                    ("BackgroundTransparency", tr_key("Background see-through")),
                    ("CornerRadius", tr_key("Corner rounding")),
                ],
            ),
            (
                tr_key("Text"),
                &[
                    ("ShowObjectText", tr_key("Name the object")),
                    ("TextColor", tr_key("Text color")),
                ],
            ),
            (
                tr_key("Key"),
                &[
                    ("KeyColor", tr_key("Key color")),
                    ("KeyTextColor", tr_key("Key letter color")),
                    ("RingColor", tr_key("Hold ring color")),
                ],
            ),
        ],
        advanced: &[],
    },
    // A tree line or scatter along a spline: what people change most
    // first (the plant walk, 2026-12-29: Spacing was under Other, below the
    // bottom of a 1080p Properties panel).
    Layout {
        class: ClassName::SplineScatter,
        sections: &[
            (
                tr_key("Tree line"),
                &[
                    ("Spacing", tr_key("Spacing")),
                    ("Models", tr_key("Models")),
                    ("ScaleRange", tr_key("Size range")),
                    ("Offset", tr_key("Spread to the sides")),
                    ("RotationRange", tr_key("Turn range")),
                    ("Seed", tr_key("Seed")),
                ],
            ),
            (
                tr_key("Fill inside"),
                &[
                    ("FillInside", tr_key("Fill inside")),
                    ("Density", tr_key("Per 100 square units")),
                ],
            ),
            (
                tr_key("Ground"),
                &[
                    ("AlignToSurface", tr_key("Stand up from the ground")),
                    ("MaxSlope", tr_key("Steepest slope")),
                    ("CanCollide", tr_key("Can collide")),
                ],
            ),
        ],
        advanced: &[
            ("RemovedSpots", tr_key("Trees taken away")),
            ("MovedSpots", tr_key("Trees moved")),
        ],
    },
    // A clipped hedge along its spline (`docs/editor/hedges.md`).
    Layout {
        class: ClassName::Hedge,
        sections: &[
            (
                tr_key("Hedge"),
                &[
                    ("Look", tr_key("Look")),
                    ("Height", tr_key("Height")),
                    ("Width", tr_key("Width")),
                    ("Round", tr_key("Rounded top edges")),
                    ("Growth", tr_key("Grown since its clip")),
                    ("Seed", tr_key("Seed")),
                ],
            ),
            (
                LOOK,
                &[
                    ("CastShadow", tr_key("Casts a shadow")),
                    ("CanCollide", tr_key("Can collide")),
                ],
            ),
        ],
        advanced: &[],
    },
    // A simulated rope (AP6) and its own model along it (custom mesh ropes).
    Layout {
        class: ClassName::Rope,
        sections: &[
            (
                tr_key("Rope"),
                &[
                    ("Attachment0", tr_key("Tied to")),
                    ("Attachment1", tr_key("Other end tied to")),
                    ("Length", tr_key("Length")),
                    ("Thickness", tr_key("Thickness")),
                    ("Enabled", tr_key("Enabled")),
                ],
            ),
            (
                LOOK,
                &[
                    COLOR,
                    MATERIAL,
                    ("LinkMesh", tr_key("Model along it")),
                    ("LinkStyle", tr_key("Model laid as")),
                    ("LinkLength", tr_key("Model spacing")),
                    ("LinkTwist", tr_key("Turn per link")),
                ],
            ),
            (
                tr_key("Physics"),
                &[
                    ("Mass", tr_key("Mass")),
                    ("Stiffness", tr_key("Stretch stiffness")),
                    ("BendStiffness", tr_key("Bend stiffness")),
                    ("Damping", tr_key("Swing damping")),
                    ("WindAffected", tr_key("Blown by wind")),
                    ("Folds", tr_key("Fold depth")),
                    ("CanCollide", tr_key("Can collide")),
                ],
            ),
        ],
        advanced: &[("Segments", tr_key("Simulated pieces"))],
    },
    // A simulated cloth (AP6): flags, banners, curtains, capes.
    Layout {
        class: ClassName::Cloth,
        sections: &[
            (
                tr_key("Cloth"),
                &[
                    ("Attachment0", tr_key("Top edge from")),
                    ("Attachment1", tr_key("Top edge to")),
                    ("Height", tr_key("Hangs down")),
                    ("Pinned", tr_key("Held")),
                    ("Enabled", tr_key("Enabled")),
                ],
            ),
            (
                LOOK,
                &[COLOR, MATERIAL, ("Transparency", tr_key("Transparency"))],
            ),
            (
                tr_key("Physics"),
                &[
                    ("Mass", tr_key("Mass")),
                    ("Stiffness", tr_key("Stretch stiffness")),
                    ("BendStiffness", tr_key("Bend stiffness")),
                    ("Damping", tr_key("Swing damping")),
                    ("WindAffected", tr_key("Blown by wind")),
                    ("CanCollide", tr_key("Can collide")),
                ],
            ),
        ],
        advanced: &[
            ("Resolution", tr_key("Points across")),
            ("Thickness", tr_key("Thickness")),
        ],
    },
    // A worn garment simulated as cloth (AP6).
    Layout {
        class: ClassName::ClothSimulation,
        sections: &[(
            tr_key("Cloth"),
            &[
                ("Enabled", tr_key("Enabled")),
                ("Looseness", tr_key("Looseness")),
                ("Stiffness", tr_key("Stretch stiffness")),
                ("Damping", tr_key("Swing damping")),
                ("WindAffected", tr_key("Blown by wind")),
                ("Folds", tr_key("Folds where the body bends")),
            ],
        )],
        advanced: &[],
    },
    // PlayerSetup (`StarterPlayer`): how every player's character starts.
    Layout {
        class: ClassName::StarterPlayer,
        sections: &[(
            tr_key("Characters"),
            &[
                ("StarterCharacter", tr_key("Character")),
                ("CharacterFootPlacement", tr_key("Plant feet")),
                ("CharacterReactions", tr_key("React to surroundings")),
                ("CharacterFighting", tr_key("Players fight hand to hand")),
            ],
        )],
        advanced: &[],
    },
    Layout {
        class: ClassName::PlanWall,
        sections: &[(
            tr_key("Wall"),
            &[
                ("Height", tr_key("Height")),
                ("Thickness", tr_key("Thickness")),
                ("Rise", tr_key("Top rises by")),
            ],
        )],
        // The finish tiles lead Properties for selected walls
        // (`app/wall_finishes.rs`); these are the same values as rows.
        advanced: &[
            ("OutsideFinish", tr_key("Outside finish")),
            ("OutsideFinishColor", tr_key("Outside tint")),
            ("InsideFinish", tr_key("Inside finish")),
            ("InsideFinishColor", tr_key("Inside tint")),
            ("Start", tr_key("Start point")),
            ("End", tr_key("End point")),
        ],
    },
    Layout {
        class: ClassName::PlanOpening,
        sections: &[
            (
                tr_key("Opening"),
                &[
                    ("Kind", tr_key("Kind")),
                    // How players open it, first: the game jobs walk's
                    // beginner looked for "opens when I walk up" here.
                    ("Opens", tr_key("Opens")),
                    ("Width", tr_key("Width")),
                    ("Height", tr_key("Height")),
                    ("Sill", tr_key("Above floor")),
                    ("Offset", tr_key("Along the wall")),
                    ("Top", tr_key("Top shape")),
                    ("TopRise", tr_key("Arch rise")),
                    ("ShapePoints", tr_key("Shape points")),
                    ("Transom", tr_key("Transom lights")),
                ],
            ),
            (
                tr_key("Head and sill"),
                &[
                    ("Casing", tr_key("Casing")),
                    ("HeadStyle", tr_key("Head outside")),
                    ("SillStyle", tr_key("Sill outside")),
                ],
            ),
            (
                tr_key("Door"),
                &[
                    ("Leaves", tr_key("Door leaves")),
                    ("DoorStyle", tr_key("Door style")),
                    ("Hinge", tr_key("Hinge side")),
                    ("Operation", tr_key("Opens by")),
                    ("GarageStyle", tr_key("Garage door panels")),
                    ("GarageWindows", tr_key("Garage door window row")),
                    ("Flip", tr_key("Flip sides")),
                    ("LeafColor", tr_key("Door color")),
                ],
            ),
            (
                tr_key("Door hardware"),
                &[
                    ("HandleModel", tr_key("Handle model")),
                    ("DeadboltModel", tr_key("Deadbolt model")),
                    ("KickplateModel", tr_key("Kickplate model")),
                ],
            ),
            // What's by a door outside.
            (
                tr_key("By the door"),
                &[
                    ("PorchLight", tr_key("Porch light")),
                    ("Doorbell", tr_key("Doorbell")),
                    ("HouseNumber", tr_key("House number")),
                    ("Mailbox", tr_key("Mailbox")),
                    ("Stoop", tr_key("Stoop")),
                    ("FixtureColor", tr_key("Fixture color")),
                ],
            ),
            (
                tr_key("Glass"),
                &[
                    ("Glazed", tr_key("Has glass")),
                    ("Glass", tr_key("Glass type")),
                    ("PanesAcross", tr_key("Panes across")),
                    ("PanesUp", tr_key("Panes up")),
                    ("Grille", tr_key("Grille")),
                    ("StainedPattern", tr_key("Stained glass pattern")),
                ],
            ),
            (
                tr_key("Window"),
                &[
                    ("WindowType", tr_key("Window type")),
                    ("Stool", tr_key("Inside sill and apron")),
                    ("Dressing", tr_key("Curtains or blind")),
                    ("DressingColor", tr_key("Curtain color")),
                    ("Shutters", tr_key("Shutter model")),
                    ("ShutterColor", tr_key("Shutter color")),
                ],
            ),
            (
                tr_key("Awning or canopy"),
                &[
                    ("Canopy", tr_key("Style")),
                    ("CanopyDepth", tr_key("Depth")),
                    ("CanopySides", tr_key("Closed sides")),
                    ("CanopyValance", tr_key("Valance")),
                    ("CanopyColor", tr_key("Color")),
                    ("CanopyStripeColor", tr_key("Stripe color")),
                ],
            ),
            (
                tr_key("Play"),
                &[
                    // Doors and windows that open both swing by these.
                    ("IsOpen", tr_key("Is open")),
                    ("SwingAngle", tr_key("Swing angle")),
                    ("Open", tr_key("Ajar while shut")),
                    ("IsLocked", tr_key("Is locked")),
                    ("Interactive", tr_key("Can be opened")),
                    ("KeyItem", tr_key("Key item")),
                ],
            ),
        ],
        advanced: &[
            ("Wall", tr_key("Wall")),
            ("Model", tr_key("Model file")),
            ("LeafMaterialVariant", tr_key("Door material file")),
        ],
    },
    Layout {
        class: ClassName::PlanRoom,
        sections: &[
            (
                tr_key("Floor"),
                &[
                    ("Floor", tr_key("Floor")),
                    ("FloorMaterial", tr_key("Floor material")),
                    ("FloorColor", tr_key("Floor color")),
                ],
            ),
            (
                tr_key("Ceiling"),
                &[
                    ("Ceiling", tr_key("Ceiling")),
                    ("CeilingColor", tr_key("Ceiling color")),
                    ("HasRoof", tr_key("Roof over it")),
                ],
            ),
            (
                tr_key("Walls"),
                &[
                    ("PaintWalls", tr_key("Paint the walls")),
                    ("WallPaint", tr_key("Wall paint")),
                    ("Baseboard", tr_key("Baseboards")),
                    ("Crown", tr_key("Crown moulding")),
                ],
            ),
            (
                tr_key("Wall finishes"),
                &[
                    ("WallFinish", tr_key("Wall finish")),
                    ("WallFinishColor", tr_key("Wall finish tint")),
                ],
            ),
        ],
        advanced: &[
            ("FloorMaterialVariant", tr_key("Floor material file")),
            ("Roof", tr_key("Own roof")),
            ("Point", tr_key("Point inside")),
            ("LabelOffset", tr_key("Label offset")),
        ],
    },
    Layout {
        class: ClassName::PlanStair,
        sections: &[
            (
                tr_key("Stairs"),
                &[
                    ("Shape", tr_key("Shape")),
                    ("Turn", tr_key("Turns")),
                    ("Width", tr_key("Width")),
                    ("Rise", tr_key("Climb")),
                    ("LandingDepth", tr_key("Landing depth")),
                    ("OpenRisers", tr_key("Open risers")),
                    // Stair styles and undersides.
                    ("Style", tr_key("Style")),
                    ("Underside", tr_key("Underneath")),
                ],
            ),
            (
                tr_key("Railing"),
                &[
                    ("Railing", tr_key("Railing")),
                    ("RailingStyle", tr_key("Railing style")),
                    ("WellRailing", tr_key("Railing round the stairwell")),
                    ("WallHandrail", tr_key("Handrail on the wall")),
                ],
            ),
            (
                LOOK,
                &[
                    MATERIAL,
                    COLOR,
                    ("RiserColor", tr_key("Riser color")),
                    ("SideColor", tr_key("Side color")),
                ],
            ),
        ],
        advanced: &[
            ("StepHeight", tr_key("Max step height")),
            ("Base", tr_key("Foot stands at")),
            ("Nosing", tr_key("Nosing")),
            ("RailingHeight", tr_key("Railing height")),
            ("HandrailReturn", tr_key("Handrail return")),
            ("Solid", tr_key("Solid underneath")),
            ("SmoothCollision", tr_key("Smooth to walk on")),
            ("Start", tr_key("Foot")),
            ("End", tr_key("End of the first flight")),
            MATERIAL_FILE,
            ("RiserMaterialVariant", tr_key("Riser material file")),
            ("SideMaterialVariant", tr_key("Side material file")),
        ],
    },
    Layout {
        class: ClassName::PlanRailing,
        sections: &[
            (
                tr_key("Railing"),
                &[
                    ("Style", tr_key("Style")),
                    ("Height", tr_key("Height")),
                    ("Spacing", tr_key("Baluster spacing")),
                    ("Rise", tr_key("Rises by")),
                ],
            ),
            (LOOK, &[MATERIAL, COLOR]),
        ],
        advanced: &[
            ("Base", tr_key("Stands at height")),
            ("Start", tr_key("Start point")),
            ("End", tr_key("End point")),
            MATERIAL_FILE,
        ],
    },
    Layout {
        class: ClassName::PlanFence,
        sections: &[
            (
                tr_key("Fence"),
                &[
                    ("Style", tr_key("Style")),
                    ("Height", tr_key("Height")),
                    ("Slope", tr_key("On a slope")),
                    ("Gate", tr_key("Gate")),
                    ("GateAt", tr_key("Gate position")),
                ],
            ),
            (LOOK, &[MATERIAL, COLOR]),
        ],
        advanced: &[
            ("Start", tr_key("Start point")),
            ("End", tr_key("End point")),
            MATERIAL_FILE,
        ],
    },
    Layout {
        class: ClassName::PlanRamp,
        sections: &[
            (
                tr_key("Ramp"),
                &[
                    ("Width", tr_key("Width")),
                    ("Rise", tr_key("Climb")),
                    ("Slope", tr_key("Steepest: 1 up in")),
                    ("MostRise", tr_key("Climb between landings")),
                    ("LandingLength", tr_key("Landing length")),
                    ("Underside", tr_key("Underneath")),
                ],
            ),
            (
                tr_key("Railing"),
                &[
                    ("Railing", tr_key("Railing")),
                    ("RailingStyle", tr_key("Railing style")),
                    ("RailingHeight", tr_key("Railing height")),
                ],
            ),
            (LOOK, &[MATERIAL, COLOR]),
        ],
        advanced: &[
            ("Base", tr_key("Foot stands at")),
            ("Start", tr_key("Foot")),
            ("End", tr_key("Top")),
            MATERIAL_FILE,
        ],
    },
    Layout {
        class: ClassName::PlanColumn,
        sections: &[
            (
                tr_key("Column"),
                &[
                    ("Shape", tr_key("Shape")),
                    ("Width", tr_key("Width")),
                    ("Height", tr_key("Height (0: the walls')")),
                    ("Trim", tr_key("Base and cap")),
                ],
            ),
            (LOOK, &[MATERIAL, COLOR]),
        ],
        advanced: &[
            ("Base", tr_key("Foot stands at")),
            ("Point", tr_key("Stands at")),
            MATERIAL_FILE,
        ],
    },
    Layout {
        class: ClassName::PlanSkylight,
        sections: &[(
            tr_key("Skylight"),
            &[
                ("Width", tr_key("Width along the eave")),
                ("Length", tr_key("Length up the slope")),
                ("Glass", tr_key("Glass type")),
                ("Color", tr_key("Curb color")),
            ],
        )],
        advanced: &[("Point", tr_key("Stands at"))],
    },
    Layout {
        class: ClassName::PlanChimney,
        sections: &[
            (
                tr_key("Chimney"),
                &[
                    ("Width", tr_key("Width across its face")),
                    ("Depth", tr_key("Depth")),
                    ("ExtraHeight", tr_key("Taller by")),
                    ("Pots", tr_key("Pots")),
                    ("Corbel", tr_key("Corbelled top")),
                    ("Cap", tr_key("Rain cap")),
                ],
            ),
            (LOOK, &[MATERIAL, COLOR]),
        ],
        advanced: &[
            ("Point", tr_key("Stands at")),
            MATERIAL_FILE,
            ("Model", tr_key("Model above the roof")),
        ],
    },
    Layout {
        class: ClassName::PlanFixture,
        sections: &[
            (
                tr_key("Wall fixture"),
                &[
                    ("Kind", tr_key("Fixture")),
                    ("Height", tr_key("Middle above the ground")),
                    ("Flip", tr_key("On the other side")),
                ],
            ),
            (LIGHT, LAMP),
            (LOOK, &[COLOR]),
        ],
        advanced: &[
            ("Wall", tr_key("On the wall")),
            ("Offset", tr_key("Along the wall")),
        ],
    },
    Layout {
        class: ClassName::PlanCeilingLight,
        sections: &[
            (
                tr_key("Ceiling light"),
                &[
                    ("Kind", tr_key("Light")),
                    ("Drop", tr_key("Pendant hangs down")),
                    ("Height", tr_key("Ceiling above the floor")),
                ],
            ),
            (LIGHT, LAMP),
            (LOOK, &[COLOR]),
        ],
        advanced: &[("Point", tr_key("Hangs over"))],
    },
    Layout {
        class: ClassName::PlanBay,
        sections: &[
            (
                tr_key("Bay window"),
                &[
                    ("Shape", tr_key("Shape")),
                    ("Width", tr_key("Width along the wall")),
                    ("Depth", tr_key("Out from the wall")),
                    ("SideAngle", tr_key("Side angle")),
                    ("Lights", tr_key("Windows round a bow")),
                ],
            ),
            (
                tr_key("Base and windows"),
                &[
                    ("Base", tr_key("Base")),
                    ("Knee", tr_key("Base under the sill")),
                    ("Panels", tr_key("Under the sill")),
                    ("Sill", tr_key("Sill above the floor")),
                    ("WindowHeight", tr_key("Window height")),
                    ("MatchHouseWindows", tr_key("Windows like the house's")),
                    ("WindowType", tr_key("Window type")),
                ],
            ),
            (
                tr_key("Roof"),
                &[
                    ("Roof", tr_key("Roof")),
                    ("RoofPitch", tr_key("Roof pitch")),
                    ("MatchHouseRoof", tr_key("Roofing like the house's")),
                    ("RoofCovering", tr_key("Roofing")),
                ],
            ),
        ],
        advanced: &[
            ("Wall", tr_key("On the wall")),
            ("Offset", tr_key("Along the wall")),
            ("Flip", tr_key("On the other side")),
        ],
    },
    Layout {
        class: ClassName::PlanBalcony,
        sections: &[
            (
                tr_key("Balcony"),
                &[
                    ("Kind", tr_key("Kind")),
                    ("Brackets", tr_key("Brackets")),
                    ("Width", tr_key("Width along the wall")),
                    ("Depth", tr_key("Out from the wall")),
                ],
            ),
            (
                tr_key("Railing"),
                &[
                    ("RailingStyle", tr_key("Railing style")),
                    ("RailingHeight", tr_key("Railing height")),
                    ("MetalColor", tr_key("Metal color")),
                ],
            ),
            (
                tr_key("Look"),
                &[
                    ("Material", tr_key("Material")),
                    ("MaterialVariant", tr_key("Material file")),
                    ("Color", tr_key("Color")),
                ],
            ),
        ],
        advanced: &[
            ("Wall", tr_key("On the wall")),
            ("Offset", tr_key("Along the wall")),
            ("Flip", tr_key("On the other side")),
        ],
    },
    Layout {
        class: ClassName::PlanGutter,
        sections: &[(tr_key("Gutter"), &[("Point", tr_key("By the eave at"))])],
        advanced: &[],
    },
    Layout {
        class: ClassName::PlanDownspout,
        sections: &[(
            tr_key("Downspout"),
            &[
                ("Point", tr_key("Under the gutter at")),
                ("Head", tr_key("Head")),
                ("HeadModel", tr_key("Head model")),
            ],
        )],
        advanced: &[],
    },
    Layout {
        class: ClassName::PlanBeam,
        sections: &[
            (
                tr_key("Beam"),
                &[
                    ("Top", tr_key("Top at (0: the walls')")),
                    ("Depth", tr_key("Depth")),
                    ("Width", tr_key("Width")),
                ],
            ),
            (LOOK, &[MATERIAL, COLOR]),
        ],
        advanced: &[
            ("Start", tr_key("Start point")),
            ("End", tr_key("End point")),
            MATERIAL_FILE,
        ],
    },
    Layout {
        class: ClassName::PlanPorch,
        sections: &[
            (
                tr_key("Porch"),
                &[
                    ("Depth", tr_key("Depth")),
                    ("Steps", tr_key("Steps down to the ground")),
                ],
            ),
            (
                tr_key("Deck"),
                &[
                    ("Deck", tr_key("Deck")),
                    ("Raised", tr_key("Raised (off: patio on the ground)")),
                    ("Skirt", tr_key("Skirt (off: piers)")),
                    ("Railings", tr_key("Railings")),
                    // Stair handles and railings at creation.
                    ("RailingStyle", tr_key("Railing style")),
                    ("DeckMaterial", tr_key("Material")),
                    ("DeckColor", tr_key("Color")),
                ],
            ),
            (
                tr_key("Posts"),
                &[
                    ("Posts", tr_key("Posts")),
                    ("PostShape", tr_key("Shape")),
                    ("PostWidth", tr_key("Width")),
                    ("PostSpacing", tr_key("Most apart")),
                    ("PostMaterial", tr_key("Material")),
                    ("PostColor", tr_key("Color")),
                ],
            ),
            (
                tr_key("Roof"),
                &[
                    ("Roof", tr_key("Roof")),
                    ("RoofShape", tr_key("Shape")),
                    ("RoofPitch", tr_key("Pitch")),
                    ("MatchHouseRoof", tr_key("Same as house")),
                    ("RoofCovering", tr_key("Covering")),
                ],
            ),
        ],
        advanced: &[
            ("Start", tr_key("Start point")),
            ("End", tr_key("End point")),
            ("DeckMaterialVariant", tr_key("Deck material file")),
            ("PostMaterialVariant", tr_key("Post material file")),
        ],
    },
    Layout {
        class: ClassName::PlanUnderlay,
        sections: &[
            (
                tr_key("Drawing"),
                &[
                    ("File", tr_key("Drawing file")),
                    ("Opacity", tr_key("Opacity")),
                    ("HiddenLayers", tr_key("Hidden layers")),
                    ("Snap", tr_key("Walls snap to it")),
                ],
            ),
            (
                tr_key("Placement"),
                &[
                    ("Offset", tr_key("Origin at")),
                    ("Rotation", tr_key("Turned")),
                    ("Scale", tr_key("Units per drawing unit")),
                ],
            ),
        ],
        advanced: &[],
    },
    Layout {
        class: ClassName::PlanRoof,
        sections: &[
            (
                tr_key("Roof"),
                &[
                    ("Shape", tr_key("Shape")),
                    ("Pitch", tr_key("Pitch")),
                    ("Height", tr_key("Peak height")),
                    ("LowerPitch", tr_key("Lower pitch")),
                    ("BreakHeight", tr_key("Break height")),
                    ("Parapet", tr_key("Parapet height")),
                    ("Overhang", tr_key("Eave overhang")),
                    ("Fascia", tr_key("Fascia board")),
                    ("Gutters", tr_key("Gutters and downspouts")),
                    ("GutterLayout", tr_key("Gutter layout")),
                    ("SplashBlocks", tr_key("Splash blocks")),
                    ("Eaves", tr_key("Under the eaves")),
                    ("RidgeCaps", tr_key("Ridge caps")),
                    ("ValleyFlashing", tr_key("Valley flashing")),
                    // Roof handles.
                    ("GableEnds", tr_key("Gable ends at")),
                ],
            ),
            (
                tr_key("Brackets and ornaments"),
                &[
                    ("Brackets", tr_key("Bracket model")),
                    ("BracketSpacing", tr_key("Bracket spacing")),
                    ("BracketHeight", tr_key("Bracket height")),
                    ("GableAccent", tr_key("Gable peak model")),
                    ("GableAccentWidth", tr_key("Gable peak width")),
                ],
            ),
            (LOOK, &[MATERIAL, COLOR]),
            // Roofing materials.
            (tr_key("Roof covering"), &[("Covering", tr_key("Covering"))]),
            // Belly band.
            (tr_key("Gable trim"), &[("BellyBand", tr_key("Belly band"))]),
            // Vents and service details.
            (
                tr_key("Vents"),
                &[
                    ("GableVent", tr_key("Gable vent")),
                    ("VentPipes", tr_key("Vent pipes")),
                ],
            ),
            // Downspout heads and straps.
            (
                tr_key("Downspout pieces"),
                &[
                    ("DownspoutHead", tr_key("Downspout head")),
                    ("DownspoutHeadModel", tr_key("Head model")),
                    ("DownspoutStrapModel", tr_key("Strap model")),
                ],
            ),
        ],
        advanced: &[
            ("Thickness", tr_key("Thickness")),
            ("Base", tr_key("Sits at height")),
            MATERIAL_FILE,
            // Drawn roofs.
            ("Outline", tr_key("Drawn outline")),
            // Roof trim and flashing choices (the Roof step's rows).
            ("Trim", tr_key("Trim and flashing")),
        ],
    },
    Layout {
        class: ClassName::Sketch,
        sections: &[(PLACEMENT, &[POSITION, ORIENTATION])],
        advanced: &[FORMULAS],
    },
    Layout {
        class: ClassName::SketchProfile,
        sections: &[(
            tr_key("Shape"),
            &[
                ("Shape", tr_key("Shape")),
                ("Size", tr_key("Size")),
                ("Radius", tr_key("Radius")),
                ("Sides", tr_key("Sides")),
                ("CornerRadius", tr_key("Corner radius")),
                ("Center", tr_key("Center")),
                ("Rotation", tr_key("Turn")),
            ],
        )],
        advanced: &[FORMULAS],
    },
    Layout {
        class: ClassName::SketchPoint,
        sections: &[(
            tr_key("Point"),
            &[
                ("Position", tr_key("Position")),
                ("TangentMode", tr_key("Corner")),
                ("CornerRadius", tr_key("Corner radius")),
                ("Lock", tr_key("To next point")),
                ("Length", tr_key("Length to next point")),
                ("Fixed", tr_key("Fixed in place")),
            ],
        )],
        advanced: &[
            ("InTangent", tr_key("Handle in")),
            ("OutTangent", tr_key("Handle out")),
            FORMULAS,
        ],
    },
    Layout {
        class: ClassName::SketchHole,
        sections: &[
            (
                tr_key("Hole"),
                &[
                    FEATURE_ON,
                    ("HoleType", tr_key("Kind")),
                    ("Diameter", tr_key("Diameter")),
                    ("Depth", tr_key("Depth")),
                    ("HeadDiameter", tr_key("Head diameter")),
                    ("HeadDepth", tr_key("Head depth")),
                    ("CountersinkAngle", tr_key("Countersink angle")),
                    ("Position", tr_key("Position")),
                ],
            ),
            PATTERN,
        ],
        advanced: &[FORMULAS],
    },
    Layout {
        class: ClassName::Extrude,
        sections: &[
            (
                tr_key("Extrude"),
                &[
                    FEATURE_ON,
                    ("Operation", tr_key("Makes")),
                    ("Distance", tr_key("Distance")),
                    ("Direction", tr_key("Direction")),
                    ("Taper", tr_key("Taper")),
                    ("Edges", tr_key("Edges")),
                    ("EdgeSize", tr_key("Edge size")),
                    ("EdgesOn", tr_key("Edges on")),
                ],
            ),
            (
                tr_key("Hollow"),
                &[
                    ("ShellThickness", tr_key("Hollow wall")),
                    ("ShellOpen", tr_key("Open side")),
                ],
            ),
            PATTERN,
            (LOOK, &[MATERIAL, COLOR]),
        ],
        advanced: &[
            ("Shapes", tr_key("Shapes")),
            ("StartOffset", tr_key("Start offset")),
            FORMULAS,
            MATERIAL_FILE,
            ("TileSize", tr_key("Texture size")),
            ("CanCollide", tr_key("Can collide")),
            ("CastShadow", tr_key("Casts a shadow")),
        ],
    },
    Layout {
        class: ClassName::Sweep,
        sections: &[
            (
                tr_key("Sweep"),
                &[
                    FEATURE_ON,
                    ("Path", tr_key("Path")),
                    ("Joins", tr_key("Corners")),
                    ("JoinRadius", tr_key("Corner radius")),
                    ("Flip", tr_key("Other side")),
                ],
            ),
            PATTERN,
            (LOOK, &[MATERIAL, COLOR]),
        ],
        advanced: &[
            ("Shapes", tr_key("Shapes")),
            FORMULAS,
            MATERIAL_FILE,
            ("TileSize", tr_key("Texture size")),
            ("CanCollide", tr_key("Can collide")),
            ("CastShadow", tr_key("Casts a shadow")),
        ],
    },
    Layout {
        class: ClassName::Revolve,
        sections: &[
            (
                tr_key("Revolve"),
                &[
                    FEATURE_ON,
                    ("Axis", tr_key("Turns round")),
                    ("Angle", tr_key("Angle")),
                ],
            ),
            PATTERN,
            (LOOK, &[MATERIAL, COLOR]),
        ],
        advanced: &[
            ("Shapes", tr_key("Shapes")),
            FORMULAS,
            MATERIAL_FILE,
            ("TileSize", tr_key("Texture size")),
            ("CanCollide", tr_key("Can collide")),
            ("CastShadow", tr_key("Casts a shadow")),
        ],
    },
    Layout {
        class: ClassName::Loft,
        sections: &[
            (tr_key("Loft"), &[FEATURE_ON, ("To", tr_key("Grows into"))]),
            PATTERN,
            (LOOK, &[MATERIAL, COLOR]),
        ],
        advanced: &[
            FORMULAS,
            MATERIAL_FILE,
            ("TileSize", tr_key("Texture size")),
            ("CanCollide", tr_key("Can collide")),
            ("CastShadow", tr_key("Casts a shadow")),
        ],
    },
    // A road sign (traffic control): what it shows, then what holds it.
    Layout {
        class: ClassName::RoadSign,
        sections: &[
            (
                tr_key("Sign"),
                &[
                    ("Sign", tr_key("Sign")),
                    ("Text", tr_key("Text")),
                    ("CrossStreet", tr_key("Cross street")),
                    ("Direction", tr_key("Points")),
                    ("Plaque", tr_key("Plaque")),
                    ("PlaqueText", tr_key("Plaque text")),
                    ("Fluorescent", tr_key("Fluorescent yellow-green")),
                ],
            ),
            (
                tr_key("Post"),
                &[
                    ("Post", tr_key("Post")),
                    ("Reflectivity", tr_key("Reflects headlights")),
                ],
            ),
            (
                PLACEMENT,
                &[POSITION, ORIENTATION, ("Size", tr_key("Size"))],
            ),
        ],
        advanced: &[("CanCollide", tr_key("Can collide"))],
    },
    // A traffic signal: what holds its heads, then how it runs, then its
    // look.
    Layout {
        class: ClassName::TrafficSignal,
        sections: &[
            (
                tr_key("Signal"),
                &[
                    ("Mount", tr_key("Mount")),
                    ("Reach", tr_key("Reach")),
                    ("Heads", tr_key("Heads over the road")),
                    ("TurnHead", tr_key("Left turn head")),
                    ("PoleHead", tr_key("Head on the pole")),
                    ("Clearance", tr_key("Clearance")),
                    ("StreetName", tr_key("Street name sign")),
                ],
            ),
            (
                tr_key("Timing"),
                &[
                    ("Mode", tr_key("Mode")),
                    ("Light", tr_key("Light")),
                    ("GreenTime", tr_key("Green seconds")),
                    ("YellowTime", tr_key("Yellow seconds")),
                    ("RedTime", tr_key("Red seconds")),
                    ("Offset", tr_key("Offset seconds")),
                ],
            ),
            (
                LOOK,
                &[
                    ("Backplates", tr_key("Backplates")),
                    ("HousingColor", tr_key("Housing color")),
                    ("PreemptionDetector", tr_key("Emergency vehicle detector")),
                    ("Reflectivity", tr_key("Reflects headlights")),
                ],
            ),
            (PLACEMENT, &[POSITION, ORIENTATION]),
        ],
        advanced: &[("CanCollide", tr_key("Can collide"))],
    },
    // A pedestrian signal: what it follows, then what holds it.
    Layout {
        class: ClassName::PedestrianSignal,
        sections: &[
            (
                tr_key("Timing"),
                &[
                    ("Signal", tr_key("Follows signal")),
                    ("WalkTime", tr_key("Walk seconds")),
                    ("Mode", tr_key("Mode")),
                    ("Light", tr_key("Light")),
                ],
            ),
            (
                tr_key("Signal"),
                &[
                    ("Mount", tr_key("Mount")),
                    ("Countdown", tr_key("Countdown")),
                    ("Button", tr_key("Push button")),
                    ("ButtonArrow", tr_key("Button arrow points")),
                    ("HousingColor", tr_key("Housing color")),
                ],
            ),
            (PLACEMENT, &[POSITION, ORIENTATION]),
        ],
        advanced: &[("CanCollide", tr_key("Can collide"))],
    },
    // An intersection: the few plain choices first, the finer ones
    // under Advanced.
    Layout {
        class: ClassName::Intersection,
        sections: &[(
            tr_key("Intersection"),
            &[
                ("Crosswalks", tr_key("Crosswalks")),
                ("StopLines", tr_key("Stop lines")),
                ("Control", tr_key("Signs or signals")),
            ],
        )],
        advanced: &[
            ("TurnArrows", tr_key("Turn arrows")),
            ("CornerRadius", tr_key("Corner radius")),
            ("MainRoad", tr_key("Main road")),
            POSITION,
        ],
    },
    // A signal cabinet: which one, what stands beside it, its finish.
    Layout {
        class: ClassName::SignalCabinet,
        sections: &[
            (
                tr_key("Cabinet"),
                &[
                    ("Kind", tr_key("Kind")),
                    ("BatteryBackup", tr_key("Battery backup")),
                    ("ServiceMeter", tr_key("Service meter")),
                    ("Painted", tr_key("Painted")),
                    ("PaintColor", tr_key("Paint color")),
                ],
            ),
            (PLACEMENT, &[POSITION, ORIENTATION]),
        ],
        advanced: &[("CanCollide", tr_key("Can collide"))],
    },
    // A train: the few settings for how it runs, where it was put, and
    // the rest folded away.
    // A Quick Building (coordinator 2026-12-29: its settings were all in
    // Other, model files first): how big and how tall, its walls' look and
    // windows, where it stands; the seed, thickness and model files folded.
    Layout {
        class: ClassName::BuildingGenerator,
        sections: &[
            (
                tr_key("Building"),
                &[
                    ("Floors", tr_key("Floors")),
                    ("FloorHeight", tr_key("Floor height")),
                    ("Size", tr_key("Footprint")),
                    ("RoofStyle", tr_key("Roof")),
                    ("RoofHeight", tr_key("Roof height")),
                ],
            ),
            (
                tr_key("Walls and windows"),
                &[
                    ("WallMaterial", tr_key("Wall material")),
                    ("WallColor", tr_key("Wall color")),
                    ("TrimColor", tr_key("Trim color")),
                    ("RoofColor", tr_key("Roof color")),
                    ("WindowChance", tr_key("Windows")),
                    ("BayWidth", tr_key("Window spacing")),
                ],
            ),
            (PLACEMENT, &[POSITION, ORIENTATION]),
        ],
        advanced: &[
            ("Seed", tr_key("Variation")),
            ("WallThickness", tr_key("Wall thickness")),
            ("WallModel", tr_key("Wall model")),
            ("WindowModel", tr_key("Window model")),
            ("DoorModel", tr_key("Door model")),
            ("CornerModel", tr_key("Corner model")),
            ("CanCollide", tr_key("Can collide")),
        ],
    },
    Layout {
        class: ClassName::Train,
        sections: &[
            (
                tr_key("Train"),
                &[
                    ("Speed", tr_key("Speed (km/h)")),
                    ("StopTime", tr_key("Stop time (seconds)")),
                    ("Direction", tr_key("Direction")),
                    ("Stock", tr_key("Train type")),
                ],
            ),
            (PLACEMENT, &[POSITION]),
        ],
        advanced: &[
            ("Railway", tr_key("Railway")),
            ("Cars", tr_key("Cars")),
            ("StartDelay", tr_key("Start delay (seconds)")),
            ("CanCollide", tr_key("Can collide")),
            ("Departed", tr_key("Set off at")),
        ],
    },
    // A station: its name and platforms, where it was put, and the rest
    // folded away.
    Layout {
        class: ClassName::Station,
        sections: &[
            (
                tr_key("Station"),
                &[
                    ("StationName", tr_key("Station name")),
                    ("Platforms", tr_key("Platforms")),
                    ("PlatformLength", tr_key("Platform length")),
                    ("PlatformCanopy", tr_key("Canopy")),
                ],
            ),
            (PLACEMENT, &[POSITION]),
        ],
        advanced: &[
            ("Railway", tr_key("Railway")),
            ("CanCollide", tr_key("Can collide")),
        ],
    },
    // A ferry: where it sails to and how, where it stands, and the rest
    // folded away. A slip: only where it stands and its turn.
    Layout {
        class: ClassName::Ferry,
        sections: &[
            (
                tr_key("Ferry"),
                &[
                    ("Destination", tr_key("Sails to")),
                    ("Speed", tr_key("Speed (km/h)")),
                    ("StopTime", tr_key("Stop time (seconds)")),
                ],
            ),
            (PLACEMENT, &[POSITION, ORIENTATION]),
        ],
        advanced: &[
            ("StartDelay", tr_key("Start delay (seconds)")),
            ("Departed", tr_key("Set off at")),
        ],
    },
    Layout {
        class: ClassName::FerrySlip,
        sections: &[(PLACEMENT, &[POSITION, ORIENTATION])],
        advanced: &[],
    },
    // A parked airliner: its stairs, and where it stands.
    Layout {
        class: ClassName::Airliner,
        sections: &[
            (tr_key("Airliner"), &[("Stairs", tr_key("Boarding stairs"))]),
            (PLACEMENT, &[POSITION, ORIENTATION]),
        ],
        advanced: &[],
    },
    // A work zone device: which one, its lights, its stripes.
    Layout {
        class: ClassName::WorkZoneDevice,
        sections: &[
            (
                tr_key("Device"),
                &[
                    ("Device", tr_key("Device")),
                    ("WarningLight", tr_key("Warning light")),
                    ("PassSide", tr_key("Traffic passes on")),
                    ("RoadClosed", tr_key("ROAD CLOSED sign")),
                    ("ArrowMode", tr_key("Arrow board shows")),
                    ("Sign", tr_key("Sign")),
                    ("Message", tr_key("Message")),
                    ("SecondMessage", tr_key("Second message")),
                    ("SpeedLimit", tr_key("Speed limit")),
                    ("ShownSpeed", tr_key("Speed shown")),
                    ("LimitSign", tr_key("SPEED LIMIT sign")),
                ],
            ),
            (PLACEMENT, &[POSITION, ORIENTATION]),
        ],
        advanced: &[
            ("Reflectivity", tr_key("Reflects headlights")),
            ("CanCollide", tr_key("Can collide")),
        ],
    },
    Layout {
        class: ClassName::Guide,
        sections: &[(
            tr_key("Guide"),
            &[
                ("Point", tr_key("Through point")),
                ("Direction", tr_key("Direction")),
            ],
        )],
        advanced: &[],
    },
    // A placeable Camera: simple (a field of view) or a real camera's lens
    // (engineering toolkit M5, `core::optics`).
    Layout {
        class: ClassName::Camera,
        sections: &[
            (
                tr_key("Lens"),
                &[
                    ("LensMode", tr_key("Lens mode")),
                    ("FieldOfView", tr_key("Field of view")),
                    ("FocalLength", tr_key("Focal length")),
                    ("SensorSize", tr_key("Sensor size")),
                    ("FStop", tr_key("F-stop")),
                    ("FocusDistance", tr_key("Focus distance")),
                ],
            ),
            (
                tr_key("Exposure"),
                &[
                    ("ExposureMode", tr_key("Exposure mode")),
                    ("ShutterSpeed", tr_key("Shutter speed")),
                    ("ISO", tr_key("ISO")),
                    ("ShutterAngle", tr_key("Shutter angle")),
                ],
            ),
            (
                tr_key("Camera rig"),
                &[
                    ("FollowTarget", tr_key("Follow")),
                    ("FollowOffset", tr_key("Follow offset")),
                    ("FollowDamping", tr_key("Follow smoothing")),
                    ("LookAtTarget", tr_key("Look at")),
                    ("ShakeStyle", tr_key("Shake")),
                    ("ShakeAmount", tr_key("Shake amount")),
                ],
            ),
            (
                PLACEMENT,
                &[POSITION, ORIENTATION, ("Locked", tr_key("Locked"))],
            ),
        ],
        advanced: &[
            ("SensorWidth", tr_key("Sensor width")),
            ("SensorHeight", tr_key("Sensor height")),
            ("ShakeSeed", tr_key("Shake seed")),
        ],
    },
    Layout {
        class: ClassName::Annotation,
        sections: &[
            (
                tr_key("Note"),
                &[
                    ("Label", tr_key("Label")),
                    ("Text", tr_key("Note")),
                    ("Status", tr_key("Status")),
                    ("Adornee", tr_key("About")),
                    ("Color", tr_key("Pin color")),
                ],
            ),
            (
                PLACEMENT,
                &[POSITION, ORIENTATION, ("Locked", tr_key("Locked"))],
            ),
        ],
        advanced: &[
            ("Author", tr_key("Author")),
            ("Created", tr_key("Created")),
            ("Metadata", tr_key("Extra data")),
        ],
    },
    Layout {
        class: ClassName::Dimension,
        sections: &[(
            tr_key("Dimension"),
            &[
                ("Start", tr_key("Start")),
                ("End", tr_key("End")),
                ("Offset", tr_key("Offset")),
                ("Text", tr_key("Text instead of the length")),
                ("Color", tr_key("Color")),
            ],
        )],
        advanced: &[],
    },
];

/// The layout of `class`'s settings, if it has one of its own.
pub fn layout(class: ClassName) -> Option<&'static Layout> {
    LAYOUTS.iter().find(|layout| layout.class == class)
}

/// The plain name `class`'s `name` is shown by (untranslated: draw it
/// with `tr`), or `None` to show the code name.
pub fn label(class: ClassName, name: &str) -> Option<&'static str> {
    let layout = layout(class)?;
    layout
        .sections
        .iter()
        .flat_map(|(_, rows)| rows.iter())
        .chain(layout.advanced)
        .find(|(code, _)| *code == name)
        .map(|(_, label)| *label)
}

/// Whether `name` is one of `class`'s rare settings, by its layout.
pub fn is_rare(class: ClassName, name: &str) -> Option<bool> {
    let layout = layout(class)?;
    Some(layout.advanced.iter().any(|(code, _)| *code == name))
}
