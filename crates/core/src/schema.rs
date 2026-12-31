//! The engine's own description of Instance properties (roadmap R25,
//! feature expansion AE-00.1), so scripts, the editor, world files and the
//! network read one list instead of each keeping a copy.
//!
//! [`properties`] gives each class's properties as [`PropertyInfo`]: its
//! default (and so its kind), the enum it holds, whether physics moves it
//! and why scripts may only read it. Built from `ClassName::default_properties`
//! and the tables here, so a class still declares a property once.
//!
//! The registry of the enums that properties hold as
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

use crate::class::ClassName;
use crate::value::{EnumItem, Value, ValueKind};
use crate::world::MOTION_PROPERTIES;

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
        items: &["None", "Motor", "Servo", "Spring"],
    },
    // Which way a GearConstraint's Joint1 moves: against Joint0, like
    // meshed gears, or with it, like a belt.
    PropertyEnum {
        name: "GearDirection",
        items: &["Opposite", "Same"],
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
    // How a Fracture breaks (advanced physics AP3b).
    PropertyEnum {
        name: "FractureDamageMode",
        items: &["Shatter", "Progressive"],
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
    // Where a PromptStyle's prompts show.
    PropertyEnum {
        name: "PromptPlacement",
        items: &["OnObject", "BelowCenter", "Bottom"],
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
    // What a Sound's Caption is: words said (shown unless captions are
    // off) or a sound effect (shown only with CaptionSounds on).
    PropertyEnum {
        name: "CaptionKind",
        items: &["Speech", "SoundEffect"],
    },
    // What a Weather lets fall (graphics Phase 27).
    PropertyEnum {
        name: "Precipitation",
        items: &["None", "Rain", "Snow", "Sleet"],
    },
    // Whether a part takes the weather on its own surface: as the sky over
    // it says (Auto), never (Interior: dry and bare), or always (Exterior:
    // rain and snow even under a roof). The Weather paint brush sets it.
    // SnowBank is Exterior, and drawn only while snow lies (a bank heaped
    // along a curb, round a tree, by a door).
    PropertyEnum {
        name: "WeatherSurface",
        items: &["Auto", "Interior", "Exterior", "SnowBank"],
    },
    // A Season's time of year (seasons S1).
    PropertyEnum {
        name: "Season",
        items: &["Spring", "Summer", "Autumn", "Winter"],
    },
    // A Climate's preset seasons.
    PropertyEnum {
        name: "ClimateBiome",
        items: &crate::climate::BIOME_NAMES,
    },
    // How a ClimateSeason's Length reads.
    PropertyEnum {
        name: "ClimateLengthUnit",
        items: &["GameDays", "RealMinutes"],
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
    // Which clipped hedge a Hedge grows.
    PropertyEnum {
        name: "HedgeLook",
        items: &["Privet", "Boxwood", "Yew"],
    },
    // What a TerrainPath lays on the ground, and the paint down its middle.
    PropertyEnum {
        name: "TerrainPathSurface",
        items: &[
            "None",
            "Asphalt",
            "Concrete",
            "Cobblestone",
            "Planks",
            "Track",
        ],
    },
    // What a railway TerrainPath's (Surface Track) ties are.
    PropertyEnum {
        name: "TerrainPathTies",
        items: &["Concrete", "Wood"],
    },
    // Which sides of a railway TerrainPath a station's platforms stand on.
    PropertyEnum {
        name: "TerrainPathPlatforms",
        items: &["None", "Right", "Left", "Both"],
    },
    // What runs a TransitLine.
    PropertyEnum {
        name: "TransitMode",
        items: &["Metro", "Train", "Bus"],
    },
    // What a TransitLine does at its last stop.
    PropertyEnum {
        name: "TransitLineEnds",
        items: &["TurnBack", "Loop"],
    },
    // Which sides of its railway's tracks a Station's platforms stand on.
    PropertyEnum {
        name: "StationPlatforms",
        items: &["Both", "Right", "Left"],
    },
    // Which way a Train sets off along its railway.
    PropertyEnum {
        name: "TrainDirection",
        items: &["Forward", "Backward"],
    },
    // What a Train's cars are.
    PropertyEnum {
        name: "TrainStock",
        items: &["Regional", "Metro"],
    },
    // What kind of station a railway's platforms make.
    PropertyEnum {
        name: "TerrainPathStationStyle",
        items: &["Surface", "Underground", "Elevated"],
    },
    // The canopy over a railway station's platforms.
    PropertyEnum {
        name: "TerrainPathPlatformCanopy",
        items: &["None", "Modern", "Traditional"],
    },
    PropertyEnum {
        name: "TerrainPathLine",
        items: &["None", "Dashed", "Solid", "DoubleSolid"],
    },
    // What a TerrainPath's planting strip is.
    PropertyEnum {
        name: "TerrainPathVerge",
        items: &["Grass", "Mulch", "Pavers"],
    },
    // The shape of a TerrainPath's tree grates.
    PropertyEnum {
        name: "TerrainPathTreeGrate",
        items: &["Square", "Round"],
    },
    // The kind of a TerrainPath's street trees.
    PropertyEnum {
        name: "TerrainPathStreetTree",
        items: &["Maple", "Oak", "Birch", "Poplar"],
    },
    // What stands along a boardwalk TerrainPath's edges.
    PropertyEnum {
        name: "TerrainPathBoardwalkRailing",
        items: &["None", "Posts", "Railing"],
    },
    // What holds a painted TerrainPath's edges.
    PropertyEnum {
        name: "TerrainPathEdging",
        items: &["None", "Steel", "Timber", "Concrete"],
    },
    // A TerrainPath's bike lanes.
    PropertyEnum {
        name: "TerrainPathBikeLane",
        items: &["None", "Painted", "Buffered"],
    },
    // What stands in a TerrainPath's buffered bike lanes' buffers.
    PropertyEnum {
        name: "TerrainPathBikeSeparator",
        items: &["None", "FlexPosts", "Armadillos", "CurbBlocks"],
    },
    // What stands along a TerrainPath's edges, which edges, and its
    // streetlights.
    PropertyEnum {
        name: "TerrainPathBarrier",
        items: &[
            "None",
            "Guardrail",
            "ConcreteBarrier",
            "ThrieBeam",
            "FShape",
            "ConstantSlope",
            "Cable",
            "WaterFilled",
        ],
    },
    PropertyEnum {
        name: "TerrainPathBarrierEnds",
        items: &["TurnedDown", "ExtruderHead", "Rounded"],
    },
    // What shields a concrete barrier's ends from oncoming traffic.
    PropertyEnum {
        name: "TerrainPathCushions",
        items: &["None", "SandBarrels", "CrashCushion"],
    },
    PropertyEnum {
        name: "TerrainPathSides",
        items: &["Both", "Right", "Left", "Staggered"],
    },
    PropertyEnum {
        name: "TerrainPathLights",
        items: &["None", "Arm", "Lantern", "HighMast"],
    },
    // What a TerrainPath's cobra-head streetlights stand on.
    PropertyEnum {
        name: "TerrainPathLightBases",
        items: &["Cover", "Plate"],
    },
    // The sign gantries over a TerrainPath.
    PropertyEnum {
        name: "TerrainPathGantries",
        items: &["None", "SignBridge", "Cantilever"],
    },
    // The mileposts along a TerrainPath.
    PropertyEnum {
        name: "TerrainPathMileposts",
        items: &["None", "Miles", "Tenths"],
    },
    // The utility poles strung along a TerrainPath.
    PropertyEnum {
        name: "TerrainPathUtilityPoles",
        items: &["None", "Wood", "Concrete"],
    },
    // The posts marking a TerrainPath's edges.
    PropertyEnum {
        name: "TerrainPathDelineators",
        items: &["None", "WhitePosts", "YellowPosts", "SnowPoles"],
    },
    // The fence or wall along a TerrainPath's right of way.
    PropertyEnum {
        name: "TerrainPathRoadsideFence",
        items: &[
            "None",
            "WovenWire",
            "ChainLink",
            "Ranch",
            "SplitRail",
            "NoiseWall",
        ],
    },
    // What holds a road up from a SplinePoint to the next.
    PropertyEnum {
        name: "RoadElevation",
        items: &crate::spline::Elevation::NAMES,
    },
    // What a TerrainPath's bridges, tunnels and embankments' sides are.
    PropertyEnum {
        name: "TerrainPathBridge",
        items: &[
            "Girder",
            "Arch",
            "Truss",
            "Suspension",
            "Viaduct",
            "SteelGirder",
            "Pilings",
        ],
    },
    PropertyEnum {
        name: "TerrainPathTunnel",
        items: &["Mountain", "Box"],
    },
    PropertyEnum {
        name: "TerrainPathEmbankment",
        items: &["Earth", "Riprap", "Gabions"],
    },
    // What a TerrainPath lays through its fill at each low point it crosses.
    PropertyEnum {
        name: "TerrainPathCulvert",
        items: &["None", "Box"],
    },
    // A BuildingGenerator's roof (procedural worlds PW6).
    PropertyEnum {
        name: "BuildingRoofStyle",
        items: &["Flat", "Gable"],
    },
    // What a FloorPlan's PlanOpening is (world building).
    PropertyEnum {
        name: "PlanOpeningKind",
        items: &["Door", "Window", "Opening"],
    },
    // Which side a PlanOpening's door leaf hangs on (world building).
    PropertyEnum {
        name: "PlanOpeningHinge",
        items: &["Left", "Right"],
    },
    // How a PlanOpening's door opens (world building).
    PropertyEnum {
        name: "PlanDoorOperation",
        items: &["Hinged", "Sliding", "RollUp", "Sectional"],
    },
    // When a door (a PlanOpening or a Mechanism) opens for players: when
    // they use its prompt (E), or by itself as they walk up.
    PropertyEnum {
        name: "DoorOpens",
        items: &["WhenUsed", "WhenNear"],
    },
    // A Counter's goal: every Pickup of its stat, or a number.
    PropertyEnum {
        name: "CounterGoal",
        items: &["AllOfThem", "Number"],
    },
    // What a Counter does when a player reaches its goal.
    PropertyEnum {
        name: "CounterAtGoal",
        items: &["Nothing", "ShowMessage"],
    },
    // How a player wins a GameResult's game.
    PropertyEnum {
        name: "GameWinWhen",
        items: &["KnockOutEnemies", "CounterGoal", "TouchPart", "Never"],
    },
    // How a player loses a GameResult's game.
    PropertyEnum {
        name: "GameLoseWhen",
        items: &["HealthRunsOut", "Falls", "LivesRunOut", "Never"],
    },
    // A sectional garage door's panels (world building).
    PropertyEnum {
        name: "PlanGarageStyle",
        items: &["ShortPanel", "LongPanel", "Flush"],
    },
    // The light beside a PlanOpening's door outside (world building).
    PropertyEnum {
        name: "PlanPorchLight",
        items: &["None", "Lantern", "Lanterns", "Cylinder", "Cylinders"],
    },
    // What a FloorPlan's PlanFixture is (world building).
    PropertyEnum {
        name: "PlanFixtureKind",
        items: &[
            "ElectricMeter",
            "HoseTap",
            "DryerVent",
            "AirConditioner",
            "WallLantern",
            "WallSconce",
        ],
    },
    // When a floor plan lamp's light is on (world building): from dusk to
    // dawn as the sun says, always, or never.
    PropertyEnum {
        name: "PlanLightSwitch",
        items: &["DuskToDawn", "On", "Off"],
    },
    // What a FloorPlan's PlanCeilingLight is (world building).
    PropertyEnum {
        name: "PlanCeilingLightKind",
        items: &["Flush", "Pendant"],
    },
    // A PlanOpening's doorbell (world building).
    PropertyEnum {
        name: "PlanDoorbell",
        items: &["None", "Button", "Video"],
    },
    // How a PlanOpening's window opens (world building).
    PropertyEnum {
        name: "PlanWindowType",
        items: &["Fixed", "Casement", "Awning", "DoubleHung", "Sliding"],
    },
    // How a PlanOpening's door leaves are made (world building).
    PropertyEnum {
        name: "PlanDoorStyle",
        items: &[
            "Shaker",
            "Slab",
            "TwoPanel",
            "FourPanel",
            "SixPanel",
            "Craftsman",
            "Plank",
            "Dutch",
        ],
    },
    // How a PlanOpening's glass is divided (world building).
    PropertyEnum {
        name: "PlanGrille",
        items: &["Grid", "Prairie", "Diamond", "Leaded", "Stained"],
    },
    // A PlanOpening's stained glass pattern (world building).
    PropertyEnum {
        name: "PlanStainedPattern",
        items: &["Border", "Lozenge", "Sunrise"],
    },
    // The glass in a PlanOpening (world building).
    PropertyEnum {
        name: "PlanGlass",
        items: &["Clear", "Tinted", "Frosted"],
    },
    // What hangs over a PlanOpening outside (world building).
    PropertyEnum {
        name: "PlanCanopy",
        items: &["None", "Fabric", "Striped", "Metal", "Hood", "Chains"],
    },
    // What hangs inside a PlanOpening's window (world building).
    PropertyEnum {
        name: "PlanWindowDressing",
        items: &["None", "Curtains", "Blinds", "Mixed"],
    },
    // How a fabric awning's valance ends (world building).
    PropertyEnum {
        name: "PlanValance",
        items: &["Scalloped", "Straight"],
    },
    // The shape of a PlanOpening's top (world building).
    PropertyEnum {
        name: "PlanOpeningTop",
        items: &["Flat", "Segmental", "Round", "Pointed", "Circle", "Free"],
    },
    // What crowns a PlanOpening outside (world building): Auto goes by
    // its wall's outside (brick, stone or neither).
    PropertyEnum {
        name: "PlanOpeningHead",
        items: &[
            "Auto", "None", "Soldier", "FlatArch", "Lintel", "Keystone", "Crown", "Pediment", "Cap",
        ],
    },
    // How a PlanOpening door's casing is shaped (world building).
    PropertyEnum {
        name: "PlanCasing",
        items: &["Moulded", "Flat"],
    },
    // What a PlanOpening's window stands on outside (world building).
    PropertyEnum {
        name: "PlanOpeningSill",
        items: &["Auto", "Ledge", "Stone", "Brick", "None"],
    },
    // The finish on one side of a FloorPlan's walls (world building):
    // Default takes the room's or plan's, Plain is none.
    PropertyEnum {
        name: "PlanWallFinish",
        items: &[
            "Default",
            "Plain",
            "Brick",
            "LapSiding",
            "BoardAndBatten",
            "Fieldstone",
            "Stucco",
            "WoodShingles",
            "Concrete",
            "MetalCladding",
            "Ashlar",
            "Ledgestone",
            "ConcreteBlock",
            "PaintedBrick",
            "LimewashedBrick",
            "Adobe",
            "HalfTimber",
            "Shiplap",
            "TongueAndGroove",
            "FishScaleShingles",
            "Logs",
            "Drywall",
            "FloralWallpaper",
            "GeometricWallpaper",
            "Wainscoting",
            "OldBrick",
            "WoodPaneling",
            "SubwayTile",
            "VenetianPlaster",
        ],
    },
    // The shape of a FloorPlan's PlanStair (world building).
    PropertyEnum {
        name: "PlanStairShape",
        items: &["Straight", "L", "U", "Spiral"],
    },
    // The shape of a FloorPlan's PlanRoof (world building).
    PropertyEnum {
        name: "PlanRoofShape",
        items: &[
            "Flat",
            "Shed",
            "Gable",
            "Hip",
            "Gambrel",
            "Mansard",
            "Saltbox",
            "DutchGable",
            "ClippedGable",
            "Pyramid",
        ],
    },
    // A PlanColumn's shaft across (world building).
    PropertyEnum {
        name: "PlanColumnShape",
        items: &["Square", "Round"],
    },
    // What's under a PlanRoof's eaves (world building).
    PropertyEnum {
        name: "PlanRoofEaves",
        items: &["Boxed", "Open", "Plain"],
    },
    // What covers a PlanRoof (roofing materials).
    PropertyEnum {
        name: "PlanRoofCovering",
        items: &[
            "Plain",
            "AsphaltShingles",
            "ClayTiles",
            "ConcreteTiles",
            "Slate",
            "SyntheticSlate",
            "StandingSeam",
            "Corrugated",
            "CedarShakes",
            "Copper",
            "Gravel",
        ],
    },
    // How a PlanBay's faces stand, what it stands on and its roof (bay
    // windows).
    PropertyEnum {
        name: "PlanBayShape",
        items: &["Angled", "Box", "Bow"],
    },
    PropertyEnum {
        name: "PlanBayBase",
        items: &["Ground", "Brackets", "None"],
    },
    PropertyEnum {
        name: "PlanBayPanels",
        items: &["Auto", "None", "Moulding", "Painted"],
    },
    PropertyEnum {
        name: "PlanBayRoof",
        items: &["Hip", "Bell", "Flat", "None"],
    },
    // What a PlanBalcony is (balconies).
    PropertyEnum {
        name: "PlanBalconyKind",
        items: &["Slab", "Brackets", "Juliet"],
    },
    // How a bracketed PlanBalcony's brackets are made (balconies).
    PropertyEnum {
        name: "PlanBalconyBrackets",
        items: &["Welded", "Scroll"],
    },
    // A PlanPorch's roof shape (simple porches).
    PropertyEnum {
        name: "PlanPorchRoof",
        items: &["Shed", "Flat", "Gable", "Hip", "Pergola"],
    },
    // How a PlanRoof's gutters and downspouts are laid out (world building).
    PropertyEnum {
        name: "PlanRoofGutterLayout",
        items: &["Automatic", "AtEveryEnd", "ByHand"],
    },
    // A louvred vent in each of a PlanRoof's gable ends (vents and
    // service details).
    PropertyEnum {
        name: "PlanGableVent",
        items: &["None", "Triangle", "Round", "HalfRound", "Rectangle"],
    },
    // Vents in a FloorPlan's boxed soffits: a slotted strip along each
    // eave, or a louvred grille every few feet.
    PropertyEnum {
        name: "PlanSoffitVents",
        items: &["None", "Strip", "Grilles"],
    },
    // What a PlanRoof's downspouts have at the top of their run down the
    // wall (downspout heads).
    PropertyEnum {
        name: "PlanRoofDownspoutHead",
        items: &["None", "Plain"],
    },
    // A PlanDownspout's own head, or its roof's (downspout heads).
    PropertyEnum {
        name: "PlanDownspoutHead",
        items: &["AsRoof", "None", "Plain"],
    },
    // Which way a PlanStair turns (world building).
    PropertyEnum {
        name: "PlanStairTurn",
        items: &["Left", "Right"],
    },
    // Which sides of a PlanStair have a railing, going up (world building).
    PropertyEnum {
        name: "PlanStairRailing",
        items: &["None", "Left", "Right", "Both"],
    },
    // How a PlanStair is built: its treads, risers and sides (stair styles).
    PropertyEnum {
        name: "PlanStairStyle",
        items: &[
            "Basic",
            "Residential",
            "Industrial",
            "Concrete",
            "Stone",
            "Modern",
            "Deck",
        ],
    },
    // What's under a PlanStair or a PlanRamp (stair styles and undersides).
    PropertyEnum {
        name: "PlanUnderside",
        items: &["Solid", "Supports", "Open", "Custom"],
    },
    // How a floor plan railing is built (world building).
    PropertyEnum {
        name: "PlanRailingStyle",
        items: &[
            "Porch", "Turned", "Modern", "Metal", "Cable", "Glass", "Pipe",
        ],
    },
    // How a floor plan fence is built (building gap list item 9).
    PropertyEnum {
        name: "PlanFenceStyle",
        items: &[
            "Picket",
            "Privacy",
            "Ranch",
            "SplitRail",
            "Metal",
            "ChainLink",
            "BrickWall",
            "StoneWall",
            "StuccoWall",
            "WovenWire",
            "NoiseWall",
        ],
    },
    // How a floor plan fence meets a slope.
    PropertyEnum {
        name: "PlanFenceSlope",
        items: &["Follow", "Step"],
    },
    // A gate in a floor plan fence.
    PropertyEnum {
        name: "PlanFenceGate",
        items: &["None", "Walk", "Drive"],
    },
    // A Sketch's SketchProfile (sketch modeling).
    PropertyEnum {
        name: "SketchShape",
        items: &["Rectangle", "Circle", "Polygon", "Slot", "Path"],
    },
    // Which way an Extrude goes from its sketch (sketch modeling).
    PropertyEnum {
        name: "ExtrudeDirection",
        items: &["OneSide", "Symmetric"],
    },
    // Whether an Extrude makes a solid or cuts one (sketch modeling).
    PropertyEnum {
        name: "ExtrudeOperation",
        items: &["NewBody", "Cut"],
    },
    // How a SketchHole is shaped at the top (sketch modeling).
    PropertyEnum {
        name: "SketchHoleType",
        items: &["Simple", "Counterbore", "Countersink"],
    },
    // How a Sweep goes round its path's corners (sketch modeling).
    PropertyEnum {
        name: "SweepJoins",
        items: &["Mitre", "Round"],
    },
    // The sketch axis a Revolve turns round (sketch modeling).
    PropertyEnum {
        name: "RevolveAxis",
        items: &["X", "Y"],
    },
    // How an Extrude's edges round its caps are finished (sketch modeling).
    PropertyEnum {
        name: "ExtrudeEdges",
        items: &["Sharp", "Fillet", "Chamfer"],
    },
    // Which of an Extrude's caps its edge finish goes round.
    PropertyEnum {
        name: "ExtrudeEdgeEnds",
        items: &["Both", "Top", "Bottom"],
    },
    // Which ends of a hollowed (shelled) Extrude are open.
    PropertyEnum {
        name: "ShellOpen",
        items: &["Top", "Bottom", "Both"],
    },
    // How the stretch from a SketchPoint to the next is held (sketch modeling).
    PropertyEnum {
        name: "SketchLock",
        items: &["None", "Horizontal", "Vertical"],
    },
    // How a sketch feature's or hole's copies are set out (sketch modeling).
    PropertyEnum {
        name: "SketchPattern",
        items: &["None", "Row", "Grid", "Circle"],
    },
    // How an Effect changes what it changes (Phase 76).
    PropertyEnum {
        name: "EffectOperation",
        items: &["Add", "Multiply", "Override"],
    },
    // What applying an Effect again does (feature expansion AE-01.1).
    PropertyEnum {
        name: "EffectStackPolicy",
        items: &["Refresh", "Extend", "Independent", "Strongest"],
    },
    // The attacks a Fighter plays (hand combat).
    PropertyEnum {
        name: "FighterMoveset",
        items: &["Unarmed", "Sword"],
    },
    // Who fights with a Fighter: the player whose character it's in, the
    // computer (an enemy), or nothing but scripts.
    PropertyEnum {
        name: "FighterControl",
        items: &["Player", "Computer", "Nothing"],
    },
    // How a Mechanism moves (interactive props).
    PropertyEnum {
        name: "MechanismMotion",
        items: &["Hinge", "Slide"],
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
    // Where a review pin stands (engineering toolkit M9, `annotations.rs`).
    PropertyEnum {
        name: "AnnotationStatus",
        items: &crate::annotations::Status::NAMES,
    },
    // How Lighting's lights are set (engineering toolkit M7, `photometry.rs`).
    PropertyEnum {
        name: "LightUnits",
        items: &crate::photometry::LightUnits::NAMES,
    },
    // How Lighting places the sun (the engineering toolkit's solar study).
    PropertyEnum {
        name: "SunMode",
        items: &["Simple", "Geographic"],
    },
    // How bright Lighting's night is (`scene::time_of_day`).
    PropertyEnum {
        name: "Moonlight",
        items: &["Bright", "Natural", "Moonless"],
    },
    // A Camera's lens (engineering toolkit M5, `optics.rs`).
    PropertyEnum {
        name: "CameraLensMode",
        items: &["Simple", "Physical"],
    },
    PropertyEnum {
        name: "CameraSensorSize",
        items: &crate::optics::SensorSize::NAMES,
    },
    PropertyEnum {
        name: "CameraExposureMode",
        items: &["Auto", "Manual"],
    },
    PropertyEnum {
        name: "CameraShake",
        items: &crate::camera_rig::ShakeProfile::NAMES,
    },
    // Which sign a RoadSign is (regulatory, warning, work zone, guide,
    // railroad), the way its arrow points, the plaque under it and its
    // post (`procedural`'s `signs`).
    PropertyEnum {
        name: "RoadSignKind",
        items: &[
            "Stop",
            "Yield",
            "SpeedLimit",
            "DoNotEnter",
            "OneWay",
            "NoLeftTurn",
            "NoRightTurn",
            "NoUTurn",
            "NoParking",
            "RoadClosed",
            "Regulatory",
            "Turn",
            "Curve",
            "Chevron",
            "StopAhead",
            "SignalAhead",
            "PedestrianCrossing",
            "SchoolCrossing",
            "RailroadAhead",
            "Warning",
            "RoadWorkAhead",
            "Workers",
            "RoadClosedAhead",
            "OneLaneRoadAhead",
            "BePreparedToStop",
            "Detour",
            "WorkZone",
            "StreetName",
            "Interstate",
            "USRoute",
            "StateRoute",
            "Guide",
            "Crossbuck",
        ],
    },
    PropertyEnum {
        name: "RoadSignDirection",
        items: &["Right", "Left"],
    },
    // What a road puts up where it meets a bigger one (`procedural`'s
    // `junction_control`).
    PropertyEnum {
        name: "TerrainPathJunctionControl",
        items: &["None", "Yield", "Stop", "AllWayStop", "Signals"],
    },
    PropertyEnum {
        name: "RoadSignPlaque",
        items: &["None", "AllWay", "Ahead", "Text"],
    },
    PropertyEnum {
        name: "RoadSignPost",
        items: &["UChannel", "SquareTube", "RoundPipe", "Wood", "None"],
    },
    // What holds a TrafficSignal's heads up, its left turn head, what it
    // does and what it shows (`procedural`'s `signals`).
    PropertyEnum {
        name: "TrafficSignalMount",
        items: &["MastArm", "Pedestal", "SpanWire"],
    },
    PropertyEnum {
        name: "TrafficSignalTurnHead",
        items: &["None", "Arrows", "FlashingYellowArrow"],
    },
    PropertyEnum {
        name: "TrafficSignalMode",
        items: &["Cycle", "FlashingYellow", "FlashingRed", "Dark", "Manual"],
    },
    PropertyEnum {
        name: "TrafficSignalLight",
        items: &["Green", "Yellow", "Red", "GreenArrow", "YellowArrow"],
    },
    PropertyEnum {
        name: "PedestrianSignalMount",
        items: &["Post", "Pole"],
    },
    PropertyEnum {
        name: "PedestrianSignalMode",
        items: &["Follow", "Manual", "Dark"],
    },
    PropertyEnum {
        name: "PedestrianSignalLight",
        items: &["Walk", "FlashingDontWalk", "DontWalk"],
    },
    PropertyEnum {
        name: "IntersectionChoice",
        items: &["Automatic", "On", "Off"],
    },
    PropertyEnum {
        name: "IntersectionControl",
        items: &[
            "Automatic",
            "None",
            "Yield",
            "Stop",
            "AllWayStop",
            "Signals",
        ],
    },
    PropertyEnum {
        name: "SignalCabinetKind",
        items: &["BaseMounted", "Tall", "PoleMounted"],
    },
    PropertyEnum {
        name: "WorkZoneDeviceKind",
        items: &[
            "Cone",
            "SmallCone",
            "ChannelizerCone",
            "TubularMarker",
            "Drum",
            "TypeIIBarricade",
            "TypeIIIBarricade",
            "FoldingBarricade",
            "HazardBeacon",
            "RumbleStrip",
            "ArrowBoard",
            "RollUpSign",
            "MessageBoard",
            "SpeedTrailer",
        ],
    },
    PropertyEnum {
        name: "WorkZoneArrowMode",
        items: &[
            "FlashingArrow",
            "SequentialArrow",
            "SequentialChevron",
            "DoubleArrow",
            "Caution",
        ],
    },
    PropertyEnum {
        name: "WorkZoneLight",
        items: &["None", "Flashing", "Steady"],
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

/// One property of a class, as the engine describes it.
#[derive(Clone, Debug, PartialEq)]
pub struct PropertyInfo {
    pub name: &'static str,
    /// What a new Instance holds, which is also the property's kind.
    pub default: Value,
    /// The items of the enum it holds, when it holds a registered one.
    pub enum_items: Option<&'static [&'static str]>,
    /// One of a BasePart's [`MOTION_PROPERTIES`], which physics writes
    /// every step and the network sends with motion.
    pub motion: bool,
    /// Why scripts can only read it, when they can.
    pub read_only: Option<&'static str>,
}

impl PropertyInfo {
    pub fn kind(&self) -> ValueKind {
        self.default.kind()
    }
}

/// `class`'s properties, in `default_properties` order.
pub fn properties(class: ClassName) -> Vec<PropertyInfo> {
    class
        .default_properties()
        .into_iter()
        .map(|(name, default)| info(class, name, default))
        .collect()
}

/// `class`'s property `name`, if it has one. Old names aren't looked up
/// here (`renames::member` does that).
pub fn property(class: ClassName, name: &str) -> Option<PropertyInfo> {
    class
        .default_properties()
        .into_iter()
        .find(|(n, _)| *n == name)
        .map(|(name, default)| info(class, name, default))
}

fn info(class: ClassName, name: &'static str, default: Value) -> PropertyInfo {
    PropertyInfo {
        name,
        enum_items: match &default {
            Value::EnumItem(item) => enum_items(&item.enum_name),
            _ => None,
        },
        motion: class.is_base_part() && MOTION_PROPERTIES.contains(&name),
        read_only: read_only(class, name),
        default,
    }
}

/// Stored properties that the engine keeps up to date and scripts only
/// read, with what to do instead: `(class, property, message)`. Settable
/// from Rust (`World::set_property`), so the engine itself and the editor
/// can still write them.
pub const SCRIPT_READ_ONLY: &[(ClassName, &str, &str)] = &[
    (
        ClassName::Player,
        "UserId",
        "Player.UserId is read-only: it's who joined, as they joined",
    ),
    (
        ClassName::Player,
        "DisplayName",
        "Player.DisplayName is read-only: it's who joined, as they joined",
    ),
    (
        ClassName::Sound,
        "TimeLength",
        "Sound.TimeLength is read-only",
    ),
    (
        ClassName::DataLayer,
        "Active",
        "DataLayer.Active is read-only: use DataLayerService:SetLayerActive(name, active) to switch a layer on or off",
    ),
    (
        ClassName::VariantSet,
        "ActiveVariant",
        "VariantSet.ActiveVariant is read-only: use set:Activate(name) to switch variants",
    ),
    (
        ClassName::Seat,
        "Occupant",
        "Seat.Occupant is read-only; use seat:Sit(controller) to sit a character, or set controller.Sit = false to stand it up",
    ),
    (
        ClassName::VehicleSeat,
        "Occupant",
        "Seat.Occupant is read-only; use seat:Sit(controller) to sit a character, or set controller.Sit = false to stand it up",
    ),
    // A VehicleSeat's readouts.
    (
        ClassName::VehicleSeat,
        "Speed",
        "VehicleSeat.Speed is read-only: physics writes how fast the car rolls",
    ),
    (
        ClassName::VehicleSeat,
        "Gear",
        "VehicleSeat.Gear is read-only: the gearbox picks it from Throttle and speed",
    ),
    (
        ClassName::VehicleSeat,
        "Rpm",
        "VehicleSeat.Rpm is read-only: physics writes the engine's speed",
    ),
    // The Climate's outputs.
    (
        ClassName::Climate,
        "Temperature",
        "Climate.Temperature is read-only: the climate works it out during Play",
    ),
    (
        ClassName::Climate,
        "CurrentSeason",
        "Climate.CurrentSeason is read-only: the climate works it out during Play",
    ),
    (
        ClassName::Climate,
        "SeasonProgress",
        "Climate.SeasonProgress is read-only: the climate works it out during Play",
    ),
    (
        ClassName::Climate,
        "Storming",
        "Climate.Storming is read-only: the climate works it out during Play",
    ),
    (
        ClassName::Climate,
        "Year",
        "Climate.Year is read-only: the climate works it out during Play",
    ),
    (
        ClassName::Climate,
        "DayOfYear",
        "Climate.DayOfYear is read-only: the climate works it out during Play",
    ),
    (
        ClassName::Climate,
        "DayOfSeason",
        "Climate.DayOfSeason is read-only: the climate works it out during Play",
    ),
    (
        ClassName::Climate,
        "IsDaytime",
        "Climate.IsDaytime is read-only: the climate works it out during Play",
    ),
    (
        ClassName::Climate,
        "SunriseTime",
        "Climate.SunriseTime is read-only: the climate works it out during Play",
    ),
    (
        ClassName::Climate,
        "SunsetTime",
        "Climate.SunsetTime is read-only: the climate works it out during Play",
    ),
    (
        ClassName::Climate,
        "DaylightHours",
        "Climate.DaylightHours is read-only: the climate works it out during Play",
    ),
    (
        ClassName::Climate,
        "SnowDepth",
        "Climate.SnowDepth is read-only: the climate works it out during Play",
    ),
    (
        ClassName::Climate,
        "CanopySnowDepth",
        "Climate.CanopySnowDepth is read-only: the climate works it out during Play",
    ),
    (
        ClassName::Climate,
        "LeafColor",
        "Climate.LeafColor is read-only: the climate works it out during Play",
    ),
    (
        ClassName::Climate,
        "LeafFall",
        "Climate.LeafFall is read-only: the climate works it out during Play",
    ),
    (
        ClassName::Climate,
        "LeafLitter",
        "Climate.LeafLitter is read-only: the climate works it out during Play",
    ),
    // Hand combat.
    (
        ClassName::Fighter,
        "State",
        "Fighter.State is read-only: call Attack, HeavyAttack or Block, and it changes as the fight goes",
    ),
    (
        ClassName::Fighter,
        "CurrentAttack",
        "Fighter.CurrentAttack is read-only: call Attack or HeavyAttack to start one",
    ),
    (
        ClassName::Fighter,
        "Target",
        "Fighter.Target is read-only: it turns to the nearest opponent ahead as an attack starts (AutoTarget)",
    ),
    // Mechanisms (interactive props).
    (
        ClassName::Mechanism,
        "Openness",
        "Mechanism.Openness is read-only: set IsOpen, or call Open or Close, and it moves there over OpenTime",
    ),
    // Pickups and Counters: the server decides who collects and who wins.
    (
        ClassName::Pickup,
        "IsCollected",
        "Pickup.IsCollected is read-only: the server sets it when a player walks into it, and clears it after RespawnTime",
    ),
    (
        ClassName::Counter,
        "Total",
        "Counter.Total is read-only: the server works it out from Goal and GoalNumber",
    ),
    (
        ClassName::TitleScreen,
        "IsShowing",
        "TitleScreen.IsShowing is read-only: call Show or Hide",
    ),
    (
        ClassName::GameResult,
        "Winner",
        "GameResult.Winner is read-only: the server sets it; call Win",
    ),
    (
        ClassName::GameResult,
        "Round",
        "GameResult.Round is read-only: it counts the times the game started over",
    ),
    (
        ClassName::GameResult,
        "IsShowing",
        "GameResult.IsShowing is read-only: it shows when this device's player wins, loses or someone else wins",
    ),
    (
        ClassName::Counter,
        "ReachedBy",
        "Counter.ReachedBy is read-only: the server sets it to the first Player to reach the goal",
    ),
    // Abilities and Effects (Phase 76).
    (
        ClassName::Ability,
        "CooldownLeft",
        "Ability.CooldownLeft is read-only: Activate starts the cooldown and Cancel ends it early",
    ),
    (
        ClassName::Ability,
        "Active",
        "Ability.Active is read-only: Activate starts the cooldown and Cancel ends it early",
    ),
    (
        ClassName::Effect,
        "Stacks",
        "Effect.Stacks is read-only: model:ApplyEffect(effect) adds stacks and starts the time over",
    ),
    (
        ClassName::Effect,
        "TimeLeft",
        "Effect.TimeLeft is read-only: model:ApplyEffect(effect) adds stacks and starts the time over",
    ),
    // Tools and Inventories (Phase 45).
    (
        ClassName::Inventory,
        "Equipped",
        "Inventory.Equipped is read-only; use inventory:Equip(tool) or inventory:UnequipAll()",
    ),
];

/// Why scripts can only read `class`'s property `name`, when they can.
pub fn read_only(class: ClassName, name: &str) -> Option<&'static str> {
    SCRIPT_READ_ONLY
        .iter()
        .find(|(c, n, _)| *c == class && *n == name)
        .map(|(_, _, message)| *message)
}

#[cfg(test)]
#[path = "schema_tests.rs"]
mod tests;
