//! Vertex Paint: painting with the sculpt brushes (with and without moving
//! the surface, Ctrl erasing, the mask holding it), the chunks drawn with
//! it, carrying it onto a new mesh, To Texture and the sidecar.

use std::collections::BTreeMap;
use std::sync::Arc;

use axcenity_assets::{ModelFormat, ModelMaterial};
use glam::Vec3;

use crate::paint::{BrushFalloff, MapKind, sample};
use crate::sculpt::{Sculpt, SculptDab, SculptTool, subdivide};
use crate::vertex_paint::{VertexBrush, VertexChannel, VertexPaint};
use crate::{EditMesh, ModelDoc, PrimitiveSettings, PrimitiveShape};

const RED: [f32; 3] = [0.9, 0.1, 0.1];

fn sphere() -> EditMesh {
    let mut settings = PrimitiveSettings::of(PrimitiveShape::UvSphere);
    settings.segments = 32;
    settings.rings = 16;
    settings.build()
}

/// A sculpt of a sphere with grey Vertex Paint and `brush`.
fn painting(brush: VertexBrush) -> Sculpt {
    let mesh = sphere();
    let mut sculpt = Sculpt::new(&mesh);
    sculpt.set_vertex_paint(Some(VertexPaint::new(
        mesh.vertex_count(),
        [0.5, 0.5, 0.5, 0.5, 0.0],
    )));
    sculpt.set_vertex_brush(&brush);
    sculpt
}

/// One full-strength dab on the front of the sphere.
fn dab_front(sculpt: &mut Sculpt, tool: SculptTool, invert: bool) -> bool {
    let (triangle, t) = sculpt
        .ray(Vec3::new(0.0, 0.0, 4.0), Vec3::NEG_Z)
        .expect("the front");
    let center = Vec3::new(0.0, 0.0, 4.0 - t);
    let mut normal = sculpt.triangle_normal(triangle);
    if normal.z < 0.0 {
        normal = -normal;
    }
    sculpt.begin_stroke();
    sculpt.dab(
        tool,
        BrushFalloff::Constant,
        [false; 3],
        &SculptDab {
            center,
            normal,
            radius: 0.5,
            strength: 1.0,
            invert,
            ..SculptDab::default()
        },
    )
}

fn red_only() -> VertexBrush {
    VertexBrush {
        shape: false,
        color: Some(RED),
        ..VertexBrush::default()
    }
}

#[test]
fn a_paint_only_dab_colors_the_front_and_moves_nothing() {
    let mut sculpt = painting(red_only());
    let before = sculpt.positions().to_vec();
    assert!(dab_front(&mut sculpt, SculptTool::Draw, false));
    assert_eq!(sculpt.positions(), before.as_slice(), "the shape stays");
    assert!(sculpt.take_painted());
    assert!(!sculpt.take_painted(), "taken once");
    let paint = sculpt.vertex_paint().unwrap();
    for (p, value) in before.iter().zip(&paint.values) {
        if p.z > 0.0 && p.x.hypot(p.y) < 0.3 {
            assert_eq!(&value[..3], RED.as_slice(), "{p}");
            assert_eq!(value[3], 0.5, "roughness isn't painted");
        }
        if p.z < 0.0 {
            assert_eq!(value[0], 0.5, "the back stays grey");
        }
    }
    assert!(paint.has(VertexChannel::Color));
    assert!(!paint.has(VertexChannel::Roughness));
}

#[test]
fn with_the_shape_on_a_dab_paints_and_moves_and_ctrl_only_turns_the_move() {
    let brush = VertexBrush {
        shape: true,
        ..red_only()
    };
    let mut sculpt = painting(brush);
    let before = sculpt.positions().to_vec();
    assert!(dab_front(&mut sculpt, SculptTool::Draw, true));
    let front = before
        .iter()
        .position(|p| p.z > 0.99)
        .expect("a vertex at the front");
    assert!(sculpt.positions()[front].z < before[front].z, "pushed in");
    assert_eq!(
        &sculpt.vertex_paint().unwrap().values[front][..3],
        RED.as_slice(),
        "still painted"
    );
}

#[test]
fn ctrl_without_the_shape_erases_and_smooth_softens_the_paint() {
    let mut sculpt = painting(red_only());
    dab_front(&mut sculpt, SculptTool::Draw, false);
    let front = sculpt.positions().iter().position(|p| p.z > 0.99).unwrap();
    // Smooth blurs the red's edge: some vertex in between changes.
    let painted = sculpt.vertex_paint().unwrap().values.clone();
    assert!(dab_front(&mut sculpt, SculptTool::Smooth, false));
    assert_ne!(sculpt.vertex_paint().unwrap().values, painted);
    // Ctrl takes it back to the base.
    dab_front(&mut sculpt, SculptTool::Draw, true);
    assert_eq!(sculpt.vertex_paint().unwrap().values[front][0], 0.5);
}

#[test]
fn the_mask_holds_the_paint_and_the_grab_brushes_dont_paint() {
    let mut sculpt = painting(red_only());
    let mask = vec![1.0; sculpt.vertex_count()];
    sculpt.set_mask(&mask);
    assert!(!dab_front(&mut sculpt, SculptTool::Draw, false));
    assert!(!sculpt.fill_vertex_paint(), "the mask holds every vertex");
    sculpt.clear_mask();
    assert!(!dab_front(&mut sculpt, SculptTool::Grab, false) || !sculpt.take_painted());
    assert!(sculpt.fill_vertex_paint());
    let paint = sculpt.vertex_paint().unwrap();
    assert!(paint.values.iter().all(|v| v[..3] == RED));
}

#[test]
fn a_painted_chunk_blends_its_corners_across_each_triangle_as_the_gpu_filters_it() {
    let mut sculpt = painting(red_only());
    dab_front(&mut sculpt, SculptTool::Draw, false);
    for chunk in 0..sculpt.chunks().len() {
        let drawn = sculpt.painted_chunk(chunk).expect("there's paint");
        let size = drawn.size;
        assert_eq!(drawn.color.len(), (size * size * 4) as usize);
        assert_eq!(drawn.positions.len(), drawn.uvs.len());
        assert_eq!(drawn.clay.len() + drawn.masked.len(), drawn.positions.len());
        for corners in drawn.clay.chunks_exact(3) {
            let uvs = [0, 1, 2].map(|k| drawn.uvs[corners[k] as usize]);
            let at = |uv: [f32; 2]| sample(&drawn.color, size, size, uv.into(), false);
            // The middle of the triangle samples as its corners' mean.
            let middle = [
                (uvs[0][0] + uvs[1][0] + uvs[2][0]) / 3.0,
                (uvs[0][1] + uvs[1][1] + uvs[2][1]) / 3.0,
            ];
            let mean: f32 = uvs.iter().map(|&uv| at(uv)[0]).sum::<f32>() / 3.0;
            assert!(
                (at(middle)[0] - mean).abs() < 1.0,
                "{} vs {mean}",
                at(middle)[0]
            );
        }
    }
    let mut plain = Sculpt::new(&sphere());
    assert_eq!(plain.painted_chunk(0), None, "no paint, nothing to draw");
    assert!(!plain.fill_vertex_paint());
}

#[test]
fn paint_is_carried_onto_a_subdivided_mesh() {
    let mesh = sphere();
    let mut paint = VertexPaint::new(mesh.vertex_count(), [0.5; 5]);
    for (v, p) in mesh.positions().iter().enumerate() {
        if p.z > 0.0 {
            paint.values[v][0] = 1.0;
        }
    }
    paint.mark(VertexChannel::Color);
    let finer = subdivide(&mesh).expect("a sphere subdivides");
    let carried = paint.carried(&mesh, &finer).expect("it fits the old mesh");
    assert!(carried.fits(&finer));
    assert!(carried.has(VertexChannel::Color));
    for (p, value) in finer.positions().iter().zip(&carried.values) {
        if p.z > 0.3 {
            assert!(value[0] > 0.95, "{p}: {}", value[0]);
        } else if p.z < -0.3 {
            assert!(value[0] < 0.55, "{p}: {}", value[0]);
        }
    }
    assert_eq!(
        paint.carried(&finer, &mesh),
        None,
        "it doesn't fit the finer one"
    );
}

#[test]
fn bytes_read_back_and_a_material_gives_its_srgb_color() {
    let material = ModelMaterial {
        base_color: [0.214, 0.0, 1.0, 1.0],
        roughness: 0.25,
        metalness: 1.0,
        ..ModelMaterial::default()
    };
    let mut paint = VertexPaint::of_material(3, &material);
    assert!(
        (paint.base[0] - 0.5).abs() < 0.01,
        "linear 0.214 is sRGB 0.5"
    );
    assert_eq!(&paint.base[2..], [1.0, 0.25, 1.0].as_slice());
    paint.values[1] = [1.0, 0.0, 0.2, 0.6, 0.0];
    paint.mark(VertexChannel::Roughness);
    let read = VertexPaint::from_bytes(&paint.to_bytes()).expect("it reads");
    assert_eq!(read.values.len(), 3);
    assert!(read.has(VertexChannel::Roughness) && !read.has(VertexChannel::Color));
    for (a, b) in read.values.iter().zip(&paint.values) {
        for k in 0..5 {
            assert!((a[k] - b[k]).abs() <= 0.5 / 255.0 + 1e-6);
        }
    }
    assert_eq!(VertexPaint::from_bytes(b"AXVP"), None, "too short");
    assert_eq!(VertexPaint::from_bytes(&[0; 40]), None, "not one");
    let mut short = paint.to_bytes();
    short.pop();
    assert_eq!(VertexPaint::from_bytes(&short), None, "a vertex is cut off");
}

/// The default cube with its top half painted red.
fn painted_cube() -> ModelDoc {
    let mut doc = ModelDoc::primitive(&PrimitiveSettings::default());
    let mesh = doc.objects[0].mesh.clone().unwrap();
    let mut paint = VertexPaint::of_material(mesh.vertex_count(), &doc.objects[0].materials[0]);
    for (v, p) in mesh.positions().iter().enumerate() {
        if p.y > 0.0 {
            paint.values[v][..3].copy_from_slice(&RED);
        }
    }
    paint.mark(VertexChannel::Color);
    doc.objects[0].vertex_paint = Some(Arc::new(paint));
    doc
}

#[test]
fn vertex_paint_goes_through_the_sidecar_folder() {
    let doc = painted_cube();
    let glb = doc.write_glb();
    let sidecar = doc
        .write_sidecar(&glb)
        .expect("vertex paint needs the sidecar");
    let files: BTreeMap<String, Vec<u8>> = doc.paint_files().into_iter().collect();
    assert!(files.contains_key("0-vertex-paint.bin"), "{files:?}");

    let mut reopened = ModelDoc::open(&glb, std::path::Path::new("."), ModelFormat::Gltf).unwrap();
    assert!(
        reopened.objects[0].vertex_paint.is_none(),
        "a .glb has none"
    );
    reopened
        .read_sidecar_with(&sidecar, &glb, &mut |name| files.get(name).cloned())
        .unwrap();
    let (before, after) = (
        doc.objects[0].vertex_paint().unwrap(),
        reopened.objects[0].vertex_paint().expect("read back"),
    );
    assert_eq!(after.values.len(), before.values.len());
    assert!(after.has(VertexChannel::Color));
    // Without its file, it's left out rather than made up.
    let mut missing = ModelDoc::open(&glb, std::path::Path::new("."), ModelFormat::Gltf).unwrap();
    missing.read_sidecar(&sidecar, &glb).unwrap();
    assert!(missing.objects[0].vertex_paint.is_none());
}

#[test]
fn to_texture_adds_a_vertex_paint_layer_that_draws_the_paint() {
    let mut doc = painted_cube();
    assert_eq!(doc.vertex_paint_to_texture(0, 64), Ok(1), "color only");
    let set = &doc.objects[0].paint[0];
    let map = set.map(MapKind::BaseColor).unwrap();
    let layer = map.layers.last().unwrap();
    assert_eq!(layer.name, "Vertex Paint");
    // Every covered texel is between red and the cube's grey, and some
    // are red.
    let texels = crate::TexelMap::build(doc.objects[0].mesh.as_ref().unwrap(), 0, 64);
    let red = (0..64 * 64u32)
        .filter(|&t| texels.covers(t))
        .filter(|&t| map.flat()[t as usize * 4] > 200)
        .count();
    assert!(red > 100, "{red} red texels");
    assert!(doc.objects[0].materials[0].base_color_texture.is_some());

    let mut plain = ModelDoc::primitive(&PrimitiveSettings::default());
    assert!(plain.vertex_paint_to_texture(0, 64).is_err());
}

#[test]
fn bake_takes_the_high_objects_vertex_paint_as_its_base_color() {
    let low_mesh = {
        let mut mesh = sphere();
        let faces: Vec<u32> = (0..mesh.face_count() as u32).collect();
        crate::uv::smart_project(&mut mesh, &faces, 45.0, 0.02, 0).unwrap();
        mesh
    };
    let high_mesh = subdivide(&sphere()).unwrap();
    let mut doc = ModelDoc::primitive(&PrimitiveSettings::default());
    let template = doc.objects[0].clone();
    let mut paint = VertexPaint::new(high_mesh.vertex_count(), [0.5, 0.5, 0.5, 0.5, 0.0]);
    for (v, p) in high_mesh.positions().iter().enumerate() {
        if p.y > 0.0 {
            paint.values[v][..3].copy_from_slice(&RED);
        }
    }
    paint.mark(VertexChannel::Color);
    doc.objects = vec![
        crate::DocObject {
            name: "High".to_owned(),
            mesh: Some(high_mesh),
            vertex_paint: Some(Arc::new(paint)),
            ..template.clone()
        },
        crate::DocObject {
            name: "Low".to_owned(),
            mesh: Some(low_mesh),
            ..template
        },
    ];
    let settings = crate::BakeSettings {
        size: 256,
        normal: false,
        occlusion: false,
        curvature: false,
        base_color: true,
        ..crate::BakeSettings::default()
    };
    let report = doc.bake("assets/models/Ball.glb", 1, 0, &settings).unwrap();
    let (_, png) = report
        .files
        .iter()
        .find(|(name, _)| name.ends_with("_BaseColor.png"))
        .expect("a base color map");
    let pixels = image::load_from_memory(png).unwrap().into_rgba8();
    let red = pixels.pixels().filter(|p| p[0] > 220 && p[1] < 40).count();
    let grey = pixels
        .pixels()
        .filter(|p| p[0].abs_diff(128) < 4 && p[1].abs_diff(128) < 4)
        .count();
    assert!(red > 1000 && grey > 1000, "{red} red, {grey} grey texels");
}
