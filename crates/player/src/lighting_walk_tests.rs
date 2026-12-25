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
//!   loaded first, from the start, then the weather field is filled
//!   (`AXCENITY_WALK_FIELD_FRAMES`, default 1200, as the player has it
//!   some 20 seconds into Play).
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

/// This process's memory by kind, its threads and the seconds since
/// `since`, from Linux's `/proc/self/status`: the heap's (anonymous), mapped
/// files' (a GPU driver's mapped buffers among them) and shared memory's,
/// to tell what grows.
fn memory_line(since: std::time::Instant) -> String {
    let text = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let field = |name: &str| {
        text.lines()
            .find(|l| l.starts_with(name))
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(0.0)
    };
    let gb = |name: &str| field(name) / 1048576.0;
    format!(
        "at {:.1} s: RSS {:.2} GB (anonymous {:.2}, files {:.2}, shared {:.2}), {} threads",
        since.elapsed().as_secs_f64(),
        gb("VmRSS:"),
        gb("RssAnon:"),
        gb("RssFile:"),
        gb("RssShmem:"),
        field("Threads:")
    )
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
    // Frames the weather field gets to fill in before the walk, built
    // but not drawn (`AXCENITY_WALK_FIELD_FRAMES`, 0 for none).
    let field_frames = number("AXCENITY_WALK_FIELD_FRAMES", 1200);
    let still = std::env::var("AXCENITY_WALK_STILL").is_ok_and(|v| v == "1");
    let began = std::time::Instant::now();
    enough_memory(least, "before loading");
    let assets = Assets::new(&folder);
    let mut loaded = axcenity_project::load(&folder).unwrap().world;
    // Kept alive: dropping the generators would take the swept models
    // they put in `assets` back out, and floor plans would draw without
    // their door and window trim.
    let mut generators = axcenity_procedural::Generators::default();
    generators.update(&mut loaded, &assets);
    std::mem::forget(generators);
    enough_memory(least, "after loading");
    // The world's own auto exposure settings, to tell a room the exposure
    // couldn't brighten far enough (held at MaxExposure) from a dark one.
    let lighting = loaded.get(loaded.lighting()).unwrap();
    let setting = |name: &str| {
        lighting
            .property(name)
            .map_or_else(|| "unset".to_owned(), |value| format!("{value:?}"))
    };
    println!(
        "walk exposure settings: AutoExposure {}, MinExposure {}, MaxExposure {}, ExposureDarkKeep {}, ExposureCompensation {}",
        setting("AutoExposure"),
        setting("MinExposure"),
        setting("MaxExposure"),
        setting("ExposureDarkKeep"),
        setting("ExposureCompensation")
    );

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
        // What's kept between frames, as the player keeps it; or, with
        // `AXCENITY_WALK_FRESH=1`, all of it built afresh each frame
        // (`build_draw_list`), as these walks did until 2026-12-25.
        let fresh = std::env::var("AXCENITY_WALK_FRESH").is_ok_and(|v| v == "1");
        let mut kept = axcenity_scene::TerrainCache::new();
        let poses = axcenity_scene::Poses::new();
        let mut draw =
            |world: &World, camera: &FlyCamera, renderer: &mut TextureRenderer, shown: bool| {
                let mut list = if fresh {
                    axcenity_scene::build_draw_list(world, &assets, camera.to_render_camera())
                } else {
                    axcenity_scene::build_draw_list_posed(
                        world,
                        &assets,
                        camera.to_render_camera(),
                        &poses,
                        &mut kept,
                    )
                };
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
                                    crown: !hit.can_collide,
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
                if shown {
                    renderer.render(&list).unwrap();
                }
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
                println!(
                    "walk {variant} warming up, frame {frame}: {}",
                    memory_line(began)
                );
            }
            let (items, ..) = draw(&world, &start, &mut renderer, true);
            held = if items == last { held + 1 } else { 0 };
            last = items;
            if held >= 30 {
                break;
            }
        }
        // The weather field filled first, as it is some 20 seconds into
        // Play (clear weather casts its roofs one update in eight): a cell
        // not yet cast reads as open sky, so walks taken on a field this
        // young lit every room as the street (2026-12-25, PR 1730's walk).
        if weather {
            for frame in 0..field_frames {
                if frame % 300 == 0 {
                    enough_memory(least, "filling the weather field");
                }
                draw(&world, &start, &mut renderer, false);
            }
        }
        for step in 0..steps {
            let t = step as f32 / (steps - 1) as f32;
            let at = if still { from } else { from.lerp(to, t) };
            let camera = FlyCamera::looking_at(at, look);
            enough_memory(least, "walking");
            let mut counts = (0, 0, 0, 0);
            for _ in 0..frames {
                counts = draw(&world, &camera, &mut renderer, true);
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
                "walk {variant} step {step:2} exposure {:.2} stops{}",
                stats.exposure.max(f32::MIN_POSITIVE).log2(),
                if stats.exposure_adapting {
                    " (still adapting)"
                } else {
                    ""
                }
            );
            println!("walk {variant} step {step:2} memory {}", memory_line(began));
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

/// What a project's frames take in memory on the CPU, with no GPU: the
/// draw list and the particles' and weather's update against the physics'
/// surfaces, as the player does each frame (2026-12-25: a walk through
/// Overgrown Street grew 37 MB a frame with the camera still, GPU memory
/// flat). `AXCENITY_WALK_PROJECT`, `AXCENITY_WALK_FROM`/`LOOK`, frames
/// `AXCENITY_MEMORY_FRAMES` (600); `AXCENITY_MEMORY_RAIN=1` sets every
/// Weather raining at full strength.
#[test]
#[ignore = "diagnostic: run by hand with a project"]
fn a_projects_memory_over_frames() {
    let Ok(folder) = std::env::var("AXCENITY_WALK_PROJECT") else {
        eprintln!("skipped: AXCENITY_WALK_PROJECT isn't set");
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    let from = vec3_from_env("AXCENITY_WALK_FROM");
    let look = vec3_from_env("AXCENITY_WALK_LOOK");
    let frames: usize = std::env::var("AXCENITY_MEMORY_FRAMES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(600);
    let assets = Assets::new(&folder);
    let mut world = axcenity_project::load(&folder).unwrap().world;
    axcenity_procedural::Generators::default().update(&mut world, &assets);
    if std::env::var("AXCENITY_MEMORY_RAIN").is_ok_and(|v| v == "1") {
        for id in world.descendants(world.root()) {
            if world
                .get(id)
                .is_some_and(|i| i.class() == ClassName::Weather)
            {
                let rain = Value::EnumItem(axcenity_core::EnumItem {
                    enum_name: "Precipitation".to_owned(),
                    item: "Rain".to_owned(),
                });
                world.set_property(id, "Precipitation", rain).unwrap();
                world
                    .set_property(id, "Intensity", Value::Number(1.0))
                    .unwrap();
            }
        }
    }
    let camera = FlyCamera::looking_at(from, look);
    let mut particles = Particles::new();
    let started = own_gb().unwrap_or(0.0);
    for frame in 0..frames {
        let mut list = axcenity_scene::build_draw_list(&world, &assets, camera.to_render_camera());
        particles.add_weather(&mut list);
        particles.update_against(&world, 1.0 / 60.0, &mut |skip, paths| {
            axcenity_physics::surface_hits(&world, &assets, skip, paths)
                .into_iter()
                .map(|hit| {
                    hit.map(|hit| axcenity_scene::SurfaceHit {
                        position: hit.position,
                        normal: hit.normal,
                        plant: hit.plant,
                        crown: !hit.can_collide,
                        part: Some(hit.instance),
                    })
                })
                .collect()
        });
        if frame % 60 == 0 || frame + 1 == frames {
            let own = own_gb().unwrap_or(0.0);
            println!(
                "memory frame {frame:4}: run takes {own:.3} GB ({:+.3} since the first), {} items",
                own - started,
                list.items.len()
            );
            assert!(own < 8.0, "stopped: this run takes {own:.1} GB");
        }
    }
}

/// How open the weather field's cell over `(x, z)` says a point `y` high
/// is, 0 to 1, as the shader's `field_cell_open` reads it facing up: a
/// wall's cell open over its top, else by the most open cell beside it;
/// below 0 outside the field
/// or where every cell beside a wall's is a wall too.
fn field_open_at(field: &axcenity_render::WeatherField, at: Vec3) -> f32 {
    let gx = ((at.x - field.origin[0]) / field.cell_size).floor();
    let gz = ((at.z - field.origin[1]) / field.cell_size).floor();
    let size = field.size as i32;
    if gx < 0.0 || gz < 0.0 || gx >= size as f32 || gz >= size as f32 {
        return -1.0;
    }
    let (gx, gz) = (gx as i32, gz as i32);
    let cell =
        |x: i32, z: i32| field.cells[(z.clamp(0, size - 1) * size + x.clamp(0, size - 1)) as usize];
    let solid = |cell: [f32; 4]| (cell[3].max(0.0) / 1_048_576.0).floor() > 14.5;
    let open = |cell: [f32; 4]| {
        if cell[1] < -0.5 {
            return 0.0;
        }
        if cell[1] > 0.5 || cell[0] <= -1.0e8 {
            return 1.0;
        }
        let t = ((at.y - (cell[0] - 0.6)) / 0.5).clamp(0.0, 1.0);
        let above = t * t * (3.0 - 2.0 * t);
        let up = ((cell[2].max(0.0) / 2.0).floor() % 16.0) / 15.0;
        above.max(up * up)
    };
    let own = cell(gx, gz);
    if !solid(own) {
        return open(own);
    }
    // Over the wall's (or a bank's) top: the sky.
    let t = ((at.y - (own[0] - 0.6)) / 0.5).clamp(0.0, 1.0);
    let over = t * t * (3.0 - 2.0 * t);
    [(-1, 0), (1, 0), (0, -1), (0, 1)]
        .into_iter()
        .map(|(dx, dz)| cell(gx + dx, gz + dz))
        .filter(|&beside| !solid(beside))
        .map(open)
        .fold(if over > 0.0 { over } else { -1.0 }, f32::max)
}

/// Diagnostic (ignored, CPU only): the baked light probes round one point
/// of a project and what the weather field, filled as in Play, says of
/// each, to tell why a room inside a street's probe volume still takes
/// its light (PR 1730's walk into Overgrown Street's HouseFarWest).
/// `AXCENITY_WALK_PROJECT`, `AXCENITY_WALK_FROM` (the camera),
/// `AXCENITY_WALK_LOOK` (the point), `AXCENITY_WALK_FIELD_FRAMES`
/// (default 1200). Prints each volume holding the point and its eight
/// probes round it: place, light (the constant coefficient), whether it's
/// left out as inside a solid, and the field's openness there.
#[test]
#[ignore = "diagnostic: needs a project (AXCENITY_WALK_PROJECT)"]
fn which_probes_light_a_point() {
    let Ok(folder) = std::env::var("AXCENITY_WALK_PROJECT") else {
        eprintln!("AXCENITY_WALK_PROJECT not set");
        return;
    };
    let from = vec3_from_env("AXCENITY_WALK_FROM");
    let look = vec3_from_env("AXCENITY_WALK_LOOK");
    let frames: usize = std::env::var("AXCENITY_WALK_FIELD_FRAMES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1200);
    let assets = Assets::new(&folder);
    let mut world = axcenity_project::load(std::path::Path::new(&folder))
        .unwrap()
        .world;
    let mut generators = axcenity_procedural::Generators::default();
    generators.update(&mut world, &assets);
    std::mem::forget(generators);
    let camera = FlyCamera::looking_at(from, look);
    let mut kept = axcenity_scene::TerrainCache::new();
    let poses = axcenity_scene::Poses::new();
    let mut particles = Particles::new();
    let mut list = None;
    for frame in 0..=frames {
        let mut built = axcenity_scene::build_draw_list_posed(
            &world,
            &assets,
            camera.to_render_camera(),
            &poses,
            &mut kept,
        );
        particles.add_weather(&mut built);
        particles.update_against(&world, 1.0 / 60.0, &mut |skip, paths| {
            axcenity_physics::surface_hits(&world, &assets, skip, paths)
                .into_iter()
                .map(|hit| {
                    hit.map(|hit| axcenity_scene::SurfaceHit {
                        position: hit.position,
                        normal: hit.normal,
                        plant: hit.plant,
                        crown: !hit.can_collide,
                        part: Some(hit.instance),
                    })
                })
                .collect()
        });
        if (frame % 300 == 0 || frame == frames)
            && let Some(field) = &built.weather_field
        {
            println!(
                "frame {frame}: the field says the point is {:.2} open",
                field_open_at(field, look)
            );
        }
        list = Some(built);
    }
    let list = list.expect("a draw list");
    let Some(field) = list.weather_field.as_ref() else {
        println!("no weather field");
        return;
    };
    println!(
        "{} light probe volumes; the point {look} is {:.2} open by the field",
        list.light_probe_volumes.len(),
        field_open_at(field, look)
    );
    // The field round the point, a cell a character at the point's
    // height: `#` a wall's (solid) cell, `.` outside the field, else its
    // openness in tenths (0 closed, 9 open, `+` for 1). `@` is the point.
    let reach = 14;
    let (cx, cz) = (look.x.floor() as i32, look.z.floor() as i32);
    let size = field.size as i32;
    for dz in -reach..=reach {
        let row: String = (-reach..=reach)
            .map(|dx| {
                let (x, z) = (cx + dx, cz + dz);
                let gx = ((x as f32 + 0.5 - field.origin[0]) / field.cell_size).floor() as i32;
                let gz = ((z as f32 + 0.5 - field.origin[1]) / field.cell_size).floor() as i32;
                if (dx, dz) == (0, 0) {
                    return '@';
                }
                if gx < 0 || gz < 0 || gx >= size || gz >= size {
                    return '.';
                }
                let cell = field.cells[(gz * size + gx) as usize];
                if (cell[3].max(0.0) / 1_048_576.0).floor() > 14.5 {
                    return '#';
                }
                let open = field_open_at(field, Vec3::new(x as f32 + 0.5, look.y, z as f32 + 0.5));
                if open >= 0.95 {
                    '+'
                } else {
                    char::from(b'0' + (open * 10.0).clamp(0.0, 9.0) as u8)
                }
            })
            .collect();
        println!("field z {:6}: {row}", cz + dz);
    }
    println!("(x from {} to {})", cx - reach, cx + reach);
    for (n, volume) in list.light_probe_volumes.iter().enumerate() {
        let local = volume.rotation.inverse() * (look - volume.center);
        if local.abs().cmpgt(volume.half_size).any() {
            continue;
        }
        let counts = volume.probes.counts;
        let size = Vec3::new(counts[0] as f32, counts[1] as f32, counts[2] as f32);
        println!(
            "volume {n}: middle {}, half size {}, {:?} probes ({:.1} units apart), blend {}",
            volume.center,
            volume.half_size,
            counts,
            (volume.half_size * 2.0 / size).max_element(),
            volume.blend_distance
        );
        // The probe grid's coordinates of the point, and the eight round it.
        let at = (local / (volume.half_size * 2.0) + 0.5) * size - 0.5;
        let low = at.floor();
        for corner in 0..8u32 {
            let step = Vec3::new(
                (corner & 1) as f32,
                ((corner >> 1) & 1) as f32,
                ((corner >> 2) & 1) as f32,
            );
            let probe = (low + step).clamp(Vec3::ZERO, size - 1.0);
            let index = probe.x as u32 + counts[0] * (probe.y as u32 + counts[1] * probe.z as u32);
            let place = volume.center
                + volume.rotation * (((probe + 0.5) / size - 0.5) * 2.0 * volume.half_size);
            let light = volume.probes.probes[index as usize][0];
            let left_out = volume.probes.invalid.contains(&index);
            let weight = (1.0 - (at - (low + step)).abs()).clamp(Vec3::ZERO, Vec3::ONE);
            println!(
                "  probe {index} at {place:.1}: light {:.3} {:.3} {:.3}, weight {:.2}{}, field {:.2} open, its cell's top at {:.2}",
                light[0],
                light[1],
                light[2],
                weight.x * weight.y * weight.z,
                if left_out {
                    ", left out (in a solid)"
                } else {
                    ""
                },
                field_open_at(field, place),
                field_top_at(field, place)
            );
        }
    }
}

/// The height of the top of the weather field's cell over `at` (its
/// roof's, a wall's or the ground's), or NaN outside the field.
fn field_top_at(field: &axcenity_render::WeatherField, at: Vec3) -> f32 {
    let gx = ((at.x - field.origin[0]) / field.cell_size).floor();
    let gz = ((at.z - field.origin[1]) / field.cell_size).floor();
    let size = field.size as f32;
    if gx < 0.0 || gz < 0.0 || gx >= size || gz >= size {
        return f32::NAN;
    }
    field.cells[gz as usize * field.size as usize + gx as usize][0]
}
