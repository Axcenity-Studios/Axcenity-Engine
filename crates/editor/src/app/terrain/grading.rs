//! The Grade tool in the viewport (`terrain::grade`): click where a ramp
//! starts and where it ends (or a pad's two corners), or drag from one to
//! the other. Until the second point, a blue outline shows what will be
//! made, its sides' reach dashed, with the earth it moves by the cursor;
//! red when it can't be made. One undo step each; the tool stays armed.

use axcenity_terrain::grade::{self, Footprint, Grade, GradePlan, Sides};

use super::*;
use crate::terrain_studio::{GradeShape, GradeTool, TerrainStudio};
use crate::viewport::TerrainGhost;

/// A press let go this far (units, seen from above) from where it went
/// down is a drag from one point to the other; nearer, it's a click.
const DRAG_APART: f32 = 2.0;
/// The shortest ramp or narrowest pad side, in units.
const SMALLEST: f32 = 1.0;

/// What the Grade tool is waiting for and showing, kept between frames.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::app) struct GradeView {
    /// The ground under the mouse.
    pub hover: Option<Vec3>,
    /// The first point was put down by the press under way, so letting go
    /// far from it finishes a drag.
    pub pressed_start: bool,
    /// What the preview was worked out from, and the preview.
    pub key: String,
    pub ghost: Option<TerrainGhost>,
}

impl GradeView {
    /// The preview to draw while `studio`'s Grade tool has its first point
    /// down. (Takes the studio rather than the app, so the viewport can
    /// borrow both fields while the app is borrowed elsewhere.)
    pub(in crate::app) fn shown(&self, studio: &TerrainStudio) -> Option<&TerrainGhost> {
        (studio.tool == Some(TerrainTool::Grade) && studio.grade.start.is_some())
            .then_some(self.ghost.as_ref())
            .flatten()
    }
}

impl GradeTool {
    /// The grade from the first point to `end` (world, on the ground), or
    /// why there's none.
    pub(super) fn grade_to(&self, end: Vec3) -> Result<Grade, &'static str> {
        let start = self.start.ok_or("")?;
        let sides = Sides {
            side_slope: self.side_slope,
            earthwork: self.earthwork,
            ..Sides::default()
        };
        let footprint = match self.shape {
            GradeShape::Ramp => {
                if Vec2::new(end.x - start.x, end.z - start.z).length() < SMALLEST {
                    return Err("Too short: move further from the first point");
                }
                Footprint::ramp(start, end, self.width.max(SMALLEST))
            }
            GradeShape::Pad => {
                let (a, b) = (Vec2::new(start.x, start.z), Vec2::new(end.x, end.z));
                let size = (a - b).abs();
                if size.x < SMALLEST || size.y < SMALLEST {
                    return Err("Too narrow: drag the corner further out");
                }
                // Halfway between the corners' ground: on a slope that's
                // the middle's, so it digs about as much as it builds up.
                let height = if self.pad_from_click {
                    (start.y + end.y) / 2.0
                } else {
                    self.pad_height
                };
                Footprint::rectangle(a, b, height)
            }
        };
        Ok(Grade { footprint, sides })
    }
}

/// `units` as a label shows it: to a tenth of the length unit shown (a
/// whole millimetre), not the 3 decimals a box keeps.
pub(in crate::app) fn length_label(units: f32) -> String {
    use axcenity_editor_kit::lengths;
    let per = lengths::shown().in_units();
    let tenths = if lengths::shown() == axcenity_core::units::LengthUnit::Millimetres {
        1.0
    } else {
        10.0
    };
    lengths::text((f64::from(units) / per * tenths).round() / tenths * per)
}

/// `cubic_units` of earth as a label shows it: whole cubic units of the
/// length unit shown, or tenths below 10.
pub(super) fn volume_label(cubic_units: f32) -> String {
    use axcenity_core::units::LengthUnit;
    use axcenity_editor_kit::lengths;
    // Volumes are in the unit `volume_text` writes: m³ for any metric
    // length.
    let per = match lengths::shown() {
        LengthUnit::Units => 1.0,
        LengthUnit::Inches => LengthUnit::Inches.in_units(),
        LengthUnit::Feet | LengthUnit::FeetAndInches => LengthUnit::Feet.in_units(),
        _ => LengthUnit::Metres.in_units(),
    }
    .powi(3);
    let shown = f64::from(cubic_units) / per;
    let shown = if shown >= 10.0 {
        shown.round()
    } else {
        (shown * 10.0).round() / 10.0
    };
    lengths::volume_text(shown * per)
}

/// The outline of `footprint` at its design heights, `out` units past it
/// (and on the ground there, when `ground` says so), as a closed line.
fn outline(
    footprint: &Footprint,
    out: f32,
    ground: &dyn Fn(f32, f32) -> Option<f32>,
    on_ground: bool,
) -> Vec<Vec3> {
    let lift = 0.08;
    let place = |x: f32, z: f32, y: f32| {
        let y = if on_ground {
            ground(x, z).unwrap_or(y)
        } else {
            y
        };
        Vec3::new(x, y + lift, z)
    };
    let mut points = Vec::new();
    match footprint {
        Footprint::Strip { line, width } if line.len() >= 2 => {
            let (a, b) = (line[0], line[line.len() - 1]);
            let along = Vec2::new(b.x - a.x, b.z - a.z).normalize_or_zero();
            let across = Vec2::new(-along.y, along.x) * (width / 2.0 + out);
            let back = along * out;
            // Along each long side in steps, so it drapes over the ground.
            let steps = 24;
            for (from, to, side) in [(a, b, 1.0), (b, a, -1.0)] {
                for i in 0..=steps {
                    let t = i as f32 / steps as f32;
                    let p = from.lerp(to, t);
                    let end = if i == 0 {
                        -back * side
                    } else if i == steps {
                        back * side
                    } else {
                        Vec2::ZERO
                    };
                    let flat = Vec2::new(p.x, p.z) + across * side + end;
                    points.push(place(flat.x, flat.y, p.y));
                }
            }
        }
        Footprint::Boxes { boxes, height } if !boxes.is_empty() => {
            let (min, max) = (boxes[0].0 - out, boxes[0].1 + out);
            let corners = [
                Vec2::new(min.x, min.y),
                Vec2::new(max.x, min.y),
                Vec2::new(max.x, max.y),
                Vec2::new(min.x, max.y),
            ];
            let steps = 12;
            for i in 0..4 {
                let (from, to) = (corners[i], corners[(i + 1) % 4]);
                for s in 0..steps {
                    let p = from.lerp(to, s as f32 / steps as f32);
                    points.push(place(p.x, p.y, *height));
                }
            }
        }
        _ => {}
    }
    if let Some(&first) = points.first() {
        points.push(first);
    }
    points
}

impl EditorApp {
    /// The mouse over the terrain while the Grade tool is held: hover
    /// updates the preview, the first press puts the first point down, and
    /// the second press (or letting go of a drag) makes it.
    pub(super) fn grade_pointer(&mut self, terrain: InstanceId, pointer: TerrainPointer) {
        self.grade_view.hover = pointer.point;
        if pointer.pressed
            && let Some(point) = pointer.point
        {
            if self.terrain.grade.start.is_none() {
                self.terrain.grade.start = Some(point);
                self.grade_view.pressed_start = true;
            } else {
                self.finish_grade(terrain, point);
            }
        } else if pointer.released {
            let dragged = self.grade_view.pressed_start
                && pointer
                    .point
                    .zip(self.terrain.grade.start)
                    .is_some_and(|(end, start)| {
                        Vec2::new(end.x - start.x, end.z - start.z).length() > DRAG_APART
                    });
            self.grade_view.pressed_start = false;
            if dragged && let Some(point) = pointer.point {
                self.finish_grade(terrain, point);
            }
        }
        self.refresh_grade_ghost(terrain);
    }

    /// Makes the grade from the first point to `end` as one undo step, and
    /// waits for the next first point.
    fn finish_grade(&mut self, terrain: InstanceId, end: Vec3) {
        self.grade_view.pressed_start = false;
        let grade = match self.terrain.grade.grade_to(end) {
            Ok(grade) => grade,
            Err(why) => {
                if !why.is_empty() {
                    self.output.warning(why);
                }
                return;
            }
        };
        self.terrain.grade.start = None;
        let Some(placement) = self.world.get(terrain).and_then(Placement::of) else {
            return;
        };
        let Some(data) = self.world.terrain(terrain) else {
            return;
        };
        let planned = grade::plan(data, &placement, &grade);
        if !planned.any() {
            self.output
                .info("The ground is already like that, so nothing changed.");
            return;
        }
        let mut recorder = EditRecorder::new();
        recorder.before_change(data, planned.rect);
        let Some(data) = self.world.terrain_mut(terrain) else {
            return;
        };
        grade::write(data, &planned);
        let label = match self.terrain.grade.shape {
            GradeShape::Ramp => "Grade Ramp",
            GradeShape::Pad => "Grade Level Pad",
        };
        let Some(edit) = self
            .world
            .terrain(terrain)
            .and_then(|data| recorder.finish(data))
        else {
            return;
        };
        let fields = history::snapshot(&self.world, terrain);
        self.history.record_terrain(
            &mut self.world,
            terrain,
            label.to_owned(),
            TerrainChange::Stroke(edit),
            fields.clone(),
            fields,
        );
        self.output.info(format!(
            "{label}: {} dug, {} built up.",
            volume_label(planned.cut),
            volume_label(planned.fill),
        ));
        self.grade_view.key.clear();
    }

    /// Lets go of the first point. True if there was one (so Esc did
    /// something).
    pub(super) fn cancel_grade(&mut self) -> bool {
        self.grade_view.pressed_start = false;
        self.grade_view.ghost = None;
        self.grade_view.key.clear();
        self.terrain.grade.start.take().is_some()
    }

    /// Works the preview out again if what it shows changed.
    fn refresh_grade_ghost(&mut self, terrain: InstanceId) {
        let tool = &self.terrain.grade;
        let (Some(start), Some(end)) = (tool.start, self.grade_view.hover) else {
            self.grade_view.ghost = None;
            self.grade_view.key.clear();
            return;
        };
        let Some(placement) = self.world.get(terrain).and_then(Placement::of) else {
            return;
        };
        let Some(data) = self.world.terrain(terrain).cloned() else {
            return;
        };
        let key = format!(
            "{start:?}{end:?}{:?}{}{}{:?}{}{}{}{}",
            tool.shape,
            tool.width,
            tool.side_slope,
            tool.earthwork,
            tool.pad_from_click,
            tool.pad_height,
            data.uid(),
            data.revision()
        );
        if key == self.grade_view.key {
            return;
        }
        self.grade_view.key = key;
        let ghost = grade_ghost(tool, &data, &placement, start, end);
        self.terrain.grade.earth = ghost.earth;
        self.grade_view.ghost = Some(ghost);
    }
}

/// The preview of `tool`'s grade from `start` to `end` on `data`.
pub(super) fn grade_ghost(
    tool: &GradeTool,
    data: &TerrainData,
    placement: &Placement,
    start: Vec3,
    end: Vec3,
) -> TerrainGhost {
    let ground = |x: f32, z: f32| placement.ground_y(data, x, z);
    let grade = match tool.grade_to(end) {
        Ok(grade) => grade,
        Err(why) => {
            return TerrainGhost {
                points: vec![start, end],
                label: why.to_owned(),
                fits: false,
                ..TerrainGhost::default()
            };
        }
    };
    let planned = grade::plan(data, placement, &grade);
    let reach = farthest_change(&grade, &planned, data, placement);
    let footprint = outline(&grade.footprint, 0.0, &ground, false);
    let size = match &grade.footprint {
        Footprint::Strip { .. } => {
            let run = Vec2::new(end.x - start.x, end.z - start.z).length();
            let rise = end.y - start.y;
            format!(
                "{} long, {:.0}% {}",
                length_label(run),
                (rise / run.max(1e-3) * 100.0).abs(),
                if rise >= 0.0 { "up" } else { "down" }
            )
        }
        _ => {
            let (a, b) = (Vec2::new(start.x, start.z), Vec2::new(end.x, end.z));
            let side = (a - b).abs();
            format!("{} by {}", length_label(side.x), length_label(side.y),)
        }
    };
    let (fits, label) = if planned.out_of_range > 0 {
        (
            false,
            format!("{size}: past the terrain's top or bottom, so it would stop there"),
        )
    } else {
        (
            true,
            format!(
                "{size} · sides {}",
                crate::terrain_studio::side_text(grade.sides.run()),
            ),
        )
    };
    TerrainGhost {
        reach: if reach > 0.5 {
            reach_line(&footprint, &planned, reach, data, placement)
        } else {
            Vec::new()
        },
        outline: footprint,
        points: vec![start, end],
        label,
        fits,
        earth: Some((planned.cut, planned.fill)),
        convex: true,
    }
}

/// Where the ground `planned` changes ends, out from the closed line
/// `around` (its footprint's outline), at most `reach` out: a ray from
/// each point of it, square to it, goes as far as the last changed sample
/// it crosses. So the dashed line is where the new slopes meet the land,
/// near on the side where the ground is already close to the design and
/// far where it isn't. On the ground, a little above it.
pub(in crate::app) fn reach_line(
    around: &[Vec3],
    planned: &GradePlan,
    reach: f32,
    data: &TerrainData,
    placement: &Placement,
) -> Vec<Vec3> {
    let rect = planned.rect;
    if around.len() < 4 || rect.is_empty() {
        return Vec::new();
    }
    let (size_x, _) = data.size();
    let mut changed = vec![false; rect.width() * rect.depth()];
    for &(index, _) in &planned.changes {
        let (x, z) = (index % size_x, index / size_x);
        changed[(z - rect.z0) * rect.width() + (x - rect.x0)] = true;
    }
    let is_changed = |at: Vec2| {
        let grid = placement.to_grid(data, at.x, at.y).round();
        if grid.x < 0.0 || grid.y < 0.0 {
            return false;
        }
        let (x, z) = (grid.x as usize, grid.y as usize);
        (rect.x0..rect.x1).contains(&x)
            && (rect.z0..rect.z1).contains(&z)
            && changed[(z - rect.z0) * rect.width() + (x - rect.x0)]
    };
    // The closed line without its repeated last point.
    let ring: Vec<Vec2> = around[..around.len() - 1]
        .iter()
        .map(|p| Vec2::new(p.x, p.z))
        .collect();
    let middle = ring.iter().copied().sum::<Vec2>() / ring.len() as f32;
    let step = (placement.cell_size(data).min_element() / 2.0).max(0.05);
    let count = ring.len();
    let out: Vec<(Vec2, f32)> = (0..count)
        .map(|i| {
            let (before, after) = (ring[(i + count - 1) % count], ring[(i + 1) % count]);
            let along = (after - before).normalize_or_zero();
            let mut normal = Vec2::new(-along.y, along.x);
            if normal.dot(ring[i] - middle) < 0.0 {
                normal = -normal;
            }
            let mut farthest = 0.0;
            let mut t = step;
            while t <= reach + step {
                if is_changed(ring[i] + normal * t) {
                    farthest = t;
                }
                t += step;
            }
            (normal, farthest)
        })
        .collect();
    // Eased a little round the ring, so one sample doesn't make a spike.
    let mut points: Vec<Vec3> = (0..count)
        .map(|i| {
            let d =
                (out[(i + count - 1) % count].1 + 2.0 * out[i].1 + out[(i + 1) % count].1) / 4.0;
            let at = ring[i] + out[i].0 * d;
            let y = placement.ground_y(data, at.x, at.y).unwrap_or(around[i].y);
            Vec3::new(at.x, y + 0.08, at.y)
        })
        .collect();
    if let Some(&first) = points.first() {
        points.push(first);
    }
    points
}

/// How far past its footprint `planned` changes the ground, at most.
fn farthest_change(
    grade: &Grade,
    planned: &GradePlan,
    data: &TerrainData,
    placement: &Placement,
) -> f32 {
    let (size_x, _) = data.size();
    planned
        .changes
        .iter()
        .filter_map(|&(index, _)| {
            let grid = Vec2::new((index % size_x) as f32, (index / size_x) as f32);
            let at = placement.to_world_xz(data, grid);
            grade.footprint.design(at).map(|(away, _)| away)
        })
        .fold(0.0, f32::max)
}

#[cfg(test)]
#[path = "grading_tests.rs"]
mod tests;
