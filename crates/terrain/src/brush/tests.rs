use super::*;
use axcenity_core::FoliageSource;

fn flat(height: f32) -> (TerrainData, Placement) {
    // 2 units between samples, 100 units of height, centered on the origin.
    let data = TerrainData::flat(65, 65, height).unwrap();
    let placement = Placement {
        position: Vec3::ZERO,
        size: Vec3::new(128.0, 100.0, 128.0),
    };
    (data, placement)
}

fn height_at(data: &TerrainData, placement: &Placement, x: f32, z: f32) -> f32 {
    placement.ground_y(data, x, z).unwrap()
}

#[test]
fn falloff_is_full_inside_and_fades_to_nothing_at_the_rim() {
    let brush = Brush {
        radius: 10.0,
        falloff: 0.5,
        ..Brush::default()
    };
    assert_eq!(brush.weight(Vec2::ZERO), 1.0);
    assert_eq!(brush.weight(Vec2::new(5.0, 0.0)), 1.0);
    assert_eq!(brush.weight(Vec2::new(7.5, 0.0)), 0.5);
    assert_eq!(brush.weight(Vec2::new(10.0, 0.0)), 0.0);
    assert!(brush.weight(Vec2::new(9.0, 0.0)) < brush.weight(Vec2::new(8.0, 0.0)));
    // A square brush reaches its corners.
    let square = Brush {
        shape: Shape::Square,
        falloff: 0.0,
        ..brush
    };
    assert_eq!(square.weight(Vec2::new(9.0, 9.0)), 1.0);
    let hard = Brush {
        falloff: 0.0,
        ..Brush::default()
    };
    assert_eq!(hard.weight(Vec2::new(11.9, 0.0)), 1.0);
    for curve in Curve::ALL {
        assert_eq!(curve.shape(0.0), 0.0);
        assert_eq!(curve.shape(1.0), 1.0);
    }
}

#[test]
fn raising_lifts_the_middle_most_and_leaves_the_rest_alone() {
    let (mut data, placement) = flat(0.2);
    let brush = Brush::default();
    let rect = apply(&mut data, &placement, &brush, &Operation::Raise, Vec3::ZERO);
    assert!(!rect.is_empty());
    let middle = height_at(&data, &placement, 0.0, 0.0);
    let edge = height_at(&data, &placement, 10.0, 0.0);
    assert!(
        middle > 20.0 && edge > 20.0 && edge < middle,
        "{middle} {edge}"
    );
    assert_eq!(height_at(&data, &placement, 40.0, 40.0), 20.0);
    // Only samples within the brush's reach changed.
    assert!(rect.width() <= 15 && rect.depth() <= 15, "{rect:?}");

    apply(&mut data, &placement, &brush, &Operation::Lower, Vec3::ZERO);
    assert!((height_at(&data, &placement, 0.0, 0.0) - 20.0).abs() < 1e-4);
}

#[test]
fn height_limits_stop_raising() {
    let (mut data, placement) = flat(0.2);
    let brush = Brush {
        strength: 1.0,
        height_limits: Some((0.0, 21.0)),
        ..Brush::default()
    };
    for _ in 0..20 {
        apply(&mut data, &placement, &brush, &Operation::Raise, Vec3::ZERO);
    }
    assert!((height_at(&data, &placement, 0.0, 0.0) - 21.0).abs() < 1e-3);
}

#[test]
fn smoothing_removes_a_spike_but_keeps_a_broad_hill() {
    let (mut data, placement) = flat(0.0);
    // A broad hill, and one spike on it.
    let all = data.bounds();
    let heights = data.heights_mut_in(all);
    for z in 0..65 {
        for x in 0..65 {
            let d = ((x as f32 - 32.0).powi(2) + (z as f32 - 32.0).powi(2)).sqrt();
            heights[z * 65 + x] = (0.3 - d * 0.01).max(0.0);
        }
    }
    heights[32 * 65 + 34] += 0.2;
    let hill_before = data.height(28, 32);
    let brush = Brush {
        radius: 16.0,
        strength: 1.0,
        ..Brush::default()
    };
    for _ in 0..4 {
        apply(
            &mut data,
            &placement,
            &brush,
            &Operation::Smooth,
            Vec3::ZERO,
        );
    }
    let spike = data.height(34, 32) - (data.height(33, 32) + data.height(35, 32)) / 2.0;
    // It started 0.2 above its neighbours.
    assert!(spike < 0.03, "the spike is mostly gone: {spike}");
    assert!(
        (data.height(28, 32) - hill_before).abs() < 0.01,
        "the hill keeps its height"
    );
}

#[test]
fn flatten_pulls_toward_the_target_and_can_go_one_way_only() {
    let (mut data, placement) = flat(0.5);
    let brush = Brush {
        strength: 1.0,
        falloff: 0.0,
        ..Brush::default()
    };
    let down = Operation::Flatten {
        target: 30.0,
        mode: FlattenMode::Both,
    };
    for _ in 0..12 {
        apply(&mut data, &placement, &brush, &down, Vec3::ZERO);
    }
    assert!((height_at(&data, &placement, 0.0, 0.0) - 30.0).abs() < 0.05);
    let raise_only = Operation::Flatten {
        target: 10.0,
        mode: FlattenMode::RaiseOnly,
    };
    apply(&mut data, &placement, &brush, &raise_only, Vec3::ZERO);
    assert!((height_at(&data, &placement, 0.0, 0.0) - 30.0).abs() < 0.05);
}

#[test]
fn stamps_add_their_shape_and_symmetry_mirrors_it() {
    let (mut data, placement) = flat(0.2);
    let brush = Brush {
        radius: 20.0,
        strength: 0.5,
        symmetry: Symmetry::X,
        ..Brush::default()
    };
    let stamp = Operation::Stamp(Stamp::default());
    apply(
        &mut data,
        &placement,
        &brush,
        &stamp,
        Vec3::new(-30.0, 20.0, 0.0),
    );
    let left = height_at(&data, &placement, -30.0, 0.0);
    let right = height_at(&data, &placement, 30.0, 0.0);
    assert!(left > 40.0, "{left}");
    assert!((left - right).abs() < 1e-3);
    let crater = Operation::Stamp(Stamp {
        shape: StampShape::Crater,
        ..Stamp::default()
    });
    let brush = Brush {
        symmetry: Symmetry::None,
        ..brush
    };
    apply(
        &mut data,
        &placement,
        &brush,
        &crater,
        Vec3::new(0.0, 20.0, 30.0),
    );
    assert!(height_at(&data, &placement, 0.0, 30.0) < 20.0);
}

#[test]
fn paint_blends_toward_a_layer_keeps_locked_ones_and_erases_back_to_auto() {
    let unlocked = [false; MAX_TERRAIN_LAYERS];
    let paint = |layer| Operation::Paint {
        layer,
        mode: PaintMode::Blend,
        locked: unlocked,
    };
    let mut sample = [0; MAX_TERRAIN_LAYERS];
    sample = paint_sample(sample, &paint(2), 0.5);
    assert_eq!(sample[2], 128);
    sample = paint_sample(sample, &paint(2), 1.0);
    assert_eq!(sample[2], 255);
    sample = paint_sample(sample, &paint(1), 0.5);
    assert_eq!((sample[1], sample[2]), (128, 127));

    let mut locked = unlocked;
    locked[1] = true;
    let over = Operation::Paint {
        layer: 3,
        mode: PaintMode::Replace,
        locked,
    };
    let painted = paint_sample(sample, &over, 0.2);
    assert_eq!((painted[1], painted[2], painted[3]), (128, 0, 127));
    let erased = paint_sample(painted, &Operation::Erase { locked: unlocked }, 1.0);
    assert_eq!(erased, [0; MAX_TERRAIN_LAYERS]);
    for sample in [sample, painted, erased] {
        assert!(sample.iter().map(|&w| u32::from(w)).sum::<u32>() <= 255);
    }
}

/// The highest ground after a `seconds` stroke of `brush` at 60 frames a
/// second, from x = -20 to 20 across a 512 × 512 terrain 128 units tall
/// whose ground starts a quarter of the way up (as Create terrain makes
/// it), stamping again every 0.05 s held still (as the editor does).
fn top_after_a_stroke(brush: &Brush, seconds: f32) -> f32 {
    let mut data = TerrainData::flat(257, 257, 0.25).unwrap();
    let placement = Placement {
        position: Vec3::ZERO,
        size: Vec3::new(512.0, 128.0, 512.0),
    };
    let mut stroke = Stroke::new();
    let frames = (seconds * 60.0) as usize;
    for frame in 0..=frames {
        let x = -20.0 + 40.0 * frame as f32 / frames as f32;
        let at = Vec3::new(x, 0.0, 0.0);
        for center in stroke.advance(at, brush.spacing_studs(), 1.0 / 60.0, Some(0.05)) {
            apply(&mut data, &placement, brush, &Operation::Raise, center);
        }
    }
    (-20..=20)
        .map(|x| height_at(&data, &placement, x as f32, 0.0))
        .fold(f32::MIN, f32::max)
}

#[test]
fn a_two_second_stroke_of_a_big_brush_makes_a_hill_not_a_plateau_at_the_top() {
    // The round 5 shoot: Size 90 at the default strength went from the
    // ground (32) to the top (128) in one slow 2 s drag.
    let big = Brush {
        radius: 90.0,
        ..Brush::default()
    };
    let rise = top_after_a_stroke(&big, 2.0) - 32.0;
    assert!((3.0..20.0).contains(&rise), "{rise}");
    // A small brush still raises the ground, more gently.
    let small = top_after_a_stroke(&Brush::default(), 2.0) - 32.0;
    assert!((1.0..rise).contains(&small), "{small}");
}

#[test]
fn a_slow_drag_stamps_as_often_as_holding_still_not_more() {
    let count = |step: f32| {
        let mut stroke = Stroke::new();
        (0..60)
            .map(|frame| {
                let at = Vec3::new(frame as f32 * step, 0.0, 0.0);
                stroke.advance(at, 3.0, 1.0 / 60.0, Some(0.05)).len()
            })
            .sum::<usize>()
    };
    let held = count(0.0);
    // 0.1 units a frame: a stamp every 3 units would be 2 in the second.
    let slow = count(0.1);
    assert!((14..=21).contains(&held), "{held}");
    assert!(slow <= held, "{slow} > {held}");
}

#[test]
fn stamps_are_spaced_evenly_however_fast_the_mouse_moves() {
    let mut stroke = Stroke::new();
    assert_eq!(stroke.advance(Vec3::ZERO, 2.0, 0.0, None), vec![Vec3::ZERO]);
    // One big jump of 10 units: stamps at 2, 4, 6, 8 and 10, no gaps.
    let stamps = stroke.advance(Vec3::new(10.0, 0.0, 0.0), 2.0, 0.016, None);
    let xs: Vec<f32> = stamps.iter().map(|p| p.x.round()).collect();
    assert_eq!(xs, vec![2.0, 4.0, 6.0, 8.0, 10.0]);
    // Small moves add up.
    assert!(
        stroke
            .advance(Vec3::new(11.0, 0.0, 0.0), 2.0, 0.016, None)
            .is_empty()
    );
    let next = stroke.advance(Vec3::new(12.5, 0.0, 0.0), 2.0, 0.016, None);
    assert_eq!(next.len(), 1);
    assert!((next[0].x - 12.0).abs() < 1e-5);
    // Held still, it repeats.
    assert!(
        stroke
            .advance(Vec3::new(12.5, 0.0, 0.0), 2.0, 0.03, Some(0.05))
            .is_empty()
    );
    assert_eq!(
        stroke
            .advance(Vec3::new(12.5, 0.0, 0.0), 2.0, 0.03, Some(0.05))
            .len(),
        1
    );
}

#[test]
fn a_recorded_stroke_undoes_and_redoes_and_keeps_only_the_chunks_it_changed() {
    let (mut data, placement) = flat(0.2);
    let original = data.heights().to_vec();
    let brush = Brush::default();
    let mut recorder = EditRecorder::new();
    let mut stroke = Stroke::new();
    for x in [-20.0, -10.0, 0.0] {
        for point in stroke.advance(Vec3::new(x, 20.0, 0.0), brush.spacing_studs(), 0.0, None) {
            let rect = footprint(&data, &placement, Vec2::new(point.x, point.z), brush.radius);
            recorder.before_change(&data, rect);
            apply(&mut data, &placement, &brush, &Operation::Raise, point);
        }
    }
    let edited = data.heights().to_vec();
    let edit = recorder.finish(&data).unwrap();
    // 65 samples is 2 × 2 chunks; the stroke stays in the middle row.
    assert!(edit.before.len() <= 4);
    edit.undo(&mut data);
    assert_eq!(data.heights(), original.as_slice());
    edit.redo(&mut data);
    assert_eq!(data.heights(), edited.as_slice());

    // A stroke that changes nothing leaves nothing to undo.
    let mut recorder = EditRecorder::new();
    recorder.before_change(&data, SampleRect::new(0, 0, 3, 3));
    assert!(recorder.finish(&data).is_none());
}

fn hard_brush(radius: f32) -> Brush {
    Brush {
        radius,
        strength: 1.0,
        falloff: 0.0,
        ..Brush::default()
    }
}

fn item(source: FoliageSource, weight: f32) -> ScatterItem {
    ScatterItem {
        weight,
        ..ScatterItem::new(source)
    }
}

fn grass() -> FoliageSource {
    FoliageSource::Plant(axcenity_core::FoliagePlant::Grass)
}

fn crate_prop() -> FoliageSource {
    FoliageSource::Prop(axcenity_core::FoliageProp::Crate)
}

fn rock() -> FoliageSource {
    FoliageSource::Prop(axcenity_core::FoliageProp::Rock)
}

fn scatter(items: Vec<ScatterItem>, density: f32, spacing: f32) -> Operation {
    Operation::Scatter(Scatter {
        items,
        density,
        spacing,
        erase: None,
        seed: 7,
        keep_out: None,
    })
}

fn count(data: &TerrainData, source: &FoliageSource) -> usize {
    data.foliage()
        .iter()
        .filter(|instance| instance.source == *source)
        .count()
}

#[test]
fn scatter_mixes_items_by_weight_with_each_items_settings() {
    let (mut data, placement) = flat(0.2);
    let brush = hard_brush(30.0);
    let rocks = ScatterItem {
        min_scale: 2.0,
        max_scale: 3.0,
        rotation: 90.0,
        collide: true,
        align_to_slope: 0.5,
        sink: 0.25,
        ..item(rock(), 3.0)
    };
    let off = ScatterItem {
        enabled: false,
        ..item(crate_prop(), 50.0)
    };
    let items = vec![item(grass(), 1.0), rocks, off];
    assert_eq!(shares(&items), vec![0.25, 0.75, 0.0]);
    // Stamps across the terrain, for a large sample.
    let operation = scatter(items, 0.3, 0.0);
    for x in [-40.0, 0.0, 40.0] {
        for z in [-40.0, 0.0, 40.0] {
            apply(
                &mut data,
                &placement,
                &brush,
                &operation,
                Vec3::new(x, 0.0, z),
            );
        }
    }
    let (grasses, rocks, crates) = (
        count(&data, &grass()),
        count(&data, &rock()),
        count(&data, &crate_prop()),
    );
    let total = grasses + rocks;
    assert!(total > 400, "placed {total}");
    assert_eq!(crates, 0, "an item that's off isn't placed");
    let rock_share = rocks as f32 / total as f32;
    assert!(
        (rock_share - 0.75).abs() < 0.06,
        "rocks are {rock_share} of the mix"
    );
    for instance in data.foliage() {
        if instance.source == rock() {
            assert!((2.0..=3.0).contains(&instance.scale), "{}", instance.scale);
            assert!((0.0..=std::f32::consts::FRAC_PI_2 + 1e-4).contains(&instance.yaw));
            assert!(instance.collide);
            assert_eq!((instance.lean, instance.sink), (0.5, 0.25));
        } else {
            assert!(
                (0.85..=1.15).contains(&instance.scale),
                "{}",
                instance.scale
            );
            assert!(!instance.collide);
            assert_eq!((instance.lean, instance.sink), (0.0, 0.0));
        }
    }
    // The same seed and stamps place the same items.
    let (mut again, _) = flat(0.2);
    for x in [-40.0, 0.0, 40.0] {
        for z in [-40.0, 0.0, 40.0] {
            apply(
                &mut again,
                &placement,
                &brush,
                &operation,
                Vec3::new(x, 0.0, z),
            );
        }
    }
    assert_eq!(again.foliage(), data.foliage());
}

#[test]
fn scatter_keeps_its_spacing_and_stamping_again_adds_no_closer_items() {
    let (mut data, placement) = flat(0.2);
    let brush = hard_brush(20.0);
    let spacing = 3.0;
    let operation = scatter(vec![item(grass(), 1.0), item(rock(), 1.0)], 2.0, spacing);
    apply(&mut data, &placement, &brush, &operation, Vec3::ZERO);
    let first = data.foliage().len();
    assert!(first > 20, "placed {first}");
    // The same ground again (another seed): only the gaps fill.
    let Operation::Scatter(mut again) = operation.clone() else {
        unreachable!()
    };
    again.seed = 99;
    for _ in 0..3 {
        apply(
            &mut data,
            &placement,
            &brush,
            &Operation::Scatter(again.clone()),
            Vec3::new(2.0, 0.0, 1.0),
        );
        again.seed += 1;
    }
    let points: Vec<Vec2> = data
        .foliage()
        .iter()
        .map(|i| placement.to_world_xz(&data, Vec2::new(i.x, i.z)))
        .collect();
    for (a, p) in points.iter().enumerate() {
        for q in &points[a + 1..] {
            assert!(
                p.distance(*q) >= spacing - 1e-3,
                "{p} and {q} are too close"
            );
        }
    }
    // Without spacing, the same stroke piles far more on.
    let (mut piled, _) = flat(0.2);
    let dense = scatter(vec![item(grass(), 1.0)], 2.0, 0.0);
    apply(&mut piled, &placement, &brush, &dense, Vec3::ZERO);
    assert!(piled.foliage().len() > first * 2);
}

#[test]
fn scatter_erases_the_palettes_items_or_everything_and_undoes_as_one_step() {
    let (mut data, placement) = flat(0.2);
    let brush = hard_brush(16.0);
    let mut recorder = EditRecorder::new();
    recorder.before_change(
        &data,
        footprint(&data, &placement, Vec2::ZERO, brush.radius),
    );
    let grass_only = scatter(vec![item(grass(), 1.0)], 0.3, 0.0);
    apply(&mut data, &placement, &brush, &grass_only, Vec3::ZERO);
    let rocks_only = scatter(vec![item(rock(), 1.0)], 0.1, 0.0);
    apply(&mut data, &placement, &brush, &rocks_only, Vec3::ZERO);
    let (grasses, rocks) = (count(&data, &grass()), count(&data, &rock()));
    assert!(grasses > 5 && rocks > 2, "{grasses} grass, {rocks} rocks");

    let heights = data.heights().to_vec();
    let edit = recorder.finish(&data).unwrap();
    edit.undo(&mut data);
    assert!(data.foliage().is_empty());
    assert_eq!(data.heights(), heights.as_slice());
    edit.redo(&mut data);
    assert_eq!(data.foliage().len(), grasses + rocks);

    // Erasing with the grass palette leaves the rocks.
    let erase = |items, what| {
        Operation::Scatter(Scatter {
            erase: Some(what),
            ..match scatter(items, 0.0, 0.0) {
                Operation::Scatter(scatter) => scatter,
                _ => unreachable!(),
            }
        })
    };
    apply(
        &mut data,
        &placement,
        &brush,
        &erase(vec![item(grass(), 1.0)], ScatterErase::Palette),
        Vec3::ZERO,
    );
    assert_eq!((count(&data, &grass()), count(&data, &rock())), (0, rocks));
    // An item that's off isn't erased by its palette.
    let off = ScatterItem {
        enabled: false,
        ..item(rock(), 1.0)
    };
    apply(
        &mut data,
        &placement,
        &brush,
        &erase(vec![off.clone()], ScatterErase::Palette),
        Vec3::ZERO,
    );
    assert_eq!(count(&data, &rock()), rocks);
    // Erase everything takes any painted foliage, whatever the palette.
    apply(
        &mut data,
        &placement,
        &brush,
        &erase(vec![off], ScatterErase::Everything),
        Vec3::ZERO,
    );
    assert!(data.foliage().is_empty());
}

/// A dug pond on flat ground: a bowl under the brush, never raised, water
/// only where its ground dips under it, and its edge, where the water
/// meets the bank, round, not the cells' steps (2026-12-30 beginner's walk).
#[test]
fn a_dug_pond_meets_its_bank_in_a_round_waterline() {
    let (mut data, placement) = flat(0.2);
    let brush = Brush {
        radius: 8.0,
        ..Brush::default()
    };
    // Off the grid, so no sample sits on the circle by luck.
    let middle = Vec2::new(0.7, -0.4);
    let level = 20.0 - pond_below(2.0);
    let pond = Operation::Water {
        level,
        erase: false,
        dig: 1.5,
    };
    apply(
        &mut data,
        &placement,
        &brush,
        &pond,
        Vec3::new(middle.x, 20.0, middle.y),
    );
    assert!(
        data.heights().iter().all(|&h| h <= 0.2 + 1e-6),
        "never raised"
    );
    let deepest = level - height_at(&data, &placement, middle.x, middle.y);
    assert!((1.0..=1.5).contains(&deepest), "{deepest} deep");
    // The bank rises out of the water to the ground and stops there.
    assert!(height_at(&data, &placement, middle.x + 9.0, middle.y) < 20.0 - 0.1);
    assert!((height_at(&data, &placement, middle.x + 12.0, middle.y) - 20.0).abs() < 1e-3);
    // Water in every cell whose ground dips under it, and no other.
    let target = placement.height_of(level);
    let (size_x, size_z) = data.size();
    let mut cells = 0;
    for z in 0..size_z - 1 {
        for x in 0..size_x - 1 {
            let dips = [(0, 0), (1, 0), (0, 1), (1, 1)]
                .iter()
                .any(|&(dx, dz)| data.heights()[(z + dz) * size_x + x + dx] < target);
            assert_eq!(data.water_at(x, z).is_some(), dips, "cell ({x}, {z})");
            cells += usize::from(dips);
        }
    }
    assert!(cells > 50, "{cells} cells of water");
    // Where the water's surface meets the ground's triangles, all round:
    // on the brush's circle, short of it only by how a triangle's flat
    // face cuts a corner of the round bank, and never in a step between
    // neighbouring ways (on the old bowl, which met flat ground within a
    // sample of its waterline, it went in steps and notches).
    let mut last: Option<f32> = None;
    for i in 0..=72 {
        let angle = i as f32 / 72.0 * std::f32::consts::TAU;
        let way = Vec2::new(angle.cos(), angle.sin());
        let edge = (0..2000)
            .map(|step| step as f32 * 0.01)
            .find(|&r| {
                let at = middle + way * r;
                height_at(&data, &placement, at.x, at.y) >= level
            })
            .unwrap();
        assert!((edge - 8.0).abs() < 0.15, "{edge} out at {angle} rad");
        if let Some(last) = last {
            assert!(
                (edge - last).abs() < 0.1,
                "{last} then {edge} at {angle} rad"
            );
        }
        last = Some(edge);
    }
}

/// Shift over a dug pond fills its ground back in where the water goes:
/// no dry pit is left under the water's level, and the water left meets
/// the new bank on the brush's circle.
#[test]
fn taking_water_from_a_dug_pond_fills_its_ground_back_in() {
    let (mut data, placement) = flat(0.2);
    let level = 20.0 - pond_below(2.0);
    let brush = Brush {
        radius: 10.0,
        ..Brush::default()
    };
    let dig = Operation::Water {
        level,
        erase: false,
        dig: 1.5,
    };
    apply(
        &mut data,
        &placement,
        &brush,
        &dig,
        Vec3::new(0.0, 20.0, 0.0),
    );
    let dug = data.heights().to_vec();
    // A bite out of its side.
    let bite = Vec2::new(8.0, 0.3);
    let small = Brush {
        radius: 5.0,
        ..Brush::default()
    };
    let take = Operation::Water {
        level,
        erase: true,
        dig: 1.0,
    };
    apply(
        &mut data,
        &placement,
        &small,
        &take,
        Vec3::new(bite.x, 20.0, bite.y),
    );
    assert!(
        data.heights().iter().zip(&dug).all(|(now, was)| now >= was),
        "never lowered"
    );
    let target = placement.height_of(level);
    let (size_x, size_z) = data.size();
    let mut dry_pits = 0;
    for z in 0..size_z - 1 {
        for x in 0..size_x - 1 {
            let dips = [(0, 0), (1, 0), (0, 1), (1, 1)]
                .iter()
                .any(|&(dx, dz)| data.heights()[(z + dz) * size_x + x + dx] < target);
            if dips && data.water_at(x, z).is_none() {
                dry_pits += 1;
            }
            if data.water_at(x, z).is_some() {
                assert!(dips, "water over the ground at cell ({x}, {z})");
            }
        }
    }
    assert_eq!(dry_pits, 0);
    // Water still in the middle; the bite is land.
    assert!(height_at(&data, &placement, 0.0, 0.0) < level - 1.0);
    assert!(height_at(&data, &placement, bite.x, bite.y) >= level);
    // Toward the pond's middle, the waterline is on the bite's circle.
    for i in 0..=12 {
        let angle = std::f32::consts::PI * (0.75 + 0.5 * i as f32 / 12.0);
        let way = Vec2::new(angle.cos(), angle.sin());
        let edge = (0..1000)
            .map(|step| step as f32 * 0.01)
            .find(|&r| {
                let at = bite + way * r;
                height_at(&data, &placement, at.x, at.y) < level
            })
            .unwrap();
        assert!((edge - 5.0).abs() < 0.2, "{edge} out at {angle} rad");
    }
}

/// Shift fills back only what the Lake brush dug: a hollow shaped by hand
/// first, a lake then painted in it, comes back as the hand left it when
/// the water is taken away, dry.
#[test]
fn taking_water_from_a_lake_in_a_hollow_made_by_hand_gives_the_hollow_back() {
    let (mut data, placement) = flat(0.2);
    // A hollow 4 deep, 12 round, lowered by hand.
    let lower = Brush {
        radius: 12.0,
        falloff: 0.5,
        ..Brush::default()
    };
    for _ in 0..40 {
        apply(
            &mut data,
            &placement,
            &lower,
            &Operation::Lower,
            Vec3::new(0.0, 20.0, 0.0),
        );
    }
    let floor = height_at(&data, &placement, 0.0, 0.0);
    assert!(floor < 17.0, "{floor}");
    let shaped = data.heights().to_vec();
    // A lake painted from its rim, dug wherever the bowl is lower.
    let level = 20.0 - pond_below(2.0);
    let brush = Brush {
        radius: 10.0,
        ..Brush::default()
    };
    let dig = Operation::Water {
        level,
        erase: false,
        dig: 1.5,
    };
    apply(
        &mut data,
        &placement,
        &brush,
        &dig,
        Vec3::new(0.0, 20.0, 0.0),
    );
    assert!(data.has_water());
    // Taken away all over, with a brush as big as the hollow and more.
    let take = Operation::Water {
        level,
        erase: true,
        dig: 1.0,
    };
    let wide = Brush {
        radius: 16.0,
        ..Brush::default()
    };
    apply(
        &mut data,
        &placement,
        &wide,
        &take,
        Vec3::new(0.0, 20.0, 0.0),
    );
    assert!(!data.has_water(), "the water is gone");
    // Every sample is back to the hand's ground or the dug bowl's, never
    // over the hand's: the hollow's floor is still its floor.
    for (index, (&now, &hand)) in data.heights().iter().zip(&shaped).enumerate() {
        assert!(
            now <= hand + 1e-6,
            "sample {index} raised over the hand's ground"
        );
    }
    assert!((height_at(&data, &placement, 0.0, 0.0) - floor).abs() < 1e-3);
    // Where the bowl dug under the hand's ground, well inside the brush
    // (where its bank reaches the ground the pond was dug from), it's
    // filled back to just that.
    let (size_x, _) = data.size();
    let mut restored = 0;
    for &index in data.undug().keys() {
        let index = index as usize;
        let at = placement.to_world_xz(
            &data,
            Vec2::new((index % size_x) as f32, (index / size_x) as f32),
        );
        if at.length() < 13.0 {
            assert!(
                (data.heights()[index] - shaped[index]).abs() < 1e-6,
                "sample {index}"
            );
            restored += 1;
        }
    }
    assert!(restored > 4, "{restored} dug samples");
}

#[test]
fn water_fills_the_cells_under_the_brush_at_its_level_and_undoes() {
    let (mut data, placement) = flat(0.2);
    let brush = Brush {
        radius: 6.0,
        falloff: 0.0,
        ..Brush::default()
    };
    let mut recorder = EditRecorder::new();
    recorder.before_change(
        &data,
        footprint(&data, &placement, Vec2::ZERO, brush.radius),
    );
    let fill = Operation::Water {
        level: 25.0,
        erase: false,
        dig: 0.0,
    };
    let rect = apply(
        &mut data,
        &placement,
        &brush,
        &fill,
        Vec3::new(0.0, 20.0, 0.0),
    );
    assert!(!rect.is_empty());
    // The middle sample is (32, 32): 25 units up a 100-unit range.
    assert_eq!(data.water_at(32, 32), Some(0.25));
    assert_eq!(data.water_at(2, 2), None, "outside the brush stays dry");
    // Painting changes no heights.
    assert!(data.heights().iter().all(|&h| h == 0.2));
    let edit = recorder
        .finish(&data)
        .expect("the stroke changed the water");
    edit.undo(&mut data);
    assert!(!data.has_water());
    edit.redo(&mut data);
    assert_eq!(data.water_at(32, 32), Some(0.25));
    // Erasing takes it away again.
    let erase = Operation::Water {
        level: 0.0,
        erase: true,
        dig: 0.0,
    };
    apply(
        &mut data,
        &placement,
        &brush,
        &erase,
        Vec3::new(0.0, 20.0, 0.0),
    );
    assert!(!data.has_water());
}

/// The Water brush held still stamps every 0.05 s: a stamp that changes no
/// cell marks no chunk as changed (each mark rebuilt the chunk's water mesh
/// and its neighbours'), and one that changes a few marks only theirs.
#[test]
fn a_water_stamp_that_changes_nothing_marks_no_chunk() {
    let (mut data, placement) = flat(0.2);
    let brush = Brush {
        radius: 6.0,
        falloff: 0.0,
        ..Brush::default()
    };
    let fill = Operation::Water {
        level: 25.0,
        erase: false,
        dig: 0.0,
    };
    let middle = Vec3::new(0.0, 20.0, 0.0);
    apply(&mut data, &placement, &brush, &fill, middle);
    let (chunks_x, chunks_z) = data.chunk_counts();
    let versions = |data: &TerrainData| {
        (0..chunks_z)
            .flat_map(|cz| (0..chunks_x).map(move |cx| (cx, cz)))
            .map(|(cx, cz)| data.chunk_water_version(cx, cz))
            .collect::<Vec<_>>()
    };
    let painted = versions(&data);
    let rect = apply(&mut data, &placement, &brush, &fill, middle);
    assert!(rect.is_empty(), "nothing to change: {rect:?}");
    assert_eq!(versions(&data), painted);
    // Erasing a dry corner changes nothing either.
    let erase = Operation::Water {
        level: 0.0,
        erase: true,
        dig: 0.0,
    };
    let corner = placement.to_world_xz(&data, Vec2::new(4.0, 4.0));
    apply(
        &mut data,
        &placement,
        &brush,
        &erase,
        Vec3::new(corner.x, 0.0, corner.y),
    );
    assert_eq!(versions(&data), painted);
}

#[test]
fn water_brush_falloff_blends_existing_water_levels_smoothly() {
    let (mut data, placement) = flat(0.2);
    // Fill a wide area at level 20 (0.20 normalized) first.
    let base_brush = Brush {
        radius: 16.0,
        falloff: 0.0,
        ..Brush::default()
    };
    apply(
        &mut data,
        &placement,
        &base_brush,
        &Operation::Water {
            level: 20.0,
            erase: false,
            dig: 0.0,
        },
        Vec3::new(0.0, 15.0, 0.0),
    );
    // Now paint a smaller higher-level stroke with smooth falloff over the center.
    let soft_brush = Brush {
        radius: 10.0,
        falloff: 1.0,
        strength: 0.5,
        ..Brush::default()
    };
    apply(
        &mut data,
        &placement,
        &soft_brush,
        &Operation::Water {
            level: 40.0,
            erase: false,
            dig: 0.0,
        },
        Vec3::new(0.0, 15.0, 0.0),
    );
    let center = data.water_at(32, 32).unwrap();
    let mid = data.water_at(34, 32).unwrap();
    let outside = data.water_at(38, 32).unwrap();
    assert!(
        center > mid && mid > outside,
        "falloff smoothly blends water levels: center={center}, mid={mid}, outside={outside}"
    );
}

/// The Grass brush paints one type, replaces another painted under it,
/// erases one type or all, and leaves heights and paint alone.
#[test]
fn the_grass_brush_paints_replaces_and_erases_one_type() {
    let (mut data, placement) = flat(0.2);
    let brush = Brush {
        radius: 6.0,
        falloff: 0.0,
        strength: 1.0,
        ..Brush::default()
    };
    let middle = Vec3::new(0.0, 20.0, 0.0);
    let heights = data.heights().to_vec();
    let paint = data.paint().to_vec();
    let lawn = Operation::Grass {
        slot: 1,
        erase: false,
        all: false,
    };
    let rect = apply(&mut data, &placement, &brush, &lawn, middle);
    assert!(!rect.is_empty());
    assert_eq!(data.heights(), heights.as_slice());
    assert_eq!(data.paint(), paint.as_slice());
    assert_eq!(data.grass_at(32, 32, 1), 1.0);
    assert_eq!(data.grass_at(2, 2, 1), 0.0, "outside the brush");
    // Painting it again changes nothing, so marks no chunk.
    assert!(apply(&mut data, &placement, &brush, &lawn, middle).is_empty());
    // Another type painted over it takes its place.
    let meadow = Operation::Grass {
        slot: 4,
        erase: false,
        all: false,
    };
    apply(&mut data, &placement, &brush, &meadow, middle);
    assert_eq!(data.grass_at(32, 32, 4), 1.0);
    assert_eq!(data.grass_at(32, 32, 1), 0.0);
    // Erasing another type leaves this one.
    let erase_lawn = Operation::Grass {
        slot: 1,
        erase: true,
        all: false,
    };
    assert!(apply(&mut data, &placement, &brush, &erase_lawn, middle).is_empty());
    assert_eq!(data.grass_at(32, 32, 4), 1.0);
    let erase_all = Operation::Grass {
        slot: 1,
        erase: true,
        all: true,
    };
    apply(&mut data, &placement, &brush, &erase_all, middle);
    assert!(!data.has_grass());
}

/// Thinning takes away grass of every type (also grass no brush painted)
/// down to what it leaves, brings it back, and painting or erasing every
/// type takes part in it.
#[test]
fn thinning_takes_away_any_grass_and_painting_brings_it_back() {
    let (mut data, placement) = flat(0.2);
    let brush = Brush {
        radius: 6.0,
        falloff: 0.0,
        strength: 1.0,
        ..Brush::default()
    };
    let middle = Vec3::new(0.0, 20.0, 0.0);
    let heights = data.heights().to_vec();
    // Bringing back grass on a terrain nothing thinned changes nothing.
    let back = Operation::Thin { leave: 1.0 };
    assert!(apply(&mut data, &placement, &brush, &back, middle).is_empty());
    assert!(data.thinned().is_empty());
    let half = Operation::Thin { leave: 0.5 };
    assert!(!apply(&mut data, &placement, &brush, &half, middle).is_empty());
    assert_eq!(data.heights(), heights.as_slice());
    assert!((data.thinned_at(32, 32) - 0.5).abs() < 0.01);
    assert_eq!(data.thinned_at(2, 2), 0.0, "outside the brush");
    // Thinning again to the same share changes nothing.
    assert!(apply(&mut data, &placement, &brush, &half, middle).is_empty());
    let remove = Operation::Thin { leave: 0.0 };
    apply(&mut data, &placement, &brush, &remove, middle);
    assert_eq!(data.thinned_at(32, 32), 1.0);
    // Painting a type there brings all the grass back.
    let lawn = Operation::Grass {
        slot: 0,
        erase: false,
        all: false,
    };
    apply(&mut data, &placement, &brush, &lawn, middle);
    assert_eq!(data.thinned_at(32, 32), 0.0);
    // Erasing one type leaves the rest; erasing every type takes all.
    let erase_one = Operation::Grass {
        slot: 0,
        erase: true,
        all: false,
    };
    apply(&mut data, &placement, &brush, &erase_one, middle);
    assert_eq!(data.thinned_at(32, 32), 0.0);
    let erase_all = Operation::Grass {
        slot: 0,
        erase: true,
        all: true,
    };
    apply(&mut data, &placement, &brush, &erase_all, middle);
    assert_eq!(data.thinned_at(32, 32), 1.0);
    apply(&mut data, &placement, &brush, &back, middle);
    assert!(!data.has_thinned());
}

#[test]
fn a_light_grass_brush_blends_and_keeps_the_total_within_the_ground() {
    let mut sample = [0u8; axcenity_core::MAX_GRASS_TYPES];
    sample[0] = 200;
    let once = grass_sample(sample, 3, false, false, 0.25);
    assert!(once[3] > 0 && once[3] < 255);
    let total: u32 = once.iter().map(|&w| u32::from(w)).sum();
    assert!(total <= 255, "{once:?}");
    // A very light brush still moves it a step each stamp, and gets there.
    let mut weights = [0u8; axcenity_core::MAX_GRASS_TYPES];
    for _ in 0..300 {
        weights = grass_sample(weights, 2, false, false, 0.001);
    }
    assert_eq!(weights[2], 255);
    for _ in 0..300 {
        weights = grass_sample(weights, 2, true, false, 0.001);
    }
    assert_eq!(weights[2], 0);
}

#[test]
fn scatter_keeps_plants_and_tree_crowns_out_of_a_house_but_paints_anywhere_without() {
    // A house 12 by 16 units and 8 high on the ground in the middle,
    // turned a little, and a fern and a tree 6 units across beside it
    // (Paul's Overgrown Street room, 2026-12-25: a painted oak inside it
    // and branches in through its walls).
    let (mut data, placement) = flat(0.2);
    let ground = placement.ground_y(&data, 0.0, 0.0).unwrap();
    let house = crate::keep_out::PartBox::new(
        Vec3::new(0.0, ground + 4.0, 0.0),
        glam::Quat::from_rotation_y(0.3),
        Vec3::new(6.0, 4.0, 8.0),
    );
    let fern = FoliageSource::Model("assets/models/Fern.glb".to_owned());
    let tree = FoliageSource::Model("assets/models/Oak.glb".to_owned());
    let keep_out = crate::keep_out::KeepOut {
        boxes: vec![house],
        sizes: vec![
            (fern.clone(), Vec3::new(1.0, 0.6, 1.0)),
            (tree.clone(), Vec3::new(6.0, 10.0, 6.0)),
        ],
    };
    let items = vec![
        ScatterItem {
            min_scale: 1.0,
            max_scale: 1.0,
            ..item(fern.clone(), 3.0)
        },
        ScatterItem {
            min_scale: 1.0,
            max_scale: 1.0,
            ..item(tree.clone(), 1.0)
        },
    ];
    let paint = |data: &mut TerrainData, keep_out: Option<crate::keep_out::KeepOut>| {
        let operation = Operation::Scatter(Scatter {
            keep_out,
            ..match scatter(items.clone(), 0.5, 0.0) {
                Operation::Scatter(scatter) => scatter,
                _ => unreachable!(),
            }
        });
        for x in [-16.0, 0.0, 16.0] {
            for z in [-16.0, 0.0, 16.0] {
                apply(
                    data,
                    &placement,
                    &hard_brush(12.0),
                    &operation,
                    Vec3::new(x, 0.0, z),
                );
            }
        }
    };
    // How far a spot is outside the house seen from above (0 inside).
    let outside = |at: Vec2| {
        let local = house.rotation.inverse() * Vec3::new(at.x, 0.0, at.y);
        Vec2::new(
            (local.x.abs() - house.half.x).max(0.0),
            (local.z.abs() - house.half.z).max(0.0),
        )
        .length()
    };
    paint(&mut data, Some(keep_out));
    let spots: Vec<(FoliageSource, f32)> = data
        .foliage()
        .iter()
        .map(|instance| {
            let at = placement.to_world_xz(&data, Vec2::new(instance.x, instance.z));
            (instance.source.clone(), outside(at))
        })
        .collect();
    let near = |source: &FoliageSource, within: f32| {
        spots
            .iter()
            .filter(|(s, away)| s == source && *away < within)
            .count()
    };
    assert!(spots.len() > 300, "placed {}", spots.len());
    assert_eq!(near(&fern, 0.0) + near(&tree, 0.0), 0, "nothing inside");
    assert_eq!(near(&tree, 3.0), 0, "no crown reaches the walls");
    assert!(near(&fern, 1.2) > 5, "ferns grow at the walls' foot");
    assert!(near(&tree, 5.0) > 0, "trees stand a crown's width off");

    // Without it the same stroke paints overgrowth inside too.
    let (mut open, _) = flat(0.2);
    paint(&mut open, None);
    let inside = open
        .foliage()
        .iter()
        .filter(|instance| {
            outside(placement.to_world_xz(&open, Vec2::new(instance.x, instance.z))) == 0.0
        })
        .count();
    assert!(inside > 20, "{inside} inside");
}
