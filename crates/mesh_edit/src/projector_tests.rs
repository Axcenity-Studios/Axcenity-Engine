//! The Projector: the image's place on the view (turned too), its grey
//! shaping Draw and Mask, and its colors painted as Vertex Paint.

use std::sync::Arc;

use axcenity_assets::Image;
use glam::{Vec2, Vec3};

use crate::paint::{BrushFalloff, BrushImage, ImageMode};
use crate::sculpt::{Sculpt, SculptDab, SculptProjector, SculptTool, ToView};
use crate::vertex_paint::{VertexBrush, VertexPaint};
use crate::{PrimitiveSettings, PrimitiveShape};

/// An image 32 pixels wide: `left` on its left half, `right` on its
/// right (the filter blends them only a pixel either side).
fn halves(left: [u8; 4], right: [u8; 4]) -> Arc<Image> {
    let mut rgba = Vec::new();
    for _ in 0..32 {
        for x in 0..32 {
            rgba.extend_from_slice(if x < 16 { &left } else { &right });
        }
    }
    Arc::new(Image::new(32, 32, rgba))
}

/// The image over the view's middle, 200 points wide: on a front view
/// 100 points a unit, x < 0 is its left half.
fn stencil(image: Arc<Image>) -> BrushImage {
    BrushImage {
        path: "halves.png".into(),
        image,
        mode: ImageMode::Stencil,
        center: Vec2::new(400.0, 300.0),
        width: 200.0,
        turn: 0.0,
    }
}

/// Looking down -Z, 100 points a unit, the middle at (400, 300).
fn front() -> ToView {
    ToView(Arc::new(|p: Vec3| {
        Some(Vec2::new(400.0 + p.x * 100.0, 300.0 - p.y * 100.0))
    }))
}

fn sphere() -> Sculpt {
    let mut settings = PrimitiveSettings::of(PrimitiveShape::UvSphere);
    settings.segments = 32;
    settings.rings = 16;
    Sculpt::new(&settings.build())
}

fn dab_at_front(sculpt: &mut Sculpt, tool: SculptTool) -> bool {
    let dab = SculptDab {
        center: Vec3::Z,
        normal: Vec3::Z,
        radius: 0.8,
        strength: 1.0,
        motion: Vec3::ZERO,
        invert: false,
        up: Vec3::Y,
    };
    sculpt.dab(tool, BrushFalloff::Constant, [false; 3], &dab)
}

#[test]
fn a_stencil_is_placed_turned_and_sized_on_the_view() {
    let mut image = stencil(halves([0, 0, 0, 255], [255, 255, 255, 255]));
    assert_eq!(image.stencil_size(), Vec2::new(200.0, 200.0));
    assert_eq!(
        image.stencil_uv(Vec2::new(400.0, 300.0)),
        Some(Vec2::splat(0.5))
    );
    let left = image.stencil_rgba(Vec2::new(320.0, 300.0)).unwrap();
    let right = image.stencil_rgba(Vec2::new(480.0, 300.0)).unwrap();
    assert!(left[0] < 0.1 && right[0] > 0.9);
    assert_eq!(image.stencil_uv(Vec2::new(520.0, 300.0)), None, "outside");
    // A quarter turn clockwise: the image's left is at the top.
    image.turn = std::f32::consts::FRAC_PI_2;
    let top = image.stencil_rgba(Vec2::new(400.0, 220.0)).unwrap();
    let bottom = image.stencil_rgba(Vec2::new(400.0, 380.0)).unwrap();
    assert!(top[0] < 0.1 && bottom[0] > 0.9, "{top:?} {bottom:?}");
    let corners = image.stencil_corners();
    assert!(
        corners[0].distance(Vec2::new(500.0, 200.0)) < 1e-3,
        "{corners:?}"
    );
}

#[test]
fn draw_and_mask_go_through_the_projector_grey() {
    let mut sculpt = sphere();
    let before = sculpt.positions().to_vec();
    sculpt.set_projector(Some(SculptProjector {
        image: stencil(halves([0, 0, 0, 255], [255, 255, 255, 255])),
        to_view: front(),
        shape: true,
        color: false,
    }));
    assert!(dab_at_front(&mut sculpt, SculptTool::Draw));
    let (mut left, mut right) = (0, 0);
    for (p, q) in before.iter().zip(sculpt.positions()) {
        let moved = p.distance(*q) > 1e-5;
        if p.x < -0.05 && moved {
            left += 1;
        }
        if p.x > 0.3 && p.distance(Vec3::Z) < 0.75 && moved {
            right += 1;
        }
    }
    assert_eq!(left, 0, "black holds Draw back");
    assert!(right > 0, "white lets it through");

    // Mask paints through it the same way.
    assert!(dab_at_front(&mut sculpt, SculptTool::Mask));
    for (p, &m) in sculpt.positions().iter().zip(sculpt.mask()) {
        if p.x < -0.05 {
            assert_eq!(m, 0.0);
        }
    }
    assert!(sculpt.mask().iter().any(|&m| m > 0.5));
}

#[test]
fn vertex_paint_paints_the_projector_colors() {
    let mut sculpt = sphere();
    let count = sculpt.vertex_count();
    sculpt.set_vertex_paint(Some(VertexPaint::new(count, [0.5, 0.5, 0.5, 0.5, 0.0])));
    sculpt.set_vertex_brush(&VertexBrush {
        shape: false,
        color: Some([1.0, 1.0, 1.0]),
        ..VertexBrush::default()
    });
    sculpt.set_projector(Some(SculptProjector {
        image: stencil(halves([255, 0, 0, 255], [0, 0, 255, 255])),
        to_view: front(),
        shape: false,
        color: true,
    }));
    assert!(dab_at_front(&mut sculpt, SculptTool::Draw));
    let paint = sculpt.vertex_paint().unwrap();
    let (mut red, mut blue) = (0, 0);
    for (p, v) in sculpt.positions().iter().zip(&paint.values) {
        if p.distance(Vec3::Z) > 0.75 {
            continue;
        }
        if p.x < -0.05 {
            assert!(v[0] > 0.9 && v[2] < 0.1, "red on the left: {v:?}");
            red += 1;
        } else if p.x > 0.05 {
            assert!(v[2] > 0.9 && v[0] < 0.1, "blue on the right: {v:?}");
            blue += 1;
        }
    }
    assert!(red > 0 && blue > 0);
}
