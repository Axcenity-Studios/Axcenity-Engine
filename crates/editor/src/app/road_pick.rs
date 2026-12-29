//! Alt+click with the Draw Road tool (shared building-tool rule 17, the
//! eyedropper in every tool): the road under the mouse becomes what's drawn
//! next, its kind and the Roads panel's options, as the panel's copy of a
//! selected road's options does (`road_kinds.rs` `copy_road_options`).

use axcenity_core::{ClassName, InstanceId};
use axcenity_locale::{tr, tr_args};
use axcenity_render::glam::{Vec2, Vec3};

use super::EditorApp;

/// Units between the points of a road's line when looking for the one
/// under the mouse.
const PICK_SPACING: f32 = 2.0;

impl EditorApp {
    /// Alt+click at `at` (in the world) with the Draw Road tool.
    pub(super) fn pick_road_kind(&mut self, at: Vec3) {
        let Some(road) = self.road_at(at) else {
            self.output.info(tr(
                "No road there to pick up. Alt+click on a road to draw more like it.",
            ));
            return;
        };
        if let Some(name) = self.copy_road_options(road) {
            self.output.info(tr_args(
                "Picked up {road}: the next road you draw is like it.",
                &[("road", &name)],
            ));
        }
    }

    /// The road (its TerrainPath) whose surface `at` is on, the nearest
    /// one's middle where roads overlap.
    pub(super) fn road_at(&self, at: Vec3) -> Option<InstanceId> {
        let at = Vec2::new(at.x, at.z);
        self.world
            .all_below(self.world.workspace(), |class| {
                class == ClassName::TerrainPath
            })
            .into_iter()
            .filter_map(|path| {
                let half = axcenity_procedural::PathSettings::of(self.world.get(path)?)?.span();
                let line = axcenity_procedural::paths::road_line(&self.world, path, PICK_SPACING)?;
                let distance = line
                    .windows(2)
                    .map(|pair| {
                        let a = Vec2::new(pair[0].x, pair[0].z);
                        let b = Vec2::new(pair[1].x, pair[1].z);
                        distance_to_segment(at, a, b)
                    })
                    .fold(f32::INFINITY, f32::min);
                (distance <= half).then_some((distance, path))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, path)| path)
    }
}

/// How far `point` is from the segment `a` to `b`.
fn distance_to_segment(point: Vec2, a: Vec2, b: Vec2) -> f32 {
    let along = b - a;
    let length = along.length_squared();
    let t = if length > 0.0 {
        ((point - a).dot(along) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    point.distance(a + along * t)
}
