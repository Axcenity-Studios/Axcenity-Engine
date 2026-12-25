//! Bend, Twist, Taper and Lattice: the modifiers that only move vertices.

use glam::{Vec2, Vec3};

use crate::{
    Axis, EditMesh, Modifier, ModifierKind, Polygon, PrimitiveSettings, PrimitiveShape, Purpose,
    check_manifold, evaluate, lattice_index, lattice_points, mesh_bounds, resize_lattice,
};

/// A flat strip standing up the Y axis, 10 tall: three columns of
/// vertices at x = −0.1, 0 and 0.1, one row a unit apart.
fn strip() -> EditMesh {
    let mut positions = Vec::new();
    for y in 0..=10 {
        for x in [-0.1, 0.0, 0.1] {
            positions.push(Vec3::new(x, y as f32, 0.0));
        }
    }
    let polygons: Vec<Polygon> = (0..10u32)
        .flat_map(|row| {
            (0..2u32).map(move |column| {
                let at = row * 3 + column;
                Polygon {
                    corners: vec![at, at + 1, at + 4, at + 3],
                    uvs: vec![Vec2::ZERO; 4],
                    ..Polygon::default()
                }
            })
        })
        .collect();
    EditMesh::new(positions, &polygons)
}

/// Where the strip's vertex at column `x` (0, 1, 2) and row `y` went.
fn at(mesh: &EditMesh, x: u32, y: u32) -> Vec3 {
    mesh.position(y * 3 + x)
}

fn run(kind: ModifierKind, mesh: &EditMesh) -> EditMesh {
    kind.run(mesh, Purpose::Viewport).expect("it runs")
}

fn near(a: Vec3, b: Vec3) -> bool {
    a.distance(b) < 1e-3
}

#[test]
fn a_bend_curls_the_strip_round_from_its_foot() {
    let strip = strip();
    let bent = run(
        ModifierKind::Bend {
            axis: Axis::Y,
            toward: Axis::X,
            angle: 90.0,
        },
        &strip,
    );
    // The foot stays put.
    for x in 0..3 {
        assert!(near(at(&bent, x, 0), at(&strip, x, 0)));
    }
    // A quarter turn: the top lies on its side, out along +X, the middle
    // line on a circle of radius 10 / (π/2).
    let radius = 10.0 / std::f32::consts::FRAC_PI_2;
    assert!(near(at(&bent, 1, 10), Vec3::new(radius, radius, 0.0)));
    // The inside of the bend (x = 0.1, toward +X) is squeezed.
    assert!(near(at(&bent, 2, 10), Vec3::new(radius, radius - 0.1, 0.0)));
    // The middle line keeps its length: each step along it is still 1.
    let step = at(&bent, 1, 6).distance(at(&bent, 1, 5));
    assert!((step - 1.0).abs() < 0.01, "{step}");
}

#[test]
fn a_whole_turn_closes_the_strip_into_a_ring_and_a_negative_one_bends_the_other_way() {
    let strip = strip();
    let ring = run(
        ModifierKind::Bend {
            axis: Axis::Y,
            toward: Axis::X,
            angle: 360.0,
        },
        &strip,
    );
    assert!(near(at(&ring, 1, 10), at(&ring, 1, 0)));
    let back = run(
        ModifierKind::Bend {
            axis: Axis::Y,
            toward: Axis::X,
            angle: -90.0,
        },
        &strip,
    );
    assert!(at(&back, 1, 10).x < -5.0);
    // Bent "toward" the axis it runs along, it picks the next one.
    let same = run(
        ModifierKind::Bend {
            axis: Axis::Y,
            toward: Axis::Y,
            angle: 90.0,
        },
        &strip,
    );
    assert!(at(&same, 1, 10).z > 5.0);
}

#[test]
fn a_twist_turns_the_top_and_leaves_the_foot() {
    let strip = strip();
    let twisted = run(
        ModifierKind::Twist {
            axis: Axis::Y,
            angle: 180.0,
        },
        &strip,
    );
    assert!(near(at(&twisted, 2, 0), Vec3::new(0.1, 0.0, 0.0)));
    assert!(near(at(&twisted, 2, 10), Vec3::new(-0.1, 10.0, 0.0)));
    // Halfway up, a quarter turn about +Y: +X goes to −Z.
    assert!(near(at(&twisted, 2, 5), Vec3::new(0.0, 5.0, -0.1)));
    assert!(near(at(&twisted, 1, 7), at(&strip, 1, 7)));
}

#[test]
fn a_taper_narrows_toward_the_top() {
    let strip = strip();
    let point = run(
        ModifierKind::Taper {
            axis: Axis::Y,
            end: 0.0,
        },
        &strip,
    );
    assert!(near(at(&point, 2, 0), Vec3::new(0.1, 0.0, 0.0)));
    assert!(near(at(&point, 2, 5), Vec3::new(0.05, 5.0, 0.0)));
    assert!(near(at(&point, 0, 10), Vec3::new(0.0, 10.0, 0.0)));
    let wide = run(
        ModifierKind::Taper {
            axis: Axis::Y,
            end: 2.0,
        },
        &strip,
    );
    assert!(near(at(&wide, 0, 10), Vec3::new(-0.2, 10.0, 0.0)));
}

fn cube(cuts: u32) -> EditMesh {
    let mut settings = PrimitiveSettings::of(PrimitiveShape::Cube);
    settings.segments = cuts;
    settings.build()
}

#[test]
fn a_lattice_moves_the_mesh_near_the_points_it_drags() {
    let cube = cube(4);
    let size = [3, 3, 3];
    let still = vec![[0.0; 3]; 27];
    let unmoved = run(
        ModifierKind::Lattice {
            size,
            moves: still.clone(),
        },
        &cube,
    );
    assert_eq!(unmoved.positions(), cube.positions());
    // Every point moved the same: the whole mesh moves with them.
    let shifted = run(
        ModifierKind::Lattice {
            size,
            moves: vec![[1.0, 0.0, 0.0]; 27],
        },
        &cube,
    );
    for (a, b) in shifted.positions().iter().zip(cube.positions()) {
        assert!(near(*a, *b + Vec3::X));
    }
    // One corner point pulled out: that corner follows it all the way, the
    // far corner not at all, and the middle a little.
    let mut moves = still;
    moves[lattice_index([3, 3, 3], [2, 2, 2])] = [1.0, 1.0, 1.0];
    let pulled = run(ModifierKind::Lattice { size, moves }, &cube);
    let (min, max) = mesh_bounds(&cube);
    let find = |mesh: &EditMesh, p: Vec3| {
        let k = cube
            .positions()
            .iter()
            .position(|q| near(*q, p))
            .expect("a vertex there");
        mesh.position(k as u32)
    };
    assert!(near(find(&pulled, max), max + Vec3::ONE));
    assert!(near(find(&pulled, min), min));
    assert_eq!(mesh_bounds(&pulled).1, max + Vec3::ONE);
    assert!(check_manifold(&pulled, true).is_ok());
}

#[test]
fn lattice_points_sit_on_the_box_and_resizing_keeps_the_shape() {
    let points = lattice_points(Vec3::ZERO, Vec3::new(2.0, 4.0, 6.0), [2, 3, 4], &[]);
    assert_eq!(points.len(), 24);
    assert_eq!(points[0], Vec3::ZERO);
    assert_eq!(points[23], Vec3::new(2.0, 4.0, 6.0));
    assert_eq!(
        points[lattice_index([2, 3, 4], [1, 1, 0])],
        Vec3::new(2.0, 2.0, 0.0)
    );
    // A lean (moves growing with height) is kept exactly by more points.
    let lean: Vec<[f32; 3]> = (0..8)
        .map(|n| [if n >= 4 { 1.0 } else { 0.0 }, 0.0, 0.0])
        .collect();
    let finer = resize_lattice([2, 2, 2], &lean, [2, 2, 5]);
    assert_eq!(finer.len(), 20);
    for k in 0..5 {
        let step = finer[lattice_index([2, 2, 5], [1, 0, k])][0];
        assert!((step - k as f32 / 4.0).abs() < 1e-5, "{k}: {step}");
    }
}

#[test]
fn the_new_modifiers_are_offered_kept_and_keep_meshes_whole() {
    let kinds = ModifierKind::defaults();
    let cube = cube(3);
    for name in ["Bend", "Twist", "Taper", "Lattice"] {
        let kind = kinds
            .iter()
            .find(|kind| kind.label() == name)
            .expect("in the Add menu")
            .clone();
        let modifier = Modifier::new(kind);
        let json = serde_json::to_string(&modifier).unwrap();
        let back: Modifier = serde_json::from_str(&json).unwrap();
        assert_eq!(back, modifier, "{json}");
        let out = evaluate(&cube, &[modifier], Purpose::Export);
        assert!(out.errors.is_empty());
        assert_eq!(out.mesh.vertex_count(), cube.vertex_count());
        assert_eq!(out.mesh.face_count(), cube.face_count());
        assert!(check_manifold(&out.mesh, true).is_ok(), "{name}");
        // A new Lattice's points haven't moved yet, so it changes nothing.
        let moves = name != "Lattice";
        assert_eq!(out.mesh.positions() != cube.positions(), moves, "{name}");
    }
}
