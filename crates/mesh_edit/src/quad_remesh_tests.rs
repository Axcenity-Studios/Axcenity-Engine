//! Quad Remesh: all quads, about the count asked for, even, on the
//! surface, closed meshes closed and open borders kept.

use glam::Vec3;

use crate::{
    EditMesh, PrimitiveSettings, PrimitiveShape, check_manifold, quad_remesh, voxel_remesh,
};

fn sphere() -> EditMesh {
    PrimitiveSettings::of(PrimitiveShape::UvSphere).build()
}

fn all_quads(mesh: &EditMesh) -> bool {
    (0..mesh.face_count() as u32).all(|f| mesh.face_vertices(f).len() == 4)
}

/// The spread of the faces' areas: their standard deviation over their
/// mean.
fn spread(mesh: &EditMesh) -> f32 {
    let areas: Vec<f32> = (0..mesh.face_count() as u32)
        .map(|f| {
            let p = mesh
                .face_vertices(f)
                .iter()
                .map(|&v| mesh.position(v))
                .collect::<Vec<_>>();
            ((p[2] - p[0]).cross(p[3] - p[1])).length() * 0.5
        })
        .collect();
    let mean = areas.iter().sum::<f32>() / areas.len() as f32;
    let variance = areas.iter().map(|a| (a - mean).powi(2)).sum::<f32>() / areas.len() as f32;
    variance.sqrt() / mean
}

/// The share of vertices with four edges.
fn regular(mesh: &EditMesh) -> f32 {
    let mut valence = vec![0usize; mesh.vertex_count()];
    for (index, half) in mesh.half_edges().iter().enumerate() {
        if half.twin.is_none_or(|twin| twin > index as u32) {
            let (a, b) = mesh.ends(index as u32);
            valence[a as usize] += 1;
            valence[b as usize] += 1;
        }
    }
    valence.iter().filter(|&&n| n == 4).count() as f32 / valence.len() as f32
}

#[test]
fn a_ball_becomes_even_quads_on_its_surface() {
    let ball = sphere();
    let out = quad_remesh(&ball, 1000).unwrap();
    assert!(all_quads(&out));
    check_manifold(&out, true).expect("still closed");
    let faces = out.face_count();
    assert!((750..=1250).contains(&faces), "{faces} faces for 1000");
    for &p in out.positions() {
        assert!((p.length() - 1.0).abs() < 0.01, "on the ball: {p}");
    }
    let spread = spread(&out);
    assert!(spread < 0.5, "sizes spread {spread}");
    let regular = regular(&out);
    assert!(regular > 0.5, "{regular} of vertices have four edges");
    // Same mesh and count, same result.
    assert_eq!(
        quad_remesh(&ball, 1000).unwrap().positions(),
        out.positions()
    );
}

#[test]
fn a_dense_sculpt_comes_down_to_the_count() {
    let dense = voxel_remesh(&sphere(), 0.03).unwrap();
    assert!(dense.face_count() > 10_000, "{}", dense.face_count());
    let out = quad_remesh(&dense, 400).unwrap();
    assert!(all_quads(&out));
    check_manifold(&out, true).expect("still closed");
    let faces = out.face_count();
    assert!((300..=500).contains(&faces), "{faces} faces for 400");
    assert!(spread(&out) < 0.6);
}

#[test]
fn a_ring_stays_a_ring_and_slots_are_kept() {
    let mut torus = PrimitiveSettings::of(PrimitiveShape::Torus).build();
    // The top half drawn with slot 1.
    for f in 0..torus.face_count() as u32 {
        if torus.face_center(f).y > 0.0 {
            torus.set_face_material(f, 1);
        }
    }
    let out = quad_remesh(&torus, 800).unwrap();
    assert!(all_quads(&out));
    check_manifold(&out, true).expect("closed");
    // Euler characteristic 0: one hole through it, still.
    let edges = out.half_edges().len() / 2;
    let euler = out.vertex_count() as i64 - edges as i64 + out.face_count() as i64;
    assert_eq!(euler, 0);
    let slots: std::collections::BTreeSet<u32> =
        out.faces().iter().map(|face| face.material).collect();
    assert_eq!(slots, [0, 1].into());
    for f in 0..out.face_count() as u32 {
        let up = out.face_center(f).y;
        let slot = out.face(f).material;
        assert!(
            up.abs() < 0.15 || (slot == 1) == (up > 0.0),
            "slot {slot} at {up}"
        );
    }
}

#[test]
fn an_open_sheet_keeps_its_border() {
    let mut settings = PrimitiveSettings::of(PrimitiveShape::Plane);
    settings.segments = 12;
    let sheet = settings.build();
    let out = quad_remesh(&sheet, 300).unwrap();
    assert!(all_quads(&out));
    check_manifold(&out, false).expect("whole");
    for &p in out.positions() {
        assert!(p.y.abs() < 1e-4, "flat: {p}");
        assert!(p.x.abs() <= 1.0 + 1e-4 && p.z.abs() <= 1.0 + 1e-4);
    }
    // Its corners are still there.
    for corner in [Vec3::new(1.0, 0.0, 1.0), Vec3::new(-1.0, 0.0, -1.0)] {
        assert!(out.positions().iter().any(|p| p.distance(corner) < 1e-4));
    }
}

#[test]
fn nothing_to_remesh_says_so() {
    assert!(quad_remesh(&EditMesh::default(), 100).is_err());
}

/// How long a big sculpt takes (run with `--ignored --nocapture`, best in
/// release).
#[test]
#[ignore]
fn remeshing_a_big_sculpt_prints_its_time() {
    let dense = voxel_remesh(&sphere(), 0.02).unwrap();
    let start = std::time::Instant::now();
    let out = quad_remesh(&dense, 5000).unwrap();
    eprintln!(
        "{} faces to {} quads in {:?}",
        dense.face_count(),
        out.face_count(),
        start.elapsed()
    );
}
