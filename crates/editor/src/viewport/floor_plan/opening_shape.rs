//! Shaped tops in the Scene view (world building): a selected arched
//! opening's arch handle, on its spring line (where the curve starts) in
//! the middle of the hole. Dragging it up or down moves the spring line
//! while the crown stays: up makes the arch flatter, down taller.
//!
//! A free-shaped opening (`Top` Free) shows a dot on each of its points
//! and a diamond in the middle of each edge. Drag a dot to move the point
//! (it snaps to the box's sides and middle, the other points' heights and
//! places across, then as the opening's other handles do); drag a diamond
//! to bend its edge; click a diamond to add a point there; Ctrl-click a
//! dot to take its point away. A change that would make the shape cross
//! itself isn't made.

use super::*;
use axcenity_procedural::floor_plan::{FreeShape, Hole, Opening, OpeningTop, Wall};

/// The radius of a free shape's point dot, and half a bend diamond's
/// width, in points.
const DOT: f32 = 5.0;

/// The arch handle of `opening` (with its `hole` in `wall`), in the world:
/// none unless it's an arch.
pub(super) fn arch_handle(plan: &Plan, wall: &Wall, hole: &Hole) -> Option<(Edge, Vec3)> {
    if !hole.shape.is_arch() || !hole.is_shaped() {
        return None;
    }
    let middle = wall.start + wall.direction() * (hole.from + hole.to) / 2.0;
    Some((Edge::Arch, plan.to_world(middle, hole.spring())))
}

/// `opening`'s arch with its spring line dragged to `y` up its wall (the
/// crown staying put): its new TopRise, no less than a little arch and no
/// more than its hole is tall.
pub(super) fn arch_dragged(opening: InstanceId, hole: &Hole, y: f32) -> PlanAction {
    let rise = (hole.top - y).clamp(SMALLEST_OPENING / 2.0, hole.top - hole.sill);
    PlanAction::SetOpeningRise { opening, rise }
}

/// The box `hole` fills: from, to, sill and top.
fn rect(hole: &Hole) -> (f32, f32, f32, f32) {
    (hole.from, hole.to, hole.sill, hole.top)
}

/// `hole`'s free shape, if it's one.
fn free(hole: &Hole) -> Option<FreeShape> {
    (hole.shape == OpeningTop::Free)
        .then_some(hole.free)
        .flatten()
}

/// A free-shaped `hole`'s handles in the world: a point handle on each
/// point and a bend handle in the middle of each edge.
pub(super) fn shape_handles(plan: &Plan, wall: &Wall, hole: &Hole) -> Vec<(Edge, Vec3)> {
    let Some(shape) = free(hole) else {
        return Vec::new();
    };
    let rect = rect(hole);
    let world = |at: Vec2| plan.to_world(wall.start + wall.direction() * at.x, at.y);
    (0..shape.points().len())
        .flat_map(|k| {
            [
                (Edge::Point(k as u8), world(shape.place(rect, k))),
                (Edge::Bend(k as u8), world(shape.edge_middle(rect, k))),
            ]
        })
        .collect()
}

/// The free shape of `opening` with point `k` dragged to `raw` (along and
/// up its wall; `snapped`, as the wall's guides snap it): onto the box's
/// sides or middle, or another point's height or place across, within
/// `reach` units, else where the guides put it. And whether it went onto
/// one of its own. None if that makes it cross itself.
pub(super) fn point_dragged(
    opening: &Opening,
    hole: &Hole,
    k: u8,
    (raw, snapped): (Vec2, Vec2),
    reach: f32,
) -> Option<(PlanAction, bool)> {
    let shape = free(hole)?;
    let rect = rect(hole);
    let k = usize::from(k);
    let others: Vec<Vec2> = (0..shape.points().len())
        .filter(|&i| i != k)
        .map(|i| shape.place(rect, i))
        .collect();
    let onto = |value: f32, mut targets: Vec<f32>| {
        targets.sort_by(|a, b| (a - value).abs().total_cmp(&(b - value).abs()));
        targets
            .first()
            .copied()
            .filter(|target| reach > 0.0 && (target - value).abs() <= reach)
    };
    let mut across = vec![hole.from, hole.to, (hole.from + hole.to) / 2.0];
    across.extend(others.iter().map(|p| p.x));
    let mut up = vec![hole.sill, hole.top, (hole.sill + hole.top) / 2.0];
    up.extend(others.iter().map(|p| p.y));
    let (x, y) = (onto(raw.x, across), onto(raw.y, up));
    let own = x.is_some() || y.is_some();
    let at = Vec2::new(x.unwrap_or(snapped.x), y.unwrap_or(snapped.y));
    let moved = shape.moved(rect, k, FreeShape::in_box(rect, at))?;
    let action = PlanAction::SetOpeningShape {
        opening: opening.id,
        points: moved.text(),
        what: "Move a point of",
    };
    Some((action, own))
}

/// The free shape of `opening` with the middle of edge `k` dragged to
/// `raw` (along and up its wall): bent so its middle is there, or
/// straight within a few hundredths of its length. None if that makes it
/// cross itself.
pub(super) fn bend_dragged(opening: &Opening, hole: &Hole, k: u8, raw: Vec2) -> Option<PlanAction> {
    let shape = free(hole)?;
    let mut bent = shape.bent(rect(hole), usize::from(k), raw)?;
    let bend = bent.points()[usize::from(k)].bend;
    if bend.abs() < 0.03 {
        let mut points = bent.points().to_vec();
        points[usize::from(k)].bend = 0.0;
        bent = FreeShape::new(&points)?;
    }
    Some(PlanAction::SetOpeningShape {
        opening: opening.id,
        points: bent.text(),
        what: "Bend an edge of",
    })
}

/// What a click (no drag) on `edge` of `opening` does: on a bend, a point
/// added in the middle of its edge; with `remove` (Ctrl, Cmd on a Mac) on
/// a point, that point taken away. None for anything else.
pub(super) fn clicked(
    plan: &Plan,
    opening: InstanceId,
    edge: Edge,
    remove: bool,
) -> Option<PlanAction> {
    let item = plan.openings.iter().find(|o| o.id == opening)?;
    let hole = plan.hole(item)?;
    let shape = free(&hole)?;
    let (shape, what) = match edge {
        Edge::Bend(k) if !remove => (shape.split(rect(&hole), usize::from(k))?, "Add a point to"),
        Edge::Point(k) if remove => (
            shape.removed(rect(&hole), usize::from(k))?,
            "Take a point away from",
        ),
        _ => return None,
    };
    Some(PlanAction::SetOpeningShape {
        opening,
        points: shape.text(),
        what,
    })
}

/// A shaped `hole`'s outline on its wall, over the box's: an arch's
/// curve, a circle, a free shape.
pub(super) fn paint_outline(
    painter: &egui::Painter,
    screen: &Screen,
    plan: &Plan,
    wall: &Wall,
    hole: &Hole,
) {
    if !hole.is_shaped() {
        return;
    }
    let points: Option<Vec<egui::Pos2>> = hole
        .outline()
        .into_iter()
        .map(|at| screen.point(plan.to_world(wall.start + wall.direction() * at.x, at.y)))
        .collect();
    if let Some(mut points) = points {
        if let Some(&first) = points.first() {
            points.push(first);
        }
        painter.add(egui::Shape::line(
            points,
            egui::Stroke::new(2.0, SELECTED_COLOR),
        ));
    }
}

/// Draws a free shape's handle `edge` at `at`: a dot for a point, a
/// diamond for a bend. False for the box's own handles, which the caller
/// draws.
pub(super) fn paint_handle(painter: &egui::Painter, edge: Edge, at: egui::Pos2) -> bool {
    let stroke = egui::Stroke::new(1.5, SELECTED_COLOR);
    match edge {
        Edge::Point(_) => {
            painter.circle_filled(at, DOT, egui::Color32::WHITE);
            painter.circle_stroke(at, DOT, stroke);
            true
        }
        Edge::Bend(_) => {
            let diamond = vec![
                at + egui::vec2(0.0, -DOT),
                at + egui::vec2(DOT, 0.0),
                at + egui::vec2(0.0, DOT),
                at + egui::vec2(-DOT, 0.0),
            ];
            painter.add(egui::Shape::convex_polygon(
                diamond,
                SELECTED_COLOR,
                egui::Stroke::new(1.0, egui::Color32::WHITE),
            ));
            true
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_procedural::floor_plan::OpeningTop;

    fn hole(shape: OpeningTop, rise: f32) -> Hole {
        Hole {
            from: 2.0,
            to: 6.0,
            sill: 3.0,
            top: 9.0,
            trim: 0.0,
            shape,
            rise,
            free: None,
            surround: Default::default(),
            drive_through: false,
            passage: false,
        }
    }

    #[test]
    fn dragging_the_spring_line_up_flattens_the_arch_and_down_raises_it() {
        let id = InstanceId::from_bits(1);
        let PlanAction::SetOpeningRise { rise, .. } =
            arch_dragged(id, &hole(OpeningTop::Round, 2.0), 8.0)
        else {
            unreachable!()
        };
        assert!((rise - 1.0).abs() < 1e-5);
        // Not below the sill, nor flat.
        let PlanAction::SetOpeningRise { rise, .. } =
            arch_dragged(id, &hole(OpeningTop::Round, 2.0), -5.0)
        else {
            unreachable!()
        };
        assert!((rise - 6.0).abs() < 1e-5);
        let PlanAction::SetOpeningRise { rise, .. } =
            arch_dragged(id, &hole(OpeningTop::Round, 2.0), 20.0)
        else {
            unreachable!()
        };
        assert!((rise - SMALLEST_OPENING / 2.0).abs() < 1e-5);
    }

    /// A plan with one wall along X (0 to 20) and a window 4 wide and 6
    /// tall in its middle (8 to 12 along, 3 to 9 up), its `Top` Free with
    /// `points`.
    fn free_window(points: &str) -> (Plan, InstanceId) {
        use axcenity_core::{ClassName, EnumItem, Value, Vector2, World};
        let mut world = World::new();
        let plan = world.create(ClassName::FloorPlan).unwrap();
        world.set_parent(plan, Some(world.workspace())).unwrap();
        let wall = world.create(ClassName::PlanWall).unwrap();
        world
            .set_property(wall, "Start", Value::Vector2(Vector2::new(0.0, 0.0)))
            .unwrap();
        world
            .set_property(wall, "End", Value::Vector2(Vector2::new(20.0, 0.0)))
            .unwrap();
        world.set_parent(wall, Some(plan)).unwrap();
        let window = world.create(ClassName::PlanOpening).unwrap();
        let item = |enum_name: &str, item: &str| {
            Value::EnumItem(EnumItem {
                enum_name: enum_name.to_owned(),
                item: item.to_owned(),
            })
        };
        for (name, value) in [
            ("Wall", Value::Instance(Some(wall))),
            ("Kind", item("PlanOpeningKind", "Window")),
            ("Offset", Value::Number(10.0)),
            ("Width", Value::Number(4.0)),
            ("Height", Value::Number(6.0)),
            ("Sill", Value::Number(3.0)),
            ("Top", item("PlanOpeningTop", "Free")),
            ("ShapePoints", Value::String(points.to_owned())),
        ] {
            world.set_property(window, name, value).unwrap();
        }
        world.set_parent(window, Some(plan)).unwrap();
        (Plan::of(&world, plan).unwrap(), window)
    }

    fn points_of(action: &PlanAction) -> FreeShape {
        let PlanAction::SetOpeningShape { points, .. } = action else {
            panic!("{action:?}")
        };
        FreeShape::of(points).unwrap()
    }

    #[test]
    fn a_free_window_shows_a_dot_on_each_point_and_a_diamond_on_each_edge() {
        let (plan, window) = free_window("0 0 0, 1 0 0, 1 1 0, 0 1 0");
        let opening = plan.openings.iter().find(|o| o.id == window).unwrap();
        let handles = edge_handles(&plan, opening);
        let shape: Vec<Edge> = handles.iter().map(|h| h.0).take(8).collect();
        assert_eq!(
            shape,
            (0..4u8)
                .flat_map(|k| [Edge::Point(k), Edge::Bend(k)])
                .collect::<Vec<_>>()
        );
        // The first point is the box's bottom corner at its start, the
        // first diamond the middle of its sill.
        let at = |edge: Edge| handles.iter().find(|h| h.0 == edge).unwrap().1;
        assert!((at(Edge::Point(0)) - plan.to_world(Vec2::new(8.0, 0.0), 3.0)).length() < 1e-4);
        assert!((at(Edge::Bend(0)) - plan.to_world(Vec2::new(10.0, 0.0), 3.0)).length() < 1e-4);
        // The box's own handles come after, so a point on one is grabbed.
        assert!(handles.iter().any(|h| h.0 == Edge::Top));
    }

    #[test]
    fn a_dragged_point_snaps_to_the_box_and_the_other_points_and_never_crosses() {
        let (plan, window) = free_window("0 0 0, 1 0 0, 1 1 0, 0 1 0");
        let opening = plan.openings.iter().find(|o| o.id == window).unwrap();
        let hole = plan.hole(opening).unwrap();
        // The top right corner pulled in and down, near the box's middle
        // across: it goes onto the middle.
        let raw = Vec2::new(10.1, 7.3);
        let (action, own) = point_dragged(opening, &hole, 2, (raw, raw), 0.25).unwrap();
        assert!(own);
        let shape = points_of(&action);
        assert!((shape.points()[2].at - Vec2::new(0.5, 4.3 / 6.0)).length() < 1e-4);
        // Without snapping it stays where it's put.
        let (action, own) = point_dragged(opening, &hole, 2, (raw, raw), 0.0).unwrap();
        assert!(!own);
        assert!((points_of(&action).place((8.0, 12.0, 3.0, 9.0), 2) - raw).length() < 1e-3);
        // Dragged onto the far side, the shape would cross itself there.
        let across = Vec2::new(8.2, 3.2);
        assert!(point_dragged(opening, &hole, 1, (across, across), 0.0).is_some());
        let past = Vec2::new(12.0, 6.0);
        assert!(point_dragged(opening, &hole, 0, (past, past), 0.0).is_none());
    }

    #[test]
    fn a_diamond_bends_its_edge_a_click_adds_a_point_and_a_ctrl_click_takes_one_away() {
        let (plan, window) = free_window("0 0 0, 1 0 0, 1 0.5 0, 0 0.5 0");
        let opening = plan.openings.iter().find(|o| o.id == window).unwrap();
        let hole = plan.hole(opening).unwrap();
        // The top edge (6 up, 4 long) pulled up by 2: bent half its length.
        let bent = points_of(&bend_dragged(opening, &hole, 2, Vec2::new(10.0, 8.0)).unwrap());
        assert!((bent.points()[2].bend - 0.5).abs() < 1e-4);
        // Nearly straight is straight.
        let flat = points_of(&bend_dragged(opening, &hole, 2, Vec2::new(10.0, 6.05)).unwrap());
        assert_eq!(flat.points()[2].bend, 0.0);
        let added = clicked(&plan, window, Edge::Bend(0), false).unwrap();
        assert_eq!(points_of(&added).points().len(), 5);
        let PlanAction::SetOpeningShape { what, .. } = added else {
            unreachable!()
        };
        assert_eq!(what, "Add a point to");
        let gone = clicked(&plan, window, Edge::Point(3), true).unwrap();
        assert_eq!(points_of(&gone).points().len(), 3);
        // A plain click on a point, or a Ctrl-click on a diamond, does
        // nothing.
        assert!(clicked(&plan, window, Edge::Point(3), false).is_none());
        assert!(clicked(&plan, window, Edge::Bend(0), true).is_none());
    }
}
