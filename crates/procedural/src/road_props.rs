//! What a TerrainPath stands along its edges: guardrails or concrete
//! barriers, a barrier down its middle, streetlights (with the lights
//! they shine), delineator posts or snow poles, and retaining walls where the ground beside it stands
//! higher than the road.
//!
//! Everything rides on the road's own line ([`road_line`](crate::paths::road_line))
//! and is measured out from its [`span`](PathSettings::span), as its curbs
//! and sidewalks are, so a prop follows every bend and climb of the road.
//! Props stop where the road's curbs and edge lines stop at a junction
//! ([`Cuts`]), so nothing stands across the mouth of a side road.
//!
//! Rails and barriers are profiles swept along the line, like the road's
//! own pieces ([`roads`](crate::roads)); posts, poles and lamp heads are
//! boxes and short sweeps; a retaining wall is built point by point, since
//! its height changes with the hill behind it. Sizes are real ones: a unit
//! is 0.35 m.

use axcenity_core::{ClassName, Color3, Instance, InstanceId, Material, Value, Vector3, World};
use axcenity_mesh_edit::profile::{self, Body, Sweep};
use glam::{DVec2, DVec3, Vec2};

use crate::junctions::Cuts;
use crate::paths::{CURB_WIDTH, PathSettings, SURFACE_RISE};
use crate::roads::{Copied, Piece, flat, kept};
use crate::street_kit::{self, Fixture, KitLight, Part};

mod cables;
mod cushions;
mod gantries;
mod gantry_signs;
mod glare_screens;
mod guardrails;
mod jersey;
mod lights;
mod mileposts;
mod roadside_fences;
mod water;
pub use cushions::Cushions;
pub use gantries::{Gantries, GantryLane, GantryMount, gantry_mounts};
pub use gantry_signs::{
    DEFAULT_MESSAGE as DEFAULT_GANTRY_MESSAGE, board_lines, closed_lanes, closed_lanes_text,
};
pub use jersey::PRECAST_CONCRETE_MATERIAL;
pub use mileposts::Mileposts;
pub(crate) use roadside_fences::{blocks as fence_blocks, painted_wood as fence_painted_wood};
pub use roadside_fences::{NOISE_WALL_MATERIAL, RoadsideFence};
pub(crate) use mileposts::dress;
pub use water::{ORANGE_PLASTIC_MATERIAL, PLASTIC_ORANGE, PLASTIC_WHITE, WHITE_PLASTIC_MATERIAL};
pub(crate) mod steel;
pub use guardrails::Ends;
use guardrails::Rail;
pub use steel::{
    CAST_IRON_MATERIAL, DULL_GALVANIZED_MATERIAL, GALVANIZED_MATERIAL, GRIMY_CAST_IRON_MATERIAL,
    WEATHERED_MATERIAL, WORN_CAST_IRON_MATERIAL,
};

/// Units a prop's foot reaches below the ground it stands on, so it shows
/// no gap where the ground beside the road isn't quite level.
const BURY: f64 = 1.5;
/// Units props stay back from where a junction cuts the road's curbs.
const JUNCTION_MARGIN: f64 = 3.0;

/// Units from the asphalt's edge to a guardrail's face on a road without
/// curbs (about 70 cm), and from a curb's or sidewalk's back with them.
const SHOULDER: f64 = 2.0;
const BEHIND_CURB: f64 = 0.3;

/// An arm streetlight's pole (9 m) and arm (2 m), and a lantern's post (4 m).
const LANTERN_POST: f64 = 11.0;
/// Units from a road's line to a streetlight's pole on a road without
/// curbs, past the asphalt's edge.
const POLE_OUT: f64 = 3.0;
/// The most lights one road shines, however long it is.
const MOST_LIGHTS: usize = 256;

/// Units the ground beside a road must stand above it before a retaining
/// wall holds it back (about 50 cm), the tallest wall, and its thickness.
const WALL_FROM: f64 = 1.5;
const WALL_MOST: f64 = 40.0;
const WALL_THICK: f64 = 1.4;
/// Units of wall above the ground it holds back (its coping).
const WALL_ABOVE: f64 = 0.4;
/// Units over which a wall's ends come down to nothing.
const WALL_END: f64 = 4.0;
/// A wall's cast panels (3.2 m), the expansion joint between two and how
/// far it's set back, and the chamfer along the top of its face.
const WALL_PANEL: f64 = 9.0;
const WALL_JOINT: f64 = 0.12;
const WALL_JOINT_DEPTH: f64 = 0.08;
const WALL_CHAMFER: f64 = 0.2;

/// Colours (sRGB) of what the props are made of.
const BARRIER_CONCRETE: Color3 = Color3::new(0.74, 0.73, 0.7);
const WALL_CONCRETE: Color3 = Color3::new(0.6, 0.59, 0.56);
const LANTERN_BLACK: Color3 = Color3::new(0.07, 0.08, 0.08);
/// A warm white, like an LED streetlight's.
pub const DEFAULT_LIGHT_COLOR: Color3 = Color3::new(1.0, 0.87, 0.7);

mod delineators;
pub use delineators::Delineators;
pub(crate) use delineators::{flexible_post, flexible_post_cap};

/// What runs along a road's edges.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Barrier {
    #[default]
    None,
    /// A steel W-beam on posts, its ends bent down into the ground.
    Guardrail,
    /// Concrete safety barrier segments, sloped at the foot.
    ConcreteBarrier,
    /// A taller steel thrie-beam (three crests) on posts, for heavier
    /// vehicles and bridge approaches.
    ThrieBeam,
    /// A taller (1070 mm) precast concrete F-shape, for trucks.
    FShape,
    /// A 1070 mm concrete barrier cast in place, each face one slope.
    ConstantSlope,
    /// Four steel wire ropes strung tight along posts.
    Cable,
    /// Orange and white plastic segments filled with water, as round
    /// road works.
    WaterFilled,
}

impl Barrier {
    /// Whether it's one of the concrete barriers.
    pub fn is_concrete(self) -> bool {
        concrete_shape(self).is_some()
    }
}

/// A concrete barrier's shape.
fn concrete_shape(barrier: Barrier) -> Option<&'static jersey::Shape> {
    match barrier {
        Barrier::ConcreteBarrier => Some(&jersey::JERSEY),
        Barrier::FShape => Some(&jersey::F_SHAPE),
        Barrier::ConstantSlope => Some(&jersey::CONSTANT_SLOPE),
        Barrier::None
        | Barrier::Guardrail
        | Barrier::ThrieBeam
        | Barrier::Cable
        | Barrier::WaterFilled => None,
    }
}

/// Which edges of a road a prop stands on, right and left as seen going
/// from the Spline's first point to its last.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sides {
    #[default]
    Both,
    Right,
    Left,
    /// Both, but taking turns: a light on the right, then one on the left.
    Staggered,
}

/// The streetlights along a road.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lights {
    #[default]
    None,
    /// A cobra-head streetlight: a tapered galvanized pole 9.1 m tall
    /// with an arm reaching over the road, as along highways and main
    /// roads.
    Arm,
    /// A short black post with a lantern on top: a town street's or a
    /// park's.
    Lantern,
    /// A high mast 30 m tall with a ring of floodlights, lighting a wide
    /// stretch of highway or an interchange from far apart.
    HighMast,
}

/// What a cobra-head streetlight's pole stands on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LightBase {
    /// A tapered square cover over the base plate and its anchor bolts.
    #[default]
    Cover,
    /// The bare base plate, its anchor bolts and nuts showing.
    Plate,
}

/// The utility poles along a road.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Poles {
    #[default]
    None,
    /// Creosoted wooden poles with timber crossarms.
    Wood,
    /// Spun concrete poles with steel crossarms.
    Concrete,
}

/// Units between one utility pole and the next by default (about 40 m),
/// and the closest they may stand (about 15 m).
pub const DEFAULT_POLE_SPACING: f64 = 115.0;
const MIN_POLE_SPACING: f64 = 40.0;

/// A TerrainPath's roadside settings.
#[derive(Clone, Debug, PartialEq)]
pub struct PropSettings {
    pub barrier: Barrier,
    pub barrier_sides: Sides,
    /// How a guardrail's runs end.
    pub barrier_ends: Ends,
    /// What shields a concrete barrier's ends from oncoming traffic.
    pub cushions: Cushions,
    /// A concrete barrier down the middle.
    pub median: bool,
    /// A glare screen of paddles along the median barrier's top.
    pub glare_screen: bool,
    pub lights: Lights,
    pub light_sides: Sides,
    /// Units between one streetlight and the next on the same side.
    pub light_spacing: f64,
    pub light_color: Color3,
    /// What a cobra head's pole stands on.
    pub light_base: LightBase,
    /// Its streetlights stand as StreetFixtures inside it
    /// ([`road_lights`](crate::road_lights)) instead of being drawn with
    /// it.
    pub separate_lights: bool,
    /// The sign gantries over the road, units apart along it, and
    /// whether each has a catwalk along its front.
    pub gantries: Gantries,
    pub gantry_spacing: f64,
    pub gantry_catwalk: bool,
    /// Whether each gantry carries a lane control signal over each lane,
    /// and a message board over each way's lanes showing `gantry_message`
    /// ([`gantry_signs`]).
    pub gantry_lane_signals: bool,
    pub gantry_message_board: bool,
    pub gantry_message: String,
    /// What the boards over the traffic coming back show, or empty for
    /// `gantry_message` ([`Self::gantry_message_for`]).
    pub gantry_message_back: String,
    /// The lanes whose signals show a red X, as (way, index) from
    /// `GantryClosedLanes` ([`gantry_signs::closed_lanes`]).
    pub gantry_closed_lanes: Vec<(usize, usize)>,
    pub walls: bool,
    /// Utility poles beside the road, strung with their lines
    /// ([`street_kit`](crate::street_kit)), on which sides and how far
    /// apart.
    pub poles: Poles,
    pub pole_sides: Sides,
    pub pole_spacing: f64,
    /// Its poles stand as StreetFixtures inside it
    /// ([`road_poles`](crate::road_poles)), on one side picked the same way
    /// whichever way it was drawn (the other with `poles_other_side`),
    /// instead of being drawn with it.
    pub separate_poles: bool,
    pub poles_other_side: bool,
    /// The posts marking its edges where no barrier stands, on which
    /// sides, and units apart on the straight (closer on curves).
    pub delineators: Delineators,
    pub delineator_sides: Sides,
    pub delineator_spacing: f64,
    /// The mileposts along its right edge, and the mile its line starts
    /// at.
    pub mileposts: Mileposts,
    pub milepost_start: f64,
    /// The fence or wall along its sides out at its right of way, on
    /// which sides, and units out past its outermost piece.
    pub fence: RoadsideFence,
    pub fence_sides: Sides,
    pub fence_offset: f64,
    /// Stretches along the road (as units along its line, seen from
    /// above) its retaining walls and its streetlights leave out: over
    /// bridges and through tunnels ([`structures::prop_gaps`]).
    ///
    /// [`structures::prop_gaps`]: crate::structures
    pub(crate) wall_gaps: Vec<(f64, f64)>,
    pub(crate) light_gaps: Vec<(f64, f64)>,
}

impl PropSettings {
    /// What the message boards over `way`'s lanes show (0 the traffic
    /// going along the line, 1 coming back): the way back's own message,
    /// or the first when it has none.
    pub fn gantry_message_for(&self, way: usize) -> &str {
        if way == 1 && !self.gantry_message_back.trim().is_empty() {
            &self.gantry_message_back
        } else {
            &self.gantry_message
        }
    }

    /// `instance`'s roadside settings, or `None` when it isn't a
    /// TerrainPath that's on.
    pub fn of(instance: &Instance) -> Option<PropSettings> {
        if instance.class() != ClassName::TerrainPath
            || instance.property("Enabled") != Some(&Value::Bool(true))
        {
            return None;
        }
        let item = |name| match instance.property(name) {
            Some(Value::EnumItem(item)) => item.item.as_str(),
            _ => "",
        };
        let sides = |name| match item(name) {
            "Right" => Sides::Right,
            "Left" => Sides::Left,
            "Staggered" => Sides::Staggered,
            _ => Sides::Both,
        };
        let on = |name| instance.property(name) == Some(&Value::Bool(true));
        Some(PropSettings {
            barrier: match item("Barrier") {
                "Guardrail" => Barrier::Guardrail,
                "ConcreteBarrier" => Barrier::ConcreteBarrier,
                "ThrieBeam" => Barrier::ThrieBeam,
                "FShape" => Barrier::FShape,
                "ConstantSlope" => Barrier::ConstantSlope,
                "Cable" => Barrier::Cable,
                "WaterFilled" => Barrier::WaterFilled,
                _ => Barrier::None,
            },
            barrier_sides: sides("BarrierSides"),
            cushions: match item("BarrierCushions") {
                "SandBarrels" => Cushions::SandBarrels,
                "CrashCushion" => Cushions::CrashCushion,
                _ => Cushions::None,
            },
            barrier_ends: match item("BarrierEnds") {
                "ExtruderHead" => Ends::ExtruderHead,
                "Rounded" => Ends::Rounded,
                _ => Ends::TurnedDown,
            },
            median: on("MedianBarrier"),
            glare_screen: on("MedianGlareScreen"),
            lights: match item("StreetLights") {
                "Arm" => Lights::Arm,
                "Lantern" => Lights::Lantern,
                "HighMast" => Lights::HighMast,
                _ => Lights::None,
            },
            light_sides: sides("StreetLightSides"),
            light_spacing: instance
                .property("StreetLightSpacing")
                .and_then(Value::as_number)
                .filter(|n| n.is_finite())
                .unwrap_or(90.0)
                .clamp(10.0, 1000.0),
            light_color: instance
                .property("StreetLightColor")
                .and_then(Value::as_color3)
                .unwrap_or(DEFAULT_LIGHT_COLOR),
            light_base: match item("StreetLightBase") {
                "Plate" => LightBase::Plate,
                _ => LightBase::Cover,
            },
            separate_lights: on("StreetLightsSeparate"),
            gantries: match item("Gantries") {
                "SignBridge" => Gantries::SignBridge,
                "Cantilever" => Gantries::Cantilever,
                _ => Gantries::None,
            },
            gantry_spacing: instance
                .property("GantrySpacing")
                .and_then(Value::as_number)
                .filter(|n| n.is_finite())
                .unwrap_or(400.0)
                .clamp(60.0, 5000.0),
            gantry_catwalk: on("GantryCatwalk"),
            gantry_lane_signals: on("GantryLaneSignals"),
            gantry_message_board: on("GantryMessageBoard"),
            gantry_message: instance
                .property("GantryMessage")
                .and_then(Value::as_str)
                .unwrap_or(gantry_signs::DEFAULT_MESSAGE)
                .to_owned(),
            gantry_message_back: instance
                .property("GantryMessageBack")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
            gantry_closed_lanes: gantry_signs::closed_lanes(
                instance
                    .property("GantryClosedLanes")
                    .and_then(Value::as_str)
                    .unwrap_or(""),
            ),
            walls: on("RetainingWalls"),
            poles: match item("UtilityPoles") {
                "Wood" => Poles::Wood,
                "Concrete" => Poles::Concrete,
                _ => Poles::None,
            },
            pole_sides: match item("UtilityPoleSides") {
                "Left" => Sides::Left,
                "Both" | "Staggered" => Sides::Both,
                _ => Sides::Right,
            },
            pole_spacing: instance
                .property("UtilityPoleSpacing")
                .and_then(Value::as_number)
                .filter(|n| n.is_finite())
                .unwrap_or(DEFAULT_POLE_SPACING)
                .clamp(MIN_POLE_SPACING, 400.0),
            separate_poles: on("UtilityPolesSeparate"),
            poles_other_side: on("UtilityPolesOtherSide"),
            delineators: match item("Delineators") {
                "WhitePosts" => Delineators::WhitePosts,
                "YellowPosts" => Delineators::YellowPosts,
                "SnowPoles" => Delineators::SnowPoles,
                _ => Delineators::None,
            },
            delineator_sides: sides("DelineatorSides"),
            delineator_spacing: instance
                .property("DelineatorSpacing")
                .and_then(Value::as_number)
                .filter(|n| n.is_finite())
                .unwrap_or(140.0)
                .clamp(10.0, 1000.0),
            mileposts: match item("Mileposts") {
                "Miles" => Mileposts::Miles,
                "Tenths" => Mileposts::Tenths,
                _ => Mileposts::None,
            },
            milepost_start: instance
                .property("MilepostStart")
                .and_then(Value::as_number)
                .filter(|n| n.is_finite())
                .unwrap_or(0.0)
                .clamp(0.0, mileposts::LAST_MILE),
            fence: RoadsideFence::of(instance.property("RoadsideFence")),
            fence_sides: sides("RoadsideFenceSides"),
            fence_offset: instance
                .property("RoadsideFenceOffset")
                .and_then(Value::as_number)
                .filter(|n| n.is_finite())
                .unwrap_or(12.0)
                .clamp(0.0, 200.0),
            wall_gaps: Vec::new(),
            light_gaps: Vec::new(),
        })
    }

    /// Whether it stands anything beside the road.
    pub fn any(&self) -> bool {
        self.barrier != Barrier::None
            || self.median
            || self.lights != Lights::None
            || self.walls
            || self.delineators != Delineators::None
            || self.gantries != Gantries::None
            || self.poles != Poles::None
            || self.mileposts != Mileposts::None
            || self.fence != RoadsideFence::None
    }

    /// Whether utility poles stand on `side` (0 right, 1 left).
    fn poles_on(&self, side: usize) -> bool {
        self.poles != Poles::None && on_side(self.pole_sides, side)
    }

    /// The edges (0 right, 1 left) its barriers stand on.
    fn barrier_on(&self, side: usize) -> bool {
        self.barrier != Barrier::None && on_side(self.barrier_sides, side)
    }

    /// Whether a barrier stands on `side` (0 right, 1 left).
    pub(crate) fn barrier_on_side(&self, side: usize) -> bool {
        self.barrier_on(side)
    }
}

/// Units from `path`'s line to the outside of what `props` stand on
/// `side` (0 right, 1 left): its barrier and its streetlights' poles, 0
/// for nothing. A bridge's deck reaches past it.
pub(crate) fn reach(path: &PathSettings, props: &PropSettings, side: usize) -> f64 {
    let mut out: f64 = 0.0;
    if props.barrier_on(side) {
        out = out.max(barrier_anchor(path) + barrier_depth(props.barrier));
    }
    if props.lights != Lights::None && on_side(props.light_sides, side) {
        out = out.max(pole_anchor(path, props, side) + 0.6);
    }
    if gantries::has_leg(props.gantries, side) {
        out = out.max(gantries::reach(path, props, side));
    }
    if props.poles_on(side) {
        out = out.max(utility_anchor(path, props, side) + 0.8);
    }
    out
}

fn on_side(sides: Sides, side: usize) -> bool {
    match sides {
        Sides::Both | Sides::Staggered => true,
        Sides::Right => side == 0,
        Sides::Left => side == 1,
    }
}

/// Whether `instance` has retaining walls, turned-down guardrail ends,
/// mileposts or a roadside fence, which read the ground, so it's made
/// again when the ground changes.
pub(crate) fn reads_ground(instance: &Instance) -> bool {
    PropSettings::of(instance).is_some_and(|props| {
        let guardrail = matches!(props.barrier, Barrier::Guardrail | Barrier::ThrieBeam);
        props.walls
            || (guardrail && props.barrier_ends == Ends::TurnedDown)
            || props.mileposts != Mileposts::None
            || props.fence != RoadsideFence::None
    })
}

/// For a TerrainPath with retaining walls: each side's (right, then left)
/// wall's back as units from the road's line, or `None` for a side
/// without walls (or a path without them). A wall only stands where the
/// ground just past what Apply changes is more than [`WALL_FROM`] above
/// the road, so Apply should keep the ground beyond this offset where it's
/// higher than the road, rather than blending it down to the road.
pub fn wall_sides(instance: &Instance) -> [Option<f32>; 2] {
    let (Some(path), Some(props)) = (PathSettings::of(instance), PropSettings::of(instance)) else {
        return [None; 2];
    };
    if !props.walls {
        return [None; 2];
    }
    [0, 1].map(|side| Some((wall_anchor(&path, &props, side) + WALL_THICK) as f32))
}

/// How far out from the road's line (units, right then left) Apply holds
/// the ground level before a raised or sunk road's sloped sides start:
/// out past the barriers and streetlight poles standing on each side, so
/// they stand on the ground rather than over the slope. The road's own
/// span where nothing stands beside it (or `instance` isn't a road).
pub fn shelf_sides(instance: &Instance) -> [f32; 2] {
    let Some(path) = PathSettings::of(instance) else {
        return [0.0; 2];
    };
    let Some(props) = PropSettings::of(instance) else {
        return [path.span(); 2];
    };
    shelf_of(&path, &props).map(|out| out as f32)
}

/// Each side's (right, then left) units from the line `path`'s road keeps
/// the ground level for what `props` stand beside it, as
/// [`shelf_sides`] says: where its raised or sunk sides start sloping.
pub(crate) fn shelf_of(path: &PathSettings, props: &PropSettings) -> [f64; 2] {
    let span = f64::from(path.span());
    [0, 1].map(|side| {
        let mut out = span;
        if props.barrier_on(side) {
            out = out.max(barrier_anchor(path) + barrier_depth(props.barrier) + SHELF_MARGIN);
        }
        if props.lights != Lights::None && on_side(props.light_sides, side) {
            out = out.max(pole_anchor(path, props, side) + SHELF_MARGIN);
        }
        if props.poles_on(side) {
            out = out.max(utility_anchor(path, props, side) + SHELF_MARGIN);
        }
        out
    })
}

/// Units of level ground kept past a barrier's back or round a pole's
/// foot before a slope starts.
const SHELF_MARGIN: f64 = 1.0;

/// Units above the road's line the ground (or sidewalk) is `away` units
/// out, where a prop stands.
fn base(path: &PathSettings, away: f64) -> f64 {
    let half = f64::from(path.width) / 2.0;
    if path.curbs && away > half && away <= f64::from(path.span()) {
        return f64::from(SURFACE_RISE + path.curb_height);
    }
    f64::from(path.ground_offset(away as f32))
}

/// Units from the line to the road-facing side of a barrier on an edge.
fn barrier_anchor(path: &PathSettings) -> f64 {
    let half = f64::from(path.width) / 2.0;
    let span = f64::from(path.span());
    if span > half + 1e-6 {
        span + BEHIND_CURB
    } else {
        half + SHOULDER
    }
}

/// Units a barrier takes up across, from its road-facing side.
fn barrier_depth(barrier: Barrier) -> f64 {
    match barrier {
        Barrier::None => 0.0,
        Barrier::Guardrail | Barrier::ThrieBeam => guardrails::depth(),
        Barrier::Cable => cables::depth(),
        Barrier::WaterFilled => water::depth(),
        concrete => concrete_shape(concrete).map_or(0.0, |shape| shape.depth()),
    }
}

/// Units from the line to a retaining wall's face on `side`.
fn wall_anchor(path: &PathSettings, props: &PropSettings, side: usize) -> f64 {
    let half = f64::from(path.width) / 2.0;
    let span = f64::from(path.span());
    if props.barrier_on(side) {
        barrier_anchor(path) + barrier_depth(props.barrier) + 0.5
    } else if span > half + 1e-6 {
        span + 0.2
    } else {
        half + 1.5
    }
}

/// Units from the line to a streetlight's pole on `side`.
fn pole_anchor(path: &PathSettings, props: &PropSettings, side: usize) -> f64 {
    let half = f64::from(path.width) / 2.0;
    let span = f64::from(path.span());
    if props.barrier_on(side) {
        // Behind the barrier, clear of its posts and of what hits it.
        barrier_anchor(path) + barrier_depth(props.barrier) + 2.0
    } else if path.sidewalk > 0.0 {
        // On the sidewalk, near the curb.
        (half + f64::from(CURB_WIDTH) + 1.2).min(span - 0.5)
    } else if path.curbs {
        span + 1.0
    } else {
        half + POLE_OUT
    }
}

/// Units from the line to a utility pole's foot on `side`: out past
/// everything else that stands on that side (its barrier, its
/// streetlights' poles), or just behind the curb or sidewalk, or off the
/// shoulder of a road without them.
fn utility_anchor(path: &PathSettings, props: &PropSettings, side: usize) -> f64 {
    let half = f64::from(path.width) / 2.0;
    let span = f64::from(path.span());
    let mut out = if span > half + 1e-6 {
        span + 1.2
    } else {
        half + 5.0
    };
    if props.barrier_on(side) {
        out = out.max(barrier_anchor(path) + barrier_depth(props.barrier) + 2.0);
    }
    if props.lights != Lights::None && on_side(props.light_sides, side) {
        out = out.max(pole_anchor(path, props, side) + 2.0);
    }
    out
}

/// One run of utility poles along a road: each pole's foot, the way
/// toward the road from it, and its spot's name (`R3`: the right side's
/// fourth spot from the line's start, counting the ones left out), the
/// same each time the road is made while its spacing stays the same.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PoleRun {
    pub feet: Vec<DVec3>,
    pub inward: Vec<DVec3>,
    pub spots: Vec<String>,
}

/// The utility poles' feet on each side they stand on (right, then left),
/// every `pole_spacing` along the line, none where a junction cuts that
/// side or over a bridge or through a tunnel, each run split where poles
/// are left out, with the way toward the road at each foot. With
/// `ground` (world X, Z to the ground's height there, `None` off it) a
/// pole stands on the ground, slid a little along the road to find some,
/// and is left out where there's none.
pub(crate) fn utility_runs(
    path: &PathSettings,
    props: &PropSettings,
    line: &[DVec3],
    ring: bool,
    cuts: &Cuts,
    ground: Option<&dyn Fn(DVec2) -> Option<f64>>,
) -> Vec<PoleRun> {
    let mut runs = Vec::new();
    if props.poles == Poles::None || line.len() < 2 {
        return runs;
    }
    let (open, length) = opened(line, ring);
    let spacing = props.pole_spacing;
    for side in 0..2 {
        if !props.poles_on(side) {
            continue;
        }
        let mut gone = side_cuts(cuts, side);
        gone.extend_from_slice(&props.light_gaps);
        let out_x = utility_anchor(path, props, side);
        let foot_y = base(path, out_x);
        let sign = if side == 1 { -1.0 } else { 1.0 };
        let mut run = PoleRun::default();
        let mut at = (spacing / 2.0).min(length / 2.0);
        // Left side poles sit halfway between the right's, as two lines
        // would be strung.
        if side == 1 && props.pole_sides == Sides::Both {
            at = (spacing).min(length / 2.0);
        }
        let mut count = 0;
        let mut spot_number = 0;
        while at <= length - 2.0 && count < MOST_POLES {
            // Slide a pole off a cut (or onto ground) a little before
            // leaving it out.
            let clear = |a: f64| gone.iter().all(|&(lo, hi)| a < lo || a > hi);
            let foot = |a: f64| {
                let (p, way) = point_at(&open, a);
                let out = right_of(way) * sign;
                let foot = p + out * out_x + DVec3::Y * foot_y;
                match ground {
                    Some(ground) => ground(DVec2::new(foot.x, foot.z))
                        .map(|y| (DVec3::new(foot.x, y, foot.z), out)),
                    None => Some((foot, out)),
                }
            };
            let spot = [0.0, 6.0, -6.0, 12.0, -12.0]
                .into_iter()
                .map(|d| at + d)
                .filter(|&a| a > 0.0 && a < length && clear(a))
                .find_map(foot);
            match spot {
                Some((foot, out)) => {
                    run.feet.push(foot);
                    run.inward.push(-out);
                    run.spots.push(format!(
                        "{}{spot_number}",
                        if side == 1 { 'L' } else { 'R' }
                    ));
                    count += 1;
                }
                None => {
                    if run.feet.len() > 1 {
                        runs.push(std::mem::take(&mut run));
                    } else {
                        run = PoleRun::default();
                    }
                }
            }
            at += spacing;
            spot_number += 1;
        }
        if !run.feet.is_empty() {
            runs.push(run);
        }
    }
    runs
}

/// The most utility poles one road stands.
const MOST_POLES: usize = 400;

/// The stretches (along the line) `side`'s props leave out at junctions:
/// where its curbs or edge line stop, and its zebra crossings, so nothing
/// stands in a pedestrian's way off one.
fn side_cuts(cuts: &Cuts, side: usize) -> Vec<(f64, f64)> {
    cuts.kerb[side]
        .iter()
        .chain(&cuts.edge[side])
        .chain(&cuts.crossings)
        .chain(&cuts.tracks)
        .map(|&(a, b)| (a.min(b) - JUNCTION_MARGIN, a.max(b) + JUNCTION_MARGIN))
        .collect()
}

/// Where a road's line is `along` units along it (seen from above), and
/// the way it runs there (flat, unit length).
fn point_at(line: &[DVec3], along: f64) -> (DVec3, DVec3) {
    let mut walked = 0.0;
    for pair in line.windows(2) {
        let length = flat(pair[0], pair[1]);
        if length > 0.0 && walked + length >= along {
            let t = ((along - walked) / length).clamp(0.0, 1.0);
            let way = DVec3::new(pair[1].x - pair[0].x, 0.0, pair[1].z - pair[0].z) / length;
            return (pair[0].lerp(pair[1], t), way);
        }
        walked += length;
    }
    let n = line.len();
    let way = if n >= 2 {
        DVec3::new(
            line[n - 1].x - line[n - 2].x,
            0.0,
            line[n - 1].z - line[n - 2].z,
        )
        .normalize_or_zero()
    } else {
        DVec3::X
    };
    (line.last().copied().unwrap_or_default(), way)
}

/// The right of a way along the ground: the profile's X in a sweep.
fn right_of(way: DVec3) -> DVec3 {
    DVec3::new(-way.z, 0.0, way.x)
}

/// A box: `center`, its three (unit, square, right-handed: the first is
/// the second crossed with the third) axes and half its size along each,
/// as a Body with one convex piece to collide as.
pub(crate) fn cuboid(center: DVec3, axes: [DVec3; 3], half: [f64; 3]) -> Body {
    let mut body = Body::default();
    let corner = |sx: f64, sy: f64, sz: f64| {
        center + axes[0] * (half[0] * sx) + axes[1] * (half[1] * sy) + axes[2] * (half[2] * sz)
    };
    // Each face: its normal's axis and sign, and two axes across it.
    for (axis, sign) in [
        (0, 1.0),
        (0, -1.0),
        (1, 1.0),
        (1, -1.0),
        (2, 1.0),
        (2, -1.0),
    ] {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        let normal = axes[axis] * sign;
        let base = body.positions.len() as u32;
        for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let mut s = [0.0; 3];
            s[axis] = sign;
            s[u] = a;
            s[v] = b;
            let p = corner(s[0], s[1], s[2]);
            body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
            body.normals
                .push([normal.x as f32, normal.y as f32, normal.z as f32]);
            body.uvs
                .push([(a * half[u] / 4.0) as f32, (b * half[v] / 4.0) as f32]);
        }
        // Anticlockwise from outside: u × v points along +axis.
        let quad = if sign > 0.0 {
            [0, 1, 2, 0, 2, 3]
        } else {
            [0, 2, 1, 0, 3, 2]
        };
        body.indices.extend(quad.map(|i| base + i));
    }
    let mut hull = Vec::with_capacity(8);
    for sx in [-1.0, 1.0] {
        for sy in [-1.0, 1.0] {
            for sz in [-1.0, 1.0] {
                let p = corner(sx, sy, sz);
                hull.push([p.x as f32, p.y as f32, p.z as f32]);
            }
        }
    }
    body.pieces.push(hull);
    body
}

fn add(into: &mut Body, part: Body) {
    let base = into.positions.len() as u32;
    into.positions.extend(part.positions);
    into.normals.extend(part.normals);
    into.uvs.extend(part.uvs);
    into.indices
        .extend(part.indices.into_iter().map(|i| i + base));
    into.pieces.extend(part.pieces);
}

fn put(pieces: &mut Vec<Piece>, piece: Piece) {
    if piece.body.indices.is_empty() {
        return;
    }
    if let Some(have) = pieces.iter_mut().find(|p| p.name == piece.name) {
        add(&mut have.body, piece.body);
    } else {
        pieces.push(piece);
    }
}

fn piece(
    name: &'static str,
    body: Body,
    material: Material,
    color: Color3,
    collides: bool,
) -> Piece {
    Piece {
        name,
        body,
        material,
        color,
        variant: String::new(),
        collides,
        shadow: true,
        retroreflection: 0.0,
    }
}

/// `piece` in reflective sheeting or a lens (a delineator's band, a
/// barrier's reflector, a terminal's marker), which shines back at
/// headlights.
fn reflective(piece: Piece) -> Piece {
    Piece {
        retroreflection: 1.0,
        ..piece
    }
}

/// A circle of `sides` corners `radius` across, round (0, 0).
fn round(radius: f64, sides: usize) -> Vec<DVec2> {
    (0..sides)
        .map(|k| {
            let a = std::f64::consts::TAU * k as f64 / sides as f64;
            DVec2::new(a.cos(), a.sin()) * radius
        })
        .collect()
}

/// The road's line as an open line (a ring with its first point again at
/// its end), and its length seen from above.
fn opened(line: &[DVec3], ring: bool) -> (Vec<DVec3>, f64) {
    let mut open = line.to_vec();
    if ring && let Some(&first) = line.first() {
        open.push(first);
    }
    let length = open.windows(2).map(|p| flat(p[0], p[1])).sum();
    (open, length)
}

/// The pieces standing along `path`'s road (as [`pieces`] lays them) that
/// come with their own far copies: the gantry signs' LEDs and the black
/// faces behind them, which simplifying would melt away.
pub(crate) fn own_copies(
    path: &PathSettings,
    props: &PropSettings,
    line: &[DVec3],
    ring: bool,
    cuts: &Cuts,
) -> Vec<Copied> {
    let mut copied = Vec::new();
    if line.len() >= 2 {
        gantry_signs::pieces(path, props, line, ring, cuts, &mut Vec::new(), &mut copied);
    }
    copied
}

/// The pieces that stand along `path`'s road, laid along `line` (world
/// points, as the road's own pieces are) less what `cuts` leaves out:
/// Guardrails and GuardrailPosts, or ConcreteBarriers; a MedianBarrier;
/// StreetLightPoles, StreetLightHeads and StreetLightLamps;
/// DelineatorPosts, DelineatorBands and DelineatorBases; and
/// RetainingWalls, reading the ground through `ground` (world X, Z to its
/// height, or `None` off the terrain). An error says why one can't be made.
pub(crate) fn pieces(
    path: &PathSettings,
    props: &PropSettings,
    line: &[DVec3],
    ring: bool,
    cuts: &Cuts,
    ground: impl Fn(DVec2) -> Option<f64>,
) -> Result<Vec<Piece>, String> {
    let mut out = Vec::new();
    if line.len() < 2 {
        return Ok(out);
    }
    let closed = ring && cuts.is_empty();
    let (open, length) = opened(line, ring);
    for side in 0..2 {
        if props.barrier_on(side) {
            barriers(
                path,
                props.barrier,
                props.barrier_ends,
                props.cushions,
                &open,
                length,
                closed,
                side,
                cuts,
                &ground,
                &mut out,
            )?;
        }
        if props.walls {
            walls(path, props, &open, length, side, cuts, &ground, &mut out);
        }
    }
    if props.median {
        median(
            &open,
            length,
            cuts,
            props.cushions,
            props.glare_screen,
            &mut out,
        )?;
    }
    let lights = streetlights(path, props, line, ring, cuts);
    // Separate streetlights stand on their own (`road_lights`).
    if !props.separate_lights {
        for light in &lights {
            light_pieces(
                props.lights,
                props.light_base,
                props.light_color,
                light,
                &mut out,
            )?;
        }
    }
    gantries::pieces(path, props, line, ring, cuts, &mut out);
    // The signs' lights and faces come with their own far copies
    // ([`own_copies`]).
    gantry_signs::pieces(path, props, line, ring, cuts, &mut out, &mut Vec::new());
    let mut gaps = props.light_gaps.clone();
    gaps.extend(gantry_gaps(props, length, cuts));
    delineators::delineators(
        path,
        props.delineators,
        props.delineator_sides,
        props.delineator_spacing,
        |side| props.barrier_on(side),
        &open,
        length,
        cuts,
        &gaps,
        &lights,
        &mut out,
    );
    mileposts::mileposts(
        path, props, &open, length, cuts, &gaps, &lights, &ground, &mut out,
    );
    let kind = match props.poles {
        Poles::Concrete => street_kit::poles::PoleKind::Concrete,
        _ => street_kit::poles::PoleKind::Wood,
    };
    // Separate poles stand as StreetFixtures of their own (`road_poles`).
    let drawn = if props.separate_poles {
        Vec::new()
    } else {
        utility_runs(path, props, line, ring, cuts, None)
    };
    for (number, run) in drawn.into_iter().enumerate() {
        let seed = pole_seed(&run.feet) ^ number as u64;
        for part in street_kit::wires::lay(kind, &run.feet, &run.inward, seed, &ground) {
            put(&mut out, part.into_piece());
        }
    }
    Ok(out)
}

/// The stretches along the line streetlights and edge posts keep clear
/// of, round each gantry.
fn gantry_gaps(props: &PropSettings, length: f64, cuts: &Cuts) -> Vec<(f64, f64)> {
    gantries::spots(props, length, cuts)
        .into_iter()
        .map(|at| (at - gantries::CLEAR, at + gantries::CLEAR))
        .collect()
}

/// A row of poles' seed: its first foot, so the same road always hangs
/// its transformers on the same poles.
pub(crate) fn pole_seed(feet: &[DVec3]) -> u64 {
    let mut bytes = Vec::with_capacity(16);
    if let Some(first) = feet.first() {
        for v in [first.x, first.z] {
            bytes.extend(v.to_bits().to_le_bytes());
        }
    }
    bytes.extend((feet.len() as u64).to_le_bytes());
    crate::terrain_scatter::fnv(&bytes)
}

/// The stretches of the line (start, end along it) a prop on `side` runs.
fn runs_on(length: f64, cuts: &Cuts, side: usize) -> Vec<(f64, f64)> {
    let gone = side_cuts(cuts, side);
    kept(length, &[&gone])
}

#[allow(clippy::too_many_arguments)]
fn barriers(
    path: &PathSettings,
    barrier: Barrier,
    ends: Ends,
    cushions: Cushions,
    open: &[DVec3],
    length: f64,
    closed: bool,
    side: usize,
    cuts: &Cuts,
    ground: &dyn Fn(DVec2) -> Option<f64>,
    out: &mut Vec<Piece>,
) -> Result<(), String> {
    let face = barrier_anchor(path);
    let foot = base(path, face);
    let flip = side == 1;
    let runs: Vec<(f64, f64)> = if closed {
        vec![(0.0, length)]
    } else {
        runs_on(length, cuts, side)
    };
    match barrier {
        Barrier::None => {}
        Barrier::Guardrail | Barrier::ThrieBeam => {
            let rail = if barrier == Barrier::ThrieBeam {
                Rail::ThrieBeam
            } else {
                Rail::WBeam
            };
            for &run in &runs {
                if run.1 - run.0 < 6.0 {
                    continue;
                }
                guardrails::run(rail, ends, open, run, closed, face, foot, flip, ground, out)?;
            }
        }
        Barrier::Cable => {
            let foot = |x: f64| base(path, x);
            let sign = if flip { -1.0 } else { 1.0 };
            for &(from, to) in &runs {
                cables::lay(
                    &cables::Run {
                        open,
                        from,
                        to,
                        closed,
                        face,
                        foot: &foot,
                        sign,
                    },
                    out,
                )?;
            }
        }
        Barrier::WaterFilled => {
            let foot = |x: f64| base(path, x);
            let sign = if flip { -1.0 } else { 1.0 };
            for &(from, to) in &runs {
                water::lay(
                    &water::Run {
                        open,
                        from,
                        to,
                        closed,
                        face,
                        foot: &foot,
                        sign,
                    },
                    out,
                )?;
            }
        }
        Barrier::ConcreteBarrier | Barrier::FShape | Barrier::ConstantSlope => {
            let shape = concrete_shape(barrier).expect("a concrete barrier");
            let foot = |x: f64| base(path, x);
            let sign = if flip { -1.0 } else { 1.0 };
            let cushioned = cushions != Cushions::None && !closed;
            for &(from, to) in &runs {
                // Traffic on the right comes on along the line, on the
                // left back along it: a cushion shields the end it meets
                // first, which doesn't flare.
                let (end, toward) = if side == 0 { (from, -1.0) } else { (to, 1.0) };
                jersey::lay(
                    &jersey::Run {
                        shape,
                        open,
                        from,
                        to,
                        closed,
                        face,
                        foot: &foot,
                        sign,
                        flare_from: !(cushioned && side == 0),
                        flare_to: !(cushioned && side == 1),
                        lens: jersey::LENS_WHITE,
                        both_ways: false,
                        name: "ConcreteBarriers",
                    },
                    out,
                );
                if cushioned {
                    cushions::lay(
                        cushions,
                        &cushions::Spot {
                            open,
                            length,
                            end,
                            toward,
                            middle: face + shape.depth() / 2.0,
                            toe: face,
                            sign,
                            foot: &foot,
                            median: false,
                        },
                        out,
                    )?;
                }
            }
        }
    }
    Ok(())
}

/// A concrete barrier down the road's middle, in segments, stopping where
/// its paint does at a junction.
fn median(
    open: &[DVec3],
    length: f64,
    cuts: &Cuts,
    cushions: Cushions,
    glare_screen: bool,
    out: &mut Vec<Piece>,
) -> Result<(), String> {
    let gone: Vec<(f64, f64)> = cuts
        .paint
        .iter()
        .map(|&(a, b)| (a.min(b) - JUNCTION_MARGIN, a.max(b) + JUNCTION_MARGIN))
        .collect();
    let foot = |_: f64| f64::from(SURFACE_RISE);
    for (from, to) in kept(length, &[&gone]) {
        jersey::lay(
            &jersey::Run {
                shape: &jersey::JERSEY,
                open,
                from,
                to,
                closed: false,
                face: -jersey::JERSEY.depth() / 2.0,
                foot: &foot,
                sign: 1.0,
                flare_from: false,
                flare_to: false,
                lens: jersey::LENS_YELLOW,
                both_ways: true,
                name: "MedianBarrier",
            },
            out,
        );
        if glare_screen {
            glare_screens::lay(
                &glare_screens::Run {
                    open,
                    from,
                    to,
                    top: jersey::JERSEY.top(),
                    foot: f64::from(SURFACE_RISE),
                    segment: jersey::JERSEY.segment,
                    joint: jersey::JERSEY.joint,
                },
                out,
            );
        }
        // Traffic meets a median's ends from both ways.
        if cushions != Cushions::None {
            for (end, toward) in [(from, -1.0), (to, 1.0)] {
                cushions::lay(
                    cushions,
                    &cushions::Spot {
                        open,
                        length,
                        end,
                        toward,
                        middle: 0.0,
                        toe: -jersey::JERSEY.depth() / 2.0,
                        sign: 1.0,
                        foot: &foot,
                        median: true,
                    },
                    out,
                )?;
            }
        }
    }
    Ok(())
}

/// Retaining walls on `side`: where the ground just past what Apply
/// changes (so they stay put once it's applied) stands more than
/// [`WALL_FROM`] above the road's edge, a wall up to it.
#[allow(clippy::too_many_arguments)]
fn walls(
    path: &PathSettings,
    props: &PropSettings,
    open: &[DVec3],
    length: f64,
    side: usize,
    cuts: &Cuts,
    ground: &impl Fn(DVec2) -> Option<f64>,
    out: &mut Vec<Piece>,
) {
    let face = wall_anchor(path, props, side);
    let foot = base(path, face);
    let read = f64::from(path.span() + path.falloff) + 1.0;
    let read = read.max(face + WALL_THICK + 1.0);
    let sign = if side == 1 { -1.0 } else { 1.0 };
    let mut gone = side_cuts(cuts, side);
    gone.extend_from_slice(&props.wall_gaps);
    for (a, b) in kept(length, &[&gone]) {
        // Every unit along: how tall a wall the ground there needs.
        let steps = ((b - a) / 1.0).ceil().max(1.0) as usize;
        let mut samples: Vec<WallSample> = (0..=steps)
            .map(|k| {
                let along = a + (b - a) * k as f64 / steps as f64;
                let (p, way) = point_at(open, along);
                let right = right_of(way) * sign;
                let at = p + right * read;
                let need = ground(DVec2::new(at.x, at.z))
                    .map(|h| h - (p.y + foot))
                    .filter(|&h| h > WALL_FROM)
                    .map_or(0.0, |h| (h + WALL_ABOVE).min(WALL_MOST));
                (along, p, right, need)
            })
            .collect();
        // Smoothed along the road, so its top doesn't jump with every bump.
        let heights: Vec<f64> = samples.iter().map(|s| s.3).collect();
        for (k, sample) in samples.iter_mut().enumerate() {
            let lo = k.saturating_sub(3);
            let hi = (k + 3).min(heights.len() - 1);
            let window = &heights[lo..=hi];
            sample.3 = if heights[k] > 0.0 {
                window.iter().sum::<f64>() / window.len() as f64
            } else {
                0.0
            };
        }
        // Each stretch that needs a wall, its ends coming down to nothing.
        let mut k = 0;
        while k < samples.len() {
            if samples[k].3 <= 0.0 {
                k += 1;
                continue;
            }
            let start = k;
            while k < samples.len() && samples[k].3 > 0.0 {
                k += 1;
            }
            let mut stretch: Vec<WallSample> = samples[start..k].to_vec();
            if stretch.len() < 2 {
                continue;
            }
            let (first, last) = (stretch[0].0, stretch[stretch.len() - 1].0);
            for s in &mut stretch {
                let from_end = (s.0 - first).min(last - s.0);
                s.3 *= (from_end / WALL_END).clamp(0.0, 1.0).max(0.05);
            }
            let body = wall_panels(&stretch, face, foot, side == 1);
            put(
                out,
                piece(
                    "RetainingWalls",
                    body,
                    Material::Concrete,
                    WALL_CONCRETE,
                    true,
                ),
            );
        }
    }
}

/// One sample of a wall: its place along the road, the road's point, the
/// way out from the road, and the wall's height above its foot.
type WallSample = (f64, DVec3, DVec3, f64);

/// `stretch` (samples in order along the road) at `along`, between its
/// samples.
fn wall_sample_at(stretch: &[WallSample], along: f64) -> WallSample {
    let k = stretch
        .windows(2)
        .position(|w| along <= w[1].0)
        .unwrap_or(stretch.len().saturating_sub(2));
    let (a, b) = (stretch[k], stretch[(k + 1).min(stretch.len() - 1)]);
    let t = if b.0 > a.0 {
        ((along - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (
        along,
        a.1.lerp(b.1, t),
        a.2.lerp(b.2, t).normalize_or_zero(),
        a.3 + (b.3 - a.3) * t,
    )
}

/// A retaining wall along `stretch`, cast in panels [`WALL_PANEL`] long
/// with a narrow expansion joint, set back a little, between each two.
fn wall_panels(stretch: &[WallSample], face: f64, foot: f64, left: bool) -> Body {
    let mut body = Body::default();
    let (first, last) = (stretch[0].0, stretch[stretch.len() - 1].0);
    let between = |from: f64, to: f64| -> Vec<WallSample> {
        let mut samples = vec![wall_sample_at(stretch, from)];
        samples.extend(
            stretch
                .iter()
                .copied()
                .filter(|s| s.0 > from + 0.05 && s.0 < to - 0.05),
        );
        samples.push(wall_sample_at(stretch, to));
        samples
    };
    let mut start = first;
    while last - start > 0.1 {
        let end = (start + WALL_PANEL).min(last);
        let ends_here = last - end < WALL_PANEL * 0.3;
        let end = if ends_here { last } else { end };
        let from = if start > first {
            start + WALL_JOINT / 2.0
        } else {
            start
        };
        let to = if end < last {
            end - WALL_JOINT / 2.0
        } else {
            end
        };
        if to - from > 0.1 {
            add(&mut body, wall_body(&between(from, to), face, foot, left));
        }
        if end < last {
            let joint = between(end - WALL_JOINT / 2.0, end + WALL_JOINT / 2.0);
            add(
                &mut body,
                wall_body(&joint, face + WALL_JOINT_DEPTH, foot, left),
            );
        }
        start = end;
    }
    body
}

/// A wall along `stretch`: its face `face` units out, sloping back a
/// little, a chamfer along the top of its face, a flat top, its back and
/// two ends, buried [`BURY`] below its foot. `left` turns its triangles
/// round, as it's mirrored.
fn wall_body(stretch: &[WallSample], face: f64, foot: f64, left: bool) -> Body {
    let mut body = Body::default();
    // Across the wall, out from the road: face foot, face top, the
    // chamfer's top, back top, back foot.
    let corners = |&(_, p, out, h): &WallSample| -> [DVec3; 5] {
        let at = |x: f64, y: f64| p + out * x + DVec3::Y * (foot + y);
        let lean = (h * 0.04).min(0.5);
        let chamfer = (h * 0.3).min(WALL_CHAMFER);
        [
            at(face, -BURY),
            at(face + lean, h - chamfer),
            at(face + lean + chamfer, h),
            at(face + WALL_THICK, h),
            at(face + WALL_THICK, -BURY),
        ]
    };
    let rings: Vec<[DVec3; 5]> = stretch.iter().map(corners).collect();
    // A flat convex polygon, anticlockwise seen from outside on the right
    // side, as a fan of triangles.
    let polygon = |body: &mut Body, points: &[DVec3], uvs: &[[f32; 2]]| {
        let mut points = points.to_vec();
        let mut uvs = uvs.to_vec();
        if left {
            points[1..].reverse();
            uvs[1..].reverse();
        }
        let normal = (points[1] - points[0])
            .cross(points[2] - points[0])
            .normalize_or_zero();
        let base = body.positions.len() as u32;
        for (p, uv) in points.iter().zip(&uvs) {
            body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
            body.normals
                .push([normal.x as f32, normal.y as f32, normal.z as f32]);
            body.uvs.push(*uv);
        }
        for k in 1..points.len() as u32 - 1 {
            body.indices.extend([base, base + k, base + k + 1]);
        }
    };
    let tile = 8.0_f32;
    for k in 1..rings.len() {
        let (r0, r1) = (rings[k - 1], rings[k]);
        let (u0, u1) = (stretch[k - 1].0 as f32 / tile, stretch[k].0 as f32 / tile);
        let v = |p: DVec3| p.y as f32 / tile;
        // Each face between two corners of the cross-section, the way
        // round that faces out of the wall.
        for i in 0..4 {
            let j = i + 1;
            polygon(
                &mut body,
                &[r0[i], r0[j], r1[j], r1[i]],
                &[
                    [u0, v(r0[i])],
                    [u0, v(r0[j])],
                    [u1, v(r1[j])],
                    [u1, v(r1[i])],
                ],
            );
        }
        // One convex piece per stretch, to collide as.
        body.pieces.push(
            r0.iter()
                .chain(r1.iter())
                .map(|p| [p.x as f32, p.y as f32, p.z as f32])
                .collect(),
        );
    }
    // Its two ends.
    let flat_uv = |r: &[DVec3; 5]| -> Vec<[f32; 2]> {
        r.iter()
            .map(|p| [(p.x + p.z) as f32 / tile, p.y as f32 / tile])
            .collect()
    };
    let first = rings[0];
    let mut reversed = first;
    reversed.reverse();
    polygon(&mut body, &reversed, &flat_uv(&reversed));
    let end = rings[rings.len() - 1];
    polygon(&mut body, &end, &flat_uv(&end));
    body
}

/// One streetlight: where its pole stands (on the ground, or sidewalk),
/// the way across the road from it (towards the road) and its lamp's
/// place and the way the lamp shines; and its spot's name (`SR3`: the
/// right side's fourth spot from the line's start, counting the ones a
/// junction or gantry leaves out), the same each time the road is made
/// while its spacing stays the same.
#[derive(Clone, Debug)]
pub(crate) struct StreetLight {
    pub foot: DVec3,
    pub inward: DVec3,
    pub lamp: DVec3,
    pub spot: String,
}

/// The streetlights along the road, every `light_spacing` along each side
/// they stand on, the first half a spacing in, none where a junction cuts
/// that side's curbs.
pub(crate) fn streetlights(
    path: &PathSettings,
    props: &PropSettings,
    line: &[DVec3],
    ring: bool,
    cuts: &Cuts,
) -> Vec<StreetLight> {
    let mut lights = Vec::new();
    if props.lights == Lights::None || line.len() < 2 {
        return lights;
    }
    let (open, length) = opened(line, ring);
    let spacing = props.light_spacing;
    for side in 0..2 {
        if !on_side(props.light_sides, side) {
            continue;
        }
        let mut gone = side_cuts(cuts, side);
        gone.extend_from_slice(&props.light_gaps);
        gone.extend(gantry_gaps(props, length, cuts));
        let out_x = pole_anchor(path, props, side);
        let foot_y = base(path, out_x);
        let sign = if side == 1 { -1.0 } else { 1.0 };
        // Staggered: the left side's lights sit halfway between the right's.
        let first = if props.light_sides == Sides::Staggered && side == 1 {
            spacing
        } else {
            spacing / 2.0
        };
        let mut at = first.min(length / 2.0);
        let mut number = 0;
        while at <= length - 2.0 && lights.len() < MOST_LIGHTS {
            if gone.iter().all(|&(a, b)| at < a || at > b) {
                let (p, way) = point_at(&open, at);
                let out = right_of(way) * sign;
                let foot = p + out * out_x + DVec3::Y * foot_y;
                let lamp = match props.lights {
                    Lights::Arm => lights::cobra_lamp(foot, -out),
                    Lights::HighMast => lights::mast_lamp(foot),
                    _ => foot + DVec3::Y * (LANTERN_POST + 0.9),
                };
                lights.push(StreetLight {
                    foot,
                    inward: -out,
                    lamp,
                    spot: format!("S{}{number}", if side == 1 { 'L' } else { 'R' }),
                });
            }
            at += spacing;
            number += 1;
        }
    }
    lights
}

fn light_pieces(
    kind: Lights,
    base: LightBase,
    color: Color3,
    light: &StreetLight,
    out: &mut Vec<Piece>,
) -> Result<(), String> {
    let StreetLight { foot, inward, .. } = light.clone();
    let along = inward.cross(DVec3::Y).normalize_or_zero();
    match kind {
        Lights::None => {}
        Lights::Arm => lights::cobra_head(light, color, base, out)?,
        Lights::HighMast => lights::high_mast(light, color, out)?,
        Lights::Lantern => {
            let post = profile::sweep(
                &round(0.2, 8),
                &[foot - DVec3::Y * BURY, foot + DVec3::Y * LANTERN_POST],
                &Sweep {
                    up: along,
                    ..Sweep::default()
                },
            )?;
            let mut posts = post;
            let axes = [inward, DVec3::Y, along];
            add(
                &mut posts,
                cuboid(foot + DVec3::Y * 0.6, axes, [0.45, 0.9, 0.45]),
            );
            let top = foot + DVec3::Y * LANTERN_POST;
            add(
                &mut posts,
                cuboid(top + DVec3::Y * 0.1, axes, [0.32, 0.1, 0.32]),
            );
            put(
                out,
                piece(
                    "StreetLightPoles",
                    posts,
                    Material::Metal,
                    LANTERN_BLACK,
                    true,
                ),
            );
            // The lantern: a cap over glowing glass.
            let cap = cuboid(top + DVec3::Y * 1.65, axes, [0.55, 0.12, 0.55]);
            let mut heads = cap;
            add(
                &mut heads,
                cuboid(top + DVec3::Y * 1.85, axes, [0.25, 0.1, 0.25]),
            );
            put(
                out,
                piece(
                    "StreetLightHeads",
                    heads,
                    Material::Metal,
                    LANTERN_BLACK,
                    false,
                ),
            );
            let glass = cuboid(top + DVec3::Y * 0.9, axes, [0.38, 0.6, 0.38]);
            put(out, lamp_piece(glass, color));
        }
    }
    Ok(())
}

/// The glowing part of a streetlight's lamp, in its light's colour.
fn lamp_piece(body: Body, color: Color3) -> Piece {
    Piece {
        shadow: false,
        ..piece("StreetLightLamps", body, Material::Neon, color, false)
    }
}

/// The light a streetlight of `kind` standing as `light` says shines,
/// in `color`: an arm's SpotLight shining down and a little across the
/// road, a high mast's straight down, or a lantern's PointLight. `None`
/// for no streetlights.
pub(crate) fn shine(kind: Lights, light: &StreetLight, color: Color3) -> Option<KitLight> {
    let lamp = light.lamp;
    let spot = |at, toward, angle, range, brightness, lumens| KitLight {
        at,
        toward,
        angle,
        range,
        lumens,
        brightness,
        color,
        point: false,
    };
    match kind {
        Lights::None => None,
        Lights::Arm => Some(spot(
            lamp - DVec3::Y * 0.4,
            (light.inward * 0.2 - DVec3::Y).normalize(),
            130.0,
            80.0,
            2.0,
            12_000.0,
        )),
        Lights::HighMast => Some(spot(lamp, -DVec3::Y, 150.0, 260.0, 3.0, 150_000.0)),
        Lights::Lantern => Some(KitLight {
            point: true,
            ..spot(lamp, -DVec3::Y, 180.0, 36.0, 1.5, 3_000.0)
        }),
    }
}

/// `light` as the properties of the SpotLight (or a lantern's PointLight)
/// that shines it, `place` carrying it into the world.
pub(crate) fn light_properties(
    light: &KitLight,
    place: impl Fn(DVec3) -> DVec3,
    direction: impl Fn(DVec3) -> DVec3,
) -> (ClassName, Vec<(&'static str, Value)>) {
    let vector = |v: DVec3| Value::Vector3(Vector3::new(v.x as f32, v.y as f32, v.z as f32));
    let mut properties = vec![("Position", vector(place(light.at)))];
    if !light.point {
        let toward = direction(light.toward).normalize_or(DVec3::NEG_Y);
        properties.push(("Direction", vector(toward)));
        properties.push(("Angle", Value::Number(light.angle)));
    }
    properties.extend([
        ("Range", Value::Number(light.range)),
        ("Brightness", Value::Number(light.brightness)),
        ("Lumens", Value::Number(light.lumens)),
        ("Color", Value::Color3(light.color)),
    ]);
    let class = if light.point {
        ClassName::PointLight
    } else {
        ClassName::SpotLight
    };
    (class, properties)
}

/// The lights the road's streetlights shine, as free SpotLights (an arm's,
/// shining down and a little across the road) or PointLights (a lantern's),
/// named StreetLight, in `path`. Returns them. None for separate
/// streetlights, which shine their own (`road_lights`).
pub(crate) fn add_lights(
    world: &mut World,
    path: InstanceId,
    settings: &PathSettings,
    props: &PropSettings,
    line: &[DVec3],
    ring: bool,
    cuts: &Cuts,
) -> Vec<InstanceId> {
    if props.separate_lights {
        return Vec::new();
    }
    streetlights(settings, props, line, ring, cuts)
        .into_iter()
        .filter_map(|light| {
            let shone = shine(props.lights, &light, props.light_color)?;
            let (class, properties) = light_properties(&shone, |p| p, |d| d);
            crate::add_instance(world, path, class, "StreetLight", properties)
        })
        .collect()
}

/// The Street kit's streetlights ([`streetlight_fixture`]).
pub(crate) fn cobra_head_streetlight() -> Fixture {
    streetlight_fixture(Lights::Arm, LightBase::Cover)
}

pub(crate) fn cobra_head_streetlight_on_plate() -> Fixture {
    streetlight_fixture(Lights::Arm, LightBase::Plate)
}

pub(crate) fn high_mast_streetlight() -> Fixture {
    streetlight_fixture(Lights::HighMast, LightBase::Cover)
}

pub(crate) fn lantern_streetlight() -> Fixture {
    streetlight_fixture(Lights::Lantern, LightBase::Cover)
}

/// The Street kit piece a road's streetlights of `kind` on `base` stand
/// as, or `None` for none.
pub(crate) fn streetlight_piece(kind: Lights, base: LightBase) -> Option<&'static str> {
    match (kind, base) {
        (Lights::None, _) => None,
        (Lights::Arm, LightBase::Cover) => Some("StreetLightCobraHead"),
        (Lights::Arm, LightBase::Plate) => Some("StreetLightCobraHeadPlate"),
        (Lights::HighMast, _) => Some("StreetLightHighMast"),
        (Lights::Lantern, _) => Some("StreetLightLantern"),
    }
}

/// A streetlight of `kind` standing on its own, as the Street kit's
/// pieces are made: its foot at the origin, facing the road along -X (its
/// arm reaching that way), lit in the default light colour.
pub(crate) fn streetlight_fixture(kind: Lights, base: LightBase) -> Fixture {
    let foot = DVec3::ZERO;
    let inward = DVec3::NEG_X;
    let lamp = match kind {
        Lights::Arm => lights::cobra_lamp(foot, inward),
        Lights::HighMast => lights::mast_lamp(foot),
        _ => foot + DVec3::Y * (LANTERN_POST + 0.9),
    };
    let light = StreetLight {
        foot,
        inward,
        lamp,
        spot: String::new(),
    };
    let mut pieces = Vec::new();
    // Made at the origin it can't fail; an empty piece list draws nothing.
    let _ = light_pieces(kind, base, DEFAULT_LIGHT_COLOR, &light, &mut pieces);
    let mut parts = Vec::new();
    for piece in pieces {
        street_kit::put(
            &mut parts,
            Part {
                variant: piece.variant,
                collides: piece.collides,
                ..Part::new(piece.name, piece.body, piece.material, piece.color)
            },
        );
    }
    Fixture {
        parts,
        points: Vec::new(),
        lights: shine(kind, &light, DEFAULT_LIGHT_COLOR)
            .into_iter()
            .collect(),
    }
}

/// Reads the highest corner of the terrains' cell round each point (see
/// [`crate::paths::cell_top_at`]).
pub(crate) fn cell_top_reader(world: &World) -> impl Fn(DVec2) -> Option<f64> + use<> {
    let terrains = crate::paths::ground(world);
    move |at: DVec2| {
        crate::paths::cell_top_at(&terrains, Vec2::new(at.x as f32, at.y as f32)).map(f64::from)
    }
}

/// The corners (world X, Z, in order round it) of the holed terrain cell
/// in `world` round world (X, Z), if it's holed.
pub(crate) fn hole_cell_reader(world: &World) -> impl Fn(DVec2) -> Option<[DVec2; 4]> + use<> {
    let terrains = crate::paths::ground(world);
    move |at: DVec2| {
        crate::paths::holed_cell_at(&terrains, Vec2::new(at.x as f32, at.y as f32))
            .map(|cell| cell.map(|c| c.as_dvec2()))
    }
}

/// The height of the ground at world (X, Z) on any terrain in `world`.
pub(crate) fn ground_reader(world: &World) -> impl Fn(DVec2) -> Option<f64> + use<> {
    let terrains = crate::paths::ground(world);
    move |at: DVec2| {
        crate::paths::ground_at(&terrains, Vec2::new(at.x as f32, at.y as f32)).map(f64::from)
    }
}
