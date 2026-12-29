//! PC check only (lives on a check branch, never merged): what peeling paint
//! on a painted wood fence costs the GPU at 1080p. A picket fence fills the
//! frame; the same draw list is timed with the paint peeling to wood (this
//! change), peeling to plaster (as before) and with no Weathering, a few
//! rounds each, by the GPU's own timestamps.
//!
//! `cargo test -p axcenity-player --release --lib weathered_fence_gpu_check -- --ignored --nocapture`
use axcenity_core::{ClassName, Color3, Material, Value, Vector2, Vector3};
use axcenity_render::{FramePass, GraphicsSettings, Quality, TextureRenderer};

use super::*;

const W: u32 = 1920;
const H: u32 = 1080;

fn item(e: &str, i: &str) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: e.into(),
        item: i.into(),
    })
}

/// A white picket fence 21 units long under a Weathering, on a flat lawn.
fn fence_world() -> (World, axcenity_procedural::Generators, Assets) {
    let parent = std::env::temp_dir().join(format!("axcenity-fence-gpu-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder =
        axcenity_project::create_project_from(&parent, "Fence", axcenity_project::Template::Ground)
            .unwrap();
    let mut world = axcenity_project::load(&folder).unwrap().world;
    let workspace = world.workspace();
    let parts: Vec<_> = world.get(workspace).unwrap().children().iter().copied()
        .filter(|&c| world.get(c).is_some_and(|i| i.class().is_base_part()))
        .collect();
    for part in parts {
        let _ = world.destroy(part);
    }
    let lawn = world.create(ClassName::Part).unwrap();
    world.set_parent(lawn, Some(workspace)).unwrap();
    for (name, value) in [
        ("Size", Value::Vector3(Vector3::new(400.0, 1.0, 400.0))),
        ("Position", Value::Vector3(Vector3::new(0.0, -0.5, 0.0))),
        ("Anchored", Value::Bool(true)),
        ("Material", Value::Material(Material::Fabric)),
        ("Color", Value::Color3(Color3::new(0.3, 0.42, 0.2))),
    ] {
        world.set_property(lawn, name, value).unwrap();
    }
    let plan = world.create(ClassName::FloorPlan).unwrap();
    world.set_parent(plan, Some(workspace)).unwrap();
    let fence = world.create(ClassName::PlanFence).unwrap();
    for (name, value) in [
        ("Start", Value::Vector2(Vector2::new(-22.0, 0.0))),
        ("End", Value::Vector2(Vector2::new(-1.0, 0.0))),
        ("Style", item("PlanFenceStyle", "Picket")),
        ("Gate", item("PlanFenceGate", "None")),
    ] {
        world.set_property(fence, name, value).unwrap();
    }
    world.set_parent(fence, Some(plan)).unwrap();
    let weathering = world.create(ClassName::Weathering).unwrap();
    world.set_parent(weathering, Some(plan)).unwrap();
    for (name, value) in [("Age", 0.7), ("PeelingPaint", 0.8), ("Moss", 0.2), ("Grime", 0.4)] {
        world.set_property(weathering, name, Value::Number(value)).unwrap();
    }
    let assets = Assets::default();
    let mut generators = axcenity_procedural::Generators::default();
    generators.update(&mut world, &assets);
    (world, generators, assets)
}

fn median_and_p90(mut ms: Vec<f64>) -> (f64, f64) {
    if ms.is_empty() {
        return (f64::NAN, f64::NAN);
    }
    ms.sort_by(f64::total_cmp);
    (ms[ms.len() / 2], ms[(ms.len() * 9 / 10).min(ms.len() - 1)])
}

#[test]
#[ignore = "PC check: needs a real GPU"]
fn weathered_fence_gpu_check() {
    let (device, queue) = super::bench_tests::bench_gpu().expect("a GPU");
    let (world, generators, assets) = fence_world();
    // Close to the pickets: they fill the frame.
    let camera = FlyCamera::looking_at(Vec3::new(-10.0, 1.6, -2.2), Vec3::new(-10.0, 1.6, 0.0));
    let mut list = axcenity_scene::build_draw_list(&world, &assets, camera.to_render_camera());
    list.sun.direction = Vec3::new(0.35, 0.75, -0.55);
    let peeling = list.items.iter().filter(|i| i.material.aging.as_ref().is_some_and(|a| a.grain.is_some())).count();
    println!("{} items, {} peeling to wood along a grain", list.items.len(), peeling);
    assert!(peeling > 0, "nothing peels to wood: is this the weathered fences branch?");
    let to_wood = list.clone();
    let mut to_plaster = list.clone();
    for item in &mut to_plaster.items {
        if let Some(aging) = &mut item.material.aging {
            aging.wood_under = false;
            aging.grain = None;
        }
    }
    let mut none = list.clone();
    for item in &mut none.items {
        item.material.aging = None;
    }
    let cases = [("paint peeling to wood (new)", &to_wood), ("paint peeling to plaster (old)", &to_plaster), ("no weathering", &none)];
    let qualities = match std::env::var("QUALITY").as_deref() {
        Ok("low") => vec![Quality::Low],
        Ok("medium") => vec![Quality::Medium],
        Ok("high") => vec![Quality::High],
        _ => vec![Quality::Medium, Quality::High],
    };
    let frames: usize = std::env::var("FRAMES").ok().and_then(|f| f.parse().ok()).unwrap_or(300);
    let mut lines = Vec::new();
    for quality in qualities {
        let settings = GraphicsSettings::preset(quality);
        let mut renderer = TextureRenderer::with_graphics(&device, &queue, (W, H), settings);
        if !renderer.stats().gpu_timing {
            // Timing shows only after a frame: draw one first.
            renderer.render(&to_wood).unwrap();
            device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            assert!(renderer.stats().gpu_timing, "this GPU can't take timestamps");
        }
        if std::env::var("SHOT").is_ok() {
            for _ in 0..10 {
                renderer.render(&to_wood).unwrap();
            }
            let pixels = renderer.read_pixels();
            let path = std::env::temp_dir().join(format!("weathered-fence-{quality:?}.png"));
            let file = std::fs::File::create(&path).unwrap();
            let mut encoder = png::Encoder::new(file, W, H);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.write_header().unwrap().write_image_data(&pixels).unwrap();
            println!("picture: {}", path.display());
        }
        let mut times: Vec<(Vec<f64>, Vec<f64>)> = vec![Default::default(); cases.len()];
        for _round in 0..3 {
            for (case, (_, list)) in cases.iter().enumerate() {
                // Warm up, and let the readings catch up with this list.
                for _ in 0..30 {
                    renderer.render(list).unwrap();
                    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
                }
                let mut readings = renderer.stats().gpu_readings;
                for _ in 0..frames / 3 {
                    renderer.render(list).unwrap();
                    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
                    let stats = renderer.stats();
                    if stats.gpu_readings > readings {
                        readings = stats.gpu_readings;
                        if let Some(frame) = stats.gpu_time {
                            times[case].0.push(frame.as_secs_f64() * 1000.0);
                        }
                        if let Some(scene) = stats.pass_time(FramePass::Scene) {
                            times[case].1.push(scene.as_secs_f64() * 1000.0);
                        }
                    }
                }
            }
        }
        for ((name, _), (frame, scene)) in cases.iter().zip(times) {
            let count = frame.len();
            let (frame_median, frame_p90) = median_and_p90(frame);
            let (scene_median, scene_p90) = median_and_p90(scene);
            lines.push(format!(
                "{quality:?} 1920x1080, {name}: frame {frame_median:.3} ms (p90 {frame_p90:.3}), scene pass {scene_median:.3} ms (p90 {scene_p90:.3}), {count} frames"
            ));
        }
    }
    println!("\nRESULT");
    for line in &lines {
        println!("{line}");
    }
    drop(generators);
}
