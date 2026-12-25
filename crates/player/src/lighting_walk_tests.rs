//! Diagnostic (ignored, run by hand on a GPU): a project drawn from points
//! along a straight walk, with each of a few lighting suspects switched off
//! in turn, so light that jumps with the camera's distance shows as a
//! number. Paul, 2026-12-25: in Overgrown Street's forest in the rain "the
//! lighting magically changes when I get close to it", and indoors the
//! leaves glowed in a dark room.
//!
//! - `AXCENITY_WALK_PROJECT`: the project's folder (never written).
//! - `AXCENITY_WALK_FROM`, `AXCENITY_WALK_TO`: `x,y,z` where the walk starts
//!   and ends; `AXCENITY_WALK_LOOK`: `x,y,z` the point looked at all along.
//! - `AXCENITY_WALK_STEPS` (default 24) points, each drawn
//!   `AXCENITY_WALK_FRAMES` (default 12) frames after the camera moves
//!   there, so temporal effects and the exposure follow a walk; models are
//!   loaded first, from the start.
//! - `AXCENITY_WALK_VARIANTS`: a comma list of `base`, `fixed-exposure`,
//!   `no-light-probes`, `no-reflection-probes`, `no-sky-occlusion`,
//!   `no-leaf-light`, `no-ssgi`, `no-weather` (default: all).
//! - `AXCENITY_WALK_QUALITY` (default `High`, the player's preset on Paul's
//!   PC) and `AXCENITY_WALK_RAY_TRACING=1` (the GPU opened for rays, GI
//!   at High).
//! - `AXCENITY_WALK_OUT`: where the PNGs go (default the temp folder).
//!
//! The project is loaded once and each variant drawn on a copy of it, one
//! renderer at a time. It stops if the machine's free memory falls under
//! `AXCENITY_WALK_LEAST_FREE_GB` (default 6): run it in a capped scope too
//! (`systemd-run --user --scope -p MemoryMax=8G ...`).
//!
//! Prints one line per point: variant, step, camera, the frame's mean
//! brightness (0 to 255, Rec. 709) and its darkest and brightest tenths.

use axcenity_core::{ClassName, Value};
use axcenity_render::{GraphicsSettings, Quality, RayTracedGlobalIllumination, TextureRenderer};
use axcenity_scene::Particles;

use super::*;

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;

fn vec3_from_env(name: &str) -> Vec3 {
    let text = std::env::var(name).unwrap_or_else(|_| panic!("{name} is x,y,z"));
    let values: Vec<f32> = text.split(',').map(|v| v.trim().parse().unwrap()).collect();
    Vec3::new(values[0], values[1], values[2])
}

fn quality(name: &str) -> Quality {
    match name.to_ascii_lowercase().as_str() {
        "low" => Quality::Low,
        "medium" => Quality::Medium,
        "ultra" => Quality::Ultra,
        _ => Quality::High,
    }
}

fn destroy_all(world: &mut World, class: ClassName) {
    let found: Vec<_> = world
        .descendants(world.workspace())
        .into_iter()
        .filter(|&id| world.get(id).is_some_and(|i| i.class() == class))
        .collect();
    for id in found {
        world.destroy(id).unwrap();
    }
}

/// Brightness per pixel (Rec. 709 weights), 0 to 255.
fn brightness(pixels: &[u8]) -> Vec<f32> {
    pixels
        .chunks_exact(4)
        .map(|p| 0.2126 * f32::from(p[0]) + 0.7152 * f32::from(p[1]) + 0.0722 * f32::from(p[2]))
        .collect()
}

/// The machine's free memory (MemAvailable), in GB, where Linux says.
fn free_gb() -> Option<f32> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = text.lines().find(|l| l.starts_with("MemAvailable:"))?;
    let kb: f32 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kb / 1024.0 / 1024.0)
}

/// This process's own resident memory (VmRSS), in GB, where Linux says.
fn own_gb() -> Option<f32> {
    let text = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = text.lines().find(|l| l.starts_with("VmRSS:"))?;
    let kb: f32 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kb / 1024.0 / 1024.0)
}

/// The run's memory limits: the least free memory the machine keeps
/// (`AXCENITY_WALK_LEAST_FREE_GB`, default 6) and the most this process
/// takes (`AXCENITY_WALK_MOST_GB`, default 8), in GB.
#[derive(Clone, Copy)]
struct Limits {
    least_free: f32,
    most_own: f32,
}

/// Stops the run if free memory is under its floor, or the run's own over
/// its ceiling.
fn enough_memory(limits: Limits, at: &str) {
    if let Some(free) = free_gb() {
        assert!(
            free >= limits.least_free,
            "stopped {at}: {free:.1} GB free, under {} GB",
            limits.least_free
        );
    }
    if let Some(own) = own_gb() {
        assert!(
            own <= limits.most_own,
            "stopped {at}: this run takes {own:.1} GB, over {} GB",
            limits.most_own
        );
    }
}

fn save(path: &std::path::Path, pixels: &[u8]) {
    let file = std::fs::File::create(path).unwrap();
    let mut encoder = png::Encoder::new(file, WIDTH, HEIGHT);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(pixels)
        .unwrap();
}

#[test]
#[ignore = "diagnostic: run by hand on a GPU with a project"]
fn a_projects_light_along_a_walk() {
    let Ok(folder) = std::env::var("AXCENITY_WALK_PROJECT") else {
        eprintln!("skipped: AXCENITY_WALK_PROJECT isn't set");
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    let from = vec3_from_env("AXCENITY_WALK_FROM");
    let to = vec3_from_env("AXCENITY_WALK_TO");
    let look = vec3_from_env("AXCENITY_WALK_LOOK");
    let number = |name: &str, default: usize| {
        std::env::var(name)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    };
    let steps = number("AXCENITY_WALK_STEPS", 24).max(2);
    let frames = number("AXCENITY_WALK_FRAMES", 12).max(1);
    let out = std::env::var_os("AXCENITY_WALK_OUT")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    std::fs::create_dir_all(&out).unwrap();
    let preset = quality(&std::env::var("AXCENITY_WALK_QUALITY").unwrap_or_default());
    let ray_tracing = std::env::var("AXCENITY_WALK_RAY_TRACING").is_ok_and(|v| v == "1");
    let all = "base,fixed-exposure,no-light-probes,no-reflection-probes,no-sky-occlusion,\
               no-leaf-light,no-ssgi,no-weather";
    let variants = std::env::var("AXCENITY_WALK_VARIANTS").unwrap_or_else(|_| all.into());

    let (device, queue) = if ray_tracing {
        let instance = axcenity_render::adapters::instance();
        let adapter =
            pollster::block_on(axcenity_render::adapters::adapter(&instance, None)).unwrap();
        let mut descriptor = axcenity_render::wgpu::DeviceDescriptor::default();
        axcenity_render::adapters::want_ray_tracing(true);
        axcenity_render::adapters::with_ray_queries(&adapter, &mut descriptor);
        pollster::block_on(adapter.request_device(&descriptor)).unwrap()
    } else {
        super::tests::test_gpu().expect("a graphics adapter")
    };
    let gb = |name: &str, default: f32| {
        std::env::var(name)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    };
    let least = Limits {
        least_free: gb("AXCENITY_WALK_LEAST_FREE_GB", 6.0),
        most_own: gb("AXCENITY_WALK_MOST_GB", 8.0),
    };
    // How many frames the models get to load in, at most; and whether the
    // camera stays at the walk's start (to tell what moving costs).
    let warm_up = number("AXCENITY_WALK_WARM_UP", 600);
    let still = std::env::var("AXCENITY_WALK_STILL").is_ok_and(|v| v == "1");
    enough_memory(least, "before loading");
    let assets = Assets::new(&folder);
    let mut loaded = axcenity_project::load(&folder).unwrap().world;
    axcenity_procedural::Generators::default().update(&mut loaded, &assets);
    enough_memory(least, "after loading");

    for variant in variants.split(',').map(str::trim).filter(|v| !v.is_empty()) {
        let mut world = loaded.clone();
        let mut settings = GraphicsSettings::preset(preset);
        if ray_tracing {
            settings.ray_tracing = Some(true);
            settings.ray_traced_global_illumination = Some(RayTracedGlobalIllumination::High);
        }
        let mut weather = true;
        let mut leaf_light = true;
        match variant {
            "base" => {}
            "fixed-exposure" => world
                .set_property(world.lighting(), "AutoExposure", Value::Bool(false))
                .unwrap(),
            "no-light-probes" => destroy_all(&mut world, ClassName::LightProbeVolume),
            "no-reflection-probes" => destroy_all(&mut world, ClassName::ReflectionProbe),
            "no-sky-occlusion" => world
                .set_property(world.lighting(), "SkyOcclusion", Value::Bool(false))
                .unwrap(),
            "no-leaf-light" => leaf_light = false,
            "no-ssgi" => settings.screen_space_gi = Some(false),
            "no-weather" => weather = false,
            other => panic!("unknown variant {other}"),
        }
        let mut renderer =
            TextureRenderer::with_graphics(&device, &queue, (WIDTH, HEIGHT), settings);
        let mut particles = Particles::new();
        let mut draw = |world: &World, camera: &FlyCamera, renderer: &mut TextureRenderer| {
            let mut list =
                axcenity_scene::build_draw_list(world, &assets, camera.to_render_camera());
            if !leaf_light {
                for item in &mut list.items {
                    item.material.translucency = 0.0;
                }
            }
            if weather {
                particles.add_weather(&mut list);
                particles.update_against(world, 1.0 / 60.0, &mut |skip, paths| {
                    axcenity_physics::surface_hits(world, &assets, skip, paths)
                        .into_iter()
                        .map(|hit| {
                            hit.map(|hit| axcenity_scene::SurfaceHit {
                                position: hit.position,
                                normal: hit.normal,
                                plant: hit.plant,
                                part: Some(hit.instance),
                            })
                        })
                        .collect()
                });
            }
            let counts = (
                list.items.len(),
                list.lights.len(),
                list.light_probe_volumes.len(),
                list.reflection_probes.len(),
            );
            renderer.render(&list).unwrap();
            counts
        };
        // Models load the first times they're drawn: draw from the start
        // until the count of items has held for a while (at most `warm_up`
        // frames).
        let start = FlyCamera::looking_at(from, look);
        let (mut held, mut last) = (0, usize::MAX);
        for frame in 0..warm_up {
            if frame % 30 == 0 {
                enough_memory(least, "loading models");
            }
            let (items, ..) = draw(&world, &start, &mut renderer);
            held = if items == last { held + 1 } else { 0 };
            last = items;
            if held >= 30 {
                break;
            }
        }
        for step in 0..steps {
            let t = step as f32 / (steps - 1) as f32;
            let at = if still { from } else { from.lerp(to, t) };
            let camera = FlyCamera::looking_at(at, look);
            enough_memory(least, "walking");
            let mut counts = (0, 0, 0, 0);
            for _ in 0..frames {
                counts = draw(&world, &camera, &mut renderer);
            }
            let pixels = renderer.read_pixels();
            let mut light = brightness(&pixels);
            let mean = light.iter().sum::<f32>() / light.len() as f32;
            light.sort_by(f32::total_cmp);
            let tenth = light.len() / 10;
            let dark = light[..tenth].iter().sum::<f32>() / tenth as f32;
            let bright = light[light.len() - tenth..].iter().sum::<f32>() / tenth as f32;
            println!(
                "walk {variant} step {step:2} at ({:.1}, {:.1}, {:.1}) distance {:.1}: mean {mean:.1}, darkest tenth {dark:.1}, brightest tenth {bright:.1}, run takes {:.2} GB",
                at.x,
                at.y,
                at.z,
                at.distance(look),
                own_gb().unwrap_or(0.0)
            );
            save(&out.join(format!("{variant}-{step:02}.png")), &pixels);
            // What the step holds, to see what grows: the draw list, the
            // renderer's own GPU memory counts and wgpu's allocator.
            let stats = renderer.stats();
            let allocator = device.generate_allocator_report().map_or_else(
                || "allocator: not reported".to_owned(),
                |report| {
                    format!(
                        "allocator {:.0} MB in use of {:.0} MB taken, {} allocations",
                        report.total_allocated_bytes as f64 / 1048576.0,
                        report.total_reserved_bytes as f64 / 1048576.0,
                        report.allocations.len()
                    )
                },
            );
            println!(
                "walk {variant} step {step:2} holds: {} items ({} drawn), {} lights, {} light probe volumes, {} reflection probes, {} textures reading, {} gpu particles; {}; {allocator}",
                counts.0,
                stats.items_drawn,
                counts.1,
                counts.2,
                counts.3,
                stats.texture_reads_waiting,
                stats.gpu_particles,
                stats.memory_note()
            );
        }
        if let Some(free) = free_gb() {
            println!("walk {variant} done: {free:.1} GB free");
        }
    }
}
