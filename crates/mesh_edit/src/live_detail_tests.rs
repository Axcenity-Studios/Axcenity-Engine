//! Live detail: the triangles near the brush come out about the detail
//! size, the rest stay, the surface stays closed and manifold, and masks,
//! paint, slots and hidden triangles go along.

use glam::Vec3;

use crate::half_edge::EditMesh;
use crate::live_detail::LiveMesh;
use crate::sculpt::Sculpt;
use crate::vertex_paint::VertexPaint;
use crate::{PrimitiveSettings, PrimitiveShape, check_manifold};

fn sphere() -> EditMesh {
    let mut settings = PrimitiveSettings::of(PrimitiveShape::UvSphere);
    settings.segments = 24;
    settings.rings = 12;
    settings.build()
}

/// The edge lengths of `mesh` with an end within `radius` of `center`, and
/// of those with neither end within `2 radius`.
fn lengths(mesh: &EditMesh, center: Vec3, radius: f32) -> (Vec<f32>, Vec<f32>) {
    let (mut near, mut far) = (Vec::new(), Vec::new());
    for edge in mesh.edges() {
        let (a, b) = mesh.ends(edge);
        let (p, q) = (mesh.position(a), mesh.position(b));
        let length = p.distance(q);
        if p.distance(center).min(q.distance(center)) < radius * 0.5 {
            near.push(length);
        } else if p.distance(center).min(q.distance(center)) > radius * 2.0 {
            far.push(length);
        }
    }
    (near, far)
}

fn live(mesh: &EditMesh) -> LiveMesh {
    Sculpt::new(mesh).live_mesh(mesh).expect("it fits")
}

#[test]
fn near_the_brush_edges_come_out_about_the_detail_size_and_the_rest_stay() {
    let mesh = sphere();
    let center = Vec3::Z;
    let before = lengths(&mesh, center, 0.5);
    let mut live = live(&mesh);
    assert!(live.refine(center, 0.5, 0.05));
    let refined = live.finish();
    check_manifold(&refined.mesh, false).expect("still whole");
    let (near, far) = lengths(&refined.mesh, center, 0.5);
    let longest = near.iter().copied().fold(0.0_f32, f32::max);
    assert!(longest <= 0.05 * 4.0 / 3.0 + 1e-4, "longest near {longest}");
    assert!(near.len() > before.0.len() * 4, "{} near edges", near.len());
    // Far away every vertex is where it was.
    assert!(!far.is_empty() && !before.1.is_empty());
    for p in mesh.positions() {
        if p.distance(center) > 1.0 {
            assert!(
                refined
                    .mesh
                    .positions()
                    .iter()
                    .any(|q| q.distance(*p) < 1e-6)
            );
        }
    }
    assert!(refined.mesh.face_count() > mesh.face_count());
}

#[test]
fn a_bigger_detail_merges_small_triangles_and_keeps_the_surface_whole() {
    let mesh = sphere();
    let mut live = live(&mesh);
    live.refine(Vec3::Z, 0.6, 0.03);
    let fine = live.triangle_count();
    // Going over it again with a coarser detail takes triangles away.
    assert!(live.refine(Vec3::Z, 0.6, 0.15));
    assert!(
        live.triangle_count() < fine,
        "{} vs {fine}",
        live.triangle_count()
    );
    let refined = live.finish();
    check_manifold(&refined.mesh, false).expect("still whole");
    // Every vertex is still on the sphere (splits and merges take
    // middles of short edges, a little inside).
    for p in refined.mesh.positions() {
        assert!((p.length() - 1.0).abs() < 0.05, "{p}");
    }
}

#[test]
fn masks_paint_slots_and_hidden_triangles_go_along() {
    let mut mesh = sphere();
    // The bottom half drawn with slot 1.
    let bottom: Vec<u32> = (0..mesh.face_count() as u32)
        .filter(|&face| {
            mesh.face_vertices(face)
                .iter()
                .all(|&v| mesh.position(v).y < 0.0)
        })
        .collect();
    for &face in &bottom {
        mesh.set_face_material(face, 1);
    }
    let mut sculpt = Sculpt::new(&mesh);
    // A mask that rises across the sphere: middles of edges keep it exact.
    let rising = |p: Vec3| (p.x + 1.0) * 0.5;
    let mask: Vec<f32> = mesh.positions().iter().map(|&p| rising(p)).collect();
    sculpt.set_mask(&mask);
    sculpt.set_vertex_paint(Some(VertexPaint::new(
        mesh.vertex_count(),
        [0.25, 0.5, 0.75, 0.5, 0.0],
    )));
    let mut live = sculpt.live_mesh(&mesh).unwrap();
    live.refine(Vec3::Z, 0.5, 0.05);
    let refined = live.finish();
    assert_eq!(refined.mask.len(), refined.mesh.vertex_count());
    for (&p, m) in refined.mesh.positions().iter().zip(&refined.mask) {
        assert!((m - rising(p)).abs() < 1e-4, "{m} at {p}");
    }
    let paint = refined.paint.expect("paint went along");
    assert!(paint.iter().all(|v| (v[2] - 0.75).abs() < 1e-6));
    let slots: Vec<u32> = (0..refined.mesh.face_count() as u32)
        .map(|f| refined.mesh.face(f).material)
        .collect();
    assert!(slots.contains(&0) && slots.contains(&1));
    // Hidden triangles aren't touched.
    let mut sculpt = Sculpt::new(&mesh);
    let all_hidden = vec![1.0; mesh.vertex_count()];
    sculpt.set_mask(&all_hidden);
    sculpt.hide_masked();
    let mut live = sculpt.live_mesh(&mesh).unwrap();
    assert!(!live.refine(Vec3::Z, 0.5, 0.05));
    assert!(live.finish().hidden.iter().all(|&h| h));
}
