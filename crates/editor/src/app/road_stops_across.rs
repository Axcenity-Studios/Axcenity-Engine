//! Before the click, the Draw Road tool's card says when the next leg of
//! a street would cross a track where trains stopped at a station stand
//! (`procedural::rail_crossings::trains_stop_across`), and Ctrl+M places
//! the point so the crossing is clear of them. It is never refused: some
//! real places are like that. Once drawn, the street selected has a "Move
//! it clear" button at the crossing that does the same to its stretch
//! there, as one undo step.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use axcenity_core::{ClassName, InstanceId};
use axcenity_procedural::{PathPreset, PathSettings};
use axcenity_render::glam::{Vec2, Vec3};

use super::*;

impl EditorApp {
    /// Works out [`crate::viewport::road::RoadToolInput::stops_across`]
    /// for the leg to the mouse, again only when the leg (to a
    /// centimetre), the road's settings or the world changed: finding
    /// the railways' lines takes a while in a town.
    pub(in crate::app) fn update_stops_across(&mut self) {
        let Some(preset) = self.road_tool.filter(|_| self.hedge_tool.is_none()) else {
            self.viewport.road_tool.stops_across = None;
            return;
        };
        let line = self.viewport.road_tool.would_lay(&self.world);
        let placed = self.viewport.road_tool.points.len();
        if line.len() < 2 || placed == 0 {
            self.viewport.road_tool.stops_across = None;
            return;
        }
        let leg = &line[placed - 1..];
        let mut hasher = DefaultHasher::new();
        for point in leg {
            (point * 100.0)
                .round()
                .to_array()
                .map(f32::to_bits)
                .hash(&mut hasher);
        }
        format!("{preset:?}{:?}", self.road_options).hash(&mut hasher);
        self.world.revision_version().hash(&mut hasher);
        let key = hasher.finish();
        if self.viewport.road_tool.stops_key == key {
            return;
        }
        self.viewport.road_tool.stops_key = key;
        self.viewport.road_tool.stops_across =
            self.new_road_settings(preset).and_then(|settings| {
                axcenity_procedural::rail_crossings::trains_stop_across(
                    &self.world,
                    leg,
                    &settings,
                    None,
                )
            });
    }

    /// The settings a road of `preset` drawn now would have.
    fn new_road_settings(&self, preset: PathPreset) -> Option<PathSettings> {
        let mut apart = axcenity_core::World::new();
        let path = apart.create(ClassName::TerrainPath).ok()?;
        for (name, value) in self.new_road_properties(preset) {
            let _ = apart.set_property(path, name, value);
        }
        PathSettings::of(apart.get(path)?)
    }
}

/// "Move it clear" on the street selected: where it stands (the
/// crossing), the point it moves and where to.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ClearOffer {
    pub at: Vec3,
    pub point: InstanceId,
    pub to: Vec3,
}

impl EditorApp {
    /// The "Move it clear" offer on the street selected, when it crosses a
    /// track where trains stopped at a station would stand: worked out
    /// again only when the selection or the world changed. Not while
    /// drawing or dragging.
    pub(in crate::app) fn stops_clear_offer(&mut self) -> Option<ClearOffer> {
        if self.playing() || self.road_tool.is_some() || self.road_drag.is_some() {
            return None;
        }
        let path = super::roads::road_of(&self.world, self.selected?)?;
        let mut hasher = DefaultHasher::new();
        path.hash(&mut hasher);
        self.world.revision_version().hash(&mut hasher);
        let key = hasher.finish();
        if let Some((cached, offer)) = &self.stops_clear
            && *cached == key
        {
            return offer.clone();
        }
        let offer = clear_offer(&self.world, path);
        self.stops_clear = Some((key, offer.clone()));
        offer
    }

    /// "Move it clear" pressed: the offer's point moved there as a drag
    /// would move it, with its ground, as one undo step.
    pub(in crate::app) fn move_clear_of_stopped_trains(&mut self) {
        let Some(offer) = self.stops_clear_offer() else {
            return;
        };
        self.start_road_drag(offer.point);
        self.move_spline_point(offer.point, offer.to);
        self.end_road_drag(offer.point);
        self.select_from_viewport(Some(
            super::roads::road_of(&self.world, offer.point).unwrap_or(offer.point),
        ));
    }
}

/// Where the street `path` crosses a track under stopped trains, and the
/// point of that stretch to turn about the other for it to cross clear:
/// a free end of the street if the stretch has one, else its later point.
fn clear_offer(world: &axcenity_core::World, path: InstanceId) -> Option<ClearOffer> {
    let settings = PathSettings::of(world.get(path)?)?;
    let spline = world.get(path)?.parent()?;
    let points: Vec<(InstanceId, Vec3)> = crate::splines::points(world, spline)
        .into_iter()
        .filter_map(|point| {
            let at = world.get(point)?.property("Position")?.as_vector3()?;
            Some((point, Vec3::new(at.x, at.y, at.z)))
        })
        .collect();
    let line: Vec<Vec3> = points.iter().map(|&(_, at)| at).collect();
    let across =
        axcenity_procedural::rail_crossings::trains_stop_across(world, &line, &settings, None)?;
    let by = across.clear_by?;
    let flat = |p: Vec3| Vec2::new(p.x, p.z);
    // The stretch it crosses on: the one nearest the crossing.
    let stretch = (0..points.len().saturating_sub(1)).min_by(|&a, &b| {
        let near = |i: usize| {
            let (from, to) = (flat(points[i].1), flat(points[i + 1].1));
            let along =
                (flat(across.at) - from).dot(to - from) / (to - from).length_squared().max(1e-6);
            flat(across.at).distance(from + (to - from) * along.clamp(0.0, 1.0))
        };
        near(a).total_cmp(&near(b))
    })?;
    let (pivot, moving) = if stretch == 0 && points.len() > 2 {
        (points[1], points[0])
    } else {
        (points[stretch], points[stretch + 1])
    };
    let to = crate::viewport::road::turned_clear(pivot.1, moving.1, across.at + by)?;
    Some(ClearOffer {
        at: across.at,
        point: moving.0,
        to,
    })
}

#[cfg(test)]
#[path = "road_stops_across_tests.rs"]
mod tests;
