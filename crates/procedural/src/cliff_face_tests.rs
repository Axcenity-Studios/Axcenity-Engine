use super::*;
use axcenity_terrain::coast_rocks::{Cut, TOP_STONE};
use glam::Vec2;

fn rock(cuts: Vec<Cut>) -> CoastRock {
    CoastRock {
        place: RockPlace::Lower,
        middle: Vec3::new(10.0, 5.0, -3.0),
        facing: Vec2::new(0.0, -1.0),
        turn: 0.0,
        lean: 0.0,
        roll: 0.0,
        size: Vec3::new(4.0, 6.0, 2.0),
        cuts,
        stone: 1,
        soil: 0.0,
    }
}

/// Every face flat, its corners counter-clockwise seen from outside (its
/// normal pointing away from the solid's middle).
fn assert_closed_and_outward(faces: &[Vec<Vec3>]) {
    let corners: Vec<Vec3> = faces.iter().flatten().copied().collect();
    let middle = corners.iter().copied().sum::<Vec3>() / corners.len() as f32;
    for face in faces {
        let normal = newell(face).normalize();
        let centre = face.iter().copied().sum::<Vec3>() / face.len() as f32;
        assert!(normal.dot(centre - middle) > 0.0, "{face:?}");
        for p in face {
            assert!((p - face[0]).dot(normal).abs() < 1e-4, "not flat: {face:?}");
        }
    }
}

#[test]
fn an_uncut_rock_is_its_box() {
    let faces = solid(&rock(Vec::new()));
    assert_eq!(faces.len(), 6);
    assert_closed_and_outward(&faces);
    let high = faces.iter().flatten().map(|p| p.y).fold(f32::MIN, f32::max);
    assert!((high - 8.0).abs() < 1e-5);
}

#[test]
fn a_cut_takes_a_corner_off_with_a_flat_face_of_its_own() {
    let cut = Cut {
        normal: Vec3::new(1.0, 1.0, 0.0).normalize(),
        offset: 3.0,
    };
    let faces = solid(&rock(vec![cut]));
    assert_eq!(faces.len(), 7);
    assert_closed_and_outward(&faces);
    // Nothing is left past the cut (in its own space: the rock isn't
    // turned here).
    for p in faces.iter().flatten() {
        let local = *p - Vec3::new(10.0, 5.0, -3.0);
        assert!(cut.normal.dot(local) <= cut.offset + 1e-4, "{p}");
    }
}

#[test]
fn a_cut_that_would_leave_nothing_is_passed_over() {
    let cut = Cut {
        normal: Vec3::Y,
        offset: -10.0,
    };
    assert_eq!(solid(&rock(vec![cut])).len(), 6);
}

#[test]
fn rocks_near_each_other_are_one_model_with_a_primitive_a_stone_and_a_piece_a_rock() {
    let mut rocks = vec![rock(Vec::new()), rock(Vec::new()), rock(Vec::new())];
    rocks[1].middle.x += 5.0;
    rocks[1].stone = 3;
    // Far off: its own model.
    rocks[2].middle.x += 200.0;
    let models = face_models(&rocks);
    assert_eq!(models.len(), 2);
    let first = &models[0];
    assert_eq!(first.objects[0].0, "CliffFace");
    // A primitive a stone (the surface's colour where each lies, not its
    // own), and one for what looks up (weathered darker).
    let stones: std::collections::BTreeSet<usize> = rocks[..2]
        .iter()
        .map(|r| relief::patch_stone(r.middle))
        .collect();
    assert_eq!(first.objects[0].1.len(), stones.len() + 1);
    assert!(
        first.objects[0]
            .1
            .iter()
            .any(|p| p.material.name == relief::rock_material_name(TOP_STONE))
    );
    // The drawn face, its far copy (plain, a primitive a stone too), then
    // a collision piece a rock.
    assert_eq!(first.objects.len(), 4);
    assert_eq!(first.objects[1].0, "CliffFace_LOD1");
    assert_eq!(first.objects[1].1.len(), stones.len() + 1);
    assert!(first.objects[2].0.starts_with("CliffFace_COL"));
    // Broken up, the drawn face has more than the far copy's two boxes.
    let far: usize = first.objects[1].1.iter().map(|p| p.indices.len() / 3).sum();
    assert_eq!(far, 24);
    assert!(first.triangles > far, "{}", first.triangles);
    // About its own middle, which is its box's.
    assert!((first.middle - Vec3::new(12.5, 5.0, -3.0)).length() < 1e-4);
    assert!((first.size - Vec3::new(9.0, 6.0, 2.0)).length() < 1e-4);
    // The texture at one scale in world units: the front face (the box's
    // last, -Z; its top is the weathered primitive's), 4 wide and 6 high,
    // spans 4 and 6 over the tile.
    let primitive = first.objects[1]
        .1
        .iter()
        .find(|p| p.material.name != relief::rock_material_name(TOP_STONE))
        .unwrap();
    let front = &primitive.uvs[primitive.uvs.len() - 4..];
    let span = |axis: usize| {
        let (lo, hi) = front.iter().fold((f32::MAX, f32::MIN), |(lo, hi), uv| {
            (lo.min(uv[axis]), hi.max(uv[axis]))
        });
        hi - lo
    };
    assert!((span(0) - 4.0 / TILE).abs() < 1e-4, "{}", span(0));
    assert!((span(1) - 6.0 / TILE).abs() < 1e-4, "{}", span(1));
}

#[test]
fn top_blocks_are_models_of_their_own_in_runs_of_about_one_height() {
    let mut rocks: Vec<CoastRock> = (0..5).map(|_| rock(Vec::new())).collect();
    for (i, rock) in rocks.iter_mut().enumerate() {
        rock.place = RockPlace::Top;
        rock.middle.x += i as f32 * 4.0;
    }
    // The third's soil lower, the fourth's back at the first two's.
    for (i, rock) in rocks.iter_mut().enumerate() {
        rock.soil = if i == 2 { 7.0 } else { 8.4 };
    }
    rocks.push(rock(Vec::new()));
    let models = face_models(&rocks);
    // The lower block, then tops 1-2, top 3, tops 4-5.
    let counts: Vec<usize> = models.iter().map(|m| m.objects.len() - 2).collect();
    assert_eq!(counts, vec![1, 2, 1, 2]);
    // A bare top stands with the lower blocks (and the tops either side,
    // at one level, are one run).
    rocks[2].soil = BARE;
    let counts: Vec<usize> = face_models(&rocks)
        .iter()
        .map(|m| m.objects.len() - 2)
        .collect();
    assert_eq!(counts, vec![2, 4]);
}

#[test]
fn stains_run_down_from_the_crack_over_about_a_quarter_of_the_blocks() {
    let rocks: Vec<CoastRock> = (0..40)
        .map(|i| {
            let mut rock = rock(Vec::new());
            rock.middle.x += i as f32 * 4.0;
            rock
        })
        .collect();
    let streaks = streaks(&rocks);
    assert!(streaks.len() > 4 && streaks.len() < 18, "{}", streaks.len());
    for streak in &streaks {
        // From the block's top down its face (its front at z - 1 - 1).
        assert!((streak.middle.y + streak.size.y * 0.5 - 8.0).abs() < 1e-4);
        assert!((streak.middle.z - -4.0).abs() < 1e-4, "{streak:?}");
        // Facing the water (-Z): no turn.
        assert!(streak.orientation.y.abs() < 1e-4);
        assert!(streak.picture < STREAK_PICTURES);
    }
    assert!(streaks.iter().any(|s| s.picture >= 2) && streaks.iter().any(|s| s.picture < 2));
    let (w, h, pixels) = streak_picture(2);
    assert_eq!(pixels.len() as u32, w * h);
    // Solid along its top, clear at its foot.
    assert!(pixels[(w / 2) as usize][3] > 150);
    assert!(pixels[((h - 1) * w + w / 2) as usize][3] < 10);
}

#[test]
fn some_tall_fins_get_a_soft_damp_wash_down_from_their_top() {
    let rocks: Vec<CoastRock> = (0..40)
        .map(|i| {
            let mut rock = rock(Vec::new());
            rock.place = RockPlace::Top;
            rock.size.y = 20.0;
            rock.middle.y = 10.0;
            rock.middle.x += i as f32 * 4.0;
            rock
        })
        .collect();
    let damp: Vec<Streak> = streaks(&rocks)
        .into_iter()
        .filter(|s| s.picture == DAMP_PICTURE)
        .collect();
    // About a third of them, from the top most of the way down.
    assert!(damp.len() > 6 && damp.len() < 22, "{}", damp.len());
    for wash in &damp {
        assert!((wash.middle.y + wash.size.y * 0.5 - 20.0).abs() < 1e-4);
        assert!(
            wash.size.y >= 10.0 - 1e-4 && wash.size.x >= 2.4 - 1e-4,
            "{wash:?}"
        );
    }
    // Soft: no hard line along its top, darkest a little down, clear at
    // its foot.
    let (w, h, pixels) = streak_picture(DAMP_PICTURE);
    let most = (0..w * h / 4).map(|i| pixels[i as usize][3]).max().unwrap();
    assert!(most > 60 && most < 230, "{most}");
    assert!((0..w).all(|x| pixels[x as usize][3] < 20));
    assert!((0..w).all(|x| pixels[((h - 1) * w + x) as usize][3] < 10));
}
