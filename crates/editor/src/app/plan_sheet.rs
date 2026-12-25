//! What the Floor Plan panel's drawing shows of one level, worked out
//! from the plan alone (no egui), in plan units seen from above: the
//! walls cut through as solid shapes with gaps where doors and windows
//! are, each door's leaf and the arc it swings through, windows as a
//! pane line across their gap, stairs with their treads and an arrow up,
//! ramps, railings, columns, beams and skylights, porches and patios
//! (their floor, posts, beam, railings and roof), the roof over the walls
//! (its eaves' edge, ridges, hips and valleys, dashed), gutters and
//! downspouts placed by hand, each room's name and floor area, and
//! dimensions round the outside faces. `plan_drawing.rs` paints it and
//! picks from it.

use axcenity_core::{InstanceId, Value, World};
use axcenity_procedural::floor_plan::{
    ColumnShape, DoorOperation, Layout, LineKind, OpeningKind, Plan, RoofShape, StairShape,
    inner_point, porch_view, roof_lines, swings,
};
use axcenity_procedural::quantities::PlanQuantities;
use axcenity_render::glam::Vec2;

/// What a line in the drawing is, which sets how it's drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ink {
    /// A door leaf or a window's pane: a firm line.
    Leaf,
    /// A thin line: treads, a window's frame faces, sliding leaves.
    Thin,
    /// A railing or a column's edge.
    Railing,
    /// Above the cut (beams, skylights): dashed.
    Above,
    /// The roof over the walls: dashed and faint, and never picked (it
    /// crosses the rooms; the panel's Roof card selects it).
    Roof,
}

/// A line of the drawing that belongs to `id`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Line {
    pub id: InstanceId,
    pub a: Vec2,
    pub b: Vec2,
    pub ink: Ink,
}

/// A door's swing: a quarter circle about `centre` from `from` to `to`
/// (both directions from it), `radius` across.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Swing {
    pub id: InstanceId,
    pub centre: Vec2,
    pub radius: f32,
    pub from: Vec2,
    pub to: Vec2,
}

/// A closed shape belonging to `id`: stairs, a ramp, a column, a
/// skylight.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Shape {
    pub id: InstanceId,
    pub corners: Vec<Vec2>,
    pub ink: Ink,
}

/// A room: its name, floor area (square units), where its label goes and
/// the space it fills.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RoomLabel {
    pub id: InstanceId,
    pub name: String,
    pub area: f64,
    /// Where its name and area are drawn: `middle` moved by the room's
    /// LabelOffset.
    pub at: Vec2,
    /// The room's middle, where the label sits until it's moved.
    pub middle: Vec2,
    pub outline: Vec<Vec2>,
}

/// A dimension: the length from `a` to `b`, drawn `out` (a unit
/// direction) from them.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Dimension {
    pub a: Vec2,
    pub b: Vec2,
    pub out: Vec2,
    /// Plan units out from `a` and `b` the line runs.
    pub offset: f32,
}

impl Dimension {
    pub(crate) fn length(&self) -> f32 {
        self.a.distance(self.b)
    }
}

/// One level of a floor plan, ready to draw.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Sheet {
    /// Each wall's pieces (and the corners three walls share), solid.
    pub walls: Vec<(InstanceId, Vec<Vec2>)>,
    /// Where an opening cuts through its wall: drawn over the walls.
    pub gaps: Vec<(InstanceId, [Vec2; 4])>,
    pub lines: Vec<Line>,
    pub swings: Vec<Swing>,
    pub shapes: Vec<Shape>,
    /// Round columns: their middle and radius.
    pub circles: Vec<(InstanceId, Vec2, f32)>,
    /// The way up stairs and ramps go, foot to top.
    pub arrows: Vec<(InstanceId, Vec2, Vec2)>,
    pub rooms: Vec<RoomLabel>,
    pub dimensions: Vec<Dimension>,
    /// The level below's walls, faint, so the levels line up.
    pub below: Vec<Vec<Vec2>>,
}

/// Plan units a dimension line stands off the outside face.
const DIMENSION_GAP: f32 = 2.5;
/// And the overall dimensions further out.
const OVERALL_GAP: f32 = 5.0;
/// Shorter outside edges than this get no dimension of their own.
const SHORTEST_DIMENSION: f32 = 1.0;

impl Sheet {
    /// The drawing of the level `plan`, `None` if it isn't a FloorPlan.
    pub(crate) fn of(world: &World, plan: InstanceId) -> Option<Sheet> {
        let read = Plan::of(world, plan)?;
        let layout = Layout::of(&read);
        let mut sheet = Sheet {
            walls: wall_shapes(&read, &layout),
            ..Sheet::default()
        };
        sheet.add_openings(&read, &layout);
        sheet.add_stairs_and_more(&read);
        sheet.add_porches(&read, &layout);
        sheet.add_roofs(&read, &layout);
        sheet.add_rooms(world, plan, &read, &layout);
        sheet.dimensions = dimensions(&read, &layout);
        clear_of_porches(&mut sheet.dimensions, &read, &layout);
        // The level below, when this plan stands on another.
        if let Some(below) = world
            .get(plan)
            .and_then(|i| i.parent())
            .and_then(|parent| Plan::of(world, parent))
        {
            let layout = Layout::of(&below);
            sheet.below = wall_shapes(&below, &layout)
                .into_iter()
                .map(|(_, corners)| corners)
                .collect();
        }
        Some(sheet)
    }

    /// The smallest box round everything drawn, `None` if it's empty.
    pub(crate) fn bounds(&self) -> Option<(Vec2, Vec2)> {
        let mut points = self
            .walls
            .iter()
            .flat_map(|(_, c)| c.iter().copied())
            .chain(self.shapes.iter().flat_map(|s| s.corners.iter().copied()))
            .chain(self.lines.iter().flat_map(|l| [l.a, l.b]))
            .chain(self.circles.iter().flat_map(|&(_, at, r)| [at - r, at + r]))
            .chain(self.below.iter().flatten().copied())
            .chain(
                self.dimensions
                    .iter()
                    .flat_map(|d| [d.a + d.out * d.offset, d.b + d.out * d.offset]),
            )
            .peekable();
        points.peek()?;
        Some(points.fold(
            (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
            |(low, high), p| (low.min(p), high.max(p)),
        ))
    }

    /// What's under `at` (plan units), within `reach`: an opening first,
    /// then stairs and the like, a wall, then the room it's in.
    pub(crate) fn pick(&self, at: Vec2, reach: f32) -> Option<InstanceId> {
        if let Some((id, _)) = self.gaps.iter().find(|(_, c)| inside(c, at)) {
            return Some(*id);
        }
        let near_line = self
            .lines
            .iter()
            .filter(|l| l.ink != Ink::Roof)
            .filter(|l| l.ink != Ink::Thin || self.shapes.iter().all(|s| s.id != l.id))
            .map(|l| (l.id, distance_to_segment(at, l.a, l.b)))
            .chain(self.swings.iter().map(|s| {
                let leaf = s.centre + s.to * s.radius;
                (s.id, distance_to_segment(at, s.centre, leaf))
            }))
            .filter(|&(_, d)| d <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((id, _)) = near_line {
            return Some(id);
        }
        if let Some(shape) = self.shapes.iter().rev().find(|s| inside(&s.corners, at)) {
            return Some(shape.id);
        }
        if let Some(&(id, ..)) = self
            .circles
            .iter()
            .find(|&&(_, centre, r)| centre.distance(at) <= r + reach)
        {
            return Some(id);
        }
        if let Some((id, _)) = self.walls.iter().find(|(_, c)| inside(c, at)) {
            return Some(*id);
        }
        // The smallest room round it (a room inside a room wins).
        self.rooms
            .iter()
            .filter(|room| inside(&room.outline, at))
            .min_by(|a, b| area(&a.outline).abs().total_cmp(&area(&b.outline).abs()))
            .map(|room| room.id)
    }

    fn add_openings(&mut self, plan: &Plan, layout: &Layout) {
        for opening in &plan.openings {
            let Some(hole) = plan.hole(opening) else {
                continue;
            };
            let Some(index) = opening.wall.and_then(|id| plan.wall_index(id)) else {
                continue;
            };
            let wall = &plan.walls[index];
            let d = wall.direction();
            let n = d.perp();
            // A hair past the faces, so no edge of the wall shows across
            // the gap.
            let half = wall.thickness / 2.0 + 0.02;
            let at = |along: f32, side: f32| wall.start + d * along + n * side;
            self.gaps.push((
                opening.id,
                [
                    at(hole.from, half),
                    at(hole.to, half),
                    at(hole.to, -half),
                    at(hole.from, -half),
                ],
            ));
            let half = wall.thickness / 2.0;
            let line = |a: Vec2, b: Vec2, ink| Line {
                id: opening.id,
                a,
                b,
                ink,
            };
            match opening.kind {
                OpeningKind::Window => {
                    // Its frame's faces, and the glass between.
                    for side in [half, -half] {
                        self.lines
                            .push(line(at(hole.from, side), at(hole.to, side), Ink::Thin));
                    }
                    for side in [half * 0.2, -half * 0.2] {
                        self.lines
                            .push(line(at(hole.from, side), at(hole.to, side), Ink::Leaf));
                    }
                }
                OpeningKind::Door => {
                    let hung = swings(plan, layout, opening);
                    if hung.is_empty() {
                        // Sliding or rolling: the leaf along the wall.
                        let side = match opening.operation {
                            DoorOperation::Sliding => half * 0.6,
                            _ => 0.0,
                        };
                        self.lines
                            .push(line(at(hole.from, side), at(hole.to, side), Ink::Leaf));
                    }
                    for swing in hung {
                        let leaf = swing.hinge + swing.n * swing.width;
                        self.lines.push(line(swing.hinge, leaf, Ink::Leaf));
                        self.swings.push(Swing {
                            id: opening.id,
                            centre: swing.hinge,
                            radius: swing.width,
                            from: swing.shut,
                            to: swing.n,
                        });
                    }
                }
                OpeningKind::Opening => {}
            }
        }
    }

    fn add_stairs_and_more(&mut self, plan: &Plan) {
        for stair in &plan.stairs {
            let outlines = stair.outlines();
            for corners in &outlines {
                self.shapes.push(Shape {
                    id: stair.id,
                    corners: corners.clone(),
                    ink: Ink::Leaf,
                });
            }
            // Straight stairs show each tread across their run.
            if stair.shape == StairShape::Straight
                && let Some(run) = outlines.first()
                && run.len() == 4
            {
                let risers = stair.flight.risers.max(1);
                // The run's two long sides, foot to top.
                let along = (run[1] - run[0]).dot(stair.end - stair.start) > 0.0;
                let (a0, a1, b0, b1) = if along {
                    (run[0], run[1], run[3], run[2])
                } else {
                    (run[1], run[0], run[2], run[3])
                };
                for i in 1..risers {
                    let t = i as f32 / risers as f32;
                    self.lines.push(Line {
                        id: stair.id,
                        a: a0.lerp(a1, t),
                        b: b0.lerp(b1, t),
                        ink: Ink::Thin,
                    });
                }
            }
            if stair.start.distance(stair.end) > 0.1 {
                self.arrows.push((stair.id, stair.start, stair.end));
            }
        }
        for ramp in &plan.ramps {
            let run = ramp.end - ramp.start;
            if run.length() < 0.1 {
                continue;
            }
            let side = run.normalize().perp() * ramp.width / 2.0;
            self.shapes.push(Shape {
                id: ramp.id,
                corners: vec![
                    ramp.start - side,
                    ramp.end - side,
                    ramp.end + side,
                    ramp.start + side,
                ],
                ink: Ink::Leaf,
            });
            self.arrows.push((ramp.id, ramp.start, ramp.end));
        }
        for railing in &plan.railings {
            self.lines.push(Line {
                id: railing.id,
                a: railing.start,
                b: railing.end,
                ink: Ink::Railing,
            });
        }
        for column in &plan.columns {
            let half = column.width / 2.0;
            match column.shape {
                ColumnShape::Round => self.circles.push((column.id, column.at, half)),
                ColumnShape::Square => self.shapes.push(Shape {
                    id: column.id,
                    corners: square(column.at, half),
                    ink: Ink::Railing,
                }),
            }
        }
        for beam in &plan.beams {
            self.lines.push(Line {
                id: beam.id,
                a: beam.start,
                b: beam.end,
                ink: Ink::Above,
            });
        }
        for skylight in &plan.skylights {
            let (w, l) = (skylight.width / 2.0, skylight.length / 2.0);
            let at = skylight.at;
            self.shapes.push(Shape {
                id: skylight.id,
                corners: vec![
                    at + Vec2::new(-w, -l),
                    at + Vec2::new(w, -l),
                    at + Vec2::new(w, l),
                    at + Vec2::new(-w, l),
                ],
                ink: Ink::Above,
            });
        }
    }

    /// Each porch: its floor (a patio's paving joints, a deck's boards),
    /// posts, beam and railings, and its roof's edge and ridge or hips,
    /// dashed, all picking the porch.
    fn add_porches(&mut self, plan: &Plan, layout: &Layout) {
        for porch in &plan.porches {
            let Some(view) = porch_view(plan, layout, porch) else {
                continue;
            };
            let id = porch.id;
            if let Some(floor) = view.floor {
                self.shapes.push(Shape {
                    id,
                    corners: floor.to_vec(),
                    ink: Ink::Leaf,
                });
                // Floor 1 is the wall's corner at Start's end, 0 at End's:
                // a patio's pavers every 2 both ways, a deck's boards (out
                // from the wall) every 1.
                let (wall, out_to) = (floor[1], floor[2]);
                let length = floor[0].distance(floor[1]);
                let depth = floor[1].distance(floor[2]);
                let line = |a: Vec2, b: Vec2| Line {
                    id,
                    a,
                    b,
                    ink: Ink::Thin,
                };
                let every = if view.patio { 2.0 } else { 1.0 };
                let across = (length / every).ceil() as usize;
                for k in 1..across.min(200) {
                    let u = view.along * (k as f32 * length / across as f32);
                    self.lines.push(line(wall + u, out_to + u));
                }
                if view.patio {
                    let rows = (depth / every).ceil() as usize;
                    for k in 1..rows.min(200) {
                        let v = view.out * (k as f32 * depth / rows as f32);
                        self.lines.push(line(wall + v, floor[0] + v));
                    }
                }
            }
            let half = view.post_width / 2.0;
            for &at in &view.posts {
                match view.post_shape {
                    ColumnShape::Round => self.circles.push((id, at, half)),
                    ColumnShape::Square => self.shapes.push(Shape {
                        id,
                        corners: square(at, half),
                        ink: Ink::Railing,
                    }),
                }
            }
            if let Some((a, b)) = view.beam {
                self.lines.push(Line {
                    id,
                    a,
                    b,
                    ink: Ink::Above,
                });
            }
            for &(a, b) in &view.railings {
                self.lines.push(Line {
                    id,
                    a,
                    b,
                    ink: Ink::Railing,
                });
            }
            if let Some(roof) = view.roof {
                for k in 0..4 {
                    self.lines.push(Line {
                        id,
                        a: roof[k],
                        b: roof[(k + 1) % 4],
                        ink: Ink::Above,
                    });
                }
            }
            for &(a, b) in &view.creases {
                self.lines.push(Line {
                    id,
                    a,
                    b,
                    ink: Ink::Above,
                });
            }
        }
    }

    /// The roofs over the walls: each one's eaves' edge (a flat or shed
    /// roof's slab edge) and the lines its slopes meet along, and the
    /// gutters and downspouts placed by hand.
    fn add_roofs(&mut self, plan: &Plan, layout: &Layout) {
        let half = plan.settings.wall_thickness / 2.0;
        for roof in &plan.roofs {
            let outlines = layout.roof_outlines(plan, roof);
            let mut line = |a: Vec2, b: Vec2| {
                if a.distance(b) > 0.05 {
                    self.lines.push(Line {
                        id: roof.id,
                        a,
                        b,
                        ink: Ink::Roof,
                    });
                }
            };
            if matches!(roof.shape, RoofShape::Flat | RoofShape::Shed) {
                let reach = if roof.shape == RoofShape::Flat && roof.parapet > 0.01 {
                    half
                } else {
                    half + roof.overhang.max(0.0)
                };
                for outline in &outlines {
                    let edge = grown(outline, reach);
                    for k in 0..edge.len() {
                        line(edge[k], edge[(k + 1) % edge.len()]);
                    }
                }
                continue;
            }
            for crease in roof_lines(plan, &outlines, roof) {
                // A gable's rake is over its wall; a mansard's bend shows.
                if crease.kind == LineKind::Rake {
                    continue;
                }
                line(
                    Vec2::new(crease.a.x, crease.a.z),
                    Vec2::new(crease.b.x, crease.b.z),
                );
            }
        }
        // Placed by hand: a gutter's mark and each downspout.
        for &(id, at) in &plan.by_hand.gutters {
            self.circles.push((id, at, 0.3));
        }
        for &(id, at) in &plan.by_hand.downspouts {
            self.shapes.push(Shape {
                id,
                corners: square(at, 0.3),
                ink: Ink::Railing,
            });
        }
    }

    fn add_rooms(&mut self, world: &World, plan_id: InstanceId, plan: &Plan, layout: &Layout) {
        let areas = PlanQuantities::of(world, plan_id)
            .map(|q| q.rooms)
            .unwrap_or_default();
        for room in &plan.rooms {
            let Some(outline) = layout.room(plan, room.point) else {
                continue;
            };
            let instance = world.get(room.id);
            let name = instance.map_or(String::new(), |i| i.name().to_owned());
            let offset = match instance.and_then(|i| i.property("LabelOffset")) {
                Some(Value::Vector2(v)) => Vec2::new(v.x, v.y),
                _ => Vec2::ZERO,
            };
            let middle = label_middle(&outline, &self.swings, &self.shapes);
            let area = areas
                .iter()
                .find(|t| t.id == room.id)
                .map_or(0.0, |t| t.floor_area);
            self.rooms.push(RoomLabel {
                id: room.id,
                name,
                area,
                at: middle + offset,
                middle,
                outline,
            });
        }
    }
}

/// Each wall's pieces between corners, mitred as they're built, and the
/// corners three or more walls share.
fn wall_shapes(plan: &Plan, layout: &Layout) -> Vec<(InstanceId, Vec<Vec2>)> {
    let mut out = Vec::new();
    for segment in &layout.segments {
        let wall = &plan.walls[segment.wall];
        let d = wall.direction();
        let n = d.perp();
        let half = wall.thickness / 2.0;
        let face = |along: f32, side: f32| wall.start + d * along + n * half * side;
        out.push((
            wall.id,
            vec![
                face(segment.start_a, 1.0),
                face(segment.end_a, 1.0),
                face(segment.end_b, -1.0),
                face(segment.start_b, -1.0),
            ],
        ));
    }
    for hub in &layout.hubs {
        out.push((plan.walls[hub.wall].id, hub.corners.clone()));
    }
    out
}

/// Dimensions round each building's outside faces: one per side, and
/// the whole width and depth further out.
fn dimensions(plan: &Plan, layout: &Layout) -> Vec<Dimension> {
    let half = plan.settings.wall_thickness / 2.0;
    let mut out = Vec::new();
    let mut low = Vec2::splat(f32::INFINITY);
    let mut high = Vec2::splat(f32::NEG_INFINITY);
    for outline in layout.outlines(plan) {
        let faces = grown(&outline, half);
        let count = faces.len();
        if count < 3 {
            continue;
        }
        let turn = area(&faces).signum();
        for i in 0..count {
            let (a, b) = (faces[i], faces[(i + 1) % count]);
            low = low.min(a);
            high = high.max(a);
            if a.distance(b) < SHORTEST_DIMENSION {
                continue;
            }
            // Out of the building: right of the way round when it runs
            // anticlockwise.
            let out_of = -(b - a).normalize().perp() * turn;
            out.push(Dimension {
                a,
                b,
                out: out_of,
                offset: DIMENSION_GAP,
            });
        }
    }
    if low.x.is_finite() && high.x - low.x > SHORTEST_DIMENSION {
        // Across the top and down the left, seen from above, unless one
        // side's own dimension already says it.
        let said = |out: &[Dimension], a: Vec2, b: Vec2, out_of: Vec2| {
            out.iter().any(|d| {
                d.out.dot(out_of) > 0.99
                    && ((d.a.distance(a) < 0.05 && d.b.distance(b) < 0.05)
                        || (d.a.distance(b) < 0.05 && d.b.distance(a) < 0.05))
            })
        };
        for (a, b, out_of) in [
            (low, Vec2::new(high.x, low.y), Vec2::new(0.0, -1.0)),
            (low, Vec2::new(low.x, high.y), Vec2::new(-1.0, 0.0)),
        ] {
            if !said(&out, a, b, out_of) {
                out.push(Dimension {
                    a,
                    b,
                    out: out_of,
                    offset: OVERALL_GAP,
                });
            }
        }
    }
    out
}

/// Dimension lines moved out past the porches and patios beside the walls
/// they measure, so they never run across one; the overall ones stay
/// outside the rest.
fn clear_of_porches(dimensions: &mut [Dimension], plan: &Plan, layout: &Layout) {
    let points: Vec<Vec2> = plan
        .porches
        .iter()
        .filter_map(|porch| porch_view(plan, layout, porch))
        .flat_map(|view| view.floor.into_iter().chain(view.roof).flatten())
        .collect();
    if points.is_empty() {
        return;
    }
    // `dimensions` gives the overall lines the further gap.
    let overall: Vec<bool> = dimensions.iter().map(|d| d.offset >= OVERALL_GAP).collect();
    for d in dimensions.iter_mut() {
        let along = (d.b - d.a).normalize_or_zero();
        let length = d.length();
        let reach = points
            .iter()
            .filter(|p| (-0.5..length + 0.5).contains(&(**p - d.a).dot(along)))
            .map(|p| (*p - d.a).dot(d.out))
            .fold(0.0_f32, f32::max);
        d.offset = d.offset.max(reach + DIMENSION_GAP);
    }
    // An overall line stays as far outside the lines beside it as before.
    for i in (0..dimensions.len()).filter(|&i| overall[i]) {
        let furthest = (0..dimensions.len())
            .filter(|&j| !overall[j] && dimensions[j].out.dot(dimensions[i].out) > 0.99)
            .map(|j| dimensions[j].offset)
            .fold(DIMENSION_GAP, f32::max);
        let d = &mut dimensions[i];
        d.offset = d.offset.max(furthest + OVERALL_GAP - DIMENSION_GAP);
    }
}

/// `outline` with each side moved `by` out of it, corners where the moved
/// sides meet.
fn grown(outline: &[Vec2], by: f32) -> Vec<Vec2> {
    let count = outline.len();
    if count < 3 {
        return outline.to_vec();
    }
    let turn = area(outline).signum();
    let out_of = |a: Vec2, b: Vec2| -(b - a).normalize_or_zero().perp() * turn;
    (0..count)
        .map(|i| {
            let prev = outline[(i + count - 1) % count];
            let here = outline[i];
            let next = outline[(i + 1) % count];
            let (n1, n2) = (out_of(prev, here), out_of(here, next));
            let sum = n1 + n2;
            let cos = n1.dot(sum.normalize_or_zero());
            if sum.length_squared() < 1e-6 || cos < 0.2 {
                here + n2 * by
            } else {
                here + sum.normalize() * (by / cos)
            }
        })
        .collect()
}

fn square(at: Vec2, half: f32) -> Vec<Vec2> {
    vec![
        at + Vec2::new(-half, -half),
        at + Vec2::new(half, -half),
        at + Vec2::new(half, half),
        at + Vec2::new(-half, half),
    ]
}

/// Twice the signed area inside `outline` (anticlockwise with Y up is
/// positive).
pub(crate) fn area(outline: &[Vec2]) -> f32 {
    let count = outline.len();
    (0..count)
        .map(|i| outline[i].perp_dot(outline[(i + 1) % count]))
        .sum()
}

/// Whether `point` is inside `outline` (even-odd).
pub(crate) fn inside(outline: &[Vec2], point: Vec2) -> bool {
    let count = outline.len();
    let mut within = false;
    for i in 0..count {
        let (a, b) = (outline[i], outline[(i + 1) % count]);
        if (a.y > point.y) != (b.y > point.y) {
            let x = a.x + (point.y - a.y) / (b.y - a.y) * (b.x - a.x);
            if point.x < x {
                within = !within;
            }
        }
    }
    within
}

/// Where a room's label sits until it's moved: the point of `outline`
/// furthest from its walls, the door swings and the stairs and columns in
/// it (`swings`, `shapes`), and of those nearly as far, the one nearest
/// the room's centre. A plain room's label is at its centre; one with a
/// door swinging in moves off the arc.
pub(crate) fn label_middle(outline: &[Vec2], swings: &[Swing], shapes: &[Shape]) -> Vec2 {
    let fallback = inner_point(outline);
    if outline.len() < 3 {
        return fallback;
    }
    let centre = centroid(outline).filter(|&c| inside(outline, c));
    let edges = |poly: &[Vec2], p: Vec2| {
        (0..poly.len())
            .map(|i| distance_to_segment(p, poly[i], poly[(i + 1) % poly.len()]))
            .fold(f32::INFINITY, f32::min)
    };
    // The quarter circles doors swing through, as outlines.
    let arcs: Vec<Vec<Vec2>> = swings
        .iter()
        .map(|swing| {
            let (a, b) = (swing.from.normalize_or_zero(), swing.to.normalize_or_zero());
            let mut arc = vec![swing.centre];
            for i in 0..=8 {
                let t = i as f32 / 8.0;
                let d = a.lerp(b, t).normalize_or_zero();
                arc.push(swing.centre + d * swing.radius);
            }
            arc
        })
        .collect();
    let clearance = |p: Vec2| {
        let mut clear = edges(outline, p);
        for poly in arcs
            .iter()
            .map(Vec::as_slice)
            .chain(shapes.iter().map(|s| s.corners.as_slice()))
        {
            if poly.len() < 3 {
                continue;
            }
            clear = clear.min(if inside(poly, p) { 0.0 } else { edges(poly, p) });
        }
        clear
    };
    let (low, high) = outline.iter().fold(
        (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
        |(lo, hi), &p| (lo.min(p), hi.max(p)),
    );
    const STEPS: usize = 32;
    let size = high - low;
    let mut spots: Vec<(Vec2, f32)> = Vec::new();
    for i in 0..=STEPS {
        for j in 0..=STEPS {
            let p = low + size * Vec2::new(i as f32, j as f32) / STEPS as f32;
            if inside(outline, p) {
                spots.push((p, clearance(p)));
            }
        }
    }
    let centre_spot = centre.map(|c| (c, clearance(c)));
    spots.extend(centre_spot);
    let best = spots.iter().map(|s| s.1).fold(0.0, f32::max);
    if best <= 0.0 {
        return fallback;
    }
    let near = centre.unwrap_or(fallback);
    spots
        .into_iter()
        .filter(|s| s.1 >= best * 0.85)
        .min_by(|a, b| a.0.distance(near).total_cmp(&b.0.distance(near)))
        .map_or(fallback, |s| s.0)
}

/// The middle of the area `outline` closes, if it has any.
fn centroid(outline: &[Vec2]) -> Option<Vec2> {
    let mut sum = Vec2::ZERO;
    let mut twice_area = 0.0;
    for i in 0..outline.len() {
        let (a, b) = (outline[i], outline[(i + 1) % outline.len()]);
        let cross = a.perp_dot(b);
        twice_area += cross;
        sum += (a + b) * cross;
    }
    (twice_area.abs() > 1e-6).then(|| sum / (3.0 * twice_area))
}

fn distance_to_segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = if ab.length_squared() < 1e-9 {
        0.0
    } else {
        ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
    };
    p.distance(a + ab * t)
}

/// `outline` cut into triangles (ear clipping), for filling a room that
/// isn't convex.
pub(crate) fn triangles(outline: &[Vec2]) -> Vec<[Vec2; 3]> {
    let mut ring: Vec<Vec2> = outline.to_vec();
    if area(&ring) < 0.0 {
        ring.reverse();
    }
    let mut out = Vec::new();
    let mut guard = 0;
    while ring.len() > 3 && guard < 10_000 {
        guard += 1;
        let count = ring.len();
        let ear = (0..count).find(|&i| {
            let (a, b, c) = (
                ring[(i + count - 1) % count],
                ring[i],
                ring[(i + 1) % count],
            );
            if (b - a).perp_dot(c - b) <= 1e-6 {
                return false;
            }
            !ring
                .iter()
                .any(|&p| p != a && p != b && p != c && inside(&[a, b, c], p))
        });
        match ear {
            Some(i) => {
                let count = ring.len();
                out.push([
                    ring[(i + count - 1) % count],
                    ring[i],
                    ring[(i + 1) % count],
                ]);
                ring.remove(i);
            }
            None => break,
        }
    }
    if ring.len() == 3 {
        out.push([ring[0], ring[1], ring[2]]);
    }
    out
}
