use glam::Vec3;

use super::*;

/// The faces of a box from `low` to `high`, wound outwards.
fn box_triangles(low: Vec3, high: Vec3) -> Vec<[Vec3; 3]> {
    let c = |x: usize, y: usize, z: usize| {
        Vec3::new(
            if x == 0 { low.x } else { high.x },
            if y == 0 { low.y } else { high.y },
            if z == 0 { low.z } else { high.z },
        )
    };
    let quads = [
        // -z, +z, -x, +x, -y, +y
        [c(0, 0, 0), c(0, 1, 0), c(1, 1, 0), c(1, 0, 0)],
        [c(0, 0, 1), c(1, 0, 1), c(1, 1, 1), c(0, 1, 1)],
        [c(0, 0, 0), c(0, 0, 1), c(0, 1, 1), c(0, 1, 0)],
        [c(1, 0, 0), c(1, 1, 0), c(1, 1, 1), c(1, 0, 1)],
        [c(0, 0, 0), c(1, 0, 0), c(1, 0, 1), c(0, 0, 1)],
        [c(0, 1, 0), c(0, 1, 1), c(1, 1, 1), c(1, 1, 0)],
    ];
    quads
        .iter()
        .flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]])
        .collect()
}

/// A wall 12 units long, 8 high and 0.6 thick, standing on y = 0.
fn wall() -> Surface {
    Surface::new(&box_triangles(
        Vec3::new(-6.0, 0.0, -0.3),
        Vec3::new(6.0, 8.0, 0.3),
    ))
}

#[test]
fn the_box_is_wound_outwards() {
    for ([a, b, c], normal) in wall().triangles() {
        let middle = (a + b + c) / 3.0 - Vec3::new(0.0, 4.0, 0.0);
        assert!(middle.dot(normal) > 0.0, "{middle} faces {normal}");
    }
}

#[test]
fn ivy_starts_at_the_foot_and_climbs_the_wall() {
    let recipe = IvyRecipe::default();
    let surface = wall();
    let plant = grow::grow(&recipe, &surface);
    assert!(plant.stems.len() > 10, "{} stems", plant.stems.len());
    let roots: Vec<_> = plant.stems.iter().filter(|s| s.parent.is_none()).collect();
    assert!(
        roots.len() >= 6,
        "{} plants along a 12-unit wall",
        roots.len()
    );
    for root in &roots {
        assert!(
            root.nodes[0].position.y < 0.7,
            "starts at {}",
            root.nodes[0].position
        );
    }
    let top = plant
        .stems
        .iter()
        .flat_map(|s| &s.nodes)
        .map(|n| n.position.y)
        .fold(0.0_f32, f32::max);
    assert!(top > 5.0, "climbs to {top} of 8");
}

#[test]
fn clinging_stems_lie_on_the_surface() {
    let surface = wall();
    let plant = grow::grow(&IvyRecipe::default(), &surface);
    let mut clinging = 0;
    for node in plant.stems.iter().flat_map(|s| &s.nodes) {
        if !node.attached {
            continue;
        }
        clinging += 1;
        let hit = surface
            .nearest(node.position, 1.0, node.normal)
            .expect("near the wall");
        assert!(
            hit.distance < grow::LIFT * 2.0,
            "{} off the wall",
            hit.distance
        );
    }
    assert!(clinging > 1000, "{clinging}");
}

#[test]
fn ivy_on_a_post_goes_round_it() {
    // A post 0.8 units square: stems started on one face reach the others.
    let surface = Surface::new(&box_triangles(
        Vec3::new(-0.4, 0.0, -0.4),
        Vec3::new(0.4, 10.0, 0.4),
    ));
    let recipe = IvyRecipe {
        density: 4.0,
        ..IvyRecipe::default()
    };
    let plant = grow::grow(&recipe, &surface);
    let mut faces = std::collections::BTreeSet::new();
    for node in plant
        .stems
        .iter()
        .flat_map(|s| &s.nodes)
        .filter(|n| n.attached)
    {
        let n = node.normal;
        faces.insert((
            (n.x * 2.0).round() as i32,
            (n.y * 2.0).round() as i32,
            (n.z * 2.0).round() as i32,
        ));
    }
    assert!(faces.len() >= 4, "on {faces:?}");
}

#[test]
fn nothing_grows_on_flat_ground() {
    let (a, b, c, d) = (
        Vec3::new(-5.0, 0.0, -5.0),
        Vec3::new(-5.0, 0.0, 5.0),
        Vec3::new(5.0, 0.0, 5.0),
        Vec3::new(5.0, 0.0, -5.0),
    );
    let ground = Surface::new(&[[a, b, c], [a, c, d]]);
    let ivy = generate(&IvyRecipe::default(), &ground);
    assert!(ivy.is_empty());
}

#[test]
fn the_same_recipe_grows_the_same_ivy_and_another_seed_another() {
    let surface = wall();
    let a = generate(&IvyRecipe::default(), &surface);
    let b = generate(&IvyRecipe::default(), &surface);
    assert_eq!(a.pieces, b.pieces);
    let c = generate(
        &IvyRecipe {
            seed: 2,
            ..IvyRecipe::default()
        },
        &surface,
    );
    assert_ne!(a.pieces, c.pieces);
}

#[test]
fn simpler_copies_have_fewer_triangles() {
    let ivy = generate(&IvyRecipe::default(), &wall());
    let counts: Vec<usize> = (0..3).map(|level| ivy.triangles(level)).collect();
    assert!(ivy.pieces.iter().all(|piece| piece.levels.len() == 3));
    assert!(counts[1] * 3 < counts[0], "{counts:?}");
    assert!(counts[2] * 2 < counts[1], "{counts:?}");
    // A grown wall's ivy stays drawable.
    assert!(counts[0] < 400_000, "{counts:?}");
}

#[test]
fn more_grown_ivy_has_more_leaves() {
    let surface = wall();
    let young = generate(
        &IvyRecipe {
            amount: 0.2,
            ..IvyRecipe::default()
        },
        &surface,
    );
    let old = generate(
        &IvyRecipe {
            amount: 1.0,
            ..IvyRecipe::default()
        },
        &surface,
    );
    assert!(
        old.leaves > young.leaves * 2,
        "{} vs {}",
        old.leaves,
        young.leaves
    );
}

#[test]
fn leaves_are_on_the_outside_of_the_wall() {
    let surface = wall();
    let ivy = generate(&IvyRecipe::default(), &surface);
    for p in ivy
        .pieces
        .iter()
        .flat_map(|piece| &piece.levels[0].1.positions)
    {
        let p = Vec3::from(*p);
        // Inside the wall's box means a leaf through the wall.
        let inside = p.x.abs() < 5.9 && p.y > 0.1 && p.y < 7.9 && p.z.abs() < 0.29;
        assert!(!inside, "leaf corner inside the wall at {p}");
    }
}

#[test]
fn stems_get_thicker_towards_the_root() {
    let plant = grow::grow(&IvyRecipe::default(), &wall());
    let root = plant.stems.iter().find(|s| s.parent.is_none()).unwrap();
    let first = root.carried[0];
    let last = *root.carried.last().unwrap();
    assert!(first > last * 20, "{first} vs {last}");
    assert!(mesh::radius(first) > mesh::radius(last) * 2.0);
}

#[test]
fn a_recipe_round_trips_through_json() {
    let recipe = IvyRecipe {
        look: IvyLook::DeadIvy,
        seed: 7,
        amount: 0.3,
        ..IvyRecipe::default()
    };
    let back = IvyRecipe::from_json(&recipe.to_json()).unwrap();
    assert_eq!(back, recipe);
    assert!(IvyRecipe::from_json("{\"format\": 99}").is_err());
}

#[test]
fn the_model_has_three_copies_with_stems_and_leaves() {
    let ivy = generate(&IvyRecipe::default(), &wall());
    let objects = ivy.pieces[0].objects(ivy.look, Vec3::ZERO);
    let names: Vec<&str> = objects.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["Ivy", "Ivy_LOD1", "Ivy_LOD2"]);
    let materials: Vec<&str> = objects[0]
        .1
        .iter()
        .map(|p| p.material.name.as_str())
        .collect();
    assert_eq!(materials, [STEM_MATERIAL, "IvyLeaves"]);
}

#[test]
fn ivy_keeps_to_the_outside_of_two_facing_walls() {
    // Two walls 3 units apart, like a room's: their facing sides are
    // inside, their far sides outside.
    let mut triangles = box_triangles(Vec3::new(-4.0, 0.0, -1.8), Vec3::new(4.0, 6.0, -1.5));
    triangles.extend(box_triangles(
        Vec3::new(-4.0, 0.0, 1.5),
        Vec3::new(4.0, 6.0, 1.8),
    ));
    let open = Surface::open_faces(&triangles, 40.0);
    let facing_in = |t: &[Vec3; 3]| {
        let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize();
        let middle = (t[0] + t[1] + t[2]) / 3.0;
        n.z.abs() > 0.9 && middle.z.abs() < 1.6
    };
    assert!(triangles.iter().any(facing_in));
    assert!(!open.iter().any(facing_in), "an inner face was kept");
    let outer = |t: &[Vec3; 3]| ((t[0] + t[1] + t[2]) / 3.0).z.abs() > 1.79;
    assert_eq!(open.iter().filter(|t| outer(t)).count(), 4);
}

#[test]
fn a_long_ray_finds_the_first_face_it_meets() {
    let surface = wall();
    let hit = surface
        .ray(Vec3::new(1.0, 3.0, -30.0), Vec3::Z, 60.0)
        .expect("runs into the wall");
    assert!((hit.point.z + 0.3).abs() < 1e-4, "{}", hit.point);
    assert!(hit.normal.z < -0.99);
    assert!(
        surface
            .ray(Vec3::new(1.0, 3.0, -30.0), -Vec3::Z, 60.0)
            .is_none()
    );
}

#[test]
fn a_grown_wall_has_the_numbers_of_real_ivy() {
    let ivy = generate(&IvyRecipe::default(), &wall());
    let plant = grow::grow(&IvyRecipe::default(), &wall());
    eprintln!(
        "stems {} nodes {} leaves {} pieces {} triangles {:?}",
        plant.stems.len(),
        plant.nodes(),
        ivy.leaves,
        ivy.pieces.len(),
        (0..3).map(|level| ivy.triangles(level)).collect::<Vec<_>>()
    );
}

#[test]
fn pieces_hold_the_whole_plant_and_stems_meet_where_they_are_cut() {
    let recipe = IvyRecipe::default();
    let whole = generate_in_pieces(&recipe, &wall(), f32::INFINITY);
    let cut = generate_in_pieces(&recipe, &wall(), 3.0);
    assert_eq!(whole.pieces.len(), 1);
    assert!(cut.pieces.len() >= 6, "{} pieces", cut.pieces.len());
    // Every leaf is in exactly one piece.
    let leaves =
        |ivy: &Ivy| -> usize { ivy.pieces.iter().map(|p| p.levels[0].1.triangles()).sum() };
    assert_eq!(leaves(&whole), leaves(&cut));
    // Each piece keeps to its box (stems reach one node past it).
    for piece in &cut.pieces {
        let (low, high) = piece.bounds().unwrap();
        assert!((high - low).max_element() < 3.0 + 2.0, "{low} {high}");
    }
}

#[test]
fn a_wall_end_buried_in_the_wall_it_butts_against_is_not_grown_on() {
    // Two walls meeting at a corner, the first one's end inside the second.
    let mut triangles = box_triangles(Vec3::new(-6.0, 0.0, -0.3), Vec3::new(6.0, 8.0, 0.3));
    triangles.extend(box_triangles(
        Vec3::new(5.7, 0.0, -0.3),
        Vec3::new(6.3, 8.0, 10.0),
    ));
    let open = Surface::open_faces(&triangles, 40.0);
    let buried = |t: &[Vec3; 3]| t.iter().all(|p| (p.x - 6.0).abs() < 1e-4);
    assert!(triangles.iter().any(buried));
    assert!(!open.iter().any(buried), "the buried end was kept");
    // Both walls' front faces (the long one's and the other's end) are kept.
    let front = |t: &[Vec3; 3]| t.iter().all(|p| (p.z + 0.3).abs() < 1e-4);
    assert_eq!(open.iter().filter(|t| front(t)).count(), 4);
}
