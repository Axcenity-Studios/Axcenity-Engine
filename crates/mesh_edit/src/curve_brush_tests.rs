//! The curve brush's shapes: paths evened out, tubes closed and outward,
//! copies laid end to end and bent round a turn.

use glam::Vec3;

use crate::curve_brush::{PathPoint, copies, even_path, tube};
use crate::{EditMesh, PrimitiveSettings, PrimitiveShape, check_manifold};

fn on_floor(position: Vec3) -> PathPoint {
    PathPoint {
        position,
        normal: Vec3::Y,
    }
}

/// A path along the floor from x = 0 to 10, drawn as uneven steps.
fn straight() -> Vec<PathPoint> {
    [0.0, 0.3, 0.4, 2.0, 5.5, 5.6, 9.0, 10.0]
        .into_iter()
        .map(|x| on_floor(Vec3::new(x, 0.0, 0.0)))
        .collect()
}

/// A quarter circle of radius 5 round the origin, on the floor.
fn quarter() -> Vec<PathPoint> {
    (0..=40)
        .map(|k| {
            let angle = std::f32::consts::FRAC_PI_2 * k as f32 / 40.0;
            on_floor(Vec3::new(5.0 * angle.cos(), 0.0, 5.0 * angle.sin()))
        })
        .collect()
}

/// Every side face of `mesh` (its last two are the ends) faces away from
/// the nearest point of `line`, its middle line.
fn outward(mesh: &EditMesh, line: &[Vec3]) -> bool {
    (0..mesh.face_count() as u32 - 2).all(|face| {
        let center = mesh.face_center(face);
        let nearest = line
            .iter()
            .min_by(|a, b| a.distance(center).total_cmp(&b.distance(center)))
            .unwrap();
        mesh.face_normal(face).dot(center - *nearest) > 0.0
    })
}

/// The ends face back along the path and on along it.
fn ends_outward(mesh: &EditMesh, start: Vec3, end: Vec3) -> bool {
    let faces = mesh.face_count() as u32;
    mesh.face_normal(faces - 2).dot(start) > 0.9 && mesh.face_normal(faces - 1).dot(end) > 0.9
}

#[test]
fn a_path_is_evened_out_with_its_ends_kept() {
    let path = even_path(&straight(), 1.0, 0);
    assert_eq!(path.len(), 11);
    for (k, point) in path.iter().enumerate() {
        assert!((point.position.x - k as f32).abs() < 1e-4, "{point:?}");
        assert_eq!(point.normal, Vec3::Y);
    }
    // Smoothing keeps a straight line straight and its ends where they were.
    let smooth = even_path(&straight(), 0.5, 3);
    assert_eq!(smooth.first().unwrap().position, Vec3::ZERO);
    assert!((smooth.last().unwrap().position.x - 10.0).abs() < 1e-4);
    assert!(smooth.iter().all(|p| p.position.y.abs() < 1e-6));
    // A dot isn't a path.
    assert!(even_path(&[on_floor(Vec3::ZERO), on_floor(Vec3::ZERO)], 1.0, 2).is_empty());
    assert!(tube(&[], 0.1, 8, 0.0).is_none());
}

#[test]
fn a_tube_is_closed_round_and_sits_on_the_surface() {
    let path = even_path(&straight(), 0.5, 0);
    let mesh = tube(&path, 0.2, 8, 0.2).unwrap();
    check_manifold(&mesh, true).expect("closed");
    assert_eq!(mesh.vertex_count(), path.len() * 8);
    assert_eq!(mesh.face_count(), (path.len() - 1) * 8 + 2);
    let line: Vec<Vec3> = path.iter().map(|p| p.position + Vec3::Y * 0.2).collect();
    assert!(outward(&mesh, &line));
    assert!(ends_outward(&mesh, Vec3::NEG_X, Vec3::X));
    for &p in mesh.positions() {
        let across = Vec3::new(0.0, p.y - 0.2, p.z).length();
        assert!((across - 0.2).abs() < 1e-4, "round: {p}");
        assert!(p.y >= -1e-4, "on top of the floor, not in it: {p}");
    }
}

#[test]
fn a_tube_follows_a_turn_without_folding() {
    let path = even_path(&quarter(), 0.25, 1);
    let mesh = tube(&path, 0.1, 6, 0.0).unwrap();
    check_manifold(&mesh, true).expect("closed");
    let line: Vec<Vec3> = path.iter().map(|p| p.position).collect();
    assert!(outward(&mesh, &line));
    assert!(ends_outward(&mesh, Vec3::NEG_Z, Vec3::NEG_X));
    for &p in mesh.positions() {
        let out = Vec3::new(p.x, 0.0, p.z).length();
        assert!((4.85..5.15).contains(&out), "{p}");
    }
}

fn cube() -> EditMesh {
    // A cube one unit across, from −0.5 to 0.5.
    let mut settings = PrimitiveSettings::of(PrimitiveShape::Cube);
    settings.size = 1.0;
    settings.build()
}

#[test]
fn copies_are_laid_end_to_end_on_the_surface() {
    let path = even_path(&straight(), 0.5, 0);
    let cube = cube();
    let row = copies(&cube, &path, 1.0, 0.0).unwrap();
    assert_eq!(row.vertex_count(), cube.vertex_count() * 10);
    check_manifold(&row, true).expect("each copy closed");
    let (low, high) = row
        .positions()
        .iter()
        .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(a, b), &p| {
            (a.min(p), b.max(p))
        });
    assert!(low.abs_diff_eq(Vec3::new(0.0, 0.0, -0.5), 1e-4), "{low}");
    assert!(high.abs_diff_eq(Vec3::new(10.0, 1.0, 0.5), 1e-4), "{high}");
    // A gap of a copy's length: half as many, in the middle.
    let spaced = copies(&cube, &path, 1.0, 1.0).unwrap();
    assert_eq!(spaced.vertex_count(), cube.vertex_count() * 5);
    // Half size: twice as many, half as tall.
    let small = copies(&cube, &path, 0.5, 0.0).unwrap();
    assert_eq!(small.vertex_count(), cube.vertex_count() * 20);
    assert!(small.positions().iter().all(|p| p.y <= 0.5 + 1e-4));
    // A path shorter than one copy still gets one, centred.
    let short = even_path(&straight()[..2], 0.1, 0);
    let one = copies(&cube, &short, 1.0, 0.0).unwrap();
    assert_eq!(one.vertex_count(), cube.vertex_count());
}

#[test]
fn copies_bend_round_a_turn() {
    let mut settings = PrimitiveSettings::of(PrimitiveShape::Cube);
    settings.size = 1.0;
    settings.segments = 4;
    let cube = settings.build();
    let path = even_path(&quarter(), 0.25, 0);
    let row = copies(&cube, &path, 0.5, 0.0).unwrap();
    check_manifold(&row, true).expect("each copy closed");
    for &p in row.positions() {
        let out = Vec3::new(p.x, 0.0, p.z).length();
        assert!((4.74..5.26).contains(&out), "follows the arc: {p}");
        assert!((-1e-4..=0.5 + 1e-4).contains(&p.y));
    }
}
