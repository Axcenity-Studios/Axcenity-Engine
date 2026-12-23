//! The Measure tool (`docs/editor/measure.md`): click points in the Scene
//! View to measure the distance between them, the length of the path
//! through them, and, once it's closed, the area inside. While it's on,
//! the box in the corner also gives the volume and surface area of the
//! selected parts. Nothing it does changes the world, so it has no undo:
//! Backspace takes back the last point and Esc clears the path (a second
//! Esc puts the tool away).

use axcenity_editor_kit::lengths;
use axcenity_editor_tools::measure::{self, Bulk};
use axcenity_locale::{tr, tr_args};
use axcenity_render::glam::Vec3;

use super::*;
use crate::viewport::measure::{MeasureAction, MeasureView};

/// The Measure tool while it's on.
#[derive(Clone, Debug, Default)]
pub(crate) struct MeasureTool {
    /// The points clicked, in order.
    pub points: Vec<Vec3>,
    /// Closed back to its first point.
    pub closed: bool,
    /// Ended (closed, Enter, or the last point clicked again): the next
    /// click starts a new path.
    pub done: bool,
    /// The lines of the box in the viewport's corner.
    pub readout: Vec<String>,
    /// The selection's volume and area, with the selection and the world
    /// revision they were worked out for.
    bulk: Option<SelectionBulk>,
}

/// The selected parts' bulk, as worked out for a selection and a world
/// revision (`World::revision_version`).
#[derive(Clone, Debug)]
struct SelectionBulk {
    parts: Vec<InstanceId>,
    revision: u64,
    /// How many of them have a solid, and their sum; `None` with none.
    total: Option<(usize, Bulk)>,
}

impl MeasureTool {
    /// What the viewport draws.
    pub fn view(&self) -> MeasureView<'_> {
        MeasureView {
            points: &self.points,
            closed: self.closed,
            done: self.done,
            readout: &self.readout,
        }
    }

    /// Does a click in the viewport.
    pub fn act(&mut self, action: MeasureAction) {
        match action {
            MeasureAction::Add(point) => {
                if self.done {
                    self.points.clear();
                    self.closed = false;
                    self.done = false;
                }
                self.points.push(point);
            }
            MeasureAction::Close if self.points.len() > 2 => {
                self.closed = true;
                self.done = true;
            }
            MeasureAction::Close | MeasureAction::Finish => self.done = true,
        }
    }

    /// Backspace: takes back the last point (opening a closed path first).
    pub fn take_back(&mut self) {
        if self.closed {
            self.closed = false;
        } else {
            self.points.pop();
        }
        self.done = false;
    }

    /// The lines about the path, in the unit lengths are shown in.
    pub fn path_lines(&self) -> Vec<String> {
        let points = &self.points;
        let mut lines = Vec::new();
        if points.len() < 2 {
            return lines;
        }
        if self.closed {
            lines.push(tr_args(
                "Perimeter: {length}",
                &[("length", &lengths::text(measure::path_length(points, true)))],
            ));
            lines.push(tr_args(
                "Area: {area}",
                &[("area", &lengths::area_text(measure::polygon_area(points)))],
            ));
            return lines;
        }
        let total = measure::path_length(points, false);
        if points.len() == 2 {
            lines.push(tr_args(
                "Distance: {length}",
                &[("length", &lengths::text(total))],
            ));
            let (rise, run) = measure::rise_and_run(points[0], points[1]);
            if rise > 1e-4 && run > 1e-4 {
                lines.push(tr_args(
                    "Rise {rise} over {run}: a slope of 1 in {ratio} ({degrees}°)",
                    &[
                        ("rise", &lengths::text(rise)),
                        ("run", &lengths::text(run)),
                        ("ratio", &format!("{:.1}", run / rise)),
                        ("degrees", &format!("{:.1}", rise.atan2(run).to_degrees())),
                    ],
                ));
            }
        } else {
            lines.push(tr_args(
                "Path length: {length} ({count} segments)",
                &[
                    ("length", &lengths::text(total)),
                    ("count", &(points.len() - 1).to_string()),
                ],
            ));
        }
        lines
    }
}

/// The lines about the selected parts' bulk.
fn bulk_lines(count: usize, bulk: Bulk) -> Vec<String> {
    let volume = lengths::volume_text(bulk.volume);
    vec![
        if count == 1 {
            tr("1 part selected").to_owned()
        } else {
            tr_args("{count} parts selected", &[("count", &count.to_string())])
        },
        if bulk.closed {
            tr_args("Volume: {volume}", &[("volume", &volume)])
        } else {
            // A mesh with holes in it: its volume is only a guess.
            tr_args("Volume: about {volume} (open mesh)", &[("volume", &volume)])
        },
        tr_args(
            "Surface area: {area}",
            &[("area", &lengths::area_text(bulk.area))],
        ),
    ]
}

/// How much space `part` fills and how much surface it has: from its
/// shape's formula for a Part, from its triangles for a MeshPart or union.
/// `None` for what has no solid, such as terrain.
pub(super) fn part_bulk(world: &World, assets: &Assets, part: InstanceId) -> Option<Bulk> {
    let instance = world.get(part)?;
    if !instance.class().is_base_part() || instance.class() == ClassName::Terrain {
        return None;
    }
    if axcenity_core::csg::uses_model(instance) {
        let solid = axcenity_mesh_edit::solid_of(world, assets, part).ok()?;
        let corners: Vec<[u32; 3]> = solid
            .mesh
            .triangles
            .iter()
            .map(|triangle| triangle.corners)
            .collect();
        return Some(measure::mesh_bulk(&solid.mesh.positions, &corners));
    }
    let size = instance
        .property("Size")
        .and_then(Value::as_vector3)
        .map_or(Vec3::ONE, |size| Vec3::new(size.x, size.y, size.z));
    let shape = instance
        .property("Shape")
        .and_then(Value::as_part_type)
        .unwrap_or(axcenity_core::PartType::Block);
    Some(measure::shape_bulk(shape, size))
}

impl EditorApp {
    /// Turns the Measure tool on, or off if it's on.
    pub(super) fn toggle_measure_tool(&mut self) {
        if self.measure_tool.take().is_none() {
            // One tool that takes the left button at a time.
            self.pick_constraint_tool(None);
            self.pull_tool = None;
            self.viewport.sketch.anywhere = false;
            self.face_tool = None;
            self.guide_tool = None;
            self.road_tool = None;
            self.measure_tool = Some(MeasureTool::default());
            self.output.info(tr(
                "Measure: click points to measure between them. Click the first point again \
                 to close the path and get its area, or the last one (or press Enter) to end \
                 it. Hold Shift to go straight along an axis. Backspace takes back a point, \
                 Esc clears.",
            ));
        }
    }

    /// A Measure click in the viewport.
    pub(super) fn measure_action(&mut self, action: MeasureAction) {
        if let Some(tool) = self.measure_tool.as_mut() {
            tool.act(action);
        }
    }

    /// Each frame while the Measure tool is on: its keys, and the box in
    /// the corner (the selection's bulk only worked out again when the
    /// selection or the world changes).
    pub(super) fn measure_frame(&mut self, ctx: &egui::Context) {
        if self.measure_tool.is_none() {
            return;
        }
        if self.playing() {
            self.measure_tool = None;
            return;
        }
        let typing = ctx.egui_wants_keyboard_input();
        let (escape, enter, back) = ctx.input(|input| {
            (
                shortcuts::pressed(input, shortcuts::Action::PutToolDown),
                input.key_pressed(egui::Key::Enter),
                input.key_pressed(egui::Key::Backspace),
            )
        });
        let parts = self.tool_parts();
        let revision = self.world.revision_version();
        let Some(tool) = self.measure_tool.as_mut() else {
            return;
        };
        if !typing {
            if escape {
                if tool.points.is_empty() {
                    self.measure_tool = None;
                    return;
                }
                tool.points.clear();
                tool.closed = false;
                tool.done = false;
            }
            if enter {
                tool.done = true;
            }
            if back {
                tool.take_back();
            }
        }
        let stale = tool
            .bulk
            .as_ref()
            .is_none_or(|seen| seen.parts != parts || seen.revision != revision);
        if stale {
            let mut total: Option<(usize, Bulk)> = None;
            for &part in &parts {
                if let Some(bulk) = part_bulk(&self.world, &self.assets, part) {
                    total = Some(match total {
                        Some((count, sum)) => (count + 1, sum.plus(bulk)),
                        None => (1, bulk),
                    });
                }
            }
            tool.bulk = Some(SelectionBulk {
                parts,
                revision,
                total,
            });
        }
        let mut readout = tool.path_lines();
        if let Some((count, bulk)) = tool.bulk.as_ref().and_then(|seen| seen.total) {
            readout.extend(bulk_lines(count, bulk));
        }
        if readout.is_empty() {
            readout.push(tr("Click a point to start measuring.").to_owned());
        }
        tool.readout = readout;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicks_build_a_path_that_closes_ends_and_starts_again() {
        let mut tool = MeasureTool::default();
        for point in [
            Vec3::ZERO,
            Vec3::new(4.0, 0.0, 0.0),
            Vec3::new(4.0, 0.0, 3.0),
        ] {
            tool.act(MeasureAction::Add(point));
        }
        assert_eq!(tool.points.len(), 3);
        tool.act(MeasureAction::Close);
        assert!(tool.closed && tool.done);
        // Backspace opens it again, then takes points back.
        tool.take_back();
        assert!(!tool.closed && !tool.done);
        assert_eq!(tool.points.len(), 3);
        tool.take_back();
        assert_eq!(tool.points.len(), 2);
        tool.act(MeasureAction::Finish);
        assert!(tool.done && !tool.closed);
        // The next click starts a new path.
        tool.act(MeasureAction::Add(Vec3::ONE));
        assert_eq!(tool.points, vec![Vec3::ONE]);
        assert!(!tool.done);
        // Two points can't close: it just ends.
        tool.act(MeasureAction::Add(Vec3::new(1.0, 1.0, 5.0)));
        tool.act(MeasureAction::Close);
        assert!(tool.done && !tool.closed);
    }

    #[test]
    fn the_readout_gives_the_distance_slope_and_area_in_the_shown_unit() {
        lengths::set(axcenity_core::units::LengthUnit::Units);
        let mut tool = MeasureTool::default();
        tool.act(MeasureAction::Add(Vec3::ZERO));
        assert!(tool.path_lines().is_empty());
        // A 1:12 ramp: up 1 over 12.
        tool.act(MeasureAction::Add(Vec3::new(12.0, 1.0, 0.0)));
        let lines = tool.path_lines();
        assert_eq!(lines[0], "Distance: 12.042");
        assert_eq!(lines[1], "Rise 1 over 12: a slope of 1 in 12.0 (4.8°)");
        tool.points = vec![
            Vec3::ZERO,
            Vec3::new(4.0, 0.0, 0.0),
            Vec3::new(4.0, 0.0, 3.0),
            Vec3::new(0.0, 0.0, 3.0),
        ];
        assert_eq!(tool.path_lines(), vec!["Path length: 11 (3 segments)"]);
        tool.act(MeasureAction::Close);
        assert_eq!(tool.path_lines(), vec!["Perimeter: 14", "Area: 12 units²"]);
    }

    #[test]
    fn a_blocks_bulk_is_its_box_and_terrain_has_none() {
        let mut world = World::new();
        let part = world.create(ClassName::Part).unwrap();
        world
            .set_property(
                part,
                "Size",
                Value::Vector3(axcenity_core::Vector3::new(10.0, 8.0, 1.0)),
            )
            .unwrap();
        let workspace = world.workspace();
        world.set_parent(part, Some(workspace)).unwrap();
        let assets = Assets::new(std::env::temp_dir());
        let bulk = part_bulk(&world, &assets, part).unwrap();
        assert_eq!((bulk.volume, bulk.area), (80.0, 2.0 * (80.0 + 8.0 + 10.0)));
        let folder = world.create(ClassName::Folder).unwrap();
        assert!(part_bulk(&world, &assets, folder).is_none());
        let lines = bulk_lines(1, bulk);
        assert_eq!(lines[0], "1 part selected");
    }
}
