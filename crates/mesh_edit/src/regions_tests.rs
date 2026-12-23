//! Sculpt regions and areas: regions from the mask and by material,
//! hidden, shown alone and masked; masks and hiding by area; grow, shrink
//! and cavities; regions kept in the sidecar and through subdividing,
//! detail levels and Live detail.

use glam::Vec3;

use crate::half_edge::EditMesh;
use axcenity_assets::ModelFormat;

use crate::model_doc::ModelDoc;
use crate::sculpt::{
    Sculpt, face_regions, region_color, regions_at_level, regions_by_material, subdivide,
    triangle_regions,
};
use crate::{PrimitiveSettings, PrimitiveShape};

fn sphere() -> EditMesh {
    let mut settings = PrimitiveSettings::of(PrimitiveShape::UvSphere);
    settings.segments = 16;
    settings.rings = 8;
    settings.build()
}

/// The top half masked.
fn top_masked(sculpt: &mut Sculpt) {
    let mask: Vec<f32> = sculpt
        .positions()
        .iter()
        .map(|p| if p.y > 0.05 { 1.0 } else { 0.0 })
        .collect();
    sculpt.set_mask(&mask);
}

#[test]
fn masked_faces_make_a_region_to_hide_show_alone_and_mask() {
    let mesh = sphere();
    let mut sculpt = Sculpt::new(&mesh);
    top_masked(&mut sculpt);
    let (regions, region) = sculpt.region_from_mask().unwrap();
    assert_eq!(region, 1);
    sculpt.set_regions(&regions);
    let top = sculpt.regions().iter().filter(|&&r| r == 1).count();
    assert!(top > 0 && top < sculpt.triangle_count());
    for (t, &region) in sculpt.regions().iter().enumerate() {
        let middle: Vec3 = sculpt.triangles()[t]
            .iter()
            .map(|&v| sculpt.positions()[v as usize])
            .sum::<Vec3>()
            / 3.0;
        // The band next to the middle ring is half masked, triangle by
        // triangle; above and below it's all one region.
        if middle.y > 0.3 {
            assert_eq!(region, 1, "triangle {t}");
        } else if middle.y < 0.0 {
            assert_eq!(region, 0, "triangle {t}");
        }
    }
    // The next one is 2; with nothing masked there's none.
    assert_eq!(sculpt.region_from_mask().unwrap().1, 2);
    sculpt.clear_mask();
    assert_eq!(sculpt.region_from_mask(), None);

    // Show the top alone, then hide it: nothing shows.
    assert!(sculpt.isolate_region(1));
    assert_eq!(sculpt.hidden_count(), sculpt.triangle_count() - top);
    assert!(!sculpt.isolate_region(1), "already alone");
    assert!(sculpt.hide_region(1));
    assert_eq!(sculpt.hidden_count(), sculpt.triangle_count());
    sculpt.reveal();

    // Masking region 0 masks the bottom, not the top.
    assert!(sculpt.mask_region(0, 1.0));
    for (p, &m) in sculpt.positions().iter().zip(sculpt.mask()) {
        if p.y < -0.05 {
            assert_eq!(m, 1.0);
        } else if p.y > 0.5 {
            assert_eq!(m, 0.0);
        }
    }

    // Each region has a color of its own.
    assert_ne!(region_color(0), region_color(1));
    assert_ne!(region_color(1), region_color(2));
}

#[test]
fn areas_mask_and_hide_what_they_take_and_the_mask_grows_and_shrinks() {
    let mesh = sphere();
    let mut sculpt = Sculpt::new(&mesh);
    // An area taking x > 0.
    assert!(sculpt.mask_where(|p| p.x > 0.0, 1.0));
    let masked = |s: &Sculpt| s.mask().iter().filter(|&&m| m > 0.0).count();
    let half = masked(&sculpt);
    assert!(
        sculpt
            .positions()
            .iter()
            .zip(sculpt.mask())
            .all(|(p, &m)| (m > 0.0) == (p.x > 0.0))
    );
    assert!(sculpt.grow_mask());
    assert!(masked(&sculpt) > half);
    assert!(sculpt.shrink_mask());
    assert_eq!(masked(&sculpt), half, "a ring out and back in");
    assert!(sculpt.shrink_mask());
    assert!(masked(&sculpt) < half);
    // Unmask by area.
    assert!(sculpt.mask_where(|_| true, 0.0));
    assert_eq!(masked(&sculpt), 0);

    // Hide what's in an area, or all but it.
    assert!(sculpt.hide_where(|p| p.y > 0.0, false));
    let hidden = sculpt.hidden_count();
    assert!(hidden > 0 && hidden < sculpt.triangle_count());
    sculpt.reveal();
    assert!(sculpt.hide_where(|p| p.y > 0.0, true));
    assert_eq!(sculpt.hidden_count(), sculpt.triangle_count() - hidden);
    // Hidden vertices aren't masked by an area.
    assert!(sculpt.mask_where(|_| true, 1.0));
    for (p, &m) in sculpt.positions().iter().zip(sculpt.mask()) {
        if p.y < -0.3 {
            assert_eq!(m, 0.0, "{p}");
        }
    }
}

#[test]
fn mask_cavities_masks_a_crease_and_not_the_round() {
    // A sphere with a groove pressed round its middle.
    let mut mesh = sphere();
    let positions: Vec<Vec3> = mesh
        .positions()
        .iter()
        .map(|&p| if p.y.abs() < 0.01 { p * 0.8 } else { p })
        .collect();
    let all: Vec<u32> = (0..positions.len() as u32).collect();
    mesh.set_positions(&all, &positions);
    let mut sculpt = Sculpt::new(&mesh);
    assert!(sculpt.mask_cavities());
    for (p, &m) in sculpt.positions().iter().zip(sculpt.mask()) {
        if p.y.abs() < 0.01 {
            assert!(m > 0.9, "the groove: {m} at {p}");
        } else {
            assert_eq!(m, 0.0, "the round: {m} at {p}");
        }
    }
    // A plain sphere has no hollows.
    let mut round = Sculpt::new(&sphere());
    assert!(!round.mask_cavities());
}

#[test]
fn regions_follow_faces_subdividing_and_detail_levels() {
    let mut mesh = sphere();
    for face in 0..mesh.face_count() as u32 {
        mesh.set_face_material(face, face % 3);
    }
    let regions = regions_by_material(&mesh);
    assert_eq!(regions.len(), mesh.face_count());
    // Faces to triangles and back.
    let triangles = triangle_regions(&mesh, Some(&regions));
    assert_eq!(triangles.len(), Sculpt::new(&mesh).triangle_count());
    assert_eq!(face_regions(&mesh, &triangles), regions);
    // Each face's quads after subdividing have its region.
    let fine = subdivide(&mesh).unwrap();
    let up = regions_at_level(&mesh, &regions, 0, 1).unwrap();
    assert_eq!(up.len(), fine.face_count());
    for face in 0..fine.face_count() as u32 {
        assert_eq!(up[face as usize], fine.face(face).material, "face {face}");
    }
    let two = regions_at_level(&mesh, &up, 1, 2).unwrap();
    assert_eq!(regions_at_level(&mesh, &two, 2, 0).unwrap(), regions);
    assert_eq!(regions_at_level(&mesh, &two, 2, 1).unwrap(), up);
    assert!(regions_at_level(&mesh, &up, 2, 0).is_none(), "doesn't fit");
}

#[test]
fn live_detail_keeps_each_split_triangle_in_its_region() {
    let mesh = sphere();
    let mut sculpt = Sculpt::new(&mesh);
    top_masked(&mut sculpt);
    let (regions, _) = sculpt.region_from_mask().unwrap();
    sculpt.set_regions(&regions);
    let mut live = sculpt.live_mesh(&mesh).unwrap();
    assert!(live.refine(Vec3::new(0.0, 0.0, 1.0), 0.6, 0.05));
    let refined = live.finish();
    assert_eq!(refined.regions.len(), refined.mesh.face_count());
    for face in 0..refined.mesh.face_count() as u32 {
        let middle: Vec3 = refined
            .mesh
            .face_vertices(face)
            .iter()
            .map(|&v| refined.mesh.position(v))
            .sum::<Vec3>()
            / 3.0;
        if middle.y > 0.4 {
            assert_eq!(refined.regions[face as usize], 1, "{middle}");
        } else if middle.y < 0.0 {
            assert_eq!(refined.regions[face as usize], 0, "{middle}");
        }
    }
}

#[test]
fn regions_are_kept_in_the_sidecar() {
    let mesh = sphere();
    let mut regions = vec![0; mesh.face_count()];
    regions[3..10].fill(2);
    regions[20] = 5;
    let mut doc = ModelDoc::primitive(&PrimitiveSettings::of(PrimitiveShape::UvSphere));
    doc.objects[0].mesh = Some(mesh);
    doc.objects[0].regions = regions.clone();
    let glb = doc.write_glb();
    let sidecar = doc.write_sidecar(&glb).expect("regions need a sidecar");
    let text = String::from_utf8(sidecar.clone()).unwrap();
    assert!(text.contains("\"regions\""));
    let folder = std::env::temp_dir();
    let mut reopened = ModelDoc::open(&glb, &folder, ModelFormat::Gltf).unwrap();
    assert_eq!(reopened.read_sidecar(&sidecar, &glb), Ok(1));
    assert_eq!(reopened.objects[0].regions(), Some(regions.as_slice()));
}
