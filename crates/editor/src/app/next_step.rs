//! What to do next: one plain sentence at the left of the status bar for
//! the tool in use, saying what to click or drag now and which keys change
//! it, as SketchUp's status bar does. It follows each step (a wall run
//! started, a drag under way, a number typed), so nobody needs to look
//! anything up. `docs/editor/shell.md` (Status bar).
//!
//! [`Situation`] is what the editor is doing, read from the app each frame
//! ([`EditorApp::situation`]); [`sentence`] says it in the user's language.

use axcenity_locale::{tr, tr_args};
use eframe::egui;

use super::*;
use crate::gizmo::{Handle, Measure, Tool};
use crate::shortcuts::Action;
use crate::terrain_studio::TerrainTool;
use crate::viewport::Dragged;
use crate::viewport::face_tool::FaceToolKind;
use crate::viewport::floor_plan::PlanTool;
use crate::viewport::guide_tool::GuideToolKind;
use crate::viewport::sketch::SketchTool;

/// What the editor is doing, for [`sentence`], most specific first.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Situation {
    /// A number typed over a drag (`viewport/exact.rs`).
    TypingOverDrag(Measure),
    /// Something being dragged in the Scene view.
    Dragging(Dragged),
    /// A drag let go that the Measurements box can still change.
    JustDragged(Measure),
    /// Copies moved by one drag, waiting for a count (`copy_array.rs`).
    CopyRun {
        typing: bool,
    },
    /// A Physics Drop running or settled, waiting for Apply or Discard.
    PhysicsDrop,
    Constraint {
        two: bool,
        first_picked: bool,
    },
    Measure {
        started: bool,
        done: bool,
    },
    Pull {
        typing: bool,
    },
    FaceTool {
        kind: FaceToolKind,
        typing: bool,
    },
    Guide {
        kind: GuideToolKind,
        typing: bool,
    },
    Road {
        started: bool,
        /// A railway: the words say track.
        track: bool,
    },
    /// The Transit panel's step 2: clicks add stations (a bus line: stops).
    AddStops {
        bus: bool,
    },
    /// A ferry route's Pick the slip: a click on a slip is where it sails.
    PickSlip,
    SurfaceBrush,
    Scatter,
    Terrain(TerrainTool),
    Sketch {
        tool: SketchTool,
        drawing: bool,
    },
    /// A Sketch placed by the next click (New Sketch).
    PlaceSketch,
    FloorPlan {
        tool: PlanTool,
        drawing: bool,
    },
    /// A road selected with the Select tool, or one of its points
    /// (`point`): how its points and the buttons along it edit it. A
    /// railway (`track`) says track.
    RoadEditing {
        point: bool,
        track: bool,
    },
    /// A Station picked, or being moved (its card's Move, or a drag of
    /// its platforms): it goes along a track, not wherever it's dragged.
    Station {
        moving: bool,
    },
    /// A line's train or bus picked: the line makes it, so its card
    /// changes it, not a drag.
    LineVehicle {
        bus: bool,
    },
    /// One of the toolbar's tools, with how much is selected.
    Tool {
        tool: Tool,
        selected: usize,
    },
}

/// The keys a sentence names, as the shortcut table has them now.
pub(crate) struct Keys {
    pub move_tool: String,
    pub resize_tool: String,
    pub rotate_tool: String,
}

impl Keys {
    pub fn of(ctx: &egui::Context) -> Keys {
        let key = |tool| Action::Tool(tool).menu_text(ctx);
        Keys {
            move_tool: key(Tool::Move),
            resize_tool: key(Tool::Scale),
            rotate_tool: key(Tool::Rotate),
        }
    }
}

/// What to do next in `situation`, in one sentence (or two short ones).
pub(crate) fn sentence(situation: &Situation, keys: &Keys) -> String {
    use Situation as S;
    let text = match situation {
        S::TypingOverDrag(_) => tr(
            "Press Enter or let go to keep the number typed. Backspace takes a character back, Escape forgets it.",
        ),
        S::Dragging(dragged) => dragging(*dragged),
        S::JustDragged(measure) => match measure {
            Measure::Distance => tr(
                "To change that move, type a new distance in the box at the bottom right and press Enter.",
            ),
            Measure::Size => tr(
                "To change that size, type a new size in the box at the bottom right and press Enter.",
            ),
            Measure::Scale => tr(
                "To change that, type how many times bigger in the box at the bottom right and press Enter.",
            ),
            Measure::Angle => tr(
                "To change that turn, type a new angle in the box at the bottom right and press Enter.",
            ),
        },
        S::CopyRun { typing: true } => tr(
            "Press Enter for that many copies. Backspace takes a character back, Escape forgets it.",
        ),
        S::CopyRun { typing: false } => tr(
            "Type x5 and press Enter for five copies this far apart, or /5 for five spread up to here.",
        ),
        S::PhysicsDrop => tr(
            "Watch the parts fall and settle, then click Apply to keep them there or Discard to put them back.",
        ),
        S::Constraint {
            two: true,
            first_picked: false,
        } => tr("Click the surface on the first part to join. Escape puts the tool away."),
        S::Constraint {
            two: true,
            first_picked: true,
        } => tr("Click the surface on the second part. Escape puts the tool away."),
        S::Constraint { two: false, .. } => {
            tr("Click the surface to put it on. Escape puts the tool away.")
        }
        S::Measure { started: false, .. } => tr("Click a point to start measuring."),
        S::Measure { done: true, .. } => {
            tr("Click to start a new measurement. Escape puts the tool away.")
        }
        S::Measure { .. } => tr(
            "Click the next point. Click the first point to close the shape, or press Enter to finish.",
        ),
        S::Pull { typing: true }
        | S::FaceTool { typing: true, .. }
        | S::Guide { typing: true, .. } => {
            tr("Press Enter to use the number typed. Escape clears it.")
        }
        S::Pull { typing: false } => tr(
            "Drag a flat face to pull it out or push it in, or type a distance and press Enter. Shift: no steps.",
        ),
        S::FaceTool {
            kind: FaceToolKind::Offset,
            ..
        } => tr(
            "Drag on a face to move its outline in or out, or type a distance and press Enter. Shift: no steps.",
        ),
        S::FaceTool { .. } => {
            tr("Click a flat face, and the sketch's shapes run all round its edge. Escape stops.")
        }
        S::Guide {
            kind: GuideToolKind::Line,
            ..
        } => tr(
            "Drag away from a face's edge for a guide line, or from a corner for a guide point. Type a distance for an exact one.",
        ),
        S::Guide {
            kind: GuideToolKind::Angle,
            ..
        } => tr(
            "Click a corner, then click again to set the angle, or type degrees and press Enter.",
        ),
        S::Station { moving: true } => tr(
            "Click or let go on a track where the station goes. Esc keeps it where it is.",
        ),
        S::Station { moving: false } => tr(
            "Drag its platforms along a track to move it, or use Move on its card. Its lines still stop there.",
        ),
        S::LineVehicle { bus: false } => tr(
            "Its line makes it: change its cars and speed on its card, for every train of the line.",
        ),
        S::LineVehicle { bus: true } => {
            tr("Its line makes it: change its speed on its card, for every bus of the line.")
        }
        S::RoadEditing {
            point: false,
            track: false,
        } => tr(
            "Drag a point to reshape the road. Use the buttons beside it to add a point, curve it or cut it.",
        ),
        S::RoadEditing {
            point: true,
            track: false,
        } => tr(
            "Drag the point or its arrows to move it, or its knob to raise it. Use the buttons beside the road to add a point, curve it or cut it.",
        ),
        S::RoadEditing {
            point: false,
            track: true,
        } => tr(
            "Drag a point to reshape the track. Use the buttons beside it to add a point, curve it or cut it.",
        ),
        S::RoadEditing {
            point: true,
            track: true,
        } => tr(
            "Drag the point or its arrows to move it, or its knob to raise it. Use the buttons beside the track to add a point, curve it or cut it.",
        ),
        S::Road {
            started: false,
            track: false,
        } => tr("Click where the road starts."),
        S::Road {
            started: true,
            track: false,
        } => tr(
            "Click the next point. Enter finishes the road, Backspace takes the last point back, Escape stops.",
        ),
        S::Road {
            started: false,
            track: true,
        } => tr("Click where the track starts."),
        S::Road {
            started: true,
            track: true,
        } => tr(
            "Click the next point. Enter finishes the track, Backspace takes the last point back, Escape stops.",
        ),
        S::AddStops { bus: false } => {
            tr("Click the track to add a station. Press Esc or Done adding to finish.")
        }
        S::PickSlip => tr(
            "Click the slip across the water: the ferry sails there. Cancel in the bar stops picking.",
        ),
        S::AddStops { bus: true } => tr(
            "Click beside a road to add a stop. Press Esc or Done adding stops to finish.",
        ),
        S::SurfaceBrush => crate::surface_brush::hint(),
        S::Scatter => {
            tr("Drag on the terrain to scatter. Shift+drag erases. Escape puts the brush down.")
        }
        S::Terrain(tool) => tool.hint(),
        S::PlaceSketch => {
            tr("Click a face or the ground to put a new sketch there. Escape cancels.")
        }
        S::Sketch {
            drawing: true,
            tool,
        } => match tool {
            SketchTool::Line => tr(
                "Click the next point; drag as you click to curve it. Click the first point, double-click or press Enter to close it.",
            ),
            SketchTool::Arc => tr("Click how far the arc bulges."),
            _ => tr("Let go where the shape ends. Escape cancels it."),
        },
        S::Sketch { tool, .. } => match tool {
            SketchTool::Select => tr(
                "Drag a point or a shape's middle to move it, or click a shape's line to type its sizes.",
            ),
            SketchTool::Line => tr("Click where the line starts, then point after point."),
            SketchTool::Rectangle => tr("Drag from one corner to the opposite one."),
            SketchTool::Circle => tr("Drag from the middle out to the edge."),
            SketchTool::Polygon => tr("Drag from the middle out to a corner."),
            SketchTool::Slot => tr("Drag from the middle of one round end to the other's."),
            SketchTool::Arc => tr("Drag from one end of the arc to the other."),
            SketchTool::Hole => tr("Click where to drill a hole into the face."),
        },
        S::FloorPlan { tool, drawing } => floor_plan(*tool, *drawing),
        S::Tool { tool, selected } => return toolbar(*tool, *selected, keys),
    };
    text.to_owned()
}

/// While something is dragged in the Scene view.
fn dragging(dragged: Dragged) -> &'static str {
    match dragged {
        Dragged::Handle(Handle::Move(_)) => tr(
            "Drag along the arrow, or type a distance and press Enter. Shift: no snapping. Ctrl: copy. Escape puts it back.",
        ),
        Dragged::Handle(Handle::Scale(..)) => tr(
            "Drag to move that face, or type the new size and press Enter. Shift: no steps. Escape puts it back.",
        ),
        Dragged::Handle(Handle::ScaleUniform) => tr(
            "Drag to make it all bigger or smaller, or type how many times bigger and press Enter. Escape puts it back.",
        ),
        Dragged::Handle(Handle::Rotate(_)) => tr(
            "Drag round the ring, or type an angle and press Enter. Shift: finer. Escape puts it back.",
        ),
        Dragged::Body => tr(
            "Drag it onto a surface, or type a distance and press Enter. Shift: no snapping. Ctrl: copy. Escape puts it back.",
        ),
        Dragged::Pivot => tr("Drag to move the pivot point. Escape puts it back."),
        Dragged::Ui => tr("Drag to move or resize it. Escape puts it back."),
    }
}

fn floor_plan(tool: PlanTool, drawing: bool) -> &'static str {
    match tool {
        PlanTool::Wall | PlanTool::Railing | PlanTool::Fence if drawing => tr(
            "Click the next corner, or type a length and press Enter. Enter, Escape or a double-click stops. Shift: free angles.",
        ),
        PlanTool::Wall => tr("Click where the first wall starts."),
        PlanTool::Railing => tr("Click where the railing starts."),
        PlanTool::Fence => tr("Click where the fence starts."),
        PlanTool::Select => tr(
            "Drag a corner, a wall or an opening to move it, or click one to change it in Properties.",
        ),
        PlanTool::Room => tr("Drag a rectangle for four walls and a room inside."),
        PlanTool::Door => tr("Click a wall to put a door in it."),
        PlanTool::Window => tr("Click a wall to put a window in it."),
        PlanTool::Opening => tr("Click a wall to cut an opening in it."),
        PlanTool::Stairs => tr("Drag from the foot of the stairs up their first flight."),
        // The rest of the Ramp tool's ways come up as it's drawn, so its
        // hint can stay one line (the coordinator's review, 2026-12-25).
        PlanTool::Ramp if drawing => tr(
            "Click the next turn, or type a length and press Enter. Backspace takes back a piece; Enter, Escape or a double-click stops.",
        ),
        PlanTool::Ramp => tr("Click the foot of the ramp, then a point at each turn."),
        PlanTool::Column => tr("Click to stand a column there."),
        PlanTool::Beam => tr("Drag from one end of the beam to the other."),
        PlanTool::Porch => {
            tr("Drag along the outside of a wall, from one end of the porch to the other.")
        }
        PlanTool::Skylight => tr("Click under a sloping roof to put a skylight in it."),
        PlanTool::Fixture => {
            tr("Pick a fixture under the tools, then click a wall to put it there.")
        }
        PlanTool::CeilingLight => tr(
            "Pick a flush light or a pendant under the tools, then click inside a room to hang it there.",
        ),
        PlanTool::Bay => {
            tr("Pick a bay under the tools, then click an outside wall to stand it out from there.")
        }
        PlanTool::Balcony => tr(
            "Pick a balcony under the tools, then click a door on an upper floor to put it in front of the door.",
        ),
        PlanTool::Chimney => tr(
            "Click inside the walls for a chimney through the roof, or outside one to stand it there.",
        ),
        PlanTool::Gutter => {
            tr("Click a roof's lower edge to hang a gutter there, or a gutter to take it off.")
        }
        PlanTool::Downspout => tr(
            "Click along a gutter to add a downspout, click one to take it off, or drag one to move it.",
        ),
        PlanTool::Roof => tr(
            "Pick a roof type, then drag a rectangle over the building, or click corner after corner and click the first one to finish.",
        ),
    }
}

/// The toolbar's tools, with nothing or something selected.
fn toolbar(tool: Tool, selected: usize, keys: &Keys) -> String {
    let none = selected == 0;
    let text = match tool {
        Tool::Select if none => tr(
            "Click something to select it. Shift or Ctrl+click adds more, Ctrl+Alt+drag selects in a box.",
        ),
        Tool::Select => {
            return tr_args(
                "Drag it to move it, or press {move} to move, {resize} to resize or {rotate} to turn it with handles.",
                &[
                    ("move", &keys.move_tool),
                    ("resize", &keys.resize_tool),
                    ("rotate", &keys.rotate_tool),
                ],
            );
        }
        Tool::Move if none => tr("Click a part to move it."),
        Tool::Move => tr(
            "Drag an arrow to move it along, or the part itself. Type a distance while dragging for an exact one.",
        ),
        Tool::Scale if none => tr("Click a part to resize it."),
        Tool::Scale => tr(
            "Drag a ball to move that face, or the middle one to resize it all. Type a size while dragging for an exact one.",
        ),
        Tool::Rotate if none => tr("Click a part to turn it."),
        Tool::Rotate => tr(
            "Drag a ring to turn it. Type an angle while dragging for an exact one. Shift: finer.",
        ),
        Tool::Transform if none => tr("Click a part to move, resize or turn it."),
        Tool::Transform => tr(
            "Drag an arrow to move, a ball to resize or a ring to turn. Type a number while dragging for an exact one.",
        ),
        Tool::Paint => tr("Pick a color in the panel, then click a part to paint it."),
        Tool::Material => {
            tr("Pick a material, then click a surface to apply it. Alt+click picks one up.")
        }
        Tool::Lighting => {
            tr("Click where the light goes, then drag its handles. Page Up or Down: another floor of a house. Escape puts the tool down.")
        }
        Tool::Angular if none => tr("Click a part to place copies of it round a bend."),
        Tool::Angular => {
            tr("Pick the face, the bend and the angle in the panel, then press Enter or Extend.")
        }
    };
    text.to_owned()
}

impl EditorApp {
    /// What the editor is doing now, for the status bar's next step. `None`
    /// in Play and with no project.
    pub(crate) fn situation(&self) -> Option<Situation> {
        use Situation as S;
        if self.playing() || self.project.is_none() {
            return None;
        }
        if let Some(reading) = self.viewport.measurements()
            && reading.live
            && reading.typed.is_some()
        {
            return Some(S::TypingOverDrag(reading.measure));
        }
        if let Some(dragged) = self.viewport.dragged() {
            return Some(S::Dragging(dragged));
        }
        // Picking the slip a ferry sails to: what a click does now, over
        // what the selection would say.
        if self.transit.ferry.on && self.transit.ferry.picking {
            return Some(S::PickSlip);
        }
        if let Some(run) = self.copy_run.as_ref().filter(|run| run.ready()) {
            return Some(S::CopyRun {
                typing: !run.typed.is_empty(),
            });
        }
        if let Some(reading) = self.viewport.measurements()
            && !reading.live
            && self
                .viewport
                .exact
                .last
                .as_ref()
                .is_some_and(|last| last.step.is_some())
        {
            return Some(S::JustDragged(reading.measure));
        }
        if self.physics_drop.active() {
            return Some(S::PhysicsDrop);
        }
        if let Some(tool) = &self.constraint_tool {
            return Some(S::Constraint {
                two: crate::constraints::takes_two_surfaces(tool.class),
                first_picked: tool.first.is_some(),
            });
        }
        if let Some(tool) = &self.measure_tool {
            return Some(S::Measure {
                started: !tool.points.is_empty(),
                done: tool.done,
            });
        }
        if self.pull_tool.is_some() {
            return Some(S::Pull {
                typing: !self.viewport.pull.typed.is_empty(),
            });
        }
        if let Some(tool) = &self.face_tool {
            return Some(S::FaceTool {
                kind: tool.kind,
                typing: self.viewport.face_tool.typing(),
            });
        }
        if let Some(kind) = self.guide_tool {
            return Some(S::Guide {
                kind,
                typing: self.viewport.guide_tool.typing(),
            });
        }
        if let Some(kind) = self.road_tool {
            return Some(S::Road {
                started: !self.viewport.road_tool.points.is_empty(),
                track: kind.rail(),
            });
        }
        if self.transit.adding && self.edited_line().is_some() {
            return Some(S::AddStops {
                bus: self.edited_line_is_bus(),
            });
        }
        if self.surface_brush.painting {
            return Some(S::SurfaceBrush);
        }
        if self.scatter.painting {
            return Some(S::Scatter);
        }
        if let Some(tool) = self.terrain.tool {
            return Some(S::Terrain(tool));
        }
        if self.viewport.sketch.anywhere {
            return Some(S::PlaceSketch);
        }
        if self.sketch_editing().is_some() {
            return Some(S::Sketch {
                tool: self.viewport.sketch.tool,
                drawing: self.viewport.sketch.drawing(),
            });
        }
        if self.floor_plan_editing().is_some() {
            return Some(S::FloorPlan {
                tool: self.viewport.plan.tool,
                drawing: self.viewport.plan.drawing(),
            });
        }
        if self.transit.moving_station.is_some() {
            return Some(S::Station { moving: true });
        }
        if self.tool == Tool::Select {
            if self.picked_station().is_some() {
                return Some(S::Station { moving: false });
            }
            if let Some((line, _, _)) = self
                .selected
                .filter(|_| self.selection.len() == 1)
                .and_then(|id| self.line_train_of(id))
            {
                let bus = axcenity_procedural::transit::LineSettings::of(&self.world, line)
                    .is_some_and(|s| s.mode == axcenity_procedural::transit::Mode::Bus);
                return Some(S::LineVehicle { bus });
            }
        }
        if self.tool == Tool::Select
            && let Some(spline) = self
                .spline_editing()
                .filter(|&spline| crate::splines::is_road(&self.world, spline))
        {
            let point = self
                .selected
                .and_then(|id| self.world.get(id))
                .is_some_and(|i| i.class() == axcenity_core::ClassName::SplinePoint);
            let track = super::roads::railway_of(&self.world, spline).is_some();
            return Some(S::RoadEditing { point, track });
        }
        Some(S::Tool {
            tool: self.tool,
            selected: self.selection.len(),
        })
    }

    /// The status bar's next step, if it has one to show now.
    pub(crate) fn next_step(&self, ctx: &egui::Context) -> Option<String> {
        if !self.appearance.next_step {
            return None;
        }
        let situation = self.situation()?;
        Some(sentence(&situation, &Keys::of(ctx)))
    }
}
