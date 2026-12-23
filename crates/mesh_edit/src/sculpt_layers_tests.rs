//! Sculpt layers: a stroke goes into the picked layer, whose amount turns
//! it up, down or the other way; Merge Down keeps the shape; the Restore
//! brush pulls back to the shape without the layer or to the kept shape;
//! and they go through the sidecar folder.

use std::collections::BTreeMap;
use std::sync::Arc;

use axcenity_assets::ModelFormat;
use glam::Vec3;

use crate::paint::BrushFalloff;
use crate::sculpt::{Sculpt, SculptDab, SculptTool};
use crate::sculpt_layers::{RestoreTo, SculptLayers};
use crate::{EditMesh, ModelDoc, PrimitiveSettings, PrimitiveShape};

fn sphere() -> EditMesh {
    PrimitiveSettings::of(PrimitiveShape::UvSphere).build()
}

/// `positions` with vertex `v` moved by `by`.
fn moved(positions: &[Vec3], v: usize, by: Vec3) -> Vec<Vec3> {
    let mut positions = positions.to_vec();
    positions[v] += by;
    positions
}

fn close(a: &[Vec3], b: &[Vec3]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(p, q)| p.distance(*q) < 1e-5)
}

#[test]
fn a_change_goes_into_the_picked_layer_and_its_amount_turns_it() {
    let mesh = sphere();
    let base = mesh.positions().to_vec();
    let mut layers = SculptLayers::new(&mesh);
    assert!(layers.is_empty());
    layers.add_layer("Wrinkles".into()).unwrap();
    assert_eq!(layers.active(), Some(0));
    let up = Vec3::new(0.0, 0.1, 0.0);
    assert!(layers.take_in(&moved(&base, 3, up)));
    assert!(close(&layers.shape(), &moved(&base, 3, up)));
    layers.set_amount(0, 2.0);
    assert!(close(&layers.shape(), &moved(&base, 3, up * 2.0)));
    layers.set_amount(0, -1.0);
    assert!(close(&layers.shape(), &moved(&base, 3, -up)));
    // A stroke at -1 still moves the surface the way it was sculpted.
    let now = layers.shape();
    assert!(layers.take_in(&moved(&now, 5, up)));
    assert!(close(&layers.shape(), &moved(&now, 5, up)));
    layers.set_amount(0, 0.0);
    assert!(close(&layers.shape(), &base));
    // Hidden or at 0, the layer can't take strokes: they go in the base.
    assert_eq!(layers.restore_to(), None);
    layers.set_amount(0, 1.0);
    layers.set_shown(0, false);
    assert!(close(&layers.shape(), &base));
    assert!(layers.take_in(&moved(&base, 7, up)));
    layers.set_shown(0, true);
    let shape = layers.shape();
    assert!(
        (shape[7] - base[7] - up).length() < 1e-5,
        "the base took it"
    );
    assert!(
        (shape[3] - base[3] - up).length() < 1e-5,
        "the layer kept its own"
    );
    // With the base picked, a change goes in the base.
    layers.set_active(None);
    assert!(layers.take_in(&moved(&shape, 9, up)));
    layers.set_amount(0, 0.0);
    assert!((layers.shape()[9] - base[9] - up).length() < 1e-5);
}

#[test]
fn merge_down_keeps_the_shape_and_delete_takes_a_layer_away() {
    let mesh = sphere();
    let base = mesh.positions().to_vec();
    let mut layers = SculptLayers::new(&mesh);
    let up = Vec3::Y * 0.1;
    layers.add_layer("One".into()).unwrap();
    layers.take_in(&moved(&base, 1, up));
    layers.set_amount(0, 0.5);
    layers.add_layer("Two".into()).unwrap();
    let now = layers.shape();
    layers.take_in(&moved(&now, 2, up));
    layers.set_amount(1, 1.5);
    let shape = layers.shape();
    layers.merge_down(1).unwrap();
    assert_eq!(layers.layers().len(), 1);
    assert_eq!(layers.active(), Some(0));
    assert_eq!(layers.layers()[0].amount, 1.0);
    assert!(close(&layers.shape(), &shape));
    // Into the base, and the shape still stays.
    layers.merge_down(0).unwrap();
    assert!(layers.layers().is_empty());
    assert!(close(&layers.shape(), &shape));
    // A hidden layer won't merge; a deleted one takes its moves with it.
    layers.add_layer("Three".into()).unwrap();
    layers.take_in(&moved(&shape, 4, up));
    layers.set_shown(0, false);
    assert!(layers.merge_down(0).is_err());
    layers.set_shown(0, true);
    layers.delete(0);
    assert_eq!(layers.active(), None);
    assert!(close(&layers.shape(), &shape));
}

/// Draw strokes over the sphere's front (+Z), and the sculpt after.
fn drawn(sculpt: &mut Sculpt, tool: SculptTool) {
    sculpt.begin_stroke();
    for k in 0..20 {
        let center = Vec3::new(-0.2 + k as f32 * 0.02, 0.0, 1.0);
        let dab = SculptDab {
            center,
            normal: Vec3::Z,
            radius: 0.4,
            strength: 1.0,
            motion: Vec3::X * 0.02,
            invert: false,
            up: Vec3::ZERO,
        };
        sculpt.dab(tool, BrushFalloff::Smooth, [false; 3], &dab);
    }
}

#[test]
fn restore_pulls_back_to_the_shape_without_the_picked_layer_or_the_kept_shape() {
    let mut mesh = sphere();
    let base = mesh.positions().to_vec();
    let mut layers = SculptLayers::new(&mesh);
    layers.add_layer("Bump".into()).unwrap();
    let mut sculpt = Sculpt::new(&mesh);
    // Restore with nowhere to go does nothing.
    drawn(&mut sculpt, SculptTool::Restore);
    assert!(close(sculpt.positions(), &base));
    drawn(&mut sculpt, SculptTool::Draw);
    sculpt.write_back(&mut mesh);
    layers.take_in(mesh.positions());
    let sculpted = layers.shape();
    let off = |p: &[Vec3]| -> f32 { p.iter().zip(&base).map(|(a, b)| a.distance(*b)).sum() };
    assert!(off(&sculpted) > 0.05, "Draw raised the front");
    assert_eq!(layers.restore_to(), Some(RestoreTo::WithoutLayer(0)));
    sculpt.set_restore(layers.restore_positions());
    assert!(sculpt.restores());
    for _ in 0..4 {
        drawn(&mut sculpt, SculptTool::Restore);
    }
    sculpt.write_back(&mut mesh);
    layers.take_in(mesh.positions());
    let restored = off(mesh.positions());
    assert!(
        restored < off(&sculpted) * 0.3,
        "{restored} left of {}",
        off(&sculpted)
    );
    // The layer itself lost what was brushed away: at amount 0 or 1 the
    // shape is near the base.
    layers.set_amount(0, 2.0);
    assert!(off(&layers.shape()) < off(&sculpted) * 0.6);
    // With the base picked, Restore goes to the kept shape.
    layers.set_active(None);
    assert_eq!(layers.restore_to(), None);
    layers.keep(&sculpted);
    assert_eq!(layers.restore_to(), Some(RestoreTo::Kept));
    assert!(close(&layers.restore_positions().unwrap(), &sculpted));
}

#[test]
fn layers_go_through_bytes_and_the_sidecar_folder() {
    let mut doc = ModelDoc::primitive(&PrimitiveSettings::of(PrimitiveShape::UvSphere));
    let mesh = doc.objects[0].mesh.clone().unwrap();
    let mut layers = SculptLayers::new(&mesh);
    layers.add_layer("Pores".into()).unwrap();
    layers.take_in(&moved(mesh.positions(), 0, Vec3::X * 0.05));
    layers.set_amount(0, 0.75);
    layers.add_layer("Scars".into()).unwrap();
    layers.set_shown(1, false);
    layers.keep(mesh.positions());
    let read = SculptLayers::from_bytes(&layers.to_bytes()).unwrap();
    assert_eq!(read, layers);
    let mut cut = layers.to_bytes();
    cut.truncate(cut.len() - 3);
    assert!(SculptLayers::from_bytes(&cut).is_none());
    assert!(SculptLayers::from_bytes(b"AXSL").is_none());

    doc.objects[0].mesh = Some({
        let mut mesh = mesh.clone();
        let all: Vec<u32> = (0..mesh.vertex_count() as u32).collect();
        mesh.set_positions(&all, &layers.shape());
        mesh
    });
    doc.objects[0].sculpt_layers = Some(Arc::new(layers.clone()));
    let glb = doc.write_glb();
    let sidecar = doc.write_sidecar(&glb).expect("layers need the sidecar");
    let files: BTreeMap<String, Vec<u8>> = doc.paint_files().into_iter().collect();
    assert!(files.contains_key("0-sculpt-layers.bin"));
    let mut reopened = ModelDoc::open(&glb, std::path::Path::new("."), ModelFormat::Gltf).unwrap();
    reopened
        .read_sidecar_with(&sidecar, &glb, &mut |name| files.get(name).cloned())
        .unwrap();
    let back = reopened.objects[0].sculpt_layers().expect("read back");
    assert_eq!(back.layers().len(), 2);
    assert_eq!(back.layers()[1].name, "Scars");
    assert!(!back.layers()[1].shown);
    assert!(back.has_kept());
    // Another mesh's vertices: they don't fit, so they're left behind.
    reopened.objects[0].mesh = Some(crate::subdivide(&mesh).unwrap());
    assert!(reopened.objects[0].sculpt_layers().is_none());
}
