//! A window's surface let go of and taken again around drawn frames
//! (AXP1-D): what Android and iOS do when the app goes to the background
//! and back. Needs an X display; run under `xvfb-run` where there's none.

use std::sync::Arc;

use axcenity_core::{ClassName, Value, Vector3};
use winit::dpi::PhysicalSize;
use winit::platform::x11::EventLoopBuilderExtX11;

use super::*;

const SIZE: PhysicalSize<u32> = PhysicalSize::new(160, 90);

/// A part on a floor, seen from above: something to draw.
fn scene_list() -> axcenity_render::DrawList {
    let mut world = World::new();
    for (size, y) in [
        (Vector3::new(40.0, 1.0, 40.0), -0.5),
        (Vector3::new(4.0, 4.0, 4.0), 2.0),
    ] {
        let part = world.create(ClassName::Part).unwrap();
        world.set_parent(part, Some(world.workspace())).unwrap();
        world
            .set_property(part, "Size", Value::Vector3(size))
            .unwrap();
        world
            .set_property(part, "Position", Value::Vector3(Vector3::new(0.0, y, 0.0)))
            .unwrap();
        world
            .set_property(part, "Anchored", Value::Bool(true))
            .unwrap();
    }
    // An empty project: this world reads no files.
    let folder = std::env::temp_dir().join(format!(
        "axcenity-surface-{}",
        axcenity_platform::process_id()
    ));
    std::fs::create_dir_all(&folder).unwrap();
    let assets = Assets::new(&folder);
    let camera = FlyCamera::looking_at(Vec3::new(0.0, 20.0, 20.0), Vec3::ZERO);
    axcenity_scene::build_draw_list(&world, &assets, camera.to_render_camera())
}

#[test]
fn the_surface_lets_go_and_comes_back_around_drawn_frames() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("skipped: no X display (run under xvfb-run)");
        return;
    }
    // Tests run off the main thread, which winit allows on X11 when asked.
    let event_loop = EventLoop::builder().with_any_thread(true).build().unwrap();
    #[allow(deprecated)] // `ActiveEventLoop::create_window` needs a running loop.
    let window = Arc::new(
        event_loop
            .create_window(Window::default_attributes().with_inner_size(SIZE))
            .unwrap(),
    );
    let size = window.inner_size();
    let mut renderer =
        pollster::block_on(Renderer::new(window.clone(), size.width, size.height)).unwrap();
    let list = scene_list();
    for _ in 0..3 {
        renderer.render(&list, || {}).unwrap();
    }
    let before = renderer.stats();
    let shown = renderer.frames_drawn();
    assert!(shown > 0, "frames are shown before the test starts");

    for _ in 0..100 {
        renderer.release_surface();
        assert!(!renderer.has_surface());
        // In the background nothing is drawn, and that's not an error.
        renderer.render(&list, || {}).unwrap();
        renderer
            .attach_surface(window.clone(), size.width, size.height)
            .unwrap();
        assert!(renderer.has_surface());
        renderer.render(&list, || {}).unwrap();
    }
    assert_eq!(
        renderer.frames_drawn(),
        shown + 100,
        "a frame is shown after each time the surface comes back, and none while it's gone"
    );

    // The device and everything on it were kept: nothing uploaded again,
    // nothing left behind.
    let after = renderer.stats();
    assert_eq!(after.texture_bytes, before.texture_bytes);
    assert_eq!(after.mesh_bytes, before.mesh_bytes);
    assert_eq!(after.target_bytes, before.target_bytes);
    assert_eq!(after.buffer_bytes, before.buffer_bytes);
    assert_eq!(after.draw_calls, before.draw_calls);
}
