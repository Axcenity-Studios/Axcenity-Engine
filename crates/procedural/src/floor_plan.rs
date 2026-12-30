//! What a FloorPlan's walls, openings and rooms make (world building).
//!
//! A FloorPlan is drawn from above: each PlanWall is a straight line from
//! `Start` to `End` on the plan's own flat ground, and walls whose ends
//! meet share a corner. [`Layout::of`] turns the walls into a clean graph
//! first: a wall is cut wherever another wall ends on it (a T) or crosses
//! it, and ends closer than [`JOIN`] are one corner. At every corner each
//! wall's two faces run on until they meet the faces of its neighbours,
//! so walls join with a mitre at any angle; where three or more meet, the
//! space in the middle is filled by a hub. A wall is made of boxes (its
//! straight middle, cut round its openings) and wedge pairs (the
//! triangles its mitred ends add); a hub is wedge pairs.
//!
//! A PlanOpening cuts a hole `Width` by `Height` from `Sill` above the
//! floor in its `Wall`, `Offset` units along it, and makes a frame with
//! door leaves or window panes in it ([`openings`]). A PlanRoom finds the smallest space the
//! walls close round its `Point` ([`Layout::room`]) and lays a floor
//! there, and a ceiling if asked.
//!
//! Everything is worked out on the plan (X across, Y deep, in units) and
//! then placed in the world by the FloorPlan's `Position` and its turn
//! round Y. The same plan always gives the same parts.

use axcenity_core::{ClassName, Color3, InstanceId, Material, Value, World};
use glam::{Quat, Vec2, Vec3};

use crate::building::{
    Block, Look, area, lined_up, shrink, slab_blocks, triangle_wedges, triangulate,
};
use crate::rotation_from_orientation;
use crate::v3;

mod balconies;
mod bays;
mod brackets;
mod canopies;
mod chimneys;
mod cladding;
mod door_details;
mod fixture_shapes;
mod drawn_roofs;
mod dressing;
mod fences;
mod finish;
mod foundation;
mod gable_accents;
mod gables;
mod grade;
mod hoppers;
mod lamps;
mod openings;
mod porches;
mod railings;
mod ramp_chains;
mod ramps;
mod roof_creases;
mod roof_edges;
mod roof_faces;
mod roof_joins;
mod roof_keep_out;
mod roof_shapes;
pub(crate) mod roof_slabs;
mod roof_trim;
mod roofing;
mod roofs;
mod shutters;
mod skylights;
mod stair_styles;
mod stairs;
mod stoops;
mod structure;
mod styles;
mod sweeps;
mod trims;
mod undersides;
mod vents;
mod wall_caps;
mod wall_fixtures;
mod wall_sides;
mod wear;
pub use balconies::{
    Balcony, BalconyBrackets, BalconyKind, BalconyMisfit, balcony_blocks, balcony_misfit,
    place_balcony,
};
pub use bays::{Bay, BayBase, BayMisfit, BayPanels, BayRoof, BayShape, bay_blocks, bay_misfit};
pub use brackets::Brackets;
pub use canopies::{AWNING_CANVAS, Canopy, CanopyStyle, Valance};
pub use chimneys::{Chimney, chimney_blocks, chimney_footprint};
pub(crate) use cladding::wall_faces;
pub use door_details::{DoorDetails, DoorLight, Doorbell, PorchLight, door_lights};
pub use drawn_roofs::{
    DRAWN_FEWEST, DRAWN_MOST, MANSARD_PITCH, Reach as RoofReach, can_be_end, drawn_outline,
    drawn_preview, gable_points, gable_points_text, outline_text, roof_ends, roof_reach,
};
pub(crate) use dressing::flat_sheet;
pub use dressing::{
    CURTAIN_CLOTH, DRESSING_COLOR, DRESSING_DRAWN, DRESSING_PARTS, Dressing, WindowDressing,
};
pub use fences::{
    Fence, FenceLook, Gate as FenceGate, Opening as FenceOpening, Slope as FenceSlope,
    Style as FenceStyle, fence_along, fence_blocks, gate_between,
};
pub use finish::{PaintedFace, finish_blocks, paint_area, room_paint};
pub use gable_accents::{GableAccent, Peak, Piece as GablePiece};
pub use grade::{Grade, Terrains};
pub use hoppers::{Fittings as DownspoutFittings, Head as DownspoutHead, Piece as DownspoutPiece};
pub use openings::OpeningTop;
pub use openings::free_shape::{FreeShape, ShapePoint};
#[cfg(test)]
pub(crate) use openings::shaped::leftover as openings_shaped_leftover;
pub use openings::door_styles::DoorStyle;
pub use openings::garage::GarageStyle;
pub use openings::grilles::{Grille, LEADED_GLASS, STAINED_GLASS, StainedPattern};
pub use openings::surrounds::{Band, Head as OpeningHead, Sill as OpeningSill, Surround};
pub use openings::{
    CasingStyle, PRESETS, Preset, Swing, TALL_WALLS, TRANSOM, aperture, inside_side,
    opening_blocks, swings,
};
pub use porches::{
    HEADROOM as PORCH_HEADROOM, Placed as PlacedPorch, Porch, PorchRoof, PorchView,
    UPPER_BAND as PORCH_UPPER_BAND, place as place_porch, porch_blocks, porch_view,
};
pub use railings::{
    Railing, RailingLook, Sides as RailingSides, Style as RailingStyle, railing_along,
    railing_blocks,
};
pub use ramp_chains::{
    Drawn as DrawnRamp, RampPiece, draw_on as draw_ramp_on, ramp_pieces, ramp_run,
};
pub use ramps::{Ramp, Stretch, ramp_blocks};
pub use roof_edges::{ByHand, GutterLayout, LaidOut, MARK_REACH, nearest_stretch};
pub use roof_faces::{FaceKind, LineKind, RoofFace, RoofLine, roof_faces, roof_lines};
pub use roof_shapes::{Profile, is_upright, pyramid_fits};
pub use roof_trim::{RoofTrim, TrimLook, TrimPart};
pub use roofing::Covering as RoofCovering;
pub use roofs::{
    Roof, RoofShape, Slope, UnderEaves, gable_ends, roof_blocks, slopes, slopes_staged,
};
pub use shutters::Fittings;
pub use skylights::{Skylight, skylight_blocks, skylight_hole};
pub use stair_styles::{StairPart, StairStyle, StyleFile};
pub use stairs::{
    Flight, Guard, HEADROOM, Stair, StairShape, guards, stair_blocks, under_ramp, well,
};
pub use structure::{Beam, Column, ColumnShape, beam_blocks, column_blocks};
pub use styles::{LIBRARY_FOLDER, STYLES, Style};
pub use trims::{FORMAT as TRIM_FORMAT, TrimSheet, role_of, trim_model};
pub use undersides::{Underside, first_above};
pub use vents::{GableVent, RoofVents, SoffitVents, vent_blocks};
pub use lamps::{CeilingKind, CeilingLight, Lamp, LightSwitch, ceiling_light_blocks, ceiling_lights};
pub use wall_fixtures::{FixtureKind, WallFixture, fixture_blocks, fixture_lights};
pub(crate) use wall_sides::relief_drawn_within;
pub use wall_sides::{
    Finish as WallFinish, Relief as WallRelief, Side as WallSide, WAINSCOT_HEIGHT, inside_finish,
    outside_finish,
};
#[cfg(test)]
pub(crate) use wall_sides::Units as WallUnits;
pub use wear::{
    PICTURES as STAIN_PICTURES, Shares as WearShares, Stain, StainKind, stain_picture,
    stain_texture, wear_stains,
};

/// Wall ends (and an end on another wall) closer than this, in units,
/// are one corner.
pub const JOIN: f32 = 0.02;
/// Walls shorter than this are left out.
const SHORTEST: f32 = 0.05;
/// How far a mitred corner may reach from its corner point, in wall
/// thicknesses: past it (a very sharp angle) the faces stop square and a
/// hub fills the gap.
const MITRE_LIMIT: f32 = 4.0;
/// Units wide and deep: door and window frames.
const FRAME: f32 = 0.3;
/// Units wide: a bay's windows' frames, mulled at its corners.
const BAY_FRAME: f32 = 0.12;
/// Units a frame stands out from each face of its wall.
const FRAME_PROUD: f32 = 0.05;
/// Units thick: a window's glass.
const GLASS: f32 = 0.1;
/// The most parts one wall, opening, room or hub makes.
pub const MAX_BLOCKS: usize = 2000;

/// How a door opens (`PlanDoorOperation`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DoorOperation {
    /// Its leaves swing on hinges into the room.
    #[default]
    Hinged,
    /// Its leaves slide along the wall's inside face.
    Sliding,
    /// One curtain rolls up into a box over the head.
    RollUp,
    /// Hinged sections ride up tracks and turn back under the ceiling,
    /// as most garage doors do (`floor_plan/openings/garage.rs`).
    Sectional,
}

impl DoorOperation {
    /// Its name, as `PlanDoorOperation` has it.
    pub fn name(self) -> &'static str {
        match self {
            DoorOperation::Hinged => "Hinged",
            DoorOperation::Sliding => "Sliding",
            DoorOperation::RollUp => "RollUp",
            DoorOperation::Sectional => "Sectional",
        }
    }

    /// Whether it rises out of the doorway (a garage door's ways), with
    /// no leaves to hang.
    pub fn rises(self) -> bool {
        matches!(self, DoorOperation::RollUp | DoorOperation::Sectional)
    }

    fn of(value: Option<&Value>) -> DoorOperation {
        match value {
            Some(Value::EnumItem(item)) if item.item == "Sliding" => DoorOperation::Sliding,
            Some(Value::EnumItem(item)) if item.item == "RollUp" => DoorOperation::RollUp,
            Some(Value::EnumItem(item)) if item.item == "Sectional" => DoorOperation::Sectional,
            _ => DoorOperation::Hinged,
        }
    }
}

/// How a window opens (`PlanWindowType`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowType {
    /// Glass in the frame, not opening.
    #[default]
    Fixed,
    /// One or two sashes (`Leaves`) hinged at their sides, swinging out.
    Casement,
    /// One sash hinged at its top, its bottom swinging out.
    Awning,
    /// Two sashes, one over the other, sliding up and down past each
    /// other.
    DoubleHung,
    /// Two sashes side by side, sliding past each other.
    Sliding,
}

impl WindowType {
    pub const ALL: [WindowType; 5] = [
        WindowType::Fixed,
        WindowType::Casement,
        WindowType::Awning,
        WindowType::DoubleHung,
        WindowType::Sliding,
    ];

    /// Its name, as `PlanWindowType` has it.
    pub fn name(self) -> &'static str {
        match self {
            WindowType::Fixed => "Fixed",
            WindowType::Casement => "Casement",
            WindowType::Awning => "Awning",
            WindowType::DoubleHung => "DoubleHung",
            WindowType::Sliding => "Sliding",
        }
    }

    /// Its sashes swing open on hinges.
    pub fn swings(self) -> bool {
        matches!(self, WindowType::Casement | WindowType::Awning)
    }

    fn of(value: Option<&Value>) -> WindowType {
        match value {
            Some(Value::EnumItem(item)) => WindowType::ALL
                .into_iter()
                .find(|kind| kind.name() == item.item)
                .unwrap_or_default(),
            _ => WindowType::default(),
        }
    }
}

/// The glass in a window or a glazed door (`PlanGlass`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GlassKind {
    #[default]
    Clear,
    /// Dark, letting less light through.
    Tinted,
    /// Milky: light comes through, the view doesn't.
    Frosted,
}

impl GlassKind {
    pub const ALL: [GlassKind; 3] = [GlassKind::Clear, GlassKind::Tinted, GlassKind::Frosted];

    /// Its name, as `PlanGlass` has it.
    pub fn name(self) -> &'static str {
        match self {
            GlassKind::Clear => "Clear",
            GlassKind::Tinted => "Tinted",
            GlassKind::Frosted => "Frosted",
        }
    }

    /// Its material, colour and transparency. Glass is drawn at most
    /// 0.3 opaque however low its Transparency, so frosted glass is a
    /// milky plastic.
    pub fn look(self) -> (Material, Color3, f32) {
        match self {
            // Nearly colourless, as window glass is (a little green at its
            // edge): what's behind it and the sky it reflects show, not a
            // blue sheet.
            GlassKind::Clear => (Material::Glass, Color3::new(0.74, 0.8, 0.79), 0.75),
            GlassKind::Tinted => (Material::Glass, Color3::new(0.12, 0.15, 0.17), 0.0),
            GlassKind::Frosted => (Material::SmoothPlastic, Color3::new(0.9, 0.92, 0.94), 0.35),
        }
    }

    fn of(value: Option<&Value>) -> GlassKind {
        match value {
            Some(Value::EnumItem(item)) => GlassKind::ALL
                .into_iter()
                .find(|kind| kind.name() == item.item)
                .unwrap_or_default(),
            _ => GlassKind::default(),
        }
    }
}

/// What an opening is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpeningKind {
    Door,
    Window,
    /// A plain hole, without a frame.
    Opening,
}

impl OpeningKind {
    pub const NAMES: [&'static str; 3] = ["Door", "Window", "Opening"];

    /// Its name, as `PlanOpeningKind` has it.
    pub fn name(self) -> &'static str {
        match self {
            OpeningKind::Door => "Door",
            OpeningKind::Window => "Window",
            OpeningKind::Opening => "Opening",
        }
    }

    /// A bare one's `Width`, `Height` and `Sill`, in units, as the class
    /// has them: a door's and an opening's first preset ([`PRESETS`]), a
    /// window's the plain Single (the Window tool places Double Hung).
    pub fn defaults(self) -> (f32, f32, f32) {
        match self {
            OpeningKind::Door => (2.95, 6.0, 0.0),
            OpeningKind::Window => (4.0, 4.0, 3.0),
            OpeningKind::Opening => (5.0, 7.5, 0.0),
        }
    }

    fn of(value: Option<&Value>) -> OpeningKind {
        match value {
            Some(Value::EnumItem(item)) if item.item == "Door" => OpeningKind::Door,
            Some(Value::EnumItem(item)) if item.item == "Opening" => OpeningKind::Opening,
            _ => OpeningKind::Window,
        }
    }
}

/// A FloorPlan's own settings: where it stands and how its walls look.
#[derive(Clone, Debug, PartialEq)]
pub struct PlanSettings {
    pub origin: Vec3,
    /// Only its turn round Y counts.
    pub turn: f32,
    pub wall_height: f32,
    pub wall_thickness: f32,
    pub wall_material: Material,
    /// A material file the walls are drawn with instead, if any.
    pub wall_variant: Option<String>,
    pub wall_color: Color3,
    pub trim_color: Color3,
    /// The `.trim.json` its trims are drawn with, if any.
    pub trim_sheet: Option<String>,
    /// A material file the trims round openings and rooms are drawn with
    /// instead of `trim_color`'s paint (`TrimMaterialVariant`), if any.
    pub trim_variant: Option<String>,
    pub floor_thickness: f32,
    pub can_collide: bool,
    /// A layer on the outside of its outside walls, if any.
    pub cladding: Option<cladding::Layer>,
    /// A plinth at the foot of its outside walls: how high, and its layer.
    pub plinth: Option<(f32, cladding::Layer)>,
    /// The stem wall and footing under the outside walls, if any.
    pub foundation: Option<foundation::Foundation>,
    // Wall sides:
    /// The finish on its walls' outsides, and on their insides.
    pub outside_finish: wall_sides::Side,
    pub inside_finish: wall_sides::Side,
    // Vents and service details:
    /// The vents in its roofs' boxed soffits (`SoffitVents`).
    pub soffit_vents: SoffitVents,
}

/// One wall, on the plan.
#[derive(Clone, Debug, PartialEq)]
pub struct Wall {
    pub id: InstanceId,
    pub start: Vec2,
    pub end: Vec2,
    pub height: f32,
    pub thickness: f32,
    /// Units its top at `end` is above its top at `start` (`height`): a
    /// sloping top.
    pub rise: f32,
    // Wall sides:
    /// Its own finish outside and inside, over its room's and plan's.
    pub outside_finish: wall_sides::Side,
    pub inside_finish: wall_sides::Side,
}

impl Wall {
    pub fn length(&self) -> f32 {
        self.start.distance(self.end)
    }

    /// One unit along it, from `start` to `end`.
    pub fn direction(&self) -> Vec2 {
        (self.end - self.start).normalize_or_zero()
    }

    /// How high its top is `along` it from `start`.
    pub fn top_at(&self, along: f32) -> f32 {
        let length = self.length();
        if length < 1e-4 {
            return self.height;
        }
        (self.height + self.rise * (along / length).clamp(0.0, 1.0)).max(0.1)
    }
}

/// One opening, on the plan.
#[derive(Clone, Debug, PartialEq)]
pub struct Opening {
    pub id: InstanceId,
    pub wall: Option<InstanceId>,
    pub kind: OpeningKind,
    pub offset: f32,
    pub width: f32,
    pub height: f32,
    pub sill: f32,
    /// A door's leaves: 0, 1 or 2.
    pub leaves: u8,
    pub glazed: bool,
    /// Panes of glass across and up.
    pub panes: (u32, u32),
    /// A single leaf hangs on the right, seen from outside.
    pub hinge_right: bool,
    /// Radians a hinged door's leaves stand open while it's shut.
    pub open: f32,
    pub operation: DoorOperation,
    /// How far through opening a door is, from 0 (shut) to 1 (`IsOpen`).
    /// The plan reads 0 or 1; doors moving in Play are made in between.
    pub opened: f32,
    /// Radians a hinged door's leaves stand open when it's open.
    pub swing: f32,
    /// Players get a prompt to open and close it.
    pub interactive: bool,
    /// An interactive one opens by itself as a player walks up
    /// (`Opens` "WhenNear"), so it has no prompt.
    pub opens_near: bool,
    pub flip: bool,
    pub leaf_color: Color3,
    /// A material file its leaves are drawn with instead of `leaf_color`'s
    /// paint (`LeafMaterialVariant`), if any.
    pub leaf_variant: Option<String>,
    /// A model file stretched over it instead of its frame.
    pub model: Option<String>,
    /// How a window opens.
    pub window: WindowType,
    /// Its glass.
    pub glass: GlassKind,
    /// A window's stool (its inside sill) and the apron under it.
    pub stool: bool,
    /// Model pieces it wears: a window's shutters, a door's handles,
    /// deadbolt and kickplate.
    pub fittings: Fittings,
    /// What's by a door outside: its porch light, doorbell, house number
    /// and mailbox.
    pub details: DoorDetails,
    // Shaped tops:
    /// The shape of its top (`Top`): flat, an arch, or a circle.
    pub top: OpeningTop,
    /// How far its arch rises over its straight sides (`TopRise`); 0 for
    /// its shape's own.
    pub top_rise: f32,
    /// A free shape's points (`ShapePoints`), as written.
    pub shape_points: String,
    // Heads and sills:
    /// What crowns it outside (`HeadStyle`), and what a window stands on
    /// (`SillStyle`); Auto goes by its wall.
    pub head_style: openings::surrounds::Head,
    pub sill_style: openings::surrounds::Sill,
    /// What hangs over it outside: an awning or a canopy (`Canopy`).
    pub canopy: Canopy,
    /// What hangs inside a window: curtains, a blind, either or neither
    /// (`Dressing`, `DressingColor`).
    pub dressing: WindowDressing,
    /// How a door's leaves are made when they aren't glazed
    /// (`DoorStyle`).
    pub door_style: DoorStyle,
    /// How its glass is divided (`Grille`), and a stained grille's
    /// pattern (`StainedPattern`).
    pub grille: Grille,
    pub stained: StainedPattern,
    /// A sectional garage door's panels (`GarageStyle`), and whether its
    /// top section is a row of lights (`GarageWindows`).
    pub garage_style: GarageStyle,
    pub garage_windows: bool,
    /// A door's row of lights over its leaves (`Transom`, how many
    /// across; 0 for none), and how its casing is shaped (`Casing`).
    pub transom: u32,
    pub casing: openings::CasingStyle,
}

/// Where an opening ends up in its wall: units along it from its `Start`
/// (`from` to `to`), and up from the floor (`sill` to `top`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hole {
    pub from: f32,
    pub to: f32,
    pub sill: f32,
    pub top: f32,
    /// How far its trim (a door's casing) reaches past each side of it
    /// on the walls' faces: where a baseboard stops.
    pub trim: f32,
    // Shaped tops:
    /// The shape cut in its box ([`Hole::outline`]), and how far an
    /// arch rises from its spring line up to `top`.
    pub shape: OpeningTop,
    pub rise: f32,
    /// A free shape's points (`shape` Free; a hole with none is a box).
    pub free: Option<FreeShape>,
    // Heads and sills:
    /// Its head and sill outside, and the bands of the wall's outside
    /// layer they take.
    pub surround: Surround,
    /// A garage door's (one that lifts, at the floor): cars drive
    /// through it, so the wall under it is the floor's concrete slab
    /// running through rather than the wall's own look.
    pub drive_through: bool,
    /// An open passage's (an Opening: no frame, no casing): its sides are
    /// the wall's own, so a room's baseboard turns into them.
    pub passage: bool,
}

/// One room, on the plan.
#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    pub id: InstanceId,
    pub point: Vec2,
    pub floor: bool,
    pub floor_material: Material,
    /// A material file the floor is drawn with instead, if any.
    pub floor_variant: Option<String>,
    pub floor_color: Color3,
    pub ceiling: bool,
    pub ceiling_color: Color3,
    /// The colour of the paint on the walls' faces round it, if any.
    pub paint: Option<Color3>,
    pub baseboard: bool,
    pub crown: bool,
    /// The PlanRoof over it, if it has its own (a wing's); none is the
    /// plan's main roof.
    pub roof: Option<InstanceId>,
    // Wall sides:
    /// The finish on its side of the walls round it, over the plan's.
    pub wall_finish: wall_sides::Side,
    /// Whether a roof covers it (false: open to the sky).
    pub has_roof: bool,
}

/// A FloorPlan read from the world: its settings and what's in it, in
/// tree order.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub settings: PlanSettings,
    pub walls: Vec<Wall>,
    pub openings: Vec<Opening>,
    pub rooms: Vec<Room>,
    pub stairs: Vec<Stair>,
    pub roofs: Vec<Roof>,
    /// With no roof of its own, the roof of the levels above it, if any:
    /// what its porches' roofs are covered like (before 2026-12-29 a
    /// two-storey house's porch was the built-in Slate's cobbled look).
    pub roof_above: Option<Roof>,
    /// The level standing on this one's walls (a FloorPlan inside it), if
    /// any, as its porches tie up to it.
    pub level_above: Option<LevelAbove>,
    pub railings: Vec<Railing>,
    /// Its PlanFences, round its plot.
    pub fences: Vec<Fence>,
    pub ramps: Vec<Ramp>,
    pub columns: Vec<Column>,
    pub beams: Vec<Beam>,
    pub skylights: Vec<Skylight>,
    /// Its PlanChimneys.
    pub chimneys: Vec<Chimney>,
    /// Its PlanFixtures, on its walls outside.
    pub fixtures: Vec<WallFixture>,
    /// Its PlanCeilingLights.
    pub ceiling_lights: Vec<CeilingLight>,
    pub porches: Vec<Porch>,
    /// Its PlanBays: bay and bow windows out of its walls.
    pub bays: Vec<Bay>,
    /// Its PlanBalconies, out from its walls at its floor.
    pub balconies: Vec<Balcony>,
    /// A bay's own plan, whose lights it lays out itself: openings keep
    /// the width and place they're given however near a corner, and
    /// windows have slim frames, mulled into the bay's corner posts.
    pub bay_lights: bool,
    /// The stairwells the level below's stairs need in this plan's
    /// floors, on this plan (anticlockwise), when it's a level above:
    /// inside another FloorPlan.
    pub wells_below: Vec<Vec<Vec2>>,
    /// The railings round those stairwells (see [`guards`]), on this plan.
    pub guards_below: Vec<Guard>,
    /// The doors and windows of the levels below, on this plan: each
    /// one's ends along its wall's middle line and that wall's thickness.
    /// An outside chimney coming down past them keeps clear of them.
    pub openings_below: Vec<(Vec2, Vec2, f32)>,
    /// A level above, standing on the walls of the level below (its
    /// walls run down through its floor onto theirs).
    pub on_walls_below: bool,
    /// How high the ground under the whole house is, on this plan: 0, or
    /// below it for a level above (where downspouts reach down to).
    pub ground: f32,
    /// The terrain under it, if any ([`Grade`]): `None` from
    /// [`Plan::of`], which `Generators::update` fills in.
    pub grade: Option<std::sync::Arc<Grade>>,
    // Gutter layout:
    /// Gutters and downspouts placed by hand (PlanGutter, PlanDownspout),
    /// for roofs whose GutterLayout is ByHand.
    pub by_hand: roof_edges::ByHand,
    // Downspout heads:
    /// Hand-placed downspouts (PlanDownspout) with a head of their own,
    /// each with its point on the plan.
    pub own_heads: Vec<(Vec2, hoppers::Head)>,
    // Vents and service details:
    /// Its PlanRoofs' gable vents and vent pipes.
    pub roof_vents: Vec<RoofVents>,
}

fn number(instance: &axcenity_core::Instance, name: &str, default: f32) -> f32 {
    instance
        .property(name)
        .and_then(Value::as_number)
        .filter(|n| n.is_finite())
        .map_or(default, |n| n as f32)
}

fn vector2(instance: &axcenity_core::Instance, name: &str) -> Option<Vec2> {
    match instance.property(name) {
        Some(Value::Vector2(v)) => Some(Vec2::new(v.x, v.y)).filter(|v| v.is_finite()),
        _ => None,
    }
}

fn color(instance: &axcenity_core::Instance, name: &str, default: Color3) -> Color3 {
    match instance.property(name) {
        Some(Value::Color3(c)) => *c,
        _ => default,
    }
}

fn material(instance: &axcenity_core::Instance, name: &str, default: Material) -> Material {
    match instance.property(name) {
        Some(Value::Material(m)) => *m,
        _ => default,
    }
}

/// The path in the string property `name`, trimmed: `None` when empty.
pub(crate) fn path(instance: &axcenity_core::Instance, name: &str) -> Option<String> {
    match instance.property(name) {
        Some(Value::String(path)) if !path.trim().is_empty() => Some(path.trim().to_owned()),
        _ => None,
    }
}

fn flag(instance: &axcenity_core::Instance, name: &str, default: bool) -> bool {
    match instance.property(name) {
        Some(Value::Bool(b)) => *b,
        _ => default,
    }
}

/// The PlanRoof `item` (`id`).
fn roof_of(id: InstanceId, item: &axcenity_core::Instance) -> Roof {
    Roof {
        id,
        shape: RoofShape::of(item.property("Shape")),
        pitch: number(item, "Pitch", 30.0).clamp(0.0, 75.0).to_radians(),
        height: number(item, "Height", 0.0).clamp(0.0, 1000.0),
        lower_pitch: number(item, "LowerPitch", 0.0).clamp(0.0, 85.0),
        break_height: number(item, "BreakHeight", 0.0).clamp(0.0, 1000.0),
        parapet: number(item, "Parapet", 1.5).clamp(0.0, 100.0),
        overhang: number(item, "Overhang", 1.0).clamp(0.0, 50.0),
        thickness: number(item, "Thickness", 0.5).clamp(0.05, 10.0),
        material: material(item, "Material", Material::Slate),
        variant: path(item, "MaterialVariant"),
        color: color(item, "Color", Color3::new(0.32, 0.3, 0.32)),
        base: number(item, "Base", 0.0).clamp(0.0, 1000.0),
        fascia: !matches!(item.property("Fascia"), Some(Value::Bool(false))),
        gutters: !matches!(item.property("Gutters"), Some(Value::Bool(false))),
        splash_blocks: !matches!(item.property("SplashBlocks"), Some(Value::Bool(false))),
        under_eaves: UnderEaves::of(item.property("Eaves")),
        ridge_caps: flag(item, "RidgeCaps", true),
        flashing: flag(item, "ValleyFlashing", true),
        brackets: Brackets::of(item),
        gable_accent: GableAccent::of(item),
        // Roofing materials:
        covering: roofing::Covering::of(item.property("Covering")),
        // Belly band:
        belly_band: flag(item, "BellyBand", true),
        // Roof trim and flashing:
        trim: roof_trim::RoofTrim::of(&path(item, "Trim").unwrap_or_default()),
        // Gutter layout:
        gutter_layout: roof_edges::GutterLayout::of(item.property("GutterLayout")),
        // Drawn roofs:
        outline: drawn_roofs::drawn_outline(&path(item, "Outline").unwrap_or_default()),
        // Downspout heads and straps:
        downspouts: hoppers::Fittings::of(item),
        // Roof handles:
        gable_points: drawn_roofs::gable_points(&path(item, "GableEnds").unwrap_or_default()),
        // Roof joins: worked out as it's built.
        against: Vec::new(),
    }
}

/// A level above a plan, as its porches need it (`porches.rs`): a
/// porch's roof ties into the wall up at that level's floor, under its
/// windows, as a real porch's does.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LevelAbove {
    /// Units its floor stands over the plan's floor.
    pub floor: f32,
    /// Its walls' middle lines, on the plan below.
    pub walls: Vec<(Vec2, Vec2)>,
    /// Its doors and windows on the plan below: each one's ends along
    /// its wall's middle line, and its sill over that level's floor.
    pub openings: Vec<(Vec2, Vec2, f32)>,
}

/// The first FloorPlan inside `plan` (read in `this`'s plan), read from its
/// own items without making its Plan, which reads this one.
fn level_above(world: &World, plan: InstanceId, this: &Plan) -> Option<LevelAbove> {
    let level = world.get(plan)?.children().iter().copied().find(|&c| {
        world
            .get(c)
            .is_some_and(|i| i.class() == ClassName::FloorPlan)
    })?;
    let instance = world.get(level)?;
    let position = match instance.property("Position") {
        Some(Value::Vector3(v)) => v3(*v),
        _ => Vec3::ZERO,
    };
    let turn = match instance.property("Orientation") {
        Some(Value::Vector3(o)) => o.y,
        _ => 0.0,
    };
    let rotation = rotation_from_orientation(Vec3::new(0.0, turn, 0.0));
    let onto = |p: Vec2| this.to_plan(position + rotation * Vec3::new(p.x, 0.0, p.y));
    let walls: Vec<(InstanceId, Vec2, Vec2)> = instance
        .children()
        .iter()
        .filter_map(|&c| {
            let item = world.get(c)?;
            (item.class() == ClassName::PlanWall)
                .then(|| Some((c, vector2(item, "Start")?, vector2(item, "End")?)))?
        })
        .collect();
    let openings = instance
        .children()
        .iter()
        .filter_map(|&c| {
            let item = world.get(c)?;
            if item.class() != ClassName::PlanOpening {
                return None;
            }
            let Some(Value::Instance(Some(wall))) = item.property("Wall") else {
                return None;
            };
            let &(_, start, end) = walls.iter().find(|(id, ..)| id == wall)?;
            let d = (end - start).normalize_or_zero();
            let middle = start + d * number(item, "Offset", 0.0);
            let half = d * number(item, "Width", 4.0).max(0.1) / 2.0;
            let sill = number(item, "Sill", 0.0).max(0.0);
            Some((onto(middle - half), onto(middle + half), sill))
        })
        .collect();
    Some(LevelAbove {
        floor: position.y - this.settings.origin.y,
        walls: walls.iter().map(|&(_, a, b)| (onto(a), onto(b))).collect(),
        openings,
    })
}

/// The roof over the levels above `plan` (a FloorPlan with none of its
/// own): the first PlanRoof in a FloorPlan inside it, however deep. A
/// porch on the ground floor of a house with its roof upstairs is
/// covered like it ([`Plan::roof_above`]).
fn roof_above(world: &World, plan: InstanceId) -> Option<Roof> {
    let mut levels: Vec<InstanceId> = world
        .get(plan)?
        .children()
        .iter()
        .copied()
        .filter(|&c| {
            world
                .get(c)
                .is_some_and(|i| i.class() == ClassName::FloorPlan)
        })
        .collect();
    levels.reverse();
    while let Some(level) = levels.pop() {
        let Some(instance) = world.get(level) else {
            continue;
        };
        for &child in instance.children() {
            let Some(item) = world.get(child) else {
                continue;
            };
            match item.class() {
                ClassName::PlanRoof => return Some(roof_of(child, item)),
                ClassName::FloorPlan => levels.insert(0, child),
                _ => {}
            }
        }
    }
    None
}

/// The FloorPlan `id` is in, or `id` itself if it's one.
pub fn plan_of(world: &World, id: InstanceId) -> Option<InstanceId> {
    let instance = world.get(id)?;
    if instance.class() == ClassName::FloorPlan {
        return Some(id);
    }
    let parent = instance.parent()?;
    (world.get(parent)?.class() == ClassName::FloorPlan).then_some(parent)
}

/// Whether the PlanWall `wall` is one of its plan's outside walls (along
/// the outline round its rooms), so a door in it opens outdoors.
pub fn is_outside_wall(world: &World, wall: InstanceId) -> bool {
    let Some(plan) = plan_of(world, wall).and_then(|id| Plan::of(world, id)) else {
        return false;
    };
    let Some(index) = plan.wall_index(wall) else {
        return false;
    };
    foundation::is_outside(&plan, &Layout::of(&plan), index)
}

impl Plan {
    /// The FloorPlan `plan`, or `None` if it isn't one.
    pub fn of(world: &World, plan: InstanceId) -> Option<Plan> {
        let plan_id = plan;
        let instance = world.get(plan)?;
        if instance.class() != ClassName::FloorPlan {
            return None;
        }
        let vector = |name| {
            instance
                .property(name)
                .and_then(Value::as_vector3)
                .map(v3)
                .filter(|v| v.is_finite())
        };
        let wall_height = number(instance, "WallHeight", 10.0).clamp(0.5, 1000.0);
        let wall_thickness = number(instance, "WallThickness", 1.0).clamp(0.05, 50.0);
        let settings = PlanSettings {
            origin: vector("Position").unwrap_or(Vec3::ZERO),
            turn: vector("Orientation").map_or(0.0, |o| o.y),
            wall_height,
            wall_thickness,
            wall_material: material(instance, "WallMaterial", Material::Plastic),
            wall_variant: path(instance, "WallMaterialVariant"),
            wall_color: color(instance, "WallColor", Color3::new(0.88, 0.86, 0.82)),
            trim_color: color(instance, "TrimColor", Color3::new(0.36, 0.3, 0.25)),
            floor_thickness: number(instance, "FloorThickness", 1.0).clamp(0.0, 50.0),
            can_collide: flag(instance, "CanCollide", true),
            cladding: flag(instance, "Cladding", false).then(|| cladding::Layer {
                material: material(instance, "CladdingMaterial", Material::Brick),
                variant: path(instance, "CladdingMaterialVariant"),
                color: color(instance, "CladdingColor", Color3::new(0.56, 0.3, 0.24)),
                thickness: number(instance, "CladdingThickness", 0.3).clamp(0.02, 10.0),
            }),
            plinth: {
                let height = number(instance, "PlinthHeight", 0.0).clamp(0.0, 100.0);
                (height > 0.01).then(|| {
                    (
                        height,
                        cladding::Layer {
                            material: material(instance, "PlinthMaterial", Material::Granite),
                            variant: None,
                            color: color(instance, "PlinthColor", Color3::new(0.45, 0.44, 0.42)),
                            thickness: 0.3,
                        },
                    )
                })
            },
            foundation: flag(instance, "Foundation", false).then(|| foundation::Foundation {
                depth: number(instance, "FoundationDepth", 4.0).clamp(0.1, 1000.0),
                below_ground: number(instance, "FoundationBelowGround", 2.0).clamp(0.0, 1000.0),
                material: material(instance, "FoundationMaterial", Material::Concrete),
                color: color(instance, "FoundationColor", Color3::new(0.6, 0.6, 0.58)),
            }),
            trim_sheet: match instance.property("TrimSheet") {
                Some(Value::String(path)) if !path.trim().is_empty() => {
                    Some(path.trim().to_owned())
                }
                _ => None,
            },
            // Architectural materials:
            trim_variant: path(instance, "TrimMaterialVariant"),
            // Wall sides:
            outside_finish: wall_sides::Side::of(instance, "OutsideFinish", "OutsideFinishColor"),
            inside_finish: wall_sides::Side::of(instance, "InsideFinish", "InsideFinishColor"),
            // Vents and service details:
            soffit_vents: SoffitVents::of(instance.property("SoffitVents")),
        };
        let mut walls = Vec::new();
        let mut openings = Vec::new();
        let mut rooms = Vec::new();
        let mut stairs = Vec::new();
        let mut roofs = Vec::new();
        let mut railings = Vec::new();
        let mut fences = Vec::new();
        let mut ramps = Vec::new();
        let mut columns = Vec::new();
        let mut beams = Vec::new();
        let mut skylights = Vec::new();
        let mut chimneys = Vec::new();
        let mut fixtures = Vec::new();
        let mut ceiling_lights = Vec::new();
        // Whether lamps switched on from dusk to dawn are on.
        let dusk = crate::after_dusk(world);
        let mut porches = Vec::new();
        let mut bays = Vec::new();
        let mut balconies = Vec::new();
        let mut by_hand = roof_edges::ByHand::default();
        for &child in instance.children() {
            let Some(item) = world.get(child) else {
                continue;
            };
            match item.class() {
                ClassName::PlanWall => {
                    let (Some(start), Some(end)) = (vector2(item, "Start"), vector2(item, "End"))
                    else {
                        continue;
                    };
                    let own = |name, plan: f32, most: f32| {
                        let n = number(item, name, 0.0);
                        if n > 0.0 { n.min(most) } else { plan }
                    };
                    walls.push(Wall {
                        id: child,
                        start,
                        end,
                        height: own("Height", wall_height, 1000.0),
                        thickness: own("Thickness", wall_thickness, 50.0),
                        rise: number(item, "Rise", 0.0).clamp(-1000.0, 1000.0),
                        // Wall sides:
                        outside_finish: wall_sides::Side::of(
                            item,
                            "OutsideFinish",
                            "OutsideFinishColor",
                        ),
                        inside_finish: wall_sides::Side::of(
                            item,
                            "InsideFinish",
                            "InsideFinishColor",
                        ),
                    });
                }
                ClassName::PlanOpening => openings.push(Opening {
                    id: child,
                    wall: match item.property("Wall") {
                        Some(Value::Instance(wall)) => *wall,
                        _ => None,
                    },
                    kind: OpeningKind::of(item.property("Kind")),
                    offset: number(item, "Offset", 0.0),
                    width: number(item, "Width", 4.0).max(0.1),
                    height: number(item, "Height", 4.0).max(0.1),
                    sill: number(item, "Sill", 0.0).max(0.0),
                    leaves: number(item, "Leaves", 1.0).clamp(0.0, 2.0).round() as u8,
                    glazed: flag(item, "Glazed", false),
                    panes: (
                        number(item, "PanesAcross", 1.0).clamp(1.0, 12.0).round() as u32,
                        number(item, "PanesUp", 1.0).clamp(1.0, 12.0).round() as u32,
                    ),
                    hinge_right: matches!(
                        item.property("Hinge"),
                        Some(Value::EnumItem(hinge)) if hinge.item == "Right"
                    ),
                    open: number(item, "Open", 0.0).clamp(0.0, 120.0).to_radians(),
                    operation: DoorOperation::of(item.property("Operation")),
                    opened: if flag(item, "IsOpen", false) {
                        1.0
                    } else {
                        0.0
                    },
                    swing: number(item, "SwingAngle", 90.0)
                        .clamp(0.0, 120.0)
                        .to_radians(),
                    interactive: flag(item, "Interactive", true),
                    opens_near: matches!(
                        item.property("Opens"),
                        Some(Value::EnumItem(opens)) if opens.item == "WhenNear"
                    ),
                    flip: flag(item, "Flip", false),
                    leaf_color: color(item, "LeafColor", Color3::new(0.45, 0.33, 0.22)),
                    leaf_variant: path(item, "LeafMaterialVariant"),
                    window: WindowType::of(item.property("WindowType")),
                    glass: GlassKind::of(item.property("Glass")),
                    stool: flag(item, "Stool", true),
                    fittings: Fittings::of(item),
                    details: DoorDetails::of(item),
                    model: match item.property("Model") {
                        Some(Value::String(model)) if !model.trim().is_empty() => {
                            Some(model.trim().to_owned())
                        }
                        _ => None,
                    },
                    // Shaped tops:
                    top: OpeningTop::of(item.property("Top")),
                    top_rise: number(item, "TopRise", 0.0).clamp(0.0, 1000.0),
                    shape_points: match item.property("ShapePoints") {
                        Some(Value::String(text)) => text.clone(),
                        _ => String::new(),
                    },
                    head_style: openings::surrounds::Head::of(item.property("HeadStyle")),
                    sill_style: openings::surrounds::Sill::of(item.property("SillStyle")),
                    canopy: Canopy::of(item),
                    dressing: WindowDressing::of(item),
                    door_style: DoorStyle::of(item.property("DoorStyle")),
                    grille: Grille::of(item.property("Grille")),
                    stained: StainedPattern::of(item.property("StainedPattern")),
                    garage_style: GarageStyle::of(item.property("GarageStyle")),
                    garage_windows: flag(item, "GarageWindows", false),
                    transom: number(item, "Transom", 0.0).clamp(0.0, 12.0) as u32,
                    casing: openings::CasingStyle::of(item.property("Casing")),
                }),
                ClassName::PlanRoom => rooms.push(Room {
                    id: child,
                    point: vector2(item, "Point").unwrap_or(Vec2::ZERO),
                    floor: flag(item, "Floor", true),
                    floor_material: material(item, "FloorMaterial", Material::WoodPlanks),
                    floor_variant: path(item, "FloorMaterialVariant"),
                    floor_color: color(item, "FloorColor", Color3::new(0.6, 0.45, 0.32)),
                    ceiling: flag(item, "Ceiling", false),
                    ceiling_color: color(item, "CeilingColor", Color3::new(0.95, 0.95, 0.93)),
                    paint: flag(item, "PaintWalls", false)
                        .then(|| color(item, "WallPaint", Color3::new(0.86, 0.82, 0.72))),
                    baseboard: flag(item, "Baseboard", false),
                    crown: flag(item, "Crown", false),
                    roof: match item.property("Roof") {
                        Some(Value::Instance(roof)) => *roof,
                        _ => None,
                    },
                    // Wall sides:
                    wall_finish: wall_sides::Side::of(item, "WallFinish", "WallFinishColor"),
                    has_roof: flag(item, "HasRoof", true),
                }),
                ClassName::PlanRoof => roofs.push(roof_of(child, item)),
                ClassName::PlanRamp => ramps.push(Ramp {
                    id: child,
                    start: vector2(item, "Start").unwrap_or(Vec2::ZERO),
                    end: vector2(item, "End").unwrap_or(Vec2::new(0.0, 30.0)),
                    width: number(item, "Width", 4.0).clamp(0.5, 100.0),
                    base: number(item, "Base", 0.0).clamp(-1000.0, 1000.0),
                    rise: number(item, "Rise", 2.0).clamp(0.0, 1000.0),
                    slope: number(item, "Slope", 12.0).clamp(1.0, 100.0),
                    most_rise: number(item, "MostRise", 2.2).clamp(0.1, 1000.0),
                    landing: number(item, "LandingLength", 4.4).clamp(0.5, 100.0),
                    railing: railings::Sides::of(item.property("Railing")),
                    railing_height: number(item, "RailingHeight", 2.6).clamp(0.5, 20.0),
                    railing_style: railings::Style::of(item.property("RailingStyle")),
                    material: material(item, "Material", Material::Concrete),
                    variant: path(item, "MaterialVariant"),
                    color: color(item, "Color", Color3::new(0.62, 0.62, 0.6)),
                    // Stair styles and undersides:
                    underside: Underside::of(item.property("Underside")),
                }),
                ClassName::PlanColumn => columns.push(Column {
                    id: child,
                    at: vector2(item, "Point").unwrap_or(Vec2::ZERO),
                    base: number(item, "Base", 0.0).clamp(-1000.0, 1000.0),
                    height: number(item, "Height", 0.0).clamp(0.0, 1000.0),
                    width: number(item, "Width", 1.0).clamp(0.1, 50.0),
                    shape: ColumnShape::of(item.property("Shape")),
                    trim: flag(item, "Trim", true),
                    material: material(item, "Material", Material::Plastic),
                    variant: path(item, "MaterialVariant"),
                    color: color(item, "Color", Color3::new(0.93, 0.92, 0.89)),
                }),
                ClassName::PlanGutter => by_hand
                    .gutters
                    .push((child, vector2(item, "Point").unwrap_or(Vec2::ZERO))),
                ClassName::PlanDownspout => by_hand
                    .downspouts
                    .push((child, vector2(item, "Point").unwrap_or(Vec2::ZERO))),
                ClassName::PlanSkylight => skylights.push(Skylight {
                    id: child,
                    at: vector2(item, "Point").unwrap_or(Vec2::ZERO),
                    width: number(item, "Width", 3.0).clamp(0.5, 100.0),
                    length: number(item, "Length", 4.0).clamp(0.5, 100.0),
                    glass: GlassKind::of(item.property("Glass")),
                    color: color(item, "Color", Color3::new(0.25, 0.26, 0.28)),
                }),
                ClassName::PlanChimney => chimneys.push(Chimney {
                    id: child,
                    at: vector2(item, "Point").unwrap_or(Vec2::ZERO),
                    // Wide enough for the pots asked for.
                    width: number(item, "Width", 2.6)
                        .clamp(0.5, 40.0)
                        .max(chimneys::width_for_pots(chimney_pots(item))),
                    depth: number(item, "Depth", 1.8).clamp(0.5, 40.0),
                    extra_height: number(item, "ExtraHeight", 0.0).clamp(0.0, 100.0),
                    material: material(item, "Material", Material::Brick),
                    variant: path(item, "MaterialVariant"),
                    color: color(item, "Color", Color3::new(0.55, 0.3, 0.22)),
                    corbel: !matches!(item.property("Corbel"), Some(Value::Bool(false))),
                    pots: chimney_pots(item),
                    cap: matches!(item.property("Cap"), Some(Value::Bool(true))),
                    model: path(item, "Model"),
                }),
                ClassName::PlanFixture => fixtures.push(WallFixture {
                    id: child,
                    wall: match item.property("Wall") {
                        Some(Value::Instance(wall)) => *wall,
                        _ => None,
                    },
                    kind: FixtureKind::of(item.property("Kind")),
                    offset: number(item, "Offset", 8.0),
                    height: number(item, "Height", 0.0).clamp(0.0, 1000.0),
                    color: color(item, "Color", Color3::new(0.74, 0.75, 0.74)),
                    flip: flag(item, "Flip", false),
                    lamp: Lamp::of(item, dusk),
                }),
                ClassName::PlanCeilingLight => ceiling_lights.push(CeilingLight {
                    id: child,
                    at: vector2(item, "Point").unwrap_or(Vec2::ZERO),
                    kind: CeilingKind::of(item.property("Kind")),
                    drop: number(item, "Drop", 2.5).clamp(0.0, 100.0),
                    height: number(item, "Height", 0.0).clamp(0.0, 1000.0),
                    color: color(item, "Color", Color3::new(0.07, 0.07, 0.075)),
                    lamp: Lamp::of(item, dusk),
                }),
                ClassName::PlanBay => bays.push(Bay {
                    id: child,
                    wall: match item.property("Wall") {
                        Some(Value::Instance(wall)) => *wall,
                        _ => None,
                    },
                    shape: BayShape::of(item.property("Shape")),
                    offset: number(item, "Offset", 8.0),
                    width: number(item, "Width", 8.0).clamp(1.0, 100.0),
                    depth: number(item, "Depth", 2.0).clamp(0.2, 50.0),
                    side_angle: number(item, "SideAngle", 45.0).clamp(15.0, 90.0).to_radians(),
                    lights: number(item, "Lights", 5.0).clamp(3.0, 9.0).round() as usize,
                    base: BayBase::of(item.property("Base")),
                    panels: bays::BayPanels::of(item.property("Panels")),
                    roof: BayRoof::of(item.property("Roof")),
                    pitch: number(item, "RoofPitch", 30.0).clamp(5.0, 60.0).to_radians(),
                    covering: (!flag(item, "MatchHouseRoof", true))
                        .then(|| roofing::Covering::of(item.property("RoofCovering"))),
                    knee: number(item, "Knee", 1.2).clamp(0.1, 100.0),
                    sill: number(item, "Sill", 2.5).clamp(0.0, 100.0),
                    window_height: number(item, "WindowHeight", 5.0).clamp(0.5, 100.0),
                    window: WindowType::of(item.property("WindowType")),
                    match_windows: flag(item, "MatchHouseWindows", true),
                    flip: flag(item, "Flip", false),
                }),
                ClassName::PlanBalcony => balconies.push(Balcony {
                    id: child,
                    wall: match item.property("Wall") {
                        Some(Value::Instance(wall)) => *wall,
                        _ => None,
                    },
                    kind: BalconyKind::of(item.property("Kind")),
                    brackets: BalconyBrackets::of(item.property("Brackets")),
                    offset: number(item, "Offset", 8.0),
                    width: number(item, "Width", 8.0).clamp(1.0, 100.0),
                    depth: number(item, "Depth", 4.0).clamp(0.5, 50.0),
                    railing: railings::Style::of(item.property("RailingStyle")),
                    railing_height: number(item, "RailingHeight", 3.0).clamp(0.5, 20.0),
                    material: material(item, "Material", Material::Concrete),
                    variant: path(item, "MaterialVariant"),
                    color: color(item, "Color", Color3::new(0.78, 0.77, 0.74)),
                    metal_color: color(item, "MetalColor", Color3::new(0.1, 0.1, 0.11)),
                    flip: flag(item, "Flip", false),
                }),
                ClassName::PlanPorch => porches.push(Porch {
                    id: child,
                    start: vector2(item, "Start").unwrap_or(Vec2::ZERO),
                    end: vector2(item, "End").unwrap_or(Vec2::new(16.0, 0.0)),
                    depth: number(item, "Depth", 6.0).clamp(1.0, 100.0),
                    deck: flag(item, "Deck", true),
                    skirt: flag(item, "Skirt", true),
                    steps: flag(item, "Steps", true),
                    deck_material: material(item, "DeckMaterial", Material::WoodPlanks),
                    deck_variant: path(item, "DeckMaterialVariant"),
                    deck_color: color(item, "DeckColor", Color3::new(0.55, 0.42, 0.3)),
                    post_spacing: number(item, "PostSpacing", 8.0).clamp(1.0, 100.0),
                    post_width: number(item, "PostWidth", 0.8).clamp(0.1, 10.0),
                    post_shape: ColumnShape::of(item.property("PostShape")),
                    post_material: material(item, "PostMaterial", Material::Wood),
                    post_variant: path(item, "PostMaterialVariant"),
                    post_color: color(item, "PostColor", Color3::new(0.93, 0.92, 0.89)),
                    roof: flag(item, "Roof", true),
                    roof_pitch: number(item, "RoofPitch", 14.0)
                        .clamp(1.0, 60.0)
                        .to_radians(),
                    // Simple porches:
                    raised: flag(item, "Raised", true),
                    posts: flag(item, "Posts", true),
                    railings: flag(item, "Railings", false),
                    roof_shape: PorchRoof::of(item.property("RoofShape")),
                    covering: (!flag(item, "MatchHouseRoof", true))
                        .then(|| roofing::Covering::of(item.property("RoofCovering"))),
                    // Stair handles and railings at creation:
                    railing_style: railings::Style::of(item.property("RailingStyle")),
                }),
                ClassName::PlanBeam => beams.push(Beam {
                    id: child,
                    start: vector2(item, "Start").unwrap_or(Vec2::ZERO),
                    end: vector2(item, "End").unwrap_or(Vec2::new(10.0, 0.0)),
                    top: number(item, "Top", 0.0).clamp(0.0, 1000.0),
                    depth: number(item, "Depth", 1.0).clamp(0.05, 50.0),
                    width: number(item, "Width", 0.6).clamp(0.05, 50.0),
                    material: material(item, "Material", Material::Wood),
                    variant: path(item, "MaterialVariant"),
                    color: color(item, "Color", Color3::new(0.5, 0.36, 0.24)),
                }),
                ClassName::PlanRailing => railings.push(Railing {
                    id: child,
                    start: vector2(item, "Start").unwrap_or(Vec2::ZERO),
                    end: vector2(item, "End").unwrap_or(Vec2::new(10.0, 0.0)),
                    base: number(item, "Base", 0.0).clamp(-1000.0, 1000.0),
                    rise: number(item, "Rise", 0.0).clamp(-1000.0, 1000.0),
                    height: number(item, "Height", 3.0).clamp(0.5, 20.0),
                    spacing: number(item, "Spacing", 0.39).clamp(0.1, 20.0),
                    style: railings::Style::of(item.property("Style")),
                    material: material(item, "Material", Material::Wood),
                    variant: path(item, "MaterialVariant"),
                    color: color(item, "Color", Color3::new(0.55, 0.4, 0.28)),
                }),
                ClassName::PlanFence => fences.push(Fence {
                    id: child,
                    start: vector2(item, "Start").unwrap_or(Vec2::ZERO),
                    end: vector2(item, "End").unwrap_or(Vec2::new(20.0, 0.0)),
                    style: fences::Style::of(item.property("Style")),
                    height: number(item, "Height", fences::Style::Picket.height()).clamp(0.5, 20.0),
                    slope: fences::Slope::of(item.property("Slope")),
                    gate: fences::Gate::of(item.property("Gate")),
                    gate_at: number(item, "GateAt", 0.5).clamp(0.0, 1.0),
                    material: material(item, "Material", Material::Wood),
                    variant: path(item, "MaterialVariant"),
                    color: color(item, "Color", fences::Style::Picket.finish().1),
                }),
                ClassName::PlanStair => stairs.push(Stair {
                    id: child,
                    start: vector2(item, "Start").unwrap_or(Vec2::ZERO),
                    end: vector2(item, "End").unwrap_or(Vec2::new(0.0, 12.0)),
                    shape: StairShape::of(item.property("Shape")),
                    turn_left: !matches!(
                        item.property("Turn"),
                        Some(Value::EnumItem(turn)) if turn.item == "Right"
                    ),
                    width: number(item, "Width", 4.0).clamp(0.5, 100.0),
                    base: number(item, "Base", 0.0).clamp(-1000.0, 1000.0),
                    // To the floor above from its foot, unless it has its
                    // own.
                    rise: match number(item, "Rise", 0.0) {
                        rise if rise > 0.0 => rise.min(1000.0),
                        _ => (wall_height + settings.floor_thickness
                            - number(item, "Base", 0.0).clamp(-1000.0, 1000.0))
                        .max(0.5),
                    },
                    own_rise: number(item, "Rise", 0.0) > 0.0,
                    railing: railings::Sides::of(item.property("Railing")),
                    railing_height: number(item, "RailingHeight", 3.0).clamp(0.5, 20.0),
                    railing_style: railings::Style::of(item.property("RailingStyle")),
                    solid: stair_underside(item) == Underside::Solid,
                    nosing: number(item, "Nosing", 0.1).clamp(0.0, 0.5),
                    open_risers: !matches!(item.property("OpenRisers"), Some(Value::Bool(false))),
                    landing_depth: number(item, "LandingDepth", 0.0).clamp(0.0, 100.0),
                    well_railing: !matches!(item.property("WellRailing"), Some(Value::Bool(false))),
                    wall_handrail: !matches!(
                        item.property("WallHandrail"),
                        Some(Value::Bool(false))
                    ),
                    walls: Vec::new(),
                    smooth: !matches!(item.property("SmoothCollision"), Some(Value::Bool(false))),
                    step_height: number(item, "StepHeight", 0.75).clamp(0.1, 10.0),
                    material: material(item, "Material", Material::Wood),
                    variant: path(item, "MaterialVariant"),
                    color: color(item, "Color", Color3::new(0.55, 0.4, 0.28)),
                    flight: Flight::default(),
                    // Stair styles and undersides:
                    style: StairStyle::of(item.property("Style")),
                    underside: stair_underside(item),
                    legacy_open: matches!(item.property("Solid"), Some(Value::Bool(false)))
                        && Underside::of(item.property("Underside")) == Underside::Solid,
                    riser_color: color(item, "RiserColor", Color3::new(0.95, 0.94, 0.91)),
                    riser_variant: path(item, "RiserMaterialVariant"),
                    side_color: color(item, "SideColor", Color3::new(0.95, 0.94, 0.91)),
                    side_variant: path(item, "SideMaterialVariant"),
                }),
                _ => {}
            }
        }
        stairs::join_flights(&mut stairs, wall_height + settings.floor_thickness);
        // Vents and service details: its roofs' vents, by roof.
        let roof_vents = roofs
            .iter()
            .filter_map(|r: &Roof| Some(RoofVents::of(r.id, world.get(r.id)?)))
            .collect();
        for stair in &mut stairs {
            stair.walls = walls
                .iter()
                .map(|w| (w.start, w.end, w.thickness))
                .collect();
        }
        let mut plan = Plan {
            settings,
            walls,
            openings,
            rooms,
            stairs,
            roofs,
            railings,
            fences,
            ramps,
            columns,
            beams,
            skylights,
            chimneys,
            fixtures,
            ceiling_lights,
            porches,
            bays,
            balconies,
            bay_lights: false,
            roof_above: None,
            level_above: None,
            wells_below: Vec::new(),
            guards_below: Vec::new(),
            openings_below: Vec::new(),
            on_walls_below: false,
            ground: 0.0,
            grade: None,
            // Downspout heads:
            own_heads: by_hand
                .downspouts
                .iter()
                .filter_map(|&(id, at)| Some((at, hoppers::own_head(world.get(id)?)?)))
                .collect(),
            by_hand,
            roof_vents,
        };
        if plan.roofs.is_empty() {
            plan.roof_above = roof_above(world, plan_id);
        }
        plan.level_above = level_above(world, plan_id, &plan);
        // A level above: the level below's stairs come up through it.
        if let Some(below) = instance
            .parent()
            .filter(|&parent| world.get(parent).map(|p| p.class()) == Some(ClassName::FloorPlan))
            .and_then(|parent| Plan::of(world, parent))
        {
            // It stands on the walls below.
            plan.settings.foundation = None;
            plan.on_walls_below = true;
            plan.wells_below = below
                .stairs
                .iter()
                .flat_map(Stair::wells)
                .map(|well| {
                    well.into_iter()
                        .map(|p| plan.to_plan(below.to_world(p, 0.0)))
                        .collect()
                })
                .collect();
            plan.ground = below.to_world(Vec2::ZERO, below.ground).y - plan.settings.origin.y;
            let onto = |p: Vec2| plan.to_plan(below.to_world(p, 0.0));
            let guards_below = guards(&below.stairs)
                .into_iter()
                .map(|guard| Guard {
                    a: onto(guard.a),
                    b: onto(guard.b),
                    out: (onto(guard.a + guard.out) - onto(guard.a)).normalize_or_zero(),
                    ..guard
                })
                .collect();
            let openings_below = below
                .openings
                .iter()
                .filter_map(|opening| {
                    let wall = below.walls.iter().find(|w| Some(w.id) == opening.wall)?;
                    let d = wall.direction();
                    let middle = wall.start + d * opening.offset;
                    let half = d * opening.width / 2.0;
                    Some((middle - half, middle + half, wall.thickness))
                })
                .chain(below.openings_below.iter().copied())
                .map(|(a, b, thickness)| (onto(a), onto(b), thickness))
                .collect();
            plan.guards_below = guards_below;
            plan.openings_below = openings_below;
        }
        Some(plan)
    }

    /// The wall `id` stands for, by its place in `walls`.
    pub fn wall_index(&self, id: InstanceId) -> Option<usize> {
        self.walls.iter().position(|wall| wall.id == id)
    }

    /// Where `opening` ends up in its wall, kept inside it, or `None` if
    /// its wall isn't in the plan.
    pub fn hole(&self, opening: &Opening) -> Option<Hole> {
        let wall = &self.walls[self.wall_index(opening.wall?)?];
        let (a, b) = self.opening_room(opening)?;
        let width = opening.width.min(b - a);
        let middle = opening.offset.clamp(a + width / 2.0, b - width / 2.0);
        let (from, to) = (middle - width / 2.0, middle + width / 2.0);
        // Under the wall's top all the way across, where it slopes.
        let lowest = wall.top_at(from).min(wall.top_at(to));
        let sill = opening.sill.min(lowest - 0.1).max(0.0);
        let top = (sill + opening.height).min(lowest);
        let trim = if opening.kind == OpeningKind::Door && opening.model.is_none() {
            openings::casing_reach(opening)
        } else {
            0.0
        };
        // A model is stretched over the box. A door takes a circle as a
        // half round: its leaves need a floor. A door keeps its box for a
        // free shape (its leaves are square), and so does a free shape
        // without points.
        let door = opening.kind == OpeningKind::Door;
        let free = FreeShape::of(&opening.shape_points);
        let shape = match opening.top {
            _ if opening.model.is_some() => OpeningTop::Flat,
            OpeningTop::Circle if door => OpeningTop::Round,
            OpeningTop::Free if door || free.is_none() => OpeningTop::Flat,
            shape => shape,
        };
        let free = free.filter(|_| shape == OpeningTop::Free);
        // A door's arch leaves it at least half its height to hang its
        // leaves in.
        let room = if opening.kind == OpeningKind::Door {
            (top - sill) / 2.0
        } else {
            top - sill
        };
        let rise = openings::shaped::rise_of(shape, opening.top_rise, to - from, room);
        let mut hole = Hole {
            from,
            to,
            sill,
            top,
            trim,
            shape,
            rise,
            free,
            surround: Default::default(),
            drive_through: door && opening.operation.rises() && sill < 0.05,
            passage: opening.kind == OpeningKind::Opening && opening.model.is_none(),
        };
        let index = self.wall_index(opening.wall?)?;
        hole.surround = openings::surrounds::surround(self, index, opening, &hole);
        (top - sill > 0.05).then_some(hole)
    }

    /// Where along its wall `opening`'s hole may be, from its start: clear
    /// of the walls meeting it at its ends (with room for a door's
    /// casing), unless that leaves no room at all. `None` on a wall too
    /// short for any.
    pub fn opening_room(&self, opening: &Opening) -> Option<(f32, f32)> {
        let wall = &self.walls[self.wall_index(opening.wall?)?];
        let length = wall.length();
        if length < SHORTEST {
            return None;
        }
        let (a, b) = (
            self.corner_clear(wall, wall.start),
            self.corner_clear(wall, wall.end),
        );
        Some(if length - a - b < SHORTEST {
            (0.0, length)
        } else {
            (a, length - b)
        })
    }

    /// Units from `wall`'s end at `point` that its openings keep clear:
    /// past the face of the walls that meet it there, with room for a
    /// door's casing. 0 where no wall meets it, or one carries straight on.
    fn corner_clear(&self, wall: &Wall, point: Vec2) -> f32 {
        let d = wall.direction();
        let face = self
            .walls
            .iter()
            .filter(|other| !std::ptr::eq(*other, wall))
            .filter(|other| other.start.distance(point) < JOIN || other.end.distance(point) < JOIN)
            .filter_map(|other| {
                let sin = d.perp_dot(other.direction()).abs();
                (sin > 0.3).then(|| other.thickness / 2.0 / sin)
            })
            .fold(0.0, f32::max);
        if self.bay_lights {
            0.0
        } else if face > 0.0 {
            face + openings::CASING_REACH
        } else {
            0.0
        }
    }

    /// The holes cut into the wall at `index`, in order along it, kept
    /// from overlapping.
    pub fn holes(&self, index: usize) -> Vec<Hole> {
        let id = self.walls[index].id;
        let mut holes: Vec<Hole> = self
            .openings
            .iter()
            .filter(|opening| opening.wall == Some(id))
            .filter_map(|opening| self.hole(opening))
            // A bay opens the wall between its faces.
            .chain(self.bays.iter().filter_map(|bay| bay.host_hole(self, index)))
            .collect();
        holes.sort_by(|a, b| a.from.total_cmp(&b.from));
        let mut kept: Vec<Hole> = Vec::new();
        for mut hole in holes {
            if let Some(last) = kept.last() {
                hole.from = hole.from.max(last.to);
            }
            if hole.to - hole.from > 0.05 {
                kept.push(hole);
            }
        }
        kept
    }

    /// The point `along` units along wall `index` and `up` above the
    /// floor, and the turn of a box lying along it, on the plan.
    fn on_wall(&self, index: usize, along: f32, up: f32) -> (Vec3, Quat) {
        let wall = &self.walls[index];
        let d = wall.direction();
        let p = wall.start + d * along;
        (
            Vec3::new(p.x, up, p.y),
            Quat::from_rotation_y((-d.y).atan2(d.x)),
        )
    }

    /// `blocks` worked out on the plan, placed in the world.
    pub fn place(&self, blocks: Vec<Block>) -> Vec<Block> {
        let turn = rotation_from_orientation(Vec3::new(0.0, self.settings.turn, 0.0));
        let origin = self.settings.origin;
        blocks
            .into_iter()
            .map(|block| Block {
                center: origin + turn * block.center,
                rotation: turn * block.rotation,
                ..block
            })
            .collect()
    }

    /// The ground's height under `at` (on the plan): the terrain's there
    /// ([`Plan::grade`]), else the plan's own ground.
    pub fn ground_at(&self, at: Vec2) -> f32 {
        self.grade
            .as_ref()
            .and_then(|grade| grade.at(at))
            .unwrap_or(self.ground)
    }

    /// A point on the plan (`up` above its ground), in the world.
    pub fn to_world(&self, point: Vec2, up: f32) -> Vec3 {
        let turn = rotation_from_orientation(Vec3::new(0.0, self.settings.turn, 0.0));
        self.settings.origin + turn * Vec3::new(point.x, up, point.y)
    }

    /// A point in the world, on the plan (its height left out).
    pub fn to_plan(&self, point: Vec3) -> Vec2 {
        let turn = rotation_from_orientation(Vec3::new(0.0, self.settings.turn, 0.0));
        let local = turn.inverse() * (point - self.settings.origin);
        Vec2::new(local.x, local.z)
    }

    fn wall_look(&self) -> Look {
        part(self.settings.wall_material, self.settings.wall_color, 0.0)
            .with_variant(self.settings.wall_variant.as_deref())
    }
}

/// The turn of a box whose X runs along `x`, on the plan.
pub(crate) fn turn(x: Vec2) -> Quat {
    Quat::from_rotation_y((-x.y).atan2(x.x))
}

/// Somewhere on the plan to put boxes: `x` along and `z` across (each one
/// unit long, square to each other) from `origin`.
#[derive(Clone, Copy)]
struct Frame {
    origin: Vec2,
    x: Vec2,
    z: Vec2,
}

impl Frame {
    /// A box from `x.0` to `x.1` along, `y.0` to `y.1` up and `z.0` to
    /// `z.1` across, or nothing if it's too thin to see.
    fn block(
        &self,
        name: &'static str,
        x: (f32, f32),
        y: (f32, f32),
        z: (f32, f32),
        look: &Look,
    ) -> Option<Block> {
        let size = Vec3::new(x.1 - x.0, y.1 - y.0, z.1 - z.0);
        if size.min_element() < 0.01 {
            return None;
        }
        let middle = self.origin + self.x * (x.0 + x.1) / 2.0 + self.z * (z.0 + z.1) / 2.0;
        Some(Block {
            name,
            center: Vec3::new(middle.x, (y.0 + y.1) / 2.0, middle.y),
            rotation: turn(self.x),
            size,
            look: look.clone(),
        })
    }
}

/// `look`, as a wedge.
fn as_wedge(look: &Look) -> Look {
    look.as_wedge()
}

/// How a plan's trims round openings and rooms look: its trim material
/// file as pictured (white, so its own colours show), else `material`
/// painted `TrimColor`.
pub(crate) fn trim_look(settings: &PlanSettings, material: Material) -> Look {
    match &settings.trim_variant {
        Some(path) => part(material, Color3::new(1.0, 1.0, 1.0), 0.0).with_variant(Some(path)),
        None => part(material, settings.trim_color, 0.0),
    }
}

/// What's under a PlanStair: its Underside, but open stairs saved
/// before Underside (Solid off) stand on posts under their landings,
/// as Supports.
fn stair_underside(item: &axcenity_core::Instance) -> Underside {
    let underside = Underside::of(item.property("Underside"));
    let open = matches!(item.property("Solid"), Some(Value::Bool(false)));
    if open && underside == Underside::Solid {
        Underside::Supports
    } else {
        underside
    }
}

fn part(material: Material, color: Color3, transparency: f32) -> Look {
    Look::Part {
        wedge: false,
        material,
        color,
        transparency,
        place: None,
        variant: None,
    }
}

/// A piece of a wall between two corners of the graph: units along its
/// wall from its `Start` (`from` to `to`), and where its four corners
/// ended up after the mitres, as units along the wall. `a` is the face to
/// the left going from `Start` to `End` (seen with Y down), `b` the other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segment {
    pub wall: usize,
    pub from: f32,
    pub to: f32,
    pub start_a: f32,
    pub start_b: f32,
    pub end_a: f32,
    pub end_b: f32,
    nodes: [usize; 2],
}

/// The middle of a corner three or more walls meet at, to fill: a
/// polygon on the plan, as tall as the tallest wall there, made by the
/// first of those walls.
#[derive(Clone, Debug, PartialEq)]
pub struct Hub {
    pub wall: usize,
    pub corners: Vec<Vec2>,
    pub height: f32,
}

/// The plan's walls as a graph: corners, and the pieces of wall between.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    pub nodes: Vec<Vec2>,
    pub segments: Vec<Segment>,
    pub hubs: Vec<Hub>,
}

/// One end of a segment at a corner, looking away from it.
#[derive(Clone, Copy)]
struct End {
    segment: usize,
    at_start: bool,
    direction: Vec2,
    half: f32,
}

impl End {
    fn normal(&self) -> Vec2 {
        self.direction.perp()
    }
}

impl Layout {
    /// The graph of `plan`'s walls, with each piece's mitred corners.
    pub fn of(plan: &Plan) -> Layout {
        let walls = &plan.walls;
        let mut nodes: Vec<Vec2> = Vec::new();
        let mut node_at = |p: Vec2| -> usize {
            if let Some(i) = nodes.iter().position(|n| n.distance(p) <= JOIN) {
                return i;
            }
            nodes.push(p);
            nodes.len() - 1
        };
        let mut segments = Vec::new();
        for (i, wall) in walls.iter().enumerate() {
            let length = wall.length();
            if length < SHORTEST {
                continue;
            }
            let d = wall.direction();
            let mut cuts = vec![0.0, length];
            for (j, other) in walls.iter().enumerate() {
                if i == j || other.length() < SHORTEST {
                    continue;
                }
                // Another wall's end on this one: a T.
                for p in [other.start, other.end] {
                    let along = (p - wall.start).dot(d);
                    let off = (p - wall.start).perp_dot(d).abs();
                    if along > JOIN && along < length - JOIN && off <= JOIN {
                        cuts.push(along);
                    }
                }
                // Crossing it.
                if let Some(along) = crossing(wall, other)
                    && along > JOIN
                    && along < length - JOIN
                {
                    cuts.push(along);
                }
            }
            cuts.sort_by(f32::total_cmp);
            cuts.dedup_by(|b, a| (*b - *a).abs() <= JOIN);
            if let Some(last) = cuts.last_mut() {
                *last = length;
            }
            for pair in cuts.windows(2) {
                let (from, to) = (pair[0], pair[1]);
                if to - from < SHORTEST {
                    continue;
                }
                let a = node_at(wall.start + d * from);
                let b = node_at(wall.start + d * to);
                if a == b {
                    continue;
                }
                segments.push(Segment {
                    wall: i,
                    from,
                    to,
                    start_a: from,
                    start_b: from,
                    end_a: to,
                    end_b: to,
                    nodes: [a, b],
                });
            }
        }
        let mut layout = Layout {
            nodes,
            segments,
            hubs: Vec::new(),
        };
        layout.mitre(plan);
        layout
    }

    /// The ends of segments at each corner, anticlockwise (seen with Y up).
    fn ends(&self, plan: &Plan) -> Vec<Vec<End>> {
        let mut ends: Vec<Vec<End>> = vec![Vec::new(); self.nodes.len()];
        for (s, segment) in self.segments.iter().enumerate() {
            let wall = &plan.walls[segment.wall];
            let d = wall.direction();
            let half = wall.thickness / 2.0;
            ends[segment.nodes[0]].push(End {
                segment: s,
                at_start: true,
                direction: d,
                half,
            });
            ends[segment.nodes[1]].push(End {
                segment: s,
                at_start: false,
                direction: -d,
                half,
            });
        }
        for list in &mut ends {
            list.sort_by(|a, b| angle(a.direction).total_cmp(&angle(b.direction)));
        }
        ends
    }

    /// Runs each segment's faces on to meet its neighbours' at every
    /// corner, and fills the middles of corners three or more walls meet.
    fn mitre(&mut self, plan: &Plan) {
        let ends = self.ends(plan);
        for (node, list) in ends.iter().enumerate() {
            let at = self.nodes[node];
            let count = list.len();
            if count < 2 {
                // A free end stops square at its corner.
                continue;
            }
            // Each end's corner on its left (`left[k]`) and on its right
            // (`right[k]`), looking away from the corner.
            let mut left = vec![Vec2::ZERO; count];
            let mut right = vec![Vec2::ZERO; count];
            // Whether the faces of each pair of neighbours (`k`, `k + 1`)
            // were stopped short of meeting.
            let mut gaps = vec![false; count];
            for k in 0..count {
                let (e, f) = (list[k], list[(k + 1) % count]);
                let p = at + e.normal() * e.half;
                let q = at - f.normal() * f.half;
                let limit = MITRE_LIMIT * e.half.max(f.half) * 2.0;
                let cross = e.direction.perp_dot(f.direction);
                let meet = (cross.abs() > 1e-4)
                    .then(|| p + e.direction * ((q - p).perp_dot(f.direction) / cross))
                    .filter(|corner| corner.distance(at) <= limit);
                match meet {
                    Some(corner) => {
                        left[k] = corner;
                        right[(k + 1) % count] = corner;
                    }
                    None => {
                        left[k] = p;
                        right[(k + 1) % count] = q;
                        gaps[k] = p.distance(q) > 1e-3;
                    }
                }
            }
            // A T-junction: two ends running on straight through it, and
            // a third (the stem) at any angle to them, meeting their side
            // without stopping short. The two run on square and the stem
            // stops against their side, and no hub fills it: a hub stands
            // as tall as the tallest wall there, and its sides over a lower
            // wall showed bare. Where the two differ in thickness, the
            // thicker runs on past the stem, so the stem stands on its
            // side alone, and the thinner stops square against its end (a
            // step, as running on straight).
            let tee = (count == 3)
                .then(|| {
                    (0..3).find(|&k| {
                        let (e, f, g) = (list[(k + 1) % 3], list[(k + 2) % 3], list[k]);
                        e.direction.dot(f.direction) < -0.999
                            && g.direction.dot(e.direction).abs() < 0.99
                            && !gaps[k]
                            && !gaps[(k + 2) % 3]
                    })
                })
                .flatten();
            // (The two running on through it stop short of each other only
            // where they differ in thickness: a step, no hub.)
            let gap = tee.is_none() && gaps.iter().any(|&gap| gap);
            if let Some(stem) = tee {
                let (e, f, g) = (list[(stem + 1) % 3], list[(stem + 2) % 3], list[stem]);
                let (thick, thin) = if e.half >= f.half { (e, f) } else { (f, e) };
                let ([g_left, g_right], past) = tee_stem(
                    at,
                    (thin.direction, thin.half, thick.half),
                    (g.direction, g.half),
                );
                left[stem] = g_left;
                right[stem] = g_right;
                for k in (0..3).filter(|&k| k != stem) {
                    let end = list[k];
                    let foot = at + thin.direction * past;
                    left[k] = foot + end.normal() * end.half;
                    right[k] = foot - end.normal() * end.half;
                }
            }
            for (k, end) in list.iter().enumerate() {
                let segment = &mut self.segments[end.segment];
                let wall = &plan.walls[segment.wall];
                let along = |p: Vec2| (p - wall.start).dot(wall.direction());
                // Looking away from the start, left is face `a`; from the
                // end, it's face `b`.
                if end.at_start {
                    segment.start_a = along(left[k]);
                    segment.start_b = along(right[k]);
                } else {
                    segment.end_b = along(left[k]);
                    segment.end_a = along(right[k]);
                }
            }
            if (count >= 3 && tee.is_none()) || gap {
                let mut corners: Vec<Vec2> = Vec::new();
                for k in 0..count {
                    for p in [right[k], left[k]] {
                        if corners.last().is_none_or(|last| last.distance(p) > 1e-3) {
                            corners.push(p);
                        }
                    }
                }
                if corners.len() > 1 && corners[0].distance(corners[corners.len() - 1]) <= 1e-3 {
                    corners.pop();
                }
                if corners.len() >= 3 && area(&corners).abs() > 1e-4 {
                    let first = list
                        .iter()
                        .map(|end| self.segments[end.segment].wall)
                        .min()
                        .unwrap_or(0);
                    let height = list
                        .iter()
                        .map(|end| plan.walls[self.segments[end.segment].wall].height)
                        .fold(0.0, f32::max);
                    self.hubs.push(Hub {
                        wall: first,
                        corners,
                        height,
                    });
                }
            }
        }
    }

    /// The outline of the smallest space the walls close round `point`
    /// (their middle lines), or `None` if no walls close round it.
    pub fn room(&self, plan: &Plan, point: Vec2) -> Option<Vec<Vec2>> {
        smallest_round(&self.spaces(plan), point).cloned()
    }

    /// What `roof` covers, along the walls' middles: the spaces of the
    /// rooms whose `Roof` is it, joined into one outline where they meet.
    /// A roof no room names covers the rest: the plan's outlines when no
    /// room names any roof, else every space but those another roof
    /// covers. A room with `has_roof` false is under none (a courtyard);
    /// spaces joined round one keep their own outlines.
    pub fn roof_outlines(&self, plan: &Plan, roof: &Roof) -> Vec<Vec<Vec2>> {
        // Drawn by hand: its own, wherever the walls are.
        if !roof.outline.is_empty() {
            return vec![roof.outline.clone()];
        }
        let spaces = self.spaces(plan);
        let space_of = |point: Vec2| smallest_round(&spaces, point).cloned();
        let own: Vec<Vec<Vec2>> = plan
            .rooms
            .iter()
            .filter(|room| room.roof == Some(roof.id) && room.has_roof)
            .filter_map(|room| space_of(room.point))
            .collect();
        if !own.is_empty() {
            return joined(own);
        }
        let roofs: Vec<InstanceId> = plan.roofs.iter().map(|r| r.id).collect();
        let taken: Vec<Vec<Vec2>> = plan
            .rooms
            .iter()
            .filter(|room| {
                // Open to the sky, or under another roof.
                !room.has_roof
                    || room
                        .roof
                        .is_some_and(|r| r != roof.id && roofs.contains(&r))
            })
            .filter_map(|room| space_of(room.point))
            .collect();
        if taken.is_empty() {
            return self.outlines(plan);
        }
        let left: Vec<Vec<Vec2>> = spaces
            .iter()
            .filter(|space| !taken.contains(space))
            .cloned()
            .collect();
        let together = joined(left.clone());
        // Joined round a courtyard open to the sky, the outline would roof
        // it over too: then each space gets its own roof.
        let covered: f32 = together.iter().map(|o| area(o)).sum();
        let own: f32 = left.iter().map(|o| area(o)).sum();
        if covered > own + 0.01 {
            return left;
        }
        together
    }

    /// The outline of every space the walls close round (their middle
    /// lines), anticlockwise seen with Y up.
    pub fn spaces(&self, plan: &Plan) -> Vec<Vec<Vec2>> {
        self.faces(plan)
            .into_iter()
            .filter(|face| area(face) > 0.0)
            .collect()
    }

    /// The outline round the outside of each building the walls make
    /// (their middle lines), anticlockwise seen with Y up: what a roof
    /// covers.
    pub fn outlines(&self, plan: &Plan) -> Vec<Vec<Vec2>> {
        self.faces(plan)
            .into_iter()
            .filter(|face| area(face) < 0.0)
            .map(|mut face| {
                face.reverse();
                face
            })
            .collect()
    }

    /// Every face of the walls' graph, walked keeping it on the left:
    /// spaces they close anticlockwise, the outside of each building
    /// clockwise (seen with Y up).
    fn faces(&self, plan: &Plan) -> Vec<Vec<Vec2>> {
        // Each segment both ways; faces are walked keeping them on the left.
        let ends = self.ends(plan);
        let mut seen = vec![[false; 2]; self.segments.len()];
        let mut spaces = Vec::new();
        for s in 0..self.segments.len() {
            for way in 0..2 {
                if seen[s][way] {
                    continue;
                }
                let mut outline = Vec::new();
                let (mut segment, mut forward) = (s, way == 0);
                for _ in 0..=self.segments.len() * 2 {
                    let index = usize::from(!forward);
                    if seen[segment][index] {
                        break;
                    }
                    seen[segment][index] = true;
                    let nodes = self.segments[segment].nodes;
                    let (from, to) = if forward {
                        (nodes[0], nodes[1])
                    } else {
                        (nodes[1], nodes[0])
                    };
                    outline.push(self.nodes[from]);
                    // At `to`, the next end clockwise from the way back.
                    let list = &ends[to];
                    let Some(back) = list
                        .iter()
                        .position(|end| end.segment == segment && end.at_start != forward)
                    else {
                        break;
                    };
                    let next = list[(back + list.len() - 1) % list.len()];
                    segment = next.segment;
                    forward = next.at_start;
                }
                let outline = without_spikes(outline);
                // Keeping it on the left, a closed space is walked
                // anticlockwise (seen with Y up), so its area is positive;
                // the outside of the walls is walked the other way.
                if outline.len() >= 3 && area(&outline).abs() / 2.0 > 0.01 {
                    spaces.push(outline);
                }
            }
        }
        spaces
    }
}

/// The smallest of `spaces` round `point`.
/// The outlines of `spaces` (anticlockwise, sharing corners where they
/// meet, as a plan's spaces do) joined: the sides two of them share left
/// out, the rest followed round. A ring of spaces round a courtyard gives
/// its outside only.
pub fn joined(spaces: Vec<Vec<Vec2>>) -> Vec<Vec<Vec2>> {
    let key = |p: Vec2| ((p.x / JOIN).round() as i64, (p.y / JOIN).round() as i64);
    let mut sides: Vec<(Vec2, Vec2)> = spaces
        .iter()
        .flat_map(|space| {
            let n = space.len();
            (0..n).map(move |i| (space[i], space[(i + 1) % n]))
        })
        .collect();
    let all = sides.clone();
    sides.retain(|&(a, b)| {
        !all.iter()
            .any(|&(c, d)| key(c) == key(b) && key(d) == key(a))
    });
    let mut out = Vec::new();
    while let Some((start, mut next)) = sides.pop() {
        let mut outline = vec![start];
        while key(next) != key(start) {
            outline.push(next);
            let Some(i) = sides.iter().position(|&(a, _)| key(a) == key(next)) else {
                break;
            };
            next = sides.swap_remove(i).1;
        }
        if outline.len() >= 3 && area(&outline) > 0.0 {
            out.push(outline);
        }
    }
    out
}

pub fn smallest_round(spaces: &[Vec<Vec2>], point: Vec2) -> Option<&Vec<Vec2>> {
    spaces
        .iter()
        .filter(|outline| inside(outline, point))
        .min_by(|a, b| area(a).total_cmp(&area(b)))
}

/// A point well inside `outline`: the middle of its biggest triangle.
pub fn inner_point(outline: &[Vec2]) -> Vec2 {
    triangulate(outline)
        .into_iter()
        .max_by(|a, b| {
            let size = |t: &[Vec2; 3]| (t[1] - t[0]).perp_dot(t[2] - t[0]).abs();
            size(a).total_cmp(&size(b))
        })
        .map_or(outline[0], |[a, b, c]| (a + b + c) / 3.0)
}

/// Where `wall` crosses `other` (both inside), as units along `wall`.
fn crossing(wall: &Wall, other: &Wall) -> Option<f32> {
    let (p, r) = (wall.start, wall.end - wall.start);
    let (q, s) = (other.start, other.end - other.start);
    let cross = r.perp_dot(s);
    if cross.abs() < 1e-6 {
        return None;
    }
    let t = (q - p).perp_dot(s) / cross;
    let u = (q - p).perp_dot(r) / cross;
    let margin = JOIN / other.length().max(JOIN);
    (u > margin && u < 1.0 - margin && (0.0..=1.0).contains(&t)).then(|| t * r.length())
}

fn angle(v: Vec2) -> f32 {
    v.y.atan2(v.x)
}

/// `outline` without the out-and-back spikes a wall poking into a room
/// leaves, and without repeated corners.
fn without_spikes(mut outline: Vec<Vec2>) -> Vec<Vec2> {
    loop {
        let n = outline.len();
        if n < 3 {
            return outline;
        }
        let spike = (0..n).find(|&i| {
            let (prev, here, next) = (outline[(i + n - 1) % n], outline[i], outline[(i + 1) % n]);
            prev.distance(next) <= 1e-4 || here.distance(next) <= 1e-4
        });
        let Some(i) = spike else {
            return outline;
        };
        let next = (i + 1) % n;
        if outline[i].distance(outline[next]) <= 1e-4 {
            outline.remove(next);
        } else {
            // prev, here, prev: drop `here` and the second `prev`.
            let (first, second) = if next > i { (next, i) } else { (i, next) };
            outline.remove(first);
            outline.remove(second);
        }
    }
}

/// Whether `point` is inside the polygon `outline`.
pub fn inside(outline: &[Vec2], point: Vec2) -> bool {
    let n = outline.len();
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        if (a.y > point.y) != (b.y > point.y) {
            let x = a.x + (point.y - a.y) / (b.y - a.y) * (b.x - a.x);
            if point.x < x {
                inside = !inside;
            }
        }
    }
    inside
}

fn is_rectangle(corners: &[Vec2]) -> bool {
    corners.len() == 4
        && (0..4).all(|i| {
            let a = (corners[(i + 1) % 4] - corners[i]).normalize_or_zero();
            let b = (corners[(i + 2) % 4] - corners[(i + 1) % 4]).normalize_or_zero();
            a.dot(b).abs() < 0.01
        })
}

/// A box on wall `index` from `from` to `to` along it and `bottom` to
/// `top` up, as thick as the wall.
fn wall_box(
    plan: &Plan,
    index: usize,
    span: (f32, f32),
    height: (f32, f32),
    look: &Look,
) -> Option<Block> {
    let (from, to) = span;
    let (bottom, top) = height;
    if to - from < 0.01 || top - bottom < 0.01 {
        return None;
    }
    let (center, rotation) = plan.on_wall(index, (from + to) / 2.0, (bottom + top) / 2.0);
    Some(Block {
        name: "Wall",
        center,
        rotation,
        size: Vec3::new(to - from, top - bottom, plan.walls[index].thickness),
        look: look.clone(),
    })
}

/// The wedge on top of a sloping wall over `span`, from `low` to `high`,
/// high at the span's end if `up` (else at its start).
fn wall_slope(
    plan: &Plan,
    index: usize,
    span: (f32, f32),
    (low, high): (f32, f32),
    up: bool,
    look: &Look,
) -> Option<Block> {
    let (from, to) = span;
    if to - from < 0.01 || high - low < 0.01 {
        return None;
    }
    let wall = &plan.walls[index];
    let d = wall.direction();
    let (center, _) = plan.on_wall(index, (from + to) / 2.0, (low + high) / 2.0);
    // A wedge is tall at its +Z end: along the wall towards the high end,
    // with X across so the axes stay right-handed.
    let along = Vec3::new(d.x, 0.0, d.y) * if up { 1.0 } else { -1.0 };
    let across = Vec3::Y.cross(along);
    Some(Block {
        name: "Wall",
        center,
        rotation: Quat::from_mat3(&glam::Mat3::from_cols(across, Vec3::Y, along)),
        size: Vec3::new(wall.thickness, high - low, to - from),
        look: as_wedge(look),
    })
}

/// A prism over the flat triangle `corners` (on the plan), from `bottom`
/// to `top`.
fn prism(
    name: &'static str,
    corners: [Vec2; 3],
    (bottom, top): (f32, f32),
    look: &Look,
) -> Vec<Block> {
    let lift = |p: Vec2| Vec3::new(p.x, (bottom + top) / 2.0, p.y);
    let wedge = as_wedge(look);
    let [a, b, c] = corners;
    triangle_wedges(lift(a), lift(b), lift(c), top - bottom)
        .into_iter()
        .map(|(center, rotation, size)| Block {
            name,
            center,
            rotation,
            size,
            look: wedge.clone(),
        })
        .collect()
}

/// The straight middle of `segment` (a piece of wall), from and to along
/// its wall, and whether each end is a butt joint. A square corner of two
/// walls as thick is a butt joint instead of a mitre: plain boxes, no
/// wedges. The wall nearer along X runs on over the corner and the other
/// stops at its face, the same choice seen from either wall.
fn core_span(plan: &Plan, layout: &Layout, segment: &Segment) -> (f32, f32, [bool; 2]) {
    let wall = &plan.walls[segment.wall];
    let d = wall.direction();
    let mut core_from = segment.start_a.max(segment.start_b);
    let mut core_to = segment.end_a.min(segment.end_b);
    let along_x = d.x.abs() > d.y.abs() + 0.01;
    let along_y = d.y.abs() > d.x.abs() + 0.01;
    // Only one other wall at the corner, square to this one (as thick or
    // not: the one running through reaches the other's outer face, the
    // other stops at its inner face, which is where the mitre's corners
    // are).
    let square = |node: usize| {
        let mut others = layout
            .segments
            .iter()
            .filter(|other| other.nodes.contains(&node) && !std::ptr::eq(*other, segment));
        match (others.next(), others.next()) {
            (Some(other), None) => {
                let wall_there = &plan.walls[other.wall];
                wall_there.direction().dot(d).abs() < 0.01
            }
            _ => false,
        }
    };
    let mut butt = [false, false];
    if square(segment.nodes[0]) && (along_x || along_y) {
        core_from = if along_x {
            segment.start_a.min(segment.start_b)
        } else {
            segment.start_a.max(segment.start_b)
        };
        butt[0] = true;
    }
    if square(segment.nodes[1]) && (along_x || along_y) {
        core_to = if along_x {
            segment.end_a.max(segment.end_b)
        } else {
            segment.end_a.min(segment.end_b)
        };
        butt[1] = true;
    }
    (core_from, core_to, butt)
}

/// A T-junction's stem at `at`, running `stem` (a direction and half its
/// thickness) away from the two walls running on through it, the thinner
/// running `thin` (direction, half thickness) and the thicker `thick_half`
/// thick (`Layout::mitre`): the stem's corners on its left and right, on
/// the thicker one's side, and how far along `thin` the thicker runs on
/// past `at` (past the stem's far side by half its thickness, so the stem
/// stands on it alone).
pub(super) fn tee_stem(
    at: Vec2,
    (thin, thin_half, thick_half): (Vec2, f32, f32),
    (stem, stem_half): (Vec2, f32),
) -> ([Vec2; 2], f32) {
    let across = thin.perp();
    let line = at + across * across.dot(stem).signum() * thick_half;
    let hit = |off: Vec2| {
        let p = at + off;
        p + stem * ((line - p).perp_dot(thin) / stem.perp_dot(thin))
    };
    let corners = [hit(stem.perp() * stem_half), hit(-stem.perp() * stem_half)];
    // A little past it, so its step down to the thinner one is a face of
    // its own, not in line with the stem's side.
    let past = if thick_half > thin_half + 1e-4 {
        corners
            .iter()
            .map(|p| (*p - at).dot(thin))
            .fold(0.0, f32::max)
            + thick_half
    } else {
        0.0
    };
    (corners, past)
}

/// Where the end `k` (0 at its start, 1 at its end) of `segment` is
/// mitred round a corner of just two walls, the other lower there, or is
/// a T-junction's stem cut at an angle against a lower wall's side: how
/// high that lower wall's top is. Over that the end's wedge stops, and the wall
/// ends square at its straight middle's end, its end face showing (an end
/// cap covers it: `cladding::open_ends`).
pub(super) fn mitre_top(plan: &Plan, layout: &Layout, segment: &Segment, k: usize) -> Option<f32> {
    let (core_from, core_to, butt) = core_span(plan, layout, segment);
    let core = if k == 0 { core_from } else { core_to };
    // (Mitred square across by chance, too: no wedge, but its end shows.)
    if butt[k] {
        return None;
    }
    let node = segment.nodes[k];
    let mut others = layout
        .segments
        .iter()
        .filter(|other| other.nodes.contains(&node) && !std::ptr::eq(*other, segment));
    let (other, second) = (others.next()?, others.next());
    let (wall, lower) = (&plan.walls[segment.wall], &plan.walls[other.wall]);
    let at = layout.nodes[node];
    let top_of = |wall: &Wall| wall.top_at((at - wall.start).dot(wall.direction()));
    // A T-junction's stem at an angle (`Layout::mitre`): its end stands on
    // the side of the thicker of the two running on through it.
    if let Some(second) = second {
        if others.next().is_some() {
            return None;
        }
        let (a, b) = (lower, &plan.walls[second.wall]);
        if a.direction().dot(b.direction()).abs() < 0.999
            || a.direction().dot(wall.direction()).abs() > 0.99
        {
            return None;
        }
        // As thick as each other, its foot stands across the joint: on
        // the taller one's side as high as that, over the lower one too,
        // its face over the lower one skinned (`cladding::foot_strip`).
        let top = if (a.thickness - b.thickness).abs() < 1e-3 {
            top_of(a).max(top_of(b))
        } else if a.thickness > b.thickness {
            top_of(a)
        } else {
            top_of(b)
        };
        return (top < wall.top_at(core) - 0.01).then_some(top);
    }
    // Mitred: the two share both corners there (not stopped short of a
    // very sharp corner, with a hub between).
    let corners = |segment: &Segment, k: usize| {
        let wall = &plan.walls[segment.wall];
        let (d, n) = (
            wall.direction(),
            wall.direction().perp() * wall.thickness / 2.0,
        );
        let (a, b) = if k == 0 {
            (segment.start_a, segment.start_b)
        } else {
            (segment.end_a, segment.end_b)
        };
        [wall.start + d * a + n, wall.start + d * b - n]
    };
    let theirs = corners(other, if other.nodes[0] == node { 0 } else { 1 });
    if !corners(segment, k)
        .iter()
        .all(|p| theirs.iter().any(|q| q.distance(*p) < 1e-3))
    {
        return None;
    }
    let top = top_of(lower);
    (top < wall.top_at(core) - 0.01).then_some(top)
}

/// Where along it the wall at `index` ends square (a butt joint's box, a
/// free end, an end cut straight across): its body has an end face across
/// its whole thickness there, which a skin on its face mustn't end in the
/// plane of (`cladding::skin_ends`).
pub(super) fn square_ends(plan: &Plan, layout: &Layout, index: usize) -> Vec<f32> {
    let mut out = Vec::new();
    for segment in layout.segments.iter().filter(|s| s.wall == index) {
        let (from, to, butt) = core_span(plan, layout, segment);
        // Over a lower wall it's mitred to, too (`mitre_top`); not where
        // it runs on straight into a wall as thick and as tall (the two
        // pieces of a wall either side of a T-junction): no end shows
        // there.
        let mitred = |k: usize| mitre_top(plan, layout, segment, k).is_some();
        let wall = &plan.walls[index];
        let runs_on = |k: usize| {
            let node = segment.nodes[k];
            let top = wall.top_at(if k == 0 { from } else { to });
            layout.segments.iter().any(|other| {
                let there = &plan.walls[other.wall];
                !std::ptr::eq(other, segment)
                    && other.nodes.contains(&node)
                    && there.direction().dot(wall.direction()).abs() > 0.999
                    && (there.thickness - wall.thickness).abs() < 1e-3
                    && there.top_at((layout.nodes[node] - there.start).dot(there.direction()))
                        >= top - 1e-3
            })
        };
        for (k, at, square) in [
            (0, from, (segment.start_a - segment.start_b).abs() < 0.01),
            (1, to, (segment.end_a - segment.end_b).abs() < 0.01),
        ] {
            if butt[k] || mitred(k) || (square && !runs_on(k)) {
                out.push(at);
            }
        }
    }
    out
}

/// What the wall at `index` makes, on the plan: for each of its pieces,
/// boxes round its holes and wedge pairs at its mitred ends, and the hubs
/// it fills.
/// The slab across a garage doorway's foot ([`Hole::drive_through`]):
/// the foundation's look, or plain concrete.
fn drive_through_look(plan: &Plan) -> Look {
    match &plan.settings.foundation {
        Some(foundation) => part(foundation.material, foundation.color, 0.0),
        None => part(Material::Concrete, Color3::new(0.6, 0.6, 0.58), 0.0),
    }
}

pub fn wall_blocks(plan: &Plan, layout: &Layout, index: usize) -> Vec<Block> {
    let wall = &plan.walls[index];
    let look = plan.wall_look();
    let holes = plan.holes(index);
    // Walls run down through the floor, so the walls of a level above
    // meet these under its floor.
    let base = -plan.settings.floor_thickness;
    let d = wall.direction();
    let n = d.perp();
    let half = wall.thickness / 2.0;
    // A point `along` the wall on face `a` (+1) or `b` (-1).
    let face = |along: f32, side: f32| wall.start + d * along + n * half * side;
    // The wall from `bottom` up to its top over `span`: a box, and a
    // wedge on it where the top slopes.
    let column = |out: &mut Vec<Block>, span: (f32, f32), bottom: f32| {
        let (a, b) = (wall.top_at(span.0), wall.top_at(span.1));
        let low = a.min(b);
        out.extend(wall_box(plan, index, span, (bottom, low), &look));
        out.extend(wall_slope(plan, index, span, (low, a.max(b)), a < b, &look));
    };
    let mut out = Vec::new();
    for segment in layout.segments.iter().filter(|s| s.wall == index) {
        let (core_from, core_to, butt) = core_span(plan, layout, segment);
        if core_to - core_from < 0.01 {
            // Too short for a straight middle: the whole piece as prisms.
            let quad = [
                face(segment.start_a, 1.0),
                face(segment.end_a, 1.0),
                face(segment.end_b, -1.0),
                face(segment.start_b, -1.0),
            ];
            let top = wall.top_at(segment.start_a.min(segment.end_a));
            for triangle in triangulate(&quad) {
                out.extend(prism("Wall", triangle, (base, top), &look));
            }
            continue;
        }
        // The triangles the mitres add at each end.
        for (k, (butt, a, b, core)) in [
            (butt[0], segment.start_a, segment.start_b, core_from),
            (butt[1], segment.end_a, segment.end_b, core_to),
        ]
        .into_iter()
        .enumerate()
        {
            if butt || (a - b).abs() < 1e-4 {
                continue;
            }
            let short = if (a - core).abs() > (b - core).abs() {
                face(core, 1.0)
            } else {
                face(core, -1.0)
            };
            out.extend(prism(
                "Wall",
                [face(a, 1.0), face(b, -1.0), short],
                // Only as high as a lower wall it's mitred to.
                (
                    base,
                    mitre_top(plan, layout, segment, k)
                        .map_or(wall.top_at(core), |top| top.min(wall.top_at(core))),
                ),
                &look,
            ));
        }
        // The straight middle, cut round its holes.
        let mut cursor = core_from;
        for hole in &holes {
            let (from, to) = (hole.from.max(core_from), hole.to.min(core_to));
            if to <= from {
                continue;
            }
            column(&mut out, (cursor, from), base);
            let under = if hole.drive_through {
                &drive_through_look(plan)
            } else {
                &look
            };
            out.extend(wall_box(plan, index, (from, to), (base, hole.sill), under));
            column(&mut out, (from, to), hole.top);
            // Shaped tops: what the shape leaves of the hole's box.
            out.extend(openings::shaped::wall_spandrel(plan, index, hole, &look));
            cursor = to;
        }
        column(&mut out, (cursor, core_to), base);
    }
    for hub in layout.hubs.iter().filter(|hub| hub.wall == index) {
        for triangle in triangulate(&hub.corners) {
            out.extend(prism("Wall", triangle, (base, hub.height), &look));
        }
    }
    out.extend(wall_caps::cap_blocks(plan, layout, index));
    out.extend(cladding::cladding_blocks(plan, layout, index));
    out.extend(wall_sides::blocks(plan, layout, index));
    out.extend(foundation::foundation_blocks(plan, layout, index));
    out.truncate(MAX_BLOCKS);
    out
}

/// The railings round the stairwells below (`guards`) on the floor
/// `inner`: the stretches of each with this floor beside them, so a room
/// rails what of a stairwell's edge is its own and none goes into a wall.
fn guard_blocks(out: &mut Vec<Block>, inner: &[Vec2], guards: &[Guard]) {
    const STEP: f32 = 0.1;
    const BESIDE: f32 = 0.3;
    let mut posts: Vec<Vec2> = Vec::new();
    for guard in guards {
        // Its posts on the floor at the well's edge, and two railings
        // that meet at a corner of it sharing one there.
        let half = railings::INSET;
        let u = (guard.b - guard.a).normalize_or_zero();
        let (a, b) = (
            guard.a + (guard.out - u) * half,
            guard.b + (guard.out + u) * half,
        );
        let length = a.distance(b);
        let n = (length / STEP).ceil().max(1.0) as usize;
        let at = |k: usize| a.lerp(b, k as f32 / n as f32);
        let on_floor = |k: usize| inside(inner, at(k) + guard.out * BESIDE);
        let look = part(guard.material, guard.color, 0.0).with_variant(guard.variant.as_deref());
        let mut rails = railings::Rails::new(out, &look, guard.height);
        rails.style = guard.style;
        let mut k = 0;
        while k <= n {
            if !on_floor(k) {
                k += 1;
                continue;
            }
            let first = k;
            while k < n && on_floor(k + 1) {
                k += 1;
            }
            let (a, b) = (at(first), at(k));
            if a.distance(b) >= 0.5 {
                for at in [a, b] {
                    if !posts.iter().any(|p| p.distance(at) < railings::POST) {
                        posts.push(at);
                        rails.post(at, 0.0);
                    }
                }
                rails.level(a, b, 0.0);
            }
            k += 1;
        }
    }
}

/// What `room` makes, on the plan: a floor under the plan's ground over
/// the space the walls close round its point (in to the walls' faces,
/// leaving stairwells for the level below's stairs), and a ceiling under
/// the top of its walls if asked (leaving stairwells for this plan's
/// stairs), with railings round those stairwells. Nothing if no walls close round it.
pub fn room_blocks(plan: &Plan, layout: &Layout, room: &Room) -> Vec<Block> {
    let Some(outline) = layout.room(plan, room.point) else {
        return Vec::new();
    };
    let thickness = plan.settings.floor_thickness;
    // In from the walls' middles to their faces: the walls run down
    // through the floor and up to the ceiling.
    let inner = wall_faces(plan, &outline, false);
    let mut out = finish_blocks(plan, &inner, room);
    guard_blocks(&mut out, &inner, &plan.guards_below);
    if thickness < 0.01 {
        out.truncate(MAX_BLOCKS);
        return out;
    }
    if room.floor {
        let look = part(room.floor_material, room.floor_color, 0.0)
            .with_variant(room.floor_variant.as_deref());
        // Its pieces' textures line up into one floor.
        out.extend(
            stairs::holed_slab(
                "Floor",
                &inner,
                (-thickness, thickness),
                &plan.wells_below,
                &look,
            )
            .iter()
            .map(lined_up),
        );
        out.extend(finish::passage_floors(plan, &inner, &look).iter().map(lined_up));
    }
    if room.ceiling {
        let look = part(Material::Plastic, room.ceiling_color, 0.0);
        let top = plan.settings.wall_height;
        let wells: Vec<Vec<Vec2>> = plan.stairs.iter().flat_map(Stair::wells).collect();
        out.extend(stairs::holed_slab(
            "Ceiling",
            &inner,
            (top - thickness, thickness),
            &wells,
            &look,
        ));
    }
    out.truncate(MAX_BLOCKS);
    out
}

/// Where `roof`'s eaves are on the plan, and the gutters and downspouts
/// it lays along them as it is now (its porches' too, for the house's
/// main roof, which theirs follow).
pub fn gutters_laid_out(plan: &Plan, layout: &Layout, roof: &Roof) -> LaidOut {
    roof_edges::laid_out(|| {
        roof_blocks(plan, &layout.roof_outlines(plan, roof), roof);
        if porches::main_roof(plan).is_some_and(|main| main.id == roof.id) {
            for porch in &plan.porches {
                porch_blocks(plan, layout, porch);
            }
        }
    })
}

/// A PlanChimney's `Pots` (0 to 4).
fn chimney_pots(item: &axcenity_core::Instance) -> usize {
    number(item, "Pots", 2.0).round().clamp(0.0, 4.0) as usize
}
