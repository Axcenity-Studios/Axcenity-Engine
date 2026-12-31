//! Procedural content along splines (Phase 74), like a small version of
//! Unreal's procedural tools, and over terrains: what a Terrain's
//! ScatterRules place ([`terrain_scatter`], procedural worlds PW1).
//!
//! A **SplineMesh** in a Spline bends a model along the curve, repeated to
//! fill it ([`bend`]); a **SplineScatter** places models along it or inside
//! a closed one ([`scatter`]). What they make is their children: anchored
//! MeshParts made again from the spline and the settings whenever either
//! changes, and when a project loads. They're never saved, sent to other
//! devices or kept in save slots (`core::spline::is_generator`). Bake (in
//! the editor) turns them into ordinary Instances.
//!
//! A **TerrainPath** lays its road on the ground ([`roads`]): a surface,
//! lane paint, curbs and sidewalks swept along its Spline.
//!
//! A **BuildingGenerator** makes a building from a footprint
//! ([`building`], procedural worlds PW6): parts, made and never saved the
//! same way. A FloorPlan's PlanWalls, PlanOpenings and PlanRooms make its
//! walls, door and window frames and floors ([`floor_plan`], world
//! building), each from the whole plan, the same way. A Sketch's Extrude
//! makes a solid from the sketch's shapes ([`sketch`], sketch modeling).
//!
//! Every host keeps one [`Generators`] per world and calls
//! [`Generators::update`] each frame: the editor while editing, and the
//! script runtime's step in the game, the server and editor Play.

pub mod air;
pub mod bare_paths;
#[cfg(test)]
mod bare_paths_tests;
mod bend;
pub mod hill_steps;
pub mod path_edging;
#[cfg(test)]
mod path_edging_tests;
#[cfg(test)]
mod hill_steps_tests;
mod breakable;
pub mod cliff_face;
pub mod cliff_stone;
#[cfg(test)]
mod breakable_tests;
pub mod building;
#[cfg(test)]
mod building_tests;
pub mod debris;
pub mod decal_scatter;
mod doors;
pub mod edge_weeds;
pub mod elevation;
#[cfg(test)]
mod elevation_tests;
mod fittings;
mod flatten;
pub mod ferry;
pub mod floor_plan;
pub mod hedge;
#[cfg(test)]
mod floor_plan_belly_band_tests;
#[cfg(test)]
mod floor_plan_bracket_tests;
#[cfg(test)]
mod floor_plan_chimney_tests;
#[cfg(test)]
mod floor_plan_cladding_tests;
#[cfg(test)]
mod floor_plan_door_detail_tests;
#[cfg(test)]
mod floor_plan_fixture_tests;
#[cfg(test)]
mod floor_plan_lamp_tests;
#[cfg(test)]
mod floor_plan_bay_tests;
#[cfg(test)]
mod floor_plan_balcony_tests;
#[cfg(test)]
mod floor_plan_door_tests;
#[cfg(test)]
mod floor_plan_door_style_tests;
#[cfg(test)]
mod floor_plan_grille_tests;
#[cfg(test)]
mod floor_plan_garage_tests;
#[cfg(test)]
mod floor_plan_downspout_head_tests;
#[cfg(test)]
mod floor_plan_fence_tests;
#[cfg(test)]
mod floor_plan_finish_tests;
#[cfg(test)]
mod floor_plan_canopy_tests;
#[cfg(test)]
mod floor_plan_fitting_tests;
#[cfg(test)]
mod floor_plan_flicker_tests;
#[cfg(test)]
mod floor_plan_foundation_tests;
#[cfg(test)]
mod floor_plan_free_shape_tests;
#[cfg(test)]
mod floor_plan_gutter_layout_tests;
#[cfg(test)]
mod floor_plan_material_file_tests;
#[cfg(test)]
mod floor_plan_open_rooms_tests;
#[cfg(test)]
mod floor_plan_opening_tests;
#[cfg(test)]
mod floor_plan_porch_tests;
#[cfg(test)]
mod floor_plan_stoop_tests;
#[cfg(test)]
mod floor_plan_drawn_roof_tests;
#[cfg(test)]
mod floor_plan_railing_style_tests;
#[cfg(test)]
mod floor_plan_ramp_tests;
#[cfg(test)]
mod floor_plan_roof_join_tests;
#[cfg(test)]
mod floor_plan_roof_keep_out_tests;
#[cfg(test)]
mod floor_plan_roof_shape_tests;
#[cfg(test)]
mod floor_plan_roof_tests;
#[cfg(test)]
mod floor_plan_roofing_tests;
#[cfg(test)]
mod floor_plan_shaped_tests;
#[cfg(test)]
mod floor_plan_surround_tests;
#[cfg(test)]
mod floor_plan_transom_tests;
#[cfg(test)]
mod floor_plan_skylight_tests;
#[cfg(test)]
mod floor_plan_stair_style_tests;
#[cfg(test)]
mod floor_plan_stair_tests;
#[cfg(test)]
mod floor_plan_structure_tests;
#[cfg(test)]
mod floor_plan_style_tests;
#[cfg(test)]
mod floor_plan_tests;
#[cfg(test)]
mod floor_plan_texture_tests;
#[cfg(test)]
mod floor_plan_trim_tests;
#[cfg(test)]
mod floor_plan_vent_tests;
#[cfg(test)]
mod floor_plan_wall_sides_tests;
#[cfg(test)]
mod floor_plan_wear_tests;
#[cfg(test)]
mod floor_plan_window_tests;
mod footprint;
pub mod crossings;
mod crossing_bell;
mod crossing_gates;
#[cfg(test)]
mod crossing_gates_tests;
pub mod rail_crossings;
mod ground_edge;
#[cfg(test)]
mod rail_crossings_tests;
#[cfg(test)]
mod town_block_tests;
pub mod intersections;
#[cfg(test)]
mod intersections_tests;
pub mod ivy;
mod junction_control;
#[cfg(test)]
mod junction_control_tests;
pub mod junctions;
pub mod plan_index;
#[cfg(test)]
mod junctions_tests;
pub mod lane_lines;
#[cfg(test)]
mod lane_lines_tests;
mod manholes;
#[cfg(test)]
mod objects_tests;
pub mod obstacles;
mod part_tops;
#[cfg(test)]
mod part_tops_tests;
pub mod paint_frame;
pub mod paths;
pub mod ground_back;
mod ground_near;
mod hedges;
mod road_jobs;
#[cfg(test)]
mod paths_tests;
pub mod plan_faces;
#[cfg(test)]
mod plan_faces_tests;
pub mod plan_sketches;
#[cfg(test)]
mod plan_sketches_tests;
pub mod quantities;
pub mod rail;
pub mod transit;
#[cfg(test)]
mod rail_tests;
mod rng;
pub mod road_lights;
#[cfg(test)]
mod road_lights_tests;
pub mod road_poles;
pub mod road_shape;
#[cfg(test)]
mod road_rebuild_tests;
#[cfg(test)]
mod road_jobs_tests;
#[cfg(test)]
mod road_shape_tests;
#[cfg(test)]
mod road_poles_tests;
pub mod road_props;
#[cfg(test)]
mod road_props_tests;
mod roads;
#[cfg(test)]
mod roads_tests;
#[cfg(test)]
mod roof_sweep_tests;
pub mod route;
mod scatter;
pub mod signals;
pub use signals::clock as signal_clock;
pub use signals::shift_clock as shift_signal_clock;
pub mod bikeways;
#[cfg(test)]
mod bikeways_tests;
#[cfg(test)]
mod signals_tests;
pub mod signs;
#[cfg(test)]
mod signs_tests;
pub mod sketch;
#[cfg(test)]
mod sketch_tests;
mod storm_drains;
#[cfg(test)]
mod storm_drains_tests;
pub mod street_kit;
#[cfg(test)]
mod street_kit_tests;
pub mod streetscape;
#[cfg(test)]
mod streetscape_tests;
pub mod strip_furniture;
#[cfg(test)]
mod strip_furniture_tests;
pub mod structures;
#[cfg(test)]
mod structures_tests;
mod surface;
pub mod terrain_scatter;
#[cfg(test)]
mod terrain_scatter_tests;
#[cfg(test)]
mod tests;
pub mod tree;
pub mod vehicles;
#[cfg(test)]
mod vehicles_tests;
pub mod wear_decals;

use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};

use axcenity_assets::Assets;
use axcenity_core::spline::{SplineCurve, is_generator};
use axcenity_core::{ClassName, InstanceId, PartType, Value, Vector2, Vector3, World};
use glam::{EulerRot, Quat, Vec2, Vec3};

pub use bend::{MAX_PIECES, Piece, bend, frame, piece_count};
pub use building::{Block, BuildingSettings, Footprint, Look, Roof, TexturePlace, plan};
pub use doors::{DOOR_PROMPT, DOOR_SECONDS};
pub use flatten::flatten_along;
pub use footprint::blend_footprint;
pub use paths::{
    Applied, KeepOff, Line, PathPreset, PathSettings, Surface, apply_line, apply_line_held,
    apply_path, keep_offs, road_line, road_line_held,
};
pub use route::route;
pub use scatter::{
    MAX_MODELS, MOVED_SPOTS, Mark, Moved, Placed, REMOVED_SPOTS, Settings, Spot, hand_edits,
    layout, parse_moved, parse_removed, write_moved, write_removed,
};
pub use surface::Surfaces;

/// The made-up model ids of bent pieces: `:runtime/spline<N>.glb`, never
/// a file. Shared by every world, so two never use one id.
pub(crate) static NEXT_MODEL: AtomicU64 = AtomicU64::new(1);

/// What each SplineMesh, SplineScatter and BuildingGenerator in one world
/// last made.
#[derive(Default)]
pub struct Generators {
    made: HashMap<InstanceId, Made>,
    /// Counts the times any SplineMesh was made again, so scatters
    /// standing on its pieces are made again after it.
    meshes_made: u64,
    assets: Option<Assets>,
    terrain_scatter: terrain_scatter::TerrainScatter,
    /// Sketch items' formulas, worked out before anything is made.
    formulas: sketch::formulas::Formulas,
    doors: doors::Doors,
    /// Every TrafficSignal's lamps (`signals`).
    signals: signals::Signals,
    /// Every Train's cars (`rail::train`).
    trains: rail::train::Trains,
    /// Every level crossing's gates and lamps (`crossing_gates`).
    gates: crossing_gates::Gates,
    ferries: ferry::run::Ferries,
    /// Every transit line's arrival boards (`transit::signs`).
    boards: transit::signs::Boards,
    /// Every transit line's trains (`transit::service`).
    services: transit::service::Services,
    /// Every bus line's buses (`transit::buses`).
    buses: transit::buses::Buses,
    /// The parts laid as ground that floor plans stand on (`Grade`).
    ground_parts: Option<obstacles::Obstacles>,
    /// Sketches drawn on floor plan items, kept where they are on them.
    plan_sketches: plan_sketches::Follow,
    /// The ground near each road, last it was read (`ground_near`).
    ground_near: ground_near::GroundNear,
    /// Roads being made on threads of their own (`road_jobs`).
    road_jobs: road_jobs::RoadJobs,
    /// Whether this update waits for them ([`Self::finish_roads`]).
    waiting: bool,
    /// Each SplineScatter's pieces with how they were placed
    /// (`scatter::Placed`), as last made.
    scatter_spots: HashMap<InstanceId, Vec<(InstanceId, scatter::Placed)>>,
    /// What generators made before they made it again, or before they
    /// went, newest last ([`EARLIER_KEPT`] at most): an undo or a redo
    /// brings back pieces drawn with these models, so they're kept in
    /// `Assets` (let go, they drew as plain grey boxes till made again,
    /// Paul 2026-12-30), and a generator whose inputs and pieces are
    /// again as one of them left them takes it back, not made again.
    earlier: std::collections::VecDeque<(InstanceId, Made)>,
    /// Where lines' trains cross over between each railway's tracks
    /// (`transit::crossovers`), with a hash of the lines, stations and
    /// roads they were worked out from.
    crossovers: Option<(u64, HashMap<InstanceId, Vec<rail::crossovers::Crossover>>)>,
}

/// How many [`Generators::earlier`] results are kept: a few undo steps
/// in a town, each of which makes half a dozen roads again.
const EARLIER_KEPT: usize = 48;

struct Made {
    /// Of the spline and settings it was made from.
    signature: u64,
    /// Its children as it left them.
    results: Vec<InstanceId>,
    /// The bent models it put in `Assets`, forgotten when it's made again.
    models: Vec<String>,
}

impl Generators {
    /// Makes roads on threads of their own from now on (`on`), so an
    /// update never waits for one: a road's old pieces stay until its new
    /// ones are made ([`Self::roads_being_made`]). Off (as it starts),
    /// each road is made in the update, as the player and tests want.
    pub fn lay_in_background(&mut self, on: bool) {
        self.road_jobs.on = on;
    }

    /// The roads being made on their own threads now, whose pieces are
    /// still the ones they had before.
    pub fn roads_being_made(&self) -> Vec<InstanceId> {
        self.road_jobs.making()
    }

    /// [`Self::update`], waiting for every road being made on its own
    /// thread (and making the rest here): before Play or saving, so
    /// every road is as its settings say.
    pub fn finish_roads(&mut self, world: &mut World, assets: &Assets) -> Vec<String> {
        self.waiting = true;
        let problems = self.update(world, assets);
        self.waiting = false;
        problems
    }

    /// Makes again what each SplineMesh and SplineScatter in `world` makes,
    /// where its spline, its settings or its children changed since the
    /// last call (all of them the first time). SplineMeshes go first, so a
    /// scatter lining a road stands on it. Returns what went wrong, such as
    /// a model that can't be loaded, once each time it's made.
    pub fn update(&mut self, world: &mut World, assets: &Assets) -> Vec<String> {
        self.signals.use_assets(assets);
        self.trains.use_assets(assets);
        self.boards.use_assets(assets);
        self.services.use_assets(assets);
        self.buses.use_assets(assets);
        self.assets = Some(assets.clone());
        let mut generators: Vec<InstanceId> = world.all_below(world.root(), is_generator);
        // Stable: SplineMeshes and buildings first, each kind in tree order.
        generators.sort_by_key(|&id| {
            world
                .get(id)
                .is_some_and(|i| i.class() == ClassName::SplineScatter)
        });
        let gone: Vec<InstanceId> = self
            .made
            .keys()
            .copied()
            .filter(|id| !generators.contains(id))
            .collect();
        for id in gone {
            if let Some(made) = self.made.remove(&id) {
                self.let_go(assets, id, made);
            }
            self.doors.forget(id);
            self.signals.forget(id);
            self.trains.forget(id);
            self.ferries.forget(id);
            self.boards.forget(id);
            self.services.forget(id);
            self.buses.forget(id);
            self.ground_near.forget(id);
        }
        self.road_jobs.keep_only(&generators);
        // Terrain scatter rules first: what they place is foliage, which
        // scatters don't stand on, so the order only saves a frame.
        self.terrain_scatter.update(world);
        let terrains = terrain_signature(world);
        // Every paved road's inputs (and whether one follows the ground),
        // worked out the first time a road needs them.
        let mut roads: Option<RoadsSignature> = None;
        let mut stations: Option<u64> = None;
        // Which StreetFixtures string their lines to each one, worked out
        // the first time one needs it and again after a road stands its
        // poles.
        let mut strung: Option<street_kit::standing::StrungTo> = None;
        // Where the blocks a road may lie on are (`part_tops`).
        let mut blocks: Option<part_tops::Tops> = None;
        // Each FloorPlan's inputs and graph, worked out once a call for
        // all the walls, openings and rooms in it.
        let mut plans: HashMap<InstanceId, PlanEntry> = HashMap::new();
        // The ground under the plans, read once.
        let ground_parts = self
            .ground_parts
            .get_or_insert_with(obstacles::Obstacles::grounds)
            .update(world)
            .to_vec();
        let grounds = (floor_plan::Grade::terrains(world), ground_parts);
        let mut problems = self.formulas.update(world);
        self.plan_sketches.update(world);
        let dusk = after_dusk(world);
        for &id in &generators {
            let Some(class) = world.get(id).map(|i| i.class()) else {
                continue;
            };
            let mut hasher = DefaultHasher::new();
            let plan = floor_plan::plan_of(world, id).filter(|_| is_plan_item(class));
            match plan {
                Some(plan) => {
                    plan_entry(&mut plans, world, &grounds, plan)
                        .0
                        .hash(&mut hasher);
                    // A lamp is made again, lit or not, at dusk and dawn.
                    if matches!(class, ClassName::PlanFixture | ClassName::PlanCeilingLight) {
                        dusk.hash(&mut hasher);
                    }
                    // Its wear comes and goes with what weathers it.
                    wear_shares(world, id).hash_into(&mut hasher);
                    // What broke of it in Play isn't made again.
                    world
                        .get(id)
                        .map(axcenity_core::breakable::broken_pieces)
                        .hash(&mut hasher);
                    // The cuts of the sketches drawn on it.
                    plan_sketches::inputs(world, id, &mut hasher);
                }
                None if class == ClassName::Extrude => sketch::inputs(world, id, &mut hasher),
                None if class == ClassName::Sweep => sketch::sweep_inputs(world, id, &mut hasher),
                None if matches!(class, ClassName::Revolve | ClassName::Loft) => {
                    sketch::turned_inputs(world, id, &mut hasher)
                }
                None if class == ClassName::StreetFixture => {
                    let strung =
                        strung.get_or_insert_with(|| street_kit::standing::strung_to(world));
                    street_kit::standing::inputs(world, id, strung, &mut hasher)
                }
                // A train or a station stands on whichever railway is
                // nearest, so it's made again when any of them changes,
                // and when any station does (where a train stops, and
                // whether a station is too near another).
                None if matches!(class, ClassName::Train | ClassName::Station) => {
                    rail::train::inputs(world, id, &mut hasher);
                    roads
                        .get_or_insert_with(|| roads_signature(world, assets))
                        .all
                        .hash(&mut hasher);
                    stations
                        .get_or_insert_with(|| stations_signature(world))
                        .hash(&mut hasher);
                }
                // A line's signs show every line calling at its stations,
                // along railways that may change.
                None if class == ClassName::TransitLine => {
                    transit::signs::inputs(world, &mut hasher);
                    roads
                        .get_or_insert_with(|| roads_signature(world, assets))
                        .all
                        .hash(&mut hasher);
                    // Its stops and signs are at Stations, which may move.
                    stations
                        .get_or_insert_with(|| stations_signature(world))
                        .hash(&mut hasher);
                }
                None => inputs(world, assets, id, &mut hasher),
            }
            if matches!(class, ClassName::Ferry | ClassName::FerrySlip) {
                ferry::placed::inputs(world, id, &mut hasher);
            }
            // A hedge stands on the ground under its spline.
            if class == ClassName::Hedge {
                terrains.hash(&mut hasher);
            }
            if class == ClassName::SplineScatter {
                terrains.hash(&mut hasher);
                self.meshes_made.hash(&mut hasher);
            }
            // A road is made again when a paved road it may meet changes
            // (junctions), and with one that follows the ground, when the
            // ground does. Only those near enough to meet it: a road drawn
            // across town doesn't make every other road again (each leg
            // laid through a grid of six crossing roads made all six again).
            if class == ClassName::TerrainPath {
                let signature = roads.get_or_insert_with(|| roads_signature(world, assets));
                let meeting = signature.hash_meeting(world, id, &mut hasher);
                let roads_follow_ground = signature.follows;
                // Retaining walls read the ground too (`road_props`), and a
                // painted path, for where there's no terrain to paint.
                if roads_follow_ground
                    || world.get(id).is_some_and(|i| {
                        i.property("FollowGround") == Some(&Value::Bool(true))
                            || road_props::reads_ground(i)
                            || structures::reads_ground(world, id)
                            || bare_paths::reads_ground(i)
                    })
                {
                    // Only the ground near it and the roads it may meet:
                    // laying a road far off doesn't make it again.
                    let path = world.get(id).and_then(PathSettings::of);
                    let own = path.map(|path| {
                        stretch_boxes(
                            world,
                            id,
                            ground_back::reach(&path) + ground_near::GROUND_MARGIN,
                        )
                    });
                    match (own, meeting) {
                        (Some(mut boxes), Some(meeting)) if !boxes.is_empty() => {
                            let grow = Vec2::splat(ground_near::GROUND_MARGIN);
                            boxes.extend(
                                meeting
                                    .into_iter()
                                    .map(|(min, max)| (min - grow, max + grow)),
                            );
                            self.ground_near
                                .hash(world, id, &terrains, boxes, &mut hasher);
                        }
                        _ => terrains.hash(&mut hasher),
                    }
                    // Only the blocks under or beside it: something moving
                    // elsewhere (a door, a lift) doesn't make it again.
                    let tops = blocks.get_or_insert_with(|| part_tops::Tops::of(world));
                    let (min, max) = path_reach(world, id)
                        .unwrap_or((Vec2::splat(f32::MIN), Vec2::splat(f32::MAX)));
                    let margin = world
                        .get(id)
                        .and_then(paths::PathSettings::of)
                        .map_or(0.0, |path| path.width / 2.0)
                        + PATH_BLOCK_REACH;
                    tops.hash_near(min, max, margin, &mut hasher);
                }
            }
            // A railway lays the rails its lines' trains cross over on.
            if class == ClassName::TerrainPath
                && world
                    .get(id)
                    .and_then(PathSettings::of)
                    .is_some_and(|path| path.surface == paths::Surface::Track)
            {
                let mut lines = DefaultHasher::new();
                transit::signs::inputs(world, &mut lines);
                stations
                    .get_or_insert_with(|| stations_signature(world))
                    .hash(&mut lines);
                roads
                    .get_or_insert_with(|| roads_signature(world, assets))
                    .all
                    .hash(&mut lines);
                let key = lines.finish();
                if self.crossovers.as_ref().is_none_or(|(k, _)| *k != key) {
                    self.crossovers = Some((key, transit::crossovers(world)));
                }
                if let Some((_, on)) = &self.crossovers {
                    format!("{:?}", on.get(&id)).hash(&mut hasher);
                }
            }
            let base = hasher.clone();
            // The poles a road holds (`road_poles`), as they are once it has
            // stood them, so standing them doesn't make it again.
            let poles = |world: &World| {
                let mut hasher = base.clone();
                if class == ClassName::TerrainPath {
                    road_poles::inputs(world, id, &mut hasher);
                }
                hasher.finish()
            };
            let signature = poles(world);
            // Its paint (a SurfacePaint) is the user's: kept, never compared.
            let children = world
                .get(id)
                .is_some()
                .then(|| axcenity_core::spline::made_children(world, id));
            if let Some(made) = self.made.get(&id)
                && made.signature == signature
                && children.as_ref() == Some(&made.results)
            {
                self.road_jobs.forget(id);
                continue;
            }
            // Back as it was a step or two ago (an undo, a redo): what it
            // made then, with its pieces, is taken back.
            if takes_back(class)
                && let Some(k) = self.earlier.iter().rposition(|(was, made)| {
                    *was == id
                        && made.signature == signature
                        && children.as_ref() == Some(&made.results)
                })
                && let Some((_, back)) = self.earlier.remove(k)
            {
                if let Some(now) = self.made.insert(id, back) {
                    self.let_go(assets, id, now);
                }
                self.road_jobs.forget(id);
                if class == ClassName::TerrainPath {
                    strung = None;
                }
                continue;
            }
            // A road made on its own thread: its old pieces stay till then.
            if class == ClassName::TerrainPath && self.road_jobs.on {
                match self.road_jobs.poll(world, id, signature, self.waiting) {
                    road_jobs::Poll::Laid(done, results) => {
                        if let Some(made) = self.made.remove(&id) {
                            self.let_go(assets, id, made);
                        }
                        problems.extend(done.problem);
                        strung = None;
                        self.made.insert(
                            id,
                            Made {
                                signature: poles(world),
                                results,
                                models: done.models,
                            },
                        );
                        continue;
                    }
                    road_jobs::Poll::Waiting => continue,
                    road_jobs::Poll::Failed(why) => {
                        let name = world
                            .get(id)
                            .map(|i| i.name().to_owned())
                            .unwrap_or_default();
                        problems.push(format!(
                            "The road `{name}` couldn't be made, so it keeps the pieces it had: {why}."
                        ));
                        continue;
                    }
                    road_jobs::Poll::None
                        if !self.waiting && self.road_jobs.start(world, assets, id, signature) =>
                    {
                        continue;
                    }
                    road_jobs::Poll::None => {}
                }
            }
            for child in children.unwrap_or_default() {
                let _ = world.destroy(child);
            }
            if let Some(made) = self.made.remove(&id) {
                self.let_go(assets, id, made);
            }
            let entry = plan.map(|plan| plan_entry(&mut plans, world, &grounds, plan));
            let (results, models, problem) =
                self.make(world, assets, id, class, entry, &mut strung);
            problems.extend(problem);
            if class == ClassName::TerrainPath {
                strung = None;
            }
            let signature = if class == ClassName::TerrainPath {
                poles(world)
            } else {
                signature
            };
            self.made.insert(
                id,
                Made {
                    signature,
                    results,
                    models,
                },
            );
        }
        porch_lights_by_daylight(world, &generators);
        problems
    }

    /// Makes `id`'s pieces (a `class`), the plan it's in worked out as
    /// `entry` when it's a floor plan item, and which StreetFixtures string
    /// their lines to which as `strung` (worked out here if it isn't yet).
    fn make(
        &mut self,
        world: &mut World,
        assets: &Assets,
        id: InstanceId,
        class: ClassName,
        entry: Option<PlanEntry>,
        strung: &mut Option<street_kit::standing::StrungTo>,
    ) -> Outcome {
        match class {
            ClassName::SplineMesh => {
                self.meshes_made += 1;
                make_pieces(world, assets, id)
            }
            ClassName::BuildingGenerator => make_building(world, assets, id),
            ClassName::Hedge => hedges::make_hedge(world, assets, id),
            ClassName::TerrainPath => roads::make_road(world, assets, id),
            ClassName::RoadSign => signs::make_sign(world, assets, id),
            ClassName::TrafficSignal => signals::make_signal(world, assets, id, &mut self.signals),
            ClassName::PedestrianSignal => {
                signals::pedestrian::make_walk_signal(world, assets, id, &mut self.signals)
            }
            ClassName::SignalCabinet => signals::cabinet::make_cabinet(world, assets, id),
            ClassName::WorkZoneDevice => {
                signals::work_zone::make_device(world, assets, id, &mut self.signals)
            }
            ClassName::StreetFixture => {
                let strung = strung.get_or_insert_with(|| street_kit::standing::strung_to(world));
                street_kit::standing::make_fixture(world, assets, id, strung)
            }
            ClassName::Train => rail::train::make_train(world, assets, id, &mut self.trains),
            ClassName::TransitLine => {
                let (mut made, mut models, problem) =
                    transit::signs::make_line_signs(world, assets, id, &mut self.boards);
                let now = signal_clock();
                let services = (&mut self.services, &mut self.trains);
                let (trains, too_long) =
                    transit::service::make_line_trains(world, id, services, now);
                made.extend(trains);
                let problem = problem.or(too_long);
                let (buses, signs) =
                    transit::buses::make_line_buses(world, assets, id, &mut self.buses, now);
                made.extend(buses);
                models.extend(signs);
                let (stops, stop_models, _) = transit::stops::make_bus_stops(world, assets, id);
                made.extend(stops);
                models.extend(stop_models);
                (made, models, problem)
            }
            ClassName::Station => rail::station::make_station(world, assets, id),
            ClassName::Ferry => ferry::placed::make_ferry(world, assets, id, &mut self.ferries),
            ClassName::FerrySlip => ferry::placed::make_slip(world, assets, id, &mut self.ferries),
            ClassName::Airliner => air::placed::make_airliner(world, assets, id),
            ClassName::Extrude => sketch::make_extrude(world, assets, id),
            ClassName::Sweep => sketch::make_sweep(world, assets, id),
            ClassName::Revolve | ClassName::Loft => sketch::make_turned(world, assets, id),
            _ if entry.is_some() => make_plan_item(world, assets, id, entry, &mut self.doors),
            _ => make_scatter(
                world,
                assets,
                id,
                self.scatter_spots.entry(id).or_default(),
            ),
        }
    }

    /// How the SplineScatter `scatter`'s piece `piece` was placed (which
    /// spot or moved tree it is, where it grew, its model, turn and
    /// scale), as last made.
    pub fn scatter_placed(&self, scatter: InstanceId, piece: InstanceId) -> Option<&Placed> {
        self.scatter_spots
            .get(&scatter)?
            .iter()
            .find(|(id, _)| *id == piece)
            .map(|(_, placed)| placed)
    }

    /// Which spot or moved tree (see [`scatter`]) the SplineScatter
    /// `scatter`'s piece `piece` is, as last made.
    pub fn scatter_spot(&self, scatter: InstanceId, piece: InstanceId) -> Option<Spot> {
        self.scatter_placed(scatter, piece).map(|placed| placed.spot)
    }

    /// The piece the SplineScatter `scatter` last made for `spot`.
    pub fn scatter_piece(&self, scatter: InstanceId, spot: Spot) -> Option<InstanceId> {
        self.scatter_spots
            .get(&scatter)?
            .iter()
            .find(|(_, placed)| placed.spot == spot)
            .map(|&(id, _)| id)
    }

    /// Makes again what `id` makes, alone, whatever changed or didn't, and
    /// nothing else in `world`: a preview's pieces in a throwaway world
    /// (the editor's ghosts of a piece before it's placed), where the
    /// other items are only there to be read. Returns what went wrong.
    pub fn make_only(&mut self, world: &mut World, assets: &Assets, id: InstanceId) -> Vec<String> {
        self.assets = Some(assets.clone());
        let Some(class) = world.get(id).map(|i| i.class()) else {
            return Vec::new();
        };
        if !is_generator(class) {
            return Vec::new();
        }
        for child in axcenity_core::spline::made_children(world, id) {
            let _ = world.destroy(child);
        }
        if let Some(made) = self.made.remove(&id) {
            forget(assets, &made.models);
        }
        let mut plans: HashMap<InstanceId, PlanEntry> = HashMap::new();
        let grounds = (floor_plan::Grade::terrains(world), Vec::new());
        let entry = floor_plan::plan_of(world, id)
            .filter(|_| is_plan_item(class))
            .map(|plan| plan_entry(&mut plans, world, &grounds, plan));
        let (results, models, problem) = self.make(world, assets, id, class, entry, &mut None);
        self.made.insert(
            id,
            Made {
                signature: 0,
                results,
                models,
            },
        );
        problem.into_iter().collect()
    }

    /// Moves each floor plan door `seconds` on towards its `IsOpen` (all
    /// the way when `seconds` is long enough), after [`Generators::update`].
    pub fn swing_doors(&mut self, world: &mut World, seconds: f64) {
        self.doors.swing(world, seconds);
    }

    /// Lights each TrafficSignal's lamps for `now`, seconds of a clock
    /// every device shares (the seconds since 1970, so signals with the
    /// same times and `Offset` agree everywhere), after
    /// [`Generators::update`]. With `report` (in a game), a cycling
    /// signal's `Light` says what it shows.
    pub fn run_signals(&mut self, world: &mut World, now: f64, report: bool) {
        self.signals.run(world, now, report);
    }

    /// Puts each Train's cars where they are `now` (seconds of the clock
    /// every device shares, as for [`Generators::run_signals`]), after
    /// [`Generators::update`]. With `playing` (in a game) each runs, and
    /// with `leads` (on the device running the game) a train that hasn't
    /// yet set off sets off now; while editing, each stands where it was
    /// put.
    pub fn run_trains(&mut self, world: &mut World, now: f64, playing: bool, leads: bool) {
        self.trains.run(world, now, playing, leads);
        // Then each level crossing's signals, for where the trains are now
        // and will be.
        let trains = self.trains.ahead(world, now, playing);
        let roads = self
            .made
            .iter()
            .map(|(&id, made)| (id, made.signature, made.results.as_slice()));
        self.gates.run(world, roads, &trains, now, playing);
    }

    /// Puts each Ferry with a Destination where it is on its way `now`
    /// (seconds of the shared clock), as [`Generators::run_trains`] does
    /// trains, after [`Generators::update`]; loose parts on its car deck
    /// go with it. While editing (without `playing`) it stands at its
    /// first slip.
    pub fn run_ferries(&mut self, world: &mut World, now: f64, playing: bool, leads: bool) {
        self.ferries.run(world, now, playing, leads);
    }

    /// Shows on each transit line's arrival boards when the next trains
    /// come `now` (seconds of the clock every device shares, as for
    /// [`Generators::run_signals`]), after [`Generators::update`]: with
    /// `playing` (in a game) counting down by the line's timetable, the
    /// one its trains run by; while editing, how often they come.
    pub fn run_transit(&mut self, world: &mut World, now: f64, playing: bool) {
        self.boards.run(world, now, playing);
        self.services.run(world, now, playing);
        self.buses.run(world, now, playing);
    }

    /// Seconds from `now` until a TrafficSignal's lamp next changes on its
    /// own, if one ever does: when to draw again while editing.
    pub fn next_signal_change(&self, world: &World, now: f64) -> Option<f64> {
        self.signals.next_change(world, now)
    }

    /// How far the floor plan door `door` (a PlanOpening) stands open on
    /// this device, from 0 (shut) to 1 (`IsOpen`, all the way): between
    /// the two while it moves. `None` for anything that isn't a door that
    /// moves.
    pub fn door_openness(&self, door: InstanceId) -> Option<f32> {
        self.doors.shown(door)
    }

    /// The bent models a SplineMesh's pieces are drawn with, in order, for
    /// Bake to write to a file. Empty for anything else.
    pub fn pieces(&self, generator: InstanceId) -> &[String] {
        self.made
            .get(&generator)
            .map_or(&[], |made| made.models.as_slice())
    }
}

impl Drop for Generators {
    fn drop(&mut self) {
        if let Some(assets) = &self.assets {
            for lens in self.signals.models() {
                assets.forget(lens);
            }
            for car in self.trains.models() {
                assets.forget(car);
            }
            for made in self.made.values() {
                forget(assets, &made.models);
            }
            for (_, made) in &self.earlier {
                forget(assets, &made.models);
            }
        }
    }
}

impl Generators {
    /// `made`, what `id` made before it was made again or went, kept in
    /// [`Self::earlier`]; the oldest kept past [`EARLIER_KEPT`] is let go.
    fn let_go(&mut self, assets: &Assets, id: InstanceId, made: Made) {
        self.earlier.push_back((id, made));
        while self.earlier.len() > EARLIER_KEPT {
            if let Some((_, oldest)) = self.earlier.pop_front() {
                forget(assets, &oldest.models);
            }
        }
    }
}

/// Whether a generator of `class` can take back what it made before
/// (`Generators::earlier`): all it keeps is its pieces and their models.
/// Lamps that change, moving trains, buses and ferries, and signs that
/// count down keep more of their own, so they're made again.
fn takes_back(class: ClassName) -> bool {
    !matches!(
        class,
        ClassName::Train
            | ClassName::TransitLine
            | ClassName::TrafficSignal
            | ClassName::PedestrianSignal
            | ClassName::WorkZoneDevice
            | ClassName::Ferry
            | ClassName::PlanFixture
            | ClassName::PlanCeilingLight
    )
}

fn forget(assets: &Assets, models: &[String]) {
    for model in models {
        assets.forget(model);
    }
}

/// Feeds what `generator` makes its results from into `hasher`: its
/// properties, its Spline's `Closed` and points, and its models' loads.
/// A hash of every paved TerrainPath's settings, Spline and Intersections
/// (what a road's junctions are made from), and whether any of them
/// follows the ground.
/// Every paved road's inputs: all of them together, and each with where
/// it may reach, for the roads that may meet it.
struct RoadsSignature {
    all: u64,
    /// Whether any follows the ground.
    follows: bool,
    /// Each road's stretches' boxes seen from above (each between two of
    /// its points, with their curve handles, grown by its half width) and
    /// its inputs, in tree order.
    each: Vec<(Vec<(Vec2, Vec2)>, u64)>,
}

/// How far past two roads' strips they may still shape each other: a
/// junction's corners and its blend back to each road's own height
/// ([`junctions::BLEND`]) and the piers of a bridge kept off a road below
/// all lie within this.
const ROADS_MEET_WITHIN: f32 = 30.0;

impl RoadsSignature {
    /// Hashes the inputs of every road whose box comes within
    /// [`ROADS_MEET_WITHIN`] of `id`'s (its own among them), and gives
    /// where their stretches' boxes overlap its own, or `None` when `id`
    /// has no points yet (then every road's inputs are hashed).
    fn hash_meeting(
        &self,
        world: &World,
        id: InstanceId,
        hasher: &mut DefaultHasher,
    ) -> Option<Vec<(Vec2, Vec2)>> {
        let half = world
            .get(id)
            .and_then(PathSettings::of)
            .map_or(0.0, |path| path.span());
        let own = stretch_boxes(world, id, half + ROADS_MEET_WITHIN);
        if own.is_empty() {
            self.all.hash(hasher);
            return None;
        }
        let mut meeting = Vec::new();
        let overlap = |(a0, a1): &(Vec2, Vec2), (b0, b1): &(Vec2, Vec2)| {
            a0.x <= b1.x && a0.y <= b1.y && a1.x >= b0.x && a1.y >= b0.y
        };
        for (boxes, inputs) in &self.each {
            // A road with no points yet: counted, so it's seen when it
            // gets some.
            if boxes.is_empty() || boxes.iter().any(|b| own.iter().any(|o| overlap(o, b))) {
                inputs.hash(hasher);
                // Only where it comes near `id`: the ground along the rest
                // of a long road it crosses doesn't change its junction.
                for b in boxes {
                    for o in own.iter().filter(|o| overlap(o, b)) {
                        meeting.push((o.0.max(b.0), o.1.min(b.1)));
                    }
                }
            }
        }
        Some(meeting)
    }
}

fn roads_signature(world: &World, assets: &Assets) -> RoadsSignature {
    let mut all = DefaultHasher::new();
    let mut follows = false;
    let mut each = Vec::new();
    for id in world.all_below(world.workspace(), |class| class == ClassName::TerrainPath) {
        let Some(settings) = world.get(id).and_then(PathSettings::of) else {
            continue;
        };
        if settings.surface == paths::Surface::None {
            continue;
        }
        follows |= settings.follow_ground;
        let mut hasher = DefaultHasher::new();
        inputs(world, assets, id, &mut hasher);
        // What its Intersections change at the junctions it's in.
        for intersection in axcenity_core::spline::kept_children(world, id) {
            if let Some(instance) = world
                .get(intersection)
                .filter(|i| i.class() == ClassName::Intersection)
            {
                for (name, value) in instance.properties() {
                    name.hash(&mut hasher);
                    format!("{value:?}").hash(&mut hasher);
                }
            }
        }
        let inputs = hasher.finish();
        inputs.hash(&mut all);
        each.push((stretch_boxes(world, id, settings.span()), inputs));
    }
    RoadsSignature {
        all: all.finish(),
        follows,
        each,
    }
}

/// A hash of every Station's settings.
fn stations_signature(world: &World) -> u64 {
    let mut hasher = DefaultHasher::new();
    for id in world.all_below(world.workspace(), |class| class == ClassName::Station) {
        rail::train::inputs(world, id, &mut hasher);
    }
    hasher.finish()
}

fn inputs(world: &World, assets: &Assets, generator: InstanceId, hasher: &mut DefaultHasher) {
    let Some(instance) = world.get(generator) else {
        return;
    };
    let signal = instance.class() == ClassName::TrafficSignal;
    let walk = instance.class() == ClassName::PedestrianSignal;
    let road = instance.class() == ClassName::TerrainPath;
    for (name, value) in instance.properties() {
        // A signal's lamps change without making it again.
        if signal && signals::RUNNING.contains(&name)
            || walk && signals::pedestrian::RUNNING.contains(&name)
        {
            continue;
        }
        // Where a road has stood its poles and streetlights is its own
        // note (`road_poles`, `road_lights`).
        if road && (name == "PlacedPoles" || name == "PlacedLights") {
            continue;
        }
        // A ferry sets off without being made again.
        if instance.class() == ClassName::Ferry && name == "Departed" {
            continue;
        }
        name.hash(hasher);
        format!("{value:?}").hash(hasher);
    }
    let Some(spline) = instance
        .parent()
        .and_then(|parent| world.get(parent))
        .filter(|parent| parent.class() == ClassName::Spline)
    else {
        return;
    };
    format!("{:?}", spline.property("Closed")).hash(hasher);
    for &child in spline.children() {
        let Some(point) = world
            .get(child)
            .filter(|c| c.class() == ClassName::SplinePoint)
        else {
            continue;
        };
        for name in [
            "Position",
            "TangentMode",
            "InTangent",
            "OutTangent",
            "Elevation",
        ] {
            format!("{:?}", point.property(name)).hash(hasher);
        }
    }
    for model in model_ids(instance) {
        assets.model_blocking(&model).map(|m| m.key()).hash(hasher);
    }
}

/// The model files a SplineMesh (`MeshId`), SplineScatter (`Models`,
/// split at `;`) or BuildingGenerator (its modules) uses.
fn model_ids(instance: &axcenity_core::Instance) -> Vec<String> {
    let text = |name| {
        instance
            .property(name)
            .and_then(Value::as_str)
            .unwrap_or_default()
    };
    match instance.class() {
        ClassName::SplineMesh => {
            let id = text("MeshId").trim();
            (!id.is_empty())
                .then(|| id.to_owned())
                .into_iter()
                .collect()
        }
        ClassName::BuildingGenerator => BuildingSettings::of(instance).models(),
        _ => text("Models")
            .split(';')
            .map(str::trim)
            .filter(|model| !model.is_empty())
            .map(str::to_owned)
            .collect(),
    }
}

/// A FloorPlan's PlanWall, PlanOpening, PlanRoom or PlanStair: made from its whole
/// plan.
fn is_plan_item(class: ClassName) -> bool {
    matches!(
        class,
        ClassName::PlanWall
            | ClassName::PlanOpening
            | ClassName::PlanRoom
            | ClassName::PlanStair
            | ClassName::PlanRoof
            | ClassName::PlanRailing
            | ClassName::PlanFence
            | ClassName::PlanRamp
            | ClassName::PlanColumn
            | ClassName::PlanBeam
            | ClassName::PlanSkylight
            | ClassName::PlanChimney
            | ClassName::PlanFixture
            | ClassName::PlanCeilingLight
            | ClassName::PlanPorch
            | ClassName::PlanBay
            | ClassName::PlanBalcony
    )
}

/// The FloorPlan `plan`'s signature (its settings and everything in it,
/// leaving out what's been made) and graph, worked out the first time
/// it's asked for in a call to `update`.
/// A FloorPlan's inputs (hashed), its graph and the ground under it.
type PlanEntry = (
    u64,
    std::sync::Arc<floor_plan::Layout>,
    Option<std::sync::Arc<floor_plan::Grade>>,
);

fn plan_entry(
    plans: &mut HashMap<InstanceId, PlanEntry>,
    world: &World,
    grounds: &(floor_plan::Terrains, Vec<obstacles::Obstacle>),
    plan: InstanceId,
) -> PlanEntry {
    plans
        .entry(plan)
        .or_insert_with(|| {
            let mut hasher = DefaultHasher::new();
            if let Some(instance) = world.get(plan) {
                for (name, value) in instance.properties() {
                    name.hash(&mut hasher);
                    format!("{value:?}").hash(&mut hasher);
                }
                for &child in instance.children() {
                    let Some(item) = world.get(child) else {
                        continue;
                    };
                    // A drawing to trace over makes nothing.
                    if item.class() == ClassName::PlanUnderlay {
                        continue;
                    }
                    child.hash(&mut hasher);
                    item.class().hash(&mut hasher);
                    let opening = item.class() == ClassName::PlanOpening;
                    for (name, value) in item.properties() {
                        // A door opening only moves its parts.
                        if opening && doors::MOVING.contains(&name) {
                            continue;
                        }
                        name.hash(&mut hasher);
                        format!("{value:?}").hash(&mut hasher);
                    }
                }
                // A level above: the level below's stairs cut its floors.
                if let Some(below) = instance
                    .parent()
                    .and_then(|parent| world.get(parent))
                    .filter(|below| below.class() == ClassName::FloorPlan)
                {
                    for (name, value) in below.properties() {
                        name.hash(&mut hasher);
                        format!("{value:?}").hash(&mut hasher);
                    }
                    // An outside chimney keeps clear of the windows below.
                    let chimney = instance.children().iter().any(|&id| {
                        world.get(id).map(|i| i.class()) == Some(ClassName::PlanChimney)
                    });
                    for stair in below.children().iter().filter_map(|&id| world.get(id)) {
                        if stair.class() == ClassName::PlanStair
                            || (chimney && stair.class() == ClassName::PlanOpening)
                        {
                            for (name, value) in stair.properties() {
                                name.hash(&mut hasher);
                                format!("{value:?}").hash(&mut hasher);
                            }
                        }
                    }
                }
            }
            let plan = floor_plan::Plan::of(world, plan);
            // The ground under it, which its foundation reaches down to.
            let grade = plan
                .as_ref()
                .and_then(|plan| floor_plan::Grade::sample_on(plan, &grounds.0, &grounds.1));
            grade.as_ref().map(floor_plan::Grade::key).hash(&mut hasher);
            let layout = plan
                .map(|plan| floor_plan::Layout::of(&plan))
                .unwrap_or_default();
            (
                hasher.finish(),
                std::sync::Arc::new(layout),
                grade.map(std::sync::Arc::new),
            )
        })
        .clone()
}

/// The attribute that tints a shutter model's `Paint` material (a
/// MeshPart's `Mat_<material>_tint`, as `scene` draws it).
pub const SHUTTER_TINT: &str = "Mat_Paint_tint";

/// What a PlanWall, PlanOpening, PlanRoom, PlanStair, PlanRoof, PlanRailing,
/// PlanRamp, PlanColumn, PlanBeam, PlanSkylight or PlanPorch makes from its
/// plan.
fn make_plan_item(
    world: &mut World,
    assets: &Assets,
    item: InstanceId,
    entry: Option<PlanEntry>,
    doors: &mut doors::Doors,
) -> Outcome {
    let mut door = None;
    let mut shutter_tint = None;
    // A painted wood fence's paint peels to wood.
    let mut painted_wood = false;
    let mut lights = Vec::new();
    // What weathers it, and the stains it picks up.
    let shares = wear_shares(world, item);
    let mut stains = Vec::new();
    let blocks = (|| {
        let mut plan = floor_plan::Plan::of(world, floor_plan::plan_of(world, item)?)?;
        let (_, shared, grade) = entry?;
        plan.grade = grade;
        let layout = &*shared;
        // A door made again while it moves is made where it stood.
        if let Some(shown) = doors.shown(item)
            && let Some(opening) = plan.openings.iter_mut().find(|o| o.id == item)
        {
            opening.opened = shown;
        }
        let blocks = match world.get(item)?.class() {
            ClassName::PlanWall => floor_plan::wall_blocks(&plan, layout, plan.wall_index(item)?),
            ClassName::PlanOpening => {
                // Its shutter, handle, deadbolt and kickplate models' boxes.
                if let Some(opening) = plan.openings.iter_mut().find(|o| o.id == item) {
                    let fittings = &mut opening.fittings;
                    fittings.pieces = fittings
                        .mesh_ids()
                        .into_iter()
                        .filter_map(|id| {
                            let model = assets.model_blocking(&id)?;
                            let piece = floor_plan::GablePiece {
                                size: Vec3::from_array(model.size),
                                center: Vec3::from_array(model.center),
                            };
                            Some((id, piece))
                        })
                        .collect();
                    if fittings.shutters.is_some() {
                        shutter_tint = Some(fittings.shutter_color);
                    }
                }
                let opening = plan.openings.iter().find(|o| o.id == item)?;
                let blocks = floor_plan::opening_blocks(&plan, layout, opening);
                // Its porch lights' lights, carried into the world as its
                // blocks are.
                lights = in_world(&plan, floor_plan::door_lights(&plan, layout, opening));
                door = Some((std::sync::Arc::new(plan.clone()), shared.clone()));
                blocks
            }
            ClassName::PlanRoom => {
                let room = plan.rooms.iter().find(|r| r.id == item)?;
                floor_plan::room_blocks(&plan, layout, room)
            }
            ClassName::PlanRoof => {
                let mut roof = plan.roofs.iter().find(|r| r.id == item)?.clone();
                // A bracket model's own size, to keep its proportions.
                if let Some(brackets) = &mut roof.brackets {
                    brackets.size = assets
                        .model_blocking(&brackets.model)
                        .map(|model| Vec3::from_array(model.size));
                }
                // Downspout head and strap models' own sizes and outlets,
                // the roof's and each spout's own.
                let own = plan
                    .own_heads
                    .iter_mut()
                    .filter_map(|(_, head)| match head {
                        floor_plan::DownspoutHead::Model(piece) => Some(piece),
                        _ => None,
                    });
                for piece in roof.downspouts.models_mut().chain(own) {
                    if let Some(model) = assets.model_blocking(&piece.model) {
                        piece.measure(Vec3::from_array(model.size), &model.hull_points);
                    }
                }
                // A gable accent's two objects, or the whole model as its
                // accent when it hasn't got them.
                if let Some(accent) = &mut roof.gable_accent {
                    let piece = |mesh_id: &str| {
                        assets
                            .model_blocking(mesh_id)
                            .map(|model| floor_plan::GablePiece {
                                size: Vec3::from_array(model.size),
                                center: Vec3::from_array(model.center),
                            })
                    };
                    let split = piece(&format!("{}#Accent", accent.model));
                    accent.split = split.is_some();
                    accent.accent = split.or_else(|| piece(&accent.model));
                    accent.finial =
                        piece(&format!("{}#Finial", accent.model)).filter(|_| accent.split);
                }
                let mut blocks =
                    floor_plan::roof_blocks(&plan, &layout.roof_outlines(&plan, &roof), &roof);
                // Vents and service details: its gable vents and vent pipes.
                blocks.extend(floor_plan::vent_blocks(&plan, layout, &roof));
                blocks
            }
            ClassName::PlanStair => {
                floor_plan::stair_blocks(plan.stairs.iter().find(|s| s.id == item)?)
            }
            ClassName::PlanRailing => {
                floor_plan::railing_blocks(&plan, plan.railings.iter().find(|r| r.id == item)?)
            }
            ClassName::PlanFence => {
                let fence = plan.fences.iter().find(|f| f.id == item)?;
                painted_wood = fence.look().painted_wood();
                floor_plan::fence_blocks(&plan, fence)
            }
            ClassName::PlanRamp => {
                floor_plan::ramp_blocks(&plan, plan.ramps.iter().find(|r| r.id == item)?)
            }
            ClassName::PlanColumn => {
                floor_plan::column_blocks(&plan, plan.columns.iter().find(|c| c.id == item)?)
            }
            ClassName::PlanBeam => {
                floor_plan::beam_blocks(&plan, plan.beams.iter().find(|b| b.id == item)?)
            }
            ClassName::PlanPorch => {
                floor_plan::porch_blocks(&plan, layout, plan.porches.iter().find(|p| p.id == item)?)
            }
            ClassName::PlanBay => {
                floor_plan::bay_blocks(&plan, layout, plan.bays.iter().find(|b| b.id == item)?)
            }
            ClassName::PlanBalcony => floor_plan::balcony_blocks(
                &plan,
                layout,
                plan.balconies.iter().find(|b| b.id == item)?,
            ),
            ClassName::PlanSkylight => floor_plan::skylight_blocks(
                &plan,
                layout,
                plan.skylights.iter().find(|s| s.id == item)?,
            ),
            ClassName::PlanChimney => floor_plan::chimney_blocks(
                &plan,
                layout,
                plan.chimneys.iter().find(|c| c.id == item)?,
            ),
            ClassName::PlanFixture => {
                let fixture = plan.fixtures.iter().find(|f| f.id == item)?;
                lights = in_world(&plan, floor_plan::fixture_lights(&plan, layout, fixture));
                floor_plan::fixture_blocks(&plan, layout, fixture)
            }
            ClassName::PlanCeilingLight => {
                let light = plan.ceiling_lights.iter().find(|l| l.id == item)?;
                lights = in_world(&plan, floor_plan::ceiling_lights(&plan, layout, light));
                floor_plan::ceiling_light_blocks(&plan, layout, light)
            }
            _ => return None,
        };
        stains = in_world_stains(
            &plan,
            floor_plan::wear_stains(&plan, layout, item, &blocks, shares),
        );
        Some((
            plan.place(blocks),
            plan.settings.can_collide,
            plan.settings.trim_sheet.clone(),
        ))
    })();
    let Some((mut blocks, can_collide, sheet)) = blocks else {
        doors.forget(item);
        return (Vec::new(), Vec::new(), None);
    };
    // The cuts of the sketches drawn on it, taken out of its pieces.
    let cuts = plan_sketches::cut(world, assets, item, &mut blocks);
    // Trims drawn with the plan's trim sheet: a model of its own each.
    let mut models = cuts.models();
    let mut problem = cuts.problem.clone();
    if let Some(path) = sheet
        && blocks.iter().any(|b| floor_plan::role_of(b.name).is_some())
    {
        match floor_plan::TrimSheet::load(assets, &path) {
            Ok(sheet) => {
                for block in &mut blocks {
                    let Some(role) = floor_plan::role_of(block.name) else {
                        continue;
                    };
                    let Some(model) = floor_plan::trim_model(&sheet, role, block.size) else {
                        continue;
                    };
                    let id = format!(
                        ":runtime/trim{}.glb",
                        NEXT_MODEL.fetch_add(1, Ordering::Relaxed)
                    );
                    assets.insert(&id, model);
                    block.look = Look::Model(id.clone());
                    models.push(id);
                }
            }
            Err(why) => problem = Some(format!("The floor plan's {why}.")),
        }
    }
    // The railing guards whose handrail broke in Play, found while the
    // handrails are still swept paths.
    let fallen = breakable::fallen_guards(world, item, &blocks);
    // Swept pieces (handrails): a model of their own each.
    let (made, variants, why) = swept_models(assets, &mut blocks);
    models.extend(made);
    if why.is_some() {
        problem = why;
    }
    blocks.retain(|block| !matches!(block.look, Look::Swept(_)));
    // Stairs walked on by their unseen ramps: their steps don't collide.
    let ramped = blocks.iter().any(|block| block.name == "Ramp");
    // What can break gets its Fracture; what broke in Play is left out
    // after its pieces are cut, so a player who joins later can load them.
    let keys = breakable::keys(&blocks);
    let results = add_blocks(world, item, blocks, Value::Bool(can_collide));
    plan_sketches::finish(world, &results, &cuts);
    // A house number's figures stand 3 mm off the wall: a shadow map
    // can't draw a shadow that close, only a soft box round them, so
    // they cast none.
    for &id in &results {
        if world.get(id).is_some_and(|part| part.name() == "HouseNumber") {
            let _ = world.set_property(id, "CastShadow", Value::Bool(false));
        }
    }
    // A balcony's railing is walked into its unseen guards: its swept
    // rails, round three sides, would collide as hulls over the whole
    // balcony (`floor_plan::balconies::guards`).
    if world.get(item).is_some_and(|i| i.class() == ClassName::PlanBalcony) {
        for &id in &results {
            if world.get(id).is_some_and(|part| part.class() == ClassName::MeshPart) {
                let _ = world.set_property(id, "CanCollide", Value::Bool(false));
            }
        }
    }
    // Their material files, on the MeshParts drawing them.
    set_variants(world, &results, &variants);
    // Shutters are painted their opening's ShutterColor: it tints their
    // model's `Paint` material and keeps its grain.
    if let Some(tint) = shutter_tint {
        for &id in &results {
            if world.get(id).is_some_and(|part| part.name() == "Shutter") {
                let _ = world.set_attribute(id, SHUTTER_TINT, Some(Value::Color3(tint)));
            }
        }
    }
    // Its paint peels to wood (its metal hinges and latch have no paint
    // to peel, so it changes nothing on them).
    if painted_wood {
        under_paint_wood(world, &results);
    }
    // A meter box's and an air conditioner's painted casings are sheet
    // steel: their paint holds and rusts a little at the foot, where
    // peeling flakes would look like camouflage.
    if world
        .get(item)
        .is_some_and(|i| i.class() == ClassName::PlanFixture)
    {
        under_paint_steel(world, &results);
    }
    if ramped {
        for &id in &results {
            let name = world.get(id).map(|part| part.name().to_owned());
            if name.is_some_and(|name| floor_plan::under_ramp(&name)) {
                let _ = world.set_property(id, "CanCollide", Value::Bool(false));
            }
        }
    }
    // A finish's relief (siding courses, bricks, stones) is only drawn:
    // the wall and skin under it collide, and its thousands of little
    // pieces would weigh on physics for nothing.
    // A door's or window's casing is swept trim, one model round three
    // sides of the opening, and a MeshPart collides as its model's hull,
    // so a door's casing filled its doorway and nobody could walk through.
    // The frame and the wall either side do the colliding.
    for &id in &results {
        if world.get(id).is_some_and(|part| {
            matches!(part.name(), "Relief" | "Casing")
                || floor_plan::DRESSING_PARTS.contains(&part.name())
        }) {
            let _ = world.set_property(id, "CanCollide", Value::Bool(false));
        }
    }
    if let Some(plan) = floor_plan::plan_of(world, item) {
        breakable::mark(world, assets, plan, &results, &keys);
    }
    // The unseen walls under railings' handrails (`floor_plan::railings`'
    // `RailGuard`, and a balcony's `BalconyGuard`) stop characters only:
    // bullets, raycasts, the camera, thrown things and sound pass between
    // the balusters. In a breakable plan a guard stands until its handrail
    // breaks, then is left out with it, so people can go through the gap.
    for &id in &results {
        if world
            .get(id)
            .is_some_and(|part| breakable::is_guard(part.name()))
        {
            stops_characters_only(world, id);
        }
    }
    let results = breakable::left_out(world, item, results, &keys, &fallen);
    match door {
        Some((plan, layout)) => {
            let prompt = plan
                .openings
                .iter()
                .find(|o| o.id == item)
                .and_then(|opening| doors::add_prompt(world, opening, &results));
            doors.rig(item, plan, layout, results.clone(), prompt);
        }
        None => doors.forget(item),
    }
    let mut results = results;
    results.extend(add_door_lights(world, item, lights));
    results.extend(add_stains(world, assets, item, stains));
    (results, models, problem)
}

/// A swept piece's model, by its id, with its material file.
type SweptVariant = (String, String, std::sync::Arc<building::Swept>);

/// Each of `blocks`' swept pieces made into a model of its own (pieces
/// sharing one solid, as a railing's turned balusters do, share its
/// model) and drawn by it: the models' ids, the ones with a material file
/// (for [`set_variants`]), and what went wrong with one, if anything.
fn swept_models(
    assets: &Assets,
    blocks: &mut [Block],
) -> (Vec<String>, Vec<SweptVariant>, Option<String>) {
    let (mut models, mut variants, mut problem) = (Vec::new(), Vec::new(), None);
    // Pieces sharing one solid (a railing's turned balusters) share its
    // model.
    let mut shared: Vec<(std::sync::Arc<building::Swept>, String)> = Vec::new();
    for block in blocks.iter_mut() {
        let Look::Swept(swept) = &block.look else {
            continue;
        };
        if let Some((_, id)) = shared
            .iter()
            .find(|(s, _)| std::sync::Arc::ptr_eq(s, swept))
        {
            block.look = Look::Model(id.clone());
            continue;
        }
        let original = swept.clone();
        // (A moulding's maps were turned to run along it as it was swept,
        // `floor_plan::sweeps::swept`.)
        let swept = swept.clone();
        // A finish's relief is drawn near only: simplifying it first would
        // be thrown away.
        let relief = block.name == "Relief";
        let dressing = floor_plan::DRESSING_PARTS.contains(&block.name);
        match swept_model(&swept, !relief && !dressing) {
            Ok(mut model) => {
                if relief {
                    drawn_near_only(&mut model);
                    model.drawn_within =
                        floor_plan::relief_drawn_within(swept.variant.as_deref());
                }
                // A window's curtains and blinds: in folds near, one flat
                // piece from about 25 m, nothing past 120 m.
                if dressing {
                    dress_far(&mut model, &swept.body);
                    model.drawn_within = floor_plan::DRESSING_DRAWN;
                }
                let id = format!(
                    ":runtime/swept{}.glb",
                    NEXT_MODEL.fetch_add(1, Ordering::Relaxed)
                );
                assets.insert(&id, model);
                block.look = Look::Model(id.clone());
                shared.push((original, id.clone()));
                if let Some(variant) = &swept.variant {
                    variants.push((id.clone(), variant.clone(), swept.clone()));
                }
                models.push(id);
            }
            Err(why) => problem = Some(format!("A floor plan {} {why}.", block.name)),
        }
    }
    (models, variants, problem)
}

/// Gives the MeshParts among `results` drawing one of `variants`' models
/// its material file, tinted by its colour as a Part's Color tints one.
fn set_variants(world: &mut World, results: &[InstanceId], variants: &[SweptVariant]) {
    for &id in results {
        let mesh = world
            .get(id)
            .and_then(|part| part.property("MeshId"))
            .cloned();
        if let Some(Value::String(mesh)) = mesh
            && let Some((_, variant, swept)) = variants.iter().find(|(model, ..)| *model == mesh)
        {
            let _ = world.set_property(id, "MaterialVariant", Value::String(variant.clone()));
            let tint = axcenity_core::material_value_attribute(
                &swept.material.model_material_name(),
                "tint",
            );
            let _ = world.set_attribute(id, &tint, Some(Value::Color3(swept.color)));
            // As see-through as the piece (glass), whether the file
            // or the model's own material draws it (`swept_model`).
            if swept.transparency > 0.0 {
                let _ = world.set_property(
                    id,
                    "Transparency",
                    Value::Number(swept.transparency.into()),
                );
            }
        }
    }
}

/// `blocks` (a building tool's, such as a road's fence) added under
/// `parent`, colliding if `can_collide`, their swept pieces made into
/// models of their own: the parts, the models, and what went wrong with
/// one, if anything.
/// Makes the part `id` a wall only characters bump into
/// ([`axcenity_core::STOPS_CHARACTERS`]): nothing else collides with,
/// finds, touches or is shaded by it.
fn stops_characters_only(world: &mut World, id: InstanceId) {
    for name in ["CanCollide", "CanQuery", "CanTouch", "CastShadow"] {
        let _ = world.set_property(id, name, Value::Bool(false));
    }
    let _ = world.set_attribute(id, axcenity_core::STOPS_CHARACTERS, Some(Value::Bool(true)));
}

/// Marks `parts` as wood painted over (`weathering::UNDER_PAINT`), so
/// where a Weathering peels their paint, wood shows, not plaster.
pub(crate) fn under_paint_wood(world: &mut World, parts: &[InstanceId]) {
    use axcenity_core::weathering::{UNDER_PAINT, Underlayer};
    for &id in parts {
        let wood = Value::String(Underlayer::Wood.name().into());
        let _ = world.set_attribute(id, UNDER_PAINT, Some(wood));
    }
}

/// Marks the painted pieces of `parts` (those of Plastic or SmoothPlastic,
/// and its swept models: a fixture's casing and guards, not its concrete
/// pad, glass or bare metal) as painted steel (`weathering::UNDER_PAINT`).
fn under_paint_steel(world: &mut World, parts: &[InstanceId]) {
    use axcenity_core::Material;
    use axcenity_core::weathering::{UNDER_PAINT, Underlayer};
    for &id in parts {
        let painted = world.get(id).is_some_and(|part| {
            match part.property("Material").and_then(Value::as_material) {
                Some(material) => matches!(material, Material::Plastic | Material::SmoothPlastic),
                None => part.class() == ClassName::MeshPart,
            }
        });
        if painted {
            let steel = Value::String(Underlayer::Steel.name().into());
            let _ = world.set_attribute(id, UNDER_PAINT, Some(steel));
        }
    }
}

pub(crate) fn add_built_blocks(
    world: &mut World,
    assets: &Assets,
    parent: InstanceId,
    mut blocks: Vec<Block>,
    can_collide: bool,
) -> (Vec<InstanceId>, Vec<String>, Option<String>) {
    let (models, variants, problem) = swept_models(assets, &mut blocks);
    blocks.retain(|block| !matches!(block.look, Look::Swept(_)));
    let results = add_blocks(world, parent, blocks, Value::Bool(can_collide));
    set_variants(world, &results, &variants);
    (results, models, problem)
}

/// How high the sun stands (the sine of its height over the horizon)
/// when porch lights come on in the evening and go off in the morning:
/// about 5°, a little before sunset and after sunrise.
pub const PORCH_LIGHTS_SUN: f64 = 0.08;

/// Whether the sun in `world` is down far enough for lights switched on
/// from dusk to dawn to be on.
pub fn after_dusk(world: &World) -> bool {
    let lighting = world.lighting();
    world
        .get(lighting)
        .map_or(1.0, |lighting| axcenity_core::sun::lighting_sun(lighting)[1])
        < PORCH_LIGHTS_SUN
}

/// Switches every door's porch lights (the PlanOpenings among
/// `generators`) on from dusk to dawn and off by day, as Lighting's sun
/// says (`ClockTime`, `SunMode` and the rest), as a porch light on a
/// dusk-to-dawn sensor does. Only what changes is set.
fn porch_lights_by_daylight(world: &mut World, generators: &[InstanceId]) {
    let on = Value::Bool(after_dusk(world));
    let lights: Vec<InstanceId> = generators
        .iter()
        .filter_map(|&id| world.get(id))
        .filter(|door| door.class() == ClassName::PlanOpening)
        .flat_map(|door| door.children().iter().copied())
        .filter(|&id| {
            world.get(id).is_some_and(|light| {
                light.name() == "PorchLight" && light.property("Enabled") != Some(&on)
            })
        })
        .collect();
    for light in lights {
        let _ = world.set_property(light, "Enabled", on.clone());
    }
}

/// `lights` on `plan`, in the world.
fn in_world(plan: &floor_plan::Plan, lights: Vec<floor_plan::DoorLight>) -> Vec<floor_plan::DoorLight> {
    lights
        .into_iter()
        .map(|light| floor_plan::DoorLight {
            at: plan.to_world(Vec2::new(light.at.x, light.at.z), light.at.y),
            toward: light.toward.map(|t| {
                plan.to_world(Vec2::new(t.x, t.z), t.y) - plan.to_world(Vec2::ZERO, 0.0)
            }),
            ..light
        })
        .collect()
}

/// How weathered `item` (a floor plan's) is for its stains: the
/// governing Weathering's grime, rust and damp at its Age (rust and damp
/// grown by Lighting's Climate when it follows it). None without one.
fn wear_shares(world: &World, item: InstanceId) -> floor_plan::WearShares {
    use axcenity_core::weathering::{
        ClimateGrowth, Weathering, governing, onset, world_climate_growth,
    };
    let Some(weathering) = governing(world, item)
        .and_then(|id| world.get(id))
        .map(Weathering::read)
    else {
        return floor_plan::WearShares::default();
    };
    if !weathering.enabled {
        return floor_plan::WearShares::default();
    }
    let climate = if weathering.follows_climate {
        world_climate_growth(world)
    } else {
        ClimateGrowth::NONE
    };
    let [_, damp, rust, _, grime] = onset(weathering.age);
    let share = |amount: f64| amount.clamp(0.0, 1.0) as f32;
    floor_plan::WearShares {
        grime: share(weathering.grime * grime),
        rust: share(weathering.rust * rust * climate.rust),
        damp: share(weathering.damp * damp * climate.damp),
    }
}

/// `stains` on `plan`, in the world.
fn in_world_stains(
    plan: &floor_plan::Plan,
    stains: Vec<floor_plan::Stain>,
) -> Vec<floor_plan::Stain> {
    stains
        .into_iter()
        .map(|stain| {
            let facing = plan.to_world(stain.facing, 0.0) - plan.to_world(Vec2::ZERO, 0.0);
            floor_plan::Stain {
                middle: plan.to_world(Vec2::new(stain.middle.x, stain.middle.z), stain.middle.y),
                facing: Vec2::new(facing.x, facing.z),
                ..stain
            }
        })
        .collect()
}

/// `stains` as projected decals in `item`, named Wear, their pictures
/// made in `assets` the first time (in memory, never files).
fn add_stains(
    world: &mut World,
    assets: &Assets,
    item: InstanceId,
    stains: Vec<floor_plan::Stain>,
) -> Vec<InstanceId> {
    stains
        .into_iter()
        .filter_map(|stain| {
            let texture = floor_plan::stain_texture(stain.kind, stain.picture);
            if !assets.has_texture(&texture) {
                let (w, h, pixels) = floor_plan::stain_picture(stain.kind, stain.picture);
                assets.put_texture(&texture, axcenity_assets::Image::new(w, h, pixels));
            }
            // Its picture faces out of the surface it's on, upright.
            let yaw = (-stain.facing.x).atan2(-stain.facing.y).to_degrees();
            add_instance(
                world,
                item,
                ClassName::ProjectedDecal,
                "Wear",
                vec![
                    ("Texture", Value::String(texture)),
                    ("Position", Value::Vector3(vector3(stain.middle))),
                    ("Orientation", Value::Vector3(Vector3::new(0.0, yaw, 0.0))),
                    ("Size", Value::Vector3(vector3(stain.size))),
                    (
                        "Transparency",
                        Value::Number(f64::from(1.0 - stain.strength)),
                    ),
                    // Only on what faces about the way its wall does.
                    ("FadeAngle", Value::Number(50.0)),
                    ("Roughness", Value::Number(0.85)),
                ],
            )
        })
        .collect()
}

/// The lights a door's porch lights or a lamp shine, in the world, in
/// `item`: free PointLights (a lantern's, a ceiling light's) or
/// SpotLights (a cylinder's), named PorchLight (a door's) or LampLight,
/// casting shadows. Never part of the door's moving rig.
fn add_door_lights(
    world: &mut World,
    item: InstanceId,
    lights: Vec<floor_plan::DoorLight>,
) -> Vec<InstanceId> {
    // A lamp's own (a PlanFixture's or PlanCeilingLight's), switched by
    // its Switch as it's made, not by `porch_lights_by_daylight`.
    let name = match world.get(item).map(|i| i.class()) {
        Some(ClassName::PlanOpening) => "PorchLight",
        _ => "LampLight",
    };
    lights
        .into_iter()
        .filter_map(|light| {
            let mut properties = vec![("Position", Value::Vector3(vector3(light.at)))];
            if let Some(toward) = light.toward {
                properties.push(("Direction", Value::Vector3(vector3(toward))));
                properties.push(("Angle", Value::Number(light.angle)));
                // A beam fading from its middle out, as a frosted lens's
                // does, with no edge on the wall.
                properties.push(("ConeSoftness", Value::Number(1.0)));
            }
            properties.extend([
                ("Range", Value::Number(light.range)),
                ("Brightness", Value::Number(light.brightness)),
                ("Lumens", Value::Number(light.lumens)),
                ("Temperature", Value::Number(light.kelvin)),
                // The house shadows it (so it doesn't light the rooms
                // inside); its own fixture doesn't.
                ("Shadows", Value::Bool(true)),
                ("ShadowStart", Value::Number(light.shadow_start)),
                ("SourceRadius", Value::Number(light.source_radius)),
            ]);
            let class = if light.toward.is_some() {
                ClassName::SpotLight
            } else {
                ClassName::PointLight
            };
            add_instance(world, item, class, name, properties)
        })
        .collect()
}

/// A swept floor plan piece's model, drawn with its material and colour:
/// the built-in look by its name, as a sketch solid's. With simpler copies
/// to draw far away, if `copies`.
fn swept_model(swept: &building::Swept, copies: bool) -> Result<axcenity_assets::Model, String> {
    use axcenity_assets::{AlphaMode, ModelMaterial, srgb_to_linear};
    let preset = swept.material.preset();
    // A part's Color is sRGB; a model's colours are linear light.
    let [r, g, b] = [swept.color.r, swept.color.g, swept.color.b].map(srgb_to_linear);
    let material = ModelMaterial {
        name: swept.material.model_material_name(),
        // As a part's Transparency takes from its material's opacity. A
        // piece with a material file takes it from its MeshPart's
        // Transparency instead (`set_variants`), file or none.
        base_color: [
            r,
            g,
            b,
            match swept.variant {
                Some(_) => preset.opacity,
                None => preset.opacity * (1.0 - swept.transparency.clamp(0.0, 1.0)),
            },
        ],
        metalness: preset.metalness as f32,
        roughness: preset.roughness as f32,
        emissive: if preset.glows { [r, g, b] } else { [0.0; 3] },
        alpha_mode: if preset.opacity < 1.0 || swept.transparency > 0.0 {
            AlphaMode::Blend
        } else {
            AlphaMode::Opaque
        },
        ..ModelMaterial::default()
    };
    // Wire: kept a pixel wide far away and faded there, dull as weathered
    // galvanizing is. (Its own name: a built-in material's name would draw
    // that material's look over it.)
    let material = match &swept.wire {
        Some(wire) => ModelMaterial {
            name: "Wire".to_owned(),
            wire_radius: wire.radius,
            metalness: material.metalness.min(0.45),
            roughness: material.roughness.max(0.55),
            ..material
        },
        None => material,
    };
    // Dull metal: weathered galvanizing, not the built-in Metal's polish,
    // which mirrors the sky. (Its own name, as above.)
    let material = if swept.dull && swept.wire.is_none() {
        ModelMaterial {
            name: "Galvanized".to_owned(),
            metalness: material.metalness.min(0.6),
            roughness: material.roughness.max(0.55),
            ..material
        }
    } else {
        material
    };
    let body = &swept.body;
    let mut primitive = axcenity_assets::Primitive::new(
        body.positions.clone(),
        body.normals.clone(),
        body.uvs.clone(),
        body.indices.clone(),
        material,
    );
    // A material file (its MaterialVariant) can bring a normal map, which
    // tips the surface along the way the texture's U and V run on it: so
    // the model carries those directions, from its texture coordinates.
    // Without them every corner took one fixed direction, so a roof slab
    // whose shingles run the other way lit its courses' edges the wrong
    // way round, and a slope cut round a chimney showed a straight break
    // where such a slab met its neighbouring wedges.
    if swept.variant.is_some() && !body.uvs.is_empty() {
        primitive.tangents =
            axcenity_assets::tangents(&body.positions, &body.normals, &body.uvs, &body.indices);
    }
    let pieces = body.pieces.clone();
    // Wire gives its own simpler copies (the simplifier would merge its
    // wires' corners into blobs).
    let mut model = if copies && swept.wire.is_none() {
        axcenity_assets::Model::from_primitives_with_copies(vec![primitive], pieces)
    } else {
        axcenity_assets::Model::from_primitives_with_collision(vec![primitive], pieces)
    }
    .map_err(|err| format!("can't be made: {err:?}"))?;
    if let Some(wire) = &swept.wire {
        let (center, size) = (model.center, model.size);
        let full = &mut model.primitives[0];
        full.lods = wire
            .simpler
            .iter()
            .map(|simpler| fitted_copy(simpler, &center, &size, &full.material))
            .collect();
        // Farthest off, the haze in its place: a second primitive drawn
        // only at the level past the wire's last.
        if let Some(haze) = &wire.haze {
            full.lods.push(nothing(full));
            // With a picture of the wire, its alpha gives the share
            // covered and the sheet is matte (the wire's glints average
            // away: a flat shiny sheet reads as frosted glass); without,
            // the colour's.
            let pictured = haze.pattern.is_some();
            let opacity = if pictured { 0.999 } else { haze.opacity };
            let (metalness, roughness) = if pictured {
                (0.0, 1.0)
            } else {
                (full.material.metalness, full.material.roughness)
            };
            let material = axcenity_assets::ModelMaterial {
                name: "WireHaze".to_owned(),
                base_color: {
                    let [r, g, b, _] = full.material.base_color;
                    [r, g, b, opacity.clamp(0.0, 0.999)]
                },
                alpha_mode: AlphaMode::Blend,
                double_sided: true,
                wire_radius: 0.0,
                base_color_texture: haze.pattern.as_ref().map(|picture| picture.0.clone()),
                metalness,
                roughness,
                ..full.material.clone()
            };
            let sheet = fitted_copy(&haze.sheet, &center, &size, &material);
            let mut far = nothing(&sheet);
            far.lods = (0..wire.simpler.len()).map(|_| nothing(&sheet)).collect();
            far.lods.push(sheet);
            model.primitives.push(far);
        }
    }
    Ok(model)
}

/// A window dressing sheet's simpler copies: itself while it's more than
/// a twentieth of the screen high, then [`floor_plan::flat_sheet`].
fn dress_far(model: &mut axcenity_assets::Model, body: &axcenity_mesh_edit::profile::Body) {
    let Some(flat) = floor_plan::flat_sheet(body) else {
        return;
    };
    let (center, size) = (model.center, model.size);
    let full = &mut model.primitives[0];
    let near = || fitted_copy(body, &center, &size, &full.material);
    let far = fitted_copy(&flat, &center, &size, &full.material);
    full.lods = vec![near(), near(), far];
}

/// One triangle with no area in `primitive`'s material: nothing drawn,
/// though every mesh path still has a mesh. A small primitive (a haze's
/// sheet) keeps its corners, so it's sized as the sheet is.
pub(crate) fn nothing(primitive: &axcenity_assets::Primitive) -> axcenity_assets::Primitive {
    let (positions, normals, uvs) = if (3..=8).contains(&primitive.positions.len()) {
        (
            primitive.positions.clone(),
            primitive.normals.clone(),
            primitive.uvs.clone(),
        )
    } else {
        let corner = primitive.positions.first().copied().unwrap_or_default();
        (vec![corner; 3], vec![[0.0, 0.0, 1.0]; 3], vec![[0.0, 0.0]; 3])
    };
    let corners = positions.len();
    let mut nothing =
        axcenity_assets::Primitive::new(positions, normals, uvs, vec![0, 0, 0], primitive.material.clone());
    nothing.tangents = vec![[1.0, 0.0, 0.0, 1.0]; corners];
    nothing
}

/// `body` as a simpler copy of a model fitted into the unit cube from
/// `center` and `size` (as `Model` keeps them), in `material`.
fn fitted_copy(
    body: &axcenity_mesh_edit::profile::Body,
    center: &[f32; 3],
    size: &[f32; 3],
    material: &axcenity_assets::ModelMaterial,
) -> axcenity_assets::Primitive {
    let (center, size) = (glam::Vec3::from(*center), glam::Vec3::from(*size));
    // A flat axis was left as it was (`Model::size` 0 there).
    let flat = size.cmple(glam::Vec3::splat(1e-6));
    let scale = glam::Vec3::select(flat, glam::Vec3::ONE, size.recip());
    let normal_scale = glam::Vec3::select(flat, glam::Vec3::ONE, size);
    axcenity_assets::Primitive::new(
        body.positions
            .iter()
            .map(|&p| ((glam::Vec3::from(p) - center) * scale).to_array())
            .collect(),
        body.normals
            .iter()
            .map(|&n| {
                (glam::Vec3::from(n) * normal_scale)
                    .normalize_or_zero()
                    .to_array()
            })
            .collect(),
        body.uvs.clone(),
        body.indices.clone(),
        material.clone(),
    )
}

/// Gives `model` (a finish's relief: siding courses, bricks, stones) an
/// empty simpler copy, so the renderer draws it only while it's big on
/// screen (its ball over 0.3 of the screen's height, `render`'s first
/// `LOD_SCREEN_SIZES`: out to about 19 m for a 7 by 3.5 m wall face,
/// where a brick's 1 cm is about a pixel at 1080p) and the flat textured
/// skin under it carries the look from there. A brick wall face is
/// ~21,000 triangles; a street of brick houses would draw millions far
/// away for nothing. A square of bricks or stones is also left out
/// altogether past `floor_plan::relief_drawn_within`, where even its empty
/// copy would cost a draw.
fn drawn_near_only(model: &mut axcenity_assets::Model) {
    for primitive in &mut model.primitives {
        let Some(&corner) = primitive.positions.first() else {
            continue;
        };
        // One triangle with no area: nothing drawn, and every mesh path
        // still has a mesh to draw.
        let mut nothing = axcenity_assets::Primitive::new(
            vec![corner; 3],
            vec![[0.0, 0.0, 1.0]; 3],
            vec![[0.0, 0.0]; 3],
            vec![0, 1, 2],
            primitive.material.clone(),
        );
        nothing.tangents = vec![[1.0, 0.0, 0.0, 1.0]; 3];
        primitive.lods = vec![nothing];
    }
}

/// Each terrain's identity and edit count, so scatters stand on the
/// ground again after it's sculpted or flattened.
fn terrain_signature(world: &World) -> Vec<(u64, u64)> {
    world
        .all_below(world.workspace(), |class| class == ClassName::Terrain)
        .into_iter()
        .filter_map(|id| world.terrain(id))
        .map(|data| (data.uid(), data.revision()))
        .collect()
}

/// The curve of the Spline `generator` is in.
pub(crate) fn curve_of(world: &World, generator: InstanceId) -> Option<SplineCurve> {
    SplineCurve::of(world, world.get(generator)?.parent()?)
}

pub(crate) type Outcome = (Vec<InstanceId>, Vec<String>, Option<String>);

/// A SplineMesh's pieces: MeshParts named Piece1, Piece2, … along the
/// curve, each with its own bent model.
fn make_pieces(world: &mut World, assets: &Assets, generator: InstanceId) -> Outcome {
    let Some(instance) = world.get(generator) else {
        return (Vec::new(), Vec::new(), None);
    };
    let name = instance.name().to_owned();
    let Some(mesh_id) = model_ids(instance).pop() else {
        return (Vec::new(), Vec::new(), None);
    };
    let size = vector(instance, "Size").abs();
    let look: Vec<(&str, Value)> = ["MaterialVariant", "CanCollide", "CastShadow"]
        .into_iter()
        .filter_map(|key| Some((key, instance.property(key)?.clone())))
        .collect();
    let Some(source) = assets.model_blocking(&mesh_id) else {
        let problem = format!("The SplineMesh `{name}` can't load its model `{mesh_id}`.");
        return (Vec::new(), Vec::new(), Some(problem));
    };
    let Some(curve) = curve_of(world, generator) else {
        return (Vec::new(), Vec::new(), None);
    };
    let mut results = Vec::new();
    let mut models = Vec::new();
    for (i, piece) in bend(&curve, &source, size).into_iter().enumerate() {
        let model_id = format!(
            ":runtime/spline{}.glb",
            NEXT_MODEL.fetch_add(1, Ordering::Relaxed)
        );
        let piece_size = Vec3::from(piece.model.size);
        assets.insert(&model_id, piece.model);
        let mut properties = vec![
            ("Anchored", Value::Bool(true)),
            ("MeshId", Value::String(model_id.clone())),
            ("Position", Value::Vector3(vector3(piece.center))),
            ("Size", Value::Vector3(vector3(piece_size))),
        ];
        properties.extend(look.iter().cloned());
        if let Some(id) = add_result(world, generator, &format!("Piece{}", i + 1), properties) {
            results.push(id);
        }
        models.push(model_id);
    }
    (results, models, None)
}

/// A SplineScatter's models: MeshParts named after their files.
fn make_scatter(
    world: &mut World,
    assets: &Assets,
    generator: InstanceId,
    spots: &mut Vec<(InstanceId, Placed)>,
) -> Outcome {
    let Some(instance) = world.get(generator) else {
        return (Vec::new(), Vec::new(), None);
    };
    let name = instance.name().to_owned();
    let (removed, moved) = scatter::hand_edits(instance);
    let number = |key| {
        instance
            .property(key)
            .and_then(Value::as_number)
            .unwrap_or(0.0) as f32
    };
    let flag = |key| instance.property(key) == Some(&Value::Bool(true));
    let pair = |key| {
        instance
            .property(key)
            .and_then(Value::as_vector2)
            .map_or(Vec2::ONE, |v| Vec2::new(v.x, v.y))
    };
    let settings = Settings {
        models: model_ids(instance),
        seed: instance
            .property("Seed")
            .and_then(Value::as_number)
            .unwrap_or(0.0) as i64 as u64,
        spacing: number("Spacing"),
        fill_inside: flag("FillInside"),
        density: number("Density"),
        rotation: pair("RotationRange"),
        scale: pair("ScaleRange"),
        offset: number("Offset"),
        align: flag("AlignToSurface"),
        max_slope: number("MaxSlope"),
        removed,
        moved,
    };
    let can_collide = instance
        .property("CanCollide")
        .cloned()
        .unwrap_or(Value::Bool(true));
    let Some(curve) = curve_of(world, generator) else {
        return (Vec::new(), Vec::new(), None);
    };
    spots.clear();
    let missing: Vec<&String> = settings
        .models
        .iter()
        .filter(|model| assets.model_blocking(model).is_none())
        .collect();
    let problem = (!missing.is_empty()).then(|| {
        let list: Vec<String> = missing.iter().map(|m| format!("`{m}`")).collect();
        format!("The SplineScatter `{name}` can't load {}.", list.join(", "))
    });
    let surfaces = Surfaces::of(world, assets);
    let placed = layout(
        &curve,
        &settings,
        |model| assets.model_blocking(model).map(|m| Vec3::from(m.size)),
        |point| surfaces.below(point),
    );
    let mut results = Vec::new();
    for spot in placed {
        let stem = spot
            .model
            .rsplit('/')
            .next()
            .and_then(|file| file.split('.').next())
            .filter(|stem| !stem.is_empty())
            .unwrap_or("Model")
            .to_owned();
        let properties = vec![
            ("Anchored", Value::Bool(true)),
            ("MeshId", Value::String(spot.model.clone())),
            ("Position", Value::Vector3(vector3(spot.position))),
            (
                "Orientation",
                Value::Vector3(orientation_from_rotation(spot.rotation)),
            ),
            ("Size", Value::Vector3(vector3(spot.size))),
            ("CanCollide", can_collide.clone()),
        ];
        if let Some(id) = add_result(world, generator, &stem, properties) {
            results.push(id);
            spots.push((id, spot));
        }
    }
    (results, Vec::new(), problem)
}

/// A BuildingGenerator's building: Parts, and MeshParts for its module
/// models.
fn make_building(world: &mut World, assets: &Assets, generator: InstanceId) -> Outcome {
    let Some(instance) = world.get(generator) else {
        return (Vec::new(), Vec::new(), None);
    };
    let name = instance.name().to_owned();
    let settings = BuildingSettings::of(instance);
    let can_collide = instance
        .property("CanCollide")
        .cloned()
        .unwrap_or(Value::Bool(true));
    let missing: Vec<String> = settings
        .models()
        .into_iter()
        .filter(|model| assets.model_blocking(model).is_none())
        .map(|model| format!("`{model}`"))
        .collect();
    let problem = (!missing.is_empty()).then(|| {
        format!(
            "The BuildingGenerator `{name}` can't load {}.",
            missing.join(", ")
        )
    });
    let Some(footprint) = Footprint::of(world, generator) else {
        return (Vec::new(), Vec::new(), problem);
    };
    let results = add_blocks(world, generator, plan(&footprint, &settings), can_collide);
    (results, Vec::new(), problem)
}

/// Anchored Parts (and MeshParts, for module models) in `generator`, one
/// for each of `blocks`.
fn add_blocks(
    world: &mut World,
    generator: InstanceId,
    blocks: Vec<Block>,
    can_collide: Value,
) -> Vec<InstanceId> {
    let mut results = Vec::new();
    for block in blocks {
        let mut properties = vec![
            ("Anchored", Value::Bool(true)),
            ("Position", Value::Vector3(vector3(block.center))),
            (
                "Orientation",
                Value::Vector3(orientation_from_rotation(block.rotation)),
            ),
            ("Size", Value::Vector3(vector3(block.size))),
            ("CanCollide", can_collide.clone()),
        ];
        let class = match block.look {
            Look::Model(model) => {
                properties.push(("MeshId", Value::String(model)));
                ClassName::MeshPart
            }
            // Made into models first (`make_plan_item`); none get here.
            Look::Swept(_) => continue,
            Look::Part {
                wedge,
                material,
                color,
                transparency,
                place,
                variant,
            } => {
                if wedge {
                    properties.push(("Shape", Value::PartType(PartType::Wedge)));
                }
                if let Some(place) = place {
                    properties.push(("TextureRotation", Value::Number(place.degrees.into())));
                    properties.push((
                        "TextureOffset",
                        Value::Vector2(Vector2::new(place.offset.x, place.offset.y)),
                    ));
                }
                properties.push(("Material", Value::Material(material)));
                if let Some(variant) = variant {
                    properties.push(("MaterialVariant", Value::String(variant)));
                }
                properties.push(("Color", Value::Color3(color)));
                if transparency > 0.0 {
                    properties.push(("Transparency", Value::Number(transparency.into())));
                }
                ClassName::Part
            }
        };
        if let Some(id) = add_instance(world, generator, class, block.name, properties) {
            results.push(id);
        }
    }
    results
}

/// A new MeshPart named `name` with `properties`, in `generator`.
pub(crate) fn add_result(
    world: &mut World,
    generator: InstanceId,
    name: &str,
    properties: Vec<(&str, Value)>,
) -> Option<InstanceId> {
    add_instance(world, generator, ClassName::MeshPart, name, properties)
}

/// A new `class` named `name` with `properties`, in `generator`.
pub(crate) fn add_instance(
    world: &mut World,
    generator: InstanceId,
    class: ClassName,
    name: &str,
    properties: Vec<(&str, Value)>,
) -> Option<InstanceId> {
    let id = world.create(class).ok()?;
    let _ = world.set_name(id, name);
    for (key, value) in properties {
        let _ = world.set_property(id, key, value);
    }
    if world.set_parent(id, Some(generator)).is_err() {
        let _ = world.destroy(id);
        return None;
    }
    Some(id)
}

fn vector(instance: &axcenity_core::Instance, name: &str) -> Vec3 {
    instance
        .property(name)
        .and_then(Value::as_vector3)
        .map(v3)
        .unwrap_or(Vec3::ONE)
}

pub(crate) fn v3(v: Vector3) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

pub(crate) fn vector3(v: Vec3) -> Vector3 {
    Vector3::new(v.x, v.y, v.z)
}

/// The rotation a part's `Orientation` (degrees; Z, then X, then Y)
/// stands for.
pub fn rotation_from_orientation(orientation: Vec3) -> Quat {
    let [x, y, z] = orientation.to_array().map(f32::to_radians);
    Quat::from_euler(EulerRot::YXZ, y, x, z)
}

/// The `Orientation` (degrees) of `rotation`, each angle rounded to 3
/// decimals as the editor shows them.
pub fn orientation_from_rotation(rotation: Quat) -> Vector3 {
    let (y, x, z) = rotation.to_euler(EulerRot::YXZ);
    let tidy = |radians: f32| (radians.to_degrees() * 1000.0).round() / 1000.0 + 0.0;
    Vector3::new(tidy(x), tidy(y), tidy(z))
}

/// How far beside a road's widest point a block may stand and still count
/// for it (`part_tops`): its walls, props and kerbs reach a little past its
/// width.
const PATH_BLOCK_REACH: f32 = 30.0;

/// The box, seen from above (world X and Z), round the Bezier controls of
/// the Spline the TerrainPath `id` is in: its curve stays within it.
/// The boxes seen from above of each stretch of the TerrainPath `id`'s
/// Spline (between two points, with their curve handles; round to the
/// first for a ring), grown by `grow`. None for a Spline with no points.
fn stretch_boxes(world: &World, id: InstanceId, grow: f32) -> Vec<(Vec2, Vec2)> {
    let Some(spline) = world
        .get(id)
        .and_then(|path| path.parent())
        .and_then(|parent| world.get(parent))
    else {
        return Vec::new();
    };
    let points: Vec<axcenity_core::spline::ControlPoint> = spline
        .children()
        .iter()
        .filter_map(|&child| axcenity_core::spline::ControlPoint::of(world, child))
        .collect();
    let closed = spline.property("Closed") == Some(&Value::Bool(true));
    let controls = axcenity_core::spline::bezier_controls(&points, closed);
    let flat = |p: axcenity_core::Vector3| Vec2::new(p.x, p.z);
    let grow = Vec2::splat(grow);
    let n = points.len();
    if n == 1 {
        let p = flat(points[0].position);
        return vec![(p - grow, p + grow)];
    }
    let stretches = if closed { n } else { n.saturating_sub(1) };
    (0..stretches)
        .map(|i| {
            let (a, b) = (points[i].position, points[(i + 1) % n].position);
            let corners = [flat(a), flat(b)]
                .into_iter()
                .chain(controls.get(i).into_iter().flatten().map(|&c| flat(c)));
            let (min, max) = corners.fold(
                (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)),
                |(min, max), p| (min.min(p), max.max(p)),
            );
            (min - grow, max + grow)
        })
        .collect()
}

fn path_reach(world: &World, id: InstanceId) -> Option<(Vec2, Vec2)> {
    let spline = world.get(world.get(id)?.parent()?)?;
    let points: Vec<axcenity_core::spline::ControlPoint> = spline
        .children()
        .iter()
        .filter_map(|&child| axcenity_core::spline::ControlPoint::of(world, child))
        .collect();
    let closed = spline.property("Closed") == Some(&Value::Bool(true));
    let controls = axcenity_core::spline::bezier_controls(&points, closed);
    let mut corners = points
        .iter()
        .map(|point| point.position)
        .chain(controls.into_iter().flatten())
        .map(|p| Vec2::new(p.x, p.z));
    let first = corners.next()?;
    Some(corners.fold((first, first), |(min, max), p| (min.min(p), max.max(p))))
}
