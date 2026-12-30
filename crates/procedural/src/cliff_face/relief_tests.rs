use super::*;

/// A straight cliff along X, facing -Z, from 0 to 72: columns of a top
/// block over a lower one, every fourth stepped `recess` back.
fn cliff(recess: f32) -> Vec<CoastRock> {
    let rock = |place, middle: Vec3, size: Vec3| CoastRock {
        place,
        middle,
        facing: Vec2::new(0.0, -1.0),
        turn: 0.0,
        lean: 0.0,
        roll: 0.0,
        size,
        cuts: Vec::new(),
        stone: 1,
        soil: 0.0,
    };
    let mut rocks = Vec::new();
    for k in 0..12 {
        let x = 3.0 + 6.0 * k as f32;
        let back = if k % 4 == 2 { recess } else { 0.0 };
        rocks.push(rock(
            RockPlace::Lower,
            Vec3::new(x, 6.0, 3.0 + back),
            Vec3::new(6.0, 12.0, 6.0),
        ));
        rocks.push(rock(
            RockPlace::Top,
            Vec3::new(x, 18.0, 3.5 + back),
            Vec3::new(6.0, 12.0, 6.0),
        ));
    }
    rocks
}

fn line() -> Vec<Vec2> {
    vec![
        Vec2::new(-10.0, -2.0),
        Vec2::new(40.0, -2.0),
        Vec2::new(90.0, -2.0),
    ]
}

#[test]
fn the_face_is_one_surface_along_the_line_drawn_in_pieces_apart_from_its_collision() {
    let made = relief(&cliff(0.0), 0.0, &line());
    // 72 units long: two pieces drawn; their collision beside them, the
    // part under the top in one model a piece and each part holding the
    // top in its own (a model's box keeps grass off: none reaches far
    // behind the edge).
    assert_eq!(made.drawn.len(), 2);
    assert!(made.collision.len() > 2 * 2, "{}", made.collision.len());
    for model in &made.drawn {
        assert_eq!(model.objects[0].0, "CliffFace");
        assert_eq!(model.objects[1].0, "CliffFace_LOD1");
        assert_eq!(model.objects.len(), 2, "no collision of its own");
        assert!(model.triangles > 1000, "{}", model.triangles);
        for (_, primitives) in &model.objects {
            for p in primitives {
                assert!(p.positions.iter().flatten().all(|c| c.is_finite()));
            }
        }
    }
    for model in &made.collision {
        assert!(model.objects.len() >= 2);
        // Behind the top's front (Z 0 to 3.5 here) by no more than a
        // piece reaches.
        assert!(
            model.middle.z + model.size.z * 0.5 < 3.5 + 6.0 + 4.5,
            "{:?}",
            model.middle
        );
        assert!(
            model.objects[1..]
                .iter()
                .all(|(name, _)| name.starts_with("CliffFace_COL"))
        );
    }
    // A station of the soil's edge a column, along the whole cliff, on
    // its top, facing the sea.
    assert!(made.edge.len() >= 110, "{}", made.edge.len());
    for s in &made.edge {
        assert!(s.out.dot(Vec2::new(0.0, -1.0)) > 0.99, "{s:?}");
        assert!(s.at.y > 22.0 && s.at.y <= 24.3, "{s:?}");
        assert!((0.0..=1.5).contains(&s.lip), "{s:?}");
    }
    assert!(!made.plants.is_empty());
}

#[test]
fn the_same_rocks_make_the_same_surface() {
    let a = relief(&cliff(0.0), 0.0, &line());
    let b = relief(&cliff(0.0), 0.0, &line());
    assert_eq!(a.edge, b.edge);
    assert_eq!(a.plants, b.plants);
}

#[test]
fn a_block_stepped_far_back_leaves_no_deep_slot() {
    let made = relief(&cliff(8.0), 0.0, &line());
    // The top's front over the stepped blocks stands back from the rest
    // by far less than they do.
    let depth = |x0: f32, x1: f32| {
        let at: Vec<f32> = made
            .edge
            .iter()
            .filter(|s| s.at.x > x0 && s.at.x < x1)
            .map(|s| s.at.z)
            .collect();
        at.iter().sum::<f32>() / at.len() as f32
    };
    let stepped = depth(13.0, 17.0);
    let beside = depth(1.0, 11.0);
    assert!(stepped - beside < 4.5, "{stepped} {beside}");
}

#[test]
fn the_top_rolls_back_into_the_ground() {
    let rocks = cliff(0.0);
    let drawn: Vec<&CoastRock> = rocks.iter().collect();
    let line = Line::new(&line()).unwrap();
    let surface = &surfaces(&drawn, &line)[0];
    let top = surface.face_rows;
    let rolled = (0..surface.us.len())
        .filter(|&i| {
            let (a, b) = (surface.corners[top][i], surface.corners[top - 4][i]);
            // Two units under the top it stands out further.
            b.z < a.z - 0.3
        })
        .count();
    assert!(
        rolled * 3 >= surface.us.len() * 2,
        "{rolled} of {}",
        surface.us.len()
    );
    // And its strip runs back under the ground from there.
    let back = surface.corners.last().unwrap();
    assert!(
        back.iter()
            .zip(&surface.corners[top])
            .all(|(b, t)| b.z > t.z + 13.0 && b.y < t.y)
    );
}
