//! Section planes (`DrawList::section`): what's past a plane isn't drawn,
//! the inside of a solid the cut opens is filled, and a list with no
//! section draws as it always did.

use super::*;
use crate::renderer::lighting::section_uniform;
use crate::{MAX_SECTION_PLANES, Section, SectionPlane};

const SIZE: u32 = 64;

fn block(size: Vec3, position: Vec3, base_color: [f32; 3]) -> DrawItem {
    DrawItem {
        transform: Mat4::from_scale_rotation_translation(size, glam::Quat::IDENTITY, position),
        material: Material {
            base_color,
            roughness: 1.0,
            ..Material::default()
        },
        ..big_block()
    }
}

/// A grey floor seen from above, with `items` on it.
fn scene(items: Vec<DrawItem>) -> DrawList {
    let mut all = vec![block(
        Vec3::new(200.0, 1.0, 200.0),
        Vec3::new(0.0, -0.5, 0.0),
        [0.5; 3],
    )];
    all.extend(items);
    let mut list = list_of(all);
    list.camera = Camera {
        position: Vec3::new(0.0, 20.0, 0.01),
        look_at: Vec3::ZERO,
        fov_y_degrees: 40.0,
    };
    list.sun.intensity = 0.0;
    list.ambient.intensity = 0.6;
    list.shadows.enabled = false;
    list
}

fn pixels(device: &wgpu::Device, queue: &wgpu::Queue, list: &DrawList) -> Vec<u8> {
    let mut renderer = TextureRenderer::new(device, queue, SIZE, SIZE);
    renderer.render(list).unwrap();
    renderer.read_pixels()
}

fn middle(pixels: &[u8]) -> [u8; 4] {
    let at = ((SIZE / 2 * SIZE + SIZE / 2) * 4) as usize;
    pixels[at..at + 4].try_into().unwrap()
}

#[test]
fn a_section_keeps_what_is_below_its_height_or_inside_its_box() {
    let below = Section::below(3.0);
    assert!(below.keeps(Vec3::new(50.0, 2.9, -50.0)));
    assert!(
        below.keeps(Vec3::new(0.0, 3.0, 0.0)),
        "the plane itself is kept"
    );
    assert!(!below.keeps(Vec3::new(0.0, 3.1, 0.0)));

    // The corners may come in either order.
    let inside = Section::inside(Vec3::new(2.0, 4.0, 2.0), Vec3::new(-2.0, 0.0, -2.0));
    assert_eq!(inside.planes.len(), MAX_SECTION_PLANES);
    assert!(inside.keeps(Vec3::new(1.0, 1.0, -1.0)));
    for outside in [
        Vec3::new(2.5, 1.0, 0.0),
        Vec3::new(-2.5, 1.0, 0.0),
        Vec3::new(0.0, 4.5, 0.0),
        Vec3::new(0.0, -0.5, 0.0),
        Vec3::new(0.0, 1.0, 2.5),
        Vec3::new(0.0, 1.0, -2.5),
    ] {
        assert!(!inside.keeps(outside), "{outside} is outside the box");
    }
}

#[test]
fn a_box_wholly_past_a_plane_is_hidden_and_a_ray_is_clipped_to_what_is_kept() {
    let below = Section::below(3.0);
    let unit = (Vec3::splat(-0.5), Vec3::splat(0.5));
    let at = |y: f32| Mat4::from_translation(Vec3::new(0.0, y, 0.0));
    assert!(below.hides_box(at(4.0), unit.0, unit.1));
    assert!(
        !below.hides_box(at(3.0), unit.0, unit.1),
        "cut through, not hidden"
    );
    assert!(!below.hides_box(at(0.0), unit.0, unit.1));

    // Looking down from above the cut: the ray is kept from the plane on.
    let (near, far) = below.clip(Vec3::new(0.0, 10.0, 0.0), Vec3::NEG_Y).unwrap();
    assert!((near - 7.0).abs() < 1e-5 && far.is_infinite());
    // Looking up from below it, only up to the plane.
    let (near, far) = below.clip(Vec3::ZERO, Vec3::Y).unwrap();
    assert!(near == 0.0 && (far - 3.0).abs() < 1e-5);
    // Level with it and above it, never.
    assert_eq!(below.clip(Vec3::new(0.0, 5.0, 0.0), Vec3::X), None);
    assert_eq!(below.clip(Vec3::new(0.0, 5.0, 0.0), Vec3::Y), None);
    // Through a box: in at one side and out at the other.
    let inside = Section::inside(Vec3::splat(-1.0), Vec3::splat(1.0));
    let (near, far) = inside.clip(Vec3::new(-5.0, 0.0, 0.0), Vec3::X).unwrap();
    assert!((near - 4.0).abs() < 1e-5 && (far - 6.0).abs() < 1e-5);
}

#[test]
fn the_frame_carries_the_section_planes_and_leaves_out_broken_ones() {
    let mut list = scene(Vec::new());
    let (count, _) = section_uniform(&list);
    assert_eq!(count[0], 0.0, "no section, no planes");

    list.section = Some(Section {
        planes: vec![
            SectionPlane {
                normal: Vec3::new(0.0, 2.0, 0.0),
                offset: 3.0,
            },
            SectionPlane {
                normal: Vec3::ZERO,
                offset: 1.0,
            },
            SectionPlane {
                normal: Vec3::X,
                offset: f32::NAN,
            },
        ],
    });
    let (count, planes) = section_uniform(&list);
    assert_eq!(count[0], 1.0, "only the whole plane is kept");
    assert_eq!(
        planes[0],
        [0.0, 1.0, 0.0, 3.0],
        "its normal is one unit long"
    );

    // A box and more: only the first six are cut by.
    let mut many = Section::inside(Vec3::splat(-1.0), Vec3::splat(1.0));
    many.planes.push(SectionPlane {
        normal: Vec3::Y,
        offset: -10.0,
    });
    list.section = Some(many);
    assert_eq!(section_uniform(&list).0[0], MAX_SECTION_PLANES as f32);
    let frame = frame_uniform(&list, 1.0, &crate::EffectiveGraphics::default());
    assert_eq!(frame.section[0], MAX_SECTION_PLANES as f32);
}

/// The scene and terrain shaders as a desktop builds them parse and
/// validate with the section's cut and fill in them.
#[test]
fn the_shaders_with_the_section_are_valid() {
    use wgpu::naga;
    for source in [
        super::super::gpu::SCENE_SHADER,
        super::super::gpu::TERRAIN_SHADER,
    ] {
        let module = naga::front::wgsl::parse_str(source)
            .unwrap_or_else(|err| panic!("{}", err.emit_to_string(source)));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|err| panic!("{}", err.emit_to_string(source)));
        assert!(source.contains("sectioned_out("));
    }
    assert!(super::super::gpu::SCENE_SHADER.contains("fn fs_capped("));
}

#[test]
fn a_part_above_the_section_height_is_not_drawn() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let floor = scene(Vec::new());
    let mut raised = scene(vec![block(
        Vec3::splat(4.0),
        Vec3::new(0.0, 10.0, 0.0),
        [0.9, 0.1, 0.1],
    )]);
    let shown = pixels(&device, &queue, &raised);
    assert_ne!(
        shown,
        pixels(&device, &queue, &floor),
        "the block shows uncut"
    );
    raised.section = Some(Section::below(6.0));
    assert_eq!(
        middle(&pixels(&device, &queue, &raised)),
        middle(&pixels(&device, &queue, &floor)),
        "cut away, the floor shows where the block was"
    );
}

#[test]
fn a_cut_through_a_part_fills_its_inside_with_its_colour() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut list = scene(vec![block(
        Vec3::splat(4.0),
        Vec3::new(0.0, 2.0, 0.0),
        [0.9, 0.1, 0.1],
    )]);
    let whole = middle(&pixels(&device, &queue, &list));
    list.section = Some(Section::below(3.0));
    let cut = middle(&pixels(&device, &queue, &list));
    assert_ne!(cut, whole, "the cut shows the fill, not the lit top");
    assert!(
        cut[0] > cut[1] + 10 && cut[0] > cut[2] + 10,
        "the fill is the block's red, not the grey floor: {cut:?}"
    );
}
