//! TerrainPaths in the editor (procedural worlds PW4): Apply flattens and
//! paints the ground under a path (its Layer, and its ShoulderLayer out
//! over the falloff with a ragged edge) and takes painted foliage off it,
//! and Route lays its Spline's points over the terrain within its
//! MaxGrade. Each is one undo step. Scatter rules keep off a path by
//! themselves (`procedural::terrain_scatter`), so moving its points needs
//! nothing here.

use std::sync::Arc;

use axcenity_core::spline::SplineCurve;
use axcenity_core::{TerrainData, Value, Vector3};
use axcenity_procedural::paths::{PathSettings, spline_of};
use axcenity_terrain::Placement;

use super::*;

impl EditorApp {
    /// The TerrainPath `id`'s settings, its Spline and their names, or
    /// `None` (with a warning) when it's off or not in a Spline.
    fn terrain_path(&mut self, id: InstanceId) -> Option<(PathSettings, InstanceId, String)> {
        let instance = self.world.get(id)?;
        if instance.class() != ClassName::TerrainPath {
            return None;
        }
        let name = instance.name().to_owned();
        let Some(settings) = PathSettings::of(instance) else {
            self.output
                .warning(format!("{name} is switched off (Enabled)."));
            return None;
        };
        let Some(spline) = spline_of(&self.world, id) else {
            self.output.warning(format!(
                "{name} isn't in a Spline: put it in one, beside its road's Spline Mesh."
            ));
            return None;
        };
        Some((settings, spline, name))
    }

    /// The terrains in the Workspace, with where they are.
    pub(super) fn terrains(&self) -> Vec<(InstanceId, Placement)> {
        terrains_in(&self.world)
    }

    /// Apply to Terrain: every terrain under the TerrainPath `id`'s Spline
    /// flattened to its curve (with `Flatten`), painted with its `Layer`
    /// `Width` wide and its `ShoulderLayer` out over `Falloff` (the outer
    /// edge broken up by `EdgeNoise`), and cleared of painted foliage
    /// (with `ClearScatter`, thinning over `ClearFalloff`), as one undo
    /// step.
    pub(super) fn apply_terrain_path(&mut self, id: InstanceId) {
        if self.playing() {
            return;
        }
        let Some((settings, spline, name)) = self.terrain_path(id) else {
            return;
        };
        if SplineCurve::of(&self.world, spline).is_none() {
            self.output
                .warning(format!("{name}'s Spline has no points to apply along."));
            return;
        }
        let paints = !settings.layer.is_empty() || !settings.shoulder_layer.is_empty();
        if !settings.flatten && !paints && !settings.clear_scatter {
            self.output.warning(format!(
                "{name} has Flatten and Clear Scatter off and no Layer or Shoulder Layer, so \
                 there's nothing to apply."
            ));
            return;
        }
        let terrains = self.terrains();
        if terrains.is_empty() {
            self.output
                .error("Insert a Terrain first: Apply flattens and paints the ground.");
            return;
        }
        let before = self.world.clone();
        let changed = self.apply_path_to_terrains(id, &settings, &name);
        if !changed.any() {
            self.world = before;
            self.output.warning(if settings.flatten || paints {
                format!("{name} isn't over a Terrain, so nothing was changed.")
            } else {
                format!("{name} has no painted foliage on it to clear, so nothing was changed.")
            });
            return;
        }
        self.history
            .record_world(&mut self.world, format!("Apply {name}"), before);
        let cleared = match changed.foliage {
            0 => String::new(),
            1 => " and cleared 1 painted item off it".to_owned(),
            n => format!(" and cleared {n} painted items off it"),
        };
        self.output.info(format!(
            "Applied {name} to {} terrain samples, {} units wide{cleared}.",
            changed.samples, settings.width
        ));
    }

    /// Lays every road (each switched-on TerrainPath with something to
    /// apply) over the terrains again, as Apply does, with no undo step of
    /// its own: after a new landscape replaces the ground they were laid
    /// on. Returns how many were laid.
    pub(super) fn lay_roads_again(&mut self) -> usize {
        let paths = self.world.all_below(self.world.workspace(), |class| {
            class == ClassName::TerrainPath
        });
        let mut laid = 0;
        for id in paths {
            let Some(instance) = self.world.get(id) else {
                continue;
            };
            let name = instance.name().to_owned();
            let Some(settings) = PathSettings::of(instance) else {
                continue;
            };
            let paints = !settings.layer.is_empty() || !settings.shoulder_layer.is_empty();
            if !(settings.flatten || paints || settings.clear_scatter) {
                continue;
            }
            let Some(spline) = spline_of(&self.world, id) else {
                continue;
            };
            if SplineCurve::of(&self.world, spline).is_none() {
                continue;
            }
            if self.apply_path_to_terrains(id, &settings, &name).any() {
                laid += 1;
            }
        }
        laid
    }

    /// Route: the TerrainPath `id`'s Spline laid over the terrain from its
    /// first point to its last, no stretch steeper than `MaxGrade`; the
    /// points between are replaced, the ends put on the ground. One undo
    /// step.
    pub(super) fn route_terrain_path(&mut self, id: InstanceId) {
        if self.playing() {
            return;
        }
        let Some((settings, spline, name)) = self.terrain_path(id) else {
            return;
        };
        let closed = self
            .world
            .get(spline)
            .is_some_and(|s| s.property("Closed") == Some(&Value::Bool(true)));
        let points = crate::splines::points(&self.world, spline);
        let ends = (points.first().copied(), points.last().copied());
        let (Some(first), Some(last)) = ends else {
            return;
        };
        if closed || first == last {
            self.output.warning(format!(
                "Route needs an open Spline with two or more points: {name} goes from its \
                 first point to its last."
            ));
            return;
        }
        let position = |app: &Self, point: InstanceId| {
            app.world
                .get(point)
                .and_then(|p| p.property("Position"))
                .and_then(Value::as_vector3)
                .map(|v| axcenity_render::glam::Vec3::new(v.x, v.y, v.z))
        };
        let (Some(from), Some(to)) = (position(self, first), position(self, last)) else {
            return;
        };
        let terrain = self.terrains().into_iter().find(|(terrain, placement)| {
            self.world.terrain(*terrain).is_some_and(|data| {
                placement.ground_y(data, from.x, from.z).is_some()
                    && placement.ground_y(data, to.x, to.z).is_some()
            })
        });
        let Some((terrain, placement)) = terrain else {
            self.output.warning(format!(
                "Both ends of {name}'s Spline have to be over the same Terrain to route it."
            ));
            return;
        };
        let Some(data) = self.world.terrain(terrain) else {
            return;
        };
        let Some(route) = axcenity_procedural::route(
            data,
            &placement,
            (from, to),
            settings.max_grade,
            settings.width,
        ) else {
            self.output.warning(format!(
                "No way between {name}'s ends climbs less than {} degrees: raise its Max \
                 Grade or move an end.",
                settings.max_grade
            ));
            return;
        };
        let before = self.world.clone();
        for &point in &points[1..points.len() - 1] {
            let _ = self.world.destroy(point);
        }
        let at = |p: axcenity_render::glam::Vec3| Value::Vector3(Vector3::new(p.x, p.y, p.z));
        let _ = self.world.set_property(first, "Position", at(route[0]));
        let _ = self
            .world
            .set_property(last, "Position", at(route[route.len() - 1]));
        for (index, &p) in route[1..route.len() - 1].iter().enumerate() {
            let point =
                super::splines::new_point(&mut self.world, spline, Vector3::new(p.x, p.y, p.z));
            let place = self
                .world
                .get(spline)
                .and_then(|s| s.children().iter().position(|&c| c == first))
                .map_or(0, |i| i + 1 + index);
            let _ = self.world.set_parent_at(point, spline, place);
        }
        self.history
            .record_world(&mut self.world, format!("Route {name}"), before);
        let length = route
            .windows(2)
            .map(|pair| pair[0].distance(pair[1]))
            .sum::<f32>();
        self.output.info(format!(
            "Routed {name}: {} points, {length:.0} units, no steeper than {} degrees.",
            route.len(),
            settings.max_grade
        ));
        self.generate_frame();
    }

    /// Flattens and paints every terrain under the TerrainPath `id` (with
    /// `settings`, named `name`) along its road's line, with no undo step
    /// of its own: what Apply and the Draw Road tool share. Warns about a
    /// Layer or Shoulder Layer a terrain hasn't got.
    pub(super) fn apply_path_to_terrains(
        &mut self,
        id: InstanceId,
        settings: &PathSettings,
        name: &str,
    ) -> axcenity_procedural::Applied {
        let (changed, warnings) = apply_path_in(&mut self.world, id, settings, name);
        for warning in warnings {
            self.output.warning(warning);
        }
        changed
    }
}

/// The terrains in `world`'s Workspace, with where they are.
pub(super) fn terrains_in(world: &World) -> Vec<(InstanceId, Placement)> {
    world
        .descendants(world.workspace())
        .into_iter()
        .filter(|&id| world.terrain(id).is_some())
        .filter_map(|id| Some((id, Placement::of(world.get(id)?)?)))
        .collect()
}

/// [`EditorApp::apply_path_to_terrains`] in any world (a copy, on a thread
/// of its own, in `road_ground`), with its warnings.
pub(super) fn apply_path_in(
    world: &mut World,
    id: InstanceId,
    settings: &PathSettings,
    name: &str,
) -> (axcenity_procedural::Applied, Vec<String>) {
    apply_path_near(world, id, settings, name, None)
}

/// Where on a terrain to lay a road's ground again, given its line there:
/// `None` for all along it.
pub(super) type Near<'a> =
    &'a dyn Fn(InstanceId, &[axcenity_render::glam::Vec3]) -> Option<super::road_ground::Places>;

/// [`apply_path_in`], changing only the ground `near` says (each sample
/// there as the whole Apply leaves it).
pub(super) fn apply_path_near(
    world: &mut World,
    id: InstanceId,
    settings: &PathSettings,
    name: &str,
    near: Option<Near>,
) -> (axcenity_procedural::Applied, Vec<String>) {
    let mut changed = axcenity_procedural::Applied::default();
    let mut warnings = Vec::new();
    // Ground behind its retaining walls is held up for them,
    let mut settings = settings.clone();
    if let Some(instance) = world.get(id) {
        settings.walls = axcenity_procedural::road_props::wall_sides(instance);
        // And kept level under what stands beside a raised road.
        settings.shelf = axcenity_procedural::road_props::shelf_sides(instance);
    }
    // And kept at road level where a road it meets, or a corner
    // between them, is paved beside it.
    settings.beside = axcenity_procedural::junctions::paved_beside(world, id);
    let settings = &settings;
    // Whether the Layer, and the Shoulder Layer, is one some terrain lacks.
    let mut missing = [false; 2];
    for (terrain, placement) in terrains_in(world) {
        let layers = axcenity_terrain::materials::layers(world, terrain);
        let find = |wanted: &str| {
            layers
                .iter()
                .position(|&layer| world.get(layer).is_some_and(|l| l.name() == wanted))
        };
        let mut places = [None; 2];
        for (index, wanted) in [&settings.layer, &settings.shoulder_layer]
            .into_iter()
            .enumerate()
        {
            if !wanted.is_empty() {
                places[index] = find(wanted);
                missing[index] |= places[index].is_none();
            }
        }
        let Some(data) = world.terrain(terrain) else {
            continue;
        };
        // The road's line about half a sample apart, as the ground
        // under it is.
        let cell = placement.cell_size(data).min_element().max(1e-3);
        // With what holds each point up, so a bridge leaves the ground
        // under it and an embankment gets sloped sides.
        let Some((line, held)) =
            axcenity_procedural::road_line_held(world, id, (cell / 2.0).max(0.25))
        else {
            continue;
        };
        // Round its culverts' walls, the layer their soil is drawn in.
        let mut settings = settings.clone();
        if settings.culverts {
            settings.soil_layer =
                super::culvert_soil::soil_layer(world, terrain, &settings).map(|(place, _)| place);
        }
        let near = near.and_then(|near| near(terrain, &line));
        let has = |at| near.as_ref().is_some_and(|near| near.has(at));
        let within = near.as_ref().map(|near| axcenity_procedural::Within {
            min: near.min,
            max: near.max,
            has: &has,
        });
        let before = Arc::clone(data);
        let mut data = TerrainData::clone(data);
        let applied = axcenity_procedural::apply_line_held_within(
            &mut data,
            &placement,
            &line,
            &held,
            &settings,
            places[0],
            places[1],
            within.as_ref(),
        );
        if applied.any() {
            // What the ground was before it, to put back when it goes.
            axcenity_procedural::ground_back::keep_what_was(&before, &mut data);
            changed.samples += applied.samples;
            changed.foliage += applied.foliage;
            world.set_terrain(terrain, Arc::new(data));
        }
    }
    for (index, (label, layer)) in [
        ("Layer", &settings.layer),
        ("Shoulder Layer", &settings.shoulder_layer),
    ]
    .into_iter()
    .enumerate()
    {
        if missing[index] {
            warnings.push(format!(
                "{name}'s {label} {layer} isn't one of the terrain's layers, so it wasn't \
                 painted."
            ));
        }
    }
    (changed, warnings)
}
