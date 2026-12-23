//! The Projector in Sculpt mode: a stroke goes through its grey, Vertex
//! Paint takes its colors, and Use in Paint hands it to texture paint.

use std::io::Cursor;

use axcenity_mesh_edit::paint::ImageMode;
use axcenity_mesh_edit::sculpt::SculptTool;
use axcenity_render::glam::{Vec2, Vec3};

use super::sculpt_tests::{front, remeshed_sphere, stroke};
use super::*;

/// A PNG `left` on its left half and `right` on its right.
fn halves(left: [u8; 4], right: [u8; 4]) -> Vec<u8> {
    let image = image::RgbaImage::from_fn(32, 32, |x, _| {
        image::Rgba(if x < 16 { left } else { right })
    });
    let mut bytes = Vec::new();
    image
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
        .unwrap();
    bytes
}

/// The Projector over the view's middle, wide enough to cover the sphere.
fn projector(studio: &mut ModelStudio, left: [u8; 4], right: [u8; 4]) {
    studio
        .use_projector_image("assets/halves.png", &halves(left, right))
        .unwrap();
    let image = studio.sculpt.projector.image.as_mut().unwrap();
    image.center = Vec2::new(400.0, 300.0);
    image.width = 600.0;
}

#[test]
fn a_stroke_goes_through_the_projector_grey() {
    let mut studio = remeshed_sphere();
    studio.sculpt.brush.symmetry = [false; 3];
    studio.sculpt.brush.tool = SculptTool::Draw;
    projector(&mut studio, [0, 0, 0, 255], [255, 255, 255, 255]);
    let before = studio
        .doc
        .as_ref()
        .unwrap()
        .mesh()
        .unwrap()
        .positions()
        .to_vec();
    let screen = front();
    let points = stroke(&screen, Vec3::new(-0.4, 0.1, 1.0), Vec3::new(0.4, 0.1, 1.0));
    assert!(studio.sculpt_stroke(&screen, &points, false));
    let after = studio
        .doc
        .as_ref()
        .unwrap()
        .mesh()
        .unwrap()
        .positions()
        .to_vec();
    let moved = |keep: fn(Vec3) -> bool| {
        before
            .iter()
            .zip(&after)
            .filter(|(p, q)| keep(**p) && p.distance(**q) > 1e-5)
            .count()
    };
    assert_eq!(moved(|p| p.x < -0.05), 0, "black holds the brush back");
    assert!(moved(|p| p.x > 0.05) > 0, "white lets it through");
}

#[test]
fn vertex_paint_takes_the_projector_colors_and_paint_takes_it_as_a_stencil() {
    let mut studio = remeshed_sphere();
    studio.sculpt.brush.symmetry = [false; 3];
    studio.sculpt.brush.tool = SculptTool::Draw;
    studio.sculpt.paint.shape = false;
    studio.sculpt.paint.color = true;
    studio.sculpt.paint.color_value = [1.0, 1.0, 1.0];
    projector(&mut studio, [255, 0, 0, 255], [0, 0, 255, 255]);
    let screen = front();
    let points = stroke(&screen, Vec3::new(-0.4, 0.1, 1.0), Vec3::new(0.4, 0.1, 1.0));
    assert!(studio.sculpt_stroke(&screen, &points, false));
    let doc = studio.doc.as_ref().unwrap();
    let object = &doc.model.objects[doc.active];
    let mesh = object.mesh.as_ref().unwrap();
    let paint = object.vertex_paint().expect("painted");
    let (mut red, mut blue) = (0, 0);
    for (p, v) in mesh.positions().iter().zip(&paint.values) {
        if v[0] > 0.9 && v[2] < 0.1 {
            assert!(p.x < 0.05, "red only on the left: {p}");
            red += 1;
        }
        if v[2] > 0.9 && v[0] < 0.1 {
            assert!(p.x > -0.05, "blue only on the right: {p}");
            blue += 1;
        }
    }
    assert!(red > 0 && blue > 0, "{red} red, {blue} blue");

    // Use in Paint: texture paint's brush has it as its stencil.
    assert!(studio.projector_to_paint());
    let image = studio.paint.brush.image.as_ref().unwrap();
    assert_eq!(image.mode, ImageMode::Stencil);
    assert_eq!(image.center, Vec2::new(400.0, 300.0));
}
