//! Clicking on the plants, props and models a terrain holds (painted with
//! the Scatter pane or placed by its scatter rules), which aren't Instances
//! and so aren't parts [`crate::pick`] can find (Paul 2026-12-29: "I am not
//! able to specifically click items in terrain like bushes grass trees").
//!
//! Each plant is picked by its box as drawn: a model's box from its file,
//! a built-in plant's or prop's from its pieces, turned, leaned, scaled and
//! sunk as `foliage.rs` draws it. A plant much taller than wide (a tree) is
//! two boxes, its stems (the lower part, a quarter of its width) and its
//! crown, so a click beside a trunk under the leaves goes past it, as the
//! Scatter pane's keep-out test shapes plants (`terrain::keep_out`). So is
//! a broad tall tree such as the Tree Studio's Maple (about 19 high and as
//! wide): picked as one box from the ground up, it took every click on the
//! ground or a bush up to 9 units from its trunk (the forest walk,
//! 2026-12-29).

use std::collections::HashMap;

use axcenity_assets::{Assets, Slot};
use axcenity_core::{ClassName, FoliageInstance, FoliageSource, InstanceId, TerrainData, World};
use axcenity_render::glam::{Mat4, Quat, Vec2, Vec3};
use axcenity_terrain::Placement;

use crate::pick::{Ray, box_reach, box_sides, in_box_sides};

/// The share of a tree's height that is its stems.
const STEMS: f32 = 0.4;
/// How much of a tree's width its stems take up.
const STEM_WIDTH: f32 = 0.25;
/// A plant this many times taller than wide is picked as stems and crown.
const SLENDER: f32 = 1.3;
/// So is one taller than this, in units, and at least `BROAD` times as
/// tall as wide: a broad tree, not a bush or a rock.
const TREE_TALL: f32 = 8.0;
const BROAD: f32 = 0.6;
/// A tree's stems are at most this share of its height wide, so a broad
/// tree's aren't a quarter of its crown.
const STEM_OF_HEIGHT: f32 = 0.15;

/// One plant on a terrain, as the editor selects it: painted ones are in
/// the terrain's foliage list, generated ones were placed by its rules.
/// `instance` is what it was when picked; [`find_plant`] gives what it is.
#[derive(Clone, Debug, PartialEq)]
pub struct PlantRef {
    pub terrain: InstanceId,
    pub painted: bool,
    pub instance: FoliageInstance,
}

/// Where a ray first meets a plant.
#[derive(Clone, Debug, PartialEq)]
pub struct PlantHit {
    pub plant: PlantRef,
    /// How far along the ray, in units.
    pub distance: f32,
}

/// A plant's boxes in the world, each the transform of the unit cube.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlantBoxes {
    /// Its whole box, for the selection box and box selection.
    pub whole: Mat4,
    /// What a click hits: the whole box, or its stems and its crown.
    pub parts: [Option<Mat4>; 2],
}

/// The local boxes (lowest and highest corner, in units at scale 1, the
/// ground under it at the origin) of the sources asked about, each worked
/// out once. A model still loading has none.
pub struct PlantSizes<'a> {
    assets: &'a Assets,
    models: HashMap<String, Option<(Vec3, Vec3)>>,
}

impl<'a> PlantSizes<'a> {
    pub fn new(assets: &'a Assets) -> Self {
        Self {
            assets,
            models: HashMap::new(),
        }
    }

    pub fn local_box(&mut self, source: &FoliageSource) -> Option<(Vec3, Vec3)> {
        match source {
            FoliageSource::Model(path) => {
                if let Some(known) = self.models.get(path) {
                    return *known;
                }
                let found = match self.assets.model_slot(path) {
                    Slot::Ready(model) => {
                        // `foliage.rs` stretches the unit cube the model's
                        // pieces fill to its size, standing on the ground.
                        let size = Vec3::from(model.size).abs();
                        Some((
                            Vec3::new(-size.x * 0.5, 0.0, -size.z * 0.5),
                            Vec3::new(size.x * 0.5, size.y, size.z * 0.5),
                        ))
                    }
                    Slot::Loading | Slot::Failed => None,
                };
                self.models.insert(path.clone(), found);
                found
            }
            built_in => crate::foliage::built_in_bounds(built_in),
        }
    }

    /// `instance`'s boxes on the terrain `data` placed by `placement`, as
    /// it's drawn.
    pub fn boxes(
        &mut self,
        placement: &Placement,
        data: &TerrainData,
        instance: &FoliageInstance,
    ) -> Option<PlantBoxes> {
        let (low, high) = self.local_box(&instance.source)?;
        let scale = instance.scale.max(0.01);
        let (low, high) = (low * scale, high * scale);
        let xz = placement.to_world_xz(data, Vec2::new(instance.x, instance.z));
        let y = placement.ground_y(data, xz.x, xz.y)?;
        let ground = Vec3::new(xz.x, y - instance.sink, xz.y);
        let cell = placement.cell_size(data);
        let up = instance.up(data, (cell.x, cell.y), placement.size.y);
        let turn = Quat::from_rotation_arc(Vec3::Y, Vec3::new(up.x, up.y, up.z))
            * Quat::from_rotation_y(instance.yaw);
        let place = |low: Vec3, high: Vec3| {
            let size = (high - low).max(Vec3::splat(0.01));
            Mat4::from_scale_rotation_translation(size, turn, ground + turn * ((low + high) * 0.5))
        };
        let whole = place(low, high);
        let size = high - low;
        let wide = size.x.max(size.z);
        let tree = size.y > SLENDER * wide || (size.y > TREE_TALL && size.y > BROAD * wide);
        let parts = if tree {
            let middle = (low + high) * 0.5;
            let stem_half = (Vec3::new(size.x, 0.0, size.z) * STEM_WIDTH)
                .min(Vec3::splat(size.y * STEM_OF_HEIGHT))
                * 0.5;
            let top_of_stems = low.y + size.y * STEMS;
            let stems = place(
                Vec3::new(middle.x - stem_half.x, low.y, middle.z - stem_half.z),
                Vec3::new(middle.x + stem_half.x, top_of_stems, middle.z + stem_half.z),
            );
            let crown = place(Vec3::new(low.x, top_of_stems, low.z), high);
            [Some(stems), Some(crown)]
        } else {
            [Some(whole), None]
        };
        Some(PlantBoxes { whole, parts })
    }
}

/// Every Workspace terrain with its placement and data, leaving out those
/// `skip` names (hidden or locked layers).
fn terrains<'w>(
    world: &'w World,
    skip: &impl Fn(InstanceId) -> bool,
) -> Vec<(InstanceId, Placement, &'w TerrainData)> {
    world
        .all_below(world.workspace(), |class| class == ClassName::Terrain)
        .into_iter()
        .filter(|&id| !skip(id))
        .filter_map(|id| {
            let placement = Placement::of(world.get(id)?)?;
            Some((id, placement, &**world.terrain(id)?))
        })
        .collect()
}

/// Every plant on `data`: the painted ones (true), then the generated.
fn plants(data: &TerrainData) -> impl Iterator<Item = (bool, &FoliageInstance)> {
    data.foliage()
        .iter()
        .map(|instance| (true, instance))
        .chain(data.generated_foliage().map(|instance| (false, instance)))
}

/// The nearest plant along `ray` on a terrain `skip` doesn't leave out,
/// if the ray reaches it before any terrain's ground. A plant the camera is
/// inside is passed through, as parts are.
pub fn pick_plant(
    world: &World,
    assets: &Assets,
    ray: Ray,
    skip: impl Fn(InstanceId) -> bool,
) -> Option<PlantHit> {
    let ground = crate::terrain::terrain_hit(world, ray.origin, ray.direction, &[])
        .map_or(f32::INFINITY, |(_, distance, _)| distance);
    let mut sizes = PlantSizes::new(assets);
    let mut nearest: Option<PlantHit> = None;
    for (terrain, placement, data) in terrains(world, &skip) {
        for (painted, instance) in plants(data) {
            // Far off the ray: no need to place its boxes.
            let Some((low, high)) = sizes.local_box(&instance.source) else {
                continue;
            };
            let scale = instance.scale.max(0.01);
            let reach = (high - low).length() * scale;
            let xz = placement.to_world_xz(data, Vec2::new(instance.x, instance.z));
            let to = Vec2::new(xz.x - ray.origin.x, xz.y - ray.origin.z);
            let flat = Vec2::new(ray.direction.x, ray.direction.z);
            let along = to.dot(flat.normalize_or_zero());
            let off = (to - flat.normalize_or_zero() * along.max(0.0)).length();
            if off > reach {
                continue;
            }
            let Some(boxes) = sizes.boxes(&placement, data, instance) else {
                continue;
            };
            let distance = boxes
                .parts
                .iter()
                .flatten()
                .filter_map(|&part| entered(part, ray))
                .min_by(f32::total_cmp);
            if let Some(distance) = distance
                && distance < ground
                && nearest.as_ref().is_none_or(|hit| distance < hit.distance)
            {
                nearest = Some(PlantHit {
                    plant: PlantRef {
                        terrain,
                        painted,
                        instance: instance.clone(),
                    },
                    distance,
                });
            }
        }
    }
    nearest
}

/// How far along `ray` it enters the box `transform` places, if it does
/// from outside.
fn entered(transform: Mat4, ray: Ray) -> Option<f32> {
    let distance = box_reach(transform, ray)?;
    (distance > 0.0).then_some(distance)
}

/// The plants a screen box reaches, as [`crate::parts_in_screen_box`]
/// finds parts: by their whole boxes, touching or (`whole`) wholly inside.
pub fn plants_in_screen_box(
    world: &World,
    assets: &Assets,
    corners: [Ray; 4],
    whole: bool,
    skip: impl Fn(InstanceId) -> bool,
) -> Vec<PlantRef> {
    let Some(sides) = box_sides(corners) else {
        return Vec::new();
    };
    let mut sizes = PlantSizes::new(assets);
    let mut found = Vec::new();
    for (terrain, placement, data) in terrains(world, &skip) {
        for (painted, instance) in plants(data) {
            if let Some(boxes) = sizes.boxes(&placement, data, instance)
                && in_box_sides(boxes.whole, &sides, whole)
            {
                found.push(PlantRef {
                    terrain,
                    painted,
                    instance: instance.clone(),
                });
            }
        }
    }
    found
}

/// The ground samples a screen box reaches on each terrain `skip` doesn't
/// leave out, as indices (`z * size_x + x`), for taking the grass there
/// away. Blocks of samples wholly outside the box are passed over, so a
/// big terrain costs only the part of it the box reaches.
pub fn ground_in_screen_box(
    world: &World,
    corners: [Ray; 4],
    skip: impl Fn(InstanceId) -> bool,
) -> Vec<(InstanceId, Vec<u32>)> {
    const BLOCK: usize = 32;
    let Some(sides) = box_sides(corners) else {
        return Vec::new();
    };
    let inside = |point: Vec3| {
        sides
            .iter()
            .all(|&(origin, normal)| (point - origin).dot(normal) >= 0.0)
    };
    let mut found = Vec::new();
    for (terrain, placement, data) in terrains(world, &skip) {
        let (size_x, size_z) = data.size();
        let (low, high) = (placement.world_y(0.0), placement.world_y(1.0));
        let mut samples = Vec::new();
        for z0 in (0..size_z).step_by(BLOCK) {
            for x0 in (0..size_x).step_by(BLOCK) {
                let (x1, z1) = ((x0 + BLOCK).min(size_x - 1), (z0 + BLOCK).min(size_z - 1));
                let a = placement.to_world_xz(data, Vec2::new(x0 as f32, z0 as f32));
                let b = placement.to_world_xz(data, Vec2::new(x1 as f32, z1 as f32));
                let (min, max) = (
                    Vec3::new(a.x.min(b.x), low, a.y.min(b.y)),
                    Vec3::new(a.x.max(b.x), high, a.y.max(b.y)),
                );
                let block = Mat4::from_scale_rotation_translation(
                    (max - min).max(Vec3::splat(1e-3)),
                    Quat::IDENTITY,
                    (min + max) / 2.0,
                );
                if !in_box_sides(block, &sides, false) {
                    continue;
                }
                for z in z0..(z0 + BLOCK).min(size_z) {
                    for x in x0..(x0 + BLOCK).min(size_x) {
                        if inside(placement.sample_point(data, x, z)) {
                            samples.push((z * size_x + x) as u32);
                        }
                    }
                }
            }
        }
        if !samples.is_empty() {
            found.push((terrain, samples));
        }
    }
    found
}

/// The plant `plant` stands for as its terrain holds it now (it may have
/// been edited, or taken away), by its source and sample.
pub fn find_plant(world: &World, plant: &PlantRef) -> Option<FoliageInstance> {
    let data = world.terrain(plant.terrain)?;
    let same = |instance: &&FoliageInstance| {
        instance.source == plant.instance.source
            && instance.x.to_bits() == plant.instance.x.to_bits()
            && instance.z.to_bits() == plant.instance.z.to_bits()
    };
    if plant.painted {
        data.foliage().iter().find(same).cloned()
    } else {
        data.generated_foliage().find(same).cloned()
    }
}

/// Which of `points` a plant hides from `eye`: true where the line from
/// the eye to the point goes through a plant's stems or crown first, so a
/// line drawn on the ground can be drawn faintly there and not look as if
/// it floats in front of the trees. Only plants near the line of sight are
/// placed, so a big terrain costs one pass over its plants.
pub fn hidden_by_plants(world: &World, assets: &Assets, eye: Vec3, points: &[Vec3]) -> Vec<bool> {
    if points.is_empty() {
        return Vec::new();
    }
    // Where every line of sight runs, seen from above.
    let (low, high) = points.iter().fold(
        (Vec2::new(eye.x, eye.z), Vec2::new(eye.x, eye.z)),
        |(low, high), point| {
            let at = Vec2::new(point.x, point.z);
            (low.min(at), high.max(at))
        },
    );
    let mut sizes = PlantSizes::new(assets);
    // Each stems or crown box with a ball round it, for a quick miss.
    let mut covers: Vec<(Mat4, Vec3, f32)> = Vec::new();
    for (_, placement, data) in terrains(world, &|_| false) {
        for (_, instance) in plants(data) {
            let Some((box_low, box_high)) = sizes.local_box(&instance.source) else {
                continue;
            };
            let reach = (box_high - box_low).length() * instance.scale.max(0.01);
            let xz = placement.to_world_xz(data, Vec2::new(instance.x, instance.z));
            if xz.x < low.x - reach
                || xz.y < low.y - reach
                || xz.x > high.x + reach
                || xz.y > high.y + reach
            {
                continue;
            }
            let Some(boxes) = sizes.boxes(&placement, data, instance) else {
                continue;
            };
            for part in boxes.parts.into_iter().flatten() {
                let middle = part.w_axis.truncate();
                let radius = (part.x_axis.truncate().length_squared()
                    + part.y_axis.truncate().length_squared()
                    + part.z_axis.truncate().length_squared())
                .sqrt()
                    * 0.5;
                covers.push((part, middle, radius));
            }
        }
    }
    points
        .iter()
        .map(|&point| {
            let along = point - eye;
            let length_squared = along.length_squared();
            if length_squared < 1e-6 {
                return false;
            }
            // Along the line, 1 is the point: a box entered a little before
            // it hides it (one the point is in, such as a crown low over
            // the ground, too).
            let ray = Ray {
                origin: eye,
                direction: along,
            };
            let short = 1.0 - 0.05 / length_squared.sqrt();
            covers.iter().any(|&(part, middle, radius)| {
                let t = ((middle - eye).dot(along) / length_squared).clamp(0.0, 1.0);
                if (eye + along * t).distance_squared(middle) > radius * radius {
                    return false;
                }
                box_reach(part, ray).is_some_and(|enter| enter < short)
            })
        })
        .collect()
}

/// `plant`'s whole box in the world (the unit cube's transform), for its
/// selection box, if it's still there and its model has loaded.
pub fn plant_box(world: &World, assets: &Assets, plant: &PlantRef) -> Option<Mat4> {
    let instance = find_plant(world, plant)?;
    let placement = Placement::of(world.get(plant.terrain)?)?;
    let data = world.terrain(plant.terrain)?;
    PlantSizes::new(assets)
        .boxes(&placement, data, &instance)
        .map(|boxes| boxes.whole)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use axcenity_core::{FoliagePlant, FoliageProp, Value, Vector3};

    use super::*;

    /// A flat 128-unit terrain centred on the origin (65 samples, 2 units
    /// apart) with a painted rock and a tree.
    fn world() -> (World, InstanceId) {
        let mut world = World::new();
        let terrain = world.create(ClassName::Terrain).unwrap();
        world.set_parent(terrain, Some(world.workspace())).unwrap();
        world
            .set_property(
                terrain,
                "Size",
                Value::Vector3(Vector3::new(128.0, 32.0, 128.0)),
            )
            .unwrap();
        let mut data = TerrainData::flat(65, 65, 0.0).unwrap();
        let plant = |source, x| FoliageInstance {
            source,
            x,
            z: 32.0,
            yaw: 0.0,
            scale: 1.0,
            collide: false,
            shadow: true,
            lean: 0.0,
            sink: 0.0,
        };
        // World X 0 and 20, Z 0.
        data.foliage_mut()
            .push(plant(FoliageSource::Prop(FoliageProp::Rock), 32.0));
        data.foliage_mut()
            .push(plant(FoliageSource::Plant(FoliagePlant::Tree), 42.0));
        world.set_terrain(terrain, Arc::new(data));
        (world, terrain)
    }

    /// A screen box seen from straight above the origin, reaching the
    /// ground at X and Z from -11 to 11 (the terrain's samples are 2 apart).
    #[test]
    fn a_screen_box_reaches_the_ground_samples_under_it() {
        let (world, terrain) = world();
        let ground = Placement::of(world.get(terrain).unwrap())
            .unwrap()
            .world_y(0.0);
        let corner = |x: f32, z: f32| Ray {
            origin: Vec3::new(0.0, ground + 100.0, 0.0),
            direction: Vec3::new(x, -100.0, z).normalize(),
        };
        let corners = [
            corner(-11.0, -11.0),
            corner(11.0, -11.0),
            corner(11.0, 11.0),
            corner(-11.0, 11.0),
        ];
        let found = ground_in_screen_box(&world, corners, |_| false);
        assert_eq!(found.len(), 1);
        let (id, samples) = &found[0];
        assert_eq!(*id, terrain);
        // -10 to 10 is 11 samples each way, about sample 32 (the middle).
        assert_eq!(samples.len(), 11 * 11);
        assert!(samples.contains(&(32 * 65 + 32)));
        assert!(!samples.contains(&(32 * 65 + 40)));
        assert!(ground_in_screen_box(&world, corners, |id| id == terrain).is_empty());
    }

    /// The tree stands at world X 20 (10 wide or so, about 15 high): a
    /// point on the ground behind it, seen low from in front, is hidden;
    /// one off to the side, and one in front of it, are not.
    #[test]
    fn a_tree_hides_the_ground_behind_it_only() {
        let (world, terrain) = world();
        let assets = Assets::default();
        let ground = Placement::of(world.get(terrain).unwrap())
            .unwrap()
            .world_y(0.0);
        let eye = Vec3::new(-20.0, ground + 4.0, 0.0);
        let behind = Vec3::new(40.0, ground + 0.15, 0.0);
        let beside = Vec3::new(40.0, ground + 0.15, 40.0);
        let in_front = Vec3::new(-10.0, ground + 0.15, 0.0);
        assert_eq!(
            hidden_by_plants(&world, &assets, eye, &[behind, beside, in_front]),
            [true, false, false]
        );
    }

    fn down_at(x: f32, z: f32) -> Ray {
        Ray {
            origin: Vec3::new(x, 200.0, z),
            direction: -Vec3::Y,
        }
    }

    #[test]
    fn a_click_picks_the_plant_under_it_and_not_the_ground_beside_it() {
        let (world, terrain) = world();
        let assets = Assets::default();
        let rock = pick_plant(&world, &assets, down_at(0.0, 0.0), |_| false).unwrap();
        assert_eq!(rock.plant.terrain, terrain);
        assert!(rock.plant.painted);
        assert_eq!(
            rock.plant.instance.source,
            FoliageSource::Prop(FoliageProp::Rock)
        );
        assert!(pick_plant(&world, &assets, down_at(10.0, 10.0), |_| false).is_none());
        // A hidden terrain's plants aren't picked.
        assert!(pick_plant(&world, &assets, down_at(0.0, 0.0), |id| id == terrain).is_none());
        // From the side (the ground is at Y -32, the terrain's default
        // place), a ray along the ground meets the rock before the tree.
        let side = Ray {
            origin: Vec3::new(-30.0, -31.0, 0.0),
            direction: Vec3::X,
        };
        assert_eq!(
            pick_plant(&world, &assets, side, |_| false)
                .unwrap()
                .plant
                .instance
                .source,
            FoliageSource::Prop(FoliageProp::Rock)
        );
    }

    /// A broad tree, 20 wide and 19 high like the Tree Studio's Maple, is
    /// picked by its trunk and its crown, not as one box from the ground:
    /// a click on the ground or a bush under its crown, a few units from
    /// the trunk, goes past it.
    #[test]
    fn a_broad_tree_is_picked_by_its_trunk_and_crown() {
        let (world, terrain) = world();
        let assets = Assets::default();
        let mut sizes = PlantSizes::new(&assets);
        let maple = "assets/trees/Maple.glb".to_owned();
        sizes.models.insert(
            maple.clone(),
            Some((Vec3::new(-10.0, 0.0, -10.0), Vec3::new(10.0, 19.0, 10.0))),
        );
        let placement = Placement::of(world.get(terrain).unwrap()).unwrap();
        let data = world.terrain(terrain).unwrap();
        let mut tree = data.foliage()[1].clone();
        tree.source = FoliageSource::Model(maple);
        let boxes = sizes.boxes(&placement, data, &tree).unwrap();
        let ground = placement.world_y(0.0);
        let along = |z: f32| Ray {
            origin: Vec3::new(-30.0, ground + 1.0, z),
            direction: Vec3::X,
        };
        let reaches = |ray: Ray| {
            boxes
                .parts
                .iter()
                .flatten()
                .any(|&b| entered(b, ray).is_some())
        };
        assert!(reaches(along(0.0)), "its trunk");
        assert!(!reaches(along(5.0)), "the ground 5 units from its trunk");
        assert!(reaches(down_at(25.0, 5.0)), "its crown, from above");
    }

    #[test]
    fn a_tree_is_found_where_it_stands_and_as_its_terrain_holds_it() {
        let (world, _) = world();
        let assets = Assets::default();
        let tree = pick_plant(&world, &assets, down_at(20.0, 0.0), |_| false).unwrap();
        assert_eq!(
            tree.plant.instance.source,
            FoliageSource::Plant(FoliagePlant::Tree)
        );
        assert_eq!(
            find_plant(&world, &tree.plant),
            Some(tree.plant.instance.clone())
        );
        let boxed = plant_box(&world, &assets, &tree.plant).unwrap();
        assert!((boxed.w_axis.x - 20.0).abs() < 2.0, "{boxed:?}");
        assert!(boxed.w_axis.y > -32.0, "it stands on the ground");
    }
}
