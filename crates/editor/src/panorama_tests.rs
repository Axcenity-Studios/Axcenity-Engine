//! 360° panoramas: the cube's faces land where a 90° view drawn with
//! `look_at_rh` puts them, the picture's middle is the camera's heading,
//! and a JPEG says it's a photo sphere.

use axcenity_render::glam::camera::rh;
use axcenity_render::glam::{Vec3, Vec4};

use super::*;

/// Where the renderer would draw `direction` on `face` (`size` square):
/// through the same view and projection a 90° square camera gets.
fn drawn_at(face: Face, direction: Vec3, size: u32) -> Option<(f32, f32)> {
    let view = rh::view::look_at_mat4(Vec3::ZERO, face.forward, face.up);
    let projection = rh::proj::directx::perspective(90f32.to_radians(), 1.0, 0.1, 100.0);
    let clip = projection * view * Vec4::from((direction * 10.0, 1.0));
    if clip.w <= 0.0 {
        return None;
    }
    let (x, y) = (clip.x / clip.w, clip.y / clip.w);
    if x.abs() > 1.0 || y.abs() > 1.0 {
        return None;
    }
    let size = size as f32;
    Some(((x + 1.0) * 0.5 * size - 0.5, (1.0 - y) * 0.5 * size - 0.5))
}

#[test]
fn each_direction_lands_where_the_renderer_draws_it() {
    let size = 64;
    for direction in [
        Vec3::new(0.3, 0.2, -1.0),
        Vec3::new(1.0, -0.4, 0.1),
        Vec3::new(-0.2, 1.0, 0.5),
        Vec3::new(0.6, -1.0, -0.3),
        Vec3::new(-1.0, 0.1, 0.8),
        Vec3::new(0.1, 0.4, 1.0),
    ] {
        let direction = direction.normalize();
        let (index, x, y) = on_face(direction, size);
        let (dx, dy) = drawn_at(FACES[index], direction, size).expect("on its face");
        assert!(
            (x - dx).abs() < 1e-3 && (y - dy).abs() < 1e-3,
            "{direction}: ({x}, {y}) vs ({dx}, {dy})"
        );
    }
}

#[test]
fn the_middle_is_ahead_the_top_is_up_and_a_quarter_right_is_right() {
    let (width, height) = (400, 200);
    let near = |a: Vec3, b: Vec3| a.distance(b) < 0.02;
    assert!(near(direction(199, 99, width, height), Vec3::NEG_Z));
    assert!(near(direction(299, 99, width, height), Vec3::X));
    assert!(near(direction(99, 99, width, height), Vec3::NEG_X));
    assert!(direction(200, 0, width, height).y > 0.99);
    assert!(direction(200, 199, width, height).y < -0.99);

    // Each face a colour of its own: the picture shows them in place.
    let size = 8;
    let faces: Vec<Vec<u8>> = (0..6u8)
        .map(|i| [i * 40, 255 - i * 40, 7, 255].repeat((size * size) as usize))
        .collect();
    let rgb = equirectangular(&faces, size, width);
    let colour = |x: u32, y: u32| rgb[((y * width + x) * 3) as usize];
    assert_eq!(colour(200, 100), 0, "ahead");
    assert_eq!(colour(300, 100), 40, "right");
    assert_eq!(colour(5, 100), 80, "behind, at the edges");
    assert_eq!(colour(100, 100), 120, "left");
    assert_eq!(colour(200, 2), 160, "up");
    assert_eq!(colour(200, 197), 200, "down");
}

#[test]
fn the_cube_turns_with_the_cameras_heading_and_drops_lens_effects() {
    let turn = heading_turn(Vec3::new(1.0, -0.5, 0.0));
    assert!((turn * Vec3::NEG_Z).distance(Vec3::X) < 1e-5, "faces east");
    assert_eq!(heading_turn(Vec3::NEG_Y), Quat::IDENTITY, "straight down");

    let camera = axcenity_render::Camera {
        position: Vec3::ZERO,
        look_at: Vec3::NEG_Z,
        fov_y_degrees: 50.0,
    };
    let mut base = axcenity_scene::build_draw_list(
        &axcenity_core::World::new(),
        &axcenity_assets::Assets::default(),
        camera,
    );
    base.lens.vignette = Some(axcenity_render::Vignette {
        intensity: 0.5,
        size: 0.4,
        color: [0.0; 3],
    });
    base.post.auto_exposure = Some(Default::default());
    let up = face_list(&base, Vec3::new(1.0, 2.0, 3.0), turn, FACES[4], Some(0.5));
    assert_eq!(up.camera.position, Vec3::new(1.0, 2.0, 3.0));
    assert!((up.camera.look_at - up.camera.position).distance(Vec3::Y) < 1e-5);
    assert_eq!(up.camera.fov_y_degrees, 90.0);
    let view_up = up.view.up.unwrap();
    assert!(view_up.distance(turn * Vec3::Z) < 1e-5, "{view_up}");
    assert!(up.lens.vignette.is_none());
    assert!(up.post.auto_exposure.is_none());
    assert_eq!(up.post.exposure, 0.5);
}

#[test]
fn a_jpeg_carries_the_photo_sphere_tags_and_a_png_is_plain() {
    let (width, height) = (32, 16);
    let rgb = vec![128u8; (width * height * 3) as usize];
    let jpeg = encode(&rgb, width, height, Format::Jpeg).unwrap();
    assert_eq!(&jpeg[..4], &[0xFF, 0xD8, 0xFF, 0xE1]);
    let text = String::from_utf8_lossy(&jpeg);
    assert!(text.contains("http://ns.adobe.com/xap/1.0/"));
    assert!(text.contains("<GPano:ProjectionType>equirectangular</GPano:ProjectionType>"));
    assert!(text.contains("<GPano:FullPanoWidthPixels>32</GPano:FullPanoWidthPixels>"));
    let decoded = image::load_from_memory(&jpeg).expect("still a JPEG");
    assert_eq!((decoded.width(), decoded.height()), (width, height));

    let png = encode(&rgb, width, height, Format::Png).unwrap();
    assert!(png.starts_with(b"\x89PNG"));
    assert_eq!(Format::of(std::path::Path::new("a/Pano.JPG")), Format::Jpeg);
    assert_eq!(Format::of(std::path::Path::new("pano.png")), Format::Png);
}

fn test_device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = axcenity_render::adapters::instance();
    let adapter = pollster::block_on(axcenity_render::adapters::adapter(&instance, None)).ok()?;
    pollster::block_on(adapter.request_device(&Default::default())).ok()
}

#[test]
fn a_panorama_shows_whats_ahead_in_its_middle_and_whats_right_a_quarter_on() {
    use axcenity_core::{ClassName, Color3, Value, Vector3, World};
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter");
        return;
    };
    let mut world = World::new();
    let workspace = world.workspace();
    for (position, color) in [
        (Vector3::new(0.0, 2.0, -10.0), Color3::new(0.9, 0.05, 0.05)),
        (Vector3::new(10.0, 2.0, 0.0), Color3::new(0.05, 0.05, 0.9)),
    ] {
        let id = world.create(ClassName::Part).unwrap();
        world
            .set_property(id, "Position", Value::Vector3(position))
            .unwrap();
        world
            .set_property(id, "Size", Value::Vector3(Vector3::new(8.0, 8.0, 8.0)))
            .unwrap();
        world
            .set_property(id, "Color", Value::Color3(color))
            .unwrap();
        world
            .set_property(id, "Anchored", Value::Bool(true))
            .unwrap();
        world.set_parent(id, Some(workspace)).unwrap();
    }
    let camera = axcenity_render::Camera {
        position: Vec3::new(0.0, 2.0, 0.0),
        look_at: Vec3::new(0.0, 2.0, -1.0),
        fov_y_degrees: 70.0,
    };
    let assets = axcenity_assets::Assets::default();
    let list = axcenity_scene::build_draw_list(&world, &assets, camera);
    let path = std::env::temp_dir().join(format!("panorama-{}.png", std::process::id()));
    let request = Request {
        list,
        position: camera.position,
        heading: Vec3::NEG_Z,
        exposure: Some(1.0),
        width: 256,
        path: path.clone(),
    };
    // The cheapest look, drawn once a face: a software GPU is slow.
    let mut graphics = GraphicsSettings::preset(axcenity_render::Quality::Low);
    graphics.anti_aliasing = Some(AntiAliasing::Off);
    let graphics = graphics.without_ray_traced_effects();
    let bytes = draw(&device, &queue, &request, &graphics).expect("drawn");
    let picture = image::load_from_memory(&bytes).unwrap().to_rgb8();
    assert_eq!(picture.dimensions(), (256, 128));
    let at = |x: u32| picture.get_pixel(x, 64).0;
    let [r, _, b] = at(128);
    assert!(r > b + 40, "ahead is the red block: {:?}", at(128));
    let [r, _, b] = at(192);
    assert!(b > r + 40, "right is the blue block: {:?}", at(192));
}
