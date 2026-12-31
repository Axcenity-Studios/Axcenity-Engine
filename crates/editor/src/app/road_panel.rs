//! The Roads panel (`docs/architecture/splines.md`, Drawing roads): a tab
//! beside Properties that the Draw Road tool opens. It shows each kind of
//! road as a picture of it seen from above with its name under it (a
//! click draws that kind), and the options the next road is drawn with:
//! its width, lanes, curbs, sidewalks, zebra crossings and whether it
//! follows the ground, and what stands along its edges (barriers,
//! streetlights and retaining walls, each a picture to click). Every size
//! is in the unit chosen in Settings.
//!
//! Above them it picks how the tool draws (a line of clicks, curves,
//! freehand or a grid of streets) and what the next point snaps to
//! (`viewport/road_draw.rs`); those stay as they are from one kind to the
//! next.

use axcenity_core::spline::Elevation;
use axcenity_editor_kit::lengths;
use axcenity_editor_kit::number_math;
use axcenity_procedural::PathPreset;
use axcenity_procedural::bikeways::{self, BikeLane, Separator};
use axcenity_procedural::lane_lines;
use axcenity_procedural::paths::{Edging, Line, Railing, Surface};
use axcenity_procedural::rail::{self, Canopy, Platforms, StationStyle, Ties};
use axcenity_procedural::road_props::{
    Barrier, Cushions, Ends, Gantries, LightBase, Lights, Mileposts, Poles, Sides,
};
use axcenity_procedural::streetscape::{GrateShape, VergeSurface};
use axcenity_procedural::strip_furniture::StreetTree;
use axcenity_procedural::structures::{
    BridgeKind, EmbankmentSides, LEAST_RIPRAP_DENSITY, TunnelKind,
};
use eframe::egui::{self, Color32, Rect, vec2};

use axcenity_locale::{tr, tr_args};

use super::*;
use crate::viewport::road::{RoadDrawing, RoadLimits};
use crate::viewport::road_draw::{self, DrawMode, NearbyRoad, RoadSnaps};
use crate::widgets::Tip;
use axcenity_procedural::road_props::Delineators;
use axcenity_procedural::road_props::RoadsideFence;
use axcenity_render::glam::{Vec2, Vec3};

/// Points across a kind's card and its picture's size: three cards
/// fit across the panel at its usual width, two at its narrowest.
pub(super) const KIND_CARD_WIDTH: f32 = 96.0;
/// The pass the Roads options last drew their kind tiles in (egui temp
/// data), so Properties shows the kinds once.
pub(crate) const KIND_TILES_SHOWN: &str = "road kind tiles shown";
pub(super) const KIND_PICTURE: egui::Vec2 = vec2(84.0, 58.0);

/// The options the next road is drawn with: its kind's own, until they're
/// changed in the panel.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RoadOptions {
    /// The kind these are options of.
    pub kind: PathPreset,
    /// What it's laid in: asphalt, concrete, stone setts or boards when
    /// it's paved; nothing for a path painted into the ground, whose
    /// ground `layer` (Gravel, Dirt) is then the path.
    pub surface: Surface,
    pub layer: String,
    /// The paint down its middle, its colour (yellow or white), and
    /// whether its edges are painted too.
    pub center_line: Line,
    pub line_color: Color3,
    pub edge_lines: bool,
    /// Changes to whole lines one by one (`LineMarkings`, as the lane
    /// line tool writes them), from a road the options were copied from
    /// or a kind saved from one. Changes along a stretch of a road stay
    /// with that road: they're tied to its Spline points.
    pub line_markings: String,
    pub width: f64,
    pub lanes: u32,
    pub curbs: bool,
    pub sidewalk: f64,
    /// Its planting strip between curb and sidewalk, what it is, its
    /// street trees' spacing (0 none), their grates' shape in a paver
    /// strip and their kind, whether a paver strip holds benches, and its
    /// corners' curb ramps (`procedural::streetscape`, `strip_furniture`).
    pub verge: f64,
    pub verge_surface: VergeSurface,
    pub tree_grates: f64,
    pub grate_shape: GrateShape,
    pub street_tree: StreetTree,
    pub strip_benches: bool,
    pub curb_ramps: bool,
    /// A boardwalk's edges, units between their posts, and units between
    /// its boards.
    pub railing: Railing,
    pub railing_posts: f64,
    pub plank_gap: f64,
    /// Its bike lanes and whether they're green (`procedural::bikeways`).
    pub bike_lanes: BikeLane,
    pub bike_lane_green: bool,
    pub bike_lane_junctions: bool,
    /// What stands in a buffered lane's buffer.
    pub bike_separator: Separator,
    /// A parking lane along each curb (`procedural::parking_lanes`).
    pub parking_lanes: bool,
    pub crosswalks: bool,
    /// Stop lines where it stops at a junction.
    pub stop_lines: bool,
    /// What it puts up where it meets a bigger road
    /// (`procedural::junction_control`).
    pub junctions: JunctionControl,
    pub follow_ground: bool,
    /// Steps where a path people walk is steep (`procedural::hill_steps`).
    pub hill_steps: bool,
    /// What holds a painted path's edges (`procedural::path_edging`).
    pub edging: Edging,
    /// What stands along its edges (`procedural::road_props`).
    pub barrier: Barrier,
    pub barrier_sides: Sides,
    pub barrier_ends: Ends,
    /// What shields a concrete barrier's ends facing traffic.
    pub cushions: Cushions,
    pub median: bool,
    /// A glare screen along the median barrier's top.
    pub glare_screen: bool,
    pub lights: Lights,
    pub light_sides: Sides,
    /// Units between one streetlight and the next on a side.
    pub light_spacing: f64,
    /// What a cobra head's pole stands on.
    pub light_base: LightBase,
    /// The posts marking its edges, on which sides, and units apart on
    /// the straight.
    pub delineators: Delineators,
    pub delineator_sides: Sides,
    pub delineator_spacing: f64,
    /// The fence or wall out at its right of way, on which sides, and
    /// units out past its outermost piece.
    pub fence: RoadsideFence,
    pub fence_sides: Sides,
    pub fence_offset: f64,
    /// The sign gantries over it, units apart, and whether they have
    /// catwalks.
    pub gantries: Gantries,
    pub gantry_spacing: f64,
    pub gantry_catwalk: bool,
    /// What hangs on them: lane control signals, and a message board
    /// showing its message ("/" between lines).
    pub gantry_lane_signals: bool,
    pub gantry_message_board: bool,
    pub gantry_message: String,
    /// The other way's boards' message; empty shows `gantry_message`.
    pub gantry_message_back: String,
    /// The lanes whose signals show a red X, as (way, index): see
    /// `procedural::road_props::closed_lanes`.
    pub gantry_closed_lanes: Vec<(usize, usize)>,
    /// The mileposts along its right edge, and the mile it starts at.
    pub mileposts: Mileposts,
    pub milepost_start: f64,
    pub walls: bool,
    /// Utility poles strung with their lines (`procedural::street_kit`),
    /// on which edges and how far apart (units).
    pub poles: Poles,
    pub pole_sides: Sides,
    pub pole_spacing: f64,
    /// One side's poles on the other side of the road from the one they
    /// pick (`procedural::road_poles`): a new road's poles stand on their
    /// own, each one movable.
    pub poles_other_side: bool,
    /// A railway's tracks side by side, units between their middles,
    /// what its ties are and how rusty its rails are, 0 to 1
    /// (`procedural::rail`).
    pub tracks: u32,
    pub track_spacing: f64,
    pub ties: Ties,
    pub rail_rust: f64,
    /// The speed (km/h) a railway is laid for: its curves' cant and the
    /// tightest one the Draw Road tool draws (`procedural::rail::cant`).
    /// And whether a buffer stop ends each end of its track.
    pub line_speed: f64,
    pub buffer_stops: bool,
    /// A station on it: which side its platforms stand, how long they are
    /// (units), where along the line their middle is (0 to 1) and its
    /// name on their boards (`procedural::rail::platforms`).
    pub platforms: Platforms,
    pub platform_length: f64,
    pub platform_at: f64,
    pub station_name: String,
    pub platform_canopy: Canopy,
    /// Surface, or a metro's underground or elevated station.
    pub station_style: StationStyle,
    /// 0 to 1: how worn it looks (its wear decals).
    pub wear: f64,
    /// 0 to 1: how much of that wear is tyres' (wheel paths, skids).
    pub tire_wear: f64,
    /// A dirt or gravel road worn into two ruts, grass thin between them
    /// (`procedural::paths::wheel_tracks`).
    pub wheel_tracks: bool,
}

impl Default for RoadOptions {
    fn default() -> Self {
        Self::of(PathPreset::Road)
    }
}

impl RoadOptions {
    /// `kind`'s own options.
    pub fn of(kind: PathPreset) -> Self {
        let properties = kind.properties();
        Self::from_values(kind, |name| {
            properties
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, value)| value.clone())
        })
    }

    /// The options a road of `kind` with these settings is drawn with:
    /// `get` gives a TerrainPath setting by name (a road in the scene's,
    /// or one of the user's own kinds'), `None` where it has none.
    pub fn from_values(kind: PathPreset, get: impl Fn(&str) -> Option<Value>) -> Self {
        let number = |name: &str| get(name).and_then(|v| v.as_number()).unwrap_or(0.0);
        let on = |name: &str| get(name) == Some(Value::Bool(true));
        let item = |name: &str| match get(name) {
            Some(Value::EnumItem(item)) => item.item,
            _ => String::new(),
        };
        let sides = |name: &str| {
            SIDES
                .into_iter()
                .find(|s| sides_name(*s) == item(name))
                .unwrap_or_default()
        };
        let text = |name: &str| match get(name) {
            Some(Value::String(text)) => text,
            _ => String::new(),
        };
        Self {
            kind,
            surface: match item("Surface").as_str() {
                "Asphalt" => Surface::Asphalt,
                "Concrete" => Surface::Concrete,
                "Cobblestone" => Surface::Cobblestone,
                "Planks" => Surface::Planks,
                "Track" => Surface::Track,
                _ => Surface::None,
            },
            layer: text("Layer"),
            center_line: match item("CenterLine").as_str() {
                "Dashed" => Line::Dashed,
                "Solid" => Line::Solid,
                "DoubleSolid" => Line::DoubleSolid,
                _ => Line::None,
            },
            line_color: get("CenterLineColor")
                .and_then(|v| v.as_color3())
                .unwrap_or(YELLOW_LINE),
            edge_lines: on("EdgeLines"),
            line_markings: whole_lines(&text("LineMarkings")),
            width: number("Width"),
            lanes: number("LanesEachWay").max(1.0) as u32,
            curbs: on("Curbs"),
            sidewalk: number("SidewalkWidth"),
            verge: number("Verge"),
            verge_surface: VergeSurface::from_name(&item("VergeSurface")),
            tree_grates: number("TreeGrateSpacing"),
            grate_shape: GrateShape::from_name(&item("TreeGrateShape")),
            street_tree: StreetTree::from_name(&item("StreetTree")),
            strip_benches: get("StripBenches") != Some(Value::Bool(false)),
            curb_ramps: get("CurbRamps") != Some(Value::Bool(false)),
            // A new boardwalk gets a railing; a saved one keeps its own.
            railing: match get("BoardwalkRailing") {
                Some(Value::EnumItem(item)) => Railing::from_name(&item.item),
                _ if kind.surface() == Surface::Planks => Railing::Railing,
                _ => Railing::None,
            },
            railing_posts: get("RailingPostSpacing")
                .and_then(|v| v.as_number())
                .unwrap_or(5.0),
            plank_gap: get("PlankGap").and_then(|v| v.as_number()).unwrap_or(0.05),
            bike_lanes: BikeLane::from_name(&item("BikeLanes")),
            bike_lane_green: on("BikeLaneGreen"),
            bike_lane_junctions: get("BikeLaneJunctions") != Some(Value::Bool(false)),
            bike_separator: Separator::from_name(&item("BikeLaneSeparator")),
            parking_lanes: on("ParkingLanes"),
            crosswalks: on("Crosswalks"),
            stop_lines: get("StopLines") != Some(Value::Bool(false)),
            junctions: JunctionControl::from_name(&item("JunctionControl")),
            follow_ground: on("FollowGround"),
            hill_steps: on("HillSteps"),
            edging: Edging::from_name(&item("PathEdging")),
            barrier: BARRIERS
                .into_iter()
                .find(|b| barrier_name(*b) == item("Barrier"))
                .unwrap_or_default(),
            barrier_sides: sides("BarrierSides"),
            barrier_ends: match item("BarrierEnds").as_str() {
                "ExtruderHead" => Ends::ExtruderHead,
                "Rounded" => Ends::Rounded,
                _ => Ends::TurnedDown,
            },
            cushions: match item("BarrierCushions").as_str() {
                "SandBarrels" => Cushions::SandBarrels,
                "CrashCushion" => Cushions::CrashCushion,
                _ => Cushions::None,
            },
            median: on("MedianBarrier"),
            glare_screen: on("MedianGlareScreen"),
            lights: LIGHTS
                .into_iter()
                .find(|l| lights_name(*l) == item("StreetLights"))
                .unwrap_or_default(),
            light_sides: sides("StreetLightSides"),
            light_spacing: get("StreetLightSpacing")
                .and_then(|v| v.as_number())
                .unwrap_or(90.0),
            light_base: match item("StreetLightBase").as_str() {
                "Plate" => LightBase::Plate,
                _ => LightBase::Cover,
            },
            delineators: DELINEATORS
                .into_iter()
                .find(|d| delineators_name(*d) == item("Delineators"))
                .unwrap_or_default(),
            delineator_sides: sides("DelineatorSides"),
            delineator_spacing: get("DelineatorSpacing")
                .and_then(|v| v.as_number())
                .unwrap_or(140.0),
            fence: RoadsideFence::of(get("RoadsideFence").as_ref()),
            fence_sides: sides("RoadsideFenceSides"),
            fence_offset: get("RoadsideFenceOffset")
                .and_then(|v| v.as_number())
                .unwrap_or(12.0),
            gantries: match item("Gantries").as_str() {
                "SignBridge" => Gantries::SignBridge,
                "Cantilever" => Gantries::Cantilever,
                _ => Gantries::None,
            },
            gantry_spacing: get("GantrySpacing")
                .and_then(|v| v.as_number())
                .unwrap_or(400.0),
            gantry_catwalk: on("GantryCatwalk"),
            gantry_lane_signals: on("GantryLaneSignals"),
            gantry_message_board: on("GantryMessageBoard"),
            gantry_message: match get("GantryMessage") {
                Some(Value::String(text)) => text,
                _ => axcenity_procedural::road_props::DEFAULT_GANTRY_MESSAGE.to_owned(),
            },
            gantry_message_back: match get("GantryMessageBack") {
                Some(Value::String(text)) => text,
                _ => String::new(),
            },
            gantry_closed_lanes: match get("GantryClosedLanes") {
                Some(Value::String(text)) => axcenity_procedural::road_props::closed_lanes(&text),
                _ => Vec::new(),
            },
            mileposts: match item("Mileposts").as_str() {
                "Miles" => Mileposts::Miles,
                "Tenths" => Mileposts::Tenths,
                _ => Mileposts::None,
            },
            milepost_start: get("MilepostStart")
                .and_then(|v| v.as_number())
                .unwrap_or(0.0),
            walls: on("RetainingWalls"),
            poles: POLES
                .into_iter()
                .find(|p| poles_name(*p) == item("UtilityPoles"))
                .unwrap_or_default(),
            pole_sides: match item("UtilityPoleSides").as_str() {
                "" => Sides::Right,
                _ => sides("UtilityPoleSides"),
            },
            pole_spacing: get("UtilityPoleSpacing")
                .and_then(|v| v.as_number())
                .unwrap_or(axcenity_procedural::road_props::DEFAULT_POLE_SPACING),
            poles_other_side: on("UtilityPolesOtherSide"),
            tracks: get("Tracks")
                .and_then(|v| v.as_number())
                .unwrap_or(1.0)
                .clamp(1.0, 4.0) as u32,
            track_spacing: get("TrackSpacing")
                .and_then(|v| v.as_number())
                .unwrap_or(rail::TRACK_SPACING)
                .clamp(rail::TIGHTEST_SPACING, 100.0),
            ties: Ties::from_name(&item("Ties")),
            rail_rust: number("RailRust").clamp(0.0, 1.0),
            line_speed: get("LineSpeed")
                .and_then(|v| v.as_number())
                .unwrap_or(rail::LINE_SPEED)
                .clamp(0.0, 400.0),
            buffer_stops: get("BufferStops") != Some(Value::Bool(false)),
            platforms: Platforms::from_name(&item("Platforms")),
            platform_length: get("PlatformLength")
                .and_then(|v| v.as_number())
                .unwrap_or(rail::PLATFORM_LENGTH)
                .clamp(rail::SHORTEST_PLATFORM, 2000.0),
            platform_at: get("PlatformAt")
                .and_then(|v| v.as_number())
                .unwrap_or(0.5)
                .clamp(0.0, 1.0),
            station_name: text("StationName"),
            platform_canopy: Canopy::from_name(&item("PlatformCanopy")),
            station_style: StationStyle::from_name(&item("StationStyle")),
            wear: number("Wear").clamp(0.0, 1.0),
            tire_wear: get("TireWear")
                .and_then(|v| v.as_number())
                .unwrap_or(0.5)
                .clamp(0.0, 1.0),
            wheel_tracks: on("WheelTracks"),
        }
    }

    /// These options carried over to `kind` (the Roads panel's Keep my
    /// options, Paul 2026-12-25): each one changed from this kind's own
    /// stays as it was set, the rest are `kind`'s own. What makes a kind
    /// what it is (its surface and its ground layer) is always `kind`'s.
    pub fn carried_to(&self, kind: PathPreset) -> Self {
        const ITS_OWN: [&str; 2] = ["Surface", "Layer"];
        let was = Self::of(self.kind).properties();
        let changed: Vec<(&str, Value)> = self
            .properties()
            .into_iter()
            .filter(|(name, value)| {
                !ITS_OWN.contains(name)
                    && was.iter().find(|(n, _)| n == name).map(|(_, v)| v) != Some(value)
            })
            .collect();
        let theirs = Self::of(kind).properties();
        Self::from_values(kind, |name| {
            changed
                .iter()
                .chain(&theirs)
                .find(|(n, _)| *n == name)
                .map(|(_, value)| value.clone())
        })
    }

    /// The TerrainPath settings these set, over the kind's own.
    pub fn properties(&self) -> Vec<(&'static str, Value)> {
        // Two or more lanes each way are kept apart by a solid double
        // centre line, as an undivided road that wide is marked, not by
        // a dashed one that traffic may pass over.
        let center_line = match self.center_line {
            Line::Dashed if self.lanes >= 2 => Line::DoubleSolid,
            line => line,
        };
        vec![
            (
                "Surface",
                enum_value("TerrainPathSurface", surface_name(self.surface)),
            ),
            ("Layer", Value::String(self.layer.clone())),
            (
                "CenterLine",
                enum_value("TerrainPathLine", line_name(center_line)),
            ),
            ("CenterLineColor", Value::Color3(self.line_color)),
            ("EdgeLines", Value::Bool(self.edge_lines)),
            ("LineMarkings", Value::String(self.line_markings.clone())),
            ("Width", Value::Number(self.width)),
            ("LanesEachWay", Value::Number(f64::from(self.lanes))),
            ("Curbs", Value::Bool(self.curbs)),
            ("SidewalkWidth", Value::Number(self.sidewalk)),
            ("Verge", Value::Number(self.verge)),
            (
                "VergeSurface",
                enum_value("TerrainPathVerge", self.verge_surface.name()),
            ),
            ("TreeGrateSpacing", Value::Number(self.tree_grates)),
            (
                "TreeGrateShape",
                enum_value("TerrainPathTreeGrate", self.grate_shape.name()),
            ),
            (
                "StreetTree",
                enum_value("TerrainPathStreetTree", self.street_tree.name()),
            ),
            ("StripBenches", Value::Bool(self.strip_benches)),
            ("CurbRamps", Value::Bool(self.curb_ramps)),
            (
                "BoardwalkRailing",
                enum_value("TerrainPathBoardwalkRailing", self.railing.name()),
            ),
            ("RailingPostSpacing", Value::Number(self.railing_posts)),
            ("PlankGap", Value::Number(self.plank_gap)),
            (
                "BikeLanes",
                enum_value("TerrainPathBikeLane", self.bike_lanes.name()),
            ),
            ("BikeLaneGreen", Value::Bool(self.bike_lane_green)),
            ("BikeLaneJunctions", Value::Bool(self.bike_lane_junctions)),
            (
                "BikeLaneSeparator",
                enum_value("TerrainPathBikeSeparator", self.bike_separator.name()),
            ),
            ("ParkingLanes", Value::Bool(self.parking_lanes)),
            ("Crosswalks", Value::Bool(self.crosswalks)),
            ("StopLines", Value::Bool(self.stop_lines)),
            (
                "JunctionControl",
                enum_value("TerrainPathJunctionControl", self.junctions.name()),
            ),
            ("FollowGround", Value::Bool(self.follow_ground)),
            ("HillSteps", Value::Bool(self.hill_steps)),
            (
                "PathEdging",
                enum_value("TerrainPathEdging", self.edging.name()),
            ),
            (
                "Barrier",
                enum_value("TerrainPathBarrier", barrier_name(self.barrier)),
            ),
            (
                "BarrierSides",
                enum_value("TerrainPathSides", sides_name(self.barrier_sides)),
            ),
            (
                "BarrierEnds",
                enum_value("TerrainPathBarrierEnds", ends_name(self.barrier_ends)),
            ),
            (
                "BarrierCushions",
                enum_value("TerrainPathCushions", cushions_name(self.cushions)),
            ),
            ("MedianBarrier", Value::Bool(self.median)),
            ("MedianGlareScreen", Value::Bool(self.glare_screen)),
            (
                "StreetLights",
                enum_value("TerrainPathLights", lights_name(self.lights)),
            ),
            (
                "StreetLightSides",
                enum_value("TerrainPathSides", sides_name(self.light_sides)),
            ),
            ("StreetLightSpacing", Value::Number(self.light_spacing)),
            (
                "StreetLightBase",
                enum_value(
                    "TerrainPathLightBases",
                    match self.light_base {
                        LightBase::Cover => "Cover",
                        LightBase::Plate => "Plate",
                    },
                ),
            ),
            (
                "Delineators",
                enum_value("TerrainPathDelineators", delineators_name(self.delineators)),
            ),
            (
                "DelineatorSides",
                enum_value("TerrainPathSides", sides_name(self.delineator_sides)),
            ),
            ("DelineatorSpacing", Value::Number(self.delineator_spacing)),
            (
                "RoadsideFence",
                enum_value("TerrainPathRoadsideFence", self.fence.name()),
            ),
            (
                "RoadsideFenceSides",
                enum_value("TerrainPathSides", sides_name(self.fence_sides)),
            ),
            ("RoadsideFenceOffset", Value::Number(self.fence_offset)),
            (
                "Gantries",
                enum_value("TerrainPathGantries", gantries_name(self.gantries)),
            ),
            ("GantrySpacing", Value::Number(self.gantry_spacing)),
            ("GantryCatwalk", Value::Bool(self.gantry_catwalk)),
            ("GantryLaneSignals", Value::Bool(self.gantry_lane_signals)),
            ("GantryMessageBoard", Value::Bool(self.gantry_message_board)),
            ("GantryMessage", Value::String(self.gantry_message.clone())),
            (
                "GantryMessageBack",
                Value::String(self.gantry_message_back.clone()),
            ),
            (
                "GantryClosedLanes",
                Value::String(axcenity_procedural::road_props::closed_lanes_text(
                    &self.gantry_closed_lanes,
                )),
            ),
            (
                "Mileposts",
                enum_value("TerrainPathMileposts", mileposts_name(self.mileposts)),
            ),
            ("MilepostStart", Value::Number(self.milepost_start)),
            ("RetainingWalls", Value::Bool(self.walls)),
            (
                "UtilityPoles",
                enum_value("TerrainPathUtilityPoles", poles_name(self.poles)),
            ),
            (
                "UtilityPoleSides",
                enum_value("TerrainPathSides", sides_name(self.pole_sides)),
            ),
            ("UtilityPoleSpacing", Value::Number(self.pole_spacing)),
            // A road drawn now stands its poles as poles of their own.
            ("UtilityPolesSeparate", Value::Bool(true)),
            ("UtilityPolesOtherSide", Value::Bool(self.poles_other_side)),
            // And its streetlights as streetlights of their own.
            ("StreetLightsSeparate", Value::Bool(true)),
            ("Tracks", Value::Number(f64::from(self.tracks))),
            ("TrackSpacing", Value::Number(self.track_spacing)),
            ("Ties", enum_value("TerrainPathTies", self.ties.name())),
            ("RailRust", Value::Number(self.rail_rust)),
            ("LineSpeed", Value::Number(self.line_speed)),
            ("BufferStops", Value::Bool(self.buffer_stops)),
            (
                "Platforms",
                enum_value("TerrainPathPlatforms", self.platforms.name()),
            ),
            ("PlatformLength", Value::Number(self.platform_length)),
            ("PlatformAt", Value::Number(self.platform_at)),
            ("StationName", Value::String(self.station_name.clone())),
            (
                "PlatformCanopy",
                enum_value("TerrainPathPlatformCanopy", self.platform_canopy.name()),
            ),
            (
                "StationStyle",
                enum_value("TerrainPathStationStyle", self.station_style.name()),
            ),
            ("Wear", Value::Number(self.wear)),
            ("TireWear", Value::Number(self.tire_wear)),
            ("WheelTracks", Value::Bool(self.wheel_tracks)),
        ]
    }

    /// From one outer edge to the other (units): the road, its curbs and
    /// its sidewalks.
    pub fn overall_width(&self) -> f32 {
        let curb = if self.curbs {
            axcenity_procedural::paths::CURB_WIDTH
        } else {
            0.0
        };
        let verge = if self.sidewalk > 0.0 { self.verge } else { 0.0 };
        self.width as f32 + 2.0 * ((self.sidewalk + verge) as f32 + curb)
    }

    /// Whether the road is paved (so it has lanes, curbs and crossings):
    /// a railway's ballast bed isn't.
    pub(super) fn paved(&self) -> bool {
        !matches!(self.surface, Surface::None | Surface::Track)
    }

    /// Whether it's a path people walk, which lays steps where it's
    /// steep (`procedural::hill_steps::walked`).
    pub(super) fn walked(&self) -> bool {
        self.width > 0.0
            && self.width <= 8.0
            && !self.curbs
            && self.sidewalk <= 0.0
            && matches!(self.surface, Surface::None | Surface::Concrete)
            && !self.wheel_tracks
            && !self.rail()
    }

    /// Whether it's a railway (so it has tracks, not lanes).
    pub(super) fn rail(&self) -> bool {
        self.surface == Surface::Track
    }

    /// Whether cars drive on it, so it's offered lanes, curbs, crossings,
    /// bike lanes, barriers and edge posts. A path people walk (a
    /// boardwalk, a footpath) isn't, even when it's paved.
    fn for_traffic(&self) -> bool {
        carries_traffic(self.kind)
    }

    /// What the Draw Road tool allows while drawing these.
    pub fn limits(&self) -> RoadLimits {
        RoadLimits {
            width: self.overall_width(),
            steepest: steepest(self.kind),
            tightest: if self.rail() {
                (rail::tightest_radius(self.line_speed) / 0.35) as f32
            } else {
                0.0
            },
        }
    }
}

/// How the Draw Road tool draws, whatever the kind: its mode, its snaps,
/// and how big a grid's blocks are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RoadDrawSettings {
    pub mode: DrawMode,
    /// Lay each leg as soon as its end is clicked, carrying on from it,
    /// rather than the whole road on Enter.
    pub lay_as_you_go: bool,
    /// Picking another kind keeps the options changed in the panel
    /// ([`RoadOptions::carried_to`]) rather than starting from its own.
    pub keep_options: bool,
    pub snaps: RoadSnaps,
    /// About how far apart a grid's streets are (units).
    pub block: f64,
    /// What holds the next road up: `Automatic` (picked from each
    /// point's height, raised by `raise`) or `Ground`. Scripts and tests
    /// may pick the others, held `height` above the ground (below, for a
    /// tunnel) all along.
    pub elevation: Elevation,
    /// Automatic: units the next point is raised over what's under it
    /// (lowered, below 0), by Page Up and Page Down while drawing.
    pub raise: f64,
    /// Units a press of Page Up or Page Down raises it (five with Shift).
    pub raise_step: f64,
    pub height: f64,
    /// Whether a road off the ground ramps down to it at its ends.
    pub ramps: bool,
    /// What its bridges or tunnels are, and what raised earth's sides
    /// are.
    pub bridge: BridgeKind,
    pub tunnel: TunnelKind,
    pub sides: EmbankmentSides,
    /// How much of riprap sides its stones cover, 0.2 to 1.
    pub riprap_density: f64,
    /// Whether the Roads panel's More options are open: the drawing
    /// settings' and the next road's (both folded at first).
    pub more_drawing: bool,
    pub more_options: bool,
}

impl Default for RoadDrawSettings {
    fn default() -> Self {
        Self {
            mode: DrawMode::Line,
            lay_as_you_go: true,
            keep_options: true,
            snaps: RoadSnaps::default(),
            block: 120.0,
            elevation: Elevation::Automatic,
            raise: 0.0,
            raise_step: RAISE_STEP,
            height: 20.0,
            ramps: true,
            bridge: BridgeKind::Girder,
            tunnel: TunnelKind::Mountain,
            sides: EmbankmentSides::Earth,
            riprap_density: 1.0,
            more_drawing: false,
            more_options: false,
        }
    }
}

/// Units a press of Page Up or Page Down raises the next point at first:
/// 1 m.
pub(crate) const RAISE_STEP: f64 = 1.0 / axcenity_core::units::METRES_PER_UNIT;
/// The most units the next point may be raised or lowered by the keys.
pub(crate) const RAISE_MOST: f64 = 500.0;

impl RoadDrawSettings {
    /// Raises the next point `steps` presses of Page Up (lowers it, below
    /// 0), on whole steps: only with an Automatic height.
    pub fn raise_by(&mut self, steps: f64) {
        if self.elevation != Elevation::Automatic {
            return;
        }
        let step = self.raise_step.max(0.01);
        let raised = ((self.raise / step).round() + steps) * step;
        self.raise = raised.clamp(-RAISE_MOST, RAISE_MOST);
        if self.raise.abs() < step * 0.01 {
            self.raise = 0.0;
        }
    }

    /// Raises the next point to `units` over what's under it, on the
    /// nearest whole step (its height handle dragged while drawing): only
    /// with an Automatic height.
    pub fn raise_to(&mut self, units: f64) {
        let step = self.raise_step.max(0.01);
        self.raise_by((units / step).round() - (self.raise / step).round());
    }

    /// Raises the next point at least `units` over what's under it, on
    /// the next whole step up (Ctrl+Page Up over a road: high enough to
    /// bridge over it): only with an Automatic height.
    pub fn raise_at_least(&mut self, units: f64) {
        let step = self.raise_step.max(0.01);
        let now = (self.raise / step).round();
        self.raise_by((units / step - 1e-6).ceil().max(now) - now);
    }

    /// Units the next road's points are raised (lowered, for a tunnel),
    /// and over how far along it ramps from the ground at each end, for a
    /// road of `kind`: as steep as that kind may climb. `None` on the
    /// ground.
    pub fn lift(&self, kind: PathPreset) -> Option<(f32, Option<f32>)> {
        if matches!(self.elevation, Elevation::Ground | Elevation::Automatic) || self.height <= 0.0
        {
            return None;
        }
        let height = self.height as f32;
        let height = if self.elevation == Elevation::Tunnel {
            -height
        } else {
            height
        };
        let ramp = self.ramps.then(|| height.abs() / steepest(kind));
        Some((height, ramp))
    }

    /// The next road's TerrainPath properties for what holds it up: its
    /// bridge's or tunnel's kind, or its raised earth's sides. None on the
    /// ground.
    pub fn structure_properties(&self) -> Vec<(&'static str, Value)> {
        let item = |enum_name: &str, item: &str| {
            Value::EnumItem(axcenity_core::EnumItem {
                enum_name: enum_name.to_owned(),
                item: item.to_owned(),
            })
        };
        let sides = self.sides.name();
        let mut out = match self.elevation {
            Elevation::Ground => Vec::new(),
            Elevation::Embankment => {
                vec![("EmbankmentSides", item("TerrainPathEmbankment", sides))]
            }
            Elevation::Bridge => vec![
                ("Bridge", item("TerrainPathBridge", self.bridge.name())),
                ("EmbankmentSides", item("TerrainPathEmbankment", sides)),
            ],
            Elevation::Tunnel => vec![("Tunnel", item("TerrainPathTunnel", self.tunnel.name()))],
            // Any of them, as its points' heights make them.
            Elevation::Automatic => vec![
                ("Bridge", item("TerrainPathBridge", self.bridge.name())),
                ("Tunnel", item("TerrainPathTunnel", self.tunnel.name())),
                ("EmbankmentSides", item("TerrainPathEmbankment", sides)),
            ],
        };
        let raised = matches!(
            self.elevation,
            Elevation::Embankment | Elevation::Bridge | Elevation::Automatic
        );
        if raised && self.sides == EmbankmentSides::Riprap {
            out.push(("RiprapDensity", Value::Number(self.riprap_density)));
        }
        out
    }
}

/// The roads in the edited world, as the Draw Road tool snaps to them:
/// made again only when the world changes, or when another road is being
/// laid.
#[derive(Default)]
pub(crate) struct RoadLines {
    revision: Option<(u64, Option<InstanceId>)>,
    pub roads: Vec<NearbyRoad>,
    /// The open ends a road of the tool's kind carries on when a leg
    /// starts or ends there ([`EditorApp::carried_on`]), for the words at
    /// the mouse: made again when the world or the kind changes.
    carry_on: Option<(u64, Option<InstanceId>, PathPreset)>,
    pub carry_on_ends: Vec<Vec3>,
}

/// Units between the points of a road the tool snaps to.
const SNAP_SPACING: f32 = 4.0;

impl RoadLines {
    /// The ends in `world` that a road of `preset` drawn now carries on
    /// (not `laying`'s), unless they're up to date.
    pub fn refresh_carry_on(
        &mut self,
        world: &axcenity_core::World,
        preset: PathPreset,
        laying: Option<InstanceId>,
    ) {
        let key = (world.revision_version(), laying, preset);
        if self.carry_on == Some(key) {
            return;
        }
        self.carry_on = Some(key);
        self.carry_on_ends = super::roads::carry_on_ends(world, preset, laying);
    }

    /// Every TerrainPath's road in `world` but `laying` (the road being
    /// laid as it's drawn), unless they're up to date. The road being laid
    /// isn't snapped to: its own end is under the mouse as the next leg
    /// starts, and a click anywhere within its width joined it and ended
    /// it, so no leg could be shorter than about the road's width (Paul's
    /// "it has to be a certain length").
    pub fn refresh(&mut self, world: &axcenity_core::World, laying: Option<InstanceId>) {
        let key = (world.revision_version(), laying);
        if self.revision == Some(key) {
            return;
        }
        self.revision = Some(key);
        // Each road and its Spline's own points.
        let mut points = Vec::new();
        self.roads = world
            .all_below(world.workspace(), |class| class == ClassName::TerrainPath)
            .into_iter()
            .filter(|&path| Some(path) != laying)
            .filter_map(|path| {
                let settings = axcenity_procedural::PathSettings::of(world.get(path)?)?;
                let line = axcenity_procedural::paths::road_line(world, path, SNAP_SPACING)?;
                let spline = world.get(path)?.parent()?;
                let closed = world.get(spline)?.property("Closed") == Some(&Value::Bool(true));
                if line.len() < 2 {
                    return None;
                }
                points.push(spline_points(world, spline));
                Some(NearbyRoad {
                    line,
                    half: settings.span(),
                    closed,
                    targets: Vec::new(),
                })
            })
            .collect();
        // Then what's on each: its points, the middles between them and
        // where it crosses the others (those whose boxes overlap its own).
        let boxes: Vec<_> = self.roads.iter().map(|road| plan_box(&road.line)).collect();
        let targets: Vec<_> = self
            .roads
            .iter()
            .enumerate()
            .map(|(i, road)| {
                let others: Vec<&[Vec3]> = self
                    .roads
                    .iter()
                    .enumerate()
                    .filter(|&(j, _)| j != i && overlap(boxes[i], boxes[j]))
                    .map(|(_, other)| other.line.as_slice())
                    .collect();
                road_draw::targets_on(&road.line, &points[i], &others)
            })
            .collect();
        for (road, targets) in self.roads.iter_mut().zip(targets) {
            road.targets = targets;
        }
    }
}

/// Where the points of the Spline `spline` are, in order.
fn spline_points(world: &axcenity_core::World, spline: InstanceId) -> Vec<Vec3> {
    crate::splines::points(world, spline)
        .into_iter()
        .filter_map(|point| world.get(point)?.property("Position")?.as_vector3())
        .map(|at| Vec3::new(at.x, at.y, at.z))
        .collect()
}

/// A line's box seen from above: its least and most X and Z.
fn plan_box(line: &[Vec3]) -> (Vec2, Vec2) {
    line.iter().fold(
        (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)),
        |(low, high), p| (low.min(Vec2::new(p.x, p.z)), high.max(Vec2::new(p.x, p.z))),
    )
}

fn overlap(a: (Vec2, Vec2), b: (Vec2, Vec2)) -> bool {
    a.0.cmple(b.1).all() && b.0.cmple(a.1).all()
}

impl RoadDrawSettings {
    /// How the tool draws roads with `options`, snapping to `lines`.
    pub fn drawing<'a>(&self, options: &RoadOptions, lines: &'a RoadLines) -> RoadDrawing<'a> {
        RoadDrawing {
            limits: options.limits(),
            mode: self.mode,
            snaps: self.snaps,
            block: self.block as f32,
            roads: &lines.roads,
            lay_as_you_go: self.lay_as_you_go,
            raise: (self.elevation == Elevation::Automatic).then_some(self.raise as f32),
            carry_on_ends: &lines.carry_on_ends,
            carry_on_words: if options.kind.surface() == Surface::Track {
                tr("Click to extend this track")
            } else {
                tr("Click to carry this road on")
            },
            track: options.kind.surface() == Surface::Track,
        }
    }
}

/// Whether cars drive on roads of `kind` (paths people walk: not).
pub(crate) fn carries_traffic(kind: PathPreset) -> bool {
    !matches!(
        kind,
        PathPreset::ConcretePath
            | PathPreset::Boardwalk
            | PathPreset::Footpath
            | PathPreset::Trail
            | PathPreset::Railway
            | PathPreset::BranchLine
            | PathPreset::Siding
            | PathPreset::DoubleTrack
    )
}

/// The steepest a leg of `kind` may climb, rise over run: about what
/// such a road is built to, steeper for paths people walk.
pub(crate) fn steepest(kind: PathPreset) -> f32 {
    match kind {
        // Built for speed, so gentle.
        PathPreset::Highway => 0.06,
        // A ramp people walk and push chairs up (1:12).
        PathPreset::Boardwalk => 0.083,
        PathPreset::Road | PathPreset::Street | PathPreset::CobblestoneStreet => 0.12,
        PathPreset::Alley | PathPreset::ConcretePath | PathPreset::GravelRoad => 0.15,
        PathPreset::DirtRoad => 0.18,
        PathPreset::Footpath => 0.3,
        PathPreset::Trail => 0.5,
        // Steel wheels on steel rails grip little: a main line climbs
        // 1 in 40 at most, a branch line or a siding a little more.
        PathPreset::Railway | PathPreset::DoubleTrack => 0.025,
        PathPreset::BranchLine => 0.03,
        PathPreset::Siding => 0.035,
    }
}

impl EditorApp {
    /// The Roads tab: the kinds of road to draw and the next one's options.
    /// The road selected: a TerrainPath, or the one in a selected Spline.
    /// Says that `kind` is for the next road and that the road `path`,
    /// just drawn, keeps its own until it's clicked.
    fn say_next_road_kind(&mut self, path: InstanceId, kind: PathPreset) {
        let name = self
            .world
            .get(path)
            .and_then(|road| self.world.get(road.parent()?))
            .map(|spline| spline.name().to_owned())
            .unwrap_or_default();
        self.toasts.success(tr_args(
            "The next road you draw is a {kind}. {name} stays as it is: click it first to \
             change its kind.",
            &[("kind", &kind_card_name(kind)), ("name", &name)],
        ));
    }

    pub(super) fn selected_terrain_path(&self) -> Option<InstanceId> {
        let id = self.selected?;
        let instance = self.world.get(id)?;
        match instance.class() {
            ClassName::TerrainPath => Some(id),
            ClassName::Spline => instance.children().iter().copied().find(|&child| {
                self.world
                    .get(child)
                    .is_some_and(|c| c.class() == ClassName::TerrainPath)
            }),
            _ => None,
        }
    }

    pub(super) fn road_pane(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            let right = ui.max_rect().right();
            ui.data_mut(|data| data.insert_temp(egui::Id::new(PANEL_RIGHT), right));
            let playing = self.playing();
            // The junction clicked in the Scene view, first.
            if !playing && let Some(junction) = self.shown_junction() {
                self.intersection_section(ui, &junction, true);
                ui.add_space(8.0);
            }
            crate::widgets::section_label(ui, tr("Draw"));
            match self.road_tool {
                Some(kind) => {
                    let label = super::road_preset_label(kind);
                    let fill: [(&str, &dyn std::fmt::Display); 1] = [("kind", &label)];
                    ui.label(match self.road_draw.mode {
                        DrawMode::Line => tr_args(
                            "Drawing a {kind}: click points on the ground, then press Enter or \
                             double-click the last one.",
                            &fill,
                        ),
                        DrawMode::Curve => tr_args(
                            "Drawing a {kind} in curves: click where it starts, then for each \
                             stretch where it bends towards and where it ends. Press Enter to \
                             finish.",
                            &fill,
                        ),
                        DrawMode::Free => tr_args(
                            "Drawing a {kind} freehand: hold the button and drag along the \
                             ground. Letting go finishes it.",
                            &fill,
                        ),
                        DrawMode::Grid => tr_args(
                            "Drawing a grid of {kind} roads: click one corner, then the \
                             opposite one.",
                            &fill,
                        ),
                        DrawMode::Roundabout => tr_args(
                            "Drawing a {kind} roundabout: click its middle, then how far out \
                             its ring runs.",
                            &fill,
                        ),
                    });
                    if ui
                        .button(tr("Stop drawing"))
                        .tip(tr("Put the Draw Road tool away (Esc)."))
                        .clicked()
                    {
                        self.toggle_road_tool(kind);
                    }
                }
                None => {
                    ui.label(tr("Pick a kind of road to start drawing it."));
                }
            }
            // The kinds come first: the Road and Railway buttons start the
            // kind drawn last, and this is the one place to pick another
            // (2026-12-29).
            ui.add_space(6.0);
            crate::widgets::section_label(ui, tr("Kind"));
            let (tool, own) = (self.road_tool, self.road_kind.is_some());
            let picked = kind_tiles(
                ui,
                "road tool",
                &PathPreset::ALL,
                |kind| tool == Some(kind) && !own,
                !playing,
            );
            let tip = tr(
                "Picking another kind keeps the options you changed below, such as lanes, \
                 lights or barriers, and takes the rest from the new kind. Off: each kind \
                 starts with its own options.",
            );
            ui.horizontal(|ui| {
                let start = RoadDrawSettings::default().keep_options;
                let keep = &mut self.road_draw.keep_options;
                draw_setting(ui, tr("Keep my options"), tip, keep, &start);
                crate::widgets::toggle(ui, keep).on_hover_text(tip);
            });
            // These tiles are the kinds Properties shows for a selected
            // road, so it leaves its own out this frame.
            let pass = ui.ctx().cumulative_pass_nr();
            ui.data_mut(|data| data.insert_temp(egui::Id::new(KIND_TILES_SHOWN), pass));
            if let Some(kind) = picked {
                self.pick_built_in_kind(kind);
                // A road picked on purpose takes the kind too (one undo
                // step). The road just drawn, selected by the drawing
                // itself, keeps its own: the kind is for the next road
                // (the town block walk, 2026-12-30: picking Footpath for
                // a side path turned the Road just drawn into a path).
                if let Some(path) = self.selected_terrain_path() {
                    let index = PathPreset::ALL.iter().position(|&k| k == kind);
                    if self.drawn_selected == Some(path) {
                        self.say_next_road_kind(path, kind);
                    } else if let Some(index) = index {
                        self.apply(path, Edit::TerrainPathPreset(index));
                    }
                }
            }
            ui.add_space(6.0);
            self.utility_line_row(ui, playing);
            ui.add_space(6.0);
            let mut draw = self.road_draw;
            draw_settings(ui, &mut draw);
            if draw != self.road_draw {
                if draw.mode != self.road_draw.mode {
                    self.viewport.road_tool.stop();
                }
                self.road_draw = draw;
            }
            ui.add_space(6.0);
            let mut ask = self.own_kinds_section(ui, playing);
            ui.add_space(6.0);
            crate::widgets::section_label(
                ui,
                &tr_args(
                    "Options for the next {kind}",
                    &[("kind", &self.road_kind_label())],
                ),
            );
            // The picture of it (the renderer the Assets panel's pictures
            // use, which the frame hands on).
            let project = self.project.as_ref().map(|p| p.folder.clone());
            let render_state = self.asset_browser.render_state.clone();
            self.road_preview.show(
                ui,
                render_state.as_ref(),
                &self.road_options,
                project.as_deref(),
            );
            if self.road_options.rail() {
                ui.label(
                    egui::RichText::new(tr(
                        "Set Station below before you draw to give this railway a platform where trains stop.",
                    ))
                    .weak(),
                );
            }
            ui.add_space(6.0);
            let mut options = self.road_options.clone();
            // Simple first: the rows most roads are picked by, then the rest
            // folded under More options (Paul 2026-12-25). Each setting's ↺
            // takes it back to the kind's own.
            let start = RoadOptions::of(options.kind);
            road_options(ui, &mut options, &start);
            ui.add_space(6.0);
            roadside_options(ui, &mut options, &start);
            ui.add_space(4.0);
            let open = self.road_draw.more_options;
            let fold = egui::CollapsingHeader::new(tr("More options"))
                .id_salt("road options more")
                .open(Some(open))
                .show(ui, |ui| {
                    more_road_options(ui, &mut options, &start);
                    ui.add_space(6.0);
                    more_roadside_options(ui, &mut options, &start);
                });
            if fold.header_response.clicked() {
                self.road_draw.more_options = !open;
            }
            ui.add_space(4.0);
            if let Some(more) = self.kind_option_buttons(ui, &mut options, playing) {
                ask = Some(more);
            }
            self.road_options = options;
            if let Some(ask) = ask {
                self.road_kind_ask(ask);
            }
        });
    }
}

/// How the tool draws: its mode and, for a grid, its block size, then
/// how high the next road is; under More options, laying as you go, the
/// height step, its bridges', tunnels' and raised earth's looks, and what
/// it snaps to. Each setting has ↺ while it differs from how it starts
/// (`RoadDrawSettings::default`).
fn draw_settings(ui: &mut egui::Ui, draw: &mut RoadDrawSettings) {
    let start = RoadDrawSettings::default();
    section_with_reset(ui, tr("How to draw"), &mut draw.mode, &start.mode);
    let modes = [
        (DrawMode::Line, tr("Line")),
        (DrawMode::Curve, tr("Curve")),
        (DrawMode::Free, tr("Freehand")),
        (DrawMode::Grid, tr("Grid")),
        (DrawMode::Roundabout, tr("Roundabout")),
    ];
    let tips = [
        tr("Click each point; the road runs straight between them."),
        tr("Two clicks a stretch: where it bends towards, then where it ends."),
        tr("Hold the button and drag; letting go finishes the road."),
        tr("Click two corners for a grid of streets between them, each its own road."),
        tr("Click the middle, then the ring's size: roads drawn to it give way to it."),
    ];
    // In even rows, as the five don't fit across a narrow panel.
    let choices: Vec<_> = modes
        .iter()
        .zip(tips)
        .map(|((mode, name), tip)| (*mode, *name, tip))
        .collect();
    balanced_choices(ui, &mut draw.mode, &choices);
    settings_grid(ui, "road draw", 6.0).show(ui, |ui| {
        if draw.mode == DrawMode::Grid {
            draw_setting(
                ui,
                tr("Block size"),
                tr(
                    "About how far apart the grid's streets are. The grid fits whole blocks \
                        between its corners.",
                ),
                &mut draw.block,
                &start.block,
            );
            length_box(ui, &mut draw.block, 20.0, 1000.0);
            ui.end_row();
        }
        height_settings(ui, draw, &start);
    });
    let open = draw.more_drawing;
    let fold = egui::CollapsingHeader::new(tr("More options"))
        .id_salt("road draw more")
        .open(Some(open))
        .show(ui, |ui| {
            settings_grid(ui, "road draw more grid", 6.0).show(ui, |ui| {
                if matches!(draw.mode, DrawMode::Line | DrawMode::Curve) {
                    draw_setting(
                        ui,
                        tr("Lay as you go"),
                        tr(
                            "Each leg is laid as soon as you click its end (each curve as \
                                 soon as it's done), and drawing carries on from there. A click \
                                 on another road joins it and ends the road; double-click, Enter \
                                 or Esc ends it too. Off: the whole road is laid when you press \
                                 Enter.",
                        ),
                        &mut draw.lay_as_you_go,
                        &start.lay_as_you_go,
                    );
                    crate::widgets::toggle(ui, &mut draw.lay_as_you_go);
                    ui.end_row();
                }
                if draw.elevation == Elevation::Automatic {
                    structure_settings(ui, draw, &start);
                }
            });
            ui.add_space(4.0);
            snap_settings(ui, &mut draw.snaps, &start.snaps);
        });
    if fold.header_response.clicked() {
        draw.more_drawing = !open;
    }
}

/// What the next road snaps to, each with ↺ while it differs from how it
/// starts (every snap on).
fn snap_settings(ui: &mut egui::Ui, snaps: &mut RoadSnaps, start: &RoadSnaps) {
    ui.label(tr("Snap to"));
    let rows: [(&mut bool, bool, &str, &str); 5] = [
        (
            &mut snaps.roads,
            start.roads,
            tr("Roads"),
            tr("A point on a road joins it there, making a junction."),
        ),
        (
            &mut snaps.ends,
            start.ends,
            tr("Road ends"),
            tr("A point near a road's end carries on from it."),
        ),
        (
            &mut snaps.points,
            start.points,
            tr("Road points"),
            tr("A road's own points, the middle between two, and where roads cross."),
        ),
        (
            &mut snaps.angles,
            start.angles,
            tr("Angles"),
            tr("Turn in whole steps of the Rotate snap (15° when it's off). Shift draws freely."),
        ),
        (
            &mut snaps.parallel,
            start.parallel,
            tr("Parallel"),
            tr("A stretch nearly beside a road runs exactly beside it."),
        ),
    ];
    settings_grid(ui, "road snaps", 4.0).show(ui, |ui| {
        for (on, start, name, tip) in rows {
            draw_setting(ui, name, tip, on, &start);
            crate::widgets::toggle(ui, on).on_hover_text(tip);
            ui.end_row();
        }
    });
}

/// What holds the next road up, as rows of the draw grid: Automatic (each
/// point's height picks the ground, raised earth, a bridge, a cutting or
/// a tunnel, raised by Page Up and Page Down while drawing) or always on
/// the ground; with Automatic, how high the next point is.
fn height_settings(ui: &mut egui::Ui, draw: &mut RoadDrawSettings, start: &RoadDrawSettings) {
    name_with_reset(ui, tr("Height"), &mut draw.elevation, &start.elevation).on_hover_text(
        scripted(
            tr(
                "What holds the next road up. Each point of a road has its own, for the stretch \
                 to the next point.",
            ),
            "SplinePoint.Elevation",
        ),
    );
    let choices = [
        (
            Elevation::Automatic,
            tr("Automatic"),
            tr(
                "Page Up and Page Down raise and lower the next point while you draw. Each \
                 stretch is picked from its height: on the ground, on raised earth, a bridge \
                 where it's high enough over a dip or a road, a cutting, or a tunnel where it's \
                 deep enough.",
            ),
        ),
        (
            Elevation::Ground,
            tr("On the ground"),
            tr("Always on the ground, following it with Follow the ground."),
        ),
    ];
    choices_cell(ui, &mut draw.elevation, &choices);
    if draw.elevation != Elevation::Automatic {
        return;
    }
    draw_setting(
        ui,
        tr("Next point"),
        tr(
            "How far over the ground the next point is (under it, below 0). Page Up and Page \
             Down change it while you draw, a step a press, or five steps with Shift.",
        ),
        &mut draw.raise,
        &start.raise,
    );
    ui.label(crate::viewport::road::raise_text(draw.raise));
    ui.end_row();
}

/// With an Automatic height, the step a key press raises the next point
/// by and what its bridges, tunnels and raised earth's sides are, as rows
/// of the More options grid.
fn structure_settings(ui: &mut egui::Ui, draw: &mut RoadDrawSettings, start: &RoadDrawSettings) {
    draw_setting(
        ui,
        tr("Step"),
        tr("How far a press of Page Up or Page Down raises or lowers the next point."),
        &mut draw.raise_step,
        &start.raise_step,
    );
    length_box(ui, &mut draw.raise_step, 0.1, 100.0);
    ui.end_row();
    // Any of them may be made, as the points' heights pick them.
    name_with_reset(ui, tr("Bridge type"), &mut draw.bridge, &start.bridge).on_hover_text(
        scripted(
            tr("What a bridge is built as, where the road stands high enough over the ground."),
            "Bridge",
        ),
    );
    let choices: Vec<_> = BridgeKind::ALL
        .into_iter()
        .map(|kind| {
            let (name, tip) = bridge_label(kind);
            (kind, name, tip)
        })
        .collect();
    choices_cell(ui, &mut draw.bridge, &choices);
    name_with_reset(ui, tr("Tunnel type"), &mut draw.tunnel, &start.tunnel).on_hover_text(
        scripted(
            tr("What a tunnel is built as, where the road runs deep enough under the ground."),
            "Tunnel",
        ),
    );
    let choices: Vec<_> = TunnelKind::ALL
        .into_iter()
        .map(|kind| {
            let (name, tip) = tunnel_label(kind);
            (kind, name, tip)
        })
        .collect();
    choices_cell(ui, &mut draw.tunnel, &choices);
    name_with_reset(ui, tr("Sides"), &mut draw.sides, &start.sides).on_hover_text(scripted(
        tr("What covers the raised earth's sloped sides."),
        "EmbankmentSides",
    ));
    let choices: Vec<_> = EmbankmentSides::ALL
        .into_iter()
        .map(|sides| {
            let (name, tip) = sides_label(sides);
            (sides, name, tip)
        })
        .collect();
    choices_cell(ui, &mut draw.sides, &choices);
    if draw.sides == EmbankmentSides::Riprap {
        name_with_reset(
            ui,
            tr("Stone cover"),
            &mut draw.riprap_density,
            &start.riprap_density,
        )
        .on_hover_text(scripted(
            tr(
                "How much of the sloped sides the loose stones cover: 100% packed, less for \
                 a few stones scattered over the bedding. The bigger stones along the foot \
                 stay.",
            ),
            "RiprapDensity",
        ));
        percent_box(
            ui,
            "riprap density",
            &mut draw.riprap_density,
            LEAST_RIPRAP_DENSITY,
            start.riprap_density,
        );
        ui.end_row();
    }
}

/// A two-column grid of settings, `gap` between its rows, its name
/// column at least about a third of the room to the panel's edge (a
/// scroll area's own width can't be trusted), so the controls of grids
/// one under another mostly start in line.
fn settings_grid(ui: &egui::Ui, id: &str, gap: f32) -> egui::Grid {
    egui::Grid::new(id)
        .num_columns(2)
        .min_col_width(((panel_right(ui) - ui.cursor().left()) * 0.3).clamp(60.0, 120.0))
        .spacing(vec2(10.0, gap))
}

/// A section's heading with ↺ after it while `value`, the choice right
/// under it, differs from `start`.
fn section_with_reset<T: PartialEq + Clone>(
    ui: &mut egui::Ui,
    title: &str,
    value: &mut T,
    start: &T,
) {
    ui.horizontal(|ui| {
        crate::widgets::section_label(ui, title);
        if value != start
            && crate::widgets::reset_button(
                ui,
                tr("Changed. Click to set it back to how it starts."),
            )
        {
            *value = start.clone();
        }
    });
}

/// A setting's name in one of the panel's grids, with ↺ after it while
/// `value` differs from `start`, what it starts with (Paul 2026-12-25: a
/// reset on every setting), and on hover what it does and its name in
/// scripts.
fn setting<T: PartialEq + Clone>(
    ui: &mut egui::Ui,
    name: &str,
    script: &str,
    tip: &str,
    value: &mut T,
    start: &T,
) -> egui::Response {
    name_with_reset(ui, name, value, start).on_hover_text(scripted(tip, script))
}

/// [`setting`] for how the tool draws, which scripts don't see.
fn draw_setting<T: PartialEq + Clone>(
    ui: &mut egui::Ui,
    name: &str,
    tip: &str,
    value: &mut T,
    start: &T,
) -> egui::Response {
    name_with_reset(ui, name, value, start).on_hover_text(tip)
}

/// `widgets::name_with_reset`, its name kept whole: the panel's names
/// are short, and a grid's name column that a cut-short name let narrow
/// never widens again.
fn name_with_reset<T: PartialEq + Clone>(
    ui: &mut egui::Ui,
    name: &str,
    value: &mut T,
    start: &T,
) -> egui::Response {
    let changed = value != start;
    let color = crate::theme::palette(ui.ctx()).text_secondary;
    let mut reset = false;
    let mut label = crate::widgets::row_name(
        ui,
        changed,
        |ui| ui.label(egui::RichText::new(name).color(color)),
        |ui| {
            if changed {
                reset = crate::widgets::reset_button(
                    ui,
                    tr("Changed. Click to set it back to how it starts."),
                );
            }
        },
    );
    if reset {
        *value = start.clone();
        label.mark_changed();
    }
    label
}

/// A percent box over `value` (0 to 1, at least `least`), as wide as the
/// length boxes over it so it reads as one of them rather than an empty
/// bar across the panel; `start` is marked on it.
fn percent_box(ui: &mut egui::Ui, id: &str, value: &mut f64, least: f64, start: f64) {
    let mut percent = (*value * 100.0).round() as i32;
    let own = (start * 100.0).round() as i32;
    let low = (least * 100.0).round() as i32;
    let size = vec2(COMPACT_BOX, ui.spacing().interact_size.y);
    let changed = ui
        .allocate_ui(size, |ui| {
            ui.set_max_width(COMPACT_BOX);
            axcenity_editor_kit::numeric::scrub(ui, id, &mut percent, low..=100, "%", Some(own))
                .changed()
        })
        .inner;
    if changed {
        *value = (f64::from(percent) / 100.0).clamp(least, 1.0);
    }
}

/// What an embankment's sides can be, as the Roads panel shows them.
pub(crate) fn sides_label(sides: EmbankmentSides) -> (&'static str, &'static str) {
    match sides {
        EmbankmentSides::Earth => (
            tr("Earth"),
            tr("The ground's own, as Apply shapes and paints it."),
        ),
        EmbankmentSides::Riprap => (
            tr("Riprap"),
            tr("Rough stone down the sloped sides, as a causeway over wetland or water has."),
        ),
        EmbankmentSides::Gabions => (
            tr("Gabions"),
            tr(
                "Welded-wire baskets of stone stepped down the sides, as a road over a stream \
                 or soft ground has.",
            ),
        ),
    }
}

/// A bridge kind's name and what it is, as the Roads panel shows them.
pub(crate) fn bridge_label(kind: BridgeKind) -> (&'static str, &'static str) {
    match kind {
        BridgeKind::Girder => (
            tr("Girder"),
            tr(
                "A concrete deck on concrete girders and columns about 16 m apart: creeks, ravines, \
                 overpasses.",
            ),
        ),
        BridgeKind::SteelGirder => (
            tr("Steel girder"),
            tr(
                "A concrete deck on deep steel girders and hammerhead piers about 25 m apart: \
                 highway overpasses and interchanges.",
            ),
        ),
        BridgeKind::Arch => (
            tr("Stone arch"),
            tr("Stone arches with stone walls up to the road: an old country bridge or a culvert."),
        ),
        BridgeKind::Truss => (
            tr("Truss"),
            tr("A steel truss each side of the deck, over spans up to about 55 m."),
        ),
        BridgeKind::Suspension => (
            tr("Suspension"),
            tr(
                "Two towers carrying cables the deck hangs from: a landmark over a river or a canyon.",
            ),
        ),
        BridgeKind::Viaduct => (
            tr("Viaduct"),
            tr("A concrete box deck on tall single columns: a long road high over a valley."),
        ),
        BridgeKind::Pilings => (
            tr("Timber piles"),
            tr(
                "Round timber piles in pairs about 2.4 m apart under timber beams: a boardwalk \
                 over a marsh or a footbridge. A boardwalk's girder bridges are built this way.",
            ),
        ),
    }
}

/// A tunnel kind's name and what it is, as the Roads panel shows them.
pub(crate) fn tunnel_label(kind: TunnelKind) -> (&'static str, &'static str) {
    match kind {
        TunnelKind::Mountain => (
            tr("Mountain"),
            tr("A round-topped bore through a hill, lined in concrete, with stone wing walls."),
        ),
        TunnelKind::Box => (
            tr("Box"),
            tr("A square concrete box: an underpass under a road, a railway or a city block."),
        ),
    }
}

/// The rows of the next road's options a road is mostly picked by: what
/// it's made of, how wide, its lanes and sidewalks and how worn it looks.
/// Each has ↺ while it differs from the kind's own (`RoadOptions::of`).
fn road_options(ui: &mut egui::Ui, options: &mut RoadOptions, start: &RoadOptions) {
    settings_grid(ui, "road options", 6.0).show(ui, |ui| {
        look_options(ui, options, start);
        setting(
            ui,
            tr("Width"),
            "Width",
            tr("How wide the road itself is, curb to curb."),
            &mut options.width,
            &start.width,
        );
        ui.horizontal(|ui| {
            length_box(ui, &mut options.width, 1.0, 200.0);
            real_size(ui, options.width);
        });
        ui.end_row();
        if options.paved() && options.for_traffic() {
            setting(
                ui,
                tr("Lanes each way"),
                "LanesEachWay",
                tr("How many lanes go each way, with lines between them."),
                &mut options.lanes,
                &start.lanes,
            );
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(options.lanes > 1, egui::Button::new("−"))
                    .on_hover_text(tr("One lane fewer each way."))
                    .clicked()
                {
                    options.lanes -= 1;
                }
                ui.label(options.lanes.to_string());
                if ui
                    .add_enabled(options.lanes < 8, egui::Button::new("+"))
                    .on_hover_text(tr("One lane more each way."))
                    .clicked()
                {
                    options.lanes += 1;
                }
            });
            ui.end_row();
            setting(
                ui,
                tr("Sidewalks"),
                "SidewalkWidth",
                tr("How wide the sidewalk beyond each curb is. 0 for none."),
                &mut options.sidewalk,
                &start.sidewalk,
            );
            length_box(ui, &mut options.sidewalk, 0.0, 40.0);
            ui.end_row();
            // Here, not under More options: the town block walk looked for
            // a crosswalk and found none ("Zebra crossings", folded).
            setting(
                ui,
                tr("Crosswalks"),
                "Crosswalks",
                tr("Paint a zebra crossing where this road meets a bigger one."),
                &mut options.crosswalks,
                &start.crosswalks,
            );
            crate::widgets::toggle(ui, &mut options.crosswalks);
            ui.end_row();
            // A lane at each curb to park in, the road widened by both so
            // its travel lanes keep their width (the town block walk,
            // 2026-12-30, found none).
            let had = options.parking_lanes;
            setting(
                ui,
                tr("Parking lanes"),
                "ParkingLanes",
                tr(
                    "A 2.4 m lane along each curb where cars park, its spaces marked. Turning \
                     it on widens the road by both lanes.",
                ),
                &mut options.parking_lanes,
                &start.parking_lanes,
            );
            crate::widgets::toggle(ui, &mut options.parking_lanes);
            ui.end_row();
            if options.parking_lanes != had {
                options.width = parking_width(options.width, options.parking_lanes);
            }
        }
        if options.rail() {
            track_options(ui, options, start);
            return;
        }
        let mut worn = (options.wear, options.tire_wear);
        setting(
            ui,
            tr("Condition"),
            "Wear, TireWear",
            tr(
                "How old and worn it looks, in one choice: sets Wear and Tire wear below, \
                     and with them its mix of cracks, repairs and stains.",
            ),
            &mut worn,
            &(start.wear, start.tire_wear),
        );
        (options.wear, options.tire_wear) = worn;
        condition_choice(ui, options);
    });
}

/// The rest of the next road's options, under More options: its lines,
/// curbs and what lies beside its sidewalks, its crossings, junctions and
/// bike lanes, a boardwalk's edges, whether it follows the ground and its
/// wear set by hand.
fn more_road_options(ui: &mut egui::Ui, options: &mut RoadOptions, start: &RoadOptions) {
    settings_grid(ui, "road more options", 6.0).show(ui, |ui| {
        if options.paved() && options.for_traffic() {
            line_options(ui, options, start);
            setting(
                ui,
                tr("Curbs"),
                "Curbs",
                tr("A concrete curb and gutter along each edge."),
                &mut options.curbs,
                &start.curbs,
            );
            crate::widgets::toggle(ui, &mut options.curbs);
            ui.end_row();
            if options.sidewalk > 0.0 {
                walk_options(ui, options, start);
            }
            setting(
                ui,
                tr("Stop lines"),
                "StopLines",
                tr("Paint a stop line across its lanes where it stops at a junction."),
                &mut options.stop_lines,
                &start.stop_lines,
            );
            crate::widgets::toggle(ui, &mut options.stop_lines);
            ui.end_row();
            junction_options(ui, options, start);
            bike_options(ui, options, start);
        }
        if options.surface == Surface::Planks {
            boardwalk_options(ui, options, start);
        }
        if options.walked() {
            setting(
                ui,
                tr("Steps on steep parts"),
                "HillSteps",
                tr(
                    "Lay steps where the path climbs steeper than about 1 in 7. Turn it off for \
                     a path for bikes or wheelchairs, which keeps its slope.",
                ),
                &mut options.hill_steps,
                &start.hill_steps,
            );
            crate::widgets::toggle(ui, &mut options.hill_steps);
            ui.end_row();
        }
        if options.surface == Surface::None
            && !options.curbs
            && !options.wheel_tracks
            && !options.rail()
        {
            edging_options(ui, options, start);
        }
        setting(
            ui,
            tr("Follow the ground"),
            "FollowGround",
            tr("Lie on the hills, rather than run straight between its points."),
            &mut options.follow_ground,
            &start.follow_ground,
        );
        crate::widgets::toggle(ui, &mut options.follow_ground);
        ui.end_row();
        // A railway's age is its rails' rust, a row of its own.
        if options.rail() {
            return;
        }
        setting(
            ui,
            tr("Wear"),
            "Wear",
            tr(
                "How worn it looks: cracks, patches and stains on asphalt, gravel and leaves \
                     against curbs, a worn dirt line down a trail. 0% for none.",
            ),
            &mut options.wear,
            &start.wear,
        );
        percent_box(ui, "road wear", &mut options.wear, 0.0, start.wear);
        ui.end_row();
        setting(
            ui,
            tr("Tire wear"),
            "TireWear",
            tr(
                "How much of that wear is from tires: worn wheel paths down the lanes and \
                     skid marks. 0% for none, 100% for a busy road.",
            ),
            &mut options.tire_wear,
            &start.tire_wear,
        );
        percent_box(
            ui,
            "tire wear",
            &mut options.tire_wear,
            0.0,
            start.tire_wear,
        );
        ui.end_row();
    });
}

/// The row for what the road is made of: its surface, or for a path
/// painted into the ground, which ground (a railway's track has rows of
/// its own). A paved kind stays paved and a painted one painted: the rest
/// of its settings are made for that.
fn look_options(ui: &mut egui::Ui, options: &mut RoadOptions, start: &RoadOptions) {
    if options.rail() {
        return;
    }
    if options.paved() {
        setting(
            ui,
            tr("Surface"),
            "Surface",
            tr("What the road is laid in."),
            &mut options.surface,
            &start.surface,
        );
        choices_cell(
            ui,
            &mut options.surface,
            &[
                (
                    Surface::Asphalt,
                    tr("Asphalt"),
                    tr("Asphalt, like a road or a street."),
                ),
                (
                    Surface::Concrete,
                    tr("Concrete"),
                    tr("Concrete slabs, like an alley or a path."),
                ),
                (
                    Surface::Cobblestone,
                    tr("Cobblestone"),
                    tr("Stone setts in rows across it, like an old town street."),
                ),
                (
                    Surface::Planks,
                    tr("Boards"),
                    tr("Wooden boards laid across it, like a boardwalk (Planks in scripts)."),
                ),
            ],
        );
    } else {
        setting(
            ui,
            tr("Ground"),
            "Layer",
            tr("Which ground it's painted into the terrain with."),
            &mut options.layer,
            &start.layer,
        );
        if options.walked() {
            ground_choices(ui, &mut options.layer);
        } else {
            let mut dirt = options.layer == "Dirt";
            wrapped_in_cell(ui, |ui| {
                balanced_choices(
                    ui,
                    &mut dirt,
                    &[
                        (
                            false,
                            tr("Gravel"),
                            tr("Loose gravel, like a footpath or a back road."),
                        ),
                        (
                            true,
                            tr("Dirt"),
                            tr("Bare dirt, like a trail or a farm track."),
                        ),
                    ],
                );
            });
            options.layer = if dirt { "Dirt" } else { "Gravel" }.to_owned();
        }
        ui.end_row();
        if options.for_traffic() {
            setting(
                ui,
                tr("Wheel tracks"),
                "WheelTracks",
                tr(
                    "Two ruts worn where the wheels run, with a strip of grass left between \
                     them, like a farm track. Apply wears them into the ground.",
                ),
                &mut options.wheel_tracks,
                &start.wheel_tracks,
            );
            crate::widgets::toggle(ui, &mut options.wheel_tracks);
            ui.end_row();
        }
    }
}

/// The rows for what a paved road is painted with: its centre line and
/// its colour, its edge lines and the lines changed one by one.
fn line_options(ui: &mut egui::Ui, options: &mut RoadOptions, start: &RoadOptions) {
    setting(
        ui,
        tr("Center line"),
        "CenterLine",
        tr(
            "The paint down the middle. With two or more lanes each way a dashed line is \
             painted double and solid, as a road that wide is marked.",
        ),
        &mut options.center_line,
        &start.center_line,
    );
    wrapped_in_cell(ui, |ui| {
        balanced_choices(
            ui,
            &mut options.center_line,
            &[
                (Line::None, tr("None"), tr("No paint down the middle.")),
                (
                    Line::Dashed,
                    tr("Dashed"),
                    tr("A dashed line traffic may cross to pass."),
                ),
                (Line::Solid, tr("Solid"), tr("One solid line.")),
                (
                    Line::DoubleSolid,
                    tr("Double"),
                    tr("Two solid lines: no passing (DoubleSolid in scripts)."),
                ),
            ],
        );
    });
    ui.end_row();
    if options.center_line != Line::None {
        setting(
            ui,
            tr("Line color"),
            "CenterLineColor",
            tr("The center line's color."),
            &mut options.line_color,
            &start.line_color,
        );
        let mut white = options.line_color == WHITE_LINE;
        let was = white;
        wrapped_in_cell(ui, |ui| {
            balanced_choices(
                ui,
                &mut white,
                &[
                    (false, tr("Yellow"), tr("Yellow, as in North America.")),
                    (
                        true,
                        tr("White"),
                        tr("White, as in Europe and most of the world."),
                    ),
                ],
            );
        });
        if white != was {
            options.line_color = if white { WHITE_LINE } else { YELLOW_LINE };
        }
        ui.end_row();
    }
    setting(
        ui,
        tr("Edge lines"),
        "EdgeLines",
        tr("A white line painted along each edge."),
        &mut options.edge_lines,
        &start.edge_lines,
    );
    crate::widgets::toggle(ui, &mut options.edge_lines);
    ui.end_row();
    changed_lines(ui, options, start);
}

/// The whole-line changes (`LineMarkings`) the options carry, when they
/// carry any: how many, with a button to draw with the kind's own lines.
fn changed_lines(ui: &mut egui::Ui, options: &mut RoadOptions, start: &RoadOptions) {
    let marks = lane_lines::parse(&options.line_markings);
    if marks.is_empty() {
        return;
    }
    setting(
        ui,
        tr("Changed lines"),
        "LineMarkings",
        tr(
            "Lines changed one by one with the lane line tool, on the road these options came \
            from. Roads drawn with these options get the same lines.",
        ),
        &mut options.line_markings,
        &start.line_markings,
    );
    ui.horizontal(|ui| {
        let count = marks.len();
        ui.label(match count {
            1 => tr("1 line").to_owned(),
            _ => tr_args("{count} lines", &[("count", &count)]),
        })
        .on_hover_text(&options.line_markings);
        if ui
            .button(tr("Clear"))
            .tip(tr("Paint every line as the kind does."))
            .clicked()
        {
            options.line_markings.clear();
        }
    });
    ui.end_row();
}

/// Only the changes to whole lines in the `LineMarkings` text `text`.
pub(super) fn whole_lines(text: &str) -> String {
    let marks: Vec<_> = lane_lines::parse(text)
        .into_iter()
        .filter(|mark| mark.is_whole())
        .collect();
    lane_lines::write(&marks)
}

/// The rows for a boardwalk: its railing, its posts' spacing and the gap
/// between its boards.
/// The rows for a railway's track: how many tracks, how far apart, what
/// the ties are and how rusty the rails are.
fn track_options(ui: &mut egui::Ui, options: &mut RoadOptions, start: &RoadOptions) {
    setting(
        ui,
        tr("Tracks"),
        "Tracks",
        tr("How many tracks lie side by side in the one ballast bed."),
        &mut options.tracks,
        &start.tracks,
    );
    ui.horizontal(|ui| {
        if ui
            .add_enabled(options.tracks > 1, egui::Button::new("−"))
            .on_hover_text(tr("One track fewer."))
            .clicked()
        {
            options.tracks -= 1;
        }
        ui.label(options.tracks.to_string());
        if ui
            .add_enabled(options.tracks < 4, egui::Button::new("+"))
            .on_hover_text(tr("One track more."))
            .clicked()
        {
            options.tracks += 1;
        }
    });
    ui.end_row();
    if options.tracks > 1 {
        setting(
            ui,
            tr("Track spacing"),
            "TrackSpacing",
            tr("How far apart the middles of two tracks side by side are: 4.1 m on a main line."),
            &mut options.track_spacing,
            &start.track_spacing,
        );
        ui.horizontal(|ui| {
            length_box(
                ui,
                &mut options.track_spacing,
                rail::TIGHTEST_SPACING,
                100.0,
            );
            real_size(ui, options.track_spacing);
        });
        ui.end_row();
    }
    setting(
        ui,
        tr("Ties"),
        "Ties",
        tr("What the rails are laid on, across the track."),
        &mut options.ties,
        &start.ties,
    );
    wrapped_in_cell(ui, |ui| {
        balanced_choices(
            ui,
            &mut options.ties,
            &[
                (
                    Ties::Concrete,
                    tr("Concrete"),
                    tr("Precast concrete ties with the rails clipped down: a main line's."),
                ),
                (
                    Ties::Wood,
                    tr("Wood"),
                    tr("Dark wooden ties with the rails spiked down: a branch line's or a yard's."),
                ),
            ],
        );
    });
    ui.end_row();
    setting(
        ui,
        tr("Rust"),
        "RailRust",
        tr("How rusty the rails are: 0% for a busy line, 100% for one no train has used in years."),
        &mut options.rail_rust,
        &start.rail_rust,
    );
    let mut percent = (options.rail_rust * 100.0).round() as i32;
    let own = (start.rail_rust * 100.0).round() as i32;
    let size = vec2(COMPACT_BOX, ui.spacing().interact_size.y);
    let changed = ui
        .allocate_ui(size, |ui| {
            ui.set_max_width(COMPACT_BOX);
            axcenity_editor_kit::numeric::scrub(
                ui,
                "rail rust",
                &mut percent,
                0..=100,
                "%",
                Some(own),
            )
            .changed()
        })
        .inner;
    if changed {
        options.rail_rust = (f64::from(percent) / 100.0).clamp(0.0, 1.0);
    }
    ui.end_row();
    setting(
        ui,
        tr("Line speed"),
        "LineSpeed",
        tr(
            "The speed trains run at, in km/h: curves lean them in for it, and a faster line can't curve as tightly.",
        ),
        &mut options.line_speed,
        &start.line_speed,
    );
    let mut speed = options.line_speed.round() as i32;
    let own = start.line_speed.round() as i32;
    let changed = ui
        .allocate_ui(size, |ui| {
            ui.set_max_width(COMPACT_BOX);
            axcenity_editor_kit::numeric::scrub(
                ui,
                "line speed",
                &mut speed,
                0..=300,
                " km/h",
                Some(own),
            )
            .changed()
        })
        .inner;
    if changed {
        options.line_speed = f64::from(speed.clamp(0, 300));
    }
    ui.end_row();
    setting(
        ui,
        tr("Buffer stops"),
        "BufferStops",
        tr(
            "A buffer stop at each end of the track. Turn it off for track that runs on past the edge of the map.",
        ),
        &mut options.buffer_stops,
        &start.buffer_stops,
    );
    ui.checkbox(&mut options.buffer_stops, "");
    ui.end_row();
    station_options(ui, options, start);
}

/// A railway's station: which sides its platforms stand on, how long
/// they are, where along the line and its name.
fn station_options(ui: &mut egui::Ui, options: &mut RoadOptions, start: &RoadOptions) {
    setting(
        ui,
        tr("Station"),
        "Platforms",
        tr("Platforms beside the track for trains to stop at, on one side or both."),
        &mut options.platforms,
        &start.platforms,
    );
    choices_cell(
        ui,
        &mut options.platforms,
        &[
            (Platforms::None, tr("None"), tr("No station on this track.")),
            (
                Platforms::Right,
                tr("Right"),
                tr("A platform on the right, seen from where the track starts."),
            ),
            (
                Platforms::Left,
                tr("Left"),
                tr("A platform on the left, seen from where the track starts."),
            ),
            (
                Platforms::Both,
                tr("Both"),
                tr("A platform on each side of the tracks."),
            ),
        ],
    );
    if options.platforms == Platforms::None {
        return;
    }
    setting(
        ui,
        tr("Platform length"),
        "PlatformLength",
        tr(
            "How long the platforms are, ramps and all: 100 m takes a train of four or five coaches.",
        ),
        &mut options.platform_length,
        &start.platform_length,
    );
    ui.horizontal(|ui| {
        length_box(
            ui,
            &mut options.platform_length,
            rail::SHORTEST_PLATFORM,
            2000.0,
        );
        real_size(ui, options.platform_length);
    });
    ui.end_row();
    setting(
        ui,
        tr("Where along"),
        "PlatformAt",
        tr("Where along the track the middle of the station is: 0% at its start, 100% at its end."),
        &mut options.platform_at,
        &start.platform_at,
    );
    let mut percent = (options.platform_at * 100.0).round() as i32;
    let size = vec2(COMPACT_BOX, ui.spacing().interact_size.y);
    let changed = ui
        .allocate_ui(size, |ui| {
            ui.set_max_width(COMPACT_BOX);
            axcenity_editor_kit::numeric::scrub(
                ui,
                "station along",
                &mut percent,
                0..=100,
                "%",
                Some(50),
            )
            .changed()
        })
        .inner;
    if changed {
        options.platform_at = (f64::from(percent) / 100.0).clamp(0.0, 1.0);
    }
    ui.end_row();
    setting(
        ui,
        tr("Station type"),
        "StationStyle",
        tr("A main-line station on the surface, or a metro's underground or up on a viaduct."),
        &mut options.station_style,
        &start.station_style,
    );
    choices_cell(
        ui,
        &mut options.station_style,
        &[
            (
                StationStyle::Surface,
                tr("Surface"),
                tr("Brick platforms with ramps at their ends, lamps, benches and a canopy."),
            ),
            (
                StationStyle::Underground,
                tr("Underground"),
                tr(
                    "A metro station under a coffered concrete vault lit from below, with escalators at one end.",
                ),
            ),
            (
                StationStyle::Elevated,
                tr("Elevated"),
                tr("A metro station up on a viaduct."),
            ),
        ],
    );
    setting(
        ui,
        tr("Canopy"),
        "PlatformCanopy",
        tr("The roof over the middle of each platform 40 m or longer."),
        &mut options.platform_canopy,
        &start.platform_canopy,
    );
    choices_cell(
        ui,
        &mut options.platform_canopy,
        &[
            (
                Canopy::None,
                tr("None"),
                tr("No canopy: a waiting shelter stands on each platform instead."),
            ),
            (
                Canopy::Modern,
                tr("Modern"),
                tr(
                    "Steel columns and arms under a profiled steel roof, with a deep fascia and light battens.",
                ),
            ),
            (
                Canopy::Traditional,
                tr("Traditional"),
                tr(
                    "Cast-iron columns and brackets under a slate roof, with a valance of pointed boards and hanging lanterns.",
                ),
            ),
        ],
    );
    setting(
        ui,
        tr("Station name"),
        "StationName",
        tr("The name on the station's boards. Leave it empty for none."),
        &mut options.station_name,
        &start.station_name,
    );
    ui.add(
        egui::TextEdit::singleline(&mut options.station_name)
            .desired_width(COMPACT_BOX * 2.0)
            .char_limit(40),
    );
    ui.end_row();
}

/// What holds a painted path's edges: none, steel, timber or concrete.
/// The grounds a path people walk is painted with: its `Layer`, one of the
/// built-in path layers (the editor adds it to the terrain).
fn ground_choices(ui: &mut egui::Ui, layer: &mut String) {
    wrapped_in_cell(ui, |ui| {
        for (name, label, tip) in [
            (
                "Path Gravel",
                tr("Gravel"),
                tr("Grey angular gravel, its stones 5 to 20 mm, like a park's path."),
            ),
            (
                "Gravel",
                tr("Sandy gravel"),
                tr("Fine sandy gravel, like a farm road or an older path."),
            ),
            (
                "Packed Earth",
                tr("Packed earth"),
                tr("Firm trodden earth, like a garden or a woodland path."),
            ),
            (
                "Bark Mulch",
                tr("Bark"),
                tr("Bark mulch, dark wood chips, like a woodland or play area path."),
            ),
            (
                "Dirt",
                tr("Dirt"),
                tr("Bare dirt with stones, like a trail."),
            ),
        ] {
            let on = layer.eq_ignore_ascii_case(name);
            if ui.selectable_label(on, label).tip(tip).clicked() && !on {
                *layer = name.to_owned();
            }
        }
    });
}

fn edging_options(ui: &mut egui::Ui, options: &mut RoadOptions, start: &RoadOptions) {
    setting(
        ui,
        tr("Edging"),
        "PathEdging",
        tr("What holds the path's edges crisp against the grass beside it."),
        &mut options.edging,
        &start.edging,
    );
    wrapped_in_cell(ui, |ui| {
        for (kind, name, tip) in [
            (Edging::None, tr("None"), tr("The path's own soft edge.")),
            (
                Edging::Steel,
                tr("Steel"),
                tr("A thin weathering steel strip, just showing."),
            ),
            (
                Edging::Timber,
                tr("Timber"),
                tr("A treated board on edge, as along a park's gravel path."),
            ),
            (
                Edging::Concrete,
                tr("Concrete"),
                tr("A row of rounded precast concrete edgings."),
            ),
        ] {
            ui.selectable_value(&mut options.edging, kind, name)
                .tip(tip);
        }
    });
    ui.end_row();
}

fn boardwalk_options(ui: &mut egui::Ui, options: &mut RoadOptions, start: &RoadOptions) {
    setting(
        ui,
        tr("Edges"),
        "BoardwalkRailing",
        tr("What stands along each edge of the boardwalk."),
        &mut options.railing,
        &start.railing,
    );
    wrapped_in_cell(ui, |ui| {
        for (kind, name, tip) in [
            (Railing::None, tr("None"), tr("Bare edges.")),
            (
                Railing::Posts,
                tr("Posts"),
                tr("Low posts over a board on edge that stops wheels."),
            ),
            (
                Railing::Railing,
                tr("Railing"),
                tr("A railing 1.07 m high: posts, a cap rail and two rails between."),
            ),
        ] {
            ui.selectable_value(&mut options.railing, kind, name)
                .tip(tip);
        }
    });
    ui.end_row();
    if options.railing != Railing::None {
        setting(
            ui,
            tr("Post spacing"),
            "RailingPostSpacing",
            tr("How far apart the posts stand. Each stretch starts and ends on a post."),
            &mut options.railing_posts,
            &start.railing_posts,
        );
        ui.horizontal(|ui| {
            length_box(ui, &mut options.railing_posts, 2.0, 60.0);
            real_size(ui, options.railing_posts);
        });
        ui.end_row();
    }
    setting(
        ui,
        tr("Gap between boards"),
        "PlankGap",
        tr("How wide the gaps between the boards are. 0 for boards laid tight."),
        &mut options.plank_gap,
        &start.plank_gap,
    );
    // In millimetres: a gap is too small to read in units or metres.
    let to_mm = |units: f64| (units * 350.0).round() as i32;
    let mut mm = to_mm(options.plank_gap);
    let own = to_mm(start.plank_gap);
    // As wide as the length boxes over it.
    let size = vec2(COMPACT_BOX, ui.spacing().interact_size.y);
    let changed = ui
        .allocate_ui(size, |ui| {
            ui.set_max_width(COMPACT_BOX);
            axcenity_editor_kit::numeric::scrub(ui, "plank gap", &mut mm, 0..=100, " mm", Some(own))
                .changed()
        })
        .inner;
    if changed {
        options.plank_gap = (f64::from(mm) / 350.0).clamp(0.0, 0.3);
    }
    ui.end_row();
}

/// Points across the panel's Wear box: about a length box's width.
const COMPACT_BOX: f32 = 96.0;

/// With lengths shown in units, `units` in metres after its box, faint,
/// so a size reads as a real one ("≈ 2.45 m").
fn real_size(ui: &mut egui::Ui, units: f64) {
    if lengths::shown() != axcenity_core::units::LengthUnit::Units {
        return;
    }
    let metres =
        axcenity_core::units::format_length(units, axcenity_core::units::LengthUnit::Metres);
    ui.label(
        egui::RichText::new(format!("≈ {metres}"))
            .small()
            .color(crate::theme::palette(ui.ctx()).text_weak),
    )
    .on_hover_text(tr("A unit is 0.35 m."));
}

/// The road's condition, read from its wear: picking one sets its wear and
/// tire wear.
fn condition_choice(ui: &mut egui::Ui, options: &mut RoadOptions) {
    use axcenity_procedural::wear_decals::Condition;
    let now = Condition::of(options.wear);
    let mut picked = now;
    // A click on the condition it's in still sets its Wear and Tire wear,
    // after either was changed by hand.
    let clicked = choices_cell(
        ui,
        &mut picked,
        &[
            (
                Condition::New,
                tr("New"),
                tr("Fresh asphalt: barely a stain."),
            ),
            (
                Condition::LightlyUsed,
                tr("Lightly used"),
                tr("A few years on: light wheel paths, stains, the odd crack, sealed."),
            ),
            (
                Condition::Aged,
                tr("Aged"),
                tr("Cracked along its wheel paths, joints and edges, patched here and there."),
            ),
            (
                Condition::Deteriorated,
                tr("Deteriorated"),
                tr("Left to crumble: crazed, potholed and cold-patched."),
            ),
        ],
    );
    if clicked {
        options.wear = picked.wear();
        options.tire_wear = picked.tire_wear();
    }
}

/// The rows for what lies beside a road's sidewalk: its planting strip,
/// tree grates and curb ramps.
fn walk_options(ui: &mut egui::Ui, options: &mut RoadOptions, start: &RoadOptions) {
    setting(
        ui,
        tr("Planting strip"),
        "Verge",
        tr(
            "A strip of grass, mulch or brick pavers between the curb and the sidewalk, \
            for trees, lamps and signs (0.9 to 1.8 m is usual). 0 for none.",
        ),
        &mut options.verge,
        &start.verge,
    );
    length_box(ui, &mut options.verge, 0.0, 20.0);
    ui.end_row();
    if options.verge > 0.0 {
        setting(
            ui,
            tr("Strip"),
            "VergeSurface",
            tr("What the planting strip is."),
            &mut options.verge_surface,
            &start.verge_surface,
        );
        wrapped_in_cell(ui, |ui| {
            for (kind, name, tip) in [
                (
                    VergeSurface::Grass,
                    tr("Grass"),
                    tr("The ground itself, raised to the curb's top."),
                ),
                (
                    VergeSurface::Mulch,
                    tr("Mulch"),
                    tr("Dark bark mulch, a little below the curb."),
                ),
                (
                    VergeSurface::Pavers,
                    tr("Pavers"),
                    tr("Brick pavers, level with the curb."),
                ),
            ] {
                ui.selectable_value(&mut options.verge_surface, kind, name)
                    .tip(tip);
            }
        });
        ui.end_row();
        setting(
            ui,
            tr("Trees"),
            "TreeGrateSpacing",
            tr(
                "Street trees in the planting strip, this far apart (9 to 12 m is usual), \
                kept clear of corners, curb ramps and street lights; in a paver strip each \
                stands in a cast iron grate. 0 for none.",
            ),
            &mut options.tree_grates,
            &start.tree_grates,
        );
        length_box(ui, &mut options.tree_grates, 0.0, 200.0);
        ui.end_row();
        if options.tree_grates > 0.0 {
            setting(
                ui,
                tr("Tree kind"),
                "StreetTree",
                tr("The kind of street tree, grown young and limbed up over the sidewalk."),
                &mut options.street_tree,
                &start.street_tree,
            );
            ui.horizontal_wrapped(|ui| {
                for kind in StreetTree::ALL {
                    ui.selectable_value(&mut options.street_tree, kind, tr(kind.name()));
                }
            });
            ui.end_row();
        }
        if options.verge_surface == VergeSurface::Pavers {
            if options.tree_grates > 0.0 {
                setting(
                    ui,
                    tr("Grate shape"),
                    "TreeGrateShape",
                    tr("The shape of the tree grates."),
                    &mut options.grate_shape,
                    &start.grate_shape,
                );
                wrapped_in_cell(ui, |ui| {
                    for (kind, name, tip) in [
                        (
                            GrateShape::Square,
                            tr("Square"),
                            tr("Square rings of bars round the trunk."),
                        ),
                        (
                            GrateShape::Round,
                            tr("Round"),
                            tr("Round rings of bars in a round frame, pavers laid round it."),
                        ),
                    ] {
                        ui.selectable_value(&mut options.grate_shape, kind, name)
                            .tip(tip);
                    }
                });
                ui.end_row();
            }
            setting(
                ui,
                tr("Benches"),
                "StripBenches",
                tr(
                    "Benches in the paver strip, facing the sidewalk, between every few trees \
                    (a strip 1.2 m or wider).",
                ),
                &mut options.strip_benches,
                &start.strip_benches,
            );
            crate::widgets::toggle(ui, &mut options.strip_benches);
            ui.end_row();
        }
    }
    if options.curbs {
        setting(
            ui,
            tr("Curb ramps"),
            "CurbRamps",
            tr(
                "At each corner where two curbed roads meet, a ramp down to the street \
                with a yellow pad of bumps a cane or a foot can feel.",
            ),
            &mut options.curb_ramps,
            &start.curb_ramps,
        );
        crate::widgets::toggle(ui, &mut options.curb_ramps);
        ui.end_row();
    }
}

/// What a road puts up where it meets a bigger one
/// (`Enum.TerrainPathJunctionControl`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum JunctionControl {
    #[default]
    None,
    Yield,
    Stop,
    AllWayStop,
    Signals,
}

impl JunctionControl {
    const ALL: [JunctionControl; 5] = [
        JunctionControl::None,
        JunctionControl::Yield,
        JunctionControl::Stop,
        JunctionControl::AllWayStop,
        JunctionControl::Signals,
    ];

    fn name(self) -> &'static str {
        match self {
            JunctionControl::None => "None",
            JunctionControl::Yield => "Yield",
            JunctionControl::Stop => "Stop",
            JunctionControl::AllWayStop => "AllWayStop",
            JunctionControl::Signals => "Signals",
        }
    }

    fn from_name(name: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|kind| kind.name() == name)
            .unwrap_or_default()
    }
}

/// The row for what a road puts up at its junctions.
fn junction_options(ui: &mut egui::Ui, options: &mut RoadOptions, start: &RoadOptions) {
    setting(
        ui,
        tr("At junctions"),
        "JunctionControl",
        tr("What stands where this road meets a bigger one. \
            A junction gets the more of what its two roads ask for."),
        &mut options.junctions,
        &start.junctions,
    );
    let tips: Vec<(JunctionControl, &str, String)> = [
        (
            JunctionControl::None,
            tr("Nothing"),
            tr("No signs or signals."),
        ),
        (
            JunctionControl::Yield,
            tr("Yield"),
            tr("A YIELD sign at each corner where this road gives way."),
        ),
        (
            JunctionControl::Stop,
            tr("Stop"),
            tr("A STOP sign at each corner where this road gives way."),
        ),
        (
            JunctionControl::AllWayStop,
            tr("All-way stop"),
            tr("STOP signs with ALL WAY plaques on every way in, the bigger road's too."),
        ),
        (
            JunctionControl::Signals,
            tr("Signals"),
            tr("A mast arm traffic signal over every way in. The two roads take turns."),
        ),
    ]
    .into_iter()
    .map(|(kind, name, tip)| (kind, name, scripted(tip, "JunctionControl")))
    .collect();
    let choices: Vec<(JunctionControl, &str, &str)> = tips
        .iter()
        .map(|(kind, name, tip)| (*kind, *name, tip.as_str()))
        .collect();
    choices_cell(ui, &mut options.junctions, &choices);
}

/// The rows for a road's bike lanes, widening the road to fit them.
fn bike_options(ui: &mut egui::Ui, options: &mut RoadOptions, start: &RoadOptions) {
    setting(
        ui,
        tr("Bike lanes"),
        "BikeLanes",
        tr(
            "A 1.5 m bike lane along each edge, with a bicycle symbol and an arrow. \
            The road widens to keep each lane for cars at least 3 m.",
        ),
        &mut options.bike_lanes,
        &start.bike_lanes,
    );
    let choices = [
        (BikeLane::None, tr("None"), tr("No bike lanes.")),
        (
            BikeLane::Painted,
            tr("Painted"),
            tr("Behind a solid white line."),
        ),
        (
            BikeLane::Buffered,
            tr("Buffered"),
            tr("Behind a striped 600 mm buffer between two lines."),
        ),
    ];
    // Beside its name when the three fit there, else on one row of their
    // own under it.
    let room = panel_right(ui) - ui.cursor().left();
    if choices_width(ui, &choices) <= room {
        wrapped_in_cell(ui, |ui| {
            balanced_choices(ui, &mut options.bike_lanes, &choices)
        });
        ui.end_row();
    } else {
        ui.end_row();
        full_width_row(ui, |ui| {
            balanced_choices(ui, &mut options.bike_lanes, &choices);
        });
        ui.end_row();
    }
    if options.bike_lanes == BikeLane::None {
        return;
    }
    setting(
        ui,
        tr("Green lanes"),
        "BikeLaneGreen",
        tr("Paint the bike lanes green."),
        &mut options.bike_lane_green,
        &start.bike_lane_green,
    );
    crate::widgets::toggle(ui, &mut options.bike_lane_green);
    ui.end_row();
    setting(
        ui,
        tr("Through junctions"),
        "BikeLaneJunctions",
        tr(
            "Carry the bike lanes on through junctions as dotted lines, with dashes of green when they're green, where cars cross them.",
        ),
        &mut options.bike_lane_junctions,
        &start.bike_lane_junctions,
    );
    crate::widgets::toggle(ui, &mut options.bike_lane_junctions);
    ui.end_row();
    if options.bike_lanes == BikeLane::Buffered {
        setting(
            ui,
            tr("Separators"),
            "BikeLaneSeparator",
            tr(
                "What stands down the buffer to keep cars out of the bike lane. \
                They stop short of each junction so turning cars can cross.",
            ),
            &mut options.bike_separator,
            &start.bike_separator,
        );
        wrapped_in_cell(ui, |ui| {
            for (kind, name, tip) in [
                (Separator::None, tr("None"), tr("Paint only.")),
                (
                    Separator::FlexPosts,
                    tr("Flex posts"),
                    tr("White posts that bend when hit, every 6 m."),
                ),
                (
                    Separator::Armadillos,
                    tr("Armadillos"),
                    tr("Low rubber humps with reflective ends, every 2.4 m."),
                ),
                (
                    Separator::CurbBlocks,
                    tr("Curb blocks"),
                    tr("Concrete blocks 1.8 m long and 150 mm high, with gaps between."),
                ),
            ] {
                ui.selectable_value(&mut options.bike_separator, kind, name)
                    .tip(tip);
            }
        });
        ui.end_row();
    }
    let edge_lines = options
        .kind
        .properties()
        .iter()
        .any(|(name, value)| *name == "EdgeLines" && *value == Value::Bool(true));
    let least = bikeways::width_for(
        options.lanes,
        options.curbs,
        edge_lines,
        options.median,
        options.bike_lanes,
    );
    options.width = options.width.max(f64::from(least));
}

const BARRIERS: [Barrier; 8] = [
    Barrier::None,
    Barrier::Guardrail,
    Barrier::ThrieBeam,
    Barrier::ConcreteBarrier,
    Barrier::FShape,
    Barrier::ConstantSlope,
    Barrier::Cable,
    Barrier::WaterFilled,
];
const LIGHTS: [Lights; 4] = [Lights::None, Lights::Arm, Lights::Lantern, Lights::HighMast];
const DELINEATORS: [Delineators; 4] = [
    Delineators::None,
    Delineators::WhitePosts,
    Delineators::YellowPosts,
    Delineators::SnowPoles,
];
const SIDES: [Sides; 4] = [Sides::Both, Sides::Right, Sides::Left, Sides::Staggered];
const POLES: [Poles; 3] = [Poles::None, Poles::Wood, Poles::Concrete];

/// The names scripts and saved files use (`Enum.TerrainPathUtilityPoles`).
fn poles_name(poles: Poles) -> &'static str {
    match poles {
        Poles::None => "None",
        Poles::Wood => "Wood",
        Poles::Concrete => "Concrete",
    }
}

/// The names scripts and saved files use (`Enum.TerrainPathBarrier`, …).
fn barrier_name(barrier: Barrier) -> &'static str {
    match barrier {
        Barrier::None => "None",
        Barrier::Guardrail => "Guardrail",
        Barrier::ConcreteBarrier => "ConcreteBarrier",
        Barrier::ThrieBeam => "ThrieBeam",
        Barrier::FShape => "FShape",
        Barrier::ConstantSlope => "ConstantSlope",
        Barrier::Cable => "Cable",
        Barrier::WaterFilled => "WaterFilled",
    }
}

fn ends_name(ends: Ends) -> &'static str {
    match ends {
        Ends::TurnedDown => "TurnedDown",
        Ends::ExtruderHead => "ExtruderHead",
        Ends::Rounded => "Rounded",
    }
}

fn cushions_name(cushions: Cushions) -> &'static str {
    match cushions {
        Cushions::None => "None",
        Cushions::SandBarrels => "SandBarrels",
        Cushions::CrashCushion => "CrashCushion",
    }
}

fn lights_name(lights: Lights) -> &'static str {
    match lights {
        Lights::None => "None",
        Lights::Arm => "Arm",
        Lights::Lantern => "Lantern",
        Lights::HighMast => "HighMast",
    }
}

fn delineators_name(delineators: Delineators) -> &'static str {
    match delineators {
        Delineators::None => "None",
        Delineators::WhitePosts => "WhitePosts",
        Delineators::YellowPosts => "YellowPosts",
        Delineators::SnowPoles => "SnowPoles",
    }
}

fn sides_name(sides: Sides) -> &'static str {
    match sides {
        Sides::Both => "Both",
        Sides::Right => "Right",
        Sides::Left => "Left",
        Sides::Staggered => "Staggered",
    }
}

/// A centre line's yellow (every built-in kind's) and white.
pub(crate) const YELLOW_LINE: Color3 = Color3::new(0.93, 0.74, 0.12);
pub(crate) const WHITE_LINE: Color3 = Color3::new(0.94, 0.94, 0.92);

/// `surface`'s name in scripts (`Enum.TerrainPathSurface`).
pub(crate) fn surface_name(surface: Surface) -> &'static str {
    match surface {
        Surface::None => "None",
        Surface::Asphalt => "Asphalt",
        Surface::Concrete => "Concrete",
        Surface::Cobblestone => "Cobblestone",
        Surface::Planks => "Planks",
        Surface::Track => "Track",
    }
}

/// `line`'s name in scripts (`Enum.TerrainPathLine`).
fn line_name(line: Line) -> &'static str {
    match line {
        Line::None => "None",
        Line::Dashed => "Dashed",
        Line::Solid => "Solid",
        Line::DoubleSolid => "DoubleSolid",
    }
}

fn enum_value(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// What stands along the next road's edges: a barrier, a barrier down
/// the middle, streetlights and retaining walls.
fn roadside_options(ui: &mut egui::Ui, options: &mut RoadOptions, start: &RoadOptions) {
    crate::widgets::section_label(ui, tr("Roadside"));
    // A path people walk has no barrier or edge posts, and no tall
    // poles: only lanterns and walls stand beside it.
    let traffic = options.for_traffic();
    if !traffic {
        options.barrier = Barrier::None;
        options.delineators = Delineators::None;
        options.gantries = Gantries::None;
        options.mileposts = Mileposts::None;
        if matches!(options.lights, Lights::Arm | Lights::HighMast) {
            options.lights = Lights::Lantern;
        }
    }
    if traffic {
        setting(
            ui,
            tr("Barrier"),
            "Barrier",
            tr("What keeps cars on the road along its edges."),
            &mut options.barrier,
            &start.barrier,
        );
        let barriers = [
            (Barrier::None, tr("None"), tr("No barrier along the edges.")),
            (
                Barrier::Guardrail,
                tr("Guardrail"),
                tr("A steel W-beam rail on posts, as along most roads (Guardrail in scripts)."),
            ),
            (
                Barrier::ThrieBeam,
                tr("Thrie beam"),
                tr(
                    "A taller steel rail with three ridges, for heavy vehicles and bridge approaches (ThrieBeam in scripts).",
                ),
            ),
            (
                Barrier::ConcreteBarrier,
                tr("Concrete"),
                tr(
                    "Precast concrete Jersey segments pinned together, their ends flaring away from the road, as on a highway (ConcreteBarrier in scripts).",
                ),
            ),
            (
                Barrier::FShape,
                tr("Tall F-shape"),
                tr(
                    "Taller precast concrete segments, 1.07 m, that hold trucks back, as on busy freeways (FShape in scripts).",
                ),
            ),
            (
                Barrier::ConstantSlope,
                tr("Single slope"),
                tr(
                    "A tall concrete wall cast in place, each face one smooth slope, as on newer freeways (ConstantSlope in scripts).",
                ),
            ),
            (
                Barrier::Cable,
                tr("Cable"),
                tr(
                    "Four steel wire ropes strung tight on thin posts, coming down to concrete anchors at the ends, as in wide medians (Cable in scripts).",
                ),
            ),
            (
                Barrier::WaterFilled,
                tr("Water-filled"),
                tr(
                    "Orange and white plastic segments filled with water, pinned and chained together, as round road works (WaterFilled in scripts).",
                ),
            ),
        ];
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for (barrier, name, tip) in barriers {
                let on = options.barrier == barrier;
                if prop_tile(ui, on, name, tip, |painter, rect| {
                    super::road_pictures::draw_barrier(painter, rect, barrier)
                })
                .clicked()
                {
                    options.barrier = barrier;
                }
            }
        });
    }
    ui.add_space(4.0);
    setting(
        ui,
        tr("Streetlights"),
        "StreetLights",
        tr("Lights along the road that shine at night."),
        &mut options.lights,
        &start.lights,
    );
    let lights = [
        (Lights::None, tr("None"), tr("No streetlights.")),
        (
            Lights::Arm,
            tr("Tall pole"),
            tr(
                "A cobra-head streetlight: a 9 m galvanized pole with an arm reaching over the road, as along highways and main roads (Arm in scripts).",
            ),
        ),
        (
            Lights::Lantern,
            tr("Lantern"),
            tr("A short post with a lantern on top, as on a town street or in a park."),
        ),
        (
            Lights::HighMast,
            tr("High mast"),
            tr(
                "A 30 m mast with a ring of floodlights, standing far apart to light a wide highway or an interchange (HighMast in scripts).",
            ),
        ),
    ];
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for (light, name, tip) in lights {
            if matches!(light, Lights::Arm | Lights::HighMast) && !traffic {
                continue;
            }
            let on = options.lights == light;
            if prop_tile(ui, on, name, tip, |painter, rect| {
                super::road_pictures::draw_light(painter, rect, light)
            })
            .clicked()
            {
                options.lights = light;
                // High masts light far more road each: stand them further
                // apart than streetlights.
                if light == Lights::HighMast {
                    options.light_spacing = options.light_spacing.max(HIGH_MAST_SPACING);
                }
            }
        }
    });
    utility_options(ui, options, start);
}

/// The Roadside rows under More options: which sides the barrier and the
/// streetlights stand on, how the barrier ends and what the lights stand
/// on, edge posts, sign gantries and mileposts, spacing, a middle barrier,
/// retaining walls and where the utility poles stand.
fn more_roadside_options(ui: &mut egui::Ui, options: &mut RoadOptions, start: &RoadOptions) {
    let traffic = options.for_traffic();
    if traffic {
        if options.barrier != Barrier::None {
            sides_row(
                ui,
                tr("Barrier sides"),
                "BarrierSides",
                &mut options.barrier_sides,
                start.barrier_sides,
                false,
            );
        }
        if matches!(options.barrier, Barrier::Guardrail | Barrier::ThrieBeam) {
            let ends = [
                (
                    Ends::TurnedDown,
                    tr("Turned down"),
                    tr(
                        "Each end curves down into a patch of bare soil, away from the road (TurnedDown in scripts).",
                    ),
                ),
                (
                    Ends::ExtruderHead,
                    tr("Crash head"),
                    tr(
                        "Each end has a steel crash head with a yellow and black striped face (ExtruderHead in scripts).",
                    ),
                ),
                (
                    Ends::Rounded,
                    tr("Rounded"),
                    tr(
                        "Each end curls back away from the road in a rounded steel end shoe (Rounded in scripts).",
                    ),
                ),
            ];
            ui.horizontal_wrapped(|ui| {
                setting(
                    ui,
                    tr("Ends"),
                    "BarrierEnds",
                    tr("How each run of rail ends."),
                    &mut options.barrier_ends,
                    &start.barrier_ends,
                );
                for (choice, name, tip) in ends {
                    ui.selectable_value(&mut options.barrier_ends, choice, name)
                        .tip(scripted(tip, "BarrierEnds"));
                }
            });
        }
    }
    if options.lights != Lights::None {
        sides_row(
            ui,
            tr("Streetlight sides"),
            "StreetLightSides",
            &mut options.light_sides,
            start.light_sides,
            true,
        );
    }
    if options.lights == Lights::Arm {
        let bases = [
            (
                LightBase::Cover,
                tr("Base cover"),
                tr(
                    "A tapered square cover hides the pole's base plate and its anchor bolts (Cover in scripts).",
                ),
            ),
            (
                LightBase::Plate,
                tr("Bolted plate"),
                tr(
                    "The pole's square base plate shows, bolted down to the concrete with four anchor bolts (Plate in scripts).",
                ),
            ),
        ];
        ui.horizontal_wrapped(|ui| {
            setting(
                ui,
                tr("Pole base"),
                "StreetLightBase",
                tr("What each streetlight pole stands on."),
                &mut options.light_base,
                &start.light_base,
            );
            for (choice, name, tip) in bases {
                ui.selectable_value(&mut options.light_base, choice, name)
                    .tip(scripted(tip, "StreetLightBase"));
            }
        });
    }
    if traffic {
        ui.add_space(4.0);
        delineator_options(ui, options, start);
        ui.add_space(4.0);
        fence_options(ui, options, start);
        if options.paved() {
            ui.add_space(4.0);
            gantry_options(ui, options, start);
            ui.add_space(4.0);
            milepost_options(ui, options, start);
        }
    }
    ui.add_space(4.0);
    settings_grid(ui, "road roadside", 6.0)
        .show(ui, |ui| {
            if options.lights != Lights::None {
                setting(
                    ui,
                    tr("Light spacing"),
                    "StreetLightSpacing",
                    tr("How far apart the streetlights on one side are."),
                    &mut options.light_spacing,
                    &start.light_spacing,
                );
                length_box(ui, &mut options.light_spacing, 10.0, 1000.0);
                ui.end_row();
            }
            if options.paved() && options.for_traffic() {
                setting(
                    ui,
                    tr("Middle barrier"),
                    "MedianBarrier",
                    tr("A concrete barrier down the middle, between the two ways."),
                    &mut options.median,
                    &start.median,
                );
                crate::widgets::toggle(ui, &mut options.median);
                ui.end_row();
                if options.median {
                    setting(
                        ui,
                        tr("Glare screen"),
                        "MedianGlareScreen",
                        tr("Plastic paddles along the middle barrier's top that hide the other way's headlights."),
                        &mut options.glare_screen,
                        &start.glare_screen,
                    );
                    crate::widgets::toggle(ui, &mut options.glare_screen);
                    ui.end_row();
                }
            }
            if options.barrier.is_concrete() || (options.paved() && options.median) {
                setting(
                    ui,
                    tr("Barrier ends"),
                    "BarrierCushions",
                    tr("What shields a concrete barrier's end where traffic comes towards it."),
                    &mut options.cushions,
                    &start.cushions,
                );
                cushion_choices(ui, &mut options.cushions);
                ui.end_row();
            }
            setting(
                ui,
                tr("Retaining walls"),
                "RetainingWalls",
                tr("A concrete wall wherever the ground beside the road is higher than it, holding the hill back."),
                &mut options.walls,
                &start.walls,
            );
            crate::widgets::toggle(ui, &mut options.walls);
            ui.end_row();
        });
    more_utility_options(ui, options, start);
}

/// The Roadside section's utility poles, as tiles.
fn utility_options(ui: &mut egui::Ui, options: &mut RoadOptions, start: &RoadOptions) {
    ui.add_space(4.0);
    setting(
        ui,
        tr("Utility poles"),
        "UtilityPoles",
        tr("Power and phone poles beside the road, with their lines hanging from pole to pole."),
        &mut options.poles,
        &start.poles,
    );
    let poles = [
        (Poles::None, tr("None"), tr("No utility poles.")),
        (
            Poles::Wood,
            tr("Wood"),
            tr(
                "Wooden poles with a timber crossarm, porcelain insulators and a transformer on some.",
            ),
        ),
        (
            Poles::Concrete,
            tr("Concrete"),
            tr("Concrete poles with a steel crossarm and grey polymer insulators."),
        ),
    ];
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for (kind, name, tip) in poles {
            let on = options.poles == kind;
            if prop_tile(ui, on, name, tip, |painter, rect| {
                super::road_pictures::draw_poles(painter, rect, kind)
            })
            .clicked()
            {
                options.poles = kind;
            }
        }
    });
}

/// With utility poles, their edges and how far apart they stand.
fn more_utility_options(ui: &mut egui::Ui, options: &mut RoadOptions, start: &RoadOptions) {
    if options.poles == Poles::None {
        return;
    }
    // Poles on one side pick that side themselves, the same whichever way
    // the road is drawn, so it's one side or both, and a flip.
    let one_side = tr("One side");
    ui.horizontal_wrapped(|ui| {
        setting(
            ui,
            tr("Pole sides"),
            "UtilityPoleSides",
            tr("Which edges they stand along."),
            &mut options.pole_sides,
            &start.pole_sides,
        );
        let was = options.pole_sides == Sides::Both;
        let mut both = was;
        ui.selectable_value(&mut both, false, one_side).tip(scripted(
            tr("Along one edge, behind the curb and sidewalk: the north edge of a road running east to west, the east edge of one running north to south, whichever way it was drawn, and on through roads joined to it."),
            "UtilityPoleSides",
        ));
        ui.selectable_value(&mut both, true, tr("Both sides"))
            .tip(scripted(tr("Along both edges."), "UtilityPoleSides"));
        if both != was {
            options.pole_sides = if both { Sides::Both } else { Sides::Right };
        }
    });
    settings_grid(ui, "road utility poles", 6.0).show(ui, |ui| {
        setting(
            ui,
            tr("Pole spacing"),
            "UtilityPoleSpacing",
            tr("How far apart the poles on one side are. Real lines are strung 30 to 50 m apart."),
            &mut options.pole_spacing,
            &start.pole_spacing,
        );
        length_box(ui, &mut options.pole_spacing, 40.0, 400.0);
        ui.end_row();
        if options.pole_sides != Sides::Both {
            setting(
                ui,
                tr("Other side"),
                "UtilityPolesOtherSide",
                tr("Stand the poles along the road's other edge instead."),
                &mut options.poles_other_side,
                &start.poles_other_side,
            );
            crate::widgets::toggle(ui, &mut options.poles_other_side);
            ui.end_row();
        }
    });
}

/// The crash cushions a concrete barrier's ends can have.
fn cushion_choices(ui: &mut egui::Ui, cushions: &mut Cushions) {
    let choices = [
        (
            Cushions::None,
            tr("Flared"),
            tr(
                "The barrier's end turns away from the road, with nothing before it (None in scripts).",
            ),
        ),
        (
            Cushions::SandBarrels,
            tr("Sand barrels"),
            tr(
                "Rows of yellow sand-filled barrels before the end, each 0.9 m across (SandBarrels in scripts).",
            ),
        ),
        (
            Cushions::CrashCushion,
            tr("Crash cushion"),
            tr(
                "A steel crash cushion 5.5 m long with a yellow and black striped nose (CrashCushion in scripts).",
            ),
        ),
    ];
    wrapped_in_cell(ui, |ui| {
        for (choice, name, tip) in choices {
            ui.selectable_value(cushions, choice, name)
                .tip(scripted(tip, "BarrierCushions"));
        }
    });
}

/// Which edges a prop stands on. Right and left are as seen going from
/// the road's first point; `staggered` offers taking turns too.
fn sides_row(
    ui: &mut egui::Ui,
    name: &str,
    script: &str,
    sides: &mut Sides,
    start: Sides,
    staggered: bool,
) {
    let choices = [
        (Sides::Both, tr("Both sides"), tr("Along both edges.")),
        (
            Sides::Right,
            tr("Right"),
            tr("Only the right edge, going from the road's first point."),
        ),
        (
            Sides::Left,
            tr("Left"),
            tr("Only the left edge, going from the road's first point."),
        ),
        (
            Sides::Staggered,
            tr("Taking turns"),
            tr(
                "Both edges, each light halfway between two on the other side (Staggered in scripts).",
            ),
        ),
    ];
    if !staggered && *sides == Sides::Staggered {
        *sides = Sides::Both;
    }
    ui.horizontal_wrapped(|ui| {
        setting(
            ui,
            name,
            script,
            tr("Which edges they stand along."),
            sides,
            &start,
        );
        for (choice, name, tip) in choices {
            if choice == Sides::Staggered && !staggered {
                continue;
            }
            ui.selectable_value(sides, choice, name)
                .tip(scripted(tip, script));
        }
    });
}

/// A roadside card: `paint`'s picture over its name, lit while it's
/// picked, as the Floor Plan panel's option cards are.
fn prop_tile(
    ui: &mut egui::Ui,
    on: bool,
    name: &str,
    tip: &str,
    paint: impl FnOnce(&egui::Painter, Rect),
) -> egui::Response {
    super::option_pictures::card(
        ui,
        on,
        name,
        super::option_pictures::PICTURE,
        super::option_pictures::CARD_WIDTH,
        |painter, rect, _| paint(painter, rect),
    )
    .on_hover_text(tip)
}

/// The least spacing the panel gives high masts, units (150 m).
const HIGH_MAST_SPACING: f64 = 430.0;

/// The posts marking the road's edges: a tile for each kind, then their
/// sides and spacing.
fn gantries_name(gantries: Gantries) -> &'static str {
    match gantries {
        Gantries::None => "None",
        Gantries::SignBridge => "SignBridge",
        Gantries::Cantilever => "Cantilever",
    }
}

/// The sign gantry tiles, and with a gantry its spacing and catwalk.
fn gantry_options(ui: &mut egui::Ui, options: &mut RoadOptions, start: &RoadOptions) {
    setting(
        ui,
        tr("Sign gantries"),
        "Gantries",
        tr("Steel frames over the road that carry overhead signs and signals."),
        &mut options.gantries,
        &start.gantries,
    );
    let kinds = [
        (Gantries::None, tr("None"), tr("No gantries over the road.")),
        (
            Gantries::SignBridge,
            tr("Sign bridge"),
            tr(
                "A steel box truss across the whole road, 6.4 m clear, on a braced frame each side (SignBridge in scripts).",
            ),
        ),
        (
            Gantries::Cantilever,
            tr("Cantilever"),
            tr(
                "A steel box truss on one frame at the right-hand side, reaching over that side's lanes (Cantilever in scripts).",
            ),
        ),
    ];
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for (kind, name, tip) in kinds {
            let on = options.gantries == kind;
            if prop_tile(ui, on, name, tip, |painter, rect| {
                super::road_pictures::draw_gantry(painter, rect, kind)
            })
            .clicked()
            {
                options.gantries = kind;
            }
        }
    });
    if options.gantries != Gantries::None {
        ui.horizontal(|ui| {
            setting(
                ui,
                tr("Gantry spacing"),
                "GantrySpacing",
                tr("How far apart the gantries are along the road."),
                &mut options.gantry_spacing,
                &start.gantry_spacing,
            );
            length_box(ui, &mut options.gantry_spacing, 60.0, 5000.0);
        });
        ui.horizontal(|ui| {
            setting(ui, tr("Catwalk"), "GantryCatwalk", tr("A walkway with a rail along each gantry's front, for servicing a message board."), &mut options.gantry_catwalk, &start.gantry_catwalk);
            crate::widgets::toggle(ui, &mut options.gantry_catwalk);
        });
        ui.horizontal(|ui| {
            setting(ui, tr("Lane signals"), "GantryLaneSignals", tr("A signal over each lane on every gantry, its green arrow showing the lane is open."), &mut options.gantry_lane_signals, &start.gantry_lane_signals);
            crate::widgets::toggle(ui, &mut options.gantry_lane_signals);
        });
        if options.gantry_lane_signals {
            closed_lanes_row(ui, options, start);
        }
        ui.horizontal(|ui| {
            setting(
                ui,
                tr("Message board"),
                "GantryMessageBoard",
                tr("An LED message board on every gantry over each direction's lanes."),
                &mut options.gantry_message_board,
                &start.gantry_message_board,
            );
            crate::widgets::toggle(ui, &mut options.gantry_message_board);
        });
        if options.gantry_message_board {
            ui.horizontal(|ui| {
                setting(
                    ui,
                    tr("Message"),
                    "GantryMessage",
                    tr("What the boards show, up to three lines: put a / where a new line starts."),
                    &mut options.gantry_message,
                    &start.gantry_message,
                );
                ui.add(
                    egui::TextEdit::singleline(&mut options.gantry_message).desired_width(240.0),
                );
            });
            ui.horizontal(|ui| {
                setting(ui, tr("Other way"), "GantryMessageBack", tr("What the boards over the traffic coming the other way show. Empty shows the same message."), &mut options.gantry_message_back, &start.gantry_message_back);
                ui.add(
                    egui::TextEdit::singleline(&mut options.gantry_message_back)
                        .desired_width(240.0),
                );
            });
        }
    }
}

/// A button for each lane each way: pressed, that lane's signals show a
/// red X (closed) instead of a green arrow.
fn closed_lanes_row(ui: &mut egui::Ui, options: &mut RoadOptions, start: &RoadOptions) {
    ui.horizontal(|ui| {
        setting(
            ui,
            tr("Closed lanes"),
            "GantryClosedLanes",
            tr("Lanes whose signals show a red X. Lane 1 is next to the middle of the road."),
            &mut options.gantry_closed_lanes,
            &start.gantry_closed_lanes,
        );
        for (way, side) in [(0, tr("Right")), (1, tr("Left"))] {
            ui.label(side);
            for index in 0..options.lanes as usize {
                let lane = (way, index);
                let closed = options.gantry_closed_lanes.contains(&lane);
                if ui
                    .selectable_label(closed, (index + 1).to_string())
                    .clicked()
                {
                    if closed {
                        options.gantry_closed_lanes.retain(|&l| l != lane);
                    } else {
                        options.gantry_closed_lanes.push(lane);
                    }
                }
            }
        }
    });
}

fn mileposts_name(mileposts: Mileposts) -> &'static str {
    match mileposts {
        Mileposts::None => "None",
        Mileposts::Miles => "Miles",
        Mileposts::Tenths => "Tenths",
    }
}

/// The milepost tiles, and with mileposts the mile the road starts at.
fn milepost_options(ui: &mut egui::Ui, options: &mut RoadOptions, start: &RoadOptions) {
    setting(
        ui,
        tr("Mileposts"),
        "Mileposts",
        tr(
            "Small green signs along the right edge that count the miles, so a place on the road can be found.",
        ),
        &mut options.mileposts,
        &start.mileposts,
    );
    let kinds = [
        (Mileposts::None, tr("None"), tr("No mileposts.")),
        (
            Mileposts::Miles,
            tr("Every mile"),
            tr("A milepost at each whole mile, 1.6 km apart (Miles in scripts)."),
        ),
        (
            Mileposts::Tenths,
            tr("Every tenth"),
            tr(
                "A milepost every tenth of a mile, 161 m apart, showing the tenth after a point (Tenths in scripts).",
            ),
        ),
    ];
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for (kind, name, tip) in kinds {
            let on = options.mileposts == kind;
            if prop_tile(ui, on, name, tip, |painter, rect| {
                super::road_pictures::draw_milepost(painter, rect, kind)
            })
            .clicked()
            {
                options.mileposts = kind;
            }
        }
    });
    if options.mileposts != Mileposts::None {
        ui.horizontal(|ui| {
            setting(
                ui,
                tr("Starts at mile"),
                "MilepostStart",
                tr("The mile the road starts at: its mileposts count on from it."),
                &mut options.milepost_start,
                &start.milepost_start,
            );
            ui.add(
                egui::DragValue::new(&mut options.milepost_start)
                    .range(0.0..=999.0)
                    .speed(0.1)
                    .max_decimals(1),
            );
        });
    }
}

fn fence_options(ui: &mut egui::Ui, options: &mut RoadOptions, start: &RoadOptions) {
    setting(
        ui,
        tr("Roadside fence"),
        "RoadsideFence",
        tr("A fence or wall along the road out at the edge of its land, past everything else beside it. It stops short of side roads."),
        &mut options.fence,
        &start.fence,
    );
    let kinds = [
        (
            RoadsideFence::None,
            tr("None"),
            tr("No fence along the road."),
        ),
        (
            RoadsideFence::WovenWire,
            tr("Field wire"),
            tr(
                "Woven wire under two strands of barbed wire on green steel posts, as along a highway through farmland (WovenWire in scripts).",
            ),
        ),
        (
            RoadsideFence::ChainLink,
            tr("Chain link"),
            tr(
                "Galvanized chain link on pipe posts, as along a city highway (ChainLink in scripts).",
            ),
        ),
        (
            RoadsideFence::Ranch,
            tr("Board"),
            tr(
                "Three white boards on wooden posts, as along a country lane past paddocks (Ranch in scripts).",
            ),
        ),
        (
            RoadsideFence::SplitRail,
            tr("Split rail"),
            tr(
                "Rough split rails through split posts, as along a park road (SplitRail in scripts).",
            ),
        ),
        (
            RoadsideFence::NoiseWall,
            tr("Noise wall"),
            tr(
                "A 14 ft wall of precast concrete panels between steel posts, between a highway and the houses beside it. It steps down slopes (NoiseWall in scripts).",
            ),
        ),
    ];
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for (kind, name, tip) in kinds {
            let on = options.fence == kind;
            if prop_tile(ui, on, name, tip, |painter, rect| {
                super::road_pictures::draw_fence(painter, rect, kind)
            })
            .clicked()
            {
                options.fence = kind;
            }
        }
    });
    if options.fence != RoadsideFence::None {
        sides_row(
            ui,
            tr("Fence sides"),
            "RoadsideFenceSides",
            &mut options.fence_sides,
            start.fence_sides,
            false,
        );
        ui.horizontal(|ui| {
            setting(
                ui,
                tr("Distance out"),
                "RoadsideFenceOffset",
                tr("How far the fence stands out past the road's outermost piece: its sidewalk, barrier, streetlights or poles."),
                &mut options.fence_offset,
                &start.fence_offset,
            );
            length_box(ui, &mut options.fence_offset, 0.0, 200.0);
        });
    }
}

fn delineator_options(ui: &mut egui::Ui, options: &mut RoadOptions, start: &RoadOptions) {
    setting(
        ui,
        tr("Edge posts"),
        "Delineators",
        tr("Posts marking the edges where there's no barrier, so they show at night and in snow."),
        &mut options.delineators,
        &start.delineators,
    );
    let kinds = [
        (
            Delineators::None,
            tr("None"),
            tr("No posts along the edges."),
        ),
        (
            Delineators::WhitePosts,
            tr("White"),
            tr(
                "White flexible posts with reflective bands, which bend when hit (WhitePosts in scripts).",
            ),
        ),
        (
            Delineators::YellowPosts,
            tr("Yellow"),
            tr("Yellow flexible posts with white reflective bands (YellowPosts in scripts)."),
        ),
        (
            Delineators::SnowPoles,
            tr("Snow poles"),
            tr("Tall orange poles that show where the road is under snow (SnowPoles in scripts)."),
        ),
    ];
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for (kind, name, tip) in kinds {
            let on = options.delineators == kind;
            if prop_tile(ui, on, name, tip, |painter, rect| {
                super::road_pictures::draw_posts(painter, rect, kind)
            })
            .clicked()
            {
                options.delineators = kind;
            }
        }
    });
    if options.delineators != Delineators::None {
        sides_row(
            ui,
            tr("Edge post sides"),
            "DelineatorSides",
            &mut options.delineator_sides,
            start.delineator_sides,
            false,
        );
        ui.horizontal(|ui| {
            setting(ui, tr("Post spacing"), "DelineatorSpacing", tr("How far apart the posts are on the straight. On a curve they stand closer, so the bend shows ahead."), &mut options.delineator_spacing, &start.delineator_spacing);
            length_box(ui, &mut options.delineator_spacing, 10.0, 1000.0);
        });
    }
}

/// A row of choices in a grid's cell, wrapping at the panel's edge: a
/// grid's cell can run past it, and one row too wide widens the whole
/// panel's content, so the cards below would stop wrapping.
/// How wide a row of `choices` is, buttons and gaps.
fn choices_width<T>(ui: &egui::Ui, choices: &[(T, &str, &str)]) -> f32 {
    let widths = choice_widths(ui, choices);
    widths.iter().sum::<f32>() + ui.spacing().item_spacing.x * (widths.len().max(1) - 1) as f32
}

fn choice_widths<T>(ui: &egui::Ui, choices: &[(T, &str, &str)]) -> Vec<f32> {
    choices
        .iter()
        .map(|(_, name, _)| {
            let galley = egui::WidgetText::from(*name).into_galley(
                ui,
                Some(egui::TextWrapMode::Extend),
                f32::INFINITY,
                egui::TextStyle::Button,
            );
            galley.size().x + 2.0 * ui.spacing().button_padding.x
        })
        .collect()
}

/// A row of choice buttons, split into rows of about equal length when
/// they don't fit across (3 and 2, 2 and 2), so none is left alone on a
/// row of its own.
pub(super) fn balanced_choices<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    value: &mut T,
    choices: &[(T, &str, &str)],
) -> bool {
    let room = ui
        .available_width()
        .min(panel_right(ui) - ui.cursor().left());
    let per = choices_per_row(ui, choices, room);
    let mut clicked = false;
    ui.vertical(|ui| {
        for row in choices.chunks(per) {
            ui.horizontal(|ui| {
                for (choice, name, tip) in row {
                    clicked |= ui
                        .selectable_value(value, *choice, *name)
                        .tip(*tip)
                        .clicked();
                }
            });
        }
    });
    clicked
}

/// How many of `choices` go on each of `balanced_choices`' even rows in
/// `room`.
fn choices_per_row<T>(ui: &egui::Ui, choices: &[(T, &str, &str)], room: f32) -> usize {
    let widths = choice_widths(ui, choices);
    let gap = ui.spacing().item_spacing.x;
    let fits = |per: usize| {
        widths
            .chunks(per)
            .all(|row| row.iter().sum::<f32>() + gap * (row.len() - 1) as f32 <= room)
    };
    let count = choices.len().max(1);
    (1..=count)
        .map(|rows| count.div_ceil(rows))
        .find(|&per| fits(per))
        .unwrap_or(1)
}

/// `choices` beside the row's name when they fit there in two rows at
/// most, else on rows of their own under it, so a narrow panel doesn't
/// stack them one under another.
fn choices_cell<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    value: &mut T,
    choices: &[(T, &str, &str)],
) -> bool {
    let room = panel_right(ui) - ui.cursor().left();
    let rows = choices.len().div_ceil(choices_per_row(ui, choices, room));
    let mut clicked = false;
    if rows <= 2 {
        clicked = wrapped_in_cell(ui, |ui| balanced_choices(ui, value, choices));
    } else {
        ui.end_row();
        full_width_row(ui, |ui| clicked = balanced_choices(ui, value, choices));
    }
    ui.end_row();
    clicked
}

/// Where the panel's room ends on the right, for rows in a grid cell
/// (a cell's own width is last frame's widest in its column, so it
/// can't be trusted). `road_pane` notes it each frame; the clip
/// rectangle is the fallback, though it takes in the panel's margin.
fn panel_right(ui: &egui::Ui) -> f32 {
    let noted = ui.data(|data| data.get_temp::<f32>(egui::Id::new(PANEL_RIGHT)));
    noted
        .unwrap_or_else(|| ui.clip_rect().right())
        .min(ui.clip_rect().right())
        - 2.0
}

/// Where `road_pane` notes its room's right edge.
const PANEL_RIGHT: &str = "roads panel right";

/// A grid row spanning both columns, from the label column's left to the
/// panel's edge, without widening the label column (its room is taken
/// as a thin strip, and what's in it is laid in a child over the row).
fn full_width_row(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let id = ui.next_auto_id().with("full width row");
    let tall = ui
        .data(|data| data.get_temp::<f32>(id))
        .unwrap_or(ui.spacing().interact_size.y);
    let top_left = ui.cursor().left_top();
    let rect = Rect::from_min_max(top_left, egui::pos2(panel_right(ui), top_left.y + tall));
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(id)
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    add(&mut child);
    let used = child.min_rect().height();
    if (used - tall).abs() > 0.5 {
        ui.data_mut(|data| data.insert_temp(id, used));
        ui.ctx().request_repaint();
    }
    ui.allocate_space(vec2(1.0, tall));
}

fn wrapped_in_cell<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    // To the panel's visible edge: a cell's own width is last frame's
    // widest in its column, so it can't be trusted. As tall as it was
    // last frame, so the grid makes its row room for every line.
    let room = (panel_right(ui) - ui.cursor().left()).max(80.0);
    let id = ui.next_auto_id().with("wrapped cell");
    let tall = ui.data(|data| data.get_temp::<f32>(id)).unwrap_or(0.0);
    let layout = egui::Layout::left_to_right(egui::Align::Min).with_main_wrap(true);
    let out = ui.allocate_ui_with_layout(vec2(room, tall), layout, |ui| {
        let inner = add(ui);
        (inner, ui.min_rect().height())
    });
    let (inner, used) = out.inner;
    if (used - tall).abs() > 0.5 {
        ui.data_mut(|data| data.insert_temp(id, used));
        ui.ctx().request_repaint();
    }
    inner
}

/// `tip` with the setting's name in scripts under it.
fn scripted(tip: &str, script: &str) -> String {
    format!(
        "{tip}\n{}",
        tr_args("In scripts: {name}", &[("name", &script)])
    )
}

/// A length box over `value` (units), in the unit chosen in Settings.
fn length_box(ui: &mut egui::Ui, value: &mut f64, low: f64, high: f64) {
    let current = *value;
    let drag = egui::DragValue::new(value)
        .range(low..=high)
        .speed(0.1)
        .suffix(lengths::box_suffix());
    let (_, typed) = number_math::add_length(ui, drag, current);
    if let Some(change) = typed {
        *value = change.apply(*value).clamp(low, high);
    }
}

/// A kind's card: its block of ground with the road across it, its name
/// under it, lit while it's being drawn, faded while it can't be picked
/// (`enabled` off: a click then does nothing). The tip says what it is
/// for and how wide it is.
/// The kinds picked most, first, and shown without unfolding: in the
/// town block walk (2026-12-30) a beginner looked for Footpath, tenth of
/// fifteen tiles, and never scrolled to it.
pub(crate) const MOST_USED_KINDS: [PathPreset; 6] = [
    PathPreset::Street,
    PathPreset::Road,
    PathPreset::Footpath,
    PathPreset::Highway,
    PathPreset::Alley,
    PathPreset::CobblestoneStreet,
];

/// Every kind in `kinds` as picture tiles, the most used first and the
/// rest folded under More kinds (open while one of them is `lit`): the
/// one clicked, if any. `salt` keeps two lists' folds apart.
pub(crate) fn kind_tiles(
    ui: &mut egui::Ui,
    salt: &str,
    kinds: &[PathPreset],
    lit: impl Fn(PathPreset) -> bool,
    enabled: bool,
) -> Option<PathPreset> {
    let (first, rest): (Vec<PathPreset>, Vec<PathPreset>) = kinds
        .iter()
        .partition(|kind| MOST_USED_KINDS.contains(kind));
    let first: Vec<PathPreset> = MOST_USED_KINDS
        .into_iter()
        .filter(|kind| first.contains(kind))
        .collect();
    let mut picked = None;
    let mut tiles = |ui: &mut egui::Ui, kinds: &[PathPreset]| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for &kind in kinds {
                if kind_tile(ui, kind, lit(kind), enabled).clicked() && enabled {
                    picked = Some(kind);
                }
            }
        });
    };
    tiles(ui, &first);
    if !rest.is_empty() {
        let open = rest.iter().any(|&kind| lit(kind));
        egui::CollapsingHeader::new(tr("More kinds"))
            .id_salt(("more kinds", salt))
            .default_open(open)
            .open(open.then_some(true))
            .show(ui, |ui| tiles(ui, &rest));
    }
    picked
}

pub(crate) fn kind_tile(
    ui: &mut egui::Ui,
    kind: PathPreset,
    on: bool,
    enabled: bool,
) -> egui::Response {
    let response = super::option_pictures::card(
        ui,
        on,
        kind_card_name(kind),
        KIND_PICTURE,
        KIND_CARD_WIDTH,
        |painter, rect, _| {
            super::road_pictures::draw_kind(painter, rect, kind);
            // Faded while it can't be picked (in Play).
            if !enabled {
                painter.rect_filled(rect.expand(6.0), 6.0, Color32::from_black_alpha(120));
            }
        },
    );
    let width = lengths::text(f64::from(RoadOptions::of(kind).overall_width()));
    let tip = format!(
        "{}\n{}\n{}",
        super::road_preset_label(kind),
        tr(super::road_preset_hint(kind)),
        tr_args("{width} wide, edge to edge.", &[("width", &width)])
    );
    response.on_hover_text(tip)
}

/// `kind`'s name on its card: short enough to sit inside it with room
/// either side (its full name is in the tip and the options' heading).
pub(super) fn kind_card_name(kind: PathPreset) -> &'static str {
    match kind {
        PathPreset::CobblestoneStreet => tr("Cobblestone"),
        _ => super::road_preset_label(kind),
    }
}

/// A road's `width` once its parking lanes are turned on (wider by both)
/// or off (narrower by both), to a tenth of a unit.
pub(super) fn parking_width(width: f64, on: bool) -> f64 {
    let both = 2.0 * axcenity_procedural::parking_lanes::PARKING_LANE;
    let width = if on { width + both } else { width - both };
    ((width * 10.0).round() / 10.0).max(1.0)
}

/// A road's parking lanes switched in Properties: its `Width` grows (or
/// shrinks back) by both lanes in the same undo step, so its travel lanes
/// keep their width.
pub(in crate::app) fn parking_lanes_on_edit(
    world: &axcenity_core::World,
    id: InstanceId,
    edit: Edit,
) -> Edit {
    let Edit::Property("ParkingLanes", Value::Bool(on)) = &edit else {
        return edit;
    };
    let on = *on;
    let Some(road) = world
        .get(id)
        .filter(|road| road.class() == ClassName::TerrainPath)
    else {
        return edit;
    };
    let was = road.property("ParkingLanes") == Some(&Value::Bool(true));
    let Some(width) = road.property("Width").and_then(Value::as_number) else {
        return edit;
    };
    if was == on {
        return edit;
    }
    Edit::Properties {
        label: "Change parking lanes",
        values: vec![
            ("ParkingLanes", Value::Bool(on)),
            ("Width", Value::Number(parking_width(width, on))),
        ],
        whole: true,
    }
}
