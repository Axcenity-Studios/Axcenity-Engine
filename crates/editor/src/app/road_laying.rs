//! Roads laid in the background (`Generators::lay_in_background`): a click
//! or a let go that changes a road returns at once, and the road's pieces
//! are made on a thread of their own. Meanwhile its old pieces stay and
//! its outline shows where it's going (`viewport.roads_being_made`, drawn
//! as a dragged road's outline is). Play and saving wait for them first
//! ([`EditorApp::finish_roads`]), so what's played or saved has every road as
//! its settings say. The ground a let go road point's road leaves is put
//! back on a thread of its own too (`road_ground::GroundJob`); its roads
//! are made once it's in.

use std::time::Duration;

use axcenity_core::InstanceId;
use axcenity_procedural::paths::PathSettings;
use axcenity_render::glam::Vec3;

use super::EditorApp;
use crate::viewport::road::{BeingMade, Reshaping};

/// How often the Scene view looks again for a road that's been made.
const LOOK_AGAIN: Duration = Duration::from_millis(30);
/// The outline's points are this far apart.
const SPACING: f32 = 2.0;

impl EditorApp {
    /// Whether roads are made on threads of their own: always, but in
    /// tests only those that ask (`lay_roads_in_tests`), which check what
    /// a frame made.
    pub(super) fn roads_in_background(&self) -> bool {
        !cfg!(test) || self.lay_roads_in_tests
    }

    /// Waits for every road being made, so what's played or saved has
    /// them all as their settings say (a road that can't be made keeps the
    /// pieces it had, and Output says why).
    pub(super) fn finish_roads(&mut self) {
        if self.playing() {
            return;
        }
        // The ground a let go road left first, then the roads on it.
        if self.ground_job.is_some() {
            self.finish_ground(true);
            self.generate_frame();
        }
        if self.generators.roads_being_made().is_empty() {
            return;
        }
        let generators = &mut self.generators;
        let assets = &self.assets;
        let problems = self
            .world
            .unrecorded(|world| generators.finish_roads(world, assets));
        for problem in problems {
            self.output.warning(problem);
        }
        self.viewport.roads_being_made.clear();
    }

    /// The outlines of the roads being made now, for the Scene view, and
    /// how soon to look again while there are any.
    pub(super) fn update_roads_being_made(&mut self) -> Option<Duration> {
        let making = if self.playing() {
            Vec::new()
        } else {
            let mut making = self.generators.roads_being_made();
            making.extend(self.roads_with_ground_coming());
            making.sort();
            making.dedup();
            making
        };
        let mut was = std::mem::take(&mut self.viewport.roads_being_made);
        let world = &self.world;
        self.viewport.roads_being_made = making
            .into_iter()
            .filter_map(|path| {
                let points = spline_points(world, path);
                if let Some(i) = was
                    .iter()
                    .position(|b| b.path == path && b.points == points)
                {
                    return Some(was.swap_remove(i));
                }
                let half = PathSettings::of(world.get(path)?)?.span();
                // Along its Spline's curve, as its points are: the line it's
                // laid on (`paths::road_line`) reads the ground all along
                // it, which took a frame half a second in a town.
                let spline = world.get(path)?.parent()?;
                let line: Vec<Vec3> = axcenity_core::spline::SplineCurve::of(world, spline)?
                    .polyline(SPACING)
                    .into_iter()
                    .map(|p| Vec3::new(p.x, p.y, p.z))
                    .collect();
                let point = *line.first()?;
                Some(BeingMade {
                    path,
                    points,
                    outline: Reshaping {
                        line,
                        half,
                        point,
                        blocked: None,
                    },
                })
            })
            .collect();
        (!self.viewport.roads_being_made.is_empty()).then_some(LOOK_AGAIN)
    }
}

/// Where the points of the Spline the road `path` is in are.
fn spline_points(world: &axcenity_core::World, path: InstanceId) -> Vec<Vec3> {
    let Some(spline) = world.get(path).and_then(|p| p.parent()) else {
        return Vec::new();
    };
    crate::splines::points(world, spline)
        .into_iter()
        .filter_map(|point| {
            let p = world.get(point)?.property("Position")?.as_vector3()?;
            Some(Vec3::new(p.x, p.y, p.z))
        })
        .collect()
}
