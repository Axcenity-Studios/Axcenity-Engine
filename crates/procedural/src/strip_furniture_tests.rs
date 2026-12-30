//! What stands in a planting strip: street trees, the grates under them
//! and benches.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use glam::Vec3;

use crate::Generators;
use crate::strip_furniture::{self, JUNCTION_CLEAR, StreetTree};

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// A straight curbed street 120 units long along X, 20 across, with
/// 5-unit sidewalks behind a 4-unit planting strip of `surface`, trees
/// `spacing` apart in it.
fn street(world: &mut World, surface: &str, spacing: f64) -> InstanceId {
    let workspace = world.workspace();
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(workspace)).unwrap();
    for x in [-60.0, 60.0] {
        let point = world.create(ClassName::SplinePoint).unwrap();
        set(
            world,
            point,
            "Position",
            Value::Vector3(Vector3::new(x, 0.0, 0.0)),
        );
        world.set_parent(point, Some(spline)).unwrap();
    }
    let path = world.create(ClassName::TerrainPath).unwrap();
    world.set_parent(path, Some(spline)).unwrap();
    set(world, path, "Width", Value::Number(20.0));
    set(
        world,
        path,
        "Surface",
        item("TerrainPathSurface", "Asphalt"),
    );
    set(world, path, "Curbs", Value::Bool(true));
    set(world, path, "SidewalkWidth", Value::Number(5.0));
    set(world, path, "Verge", Value::Number(4.0));
    set(
        world,
        path,
        "VergeSurface",
        item("TerrainPathVerge", surface),
    );
    set(world, path, "TreeGrateSpacing", Value::Number(spacing));
    path
}

fn children(world: &World, path: InstanceId, name: &str) -> Vec<InstanceId> {
    world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .copied()
        .filter(|&id| world.get(id).unwrap().name() == name)
        .collect()
}

fn vector(world: &World, id: InstanceId, name: &str) -> Vec3 {
    let v = world
        .get(id)
        .unwrap()
        .property(name)
        .and_then(Value::as_vector3)
        .unwrap();
    Vec3::new(v.x, v.y, v.z)
}

/// Every corner of the made pieces called `name`, in the world.
fn corners(world: &World, assets: &Assets, path: InstanceId, name: &str) -> Vec<Vec3> {
    children(world, path, name)
        .into_iter()
        .flat_map(|id| {
            let Some(Value::String(mesh)) = world.get(id).unwrap().property("MeshId") else {
                panic!("no mesh");
            };
            let model = assets.model_blocking(mesh).unwrap();
            let (at, size) = (vector(world, id, "Position"), vector(world, id, "Size"));
            model
                .primitives
                .iter()
                .flat_map(|p| p.positions.clone())
                .map(move |q| at + Vec3::from(q) * size)
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The X of each cluster of `points` (gaps over `apart` units part them)
/// on the side of the street `side` says (Z above or below 0).
fn clusters(points: &[Vec3], side: f32, apart: f32) -> Vec<f32> {
    let mut xs: Vec<f32> = points
        .iter()
        .filter(|p| p.z * side > 0.0)
        .map(|p| p.x)
        .collect();
    xs.sort_by(f32::total_cmp);
    let mut out: Vec<(f32, f32)> = Vec::new();
    for x in xs {
        match out.last_mut() {
            Some((_, last)) if x - *last < apart => *last = x,
            _ => out.push((x, x)),
        }
    }
    out.into_iter().map(|(a, b)| (a + b) / 2.0).collect()
}

#[test]
fn a_plan_keeps_its_trees_clear_of_junctions_and_lights_with_a_bench_in_every_third_gap() {
    // A stretch between two junctions, 200 units, trees every 25.
    let plan = strip_furniture::plan(300.0, &[(50.0, 250.0)], 4.0, 25.0, true, &[]);
    assert!(
        plan.trees
            .iter()
            .all(|at| (50.0 + JUNCTION_CLEAR..=250.0 - JUNCTION_CLEAR).contains(at)),
        "{:?}",
        plan.trees
    );
    let gaps: Vec<f64> = plan.trees.windows(2).map(|p| p[1] - p[0]).collect();
    assert!(
        gaps.iter().all(|&gap| (gap - 25.0).abs() < 1e-9),
        "{gaps:?}"
    );
    assert_eq!(plan.trees.len(), 7);
    // Benches halfway along the second gap and every third after it.
    let halfway = |k: usize| (plan.trees[k] + plan.trees[k + 1]) / 2.0;
    assert_eq!(plan.benches, [halfway(1), halfway(4)]);

    // A light leaves no tree or bench within 3 m of it.
    let light = plan.trees[3];
    let lit = strip_furniture::plan(300.0, &[(50.0, 250.0)], 4.0, 25.0, true, &[light]);
    assert_eq!(lit.trees.len(), 6);
    assert!(lit.trees.iter().all(|&at| (at - light).abs() >= 3.0 / 0.35));
    assert!(
        lit.benches
            .iter()
            .all(|&at| (at - light).abs() >= 3.0 / 0.35)
    );

    // Too narrow a strip for a tree, or for a bench.
    let narrow = strip_furniture::plan(300.0, &[(50.0, 250.0)], 2.0, 25.0, true, &[]);
    assert!(narrow.trees.is_empty() && narrow.benches.is_empty());
    let middling = strip_furniture::plan(300.0, &[(50.0, 250.0)], 3.0, 25.0, true, &[]);
    assert_eq!(middling.trees.len(), 7);
    assert!(middling.benches.is_empty());
    // No trees: benches every 30 m.
    let bare = strip_furniture::plan(300.0, &[(0.0, 300.0)], 4.0, 0.0, true, &[]);
    assert!(bare.trees.is_empty());
    let gaps: Vec<f64> = bare.benches.windows(2).map(|p| p[1] - p[0]).collect();
    assert!(
        gaps.iter().all(|&gap| (gap - 30.0 / 0.35).abs() < 1e-9),
        "{gaps:?}"
    );
}

#[test]
fn a_street_tree_grows_young_and_limbed_up_over_the_sidewalk() {
    for kind in StreetTree::ALL {
        let recipe = kind.recipe();
        assert!((recipe.height() - 8.5 / 0.35).abs() < 0.01, "{kind:?}");
        assert!((recipe.trunk.radius - 0.1 / 0.35).abs() < 1e-4);
        assert!(recipe.trunk.flare <= 0.15 && recipe.trunk.buttress == 0.0);
        assert!(recipe.growth.crown_base * recipe.height() >= 2.7 / 0.35 - 1e-3);
        assert_eq!(
            kind.mesh_id(),
            format!("assets/trees/{}.glb", kind.file_stem())
        );
        assert_eq!(StreetTree::from_name(kind.name()), kind);
    }
    assert_eq!(StreetTree::Maple.file_stem(), "StreetMaple");
    // Its other looks are the same tree from other seeds.
    assert_eq!(StreetTree::Oak.look_stem(2), "StreetOak3");
    assert_eq!(
        StreetTree::of_mesh_id("assets/trees/StreetOak2.glb"),
        Some((StreetTree::Oak, 1))
    );
    let (first, second) = (
        StreetTree::Oak.look_recipe(0),
        StreetTree::Oak.look_recipe(1),
    );
    assert_ne!(first.seed, second.seed);
    assert_eq!(
        crate::tree::TreeRecipe {
            seed: first.seed,
            ..second
        },
        first
    );
    // The Maple grows from its street size, with that size's lighter
    // copies, not the full-size tree's.
    let (strip, street) = (
        StreetTree::Maple.recipe(),
        crate::tree::TreeRecipe::street_size(crate::tree::Preset::Maple).unwrap(),
    );
    assert_eq!(strip.mesh.triangles, street.mesh.triangles);
    let budgets = |recipe: &crate::tree::TreeRecipe| -> Vec<u32> {
        recipe.mesh.lods.iter().map(|lod| lod.triangles).collect()
    };
    assert_eq!(budgets(&strip), budgets(&street));
}

#[test]
fn each_look_of_a_street_tree_is_young_with_its_leaves_clear_of_the_sidewalk() {
    let metres = 0.35;
    for kind in StreetTree::ALL {
        for look in 0..strip_furniture::LOOKS {
            let recipe = kind.look_recipe(look);
            let tree = crate::tree::generate(&recipe, 0);
            let level = tree.full();
            let leaves = &level.leaves.positions;
            let top = leaves
                .iter()
                .chain(&level.bark.positions)
                .map(|p| p[1])
                .fold(0.0f32, f32::max)
                * metres;
            let lowest = leaves.iter().map(|p| p[1]).fold(f32::MAX, f32::min) * metres;
            assert!(
                (7.0..10.5).contains(&top),
                "{kind:?} look {look}: {top:.1} m tall"
            );
            // Over a walker's head, and a sidewalk's 2.03 m headroom.
            assert!(
                lowest > 2.4,
                "{kind:?} look {look}: lowest leaves {lowest:.2} m"
            );
            // A young street tree's crown: taller than wide (about 0.6 of
            // the tree's height across), not a broad dome on a pole.
            let across = |axis: usize| {
                let (low, high) = leaves.iter().fold((f32::MAX, f32::MIN), |(a, b), p| {
                    (a.min(p[axis]), b.max(p[axis]))
                });
                (high - low) * metres
            };
            let wide = (across(0) + across(2)) / 2.0;
            assert!(
                wide < top * 0.7,
                "{kind:?} look {look}: {wide:.1} m across, {top:.1} m tall"
            );
            assert!(
                top - lowest > wide * 0.9,
                "{kind:?} look {look}: its crown {:.1} m tall, {wide:.1} m across",
                top - lowest
            );
        }
    }
}

#[test]
fn in_a_paver_strip_a_grate_lies_only_under_a_tree_with_benches_between() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let path = street(&mut world, "Pavers", 25.0);
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");

    let trees = children(&world, path, "StreetTree");
    assert_eq!(trees.len(), 10, "five a side");
    let grates = corners(&world, &assets, path, "TreeGrates");
    let trunks = corners(&world, &assets, path, "TreeTrunks");
    for side in [1.0, -1.0] {
        let grates = clusters(&grates, side, 2.0);
        let trunks = clusters(&trunks, side, 2.0);
        assert_eq!(grates.len(), 5, "{grates:?}");
        assert_eq!(trunks.len(), grates.len());
        for (grate, trunk) in grates.iter().zip(&trunks) {
            assert!((grate - trunk).abs() < 0.05, "{grate} {trunk}");
        }
    }
    // Maples, mixing their looks, each turned its own way.
    let mut looks = Vec::new();
    let mut turns = Vec::new();
    for &tree in &trees {
        let part = world.get(tree).unwrap();
        let Some(Value::String(mesh)) = part.property("MeshId") else {
            panic!("no model");
        };
        let (kind, look) = StreetTree::of_mesh_id(mesh).unwrap();
        assert_eq!(kind, StreetTree::Maple);
        if !looks.contains(&look) {
            looks.push(look);
        }
        turns.push(vector(&world, tree, "Orientation").y);
        assert_eq!(part.property("CanCollide"), Some(&Value::Bool(false)));
        // Standing in the strip's middle, about 8.5 m tall.
        let (at, size) = (
            vector(&world, tree, "Position"),
            vector(&world, tree, "Size"),
        );
        let middle = 10.0 + crate::paths::CURB_WIDTH + 2.0;
        assert!(size.y > 6.5 / 0.35 && size.y < 12.0 / 0.35, "{size}");
        assert!(
            at.y - size.y / 2.0 < 1.0,
            "its foot near the ground: {at} {size}"
        );
        assert!((at.z.abs() - middle).abs() < size.x / 2.0, "{at}");
    }
    assert_eq!(looks.len() as u64, strip_furniture::LOOKS, "{looks:?}");
    turns.sort_by(f32::total_cmp);
    assert!(turns[turns.len() - 1] - turns[0] > 90.0, "{turns:?}");
    // The grate's slots look down into a pit 75 mm under the pavers, and
    // Apply lays the ground under the strip out of sight below its mulch.
    let top = |name: &str| {
        corners(&world, &assets, path, name)
            .iter()
            .map(|p| p.y)
            .fold(f32::MIN, f32::max)
    };
    let (pavers, pit, grate) = (top("Verge"), top("TreePits"), top("TreeGrates"));
    assert!(
        pavers - grate > 0.03 && pavers - grate < 0.06,
        "{pavers} {grate}"
    );
    assert!(pavers - pit > 0.2, "{pavers} {pit}");
    let settings = crate::paths::PathSettings::of(world.get(path).unwrap()).unwrap();
    let middle = 10.0 + crate::paths::CURB_WIDTH + 2.0;
    assert!(settings.ground_offset(middle) < pit - 0.02);
    // The trunks collide; a bench in the strip, between trees.
    let trunk_piece = children(&world, path, "TreeTrunks")[0];
    assert_eq!(
        world.get(trunk_piece).unwrap().property("CanCollide"),
        Some(&Value::Bool(true))
    );
    let benches = corners(&world, &assets, path, "Benches");
    let grate_spots = clusters(&grates, 1.0, 2.0);
    for bench in clusters(&benches, 1.0, 6.0) {
        assert!(
            grate_spots
                .iter()
                .all(|&grate| (grate - bench).abs() > 25.0 / 2.0 - 1.0),
            "a bench halfway between trees: {bench} {grate_spots:?}"
        );
    }
    assert!(!clusters(&benches, -1.0, 6.0).is_empty());
    // Both sides' benches face out (their triangles wound round their
    // normals, in the world: a model is scaled by its part's Size, its
    // normals by its inverse), so none is drawn inside out.
    for id in children(&world, path, "Benches")
        .into_iter()
        .chain(children(&world, path, "BenchFrames"))
    {
        let Some(Value::String(mesh)) = world.get(id).unwrap().property("MeshId") else {
            panic!("no mesh");
        };
        let size = vector(&world, id, "Size");
        let model = assets.model_blocking(mesh).unwrap();
        for primitive in &model.primitives {
            for t in primitive.indices.chunks(3) {
                let p = |k: usize| Vec3::from(primitive.positions[t[k] as usize]) * size;
                let wound = (p(1) - p(0)).cross(p(2) - p(0));
                if wound.length() < 1e-6 {
                    continue;
                }
                let normal = Vec3::from(primitive.normals[t[0] as usize]) / size;
                assert!(wound.dot(normal) > 0.0, "a bench face inside out");
            }
        }
    }
    assert!(!children(&world, path, "BenchFrames").is_empty());
}

#[test]
fn a_strip_without_trees_has_no_grates_and_a_grass_strip_holds_its_trees_bare() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let pavers = street(&mut world, "Pavers", 0.0);
    let grass = street(&mut world, "Grass", 25.0);
    // Well apart: laid one over the other they'd meet at their ends.
    let spline = world.get(grass).unwrap().parent().unwrap();
    for point in world.get(spline).unwrap().children().to_vec() {
        if let Some(Value::Vector3(at)) = world.get(point).unwrap().property("Position") {
            let moved = Vector3::new(at.x, at.y, at.z + 100.0);
            set(&mut world, point, "Position", Value::Vector3(moved));
        }
    }
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");

    // No trees, no grates: the paver strip holds benches.
    assert!(children(&world, pavers, "TreeGrates").is_empty());
    assert!(children(&world, pavers, "StreetTree").is_empty());
    assert!(!children(&world, pavers, "Benches").is_empty());
    // A grass strip's trees stand in it, with no grates and no benches.
    assert_eq!(children(&world, grass, "StreetTree").len(), 10);
    assert!(children(&world, grass, "TreeGrates").is_empty());
    assert!(children(&world, grass, "Benches").is_empty());
    assert!(!children(&world, grass, "TreeTrunks").is_empty());
}
