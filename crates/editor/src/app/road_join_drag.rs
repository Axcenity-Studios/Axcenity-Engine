//! Joining two roads by dragging one's end onto the other's (Paul
//! 2026-12-30: "connect two existing points together"). While a road's
//! end point is dragged, the ends of the roads it can be made one with
//! ([`roads::joinable`]) show as rings in the Scene view and the point
//! snaps onto one near the mouse (`viewport/input.rs`); let go there, and
//! the other road's points carry this one on, one step with the move
//! ([`EditorApp::end_road_drag`]). The gap button "Join these two roads"
//! does the same for ends left apart, as tracks have.

use axcenity_core::{InstanceId, Value, World};
use axcenity_render::glam::Vec3;

use super::EditorApp;
use super::roads;

/// How near (units, from above) a dragged end must be to another road's
/// end to join it on let go: the snap puts it right on it.
const ON_END_WITHIN: f32 = 0.05;

/// Whether `point` is the first or last point of the open road `path`.
fn is_end(world: &World, path: InstanceId, point: InstanceId) -> bool {
    roads::open_ends(world, path)
        .is_some_and(|(kept, ..)| kept.first() == Some(&point) || kept.last() == Some(&point))
}

fn position(world: &World, point: InstanceId) -> Option<Vec3> {
    let at = world.get(point)?.property("Position")?.as_vector3()?;
    Some(Vec3::new(at.x, at.y, at.z))
}

/// Each open end of a road, not `path`, that `path` can be made one with:
/// the road and where its end is.
fn ends_to_join(world: &World, path: InstanceId) -> Vec<(InstanceId, Vec3)> {
    world
        .all_below(world.workspace(), |class| {
            class == axcenity_core::ClassName::TerrainPath
        })
        .into_iter()
        .filter(|&other| other != path && roads::road_of_a_spline(world, other))
        .filter(|&other| roads::joinable(world, path, other))
        .filter_map(|other| Some((other, roads::open_ends(world, other)?)))
        .flat_map(|(other, (_, first, last))| [(other, first), (other, last)])
        .collect()
}

impl EditorApp {
    /// The road whose end point is being dragged, if one is.
    fn dragged_end(&self) -> Option<(InstanceId, InstanceId)> {
        let point = self.road_drag.as_ref()?.point;
        let path = roads::road_of(&self.world, point)?;
        is_end(&self.world, path, point).then_some((path, point))
    }

    /// Where the dragged road end could join another road, for the Scene
    /// view's rings and snap: none unless a road's end is being dragged.
    pub(super) fn road_join_ends(&self) -> Vec<Vec3> {
        let Some((path, _)) = self.dragged_end() else {
            return Vec::new();
        };
        ends_to_join(&self.world, path)
            .into_iter()
            .map(|(_, at)| at)
            .collect()
    }

    /// The road whose end the dragged end `point` of `path` sits on (from
    /// above), to join on let go.
    fn end_sat_on(&self, path: InstanceId, point: InstanceId) -> Option<InstanceId> {
        if !is_end(&self.world, path, point) {
            return None;
        }
        let at = position(&self.world, point)?;
        ends_to_join(&self.world, path)
            .into_iter()
            .find(|(_, end)| {
                axcenity_render::glam::Vec2::new(end.x - at.x, end.z - at.z).length()
                    <= ON_END_WITHIN
            })
            .map(|(other, _)| other)
    }

    /// The name of the road the dragged end sits on, for the words beside
    /// it ("Let go to join Street 2").
    pub(super) fn road_end_joining(&self) -> Option<String> {
        let (path, point) = self.dragged_end()?;
        let other = self.end_sat_on(path, point)?;
        let spline = self.world.get(other)?.parent()?;
        Some(self.world.get(spline)?.name().to_owned())
    }

    /// Whether `to` is on another road's end that the dragged end can
    /// join (from above): it goes right there, not onto the ground.
    pub(super) fn dragged_onto_an_end(&self, to: Vec3) -> bool {
        let Some((path, _)) = self.dragged_end() else {
            return false;
        };
        ends_to_join(&self.world, path).into_iter().any(|(_, end)| {
            axcenity_render::glam::Vec2::new(end.x - to.x, end.z - to.z).length() <= ON_END_WITHIN
        })
    }

    /// The dragged end `point` of `path` was let go on another road's
    /// end: that road's points carry `path` on and its Spline goes (its
    /// ground stays; `path` lays it again with the rest of the move).
    /// Returns the other road's name when it joined.
    pub(super) fn join_at_let_go(&mut self, path: InstanceId, point: InstanceId) -> Option<String> {
        let other = self.end_sat_on(path, point)?;
        let at = position(&self.world, point)?;
        let run = roads::run_at_end(&self.world, path, at)?;
        let other_run = roads::run_at_end(&self.world, other, at)?;
        let spline = self.world.get(path)?.parent()?;
        let name = self
            .world
            .get(other)
            .and_then(|o| o.parent())
            .and_then(|s| self.world.get(s))
            .map(|s| s.name().to_owned())
            .unwrap_or_default();
        // Exactly on it, so the joint is one point.
        if let Some(theirs) = other_run
            .kept
            .get(if other_run.at_start {
                0
            } else {
                other_run.kept.len() - 1
            })
            .and_then(|&end| position(&self.world, end))
        {
            let _ = self.world.set_property(
                point,
                "Position",
                Value::Vector3(axcenity_core::Vector3::new(theirs.x, theirs.y, theirs.z)),
            );
        }
        self.take_in(spline, run.at_start, other, &other_run);
        Some(name)
    }
}
