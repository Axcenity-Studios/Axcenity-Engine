//! Detail levels: stepping down and up keeps each level's own detail, a
//! change low down reaches the levels above it as their subdivision would
//! (exactly, where they have no detail of their own), paint goes with the
//! levels, and the levels go through the sidecar folder.

use std::collections::BTreeMap;
use std::sync::Arc;

use axcenity_assets::ModelFormat;
use glam::Vec3;

use crate::detail_levels::{DetailLevels, MAX_DETAIL_LEVELS};
use crate::modifiers::catmull_clark;
use crate::vertex_paint::{VertexChannel, VertexPaint};
use crate::{EditMesh, ModelDoc, PrimitiveSettings};

/// The default cube.
fn cube() -> EditMesh {
    ModelDoc::primitive(&PrimitiveSettings::default()).objects[0]
        .mesh
        .clone()
        .unwrap()
}

fn moved(mesh: &EditMesh, vertex: u32, by: Vec3) -> EditMesh {
    let mut mesh = mesh.clone();
    let at = mesh.position(vertex) + by;
    mesh.set_positions(&[vertex], &[at]);
    mesh
}

fn close(a: &[Vec3], b: &[Vec3]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(p, q)| p.distance(*q) < 1e-4)
}

#[test]
fn levels_are_the_cube_subdivided_and_their_vertices_start_with_the_level_below() {
    let base = cube();
    let (mut levels, one) = DetailLevels::start(&base, None).unwrap();
    assert_eq!((levels.count(), levels.current()), (2, 1));
    let two = levels.add_level(&one.mesh, None).unwrap();
    assert_eq!(levels.vertex_counts(), vec![8, 26, 98]);
    assert!(close(
        two.mesh.positions(),
        catmull_clark(&base, 2).unwrap().positions()
    ));
    // Stepping down gives level 0 back, and up again level 2 as it was.
    let zero = levels.step(&two.mesh, None, 0).unwrap();
    assert!(close(zero.mesh.positions(), base.positions()));
    assert_eq!(levels.current(), 0);
    assert!(
        levels.add_level(&zero.mesh, None).is_err(),
        "only from the top"
    );
    let back = levels.step(&zero.mesh, None, 2).unwrap();
    assert!(close(back.mesh.positions(), two.mesh.positions()));
    assert_eq!(back.mesh.face_count(), two.mesh.face_count());
}

#[test]
fn a_change_low_down_reaches_the_levels_above_and_fine_detail_stays_on_top() {
    let base = cube();
    let (mut levels, one) = DetailLevels::start(&base, None).unwrap();
    let two = levels.add_level(&one.mesh, None).unwrap();
    // Fine detail at level 2: a vertex that isn't on level 0 pulled out.
    let fine = 50;
    let detailed = moved(&two.mesh, fine, Vec3::new(0.0, 0.3, 0.0));
    let zero = levels.step(&detailed, None, 0).unwrap();
    // Level 0's corner pushed out: level 2 is the moved cube subdivided,
    // plus the fine pull.
    let pushed = moved(&zero.mesh, 0, Vec3::splat(0.5));
    let back = levels.step(&pushed, None, 2).unwrap();
    let mut expected = catmull_clark(&pushed, 2).unwrap().positions().to_vec();
    expected[fine as usize] += Vec3::new(0.0, 0.3, 0.0);
    assert!(close(back.mesh.positions(), &expected));
    // And a change at level 2 to a vertex level 0 has moves it there too.
    let corner = moved(&back.mesh, 0, Vec3::new(-0.2, 0.0, 0.0));
    let zero = levels.step(&corner, None, 0).unwrap();
    let want = pushed.position(0) + Vec3::new(-0.2, 0.0, 0.0);
    assert!(zero.mesh.position(0).distance(want) < 1e-4);
}

#[test]
fn paint_goes_up_and_down_with_the_levels() {
    let base = cube();
    let mut paint = VertexPaint::new(base.vertex_count(), [0.5; 5]);
    paint.values[0] = [1.0, 0.0, 0.0, 0.5, 0.5];
    paint.mark(VertexChannel::Color);
    let (mut levels, one) = DetailLevels::start(&base, Some(&paint)).unwrap();
    let one_paint = one.paint.expect("subdivided with the mesh");
    assert_eq!(one_paint.values.len(), 26);
    assert!(one_paint.values[0][0] > 0.5, "red spreads up");
    assert!(one_paint.has(VertexChannel::Color));
    // Painted at level 1, the vertex they share changes as much at
    // level 0.
    let mut repainted = one_paint.clone();
    repainted.values[0][2] = 1.0;
    let added = 1.0 - one_paint.values[0][2];
    let zero = levels.step(&one.mesh, Some(&repainted), 0).unwrap();
    let zero_paint = zero.paint.unwrap();
    assert!((zero_paint.values[0][2] - added).abs() < 1e-5);
    assert_eq!(zero_paint.values[1][2], 0.5, "the others stay");
    // Cleared at one level, cleared at all.
    let one = levels.step(&zero.mesh, None, 1).unwrap();
    assert!(one.paint.is_none());
}

#[test]
fn the_levels_stop_at_the_most_and_go_through_bytes() {
    let base = cube();
    let (mut levels, mut level) = DetailLevels::start(&base, None).unwrap();
    while levels.count() < MAX_DETAIL_LEVELS {
        level = levels.add_level(&level.mesh, None).unwrap();
    }
    assert!(levels.add_level(&level.mesh, None).is_err());
    levels.step(&level.mesh, None, 2).unwrap();
    levels.delete_higher();
    assert_eq!(levels.count(), 3);
    let read = DetailLevels::from_bytes(base.clone(), &levels.to_bytes()).expect("it reads");
    assert_eq!(read.vertex_counts(), levels.vertex_counts());
    assert_eq!(read.current(), 2);
    assert!(DetailLevels::from_bytes(base.clone(), b"AXDL").is_none());
    let mut cut = levels.to_bytes();
    cut.truncate(cut.len() - 5);
    assert!(DetailLevels::from_bytes(base, &cut).is_none());
}

#[test]
fn detail_levels_go_through_the_sidecar_folder() {
    let mut doc = ModelDoc::primitive(&PrimitiveSettings::default());
    let base = doc.objects[0].mesh.clone().unwrap();
    let (levels, one) = DetailLevels::start(&base, None).unwrap();
    doc.objects[0].mesh = Some(one.mesh);
    doc.objects[0].detail = Some(Arc::new(levels));
    let glb = doc.write_glb();
    let sidecar = doc.write_sidecar(&glb).expect("levels need the sidecar");
    let files: BTreeMap<String, Vec<u8>> = doc.paint_files().into_iter().collect();
    assert!(files.contains_key("0-detail-levels.bin"));
    let mut reopened = ModelDoc::open(&glb, std::path::Path::new("."), ModelFormat::Gltf).unwrap();
    reopened
        .read_sidecar_with(&sidecar, &glb, &mut |name| files.get(name).cloned())
        .unwrap();
    let levels = reopened.objects[0].detail().expect("read back");
    assert_eq!(levels.vertex_counts(), vec![8, 26]);
    assert_eq!(levels.current(), 1);
}
