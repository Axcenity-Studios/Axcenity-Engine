//! Cut lines: Trim keeps the part below the plane, closed; Split keeps both
//! parts, closed, the one above in a new region; a plane that misses says
//! so; the plane through two view rays holds both.

use glam::Vec3;

use crate::cut_lines::{plane_through, split, trim};
use crate::{EditMesh, Plane, PrimitiveSettings, PrimitiveShape, check_manifold};

fn sphere() -> EditMesh {
    PrimitiveSettings::of(PrimitiveShape::UvSphere).build()
}

fn top(mesh: &EditMesh) -> f32 {
    mesh.positions()
        .iter()
        .map(|p| p.y)
        .fold(f32::NEG_INFINITY, f32::max)
}

/// Keep what's below y = 0.3.
fn across() -> Plane {
    Plane {
        normal: Vec3::Y,
        offset: 0.3,
    }
}

#[test]
fn trim_keeps_the_part_below_and_closes_the_cut() {
    let mesh = sphere();
    let regions = vec![2; mesh.face_count()];
    let cut = trim(&mesh, Some(&regions), across()).unwrap();
    assert!((top(&cut.mesh) - 0.3).abs() < 1e-4, "{}", top(&cut.mesh));
    check_manifold(&cut.mesh, true).expect("closed");
    assert_eq!(cut.regions.len(), cut.mesh.face_count());
    // The cap takes the part's region; the materials stay.
    assert!(cut.regions.iter().all(|&r| r == 2));
    // The cap is flat; the rest smooth as it was.
    assert!((0..cut.mesh.face_count() as u32).any(|f| !cut.mesh.face(f).smooth));
    assert!((0..cut.mesh.face_count() as u32).any(|f| cut.mesh.face(f).smooth));

    let miss = Plane {
        normal: Vec3::Y,
        offset: 5.0,
    };
    assert!(trim(&mesh, None, miss).is_err(), "nothing above to cut");
    let all = Plane {
        normal: Vec3::Y,
        offset: -5.0,
    };
    assert!(trim(&mesh, None, all).is_err(), "it would all go");
}

#[test]
fn split_keeps_both_parts_closed_with_the_top_in_a_new_region() {
    let mesh = sphere();
    let cut = split(&mesh, None, across()).unwrap();
    check_manifold(&cut.mesh, true).expect("both parts closed");
    assert_eq!(cut.regions.len(), cut.mesh.face_count());
    // Every face above the plane is region 1, every face below region 0.
    for face in 0..cut.mesh.face_count() as u32 {
        let corners = cut.mesh.face_vertices(face);
        let middle: Vec3 =
            corners.iter().map(|&v| cut.mesh.position(v)).sum::<Vec3>() / corners.len() as f32;
        let above =
            middle.y > 0.3 + 1e-4 || (middle.y > 0.3 - 1e-4 && cut.mesh.face_normal(face).y < 0.0);
        assert_eq!(cut.regions[face as usize], u32::from(above), "face {face}");
    }
    // The two caps sit on the plane, one facing up and one down.
    assert!(top(&cut.mesh) > 0.9);
}

#[test]
fn the_plane_through_two_view_rays_holds_both() {
    let eye = Vec3::new(0.0, 0.0, 5.0);
    let a = (eye, Vec3::new(-0.2, 0.1, -1.0).normalize());
    let b = (eye, Vec3::new(0.3, -0.1, -1.0).normalize());
    let plane = plane_through(a, b).unwrap();
    for (origin, direction) in [a, b] {
        for t in [0.0, 1.0, 7.0] {
            let p = origin + direction * t;
            assert!((plane.normal.dot(p) - plane.offset).abs() < 1e-4);
        }
    }
    // Parallel rays (a flat view) too.
    let flat = plane_through(
        (Vec3::new(-1.0, 0.0, 5.0), Vec3::NEG_Z),
        (Vec3::new(1.0, 0.5, 5.0), Vec3::NEG_Z),
    )
    .unwrap();
    assert!(flat.normal.z.abs() < 1e-5);
    assert!(plane_through(a, a).is_none());
}

#[test]
#[ignore = "timing: cargo test --release -p axcenity-mesh-edit trimming_a_big -- --ignored --nocapture"]
fn trimming_a_big_sculpt_prints_its_time() {
    let mut mesh = crate::voxel_remesh(&sphere(), 0.02).unwrap();
    while mesh.face_count() < 200_000 {
        mesh = crate::subdivide(&mesh).unwrap();
    }
    let start = std::time::Instant::now();
    let cut = trim(&mesh, None, across()).unwrap();
    println!(
        "trimmed {} faces to {} in {:?}",
        mesh.face_count(),
        cut.mesh.face_count(),
        start.elapsed()
    );
}
