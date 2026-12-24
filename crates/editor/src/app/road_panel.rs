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
use axcenity_procedural::bikeways::{self, BikeLane};
use axcenity_procedural::road_props::{
    Barrier, Cushions, Ends, Gantries, LightBase, Lights, Mileposts, Poles, Sides,
};
use axcenity_procedural::streetscape::{GrateShape, VergeSurface};
use axcenity_procedural::structures::{BridgeKind, TunnelKind};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, vec2};

use axcenity_locale::{tr, tr_args};

use super::*;
use crate::viewport::road::{RoadDrawing, RoadLimits};
use crate::viewport::road_draw::{DrawMode, NearbyRoad, RoadSnaps};
use crate::widgets::Tip;
use axcenity_procedural::road_props::Delineators;

/// How big a kind's tile is, in points.
const TILE: egui::Vec2 = vec2(104.0, 86.0);
/// The widest road the tiles show, in units: every picture is drawn to
/// this scale, so they compare.
const WIDEST: f32 = 36.0;
/// How big a roadside tile (a barrier or a streetlight) is, in points.
const PROP_TILE: egui::Vec2 = vec2(72.0, 70.0);

/// The options the next road is drawn with: its kind's own, until they're
/// changed in the panel.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RoadOptions {
    /// The kind these are options of.
    pub kind: PathPreset,
    pub width: f64,
    pub lanes: u32,
    pub curbs: bool,
    pub sidewalk: f64,
    /// Its planting strip between curb and sidewalk, what it is, the
    /// tree grates' spacing in a paver strip (0 none) and its corners'
    /// curb ramps (`procedural::streetscape`).
    pub verge: f64,
    pub verge_surface: VergeSurface,
    pub tree_grates: f64,
    pub grate_shape: GrateShape,
    pub curb_ramps: bool,
    /// Its bike lanes and whether they're green (`procedural::bikeways`).
    pub bike_lanes: BikeLane,
    pub bike_lane_green: bool,
    pub bike_lane_junctions: bool,
    pub crosswalks: bool,
    /// What it puts up where it meets a bigger road
    /// (`procedural::junction_control`).
    pub junctions: JunctionControl,
    pub follow_ground: bool,
    /// What stands along its edges (`procedural::road_props`).
    pub barrier: Barrier,
    pub barrier_sides: Sides,
    pub barrier_ends: Ends,
    /// What shields a concrete barrier's ends facing traffic.
    pub cushions: Cushions,
    pub median: bool,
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
    /// The sign gantries over it, units apart, and whether they have
    /// catwalks.
    pub gantries: Gantries,
    pub gantry_spacing: f64,
    pub gantry_catwalk: bool,
    /// The mileposts along its right edge, and the mile it starts at.
    pub mileposts: Mileposts,
    pub milepost_start: f64,
    pub walls: bool,
    /// Utility poles strung with their lines (`procedural::street_kit`),
    /// on which edges and how far apart (units).
    pub poles: Poles,
    pub pole_sides: Sides,
    pub pole_spacing: f64,
    /// 0 to 1: how worn it looks (its wear decals).
    pub wear: f64,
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
        let get = |name: &str| {
            properties
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, value)| value.clone())
        };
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
        Self {
            kind,
            width: number("Width"),
            lanes: number("LanesEachWay").max(1.0) as u32,
            curbs: on("Curbs"),
            sidewalk: number("SidewalkWidth"),
            verge: number("Verge"),
            verge_surface: VergeSurface::from_name(&item("VergeSurface")),
            tree_grates: number("TreeGrateSpacing"),
            grate_shape: GrateShape::from_name(&item("TreeGrateShape")),
            curb_ramps: get("CurbRamps") != Some(Value::Bool(false)),
            bike_lanes: BikeLane::from_name(&item("BikeLanes")),
            bike_lane_green: on("BikeLaneGreen"),
            bike_lane_junctions: get("BikeLaneJunctions") != Some(Value::Bool(false)),
            crosswalks: on("Crosswalks"),
            junctions: JunctionControl::from_name(&item("JunctionControl")),
            follow_ground: on("FollowGround"),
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
            gantries: match item("Gantries").as_str() {
                "SignBridge" => Gantries::SignBridge,
                "Cantilever" => Gantries::Cantilever,
                _ => Gantries::None,
            },
            gantry_spacing: get("GantrySpacing")
                .and_then(|v| v.as_number())
                .unwrap_or(400.0),
            gantry_catwalk: on("GantryCatwalk"),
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
            wear: number("Wear").clamp(0.0, 1.0),
        }
    }

    /// The TerrainPath settings these set, over the kind's own.
    pub fn properties(&self) -> Vec<(&'static str, Value)> {
        let mut properties = vec![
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
            ("CurbRamps", Value::Bool(self.curb_ramps)),
            (
                "BikeLanes",
                enum_value("TerrainPathBikeLane", self.bike_lanes.name()),
            ),
            ("BikeLaneGreen", Value::Bool(self.bike_lane_green)),
            ("BikeLaneJunctions", Value::Bool(self.bike_lane_junctions)),
            ("Crosswalks", Value::Bool(self.crosswalks)),
            (
                "JunctionControl",
                enum_value("TerrainPathJunctionControl", self.junctions.name()),
            ),
            ("FollowGround", Value::Bool(self.follow_ground)),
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
                "Gantries",
                enum_value("TerrainPathGantries", gantries_name(self.gantries)),
            ),
            ("GantrySpacing", Value::Number(self.gantry_spacing)),
            ("GantryCatwalk", Value::Bool(self.gantry_catwalk)),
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
            ("Wear", Value::Number(self.wear)),
        ];
        // Two or more lanes each way are kept apart by a solid double
        // centre line, as an undivided road that wide is marked, not by
        // the kind's dashed one that traffic may pass over.
        let dashed = enum_value("TerrainPathLine", "Dashed");
        let kinds_line = self.kind.properties().into_iter().find(|(name, _)| *name == "CenterLine");
        if self.lanes >= 2 && kinds_line.is_some_and(|(_, line)| line == dashed) {
            properties.push(("CenterLine", enum_value("TerrainPathLine", "DoubleSolid")));
        }
        properties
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

    /// Whether the road is paved (so it has lanes, curbs and crossings).
    fn paved(&self) -> bool {
        self.kind.paved()
    }

    /// What the Draw Road tool allows while drawing these.
    pub fn limits(&self) -> RoadLimits {
        RoadLimits {
            width: self.overall_width(),
            steepest: steepest(self.kind),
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
    pub snaps: RoadSnaps,
    /// About how far apart a grid's streets are (units).
    pub block: f64,
    /// What holds the next road up, and how far above the ground it is
    /// off it (below, for a tunnel).
    pub elevation: Elevation,
    pub height: f64,
    /// Whether a road off the ground ramps down to it at its ends.
    pub ramps: bool,
    /// What its bridges or tunnels are, and whether raised earth has
    /// stone sides.
    pub bridge: BridgeKind,
    pub tunnel: TunnelKind,
    pub riprap: bool,
}

impl Default for RoadDrawSettings {
    fn default() -> Self {
        Self {
            mode: DrawMode::Line,
            lay_as_you_go: true,
            snaps: RoadSnaps::default(),
            block: 120.0,
            elevation: Elevation::Ground,
            height: 20.0,
            ramps: true,
            bridge: BridgeKind::Girder,
            tunnel: TunnelKind::Mountain,
            riprap: false,
        }
    }
}

impl RoadDrawSettings {
    /// Units the next road's points are raised (lowered, for a tunnel),
    /// and over how far along it ramps from the ground at each end, for a
    /// road of `kind`: as steep as that kind may climb. `None` on the
    /// ground.
    pub fn lift(&self, kind: PathPreset) -> Option<(f32, Option<f32>)> {
        if self.elevation == Elevation::Ground || self.height <= 0.0 {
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
        let sides = if self.riprap { "Riprap" } else { "Earth" };
        match self.elevation {
            Elevation::Ground => Vec::new(),
            Elevation::Embankment => {
                vec![("EmbankmentSides", item("TerrainPathEmbankment", sides))]
            }
            Elevation::Bridge => vec![
                ("Bridge", item("TerrainPathBridge", self.bridge.name())),
                ("EmbankmentSides", item("TerrainPathEmbankment", sides)),
            ],
            Elevation::Tunnel => vec![("Tunnel", item("TerrainPathTunnel", self.tunnel.name()))],
        }
    }
}

/// The roads in the edited world, as the Draw Road tool snaps to them:
/// made again only when the world changes.
#[derive(Default)]
pub(crate) struct RoadLines {
    revision: Option<u64>,
    pub roads: Vec<NearbyRoad>,
}

/// Units between the points of a road the tool snaps to.
const SNAP_SPACING: f32 = 4.0;

impl RoadLines {
    /// Every TerrainPath's road in `world`, unless they're up to date.
    pub fn refresh(&mut self, world: &axcenity_core::World) {
        if self.revision == Some(world.revision_version()) {
            return;
        }
        self.revision = Some(world.revision_version());
        self.roads = world
            .all_below(world.workspace(), |class| class == ClassName::TerrainPath)
            .into_iter()
            .filter_map(|path| {
                let settings = axcenity_procedural::PathSettings::of(world.get(path)?)?;
                let line = axcenity_procedural::paths::road_line(world, path, SNAP_SPACING)?;
                let spline = world.get(path)?.parent()?;
                let closed = world.get(spline)?.property("Closed") == Some(&Value::Bool(true));
                (line.len() >= 2).then_some(NearbyRoad {
                    line,
                    half: settings.span(),
                    closed,
                })
            })
            .collect();
    }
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
        }
    }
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
    }
}

impl EditorApp {
    /// The Roads tab: the kinds of road to draw and the next one's options.
    pub(super) fn road_pane(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            let playing = self.playing();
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
            crate::widgets::section_label(ui, tr("Kind"));
            let mut picked = None;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                for kind in PathPreset::ALL {
                    let on = self.road_tool == Some(kind);
                    let response = kind_tile(ui, kind, on, !playing);
                    if response.clicked() {
                        picked = Some(kind);
                    }
                }
            });
            if let Some(kind) = picked
                && self.road_tool != Some(kind)
            {
                self.toggle_road_tool(kind);
            }
            ui.add_space(6.0);
            let kind = self.road_options.kind;
            crate::widgets::section_label(
                ui,
                &tr_args(
                    "Options for the next {kind}",
                    &[("kind", &super::road_preset_label(kind))],
                ),
            );
            let mut options = self.road_options.clone();
            road_options(ui, &mut options);
            ui.add_space(6.0);
            roadside_options(ui, &mut options);
            ui.add_space(4.0);
            if options != RoadOptions::of(kind)
                && ui
                    .button(tr("Back to its own options"))
                    .tip(tr_args(
                        "Set every option back to the {kind}'s own.",
                        &[("kind", &super::road_preset_label(kind))],
                    ))
                    .clicked()
            {
                options = RoadOptions::of(kind);
            }
            self.road_options = options;
        });
    }
}

/// How the tool draws: its mode, a grid's block size and what it snaps
/// to.
fn draw_settings(ui: &mut egui::Ui, draw: &mut RoadDrawSettings) {
    crate::widgets::section_label(ui, tr("How to draw"));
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
    // Wrapping, as the five don't fit across a narrow panel.
    ui.horizontal_wrapped(|ui| {
        for ((mode, name), tip) in modes.iter().zip(tips) {
            ui.selectable_value(&mut draw.mode, *mode, *name).tip(tip);
        }
    });
    if matches!(draw.mode, DrawMode::Line | DrawMode::Curve) {
        let tip = tr(
            "Each leg is laid as soon as you click its end (each curve as soon as it's done), and \
             drawing carries on from there. A click on another road joins it and ends the road; \
             double-click, Enter or Esc ends it too. Off: the whole road is laid when you press \
             Enter.",
        );
        ui.horizontal(|ui| {
            ui.label(tr("Lay as you go")).on_hover_text(tip);
            crate::widgets::toggle(ui, &mut draw.lay_as_you_go).on_hover_text(tip);
        });
    }
    if draw.mode == DrawMode::Grid {
        ui.horizontal(|ui| {
            ui.label(tr("Block size")).on_hover_text(tr(
                "About how far apart the grid's streets are. The grid fits whole blocks \
                 between its corners.",
            ));
            length_box(ui, &mut draw.block, 20.0, 1000.0);
        });
    }
    height_settings(ui, draw);
    ui.add_space(4.0);
    ui.label(tr("Snap to"));
    let snaps = &mut draw.snaps;
    let rows: [(&mut bool, &str, &str); 4] = [
        (
            &mut snaps.roads,
            tr("Roads"),
            tr("A point on a road joins it there, making a junction."),
        ),
        (
            &mut snaps.ends,
            tr("Road ends"),
            tr("A point near a road's end carries on from it."),
        ),
        (
            &mut snaps.angles,
            tr("Angles"),
            tr("Turn in whole steps of the Rotate snap (15° when it's off). Shift draws freely."),
        ),
        (
            &mut snaps.parallel,
            tr("Parallel"),
            tr("A stretch nearly beside a road runs exactly beside it."),
        ),
    ];
    egui::Grid::new("road snaps")
        .num_columns(2)
        .spacing(vec2(10.0, 4.0))
        .show(ui, |ui| {
            for (on, name, tip) in rows {
                ui.label(name).on_hover_text(tip);
                crate::widgets::toggle(ui, on).on_hover_text(tip);
                ui.end_row();
            }
        });
}

/// What holds the next road up: the ground, raised earth, a bridge or a
/// tunnel, how high (or deep) and whether it ramps down at its ends.
fn height_settings(ui: &mut egui::Ui, draw: &mut RoadDrawSettings) {
    ui.add_space(4.0);
    ui.label(tr("Height")).on_hover_text(scripted(
        tr(
            "What holds the next road up. Each point of a road has its own, for the stretch to \
             the next point.",
        ),
        "SplinePoint.Elevation",
    ));
    let kinds = [
        (Elevation::Ground, tr("Ground")),
        (Elevation::Embankment, tr("Raised")),
        (Elevation::Bridge, tr("Bridge")),
        (Elevation::Tunnel, tr("Tunnel")),
    ];
    let tips = [
        tr("On the ground, following it with Follow the ground."),
        tr(
            "On raised earth: Apply fills the ground up to it, with sloped sides (Embankment in \
             scripts).",
        ),
        tr("Over the ground, which Apply leaves alone under it. Roads under it don't join it."),
        tr("Under the ground, which Apply leaves alone over it. Roads over it don't join it."),
    ];
    // Wrapping, as the four don't fit across a narrow panel.
    ui.horizontal_wrapped(|ui| {
        for ((elevation, name), tip) in kinds.iter().zip(tips) {
            ui.selectable_value(&mut draw.elevation, *elevation, *name)
                .tip(tip);
        }
    });
    if draw.elevation == Elevation::Ground {
        return;
    }
    egui::Grid::new("road height")
        .num_columns(2)
        .spacing(vec2(10.0, 6.0))
        .show(ui, |ui| {
            let (name, tip) = if draw.elevation == Elevation::Tunnel {
                (
                    tr("How deep"),
                    tr("How far under the ground the road runs."),
                )
            } else {
                (tr("How high"), tr("How far over the ground the road runs."))
            };
            ui.label(name).on_hover_text(tip);
            length_box(ui, &mut draw.height, 1.0, 500.0);
            ui.end_row();
            ui.label(tr("Ramps at the ends")).on_hover_text(tr(
                "Ease down to the ground at each end, as steep as this kind of road may climb, \
                 so it joins the roads there. Off, it's at its height all along.",
            ));
            crate::widgets::toggle(ui, &mut draw.ramps);
            ui.end_row();
            structure_settings(ui, draw);
        });
}

/// The next road's bridge or tunnel kind, or whether its raised earth has
/// stone sides, as rows of the height grid.
fn structure_settings(ui: &mut egui::Ui, draw: &mut RoadDrawSettings) {
    match draw.elevation {
        Elevation::Bridge => {
            ui.label(tr("Bridge type")).on_hover_text(scripted(
                tr("What the bridge is built as, where it stands over the ground."),
                "Bridge",
            ));
            ui.horizontal_wrapped(|ui| {
                for kind in BridgeKind::ALL {
                    let (name, tip) = bridge_label(kind);
                    ui.selectable_value(&mut draw.bridge, kind, name).tip(tip);
                }
            });
            ui.end_row();
        }
        Elevation::Tunnel => {
            ui.label(tr("Tunnel type")).on_hover_text(scripted(
                tr("What the tunnel is built as, where it runs under the ground."),
                "Tunnel",
            ));
            ui.horizontal_wrapped(|ui| {
                for kind in TunnelKind::ALL {
                    let (name, tip) = tunnel_label(kind);
                    ui.selectable_value(&mut draw.tunnel, kind, name).tip(tip);
                }
            });
            ui.end_row();
        }
        Elevation::Ground | Elevation::Embankment => {}
    }
    if matches!(draw.elevation, Elevation::Embankment | Elevation::Bridge) {
        ui.label(tr("Stone sides")).on_hover_text(scripted(
            tr(
                "Lay rough stone (riprap) on the raised earth's sloped sides, as a causeway \
                 over wetland or water has.",
            ),
            "EmbankmentSides",
        ));
        crate::widgets::toggle(ui, &mut draw.riprap);
        ui.end_row();
    }
}

/// A bridge kind's name and what it is, as the Roads panel shows them.
pub(crate) fn bridge_label(kind: BridgeKind) -> (&'static str, &'static str) {
    match kind {
        BridgeKind::Girder => (
            tr("Girder"),
            tr(
                "A concrete deck on girders and piers about 16 m apart: creeks, ravines, small roads.",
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

/// The rows of the next road's options.
fn road_options(ui: &mut egui::Ui, options: &mut RoadOptions) {
    let row = |ui: &mut egui::Ui, name: &str, script: &str, tip: &str| {
        ui.label(name).on_hover_text(scripted(tip, script));
    };
    egui::Grid::new("road options")
        .num_columns(2)
        .spacing(vec2(10.0, 6.0))
        .show(ui, |ui| {
            row(
                ui,
                tr("Width"),
                "Width",
                tr("How wide the road itself is, curb to curb."),
            );
            length_box(ui, &mut options.width, 1.0, 200.0);
            ui.end_row();
            if options.paved() {
                row(
                    ui,
                    tr("Lanes each way"),
                    "LanesEachWay",
                    tr("How many lanes go each way, with lines between them."),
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
                row(
                    ui,
                    tr("Curbs"),
                    "Curbs",
                    tr("A concrete curb and gutter along each edge."),
                );
                crate::widgets::toggle(ui, &mut options.curbs);
                ui.end_row();
                row(
                    ui,
                    tr("Sidewalks"),
                    "SidewalkWidth",
                    tr("How wide the sidewalk beyond each curb is. 0 for none."),
                );
                length_box(ui, &mut options.sidewalk, 0.0, 40.0);
                ui.end_row();
                if options.sidewalk > 0.0 {
                    walk_options(ui, options, row);
                }
                row(
                    ui,
                    tr("Zebra crossings"),
                    "Crosswalks",
                    tr("Paint a zebra crossing where this road meets a bigger one."),
                );
                crate::widgets::toggle(ui, &mut options.crosswalks);
                ui.end_row();
                junction_options(ui, options, row);
                bike_options(ui, options, row);
            }
            row(
                ui,
                tr("Follow the ground"),
                "FollowGround",
                tr("Lie on the hills, rather than run straight between its points."),
            );
            crate::widgets::toggle(ui, &mut options.follow_ground);
            ui.end_row();
            row(
                ui,
                tr("Wear"),
                "Wear",
                tr(
                    "How worn it looks: cracks, patches and stains on asphalt, gravel and leaves \
                     against curbs, a worn dirt line down a trail. 0% for none.",
                ),
            );
            let mut percent = (options.wear * 100.0).round() as i32;
            if axcenity_editor_kit::numeric::slider(ui, "road wear", &mut percent, 0..=100, "%")
                .changed()
            {
                options.wear = (f64::from(percent) / 100.0).clamp(0.0, 1.0);
            }
            ui.end_row();
        });
}

/// The rows for what lies beside a road's sidewalk: its planting strip,
/// tree grates and curb ramps.
fn walk_options(
    ui: &mut egui::Ui,
    options: &mut RoadOptions,
    row: impl Fn(&mut egui::Ui, &str, &str, &str),
) {
    row(
        ui,
        tr("Planting strip"),
        "Verge",
        tr(
            "A strip of grass, mulch or brick pavers between the curb and the sidewalk, \
            for trees, lamps and signs (0.9 to 1.8 m is usual). 0 for none.",
        ),
    );
    length_box(ui, &mut options.verge, 0.0, 20.0);
    ui.end_row();
    if options.verge > 0.0 {
        row(
            ui,
            tr("Strip"),
            "VergeSurface",
            tr("What the planting strip is."),
        );
        ui.horizontal_wrapped(|ui| {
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
        if options.verge_surface == VergeSurface::Pavers {
            row(
                ui,
                tr("Tree grates"),
                "TreeGrateSpacing",
                tr("Cast iron tree grates in the paver strip, this far apart. 0 for none."),
            );
            length_box(ui, &mut options.tree_grates, 0.0, 200.0);
            ui.end_row();
            if options.tree_grates > 0.0 {
                row(
                    ui,
                    tr("Grate shape"),
                    "TreeGrateShape",
                    tr("The shape of the tree grates."),
                );
                ui.horizontal_wrapped(|ui| {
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
        }
    }
    if options.curbs {
        row(
            ui,
            tr("Curb ramps"),
            "CurbRamps",
            tr(
                "At each corner where two curbed roads meet, a ramp down to the street \
                with a yellow pad of bumps a cane or a foot can feel.",
            ),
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
fn junction_options(
    ui: &mut egui::Ui,
    options: &mut RoadOptions,
    row: impl Fn(&mut egui::Ui, &str, &str, &str),
) {
    row(
        ui,
        tr("At junctions"),
        "JunctionControl",
        tr("What stands where this road meets a bigger one. \
            A junction gets the more of what its two roads ask for."),
    );
    ui.horizontal_wrapped(|ui| {
        for (kind, name, tip) in [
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
        ] {
            ui.selectable_value(&mut options.junctions, kind, name)
                .tip(scripted(tip, "JunctionControl"));
        }
    });
    ui.end_row();
}

/// The rows for a road's bike lanes, widening the road to fit them.
fn bike_options(
    ui: &mut egui::Ui,
    options: &mut RoadOptions,
    row: impl Fn(&mut egui::Ui, &str, &str, &str),
) {
    row(
        ui,
        tr("Bike lanes"),
        "BikeLanes",
        tr(
            "A 1.5 m bike lane along each edge, with a bicycle symbol and an arrow. \
            The road widens to keep each lane for cars at least 3 m.",
        ),
    );
    ui.horizontal_wrapped(|ui| {
        for (kind, name, tip) in [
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
        ] {
            ui.selectable_value(&mut options.bike_lanes, kind, name)
                .tip(tip);
        }
    });
    ui.end_row();
    if options.bike_lanes == BikeLane::None {
        return;
    }
    row(
        ui,
        tr("Green lanes"),
        "BikeLaneGreen",
        tr("Paint the bike lanes green."),
    );
    crate::widgets::toggle(ui, &mut options.bike_lane_green);
    ui.end_row();
    row(
        ui,
        tr("Through junctions"),
        "BikeLaneJunctions",
        tr(
            "Carry the bike lanes on through junctions as dotted lines, with dashes of green when they're green, where cars cross them.",
        ),
    );
    crate::widgets::toggle(ui, &mut options.bike_lane_junctions);
    ui.end_row();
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

fn enum_value(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// What stands along the next road's edges: a barrier, a barrier down
/// the middle, streetlights and retaining walls.
fn roadside_options(ui: &mut egui::Ui, options: &mut RoadOptions) {
    crate::widgets::section_label(ui, tr("Roadside"));
    ui.label(tr("Barrier")).on_hover_text(scripted(
        tr("What keeps cars on the road along its edges."),
        "Barrier",
    ));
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
                paint_barrier(painter, rect, barrier)
            })
            .clicked()
            {
                options.barrier = barrier;
            }
        }
    });
    if options.barrier != Barrier::None {
        sides_row(ui, "BarrierSides", &mut options.barrier_sides, false);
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
            ui.label(tr("Ends"))
                .on_hover_text(scripted(tr("How each run of rail ends."), "BarrierEnds"));
            for (choice, name, tip) in ends {
                ui.selectable_value(&mut options.barrier_ends, choice, name)
                    .tip(scripted(tip, "BarrierEnds"));
            }
        });
    }
    ui.add_space(4.0);
    ui.label(tr("Streetlights")).on_hover_text(scripted(
        tr("Lights along the road that shine at night."),
        "StreetLights",
    ));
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
            let on = options.lights == light;
            if prop_tile(ui, on, name, tip, |painter, rect| {
                paint_light(painter, rect, light)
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
    if options.lights != Lights::None {
        sides_row(ui, "StreetLightSides", &mut options.light_sides, true);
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
            ui.label(tr("Pole base")).on_hover_text(scripted(
                tr("What each streetlight pole stands on."),
                "StreetLightBase",
            ));
            for (choice, name, tip) in bases {
                ui.selectable_value(&mut options.light_base, choice, name)
                    .tip(scripted(tip, "StreetLightBase"));
            }
        });
    }
    ui.add_space(4.0);
    delineator_options(ui, options);
    if options.paved() {
        ui.add_space(4.0);
        gantry_options(ui, options);
        ui.add_space(4.0);
        milepost_options(ui, options);
    }
    ui.add_space(4.0);
    let row = |ui: &mut egui::Ui, name: &str, script: &str, tip: &str| {
        ui.label(name).on_hover_text(scripted(tip, script));
    };
    egui::Grid::new("road roadside")
        .num_columns(2)
        .spacing(vec2(10.0, 6.0))
        .show(ui, |ui| {
            if options.lights != Lights::None {
                row(
                    ui,
                    tr("Light spacing"),
                    "StreetLightSpacing",
                    tr("How far apart the streetlights on one side are."),
                );
                length_box(ui, &mut options.light_spacing, 10.0, 1000.0);
                ui.end_row();
            }
            if options.paved() {
                row(
                    ui,
                    tr("Middle barrier"),
                    "MedianBarrier",
                    tr("A concrete barrier down the middle, between the two ways."),
                );
                crate::widgets::toggle(ui, &mut options.median);
                ui.end_row();
            }
            if options.barrier.is_concrete() || (options.paved() && options.median) {
                row(
                    ui,
                    tr("Barrier ends"),
                    "BarrierCushions",
                    tr("What shields a concrete barrier's end where traffic comes towards it."),
                );
                cushion_choices(ui, &mut options.cushions);
                ui.end_row();
            }
            row(
                ui,
                tr("Retaining walls"),
                "RetainingWalls",
                tr("A concrete wall wherever the ground beside the road is higher than it, holding the hill back."),
            );
            crate::widgets::toggle(ui, &mut options.walls);
            ui.end_row();
        });
    utility_options(ui, options);
}

/// The Roadside section's utility poles: their kind as tiles, their
/// edges and how far apart they stand.
fn utility_options(ui: &mut egui::Ui, options: &mut RoadOptions) {
    ui.add_space(4.0);
    ui.label(tr("Utility poles")).on_hover_text(scripted(
        tr("Power and phone poles beside the road, with their lines hanging from pole to pole."),
        "UtilityPoles",
    ));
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
                paint_poles(painter, rect, kind)
            })
            .clicked()
            {
                options.poles = kind;
            }
        }
    });
    if options.poles == Poles::None {
        return;
    }
    sides_row(ui, "UtilityPoleSides", &mut options.pole_sides, false);
    egui::Grid::new("road utility poles")
        .num_columns(2)
        .spacing(vec2(10.0, 6.0))
        .show(ui, |ui| {
            ui.label(tr("Pole spacing")).on_hover_text(scripted(
                tr("How far apart the poles on one side are. Real lines are strung 30 to 50 m apart."),
                "UtilityPoleSpacing",
            ));
            length_box(ui, &mut options.pole_spacing, 40.0, 400.0);
            ui.end_row();
        });
}

/// A utility pole tile's picture: a pole with its crossarm and two
/// lines sagging away from it.
fn paint_poles(painter: &egui::Painter, rect: Rect, poles: Poles) {
    let ground = paint_roadside(painter, rect);
    let x = rect.min.x + rect.width() * 0.62;
    let (pole, arm) = match poles {
        Poles::None => return,
        Poles::Wood => (
            Color32::from_rgb(112, 86, 62),
            Color32::from_rgb(132, 118, 100),
        ),
        Poles::Concrete => (Color32::from_rgb(178, 176, 170), STEEL),
    };
    let top = rect.min.y + 8.0;
    painter.line_segment(
        [Pos2::new(x, ground), Pos2::new(x, top)],
        Stroke::new(3.0, pole),
    );
    let arm_y = top + 3.0;
    painter.line_segment(
        [Pos2::new(x - 13.0, arm_y), Pos2::new(x + 13.0, arm_y)],
        Stroke::new(2.0, arm),
    );
    let wire = Stroke::new(1.0, Color32::from_rgb(70, 72, 74));
    for (dx, dy) in [
        (-11.0, -2.0),
        (11.0, -2.0),
        (5.0, -2.0),
        (3.0, 9.0),
        (3.0, 18.0),
    ] {
        let from = Pos2::new(x + dx, arm_y + dy);
        let away = Pos2::new(rect.min.x + 4.0, from.y + 2.0);
        let middle = Pos2::new((from.x + away.x) / 2.0, from.y + 5.0);
        painter.add(egui::Shape::line(vec![from, middle, away], wire));
        let back = Pos2::new(rect.max.x - 2.0, from.y + 1.5);
        painter.add(egui::Shape::line(
            vec![from, Pos2::new((from.x + back.x) / 2.0, from.y + 3.0), back],
            wire,
        ));
    }
    // The transformer can, hanging below the arm.
    painter.rect_filled(
        Rect::from_x_y_ranges(x - 9.0..=x - 3.5, arm_y + 6.0..=arm_y + 14.0),
        1.5,
        Color32::from_rgb(150, 160, 156),
    );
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
    ui.horizontal_wrapped(|ui| {
        for (choice, name, tip) in choices {
            ui.selectable_value(cushions, choice, name)
                .tip(scripted(tip, "BarrierCushions"));
        }
    });
}

/// Which edges a prop stands on. Right and left are as seen going from
/// the road's first point; `staggered` offers taking turns too.
fn sides_row(ui: &mut egui::Ui, script: &str, sides: &mut Sides, staggered: bool) {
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
        for (choice, name, tip) in choices {
            if choice == Sides::Staggered && !staggered {
                continue;
            }
            ui.selectable_value(sides, choice, name)
                .tip(scripted(tip, script));
        }
    });
}

/// A roadside tile: `paint`'s picture, its name under it, lit while it's
/// picked.
fn prop_tile(
    ui: &mut egui::Ui,
    on: bool,
    name: &str,
    tip: &str,
    paint: impl FnOnce(&egui::Painter, Rect),
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(PROP_TILE, egui::Sense::click());
    let visuals = ui.visuals();
    let accent = crate::theme::palette(ui.ctx()).accent;
    let stroke = if on {
        Stroke::new(2.0, accent)
    } else if response.hovered() {
        visuals.widgets.hovered.bg_stroke
    } else {
        visuals.widgets.inactive.bg_stroke
    };
    let painter = ui.painter_at(rect.expand(2.0));
    let fill = if on {
        accent.gamma_multiply(0.18)
    } else {
        visuals.extreme_bg_color
    };
    painter.rect(rect, 6.0, fill, stroke, egui::StrokeKind::Inside);
    let picture = Rect::from_min_size(rect.min + vec2(6.0, 6.0), vec2(rect.width() - 12.0, 38.0));
    paint(&painter, picture);
    painter.text(
        Pos2::new(rect.center().x, rect.max.y - 13.0),
        egui::Align2::CENTER_CENTER,
        name,
        egui::FontId::proportional(crate::theme::type_scale::BODY),
        visuals.text_color(),
    );
    response.on_hover_text(tip)
}

const SKY: Color32 = Color32::from_rgb(150, 186, 222);
const VERGE: Color32 = Color32::from_rgb(90, 125, 58);
const ROAD: Color32 = Color32::from_rgb(74, 74, 76);
const STEEL: Color32 = Color32::from_rgb(150, 156, 164);
const BARRIER_CONCRETE: Color32 = Color32::from_rgb(196, 192, 182);
const LAMP: Color32 = Color32::from_rgb(255, 222, 170);

/// A roadside picture's sky and ground: the road's edge on the left, the
/// verge beyond it. Gives the ground's height.
fn paint_roadside(painter: &egui::Painter, rect: Rect) -> f32 {
    painter.rect_filled(rect, 3.0, SKY);
    let ground = rect.max.y - 8.0;
    let verge = Rect::from_x_y_ranges(rect.x_range(), ground..=rect.max.y);
    painter.rect_filled(verge, 0.0, VERGE);
    let road = Rect::from_x_y_ranges(
        rect.min.x..=rect.min.x + rect.width() * 0.3,
        ground..=rect.max.y,
    );
    painter.rect_filled(road, 0.0, ROAD);
    ground
}

/// `barrier` seen from the road: a guardrail on its posts, or a concrete
/// barrier's sloped cross-section.
fn paint_barrier(painter: &egui::Painter, rect: Rect, barrier: Barrier) {
    let ground = paint_roadside(painter, rect);
    match barrier {
        Barrier::None => {}
        Barrier::ThrieBeam => {
            let (left, right) = (rect.min.x + 4.0, rect.max.x - 4.0);
            for k in 0..3 {
                let x = left + 6.0 + (right - left - 12.0) * k as f32 / 2.0;
                painter.rect_filled(
                    Rect::from_x_y_ranges(x - 2.0..=x + 2.0, ground - 18.0..=ground),
                    0.0,
                    STEEL.gamma_multiply(0.8),
                );
            }
            // A taller beam, its three ridges as grooves between them, and
            // a crash head at its near end.
            painter.rect_filled(
                Rect::from_x_y_ranges(left..=right, ground - 20.0..=ground - 10.0),
                1.0,
                STEEL,
            );
            for groove in [ground - 16.5, ground - 13.5] {
                painter.line_segment(
                    [Pos2::new(left, groove), Pos2::new(right, groove)],
                    Stroke::new(1.0, Color32::from_rgb(96, 102, 110)),
                );
            }
        }
        Barrier::Guardrail => {
            let (left, right) = (rect.min.x + 4.0, rect.max.x - 4.0);
            for k in 0..3 {
                let x = left + 6.0 + (right - left - 12.0) * k as f32 / 2.0;
                painter.rect_filled(
                    Rect::from_x_y_ranges(x - 2.0..=x + 2.0, ground - 16.0..=ground),
                    0.0,
                    STEEL.gamma_multiply(0.8),
                );
            }
            // The beam, its ends bending down into the ground.
            let beam = [
                Pos2::new(left - 2.0, ground),
                Pos2::new(left + 4.0, ground - 13.0),
                Pos2::new(right - 4.0, ground - 13.0),
                Pos2::new(right + 2.0, ground),
            ];
            painter.add(egui::Shape::line(beam.to_vec(), Stroke::new(5.0, STEEL)));
            painter.line_segment(
                [
                    Pos2::new(left + 4.0, ground - 13.0),
                    Pos2::new(right - 4.0, ground - 13.0),
                ],
                Stroke::new(1.0, Color32::from_rgb(96, 102, 110)),
            );
        }
        Barrier::Cable => {
            let (left, right) = (rect.min.x + 4.0, rect.max.x - 4.0);
            for k in 0..4 {
                let x = left + 4.0 + (right - left - 8.0) * k as f32 / 3.0;
                painter.line_segment(
                    [Pos2::new(x, ground), Pos2::new(x, ground - 20.0)],
                    Stroke::new(1.5, STEEL.gamma_multiply(0.8)),
                );
                painter.line_segment(
                    [Pos2::new(x, ground - 17.0), Pos2::new(x, ground - 20.0)],
                    Stroke::new(1.5, Color32::WHITE),
                );
            }
            // Four ropes, coming down to the anchor at the near end.
            for k in 0..4 {
                let high = 9.0 + 3.0 * k as f32;
                painter.add(egui::Shape::line(
                    vec![
                        Pos2::new(left - 2.0, ground - 1.0),
                        Pos2::new(left + 10.0, ground - high),
                        Pos2::new(right + 2.0, ground - high),
                    ],
                    Stroke::new(1.0, Color32::from_rgb(150, 156, 164)),
                ));
            }
            painter.rect_filled(
                Rect::from_x_y_ranges(left - 5.0..=left + 1.0, ground - 2.0..=ground),
                0.0,
                BARRIER_CONCRETE,
            );
        }
        Barrier::WaterFilled => {
            let (left, right) = (rect.min.x + 2.0, rect.max.x - 2.0);
            let each = (right - left) / 3.0;
            for k in 0..3 {
                let a = left + each * k as f32 + 1.0;
                let b = a + each - 2.0;
                let colour = if k % 2 == 0 {
                    Color32::from_rgb(238, 98, 24)
                } else {
                    Color32::from_rgb(232, 232, 226)
                };
                painter.add(egui::Shape::convex_polygon(
                    vec![
                        Pos2::new(a, ground),
                        Pos2::new(b, ground),
                        Pos2::new(b, ground - 18.0),
                        Pos2::new(b - 2.0, ground - 20.0),
                        Pos2::new(a + 2.0, ground - 20.0),
                        Pos2::new(a, ground - 18.0),
                    ],
                    colour,
                    Stroke::new(1.0, colour.gamma_multiply(0.75)),
                ));
                // Its two fork pockets.
                for share in [0.27, 0.73] {
                    let x = a + (b - a) * share;
                    painter.rect_filled(
                        Rect::from_x_y_ranges(x - 3.0..=x + 3.0, ground - 4.0..=ground - 1.0),
                        0.0,
                        Color32::from_black_alpha(110),
                    );
                }
            }
        }
        Barrier::ConcreteBarrier | Barrier::FShape | Barrier::ConstantSlope => {
            let x = rect.center().x;
            // Half the profile across, (out from the middle, up), as the
            // shapes really are: the Jersey's high slope break, the
            // F-shape's lower one and taller face, one straight slope.
            let half: &[(f32, f32)] = match barrier {
                Barrier::ConcreteBarrier => &[(13.0, 0.0), (13.0, 3.0), (7.0, 9.0), (4.0, 24.0)],
                Barrier::FShape => &[(14.0, 0.0), (14.0, 3.0), (9.0, 7.0), (5.0, 31.0)],
                _ => &[(12.0, 0.0), (4.0, 31.0)],
            };
            let profile: Vec<Pos2> = half
                .iter()
                .map(|&(out, up)| Pos2::new(x - out, ground - up))
                .chain(
                    half.iter()
                        .rev()
                        .map(|&(out, up)| Pos2::new(x + out, ground - up)),
                )
                .collect();
            painter.add(egui::Shape::convex_polygon(
                profile,
                BARRIER_CONCRETE,
                Stroke::new(1.0, Color32::from_rgb(150, 146, 138)),
            ));
        }
    }
}

/// The least spacing the panel gives high masts, units (150 m).
const HIGH_MAST_SPACING: f64 = 430.0;

/// `lights` from the road: a tall pole with its arm reaching left over
/// the road, a short post with a lantern, or a high mast crowned with
/// floodlights.
fn paint_light(painter: &egui::Painter, rect: Rect, lights: Lights) {
    let ground = paint_roadside(painter, rect);
    let x = rect.min.x + rect.width() * 0.68;
    match lights {
        Lights::None => {}
        Lights::Arm => {
            let top = rect.min.y + 5.0;
            let pole = Stroke::new(2.5, STEEL);
            painter.line_segment([Pos2::new(x, ground), Pos2::new(x, top + 3.0)], pole);
            let reach = x - 24.0;
            painter.add(egui::Shape::line(
                vec![
                    Pos2::new(x, top + 3.0),
                    Pos2::new(x - 3.0, top),
                    Pos2::new(reach, top),
                ],
                Stroke::new(2.0, STEEL),
            ));
            painter.rect_filled(
                Rect::from_x_y_ranges(reach - 5.0..=reach + 3.0, top - 1.0..=top + 3.0),
                1.0,
                STEEL,
            );
            painter.circle_filled(Pos2::new(reach - 1.0, top + 4.0), 2.5, LAMP);
        }
        Lights::HighMast => {
            let top = rect.min.y + 6.0;
            painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(x - 2.5, ground),
                    Pos2::new(x + 2.5, ground),
                    Pos2::new(x + 1.0, top),
                    Pos2::new(x - 1.0, top),
                ],
                STEEL,
                Stroke::NONE,
            ));
            painter.line_segment(
                [Pos2::new(x - 7.0, top + 1.0), Pos2::new(x + 7.0, top + 1.0)],
                Stroke::new(1.5, STEEL),
            );
            for dx in [-7.0, -3.5, 3.5, 7.0] {
                painter.rect_filled(
                    Rect::from_center_size(Pos2::new(x + dx, top + 3.0), vec2(3.0, 2.5)),
                    0.5,
                    LAMP,
                );
            }
        }
        Lights::Lantern => {
            let black = Color32::from_rgb(34, 34, 36);
            let top = ground - 22.0;
            painter.line_segment(
                [Pos2::new(x, ground), Pos2::new(x, top)],
                Stroke::new(2.5, black),
            );
            painter.rect_filled(
                Rect::from_x_y_ranges(x - 3.0..=x + 3.0, ground - 3.0..=ground),
                0.0,
                black,
            );
            let glass = Rect::from_x_y_ranges(x - 4.0..=x + 4.0, top - 9.0..=top);
            painter.rect_filled(glass, 1.0, LAMP);
            painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(x - 6.0, top - 9.0),
                    Pos2::new(x, top - 14.0),
                    Pos2::new(x + 6.0, top - 9.0),
                ],
                black,
                Stroke::NONE,
            ));
        }
    }
}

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
fn gantry_options(ui: &mut egui::Ui, options: &mut RoadOptions) {
    ui.label(tr("Sign gantries")).on_hover_text(scripted(
        tr("Steel frames over the road that carry overhead signs and signals."),
        "Gantries",
    ));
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
                paint_gantry(painter, rect, kind)
            })
            .clicked()
            {
                options.gantries = kind;
            }
        }
    });
    if options.gantries != Gantries::None {
        ui.horizontal(|ui| {
            ui.label(tr("Gantry spacing")).on_hover_text(scripted(
                tr("How far apart the gantries are along the road."),
                "GantrySpacing",
            ));
            length_box(ui, &mut options.gantry_spacing, 60.0, 5000.0);
        });
        ui.horizontal(|ui| {
            ui.label(tr("Catwalk")).on_hover_text(scripted(
                tr("A walkway with a rail along each gantry's front, for servicing a message board."),
                "GantryCatwalk",
            ));
            crate::widgets::toggle(ui, &mut options.gantry_catwalk);
        });
    }
}

fn mileposts_name(mileposts: Mileposts) -> &'static str {
    match mileposts {
        Mileposts::None => "None",
        Mileposts::Miles => "Miles",
        Mileposts::Tenths => "Tenths",
    }
}

/// The milepost tiles, and with mileposts the mile the road starts at.
fn milepost_options(ui: &mut egui::Ui, options: &mut RoadOptions) {
    ui.label(tr("Mileposts")).on_hover_text(scripted(
        tr("Small green signs along the right edge that count the miles, so a place on the road can be found."),
        "Mileposts",
    ));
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
                paint_milepost(painter, rect, kind)
            })
            .clicked()
            {
                options.mileposts = kind;
            }
        }
    });
    if options.mileposts != Mileposts::None {
        ui.horizontal(|ui| {
            ui.label(tr("Starts at mile")).on_hover_text(scripted(
                tr("The mile the road starts at: its mileposts count on from it."),
                "MilepostStart",
            ));
            ui.add(
                egui::DragValue::new(&mut options.milepost_start)
                    .range(0.0..=999.0)
                    .speed(0.1)
                    .max_decimals(1),
            );
        });
    }
}

/// `kind` beside the road: a green plate on a post, its stacked digits.
fn paint_milepost(painter: &egui::Painter, rect: Rect, kind: Mileposts) {
    painter.rect_filled(rect, 3.0, SKY);
    let ground = rect.max.y - 8.0;
    painter.rect_filled(
        Rect::from_x_y_ranges(rect.x_range(), ground..=rect.max.y),
        0.0,
        VERGE,
    );
    if kind == Mileposts::None {
        return;
    }
    let x = rect.center().x;
    let lines = if kind == Mileposts::Tenths { 4.0 } else { 3.0 };
    let plate = Rect::from_x_y_ranges(
        x - 5.0..=x + 5.0,
        rect.min.y + 6.0..=rect.min.y + 6.0 + lines * 6.0,
    );
    painter.line_segment(
        [Pos2::new(x, ground), Pos2::new(x, plate.max.y)],
        Stroke::new(2.0, STEEL),
    );
    painter.rect_filled(plate, 1.5, Color32::from_rgb(0, 106, 64));
    painter.rect_stroke(
        plate.shrink(1.0),
        1.0,
        Stroke::new(0.8, Color32::WHITE),
        egui::StrokeKind::Inside,
    );
    for k in 1..lines as usize {
        let y = plate.min.y + 6.0 * k as f32 + 3.0;
        painter.line_segment(
            [Pos2::new(x - 1.5, y), Pos2::new(x + 1.5, y)],
            Stroke::new(1.2, Color32::WHITE),
        );
    }
}

/// `kind` seen down the road: a truss over it on its legs.
fn paint_gantry(painter: &egui::Painter, rect: Rect, kind: Gantries) {
    painter.rect_filled(rect, 3.0, SKY);
    let ground = rect.max.y - 8.0;
    painter.rect_filled(
        Rect::from_x_y_ranges(rect.x_range(), ground..=rect.max.y),
        0.0,
        VERGE,
    );
    let (left, right) = (rect.min.x + 6.0, rect.max.x - 6.0);
    painter.rect_filled(
        Rect::from_x_y_ranges(left + 4.0..=right - 4.0, ground..=rect.max.y),
        0.0,
        ROAD,
    );
    let (low, high) = (rect.min.y + 14.0, rect.min.y + 7.0);
    let thin = Stroke::new(1.0, STEEL);
    let leg = Stroke::new(2.5, STEEL);
    let truss = |from: f32, to: f32| {
        painter.line_segment(
            [Pos2::new(from, low), Pos2::new(to, low)],
            Stroke::new(1.5, STEEL),
        );
        painter.line_segment(
            [Pos2::new(from, high), Pos2::new(to, high)],
            Stroke::new(1.5, STEEL),
        );
        let panels = ((to - from).abs() / 6.0).round().max(2.0) as usize;
        for k in 0..panels {
            let a = from + (to - from) * k as f32 / panels as f32;
            let b = from + (to - from) * (k + 1) as f32 / panels as f32;
            let (y0, y1) = if k % 2 == 0 { (low, high) } else { (high, low) };
            painter.line_segment([Pos2::new(a, y0), Pos2::new(b, y1)], thin);
        }
    };
    match kind {
        Gantries::None => {}
        Gantries::SignBridge => {
            truss(left, right);
            for x in [left, right] {
                painter.line_segment([Pos2::new(x, ground), Pos2::new(x, high - 2.0)], leg);
            }
        }
        Gantries::Cantilever => {
            let middle = rect.center().x;
            truss(right, middle - 4.0);
            painter.line_segment(
                [Pos2::new(right, ground), Pos2::new(right, high - 2.0)],
                leg,
            );
        }
    }
}

fn delineator_options(ui: &mut egui::Ui, options: &mut RoadOptions) {
    ui.label(tr("Edge posts")).on_hover_text(scripted(
        tr("Posts marking the edges where there's no barrier, so they show at night and in snow."),
        "Delineators",
    ));
    let kinds = [
        (
            Delineators::None,
            tr("None"),
            tr("No posts along the edges."),
        ),
        (
            Delineators::WhitePosts,
            tr("White posts"),
            tr(
                "White flexible posts with reflective bands, which bend when hit (WhitePosts in scripts).",
            ),
        ),
        (
            Delineators::YellowPosts,
            tr("Yellow posts"),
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
                paint_delineators(painter, rect, kind)
            })
            .clicked()
            {
                options.delineators = kind;
            }
        }
    });
    if options.delineators != Delineators::None {
        sides_row(ui, "DelineatorSides", &mut options.delineator_sides, false);
        ui.horizontal(|ui| {
            ui.label(tr("Post spacing")).on_hover_text(scripted(
                tr("How far apart the posts are on the straight. On a curve they stand closer, so the bend shows ahead."),
                "DelineatorSpacing",
            ));
            length_box(ui, &mut options.delineator_spacing, 10.0, 1000.0);
        });
    }
}

/// `kind` from the road: three posts going off along the verge, each
/// banded near its top.
fn paint_delineators(painter: &egui::Painter, rect: Rect, kind: Delineators) {
    let ground = paint_roadside(painter, rect);
    let (post, band, tall, wide) = match kind {
        Delineators::None => return,
        Delineators::WhitePosts => (
            Color32::from_rgb(232, 232, 226),
            Color32::from_rgb(160, 168, 178),
            20.0,
            3.0,
        ),
        Delineators::YellowPosts => (
            Color32::from_rgb(240, 190, 30),
            Color32::from_rgb(244, 244, 238),
            20.0,
            3.0,
        ),
        Delineators::SnowPoles => (
            Color32::from_rgb(236, 92, 20),
            Color32::from_rgb(232, 234, 236),
            30.0,
            1.5,
        ),
    };
    for k in 0..3 {
        let x = rect.min.x + rect.width() * (0.42 + 0.2 * k as f32);
        let shrink = 1.0 - 0.15 * k as f32;
        let top = ground - tall * shrink;
        let half = wide * shrink;
        painter.rect_filled(
            Rect::from_x_y_ranges(x - half..=x + half, top..=ground),
            1.0,
            post,
        );
        for (from, to) in [(0.08, 0.2), (0.27, 0.39)] {
            let reach = tall * shrink;
            painter.rect_filled(
                Rect::from_x_y_ranges(x - half..=x + half, top + reach * from..=top + reach * to),
                0.0,
                band,
            );
        }
        if kind != Delineators::SnowPoles {
            painter.rect_filled(
                Rect::from_x_y_ranges(x - 2.5 * half..=x + 2.5 * half, ground - 2.0..=ground),
                1.0,
                Color32::from_rgb(24, 24, 26),
            );
        }
    }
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

/// A kind's tile: its picture from above, its name under it, lit while
/// it's being drawn. The tip says what it is for and how wide it is.
fn kind_tile(ui: &mut egui::Ui, kind: PathPreset, on: bool, enabled: bool) -> egui::Response {
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(TILE, sense);
    let visuals = ui.visuals();
    let accent = crate::theme::palette(ui.ctx()).accent;
    let stroke = if on {
        Stroke::new(2.0, accent)
    } else if response.hovered() {
        visuals.widgets.hovered.bg_stroke
    } else {
        visuals.widgets.inactive.bg_stroke
    };
    let painter = ui.painter_at(rect.expand(2.0));
    let fill = if on {
        accent.gamma_multiply(0.18)
    } else {
        visuals.extreme_bg_color
    };
    painter.rect(rect, 6.0, fill, stroke, egui::StrokeKind::Inside);
    let picture = Rect::from_min_size(rect.min + vec2(8.0, 8.0), vec2(rect.width() - 16.0, 46.0));
    paint_kind(&painter, picture, kind);
    // A long name (or a long translation) is drawn smaller to fit.
    let name = super::road_preset_label(kind);
    let room = rect.width() - 8.0;
    let mut size = crate::theme::type_scale::BODY;
    let galley = |size: f32| {
        painter.layout_no_wrap(
            name.to_owned(),
            egui::FontId::proportional(size),
            visuals.text_color(),
        )
    };
    let mut text = galley(size);
    if text.size().x > room {
        size *= room / text.size().x;
        text = galley(size);
    }
    painter.galley(
        Pos2::new(rect.center().x, rect.max.y - 15.0) - text.size() / 2.0,
        text,
        visuals.text_color(),
    );
    let width = lengths::text(f64::from(RoadOptions::of(kind).overall_width()));
    let tip = format!(
        "{}\n{}",
        tr(super::road_preset_hint(kind)),
        tr_args("{width} wide, edge to edge.", &[("width", &width)])
    );
    response.on_hover_text(tip)
}

/// `kind` seen from above in `rect`, running up the picture: the ground,
/// its surface, curbs, sidewalks and paint, all to one scale.
pub(crate) fn paint_kind(painter: &egui::Painter, rect: Rect, kind: PathPreset) {
    const GRASS: Color32 = Color32::from_rgb(90, 125, 58);
    const ASPHALT: Color32 = Color32::from_rgb(74, 74, 76);
    const CONCRETE: Color32 = Color32::from_rgb(184, 180, 172);
    const CURB: Color32 = Color32::from_rgb(205, 205, 200);
    const WALK: Color32 = Color32::from_rgb(216, 207, 184);
    const DIRT: Color32 = Color32::from_rgb(138, 106, 70);
    const GRAVEL: Color32 = Color32::from_rgb(154, 145, 131);
    const YELLOW: Color32 = Color32::from_rgb(237, 189, 31);
    const SETTS: Color32 = Color32::from_rgb(112, 110, 104);
    const SETT_JOINT: Color32 = Color32::from_rgb(78, 76, 72);
    const BOARDS: Color32 = Color32::from_rgb(166, 132, 94);
    const BOARD_GAP: Color32 = Color32::from_rgb(60, 48, 36);
    const BARRIER: Color32 = Color32::from_rgb(214, 212, 205);
    // A road wider than the tiles' scale (a highway) runs off its edges.
    let painter = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    let painter = &painter;
    painter.rect_filled(rect, 3.0, GRASS);
    let properties = kind.properties();
    let get = |name: &str| {
        properties
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, value)| value.clone())
    };
    let number = |name: &str| get(name).and_then(|v| v.as_number()).unwrap_or(0.0) as f32;
    let item = |name: &str| match get(name) {
        Some(Value::EnumItem(item)) => item.item,
        _ => String::new(),
    };
    let scale = rect.width() / WIDEST;
    let x = rect.center().x;
    let band = |half_from: f32, half_to: f32, color: Color32| {
        for side in [-1.0, 1.0] {
            let (a, b) = (x + side * half_from * scale, x + side * half_to * scale);
            painter.rect_filled(
                Rect::from_x_y_ranges(a.min(b)..=a.max(b), rect.y_range()),
                0.0,
                color,
            );
        }
    };
    let half = number("Width") / 2.0;
    let surface = item("Surface");
    if surface == "None" {
        let color = if get("Layer") == Some(Value::String("Dirt".into())) {
            DIRT
        } else {
            GRAVEL
        };
        band(0.0, half, color);
        return;
    }
    let mut out = half;
    if get("Curbs") == Some(Value::Bool(true)) {
        let curb = axcenity_procedural::paths::CURB_WIDTH.max(0.6);
        band(out, out + curb, CURB);
        out += curb;
    }
    let walk = number("SidewalkWidth");
    if walk > 0.0 {
        band(out, out + walk, WALK);
    }
    band(
        0.0,
        half,
        match surface.as_str() {
            "Concrete" => CONCRETE,
            "Cobblestone" => SETTS,
            "Planks" => BOARDS,
            _ => ASPHALT,
        },
    );
    // Rows of setts, or boards, across it.
    let across = |every: f32, color: Color32| {
        let mut y = rect.min.y + every / 2.0;
        while y < rect.max.y {
            painter.line_segment(
                [
                    Pos2::new(x - half * scale, y),
                    Pos2::new(x + half * scale, y),
                ],
                Stroke::new(1.0, color),
            );
            y += every;
        }
    };
    match surface.as_str() {
        "Cobblestone" => across(4.0, SETT_JOINT),
        "Planks" => across(3.0, BOARD_GAP),
        _ => {}
    }
    let median = get("MedianBarrier") == Some(Value::Bool(true));
    let line = |offset: f32, color: Color32, dashed: bool| {
        let at = x + offset * scale;
        if dashed {
            let mut y = rect.min.y + 2.0;
            while y < rect.max.y {
                let end = (y + 7.0).min(rect.max.y);
                painter.line_segment(
                    [Pos2::new(at, y), Pos2::new(at, end)],
                    Stroke::new(1.5, color),
                );
                y += 13.0;
            }
        } else {
            painter.line_segment(
                [Pos2::new(at, rect.min.y), Pos2::new(at, rect.max.y)],
                Stroke::new(1.5, color),
            );
        }
    };
    if median {
        // The barrier down the middle, its yellow lines each side.
        let foot = 0.9 * scale;
        painter.rect_filled(
            Rect::from_x_y_ranges(x - foot..=x + foot, rect.y_range()),
            0.0,
            BARRIER,
        );
        line(-2.4, YELLOW, false);
        line(2.4, YELLOW, false);
    } else {
        match item("CenterLine").as_str() {
            "Dashed" => line(0.0, YELLOW, true),
            "Solid" => line(0.0, YELLOW, false),
            "DoubleSolid" => {
                line(-0.5, YELLOW, false);
                line(0.5, YELLOW, false);
            }
            _ => {}
        }
    }
    let lanes = number("LanesEachWay").max(1.0);
    let (inner, edge) = (if median { 2.4 } else { 0.0 }, half - 0.8);
    for k in 1..lanes as u32 {
        let at = inner + (edge - inner) * k as f32 / lanes;
        line(-at, Color32::WHITE, true);
        line(at, Color32::WHITE, true);
    }
    if get("EdgeLines") == Some(Value::Bool(true)) {
        line(-edge, Color32::WHITE, false);
        line(edge, Color32::WHITE, false);
    }
}
