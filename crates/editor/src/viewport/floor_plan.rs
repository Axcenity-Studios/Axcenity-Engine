//! The Floor Plan tools in the Scene view (world building).
//!
//! While a FloorPlan (or a wall, opening or room in one, or a part one of
//! those made) is selected, its walls are drawn over the scene as lines
//! on its ground with a dot at each corner, and the Floor Plan panel's
//! tools take the left button:
//!
//! - **Select**: drag a corner (every wall end there follows), drag a
//!   wall's line (its corners follow, so the walls joined to it stretch),
//!   or drag an opening along its wall. Anything else clicks through, so
//!   clicking a wall, a frame or a floor selects what made it.
//! - **Wall**: click corner after corner; each click adds a wall from the
//!   last one. Clicking a corner or a wall that's already there joins it
//!   and ends the run, and so do Enter, Escape and a double click.
//! - **Room**: drag a rectangle: four walls and a room inside them.
//! - **Door**, **Window**, **Opening**: click a wall to cut one there.
//!
//! Points snap to corners (within [`CORNER_POINTS`]), to the middles of
//! walls, to walls, to lines through other corners and middles (dashed
//! guides show what they lined up with), to the panel's grid and, while
//! drawing a wall, square or parallel to other walls or to 15° turns;
//! doors and windows to their wall's middle and in line with other
//! openings ([`guides`]). A label by the mouse says what it snapped to.
//! Shift held snaps only to corners (Ctrl is left for copy: shared tool
//! rule 7). The app makes
//! each change ([`PlanAction`]) one undo step.

use axcenity_core::{ClassName, InstanceId, World};
use axcenity_procedural::floor_plan::{
    ColumnShape, JOIN, Layout, Opening, OpeningKind, PRESETS, Plan, Preset, RoofShape, Stair,
    StairShape, chimney_footprint, plan_of, skylight_hole, swings, well,
};
use axcenity_render::glam::{Vec2, Vec3};
use eframe::egui;

/// The old name of [`typed_line::length_of`], kept for tools that read it.
#[allow(unused_imports)]
pub use super::typed_line::length_of as typed_length_of;
use super::typed_line::{self, TypedLine};
use crate::screen::Screen;

mod arrows;
pub mod corner_edit;
mod distances;
pub use corner_edit::PickMode;
pub(crate) mod gutters;
pub use arrows::Target;
pub mod guides;
use guides::{Guide, Guides, NO_GUIDES};
// Shaped tops: an arch's handle.
mod opening_shape;
mod room_arrows;
// Drawn roofs: the Roof tool.
mod roof_draw;
// Roof handles: a selected roof's height, eaves and outline.
mod roof_handles;
// Stair handles and railings at creation: a selected flight's or ramp's
// width, bend, landing height and swing.
mod stair_handles;
// Tab between typed boxes.
mod tab_values;

/// How near the mouse must be to a corner to snap to it, in points.
pub const CORNER_POINTS: f32 = 10.0;
/// How near the mouse must be to a wall's line to snap to it, in points.
const WALL_POINTS: f32 = 8.0;
/// Turns a wall being drawn snaps to.
const ANGLE_STEP: f32 = 15.0;
/// A press that moves less than this is a click, in points.
const CLICK_POINTS: f32 = 3.0;

const LINE_COLOR: egui::Color32 = egui::Color32::from_rgb(120, 210, 255);
const SELECTED_COLOR: egui::Color32 = crate::theme::overlay::SELECTED;
/// A piece being drawn: the shared ghost blue (`super::ghost`).
const GHOST_COLOR: egui::Color32 = super::ghost::FITS;
/// What a click with Select would pick.
const HOVER_COLOR: egui::Color32 = egui::Color32::WHITE;
const CORNER_COLOR: egui::Color32 = egui::Color32::WHITE;
const DOOR_COLOR: egui::Color32 = egui::Color32::from_rgb(230, 150, 80);
const WINDOW_COLOR: egui::Color32 = egui::Color32::from_rgb(140, 220, 255);
const STAIR_COLOR: egui::Color32 = egui::Color32::from_rgb(200, 170, 255);
const RAILING_COLOR: egui::Color32 = egui::Color32::from_rgb(230, 200, 140);
const FENCE_COLOR: egui::Color32 = egui::Color32::from_rgb(190, 215, 150);
const STRUCTURE_COLOR: egui::Color32 = egui::Color32::from_rgb(190, 150, 110);
const SKYLIGHT_COLOR: egui::Color32 = egui::Color32::from_rgb(140, 210, 255);
const PART_EDGE_COLOR: egui::Color32 = egui::Color32::from_rgb(255, 120, 200);
/// Guides: what a point lined up with, in the one snap colour every
/// tool's guides are drawn in (the Move tool's too).
const GUIDE_COLOR: egui::Color32 = crate::theme::overlay::SNAP;
const BELOW_COLOR: egui::Color32 = egui::Color32::from_rgba_premultiplied(70, 90, 110, 120);

/// The Floor Plan panel's tools.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlanTool {
    #[default]
    Select,
    Wall,
    Room,
    Door,
    Window,
    Opening,
    Fixture,
    CeilingLight,
    Bay,
    Balcony,
    Stairs,
    Ramp,
    Railing,
    Fence,
    Column,
    Beam,
    Porch,
    Skylight,
    Chimney,
    Gutter,
    Downspout,
    Roof,
}

impl PlanTool {
    /// Every tool, for the tests that check each has a step in the panel
    /// and a picture card.
    #[cfg_attr(not(test), allow(dead_code))]
    pub const ALL: [PlanTool; 22] = [
        PlanTool::Select,
        PlanTool::Wall,
        PlanTool::Room,
        PlanTool::Door,
        PlanTool::Window,
        PlanTool::Opening,
        PlanTool::Fixture,
        PlanTool::CeilingLight,
        PlanTool::Bay,
        PlanTool::Balcony,
        PlanTool::Stairs,
        PlanTool::Ramp,
        PlanTool::Railing,
        PlanTool::Fence,
        PlanTool::Column,
        PlanTool::Beam,
        PlanTool::Porch,
        PlanTool::Skylight,
        PlanTool::Chimney,
        PlanTool::Gutter,
        PlanTool::Downspout,
        PlanTool::Roof,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PlanTool::Select => "Select",
            PlanTool::Wall => "Wall",
            PlanTool::Room => "Room",
            PlanTool::Door => "Door",
            PlanTool::Window => "Window",
            PlanTool::Opening => "Opening",
            PlanTool::Fixture => "Wall Fixture",
            PlanTool::CeilingLight => "Ceiling Light",
            PlanTool::Bay => "Bay Window",
            PlanTool::Balcony => "Balcony",
            PlanTool::Stairs => "Stairs",
            PlanTool::Ramp => "Ramp",
            PlanTool::Railing => "Railing",
            PlanTool::Fence => "Fence",
            PlanTool::Column => "Column",
            PlanTool::Beam => "Beam",
            PlanTool::Porch => "Porch",
            PlanTool::Skylight => "Skylight",
            PlanTool::Chimney => "Chimney",
            PlanTool::Gutter => "Gutter",
            PlanTool::Downspout => "Downspout",
            PlanTool::Roof => "Draw Roof",
        }
    }

    /// What it does, for its tooltip and the panel's hint.
    pub fn hint(self) -> &'static str {
        match self {
            PlanTool::Select => {
                "Point: drag a corner or an end to move it, or click it to change the angles and lengths meeting there (drag an arc, or click a number and type). Edge: drag a wall's line to move it, or click it, then its length. Face: pull a wall's side or top. Openings and stairs drag in every mode: a selected flight's top arrow sets how high it climbs, its side arrows its width, its dot drags out a bend and the ring at its foot swings it; click one and type a value."
            }
            PlanTool::Wall => {
                "Click to place corners. Corners snap to other corners, the middles of walls and lines in line with them (dashed); a label says what. Click a corner or wall to join it, or press Enter, Escape or double-click to stop. Type a length (12, 3.5m, 12ft 6in) and press Enter to place the next corner that far towards the mouse. Shift: free."
            }
            PlanTool::Room => "Drag a rectangle: four walls and a room inside.",
            PlanTool::Door => {
                "Click a wall to put a door in it. It snaps to the wall's middle and in line with other openings; Shift: free."
            }
            PlanTool::Window => {
                "Click a wall to put a window in it. It snaps to the wall's middle and in line with other windows; Shift: free."
            }
            PlanTool::Opening => "Click a wall to cut a plain opening in it.",
            PlanTool::Fixture => {
                "Pick an electric meter, a hose tap, a dryer vent, an air conditioner, a lantern or a sconce under the tools, then click a wall to put it on the wall's outside there. Its height, color and side, and a lamp's switch, brightness and warmth, are in Properties."
            }
            PlanTool::CeilingLight => {
                "Pick a flush light or a pendant under the tools, then click inside a room to hang it from the ceiling there. It shines a warm light from dusk to dawn; its switch, brightness, warmth and a pendant's drop are in Properties."
            }
            PlanTool::Bay => {
                "Pick an angled bay, a box bay or a bow window under the tools, then click an outside wall: it stands out from the wall there, with the house's windows, trim and roof. Blue where it fits; orange, with the reason, where it doesn't. Its size, base and roof are in Properties."
            }
            PlanTool::Balcony => {
                "Pick a slab, a deck on brackets or a Juliet rail under the tools, then click a door on an upper floor: the balcony goes in front of it, a little wider than the door. Blue where it fits; orange, with the reason, where it doesn't. Its size, railing and look are in Properties."
            }
            PlanTool::Stairs => {
                "Drag from the foot of the stairs up their first flight (for a spiral, from its middle out). They climb to the floor above. To go on with a landing between, drag another flight from the last one's top."
            }
            PlanTool::Ramp => "Click the foot, then each turn. Press Enter to finish.",
            PlanTool::Railing => {
                "Click to place a railing's posts, for a balcony, a porch or round a stairwell. Enter, Escape or double-click stops. Type a length and press Enter to place the next post that far towards the mouse. Shift: free angles."
            }
            PlanTool::Fence => {
                "Click a fence's corners round the yard: it stands on the ground and follows it, with posts a bay apart. Enter, Escape or double-click stops. Type a length and press Enter to place the next corner that far towards the mouse. Shift: free angles. Its style, height and gate are in Properties."
            }
            PlanTool::Column => {
                "Click to stand a column there, as high as the walls, for a porch or an open room. Square or round, its height and its base and cap are in Properties."
            }
            PlanTool::Beam => {
                "Drag from one end of a beam to the other, column to column or wall to wall. Its top is at the walls' tops; set Top, Depth and Width in Properties."
            }
            PlanTool::Porch => {
                "Pick Patio, Deck, Covered Porch or Porch under the tools, then drag along the outside of a wall, from one end to the other. It reaches 6 out; select it to change its floor, posts, railings and roof."
            }
            PlanTool::Skylight => {
                "Click under a sloping roof to put a skylight in the slope above, lined up with its eave. Add a gable or hip roof first; set its size and glass in Properties."
            }
            PlanTool::Chimney => {
                "Click inside the house to run a chimney up through the roof, or just outside a wall to stand one against it from the ground. It rises 3 ft over the roof where it comes through and 2 ft over any roof within 10 ft; set its size, pots and cap in Properties."
            }
            PlanTool::Gutter => {
                "Click an eave to hang a gutter on it, with a downspout at the end nearer the click; click a gutter to take it off. The roof's gutters are placed by hand from then on (Gutters: By Hand), starting from the ones it had."
            }
            PlanTool::Downspout => {
                "Click a gutter to add a downspout there, click a downspout to take it off, or drag one along its gutter to move it. The roof's gutters are placed by hand from then on (Gutters: By Hand)."
            }
            PlanTool::Roof => {
                "Pick a roof type, then drag a rectangle over the building, or click corner after corner for any shape (click the first corner, double-click or press Enter to finish; Escape forgets it). Corners snap to walls, corners and other drawn roofs; Shift or Ctrl: free. It needn't sit on walls: it stands at the walls' height, or set its Base."
            }
        }
    }

    /// The opening it cuts, for Door, Window and Opening.
    pub fn opening(self) -> Option<OpeningKind> {
        match self {
            PlanTool::Door => Some(OpeningKind::Door),
            PlanTool::Window => Some(OpeningKind::Window),
            PlanTool::Opening => Some(OpeningKind::Opening),
            _ => None,
        }
    }
}

/// One end of a wall: the wall, and whether it's its `Start`.
pub type WallEnd = (InstanceId, bool);

/// What the mouse did to a floor plan, for the app to make.
#[derive(Clone, Debug, PartialEq)]
pub enum PlanAction {
    /// Select this wall, opening or room (or the plan).
    Pick(InstanceId),
    /// Walls from each corner to the next (round to the first when
    /// `closed`), on the plan, as one step.
    AddWalls {
        plan: InstanceId,
        corners: Vec<Vec2>,
        closed: bool,
    },
    /// Put each wall end at its place on the plan (a drag: one step).
    SetEnds(Vec<(WallEnd, Vec2)>),
    /// The same, for a selected room's wall pushed or pulled by its arrow
    /// (one step a drag, "Move Room Wall").
    MoveRoomWall(Vec<(WallEnd, Vec2)>),
    /// Move wall ends and other points (stairs, railings, beams, columns:
    /// as [`PlanAction::SetStairPoints`]) together, as one step called
    /// `label`: an angle or a length changed at a corner, with everything
    /// joined there.
    SetPoints {
        walls: Vec<(WallEnd, Vec2)>,
        others: Vec<((InstanceId, bool), Vec2)>,
        label: &'static str,
    },
    /// Cut a new opening into `wall`, `offset` units along it.
    AddOpening {
        plan: InstanceId,
        wall: InstanceId,
        kind: OpeningKind,
        offset: f32,
    },
    /// Put a new fixture (the kind picked, `PlanInput::fixture_kind`) on
    /// `wall`, `offset` units along it.
    AddFixture {
        plan: InstanceId,
        wall: InstanceId,
        offset: f32,
    },
    /// Put a new bay (the kind picked, `PlanInput::bay_kind`) on `wall`,
    /// its middle `offset` units along it.
    AddBay {
        plan: InstanceId,
        wall: InstanceId,
        offset: f32,
    },
    /// Put a new balcony (the kind picked, `PlanInput::balcony_kind`) in
    /// front of `door` on `wall`, or, with no door there, where the mouse
    /// is (its ghost then says to click a door).
    AddBalcony {
        plan: InstanceId,
        wall: InstanceId,
        offset: f32,
        door: Option<InstanceId>,
    },
    /// Slide an opening along its wall (a drag: one step).
    MoveOpening { opening: InstanceId, offset: f32 },
    /// How far an opening's arch rises (a drag of its arch handle, or the
    /// panel's box: one step).
    SetOpeningRise { opening: InstanceId, rise: f32 },
    /// A free-shaped opening's points (`ShapePoints`, written down): a
    /// point dragged or an edge bent (one step a drag), a point added or
    /// taken away. `what` names the step ("Move a point of").
    SetOpeningShape {
        opening: InstanceId,
        points: String,
        what: &'static str,
    },
    /// Resize an opening by one of its edges (a drag: one step): its new
    /// middle along its wall, width, sill and height.
    ResizeOpening {
        opening: InstanceId,
        offset: f32,
        width: f32,
        sill: f32,
        height: f32,
    },
    /// New stairs from `start` (the foot) to `end` (the end of their first
    /// flight), shaped as the Stairs tool says.
    AddStair {
        plan: InstanceId,
        start: Vec2,
        end: Vec2,
    },
    /// A ramp from `start` (its foot) up to `end` (a click with the Ramp
    /// tool after the one at `start`): it carries on from a ramp ending at
    /// `start`.
    AddRamp {
        plan: InstanceId,
        start: Vec2,
        end: Vec2,
    },
    /// Take away the ramp last drawn (Backspace with the Ramp tool).
    RemoveRamp(InstanceId),
    /// A column standing at `at` (a click with the Column tool).
    AddColumn { plan: InstanceId, at: Vec2 },
    /// A skylight in the roof over `at` (a click with the Skylight tool).
    AddSkylight { plan: InstanceId, at: Vec2 },
    /// A chimney at `at`: up through the roof inside the walls, or against
    /// the nearest wall outside them (a click with the Chimney tool).
    AddChimney { plan: InstanceId, at: Vec2 },
    /// A ceiling light (the kind picked, `PlanInput::ceiling_kind`) over
    /// `at` (a click with the Ceiling Light tool).
    AddCeilingLight { plan: InstanceId, at: Vec2 },
    /// A click with the Gutter tool, along `ray`.
    Gutter {
        plan: InstanceId,
        ray: axcenity_scene::Ray,
    },
    /// A click (`from` and `to` the same) or a drag with the Downspout
    /// tool.
    Downspout {
        plan: InstanceId,
        from: axcenity_scene::Ray,
        to: axcenity_scene::Ray,
    },
    /// A beam from `start` to `end` (a drag with the Beam tool).
    AddBeam {
        plan: InstanceId,
        start: Vec2,
        end: Vec2,
    },
    /// A porch along the outside of a wall from `start` to `end` (a drag
    /// with the Porch tool).
    AddPorch {
        plan: InstanceId,
        start: Vec2,
        end: Vec2,
    },
    /// A roof of `shape` over `outline` on the plan (the Roof tool).
    AddRoof {
        plan: InstanceId,
        shape: RoofShape,
        outline: Vec<Vec2>,
    },
    /// A drawn roof's `Outline` (a drag of its corner or side: one step;
    /// a click adding or taking a corner), called `what` and its name.
    SetRoofOutline {
        roof: InstanceId,
        outline: String,
        what: &'static str,
    },
    /// A roof's gable ends chosen by hand (`GableEnds`, a point on each),
    /// its shape too if it changes (a hip roof given a gable end is a
    /// gable roof with ends chosen), as one step called `what` and its
    /// name.
    SetGableEnds {
        roof: InstanceId,
        points: String,
        shape: Option<RoofShape>,
        what: &'static str,
    },
    /// Move ends of stairs (a drag: one step): each stair, whether it's
    /// its Start (else its End), and where it goes. A column's only point
    /// is its Start here.
    SetStairPoints(Vec<((InstanceId, bool), Vec2)>),
    /// A railing from `start` to `end` on the plan, as one step.
    AddRailing {
        plan: InstanceId,
        start: Vec2,
        end: Vec2,
    },
    /// A fence from `start` to `end` on the plan, as one step.
    AddFence {
        plan: InstanceId,
        start: Vec2,
        end: Vec2,
    },
    /// How high a flight of stairs climbs, its own `Rise` (a drag of its
    /// top: one step).
    SetStairRise { stair: InstanceId, rise: f32 },
    /// Set these numbers (a drag of a Move arrow up or down: one step,
    /// called `label`).
    SetNumbers {
        label: &'static str,
        values: Vec<(InstanceId, &'static str, f32)>,
    },
    // Stair handles and railings at creation:
    /// Bend a straight flight of stairs or a ramp piece at `at`: it ends
    /// there and a new piece like it carries on to where it ended, its
    /// climb shared (one step).
    BendRun { piece: InstanceId, at: Vec2 },
    /// Swing the foot of a run's bottom flight or ramp piece round to
    /// `start` (a drag of its ring: one step).
    SwingFoot { piece: InstanceId, start: Vec2 },
}

/// What a point snapped to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SnapKind {
    Corner,
    /// The middle of a wall.
    Middle(InstanceId),
    Wall(InstanceId),
    /// In line with other corners or middles (its guides say which).
    Lined,
    /// A corner of a part's outline seen from above (edge snapping).
    PartCorner,
    /// On a part's outline edge, seen from above, on the plan.
    PartEdge([Vec2; 2]),
    /// An end of a line of the drawing laid under the plan (its underlay).
    DrawingCorner,
    /// On a line of the drawing laid under the plan.
    DrawingEdge([Vec2; 2]),
    Grid,
    Free,
}

/// A point on the plan the mouse is at, snapped.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snapped {
    pub at: Vec2,
    pub kind: SnapKind,
    /// What it lined up with or follows, drawn with it.
    pub guides: Guides,
}

impl Snapped {
    /// What the label by the mouse says it snapped to, if anything.
    pub fn tag(&self) -> Option<String> {
        let on = match self.kind {
            SnapKind::Corner => Some("Corner"),
            SnapKind::Middle(_) => Some("Middle of wall"),
            SnapKind::Wall(_) => Some("On wall"),
            SnapKind::PartCorner => Some("Part corner"),
            SnapKind::PartEdge(_) => Some("Part edge"),
            SnapKind::DrawingCorner => Some("Drawing corner"),
            SnapKind::DrawingEdge(_) => Some("Drawing line"),
            SnapKind::Lined | SnapKind::Grid | SnapKind::Free => None,
        };
        let lined = self
            .guides
            .iter()
            .flatten()
            .any(|g| matches!(g, Guide::Line { .. }));
        let turn = self.guides.iter().flatten().find_map(Guide::turn_text);
        let parts: Vec<&str> = [on, lined.then_some("In line"), turn.as_deref()]
            .into_iter()
            .flatten()
            .collect();
        (!parts.is_empty()).then(|| parts.join(" · "))
    }
}

/// Whether the keys held place points freely: Shift, as in every tool
/// (shared tool rule 7; Ctrl is left for copy).
pub(crate) fn free_key(modifiers: egui::Modifiers) -> bool {
    modifiers.shift
}

#[derive(Clone, Debug, PartialEq)]
enum Drag {
    Corner {
        ends: Vec<WallEnd>,
    },
    Wall {
        first: Vec<WallEnd>,
        second: Vec<WallEnd>,
        from: (Vec2, Vec2),
        grab: Vec2,
    },
    Opening {
        opening: InstanceId,
    },
    /// One edge of a selected opening, to resize it by.
    Edge {
        opening: InstanceId,
        edge: Edge,
    },
    /// Where flights of stairs meet (or one ends): each stair and whether
    /// it's its Start.
    StairPoint {
        ends: Vec<(InstanceId, bool)>,
    },
    /// A selected straight flight's top, to set how high it climbs.
    StairTop {
        stair: InstanceId,
    },
    /// Pressed on nothing of the plan's: the rest of the viewport has it.
    Elsewhere,
}

/// An edge of an opening's hole, seen from outside: the ends along the
/// wall, its top and its sill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Start,
    End,
    Top,
    Sill,
    /// An arch's spring line (`opening_shape.rs`).
    Arch,
    /// A free shape's point, by its place round it, and the middle of the
    /// edge from it to the next (`opening_shape.rs`).
    Point(u8),
    Bend(u8),
}

/// The smallest an opening is resized to, across and up.
const SMALLEST_OPENING: f32 = 0.5;

/// The Floor Plan tools' state, kept while the editor runs.
#[derive(Clone, Debug, PartialEq)]
pub struct PlanInput {
    pub tool: PlanTool,
    /// Units the grid snaps to; 0 is no grid.
    pub grid: f32,
    /// The plan being drawn on and the last corner placed with Wall.
    chain: Option<(InstanceId, Vec2)>,
    /// Where a Room or Stairs drag started.
    room_from: Option<Vec2>,
    /// The points placed in this run of ramps, its foot first, for
    /// Backspace to take back.
    ramp_points: Vec<Vec2>,
    drag: Option<Drag>,
    pressed: bool,
    /// Where the mouse is, snapped, for drawing.
    hover: Option<Snapped>,
    /// Where the pointer was when a click placed one thing (a ceiling
    /// light, skylight, fixture…): its guides stay hidden until it moves.
    placed_at: Option<egui::Pos2>,
    /// The wall and offset a new opening would go, for drawing.
    hover_opening: Option<(InstanceId, f32)>,
    /// Why the opening being placed, slid or resized went where it is.
    opening_note: Option<OpeningNote>,
    /// A drag was let go this frame, which ends its undo step.
    released: bool,
    /// The preset (its place in `PRESETS`) the Door, Window and Opening
    /// tools make, in that order.
    pub presets: [usize; 3],
    /// The shape of stairs the Stairs tool makes, and which way they turn.
    pub stair_shape: StairShape,
    pub stair_turn_left: bool,
    /// The stairs the Stairs tool makes have railings on both sides.
    pub stair_railings: bool,
    // Drawn roofs:
    /// The type of roof the Roof tool draws.
    pub roof_shape: RoofShape,
    /// The corners clicked so far with the Roof tool, for an outline of
    /// any shape.
    roof_points: Vec<Vec2>,
    // Roof handles:
    /// The selected roof's handle being dragged, and the one under the
    /// mouse.
    roof_drag: Option<roof_handles::RoofDrag>,
    roof_hot: Option<roof_handles::Handle>,
    /// The handle clicked, of which roof: typing sets its value.
    roof_picked: Option<(InstanceId, roof_handles::Handle)>,
    /// The view was double-clicked this frame.
    double_clicked: bool,
    /// The outlines of the parts round the plan seen from above, on the
    /// plan, for corners to snap to (edge snapping), worked out each frame
    /// the mouse is over the view.
    part_lines: Vec<[Vec2; 2]>,
    /// How many of `part_lines` are parts'; the rest are the drawing's
    /// laid under the plan (`underlay_lines`).
    parts_end: usize,
    /// The lines of the drawings laid under the plan being edited
    /// (PlanUnderlay, `app/floor_plan_underlay.rs`), on the plan, which
    /// corners snap to as to parts' outlines.
    pub underlay_lines: Vec<[Vec2; 2]>,
    /// The corner or stairs or railing end clicked with Select, whose Move
    /// arrows show.
    pub point: Option<Target>,
    /// What Select's clicks pick: points or whole walls.
    pub pick: PickMode,
    /// The clicked corner's angles and lengths being changed
    /// ([`corner_edit`]).
    pub corner: corner_edit::CornerEdit,
    /// A selected wall's or opening's distances being typed into
    /// ([`distances`]).
    distances: distances::DistanceEdit,
    /// The Move arrows showing (see [`arrows`]), the one under the mouse,
    /// and the one being dragged.
    arrows: Vec<crate::gizmo::Shape>,
    arrow_hot: Option<crate::gizmo::Handle>,
    arrow_drag: Option<arrows::ArrowDrag>,
    /// A selected room's wall arrows (see [`room_arrows`]) with their
    /// shapes, the one under the mouse, and the one being dragged.
    room_arrows: Vec<(room_arrows::RoomArrow, Vec<crate::gizmo::Shape>)>,
    room_hot: Option<usize>,
    room_drag: Option<room_arrows::RoomDrag>,
    /// The room wall drag just let go, which a typed distance still
    /// changes until the next press.
    room_last: Option<room_arrows::RoomDrag>,
    /// A distance was typed while the button was still down: the press
    /// is the room wall's until it is let go.
    room_held: bool,
    /// The Move tool's step the up arrow rounds to, if snapping is on.
    pub move_step: Option<f32>,
    /// The mouse moved while the button was down on the plan.
    drag_moved: bool,
    /// A length being typed while a run of walls or railings is drawn
    /// (see [`typed_length`]).
    pub typed: String,
    // Gutter layout:
    /// Where the Downspout tool's press was, while the button is down.
    spout_press: Option<egui::Pos2>,
    /// The plan's eaves, for the Gutter and Downspout tools.
    gutter_eaves: gutters::Cache,
    /// What a click with them would do.
    gutter_hover: gutters::Hover,
    /// The piece the tool would add can't go where it is (its ghost is
    /// red), as the app last worked it out.
    pub ghost_blocked: bool,
    // Simple porches:
    /// The kind of porch the Porch tool makes (its place in
    /// `app::porch_options::PorchKind::ALL`): a patio first.
    pub porch_kind: usize,
    // Wall fixtures:
    /// The kind of fixture the Wall Fixture tool puts on a wall (its
    /// place in `floor_plan::FixtureKind::ALL`): an electric meter first.
    pub fixture_kind: usize,
    /// The kind of light the Ceiling Light tool hangs (its place in
    /// `floor_plan::CeilingKind::ALL`): a flush light first.
    pub ceiling_kind: usize,
    // Bay windows:
    /// The kind of bay the Bay Window tool puts on a wall (its place in
    /// `floor_plan::BayShape::ALL`): an angled bay first.
    pub bay_kind: usize,
    /// The kind of balcony the Balcony tool puts in front of a door (its
    /// place in `floor_plan::BalconyKind::ALL`): a slab first.
    pub balcony_kind: usize,
    /// The door the Balcony tool is over, if any.
    hover_door: Option<InstanceId>,
    // Stair styles and undersides:
    /// How the stairs the Stairs tool makes are built, and what's under
    /// them.
    pub stair_style: axcenity_procedural::floor_plan::StairStyle,
    pub stair_underside: axcenity_procedural::floor_plan::Underside,
    // Stair handles and railings at creation:
    /// How the railings of the stairs the Stairs tool makes are built
    /// (when `stair_railings`), and the Ramp tool's ramps' railings: on
    /// both sides or none, and how they're built.
    pub stair_railing_style: axcenity_procedural::floor_plan::RailingStyle,
    pub ramp_railings: bool,
    pub ramp_railing_style: axcenity_procedural::floor_plan::RailingStyle,
    /// The Porch tool's porches' railing round a raised floor, once one
    /// is picked: none, or built this way. Unpicked (`None`), the kind's
    /// own; picking a porch kind goes back to that.
    pub porch_railing: Option<Option<axcenity_procedural::floor_plan::RailingStyle>>,
    /// The selected stairs' or ramp's handle being dragged, and the one
    /// under the mouse.
    stair_drag: Option<stair_handles::HandleDrag>,
    stair_hot: Option<stair_handles::Handle>,
    /// The selected stairs' or ramp's handle clicked, which takes a typed
    /// value.
    stair_picked: Option<stair_handles::Handle>,
}

impl Default for PlanInput {
    fn default() -> Self {
        Self {
            tool: PlanTool::Select,
            grid: 1.0,
            placed_at: None,
            chain: None,
            room_from: None,
            ramp_points: Vec::new(),
            drag: None,
            pressed: false,
            hover: None,
            hover_opening: None,
            opening_note: None,
            released: false,
            presets: [OpeningKind::Door, OpeningKind::Window, OpeningKind::Opening]
                .map(|kind| Preset::of_kind(kind).next().map_or(0, |(i, _)| i)),
            stair_shape: StairShape::Straight,
            stair_turn_left: true,
            stair_railings: true,
            roof_shape: RoofShape::Gable,
            roof_points: Vec::new(),
            roof_drag: None,
            roof_hot: None,
            roof_picked: None,
            double_clicked: false,
            part_lines: Vec::new(),
            parts_end: 0,
            underlay_lines: Vec::new(),
            point: None,
            pick: PickMode::Point,
            corner: corner_edit::CornerEdit::default(),
            distances: distances::DistanceEdit::default(),
            arrows: Vec::new(),
            arrow_hot: None,
            arrow_drag: None,
            room_arrows: Vec::new(),
            room_hot: None,
            room_drag: None,
            room_last: None,
            room_held: false,
            move_step: Some(1.0),
            drag_moved: false,
            typed: String::new(),
            spout_press: None,
            gutter_eaves: gutters::Cache::default(),
            gutter_hover: gutters::Hover::Nothing,
            ghost_blocked: false,
            porch_kind: 0,
            fixture_kind: 0,
            ceiling_kind: 0,
            bay_kind: 0,
            balcony_kind: 0,
            hover_door: None,
            stair_style: axcenity_procedural::floor_plan::StairStyle::Residential,
            stair_underside: axcenity_procedural::floor_plan::Underside::Solid,
            // Residential stairs, the Stairs tool's first style, come
            // with turned balusters (`StairStyle::railing`).
            stair_railing_style: axcenity_procedural::floor_plan::RailingStyle::Turned,
            ramp_railings: true,
            ramp_railing_style: axcenity_procedural::floor_plan::RailingStyle::Porch,
            porch_railing: None,
            stair_drag: None,
            stair_hot: None,
            stair_picked: None,
        }
    }
}

/// How far above and below a plan's ground a part may reach and still be
/// snapped to: parts standing round the house, not the sky's.
const PART_REACH: f32 = 2.0;

/// The outlines seen from above of the parts standing on or across
/// `plan`'s ground near it (within its walls' height), on the plan: every
/// edge of their boxes that isn't upright. The parts the plan (and any
/// level above) made are left out.
pub fn part_lines(world: &World, plan_id: InstanceId, plan: &Plan) -> Vec<[Vec2; 2]> {
    let mut root = plan_id;
    while let Some(parent) = world
        .get(root)
        .and_then(|i| i.parent())
        .filter(|&p| world.get(p).map(|p| p.class()) == Some(ClassName::FloorPlan))
    {
        root = parent;
    }
    let own: std::collections::HashSet<InstanceId> = world.descendants(root).into_iter().collect();
    let ground = plan.settings.origin.y;
    let (low, high) = (
        ground - PART_REACH,
        ground + plan.settings.wall_height + PART_REACH,
    );
    let mut lines = Vec::new();
    for obstacle in crate::snapping::obstacles(world, &[]) {
        if !obstacle.visible || own.contains(&obstacle.id) {
            continue;
        }
        let edges = obstacle.obb.edges();
        let (bottom, top) = edges
            .iter()
            .flatten()
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(b, t), p| {
                (b.min(p.y), t.max(p.y))
            });
        if top < low || bottom > high {
            continue;
        }
        for [a, b] in edges {
            let (a, b) = (plan.to_plan(a), plan.to_plan(b));
            if a.distance(b) > 0.05 {
                lines.push([a, b]);
            }
        }
        if lines.len() > 20_000 {
            break;
        }
    }
    lines
}

/// Where `ray` meets the plan's ground, on the plan.
fn on_ground(plan: &Plan, ray: axcenity_scene::Ray) -> Option<Vec2> {
    let height = plan.settings.origin.y;
    if ray.direction.y.abs() < 1e-4 {
        return None;
    }
    let distance = (height - ray.origin.y) / ray.direction.y;
    (distance > 0.0 && distance < 5000.0).then(|| plan.to_plan(ray.at(distance)))
}

fn round_to(value: f32, step: f32) -> f32 {
    if step > 0.0 {
        (value / step).round() * step + 0.0
    } else {
        value
    }
}

/// The wall corner of `plan` nearest any of `points`, if one is closer
/// to it than the thickness of a wall that ends there, leaving out `skip`
/// and the run's own start `from`. The point under the mouse counts as
/// well as the snapped one, since a turn rounded to `ANGLE_STEP` can carry
/// a long wall's end well past the corner the mouse is on.
fn near_corner(
    plan: &Plan,
    points: [Option<Vec2>; 2],
    from: Option<Vec2>,
    skip: &[WallEnd],
) -> Option<Vec2> {
    let join = axcenity_procedural::floor_plan::JOIN;
    plan.walls
        .iter()
        .flat_map(|wall| {
            [((wall.id, true), wall.start), ((wall.id, false), wall.end)]
                .map(|(end, at)| (end, at, wall.thickness))
        })
        .filter(|(end, at, _)| {
            !skip.contains(end) && from.is_none_or(|from| from.distance(*at) > join)
        })
        .filter_map(|(_, corner, thickness)| {
            let away = points
                .iter()
                .flatten()
                .map(|p| p.distance(corner))
                .fold(f32::INFINITY, f32::min);
            (away < thickness).then_some((away, corner))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, corner)| corner)
}

/// Every wall end of `plan` within `JOIN` of `at`.
fn ends_at(plan: &Plan, at: Vec2) -> Vec<WallEnd> {
    let join = axcenity_procedural::floor_plan::JOIN;
    let mut ends = Vec::new();
    for wall in &plan.walls {
        if wall.start.distance(at) <= join {
            ends.push((wall.id, true));
        }
        if wall.end.distance(at) <= join {
            ends.push((wall.id, false));
        }
    }
    ends
}

fn distance_to_segment(p: egui::Pos2, a: egui::Pos2, b: egui::Pos2) -> f32 {
    let ab = b - a;
    let length = ab.length_sq();
    let t = if length > 0.0 {
        ((p - a).dot(ab) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (a + ab * t).distance(p)
}

impl PlanInput {
    /// The preset the `kind` tool makes.
    pub fn preset(&self, kind: OpeningKind) -> &'static Preset {
        let picked = &PRESETS[self.presets[slot(kind)].min(PRESETS.len() - 1)];
        if picked.kind == kind {
            picked
        } else {
            Preset::of_kind(kind)
                .next()
                .expect("every kind has presets")
                .1
        }
    }

    /// Makes the `kind` tool make `PRESETS[index]`.
    pub fn pick_preset(&mut self, kind: OpeningKind, index: usize) {
        self.presets[slot(kind)] = index;
    }

    /// Forgets a run of walls or a drag, as when the tool changes.
    pub fn stop(&mut self) {
        self.chain = None;
        self.ramp_points.clear();
        self.room_from = None;
        self.drag = None;
        self.arrow_drag = None;
        self.arrows.clear();
        self.arrow_hot = None;
        self.room_drag = None;
        self.room_last = None;
        self.room_held = false;
        self.room_arrows.clear();
        self.room_hot = None;
        self.typed.clear();
        self.roof_points.clear();
        self.roof_drag = None;
        self.roof_picked = None;
        self.corner.stop();
        self.stair_drag = None;
        self.stair_picked = None;
        self.distances = distances::DistanceEdit::default();
    }

    /// Whether the keyboard types a length now (a run of walls, railings
    /// or a ramp being drawn, a corner's angle or a line's length
    /// clicked, a room's wall moved, or a selected wall's or opening's
    /// distance typed): the editor's shortcuts leave it the keys.
    pub fn takes_keys(&self) -> bool {
        self.run_takes_keys()
            || self.corner.typing.is_some()
            || self.room_drag.is_some()
            || self.typing_room_wall()
            // A roof handle picked takes a typed value, Delete and Esc.
            || (self.roof_picked.is_some() && self.tool == PlanTool::Select)
            // So does a picked stairs or ramp handle.
            || (self.stair_picked.is_some() && self.tool == PlanTool::Select)
            || self.distances.typing.is_some()
    }

    /// Whether a run of walls, railings or a ramp is being drawn, which
    /// takes a typed length.
    fn run_takes_keys(&self) -> bool {
        self.chain.is_some()
            && matches!(
                self.tool,
                PlanTool::Wall | PlanTool::Railing | PlanTool::Fence | PlanTool::Ramp
            )
    }

    /// A distance is being typed for the room wall just moved.
    fn typing_room_wall(&self) -> bool {
        self.room_last.is_some() && !self.typed.is_empty()
    }

    /// Starts a run of walls or railings in `plan` from `at`, as a click
    /// with the tool would.
    #[cfg(test)]
    pub fn start_run(&mut self, plan: InstanceId, at: Vec2) {
        self.chain = Some((plan, at));
    }

    /// Puts the hover a typed `line`'s length from `from`: towards where
    /// the mouse is, or at its angle to the line before (`reference`),
    /// turned towards the mouse's side. Whether it did.
    fn place_typed(
        &mut self,
        from: Option<Vec2>,
        line: Option<TypedLine>,
        reference: Vec2,
    ) -> bool {
        let (Some(from), Some(line)) = (from, line) else {
            return false;
        };
        let toward = self.hover.map(|hover| hover.at - from);
        let way = line.direction(reference, toward);
        self.hover = Some(Snapped {
            at: from + way * line.length,
            kind: SnapKind::Free,
            guides: NO_GUIDES,
        });
        true
    }

    /// Whether a drag was let go since the last call.
    pub fn take_released(&mut self) -> bool {
        std::mem::take(&mut self.released)
    }

    /// Whether a run of walls is being drawn.
    pub fn drawing(&self) -> bool {
        self.chain.is_some() || self.room_from.is_some() || !self.roof_points.is_empty()
    }

    /// The corner of `plan` under `pointer`, leaving out `skip`'s ends.
    fn corner_under(
        &self,
        screen: &Screen,
        plan: &Plan,
        pointer: egui::Pos2,
        skip: &[WallEnd],
    ) -> Option<Vec2> {
        let height = 0.0;
        plan.walls
            .iter()
            .flat_map(|wall| [((wall.id, true), wall.start), ((wall.id, false), wall.end)])
            .filter(|(end, _)| !skip.contains(end))
            .filter_map(|(_, at)| {
                let on_screen = screen.point(plan.to_world(at, height))?;
                let away = on_screen.distance(pointer);
                (away <= CORNER_POINTS).then_some((away, at))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, at)| at)
    }

    /// The end of a flight of stairs under `pointer`, leaving out `skip`.
    fn stair_point_under(
        &self,
        screen: &Screen,
        plan: &Plan,
        pointer: egui::Pos2,
        skip: &[(InstanceId, bool)],
    ) -> Option<Vec2> {
        points_of(plan)
            .filter(|(end, _)| !skip.contains(end))
            .filter_map(|(_, at)| {
                let away = screen.point(plan.to_world(at, 0.0))?.distance(pointer);
                (away <= CORNER_POINTS).then_some((away, at))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, at)| at)
    }

    /// The corner of a part's outline (seen from above, on the plan's
    /// ground) or the end of a drawing's line under `pointer`, and which.
    fn part_corner_under(
        &self,
        screen: &Screen,
        plan: &Plan,
        pointer: egui::Pos2,
    ) -> Option<(Vec2, SnapKind)> {
        self.part_lines
            .iter()
            .enumerate()
            .flat_map(|(index, line)| line.iter().map(move |&at| (index, at)))
            .filter_map(|(index, at)| {
                let away = screen.point(plan.to_world(at, 0.0))?.distance(pointer);
                (away <= CORNER_POINTS).then_some((away, index, at))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, index, at)| {
                let kind = if index < self.parts_end {
                    SnapKind::PartCorner
                } else {
                    SnapKind::DrawingCorner
                };
                (at, kind)
            })
    }

    /// The point on a part's outline edge nearest `ground` (the plan point
    /// under the mouse), if the edge is within `WALL_POINTS` of it on
    /// screen, on the grid along the edge; and the edge.
    fn part_edge_under(
        &self,
        screen: &Screen,
        plan: &Plan,
        ground: Vec2,
    ) -> Option<(Vec2, [Vec2; 2])> {
        let reach = Self::reach(screen, plan, ground, WALL_POINTS)?;
        let lift = |p: Vec2| Vec3::new(p.x, 0.0, p.y);
        let edges: Vec<[Vec3; 2]> = self
            .part_lines
            .iter()
            .map(|&[a, b]| [lift(a), lift(b)])
            .collect();
        let (at, [a, b]) = crate::snapping::edges::onto_edge(lift(ground), &edges, reach)?;
        let (a, b) = (Vec2::new(a.x, a.z), Vec2::new(b.x, b.z));
        // Along the edge on the grid, from its start.
        let length = a.distance(b);
        let along = round_to(Vec2::new(at.x, at.z).distance(a), self.grid).clamp(0.0, length);
        Some((a + (b - a) / length.max(1e-6) * along, [a, b]))
    }

    /// Whether `edge` is one of the drawing's lines rather than a part's.
    fn on_drawing(&self, edge: [Vec2; 2]) -> bool {
        self.part_lines[self.parts_end.min(self.part_lines.len())..]
            .iter()
            .any(|line| line.iter().zip(edge).all(|(p, q)| p.distance(q) < 1e-4))
    }

    /// The wall of `plan` whose line is under `pointer`, and the point on
    /// it nearest, leaving out the walls in `skip`.
    fn wall_under(
        &self,
        screen: &Screen,
        plan: &Plan,
        pointer: egui::Pos2,
        skip: &[InstanceId],
    ) -> Option<(InstanceId, Vec2)> {
        let ground = on_ground(plan, screen.ray(pointer));
        plan.walls
            .iter()
            .filter(|wall| !skip.contains(&wall.id))
            .filter_map(|wall| {
                let a = screen.point(plan.to_world(wall.start, 0.0))?;
                let b = screen.point(plan.to_world(wall.end, 0.0))?;
                let away = distance_to_segment(pointer, a, b);
                if away > WALL_POINTS {
                    return None;
                }
                let d = wall.direction();
                let length = wall.length();
                let along = ground.map_or(length / 2.0, |g| (g - wall.start).dot(d));
                let along = round_to(along, self.grid).clamp(0.0, length);
                Some((away, wall.id, wall.start + d * along))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, id, at)| (id, at))
    }

    /// How many plan units `points` screen points are at `at` on the
    /// plan's ground, as the view is now: how near the mouse must be to
    /// something there to snap to it.
    pub fn reach(screen: &Screen, plan: &Plan, at: Vec2, points: f32) -> Option<f32> {
        let here = screen.point(plan.to_world(at, 0.0))?;
        let step = [Vec2::X, Vec2::Y]
            .into_iter()
            .filter_map(|d| screen.point(plan.to_world(at + d, 0.0)))
            .map(|p| p.distance(here))
            .fold(0.0f32, f32::max);
        (step > 1e-3).then(|| points / step)
    }

    /// The middle of a wall of `plan` under `pointer` (within
    /// [`CORNER_POINTS`]), leaving out the walls in `skip`.
    fn middle_under(
        &self,
        screen: &Screen,
        plan: &Plan,
        pointer: egui::Pos2,
        skip: &[InstanceId],
    ) -> Option<(InstanceId, Vec2)> {
        plan.walls
            .iter()
            .filter(|wall| !skip.contains(&wall.id))
            .filter_map(|wall| {
                let middle = (wall.start + wall.end) / 2.0;
                let away = screen.point(plan.to_world(middle, 0.0))?.distance(pointer);
                (away <= CORNER_POINTS).then_some((away, wall.id, middle))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, id, at)| (id, at))
    }

    /// The point on `plan` under `pointer`, snapped: to a corner, a wall's
    /// middle, a part's corner, a wall (where a guide line crosses it, else
    /// on the grid along it), a part's edge, a turn from `from` (square or
    /// parallel to a wall or rounded to 15°, stopping where it crosses a
    /// guide line, else with its length on the grid), a guide line or two,
    /// or the grid. `free`: only to corners.
    fn snap(
        &self,
        screen: &Screen,
        plan: &Plan,
        pointer: egui::Pos2,
        from: Option<Vec2>,
        skip: &[WallEnd],
        free: bool,
    ) -> Option<Snapped> {
        let snapped = |at, kind, guides| Some(Snapped { at, kind, guides });
        if let Some(at) = self.corner_under(screen, plan, pointer, skip) {
            return snapped(at, SnapKind::Corner, NO_GUIDES);
        }
        let ground = on_ground(plan, screen.ray(pointer))?;
        if free {
            return snapped(ground, SnapKind::Free, NO_GUIDES);
        }
        let walls: Vec<InstanceId> = skip.iter().map(|(id, _)| *id).collect();
        if let Some((wall, at)) = self.middle_under(screen, plan, pointer, &walls) {
            return snapped(at, SnapKind::Middle(wall), NO_GUIDES);
        }
        if let Some((at, kind)) = self.part_corner_under(screen, plan, pointer) {
            return snapped(at, kind, NO_GUIDES);
        }
        // What a point lines up with, and how near it must be.
        let reach = Self::reach(screen, plan, ground, WALL_POINTS).unwrap_or(0.0);
        let points = guides::points(plan, skip, &self.part_lines);
        let ways = guides::directions(plan);
        if let Some((id, at)) = self.wall_under(screen, plan, pointer, &walls) {
            // Where a guide line crosses the wall, if one does near here.
            let crossed = plan.walls.iter().find(|w| w.id == id).and_then(|wall| {
                guides::crossing(
                    (wall.start, wall.direction()),
                    (0.0, wall.length()),
                    ground,
                    &points,
                    &ways,
                    reach,
                )
            });
            return match crossed {
                Some((x, guide)) => snapped(x, SnapKind::Wall(id), [Some(guide), None]),
                None => snapped(at, SnapKind::Wall(id), NO_GUIDES),
            };
        }
        if let Some((at, edge)) = self.part_edge_under(screen, plan, ground) {
            let kind = if self.on_drawing(edge) {
                SnapKind::DrawingEdge(edge)
            } else {
                SnapKind::PartEdge(edge)
            };
            return snapped(at, kind, NO_GUIDES);
        }
        if let Some(from) = from {
            let run = ground - from;
            if run.length() > 1e-3 {
                let (way, turn) = guides::turn(plan, from, run, ANGLE_STEP, &walls);
                // Tidied to a ten-thousandth, as the plan keeps it: a
                // thousandth on each axis could put a slanted wall's
                // length snapped to 6 at 6.001.
                let round = |at: Vec2| Vec2::new(tidy_point(at.x), tidy_point(at.y));
                if let Some((x, guide)) = guides::crossing(
                    (from, way),
                    (0.1, f32::INFINITY),
                    ground,
                    &points,
                    &ways,
                    reach,
                ) {
                    return snapped(round(x), SnapKind::Lined, [Some(guide), turn]);
                }
                let length = round_to(run.length(), self.grid);
                return snapped(round(from + way * length), SnapKind::Grid, [turn, None]);
            }
        }
        if let Some((at, guides)) = guides::lined_up(ground, &points, &ways, reach, self.grid) {
            return snapped(at, SnapKind::Lined, guides);
        }
        snapped(
            Vec2::new(round_to(ground.x, self.grid), round_to(ground.y, self.grid)),
            if self.grid > 0.0 {
                SnapKind::Grid
            } else {
                SnapKind::Free
            },
            NO_GUIDES,
        )
    }

    /// [`Self::snap`] for a wall's corner: a point on the grid or on a
    /// wall that is nearly on a corner goes onto it, so two walls never
    /// stop just short of each other and leave a notch (Paul's hand test
    /// 2026-12-23).
    fn snap_corner(
        &self,
        screen: &Screen,
        plan: &Plan,
        pointer: egui::Pos2,
        from: Option<Vec2>,
        skip: &[WallEnd],
        free: bool,
    ) -> Option<Snapped> {
        let snapped = self.snap(screen, plan, pointer, from, skip, free)?;
        if !matches!(
            snapped.kind,
            SnapKind::Grid | SnapKind::Wall(_) | SnapKind::Lined
        ) {
            return Some(snapped);
        }
        let ground = on_ground(plan, screen.ray(pointer));
        Some(
            near_corner(plan, [Some(snapped.at), ground], from, skip).map_or(snapped, |at| {
                Snapped {
                    at,
                    kind: SnapKind::Corner,
                    guides: NO_GUIDES,
                }
            }),
        )
    }

    /// The wall a new fixture would go on under `pointer`, and how far
    /// along it: the wall the mouse points at, or whose line it's near.
    fn fixture_spot(
        &self,
        screen: &Screen,
        world: &World,
        plan: &Plan,
        pointer: egui::Pos2,
    ) -> Option<(InstanceId, f32)> {
        let ray = screen.ray(pointer);
        let pointed = axcenity_scene::pick_hit(world, ray, None).and_then(|hit| {
            let maker = axcenity_core::spline::generator_of(world, hit.part)?;
            let wall = plan.walls.iter().find(|w| w.id == maker)?;
            Some((wall, plan.to_plan(ray.at(hit.distance))))
        });
        let (wall, at) = match pointed {
            Some(found) => found,
            None => {
                let (id, at) = self.wall_under(screen, plan, pointer, &[])?;
                (plan.walls.iter().find(|w| w.id == id)?, at)
            }
        };
        let along = (at - wall.start).dot(wall.direction());
        // On the grid's half steps.
        let along = round_to(along, self.grid / 2.0);
        Some((wall.id, along.clamp(0.0, wall.length())))
    }

    /// The wall a new opening would go in under `pointer`, and how far
    /// along it: the wall the mouse points at, or whose line it's near.
    fn opening_spot(
        &self,
        screen: &Screen,
        world: &World,
        plan: &Plan,
        pointer: egui::Pos2,
    ) -> Option<(InstanceId, f32, Option<OpeningNote>)> {
        let ray = screen.ray(pointer);
        let pointed = axcenity_scene::pick_hit(world, ray, None).and_then(|hit| {
            let maker = axcenity_core::spline::generator_of(world, hit.part)?;
            let wall = plan.walls.iter().find(|w| w.id == maker)?;
            Some((wall, plan.to_plan(ray.at(hit.distance))))
        });
        let (wall, at) = match pointed {
            Some(found) => found,
            None => {
                let (id, at) = self.wall_under(screen, plan, pointer, &[])?;
                (plan.walls.iter().find(|w| w.id == id)?, at)
            }
        };
        let along = (at - wall.start).dot(wall.direction());
        let preset = self.preset(self.tool.opening().unwrap_or(OpeningKind::Window));
        let width = preset.width.min(wall.length());
        let reach = Self::reach(screen, plan, at, WALL_POINTS).unwrap_or(0.0);
        let (offset, spot) =
            guides::opening_offset(plan, wall, width, along, (reach, self.grid / 2.0), None);
        let note = spot.map(|spot| OpeningNote {
            opening: None,
            text: spot.text(),
            other: spot.other(),
            height: preset.sill + preset.height / 2.0,
        });
        Some((wall.id, offset.clamp(0.0, wall.length()), note))
    }

    /// What a click (or letting go of the drag) would add to the plan
    /// `plan` now, for its ghost: the tools that place pieces. Ramps draw
    /// their own preview.
    pub fn proposal(&self, plan: InstanceId) -> Option<PlanAction> {
        let hover = self.hover.map(|h| h.at);
        match self.tool {
            PlanTool::Door | PlanTool::Window | PlanTool::Opening => {
                let (wall, offset) = self.hover_opening?;
                Some(PlanAction::AddOpening {
                    plan,
                    wall,
                    kind: self.tool.opening()?,
                    offset,
                })
            }
            PlanTool::Fixture => {
                let (wall, offset) = self.hover_opening?;
                Some(PlanAction::AddFixture { plan, wall, offset })
            }
            PlanTool::Bay => {
                let (wall, offset) = self.hover_opening?;
                Some(PlanAction::AddBay { plan, wall, offset })
            }
            PlanTool::Balcony => {
                let (wall, offset) = self.hover_opening?;
                Some(PlanAction::AddBalcony {
                    plan,
                    wall,
                    offset,
                    door: self.hover_door,
                })
            }
            PlanTool::Wall => {
                let ((_, from), to) = (self.chain?, hover?);
                (from.distance(to) >= 0.1).then(|| PlanAction::AddWalls {
                    plan,
                    corners: vec![from, to],
                    closed: false,
                })
            }
            PlanTool::Room => {
                let (from, to) = (self.room_from?, hover?);
                let size = (to - from).abs();
                (size.x >= 0.5 && size.y >= 0.5).then(|| PlanAction::AddWalls {
                    plan,
                    corners: vec![from, Vec2::new(to.x, from.y), to, Vec2::new(from.x, to.y)],
                    closed: true,
                })
            }
            PlanTool::Railing => {
                let ((_, start), end) = (self.chain?, hover?);
                (start.distance(end) >= 0.1).then_some(PlanAction::AddRailing { plan, start, end })
            }
            PlanTool::Stairs => {
                let (start, end) = (self.room_from?, hover?);
                (start.distance(end) >= 1.0).then_some(PlanAction::AddStair { plan, start, end })
            }
            PlanTool::Beam | PlanTool::Porch => {
                let (start, end) = (self.room_from?, hover?);
                (start.distance(end) >= 0.5).then_some(if self.tool == PlanTool::Porch {
                    PlanAction::AddPorch { plan, start, end }
                } else {
                    PlanAction::AddBeam { plan, start, end }
                })
            }
            PlanTool::Column => Some(PlanAction::AddColumn { plan, at: hover? }),
            PlanTool::Skylight => Some(PlanAction::AddSkylight { plan, at: hover? }),
            PlanTool::Chimney => Some(PlanAction::AddChimney { plan, at: hover? }),
            PlanTool::CeilingLight => Some(PlanAction::AddCeilingLight { plan, at: hover? }),
            // Ramps, fences and drawn roofs draw their own previews.
            PlanTool::Select
            | PlanTool::Ramp
            | PlanTool::Fence
            | PlanTool::Roof
            | PlanTool::Gutter
            | PlanTool::Downspout => None,
        }
    }

    /// What the mouse does to the FloorPlan `editing` this frame, and
    /// whether the left button is the plan's (so nothing else takes it).
    /// Once a click has placed one thing, its snap guides and ghost go
    /// until the pointer moves, so nothing seems left half done.
    pub fn input(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        screen: &Screen,
        world: &World,
        editing: Option<InstanceId>,
        selection: &[InstanceId],
    ) -> (Option<PlanAction>, bool) {
        let pointer = response.hover_pos();
        let out = self.input_now(ui, response, screen, world, editing, selection);
        let placed = matches!(
            out.0,
            Some(
                PlanAction::AddCeilingLight { .. }
                    | PlanAction::AddSkylight { .. }
                    | PlanAction::AddChimney { .. }
                    | PlanAction::AddColumn { .. }
                    | PlanAction::AddFixture { .. }
                    | PlanAction::AddBay { .. }
            )
        );
        let still = pointer
            .zip(self.placed_at)
            .is_some_and(|(now, then)| now.distance(then) < 1.0);
        if placed {
            self.placed_at = pointer;
        } else if !still {
            self.placed_at = None;
        }
        if placed || still {
            self.hover = None;
            self.hover_opening = None;
            self.opening_note = None;
        }
        out
    }

    fn input_now(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        screen: &Screen,
        world: &World,
        editing: Option<InstanceId>,
        selection: &[InstanceId],
    ) -> (Option<PlanAction>, bool) {
        self.hover = None;
        self.hover_opening = None;
        self.hover_door = None;
        self.opening_note = None;
        let Some(plan_id) = editing else {
            self.stop();
            return (None, false);
        };
        let Some(plan) = Plan::of(world, plan_id) else {
            self.stop();
            return (None, false);
        };
        if self.chain.is_some_and(|(id, _)| id != plan_id) {
            self.chain = None;
        }
        // The parts round the plan, for corners to snap to.
        self.part_lines = if response.contains_pointer() && self.tool.opening().is_none() {
            let mut lines = part_lines(world, plan_id, &plan);
            self.parts_end = lines.len();
            lines.extend_from_slice(&self.underlay_lines);
            lines
        } else {
            self.parts_end = 0;
            Vec::new()
        };
        let (pressed, down, pointer, origin, modifiers) = ui.input(|input| {
            (
                input.pointer.primary_pressed(),
                input.pointer.primary_down(),
                input.pointer.latest_pos(),
                input.pointer.press_origin(),
                input.modifiers,
            )
        });
        self.double_clicked = response.double_clicked();
        // A picked roof handle takes a typed value, Delete and Esc.
        if let Some(done) = roof_handles::keys(self, ui, &plan) {
            return done;
        }
        // So does a picked stairs or ramp handle.
        if let Some(done) = stair_handles::keys(self, ui, &plan) {
            return done;
        }
        // While a run is drawn, typing is a length; Enter places the next
        // corner that far towards the mouse, Escape forgets it.
        // Only what a length takes: the camera keys stay the camera's.
        // While a room's wall is dragged, or right after, typing is how far
        // it moves; Enter moves it that far, Escape forgets the typing.
        if self.room_drag.is_some() || self.room_last.is_some() {
            typed_line::take_typing(ui, &mut self.typed);
            if !self.typed.is_empty() {
                if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
                {
                    self.typed.clear();
                    return (None, true);
                }
                if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter))
                {
                    let typed = std::mem::take(&mut self.typed);
                    return (self.type_room_wall(&typed), true);
                }
            }
        }
        let mut typed_length = None;
        if self.run_takes_keys() {
            typed_line::take_typing(ui, &mut self.typed);
            typed_line::take_tab(ui, &mut self.typed);
            if !self.typed.is_empty() {
                if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
                {
                    self.typed.clear();
                    return (None, true);
                }
                if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter))
                {
                    typed_length = TypedLine::of(&self.typed);
                    self.typed.clear();
                    if typed_length.is_none() {
                        return (None, true);
                    }
                }
            }
        } else if self.room_drag.is_none()
            && self.room_last.is_none()
            // (A picked roof, stairs or ramp handle keeps what's typed for
            // it.)
            && self.roof_picked.is_none()
            && self.stair_picked.is_none()
        {
            self.typed.clear();
        }
        // Escape puts a room's wall being dragged back where it was.
        if self.room_drag.is_some()
            && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            return (self.cancel_room_drag(), true);
        }
        // Enter finishes a roof's outline, Escape forgets it.
        if let Some(done) = roof_draw::keys(self, ui, plan_id) {
            return done;
        }
        // Enter or Escape ends a run of walls.
        if self.drawing()
            && ui.input_mut(|input| {
                input.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                    || input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)
            })
        {
            self.stop();
            return (None, true);
        }
        // With nothing being drawn, Escape puts the tool down: back to
        // Select (the next Escape clears the selection, `shortcuts`).
        if self.tool != PlanTool::Select
            && !self.takes_keys()
            && self.drag.is_none()
            && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.stop();
            self.tool = PlanTool::Select;
            return (None, true);
        }
        let over = pointer.filter(|_| response.contains_pointer());
        let moved = match (pointer, origin) {
            (Some(pointer), Some(origin)) => pointer.distance(origin) > CLICK_POINTS,
            _ => false,
        };
        if pressed && over.is_some() {
            self.pressed = true;
        }
        let was_pressed = self.pressed;
        let clicked = response.clicked_by(egui::PointerButton::Primary);
        if !down {
            self.pressed = false;
        }
        // Alt+left-drag orbits the camera, whatever the tool.
        if modifiers.alt && self.drag.is_none() && self.room_from.is_none() {
            return (None, false);
        }
        match self.tool {
            PlanTool::Select => self.select_input(
                ui,
                screen,
                &plan,
                selection,
                over,
                (pressed, down, moved),
                modifiers,
            ),
            PlanTool::Wall => {
                let from = self.chain.map(|(_, at)| at);
                self.hover = over.and_then(|p| {
                    self.snap_corner(screen, &plan, p, from, &[], free_key(modifiers))
                });
                let reference =
                    from.map_or(Vec2::X, |from| line_before(&plan, PlanTool::Wall, from));
                let clicked = clicked || self.place_typed(from, typed_length, reference);
                if response.double_clicked() {
                    self.stop();
                    return (None, true);
                }
                if !clicked {
                    return (None, over.is_some() || was_pressed);
                }
                let Some(hover) = self.hover else {
                    return (None, true);
                };
                match from {
                    None => {
                        self.chain = Some((plan_id, hover.at));
                        (None, true)
                    }
                    Some(from) if from.distance(hover.at) < 0.1 => (None, true),
                    Some(from) => {
                        let joined = matches!(hover.kind, SnapKind::Corner | SnapKind::Wall(_));
                        self.chain = (!joined).then_some((plan_id, hover.at));
                        (
                            Some(PlanAction::AddWalls {
                                plan: plan_id,
                                corners: vec![from, hover.at],
                                closed: false,
                            }),
                            true,
                        )
                    }
                }
            }
            PlanTool::Room => {
                self.hover = over.and_then(|p| {
                    self.snap_corner(screen, &plan, p, None, &[], free_key(modifiers))
                });
                if pressed && over.is_some() {
                    self.room_from = self.hover.map(|h| h.at);
                    return (None, true);
                }
                let Some(from) = self.room_from else {
                    return (None, over.is_some());
                };
                if down {
                    return (None, true);
                }
                self.room_from = None;
                let to = self.hover.map_or(from, |h| h.at);
                let size = (to - from).abs();
                if size.x < 0.5 || size.y < 0.5 {
                    return (None, true);
                }
                let corners = vec![from, Vec2::new(to.x, from.y), to, Vec2::new(from.x, to.y)];
                (
                    Some(PlanAction::AddWalls {
                        plan: plan_id,
                        corners,
                        closed: true,
                    }),
                    true,
                )
            }
            PlanTool::Stairs => {
                let from = self.room_from;
                self.hover = over.and_then(|p| {
                    self.stair_point_under(screen, &plan, p, &[])
                        .map(|at| Snapped {
                            at,
                            kind: SnapKind::Corner,
                            guides: NO_GUIDES,
                        })
                        .or_else(|| self.snap(screen, &plan, p, from, &[], free_key(modifiers)))
                });
                if response.double_clicked() {
                    self.stop();
                    return (None, true);
                }
                if pressed && over.is_some() {
                    self.room_from = self.hover.map(|h| h.at);
                    return (None, true);
                }
                let Some(from) = from else {
                    return (None, over.is_some());
                };
                if down {
                    return (None, true);
                }
                self.room_from = None;
                let to = self.hover.map_or(from, |h| h.at);
                // One drag, one flight. Another starts where a drag from
                // a flight's top begins (it snaps there): Paul found
                // clicking on until Escape placed flights endlessly.
                if from.distance(to) < 1.0 {
                    return (None, true);
                }
                (
                    Some(PlanAction::AddStair {
                        plan: plan_id,
                        start: from,
                        end: to,
                    }),
                    true,
                )
            }
            PlanTool::Ramp => {
                let from = self.chain.map(|(_, at)| at);
                self.hover = over.and_then(|p| {
                    self.stair_point_under(screen, &plan, p, &[])
                        .map(|at| Snapped {
                            at,
                            kind: SnapKind::Corner,
                            guides: NO_GUIDES,
                        })
                        .or_else(|| self.snap(screen, &plan, p, from, &[], free_key(modifiers)))
                });
                let reference =
                    from.map_or(Vec2::X, |from| line_before(&plan, PlanTool::Ramp, from));
                let clicked = clicked || self.place_typed(from, typed_length, reference);
                // A double click, or a right click (not a look-round
                // drag), ends the run; what's placed stays.
                if response.double_clicked()
                    || (from.is_some() && response.clicked_by(egui::PointerButton::Secondary))
                {
                    self.stop();
                    return (None, true);
                }
                // Backspace takes back the last piece of this run (or its
                // foot, before there's one).
                if from.is_some()
                    && self.typed.is_empty()
                    && ui.input_mut(|input| {
                        input.consume_key(egui::Modifiers::NONE, egui::Key::Backspace)
                    })
                {
                    let last = self.ramp_points.pop();
                    let before = self.ramp_points.last().copied();
                    let (Some(last), Some(before)) = (last, before) else {
                        self.stop();
                        return (None, true);
                    };
                    self.chain = Some((plan_id, before));
                    return match plan
                        .ramps
                        .iter()
                        .rev()
                        .find(|r| r.start.distance(before) <= JOIN && r.end.distance(last) <= JOIN)
                    {
                        Some(ramp) => (Some(PlanAction::RemoveRamp(ramp.id)), true),
                        None => (None, true),
                    };
                }
                if !clicked {
                    return (None, over.is_some() || was_pressed);
                }
                let Some(hover) = self.hover else {
                    return (None, true);
                };
                match from {
                    None => {
                        self.chain = Some((plan_id, hover.at));
                        self.ramp_points = vec![hover.at];
                        (None, true)
                    }
                    // Where it can't go (drawn red with why): nothing.
                    Some(from) if ramp_problem(&plan, from, hover.at).is_some() => (None, true),
                    Some(from) => {
                        self.chain = Some((plan_id, hover.at));
                        self.ramp_points.push(hover.at);
                        (
                            Some(PlanAction::AddRamp {
                                plan: plan_id,
                                start: from,
                                end: hover.at,
                            }),
                            true,
                        )
                    }
                }
            }
            PlanTool::Gutter | PlanTool::Downspout => {
                gutters::input(self, screen, world, plan_id, over, pressed, down, clicked)
            }
            PlanTool::Roof => roof_draw::input(
                self,
                screen,
                &plan,
                plan_id,
                over,
                (pressed, down, clicked, response.double_clicked()),
                free_key(modifiers),
            ),
            PlanTool::Skylight | PlanTool::Chimney | PlanTool::CeilingLight => {
                self.hover =
                    over.and_then(|p| self.snap(screen, &plan, p, None, &[], free_key(modifiers)));
                if !clicked {
                    return (None, over.is_some() || was_pressed);
                }
                match self.hover {
                    Some(hover) if self.tool == PlanTool::Chimney => (
                        Some(PlanAction::AddChimney {
                            plan: plan_id,
                            at: hover.at,
                        }),
                        true,
                    ),
                    Some(hover) if self.tool == PlanTool::CeilingLight => (
                        Some(PlanAction::AddCeilingLight {
                            plan: plan_id,
                            at: hover.at,
                        }),
                        true,
                    ),
                    Some(hover) => (
                        Some(PlanAction::AddSkylight {
                            plan: plan_id,
                            at: hover.at,
                        }),
                        true,
                    ),
                    None => (None, true),
                }
            }
            PlanTool::Column => {
                self.hover = over.and_then(|p| {
                    self.stair_point_under(screen, &plan, p, &[])
                        .map(|at| Snapped {
                            at,
                            kind: SnapKind::Corner,
                            guides: NO_GUIDES,
                        })
                        .or_else(|| self.snap(screen, &plan, p, None, &[], free_key(modifiers)))
                });
                if !clicked {
                    return (None, over.is_some() || was_pressed);
                }
                match self.hover {
                    Some(hover) => (
                        Some(PlanAction::AddColumn {
                            plan: plan_id,
                            at: hover.at,
                        }),
                        true,
                    ),
                    None => (None, true),
                }
            }
            PlanTool::Beam | PlanTool::Porch => {
                let from = self.room_from;
                self.hover = over.and_then(|p| {
                    self.stair_point_under(screen, &plan, p, &[])
                        .map(|at| Snapped {
                            at,
                            kind: SnapKind::Corner,
                            guides: NO_GUIDES,
                        })
                        .or_else(|| self.snap(screen, &plan, p, from, &[], free_key(modifiers)))
                });
                if pressed && over.is_some() {
                    self.room_from = self.hover.map(|h| h.at);
                    return (None, true);
                }
                let Some(from) = from else {
                    return (None, over.is_some());
                };
                if down {
                    return (None, true);
                }
                self.room_from = None;
                let to = self.hover.map_or(from, |h| h.at);
                if from.distance(to) < 0.5 {
                    return (None, true);
                }
                let (plan, start, end) = (plan_id, from, to);
                let action = if self.tool == PlanTool::Porch {
                    PlanAction::AddPorch { plan, start, end }
                } else {
                    PlanAction::AddBeam { plan, start, end }
                };
                (Some(action), true)
            }
            PlanTool::Railing | PlanTool::Fence => {
                let from = self.chain.map(|(_, at)| at);
                self.hover = over.and_then(|p| {
                    self.stair_point_under(screen, &plan, p, &[])
                        .map(|at| Snapped {
                            at,
                            kind: SnapKind::Corner,
                            guides: NO_GUIDES,
                        })
                        .or_else(|| self.snap(screen, &plan, p, from, &[], free_key(modifiers)))
                });
                let reference =
                    from.map_or(Vec2::X, |from| line_before(&plan, PlanTool::Railing, from));
                let clicked = clicked || self.place_typed(from, typed_length, reference);
                if response.double_clicked() {
                    self.stop();
                    return (None, true);
                }
                if !clicked {
                    return (None, over.is_some() || was_pressed);
                }
                let Some(hover) = self.hover else {
                    return (None, true);
                };
                self.chain = Some((plan_id, hover.at));
                match from {
                    Some(from) if from.distance(hover.at) >= 0.1 => {
                        let (plan, start, end) = (plan_id, from, hover.at);
                        let action = if self.tool == PlanTool::Fence {
                            PlanAction::AddFence { plan, start, end }
                        } else {
                            PlanAction::AddRailing { plan, start, end }
                        };
                        (Some(action), true)
                    }
                    _ => (None, true),
                }
            }
            PlanTool::Fixture => {
                let spot = over.and_then(|p| self.fixture_spot(screen, world, &plan, p));
                self.hover_opening = spot;
                if !clicked {
                    return (None, over.is_some() || was_pressed);
                }
                match spot {
                    Some((wall, offset)) => (
                        Some(PlanAction::AddFixture {
                            plan: plan_id,
                            wall,
                            offset,
                        }),
                        true,
                    ),
                    None => (None, true),
                }
            }
            PlanTool::Bay => {
                // Snapped to the wall's middle and in line with other
                // openings, as a window is.
                let spot = over.and_then(|p| self.opening_spot(screen, world, &plan, p));
                self.hover_opening = spot.map(|(wall, offset, _)| (wall, offset));
                self.opening_note = spot.and_then(|(.., note)| note);
                if !clicked {
                    return (None, over.is_some() || was_pressed);
                }
                match spot {
                    Some((wall, offset, _)) => (
                        Some(PlanAction::AddBay {
                            plan: plan_id,
                            wall,
                            offset,
                        }),
                        true,
                    ),
                    None => (None, true),
                }
            }
            PlanTool::Balcony => {
                // The door under the mouse, if any: the balcony goes in
                // front of its middle.
                let spot = over.and_then(|p| self.opening_spot(screen, world, &plan, p));
                let door = spot.and_then(|(wall, along, _)| door_at(&plan, wall, along));
                self.hover_door = door.map(|(id, _)| id);
                self.hover_opening =
                    spot.map(|(wall, along, _)| (wall, door.map_or(along, |(_, middle)| middle)));
                if !clicked {
                    return (None, over.is_some() || was_pressed);
                }
                match self.hover_opening {
                    Some((wall, offset)) => (
                        Some(PlanAction::AddBalcony {
                            plan: plan_id,
                            wall,
                            offset,
                            door: self.hover_door,
                        }),
                        true,
                    ),
                    None => (None, true),
                }
            }
            PlanTool::Door | PlanTool::Window | PlanTool::Opening => {
                let kind = self.tool.opening().unwrap_or(OpeningKind::Window);
                let spot = over.and_then(|p| self.opening_spot(screen, world, &plan, p));
                self.hover_opening = spot.map(|(wall, offset, _)| (wall, offset));
                self.opening_note = spot.and_then(|(.., note)| note);
                if !clicked {
                    return (None, over.is_some() || was_pressed);
                }
                match self.hover_opening {
                    Some((wall, offset)) => (
                        Some(PlanAction::AddOpening {
                            plan: plan_id,
                            wall,
                            kind,
                            offset,
                        }),
                        true,
                    ),
                    None => (None, true),
                }
            }
        }
    }

    /// A selected room's wall arrows, when nothing else has arrows: their
    /// drag, or a press on one. `None` leaves the press to the rest of the
    /// Select tool.
    #[allow(clippy::too_many_arguments)]
    fn room_input(
        &mut self,
        screen: &Screen,
        plan: &Plan,
        selection: &[InstanceId],
        target: Option<Target>,
        over: Option<egui::Pos2>,
        (pressed, down): (bool, bool),
        modifiers: egui::Modifiers,
    ) -> Option<(Option<PlanAction>, bool)> {
        if self.room_held {
            self.room_held = down;
            return Some((None, true));
        }
        if pressed {
            self.room_last = None;
        }
        if let Some(drag) = &mut self.room_drag {
            if !down {
                self.room_last = self.room_drag.take();
                self.released = true;
                return Some((None, true));
            }
            let pointer = over?;
            let grid = if free_key(modifiers) { 0.0 } else { self.grid };
            let action = drag.moved(screen.ray(pointer), grid);
            return Some((action, true));
        }
        let room = selection
            .first()
            .filter(|&&id| target.is_none() && plan.rooms.iter().any(|r| r.id == id));
        self.room_arrows = match room {
            Some(&room) if self.drag.is_none() && self.arrow_drag.is_none() => {
                room_arrows::room_arrows(plan, room)
                    .into_iter()
                    .map(|arrow| {
                        let shapes = room_arrows::shapes(plan, &arrow, screen);
                        (arrow, shapes)
                    })
                    .collect()
            }
            _ => {
                self.room_last = None;
                Vec::new()
            }
        };
        self.room_hot = over.and_then(|pointer| room_arrows::hovered(&self.room_arrows, pointer));
        if pressed
            && let (Some(pointer), Some(hot)) = (over, self.room_hot)
            && let Some(drag) =
                room_arrows::RoomDrag::start(plan, self.room_arrows[hot].0, screen.ray(pointer))
        {
            self.room_drag = Some(drag);
            return Some((None, true));
        }
        None
    }

    /// Escape while a room's wall is dragged: the wall back where it
    /// was, and the drag over. `None` when no wall is being dragged.
    fn cancel_room_drag(&mut self) -> Option<PlanAction> {
        let drag = self.room_drag.take()?;
        self.released = true;
        drag.at(0.0)
    }

    /// Enter after typing a distance while a room's wall is dragged, or
    /// right after: the wall that far from where the drag began, the way
    /// it was dragged (out if it wasn't yet; a minus turns it round).
    /// Typing again changes it again.
    fn type_room_wall(&mut self, typed: &str) -> Option<PlanAction> {
        let typed = typed.trim();
        let (turn, text) = match typed.strip_prefix('-') {
            Some(rest) => (-1.0, rest),
            None => (1.0, typed),
        };
        let length = typed_line::length_of(text)?;
        self.room_held |= self.room_drag.is_some();
        let mut drag = self.room_drag.take().or_else(|| self.room_last.take())?;
        if drag.way == 0.0 {
            drag.way = if drag.by < 0.0 { -1.0 } else { 1.0 };
        }
        drag.by = drag.way * turn * length;
        let action = drag.at(drag.by);
        self.room_last = Some(drag);
        self.released = true;
        action
    }

    #[allow(clippy::too_many_arguments)]
    fn select_input(
        &mut self,
        ui: &egui::Ui,
        screen: &Screen,
        plan: &Plan,
        selection: &[InstanceId],
        over: Option<egui::Pos2>,
        (pressed, down, moved): (bool, bool, bool),
        modifiers: egui::Modifiers,
    ) -> (Option<PlanAction>, bool) {
        // A selected roof's handles come first.
        if let Some(done) = roof_handles::input(
            self,
            screen,
            plan,
            selection,
            over,
            (pressed, down),
            modifiers,
        ) {
            return done;
        }
        // Then the selected stairs' and ramps'.
        if let Some(done) = stair_handles::input(
            self,
            screen,
            plan,
            selection,
            over,
            (pressed, down),
            modifiers,
        ) {
            return done;
        }
        // The Move arrows: of the clicked point, else of what's selected.
        let target = self
            .point
            .filter(|&t| arrows::arrows_at(plan, t).is_some())
            .or_else(|| {
                selection
                    .first()
                    .map(|&id| Target::Item(id))
                    .filter(|&t| arrows::arrows_at(plan, t).is_some())
            });
        if self.point.is_some() && target != self.point {
            self.point = None;
        }
        if let Some(answer) = self.room_input(
            screen,
            plan,
            selection,
            target,
            over,
            (pressed, down),
            modifiers,
        ) {
            return answer;
        }
        if self.pick == PickMode::Edge {
            self.point = None;
        }
        // Tab from one typed box to the next (shared tool rule 8).
        if self.arrow_drag.is_none()
            && self.drag.is_none()
            && let Some(taken) = self.tab_input(ui, screen, plan, selection)
        {
            return taken;
        }
        // A selected wall's or opening's distances, clicked and typed
        // into.
        if self.arrow_drag.is_none()
            && self.drag.is_none()
            && let Some(taken) = self.distance_input(ui, screen, plan, selection, over, pressed)
        {
            return taken;
        }
        if self.arrow_drag.is_none()
            && self.drag.is_none()
            && let Some(taken) = self.corner_input(
                ui,
                screen,
                plan,
                selection,
                over,
                (pressed, down, moved),
                modifiers,
            )
        {
            return taken;
        }
        self.corner.hot = match over {
            Some(pointer) if !down && self.corner.hot.is_none() && self.distances.hot.is_none() => {
                self.hot_under(screen, plan, pointer)
            }
            _ => self.corner.hot,
        };
        if let Some(drag) = &self.arrow_drag {
            if !down {
                self.arrow_drag = None;
                self.released = true;
                return (None, true);
            }
            let Some(pointer) = over else {
                return (None, true);
            };
            let free = free_key(modifiers);
            let grid = if free { 0.0 } else { self.grid };
            let step = if free {
                0.0
            } else {
                self.move_step.unwrap_or(0.0)
            };
            let Some((action, now)) = drag.moved(screen.ray(pointer), (grid, step)) else {
                return (None, true);
            };
            if matches!(now, Target::Corner(_) | Target::End(_)) {
                self.point = Some(now);
            }
            if let Some(target) = target {
                self.arrows = arrows::shapes(plan, target, screen);
            }
            return (Some(action), true);
        }
        self.arrows = match target {
            Some(target) if self.drag.is_none() => arrows::shapes(plan, target, screen),
            _ => Vec::new(),
        };
        self.arrow_hot = over.and_then(|pointer| arrows::hovered(&self.arrows, pointer));
        if pressed && let Some(pointer) = over {
            // A corner, an end or an opening's edge under the mouse comes
            // before the arrows, so they still drag freely. So does a
            // selected opening's own dot, where its arrows start: a press a
            // hair above it took the up arrow, so a door dragged by its dot
            // didn't move (the beginner house walk, 2026-12-31).
            let grabbed = self.grab(screen, plan, selection, pointer);
            let handle = matches!(
                grabbed,
                Drag::Corner { .. }
                    | Drag::Edge { .. }
                    | Drag::StairPoint { .. }
                    | Drag::StairTop { .. }
                    | Drag::Opening { .. }
            );
            if !handle && let (Some(target), Some(arrow)) = (target, self.arrow_hot) {
                self.arrow_drag =
                    arrows::ArrowDrag::start(plan, target, arrow, screen.ray(pointer));
                if self.arrow_drag.is_some() {
                    return (None, true);
                }
            }
            self.drag_moved = false;
            self.drag = Some(grabbed);
            return match &self.drag {
                Some(Drag::Opening { opening }) => (Some(PlanAction::Pick(*opening)), true),
                Some(Drag::Edge { .. }) | Some(Drag::StairTop { .. }) => (None, true),
                Some(Drag::StairPoint { ends }) => (
                    ends.first().map(|(stair, _)| PlanAction::Pick(*stair)),
                    true,
                ),
                Some(Drag::Wall { first, .. }) => {
                    (first.first().map(|(wall, _)| PlanAction::Pick(*wall)), true)
                }
                Some(Drag::Corner { .. }) => (None, true),
                _ => (None, false),
            };
        }
        let Some(drag) = self.drag.clone() else {
            return (None, false);
        };
        if !down {
            self.drag = None;
            self.released = drag != Drag::Elsewhere;
            // A click on a corner or an end picks it, for its arrows; on
            // anything else lets go of it.
            self.point = match &drag {
                _ if self.drag_moved => None,
                Drag::Corner { ends } => corner_of(plan, ends).map(Target::Corner),
                Drag::StairPoint { ends } => point_of(plan, ends).map(Target::End),
                _ => None,
            };
            // A click on a free shape's bend adds a point there; a
            // Ctrl-click on a point takes it away.
            if !self.drag_moved
                && let Drag::Edge { opening, edge } = drag
                && let Some(action) = opening_shape::clicked(plan, opening, edge, modifiers.command)
            {
                return (Some(action), true);
            }
            return (None, self.released);
        }
        let Some(pointer) = over.filter(|_| moved) else {
            return (None, drag != Drag::Elsewhere);
        };
        self.drag_moved = true;
        match drag {
            Drag::Elsewhere => (None, false),
            // Point picks a wall but doesn't move it whole: that's Edge's.
            Drag::Wall { .. } if self.pick == PickMode::Point => (None, true),
            Drag::Corner { ends } => {
                self.hover =
                    self.snap_corner(screen, plan, pointer, None, &ends, free_key(modifiers));
                let Some(to) = self.hover.map(|h| h.at) else {
                    return (None, true);
                };
                let moves = ends.iter().map(|&end| (end, to)).collect();
                (Some(PlanAction::SetEnds(moves)), true)
            }
            Drag::Wall {
                first,
                second,
                from,
                grab,
            } => {
                let Some(ground) = on_ground(plan, screen.ray(pointer)) else {
                    return (None, true);
                };
                let by = ground - grab;
                let by = if free_key(modifiers) {
                    by
                } else {
                    Vec2::new(round_to(by.x, self.grid), round_to(by.y, self.grid))
                };
                let mut moves: Vec<(WallEnd, Vec2)> =
                    first.iter().map(|&end| (end, from.0 + by)).collect();
                moves.extend(second.iter().map(|&end| (end, from.1 + by)));
                (Some(PlanAction::SetEnds(moves)), true)
            }
            Drag::Opening { opening } => {
                let Some(item) = plan.openings.iter().find(|o| o.id == opening) else {
                    return (None, true);
                };
                let Some(wall) = item
                    .wall
                    .and_then(|id| plan.walls.iter().find(|w| w.id == id))
                else {
                    return (None, true);
                };
                // Where the mouse is at the height of the opening's dot, so
                // it follows the mouse: on the ground, a press on a door's
                // dot met it far behind the wall, and the door went three
                // times as far as the mouse (the beginner house walk,
                // 2026-12-31).
                let level = opening_marker(plan, opening).map(|dot| dot.y);
                let ray = screen.ray(pointer);
                let found = match level {
                    Some(y) if ray.direction.y.abs() > 1e-4 => {
                        let t = (y - ray.origin.y) / ray.direction.y;
                        (t > 0.0 && t < 5000.0).then(|| plan.to_plan(ray.at(t)))
                    }
                    _ => on_ground(plan, ray),
                };
                let Some(ground) = found else {
                    return (None, true);
                };
                let along = (ground - wall.start).dot(wall.direction());
                // Within the room its wall has for it, so it follows the
                // mouse back at once from past a corner.
                let room = plan.opening_room(item).unwrap_or((0.0, wall.length()));
                let (first, last, in_the_way) = beside_neighbours(plan, item, room);
                let width = item.width.min(last - first);
                let (offset, spot) = if free_key(modifiers) {
                    (along, None)
                } else {
                    let reach = Self::reach(screen, plan, ground, WALL_POINTS).unwrap_or(0.0);
                    let snap = (reach, self.grid / 2.0);
                    guides::opening_offset(plan, wall, width, along, snap, Some(opening))
                };
                let half = width / 2.0;
                let wanted = offset;
                let offset = offset.clamp(first + half, last - half);
                let height = item.sill + item.height / 2.0;
                // Held at a corner or beside another opening, it says so
                // instead of just stopping.
                self.opening_note = if (wanted - offset).abs() > 0.05 {
                    let side = if wanted < offset {
                        in_the_way.0
                    } else {
                        in_the_way.1
                    };
                    Some(OpeningNote {
                        opening: Some(opening),
                        text: match side {
                            Some(OpeningKind::Door) => "A door is in the way",
                            Some(OpeningKind::Window) => "A window is in the way",
                            Some(OpeningKind::Opening) => "An opening is in the way",
                            None => "No room past the corner",
                        },
                        other: None,
                        height,
                    })
                } else {
                    spot.map(|spot| OpeningNote {
                        opening: Some(opening),
                        text: spot.text(),
                        other: spot.other(),
                        height,
                    })
                };
                (Some(PlanAction::MoveOpening { opening, offset }), true)
            }
            Drag::Edge { opening, edge } => {
                let step = if free_key(modifiers) {
                    0.0
                } else {
                    self.grid / 2.0
                };
                let reach = if free_key(modifiers) {
                    0.0
                } else {
                    opening_marker(plan, opening)
                        .and_then(|m| Self::reach(screen, plan, plan.to_plan(m), WALL_POINTS))
                        .unwrap_or(0.0)
                };
                let Some((action, note)) =
                    resized(plan, opening, edge, screen.ray(pointer), (step, reach))
                else {
                    return (None, true);
                };
                self.opening_note = note;
                (Some(action), true)
            }
            Drag::StairPoint { ends } => {
                let skip: Vec<WallEnd> = Vec::new();
                self.hover = self
                    .stair_point_under(screen, plan, pointer, &ends)
                    .map(|at| Snapped {
                        at,
                        kind: SnapKind::Corner,
                        guides: NO_GUIDES,
                    })
                    .or_else(|| self.snap(screen, plan, pointer, None, &skip, free_key(modifiers)));
                let Some(to) = self.hover.map(|h| h.at) else {
                    return (None, true);
                };
                let moves = ends.iter().map(|&end| (end, to)).collect();
                (Some(PlanAction::SetStairPoints(moves)), true)
            }
            Drag::StairTop { stair } => {
                let step = if free_key(modifiers) { 0.0 } else { 0.25 };
                (risen(plan, stair, screen.ray(pointer), step), true)
            }
        }
    }

    /// What a press at `pointer` takes hold of: an edge of a selected
    /// opening, a corner, an opening's marker, a wall's line, or nothing of
    /// the plan's.
    fn grab(
        &self,
        screen: &Screen,
        plan: &Plan,
        selection: &[InstanceId],
        pointer: egui::Pos2,
    ) -> Drag {
        let edge = plan
            .openings
            .iter()
            .filter(|opening| selection.contains(&opening.id))
            .flat_map(|opening| {
                edge_handles(plan, opening)
                    .into_iter()
                    .map(move |(edge, at)| (opening.id, edge, at))
            })
            .filter_map(|(opening, edge, at)| {
                let away = screen.point(at)?.distance(pointer);
                (away <= CORNER_POINTS).then_some((away, opening, edge))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, opening, edge)) = edge {
            return Drag::Edge { opening, edge };
        }
        let top = plan
            .stairs
            .iter()
            .filter(|stair| selection.contains(&stair.id))
            .filter_map(|stair| {
                let away = screen.point(stair_top(plan, stair)?)?.distance(pointer);
                (away <= CORNER_POINTS).then_some((away, stair.id))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, stair)) = top {
            return Drag::StairTop { stair };
        }
        // Edge picks whole walls, so a press near a corner takes its wall.
        let points = self.pick == PickMode::Point;
        if points && let Some(at) = self.corner_under(screen, plan, pointer, &[]) {
            return Drag::Corner {
                ends: ends_at(plan, at),
            };
        }
        if points && let Some(at) = self.stair_point_under(screen, plan, pointer, &[]) {
            return Drag::StairPoint {
                ends: stair_ends_at(plan, at),
            };
        }
        let opening = plan
            .openings
            .iter()
            .filter_map(|opening| {
                let marker = opening_marker(plan, opening.id)?;
                let at = screen.point(marker)?;
                let away = at.distance(pointer);
                (away <= CORNER_POINTS).then_some((away, opening.id))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, opening)) = opening {
            return Drag::Opening { opening };
        }
        if let Some((id, _)) = self.wall_under(screen, plan, pointer, &[])
            && let Some(wall) = plan.walls.iter().find(|w| w.id == id)
            && let Some(grab) = on_ground(plan, screen.ray(pointer))
        {
            return Drag::Wall {
                first: ends_at(plan, wall.start),
                second: ends_at(plan, wall.end),
                from: (wall.start, wall.end),
                grab,
            };
        }
        Drag::Elsewhere
    }
}

/// The handles a selected opening is resized by, in the world: the middle
/// of each edge of its hole on its wall's line (a door has no sill handle:
/// it stands on the floor).
fn edge_handles(plan: &Plan, opening: &Opening) -> Vec<(Edge, Vec3)> {
    let (Some(hole), Some(wall)) = (
        plan.hole(opening),
        plan.walls.iter().find(|w| Some(w.id) == opening.wall),
    ) else {
        return Vec::new();
    };
    let along = |at: f32| wall.start + wall.direction() * at;
    let (middle, up) = ((hole.from + hole.to) / 2.0, (hole.sill + hole.top) / 2.0);
    let mut handles = vec![
        (Edge::Start, plan.to_world(along(hole.from), up)),
        (Edge::End, plan.to_world(along(hole.to), up)),
        (Edge::Top, plan.to_world(along(middle), hole.top)),
    ];
    if opening.kind != OpeningKind::Door {
        handles.push((Edge::Sill, plan.to_world(along(middle), hole.sill)));
    }
    handles.extend(opening_shape::arch_handle(plan, wall, &hole));
    // A free shape's points and bends first, so where one is on a box's
    // handle the point is what's grabbed.
    handles.splice(0..0, opening_shape::shape_handles(plan, wall, &hole));
    handles
}

/// Why a ramp from `from` to `to` can't go on `plan`, if it can't: too
/// short to place, or turning straight back over the ramp it carries on
/// from (draw the turn between first, as a switchback does).
fn ramp_problem(plan: &Plan, from: Vec2, to: Vec2) -> Option<String> {
    if from.distance(to) < 1.0 {
        return Some(format!("Too short: at least {}", length_text(1.0)));
    }
    let before = plan.ramps.iter().find(|r| r.end.distance(from) <= JOIN)?;
    let turn = before.direction().dot((to - from).normalize_or_zero());
    (turn < -0.85).then(|| "Turns back over the last piece: place a turn first".to_owned())
}

/// A ramp's label: how high it climbs, how steeply (`sloped` units along
/// its sloped stretches) and, in a run of them, how high the run climbs.
fn ramp_text(climb: f32, sloped: f32, total: Option<f32>) -> String {
    let mut text = if climb > 0.0 {
        format!("up {} · 1 in {:.0}", length_text(climb), sloped / climb)
    } else {
        "flat".to_owned()
    };
    if let Some(total) = total {
        text.push_str(&format!(" · {} in all", length_text(total)));
    }
    text
}

/// The ends of `plan`'s stairs and railings: each one, whether it's its
/// Start, and where it is.
fn points_of(plan: &Plan) -> impl Iterator<Item = ((InstanceId, bool), Vec2)> + '_ {
    let stairs = plan.stairs.iter().flat_map(|stair| {
        [
            ((stair.id, true), stair.start),
            ((stair.id, false), stair.end),
        ]
    });
    let railings = plan
        .railings
        .iter()
        .flat_map(|rail| [((rail.id, true), rail.start), ((rail.id, false), rail.end)]);
    let ramps = plan
        .ramps
        .iter()
        .flat_map(|ramp| [((ramp.id, true), ramp.start), ((ramp.id, false), ramp.end)]);
    let beams = plan
        .beams
        .iter()
        .flat_map(|beam| [((beam.id, true), beam.start), ((beam.id, false), beam.end)]);
    let porches = plan.porches.iter().flat_map(|porch| {
        [
            ((porch.id, true), porch.start),
            ((porch.id, false), porch.end),
        ]
    });
    let columns = plan
        .columns
        .iter()
        .map(|column| ((column.id, true), column.at));
    let skylights = plan
        .skylights
        .iter()
        .map(|light| ((light.id, true), light.at));
    let chimneys = plan
        .chimneys
        .iter()
        .map(|chimney| ((chimney.id, true), chimney.at));
    stairs
        .chain(railings)
        .chain(ramps)
        .chain(beams)
        .chain(porches)
        .chain(columns)
        .chain(skylights)
        .chain(chimneys)
}

/// The way back along the wall (or railing, for that tool) last drawn
/// to `corner`, for the angle a new one makes there; the plan's X axis
/// where none ends there.
fn line_before(plan: &Plan, tool: PlanTool, corner: Vec2) -> Vec2 {
    line_back(plan, tool, corner)
        .and_then(Vec2::try_normalize)
        .unwrap_or(Vec2::X)
}

/// Back along the line drawn last that ends at `corner`, its whole
/// length, if there is one: one of the tool's own kind (a railing for the
/// Railing tool, a beam for the Beam tool, else a wall), else any wall,
/// railing or beam.
fn line_back(plan: &Plan, tool: PlanTool, corner: Vec2) -> Option<Vec2> {
    let own = match tool {
        PlanTool::Railing | PlanTool::Fence => guides::Kind::Railing,
        PlanTool::Beam => guides::Kind::Beam,
        _ => guides::Kind::Wall,
    };
    let mut lines = guides::segments(plan);
    // The tool's own kind last, so it's found first going back.
    lines.sort_by_key(|line| line.kind == own);
    lines
        .iter()
        .rev()
        .find_map(|&guides::Segment { start, end, .. }| {
            let back = if end.distance(corner) < 1e-3 {
                start - end
            } else if start.distance(corner) < 1e-3 {
                end - start
            } else {
                return None;
            };
            (back.length() > 1e-6).then_some(back)
        })
}

/// Where the wall ends `ends` are.
fn corner_of(plan: &Plan, ends: &[WallEnd]) -> Option<Vec2> {
    let &(id, start) = ends.first()?;
    let wall = plan.walls.iter().find(|w| w.id == id)?;
    Some(if start { wall.start } else { wall.end })
}

/// Where the stairs and railing ends `ends` are.
fn point_of(plan: &Plan, ends: &[(InstanceId, bool)]) -> Option<Vec2> {
    let &(id, start) = ends.first()?;
    points_of(plan)
        .find(|&(end, _)| end == (id, start))
        .map(|(_, at)| at)
}

/// The ends of stairs and railings at `at`: each one and whether it's
/// its Start.
fn stair_ends_at(plan: &Plan, at: Vec2) -> Vec<(InstanceId, bool)> {
    points_of(plan)
        .filter(|(_, p)| p.distance(at) <= JOIN)
        .map(|(end, _)| end)
        .collect()
}

/// The handle a selected straight flight's climb is set by, in the
/// world: the top of its last riser, in the middle.
fn stair_top(plan: &Plan, stair: &Stair) -> Option<Vec3> {
    if stair.shape != StairShape::Straight {
        return None;
    }
    let run = stair.end - stair.start;
    let d = run.try_normalize()?;
    let at = stair.end - d * stair.flight.trim.1;
    Some(plan.to_world(at, stair.flight.top()))
}

/// A straight flight's own Rise with its top dragged to where `ray`
/// meets the upright plane along it, rounded to `step` (0: not).
fn risen(plan: &Plan, id: InstanceId, ray: axcenity_scene::Ray, step: f32) -> Option<PlanAction> {
    let stair = plan.stairs.iter().find(|s| s.id == id)?;
    let d = (stair.end - stair.start).try_normalize()?;
    let origin = plan.to_world(stair.start, 0.0);
    let along = plan.to_world(stair.start + d, 0.0) - origin;
    let up = plan.to_world(stair.start, 1.0) - origin;
    let normal = along.cross(up);
    let facing = ray.direction.dot(normal);
    if facing.abs() < 1e-4 {
        return None;
    }
    let hit = ray.origin + ray.direction * ((origin - ray.origin).dot(normal) / facing);
    let height = (hit - origin).dot(up) / up.length_squared();
    let height = if step > 0.0 {
        round_to(height, step)
    } else {
        height
    };
    Some(PlanAction::SetStairRise {
        stair: id,
        rise: (height - stair.flight.base).clamp(0.25, 1000.0),
    })
}

/// `opening` with its `edge` moved to where `ray` meets its wall's
/// upright middle plane, rounded to `step` (0 for none), the other edges
/// staying put; kept where its wall has room for it (clear of the walls
/// at its corners, as [`Plan::opening_room`] says) and no smaller than
/// [`SMALLEST_OPENING`]. Kept to that room, the hole is just where the
/// handle put it, so the other edge stays put from one frame of the drag
/// to the next: kept only inside the wall, the plan moved the hole back
/// off the corner, its far edge with it, and it crept along the wall.
fn resized(
    plan: &Plan,
    opening: InstanceId,
    edge: Edge,
    ray: axcenity_scene::Ray,
    (step, reach): (f32, f32),
) -> Option<(PlanAction, Option<OpeningNote>)> {
    let item = plan.openings.iter().find(|o| o.id == opening)?;
    let hole = plan.hole(item)?;
    let wall = plan.walls.iter().find(|w| Some(w.id) == item.wall)?;
    // The wall's plane in the world: along it, and up.
    let origin = plan.to_world(wall.start, 0.0);
    let along = plan.to_world(wall.start + wall.direction(), 0.0) - origin;
    let up = plan.to_world(wall.start, 1.0) - origin;
    let normal = along.cross(up);
    let facing = ray.direction.dot(normal);
    if facing.abs() < 1e-4 {
        return None;
    }
    let hit = ray.origin + ray.direction * ((origin - ray.origin).dot(normal) / facing);
    // Onto another opening's edge, sill or top, the wall's middle or top,
    // or the step.
    let face = guides::on_face(
        plan,
        wall,
        ((hit - origin).dot(along), (hit - origin).dot(up)),
        (reach, step),
        Some(opening),
    );
    let (x, y) = (face.along, face.up);
    let middle = (hole.sill + hole.top) / 2.0;
    let note = match edge {
        Edge::Start | Edge::End => face.along_spot.map(|spot| OpeningNote {
            opening: Some(opening),
            text: spot.text(),
            other: spot.other(),
            height: middle,
        }),
        Edge::Arch | Edge::Bend(_) => None,
        Edge::Top | Edge::Sill | Edge::Point(_) => face.up_level.map(|level| OpeningNote {
            opening: Some(opening),
            text: level.text(),
            other: match level {
                guides::Level::Sill(at) | guides::Level::Top(at) => Some(at),
                guides::Level::WallTop => None,
            },
            height: face.up,
        }),
    };
    let (mut from, mut to, mut sill, mut top) = (hole.from, hole.to, hole.sill, hole.top);
    let (first, last) = plan.opening_room(item)?;
    match edge {
        Edge::Start => from = x.clamp(first, (to - SMALLEST_OPENING).max(first)),
        Edge::End => to = x.clamp((from + SMALLEST_OPENING).min(last), last),
        Edge::Top => top = y.clamp(sill + SMALLEST_OPENING, wall.height),
        Edge::Sill => sill = y.clamp(0.0, top - SMALLEST_OPENING),
        Edge::Arch => return Some((opening_shape::arch_dragged(opening, &hole, y), None)),
        Edge::Point(k) => {
            let raw = Vec2::new((hit - origin).dot(along), (hit - origin).dot(up));
            let (action, own) =
                opening_shape::point_dragged(item, &hole, k, (raw, Vec2::new(x, y)), reach)?;
            return Some((action, note.filter(|_| !own)));
        }
        Edge::Bend(k) => {
            let raw = Vec2::new((hit - origin).dot(along), (hit - origin).dot(up));
            return Some((opening_shape::bend_dragged(item, &hole, k, raw)?, None));
        }
    }
    Some((
        PlanAction::ResizeOpening {
            opening,
            offset: (from + to) / 2.0,
            width: to - from,
            sill,
            height: top - sill,
        },
        note,
    ))
}

/// Why an opening being placed, slid or resized went where it is, for
/// drawing: what its label says, the other opening it lines up with (that
/// one's middle on the plan), and how high the guide to it runs.
#[derive(Clone, Copy, Debug, PartialEq)]
struct OpeningNote {
    /// The opening (`None`: the one the tool would add).
    opening: Option<InstanceId>,
    text: &'static str,
    other: Option<Vec2>,
    height: f32,
}

/// Units a dragged opening keeps clear of another beside it on its wall.
const OPENING_GAP: f32 = 0.75;

/// The room `item` has along its wall when dragged: `room` (between the
/// corners), cut short where a door or window beside it on the same wall
/// stands at the same height, so it stops there instead of sliding over
/// it (the beginner house walk, 2026-12-31). With what stops it on each
/// side. An opening already overlapping another keeps the whole `room`.
fn beside_neighbours(
    plan: &Plan,
    item: &Opening,
    room: (f32, f32),
) -> (f32, f32, (Option<OpeningKind>, Option<OpeningKind>)) {
    let (mut first, mut last) = room;
    let mut by = (None, None);
    let neighbours = plan.openings.iter().filter(|o| {
        o.id != item.id
            && o.wall == item.wall
            && o.sill < item.sill + item.height
            && item.sill < o.sill + o.height
    });
    let half = item.width / 2.0;
    for other in neighbours {
        let apart = (item.width + other.width) / 2.0;
        if (other.offset - item.offset).abs() < apart - 1e-3 {
            return (room.0, room.1, (None, None));
        }
        // Closer already than the gap, it just can't come nearer.
        let reach = apart + OPENING_GAP;
        if other.offset < item.offset {
            let edge = (other.offset + reach).min(item.offset) - half;
            if edge > first {
                (first, by.0) = (edge, Some(other.kind));
            }
        } else {
            let edge = (other.offset - reach).max(item.offset) + half;
            if edge < last {
                (last, by.1) = (edge, Some(other.kind));
            }
        }
    }
    if last - first < item.width.min(room.1 - room.0) {
        return (room.0, room.1, (None, None));
    }
    (first, last, by)
}

/// How far beside a door's hole (in units) the pointer can be on the wall
/// and the Balcony tool still takes that door: people aim at the wall
/// under or beside a door as often as at the door itself.
const BALCONY_SNAP: f32 = 3.0;

/// The door (or plain opening down to the floor) in `wall` nearest
/// `along` units along it, within [`BALCONY_SNAP`] of its hole, and its
/// middle along the wall.
pub(crate) fn door_at(plan: &Plan, wall: InstanceId, along: f32) -> Option<(InstanceId, f32)> {
    plan.openings
        .iter()
        .filter(|o| o.wall == Some(wall))
        .filter(|o| matches!(o.kind, OpeningKind::Door | OpeningKind::Opening) && o.sill < 0.5)
        .filter_map(|o| {
            let hole = plan.hole(o)?;
            let away = (hole.from - along).max(along - hole.to).max(0.0);
            (away <= BALCONY_SNAP).then_some((away, o.id, (hole.from + hole.to) / 2.0))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, id, middle)| (id, middle))
}

/// Where an opening's handle is drawn: the middle of its hole, on its
/// wall's line, in the world.
fn opening_marker(plan: &Plan, opening: InstanceId) -> Option<Vec3> {
    let item = plan.openings.iter().find(|o| o.id == opening)?;
    let hole = plan.hole(item)?;
    let wall = plan.walls.iter().find(|w| Some(w.id) == item.wall)?;
    let at = wall.start + wall.direction() * (hole.from + hole.to) / 2.0;
    Some(plan.to_world(at, (hole.sill + hole.top) / 2.0))
}

/// The FloorPlan the selection edits: the selected one, the one a
/// selected wall, opening or room is in, or the one whose wall, opening
/// or room made a selected part.
pub fn editing(world: &World, selected: Option<InstanceId>) -> Option<InstanceId> {
    let selected = selected?;
    let id = axcenity_core::spline::generator_of(world, selected).unwrap_or(selected);
    let plan = plan_of(world, id)?;
    (world.get(plan)?.class() == ClassName::FloorPlan).then_some(plan)
}

fn label(painter: &egui::Painter, at: egui::Pos2, text: String) {
    let font = egui::FontId::proportional(crate::theme::type_scale::BODY);
    let galley = painter.layout_no_wrap(text, font, egui::Color32::WHITE);
    let rect = label_rect(at, galley.size());
    painter.rect_filled(rect, 3.0, egui::Color32::from_black_alpha(170));
    painter.galley(
        rect.min + egui::vec2(4.0, 2.0),
        galley,
        egui::Color32::WHITE,
    );
}

/// Where [`label`] puts a box of text `size` for `at`: just above it.
fn label_rect(at: egui::Pos2, size: egui::Vec2) -> egui::Rect {
    egui::Rect::from_center_size(at - egui::vec2(0.0, 14.0), size + egui::vec2(8.0, 4.0))
}

/// A ghost line's [`label`], on `segment` past its middle, or further
/// along (or back) where it would cover `clear_of` (the angle's degrees
/// at its start).
fn line_label(
    painter: &egui::Painter,
    segment: [egui::Pos2; 2],
    text: String,
    clear_of: Option<egui::Rect>,
) {
    let font = egui::FontId::proportional(crate::theme::type_scale::BODY);
    let size = painter
        .layout_no_wrap(text.clone(), font, egui::Color32::WHITE)
        .size();
    let spots = [0.62, 0.8, 0.95, 1.1, 0.45];
    let at = spots
        .iter()
        .map(|&t| segment[0].lerp(segment[1], t))
        .find(|&at| clear_of.is_none_or(|r| !r.expand(2.0).intersects(label_rect(at, size))))
        .unwrap_or_else(|| segment[0].lerp(segment[1], spots[0]));
    label(painter, at, text);
}

/// The closed outline `corners`, drawn by `line`.
fn outline_on(
    painter: &egui::Painter,
    line: &impl Fn(Vec2, Vec2) -> Option<[egui::Pos2; 2]>,
    corners: &[Vec2],
    stroke: egui::Stroke,
) {
    for i in 0..corners.len() {
        if let Some(segment) = line(corners[i], corners[(i + 1) % corners.len()]) {
            painter.line_segment(segment, stroke);
        }
    }
}

/// An arrow from `from` to `to` (the way up stairs), drawn by `line`.
fn arrow(
    painter: &egui::Painter,
    line: &impl Fn(Vec2, Vec2) -> Option<[egui::Pos2; 2]>,
    from: Vec2,
    to: Vec2,
    color: egui::Color32,
) {
    let stroke = egui::Stroke::new(2.0, color);
    let Some(d) = (to - from).try_normalize() else {
        return;
    };
    let head = (to - from).length().min(3.0) * 0.3;
    for segment in [
        line(from, to),
        line(to, to - d * head + d.perp() * head * 0.6),
        line(to, to - d * head - d.perp() * head * 0.6),
    ]
    .into_iter()
    .flatten()
    {
        painter.line_segment(segment, stroke);
    }
}

/// The mark at a snapped point, its shape saying what it snapped to: a
/// square on a corner, a triangle on a wall's middle, a diamond where it
/// lined up, a ring anywhere else.
fn marker(painter: &egui::Painter, at: egui::Pos2, kind: SnapKind, color: egui::Color32) {
    let stroke = egui::Stroke::new(2.0, color);
    match kind {
        SnapKind::Corner | SnapKind::PartCorner | SnapKind::DrawingCorner => {
            let square = egui::Rect::from_center_size(at, egui::vec2(13.0, 13.0));
            painter.rect_stroke(square, 1.0, stroke, egui::StrokeKind::Middle);
        }
        SnapKind::Middle(_) => {
            let points = vec![
                at + egui::vec2(0.0, -8.0),
                at + egui::vec2(7.0, 5.0),
                at + egui::vec2(-7.0, 5.0),
            ];
            painter.add(egui::Shape::closed_line(points, stroke));
        }
        SnapKind::Lined => {
            let points = vec![
                at + egui::vec2(0.0, -8.0),
                at + egui::vec2(8.0, 0.0),
                at + egui::vec2(0.0, 8.0),
                at + egui::vec2(-8.0, 0.0),
            ];
            painter.add(egui::Shape::closed_line(points, stroke));
        }
        _ => {
            painter.circle_stroke(at, 7.0, stroke);
        }
    }
    painter.circle_filled(at, 2.5, color);
}

/// A small label below and right of a snapped point saying what it
/// snapped to.
fn tag(painter: &egui::Painter, at: egui::Pos2, text: &str) {
    let font = egui::FontId::proportional(crate::theme::type_scale::BODY * 0.9);
    let galley = painter.layout_no_wrap(text.to_owned(), font, egui::Color32::WHITE);
    let rect = egui::Rect::from_min_size(
        at + egui::vec2(12.0, 10.0),
        galley.size() + egui::vec2(8.0, 4.0),
    );
    painter.rect_filled(rect, 3.0, GUIDE_COLOR.gamma_multiply(0.85));
    painter.galley(
        rect.min + egui::vec2(4.0, 2.0),
        galley,
        egui::Color32::WHITE,
    );
}

/// A dashed guide from `from` to `to` (world points), with a tick across
/// each end, as the Move tool draws what a part lined up with.
fn dashed(painter: &egui::Painter, screen: &Screen, (from, to): (Vec3, Vec3)) {
    let stroke = egui::Stroke::new(1.5, GUIDE_COLOR);
    let Some([a, b]) = screen.line(from, to) else {
        return;
    };
    painter.extend(egui::Shape::dashed_line(&[a, b], stroke, 6.0, 4.0));
    let across = (b - a).normalized().rot90() * 4.0;
    if across.is_finite() {
        for end in [a, b] {
            painter.line_segment([end - across, end + across], stroke);
        }
    }
}

/// What a snapped point lined up with (dashed lines from each) or
/// follows (the wall it runs square or parallel to, marked along).
fn paint_guides(painter: &egui::Painter, screen: &Screen, plan: &Plan, guides: &Guides, lift: f32) {
    for guide in guides.iter().flatten() {
        match *guide {
            Guide::Line { from, to } => {
                dashed(
                    painter,
                    screen,
                    (plan.to_world(from, lift), plan.to_world(to, lift)),
                );
                if let Some(at) = screen.point(plan.to_world(from, lift)) {
                    painter.circle_filled(at, 3.0, GUIDE_COLOR);
                }
            }
            Guide::Square(id, _) | Guide::Parallel(id, _) => {
                let lines = guides::segments(plan);
                let Some(wall) = lines.iter().find(|w| w.id == id) else {
                    continue;
                };
                if let Some(segment) = screen.line(
                    plan.to_world(wall.start, lift),
                    plan.to_world(wall.end, lift),
                ) {
                    painter.line_segment(
                        segment,
                        egui::Stroke::new(5.0, GUIDE_COLOR.gamma_multiply(0.5)),
                    );
                }
            }
        }
    }
}

/// The spaces either side of an opening's span `from` to `to` along
/// `wall` (to the next opening or the wall's end), measured on the
/// ground under it. `skip` is the opening the span is.
fn paint_gaps(
    painter: &egui::Painter,
    screen: &Screen,
    plan: &Plan,
    wall: &axcenity_procedural::floor_plan::Wall,
    (from, to): (f32, f32),
    skip: Option<InstanceId>,
) {
    let (before, after) = guides::gaps(plan, wall, (from, to), skip);
    let d = wall.direction();
    let lift = 0.05;
    let stroke = egui::Stroke::new(1.5, egui::Color32::WHITE);
    for (a, b) in [(from - before, from), (to, to + after)] {
        if b - a < 0.05 {
            continue;
        }
        let ends = (
            plan.to_world(wall.start + d * a, lift),
            plan.to_world(wall.start + d * b, lift),
        );
        let Some([p, q]) = screen.line(ends.0, ends.1) else {
            continue;
        };
        painter.line_segment([p, q], stroke);
        let across = (q - p).normalized().rot90() * 4.0;
        if across.is_finite() {
            for end in [p, q] {
                painter.line_segment([end - across, end + across], stroke);
            }
        }
        label(painter, p.lerp(q, 0.5), length_text(b - a));
    }
}

/// An opening's [`OpeningNote`]: a dashed line at its height from the
/// opening it lines up with, and what it snapped to over its top. `span`
/// is the opening's from and to along `wall`, and its top.
fn paint_opening_note(
    painter: &egui::Painter,
    screen: &Screen,
    plan: &Plan,
    wall: &axcenity_procedural::floor_plan::Wall,
    ((from, to), top): ((f32, f32), f32),
    note: &OpeningNote,
) {
    let middle = wall.start + wall.direction() * (from + to) / 2.0;
    if let Some(other) = note.other {
        dashed(
            painter,
            screen,
            (
                plan.to_world(other, note.height),
                plan.to_world(middle, note.height),
            ),
        );
    }
    if let Some(at) = screen.point(plan.to_world(middle, top)) {
        tag(painter, at + egui::vec2(-12.0, -34.0), note.text);
    }
}

/// Where `kind`'s tool keeps its preset in `PlanInput::presets`.
fn slot(kind: OpeningKind) -> usize {
    match kind {
        OpeningKind::Door => 0,
        OpeningKind::Window => 1,
        OpeningKind::Opening => 2,
    }
}

/// A length in units, in the unit lengths are shown in (Settings > Units).
/// A plan coordinate tidied as the plan keeps it
/// (`app::floor_plans::tidy`): to a ten-thousandth.
pub fn tidy_point(value: f32) -> f32 {
    (value * 10_000.0).round() / 10_000.0 + 0.0
}

pub(crate) fn length_text(length: f32) -> String {
    axcenity_editor_kit::lengths::text(f64::from(length))
}

/// Draws the FloorPlan `editing`: its walls' lines, corners and openings,
/// and what the tool would add where the mouse is.
pub fn paint(
    painter: &egui::Painter,
    screen: &Screen,
    world: &World,
    editing: Option<InstanceId>,
    selection: &[InstanceId],
    input: &PlanInput,
) {
    let Some(plan) = editing.and_then(|id| Plan::of(world, id)) else {
        return;
    };
    // What the tool would add: blue, or red where it can't go (its
    // ghost's verdict, `super::ghost`).
    let ghost_color = if input.ghost_blocked {
        super::ghost::BLOCKED
    } else {
        super::ghost::FITS
    };
    if let Some(id) = editing {
        gutters::paint(painter, screen, world, id, input);
        roof_draw::paint(painter, screen, &plan, id, input);
        roof_handles::paint(painter, screen, &plan, selection, input);
        stair_handles::paint(painter, screen, &plan, selection, input);
    }
    let lift = 0.05;
    let line = |a: Vec2, b: Vec2| screen.line(plan.to_world(a, lift), plan.to_world(b, lift));
    for wall in &plan.walls {
        let selected = selection.contains(&wall.id);
        let (color, width) = if selected {
            (SELECTED_COLOR, 3.0)
        } else {
            (LINE_COLOR, 2.0)
        };
        if let Some(segment) = line(wall.start, wall.end) {
            painter.line_segment(segment, egui::Stroke::new(width, color));
            // With Edge, one selected wall's length is a box to type in
            // (`corner_edit`).
            let editable = input.tool == PlanTool::Select
                && input.pick == PickMode::Edge
                && selection == [wall.id];
            if selected && !editable {
                label(
                    painter,
                    segment[0].lerp(segment[1], 0.5),
                    length_text(wall.length()),
                );
            }
        }
    }
    // Openings: their span along the wall, thick.
    for opening in &plan.openings {
        let (Some(hole), Some(wall)) = (
            plan.hole(opening),
            plan.walls.iter().find(|w| Some(w.id) == opening.wall),
        ) else {
            continue;
        };
        let d = wall.direction();
        let color = match opening.kind {
            OpeningKind::Window => WINDOW_COLOR,
            _ => DOOR_COLOR,
        };
        let color = if selection.contains(&opening.id) {
            SELECTED_COLOR
        } else {
            color
        };
        if let Some(segment) = line(wall.start + d * hole.from, wall.start + d * hole.to) {
            painter.line_segment(segment, egui::Stroke::new(5.0, color));
        }
        if input.tool == PlanTool::Select
            && let Some(at) = opening_marker(&plan, opening.id).and_then(|m| screen.point(m))
        {
            painter.circle_filled(at, 4.0, color);
            painter.circle_stroke(at, 4.0, egui::Stroke::new(1.0, egui::Color32::BLACK));
        }
        // A selected opening: its hole outlined on its wall, a handle on
        // each edge to resize it by, and its size. (Its distances either
        // side, to click and type, are `distances`'.)
        if input.tool == PlanTool::Select && selection.contains(&opening.id) {
            let corner = |at: f32, up: f32| screen.point(plan.to_world(wall.start + d * at, up));
            let corners = [
                corner(hole.from, hole.sill),
                corner(hole.to, hole.sill),
                corner(hole.to, hole.top),
                corner(hole.from, hole.top),
            ];
            if let [Some(a), Some(b), Some(c), Some(e)] = corners {
                let stroke = egui::Stroke::new(1.5, SELECTED_COLOR);
                for [p, q] in [[a, b], [b, c], [c, e], [e, a]] {
                    painter.line_segment([p, q], stroke);
                }
                label(
                    painter,
                    c.lerp(e, 0.5),
                    format!(
                        "{} × {}",
                        length_text(hole.to - hole.from),
                        length_text(hole.top - hole.sill)
                    ),
                );
            }
            // Shaped tops: the shape itself.
            opening_shape::paint_outline(painter, screen, &plan, wall, &hole);
            for (edge, at) in edge_handles(&plan, opening) {
                if let Some(at) = screen.point(at) {
                    if opening_shape::paint_handle(painter, edge, at) {
                        continue;
                    }
                    let square = egui::Rect::from_center_size(at, egui::vec2(9.0, 9.0));
                    painter.rect_filled(square, 1.0, egui::Color32::WHITE);
                    painter.rect_stroke(
                        square,
                        1.0,
                        egui::Stroke::new(1.5, SELECTED_COLOR),
                        egui::StrokeKind::Middle,
                    );
                }
            }
        }
    }
    // The level below, faintly, to draw this one over.
    if let Some(below) = editing
        .and_then(|id| world.get(id)?.parent())
        .and_then(|parent| Plan::of(world, parent))
    {
        let here = |p: Vec2| plan.to_plan(below.to_world(p, 0.0));
        for wall in &below.walls {
            if let Some(segment) = line(here(wall.start), here(wall.end)) {
                painter.line_segment(segment, egui::Stroke::new(1.5, BELOW_COLOR));
            }
        }
    }
    // Ramps: their outline (round the landings they share where they
    // join), an arrow up them, a line across at each landing's ends and,
    // selected, how high and how steeply they climb, and their whole run.
    let pieces = axcenity_procedural::floor_plan::ramp_pieces(&plan.ramps);
    for (ramp, piece) in plan.ramps.iter().zip(&pieces) {
        let color = if selection.contains(&ramp.id) {
            SELECTED_COLOR
        } else {
            STAIR_COLOR
        };
        outline_on(
            painter,
            &line,
            &piece.outline(ramp),
            egui::Stroke::new(1.5, color),
        );
        arrow(painter, &line, ramp.start, ramp.end, color);
        let d = ramp.direction();
        let side = d.perp() * ramp.width / 2.0;
        let length = ramp.length();
        for stretch in piece.stretches.iter().filter(|s| s.high == s.low) {
            for at in [stretch.from, stretch.to] {
                // Not across where a shared landing turns.
                if at < -0.01 || at > length + 0.01 {
                    continue;
                }
                let middle = ramp.start + d * at;
                if let Some(segment) = line(middle - side, middle + side) {
                    painter.line_segment(segment, egui::Stroke::new(1.0, color));
                }
            }
        }
        if matches!(input.tool, PlanTool::Select | PlanTool::Ramp) {
            for at in [ramp.start, ramp.end] {
                if let Some(at) = screen.point(plan.to_world(at, lift)) {
                    painter.circle_filled(at, 3.5, color);
                }
            }
        }
        // Its own label beside it, clear of its handles, unless one of
        // them shows its value.
        if selection.contains(&ramp.id)
            && stair_handles::lit_piece(input) != Some(ramp.id)
            && let Some(at) =
                stair_handles::summary_spot(&plan, ramp.id, lift).and_then(|at| screen.point(at))
        {
            let sloped: f32 = piece
                .stretches
                .iter()
                .filter(|s| s.high > s.low)
                .map(|s| s.to - s.from)
                .sum();
            let run = axcenity_procedural::floor_plan::ramp_run(&pieces, piece.index);
            let total = run
                .last()
                .map_or(0.0, |&last| pieces[last].top() - pieces[run[0]].foot);
            label(
                painter,
                at,
                ramp_text(piece.climb, sloped, (run.len() > 1).then_some(total)),
            );
        }
    }
    // Stairs: their outline, and an arrow up their first flight.
    for stair in &plan.stairs {
        let color = if selection.contains(&stair.id) {
            SELECTED_COLOR
        } else {
            STAIR_COLOR
        };
        for outline in stair.outlines() {
            outline_on(painter, &line, &outline, egui::Stroke::new(1.5, color));
        }
        arrow(painter, &line, stair.start, stair.end, color);
        if input.tool != PlanTool::Select && input.tool != PlanTool::Stairs {
            continue;
        }
        for at in [stair.start, stair.end] {
            if let Some(at) = screen.point(plan.to_world(at, lift)) {
                painter.circle_filled(at, 3.5, color);
            }
        }
        // A selected straight flight: how high it climbs, in how many
        // steps and how steeply, and a handle on its top to set that.
        if !selection.contains(&stair.id) || stair.shape != StairShape::Straight {
            continue;
        }
        let f = &stair.flight;
        let run = (stair.start.distance(stair.end) - f.trim.0 - f.trim.1).max(0.0);
        let climb = f.top() - f.base;
        if let (Some(top), Some(foot)) = (
            stair_top(&plan, stair).and_then(|at| screen.point(at)),
            stair_top(&plan, stair).and_then(|at| screen.point(at - Vec3::Y * climb)),
        ) {
            painter.line_segment([foot, top], egui::Stroke::new(1.5, SELECTED_COLOR));
            // An up and down arrow, the shared handle for a height
            // (stair handles and railings at creation: it was a square).
            let way = (top - foot).normalized();
            let ink = egui::Stroke::new(1.5, SELECTED_COLOR);
            stair_handles::arrow_head(painter, top, way, egui::Color32::WHITE, ink);
            stair_handles::arrow_head(painter, top, -way, egui::Color32::WHITE, ink);
        }
        // Its own label beside it, clear of its handles, unless one of
        // them shows its value.
        if stair_handles::lit_piece(input) != Some(stair.id)
            && let Some(at) =
                stair_handles::summary_spot(&plan, stair.id, lift).and_then(|at| screen.point(at))
        {
            let grade = climb.atan2(run.max(1e-3)).to_degrees();
            label(
                painter,
                at,
                if f.risers == 0 {
                    // Nothing left to climb: its run reached the floor
                    // above before it.
                    "level: no steps".to_owned()
                } else {
                    format!(
                        "up {} · {} steps · {grade:.0}°",
                        length_text(climb),
                        f.risers
                    )
                },
            );
        }
    }
    // Railings: a line, with their posts.
    for railing in &plan.railings {
        let (color, width) = if selection.contains(&railing.id) {
            (SELECTED_COLOR, 3.0)
        } else {
            (RAILING_COLOR, 2.0)
        };
        if let Some(segment) = line(railing.start, railing.end) {
            painter.line_segment(segment, egui::Stroke::new(width, color));
            for at in segment {
                painter.circle_filled(at, 3.5, color);
            }
            if selection.contains(&railing.id) {
                label(
                    painter,
                    segment[0].lerp(segment[1], 0.5),
                    length_text(railing.start.distance(railing.end)),
                );
            }
        }
    }
    // Fences: a dashed line, with their posts.
    for fence in &plan.fences {
        let (color, width) = if selection.contains(&fence.id) {
            (SELECTED_COLOR, 3.0)
        } else {
            (FENCE_COLOR, 2.0)
        };
        if let Some(segment) = line(fence.start, fence.end) {
            painter.extend(egui::Shape::dashed_line(
                &segment,
                egui::Stroke::new(width, color),
                8.0,
                4.0,
            ));
            for at in segment {
                painter.rect_filled(
                    egui::Rect::from_center_size(at, egui::vec2(6.0, 6.0)),
                    0.0,
                    color,
                );
            }
            if selection.contains(&fence.id) {
                label(
                    painter,
                    segment[0].lerp(segment[1], 0.5),
                    length_text(fence.start.distance(fence.end)),
                );
            }
        }
    }
    // Beams: a broad line, columns a square or a circle their size.
    for beam in &plan.beams {
        let color = if selection.contains(&beam.id) {
            SELECTED_COLOR
        } else {
            STRUCTURE_COLOR
        };
        if let Some(segment) = line(beam.start, beam.end) {
            painter.line_segment(segment, egui::Stroke::new(4.0, color));
            if matches!(input.tool, PlanTool::Select | PlanTool::Beam) {
                for at in segment {
                    painter.circle_filled(at, 3.5, color);
                }
            }
            if selection.contains(&beam.id) {
                label(
                    painter,
                    segment[0].lerp(segment[1], 0.5),
                    length_text(beam.start.distance(beam.end)),
                );
            }
        }
    }
    // Porches: their deck's outline, and their ends.
    let porch_layout = (!plan.porches.is_empty()).then(|| Layout::of(&plan));
    for porch in &plan.porches {
        let color = if selection.contains(&porch.id) {
            SELECTED_COLOR
        } else {
            STRUCTURE_COLOR
        };
        let placed = porch_layout
            .as_ref()
            .and_then(|layout| axcenity_procedural::floor_plan::place_porch(&plan, layout, porch));
        if let Some(placed) = placed {
            outline_on(
                painter,
                &line,
                &placed.deck_outline(),
                egui::Stroke::new(2.0, color),
            );
        }
        if let Some(segment) = line(porch.start, porch.end)
            && matches!(input.tool, PlanTool::Select | PlanTool::Porch)
        {
            for at in segment {
                painter.circle_filled(at, 3.5, color);
            }
        }
    }
    // Skylights: the hole each leaves in its slope, seen from above.
    for light in &plan.skylights {
        let color = if selection.contains(&light.id) {
            SELECTED_COLOR
        } else {
            SKYLIGHT_COLOR
        };
        if let Some(hole) = skylight_hole(&plan, &Layout::of(&plan), light) {
            outline_on(painter, &line, &hole, egui::Stroke::new(2.0, color));
        }
        if let Some(at) = screen.point(plan.to_world(light.at, lift)) {
            painter.circle_filled(at, 3.0, color);
        }
    }
    // Chimneys: the stack's outline where it stands.
    for chimney in &plan.chimneys {
        let color = if selection.contains(&chimney.id) {
            SELECTED_COLOR
        } else {
            STRUCTURE_COLOR
        };
        if let Some((corners, _)) = chimney_footprint(&plan, &Layout::of(&plan), chimney) {
            outline_on(painter, &line, &corners, egui::Stroke::new(2.0, color));
        }
        if let Some(at) = screen.point(plan.to_world(chimney.at, lift)) {
            painter.circle_filled(at, 3.0, color);
        }
    }
    for column in &plan.columns {
        let color = if selection.contains(&column.id) {
            SELECTED_COLOR
        } else {
            STRUCTURE_COLOR
        };
        let stroke = egui::Stroke::new(2.0, color);
        let half = column.width / 2.0;
        match column.shape {
            ColumnShape::Square => {
                let corners = [
                    Vec2::new(-half, -half),
                    Vec2::new(half, -half),
                    Vec2::new(half, half),
                    Vec2::new(-half, half),
                ]
                .map(|c| column.at + c);
                outline_on(painter, &line, &corners, stroke);
            }
            ColumnShape::Round => {
                let ring: Vec<Vec2> = (0..16)
                    .map(|k| {
                        let a = std::f32::consts::TAU * k as f32 / 16.0;
                        column.at + Vec2::new(a.cos(), a.sin()) * half
                    })
                    .collect();
                outline_on(painter, &line, &ring, stroke);
            }
        }
        if let Some(at) = screen.point(plan.to_world(column.at, lift)) {
            painter.circle_filled(at, 3.0, color);
        }
    }
    // Doors: each leaf's swing, as on a drawn plan.
    let layout = Layout::of(&plan);
    for opening in &plan.openings {
        if opening.kind != OpeningKind::Door || opening.model.is_some() {
            continue;
        }
        for swing in swings(&plan, &layout, opening) {
            let (hinge, towards, reach, n) = (swing.hinge, swing.shut, swing.width, swing.n);
            let points: Vec<egui::Pos2> = (0..=12)
                .filter_map(|step| {
                    let angle = std::f32::consts::FRAC_PI_2 * step as f32 / 12.0;
                    let (sin, cos) = angle.sin_cos();
                    let at = hinge + (towards * cos + n * sin) * reach;
                    screen.point(plan.to_world(at, lift))
                })
                .collect();
            let stroke = egui::Stroke::new(1.5, DOOR_COLOR);
            painter.add(egui::Shape::line(points, stroke));
            if let Some(segment) = line(hinge, hinge + n * reach) {
                painter.line_segment(segment, stroke);
            }
        }
    }
    // Corners.
    let mut corners: Vec<Vec2> = Vec::new();
    for wall in &plan.walls {
        for at in [wall.start, wall.end] {
            if !corners
                .iter()
                .any(|c| c.distance(at) <= axcenity_procedural::floor_plan::JOIN)
            {
                corners.push(at);
            }
        }
    }
    let radius = if input.tool == PlanTool::Select {
        5.0
    } else {
        3.5
    };
    for corner in corners {
        if let Some(at) = screen.point(plan.to_world(corner, lift)) {
            painter.circle_filled(at, radius, CORNER_COLOR);
            painter.circle_stroke(at, radius, egui::Stroke::new(1.5, LINE_COLOR));
        }
    }
    // The clicked point, ringed, and the Move arrows.
    if let Some(Target::Corner(point) | Target::End(point)) = input.point
        && let Some(at) = screen.point(plan.to_world(point, lift))
    {
        painter.circle_stroke(at, radius + 3.0, egui::Stroke::new(2.0, SELECTED_COLOR));
    }
    if input.tool == PlanTool::Select {
        // What a click would pick: a corner ringed, or a wall drawn over.
        match input.corner.hot {
            Some(corner_edit::Hot::Point(point)) => {
                if let Some(at) = screen.point(plan.to_world(point, lift)) {
                    painter.circle_stroke(at, radius + 4.0, egui::Stroke::new(2.5, HOVER_COLOR));
                }
            }
            Some(corner_edit::Hot::Line(id)) => {
                if let Some(segment) = plan
                    .walls
                    .iter()
                    .find(|w| w.id == id)
                    .and_then(|w| line(w.start, w.end))
                {
                    painter.line_segment(segment, egui::Stroke::new(5.0, HOVER_COLOR));
                }
            }
            _ => {}
        }
        // The clicked corner's angles and lengths (a selected line's
        // length with Edge), to change.
        let point = match input.point {
            Some(Target::Corner(at) | Target::End(at)) => Some(at),
            _ => None,
        };
        let selected_line = match (input.pick, selection) {
            (PickMode::Edge, [id]) => Some(*id),
            _ => None,
        };
        if let Some(layout) =
            corner_edit::layout(painter, screen, &plan, point, selected_line, &input.corner)
        {
            corner_edit::paint(painter, screen, &plan, &layout, &input.corner);
        }
        // A selected wall's or opening's distances, to click and type.
        if point.is_none() {
            let boxes = distances::layout(painter, screen, &plan, selection, &input.distances);
            distances::paint(painter, &boxes, &input.distances);
        }
    }
    let held = input.arrow_drag.as_ref().map(|drag| drag.handle());
    crate::gizmo::paint(painter, &input.arrows, held.or(input.arrow_hot));
    paint_room_arrows(painter, screen, &plan, input);
    // What the tool would do.
    if let Some(hover) = input.hover {
        if let (Some((_, from)), PlanTool::Wall | PlanTool::Railing | PlanTool::Fence) =
            (input.chain, input.tool)
            && let Some(segment) = line(from, hover.at)
        {
            painter.line_segment(segment, egui::Stroke::new(3.0, ghost_color));
            // What's being typed, or how long it is; its angle to the line
            // before (or the X axis) drawn at the corner it leaves from.
            let text = if input.typed.is_empty() {
                length_text(from.distance(hover.at))
            } else {
                typed_line::label(&input.typed, (from, hover.at), Vec2::X)
            };
            let corner = super::angle_arc::Corner {
                corner: from,
                before: line_back(&plan, input.tool, from),
                way: hover.at - from,
                sweep: None,
            };
            let degrees = super::angle_arc::paint(
                painter,
                screen,
                |p, up| plan.to_world(p, up),
                &corner,
                lift,
                ghost_color,
            );
            // Past the middle, clear of the angle at its start.
            line_label(painter, segment, text, degrees);
        }
        if let (Some(from), PlanTool::Room) = (input.room_from, input.tool) {
            let to = hover.at;
            let corners = [from, Vec2::new(to.x, from.y), to, Vec2::new(from.x, to.y)];
            for i in 0..4 {
                if let Some(segment) = line(corners[i], corners[(i + 1) % 4]) {
                    painter.line_segment(segment, egui::Stroke::new(3.0, ghost_color));
                }
            }
            if let Some(at) = screen.point(plan.to_world((from + to) / 2.0, lift)) {
                let size = (to - from).abs();
                label(
                    painter,
                    at,
                    format!("{} × {}", length_text(size.x), length_text(size.y)),
                );
            }
        }
        if let (Some(from), PlanTool::Beam | PlanTool::Porch) = (input.room_from, input.tool)
            && let Some(segment) = line(from, hover.at)
        {
            painter.line_segment(segment, egui::Stroke::new(5.0, ghost_color));
            let corner = super::angle_arc::Corner {
                corner: from,
                before: line_back(&plan, input.tool, from),
                way: hover.at - from,
                sweep: None,
            };
            let degrees = super::angle_arc::paint(
                painter,
                screen,
                |p, up| plan.to_world(p, up),
                &corner,
                lift,
                ghost_color,
            );
            line_label(
                painter,
                segment,
                length_text(from.distance(hover.at)),
                degrees,
            );
        }
        if input.tool == PlanTool::Column
            && let Some(at) = screen.point(plan.to_world(hover.at, lift))
        {
            painter.circle_stroke(at, 7.0, egui::Stroke::new(2.5, ghost_color));
        }
        if let (Some((plan_id, from)), PlanTool::Ramp) = (input.chain, input.tool)
            && from.distance(hover.at) >= 0.1
        {
            let width = plan
                .ramps
                .iter()
                .find(|r| r.end.distance(from) <= JOIN)
                .map_or(4.0, |r| r.width);
            let problem = ramp_problem(&plan, from, hover.at);
            let color = if problem.is_some() {
                super::ghost::BLOCKED
            } else {
                super::ghost::FITS
            };
            let side = (hover.at - from).normalize_or_zero().perp() * width / 2.0;
            let outline = [from - side, hover.at - side, hover.at + side, from + side];
            outline_on(painter, &line, &outline, egui::Stroke::new(2.5, color));
            arrow(painter, &line, from, hover.at, color);
            // What it'd climb, on from the run it joins (its foot on the
            // floor here; the ground's height comes when it's placed).
            let base = plan
                .ramps
                .iter()
                .find(|r| r.end.distance(from) <= JOIN)
                .map_or(0.0, |r| r.base);
            let drawn =
                axcenity_procedural::floor_plan::draw_ramp_on(&plan, plan_id, from, hover.at, base);
            if let Some(at) = screen.point(plan.to_world(from.lerp(hover.at, 0.5), lift)) {
                let joins = plan.ramps.iter().any(|r| r.end.distance(from) <= JOIN);
                let text = match problem {
                    Some(why) => why,
                    None => format!(
                        "{} · {}",
                        length_text(from.distance(hover.at)),
                        ramp_text(
                            drawn.climb,
                            drawn.along * drawn.climb,
                            joins.then_some(drawn.total),
                        )
                    ),
                };
                label(painter, at, text);
            }
        }
        if let (Some(from), PlanTool::Stairs) = (
            input.room_from.or(input.chain.map(|(_, at)| at)),
            input.tool,
        ) && let Some(outline) = well(
            input.stair_shape,
            input.stair_turn_left,
            (from, hover.at),
            4.0,
        ) {
            outline_on(
                painter,
                &line,
                &outline,
                egui::Stroke::new(2.5, ghost_color),
            );
            arrow(painter, &line, from, hover.at, ghost_color);
        }
        if let Some(at) = screen.point(plan.to_world(hover.at, lift)) {
            let color = match hover.kind {
                SnapKind::Corner
                | SnapKind::PartCorner
                | SnapKind::DrawingCorner
                | SnapKind::Middle(_) => SELECTED_COLOR,
                SnapKind::Wall(_) => LINE_COLOR,
                SnapKind::PartEdge(_) | SnapKind::DrawingEdge(_) => PART_EDGE_COLOR,
                SnapKind::Lined => GUIDE_COLOR,
                _ => ghost_color,
            };
            // The part's edge it's on, drawn along its length.
            if let SnapKind::PartEdge([a, b]) | SnapKind::DrawingEdge([a, b]) = hover.kind
                && let (Some(a), Some(b)) = (
                    screen.point(plan.to_world(a, lift)),
                    screen.point(plan.to_world(b, lift)),
                )
            {
                painter.line_segment([a, b], egui::Stroke::new(2.0, PART_EDGE_COLOR));
            }
            marker(painter, at, hover.kind, color);
            if let Some(text) = hover.tag() {
                tag(painter, at, &text);
            }
        }
        // What it lined up with or follows.
        paint_guides(painter, screen, &plan, &hover.guides, lift);
    }
    // A new opening's outline, on its wall.
    if let (Some((wall_id, offset)), Some(kind)) = (input.hover_opening, input.tool.opening())
        && let Some(wall) = plan.walls.iter().find(|w| w.id == wall_id)
    {
        let preset = input.preset(kind);
        let (width, height, sill) = (preset.width, preset.height, preset.sill);
        let width = width.min(wall.length());
        let middle = offset.clamp(width / 2.0, wall.length() - width / 2.0);
        let top = (sill + height).min(wall.height);
        let d = wall.direction();
        let (a, b) = (
            wall.start + d * (middle - width / 2.0),
            wall.start + d * (middle + width / 2.0),
        );
        let outline = [(a, sill), (b, sill), (b, top), (a, top)];
        for i in 0..4 {
            let (p, q) = (outline[i], outline[(i + 1) % 4]);
            if let Some(segment) = screen.line(plan.to_world(p.0, p.1), plan.to_world(q.0, q.1)) {
                painter.line_segment(segment, egui::Stroke::new(2.5, ghost_color));
            }
        }
        let span = (middle - width / 2.0, middle + width / 2.0);
        paint_gaps(painter, screen, &plan, wall, span, None);
        if let Some(note) = input.opening_note.filter(|n| n.opening.is_none()) {
            paint_opening_note(painter, screen, &plan, wall, (span, top), &note);
        }
    }
    // Why an opening being slid or resized is where it is.
    if let Some(note) = input.opening_note
        && let Some(id) = note.opening
        && let Some(item) = plan.openings.iter().find(|o| o.id == id)
        && let Some(hole) = plan.hole(item)
        && let Some(wall) = plan.walls.iter().find(|w| Some(w.id) == item.wall)
    {
        paint_opening_note(
            painter,
            screen,
            &plan,
            wall,
            ((hole.from, hole.to), hole.top),
            &note,
        );
    }
}

/// A selected room's wall arrows, the one under the mouse lit; while one
/// is dragged, it alone, lit, with how far the wall has moved by it.
fn paint_room_arrows(painter: &egui::Painter, screen: &Screen, plan: &Plan, input: &PlanInput) {
    let lit = Some(crate::gizmo::Handle::Move(crate::gizmo::Axis::X));
    let typing = input
        .typing_room_wall()
        .then_some(())
        .and(input.room_last.as_ref());
    if let Some(drag) = input.room_drag.as_ref().or(typing) {
        let arrow = room_arrows::RoomArrow {
            at: drag.arrow.at + drag.arrow.out * drag.by,
            ..drag.arrow
        };
        crate::gizmo::paint(painter, &room_arrows::shapes(plan, &arrow, screen), lit);
        if let Some(at) = screen.point(plan.to_world(arrow.at, arrow.top)) {
            let words = if !input.typed.is_empty() {
                input.typed.clone()
            } else if drag.by >= 0.0 {
                format!("{} out", length_text(drag.by))
            } else {
                format!("{} in", length_text(-drag.by))
            };
            tag(painter, at, &words);
        }
        return;
    }
    for (i, (_, shapes)) in input.room_arrows.iter().enumerate() {
        let hot = (input.room_hot == Some(i)).then_some(()).and(lit);
        crate::gizmo::paint(painter, shapes, hot);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_core::{Value, Vector2};
    use axcenity_render::Camera;
    // Drawn roofs:
    mod roof_draw;
    // Roof handles:
    mod roof_handles;

    pub(super) const SIZE: egui::Vec2 = egui::vec2(800.0, 600.0);

    pub(super) fn screen() -> Screen {
        // Straight down at the plan, so the plan's X is across the screen.
        let camera = Camera {
            position: Vec3::new(0.0, 100.0, 0.01),
            look_at: Vec3::ZERO,
            fov_y_degrees: 60.0,
        };
        Screen::new(camera, egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE))
    }

    /// Where the plan's point `at` is on the screen.
    pub(super) fn spot(at: (f32, f32)) -> egui::Pos2 {
        screen().point(Vec3::new(at.0, 0.0, at.1)).unwrap()
    }

    pub(super) fn frame(
        ctx: &egui::Context,
        input: &mut PlanInput,
        world: &World,
        plan: InstanceId,
        events: Vec<egui::Event>,
    ) -> (Option<PlanAction>, bool) {
        frame_on(ctx, (&screen(), &[]), input, world, plan, events)
    }

    /// A frame seen on `screen` with `selection` selected.
    pub(super) fn frame_on(
        ctx: &egui::Context,
        (screen, selection): (&Screen, &[InstanceId]),
        input: &mut PlanInput,
        world: &World,
        plan: InstanceId,
        events: Vec<egui::Event>,
    ) -> (Option<PlanAction>, bool) {
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE)),
            events,
            ..Default::default()
        };
        let mut out = (None, false);
        let mut output = ctx.run_ui(raw, |ui| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    let response = ui.allocate_rect(ui.max_rect(), egui::Sense::click_and_drag());
                    out = input.input(ui, &response, screen, world, Some(plan), selection);
                });
        });
        output.textures_delta.clear();
        out
    }

    pub(super) fn button(at: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// A click at the plan's point `at`: the actions of its frames.
    pub(super) fn click(
        ctx: &egui::Context,
        input: &mut PlanInput,
        world: &World,
        plan: InstanceId,
        at: (f32, f32),
    ) -> Vec<PlanAction> {
        let p = spot(at);
        [
            vec![egui::Event::PointerMoved(p)],
            vec![button(p, true)],
            vec![button(p, false)],
            vec![],
        ]
        .into_iter()
        .filter_map(|events| frame(ctx, input, world, plan, events).0)
        .collect()
    }

    pub(super) fn setup() -> (egui::Context, World, InstanceId) {
        let mut world = World::new();
        let plan = world.create(ClassName::FloorPlan).unwrap();
        world.set_parent(plan, Some(world.workspace())).unwrap();
        (egui::Context::default(), world, plan)
    }

    pub(super) fn add_wall(world: &mut World, plan: InstanceId, a: Vec2, b: Vec2) -> InstanceId {
        let wall = world.create(ClassName::PlanWall).unwrap();
        world
            .set_property(wall, "Start", Value::Vector2(Vector2::new(a.x, a.y)))
            .unwrap();
        world
            .set_property(wall, "End", Value::Vector2(Vector2::new(b.x, b.y)))
            .unwrap();
        world.set_parent(wall, Some(plan)).unwrap();
        wall
    }

    #[test]
    fn clicks_with_the_wall_tool_draw_a_run_of_walls_that_ends_on_a_corner() {
        let (ctx, mut world, plan) = setup();
        let mut input = PlanInput {
            tool: PlanTool::Wall,
            ..PlanInput::default()
        };
        assert!(click(&ctx, &mut input, &world, plan, (0.0, 0.0)).is_empty());
        // Near enough to the grid and to a straight line: snapped.
        let made = click(&ctx, &mut input, &world, plan, (10.2, 0.3));
        let [
            PlanAction::AddWalls {
                corners, closed, ..
            },
        ] = made.as_slice()
        else {
            panic!("{made:?}");
        };
        assert!(!closed);
        assert_eq!(corners, &vec![Vec2::ZERO, Vec2::new(10.0, 0.0)]);
        add_wall(&mut world, plan, corners[0], corners[1]);
        let made = click(&ctx, &mut input, &world, plan, (10.0, 8.0));
        let [PlanAction::AddWalls { corners, .. }] = made.as_slice() else {
            panic!("{made:?}");
        };
        assert_eq!(corners[0], Vec2::new(10.0, 0.0));
        add_wall(&mut world, plan, corners[0], corners[1]);
        // Back on the first corner: it joins there and the run ends.
        let made = click(&ctx, &mut input, &world, plan, (0.1, 0.1));
        let [PlanAction::AddWalls { corners, .. }] = made.as_slice() else {
            panic!("{made:?}");
        };
        assert_eq!(corners[1], Vec2::ZERO);
        assert!(!input.drawing());
    }

    #[test]
    fn a_typed_length_places_the_next_corner_that_far_towards_the_mouse() {
        let (ctx, world, plan) = setup();
        let mut input = PlanInput {
            tool: PlanTool::Wall,
            ..PlanInput::default()
        };
        assert!(click(&ctx, &mut input, &world, plan, (0.0, 0.0)).is_empty());
        assert!(input.takes_keys());
        // The mouse off along +X a little above it; "12" typed, then Enter.
        let toward = spot((5.0, 0.2));
        frame(
            &ctx,
            &mut input,
            &world,
            plan,
            vec![egui::Event::PointerMoved(toward)],
        );
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        for events in [
            vec![egui::Event::Text("1".into())],
            vec![egui::Event::Text("3".into())],
            vec![key(egui::Key::Backspace)],
            vec![egui::Event::Text("2".into())],
        ] {
            frame(&ctx, &mut input, &world, plan, events);
        }
        assert_eq!(input.typed, "12");
        let (made, _) = frame(&ctx, &mut input, &world, plan, vec![key(egui::Key::Enter)]);
        let Some(PlanAction::AddWalls { corners, .. }) = made else {
            panic!("{made:?}");
        };
        // Snapped towards the mouse (0.2 off over 5 is on the 15° line
        // along X), 12 long.
        assert!(corners[0].distance(Vec2::ZERO) < 1e-3, "{corners:?}");
        assert!((corners[1].length() - 12.0).abs() < 1e-3, "{corners:?}");
        assert!(input.typed.is_empty() && input.drawing());
    }

    #[test]
    fn escape_ends_the_run_then_puts_the_wall_tool_down() {
        let (ctx, world, plan) = setup();
        let mut input = PlanInput {
            tool: PlanTool::Wall,
            ..PlanInput::default()
        };
        let escape = || {
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }]
        };
        click(&ctx, &mut input, &world, plan, (0.0, 0.0));
        assert!(input.drawing());
        frame(&ctx, &mut input, &world, plan, escape());
        assert!(!input.drawing(), "the first Escape ends the run");
        assert_eq!(input.tool, PlanTool::Wall, "and the tool stays armed");
        frame(&ctx, &mut input, &world, plan, escape());
        assert_eq!(input.tool, PlanTool::Select, "the second puts it down");
    }

    #[test]
    fn typed_lengths_take_units_and_math_and_a_bare_number_is_in_the_shown_unit() {
        assert_eq!(typed_length_of("12"), Some(12.0));
        assert_eq!(typed_length_of("2*4+1"), Some(9.0));
        let metres = typed_length_of("3.5m").unwrap();
        assert!((metres - 10.0).abs() < 1e-3, "{metres}");
        let feet = typed_length_of("12ft 6in").unwrap();
        assert!((feet - 12.5 * 0.3048 / 0.35).abs() < 1e-3, "{feet}");
        assert_eq!(typed_length_of("-3"), None);
        assert_eq!(typed_length_of("ab"), None);
    }

    #[test]
    fn a_wall_ending_nearly_on_a_corner_joins_it_instead_of_stopping_short() {
        let (ctx, mut world, plan) = setup();
        // Thick walls, so a point can be within a wall's thickness of a
        // corner and still too far from it on screen to snap to it.
        world
            .set_property(plan, "WallThickness", Value::Number(3.0))
            .unwrap();
        add_wall(&mut world, plan, Vec2::ZERO, Vec2::new(10.0, 0.0));
        add_wall(&mut world, plan, Vec2::new(10.0, 0.0), Vec2::new(10.0, 8.0));
        let mut input = PlanInput {
            tool: PlanTool::Wall,
            ..PlanInput::default()
        };
        assert!(click(&ctx, &mut input, &world, plan, (10.0, 8.0)).is_empty());
        // Too far from the corner on screen to snap to it as the mouse
        // passes, and the turn rounded to 15 degrees with its length on
        // the grid would end at (2.9, 0.9): more than a wall's thickness
        // off.
        let near = (2.2, 1.6);
        assert!(spot(near).distance(spot((0.0, 0.0))) > CORNER_POINTS);
        let made = click(&ctx, &mut input, &world, plan, near);
        let [PlanAction::AddWalls { corners, .. }] = made.as_slice() else {
            panic!("{made:?}");
        };
        assert_eq!(corners, &vec![Vec2::new(10.0, 8.0), Vec2::ZERO]);
        // Joined there, so the run ends.
        assert!(!input.drawing());
        // Further off than a wall's thickness, a point stays where it is.
        assert!(click(&ctx, &mut input, &world, plan, (10.0, 8.0)).is_empty());
        let made = click(&ctx, &mut input, &world, plan, (4.0, 3.0));
        let [PlanAction::AddWalls { corners, .. }] = made.as_slice() else {
            panic!("{made:?}");
        };
        assert_ne!(corners[1], Vec2::ZERO);
    }

    #[test]
    fn wall_corners_snap_to_the_corners_and_edges_of_parts_beside_the_plan() {
        let (ctx, mut world, plan) = setup();
        // A slab 12 x 12 standing off the grid: its outline from (3.3, 5.4)
        // to (15.3, 17.4) seen from above.
        let part = world.create(ClassName::Part).unwrap();
        for (name, value) in [
            ("Position", axcenity_core::Vector3::new(9.3, 1.0, 11.4)),
            ("Size", axcenity_core::Vector3::new(12.0, 2.0, 12.0)),
        ] {
            world
                .set_property(part, name, Value::Vector3(value))
                .unwrap();
        }
        world.set_parent(part, Some(world.workspace())).unwrap();
        let mut input = PlanInput {
            tool: PlanTool::Wall,
            ..PlanInput::default()
        };
        assert!(click(&ctx, &mut input, &world, plan, (3.35, 5.45)).is_empty());
        let made = click(&ctx, &mut input, &world, plan, (15.35, 11.0));
        let [PlanAction::AddWalls { corners, .. }] = made.as_slice() else {
            panic!("{made:?}");
        };
        // On the slab's corner, then on its far side (on the grid along
        // it, from its corner).
        assert!(
            corners[0].distance(Vec2::new(3.3, 5.4)) < 1e-3,
            "{corners:?}"
        );
        assert!((corners[1].x - 15.3).abs() < 1e-3, "{corners:?}");
        assert!((corners[1].y - 11.4).abs() < 1e-3, "{corners:?}");
    }

    #[test]
    fn a_snap_to_the_drawing_under_the_plan_is_called_the_drawings() {
        let (ctx, mut world, plan) = setup();
        // A part's outline from (3.3, 5.4) to (15.3, 17.4), as above, and
        // one line of a drawing from (-12.3, -7.7) to (-2.3, -7.7).
        let part = world.create(ClassName::Part).unwrap();
        for (name, value) in [
            ("Position", axcenity_core::Vector3::new(9.3, 1.0, 11.4)),
            ("Size", axcenity_core::Vector3::new(12.0, 2.0, 12.0)),
        ] {
            world
                .set_property(part, name, Value::Vector3(value))
                .unwrap();
        }
        world.set_parent(part, Some(world.workspace())).unwrap();
        let mut input = PlanInput {
            tool: PlanTool::Wall,
            underlay_lines: vec![[Vec2::new(-12.3, -7.7), Vec2::new(-2.3, -7.7)]],
            ..PlanInput::default()
        };
        let on_end = hover_at(&ctx, &mut input, &world, plan, (-12.25, -7.65));
        assert_eq!(on_end.kind, SnapKind::DrawingCorner);
        assert!(on_end.at.distance(Vec2::new(-12.3, -7.7)) < 1e-3);
        assert_eq!(on_end.tag().as_deref(), Some("Drawing corner"));
        let on_line = hover_at(&ctx, &mut input, &world, plan, (-6.0, -7.6));
        assert!(
            matches!(on_line.kind, SnapKind::DrawingEdge(_)),
            "{on_line:?}"
        );
        assert_eq!(on_line.tag().as_deref(), Some("Drawing line"));
        // A part's corner is still a part's.
        let on_part = hover_at(&ctx, &mut input, &world, plan, (3.35, 5.45));
        assert_eq!(on_part.kind, SnapKind::PartCorner);
        assert_eq!(on_part.tag().as_deref(), Some("Part corner"));
    }

    #[test]
    fn dragging_with_the_room_tool_makes_four_walls_round_a_rectangle() {
        let (ctx, world, plan) = setup();
        let mut input = PlanInput {
            tool: PlanTool::Room,
            ..PlanInput::default()
        };
        let (from, to) = (spot((-4.0, -3.0)), spot((8.0, 6.0)));
        let mut actions = Vec::new();
        for events in [
            vec![egui::Event::PointerMoved(from)],
            vec![button(from, true)],
            vec![egui::Event::PointerMoved(from.lerp(to, 0.5))],
            vec![egui::Event::PointerMoved(to)],
            vec![button(to, false)],
        ] {
            actions.extend(frame(&ctx, &mut input, &world, plan, events).0);
        }
        let [
            PlanAction::AddWalls {
                corners, closed, ..
            },
        ] = actions.as_slice()
        else {
            panic!("{actions:?}");
        };
        assert!(closed);
        assert_eq!(corners[0], Vec2::new(-4.0, -3.0));
        assert_eq!(corners[2], Vec2::new(8.0, 6.0));
    }

    #[test]
    fn dragging_with_the_stairs_tool_adds_stairs_up_the_drag() {
        let (ctx, world, plan) = setup();
        let mut input = PlanInput {
            tool: PlanTool::Stairs,
            ..PlanInput::default()
        };
        let (from, to) = (spot((2.0, -6.0)), spot((2.0, 6.0)));
        let mut actions = Vec::new();
        for events in [
            vec![egui::Event::PointerMoved(from)],
            vec![button(from, true)],
            vec![egui::Event::PointerMoved(from.lerp(to, 0.5))],
            vec![egui::Event::PointerMoved(to)],
            vec![button(to, false)],
        ] {
            actions.extend(frame(&ctx, &mut input, &world, plan, events).0);
        }
        let [PlanAction::AddStair { start, end, .. }] = actions.as_slice() else {
            panic!("{actions:?}");
        };
        // Snapped to the grid (and the angle from the foot).
        assert!(start.distance(Vec2::new(2.0, -6.0)) < 1e-3, "{start}");
        assert!(end.distance(Vec2::new(2.0, 6.0)) < 1e-3, "{end}");
    }

    #[test]
    fn clicking_on_with_the_ramp_tool_draws_a_run_and_backspace_takes_one_back() {
        let (ctx, mut world, plan) = setup();
        let mut input = PlanInput {
            tool: PlanTool::Ramp,
            ..PlanInput::default()
        };
        // The foot, then each turn: a ramp each from the last point.
        assert!(click(&ctx, &mut input, &world, plan, (0.0, -12.0)).is_empty());
        let mut made = click(&ctx, &mut input, &world, plan, (0.0, 12.0));
        made.extend(click(&ctx, &mut input, &world, plan, (8.0, 12.0)));
        let wanted = [((0.0, -12.0), (0.0, 12.0)), ((0.0, 12.0), (8.0, 12.0))];
        assert_eq!(made.len(), 2, "{made:?}");
        for (action, (a, b)) in made.iter().zip(wanted) {
            let PlanAction::AddRamp { start, end, .. } = action else {
                panic!("{action:?}");
            };
            assert!(start.distance(Vec2::new(a.0, a.1)) < 1e-3, "{start}");
            assert!(end.distance(Vec2::new(b.0, b.1)) < 1e-3, "{end}");
        }
        assert!(input.takes_keys());
        // Backspace takes back the last piece, made as the app would.
        let mut ids = Vec::new();
        for (a, b) in wanted {
            let ramp = world.create(ClassName::PlanRamp).unwrap();
            for (name, at) in [("Start", a), ("End", b)] {
                world
                    .set_property(ramp, name, Value::Vector2(Vector2::new(at.0, at.1)))
                    .unwrap();
            }
            world.set_parent(ramp, Some(plan)).unwrap();
            ids.push(ramp);
        }
        let key = egui::Event::Key {
            key: egui::Key::Backspace,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let (made, _) = frame(&ctx, &mut input, &world, plan, vec![key.clone()]);
        assert_eq!(made, Some(PlanAction::RemoveRamp(ids[1])));
        // Drawing on goes from the point before.
        let back = input.chain.map(|(_, at)| at).unwrap();
        assert!(back.distance(Vec2::new(0.0, 12.0)) < 1e-3, "{back}");
        let (made, _) = frame(&ctx, &mut input, &world, plan, vec![key.clone()]);
        assert_eq!(made, Some(PlanAction::RemoveRamp(ids[0])));
        // Back to the foot: once more stops.
        let (made, _) = frame(&ctx, &mut input, &world, plan, vec![key]);
        assert_eq!(made, None);
        assert!(!input.drawing());
    }

    #[test]
    fn a_ramp_piece_turning_straight_back_is_red_and_not_placed() {
        let (ctx, mut world, plan) = setup();
        let ramp = world.create(ClassName::PlanRamp).unwrap();
        for (name, at) in [("Start", (0.0, -12.0)), ("End", (0.0, 12.0))] {
            world
                .set_property(ramp, name, Value::Vector2(Vector2::new(at.0, at.1)))
                .unwrap();
        }
        world.set_parent(ramp, Some(plan)).unwrap();
        let drawn = Plan::of(&world, plan).unwrap();
        assert!(ramp_problem(&drawn, Vec2::new(0.0, 12.0), Vec2::new(0.0, 0.0)).is_some());
        assert!(ramp_problem(&drawn, Vec2::new(0.0, 12.0), Vec2::new(6.0, 12.0)).is_none());
        assert!(ramp_problem(&drawn, Vec2::new(0.0, 12.0), Vec2::new(0.0, 12.5)).is_some());
        let mut input = PlanInput {
            tool: PlanTool::Ramp,
            ..PlanInput::default()
        };
        // From the ramp's top: straight back down it adds nothing, a turn
        // does.
        assert!(click(&ctx, &mut input, &world, plan, (0.0, 12.0)).is_empty());
        assert!(click(&ctx, &mut input, &world, plan, (0.0, 0.0)).is_empty());
        let made = click(&ctx, &mut input, &world, plan, (6.0, 12.0));
        assert!(
            matches!(made.as_slice(), [PlanAction::AddRamp { .. }]),
            "{made:?}"
        );
    }

    fn add_stair(world: &mut World, plan: InstanceId, a: Vec2, b: Vec2) -> InstanceId {
        let stair = world.create(ClassName::PlanStair).unwrap();
        for (name, at) in [("Start", a), ("End", b)] {
            world
                .set_property(stair, name, Value::Vector2(Vector2::new(at.x, at.y)))
                .unwrap();
        }
        world.set_parent(stair, Some(plan)).unwrap();
        stair
    }

    /// A drag from `from` to `to` seen on `screen` with `selection`
    /// selected: the last action it made.
    fn drag_on(
        ctx: &egui::Context,
        (screen, selection): (&Screen, &[InstanceId]),
        input: &mut PlanInput,
        world: &World,
        plan: InstanceId,
        (from, to): (egui::Pos2, egui::Pos2),
    ) -> Option<PlanAction> {
        let mut last = None;
        for events in [
            vec![egui::Event::PointerMoved(from)],
            vec![button(from, true)],
            vec![egui::Event::PointerMoved(from.lerp(to, 0.5))],
            vec![egui::Event::PointerMoved(to)],
            vec![button(to, false)],
        ] {
            let (action, _) = frame_on(ctx, (screen, selection), input, world, plan, events);
            last = action.or(last);
        }
        last
    }

    #[test]
    fn the_gutter_tools_show_the_eave_or_downspout_under_the_pointer_and_a_drag_live() {
        use gutters::Hover;
        let (ctx, mut world, plan) = setup();
        let corners = [(0.0, 0.0), (30.0, 0.0), (30.0, 20.0), (0.0, 20.0)];
        for i in 0..4 {
            let (a, b) = (corners[i], corners[(i + 1) % 4]);
            add_wall(&mut world, plan, Vec2::new(a.0, a.1), Vec2::new(b.0, b.1));
        }
        let roof = world.create(ClassName::PlanRoof).unwrap();
        world.set_parent(roof, Some(plan)).unwrap();
        let mut input = PlanInput {
            tool: PlanTool::Gutter,
            ..Default::default()
        };
        // Where the plan's point `at` is at the eaves' height (10).
        let spot = |at: (f32, f32)| screen().point(Vec3::new(at.0, 10.0, at.1)).unwrap();
        let hover_at = |input: &mut PlanInput, at: (f32, f32)| {
            // Twice: the plan's area takes the pointer from its second frame.
            for _ in 0..2 {
                let moved = vec![egui::Event::PointerMoved(spot(at))];
                frame(&ctx, input, &world, plan, moved);
            }
            input.gutter_hover
        };
        // Over the front eave, which Automatic gutters: a click takes it off.
        assert!(matches!(
            hover_at(&mut input, (15.0, -1.0)),
            Hover::Stretch { guttered: true, .. }
        ));
        // Over the middle of the roof, no eave near: nothing.
        assert_eq!(hover_at(&mut input, (15.0, 10.0)), Hover::Nothing);

        // The Downspout tool: on the gutter, a new one there; on its
        // downspout, that one.
        input.tool = PlanTool::Downspout;
        assert!(matches!(
            hover_at(&mut input, (15.0, -1.0)),
            Hover::Spout { there: false, .. }
        ));
        let eaves = gutters::Eaves::of(&world, plan).unwrap();
        let spout = *eaves.roofs[0]
            .1
            .downspouts
            .iter()
            .find(|s| s.y < 0.0)
            .unwrap();
        assert!(matches!(
            hover_at(&mut input, (spout.x, spout.y)),
            Hover::Spout { there: true, .. }
        ));
        // Dragged along, it follows the pointer while the button's down,
        // and lets go as a move.
        let (from, to) = (spot((spout.x, spout.y)), spot((20.0, -1.0)));
        let mut seen = Vec::new();
        let mut last = None;
        for events in [
            vec![egui::Event::PointerMoved(from)],
            vec![button(from, true)],
            vec![egui::Event::PointerMoved(from.lerp(to, 0.5))],
            vec![egui::Event::PointerMoved(to)],
            vec![button(to, false)],
        ] {
            let (action, _) = frame(&ctx, &mut input, &world, plan, events);
            seen.push(input.gutter_hover);
            last = action.or(last);
        }
        let Some(Hover::Drag { to: shown, .. }) = seen.get(3).copied() else {
            panic!("{seen:?}");
        };
        assert!((shown.x - 20.0).abs() < 1.0, "{shown}");
        assert!(matches!(last, Some(PlanAction::Downspout { from, to, .. }) if from != to));
    }

    #[test]
    fn one_drag_with_the_stairs_tool_adds_one_flight_and_another_starts_from_its_top() {
        let (ctx, mut world, plan) = setup();
        let mut input = PlanInput {
            tool: PlanTool::Stairs,
            ..PlanInput::default()
        };
        let first = drag_on(
            &ctx,
            (&screen(), &[]),
            &mut input,
            &world,
            plan,
            (spot((2.0, -6.0)), spot((2.0, 0.0))),
        );
        assert!(
            matches!(first, Some(PlanAction::AddStair { .. })),
            "{first:?}"
        );
        // A click after it adds nothing: the flight is done.
        assert!(click(&ctx, &mut input, &world, plan, (8.0, 0.0)).is_empty());
        // A drag from near its top starts there, so the flights join.
        add_stair(&mut world, plan, Vec2::new(2.0, -6.0), Vec2::new(2.0, 0.0));
        let next = drag_on(
            &ctx,
            (&screen(), &[]),
            &mut input,
            &world,
            plan,
            (spot((2.1, 0.1)), spot((8.0, 0.0))),
        );
        let Some(PlanAction::AddStair { start, end, .. }) = next else {
            panic!("{next:?}");
        };
        assert!(start.distance(Vec2::new(2.0, 0.0)) < 1e-3, "{start}");
        assert!(end.distance(Vec2::new(8.0, 0.0)) < 1e-3, "{end}");
    }

    #[test]
    fn the_column_tool_stands_a_column_at_a_click_and_a_beam_drag_starts_on_it() {
        let (ctx, mut world, plan) = setup();
        let mut input = PlanInput {
            tool: PlanTool::Column,
            ..PlanInput::default()
        };
        let made = click(&ctx, &mut input, &world, plan, (4.0, 2.0));
        let [PlanAction::AddColumn { at, .. }] = made.as_slice() else {
            panic!("{made:?}");
        };
        assert!(at.distance(Vec2::new(4.0, 2.0)) < 1e-3, "{at}");
        let column = world.create(ClassName::PlanColumn).unwrap();
        world
            .set_property(column, "Point", Value::Vector2(Vector2::new(4.3, 2.2)))
            .unwrap();
        world.set_parent(column, Some(plan)).unwrap();
        // A beam dragged from near the column starts on it.
        input.tool = PlanTool::Beam;
        let beam = drag_on(
            &ctx,
            (&screen(), &[]),
            &mut input,
            &world,
            plan,
            (spot((4.4, 2.3)), spot((12.0, 2.0))),
        );
        let Some(PlanAction::AddBeam { start, end, .. }) = beam else {
            panic!("{beam:?}");
        };
        assert!(start.distance(Vec2::new(4.3, 2.2)) < 1e-3, "{start}");
        // Its length snaps from its start.
        assert!(
            (end.y - 2.2).abs() < 1e-3 && (end.x - 12.0).abs() < 0.5,
            "{end}"
        );
    }

    #[test]
    fn the_railing_tool_adds_a_railing_from_each_post_to_the_next_click() {
        let (ctx, world, plan) = setup();
        let mut input = PlanInput {
            tool: PlanTool::Railing,
            ..PlanInput::default()
        };
        assert!(click(&ctx, &mut input, &world, plan, (0.0, 0.0)).is_empty());
        let mut made = click(&ctx, &mut input, &world, plan, (6.0, 0.0));
        made.extend(click(&ctx, &mut input, &world, plan, (6.0, 4.0)));
        let wanted = [((0.0, 0.0), (6.0, 0.0)), ((6.0, 0.0), (6.0, 4.0))];
        assert_eq!(made.len(), 2, "{made:?}");
        for (action, (a, b)) in made.iter().zip(wanted) {
            let PlanAction::AddRailing { start, end, .. } = action else {
                panic!("{action:?}");
            };
            assert!(start.distance(Vec2::new(a.0, a.1)) < 1e-3, "{start}");
            assert!(end.distance(Vec2::new(b.0, b.1)) < 1e-3, "{end}");
        }
    }

    #[test]
    fn dragging_where_two_flights_meet_moves_both() {
        let (ctx, mut world, plan) = setup();
        let low = add_stair(&mut world, plan, Vec2::new(0.0, -6.0), Vec2::ZERO);
        let high = add_stair(&mut world, plan, Vec2::ZERO, Vec2::new(6.0, 0.0));
        let mut input = PlanInput::default();
        let made = drag_on(
            &ctx,
            (&screen(), &[]),
            &mut input,
            &world,
            plan,
            (spot((0.0, 0.0)), spot((2.0, 2.0))),
        );
        let Some(PlanAction::SetStairPoints(moves)) = made else {
            panic!("{made:?}");
        };
        assert_eq!(moves.len(), 2, "{moves:?}");
        for (end, to) in moves {
            assert!([(low, false), (high, true)].contains(&end), "{end:?}");
            assert!(to.distance(Vec2::new(2.0, 2.0)) < 1e-3, "{to}");
        }
    }

    #[test]
    fn a_selected_flights_top_drags_to_set_how_high_it_climbs() {
        let (ctx, mut world, plan) = setup();
        let stair = add_stair(&mut world, plan, Vec2::ZERO, Vec2::new(10.0, 0.0));
        // Seen from beside it: up to the floor above, 11 up.
        let screen = Screen::new(
            Camera {
                position: Vec3::new(5.0, 6.0, -30.0),
                look_at: Vec3::new(5.0, 6.0, 0.0),
                fov_y_degrees: 60.0,
            },
            egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE),
        );
        let side = |x: f32, y: f32| screen.point(Vec3::new(x, y, 0.0)).unwrap();
        let mut input = PlanInput::default();
        let made = drag_on(
            &ctx,
            (&screen, &[stair]),
            &mut input,
            &world,
            plan,
            (side(10.0, 11.0), side(10.0, 6.1)),
        );
        assert_eq!(made, Some(PlanAction::SetStairRise { stair, rise: 6.0 }));
        // Not selected, it has no handle there.
        let mut input = PlanInput::default();
        let made = drag_on(
            &ctx,
            (&screen, &[]),
            &mut input,
            &world,
            plan,
            (side(10.0, 11.0), side(10.0, 6.1)),
        );
        assert!(
            !matches!(made, Some(PlanAction::SetStairRise { .. })),
            "{made:?}"
        );
    }

    /// Dragging an end of a window out past a corner (on walls facing
    /// every way) stops at the corner's clearance, and the window's other
    /// end stays put however many frames the drag lasts. Before, it was
    /// kept only inside the wall: the plan moved the hole back off the
    /// corner each frame, its far end with it, so the window crept along.
    #[test]
    fn a_window_end_dragged_past_a_corner_stops_there_and_its_other_end_stays() {
        let (_, mut world, plan) = setup();
        let corners = [
            Vec2::ZERO,
            Vec2::new(12.0, 0.0),
            Vec2::new(12.0, 12.0),
            Vec2::new(0.0, 12.0),
        ];
        let walls: Vec<InstanceId> = (0..4)
            .map(|i| add_wall(&mut world, plan, corners[i], corners[(i + 1) % 4]))
            .collect();
        for (k, &wall) in walls.iter().enumerate() {
            let window = world.create(ClassName::PlanOpening).unwrap();
            world
                .set_property(window, "Wall", Value::Instance(Some(wall)))
                .unwrap();
            for (name, value) in [
                ("Offset", 6.0),
                ("Width", 3.0),
                ("Height", 3.0),
                ("Sill", 3.0),
            ] {
                world
                    .set_property(window, name, Value::Number(value))
                    .unwrap();
            }
            world.set_parent(window, Some(plan)).unwrap();
            for edge in [Edge::Start, Edge::End] {
                let start = Plan::of(&world, plan).unwrap();
                let hole = start.hole(start.openings.iter().find(|o| o.id == window).unwrap());
                let hole = hole.unwrap();
                let (a, b) = (corners[k], corners[(k + 1) % 4]);
                let d = (b - a).normalize();
                // 4 past the wall's end, seen square on from outside.
                let past = match edge {
                    Edge::Start => a - d * 4.0,
                    _ => b + d * 4.0,
                };
                let at = start.to_world(past, 4.5);
                let normal = Vec3::new(d.y, 0.0, -d.x);
                let ray = axcenity_scene::Ray {
                    origin: at + normal * 20.0,
                    direction: -normal,
                };
                let mut last = None;
                for _ in 0..5 {
                    let now = Plan::of(&world, plan).unwrap();
                    let (made, _) = resized(&now, window, edge, ray, (0.0, 0.0)).unwrap();
                    let PlanAction::ResizeOpening {
                        offset,
                        width,
                        sill,
                        height,
                        ..
                    } = made
                    else {
                        unreachable!()
                    };
                    for (name, value) in [
                        ("Offset", offset),
                        ("Width", width),
                        ("Sill", sill),
                        ("Height", height),
                    ] {
                        world
                            .set_property(window, name, Value::Number(value as f64))
                            .unwrap();
                    }
                    assert!(
                        last.is_none_or(|last| last == (offset, width)),
                        "{edge:?} on wall {k}: crept"
                    );
                    last = Some((offset, width));
                }
                let end = Plan::of(&world, plan).unwrap();
                let opening = end.openings.iter().find(|o| o.id == window).unwrap();
                let now = end.hole(opening).unwrap();
                let (first, end_room) = end.opening_room(opening).unwrap();
                match edge {
                    Edge::Start => {
                        assert!(
                            (now.to - hole.to).abs() < 1e-4,
                            "wall {k}: {hole:?} -> {now:?}"
                        );
                        assert!((now.from - first).abs() < 1e-4, "wall {k}: {now:?}");
                    }
                    _ => {
                        assert!(
                            (now.from - hole.from).abs() < 1e-4,
                            "wall {k}: {hole:?} -> {now:?}"
                        );
                        assert!((now.to - end_room).abs() < 1e-4, "wall {k}: {now:?}");
                    }
                }
                // Its stored width is what shows: no more than the room.
                assert!((opening.width - (now.to - now.from)).abs() < 1e-4);
            }
        }
    }

    #[test]
    fn a_selected_windows_edges_drag_to_resize_it() {
        let (ctx, mut world, plan) = setup();
        add_wall(&mut world, plan, Vec2::ZERO, Vec2::new(10.0, 0.0));
        let wall = world.get(plan).unwrap().children()[0];
        let window = world.create(ClassName::PlanOpening).unwrap();
        world
            .set_property(window, "Wall", Value::Instance(Some(wall)))
            .unwrap();
        for (name, value) in [
            ("Offset", 5.0),
            ("Width", 2.0),
            ("Height", 2.0),
            ("Sill", 1.0),
        ] {
            world
                .set_property(window, name, Value::Number(value))
                .unwrap();
        }
        world.set_parent(window, Some(plan)).unwrap();
        // Seen from in front of the wall.
        let screen = Screen::new(
            Camera {
                position: Vec3::new(5.0, 2.0, -20.0),
                look_at: Vec3::new(5.0, 2.0, 0.0),
                fov_y_degrees: 60.0,
            },
            egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE),
        );
        let on_wall = |x: f32, y: f32| screen.point(Vec3::new(x, y, 0.0)).unwrap();
        let drag = |input: &mut PlanInput, from: egui::Pos2, to: egui::Pos2| {
            let selected = [window];
            let mut last = None;
            for events in [
                vec![egui::Event::PointerMoved(from)],
                vec![button(from, true)],
                vec![egui::Event::PointerMoved(from.lerp(to, 0.5))],
                vec![egui::Event::PointerMoved(to)],
                vec![button(to, false)],
            ] {
                let (action, _) = frame_on(&ctx, (&screen, &selected), input, &world, plan, events);
                last = action.or(last);
            }
            last
        };
        let mut input = PlanInput::default();
        // Its right end, out to 7.5: wider, its left end where it was.
        let made = drag(&mut input, on_wall(6.0, 2.0), on_wall(7.6, 2.1));
        assert_eq!(
            made,
            Some(PlanAction::ResizeOpening {
                opening: window,
                offset: 5.75,
                width: 3.5,
                sill: 1.0,
                height: 2.0,
            })
        );
        // Its top, up to 3.5: taller, on the same sill.
        let made = drag(&mut input, on_wall(5.0, 3.0), on_wall(5.1, 3.6));
        assert_eq!(
            made,
            Some(PlanAction::ResizeOpening {
                opening: window,
                offset: 5.0,
                width: 2.0,
                sill: 1.0,
                height: 2.5,
            })
        );
        // Not selected, it has no handles: a press on its edge doesn't
        // resize it.
        let mut input = PlanInput::default();
        let p = on_wall(6.0, 2.0);
        for events in [vec![egui::Event::PointerMoved(p)], vec![button(p, true)]] {
            let (action, _) = frame_on(&ctx, (&screen, &[]), &mut input, &world, plan, events);
            assert!(!matches!(action, Some(PlanAction::ResizeOpening { .. })));
        }
    }

    /// Seen at a slant from the plan's -Z side, so every Move arrow
    /// shows.
    fn slanted() -> Screen {
        Screen::new(
            Camera {
                position: Vec3::new(5.0, 25.0, -30.0),
                look_at: Vec3::new(5.0, 4.0, 0.0),
                fov_y_degrees: 60.0,
            },
            egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE),
        )
    }

    /// The tip of the showing Move arrow along `axis`.
    fn tip(input: &PlanInput, axis: crate::gizmo::Axis) -> Option<egui::Pos2> {
        let shape = input
            .arrows
            .iter()
            .find(|s| s.handle == crate::gizmo::Handle::Move(axis))?;
        let line = shape.lines().first()?;
        Some(line[0].lerp(line[1], 0.8))
    }

    #[test]
    fn a_clicked_corners_up_arrow_slopes_the_walls_tops_up_to_it() {
        let (ctx, mut world, plan) = setup();
        let first = add_wall(&mut world, plan, Vec2::ZERO, Vec2::new(10.0, 0.0));
        let second = add_wall(
            &mut world,
            plan,
            Vec2::new(10.0, 0.0),
            Vec2::new(10.0, 10.0),
        );
        let screen = slanted();
        let at = |p: Vec3| screen.point(p).unwrap();
        let mut input = PlanInput::default();
        assert!(input.arrows.is_empty());
        // A click on the corner, not a drag: picked, with its arrows.
        let corner = at(Vec3::new(10.0, 0.0, 0.0));
        for events in [
            vec![egui::Event::PointerMoved(corner)],
            vec![button(corner, true)],
            vec![button(corner, false)],
            vec![],
        ] {
            frame_on(&ctx, (&screen, &[]), &mut input, &world, plan, events);
        }
        assert_eq!(input.point, Some(Target::Corner(Vec2::new(10.0, 0.0))));
        assert_eq!(input.arrows.len(), 3);
        // The up arrow, dragged 2 up (walls are 12 high): the first wall's
        // End is 2 higher than its Start, the second's Start 2 higher.
        let from = tip(&input, crate::gizmo::Axis::Y).unwrap();
        let up = at(Vec3::new(10.0, 14.2, 0.0)) - at(Vec3::new(10.0, 12.0, 0.0));
        let made = drag_on(
            &ctx,
            (&screen, &[]),
            &mut input,
            &world,
            plan,
            (from, from + up),
        );
        let Some(PlanAction::SetNumbers { values, .. }) = made else {
            panic!("{made:?}");
        };
        let height = Plan::of(&world, plan).unwrap().walls[1].height;
        assert_eq!(
            values,
            vec![
                (first, "Rise", 2.0),
                (second, "Height", height + 2.0),
                (second, "Rise", -2.0),
            ]
        );
        // Still picked after the drag.
        assert_eq!(input.point, Some(Target::Corner(Vec2::new(10.0, 0.0))));
    }

    #[test]
    fn a_selected_windows_arrows_slide_it_along_its_wall_and_raise_its_sill() {
        let (ctx, mut world, plan) = setup();
        let wall = add_wall(&mut world, plan, Vec2::ZERO, Vec2::new(10.0, 0.0));
        let window = world.create(ClassName::PlanOpening).unwrap();
        world
            .set_property(window, "Wall", Value::Instance(Some(wall)))
            .unwrap();
        for (name, value) in [("Offset", 5.0), ("Width", 3.0), ("Sill", 3.0)] {
            world
                .set_property(window, name, Value::Number(value))
                .unwrap();
        }
        world.set_parent(window, Some(plan)).unwrap();
        let screen = slanted();
        let at = |p: Vec3| screen.point(p).unwrap();
        let mut input = PlanInput::default();
        frame_on(&ctx, (&screen, &[window]), &mut input, &world, plan, vec![]);
        // Along the wall and up; none across it.
        assert_eq!(input.arrows.len(), 2, "{:?}", input.arrows);
        assert!(tip(&input, crate::gizmo::Axis::Z).is_none());
        let from = tip(&input, crate::gizmo::Axis::Y).unwrap();
        let up = at(Vec3::new(5.0, 7.0, 0.0)) - at(Vec3::new(5.0, 5.0, 0.0));
        let made = drag_on(
            &ctx,
            (&screen, &[window]),
            &mut input,
            &world,
            plan,
            (from, from + up),
        );
        let Some(PlanAction::SetNumbers { values, .. }) = made else {
            panic!("{made:?}");
        };
        // In whole Move steps.
        assert_eq!(values, vec![(window, "Sill", 5.0)]);
        let from = tip(&input, crate::gizmo::Axis::X).unwrap();
        let along = at(Vec3::new(7.0, 5.0, 0.0)) - at(Vec3::new(5.0, 5.0, 0.0));
        let made = drag_on(
            &ctx,
            (&screen, &[window]),
            &mut input,
            &world,
            plan,
            (from, from + along),
        );
        assert_eq!(
            made,
            Some(PlanAction::MoveOpening {
                opening: window,
                offset: 7.0
            })
        );
    }

    /// The beginner house walk (2026-12-31): a selected door wouldn't
    /// slide by its dot, though a window did.
    #[test]
    fn a_selected_door_or_window_slides_along_its_wall_by_its_dot() {
        let (ctx, mut world, plan) = setup();
        let wall = add_wall(&mut world, plan, Vec2::ZERO, Vec2::new(20.0, 0.0));
        let add = |world: &mut World, kind: &str, numbers: [(&str, f64); 4]| {
            let id = world.create(ClassName::PlanOpening).unwrap();
            world
                .set_property(id, "Wall", Value::Instance(Some(wall)))
                .unwrap();
            world
                .set_property(
                    id,
                    "Kind",
                    Value::EnumItem(axcenity_core::EnumItem {
                        enum_name: "PlanOpeningKind".to_owned(),
                        item: kind.to_owned(),
                    }),
                )
                .unwrap();
            for (name, value) in numbers {
                world.set_property(id, name, Value::Number(value)).unwrap();
            }
            world.set_parent(id, Some(plan)).unwrap();
            id
        };
        let door = add(
            &mut world,
            "Door",
            [
                ("Offset", 6.0),
                ("Width", 2.95),
                ("Height", 6.75),
                ("Sill", 0.0),
            ],
        );
        let window = add(
            &mut world,
            "Window",
            [
                ("Offset", 14.0),
                ("Width", 3.0),
                ("Height", 4.2),
                ("Sill", 1.8),
            ],
        );
        let screen = slanted();
        let drawn = Plan::of(&world, plan).unwrap();
        for (opening, offset) in [(door, 6.0), (window, 14.0)] {
            let mut input = PlanInput::default();
            frame_on(
                &ctx,
                (&screen, &[opening]),
                &mut input,
                &world,
                plan,
                vec![],
            );
            let dot = opening_marker(&drawn, opening).unwrap();
            // Pressed a little above the dot, as a hand does: on the up
            // arrow's foot.
            let press = dot + Vec3::new(0.0, 0.12, 0.0);
            let from = screen.point(press).unwrap();
            let to = screen.point(press - Vec3::new(2.0, 0.0, 0.0)).unwrap();
            let made = drag_on(
                &ctx,
                (&screen, &[opening]),
                &mut input,
                &world,
                plan,
                (from, to),
            );
            let Some(PlanAction::MoveOpening {
                opening: moved,
                offset: now,
            }) = made
            else {
                panic!("{opening:?}: {made:?}");
            };
            assert_eq!(moved, opening);
            // Along to the left with the mouse, 2 units (give or take the
            // snap to what it lines up with), not further.
            assert!((now - (offset - 2.0)).abs() < 0.6, "{opening:?} to {now}");
        }
        // Past the wall's end it stops there, and says why.
        let mut input = PlanInput::default();
        frame_on(&ctx, (&screen, &[door]), &mut input, &world, plan, vec![]);
        let dot = opening_marker(&drawn, door).unwrap();
        let from = screen.point(dot).unwrap();
        let to = screen.point(dot - Vec3::new(9.0, 0.0, 0.0)).unwrap();
        let mut made = None;
        for events in [
            vec![egui::Event::PointerMoved(from)],
            vec![button(from, true)],
            vec![egui::Event::PointerMoved(from.lerp(to, 0.5))],
            vec![egui::Event::PointerMoved(to)],
        ] {
            let (action, _) = frame_on(&ctx, (&screen, &[door]), &mut input, &world, plan, events);
            made = action.or(made);
        }
        let Some(PlanAction::MoveOpening { offset, .. }) = made else {
            panic!("{made:?}");
        };
        assert!((offset - 2.95 / 2.0).abs() < 0.01, "{offset}");
        // Said while it's held there.
        assert_eq!(
            input.opening_note.map(|n| n.text),
            Some("No room past the corner")
        );
        frame_on(
            &ctx,
            (&screen, &[door]),
            &mut input,
            &world,
            plan,
            vec![button(to, false)],
        );
        // Towards the window, it stops beside it instead of sliding over
        // it (the walk slid a door over a window), and says why.
        let mut input = PlanInput::default();
        frame_on(&ctx, (&screen, &[door]), &mut input, &world, plan, vec![]);
        let to = screen.point(dot + Vec3::new(9.0, 0.0, 0.0)).unwrap();
        let mut made = None;
        for events in [
            vec![egui::Event::PointerMoved(from)],
            vec![button(from, true)],
            vec![egui::Event::PointerMoved(from.lerp(to, 0.5))],
            vec![egui::Event::PointerMoved(to)],
        ] {
            let (action, _) = frame_on(&ctx, (&screen, &[door]), &mut input, &world, plan, events);
            made = action.or(made);
        }
        let Some(PlanAction::MoveOpening { offset, .. }) = made else {
            panic!("{made:?}");
        };
        let beside = 14.0 - (2.95 + 3.0) / 2.0 - OPENING_GAP;
        assert!((offset - beside).abs() < 0.01, "{offset}");
        assert_eq!(
            input.opening_note.map(|n| n.text),
            Some("A window is in the way")
        );
        // By its Move arrow too.
        let Some(PlanAction::MoveOpening { offset, .. }) = arrows::slid(&drawn, door, Vec2::X, 9.0)
        else {
            panic!("no slide");
        };
        assert!((offset - beside).abs() < 0.01, "{offset}");
    }

    #[test]
    fn dragging_a_corner_moves_both_wall_ends_there() {
        let (ctx, mut world, plan) = setup();
        add_wall(&mut world, plan, Vec2::ZERO, Vec2::new(10.0, 0.0));
        add_wall(
            &mut world,
            plan,
            Vec2::new(10.0, 0.0),
            Vec2::new(10.0, 10.0),
        );
        let mut input = PlanInput::default();
        let (from, to) = (spot((10.0, 0.0)), spot((14.0, 2.0)));
        frame(
            &ctx,
            &mut input,
            &world,
            plan,
            vec![egui::Event::PointerMoved(from)],
        );
        let mut last = None;
        for events in [
            vec![button(from, true)],
            vec![egui::Event::PointerMoved(from.lerp(to, 0.5))],
            vec![egui::Event::PointerMoved(to)],
        ] {
            let (action, taken) = frame(&ctx, &mut input, &world, plan, events);
            assert!(taken);
            last = action.or(last);
        }
        let Some(PlanAction::SetEnds(moves)) = last else {
            panic!("{last:?}");
        };
        assert_eq!(moves.len(), 2);
        assert!(moves.iter().all(|(_, at)| *at == Vec2::new(14.0, 2.0)));
        frame(&ctx, &mut input, &world, plan, vec![button(to, false)]);
        assert!(input.take_released());
    }

    #[test]
    fn a_doors_swing_is_drawn_into_the_room_from_its_hinge() {
        let mut world = World::new();
        let plan = world.create(ClassName::FloorPlan).unwrap();
        world.set_parent(plan, Some(world.workspace())).unwrap();
        let corners = [(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)];
        let mut walls = Vec::new();
        for i in 0..4 {
            let (a, b) = (corners[i], corners[(i + 1) % 4]);
            let wall = world.create(ClassName::PlanWall).unwrap();
            world
                .set_property(wall, "Start", Value::Vector2(Vector2::new(a.0, a.1)))
                .unwrap();
            world
                .set_property(wall, "End", Value::Vector2(Vector2::new(b.0, b.1)))
                .unwrap();
            world.set_parent(wall, Some(plan)).unwrap();
            walls.push(wall);
        }
        let door = world.create(ClassName::PlanOpening).unwrap();
        world.set_parent(door, Some(plan)).unwrap();
        world
            .set_property(door, "Wall", Value::Instance(Some(walls[0])))
            .unwrap();
        for (name, value) in Preset::of_kind(OpeningKind::Door)
            .next()
            .unwrap()
            .1
            .properties()
        {
            world.set_property(door, name, value).unwrap();
        }
        world
            .set_property(door, "Offset", Value::Number(10.0))
            .unwrap();
        let read = Plan::of(&world, plan).unwrap();
        let layout = Layout::of(&read);
        let swings = swings(&read, &layout, &read.openings[0]);
        assert_eq!(swings.len(), 1);
        let swing = swings[0];
        // Hung on the left seen from outside (+x looking in), opening
        // into the house (+y on the plan): the leaf as made, inside its
        // jambs.
        assert!(
            (swing.hinge - Vec2::new(11.325, 0.5)).length() < 1e-3,
            "{swing:?}"
        );
        assert!((swing.shut - Vec2::NEG_X).length() < 1e-3, "{swing:?}");
        assert!((swing.n - Vec2::Y).length() < 1e-3, "{swing:?}");
        assert!((swing.width - 2.65).abs() < 1e-3, "{swing:?}");
    }

    /// Two walls meeting at (10, 0): along X from (0, 0), then up to (10, 8).
    fn corner_walls(world: &mut World, plan: InstanceId) -> [InstanceId; 2] {
        [
            add_wall(world, plan, Vec2::ZERO, Vec2::new(10.0, 0.0)),
            add_wall(world, plan, Vec2::new(10.0, 0.0), Vec2::new(10.0, 8.0)),
        ]
    }

    /// The mouse moved to the plan's point `at`, one frame.
    fn hover_at(
        ctx: &egui::Context,
        input: &mut PlanInput,
        world: &World,
        plan: InstanceId,
        at: (f32, f32),
    ) -> Snapped {
        // Twice: the view knows the mouse is over it from the second.
        for _ in 0..2 {
            frame(
                ctx,
                input,
                world,
                plan,
                vec![egui::Event::PointerMoved(spot(at))],
            );
        }
        input.hover.expect("a snapped point")
    }

    #[test]
    fn a_wall_being_drawn_stops_in_line_with_another_walls_corner() {
        let (ctx, mut world, plan) = setup();
        corner_walls(&mut world, plan);
        let mut input = PlanInput {
            tool: PlanTool::Wall,
            ..PlanInput::default()
        };
        assert!(click(&ctx, &mut input, &world, plan, (20.0, 20.0)).is_empty());
        // Along -X, a little past the line up from the corners at x = 10:
        // on the grid it would stop at 11.
        let hover = hover_at(&ctx, &mut input, &world, plan, (10.6, 20.3));
        assert_eq!(hover.kind, SnapKind::Lined);
        assert!(hover.at.distance(Vec2::new(10.0, 20.0)) < 1e-3, "{hover:?}");
        // The guide runs from the nearest corner on that line.
        assert_eq!(
            hover.guides[0],
            Some(Guide::Line {
                from: Vec2::new(10.0, 8.0),
                to: hover.at
            })
        );
        assert_eq!(hover.tag().as_deref(), Some("In line"));
        // Shift held: free.
        frame(
            &ctx,
            &mut input,
            &world,
            plan,
            vec![
                egui::Event::ModifiersChanged(egui::Modifiers::SHIFT),
                egui::Event::PointerMoved(spot((10.6, 20.4))),
            ],
        );
        assert_eq!(input.hover.map(|h| h.kind), Some(SnapKind::Free));
    }

    #[test]
    fn a_corner_goes_where_the_lines_of_two_corners_cross() {
        let (ctx, mut world, plan) = setup();
        corner_walls(&mut world, plan);
        let mut input = PlanInput {
            tool: PlanTool::Wall,
            grid: 0.0,
            ..PlanInput::default()
        };
        // Near x = 0 (up from the first corner) and y = 8 (across from the
        // top corner).
        let hover = hover_at(&ctx, &mut input, &world, plan, (0.3, 7.6));
        assert_eq!(hover.kind, SnapKind::Lined);
        assert!(hover.at.distance(Vec2::new(0.0, 8.0)) < 1e-4, "{hover:?}");
        assert!(hover.guides.iter().all(Option::is_some), "{hover:?}");
    }

    #[test]
    fn a_corner_snaps_to_the_middle_of_a_wall() {
        let (ctx, mut world, plan) = setup();
        let [first, _] = corner_walls(&mut world, plan);
        let mut input = PlanInput {
            tool: PlanTool::Wall,
            ..PlanInput::default()
        };
        let hover = hover_at(&ctx, &mut input, &world, plan, (5.3, 0.4));
        assert_eq!(hover.kind, SnapKind::Middle(first));
        assert_eq!(hover.at, Vec2::new(5.0, 0.0));
        assert_eq!(hover.tag().as_deref(), Some("Middle of wall"));
    }

    #[test]
    fn a_wall_drawn_from_a_corner_runs_square_to_the_wall_before_it() {
        let (ctx, mut world, plan) = setup();
        let [_, second] = corner_walls(&mut world, plan);
        let mut input = PlanInput {
            tool: PlanTool::Wall,
            ..PlanInput::default()
        };
        assert!(click(&ctx, &mut input, &world, plan, (10.0, 8.0)).is_empty());
        let hover = hover_at(&ctx, &mut input, &world, plan, (3.0, 8.3));
        assert!((hover.at.y - 8.0).abs() < 1e-3, "{hover:?}");
        assert_eq!(
            hover.guides[0],
            Some(Guide::Square(second, guides::Kind::Wall))
        );
        assert_eq!(hover.tag().as_deref(), Some("Square to wall"));
    }

    pub(super) fn add_railing(world: &mut World, plan: InstanceId, a: Vec2, b: Vec2) -> InstanceId {
        let railing = world.create(ClassName::PlanRailing).unwrap();
        for (name, at) in [("Start", a), ("End", b)] {
            world
                .set_property(railing, name, Value::Vector2(Vector2::new(at.x, at.y)))
                .unwrap();
        }
        world.set_parent(railing, Some(plan)).unwrap();
        railing
    }

    /// Paul 2026-12-25: railings had no guides; a third railing round a
    /// landing runs square to the one before and stops level with the
    /// first one's far end, as walls do.
    #[test]
    fn a_railing_runs_square_to_the_railing_before_and_lines_up_with_the_first() {
        let (ctx, mut world, plan) = setup();
        add_railing(&mut world, plan, Vec2::new(0.0, 9.0), Vec2::ZERO);
        let second = add_railing(&mut world, plan, Vec2::ZERO, Vec2::new(9.0, 0.0));
        let mut input = PlanInput {
            tool: PlanTool::Railing,
            ..PlanInput::default()
        };
        input.start_run(plan, Vec2::new(9.0, 0.0));
        let hover = hover_at(&ctx, &mut input, &world, plan, (9.3, 8.8));
        assert!(hover.at.distance(Vec2::new(9.0, 9.0)) < 1e-3, "{hover:?}");
        assert!(
            hover
                .guides
                .contains(&Some(Guide::Square(second, guides::Kind::Railing))),
            "{hover:?}"
        );
        assert_eq!(hover.tag().as_deref(), Some("In line · Square to railing"));
    }

    /// The coordinator 2026-12-25: a slanted wall whose length snapped to
    /// 6 read "6.001", since its end was then rounded to a thousandth on
    /// each axis. Snapped to a length, it is that long, label and wall.
    #[test]
    fn a_slanted_wall_snapped_to_a_length_is_that_long() {
        let (ctx, mut world, plan) = setup();
        add_wall(&mut world, plan, Vec2::new(31.0, 8.0), Vec2::new(31.0, 0.0));
        let mut input = PlanInput {
            tool: PlanTool::Wall,
            ..PlanInput::default()
        };
        input.start_run(plan, Vec2::new(31.0, 0.0));
        let mut on_grid = 0;
        for mouse in [
            (27.0, 6.0),
            (26.2, 2.9),
            (34.1, 3.3),
            (28.4, -3.7),
            (35.5, -2.1),
        ] {
            let hover = hover_at(&ctx, &mut input, &world, plan, mouse);
            let length = hover.at.distance(Vec2::new(31.0, 0.0));
            eprintln!("{mouse:?} {hover:?} {length}");
            if hover.kind != SnapKind::Grid {
                continue;
            }
            on_grid += 1;
            assert!(
                (length - length.round()).abs() < 1e-4,
                "{mouse:?} {hover:?} {length}"
            );
            assert_eq!(length_text(length), format!("{}", length.round()));
        }
        assert!(on_grid >= 3, "{on_grid}");
    }

    /// A slanted railing is followed by a wall drawn beside it too.
    #[test]
    fn a_wall_runs_parallel_to_a_slanted_railing() {
        let (ctx, mut world, plan) = setup();
        let way = Vec2::from_angle(30f32.to_radians());
        let railing = add_railing(&mut world, plan, Vec2::ZERO, way * 8.0);
        let mut input = PlanInput {
            tool: PlanTool::Wall,
            ..PlanInput::default()
        };
        input.start_run(plan, Vec2::new(0.0, 5.0));
        let off = Vec2::from_angle(31.5f32.to_radians()) * 6.0;
        let hover = hover_at(&ctx, &mut input, &world, plan, (off.x, 5.0 + off.y));
        let run = (hover.at - Vec2::new(0.0, 5.0)).normalize();
        assert!(run.dot(way) > 0.9999, "{hover:?}");
        assert!(
            hover
                .guides
                .contains(&Some(Guide::Parallel(railing, guides::Kind::Railing))),
            "{hover:?}"
        );
    }

    pub(super) fn add_window(
        world: &mut World,
        plan: InstanceId,
        wall: InstanceId,
        offset: f32,
    ) -> InstanceId {
        let window = world.create(ClassName::PlanOpening).unwrap();
        world
            .set_property(window, "Wall", Value::Instance(Some(wall)))
            .unwrap();
        world
            .set_property(window, "Offset", Value::Number(offset.into()))
            .unwrap();
        world.set_parent(window, Some(plan)).unwrap();
        window
    }

    #[test]
    fn a_new_window_goes_to_its_walls_middle_or_in_line_with_another() {
        let (ctx, mut world, plan) = setup();
        let front = add_wall(&mut world, plan, Vec2::ZERO, Vec2::new(10.0, 0.0));
        let back = add_wall(&mut world, plan, Vec2::new(0.0, 6.0), Vec2::new(10.0, 6.0));
        let mut input = PlanInput {
            tool: PlanTool::Window,
            ..PlanInput::default()
        };
        let made = click(&ctx, &mut input, &world, plan, (5.6, 0.0));
        let [PlanAction::AddOpening { wall, offset, .. }] = made.as_slice() else {
            panic!("{made:?}");
        };
        assert_eq!((*wall, *offset), (front, 5.0));
        let first = add_window(&mut world, plan, front, 2.5);
        // As wide as the tool's, so only its middle lines up.
        let width = input.preset(OpeningKind::Window).width;
        world
            .set_property(first, "Width", Value::Number(width.into()))
            .unwrap();
        // On the back wall, near in line with the front window.
        let made = click(&ctx, &mut input, &world, plan, (3.0, 6.0));
        let [PlanAction::AddOpening { wall, offset, .. }] = made.as_slice() else {
            panic!("{made:?}");
        };
        assert_eq!(*wall, back);
        assert!((offset - 2.5).abs() < 1e-4, "{offset}");
        assert_eq!(input.opening_note.map(|n| n.text), Some("In line"));
    }

    #[test]
    fn the_gaps_either_side_of_an_opening_reach_its_neighbours_or_the_walls_end() {
        let (_, mut world, plan) = setup();
        let wall = add_wall(&mut world, plan, Vec2::ZERO, Vec2::new(12.0, 0.0));
        add_window(&mut world, plan, wall, 3.0);
        let now = Plan::of(&world, plan).unwrap();
        let hole = now.hole(&now.openings[0]).unwrap();
        let (before, after) = guides::gaps(&now, &now.walls[0], (7.0, 9.0), None);
        assert!((before - (7.0 - hole.to)).abs() < 1e-4, "{before}");
        assert!((after - 3.0).abs() < 1e-4, "{after}");
    }

    /// Pictures of the guides, saved when `AXCENITY_SNAPSHOTS` names a
    /// folder: the plan's lines as the Scene view draws them over a house
    /// 20 by 14 with a window in its front wall, seen from above and in
    /// front, with the mouse at a plan point.
    #[test]
    fn pictures_of_the_guides() {
        let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS").map(std::path::PathBuf::from)
        else {
            return;
        };
        let size = egui::vec2(900.0, 600.0);
        let camera = Camera {
            position: Vec3::new(12.0, 30.0, -20.0),
            look_at: Vec3::new(10.0, 0.0, 6.0),
            fov_y_degrees: 50.0,
        };
        let screen = Screen::new(camera, egui::Rect::from_min_size(egui::Pos2::ZERO, size));
        // Each picture's name, tool, a run of walls started from, and
        // where the mouse is.
        type Shot = (&'static str, PlanTool, Option<Vec2>, (f32, f32));
        let shots: [Shot; 8] = [
            // A third railing round a landing: square to the one before,
            // level with the first one's far end.
            (
                "plan-guide-railing-square",
                PlanTool::Railing,
                Some(Vec2::new(32.0, 2.0)),
                (32.3, 9.8),
            ),
            // A wall on from the end of a lone wall beside the house
            // (31, 8 to 31, 0), square to it, then slanted, and a first
            // wall from the X axis.
            (
                "plan-angle-square",
                PlanTool::Wall,
                Some(Vec2::new(31.0, 0.0)),
                (24.0, -0.3),
            ),
            (
                "plan-angle-slanted",
                PlanTool::Wall,
                Some(Vec2::new(31.0, 0.0)),
                (27.0, 5.0),
            ),
            (
                "plan-angle-first-wall",
                PlanTool::Wall,
                Some(Vec2::new(26.0, 4.0)),
                (31.0, 9.0),
            ),
            // A wall drawn from out front stops in line with the corner.
            (
                "plan-guide-wall-in-line",
                PlanTool::Wall,
                Some(Vec2::new(30.5, -6.0)),
                (20.2, -6.1),
            ),
            // The middle of the room, where lines from the walls' middles cross.
            ("plan-guide-two-lines", PlanTool::Wall, None, (10.3, 7.3)),
            ("plan-guide-middle", PlanTool::Wall, None, (10.3, 14.2)),
            // A window on the back wall in line with the front one.
            (
                "plan-guide-window-in-line",
                PlanTool::Window,
                None,
                (6.4, 14.0),
            ),
        ];
        for (name, tool, run, mouse) in shots {
            let (_, mut world, plan) = setup();
            let corners =
                [(0.0, 0.0), (20.0, 0.0), (20.0, 14.0), (0.0, 14.0)].map(|(x, y)| Vec2::new(x, y));
            let walls: Vec<InstanceId> = (0..4)
                .map(|i| add_wall(&mut world, plan, corners[i], corners[(i + 1) % 4]))
                .collect();
            add_window(&mut world, plan, walls[0], 6.0);
            if name.starts_with("plan-angle-") && run == Some(Vec2::new(31.0, 0.0)) {
                add_wall(&mut world, plan, Vec2::new(31.0, 8.0), Vec2::new(31.0, 0.0));
            }
            if tool == PlanTool::Railing {
                add_railing(
                    &mut world,
                    plan,
                    Vec2::new(25.0, 10.0),
                    Vec2::new(24.0, 2.0),
                );
                add_railing(&mut world, plan, Vec2::new(24.0, 2.0), Vec2::new(32.0, 2.0));
            }
            let mut input = PlanInput {
                tool,
                ..PlanInput::default()
            };
            if let Some(from) = run {
                input.start_run(plan, from);
            }
            let p = screen.point(Vec3::new(mouse.0, 0.0, mouse.1)).unwrap();
            let frames = vec![vec![egui::Event::PointerMoved(p)]; 3];
            crate::snapshot::snapshot(&folder.join(format!("{name}.png")), size, frames, |ui| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ui, |ui| {
                        let response =
                            ui.allocate_rect(ui.max_rect(), egui::Sense::click_and_drag());
                        ui.painter().rect_filled(
                            response.rect,
                            0.0,
                            egui::Color32::from_rgb(38, 42, 48),
                        );
                        input.input(ui, &response, &screen, &world, Some(plan), &[]);
                        paint(ui.painter(), &screen, &world, Some(plan), &[], &input);
                    });
            });
        }
    }
}
