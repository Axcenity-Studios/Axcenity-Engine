//! Procedural worlds PW1: what a Terrain's ScatterRules place.

use std::sync::Arc;

use axcenity_core::{
    ClassName, FoliageInstance, FoliagePlant, FoliageSource, InstanceId, TerrainData, Value,
    Vector3, World,
};
use axcenity_terrain::Placement;

use crate::terrain_scatter::{TerrainScatter, rules_of, source};

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

/// A 256-unit terrain (129 samples, 2 units apart) with these heights, 0
/// to 1 of its 100-unit height range, by sample.
fn terrain(world: &mut World, height: impl Fn(usize, usize) -> f32) -> InstanceId {
    let workspace = world.workspace();
    let terrain = world.create(ClassName::Terrain).unwrap();
    world.set_parent(terrain, Some(workspace)).unwrap();
    set(
        world,
        terrain,
        "Position",
        Value::Vector3(Vector3::new(0.0, 0.0, 0.0)),
    );
    set(
        world,
        terrain,
        "Size",
        Value::Vector3(Vector3::new(256.0, 100.0, 256.0)),
    );
    let mut data = TerrainData::flat(129, 129, 0.0).unwrap();
    let all = data.bounds();
    let heights = data.heights_mut_in(all);
    for z in 0..129 {
        for x in 0..129 {
            heights[z * 129 + x] = height(x, z);
        }
    }
    world.set_terrain(terrain, Arc::new(data));
    terrain
}

fn rule(world: &mut World, terrain: InstanceId, models: &str, spacing: f64) -> InstanceId {
    let rule = world.create(ClassName::ScatterRule).unwrap();
    world.set_parent(rule, Some(terrain)).unwrap();
    set(world, rule, "Models", Value::String(models.into()));
    set(world, rule, "Spacing", Value::Number(spacing));
    // As many as the spacing allows.
    set(world, rule, "Density", Value::Number(100.0));
    rule
}

fn generated(world: &World, terrain: InstanceId) -> Vec<FoliageInstance> {
    world
        .terrain(terrain)
        .unwrap()
        .generated_foliage()
        .cloned()
        .collect()
}

fn placement(world: &World, terrain: InstanceId) -> Placement {
    Placement::of(world.get(terrain).unwrap()).unwrap()
}

/// World X and Z of a generated instance.
fn xz(world: &World, terrain: InstanceId, instance: &FoliageInstance) -> glam::Vec2 {
    let data = world.terrain(terrain).unwrap();
    placement(world, terrain).to_world_xz(data, glam::Vec2::new(instance.x, instance.z))
}

#[test]
fn the_same_rules_and_ground_give_the_same_layout_and_another_seed_another() {
    let mut world = World::new();
    let land = terrain(&mut world, |x, z| ((x + z) as f32 * 0.002).min(1.0));
    let trees = rule(&mut world, land, "plant:Tree; plant:Bush", 6.0);
    set(&mut world, trees, "Density", Value::Number(1.5));
    let mut scatter = TerrainScatter::default();
    assert!(scatter.update(&mut world) > 0);
    let first = generated(&world, land);
    assert!(first.len() > 50, "{} placed", first.len());
    assert!(
        first
            .iter()
            .any(|i| i.source == FoliageSource::Plant(FoliagePlant::Tree))
    );
    assert!(
        first
            .iter()
            .any(|i| i.source == FoliageSource::Plant(FoliagePlant::Bush))
    );

    // Another device (a fresh world and scatter) makes the same.
    let mut other = World::new();
    let other_land = terrain(&mut other, |x, z| ((x + z) as f32 * 0.002).min(1.0));
    let other_trees = rule(&mut other, other_land, "plant:Tree; plant:Bush", 6.0);
    set(&mut other, other_trees, "Density", Value::Number(1.5));
    TerrainScatter::default().update(&mut other);
    assert_eq!(generated(&other, other_land), first);

    // Nothing changed: nothing is made again.
    assert_eq!(scatter.update(&mut world), 0);

    set(&mut world, trees, "Seed", Value::Number(2.0));
    scatter.update(&mut world);
    assert_ne!(generated(&world, land), first);
}

#[test]
fn spots_keep_about_their_spacing_and_density_thins_them() {
    let mut world = World::new();
    let land = terrain(&mut world, |_, _| 0.2);
    let grass = rule(&mut world, land, "plant:Grass", 4.0);
    let mut scatter = TerrainScatter::default();
    scatter.update(&mut world);
    let full = generated(&world, land);
    // One per 4-unit cell over 256 × 256 units.
    assert!((3900..=4100).contains(&full.len()), "{}", full.len());
    let spots: Vec<glam::Vec2> = full.iter().map(|i| xz(&world, land, i)).collect();
    let closest = spots
        .iter()
        .enumerate()
        .flat_map(|(a, p)| spots[a + 1..].iter().map(move |q| p.distance(*q)))
        .fold(f32::MAX, f32::min);
    assert!(
        closest >= 4.0 * 0.2 - 1e-3,
        "two spots {closest} units apart"
    );

    // 1 per 100 square units is 0.16 per cell: about 655 over the terrain.
    set(&mut world, grass, "Density", Value::Number(1.0));
    scatter.update(&mut world);
    let thin = generated(&world, land).len();
    assert!((520..=800).contains(&thin), "{thin}");
}

#[test]
fn height_slope_and_water_keep_a_rule_where_it_belongs() {
    let mut world = World::new();
    // Flat at 10 units on the left half; a ramp (about 31 degrees) on the
    // right, rising from 10 to 87 units.
    let land = terrain(&mut world, |x, _| {
        if x < 64 {
            0.1
        } else {
            0.1 + (x - 64) as f32 * 0.012
        }
    });
    let flat = rule(&mut world, land, "plant:Flower", 4.0);
    set(&mut world, flat, "MaxSlope", Value::Number(20.0));
    let mut scatter = TerrainScatter::default();
    scatter.update(&mut world);
    let placed = generated(&world, land);
    assert!(!placed.is_empty());
    // Only on the flat half (and the first sample or two of the ramp's
    // foot). The very edge reads half the slope (its outer neighbour is
    // itself), so it's left out of the check.
    assert!(
        placed.iter().all(|i| i.x <= 65.0 || i.x >= 127.5),
        "one at x {}",
        placed.iter().map(|i| i.x).fold(0.0, f32::max)
    );

    // Only above 50 units: on the ramp, never on the flat.
    set(&mut world, flat, "MaxSlope", Value::Number(90.0));
    set(&mut world, flat, "MinHeight", Value::Number(50.0));
    set(&mut world, flat, "HeightFade", Value::Number(0.0));
    scatter.update(&mut world);
    let data = world.terrain(land).unwrap().clone();
    let high = generated(&world, land);
    assert!(!high.is_empty());
    assert!(
        high.iter()
            .all(|i| data.height_at(i.x, i.z) * 100.0 >= 50.0)
    );

    // Water at 20 units: nothing on the flat (10 units, under water) with
    // the height window open again, unless Underwater is on.
    set(&mut world, flat, "MinHeight", Value::Number(0.0));
    set(&mut world, land, "Water", Value::Bool(true));
    set(&mut world, land, "WaterLevel", Value::Number(20.0));
    scatter.update(&mut world);
    let dry = generated(&world, land);
    assert!(!dry.is_empty());
    assert!(dry.iter().all(|i| data.height_at(i.x, i.z) * 100.0 >= 20.0));
    set(&mut world, flat, "Underwater", Value::Bool(true));
    scatter.update(&mut world);
    assert!(generated(&world, land).iter().any(|i| i.x < 60.0));
}

#[test]
fn a_later_rule_keeps_its_avoid_radius_from_the_rules_before_it() {
    let mut world = World::new();
    let land = terrain(&mut world, |_, _| 0.2);
    let trees = rule(&mut world, land, "plant:Tree", 10.0);
    set(&mut world, trees, "Density", Value::Number(0.6));
    let bushes = rule(&mut world, land, "plant:Bush", 3.0);
    set(&mut world, bushes, "AvoidRadius", Value::Number(5.0));
    let mut scatter = TerrainScatter::default();
    scatter.update(&mut world);
    let placed = generated(&world, land);
    let tree = FoliageSource::Plant(FoliagePlant::Tree);
    let tree_spots: Vec<_> = placed
        .iter()
        .filter(|i| i.source == tree)
        .map(|i| xz(&world, land, i))
        .collect();
    let bush_spots: Vec<_> = placed
        .iter()
        .filter(|i| i.source != tree)
        .map(|i| xz(&world, land, i))
        .collect();
    assert!(tree_spots.len() > 100 && bush_spots.len() > 1000);
    for bush in &bush_spots {
        for tree in &tree_spots {
            assert!(
                bush.distance(*tree) >= 5.0,
                "a bush {} units from a tree",
                bush.distance(*tree)
            );
        }
    }
}

#[test]
fn chunks_agree_at_their_edges_and_sculpting_remakes_only_nearby_ones() {
    let mut world = World::new();
    let land = terrain(&mut world, |x, z| ((x * 7 + z * 3) % 50) as f32 * 0.002);
    rule(&mut world, land, "plant:Tree", 9.0);
    let bushes = rule(&mut world, land, "plant:Bush", 3.0);
    set(&mut world, bushes, "AvoidRadius", Value::Number(6.0));
    let mut scatter = TerrainScatter::default();
    // 129 samples: 4 × 4 chunks.
    assert_eq!(scatter.update(&mut world), 16);
    let before = generated(&world, land);

    // Worked out over the whole terrain as one, the avoid rule holds across
    // chunk edges as well as inside them.
    let tree = FoliageSource::Plant(FoliagePlant::Tree);
    let spots: Vec<_> = before
        .iter()
        .map(|i| (i.source == tree, xz(&world, land, i)))
        .collect();
    for (is_tree, at) in &spots {
        if !is_tree {
            assert!(
                spots
                    .iter()
                    .filter(|(t, _)| *t)
                    .all(|(_, t)| t.distance(*at) >= 6.0)
            );
        }
    }

    // Raise a bump in one corner chunk.
    let data = world.terrain_mut(land).unwrap();
    let rect = axcenity_core::SampleRect::new(2, 2, 6, 6);
    let heights = data.heights_mut_in(rect);
    for z in 2..6 {
        for x in 2..6 {
            heights[z * 129 + x] = 0.5;
        }
    }
    let made = scatter.update(&mut world);
    assert!((1..=4).contains(&made), "{made} chunks made again");
    let after = generated(&world, land);
    // Far from the bump, every chunk is as it was.
    let far = |list: &[FoliageInstance]| -> Vec<FoliageInstance> {
        list.iter()
            .filter(|i| i.x >= 64.0 || i.z >= 64.0)
            .cloned()
            .collect()
    };
    assert_eq!(far(&after), far(&before));
}

#[test]
fn a_rule_on_a_layer_places_only_where_that_layer_covers() {
    let mut world = World::new();
    let land = terrain(&mut world, |_, _| 0.2);
    for name in ["Grass", "Sand"] {
        let layer = world.create(ClassName::TerrainLayer).unwrap();
        world.set_parent(layer, Some(land)).unwrap();
        world.set_name(layer, name).unwrap();
    }
    // Paint the sand fully over the left half.
    let data = world.terrain_mut(land).unwrap();
    let rect = axcenity_core::SampleRect::new(0, 0, 64, 129);
    let paint = data.paint_mut_in(rect);
    for z in 0..129 {
        for x in 0..64 {
            paint[z * 129 + x] = [0, 255, 0, 0, 0, 0, 0, 0];
        }
    }
    let palms = rule(&mut world, land, "plant:Tree", 6.0);
    set(&mut world, palms, "Layer", Value::String("Sand".into()));
    let mut scatter = TerrainScatter::default();
    scatter.update(&mut world);
    let placed = generated(&world, land);
    assert!(!placed.is_empty());
    assert!(placed.iter().all(|i| i.x < 64.0));

    // A layer the terrain doesn't have places nothing.
    set(&mut world, palms, "Layer", Value::String("Snow".into()));
    scatter.update(&mut world);
    assert!(generated(&world, land).is_empty());
}

#[test]
fn generated_foliage_is_never_saved_and_goes_with_its_rules() {
    let mut world = World::new();
    let land = terrain(&mut world, |_, _| 0.2);
    let trees = rule(&mut world, land, "plant:Tree; assets/models/Pine.glb", 8.0);
    set(&mut world, trees, "CanCollide", Value::Bool(true));
    let mut scatter = TerrainScatter::default();
    let revision = world.terrain(land).unwrap().revision();
    scatter.update(&mut world);
    let data = world.terrain(land).unwrap();
    assert!(data.generated_count() > 100);
    assert!(data.generated_foliage().all(|i| i.collide));
    assert!(
        data.generated_foliage()
            .any(|i| matches!(&i.source, FoliageSource::Model(p) if p == "assets/models/Pine.glb"))
    );
    // Not an edit, not painted, and not in the files.
    assert_eq!(data.revision(), revision);
    assert!(data.foliage().is_empty());
    assert_eq!(data.all_foliage().count(), data.generated_count());
    let files = axcenity_terrain::files::encode(data);
    assert!(
        files
            .iter()
            .all(|(name, _)| *name != axcenity_terrain::files::FOLIAGE_FILE)
    );

    // They cast shadows until the rule's `CastShadow` is turned off, which
    // makes them again.
    assert!(
        world
            .terrain(land)
            .unwrap()
            .generated_foliage()
            .all(|i| i.shadow)
    );
    set(&mut world, trees, "CastShadow", Value::Bool(false));
    assert!(scatter.update(&mut world) > 0);
    let data = world.terrain(land).unwrap();
    assert!(data.generated_count() > 100);
    assert!(data.generated_foliage().all(|i| !i.shadow && i.collide));

    // Switched off, its plants go.
    set(&mut world, trees, "Enabled", Value::Bool(false));
    scatter.update(&mut world);
    assert_eq!(world.terrain(land).unwrap().generated_count(), 0);
}

/// PW2: a Biome inside `terrain` on ground layer `ground`, from `low` to
/// `high` units, with straight edges, holding one rule placing `models`.
fn biome(
    world: &mut World,
    terrain: InstanceId,
    ground: &str,
    low: f64,
    high: f64,
    models: &str,
) -> (InstanceId, InstanceId) {
    let biome = world.create(ClassName::Biome).unwrap();
    world.set_parent(biome, Some(terrain)).unwrap();
    for (name, value) in [
        ("GroundLayer", Value::String(ground.into())),
        ("MinHeight", Value::Number(low)),
        ("MaxHeight", Value::Number(high)),
        ("HeightFade", Value::Number(8.0)),
        ("EdgeNoise", Value::Number(0.0)),
    ] {
        set(world, biome, name, value);
    }
    let inside = rule(world, terrain, models, 4.0);
    world.set_parent(inside, Some(biome)).unwrap();
    (biome, inside)
}

/// Units above the bottom of a generated instance on the east-rising ramp.
fn ramp_height(instance: &FoliageInstance) -> f32 {
    instance.x / 128.0 * 100.0
}

#[test]
fn a_rule_in_a_biome_places_only_inside_it_thinning_at_its_soft_edge() {
    let mut world = World::new();
    // Rising from 0 units (west) to 100 (east).
    let land = terrain(&mut world, |x, _| x as f32 / 128.0);
    for name in ["Grass", "Forest Floor", "Snow"] {
        let layer = world.create(ClassName::TerrainLayer).unwrap();
        world.set_parent(layer, Some(land)).unwrap();
        world.set_name(layer, name).unwrap();
    }
    biome(&mut world, land, "Forest Floor", 0.0, 40.0, "plant:Tree");
    let (alpine, _) = biome(&mut world, land, "Snow", 60.0, 10000.0, "prop:Crate");
    let order: Vec<Option<usize>> = rules_of(&world, land).iter().map(|r| r.biome).collect();
    assert_eq!(order, [Some(0), Some(1)]);
    let mut scatter = TerrainScatter::default();
    scatter.update(&mut world);
    let placed = generated(&world, land);
    let trees: Vec<f32> = placed
        .iter()
        .filter(|i| i.source == FoliageSource::Plant(FoliagePlant::Tree))
        .map(ramp_height)
        .collect();
    let rocks: Vec<f32> = placed
        .iter()
        .filter(|i| matches!(i.source, FoliageSource::Prop(_)))
        .map(ramp_height)
        .collect();
    assert!(trees.len() > 100 && rocks.len() > 100);
    // Nothing outside its biome (the fade reaches 4 units past each line).
    assert!(trees.iter().all(|&h| h <= 44.5), "{trees:?}");
    assert!(rocks.iter().all(|&h| h >= 55.5));
    // Thinner across the edge than well inside.
    let band = |low: f32, high: f32| trees.iter().filter(|&&h| h >= low && h < high).count();
    let (inside, edge) = (band(10.0, 18.0), band(38.0, 46.0));
    assert!(
        edge > 0 && edge * 3 < inside * 2,
        "{inside} inside, {edge} at the edge"
    );

    // Painting the forest's ground high up brings trees there and takes the rocks.
    let data = world.terrain_mut(land).unwrap();
    let rect = axcenity_core::SampleRect::new(110, 0, 129, 129);
    let paint = data.paint_mut_in(rect);
    for z in 0..129 {
        for x in 110..129 {
            paint[z * 129 + x] = [0, 255, 0, 0, 0, 0, 0, 0];
        }
    }
    scatter.update(&mut world);
    let placed = generated(&world, land);
    let painted = |i: &&FoliageInstance| i.x >= 111.0;
    assert!(
        placed
            .iter()
            .filter(painted)
            .any(|i| i.source == FoliageSource::Plant(FoliagePlant::Tree))
    );
    assert!(
        !placed
            .iter()
            .filter(painted)
            .any(|i| matches!(i.source, FoliageSource::Prop(_)))
    );

    // A biome switched off places nothing.
    set(&mut world, alpine, "Enabled", Value::Bool(false));
    scatter.update(&mut world);
    assert!(
        !generated(&world, land)
            .iter()
            .any(|i| matches!(i.source, FoliageSource::Prop(_)))
    );
}

#[test]
fn models_name_built_in_plants_props_and_files() {
    use axcenity_core::FoliageProp;
    assert_eq!(
        source(" plant:Grass "),
        Some(FoliageSource::Plant(FoliagePlant::Grass))
    );
    assert_eq!(
        source("prop:Crate"),
        Some(FoliageSource::Prop(FoliageProp::Crate))
    );
    assert_eq!(source("plant:Cactus"), None);
    assert_eq!(source(""), None);
    assert_eq!(
        source("assets/models/Rock.glb"),
        Some(FoliageSource::Model("assets/models/Rock.glb".into()))
    );
    let mut world = World::new();
    let land = terrain(&mut world, |_, _| 0.2);
    rule(&mut world, land, "plant:Cactus;", 8.0);
    assert!(rules_of(&world, land).is_empty(), "nothing it can place");
}

/// How long a forest (trees, undergrowth, grass) takes to place over a
/// 2,048-unit terrain of 1,025 samples, then to remake after one stroke.
/// `cargo test -p axcenity-procedural --release bench_forest -- --ignored --nocapture`
#[test]
#[ignore = "benchmark"]
fn bench_forest_on_a_2048_stud_terrain() {
    let mut world = World::new();
    let workspace = world.workspace();
    let land = world.create(ClassName::Terrain).unwrap();
    world.set_parent(land, Some(workspace)).unwrap();
    set(
        &mut world,
        land,
        "Size",
        Value::Vector3(Vector3::new(2048.0, 200.0, 2048.0)),
    );
    let mut data = TerrainData::flat(1025, 1025, 0.0).unwrap();
    let all = data.bounds();
    let heights = data.heights_mut_in(all);
    for z in 0..1025 {
        for x in 0..1025 {
            heights[z * 1025 + x] =
                0.2 + 0.1 * ((x as f32 * 0.02).sin() * (z as f32 * 0.015).cos());
        }
    }
    world.set_terrain(land, Arc::new(data));
    for (models, spacing, density, avoid) in [
        ("plant:Tree", 9.0, 0.8, 0.0),
        ("plant:Bush", 4.0, 1.5, 4.0),
        ("plant:Grass", 2.0, 10.0, 1.5),
    ] {
        let r = rule(&mut world, land, models, spacing);
        set(&mut world, r, "Density", Value::Number(density));
        set(&mut world, r, "AvoidRadius", Value::Number(avoid));
        set(&mut world, r, "Clumping", Value::Number(0.4));
    }
    let mut scatter = TerrainScatter::default();
    let start = web_time::Instant::now();
    let chunks = scatter.update(&mut world);
    let full = start.elapsed();
    let count = world.terrain(land).unwrap().generated_count();
    let start = web_time::Instant::now();
    assert_eq!(scatter.update(&mut world), 0);
    let idle = start.elapsed();
    let data = world.terrain_mut(land).unwrap();
    let rect = axcenity_core::SampleRect::new(500, 500, 520, 520);
    for h in data
        .heights_mut_in(rect)
        .iter_mut()
        .skip(500 * 1025)
        .take(10)
    {
        *h += 0.01;
    }
    let start = web_time::Instant::now();
    let remade = scatter.update(&mut world);
    let stroke = start.elapsed();
    println!(
        "{count} placed in {chunks} chunks: {full:?} at first, {idle:?} unchanged, {stroke:?} for {remade} chunks after a stroke"
    );
}

/// A rule using every cell shows its grid as rows at the default
/// Randomness (0.8): the spots line up at the grid's own frequency. At 1
/// (a spot anywhere in its cell) the rows are gone, as a forest wants
/// (showcase shoot, 2026-12-21). Without the property a rule lays out as
/// at 0.8, so every saved world keeps its layout.
#[test]
fn randomness_one_leaves_no_rows_and_the_default_keeps_the_old_layout() {
    // How strongly the spots line up along X at the grid's frequency.
    fn rows(world: &World, land: InstanceId, spacing: f32) -> f32 {
        let spots: Vec<glam::Vec2> = generated(world, land)
            .iter()
            .map(|i| xz(world, land, i))
            .collect();
        let (mut cos, mut sin) = (0.0f32, 0.0f32);
        for spot in &spots {
            let phase = std::f32::consts::TAU * spot.x / spacing;
            cos += phase.cos();
            sin += phase.sin();
        }
        (cos * cos + sin * sin).sqrt() / spots.len() as f32
    }
    let mut world = World::new();
    let land = terrain(&mut world, |_, _| 0.2);
    let trees = rule(&mut world, land, "plant:Tree", 8.0);
    let mut scatter = TerrainScatter::default();
    scatter.update(&mut world);
    let before = generated(&world, land);
    let even = rows(&world, land, 8.0);
    set(&mut world, trees, "Randomness", Value::Number(0.8));
    scatter.update(&mut world);
    assert_eq!(generated(&world, land), before, "0.8 is the old layout");
    set(&mut world, trees, "Randomness", Value::Number(1.0));
    scatter.update(&mut world);
    let loose = rows(&world, land, 8.0);
    assert!(even > 0.15 && loose < 0.08, "rows {even} -> {loose}");
}

#[test]
fn a_rule_with_a_gather_radius_places_only_round_what_came_before() {
    let mut world = World::new();
    let land = terrain(&mut world, |_, _| 0.2);
    let tufts = rule(&mut world, land, "plant:Tree", 10.0);
    set(&mut world, tufts, "Density", Value::Number(0.6));
    let pebbles = rule(&mut world, land, "plant:Bush", 1.0);
    set(&mut world, pebbles, "Density", Value::Number(40.0));
    set(&mut world, pebbles, "GatherRadius", Value::Number(2.0));
    let mut scatter = TerrainScatter::default();
    scatter.update(&mut world);
    let placed = generated(&world, land);
    let tree = FoliageSource::Plant(FoliagePlant::Tree);
    let (tufts, pebbles): (Vec<_>, Vec<_>) = placed.iter().partition(|i| i.source == tree);
    let tufts: Vec<_> = tufts.iter().map(|i| xz(&world, land, i)).collect();
    assert!(tufts.len() > 100);
    // About 40% of the 1-unit cells within 2 units of each tuft.
    assert!(pebbles.len() > tufts.len() * 2, "{} pebbles", pebbles.len());
    for pebble in &pebbles {
        let at = xz(&world, land, pebble);
        let nearest = tufts
            .iter()
            .map(|t| t.distance(at))
            .fold(f32::MAX, f32::min);
        assert!(nearest < 2.0, "a pebble {nearest} units from any tuft");
    }
}

#[test]
fn a_gather_rule_gathers_round_that_rule_only_and_an_avoid_rule_avoids_only_it() {
    let mut world = World::new();
    let land = terrain(&mut world, |_, _| 0.2);
    let trees = rule(&mut world, land, "plant:Tree", 12.0);
    world.set_name(trees, "Trees").unwrap();
    set(&mut world, trees, "Density", Value::Number(0.5));
    // A dense ground cover between: gathering round everything above,
    // the cones would stand everywhere.
    let moss = rule(&mut world, land, "plant:Flower", 2.0);
    world.set_name(moss, "Moss").unwrap();
    set(&mut world, moss, "Density", Value::Number(25.0));
    let cones = rule(&mut world, land, "plant:Bush", 1.5);
    set(&mut world, cones, "Density", Value::Number(40.0));
    set(&mut world, cones, "GatherRadius", Value::Number(3.0));
    set(
        &mut world,
        cones,
        "GatherRule",
        Value::String("Trees".into()),
    );
    let saplings = rule(&mut world, land, "plant:Grass", 3.0);
    set(&mut world, saplings, "Density", Value::Number(10.0));
    set(&mut world, saplings, "AvoidRadius", Value::Number(4.0));
    set(
        &mut world,
        saplings,
        "AvoidRule",
        Value::String("Trees".into()),
    );
    let mut scatter = TerrainScatter::default();
    scatter.update(&mut world);
    let placed = generated(&world, land);
    let of = |plant| -> Vec<glam::Vec2> {
        placed
            .iter()
            .filter(|i| i.source == FoliageSource::Plant(plant))
            .map(|i| xz(&world, land, i))
            .collect()
    };
    let (trees, placed_cones, placed_saplings) = (
        of(FoliagePlant::Tree),
        of(FoliagePlant::Bush),
        of(FoliagePlant::Grass),
    );
    let nearest = |at: glam::Vec2| {
        trees
            .iter()
            .map(|t| t.distance(at))
            .fold(f32::MAX, f32::min)
    };
    assert!(trees.len() > 50 && placed_cones.len() > trees.len() && placed_saplings.len() > 50);
    for cone in &placed_cones {
        assert!(
            nearest(*cone) < 3.0,
            "a cone {} units from any tree",
            nearest(*cone)
        );
    }
    // Saplings keep clear of the trees but not of the moss, which covers
    // most of the ground (avoiding every rule above, few would place).
    for sapling in &placed_saplings {
        assert!(
            nearest(*sapling) >= 4.0,
            "a sapling {} units from a tree",
            nearest(*sapling)
        );
    }
    // A name no rule above has gathers round nothing.
    set(
        &mut world,
        cones,
        "GatherRule",
        Value::String("Nothing".into()),
    );
    scatter.update(&mut world);
    let bushes = FoliageSource::Plant(FoliagePlant::Bush);
    assert!(!generated(&world, land).iter().any(|i| i.source == bushes));
}

/// The shortest distance from `at` to the edge of the square from `low`
/// to `high`, and whether it's inside.
fn to_square_edge(at: glam::Vec2, low: f32, high: f32) -> (f32, bool) {
    let inside = at.x > low && at.x < high && at.y > low && at.y < high;
    let distance = if inside {
        (at.x - low)
            .min(high - at.x)
            .min(at.y - low)
            .min(high - at.y)
    } else {
        let d = glam::Vec2::new(
            (low - at.x).max(at.x - high).max(0.0),
            (low - at.y).max(at.y - high).max(0.0),
        );
        d.length()
    };
    (distance, inside)
}

#[test]
fn a_rule_with_a_shore_width_keeps_round_the_waters_edge() {
    let mut world = World::new();
    let land = terrain(&mut world, |_, _| 0.2);
    // A pond over cells 40 to 79 (units 80 to 160 from the corner, -48 to
    // 32 in the world), 5 units deep, across chunk edges.
    {
        let mut data = (**world.terrain(land).unwrap()).clone();
        let rect = data.bounds();
        let water = data.water_mut_in(rect);
        for z in 40..80 {
            for x in 40..80 {
                water[z * 129 + x] = 0.25;
            }
        }
        world.set_terrain(land, Arc::new(data));
    }
    let reeds = rule(&mut world, land, "plant:Bush", 2.0);
    set(&mut world, reeds, "ShoreWidth", Value::Number(6.0));
    let mut scatter = TerrainScatter::default();
    scatter.update(&mut world);
    let (low, high) = (-48.0, 32.0);
    let dry = generated(&world, land);
    assert!(dry.len() > 150, "{} on the bank", dry.len());
    let mut near = 0;
    for reed in &dry {
        let (distance, inside) = to_square_edge(xz(&world, land, reed), low, high);
        assert!(
            !inside || distance < 1.0,
            "in the pond, {distance} from its edge"
        );
        // Within the width, give or take a sample (2 units) where the
        // edge is found.
        assert!(distance < 8.0, "{distance} units from the water");
        near += usize::from(distance < 3.0);
    }
    assert!(near > dry.len() / 3, "thickest by the water");
    // Allowed in the water too, it keeps to the shallows round its edge.
    set(&mut world, reeds, "Underwater", Value::Bool(true));
    scatter.update(&mut world);
    let both = generated(&world, land);
    let wet: Vec<_> = both
        .iter()
        .map(|i| to_square_edge(xz(&world, land, i), low, high))
        .filter(|&(distance, inside)| inside && distance > 1.0)
        .collect();
    assert!(wet.len() > 100, "{} in the shallows", wet.len());
    assert!(wet.iter().all(|&(distance, _)| distance < 8.0));
}

/// A rule of painted water only (the Lake brush's bank plants) rings a
/// pond but not the terrain's own water, so a sea made later gets no
/// reeds (2026-12-30 review).
#[test]
fn a_rule_of_painted_water_only_keeps_off_the_sea_and_its_shore() {
    let mut world = World::new();
    // Low ground (10 units) toward -X rising to 30 between samples 30 and
    // 50; the sea at 20 meets it at sample 40, world X -48.
    let land = terrain(&mut world, |x, _| {
        0.1 + 0.2 * ((x as f32 - 30.0) / 20.0).clamp(0.0, 1.0)
    });
    set(&mut world, land, "Water", Value::Bool(true));
    set(&mut world, land, "WaterLevel", Value::Number(20.0));
    // A pond 5 units deep over samples 80 to 99 (world 32 to 70).
    {
        let mut data = (**world.terrain(land).unwrap()).clone();
        let rect = data.bounds();
        let water = data.water_mut_in(rect);
        for z in 80..100 {
            for x in 80..100 {
                water[z * 129 + x] = 0.35;
            }
        }
        world.set_terrain(land, Arc::new(data));
    }
    let reeds = rule(&mut world, land, "plant:Bush", 2.0);
    set(&mut world, reeds, "ShoreWidth", Value::Number(6.0));
    set(&mut world, reeds, "Underwater", Value::Bool(true));
    let mut scatter = TerrainScatter::default();
    scatter.update(&mut world);
    let by_sea = |world: &World| {
        generated(world, land)
            .iter()
            .filter(|i| xz(world, land, i).x < -30.0)
            .count()
    };
    let by_pond = |world: &World| {
        generated(world, land)
            .iter()
            .filter(|i| xz(world, land, i).x > 20.0)
            .count()
    };
    assert!(by_sea(&world) > 50, "{} by the sea", by_sea(&world));
    assert!(by_pond(&world) > 50, "{} by the pond", by_pond(&world));
    set(&mut world, reeds, "PaintedWaterOnly", Value::Bool(true));
    scatter.update(&mut world);
    assert_eq!(by_sea(&world), 0);
    assert!(by_pond(&world) > 50, "{} by the pond", by_pond(&world));
}

#[test]
fn a_plant_taken_away_by_hand_stays_gone_and_its_neighbours_stay_put() {
    let mut world = World::new();
    let land = terrain(&mut world, |x, z| ((x * 7 + z * 3) % 50) as f32 * 0.002);
    let trees = rule(&mut world, land, "plant:Tree", 10.0);
    set(&mut world, trees, "Density", Value::Number(0.6));
    let bushes = rule(&mut world, land, "plant:Bush", 3.0);
    set(&mut world, bushes, "AvoidRadius", Value::Number(5.0));
    let mut scatter = TerrainScatter::default();
    scatter.update(&mut world);
    let before = generated(&world, land);
    let tree = FoliageSource::Plant(FoliagePlant::Tree);
    let gone = before.iter().find(|i| i.source == tree).unwrap().clone();
    assert!(world.terrain_mut(land).unwrap().remove_generated(&gone));
    // Gone at once, before the rules run again.
    assert_eq!(generated(&world, land).len(), before.len() - 1);
    // Running again remakes only its chunk, and leaves it out; every other
    // plant, the bushes that kept clear of it too, stays where it was.
    assert_eq!(scatter.update(&mut world), 1);
    let after = generated(&world, land);
    let expected: Vec<_> = before.iter().filter(|i| *i != &gone).cloned().collect();
    assert_eq!(after, expected);
    // Sculpting the ground there makes the chunk again: still gone.
    let all = world.terrain(land).unwrap().bounds();
    let heights = world.terrain_mut(land).unwrap().heights_mut_in(all);
    for height in heights.iter_mut() {
        *height += 0.01;
    }
    scatter.update(&mut world);
    assert!(
        !generated(&world, land)
            .iter()
            .any(|i| i.source == tree && i.x == gone.x && i.z == gone.z)
    );
    // Letting the rules have every spot again puts it back.
    world.terrain_mut(land).unwrap().clear_removed_plants();
    scatter.update(&mut world);
    assert!(
        generated(&world, land)
            .iter()
            .any(|i| i.source == tree && i.x == gone.x && i.z == gone.z)
    );
}
