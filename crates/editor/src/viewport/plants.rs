//! Plants in the Scene View (Paul 2026-12-29: "I also am not able to
//! specifically click items in terrain like bushes grass trees etc remove or
//! edit them in the scene view tab"): the trees, bushes, rocks and props a
//! terrain holds, painted or placed by its scatter rules. They aren't
//! Instances, so a click on one gives a [`PlantRef`]
//! (`axcenity_scene::pick_plant`), a selected one gets the blue box, and a
//! drag that starts on a selected one moves the selected plants along the
//! ground. A drag that starts on a plant not selected draws a selection
//! box as one from empty ground does, so a forest seen from above can
//! still be boxed.

use super::box_filter::BoxKind;
use super::*;

/// At most this many selected plants get a box drawn each frame; a box
/// selection over a forest can hold thousands.
pub(super) const MAX_PLANT_BOXES: usize = 400;

/// The selected plants being dragged by one of them along the ground.
#[derive(Clone, Debug, PartialEq)]
pub struct PlantDrag {
    /// The plant the drag started on, as it was then.
    pub grabbed: PlantRef,
    /// Where on its terrain's ground the mouse is now (world units).
    pub to: Vec3,
    /// True on the frame the button is let go, which ends the undo step.
    pub done: bool,
}

impl Viewport {
    /// The nearest plant under the screen point `at`, if it's nearer than
    /// any part a click could pick there.
    pub(super) fn plant_at(
        &self,
        world: &World,
        assets: &Assets,
        screen: &Screen,
        at: egui::Pos2,
    ) -> Option<axcenity_scene::PlantHit> {
        if !self.box_filter.allows(BoxKind::Plants) && self.box_filter.clicks {
            return None;
        }
        let ray = screen.ray(at);
        let hit = axcenity_scene::pick_plant(world, assets, ray, |id| self.unpickable(world, id))?;
        let part = self
            .pick_unlocked(world, ray)
            .filter(|part| world.get(part.part).map(Instance::class) != Some(ClassName::Terrain));
        part.is_none_or(|part| hit.distance < part.distance)
            .then_some(hit)
    }

    /// Whether the left button went down this frame, or the drag starting
    /// now began, on one of the `selected` plants: that drag moves them.
    pub(super) fn press_on_selected_plant(
        &self,
        ui: &egui::Ui,
        world: &World,
        assets: &Assets,
        screen: &Screen,
        selected: &[PlantRef],
    ) -> Option<PlantRef> {
        if selected.is_empty() {
            return None;
        }
        let at = ui.input(|input| input.pointer.press_origin())?;
        let hit = self.plant_at(world, assets, screen, at)?;
        selected
            .iter()
            .any(|plant| same_plant(plant, &hit.plant))
            .then_some(hit.plant)
    }

    /// Starts, continues and ends dragging the selected plants. `grab` is
    /// the selected plant a drag starting this frame began on. Returns
    /// whether a plant drag has the left button, and where it's dragged.
    pub(super) fn plant_drag_input(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        screen: &Screen,
        world: &World,
        grab: Option<PlantRef>,
    ) -> (bool, Option<PlantDrag>) {
        if self.plant_grab.is_none()
            && response.drag_started_by(egui::PointerButton::Primary)
            && !ui.input(|input| input.modifiers.alt)
            && let Some(plant) = grab
        {
            self.plant_grab = Some(plant);
        }
        let Some(grabbed) = self.plant_grab.clone() else {
            return (false, None);
        };
        let (down, escape) = ui.input(|input| {
            (
                input.pointer.primary_down(),
                input.key_pressed(egui::Key::Escape),
            )
        });
        let pointer = ui.input(|input| input.pointer.latest_pos());
        let to = pointer
            .and_then(|pointer| ground_point(world, grabbed.terrain, screen.ray(pointer)))
            .or_else(|| self.plant_last.take());
        if let Some(to) = to {
            self.plant_last = Some(to);
        }
        let done = !down || escape;
        if done {
            self.plant_grab = None;
            self.plant_last = None;
        }
        ui.ctx().request_repaint();
        (true, to.map(|to| PlantDrag { grabbed, to, done }))
    }
}

/// Up to this many selected plants each get their own blue box; more (a
/// box over a wood) are tinted, with one outline round the ground they
/// stand on, as 44 boxes over each other can't be read (2026-12-29 review).
pub(super) const FEW_PLANT_BOXES: usize = 5;

/// The selected plants: a blue box round each of a few, or a tint over
/// each of many (up to [`MAX_PLANT_BOXES`]) and one outline on the ground
/// round them all.
pub(super) fn paint_plant_boxes(
    ui: &egui::Ui,
    rect: egui::Rect,
    screen: &Screen,
    world: &World,
    assets: &Assets,
    plants: &[PlantRef],
) {
    if plants.is_empty() {
        return;
    }
    let painter = ui.painter_at(rect);
    let glow = egui::Stroke::new(SELECTION_WIDTH + 3.0, SELECTION_COLOR.gamma_multiply(0.25));
    let stroke = egui::Stroke::new(SELECTION_WIDTH, SELECTION_COLOR);
    let many = plants.len() > FEW_PLANT_BOXES;
    let tint = SELECTION_COLOR.gamma_multiply(0.22);
    let mut bases: Vec<(InstanceId, Vec3)> = Vec::new();
    for plant in plants.iter().take(MAX_PLANT_BOXES) {
        let Some(transform) = axcenity_scene::plant_box(world, assets, plant) else {
            continue;
        };
        if many {
            // The plant's box seen from here, filled faintly: a tint over
            // the plant rather than its wire edges.
            let corners: Vec<[f32; 2]> = axcenity_scene::box_edges(transform)
                .into_iter()
                .flat_map(|(a, b)| [a, b])
                .filter_map(|corner| screen.point(corner))
                .map(|at| [at.x, at.y])
                .collect();
            let hull: Vec<egui::Pos2> = convex_hull(corners)
                .into_iter()
                .map(|[x, y]| egui::pos2(x, y))
                .collect();
            if hull.len() >= 3 {
                painter.add(egui::Shape::convex_polygon(hull, tint, egui::Stroke::NONE));
            }
            bases.push((plant.terrain, transform.w_axis.truncate()));
            continue;
        }
        let lines: Vec<_> = axcenity_scene::box_edges(transform)
            .into_iter()
            .filter_map(|(a, b)| screen.line(a, b))
            .collect();
        for line in &lines {
            painter.line_segment(*line, glow);
        }
        for line in &lines {
            painter.line_segment(*line, stroke);
        }
    }
    // One outline on each terrain's ground round the plants on it.
    let mut terrains: Vec<InstanceId> = bases.iter().map(|(terrain, _)| *terrain).collect();
    terrains.sort();
    terrains.dedup();
    for terrain in terrains {
        let spots: Vec<[f32; 2]> = bases
            .iter()
            .filter(|(on, _)| *on == terrain)
            .map(|(_, at)| [at.x, at.z])
            .collect();
        for line in ground_outline(world, terrain, &spots) {
            if let Some(line) = screen.line(line.0, line.1) {
                painter.line_segment(line, glow);
                painter.line_segment(line, stroke);
            }
        }
    }
}

/// How far the outline round many selected plants stands out from the
/// outermost of them, in world units.
const OUTLINE_MARGIN: f32 = 2.5;

/// The outline on `terrain`'s ground round the world X, Z `spots`, a
/// little outside them, as short pieces that follow the ground.
fn ground_outline(world: &World, terrain: InstanceId, spots: &[[f32; 2]]) -> Vec<(Vec3, Vec3)> {
    let (Some(placement), Some(data)) = (
        world.get(terrain).and_then(axcenity_terrain::Placement::of),
        world.terrain(terrain),
    ) else {
        return Vec::new();
    };
    let hull = convex_hull(spots.to_vec());
    if hull.is_empty() {
        return Vec::new();
    }
    let middle = hull
        .iter()
        .fold([0.0, 0.0], |sum, p| [sum[0] + p[0], sum[1] + p[1]]);
    let middle = [middle[0] / hull.len() as f32, middle[1] / hull.len() as f32];
    // Each corner pushed out from the middle (a lone plant or a row gets
    // a ring or a band round it from the corners' own offsets).
    let corners: Vec<[f32; 2]> = if hull.len() < 3 {
        let [x, z] = middle;
        (0..12)
            .map(|i| {
                let turn = i as f32 / 12.0 * std::f32::consts::TAU;
                let reach = hull
                    .iter()
                    .map(|p| ((p[0] - x).powi(2) + (p[1] - z).powi(2)).sqrt())
                    .fold(0.0, f32::max)
                    + OUTLINE_MARGIN;
                [x + reach * turn.cos(), z + reach * turn.sin()]
            })
            .collect()
    } else {
        hull.iter()
            .map(|p| {
                let (dx, dz) = (p[0] - middle[0], p[1] - middle[1]);
                let length = (dx * dx + dz * dz).sqrt().max(1e-3);
                [
                    p[0] + dx / length * OUTLINE_MARGIN,
                    p[1] + dz / length * OUTLINE_MARGIN,
                ]
            })
            .collect()
    };
    let ground = |x: f32, z: f32| {
        placement
            .ground_y(data, x, z)
            .map(|y| Vec3::new(x, y + 0.15, z))
    };
    let mut lines = Vec::new();
    for (i, a) in corners.iter().enumerate() {
        let b = corners[(i + 1) % corners.len()];
        let length = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        let steps = (length / 1.5).ceil().max(1.0) as usize;
        let mut last = ground(a[0], a[1]);
        for step in 1..=steps {
            let t = step as f32 / steps as f32;
            let next = ground(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t);
            if let (Some(from), Some(to)) = (last, next) {
                lines.push((from, to));
            }
            last = next;
        }
    }
    lines
}

/// The convex hull of `points`, going round (Andrew's monotone chain).
fn convex_hull(mut points: Vec<[f32; 2]>) -> Vec<[f32; 2]> {
    points.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    points.dedup();
    if points.len() < 3 {
        return points;
    }
    let cross = |o: [f32; 2], a: [f32; 2], b: [f32; 2]| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let mut hull: Vec<[f32; 2]> = Vec::with_capacity(points.len() * 2);
    for pass in 0..2 {
        let start = hull.len();
        let ordered: Box<dyn Iterator<Item = &[f32; 2]>> = if pass == 0 {
            Box::new(points.iter())
        } else {
            Box::new(points.iter().rev())
        };
        for &point in ordered {
            while hull.len() >= start + 2
                && cross(hull[hull.len() - 2], hull[hull.len() - 1], point) <= 0.0
            {
                hull.pop();
            }
            hull.push(point);
        }
        hull.pop();
    }
    hull
}

/// Whether `a` and `b` are the same plant: on the same terrain, of the
/// same source, on the same sample, both painted or both generated.
pub fn same_plant(a: &PlantRef, b: &PlantRef) -> bool {
    a.terrain == b.terrain
        && a.painted == b.painted
        && a.instance.source == b.instance.source
        && a.instance.x.to_bits() == b.instance.x.to_bits()
        && a.instance.z.to_bits() == b.instance.z.to_bits()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hull_goes_round_the_outer_points_only() {
        let points = vec![
            [0.0, 0.0],
            [4.0, 0.0],
            [4.0, 4.0],
            [0.0, 4.0],
            [2.0, 2.0],
            [1.0, 3.0],
            [4.0, 2.0],
        ];
        let hull = convex_hull(points);
        assert_eq!(hull.len(), 4, "{hull:?}");
        for corner in [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]] {
            assert!(hull.contains(&corner));
        }
        assert_eq!(convex_hull(vec![[1.0, 1.0]]), vec![[1.0, 1.0]]);
    }
}
