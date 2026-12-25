//! Reshaping a road by dragging one of its points keeps to what can be
//! built (Paul, 2026-12-25: "The road tools should have strict adherence
//! and not make crazy or invalid shapes"). While the point is dragged the
//! road's strip shows as it will be built, blue, or red with the reason
//! (`viewport/road.rs` `Reshaping`), by the shape check every road tool
//! shares (`procedural::road_shape`), and the climb of the legs either
//! side of the point, as the Draw Road tool limits each leg's. Let go while
//! red, the point goes back where it was (`road_ground.rs` `end_road_drag`).

use axcenity_procedural::paths::PathSettings;
use axcenity_procedural::road_shape::{self, OtherRoad, ShapeLimits};
use axcenity_render::glam::Vec3;

use super::*;
use crate::viewport::road::{self, Blocked, Reshaping};

/// Units apart the line is read at while dragging.
const SPACING: f32 = 1.0;

/// What a road being reshaped must keep to, read once as its point is
/// pressed: its own limits and the other roads' lines, which the drag
/// doesn't change.
pub(super) struct ReshapeCheck {
    path: InstanceId,
    limits: ShapeLimits,
    others: Vec<(Vec<Vec3>, f32)>,
}

impl ReshapeCheck {
    /// The check for the road `path`, among the other roads in `world`.
    pub(super) fn of(world: &World, path: InstanceId) -> Option<Self> {
        let instance = world.get(path)?;
        let settings = PathSettings::of(instance)?;
        let steepest = axcenity_procedural::PathPreset::of(instance)
            .map_or(f32::INFINITY, super::road_panel::steepest);
        let others = world
            .all_below(world.workspace(), |class| class == ClassName::TerrainPath)
            .into_iter()
            .filter(|&other| other != path)
            .filter_map(|other| {
                let half = PathSettings::of(world.get(other)?)?.span();
                let line = axcenity_procedural::paths::road_line(world, other, SPACING * 2.0)?;
                Some((line, half))
            })
            .collect();
        Some(Self {
            path,
            limits: ShapeLimits {
                steepest,
                half: settings.span(),
            },
            others,
        })
    }

    /// Why the road as `world` has it now can't be built, by the shared
    /// shape check, if it can't (its climb is left to its legs' checks).
    pub(super) fn problem(&self, world: &World) -> Option<Blocked> {
        let line = axcenity_procedural::paths::road_line(world, self.path, SPACING)?;
        let others: Vec<OtherRoad> = self
            .others
            .iter()
            .map(|(line, half)| OtherRoad { line, half: *half })
            .collect();
        road_shape::check(&line, &self.limits, &others)
            .into_iter()
            .find(|problem| !matches!(problem.reason, road_shape::ShapeReason::Steep { .. }))
            .map(|problem| Blocked::of_shape(problem.reason))
    }

    /// The road as `world` has it now, with `point` (one of its Spline's
    /// points) where it's been dragged: its line and why it can't be
    /// built so, if it can't.
    pub(super) fn reshaping(&self, world: &World, point: InstanceId) -> Option<Reshaping> {
        let line = axcenity_procedural::paths::road_line(world, self.path, SPACING)?;
        let at = |id: InstanceId| {
            let p = world.get(id)?.property("Position")?.as_vector3()?;
            Some(Vec3::new(p.x, p.y, p.z))
        };
        let here = at(point)?;
        let others: Vec<OtherRoad> = self
            .others
            .iter()
            .map(|(line, half)| OtherRoad { line, half: *half })
            .collect();
        // The legs either side climb no more than its kind allows, as
        // the Draw Road tool's legs; the rest by the shared check, which
        // reads the line's own climb too finely for ground with bumps.
        let spline = crate::splines::spline_of(world, point)?;
        let points = crate::splines::points(world, spline);
        let index = points.iter().position(|&p| p == point)?;
        let neighbours = [index.checked_sub(1), Some(index + 1)];
        let steep = neighbours
            .into_iter()
            .flatten()
            .filter_map(|i| at(*points.get(i)?))
            .map(|other| road::slope(here, other))
            .find(|slope| slope.abs() > self.limits.steepest + 1e-4)
            .map(|slope| Blocked::Steep {
                slope,
                most: self.limits.steepest,
            });
        let blocked = steep.or_else(|| {
            road_shape::check(&line, &self.limits, &others)
                .into_iter()
                .find(|problem| !matches!(problem.reason, road_shape::ShapeReason::Steep { .. }))
                .map(|problem| Blocked::of_shape(problem.reason))
        });
        Some(Reshaping {
            line,
            half: self.limits.half,
            point: here,
            blocked,
        })
    }
}
